//! Semantic temporal domains and checked conversions (Volume A §4.14.3, §4.16.6, §4.17.6, §4.18.4).
//!
//! One physical scale (`TICKS_PER_SECOND = 254_016_000_000`) with distinct
//! semantic newtypes so sequence time, clip-local time, keyframe composition
//! time, and source media time cannot be silently mixed.

use serde::{Deserialize, Serialize};

use crate::time::{FrameRate, Tick, TICKS_PER_MS, TICKS_PER_SECOND};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalError {
    NonFinite,
    Overflow,
    InvalidRate,
    NegativeNotAllowed,
}

impl std::fmt::Display for TemporalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFinite => write!(f, "non-finite temporal value"),
            Self::Overflow => write!(f, "temporal value overflows Tick domain"),
            Self::InvalidRate => write!(f, "invalid frame rate"),
            Self::NegativeNotAllowed => write!(f, "negative temporal value not allowed"),
        }
    }
}

impl std::error::Error for TemporalError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SequenceTick(pub i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ClipLocalTime(pub i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CompositionTick(pub i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SourceTick(pub i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FrameIndex(pub i64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AudioSampleIndex(pub i64);

/// Decoder/protocol boundary value in milliseconds. Never stored canonically.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceMs(pub f64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaybackDirection {
    Forward,
    Reverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcePosition {
    pub media: SourceTick,
    pub trim_from: SourceTick,
    pub direction: PlaybackDirection,
}

impl SourcePosition {
    /// Explicit lossy accessor at the decoder boundary.
    pub fn media_ms(self) -> f64 {
        self.media.0 as f64 / TICKS_PER_MS as f64
    }
}

impl SourceMs {
    /// Convert `SourceMs(f64)` to `SourceTick` using symmetric half-away-from-zero
    /// rounding and checking the **rounded** value in `i128` against `[Tick::MIN, Tick::MAX]`
    /// (Volume A Rev 3.7 §4.18.4: never compare against `Tick::MAX as f64` because that rounds up).
    pub fn to_tick(self) -> Result<SourceTick, TemporalError> {
        if !self.0.is_finite() {
            return Err(TemporalError::NonFinite);
        }
        let product = self.0 * (TICKS_PER_MS as f64);
        if !product.is_finite() {
            return Err(TemporalError::Overflow);
        }
        let rounded = product.round();
        // Check rough float bound first so `as i128` is guaranteed in-range and saturates nowhere.
        if rounded < (i128::MIN as f64) || rounded >= (i128::MAX as f64) {
            return Err(TemporalError::Overflow);
        }
        let int_ticks = rounded as i128;
        if int_ticks < (Tick::MIN.0 as i128) || int_ticks > (Tick::MAX.0 as i128) {
            return Err(TemporalError::Overflow);
        }
        Ok(SourceTick(int_ticks as i64))
    }
}

impl CompositionTick {
    pub fn to_clip_local(self) -> ClipLocalTime {
        ClipLocalTime(self.0)
    }
}

impl ClipLocalTime {
    pub fn to_composition(self) -> CompositionTick {
        CompositionTick(self.0)
    }
}

/// Exact frame-index -> sequence-tick conversion: `ceil(n * TPS * den / num)` in `i128`.
pub fn frame_to_tick(frame: FrameIndex, rate: FrameRate) -> Result<SequenceTick, TemporalError> {
    if rate.num <= 0 || rate.den <= 0 {
        return Err(TemporalError::InvalidRate);
    }
    let num = rate.num as i128;
    let den = rate.den as i128;
    let tps = TICKS_PER_SECOND as i128;
    let n = frame.0 as i128;
    let numer = n
        .checked_mul(tps)
        .and_then(|v| v.checked_mul(den))
        .ok_or(TemporalError::Overflow)?;
    // Ceiling division for signed numerator with positive denominator `num`.
    let q = if numer >= 0 {
        (numer + num - 1) / num
    } else {
        numer / num
    };
    if q < (Tick::MIN.0 as i128) || q > (Tick::MAX.0 as i128) {
        return Err(TemporalError::Overflow);
    }
    Ok(SequenceTick(q as i64))
}

/// Exact sequence-tick -> frame-index conversion: `floor(t * num / (TPS * den))` in `i128`.
pub fn tick_to_frame(tick: SequenceTick, rate: FrameRate) -> Result<FrameIndex, TemporalError> {
    if rate.num <= 0 || rate.den <= 0 {
        return Err(TemporalError::InvalidRate);
    }
    let num = rate.num as i128;
    let den = rate.den as i128;
    let tps = TICKS_PER_SECOND as i128;
    let denom = tps.checked_mul(den).ok_or(TemporalError::Overflow)?;
    let t = tick.0 as i128;
    let numer = t.checked_mul(num).ok_or(TemporalError::Overflow)?;
    let q = numer.div_euclid(denom);
    let idx = i64::try_from(q).map_err(|_| TemporalError::Overflow)?;
    Ok(FrameIndex(idx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_ms_rejects_non_finite_and_checks_rounded_i128_bounds() {
        assert_eq!(SourceMs(f64::NAN).to_tick(), Err(TemporalError::NonFinite));
        assert_eq!(SourceMs(f64::INFINITY).to_tick(), Err(TemporalError::NonFinite));
        assert_eq!(SourceMs(f64::NEG_INFINITY).to_tick(), Err(TemporalError::NonFinite));

        // Exact max tick in ms: Tick::MAX.0 / TICKS_PER_MS
        let max_ms = (Tick::MAX.0 / TICKS_PER_MS) as f64;
        assert!(SourceMs(max_ms).to_tick().is_ok());

        // Crosses Tick::MAX after rounding (2^61 > Tick::MAX = 2^61 - 1).
        let over_pos_ms = ((1_i128 << 61) as f64) / (TICKS_PER_MS as f64);
        assert_eq!(SourceMs(over_pos_ms).to_tick(), Err(TemporalError::Overflow));
        // Tick::MIN is -2^61; -2^61 - 254_016_000 (1 ms below Tick::MIN) overflows.
        let over_neg_ms = (((Tick::MIN.0 as i128) - (TICKS_PER_MS as i128)) as f64) / (TICKS_PER_MS as f64);
        assert_eq!(SourceMs(over_neg_ms).to_tick(), Err(TemporalError::Overflow));
    }

    #[test]
    fn broadcast_rate_matrix_round_trips_at_two_hour_and_ten_hour_boundaries() {
        let rates = [
            FrameRate { num: 24000, den: 1001 },
            FrameRate { num: 24, den: 1 },
            FrameRate { num: 25, den: 1 },
            FrameRate { num: 30000, den: 1001 },
            FrameRate { num: 30, den: 1 },
            FrameRate { num: 50, den: 1 },
            FrameRate { num: 60000, den: 1001 },
            FrameRate { num: 60, den: 1 },
        ];
        for rate in rates {
            for hours in [2_i64, 10_i64] {
                let secs = hours * 3600;
                let frame_n = (secs * rate.num) / rate.den;
                let tick = frame_to_tick(FrameIndex(frame_n), rate).expect("frame_to_tick");
                let back = tick_to_frame(tick, rate).expect("tick_to_frame");
                assert_eq!(back, FrameIndex(frame_n), "rate {}/{} at {}h", rate.num, rate.den, hours);
            }
        }
    }
}
