//! Time utilities — exact media time, rational framerates, and frame/ms math.
//!
//! Includes `Tick` (254,016,000,000 ticks/sec) from FilmCraft for sub-frame
//! precision without floating-point drift, plus TS-exact millisecond wrappers
//! (`engine/clip-time.ts` + `engine/time-scale.ts`).

use serde::{Deserialize, Serialize};

/// Exact ticks per second (divides 24, 25, 30, 48, 50, 60 fps and 44.1k/48k audio).
pub const TICKS_PER_SECOND: i64 = 254_016_000_000;
/// Exact ticks per millisecond.
pub const TICKS_PER_MS: i64 = 254_016_000;

/// A point or duration in time, in exact integer sequence ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tick(pub i64);

impl Tick {
    pub const ZERO: Tick = Tick(0);
    pub const MAX: Tick = Tick(i64::MAX / 4);
    pub const MIN: Tick = Tick(i64::MIN / 4);

    #[inline]
    pub fn from_millis_f64(ms: f64) -> Self {
        Tick((ms * TICKS_PER_MS as f64).round() as i64)
    }

    #[inline]
    pub fn to_millis_f64(self) -> f64 {
        self.0 as f64 / TICKS_PER_MS as f64
    }

    #[inline]
    pub fn from_seconds_f64(s: f64) -> Self {
        Tick((s * TICKS_PER_SECOND as f64).round() as i64)
    }

    #[inline]
    pub fn seconds(self) -> f64 {
        self.0 as f64 / TICKS_PER_SECOND as f64
    }

    #[inline]
    pub fn abs(self) -> Self {
        Tick(self.0.abs())
    }

    #[inline]
    pub fn min(self, o: Tick) -> Self {
        Tick(self.0.min(o.0))
    }

    #[inline]
    pub fn max(self, o: Tick) -> Self {
        Tick(self.0.max(o.0))
    }

    #[inline]
    pub fn clamp(self, lo: Tick, hi: Tick) -> Self {
        Tick(self.0.max(lo.0).min(hi.0))
    }
}

impl std::ops::Add for Tick {
    type Output = Tick;
    #[inline]
    fn add(self, o: Tick) -> Tick {
        Tick(self.0 + o.0)
    }
}

impl std::ops::Sub for Tick {
    type Output = Tick;
    #[inline]
    fn sub(self, o: Tick) -> Tick {
        Tick(self.0 - o.0)
    }
}

impl std::ops::Neg for Tick {
    type Output = Tick;
    #[inline]
    fn neg(self) -> Tick {
        Tick(-self.0)
    }
}

impl std::ops::AddAssign for Tick {
    #[inline]
    fn add_assign(&mut self, o: Tick) {
        self.0 += o.0;
    }
}

impl std::ops::SubAssign for Tick {
    #[inline]
    fn sub_assign(&mut self, o: Tick) {
        self.0 -= o.0;
    }
}

/// A frame rate as an exact rational (`num / den` frames per second).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FrameRate {
    pub num: i64,
    pub den: i64,
}

impl Default for FrameRate {
    fn default() -> Self {
        Self::FPS_23_976
    }
}

impl FrameRate {
    pub const FPS_23_976: FrameRate = FrameRate { num: 24000, den: 1001 };
    pub const FPS_24: FrameRate = FrameRate { num: 24, den: 1 };
    pub const FPS_25: FrameRate = FrameRate { num: 25, den: 1 };
    pub const FPS_29_97: FrameRate = FrameRate { num: 30000, den: 1001 };
    pub const FPS_30: FrameRate = FrameRate { num: 30, den: 1 };
    pub const FPS_50: FrameRate = FrameRate { num: 50, den: 1 };
    pub const FPS_59_94: FrameRate = FrameRate { num: 60000, den: 1001 };
    pub const FPS_60: FrameRate = FrameRate { num: 60, den: 1 };

    pub fn from_f64(fps: f64) -> Self {
        const PRESETS: [FrameRate; 8] = [
            FrameRate::FPS_23_976, FrameRate::FPS_24, FrameRate::FPS_25,
            FrameRate::FPS_29_97, FrameRate::FPS_30, FrameRate::FPS_50,
            FrameRate::FPS_59_94, FrameRate::FPS_60,
        ];
        for r in PRESETS {
            if (r.as_f64() - fps).abs() < 0.005 {
                return r;
            }
        }
        let den = 1000i64;
        let num = (fps * 1000.0).round() as i64;
        FrameRate { num, den }
    }

    #[inline]
    pub fn as_f64(self) -> f64 {
        if self.den == 0 { return 24.0; }
        self.num as f64 / self.den as f64
    }

    #[inline]
    pub fn frame_duration(self) -> Tick {
        let (num, den) = if self.num > 0 && self.den > 0 { (self.num, self.den) } else { (24, 1) };
        Tick(((TICKS_PER_SECOND as i128 * den as i128) / num as i128) as i64)
    }

