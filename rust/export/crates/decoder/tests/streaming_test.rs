//! Pixel-correctness oracle tests for `StreamingVideoProvider`.
//!
//! The existing `VideoProvider` (per-frame `ffmpeg -ss` spawn) is the oracle:
//! for every timestamp the streaming frame must match it in dimensions, PTS,
//! and exact pixel bytes. Speed is asserted nowhere here — the 10 s benchmark
//! in the shell measures that; these tests pin correctness (review
//! modification 4: pixel correctness matters more than the speed number).

use ner_decoder::{find_ffmpeg, FrameProvider, StreamingVideoProvider, VideoProvider};
use std::path::PathBuf;

const FPS: f64 = 30.0;
const FRAMES: u64 = 60; // 2 s fixture at 30 fps

/// Deterministic moving-pattern video (`testsrc` carries motion plus a frame
/// counter, so consecutive frames genuinely differ — a static color clip could
/// not tell "correct frame N" from "stuck on frame 0").
fn testsrc_video_path() -> PathBuf {
    let dir = std::env::temp_dir().join("ner_stream_test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("testsrc.mp4");
    if path.is_file() {
        return path;
    }
    let ffmpeg = find_ffmpeg().expect("ffmpeg not found for test video generation");
    let status = std::process::Command::new(&ffmpeg)
        .arg("-y")
        .arg("-f")
        .arg("lavfi")
        .arg("-i")
        .arg("testsrc=s=64x64:d=2:r=30")
        .arg("-c:v")
        .arg("libx264")
        .arg("-pix_fmt")
        .arg("yuv420p")
        .arg(path.to_str().unwrap())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("ffmpeg spawn failed");
    assert!(
        status.success(),
        "ffmpeg could not generate the testsrc fixture"
    );
    path
}

fn open_pair(path: &std::path::Path) -> (StreamingVideoProvider, VideoProvider) {
    let stream = StreamingVideoProvider::open_blocking(path).expect("streaming open");
    let oracle = VideoProvider::open_blocking(path).expect("oracle open");
    assert_eq!(stream.dimensions(), oracle.dimensions());
    (stream, oracle)
}

/// One oracle comparison: dims, PTS (1 ms tolerance for float rounding), and
/// exact pixel bytes. Exact equality is deliberate — same file, same ffmpeg
/// binary, deterministic H.264 decode; anything else means the stream served
/// the wrong frame.
fn assert_same_frame(t: f64, stream: &StreamingVideoProvider, oracle: &VideoProvider) {
    let a = stream
        .get_frame(t)
        .unwrap_or_else(|e| panic!("streaming get_frame({t}) failed: {e:#}"));
    let b = oracle
        .get_frame(t)
        .unwrap_or_else(|e| panic!("oracle get_frame({t}) failed: {e:#}"));
    assert_eq!(
        (a.width, a.height),
        (b.width, b.height),
        "dimensions differ at {t}ms"
    );
    assert!(
        (a.pts_ms - b.pts_ms).abs() < 1.0,
        "PTS differs at {t}ms: stream={} oracle={}",
        a.pts_ms,
        b.pts_ms
    );
    assert_eq!(a.data, b.data, "pixels differ at {t}ms");
}

#[test]
fn streaming_sequential_playback_matches_oracle_and_spawns_once() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    for k in 0..FRAMES {
        assert_same_frame(k as f64 * 1000.0 / FPS, &stream, &oracle);
    }
    assert_eq!(
        stream.stream_restarts(),
        1,
        "sequential playback must use a single child"
    );
}

#[test]
fn streaming_seeks_match_oracle() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    // Forward jump, backward jump, near-end, mid, back to start. Only the
    // backward jumps restart: open@0, back@33.333, back@500 → 3 total. The
    // 1500 ms and 1900 ms requests land inside the 90-frame decode-and-discard
    // window (45 and 56 frames ahead), and the final 0.0 is a memoize-cache
    // hit — none of those touch the child.
    for t in [0.0, 1500.0, 33.333, 1900.0, 500.0, 0.0] {
        assert_same_frame(t, &stream, &oracle);
    }
    assert_eq!(stream.stream_restarts(), 3);
}

#[test]
fn streaming_pause_resume_reuses_the_child() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    for k in 0..10 {
        assert_same_frame(k as f64 * 1000.0 / FPS, &stream, &oracle);
    }
    assert_eq!(stream.stream_restarts(), 1);
    // Pause: no requests at all. The reader parks on backpressure with the
    // resume frames buffered instead of decoding past them.
    for k in 10..20 {
        assert_same_frame(k as f64 * 1000.0 / FPS, &stream, &oracle);
    }
    assert_eq!(
        stream.stream_restarts(),
        1,
        "resume must continue the same child"
    );
}

#[test]
fn streaming_rapid_repeated_seeks_match_oracle() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    // Scrub storm: the stream must keep serving correct frames (restarting as
    // needed) and, above all, must terminate.
    for _ in 0..3 {
        for t in [0.0, 1000.0, 500.0, 1500.0, 250.0, 1750.0, 750.0] {
            assert_same_frame(t, &stream, &oracle);
        }
    }
    assert!(
        stream.stream_restarts() > 1,
        "large jumps must restart the child"
    );
}

#[test]
fn streaming_beginning_and_end_match_oracle() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    // Beginning, near-end (EOF clamp engages in both paths identically), and
    // far past the duration (same clamp).
    for t in [0.0, 1990.0, 5000.0] {
        assert_same_frame(t, &stream, &oracle);
    }
}
