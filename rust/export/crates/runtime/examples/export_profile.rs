//! Reproducible export baseline harness.
//!
//! Runs the REAL `run_export_job` pipeline over a fixed synthetic timeline and
//! reports wall time plus the opt-in stage aggregates from `ner_runtime::profile`.
//! It never fabricates a measurement: every number printed comes from an
//! observed run or an observed system query.
//!
//! ```text
//! cargo run --release --manifest-path rust/export/Cargo.toml \
//!   -p ner-runtime --example export_profile
//! ```
//!
//! Environment overrides: `OCTAVIUS_PROFILE_W/H/FPS/FRAMES/RUNS`,
//! `OCTAVIUS_PROFILE_OUT`, `OCTAVIUS_EXPORT_PROFILE=1` (stage timers).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ner_protocol::export_config::ExportConfiguration;
use ner_protocol::messages::{
    AudioCodec, ColorRange, Container, ExportSettings, Quality, VideoCodec,
};
use ner_protocol::snapshot::{
    Effect, ExportClip, ExportSnapshot, ExportTrack, ExportTransition, GlobalGrading, TimeRange,
    Transform, SNAPSHOT_VERSION,
};
use ner_snapshot::ProjectState;
use tokio_util::sync::CancellationToken;

use ner_runtime::{profile, run_export_job, NullSink, PipelineInput};

fn env_u32(key: &str, default: u32) -> u32 {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn command_text(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn environment_record(ffmpeg: &str) -> String {
    let cpu = command_text("powershell", &["-NoProfile", "-Command", "(Get-CimInstance Win32_Processor).Name"])
        .unwrap_or_else(|| "unknown".into());
    let gpu = command_text("powershell", &["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name"])
        .unwrap_or_else(|| "unknown".into());
    let ram = command_text("powershell", &["-NoProfile", "-Command", "[math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB,1)"])
        .unwrap_or_else(|| "unknown".into());
    let os = command_text("powershell", &["-NoProfile", "-Command", "(Get-CimInstance Win32_OperatingSystem).Caption"])
        .unwrap_or_else(|| "unknown".into());
    let ffmpeg_version = command_text(ffmpeg, &["-version"])
        .and_then(|s| s.lines().next().map(str::to_string))
        .unwrap_or_else(|| "unknown".into());
    let ffmpeg_build = command_text(ffmpeg, &["-hide_banner", "-buildconf"])
        .unwrap_or_else(|| "unknown".into());
    let ffmpeg_build = ffmpeg_build.lines().take(12).collect::<Vec<_>>().join(" ");
    format!(
        "CPU: {cpu}\nlogical cores: {}\nRAM GB: {ram}\nGPU: {gpu}\nOS: {os}\n\
         rustc: {}\nffmpeg: {ffmpeg_version}\nffmpeg build: {ffmpeg_build}\n\
         pinned ffmpeg hash: {}\ngit commit: {}",
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0),
        command_text("rustc", &["--version"]).unwrap_or_else(|| "unknown".into()),
        ner_decoder::PINNED_FFMPEG_HASH,
        command_text("git", &["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".into()),
    )
}

/// Sampled process working set. This is a harness-only approximation: it asks
/// the OS once per second instead of adding unsafe FFI to the export runtime.
/// It is labelled "sampled" in every report and is never used for correctness.
/// One sample of the current process working set, used as the baseline before
/// each export so growth can be separated from allocator high-water retention.
fn sampled_working_set_mb() -> f64 {
    let expression = format!("(Get-Process -Id {}).WorkingSet64", std::process::id());
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &expression])
        .output()
        .ok()
        .and_then(|out| {
            if out.status.success() {
                String::from_utf8_lossy(&out.stdout).trim().parse::<u64>().ok()
            } else {
                None
            }
        })
        .map(|bytes| bytes as f64 / (1024.0 * 1024.0))
        .unwrap_or(0.0)
}

