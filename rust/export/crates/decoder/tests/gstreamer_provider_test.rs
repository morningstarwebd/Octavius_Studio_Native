//! Targeted runtime tests for the GStreamer preview provider.
//!
//! Opt-in with `OCTAVIUS_GSTREAMER_TEST=1`: these tests load native GStreamer
//! plugins into the test process and require the installed SDK, so they must
//! not run in the default offline test suite.

use ner_decoder::{FrameProvider, GStreamerVideoProvider};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SDK: &str = r"C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64";
const FFMPEG_BIN: &str = r"D:\Octavius_Studio_Native\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin";
const CLIP: &str = r"D:\Octavius_Studio_Native\verify\parity\media\clip.mp4";
const CLIP663: &str = r"D:\Octavius_Studio_Native\verify\parity\media\clip663.mp4";

fn enabled() -> bool {
    std::env::var("OCTAVIUS_GSTREAMER_TEST")
        .map(|v| v == "1" || v.to_ascii_lowercase() == "true")
        .unwrap_or(false)
}

fn setup_env() {
    let bin = format!("{SDK}\\bin");
    let plugins = format!("{SDK}\\lib\\gstreamer-1.0");
    let scanner = format!("{SDK}\\libexec\\gstreamer-1.0\\gst-plugin-scanner.exe");
    std::env::set_var("GST_PLUGIN_PATH", &plugins);
    std::env::set_var("GST_PLUGIN_SCANNER_1_0", &scanner);
    let path = std::env::var("PATH").unwrap_or_default();
    if !path.contains(&bin) {
        std::env::set_var("PATH", format!("{bin};{path}"));
    }
    std::env::set_var("OCTAVIUS_FFMPEG", format!("{FFMPEG_BIN}\\ffmpeg.exe"));
    std::env::set_var("OCTAVIUS_FFPROBE", format!("{FFMPEG_BIN}\\ffprobe.exe"));
}

fn open() -> GStreamerVideoProvider {
    setup_env();
    GStreamerVideoProvider::open_blocking_with_timeout(
        &PathBuf::from(CLIP),
        Duration::from_secs(10),
    )
    .expect("open test clip with GStreamer provider")
}

fn wait_for_frame(
    provider: &GStreamerVideoProvider,
    consumer: &str,
    target_ms: f64,
    timeout: Duration,
) -> Option<ner_decoder::VideoFrame> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Some(frame) = provider.try_get_frame_for(consumer, target_ms) {
            return Some(frame);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    eprintln!(
        "wait_for_frame timeout consumer={consumer} target={target_ms}: {:?}",
        provider.stream_diagnostics()
    );
    None
}

#[test]
fn opens_reports_source_dimensions_and_decodes_rgba() {
    if !enabled() {
        return;
    }
    let provider = open();
    assert_eq!(provider.dimensions(), (320, 240), "dimensions must be source geometry");
    assert!((provider.duration_ms() - 2000.0).abs() < 100.0);

    provider.prime_for_consumer("clip-a", 500.0);
    let frame = wait_for_frame(&provider, "clip-a", 500.0, Duration::from_secs(10))
        .expect("decoded frame for clip-a at 500 ms");
    assert_eq!((frame.width, frame.height), (320, 240));
    assert_eq!(frame.data.len(), 320 * 240 * 4, "dense RGBA payload contract");
    assert!(!frame.synthetic);
    assert!(
        frame.pts_ms >= 0.0 && frame.pts_ms < 600.0,
        "segment-to-stream-time PTS should be near the requested source time, got {}",
        frame.pts_ms
    );
}

#[test]
fn blocking_get_frame_starts_at_source_zero() {
    if !enabled() {
        return;
    }
    let provider = open();
    let frame = provider
        .get_frame(0.0)
        .expect("blocking decode of first frame");
    assert_eq!(frame.data.len(), 320 * 240 * 4);
    assert!(
        (0.0..=40.0).contains(&frame.pts_ms),
        "no double origin subtraction: first frame must map near source 0 ms (within one frame), got {}",
        frame.pts_ms
    );
}

