//! Time utilities — port of `engine/clip-time.ts` + `engine/time-scale.ts`.
//!
//! TS sources:
//! - `video-editor/src/features/editor/engine/clip-time.ts`
//! - `video-editor/src/features/editor/engine/time-scale.ts`
//! Timecode format `MM:SS:mmm|F:N` is owned by N4 (timeline ruler).

/// JS `Math.round` semantics: half-up, ties toward +Infinity.
///
/// This differs from Rust's `f64::round` (half-away-from-zero) for negative
/// values, e.g. `Math.round(-0.5) === -0` while `(-0.5f64).round() == -1.0`.
/// Every place the frozen TypeScript calls `Math.round` must use this.
pub fn js_round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    (x + 0.5).floor()
}

/// Frames → milliseconds at given fps. Mirrors TS frame math.
pub fn frames_to_ms(frames: f64, fps: f64) -> f64 {
    if fps <= 0.0 {
        return 0.0;
    }
    frames / fps * 1000.0
}

/// Milliseconds → frames at given fps.
///
/// Mirrors `time-scale.ts::msToFrame` (line 73), which is
/// `Math.floor((ms / 1000) * fps + 0.5)` — i.e. `Math.round` on the raw
/// frame count. Using a bare `ms / 1000.0 * fps` would leave a fractional
/// frame and shift razor/trim boundaries by up to one frame.
pub fn ms_to_frames(ms: f64, fps: f64) -> f64 {
    js_round(ms / 1000.0 * fps)
}

/// Raw (un-rounded) milliseconds → frames. Kept separate so callers that
/// genuinely want the continuous value can opt in explicitly.
pub fn ms_to_frames_raw(ms: f64, fps: f64) -> f64 {
    ms / 1000.0 * fps
}

/// `engine/clip-time.ts::getClipLocalTimeMs` (lines 39-44).
///
/// Clip-local time is the ONLY valid timestamp domain for keyframes:
/// `max(0, timelineMs - clipStartMs)`. Negative results are clamped to 0
/// because a playhead before the clip start must not produce a negative
/// keyframe time.
pub fn clip_local_time_ms(timeline_ms: f64, clip_start_ms: f64) -> f64 {
    (timeline_ms - clip_start_ms).max(0.0)
}

/// Inverse of [`clip_local_time_ms`]: clip-local ms → timeline ms.
pub fn timeline_time_ms(clip_local_ms: f64, clip_start_ms: f64) -> f64 {
    clip_local_ms + clip_start_ms
}

/// Clamp time into `[0, duration]` (TS mark-in/out loop/clamp, N4).
pub fn clamp_time(ms: f64, duration_ms: f64) -> f64 {
    ms.clamp(0.0, duration_ms.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_ms_round_trip_at_30fps() {
        assert!((frames_to_ms(30.0, 30.0) - 1000.0).abs() < 1e-9);
        assert!((ms_to_frames(1000.0, 30.0) - 30.0).abs() < 1e-9);
    }

    #[test]
    fn js_round_matches_math_round_including_negatives() {
        // Half-up, ties toward +Infinity — unlike f64::round.
        assert_eq!(js_round(0.5), 1.0);
        assert_eq!(js_round(1.5), 2.0);
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-0.5), 0.0); // f64::round gives -1.0
        assert_eq!(js_round(-1.5), -1.0); // f64::round gives -2.0
        assert_eq!(js_round(-2.5), -2.0); // f64::round gives -3.0
    }

    #[test]
    fn ms_to_frames_quantises_like_ts() {
        // 33.333ms at 30fps = 0.99999 frames -> rounds to 1.
        assert_eq!(ms_to_frames(33.333, 30.0), 1.0);
        // 16.666ms at 30fps = 0.49998 -> rounds to 0.
        assert_eq!(ms_to_frames(16.666, 30.0), 0.0);
        // 25ms at 30fps = 0.75 -> rounds to 1.
        assert_eq!(ms_to_frames(25.0, 30.0), 1.0);
    }

    #[test]
    fn clip_local_time_matches_get_clip_local_time_ms() {
        // Playhead inside the clip.
        assert_eq!(clip_local_time_ms(2500.0, 1000.0), 1500.0);
        // Playhead before the clip start clamps to 0 (TS Math.max(0, ...)).
        assert_eq!(clip_local_time_ms(400.0, 1000.0), 0.0);
        // Clip at origin is the identity.
        assert_eq!(clip_local_time_ms(1500.0, 0.0), 1500.0);
        // Round-trip through the inverse.
        assert_eq!(
            timeline_time_ms(clip_local_time_ms(2500.0, 1000.0), 1000.0),
            2500.0
        );
    }
}