    #[inline]
    pub fn frame_at(self, t: Tick) -> i64 {
        let (num, den) = if self.num > 0 && self.den > 0 { (self.num, self.den) } else { (24, 1) };
        (t.0 as i128 * num as i128).div_euclid(TICKS_PER_SECOND as i128 * den as i128) as i64
    }

    #[inline]
    pub fn tick_of(self, f: i64) -> Tick {
        let (num, den) = if self.num > 0 && self.den > 0 { (self.num, self.den) } else { (24, 1) };
        let n = f as i128 * TICKS_PER_SECOND as i128 * den as i128;
        Tick(n.div_euclid(num as i128) as i64)
    }

    /// Checked timebase calculation using i128 arithmetic preventing overflow (§4 C3).
    pub fn checked_tick_of(self, f: i64) -> Result<Tick, crate::model::TimebaseError> {
        if self.num <= 0 {
            return Err(crate::model::TimebaseError::ZeroNumerator);
        }
        if self.den <= 0 {
            return Err(crate::model::TimebaseError::ZeroDenominator);
        }
        let f_128 = f as i128;
        let tps_128 = TICKS_PER_SECOND as i128;
        let den_128 = self.den as i128;
        let num_128 = self.num as i128;

        let n = f_128
            .checked_mul(tps_128)
            .and_then(|v| v.checked_mul(den_128))
            .ok_or(crate::model::TimebaseError::TemporalOverflow)?;

        let res = n.div_euclid(num_128);
        let tick_i64 = i64::try_from(res).map_err(|_| crate::model::TimebaseError::TemporalOverflow)?;
        Ok(Tick(tick_i64))
    }

    /// Checked frame calculation using i128 arithmetic preventing overflow (§4 C3).
    pub fn checked_frame_at(self, t: Tick) -> Result<i64, crate::model::TimebaseError> {
        if self.num <= 0 {
            return Err(crate::model::TimebaseError::ZeroNumerator);
        }
        if self.den <= 0 {
            return Err(crate::model::TimebaseError::ZeroDenominator);
        }
        let t_128 = t.0 as i128;
        let num_128 = self.num as i128;
        let tps_128 = TICKS_PER_SECOND as i128;
        let den_128 = self.den as i128;

        let n = t_128
            .checked_mul(num_128)
            .ok_or(crate::model::TimebaseError::TemporalOverflow)?;

        let denom = tps_128
            .checked_mul(den_128)
            .ok_or(crate::model::TimebaseError::TemporalOverflow)?;

        let res = n.div_euclid(denom);
        let frame_i64 = i64::try_from(res).map_err(|_| crate::model::TimebaseError::TemporalOverflow)?;
        Ok(frame_i64)
    }

    #[inline]
    pub fn snap(self, t: Tick) -> Tick {
        self.tick_of(self.frame_at(t))
    }

    #[inline]
    pub fn snap_nearest(self, t: Tick) -> Tick {
        let a = self.snap(t);
        let b = self.tick_of(self.frame_at(t) + 1);
        if (t - a) <= (b - t) { a } else { b }
    }
}

/// JS `Math.round` semantics: half-up, ties toward +Infinity.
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
pub fn ms_to_frames(ms: f64, fps: f64) -> f64 {
    js_round(ms / 1000.0 * fps)
}

/// Raw (un-rounded) milliseconds → frames.
pub fn ms_to_frames_raw(ms: f64, fps: f64) -> f64 {
    ms / 1000.0 * fps
}

/// `engine/clip-time.ts::getClipLocalTimeMs` (lines 39-44).
pub fn clip_local_time_ms(timeline_ms: f64, clip_start_ms: f64) -> f64 {
    (timeline_ms - clip_start_ms).max(0.0)
}

/// Inverse of [`clip_local_time_ms`]: clip-local ms → timeline ms.
pub fn timeline_time_ms(clip_local_ms: f64, clip_start_ms: f64) -> f64 {
    clip_local_ms + clip_start_ms
}

/// Clamp time into `[0, duration]`.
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

    #[test]
    fn tick_and_framerate_exact_math() {
        let t = Tick::from_millis_f64(1000.0);
        assert_eq!(t.0, TICKS_PER_SECOND);
        assert_eq!(t.to_millis_f64(), 1000.0);

        let fps24 = FrameRate::FPS_24;
        assert_eq!(fps24.frame_duration().0, 10_584_000_000);
        assert_eq!(fps24.frame_at(Tick(0)), 0);
        assert_eq!(fps24.frame_at(Tick(10_584_000_000)), 1);

        let fps30 = FrameRate::FPS_30;
        assert_eq!(fps30.frame_duration().0, 8_467_200_000);

        let t_snapped = fps24.snap(Tick(15_000_000_000));
        assert_eq!(t_snapped.0, 10_584_000_000);
    }
}
