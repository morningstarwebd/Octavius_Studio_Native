use super::*;
use anyhow::{Context, Result};
use ner_protocol::snapshot::ExportSnapshot;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;
use std::process::Stdio;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::sync::Weak;
use std::time::{Duration, Instant};
use symphonia::core::audio::{AudioBufferRef, Signal};
use symphonia::core::codecs::{Decoder, DecoderOptions};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tokio::process::Command;
use tracing::{debug, info, warn};

use super::*;

#[test]
fn synthetic_flag_is_producer_declared_not_pixel_inferred() {
    // The synthetic signal is EXPLICIT: the producer sets the flag. A
    // uniformly-16 frame is a legitimate image unless the producer says
    // otherwise — pixel content is never the transport status code.
    let gray = VideoFrame {
        width: 2,
        height: 2,
        data: vec![16u8; 16],
        pts_ms: 0.0,
        synthetic: false,
    };
    assert!(!is_synthetic_fallback(&gray));
    assert!(is_valid_frame(&gray));
    assert!(is_usable_frame(&gray));

    let flagged = VideoFrame {
        width: 2,
        height: 2,
        data: vec![16u8; 16],
        pts_ms: 0.0,
        synthetic: true,
    };
    assert!(is_synthetic_fallback(&flagged));
    assert!(!is_usable_frame(&flagged));
}

#[test]
fn frame_payload_validation_uses_metadata_not_pixels() {
    // Zero dimensions.
    assert_eq!(
        frame_payload_problem(&VideoFrame {
            width: 0,
            height: 2,
            data: vec![0u8; 16],
            pts_ms: 0.0,
            synthetic: false,
        }),
        Some(FramePayloadProblem::ZeroWidth)
    );
    assert_eq!(
        frame_payload_problem(&VideoFrame {
            width: 2,
            height: 0,
            data: vec![0u8; 16],
            pts_ms: 0.0,
            synthetic: false,
        }),
        Some(FramePayloadProblem::ZeroHeight)
    );
    // Short buffer.
    assert_eq!(
        frame_payload_problem(&VideoFrame {
            width: 2,
            height: 2,
            data: vec![0u8; 15],
            pts_ms: 0.0,
            synthetic: false,
        }),
        Some(FramePayloadProblem::LengthMismatch {
            expected: 16,
            actual: 15
        })
    );
    // Long buffer.
    assert_eq!(
        frame_payload_problem(&VideoFrame {
            width: 2,
            height: 2,
            data: vec![0u8; 17],
            pts_ms: 0.0,
            synthetic: false,
        }),
        Some(FramePayloadProblem::LengthMismatch {
            expected: 16,
            actual: 17
        })
    );
    // Exactly-sized payload is valid whatever the pixels are.
    assert!(is_valid_frame(&VideoFrame {
        width: 2,
        height: 2,
        data: vec![16u8; 16],
        pts_ms: 0.0,
        synthetic: false,
    }));
    assert_eq!(expected_rgba_bytes(1920, 1080), 8_294_400);
}

#[test]
fn preview_cancel_error_survives_context_and_is_detected() {
    // The sentinel is the contract between providers (raise) and the
    // renderer (recognize): it must survive `.context()` wrapping, and
    // genuine failures — including lookalike text — must not match.
    assert!(is_preview_cancel_error(&preview_cancel_error()));
    let wrapped = Err::<(), _>(preview_cancel_error())
        .context("decode rung 2")
        .unwrap_err();
    assert!(
        is_preview_cancel_error(&wrapped),
        "context wrapping must not hide cancellation"
    );
    let genuine =
        anyhow::anyhow!("[DECODE] ffmpeg returned no decodable frame after all strategies");
    assert!(!is_preview_cancel_error(&genuine));
    let lookalike = anyhow::anyhow!("preview generation superseded mid-decode");
    assert!(
        !is_preview_cancel_error(&lookalike),
        "only the full canonical text matches, not fragments"
    );
}

