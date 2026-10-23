//! A canonical, `Eq + Hash` frame-rate identity.
//!
//! The public project model keeps `fps: f64` (`octavius-core/src/model.rs`)
//! and this crate does NOT migrate it. But a content key needs a frame-rate
//! value that
//!
//!   * implements `Eq` and `Hash` — `f64` implements neither — and
//!   * is BIT-EXACT: two doubles that differ produce different frame grids,
//!     so they must produce different cache keys.
//!
//! Canonical form: the normalized IEEE-754 bits of the value. The range
//! check `0 < fps <= 1000` guarantees the value is finite and positive, and
//! the transport consumes exactly this double, so the key can never decode
//! to a different grid than the one that was rendered.

use serde::{Deserialize, Serialize};

use crate::error::PreviewError;

/// Canonical frame-rate identity. BIT-EXACT.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FpsKey(u64);

impl FpsKey {
    /// Build a canonical key from a project fps value.
    /// BIT-EXACT identity, deliberately NOT rounded: `29.97` and
    /// `30000/1001` are two different rates whose frame grids differ by
    /// ~30 micro-fps, and the transport (`scene::frame_index_at`,
    /// `time_at_frame`) consumes the exact `f64` the sequence carries.
    /// Two doubles that differ produce different frames and MUST produce
    /// different keys; rounding them together would serve one grid's
    /// artifact on the other grid's transport.
    pub fn from_fps(fps: f64) -> Result<Self, PreviewError> {
        if !fps.is_finite() || fps <= 0.0 || fps > 1000.0 {
            return Err(PreviewError::InvalidFps(fps));
        }
        Ok(Self(fps.to_bits()))
    }

    /// The exact canonical fps value.
    pub fn as_f64(self) -> f64 {
        f64::from_bits(self.0)
    }

    /// The normalized IEEE-754 bits, for canonical hashing.
    pub fn bits(self) -> u64 {
        self.0
    }

    /// The nominal frame budget in microseconds (`1000_000 / fps`).
    pub fn frame_budget_us(self) -> u64 {
        (1_000_000.0 / self.as_f64()).round() as u64
    }

    /// The number of frames in `seconds` at this rate, rounded.
    pub fn frames_in_seconds(self, seconds: f64) -> i64 {
        (self.as_f64() * seconds).round() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_finite_and_out_of_range() {
        assert!(matches!(
            FpsKey::from_fps(f64::NAN),
            Err(PreviewError::InvalidFps(_))
        ));
        assert!(matches!(
            FpsKey::from_fps(0.0),
            Err(PreviewError::InvalidFps(_))
        ));
        assert!(matches!(
            FpsKey::from_fps(-30.0),
            Err(PreviewError::InvalidFps(_))
        ));
        assert!(matches!(
            FpsKey::from_fps(1001.0),
            Err(PreviewError::InvalidFps(_))
        ));
    }

    #[test]
    fn the_rate_identity_is_bit_exact_so_two_grids_never_share_a_key() {
        // NTSC 29.97 = 30000/1001 lands on a different double than the
        // display-rounded 29.97. The transport's frame grid uses the exact
        // bits, so the key must too.
        let ntsc = FpsKey::from_fps(30000.0 / 1001.0).unwrap();
        let display = FpsKey::from_fps(29.97).unwrap();
        assert_ne!(
            ntsc, display,
            "two rates that produce different grids must not share a key"
        );
        // The same spelling always produces the same key: this is what
        // makes cache reuse deterministic across sessions.
        assert_eq!(
            FpsKey::from_fps(29.97).unwrap(),
            FpsKey::from_fps(29.97).unwrap()
        );
    }

    #[test]
    fn distinct_rates_have_distinct_keys() {
        for (x, y) in [(23.976, 24.0), (29.97, 30.0), (25.0, 50.0), (59.94, 60.0)] {
            assert_ne!(
                FpsKey::from_fps(x).unwrap(),
                FpsKey::from_fps(y).unwrap(),
                "{x} and {y} must not share a key"
            );
        }
    }

    #[test]
    fn frame_budget_matches_the_nominal_grid() {
        assert_eq!(FpsKey::from_fps(30.0).unwrap().frame_budget_us(), 33_333);
        assert_eq!(FpsKey::from_fps(60.0).unwrap().frame_budget_us(), 16_667);
    }

    #[test]
    fn frames_in_seconds_is_rate_derived_never_hard_coded() {
        assert_eq!(FpsKey::from_fps(30.0).unwrap().frames_in_seconds(2.0), 60);
        assert_eq!(FpsKey::from_fps(25.0).unwrap().frames_in_seconds(2.0), 50);
        assert_eq!(FpsKey::from_fps(60.0).unwrap().frames_in_seconds(2.0), 120);
    }
}
