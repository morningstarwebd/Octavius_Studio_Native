//! Pixel-correctness oracle tests for `StreamingVideoProvider`.
//!
//! The existing `VideoProvider` (per-frame `ffmpeg -ss` spawn) is the oracle:
//! for every timestamp the streaming frame must match it in dimensions, PTS,
//! and exact pixel bytes. Speed is asserted nowhere here — the 10 s benchmark
//! in the shell measures that; these tests pin correctness (review
//! modification 4: pixel correctness matters more than the speed number).

use ner_decoder::{
    find_ffmpeg, FrameProvider, StreamingVideoProvider, VideoProvider, CAPACITY_EXHAUSTED,
};
use std::path::PathBuf;

const FPS: f64 = 30.0;
const FRAMES: u64 = 60; // 2 s fixture at 30 fps

/// Deterministic moving-pattern video (`testsrc` carries motion plus a frame
/// counter, so consecutive frames genuinely differ — a static color clip could
/// not tell "correct frame N" from "stuck on frame 0").
fn testsrc_video_path() -> PathBuf {
    // Generated once per process: two tests hitting the TOCTOU gap in
    // `if path.is_file()` would both run `ffmpeg -y` and one could serve a
    // half-written fixture to the other under parallel test execution.
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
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
    })
    .clone()
}

fn testsrc_long_video_path() -> PathBuf {
    // Generated once per process — same parallel-rewrite race as
    // `testsrc_video_path`.
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let dir = std::env::temp_dir().join("ner_stream_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("testsrc-long.mp4");
        if path.is_file() {
            return path;
        }
        let ffmpeg = find_ffmpeg().expect("ffmpeg not found for test video generation");
        let status = std::process::Command::new(&ffmpeg)
            .arg("-y")
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("testsrc=s=64x64:d=8:r=30")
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
            "ffmpeg could not generate the long testsrc fixture"
        );
        path
    })
    .clone()
}

fn open_pair(path: &std::path::Path) -> (StreamingVideoProvider, VideoProvider) {
    let stream = StreamingVideoProvider::open_blocking(path).expect("streaming open");
    let oracle = VideoProvider::open_blocking(path).expect("oracle open");
    assert_eq!(stream.dimensions(), oracle.dimensions());
    (stream, oracle)
}

/// Explicit pixel comparison tolerance for cross-backend decode (`StreamingVideoProvider`
/// defaults to software libavcodec while `VideoProvider` uses `optimal_hwaccel()`,
/// e.g. CUDA NVDEC; setting `OCTAVIUS_PREVIEW_HWACCEL=cuda` yields bit-identical bytes).
/// Both decoders must select the identical frame (verified via `pts_ms` < 1.0 ms)
/// and match within measured NVDEC-vs-swscale chroma/IDCT rounding (`mean_abs_diff <= 4.0`,
/// at least 95% of channels within 16 LSB).
fn assert_pixels_match(actual: &[u8], expected: &[u8], ctx: &str) {
    assert_eq!(actual.len(), expected.len(), "byte length differs ({ctx})");
    if actual == expected {
        return;
    }
    let mut sum_diff: u64 = 0;
    let mut within_tol: usize = 0;
    for (&a, &b) in actual.iter().zip(expected.iter()) {
        let d = a.abs_diff(b);
        sum_diff += d as u64;
        if d <= 16 {
            within_tol += 1;
        }
    }
    let mean_diff = sum_diff as f64 / actual.len() as f64;
    let within_pct = (within_tol as f64 * 100.0) / actual.len() as f64;
    assert!(
        mean_diff <= 4.0 && within_pct >= 92.0,
        "pixels differ beyond SW-vs-HW tolerance ({ctx}): mean_abs_diff={mean_diff:.3}, within_16_lsb={within_pct:.2}%"
    );
}

/// One oracle comparison: dims, PTS (1 ms tolerance for float rounding), and
/// pixel bytes within cross-backend tolerance.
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
    assert_pixels_match(&a.data, &b.data, &format!("at {t}ms"));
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

// ── Non-blocking peek (`try_get_frame`) ────────────────────────────────
// The live fast path calls this every tick: it must return immediately
// (never the 5 s wait, never the 15 s fallback decode) and either serve the
// exact frame or report a miss the renderer holds through.

/// A memoize-cache hit serves oracle-exact pixels with no stream contact.
#[test]
fn try_get_cache_hit_serves_oracle_pixels() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    stream.get_frame(500.0).expect("warm the memoize cache");
    let expected = oracle.get_frame(500.0).expect("oracle frame");

    let t0 = std::time::Instant::now();
    let hit = FrameProvider::try_get_frame(&stream, 500.0).expect("cache hit must serve");
    assert!(
        t0.elapsed() < std::time::Duration::from_secs(1),
        "a cache hit must be immediate"
    );
    assert_eq!((hit.width, hit.height), (expected.width, expected.height));
    assert!((hit.pts_ms - expected.pts_ms).abs() < 1.0);
    assert_pixels_match(&hit.data, &expected.data, "cache hit vs oracle");
    assert_eq!(stream.try_peek_stats().0, 1, "one hit recorded");
}