#[test]
fn video_provider_cancel_flag_protocol_installs_and_clears() {
    // Same weak-flag semantics as the streaming wait: install observes a
    // live set flag, clearing (or a dropped flag) decodes normally. Built
    // literally — no probe, no ffmpeg — so the mechanics stay fast and
    // environment-independent.
    let provider = VideoProvider::from_parts(2, 2, 1000.0, 30.0, PathBuf::from("x.mp4"));
    assert!(!provider.cancel_requested());
    let flag = Arc::new(AtomicBool::new(false));
    provider.set_cancel_flag(Some(flag.clone()));
    assert!(!provider.cancel_requested(), "unset flag waits normally");
    flag.store(true, Ordering::Release);
    assert!(
        provider.cancel_requested(),
        "set flag must abort between rungs"
    );
    provider.set_cancel_flag(None);
    assert!(
        !provider.cancel_requested(),
        "clearing restores normal decode"
    );
    // A dropped generation: only the weak reference remains, so the
    // upgrade fails and the decode proceeds normally.
    let doomed = Arc::new(AtomicBool::new(true));
    provider.set_cancel_flag(Some(doomed));
    assert!(
        !provider.cancel_requested(),
        "a dead weak flag must never abort"
    );
}

#[test]
fn tail_zone_covers_the_field_log_dead_zone_and_only_it() {
    // Field evidence: ~9.11 s container, last video packet at 9.0757 s,
    // request at 9076.63 ms burned three guaranteed-zero rungs plus the
    // from-zero last resort. At 30 fps the zone must contain it while
    // leaving healthy mid-file timestamps on the full ladder.
    let duration = 9110.0;
    let fps = 30.0;
    assert!(
        is_tail_zone(9076.63, duration, fps),
        "the evidenced failing request must fast-path"
    );
    assert!(
        is_tail_zone(9043.27, duration, fps),
        "the hold-last rescue point is inside the same zone"
    );
    assert!(
        !is_tail_zone(8900.0, duration, fps),
        "mid-file requests keep all three rungs"
    );
    assert!(!is_tail_zone(0.0, duration, fps));
    assert!(
        is_tail_zone(duration + 500.0, duration, fps),
        "past-the-end requests are tail by definition"
    );
    // Degenerate inputs: zero-duration sources clamp everything past the
    // (zero) last frame into the tail rather than laddering.
    assert!(is_tail_zone(100.0, 0.0, 0.0));
    assert!(!is_tail_zone(0.0, 1000.0, 0.0));
}

#[test]
fn one_shot_stall_summary_reports_nothing_until_tail_traffic() {
    use crate::FrameProvider;
    let provider = VideoProvider::from_parts(2, 2, 1000.0, 30.0, PathBuf::from("x.mp4"));
    // No tail traffic yet: `None`, preserving the "no data" contract —
    // never zeroes that read as a healthy stream.
    assert!(provider.stall_summary().is_none());
    provider.tail_requests.fetch_add(3, Ordering::Relaxed);
    provider.tail_resolves.fetch_add(2, Ordering::Relaxed);
    let summary = provider
        .stall_summary()
        .expect("tail traffic must surface EOF status");
    assert_eq!(summary.calls, 3);
    assert_eq!(summary.fallbacks, 2);
    assert_eq!(summary.timeouts, 0);
    assert_eq!(summary.stall_cutoffs, 0);
}

#[test]
fn eos_fast_path_serves_cached_final_frame_without_decode() {
    // Field case: ~9.11 s container, last real frame at 9043.27 ms,
    // request at 9076.63 ms. Once the tail proves dead, every later
    // request at/above the floor must serve the cached final frame with
    // zero ffmpeg spawns — never re-run the recovery ladder.
    let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
    assert!(
        provider.eos_cached(9076.63).is_none(),
        "unproven tail must decode"
    );
    let last = VideoFrame {
        width: 2,
        height: 2,
        data: vec![7u8; 16],
        pts_ms: 9043.27,
        synthetic: false,
    };
    provider.note_success(&last, 9076.63);
    assert!(
        provider.eos_from_ms.lock().unwrap().is_some(),
        "a dead-zone hold must memoize the terminal floor"
    );
    for t in [9076.63, 9090.0, 9110.0, 9200.0] {
        let held = provider
            .eos_cached(t)
            .expect("proven tail must serve the cached final frame");
        assert_eq!(
            held.pts_ms, 9043.27,
            "the held frame keeps its true timestamp"
        );
        assert_eq!(held.data, vec![7u8; 16]);
    }
    assert!(
        provider.eos_cached(8000.0).is_none(),
        "mid-file requests must still decode normally"
    );
}

