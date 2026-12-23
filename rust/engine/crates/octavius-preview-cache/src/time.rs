//! Frame/time math for the preview cache.
//!
//! # Authority
//!
//! There is exactly ONE mapping per concern, and the cache never invents a
//! second one:
//!
//! | concern | authority |
//! |---|---|
//! | which frame the transport is showing | `octavius_playback::scene::frame_index_at` (floor) — **production, unchanged** |
//! | frame index → time | `octavius_playback::scene::time_at_frame` — **production, unchanged** |
//! | range coverage (does a chunk cover an interval?) | floor for the start, ceil for the end — **this module** |
//!
//! The repository historically carried several quantizations:
//! `octavius_core::time::ms_to_frames` (round, JS-compatible),
//! `octavius_playback::scene::frame_index_at` (floor) and
//! `FrameKey::at_time` (round until Increment E aligned it to floor;
//! see octavius-playback frame_cache). They are left alone — they are production
//! paths with their own tests — but the cache must not add a third that
//! competes with the transport.
//!
//! **The cache NEVER converts a time to a frame to decide what to DISPLAY.**
//! It consumes the frame index the transport already selected. `floor`/`ceil`
//! exist here ONLY for range coverage, where the question is "does this
//! chunk cover the marked interval", not "which frame is on screen".

use serde::{Deserialize, Serialize};

use crate::error::PlanError;

/// A half-open frame range: `[start_inclusive, end_exclusive)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameRange {
    pub start_inclusive: i64,
    pub end_exclusive: i64,
}

impl FrameRange {
    /// A range with the given bounds.
    pub fn new(start_inclusive: i64, end_exclusive: i64) -> Self {
        Self {
            start_inclusive,
            end_exclusive,
        }
    }

    /// The number of frames in the range (never negative).
    pub fn len(&self) -> i64 {
        (self.end_exclusive - self.start_inclusive).max(0)
    }

    /// True when the range holds no frames.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// True when `frame` falls inside the range.
    pub fn contains(&self, frame: i64) -> bool {
        frame >= self.start_inclusive && frame < self.end_exclusive
    }

    /// True when the two ranges share at least one frame.
    pub fn intersects(&self, other: &FrameRange) -> bool {
        self.start_inclusive < other.end_exclusive && other.start_inclusive < self.end_exclusive
    }

    /// The overlap of two ranges, if any.
    pub fn intersect(&self, other: &FrameRange) -> Option<FrameRange> {
        let start = self.start_inclusive.max(other.start_inclusive);
        let end = self.end_exclusive.min(other.end_exclusive);
        if start < end {
            Some(FrameRange::new(start, end))
        } else {
            None
        }
    }
}

/// The first frame of the chunk that CONTAINS `ms`.
///
/// RANGE COVERAGE ONLY. Never used to decide which frame to display.
pub fn range_start_frame(ms: f64, fps: f64) -> i64 {
    if !ms.is_finite() || fps <= 0.0 {
        return 0;
    }
    ((ms.max(0.0) / 1000.0) * fps).floor() as i64
}

/// The exclusive end of the chunk that CONTAINS `ms`.
///
/// In NLE semantics (Premiere Pro), the Mark Out point includes the frame
/// currently under the playhead. So the exclusive end frame is the frame containing
/// `ms` plus 1 (`floor(frame) + 1`).
pub fn range_end_frame(ms: f64, fps: f64) -> i64 {
    if !ms.is_finite() || fps <= 0.0 {
        return 0;
    }
    (((ms.max(0.0) / 1000.0) * fps).floor() as i64).saturating_add(1)
}

/// The timeline time of a frame.
///
/// Mirrors `octavius_playback::scene::time_at_frame` exactly. The parity
/// test in this module pins the two together — if the live path ever
/// changes, the cache must change with it.
pub fn time_of_frame(frame: i64, fps: f64) -> f64 {
    (frame as f64 / fps.max(1e-6)) * 1000.0
}

/// The number of frames in `chunk_seconds` at `fps`.
///
/// Never hard-coded to 60: at 25 fps a two-second chunk is 50 frames, at
/// 60 fps it is 120.
pub fn chunk_frames_for(chunk_seconds: f64, fps: f64) -> i64 {
    if fps <= 0.0 || !fps.is_finite() {
        return 1;
    }
    ((chunk_seconds * fps).round() as i64).max(1)
}