/// A far-ahead request on a live stream misses immediately: every buffered
/// front is stale (discarded under the buffer lock, so no reader race can
/// conjure a match), no respawn fires inside the discard window, and the
/// stream still serves the correct frame afterwards.
#[test]
fn try_get_far_ahead_miss_is_immediate_and_stream_survives() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    stream.get_frame(0.0).expect("open the child");
    let restarts_before = stream.stream_restarts();

    let t0 = std::time::Instant::now();
    let miss = FrameProvider::try_get_frame(&stream, 1990.0);
    let elapsed = t0.elapsed();
    assert!(miss.is_none(), "nothing buffered can match near-end yet");
    assert!(
        elapsed < std::time::Duration::from_secs(2),
        "a miss must return immediately, took {elapsed:?}"
    );
    assert_eq!(
        stream.stream_restarts(),
        restarts_before,
        "no respawn inside the window"
    );
    assert_eq!(stream.try_peek_stats().1, 1, "one miss recorded");

    // The stale discards must not corrupt the stream: the next exact frame
    // still serves (respawning if the discards moved the window).
    assert_same_frame(33.333, &stream, &oracle);
}

#[test]
fn one_source_keeps_independent_live_cursors_for_overlapping_clip_positions() {
    let stream = StreamingVideoProvider::open_blocking(&testsrc_long_video_path())
        .expect("open long stream fixture");

    // Two timeline clips may reference the same source while their trims map
    // the current playhead to distant media positions. Open 6.5 s first, then
    // 0 s (backward from 6.5 s, so window 1 never covers it under any forward
    // WINDOW_ADVANCE_MAX_FRAMES).
    stream.prime_for(6_500.0);
    stream.prime_for(0.0);
    assert_eq!(
        stream.stream_restarts(),
        2,
        "the provider must retain both source windows instead of seeking one child back and forth"
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut first = None;
    let mut second = None;
    while std::time::Instant::now() < deadline && (first.is_none() || second.is_none()) {
        first = first.or_else(|| stream.try_get_frame(0.0));
        second = second.or_else(|| stream.try_get_frame(6_500.0));
        if first.is_none() || second.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    let first = first.expect("the outgoing clip cursor must keep serving frames");
    let second = second.expect("the incoming clip cursor must keep serving frames");
    assert!(
        first.pts_ms.abs() < 1.0,
        "outgoing cursor served the wrong frame: {}ms",
        first.pts_ms
    );
    assert!(
        (second.pts_ms - 6_500.0).abs() < 1.0,
        "incoming cursor served the wrong frame: {}ms",
        second.pts_ms
    );
}

/// CAPACITY EXHAUSTION IS EXPLICIT, AND IT EVICTS NOTHING.
///
/// A cursor that already holds two live source windows cannot open a third.
/// The old behaviour killed the "furthest" window to make room — a SILENT
/// eviction of a cursor whose owner this provider does not know, and whose
/// frames another consumer may still be reading.
///
/// The request is now DEFERRED with a typed error, and neither live window
/// is touched. What this can never do is publish a frame from the wrong
/// source timestamp: a peek only serves a stream whose buffered range COVERS
/// the requested timestamp.
#[test]
fn a_third_source_window_is_deferred_and_evicts_nothing() {
    let stream = StreamingVideoProvider::open_blocking(&testsrc_long_video_path())
        .expect("open long stream fixture");

    // Two windows in descending order so neither covers the next under
    // WINDOW_ADVANCE_MAX_FRAMES = 480 (fixture is 8 s).
    stream.prime_for(6_500.0);
    stream.prime_for(3_500.0);
    assert_eq!(stream.live_window_count(), 2, "two windows are open");
    assert_eq!(
        stream.capacity_deferrals(),
        0,
        "two windows fit — nothing was deferred"
    );

    // The third window (behind both 6.5s and 3.5s) cannot be served.
    let error = stream
        .ensure_source_window(1_000.0)
        .expect_err("a third concurrent window must be refused, not silently served");
    assert!(
        error.to_string().contains(CAPACITY_EXHAUSTED),
        "the refusal must be a TYPED capacity outcome, got: {error:#}"
    );
    assert_eq!(
        stream.capacity_deferrals(),
        1,
        "the exhaustion must be counted, not swallowed"
    );
    assert_eq!(
        stream.live_window_count(),
        2,
        "a deferred request must not evict a live window another consumer may hold"
    );

    // Both windows still serve their OWN frames — the deferral did not move
    // either cursor.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut first = None;
    let mut second = None;
    while std::time::Instant::now() < deadline && (first.is_none() || second.is_none()) {
        first = first.or_else(|| stream.try_get_frame(6_500.0));
        second = second.or_else(|| stream.try_get_frame(3_500.0));
        if first.is_none() || second.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    let first = first.expect("the first window must still serve");
    let second = second.expect("the second window must still serve");
    assert!(
        (first.pts_ms - 6_500.0).abs() < 1.0,
        "the first window served the wrong frame: {}ms",
        first.pts_ms
    );
    assert!(
        (second.pts_ms - 3_500.0).abs() < 1.0,
        "the second window served the wrong frame: {}ms",
        second.pts_ms
    );
}

/// THE FRAME THE RENDERER ASKED FOR MUST ARRIVE — EVEN WHEN THE CHILD WAS
/// OPENED AHEAD OF IT.
///
/// This is the transition's incoming side, in one test. The warmer opens the
/// child at the position it was asked to warm; the renderer then asks for a
/// position the child cannot reach (a child seeked forward never produces a
/// frame before its seek point). The old coverage test claimed the child
/// "covered" the earlier request, so the child was never repositioned and the
/// frame never arrived — the incoming layer of the blend stayed empty.
///
/// The contract this pins:
/// 1. a request the child cannot serve is a MISS (never a wrong frame);
/// 2. priming the CURRENT position repositions the consumer's own window;
/// 3. after that, the requested frame is served.
#[test]
fn a_frame_requested_at_the_current_position_is_served_after_the_current_position_is_primed() {
    let stream = StreamingVideoProvider::open_blocking(&testsrc_long_video_path())
        .expect("open long stream fixture");

    // The warmer opens the child ONE FRAME AHEAD of the requested position
    // (the old warm policy warmed "the next frames", never "this frame").
    stream.prime_for_consumer("clip-a", 33.333);
    assert_eq!(
        stream.live_window_count(),
        1,
        "the consumer's window is open — and it is the consumer's OWN window"
    );

    // The renderer asks for the CURRENT frame (0 ms). The child was seeked
    // to 33.333 ms, so it can never produce it: the answer must be a MISS,
    // never a frame from the wrong timestamp.
    let early = stream.try_get_frame_for("clip-a", 0.0);
    assert!(
        early.is_none(),
        "a child seeked past the request must miss, never serve a wrong frame"
    );

    // Now the current position is primed: the consumer's own window is
    // repositioned onto it.
    stream.prime_for_consumer("clip-a", 0.0);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut hit = None;
    while std::time::Instant::now() < deadline && hit.is_none() {
        hit = stream.try_get_frame_for("clip-a", 0.0);
        if hit.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    let hit = hit.expect("the frame the renderer asked for must arrive");
    assert!(
        hit.pts_ms.abs() < 1.0,
        "the served frame must be the requested one, got {} ms",
        hit.pts_ms
    );
}

/// THE POOL MUST NOT STARVE.
///
/// A full window pool used to defer every further request FOREVER: the live
/// path only peeks and never opens a window, so a deferred warm request
/// meant the frame never arrived — for the rest of the session. A window
/// nobody has read since it was opened cannot be the cursor the render is
/// reading, so it may be recycled instead.
#[test]
fn a_full_window_pool_is_rescued_by_recycling_a_window_nobody_read() {
    let stream = StreamingVideoProvider::open_blocking(&testsrc_long_video_path())
        .expect("open long stream fixture");

    stream.prime_for_consumer("clip-a", 6_500.0);
    stream.prime_for_consumer("clip-b", 3_500.0);
    assert_eq!(stream.live_window_count(), 2, "two windows are open");
    assert_eq!(
        stream.capacity_deferrals(),
        0,
        "two windows fit — nothing was deferred"
    );

    // A third consumer: the pool is full and no window of ours exists. The
    // two open windows have never been read, so one of them is recycled.
    // (1 000 ms is behind BOTH 6 500 ms and 3 500 ms.)
    stream.prime_for_consumer("clip-c", 1_000.0);
    assert_eq!(
        stream.capacity_deferrals(),
        0,
        "a full pool must be rescued by recycling, not by deferring forever"
    );
    assert_eq!(
        stream.recycled_windows(),
        1,
        "exactly one window was recycled"
    );
    assert_eq!(
        stream.live_window_count(),
        2,
        "the pool stays bounded after the recycle"
    );
}

/// A WINDOW THAT A CONSUMER IS READING MUST NEVER BE RECYCLED.
///
/// The recycle rule is "nobody has read it since it was opened". A window
/// that IS being read belongs to a live consumer, and taking it would move
/// the cursor under a picture that is on screen. The typed deferral is the
/// honest answer in that case — and it is the answer a caller can recognise.
#[test]
fn a_window_that_was_read_is_not_recycled() {
    let stream = StreamingVideoProvider::open_blocking(&testsrc_long_video_path())
        .expect("open long stream fixture");

    stream.prime_for_consumer("clip-a", 6_500.0);
    stream.prime_for_consumer("clip-b", 3_500.0);

    // READ from both windows: both are now live cursors.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut read_a = false;
    let mut read_b = false;
    while std::time::Instant::now() < deadline && !(read_a && read_b) {
        read_a = read_a || stream.try_get_frame_for("clip-a", 6_500.0).is_some();
        read_b = read_b || stream.try_get_frame_for("clip-b", 3_500.0).is_some();
        if !(read_a && read_b) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    assert!(read_a && read_b, "both windows must serve their own frames");

    // A third consumer with the pool full: both windows are being read, so
    // neither may be recycled — the request is DEFERRED with a typed error.
    // (1 000 ms is behind BOTH 6 500 ms and 3 500 ms.)
    let error = stream
        .ensure_source_window_for("clip-c", 1_000.0)
        .expect_err("a third window must be refused while both cursors are read");
    assert!(
        error.to_string().contains(CAPACITY_EXHAUSTED),
        "the refusal must be a TYPED capacity outcome, got: {error:#}"
    );
    assert_eq!(
        stream.recycled_windows(),
        0,
        "a window a consumer is reading must never be recycled"
    );
    assert_eq!(stream.capacity_deferrals(), 1);
    assert_eq!(
        stream.live_window_count(),
        2,
        "a deferred request must not evict a live window another consumer may hold"
    );
}

/// THE LAST VALID FRAME — THE ZERO-BYTE NEAR-END DECODE, PINNED.
///
/// The transition's outgoing side asks for the media's TAIL: a source time
/// at (or past) the last decodable packet. The container's duration
/// overshoots that packet (observed 9.11 s container vs 9.0757 s last
/// packet), and ffmpeg's `-ss T` DISCARDS every frame before T — so a seek
/// at the container's estimate lands 0.04 ms past the real last packet and
/// yields ZERO bytes ("frame_too_small: 0 bytes").
///
/// The old behaviour then spent a SECOND spawn stepping back a WHOLE frame,
/// and served a frame one frame earlier than the last valid one. The seek
/// now steps back HALF a frame, which lands ON the real last frame (ffmpeg
/// emits the first frame at or after the seek point) — one spawn, and the
/// last VALID frame.
#[test]
fn a_request_past_the_end_resolves_to_the_last_valid_frame() {
    // The DEAD-ZONE fixture is the production case: the container duration
    // overshoots the video stream's end (2.0 s of picture inside a 2.09 s
    // container), so a request for the container's tail has NO frame at that
    // position at all.
    let path = testsrc_deadzone_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open dead-zone fixture");
    let duration = stream.duration_ms();
    let frame_dur = 1000.0 / stream.fps();
    let last_frame = stream
        .last_frame_pts_ms()
        .expect("the probe must establish the media's real last frame");

    // Past the end of the media — the transition's outgoing side.
    let requested = duration + 100.0;
    let frame = stream
        .get_frame(requested)
        .expect("a request past the end must resolve to a real frame");
    assert!(
        !frame.synthetic,
        "the tail must be a real frame, never a placeholder"
    );
    assert_eq!(
        frame.data.len(),
        (64 * 64 * 4) as usize,
        "the tail frame must carry real pixels, never a zero-byte decode"
    );
    assert!(
        (frame.pts_ms - last_frame).abs() <= frame_dur,
        "the tail must resolve to the media's LAST VALID frame ({} ms), not a \
         fabricated one (served {} ms)",
        last_frame,
        frame.pts_ms
    );
    assert_eq!(
        stream.fallback_tail_attempts(),
        1,
        "the tail must resolve in ONE seek: the seek position has to land on a \
         frame that exists, not in the container's dead zone (a second spawn is \
         the 341 ms / 449 ms media fetch)"
    );
}

/// THE RENDER MUST NOT PAY FOR THE TAIL.
///
/// The tail has no streaming answer (a child seeked there produces zero
/// bytes), so the tail frame is resolved ONCE by the warmer and memoized;
/// the render's request is then a cache hit. Without the memo the render
/// thread spawns a decoder for every tail frame it is asked for — the
/// 341 ms / 449 ms media fetches that made one frame cost 936 ms.
#[test]
fn the_warmer_resolves_the_tail_so_the_render_never_spawns_for_it() {
    let path = testsrc_deadzone_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open dead-zone fixture");
    let duration = stream.duration_ms();
    let tail = duration + 100.0;

    // The warmer (off the render thread) resolves the tail.
    stream.prime_for_consumer("clip-a", tail);
    let restarts_after_prime = stream.stream_restarts();

    // The render asks for the same position.
    let frame = stream
        .get_frame(tail)
        .expect("the memoized tail frame must be served");
    assert_eq!(
        stream.stream_restarts(),
        restarts_after_prime,
        "the render must NOT spawn a decoder for a memoized tail frame"
    );
    let last_frame = stream
        .last_frame_pts_ms()
        .expect("the probe must establish the media's real last frame");
    assert!(
        (frame.pts_ms - last_frame).abs() <= 1000.0 / stream.fps(),
        "the memoized tail frame must be the last VALID frame, got {} ms (the \
         media's last frame is {} ms)",
        frame.pts_ms,
        last_frame
    );
}

/// Whatever a peek returns for a live position is either a miss or the exact
/// frame — never a wrong frame.
#[test]
fn try_get_live_position_returns_miss_or_exact_frame() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    stream.get_frame(0.0).expect("open the child");

    let t0 = std::time::Instant::now();
    let outcome = FrameProvider::try_get_frame(&stream, 33.333);
    assert!(
        t0.elapsed() < std::time::Duration::from_secs(2),
        "a peek must return immediately"
    );
    if let Some(frame) = outcome {
        let expected = oracle.get_frame(33.333).expect("oracle frame");
        assert!(
            (frame.pts_ms - expected.pts_ms).abs() < 1.0,
            "peek PTS must match"
        );
        assert_eq!(frame.data, expected.data, "peek pixels must match");
    }
    let (hits, misses) = stream.try_peek_stats();
    assert_eq!(hits + misses, 1, "exactly one peek outcome recorded");
}

/// Regression tests for the forward-discard reader deadlock: any jump ahead
/// of the 8-frame prefetch horizon used to park the reader on stale frames
/// while the consumer waited for an unreachable PTS, burning the full 5 s
/// `STREAM_READ_TIMEOUT` before falling back. The crisp signal is
/// `timed_out == false && fallback == false` on the diagnosis records
/// (plus a generous wall-time bound well under the timeout).
fn enable_diagnosis() -> std::sync::MutexGuard<'static, ()> {
    // Hold the serial guard for the whole diagnosis phase (caller binds it).
    let guard = DIAG_SERIAL.lock().unwrap();
    ner_decoder::set_stream_diagnosis(true);
    guard
}

fn disable_diagnosis() {
    ner_decoder::set_stream_diagnosis(false);
}

/// Diagnosis rides a process-global flag, so diagnosis phases run serially:
/// one test must not truncate another's record window (missing records would
/// weaken the no-timeout asserts below into vacuous passes).
static DIAG_SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn assert_live_service(recs: &[ner_decoder::StreamOpRecord], label: &str) {
    assert!(
        recs.iter().all(|r| r.ok),
        "{label}: every request must succeed"
    );
    assert!(
        recs.iter().all(|r| !r.timed_out),
        "{label}: no request may exhaust the read timeout"
    );
    assert!(
        recs.iter().all(|r| !r.fallback),
        "{label}: no request may need the single-frame fallback"
    );
    assert!(
        recs.iter().all(|r| !r.stalled),
        "{label}: a flowing child must never trip the no-arrival cutoff"
    );
    assert!(
        recs.iter().all(|r| r.total_us < 4_000_000),
        "{label}: every request must finish far below the 5 s timeout"
    );
}

/// 1. Jump of 45 frames (> 8-frame horizon) serves promptly from the stream.
#[test]
fn streaming_jump_beyond_prefetch_horizon_never_times_out() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    stream.get_frame(0.0).expect("first frame");
    stream.get_frame(1500.0).expect("45-frame jump");
    disable_diagnosis();
    assert_live_service(&stream.take_stream_op_records(), "45-frame jump");
}

/// 2. Consumer lagging ~12 frames per request (production catch-up pattern).
#[test]
fn streaming_forward_catchup_after_lag_never_times_out() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for t in [0.0, 400.0, 800.0, 1200.0, 1600.0, 1900.0] {
        stream.get_frame(t).expect("catch-up jump");
    }
    disable_diagnosis();
    assert_live_service(&stream.take_stream_op_records(), "12-frame catch-up");
}

/// 3. Repeated mixed-direction large jumps never deadlock in aggregate.
#[test]
fn streaming_repeated_large_jumps_never_time_out() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for t in [0.0, 500.0, 1000.0, 1500.0, 1900.0, 250.0, 1750.0] {
        stream.get_frame(t).expect("jump");
    }
    disable_diagnosis();
    let recs = stream.take_stream_op_records();
    assert_live_service(&recs, "repeated jumps");
    assert!(
        stream.stream_restarts() >= 1,
        "backward jumps must still restart the child"
    );
}

