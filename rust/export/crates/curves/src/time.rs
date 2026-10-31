//! Rational frame rates, integer timebases, and deterministic frame conversion.

use serde::{Deserialize, Serialize};

/// Rational frame rate $num / den$ (e.g. 24000/1001 for 23.976, 30000/1001 for 29.97, 30/1 for 30fps).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RationalFrameRate {
    pub numerator: u32,
    pub denominator: u32,
}

impl RationalFrameRate {
    pub const FPS_24: Self = Self { numerator: 24, denominator: 1 };
    pub const FPS_25: Self = Self { numerator: 25, denominator: 1 };
    pub const FPS_30: Self = Self { numerator: 30, denominator: 1 };
    pub const FPS_60: Self = Self { numerator: 60, denominator: 1 };
    pub const FPS_23_976: Self = Self { numerator: 24000, denominator: 1001 };
    pub const FPS_29_97: Self = Self { numerator: 30000, denominator: 1001 };
    pub const FPS_59_94: Self = Self { numerator: 60000, denominator: 1001 };

    pub fn from_f64(fps: f64) -> Self {
        if (fps - 23.976).abs() < 0.01 {
            Self::FPS_23_976
        } else if (fps - 29.97).abs() < 0.01 {
            Self::FPS_29_97
        } else if (fps - 59.94).abs() < 0.01 {
            Self::FPS_59_94
        } else if (fps - 24.0).abs() < 0.01 {
            Self::FPS_24
        } else if (fps - 25.0).abs() < 0.01 {
            Self::FPS_25
        } else if (fps - 60.0).abs() < 0.01 {
            Self::FPS_60
        } else {
            let num = (fps * 1000.0).round() as u32;
            Self { numerator: num, denominator: 1000 }
        }
    }

    #[inline]
    pub fn as_f64(&self) -> f64 {
        if self.denominator == 0 {
            30.0
        } else {
            self.numerator as f64 / self.denominator as f64
        }
    }

    /// Converts millisecond time to continuous frame index.
    #[inline]
    pub fn time_to_frame_float(&self, time_ms: f64) -> f64 {
        time_ms * self.as_f64() / 1000.0
    }

    /// Converts frame index to exact millisecond timestamp.
    #[inline]
    pub fn frame_to_time_ms(&self, frame_idx: u64) -> f64 {
        frame_idx as f64 * 1000.0 / self.as_f64()
    }

    /// Snaps a millisecond timestamp to the nearest discrete frame boundary.
    #[inline]
    pub fn snap_to_frame_boundary_ms(&self, time_ms: f64) -> f64 {
        let frame = (self.time_to_frame_float(time_ms)).round().max(0.0) as u64;
        self.frame_to_time_ms(frame)
    }
}

/// Integer tick representation for lossless timeline arithmetic.
///
/// 1 second = 48,000 ticks (compatible with standard 48kHz audio and all standard video frame rates).
pub const TICKS_PER_SECOND: i64 = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub struct Ticks(pub i64);

impl Ticks {
    pub const ZERO: Self = Self(0);

    #[inline]
    pub fn from_ms(ms: f64) -> Self {
        Self((ms * (TICKS_PER_SECOND as f64 / 1000.0)).round() as i64)
    }

    #[inline]
    pub fn to_ms(self) -> f64 {
        self.0 as f64 * 1000.0 / TICKS_PER_SECOND as f64
    }

    #[inline]
    pub fn from_frame(frame: u64, rate: RationalFrameRate) -> Self {
        let num = frame as i64 * TICKS_PER_SECOND * rate.denominator as i64;
        Self(num / rate.numerator as i64)
    }

    #[inline]
    pub fn to_frame(self, rate: RationalFrameRate) -> u64 {
        let num = self.0 * rate.numerator as i64;
        let den = TICKS_PER_SECOND * rate.denominator as i64;
        (num / den).max(0) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rational_fps_conversion() {
        let fps2997 = RationalFrameRate::from_f64(29.97);
        assert_eq!(fps2997, RationalFrameRate::FPS_29_97);
        assert!((fps2997.as_f64() - 29.97002997).abs() < 1e-4);
    }

    #[test]
    fn test_ticks_round_trip() {
        let ms = 500.0;
        let ticks = Ticks::from_ms(ms);
        assert_eq!(ticks.to_ms(), ms);
    }
}