#[test]
fn clamped_rung1_hit_is_not_eos_evidence() {
    // A direct-seek hit AT the clamped timestamp is a real frame there,
    // not proof the tail is dead: clamping alone must never arm the floor.
    let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
    let max_ms = provider.last_decodable_ms();
    let frame = VideoFrame {
        width: 2,
        height: 2,
        data: vec![9u8; 16],
        pts_ms: max_ms,
        synthetic: false,
    };
    provider.note_success(&frame, max_ms);
    assert!(
        provider.eos_from_ms.lock().unwrap().is_none(),
        "a real frame at the clamped timestamp proves nothing dead"
    );
    assert!(
        provider.eos_cached(max_ms + 1.0).is_none(),
        "no floor means the next tail request decodes (once), not holds"
    );
}

#[test]
fn eos_floor_folds_to_the_earliest_evidence() {
    let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
    provider.note_eos(9043.27);
    let floor = provider.eos_from_ms.lock().unwrap().expect("floor set");
    assert!((floor - (9043.27 + 1000.0 / 30.0)).abs() < 0.01);
    drop(floor);
    provider.note_eos(9000.0);
    let shrunk = provider.eos_from_ms.lock().unwrap().expect("floor set");
    assert!((shrunk - (9000.0 + 1000.0 / 30.0)).abs() < 0.01);
    drop(shrunk);
    provider.note_eos(9080.0);
    let kept = provider.eos_from_ms.lock().unwrap().expect("floor set");
    assert!(
        (kept - (9000.0 + 1000.0 / 30.0)).abs() < 0.01,
        "floors only shrink, got {kept}"
    );
}

#[test]
fn hold_ladder_reuses_the_earlier_cache_entry() {
    // Sequential tail playback decoded the rescue target moments
    // earlier: the ladder must reuse those bytes, not re-spawn ffmpeg.
    let provider = VideoProvider::from_parts(2, 2, 9110.0, 30.0, PathBuf::from("x.mp4"));
    assert!(
        provider.cache_probe_at_or_before(9043.33).is_none(),
        "empty cache probes nothing"
    );
    let earlier = VideoFrame {
        width: 2,
        height: 2,
        data: vec![5u8; 16],
        pts_ms: 9010.0,
        synthetic: false,
    };
    let rescue = VideoFrame {
        width: 2,
        height: 2,
        data: vec![6u8; 16],
        pts_ms: 9043.27,
        synthetic: false,
    };
    {
        let identity = provider.current_source_identity();
        let mut cache = provider.cache.lock().unwrap();
        cache.insert((identity, 270), earlier);
        cache.insert((identity, 271), rescue);
    }
    let hit = provider
        .cache_probe_at_or_before(9076.63)
        .expect("the rescue target is cached");
    assert_eq!(
        hit.pts_ms, 9043.27,
        "nearest cached frame at/under the retry wins"
    );
    assert!(
        provider.cache_probe_at_or_before(8900.0).is_none(),
        "nothing cached that early"
    );
}

#[cfg(windows)]
#[test]
fn well_known_dirs_include_c_ffmpeg_root() {
    // N13's "located deterministically" contract includes a fixed set of
    // well-known install locations searched after PATH. The always-present
    // `C:/ffmpeg` root (and its `bin`) must be among them regardless of
    // env vars, so a refactor that drops this step regresses the contract
    // and is caught even on a bare CI machine. `C:/ffmpeg` is hardcoded in
    // `well_known_dirs`, so this assertion is environment-independent.
    let dirs = crate::ffmpeg::resolver::well_known_dirs();
    let normalized: Vec<String> = dirs
        .iter()
        .map(|p| p.to_string_lossy().replace('\\', "/").to_lowercase())
        .collect();
    assert!(
        normalized.iter().any(|d| d.contains("c:/ffmpeg")),
        "well-known dirs must search C:/ffmpeg (and its bin): {normalized:?}"
    );
}