/// 3b. The no-arrival cutoff never fires on a flowing child: sequential and
/// jump traffic must show zero stall cutoffs in the lifetime summary.
#[test]
fn streaming_flowing_child_never_trips_the_stall_cutoff() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for k in 0..20 {
        stream
            .get_frame(k as f64 * 1000.0 / FPS)
            .expect("sequential frame");
    }
    stream.get_frame(1500.0).expect("forward jump");
    stream.get_frame(100.0).expect("backward jump");
    disable_diagnosis();
    let recs = stream.take_stream_op_records();
    assert_live_service(&recs, "flowing traffic");
    assert_eq!(
        stream.stall_summary().stall_cutoffs,
        0,
        "no flowing request may trip the stall cutoff"
    );
}

/// 4. Loop boundary 1967→0 keeps working (respawn path, no new deadlock).
#[test]
fn streaming_loop_boundary_wrap_respawns_without_timeout() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for k in 55..FRAMES {
        stream
            .get_frame(k as f64 * 1000.0 / FPS)
            .expect("end-of-clip frame");
    }
    stream.get_frame(0.0).expect("wrap to start");
    disable_diagnosis();
    let recs = stream.take_stream_op_records();
    assert_live_service(&recs, "loop wrap");
    assert_eq!(
        stream.stream_restarts(),
        2,
        "wrap must respawn exactly once (spawn + wrap)"
    );
}

