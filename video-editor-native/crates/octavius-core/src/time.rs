//! Time utilities — port of `engine/clip-time.ts` + `engine/time-scale.ts`.
//!
//! TS sources:
//! - `video-editor/src/features/editor/engine/clip-time.ts`
//! - `video-editor/src/features/editor/engine/time-scale.ts`
//! Timecode format `MM:SS:mmm|F:N` is owned by N4 (timeline ruler).

/// Frames → milliseconds at given fps. Mirrors TS frame math.
pub fn frames_to_ms(frames: f64, fps: f64) -> f64 {
    if fps <= 0.0 {
        return 0.0;
    }
    frames / fps * 1000.0
}

/// Milliseconds → frames at given fps.
pub fn ms_to_frames(ms: f64, fps: f64) -> f64 {
    ms / 1000.0 * fps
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
}