fn spawn_memory_sampler(
    pid: u32,
) -> (Arc<AtomicBool>, Arc<AtomicU64>, std::thread::JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let peak = Arc::new(AtomicU64::new(0));
    let (stop_thread, peak_thread) = (Arc::clone(&stop), Arc::clone(&peak));
    let handle = std::thread::Builder::new()
        .name("export-profile-memory".into())
        .spawn(move || {
            let expression = format!("(Get-Process -Id {pid}).WorkingSet64");
            while !stop_thread.load(Ordering::Relaxed) {
                if let Ok(out) = Command::new("powershell")
                    .args(["-NoProfile", "-Command", &expression])
                    .output()
                {
                    if out.status.success() {
                        let bytes = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>();
                        if let Ok(bytes) = bytes {
                            peak_thread.fetch_max(bytes, Ordering::Relaxed);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(1000));
            }
        })
        .expect("spawn memory sampler");
    (stop, peak, handle)
}

fn run_tool(program: &str, args: &[&str]) {
    let status = Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("fixture tool must be runnable");
    assert!(status.success(), "fixture command failed: {args:?}");
}

fn identity() -> Transform {
    Transform {
        x: 0.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, rotate: 0.0, opacity: 1.0,
        flip_x: false, flip_y: false, anchor_x: 0.5, anchor_y: 0.5,
    }
}

fn media_clip(id: &str, path: &Path) -> ExportClip {
    let mut details = HashMap::new();
    details.insert("src".into(), serde_json::Value::String(path.to_string_lossy().into_owned()));
    ExportClip {
        id: id.into(), name: id.into(), clip_type: id.into(), track_id: "v1".into(),
        display: TimeRange { from: 0.0, to: 100_000.0 },
        trim: TimeRange { from: 0.0, to: 100_000.0 },
        transform: identity(), details, applied_effects: vec![], keyframe_ids: vec![],
        source_fps: None, source_duration: None, is_merged: Some(false), merged_clip_data: None,
    }
}

/// Multilayer qualification timeline (OCTAVIUS_PROFILE_MULTILAYER=1):
/// two overlapping video clips with a fade transition on V1, a scaled
/// 10-bit FFV1 overlay clip on V2, a brightness effect on the outgoing
/// clip, global grading, and an audio clip on A1 — the same feature mix
/// the editor export gate requires, driven through the real pipeline.
fn multilayer_timeline(
    w: u32,
    h: u32,
    fps: u32,
    frames: u32,
    video8: &Path,
    video10: &Path,
    audio: &Path,
) -> ExportSnapshot {
    let duration_ms = f64::from(frames) / f64::from(fps) * 1000.0;
    let clip = |id: &str,
                track: &str,
                path: &Path,
                display: TimeRange,
                trim_from: f64,
                transform: Transform,
                effects: Vec<Effect>|
     -> ExportClip {
        let mut details = HashMap::new();
        details.insert(
            "src".into(),
            serde_json::Value::String(path.to_string_lossy().into_owned()),
        );
        let len = display.to - display.from;
        ExportClip {
            id: id.into(),
            name: id.into(),
            clip_type: if track == "a1" { "audio".into() } else { "video".into() },
            track_id: track.into(),
            display,
            trim: TimeRange { from: trim_from, to: trim_from + 2.0 * len },
            transform,
            details,
            applied_effects: effects,
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        }
    };
    let t = identity();
    let mut overlay_t = identity();
    overlay_t.scale_x = 0.5;
    overlay_t.scale_y = 0.5;
    overlay_t.x = 0.25;
    overlay_t.y = 0.25;
    let brightness = |v: f64| {
        let mut p = HashMap::new();
        p.insert("brightness".into(), serde_json::json!(v));
        Effect { id: "adj-brightness".into(), kind: "brightness".into(), params: p, enabled: true }
    };
    let track = |id: &str, ty: &str, order: u32, clips: Vec<&str>| ExportTrack {
        id: id.into(),
        track_type: ty.into(),
        group: String::new(),
        name: id.into(),
        order,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: clips.into_iter().map(str::to_string).collect(),
        format: None,
        solo: false,
        effects: vec![],
    };
    ExportSnapshot {
        version: SNAPSHOT_VERSION,
        evaluator_version: 2,
        scene_revision: 1,
        id: "profile-multilayer".into(),
        name: "profile-multilayer".into(),
        fps: f64::from(fps),
        width: w,
        height: h,
        duration_ms,
        start_frame: 0,
        end_frame: frames,
        total_frames: frames,
        background: Default::default(),
        tracks: vec![
            track("v1", "video", 0, vec!["out", "inc"]),
            track("v2", "video", 1, vec!["overlay"]),
            track("a1", "audio", 2, vec!["tone"]),
        ],
        clips: vec![
            clip(
                "out",
                "v1",
                video8,
                TimeRange { from: 0.0, to: duration_ms * 2.0 / 3.0 },
                500.0,
                t.clone(),
                vec![brightness(150.0)],
            ),
            clip(
                "inc",
                "v1",
                video8,
                TimeRange { from: duration_ms * 2.0 / 3.0 - 160.0, to: duration_ms },
                500.0,
                t.clone(),
                vec![],
            ),
            clip(
                "overlay",
                "v2",
                video10,
                TimeRange { from: duration_ms / 6.0, to: duration_ms * 5.0 / 6.0 },
                0.0,
                overlay_t,
                vec![],
            ),
            clip(
                "tone",
                "a1",
                audio,
                TimeRange { from: 0.0, to: duration_ms },
                0.0,
                t,
                vec![],
            ),
        ],
        transitions: vec![ExportTransition {
            id: "tr".into(),
            kind: "fade".into(),
            outgoing_clip_id: "out".into(),
            incoming_clip_id: Some("inc".into()),
            duration_ms: 160.0,
            alignment: "center".into(),
            easing: "linear".into(),
            params: HashMap::new(),
            resolved_controls: HashMap::new(),
            family: String::new(),
            shader: String::new(),
            reverse: false,
            placement: Some("BETWEEN".into()),
        }],
        keyframes_by_clip: Default::default(),
        fonts: vec![],
        global_grading: GlobalGrading {
            enabled: true,
            params: [("exposure".to_string(), serde_json::json!(1.1))].into_iter().collect(),
        },
        master_volume: 1.0,
        pixel_aspect: None,
    }
}

fn timeline(w: u32, h: u32, fps: u32, frames: u32, video: &Path, audio: &Path) -> ExportSnapshot {
    ExportSnapshot {
        version: SNAPSHOT_VERSION, evaluator_version: 2, scene_revision: 1,
        id: "profile-baseline".into(), name: "profile-baseline".into(),
        fps: f64::from(fps), width: w, height: h,
        duration_ms: f64::from(frames) / f64::from(fps) * 1000.0,
        start_frame: 0, end_frame: frames, total_frames: frames,
        background: Default::default(),
        tracks: vec![ExportTrack {
            id: "v1".into(), track_type: "video".into(), group: String::new(), name: "V1".into(),
            order: 0, locked: false, muted: false, hidden: false,
            clip_ids: vec!["video".into(), "audio".into()], format: None, solo: false, effects: vec![],
        }],
        clips: vec![media_clip("video", video), media_clip("audio", audio)],
        transitions: vec![], keyframes_by_clip: Default::default(), fonts: vec![],
        global_grading: Default::default(), master_volume: 1.0,
        pixel_aspect: None,
    }
}

#[tokio::main]
async fn main() {
    let w = env_u32("OCTAVIUS_PROFILE_W", 1920);
    let h = env_u32("OCTAVIUS_PROFILE_H", 1080);
    let fps = env_u32("OCTAVIUS_PROFILE_FPS", 30);
    let frames = env_u32("OCTAVIUS_PROFILE_FRAMES", 300);
    let runs = env_u32("OCTAVIUS_PROFILE_RUNS", 5).max(1);
    let work = PathBuf::from(std::env::var("OCTAVIUS_PROFILE_OUT")
        .unwrap_or_else(|_| std::env::temp_dir().join("octavius-export-profile").to_string_lossy().into_owned()));
    std::fs::create_dir_all(&work).expect("create profile work dir");

    let ffmpeg = ner_decoder::find_ffmpeg().expect("pinned ffmpeg required");
    let ffprobe = ner_decoder::find_ffprobe().expect("pinned ffprobe required");
    let video = work.join("source.mp4");
    let audio = work.join("source.wav");
    let seconds = frames as f64 / fps as f64;
    let size = format!("{w}x{h}");
    let rate = fps.to_string();
    let secs = format!("{seconds:.6}");
    if !video.is_file() {
        run_tool(&ffmpeg, &["-y", "-f", "lavfi", "-i", &format!("testsrc2=size={size}:rate={rate}"),
            "-t", &secs, "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
            &video.to_string_lossy()]);
    }
    if !audio.is_file() {
        run_tool(&ffmpeg, &["-y", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000",
            "-t", &secs, "-c:a", "pcm_s16le", &audio.to_string_lossy()]);
    }
    let multilayer = std::env::var("OCTAVIUS_PROFILE_MULTILAYER").is_ok_and(|v| v == "1");
    let video10 = work.join("source10.mkv");
    if multilayer && !video10.is_file() {
        run_tool(&ffmpeg, &["-y", "-f", "lavfi", "-i", &format!("testsrc2=size={size}:rate={rate}"),
            "-t", &secs, "-c:v", "ffv1", "-pix_fmt", "yuv420p10le",
            &video10.to_string_lossy()]);
    }

    // Wave 2C qualification: the same workload can be exported under either
    // rendering profile so baseline and FP16 numbers come from one harness.
    // `rgba8_fast` (the default) keeps the historical behaviour.
    let rendering_profile = match std::env::var("OCTAVIUS_PROFILE_RENDERING").as_deref() {
        Ok("rgba16_float_quality") | Ok("fp16") => {
            ner_protocol::rendering_profile::RenderingProfile::Rgba16FloatQuality
        }
        _ => ner_protocol::rendering_profile::RenderingProfile::Rgba8Fast,
    };

    let config = ExportConfiguration::from_settings(
        &ExportSettings {
            width: w, height: h, fps, fps_num: 0, fps_den: 0, codec: VideoCodec::H264, container: Container::Mp4,
            quality: Quality::High, color_range: ColorRange::Full, audio: AudioCodec::Aac,
            rendering_profile,
        },
        w, h,
    );
    config.validate().expect("profile config must be valid");

    println!("=== ENVIRONMENT ===\n{}", environment_record(&ffmpeg));
    println!("=== CONFIG ===\n{}", serde_json::to_string_pretty(&config).unwrap());
    println!("=== WORKLOAD === {w}x{h} @ {fps}fps, {frames} frames, H.264/AAC/MP4, {runs} runs");

    let mut walls = Vec::new();
    for run in 0..runs {
        let out = work.join(format!("out-{run}.mp4"));
        let snap = if multilayer {
            // Diagnostic split (OCTAVIUS_PROFILE_OVERLAY8=1): overlay from the
            // 8-bit source isolates the 10-bit decode+convert cost.
            let overlay_src = if std::env::var("OCTAVIUS_PROFILE_OVERLAY8").is_ok_and(|v| v == "1") {
                &video
            } else {
                &video10
            };
            multilayer_timeline(w, h, fps, frames, &video, overlay_src, &audio)
        } else {
            timeline(w, h, fps, frames, &video, &audio)
        };
        let state = ProjectState::from_snapshot(snap.clone()).expect("snapshot must convert");
        let input = PipelineInput {
            job_id: format!("profile-{run}"), snapshot: snap, state, settings: config.to_settings(),
            config: Some(config.clone()), assets_dir: work.clone(), output_path: out.clone(),
            diagnostic: false, matte_provider: None,
        };
        let settle_ms: u64 = std::env::var("OCTAVIUS_PROFILE_SETTLE_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if settle_ms > 0 {
            std::thread::sleep(Duration::from_millis(settle_ms));
        }
        println!("  baseline_working_set={:.1} MB", sampled_working_set_mb());
        profile::reset();
        let (stop_sampler, peak_memory, sampler) = spawn_memory_sampler(std::process::id());
        let started = Instant::now();
        let result = run_export_job(input, &NullSink, &CancellationToken::new()).await;
        let wall = started.elapsed().as_secs_f64() * 1000.0;
        stop_sampler.store(true, Ordering::Relaxed);
        let _ = sampler.join();
        println!(
            "  sampled_peak_working_set={:.1} MB",
            peak_memory.load(Ordering::Relaxed) as f64 / (1024.0 * 1024.0)
        );
        match result {
            Ok(summary) => {
                let bytes = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                println!("RUN {run}: {wall:.1} ms, {} bytes, summary={summary:?}", bytes);
                walls.push(wall);
                for s in profile::snapshot() {
                    println!(
                        "  {:<24} calls={:<5} total={:>9.1}ms min={:>7.2}ms avg={:>8.2}ms max={:>8.2}ms",
                        s.stage, s.calls, s.total_ms, s.min_ms, s.avg_ms, s.max_ms
                    );
                }
                for c in profile::counter_snapshot() {
                    println!("  counter {:<28} {}", c.name, c.value);
                }
            }
            Err(e) => println!("RUN {run}: FAILED after {wall:.1} ms: {e}"),
        }
    }

    if !walls.is_empty() {
        walls.sort_by(|a, b| a.total_cmp(b));
        // Nearest-rank percentiles. The old `(n-1)*95/100` index produced a
        // p95 BELOW p50 for n=2, which is impossible and was a real bug.
        let rank = |percent: usize| {
            let n = walls.len();
            let index = (percent * n).div_ceil(100).saturating_sub(1).min(n - 1);
            walls[index]
        };
        let p50 = rank(50);
        let p95 = rank(95);
        println!(
            "=== WALL min={:.1}ms p50={p50:.1}ms p95={p95:.1}ms max={:.1}ms (n={}) ===",
            walls[0],
            walls[walls.len() - 1],
            walls.len()
        );
        let probe = Command::new(&ffprobe).args(["-v", "error", "-show_entries",
            "stream=codec_name,width,height,r_frame_rate", "-of", "json",
            &work.join("out-0.mp4").to_string_lossy()]).output().ok();
        if let Some(p) = probe {
            println!("=== PROBE ===\n{}", String::from_utf8_lossy(&p.stdout));
        }
    }
    println!("work dir: {}", work.display());
}
