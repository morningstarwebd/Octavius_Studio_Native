//! Authoritative temporal conversion and boundary validation (`02_AUTHORITATIVE_CONTRACTS.md` §C1).
//!
//! One conversion module for `DisplayMs`, `SourceMs`, `FrameIndex`, and `ValidatedFrameRate`
//! with runtime validation, checked arithmetic, and speed/reverse display->source mapping.

use crate::temporal::TemporalError;
use crate::time::FrameRate;

pub use crate::wire_time::{frame_from_wire_ms, FrameResult};

use crate::temporal::FrameIndex;

/// Errors returned by rational timeline/source mapping and conversions (C1 / D-07).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeMapError {
    BeforeClipStart,
    EmptyRange,
    NoFrame,
    OutOfRange,
    InvalidRate,
    Overflow,
    NonFinite,
}

/// Strictly positive rational number (`numerator > 0 && denominator > 0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PositiveRational {
    numerator: i64,
    denominator: i64,
}

impl PositiveRational {
    pub fn new(numerator: i64, denominator: i64) -> Result<Self, TimeMapError> {
        if numerator <= 0 || denominator <= 0 {
            return Err(TimeMapError::InvalidRate);
        }
        let g = gcd_i128(i128::from(numerator), i128::from(denominator));
        Ok(Self {
            numerator: (i128::from(numerator) / g) as i64,
            denominator: (i128::from(denominator) / g) as i64,
        })
    }

    #[inline]
    pub fn numerator(self) -> i64 {
        self.numerator
    }

    #[inline]
    pub fn denominator(self) -> i64 {
        self.denominator
    }
}

/// Exact reduced rational time in milliseconds (`num / den` ms).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RationalTime {
    pub num: i128,
    pub den: i128,
}

fn gcd_i128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a == 0 { 1 } else { a }
}

impl RationalTime {
    pub fn new(num: i128, den: i128) -> Result<Self, TimeMapError> {
        if den == 0 {
            return Err(TimeMapError::InvalidRate);
        }
        let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
        let g = gcd_i128(num, den);
        Ok(Self { num: num / g, den: den / g })
    }

    pub fn from_ms_int(ms: i64) -> Self {
        Self { num: i128::from(ms), den: 1 }
    }

    /// Exact display/source time for `frames` at `rate`: `frames * 1000 * den / num` ms.
    pub fn from_frames(frames: i64, rate: PositiveRational) -> Result<Self, TimeMapError> {
        let num = i128::from(frames)
            .checked_mul(1000)
            .and_then(|v| v.checked_mul(i128::from(rate.denominator())))
            .ok_or(TimeMapError::Overflow)?;
        Self::new(num, i128::from(rate.numerator()))
    }