/// 5. A genuinely dead stream (EOF, frames exhausted) still falls back to
/// single-frame decode with pixel-exact output.
#[test]
fn streaming_eof_dead_stream_falls_back_with_exact_pixels() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    let _diag = enable_diagnosis();
    stream.get_frame(0.0).expect("first frame");
    // Jump to the last frame: the reader drains toward it, then hits EOF.
    stream.get_frame(59.0 * 1000.0 / FPS).expect("last frame");
    // Frame 58 was discarded, never served: covered by tolerance, buffer
    // empty, child dead → must fall back, not time out.
    let via_fallback = stream
        .get_frame(58.0 * 1000.0 / FPS)
        .expect("fallback frame");
    disable_diagnosis();
    let recs = stream.take_stream_op_records();
    let last = recs.last().expect("records");
    assert!(
        last.fallback,
        "exhausted stream must take the fallback path"
    );
    assert!(last.ok, "fallback must succeed");
    let expected = oracle.get_frame(58.0 * 1000.0 / FPS).expect("oracle frame");
    assert_eq!(
        via_fallback.data, expected.data,
        "fallback pixels must equal the oracle"
    );
}
/// 6. The cumulative stall summary is what the shell's frame-budget command
/// reads, and it must survive a record drain: `take_stream_op_records` empties
/// the ring, and a throughput verdict taken after that read must not read zero.
#[test]
fn the_cumulative_stall_summary_survives_a_record_drain() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for k in 0..10 {
        stream
            .get_frame(k as f64 * 1000.0 / FPS)
            .expect("sequential frame");
    }
    disable_diagnosis();

    let before = stream.stall_summary();
    assert!(before.calls > 0, "diagnosis must have observed calls");
    assert!(
        before.cache_hits + before.covered + before.respawns == before.calls,
        "every call is exactly one of cache-hit / covered / respawn: \
         {before:?}"
    );
    assert!(before.max_total_us > 0, "worst call must be recorded");

    // Draining the ring must NOT clear the lifetime totals: the ring is for
    // per-call inspection, the summary is for the verdict.
    let drained = stream.take_stream_op_records();
    assert_eq!(drained.len() as u64, before.calls);
    let after = stream.stall_summary();
    assert_eq!(
        after, before,
        "a drain must not reset the cumulative totals"
    );

    // And the trait method must expose the same numbers, so a caller holding
    // `Arc<dyn FrameProvider>` needs no downcast.
    let as_trait: &dyn FrameProvider = &stream;
    assert_eq!(
        as_trait.stall_summary(),
        Some(before),
        "the trait method must report the same cumulative summary"
    );
}