/// A command that sleeps ~30s on any platform, without depending on ffmpeg.
#[cfg(windows)]
fn sleep_command() -> StdCommand {
    // `ping -n 30` waits ~29s; `timeout /T` would be the obvious choice
    // but it aborts when stdin is not a console (as in tests/services).
    let mut cmd = StdCommand::new("cmd");
    cmd.arg("/C").arg("ping -n 30 127.0.0.1 > NUL");
    cmd
}

/// A command that sleeps ~30s on any platform, without depending on ffmpeg.
#[cfg(not(windows))]
fn sleep_command() -> StdCommand {
    let mut cmd = StdCommand::new("sleep");
    cmd.arg("30");
    cmd
}

/// A command that exits immediately with success on any platform.
#[cfg(windows)]
fn noop_command() -> StdCommand {
    let mut cmd = StdCommand::new("cmd");
    cmd.arg("/C").arg("exit 0");
    cmd
}

/// A command that exits immediately with success on any platform.
#[cfg(not(windows))]
fn noop_command() -> StdCommand {
    StdCommand::new("true")
}

#[test]
fn bounded_runner_kills_a_hung_child_and_names_the_source() {
    // A hung child must surface as a typed timeout quickly — never hang
    // the caller. The budget here is deliberately tiny so the test stays
    // fast; production uses `FFMPEG_PROBE_TIMEOUT` / `FFMPEG_DECODE_TIMEOUT`.
    let budget = Duration::from_millis(300);
    let path = Path::new("Z:/hung/clip.mp4");
    let t0 = Instant::now();
    let mut cmd = sleep_command();
    let err = run_ffmpeg_bounded(&mut cmd, budget, "probe", path, &|| false)
        .expect_err("a 30s sleep must exceed a 300ms budget");
    let elapsed = t0.elapsed();
    assert!(
        elapsed < Duration::from_secs(10),
        "the runner must return near the budget, took {elapsed:?}"
    );
    let msg = format!("{err:#}");
    assert!(
        msg.contains("timed out") && msg.contains("clip.mp4"),
        "the timeout error must name the op and the source, got: {msg}"
    );
    assert!(
        err.downcast_ref::<FfmpegTimeout>().is_some(),
        "the timeout must be a typed FfmpegTimeout, got: {msg}"
    );
}

#[test]
fn bounded_runner_passes_through_a_fast_child_untouched() {
    // Bounding must not change the success path: exit status and piped
    // stdout/stderr still arrive intact.
    let mut cmd = noop_command();
    let out = run_ffmpeg_bounded(
        &mut cmd,
        Duration::from_secs(10),
        "probe",
        Path::new("x"),
        &|| false,
    )
    .expect("a fast child must succeed");
    assert!(out.status.success());
}

#[test]
fn bounded_runner_aborts_a_slow_child_when_superseded() {
    // A newer transport generation must cut a slow decode short: with the
    // flag set 100 ms into a 30 s child on a 15 s budget, the runner must
    // return the canonical cancel sentinel in ~100 ms — not 15 s — and
    // leave no orphan behind (kill + reap happen before return).
    let cancel = Arc::new(AtomicBool::new(false));
    let setter = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        setter.store(true, Ordering::Release);
    });
    let t0 = Instant::now();
    let mut cmd = sleep_command();
    let err = run_ffmpeg_bounded(
        &mut cmd,
        Duration::from_secs(15),
        "decode",
        Path::new("Z:/superseded/clip.mp4"),
        &|| cancel.load(Ordering::Acquire),
    )
    .expect_err("a superseded run must not succeed");
    let elapsed = t0.elapsed();
    assert!(
        is_preview_cancel_error(&err),
        "must be the canonical cancel sentinel, got: {err:#}"
    );
    assert!(
        elapsed < Duration::from_secs(10),
        "cancel must preempt the 15s budget, took {elapsed:?}"
    );
}