#[test]
fn two_consumers_keep_independent_positions() {
    if !enabled() {
        return;
    }
    let provider = open();
    provider.prime_for_consumer("clip-a", 1500.0);
    provider.prime_for_consumer("clip-b", 250.0);

    let a = wait_for_frame(&provider, "clip-a", 1500.0, Duration::from_secs(10))
        .expect("clip-a frame at its own position");
    let b = wait_for_frame(&provider, "clip-b", 250.0, Duration::from_secs(10))
        .expect("clip-b frame at its own position");

    assert!(
        (a.pts_ms - 1500.0).abs() < 100.0,
        "clip-a got {} instead of ~1500 ms",
        a.pts_ms
    );
    assert!(
        (b.pts_ms - 250.0).abs() < 100.0,
        "clip-b got {} instead of ~250 ms",
        b.pts_ms
    );
    let diagnostics = provider.stream_diagnostics().expect("stream diagnostics");
    assert_eq!(diagnostics.live_windows, 2);
    assert_eq!(diagnostics.buffer_capacity, 16, "8 frames per consumer window");
}

#[test]
fn runtime_measurements() {
    if !enabled() {
        return;
    }
    let provider = open();
    provider.prime_for_consumer("measure", 0.0);
    let start = Instant::now();
    let mut delivered = 0usize;
    let mut target_ms = 0.0f64;
    while start.elapsed() < Duration::from_secs(2) {
        if let Some(frame) = provider.try_get_frame_for("measure", target_ms) {
            delivered += 1;
            target_ms = frame.pts_ms + 1000.0 / 30.0;
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    let diagnostics = provider.stream_diagnostics().expect("diagnostics");
    eprintln!(
        "MEASURE delivered={delivered} elapsed_ms={} pushed={} consumed={} depth={}/{} high_watermark={} dropped_stale={} deferrals={} restarts={}",
        start.elapsed().as_millis(),
        diagnostics.frames_pushed,
        diagnostics.frames_consumed,
        diagnostics.buffer_depth,
        diagnostics.buffer_capacity,
        diagnostics.buffer_high_watermark,
        diagnostics.dropped_stale,
        diagnostics.capacity_deferrals,
        diagnostics.restarts
    );
    assert!(delivered > 0, "provider must deliver real frames");
}

#[test]
fn first_frame_after_a_long_seek_is_bounded() {
    if !enabled() {
        return;
    }
    setup_env();
    let path = PathBuf::from(CLIP663);
    assert!(path.is_file(), "missing 663s fixture: {}", path.display());
    let provider = GStreamerVideoProvider::open_blocking_with_timeout(&path, Duration::from_secs(10))
        .expect("open 663s clip with GStreamer");
    let target = 31_500.0;
    let t0 = Instant::now();
    provider.prime_for_consumer("seek-a", target);
    let frame = wait_for_frame(&provider, "seek-a", target, Duration::from_secs(20))
        .expect("first frame after a 31.5s seek");
    eprintln!(
        "SEEK_ELAPSED_MS={} first_pts_ms={}",
        t0.elapsed().as_millis(),
        frame.pts_ms
    );
    assert!(
        t0.elapsed() < Duration::from_secs(3),
        "first frame after a seek took {:?}; the program monitor stays stale this long",
        t0.elapsed()
    );
}

#[test]
fn sustained_663s_sweep_reports_real_measurements() {
    if !enabled() {
        return;
    }
    setup_env();
    let path = PathBuf::from(CLIP663);
    assert!(path.is_file(), "missing 663s fixture: {}", path.display());
    let provider = GStreamerVideoProvider::open_blocking_with_timeout(&path, Duration::from_secs(10))
        .expect("open 663s clip with GStreamer");
    let duration = provider.duration_ms();
    let t0 = Instant::now();
    let mut hits = 0u64;
    let mut misses = 0u64;
    let mut max_pts_error = 0.0f64;
    let mut past_duration = 0u64;
    let mut target = 0.0f64;
    while target < duration {
        provider.prime_for_consumer("sweep", target);
        let deadline = Instant::now() + Duration::from_millis(250);
        let mut frame = None;
        while Instant::now() < deadline {
            frame = provider.try_get_frame_for("sweep", target);
            if frame.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        match frame {
            Some(frame) => {
                hits += 1;
                max_pts_error = max_pts_error.max((frame.pts_ms - target).abs());
                if frame.pts_ms > duration + 100.0 {
                    past_duration += 1;
                }
            }
            None => misses += 1,
        }
        target += 1_000.0;
    }
    let diagnostics = provider.stream_diagnostics().expect("sweep diagnostics");
    eprintln!(
        "SWEEP duration_ms={duration:.0} elapsed_ms={} targets={} hits={hits} misses={misses} \
         max_pts_error_ms={max_pts_error:.1} past_duration={past_duration} \
         restarts={} deferrals={} recycled={} dropped_stale={}",
        t0.elapsed().as_millis(),
        hits + misses,
        diagnostics.restarts,
        diagnostics.capacity_deferrals,
        diagnostics.recycled_windows,
        diagnostics.dropped_stale
    );
    assert!(hits * 100 >= (hits + misses) * 90, "less than 90% of sweep targets served");
    assert_eq!(past_duration, 0, "a frame was served past the source duration");
}

#[test]
fn shutdown_is_bounded() {
    if !enabled() {
        return;
    }
    setup_env();
    let start = Instant::now();
    {
        let provider = open();
        provider.prime_for_consumer("clip-a", 100.0);
        let _ = wait_for_frame(&provider, "clip-a", 100.0, Duration::from_secs(3));
    }
    assert!(
        start.elapsed() < Duration::from_secs(8),
        "pipeline shutdown must not block: took {:?}",
        start.elapsed()
    );
}

/// EOS is a hold, not a death: a flushing seek on the SAME pipeline must
/// resume production without recycling the window. This is the lifecycle
/// prerequisite for reusing ended windows instead of reconstructing them.
#[test]
fn an_ended_window_resumes_after_a_seek_without_a_rebuild() {
    if !enabled() {
        return;
    }
    let provider = open();
    provider.prime_for_consumer("resume-a", 1800.0);
    // The first frames after a seek can be keyframe pre-roll; wait until the
    // window has actually served near the end of the clip.
    let mut late = None;
    let mut seen_max = f64::NEG_INFINITY;
    let tail_deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < tail_deadline {
        if let Some(frame) = provider.try_get_frame_for("resume-a", 1800.0) {
            seen_max = seen_max.max(frame.pts_ms);
            if frame.pts_ms > 1600.0 {
                late = Some(frame);
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let late = late.unwrap_or_else(|| {
        panic!(
            "frame near the end of the clip (max pts seen {seen_max}): {:?}",
            provider.stream_diagnostics()
        )
    });
    // Let the 2 s source reach EOS so the reader is parked.
    std::thread::sleep(Duration::from_millis(1200));
    let before = provider.stream_diagnostics().expect("diagnostics before seek");
    // Backwards beyond one frame: ensure_window must seek (revive), not rebuild.
    provider.prime_for_consumer("resume-a", 0.0);
    let first = wait_for_frame(&provider, "resume-a", 0.0, Duration::from_secs(10))
        .expect("frame after resuming an ended window");
    let after = provider.stream_diagnostics().expect("diagnostics after seek");
    assert!(
        first.pts_ms < late.pts_ms && first.pts_ms < 200.0,
        "resumed frame {} must be at the start, after the tail {}",
        first.pts_ms,
        late.pts_ms
    );
    assert_eq!(after.live_windows, 1, "the same window must be reused");
    assert_eq!(
        after.recycled_windows, before.recycled_windows,
        "no window may be destroyed to resume after EOS"
    );
    assert_eq!(after.window_error, "", "resume must not leave a pipeline error");
}