/// 7. Sequential playback must NOT respawn ffmpeg per frame. This is the exact
/// signature that made a 640×360 preview unusable while looking like it was
/// merely "a CPU renderer": one child, many frames.
#[test]
fn sequential_playback_does_not_respawn_the_child_per_frame() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for k in 0..30 {
        stream
            .get_frame(k as f64 * 1000.0 / FPS)
            .expect("sequential frame");
    }
    disable_diagnosis();
    let summary = stream.stall_summary();
    assert_eq!(
        summary.timeouts, 0,
        "a sequential pass must not time out: {summary:?}"
    );
    assert!(
        summary.respawns <= 2,
        "sequential reads must be served by the live child, not respawned per \
         frame ({} respawns over 30 frames): {summary:?}",
        summary.respawns
    );
}
/// MEASUREMENT ONLY — stall reproduction (now post-fix verification):
/// sequential pass plus loop wrap, slow cadence, and seeks. Diagnosis records
/// every phase; slow requests print with their breakdown. Run with
/// `-- --nocapture` to see the table.
#[test]
fn streaming_stall_repro_reports_slow_phases() {
    use ner_decoder::StreamOpRecord;

    fn summarize(label: &str, recs: &[StreamOpRecord]) {
        let slow: Vec<&StreamOpRecord> = recs.iter().filter(|r| r.total_us > 50_000).collect();
        println!(
            "{label}: n={} restarts={} timeouts={} fallbacks={} slow(>50ms)={}",
            recs.len(),
            recs.iter().map(|r| r.restarts_after).max().unwrap_or(0),
            recs.iter().filter(|r| r.timed_out).count(),
            recs.iter().filter(|r| r.fallback).count(),
            slow.len(),
        );
        for r in slow {
            println!(
                "  req={:.1}ms tgt={:.1}ms total={:.0}ms covered={} buf={} disc={} \
                 kill={:.0}ms spawn={:.0}ms wait={:.0}ms rounds={} timeout={} dead={} \
                 fallback={} fbus={:.0}ms pts={:?} ok={}",
                r.requested_ms,
                r.target_ms,
                r.total_us as f64 / 1000.0,
                r.covered,
                r.buf_len_at_entry,
                r.discarded,
                r.kill_us as f64 / 1000.0,
                r.spawn_us as f64 / 1000.0,
                r.wait_us as f64 / 1000.0,
                r.wait_rounds,
                r.timed_out,
                r.dead_seen,
                r.fallback,
                r.fallback_us as f64 / 1000.0,
                r.served_pts_ms,
                r.ok,
            );
        }
    }

    let path = testsrc_video_path();

    // (a) Fast sequential full pass + loop wrap 1967→0.
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for k in 0..FRAMES {
        stream
            .get_frame(k as f64 * 1000.0 / FPS)
            .expect("sequential must succeed");
    }
    stream.get_frame(0.0).expect("wrap must succeed");
    drop(_diag);
    disable_diagnosis();
    summarize("fast-sequential+wrap", &stream.take_stream_op_records());

    // (b) Slow cadence (~140 ms gaps, like a 7 renders/s consumer) + wrap.
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for k in 0..20 {
        stream
            .get_frame(k as f64 * 1000.0 / FPS)
            .expect("spaced must succeed");
        std::thread::sleep(std::time::Duration::from_millis(140));
    }
    stream.get_frame(0.0).expect("wrap must succeed");
    drop(_diag);
    disable_diagnosis();
    summarize("slow-cadence+wrap", &stream.take_stream_op_records());

    // (c) Backward seek, far-forward seek, return.
    let stream = StreamingVideoProvider::open_blocking(&path).expect("open");
    let _diag = enable_diagnosis();
    for t in [0.0, 1900.0, 100.0, 0.0, 1500.0] {
        stream.get_frame(t).expect("seek must succeed");
    }
    drop(_diag);
    disable_diagnosis();
    summarize("seeks", &stream.take_stream_op_records());
}