/// The real ffmpeg poll loop must record cancellation and child kill/reap into
/// the thread-local still timeline (Phase 4). Deterministic: a long-lived child
/// is cancelled 200 ms into a 30 s command.
#[test]
fn still_timeline_records_real_child_cancel_and_reap() {
    use crate::still_timeline::{install_timeline, DecodeTimeline};
    let timeline = Arc::new(DecodeTimeline::default());
    let cancel = Arc::new(AtomicBool::new(false));
    let setter = Arc::clone(&cancel);
    let canceller = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        setter.store(true, Ordering::Release);
    });
    // Direct ping (no `cmd /C` grandchild) so kill+reap closes the pipe fast.
    let mut cmd = StdCommand::new("ping");
    cmd.args(["-n", "30", "127.0.0.1"]);
    let _scope = install_timeline(Arc::clone(&timeline));
    let result = run_ffmpeg_bounded(&mut cmd, Duration::from_secs(30), "decode", Path::new("still.mp4"), &|| {
        cancel.load(Ordering::Acquire)
    });
    canceller.join().expect("canceller join");
    assert!(result.is_err(), "cancelled run must not succeed");
    assert!(crate::is_preview_cancel_error(&result.unwrap_err()), "canonical cancel sentinel");
    assert!(timeline.cancel_observed_us() > 0, "poll must observe the flag");
    assert!(timeline.child_terminated_us() > 0, "child kill recorded");
    assert!(timeline.child_reaped_us() > 0, "child reap recorded");
    assert!(timeline.child_reaped_us() >= timeline.cancel_observed_us());
}

/// Flood-child entry point: when `OCTAVIUS_TEST_CHILD_FLOOD` is set this
/// test (running as a re-exec'd child of the collect test below) writes
/// ~8 MiB to stderr interleaved with stdout, far beyond any pipe buffer,
/// then exits 7. Without the env var it returns immediately.
#[test]
fn piped_child_flood_entry() {
    if std::env::var_os("OCTAVIUS_TEST_CHILD_SLEEP").is_some() {
        std::thread::sleep(Duration::from_secs(30));
        std::process::exit(0);
    }
    if std::env::var_os("OCTAVIUS_TEST_CHILD_FLOOD").is_none() {
        return;
    }
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();
    let err_chunk = vec![b'E'; 4096];
    let out_chunk = [b'O'; 64];
    for _ in 0..2000 {
        let _ = err.write_all(&err_chunk);
        let _ = err.flush();
        let _ = out.write_all(&out_chunk);
        let _ = out.flush();
    }
    std::process::exit(7);
}

/// Regression (Increment G): the one-shot audio/image providers read
/// stdout to EOF before touching stderr — a child emitting more than a
/// pipe buffer of stderr deadlocks. The shared collector must drain
/// stderr concurrently, cap retained stdout, drain the remainder to
/// a sink, and still reap + report the child's exit status.
#[test]
fn collect_piped_output_survives_stderr_flood() {
    let exe = std::env::current_exe().expect("test exe path");
    let mut cmd = StdCommand::new(exe);
    cmd.args(["--exact", "tests::piped_child_flood_entry", "--nocapture"])
        .env("OCTAVIUS_TEST_CHILD_FLOOD", "1")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().expect("spawn flood child");

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = crate::ffmpeg::collect_piped_child_output(
            &mut child,
            Vec::new(),
            1024,
            Duration::from_secs(30),
            &|| false,
            "test-collect",
            Path::new("flood"),
        );
        let summary = result.map(|(bytes, status, stderr)| (bytes.len(), status.code(), stderr.len()));
        let _ = tx.send(summary);
    });
    let (out_len, code, err_len) = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("flood child must complete: stderr drained concurrently")
        .expect("collect must succeed");
    assert_eq!(out_len, 1024, "only the capped stdout prefix is retained");
    assert_eq!(code, Some(7), "child exit status is reaped and reported");
    assert!(
        err_len >= 2000 * 4096,
        "stderr fully drained, got {err_len} bytes"
    );
}