    pub fn mul_ratio(self, mul_num: i64, mul_den: i64) -> Result<Self, TimeMapError> {
        if mul_den == 0 {
            return Err(TimeMapError::InvalidRate);
        }
        let n = self.num.checked_mul(i128::from(mul_num)).ok_or(TimeMapError::Overflow)?;
        let d = self.den.checked_mul(i128::from(mul_den)).ok_or(TimeMapError::Overflow)?;
        Self::new(n, d)
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, TimeMapError> {
        let g = gcd_i128(self.den, rhs.den);
        let l_scale = rhs.den / g;
        let r_scale = self.den / g;
        let n = self.num.checked_mul(l_scale)
            .and_then(|a| rhs.num.checked_mul(r_scale).and_then(|b| a.checked_add(b)))
            .ok_or(TimeMapError::Overflow)?;
        let d = self.den.checked_mul(l_scale).ok_or(TimeMapError::Overflow)?;
        Self::new(n, d)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, TimeMapError> {
        self.checked_add(Self { num: rhs.num.checked_neg().ok_or(TimeMapError::Overflow)?, den: rhs.den })
    }

    pub fn to_ms_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

impl PartialOrd for RationalTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RationalTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        // Both denominators are strictly positive.
        (self.num * other.den).cmp(&(other.num * self.den))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSpan {
    pub index: u64,
    pub start: RationalTime,
    pub end: RationalTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceFrameMap {
    /// Grid anchored at media origin: `pts[i] = i * 1000 * den / num` ms.
    Cfr { fps: PositiveRational },
    /// Variable frame-rate PTS table in ms, with fallback `default_duration` for single-frame VFR.
    Vfr { pts: Vec<RationalTime>, default_duration: RationalTime },
}

impl SourceFrameMap {
    /// Containing frame under half-open interval `[start, end)`.
    pub fn frame_at(&self, source: RationalTime) -> Option<FrameSpan> {
        if source.num < 0 {
            return None;
        }
        match self {
            SourceFrameMap::Cfr { fps } => {
                // frame_index = floor(source_ms * fps_num / (1000 * fps_den))
                let numer = source.num.checked_mul(i128::from(fps.numerator()))?;
                let denom = source.den.checked_mul(1000)?.checked_mul(i128::from(fps.denominator()))?;
                let idx = numer.div_euclid(denom);
                if idx < 0 {
                    return None;
                }
                let idx_u64 = u64::try_from(idx).ok()?;
                let idx_i64 = i64::try_from(idx).ok()?;
                let start = RationalTime::from_frames(idx_i64, *fps).ok()?;
                let end = RationalTime::from_frames(idx_i64.checked_add(1)?, *fps).ok()?;
                Some(FrameSpan { index: idx_u64, start, end })
            }
            SourceFrameMap::Vfr { pts, default_duration } => {
                if pts.is_empty() || source < pts[0] {
                    return None;
                }
                let pos = pts.partition_point(|&p| p <= source);
                let idx = pos.checked_sub(1)?;
                let start = pts[idx];
                let end = if idx + 1 < pts.len() {
                    pts[idx + 1]
                } else {
                    let d_last = if idx > 0 {
                        pts[idx].checked_sub(pts[idx - 1]).ok()?
                    } else {
                        *default_duration
                    };
                    start.checked_add(d_last).ok()?
                };
                if source >= end {
                    return None;
                }
                Some(FrameSpan { index: idx as u64, start, end })
            }
        }
    }

    /// Last frame starting strictly before `end_exclusive`.
    pub fn last_frame_before(&self, end_exclusive: RationalTime) -> Option<FrameSpan> {
        if end_exclusive.num <= 0 {
            return None;
        }
        match self {
            SourceFrameMap::Cfr { fps } => {
                // Largest i such that i * Δs < end_exclusive:
                // i * 1000 * den * end.den < end.num * num
                let rhs = end_exclusive.num.checked_mul(i128::from(fps.numerator()))?;
                let step_den = end_exclusive.den.checked_mul(1000)?.checked_mul(i128::from(fps.denominator()))?;
                if rhs <= 0 {
                    return None;
                }
                let idx = (rhs - 1).div_euclid(step_den);
                let idx_u64 = u64::try_from(idx).ok()?;
                let idx_i64 = i64::try_from(idx).ok()?;
                let start = RationalTime::from_frames(idx_i64, *fps).ok()?;
                let end = RationalTime::from_frames(idx_i64.checked_add(1)?, *fps).ok()?;
                Some(FrameSpan { index: idx_u64, start, end })
            }
            SourceFrameMap::Vfr { pts, default_duration } => {
                let pos = pts.partition_point(|&p| p < end_exclusive);
                let idx = pos.checked_sub(1)?;
                let start = pts[idx];
                let natural_end = if idx + 1 < pts.len() {
                    pts[idx + 1]
                } else {
                    let d_last = if idx > 0 {
                        pts[idx].checked_sub(pts[idx - 1]).ok()?
                    } else {
                        *default_duration
                    };
                    start.checked_add(d_last).ok()?
                };
                let end = natural_end.min(end_exclusive);
                Some(FrameSpan { index: idx as u64, start, end })
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrerollPolicy {
    Clamp,
    Reject,
}

/// Authoritative rational D-07 source-frame lookup.
#[allow(clippy::too_many_arguments)]
pub fn source_at(
    timeline_frame: FrameIndex,
    timeline_rate: PositiveRational,
    clip_start_frame: FrameIndex,
    source_in: RationalTime,
    source_out_exclusive: RationalTime,
    playback_rate: PositiveRational,
    reverse: bool,
    map: &SourceFrameMap,
    preroll: PrerollPolicy,
) -> Result<RationalTime, TimeMapError> {
    if source_out_exclusive <= source_in {
        return Err(TimeMapError::EmptyRange);
    }
    let elapsed_frames = match timeline_frame.0.checked_sub(clip_start_frame.0) {
        Some(d) if d >= 0 => d,
        Some(_) => match preroll {
            PrerollPolicy::Clamp => 0,
            PrerollPolicy::Reject => return Err(TimeMapError::BeforeClipStart),
        },
        None => return Err(TimeMapError::Overflow),
    };
    let elapsed = RationalTime::from_frames(elapsed_frames, timeline_rate)?;
    let offset = elapsed.mul_ratio(playback_rate.numerator(), playback_rate.denominator())?;
    let continuous = if reverse {
        let last = map
            .last_frame_before(source_out_exclusive)
            .ok_or(TimeMapError::EmptyRange)?;
        last.start.checked_sub(offset)?
    } else {
        source_in.checked_add(offset)?
    };
    let span = map.frame_at(continuous).ok_or(TimeMapError::NoFrame)?;
    if span.start >= source_out_exclusive || span.end <= source_in {
        return Err(TimeMapError::OutOfRange);
    }
    Ok(span.start)
}

/// Separate numeric conversion: `ms -> timeline FrameIndex` using ties-to-even rounding.
pub fn ms_to_timeline_frame(
    display_ms: f64,
    rate: PositiveRational,
) -> Result<FrameIndex, TimeMapError> {
    if !display_ms.is_finite() {
        return Err(TimeMapError::NonFinite);
    }
    if display_ms < 0.0 {
        return Err(TimeMapError::BeforeClipStart);
    }
    let exact = display_ms * (rate.numerator() as f64) / (1000.0 * (rate.denominator() as f64));
    if !exact.is_finite() || exact > (i64::MAX as f64) {
        return Err(TimeMapError::Overflow);
    }
    let rounded = exact.round_ties_even();
    Ok(FrameIndex(rounded as i64))
}

/// Separate audio sample-grid lookup using ties-to-even rounding.
pub fn audio_source_at(
    in_sample: i64,
    out_sample_exclusive: i64,
    sample_rate_hz: i64,
    playback_rate: PositiveRational,
    elapsed: RationalTime,
    reverse: bool,
) -> Result<i64, TimeMapError> {
    if sample_rate_hz <= 0 || out_sample_exclusive <= in_sample {
        return Err(TimeMapError::EmptyRange);
    }
    // elapsed_samples = (elapsed_ms / 1000) * sample_rate_hz * playback_rate
    let scaled = elapsed.mul_ratio(playback_rate.numerator(), playback_rate.denominator())?;
    let num = scaled
        .num
        .checked_mul(i128::from(sample_rate_hz))
        .ok_or(TimeMapError::Overflow)?;
    let den = scaled.den.checked_mul(1000).ok_or(TimeMapError::Overflow)?;
    let q = num.div_euclid(den);
    let r = num.rem_euclid(den);
    let twice_r = r.checked_mul(2).ok_or(TimeMapError::Overflow)?;
    let rounded_samples = if twice_r > den || (twice_r == den && (q & 1) != 0) {
        q + 1
    } else {
        q
    };
    let delta = i64::try_from(rounded_samples).map_err(|_| TimeMapError::Overflow)?;
    let sample = if reverse {
        (out_sample_exclusive - 1)
            .checked_sub(delta)
            .ok_or(TimeMapError::OutOfRange)?
    } else {
        in_sample
            .checked_add(delta)
            .ok_or(TimeMapError::Overflow)?
    };
    if sample < in_sample || sample >= out_sample_exclusive {
        return Err(TimeMapError::OutOfRange);
    }
    Ok(sample)
}

/// Maximum supported wire timestamp magnitude: 2^42 ms (~139 years).
pub const MAX_WIRE_TIME_MS: f64 = (1u64 << 42) as f64;

/// Validated non-negative display timestamp in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct DisplayMs(pub f64);

impl DisplayMs {
    /// Construct a validated display timestamp. Rejects NaN, Inf, negatives, and |t| > 2^42 ms.
    pub fn new(ms: f64) -> Result<Self, TemporalError> {
        if !ms.is_finite() {
            return Err(TemporalError::NonFinite);
        }
        if ms < 0.0 {
            return Err(TemporalError::NegativeNotAllowed);
        }
        if ms > MAX_WIRE_TIME_MS {
            return Err(TemporalError::Overflow);
        }
        Ok(Self(if ms == 0.0 { 0.0 } else { ms }))
    }

    #[inline]
    pub fn as_f64(self) -> f64 {
        self.0
    }
}

/// Validated source media timestamp in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct SourceMs(pub f64);

impl SourceMs {
    /// Construct a non-negative source timestamp. Rejects NaN, Inf, negatives, and |t| > 2^42 ms.
    pub fn new(ms: f64) -> Result<Self, TemporalError> {
        if !ms.is_finite() {
            return Err(TemporalError::NonFinite);
        }
        if ms < 0.0 {
            return Err(TemporalError::NegativeNotAllowed);
        }
        if ms > MAX_WIRE_TIME_MS {
            return Err(TemporalError::Overflow);
        }
        Ok(Self(if ms == 0.0 { 0.0 } else { ms }))
    }

    /// Construct a source timestamp in the explicit preroll domain (may be negative).
    pub fn new_preroll(ms: f64) -> Result<Self, TemporalError> {
        if !ms.is_finite() {
            return Err(TemporalError::NonFinite);
        }
        if ms.abs() > MAX_WIRE_TIME_MS {
            return Err(TemporalError::Overflow);
        }
        Ok(Self(if ms == 0.0 { 0.0 } else { ms }))
    }

    #[inline]
    pub fn as_f64(self) -> f64 {
        self.0
    }
}

/// Runtime-validated rational frame rate in `(1/1000, 1000]` fps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidatedFrameRate(pub FrameRate);

impl ValidatedFrameRate {
    pub fn new(num: i64, den: i64) -> Result<Self, TemporalError> {
        if num <= 0 || den <= 0 {
            return Err(TemporalError::InvalidRate);
        }
        let n = i128::from(num);
        let d = i128::from(den);
        if n * 1000 < d || n > d * 1000 {
            return Err(TemporalError::InvalidRate);
        }
        Ok(Self(FrameRate { num, den }))
    }

    pub fn frame_from_wire(self, wire_ms: f64) -> Result<FrameResult, TemporalError> {
        frame_from_wire_ms(wire_ms, self.0)
    }
}

/// Authoritative display->source mapping with speed and reverse support.
///
/// Forward: `trim_from + (display - clip_start) * |speed|`
/// Reverse: `trim_to   - (display - clip_start) * |speed|`
pub fn source_time_for_display(
    display_ms: DisplayMs,
    clip_start_ms: DisplayMs,
    trim_from: SourceMs,
    trim_to: SourceMs,
    speed: f64,
    reverse: bool,
) -> Result<SourceMs, TemporalError> {
    if !speed.is_finite() {
        return Err(TemporalError::NonFinite);
    }
    let abs_speed = speed.abs();
    let rel = (display_ms.0 - clip_start_ms.0).max(0.0) * abs_speed;
    let raw = if reverse {
        trim_to.0 - rel
    } else {
        trim_from.0 + rel
    };
    SourceMs::new_preroll(raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temporal::FrameIndex;

    const BROADCAST_RATES: [(i64, i64); 8] = [
        (24000, 1001),
        (24, 1),
        (25, 1),
        (30000, 1001),
        (30, 1),
        (50, 1),
        (60000, 1001),
        (60, 1),
    ];

    #[test]
    fn golden_matrix_all_8_broadcast_rates_round_trip() {
        for &(num, den) in &BROADCAST_RATES {
            let rate = ValidatedFrameRate::new(num, den).expect("valid broadcast rate");
            for frame in [0i64, 1, 10, 100, 1000] {
                // Mid-frame timestamp in ms: (frame + 0.5) * 1000 * den / num
                let mid_ms = (frame as f64 + 0.5) * 1000.0 * (den as f64) / (num as f64);
                let res = rate.frame_from_wire(mid_ms).expect("wire frame");
                assert_eq!(
                    res,
                    FrameResult::Certain(FrameIndex(frame)),
                    "rate {num}/{den} frame {frame} mid_ms {mid_ms}"
                );
            }
        }
    }

    #[test]
    fn boundary_types_reject_invalid_values() {
        assert_eq!(DisplayMs::new(-1.0), Err(TemporalError::NegativeNotAllowed));
        assert_eq!(DisplayMs::new(f64::NAN), Err(TemporalError::NonFinite));
        assert_eq!(DisplayMs::new(f64::INFINITY), Err(TemporalError::NonFinite));
        assert_eq!(DisplayMs::new(MAX_WIRE_TIME_MS + 1.0), Err(TemporalError::Overflow));

        assert_eq!(SourceMs::new(-1.0), Err(TemporalError::NegativeNotAllowed));
        assert!(SourceMs::new_preroll(-41.708).is_ok());
        assert_eq!(ValidatedFrameRate::new(0, 1), Err(TemporalError::InvalidRate));
        assert_eq!(ValidatedFrameRate::new(24, 0), Err(TemporalError::InvalidRate));
        assert_eq!(ValidatedFrameRate::new(2000, 1), Err(TemporalError::InvalidRate));
    }

    #[test]
    fn speed_and_reverse_mapping_is_consistent() {
        let start = DisplayMs::new(1000.0).unwrap();
        let query = DisplayMs::new(1500.0).unwrap();
        let t_from = SourceMs::new(2000.0).unwrap();
        let t_to = SourceMs::new(6000.0).unwrap();

        // 0.5x forward: 2000 + 500 * 0.5 = 2250
        assert_eq!(
            source_time_for_display(query, start, t_from, t_to, 0.5, false).unwrap().as_f64(),
            2250.0
        );
        // 2x forward: 2000 + 500 * 2.0 = 3000
        assert_eq!(
            source_time_for_display(query, start, t_from, t_to, 2.0, false).unwrap().as_f64(),
            3000.0
        );
        // 2x reverse: 6000 - 500 * 2.0 = 5000
        assert_eq!(
            source_time_for_display(query, start, t_from, t_to, 2.0, true).unwrap().as_f64(),
            5000.0
        );
    }

    #[test]
    fn d07_rational_cfr_vfr_forward_reverse_preroll_and_long_duration() {
        let r24 = PositiveRational::new(24, 1).unwrap();
        let r20 = PositiveRational::new(20, 1).unwrap();
        let r23976 = PositiveRational::new(24000, 1001).unwrap();
        let r1x = PositiveRational::new(1, 1).unwrap();
        let r05x = PositiveRational::new(1, 2).unwrap();
        let r15x = PositiveRational::new(3, 2).unwrap();
        let r2x = PositiveRational::new(2, 1).unwrap();

        let cfr24 = SourceFrameMap::Cfr { fps: r24 };
        let src_in = RationalTime::from_ms_int(0);
        let src_out = RationalTime::from_ms_int(1000); // 24 frames: 0..23

        // 24fps CFR frame 0 & 1 at 1x forward
        assert_eq!(
            source_at(FrameIndex(0), r24, FrameIndex(0), src_in, src_out, r1x, false, &cfr24, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_frames(0, r24).unwrap()
        );
        assert_eq!(
            source_at(FrameIndex(1), r24, FrameIndex(0), src_in, src_out, r1x, false, &cfr24, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_frames(1, r24).unwrap()
        );

        // Mid-frame trim in=10ms -> grid stays at media origin (frame 0 start = 0)
        let mid_in = RationalTime::from_ms_int(10);
        assert_eq!(
            source_at(FrameIndex(0), r24, FrameIndex(0), mid_in, src_out, r1x, false, &cfr24, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_ms_int(0)
        );

        // Reverse at frame 0 -> last frame start before out (frame 23)
        let last23 = RationalTime::from_frames(23, r24).unwrap();
        assert_eq!(
            source_at(FrameIndex(0), r24, FrameIndex(0), src_in, src_out, r1x, true, &cfr24, PrerollPolicy::Reject).unwrap(),
            last23
        );

        // 2x forward and 2x reverse
        assert_eq!(
            source_at(FrameIndex(1), r24, FrameIndex(0), src_in, src_out, r2x, false, &cfr24, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_frames(2, r24).unwrap()
        );
        assert_eq!(
            source_at(FrameIndex(1), r24, FrameIndex(0), src_in, src_out, r2x, true, &cfr24, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_frames(21, r24).unwrap()
        );

        // 0.5x and 1.5x forward
        assert_eq!(
            source_at(FrameIndex(2), r24, FrameIndex(0), src_in, src_out, r05x, false, &cfr24, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_frames(1, r24).unwrap()
        );
        assert_eq!(
            source_at(FrameIndex(2), r24, FrameIndex(0), src_in, src_out, r15x, false, &cfr24, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_frames(3, r24).unwrap()
        );

        // 23.976 CFR at 10^9 frames: exact rational arithmetic, zero drift
        let cfr23976 = SourceFrameMap::Cfr { fps: r23976 };
        let big_out = RationalTime::from_frames(1_000_000_001, r23976).unwrap();
        assert_eq!(
            source_at(FrameIndex(1_000_000_000), r23976, FrameIndex(0), src_in, big_out, r1x, false, &cfr23976, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_frames(1_000_000_000, r23976).unwrap()
        );

        // VFR PTS [0, 30, 70, 110] ms, timeline 20/1 (50ms/frame)
        let vfr = SourceFrameMap::Vfr {
            pts: [0, 30, 70, 110].into_iter().map(RationalTime::from_ms_int).collect(),
            default_duration: RationalTime::from_ms_int(40),
        };
        let vfr_out = RationalTime::from_ms_int(150);
        assert_eq!(
            source_at(FrameIndex(1), r20, FrameIndex(0), src_in, vfr_out, r1x, false, &vfr, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_ms_int(30)
        );
        let vfr_out_110 = RationalTime::from_ms_int(110);
        assert_eq!(
            source_at(FrameIndex(0), r20, FrameIndex(0), src_in, vfr_out_110, r1x, true, &vfr, PrerollPolicy::Reject).unwrap(),
            RationalTime::from_ms_int(70)
        );

        // Exclusive out boundary -> OutOfRange
        assert_eq!(
            source_at(FrameIndex(24), r24, FrameIndex(0), src_in, src_out, r1x, false, &cfr24, PrerollPolicy::Reject),
            Err(TimeMapError::OutOfRange)
        );

        // Preroll Reject vs Clamp
        assert_eq!(
            source_at(FrameIndex(0), r24, FrameIndex(5), src_in, src_out, r1x, false, &cfr24, PrerollPolicy::Reject),
            Err(TimeMapError::BeforeClipStart)
        );
        assert_eq!(
            source_at(FrameIndex(0), r24, FrameIndex(5), src_in, src_out, r1x, false, &cfr24, PrerollPolicy::Clamp).unwrap(),
            RationalTime::from_ms_int(0)
        );
    }

    #[test]
    fn d07_ms_to_timeline_frame_and_audio_source_at_ties_to_even() {
        let r24 = PositiveRational::new(24, 1).unwrap();
        let r10 = PositiveRational::new(10, 1).unwrap();
        // 10fps -> 100ms/frame; 50ms -> 0.5 -> ties to even -> 0; 150ms -> 1.5 -> 2
        assert_eq!(ms_to_timeline_frame(50.0, r10).unwrap(), FrameIndex(0));
        assert_eq!(ms_to_timeline_frame(150.0, r10).unwrap(), FrameIndex(2));
        assert_eq!(ms_to_timeline_frame(-1.0, r24), Err(TimeMapError::BeforeClipStart));
        assert_eq!(ms_to_timeline_frame(f64::NAN, r24), Err(TimeMapError::NonFinite));

        // 48 kHz audio: elapsed = 1000/48 ms (20.8333... ms) -> 1000 samples
        let r1x = PositiveRational::new(1, 1).unwrap();
        let elapsed = RationalTime::new(1000, 48).unwrap();
        assert_eq!(audio_source_at(0, 48_000, 48_000, r1x, elapsed, false).unwrap(), 1000);
        assert_eq!(audio_source_at(0, 48_000, 48_000, r1x, RationalTime::from_ms_int(0), true).unwrap(), 47_999);
    }
}