/// Split a range into contiguous, half-open chunks.
///
/// The final chunk is short when the range does not divide evenly. The
/// range is never padded: a chunk never extends past `end_exclusive`.
pub fn plan_chunks(range: FrameRange, chunk_frames: i64) -> Result<Vec<FrameRange>, PlanError> {
    if range.start_inclusive < 0
        || range.end_exclusive <= range.start_inclusive
        || chunk_frames <= 0
    {
        return Err(PlanError::InvalidRange);
    }
    let mut out = Vec::new();
    let mut start = range.start_inclusive;
    while start < range.end_exclusive {
        let end = start.saturating_add(chunk_frames).min(range.end_exclusive);
        out.push(FrameRange::new(start, end));
        start = end;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_len_and_contains() {
        let r = FrameRange::new(10, 20);
        assert_eq!(r.len(), 10);
        assert!(r.contains(10));
        assert!(r.contains(19));
        assert!(!r.contains(20));
        assert!(!r.contains(9));
    }

    #[test]
    fn range_intersect_is_half_open() {
        let a = FrameRange::new(0, 10);
        let b = FrameRange::new(10, 20);
        assert!(
            !a.intersects(&b),
            "adjacent half-open ranges do not overlap"
        );
        assert_eq!(a.intersect(&b), None);
        assert_eq!(
            a.intersect(&FrameRange::new(5, 15)),
            Some(FrameRange::new(5, 10))
        );
    }

    #[test]
    fn coverage_rounds_outward() {
        // 0 ms at 30 fps is frame 0 -> inclusive coverage up to end of frame 0 (frame 1 exclusive).
        assert_eq!(range_start_frame(0.0, 30.0), 0);
        assert_eq!(range_end_frame(0.0, 30.0), 1);
        // 1000 ms at 30 fps is frame 30 -> inclusive of frame 30 (frame 31 exclusive).
        assert_eq!(range_start_frame(1000.0, 30.0), 30);
        assert_eq!(range_end_frame(1000.0, 30.0), 31);
        // 1010 ms at 30 fps is frame 30.3 — coverage includes frame 30 (frame 31 exclusive).
        assert_eq!(range_start_frame(1010.0, 30.0), 30);
        assert_eq!(range_end_frame(1010.0, 30.0), 31);
    }

    #[test]
    fn chunk_size_is_derived_from_the_rate() {
        assert_eq!(chunk_frames_for(2.0, 23.976), 48);
        assert_eq!(chunk_frames_for(2.0, 24.0), 48);
        assert_eq!(chunk_frames_for(2.0, 25.0), 50);
        assert_eq!(chunk_frames_for(2.0, 29.97), 60);
        assert_eq!(chunk_frames_for(2.0, 30.0), 60);
        assert_eq!(chunk_frames_for(2.0, 50.0), 100);
        assert_eq!(chunk_frames_for(2.0, 59.94), 120);
        assert_eq!(chunk_frames_for(2.0, 60.0), 120);
    }

    #[test]
    fn plan_chunks_covers_the_range_exactly() {
        let chunks = plan_chunks(FrameRange::new(0, 125), 60).unwrap();
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0], FrameRange::new(0, 60));
        assert_eq!(chunks[1], FrameRange::new(60, 120));
        assert_eq!(
            chunks[2],
            FrameRange::new(120, 125),
            "the last chunk is short"
        );
    }

    #[test]
    fn plan_chunks_handles_a_range_shorter_than_one_chunk() {
        let chunks = plan_chunks(FrameRange::new(5, 9), 60).unwrap();
        assert_eq!(chunks, vec![FrameRange::new(5, 9)]);
    }

    #[test]
    fn plan_chunks_handles_an_exact_boundary() {
        let chunks = plan_chunks(FrameRange::new(0, 120), 60).unwrap();
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[1], FrameRange::new(60, 120));
    }

    #[test]
    fn plan_chunks_rejects_invalid_input() {
        assert!(plan_chunks(FrameRange::new(10, 10), 60).is_err());
        assert!(plan_chunks(FrameRange::new(10, 5), 60).is_err());
        assert!(plan_chunks(FrameRange::new(-1, 5), 60).is_err());
        assert!(plan_chunks(FrameRange::new(0, 10), 0).is_err());
    }

    #[test]
    fn plan_chunks_does_not_overflow_at_the_integer_limit() {
        let chunks = plan_chunks(FrameRange::new(i64::MAX - 5, i64::MAX), 60).unwrap();
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].end_exclusive, i64::MAX);
    }

    /// The cache's frame→time mapping must equal the live preview path's.
    /// This is the parity pin between the cache crate and the production
    /// renderer path.
    #[test]
    fn time_of_frame_matches_the_live_preview_path() {
        use octavius_playback::scene::time_at_frame as live_time_at_frame;
        for fps in [23.976, 24.0, 25.0, 29.97, 30.0, 50.0, 59.94, 60.0] {
            for frame in [0i64, 1, 7, 100, 12_345, 1_000_000] {
                let a = time_of_frame(frame, fps);
                let b = live_time_at_frame(frame as u64, fps);
                assert!(
                    (a - b).abs() < 1e-9,
                    "frame {frame} @ {fps} fps: cache {a} != live {b}"
                );
            }
        }
    }
}
