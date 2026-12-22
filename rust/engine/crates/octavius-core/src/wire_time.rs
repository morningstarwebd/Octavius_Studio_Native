//! Wire-timestamp uncertainty boundary: external f64 milliseconds -> frame candidates.
//!
//! The wire representation carries at most `1.7383 us` of error (proved in
//! `docs/unification/02_AUTHORITATIVE_CONTRACTS.md`, C1 derivation 1). A wire
//! timestamp therefore cannot always identify one frame, and this module never
//! silently selects a frame when the timestamp is ambiguous:
//!
//! - `FrameResult::Certain(n)` - the true frame is uniquely `n`.
//! - `FrameResult::Ambiguous { lower, upper }` - the true frame is one of the
//!   inclusive range; callers use `lower` for containment or supply exact
//!   rational time instead.
//!
//! The containment proof is C1 derivation 2: with `band >=` the true error in
//! frames, monotonicity of `floor` gives `lower <= true_frame <= upper`.

use crate::temporal::{FrameIndex, TemporalError};
use crate::time::FrameRate;

/// Proven complete wire error in ten-thousandths of a microsecond: 1.7383 us.
pub const WIRE_ERROR_SCALED: i128 = 17_383;
/// Scale of [`WIRE_ERROR_SCALED`].
pub const WIRE_ERROR_SCALE: i128 = 10_000;

/// Candidate set for a frame index derived from an uncertain wire timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameResult {
    /// The wire timestamp uniquely identifies this frame.
    Certain(FrameIndex),
    /// The wire timestamp cannot distinguish these frames (inclusive bounds).
    Ambiguous { lower: FrameIndex, upper: FrameIndex },
}

impl FrameResult {
    /// The lowest candidate frame - containment semantics, never the next frame.
    pub fn lower(self) -> FrameIndex {
        match self {
            Self::Certain(n) => n,
            Self::Ambiguous { lower, .. } => lower,
        }
    }

    /// True when `frame` is a possible true frame.
    pub fn contains(self, frame: FrameIndex) -> bool {
        match self {
            Self::Certain(n) => n == frame,
            Self::Ambiguous { lower, upper } => lower.0 <= frame.0 && frame.0 <= upper.0,
        }
    }
}

/// Convert an external wire timestamp (f64 milliseconds) into frame candidates.
///
/// Exact integer arithmetic:
/// `x = wire_us * num`, `den = 1_000_000 * rate.den`, `band = ceil(1.7383 us * rate)`,
/// `lower = floor((x - band) / den)`, `upper = floor((x + band) / den)`.
pub fn frame_from_wire_ms(wire_ms: f64, rate: FrameRate) -> Result<FrameResult, TemporalError> {
    if !wire_ms.is_finite() {
        return Err(TemporalError::NonFinite);
    }
    if rate.num <= 0 || rate.den <= 0 {
        return Err(TemporalError::InvalidRate);
    }
    let wire_us_f = (wire_ms * 1000.0).round();
    if !wire_us_f.is_finite() || wire_us_f.abs() > i64::MAX as f64 {
        return Err(TemporalError::Overflow);
    }
    let wire_us = wire_us_f as i128;
    let num = rate.num as i128;
    let den = 1_000_000i128
        .checked_mul(rate.den as i128)
        .ok_or(TemporalError::Overflow)?;
    let x = wire_us.checked_mul(num).ok_or(TemporalError::Overflow)?;
    // band in the same scaled units as x: ceil(1.7383 us * rate * 1e6)
    let band_num = WIRE_ERROR_SCALED
        .checked_mul(num)
        .ok_or(TemporalError::Overflow)?;
    let band = (band_num + WIRE_ERROR_SCALE - 1) / WIRE_ERROR_SCALE;
    let lower = i64::try_from((x - band).div_euclid(den)).map_err(|_| TemporalError::Overflow)?;
    let upper = i64::try_from((x + band).div_euclid(den)).map_err(|_| TemporalError::Overflow)?;
    Ok(if lower == upper {
        FrameResult::Certain(FrameIndex(lower))
    } else {
        FrameResult::Ambiguous {
            lower: FrameIndex(lower),
            upper: FrameIndex(upper),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NTSC_24: FrameRate = FrameRate { num: 24000, den: 1001 };

    #[test]
    fn boundary_wire_timestamp_is_ambiguous_and_contains_the_true_frame() {
        // Frame 1 at 24000/1001 starts at 41_708.333 us; the wire rounds to 41_708.
        let result = frame_from_wire_ms(41.708, NTSC_24).expect("wire");
        match result {
            FrameResult::Ambiguous { lower, upper } => {
                assert!(lower.0 <= 1 && 1 <= upper.0, "1 must be contained: {lower:?}..={upper:?}");
            }
            FrameResult::Certain(n) => panic!("boundary must be ambiguous, got {n:?}"),
        }
    }

    #[test]
    fn timestamp_inside_a_frame_is_certain() {
        let rate = FrameRate { num: 24, den: 1 };
        // middle of frame 10 = (10.5 / 24) s = 437.5 ms
        let result = frame_from_wire_ms(437.5, rate).expect("wire");
        assert_eq!(result, FrameResult::Certain(FrameIndex(10)));
    }

    #[test]
    fn negative_preroll_is_floor_and_contained() {
        let rate = FrameRate { num: 24, den: 1 };
        let result = frame_from_wire_ms(-1.0, rate).expect("wire");
        assert!(result.contains(FrameIndex(-1)));
        assert_eq!(result.lower(), FrameIndex(-1));
    }

    #[test]
    fn invalid_inputs_are_rejected() {
        assert_eq!(frame_from_wire_ms(f64::NAN, NTSC_24), Err(TemporalError::NonFinite));
        assert_eq!(frame_from_wire_ms(0.0, FrameRate { num: 0, den: 1 }), Err(TemporalError::InvalidRate));
        assert_eq!(frame_from_wire_ms(0.0, FrameRate { num: 24, den: 0 }), Err(TemporalError::InvalidRate));
    }

    #[test]
    fn supported_range_maximum_stays_within_i64() {
        let rate = FrameRate { num: 60, den: 1 };
        let result = frame_from_wire_ms((1u64 << 42) as f64, rate).expect("wire");
        assert!(result.lower().0 > 0);
    }

    #[test]
    fn band_is_never_smaller_than_the_proven_error_bound() {
        // band in frames must be >= 1.7383 us * rate; check at 60 fps exactly.
        let rate = FrameRate { num: 60, den: 1 };
        let band_num = WIRE_ERROR_SCALED * 60;
        let band = (band_num + WIRE_ERROR_SCALE - 1) / WIRE_ERROR_SCALE;
        // 1.7383 us * 60 fps = 1.04298e-4 frames; scaled by den = 1e6: 104.298
        assert!(band as f64 >= 104.298, "band {band}");
    }
}