/// Happy path: a quiet child still collects exactly as before.
#[test]
fn collect_piped_output_passes_quiet_child_through() {
    let mut cmd = noop_command();
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().expect("spawn noop child");
    let (bytes, status, stderr) = crate::ffmpeg::collect_piped_child_output(
        &mut child,
        Vec::new(),
        1024,
        Duration::from_secs(10),
        &|| false,
        "test-collect",
        Path::new("x"),
    )
    .expect("quiet child collects");
    assert!(status.success());
    assert!(bytes.is_empty());
    assert!(stderr.is_empty());
}

fn spawn_sleep_child() -> std::process::Child {
    let exe = std::env::current_exe().expect("test exe path");
    let mut cmd = StdCommand::new(exe);
    cmd.args(["--exact", "tests::piped_child_flood_entry", "--nocapture"])
        .env("OCTAVIUS_TEST_CHILD_SLEEP", "1")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    cmd.spawn().expect("spawn sleep child")
}

/// Increment G2: a wedged one-shot child must be timed out, killed and
/// reaped near the budget — never hang the caller (the pre-G2 collector
/// had no deadline at all).
#[test]
fn collect_piped_output_times_out_and_kills_child() {
    let mut child = spawn_sleep_child();
    let t0 = Instant::now();
    let err = crate::ffmpeg::collect_piped_child_output(
        &mut child,
        Vec::new(),
        1024,
        Duration::from_millis(300),
        &|| false,
        "audio-decode",
        Path::new("Z:/hung/clip.wav"),
    )
    .expect_err("a 30s sleep must exceed a 300ms budget");
    assert!(
        t0.elapsed() < Duration::from_secs(10),
        "must return near the budget, took {:?}",
        t0.elapsed()
    );
    let msg = format!("{err:#}");
    assert!(
        msg.contains("timed out") && msg.contains("clip.wav"),
        "typed timeout must name op/source, got: {msg}"
    );
    assert!(
        err.downcast_ref::<FfmpegTimeout>().is_some(),
        "timeout must be typed FfmpegTimeout, got: {msg}"
    );
}

/// Increment G2: cancellation must terminate the child promptly (with
/// the canonical cancel sentinel), not merely stop awaiting it.
#[test]
fn collect_piped_output_cancel_kills_child_promptly() {
    let mut child = spawn_sleep_child();
    let cancel = Arc::new(AtomicBool::new(false));
    let setter = Arc::clone(&cancel);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        setter.store(true, Ordering::Release);
    });
    let t0 = Instant::now();
    let err = crate::ffmpeg::collect_piped_child_output(
        &mut child,
        Vec::new(),
        1024,
        Duration::from_secs(30),
        &|| cancel.load(Ordering::Acquire),
        "audio-decode",
        Path::new("Z:/superseded/clip.wav"),
    )
    .expect_err("a superseded collect must not succeed");
    assert!(
        is_preview_cancel_error(&err),
        "must be the canonical cancel sentinel, got: {err:#}"
    );
    assert!(
        t0.elapsed() < Duration::from_secs(10),
        "cancel must preempt the 30s budget, took {:?}",
        t0.elapsed()
    );
}

#[test]
fn probe_with_zero_budget_fails_fast_without_spawning() {
    // A non-positive remaining budget (snapshot deadline already gone)
    // must surface the typed timeout without spawning a child at all.
    let err = probe_video_sync_with_timeout(Path::new("x.mp4"), Duration::ZERO)
        .expect_err("zero budget must fail");
    assert!(
        err.downcast_ref::<FfmpegTimeout>().is_some(),
        "must be the typed timeout, got: {err:#}"
    );
    let opened = VideoProvider::open_blocking_with_timeout(Path::new("x.mp4"), Duration::ZERO);
    assert!(
        opened.is_err(),
        "the blocking open carries the same fast-fail contract"
    );
}