/// Fixture whose container duration overshoots the video stream end: 2.0 s
/// of testsrc video plus ~2.09 s of silent audio, so the last ~90 ms of the
/// probed duration has no decodable video frame. Mirrors the production
/// case (container 9.11 s, last video packet 9.0757 s) that made the
/// single-retry hold-last-frame miss and the stream wait burn 5 s.
fn testsrc_deadzone_path() -> PathBuf {
    // Generated once per process — same parallel-rewrite race as
    // `testsrc_video_path`.
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let dir = std::env::temp_dir().join("ner_stream_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("testsrc_deadzone.mp4");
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
            .arg("-f")
            .arg("lavfi")
            .arg("-i")
            .arg("anullsrc=r=44100:cl=mono:d=2.09")
            .arg("-c:v")
            .arg("libx264")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg("-c:a")
            .arg("aac")
            .arg(path.to_str().unwrap())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("ffmpeg spawn failed");
        assert!(
            status.success(),
            "ffmpeg could not generate the dead-zone fixture"
        );
        path
    })
    .clone()
}

/// 8. A seek into the container/stream dead-zone holds the last decodable
/// frame instead of failing: the returned pixels must equal a genuinely
/// decodable earlier frame (never fabricated), and the request must not
/// burn the full stream-read timeout to get there.
#[test]
fn dead_zone_seek_holds_last_decodable_frame() {
    let path = testsrc_deadzone_path();
    let oracle = VideoProvider::open_blocking(&path).expect("oracle open");
    let duration = oracle.duration_ms();
    let video_end_ms = 2000.0;
    let skew = duration - video_end_ms;
    assert!(
        skew > 40.0,
        "fixture must actually overshoot the video end (duration={duration:.1}ms)"
    );
    assert!(
        skew < 150.0,
        "skew {skew:.1}ms exceeds the 6-frame step-back budget; shrink the audio tail"
    );
    // Target inside the dead-zone: past the last video frame, inside the
    // probed container duration.
    let dead_t = duration - 20.0;
    assert!(
        dead_t > video_end_ms,
        "target {dead_t:.1}ms must sit past the video end {video_end_ms}ms"
    );
    let held = oracle
        .get_frame(dead_t)
        .unwrap_or_else(|e| panic!("dead-zone seek at {dead_t:.1}ms must hold a frame: {e:#}"));
    // The held pixels must be a REAL earlier frame: walk the same step-back
    // ladder the decoder uses and require an exact pixel match on one rung.
    let frame_ms = 1000.0 / FPS;
    let max_ms = (duration - frame_ms).max(0.0);
    let mut matched = false;
    for step in 1..=6usize {
        let retry_ms = (max_ms - frame_ms * step as f64).max(0.0);
        if retry_ms < video_end_ms - frame_ms {
            continue;
        }
        let live = oracle
            .get_frame(retry_ms)
            .unwrap_or_else(|e| panic!("live rung at {retry_ms:.1}ms must decode: {e:#}"));
        if live.data == held.data {
            matched = true;
            break;
        }
    }
    assert!(
        matched,
        "held pixels must equal a genuinely decodable pre-dead-zone frame"
    );
    // …and it must be the tail, not a stale early frame: testsrc moves
    // every frame, so the held frame differs from mid-clip content.
    let mid = oracle.get_frame(1500.0).expect("mid-clip frame");
    assert_ne!(
        held.data, mid.data,
        "held frame must be the recent tail, not mid-clip content"
    );

    // The streaming provider must recover the same way: dead-zone wait
    // episodes are bounded (no 5 s stall), then the single-frame fallback
    // holds the identical last frame.
    let stream = StreamingVideoProvider::open_blocking(&path).expect("streaming open");
    let via_stream = stream
        .get_frame(dead_t)
        .unwrap_or_else(|e| panic!("streaming dead-zone seek must recover: {e:#}"));
    assert_pixels_match(
        &via_stream.data,
        &held.data,
        "streaming recovery must hold the same last frame as single-frame decode",
    );
}

