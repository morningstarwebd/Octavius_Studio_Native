//! Authoritative animation curves, Bézier tangent math, and interpolation modes.
//!
//! Re-exports and integrates the single authoritative native implementation from `ner_curves`.

pub use ner_curves::curves::{
    align_continuous_bezier_handles, compute_auto_bezier_handles, solve_cubic_bezier,
    InterpolationMode,
};
pub use ner_curves::easing::evaluate_preset;
pub use ner_curves::sampler::{sample_track, segment_progress, CurveKeyframe};
pub use ner_curves::time::{RationalFrameRate, Ticks, TICKS_PER_SECOND};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_solve_cubic_bezier_parity() {
        let y = solve_cubic_bezier(0.42, 0.0, 0.58, 1.0, 0.5);
        assert!((y - 0.5).abs() < 1e-4);
    }

    #[test]
    fn test_continuous_tangents() {
        let (in_h, out_h) = align_continuous_bezier_handles([-5.0, 0.0], [5.0, 2.0], true);
        assert!(in_h[0] < 0.0);
        assert_eq!(out_h, [5.0, 2.0]);
    }
}