#[test]
fn ffmpeg_timeout_error_display_names_op_budget_and_source() {
    let err = FfmpegTimeout::TimedOut {
        op: "decode",
        timeout: Duration::from_secs(15),
        path: "C:/media/clip.mp4".to_string(),
    };
    let msg = format!("{err}");
    assert!(msg.contains("decode"), "op named: {msg}");
    assert!(msg.contains("15s"), "budget named: {msg}");
    assert!(msg.contains("clip.mp4"), "source named: {msg}");
}

// ── resolve_media_path: one interpretation for every native consumer ──

fn resolve_fixture_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ner-resolve-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn touch(path: &Path) {
    std::fs::write(path, b"x").unwrap();
}

fn asset_url_for(path: &Path) -> String {
    // Byte-for-byte what Tauri's convertFileSrc / nativeFileUrl produce.
    let encoded: String = path
        .to_string_lossy()
        .bytes()
        .map(|b| {
            let c = b as char;
            if c.is_ascii_alphanumeric() || "-_.!~*'()".contains(c) {
                c.to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!("http://asset.localhost/{encoded}")
}

#[test]
fn asset_protocol_url_round_trips_to_its_file() {
    let dir = resolve_fixture_dir("asset-url");
    let file = dir.join("clip.mp4");
    touch(&file);
    let resolved = resolve_media_path(&asset_url_for(&file), None, Path::new("."))
        .expect("asset URL must resolve");
    assert_eq!(
        resolved.canonicalize().unwrap(),
        file.canonicalize().unwrap()
    );
}

#[test]
fn native_path_wins_and_a_dead_one_never_downgrades_to_src() {
    let dir = resolve_fixture_dir("native-path");
    let wav = dir.join("stored.wav");
    touch(&wav);
    // Even with a broken src, the shell's record wins outright.
    let resolved = resolve_media_path(
        "http://asset.localhost/does-not-exist.wav",
        Some(&wav.to_string_lossy()),
        Path::new("Z:/not-the-assets-dir"),
    )
    .expect("nativePath must resolve");
    assert_eq!(
        resolved.canonicalize().unwrap(),
        wav.canonicalize().unwrap()
    );

    // A dead nativePath names a moved/deleted file — honestly None, never
    // a silent downgrade to whatever `src` happens to say.
    assert!(resolve_media_path(
        "other.wav",
        Some("Z:/gone/missing.wav"),
        Path::new("Z:/assets")
    )
    .is_none());
}

#[test]
fn runtime_hash_resolves_with_extension_probing() {
    let dir = resolve_fixture_dir("runtime");
    touch(&dir.join("abc123.png"));
    let resolved = resolve_media_path("runtime://sha256:abc123", None, &dir)
        .expect("content-addressed asset must resolve");
    assert!(resolved.to_string_lossy().ends_with("abc123.png"));
}

#[test]
fn relative_references_resolve_against_the_assets_dir() {
    let dir = resolve_fixture_dir("relative");
    touch(&dir.join("rel.mp4"));
    let resolved = resolve_media_path("rel.mp4", None, &dir).expect("relative ref must resolve");
    assert_eq!(
        resolved.canonicalize().unwrap(),
        dir.join("rel.mp4").canonicalize().unwrap()
    );
}

#[test]
fn basename_rescue_covers_a_mangled_asset_url() {
    let dir = resolve_fixture_dir("basename");
    touch(&dir.join("d99b82c16bf2b468.wav"));
    let resolved = resolve_media_path(
        "http://asset.localhost/some/other/prefix/d99b82c16bf2b468.wav?token=abc",
        None,
        &dir,
    )
    .expect("stored namesake must rescue a mangled URL");
    assert!(resolved.to_string_lossy().ends_with("d99b82c16bf2b468.wav"));
}

#[test]
fn webview_only_and_empty_references_are_unresolvable() {
    let dir = resolve_fixture_dir("unresolvable");
    assert!(resolve_media_path("blob:http://localhost/abc-def", None, &dir).is_none());
    assert!(resolve_media_path("https://example.com/remote.mp4", None, &dir).is_none());
    assert!(resolve_media_path("", None, &dir).is_none());
    assert!(resolve_media_path("definitely/not/here.mp4", None, &dir).is_none());
}