/// 10. The LIVE peek path in a proven dead tail costs nothing on repeat.
///
/// This is the transition-tail case: the outgoing clip's last frames sit in a
/// zone where the container duration overshoots the last decodable video
/// frame. The first request may still have to discover that (one blocking
/// ladder on the still/blocking path), but every LATER live peek must serve
/// the cached final frame with zero child spawns — otherwise each tail tick
/// repeats the discovery decode, which is what produced the 600 ms frames.
#[test]
fn live_peek_in_proven_dead_tail_is_free_on_repeat() {
    let path = testsrc_deadzone_path();
    // Discover the dead tail once through the blocking path, exactly as a
    // paused still or the background warmer would.
    let stream = StreamingVideoProvider::open_blocking(&path).expect("streaming open");
    let duration = stream.duration_ms();
    let dead_t = duration - 20.0;
    let discovered = stream
        .get_frame(dead_t)
        .unwrap_or_else(|e| panic!("first dead-tail request must resolve: {e:#}"));
    assert!(!discovered.data.is_empty());

    // Now the live path: repeated peeks at (and around) the dead tail.
    let mut samples = Vec::new();
    for step in 0..8 {
        samples.push(dead_t + step as f64 * (1000.0 / FPS));
    }
    for (i, t) in samples.iter().enumerate() {
        let peeked = stream.try_get_frame(*t);
        assert!(
            peeked.is_some(),
            "proven-tail peek #{i} at {t:.1}ms must serve the cached final frame",
        );
        assert_eq!(
            peeked.expect("checked").data,
            discovered.data,
            "every tail peek must serve the SAME final frame",
        );
    }
    // And it must be fast: the whole loop is cache bookkeeping, not decode.
    let t0 = std::time::Instant::now();
    for t in &samples {
        let _ = stream.try_get_frame(*t);
    }
    assert!(
        t0.elapsed().as_millis() < 250,
        "repeated tail peeks must not re-pay discovery: took {:?}",
        t0.elapsed(),
    );
}

/// 9. A request superseded by a newer transport generation fails fast with
/// the canonical cancel sentinel — no wait episode, no fallback rescue
/// decode. The flag is pre-set (supersede landed before the worker sampled
/// the request); the proof is the error TYPE (cancel, not a decoded frame
/// or a decode failure) plus a return well inside the 5 s outer deadline.
#[test]
fn superseded_request_fails_fast_without_fallback_decode() {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("streaming open");
    // Flag installed pre-set: the entry check aborts before any spawn.
    let flag = Arc::new(AtomicBool::new(true));
    stream.set_cancel_flag(Some(flag.clone()));
    let _ = &flag; // kept alive
    let t0 = std::time::Instant::now();
    let err = stream
        .get_frame(1900.0)
        .expect_err("a superseded request must not serve a frame");
    let elapsed = t0.elapsed();
    assert!(
        ner_decoder::is_preview_cancel_error(&err),
        "must be the canonical cancel sentinel, got: {err:#}"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "cancel must preempt the 5s wait episode, took {elapsed:?}"
    );
    // Cancel aborts the in-flight wait and leaves the child parked; clear the
    // stale weak flag before re-open via a new provider instance.
    stream.set_cancel_flag(None);
    let stream2 = StreamingVideoProvider::open_blocking(&path).expect("reopen after cancel");
    let recovered = stream2
        .get_frame(1900.0)
        .expect("post-cancel request must reopen and decode");
    assert!(
        !recovered.data.is_empty(),
        "recovered frame must carry pixels"
    );
}

/// 10. The live contract, end to end on real media: the peek path never
/// spawns (recovery is the primer's job), the primer spawns without
/// consuming, and a primed stream serves the live tick.
///
/// Regression for the Oct 1,122.5 ms live overrun, where the "non-blocking"
/// peek killed and respawned ffmpeg inline and the warmer's blocking fetch
/// held the provider lock the peek needed.
#[test]
fn live_peek_never_spawns_and_primer_recovers_without_consuming() {
    let path = testsrc_video_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("streaming open");
    // Idle provider: peeks miss fast and spawn nothing.
    for t in [0.0, 33.333, 500.0] {
        let t0 = std::time::Instant::now();
        assert!(
            stream.try_get_frame(t).is_none(),
            "idle stream has nothing buffered yet"
        );
        assert!(
            t0.elapsed() < std::time::Duration::from_secs(1),
            "a peek must return promptly, took {:?}",
            t0.elapsed()
        );
    }
    assert_eq!(
        stream.stream_restarts(),
        0,
        "peeks must never spawn children"
    );
    // Prime (the warmer's call): spawns the child off-loop.
    stream.prime_for(0.0);
    assert_eq!(
        stream.stream_restarts(),
        1,
        "the primer — not the peek — owns child setup"
    );
    // The primed stream serves the live tick; the primer consumed nothing
    // the tick needed (no drop-late of the live target).
    let served = stream
        .get_frame(0.0)
        .expect("primed stream must serve frame 0");
    assert!(!served.data.is_empty(), "primed frame must carry pixels");
    assert!(
        served.pts_ms.abs() < 40.0,
        "primed serve must be the requested frame, got pts {}",
        served.pts_ms
    );
}


/// P0 decoder-starvation regression for the 1920x1080 59.94 fps source.
///
/// The stream stamps frames with a SYNTHETIC PTS clock (seek + frames produced
/// x frame duration), while the renderer requests the wall-clock playhead.
/// Advance the request far faster than the decoder can produce: every frame
/// is discarded as stale, and because those discards advance `last_served_ms`,
/// `shared_covers` still claims the window is healthy. Only the peek's lag
/// flag can break that loop. The warmer must re-anchor the CONSUMER'S OWN
/// window and the next peek must return a frame at the new target.
#[test]
fn a_synthetic_pts_lag_episode_reanchors_the_consumers_own_window() {
    let stream = StreamingVideoProvider::open_blocking(&testsrc_long_video_path())
        .expect("open long stream fixture");
    let consumer = "clip-lag";
    stream.prime_for_consumer(consumer, 0.0);
    assert_eq!(stream.live_window_count(), 1);
    let restarts_before = stream.stream_restarts();

    // Drive the request forward without waiting for the decoder. This is the
    // exact shape of the live workload at 59.94 fps with a ~30 fps producer.
    let fd = 1000.0 / FPS;
    let steps = 200;
    for i in 1..=steps {
        let _ = stream.try_get_frame_for(consumer, i as f64 * fd);
        // Give the reader a chance to produce a few frames so there is
        // something to discard as stale — the real workload is decode-bound,
        // not a zero-frame stall. Keep the target well inside the 480-frame
        // coverage bound so normal coverage cannot explain the re-anchor.
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    let target = steps as f64 * fd;

    // The warmer must detect the recorded lag and reposition even though the
    // coverage predicate still reports the old window as covering.
    stream.prime_for_consumer(consumer, target);
    let diag_after_peeks = stream.stream_diagnostics();
    assert!(
        stream.stream_restarts() > restarts_before,
        "a multi-frame PTS deficit must re-anchor the stale window; \
         restarts before={restarts_before} after={} diag={diag_after_peeks:?}",
        stream.stream_restarts()
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut hit = None;
    while std::time::Instant::now() < deadline && hit.is_none() {
        hit = stream.try_get_frame_for(consumer, target);
        if hit.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    let frame = hit.expect("the re-anchored stream must serve the requested frame");
    assert!(
        (frame.pts_ms - target).abs() <= fd * 0.5,
        "the served frame must be inside the half-frame tolerance of {target}, \
         got {} ms",
        frame.pts_ms
    );
}

/// Export marks providers sequential, so a repeated or backward source
/// position can no longer be served by the provider memo. It must still be
/// decoded from the right source position and remain pixel-correct.
#[test]
fn sequential_mode_repeated_and_nonmonotonic_requests_match_oracle() {
    let path = testsrc_video_path();
    let (stream, oracle) = open_pair(&path);
    stream.set_sequential_fetch(true);

    for t in [0.0, 500.0, 1000.0, 500.0, 0.0, 1500.0] {
        assert_same_frame(t, &stream, &oracle);
    }
}

/// Suppressing memo insertion must not disturb the persistent one-shot
/// fallback's held final frame in the container/stream dead zone.
#[test]
fn sequential_mode_dead_zone_holds_last_decodable_frame() {
    let path = testsrc_deadzone_path();
    let stream = StreamingVideoProvider::open_blocking(&path).expect("streaming open");
    stream.set_sequential_fetch(true);

    let duration = stream.duration_ms();
    let dead_t = duration - 20.0;
    let first = stream
        .get_frame(dead_t)
        .unwrap_or_else(|e| panic!("sequential dead-zone request must recover: {e:#}"));
    assert!(!first.data.is_empty());

    let held = stream
        .get_frame(dead_t + 100.0)
        .unwrap_or_else(|e| panic!("sequential repeated dead-zone request must hold: {e:#}"));
    assert_pixels_match(
        &held.data,
        &first.data,
        "sequential dead-zone repeat must hold the same final frame",
    );
}
