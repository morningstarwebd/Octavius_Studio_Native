//! Time-domain adapters: Octavius `f64` milliseconds <-> donor `Tick(i64)`.
//!
//! ## The three clocks (must not be conflated)
//!
//! * **Timeline time** — milliseconds since the sequence start. This is where
//!   the playhead lives and where clips are placed (`Clip.display.from`).
//! * **Clip-local time** — milliseconds since this clip's own start:
//!   `clip_local = max(0, timeline - display.from)`. Octavius stores effect
//!   keyframes in this domain.
//! * **Source-media time** — which moment of the original file is read, after
//!   trim, speed and reverse. Donor kernels evaluate keyframes in this domain.
//!
//! ## Donor domain finding (blocking review item, resolved here)
//!
//! * Donor `Keyframe.time` is documented as "time relative to the start of the
//!   track item (clip time)"
//!   (`filmcraft-main/crates/project/src/keyframe.rs:145-146`), while the
//!   edit layer states "keyframes are stored in media time, so trims/splits
//!   never need to move them" (`filmcraft-main/crates/edit/src/lib.rs:16`).
//! * The renderer builds `FxCtx { t: item.effect_time_at(t), .. }`
//!   (`filmcraft-main/crates/render/src/lib.rs:221-232`,
//!   `crates/render/src/vfx/mod.rs:98-107`), where `effect_time_at`
//!   returns **media time**: `source_in + scaled(timeline - item.start)`,
//!   mirrored when reversed
//!   (`filmcraft-main/crates/project/src/lib.rs:626-642`).
//! * `EffectInstance::f64_at(id, t)` samples params at that tick
//!   (`filmcraft-main/crates/project/src/effect.rs:133-135`).
//!
//! Conclusion: `FxCtx.t` is **media-domain**, not clip-local. Passing Octavius
//! clip-local milliseconds through a bare `ms -> tick` scale is correct only
//! for untrimmed, speed-1, forward clips placed at any timeline offset. For
//! trimmed, resped or reversed clips the adapter must apply trim/speed/reverse
//! identically for keyframe import **and** per-frame evaluation — otherwise an
//! effect animates correctly at timeline zero and drifts everywhere else.
//!
//! The Twirl-first integration sidesteps donor keyframe import entirely:
//! Octavius samples its own keyframes at clip-local time (existing
//! `effect_eval` path) and hands the kernel static per-frame values. Full
//! donor `Param` import must use [`clip_local_to_media_tick`] for both the
//! keyframe times and the evaluation tick, covered by the tests below.

use thiserror::Error;

/// Ticks per second. Mirrors the donor constant
/// (`filmcraft-main/crates/time/src/lib.rs:20`); kept as a local const so
/// this crate does not drag the donor workspace (edition 2024, resolver v3)
/// into the Octavius engine workspace as a dependency.
pub const TICKS_PER_SECOND_I128: i128 = 254_016_000_000;

#[derive(Error, Debug, PartialEq)]
pub enum TimeError {
    #[error("timestamp is NaN, infinite or negative: {0}")]
    OutOfRange(f64),
    #[error("timestamp overflows the i64 tick range")]
    Overflow,
}

/// Arbitrary milliseconds (keyframe times, effect times) -> donor tick.
///
/// Scales directly — never via a frame number, so in-between times keep full
/// precision. Rejects NaN/infinite/negative inputs **and** values that would
/// overflow `i64` once scaled.
pub fn ms_to_tick(ms: f64) -> Result<i64, TimeError> {
    if !ms.is_finite() || ms < 0.0 {
        return Err(TimeError::OutOfRange(ms));
    }
    let scaled = ms / 1000.0 * TICKS_PER_SECOND_I128 as f64;
    if scaled >= i64::MAX as f64 {
        return Err(TimeError::Overflow);
    }
    Ok(scaled.round() as i64)
}

/// Donor tick -> Octavius milliseconds.
pub fn tick_to_ms(tick: i64) -> f64 {
    tick as f64 / TICKS_PER_SECOND_I128 as f64 * 1000.0
}

/// Timeline milliseconds -> clip-local milliseconds.
pub fn timeline_to_clip_local(timeline_ms: f64, display_from_ms: f64) -> f64 {
    (timeline_ms - display_from_ms).max(0.0)
}

/// Clip-local milliseconds -> timeline milliseconds (keyframe display path).
pub fn clip_local_to_timeline(clip_local_ms: f64, display_from_ms: f64) -> f64 {
    clip_local_ms + display_from_ms
}

/// Rational frame-rate conversion, for **frame indices only** (never for
/// keyframe/effect times). `frame_tick(index, num, den)` is the donor tick of
/// output frame `index` at `num/den` fps.
pub fn frame_tick(frame_index: i64, fps_num: i64, fps_den: i64) -> Result<i64, TimeError> {
    if frame_index < 0 || fps_num <= 0 || fps_den <= 0 {
        return Err(TimeError::OutOfRange(frame_index as f64));
    }
    let tick = frame_index as i128 * TICKS_PER_SECOND_I128 * fps_den as i128 / (fps_num as i128);
    i64::try_from(tick).map_err(|_| TimeError::Overflow)
}

/// Clip-local milliseconds -> donor **media-domain** tick.
///
/// Mirrors `TrackItem::moving_source_time_at`
/// (`filmcraft-main/crates/project/src/lib.rs:634-642`):
/// `source_in + |speed| * clip_local`, mirrored around the consumed media
/// span when reversed. `source_in_ms` is the trim offset (`Clip.trim.from`),
/// `speed` is the signed playback rate (negative = reverse), `duration_ms`
/// is the clip's media span (`Clip.display` length).
pub fn clip_local_to_media_tick(
    clip_local_ms: f64,
    source_in_ms: f64,
    speed: f64,
    duration_ms: f64,
) -> Result<i64, TimeError> {
    if !clip_local_ms.is_finite()
        || !source_in_ms.is_finite()
        || !speed.is_finite()
        || !duration_ms.is_finite()
        || clip_local_ms < 0.0
        || source_in_ms < 0.0
        || speed == 0.0
        || duration_ms < 0.0
    {
        return Err(TimeError::OutOfRange(clip_local_ms));
    }
    let scaled = clip_local_ms * speed.abs();
    let media_ms = if speed < 0.0 {
        source_in_ms + duration_ms * speed.abs() - scaled
    } else {
        source_in_ms + scaled
    };
    ms_to_tick(media_ms.max(0.0))
}

/// Clip-relative seconds for animated generators (noise/strobe/wave phase).
/// Mirrors `seconds: (t - item.start).seconds()` in the donor render path
/// (`filmcraft-main/crates/render/src/lib.rs:226`).
pub fn clip_local_to_seconds(clip_local_ms: f64) -> f64 {
    clip_local_ms.max(0.0) / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arbitrary_ms_keep_precision_without_frame_snapping() {
        // 1001/30000 fps frame boundary sits at ~33.3667ms; a keyframe at
        // 40ms must NOT snap to it.
        let tick = ms_to_tick(40.0).unwrap();
        let back = tick_to_ms(tick);
        assert!(
            (back - 40.0).abs() < 1e-6,
            "round-trip lost precision: {back}"
        );
        let frame_boundary = 1000.0 / (30000.0 / 1001.0);
        assert!((back - frame_boundary).abs() > 1.0);
    }

    #[test]
    fn offset_clip_keyframe_converts_by_display_from() {
        // Clip starts at timeline 1000ms; playhead 1500ms -> clip-local 500ms.
        assert_eq!(timeline_to_clip_local(1500.0, 1000.0), 500.0);
        assert_eq!(clip_local_to_timeline(500.0, 1000.0), 1500.0);
        assert_eq!(timeline_to_clip_local(500.0, 1000.0), 0.0);
    }

    #[test]
    fn non_integer_frame_rates_round_trip() {
        for (num, den) in [
            (24000, 1001),
            (30000, 1001),
            (60000, 1001),
            (24, 1),
            (30, 1),
        ] {
            let t0 = frame_tick(0, num, den).unwrap();
            let t1 = frame_tick(1, num, den).unwrap();
            assert_eq!(t0, 0);
            assert!(t1 > 0, "fps {num}/{den}: first frame tick must advance");
            let t100 = frame_tick(100, num, den).unwrap();
            assert_eq!(t100, t1 * 100, "frame ticks must scale linearly");
        }
    }

    #[test]
    fn media_tick_identity_for_plain_clips() {
        // Untrimmed speed-1 forward clip: media tick == clip-local tick, so a
        // clip at any timeline offset animates identically.
        let local = ms_to_tick(500.0).unwrap();
        let media = clip_local_to_media_tick(500.0, 0.0, 1.0, 2000.0).unwrap();
        assert_eq!(local, media);
    }

    #[test]
    fn media_tick_accounts_for_trim_speed_reverse() {
        // Trimmed 1000ms, 2x speed: 250ms clip-local reads 1000 + 500 = 1500ms.
        let media = clip_local_to_media_tick(250.0, 1000.0, 2.0, 2000.0).unwrap();
        assert_eq!(media, ms_to_tick(1500.0).unwrap());
        // Reversed: 0ms clip-local reads the media end.
        let fwd_end = clip_local_to_media_tick(2000.0, 0.0, 1.0, 2000.0).unwrap();
        let rev_start = clip_local_to_media_tick(0.0, 0.0, -1.0, 2000.0).unwrap();
        assert_eq!(rev_start, fwd_end);
    }

    #[test]
    fn invalid_and_overflowing_inputs_rejected() {
        assert!(matches!(
            ms_to_tick(f64::NAN),
            Err(TimeError::OutOfRange(_))
        ));
        assert!(matches!(
            ms_to_tick(f64::INFINITY),
            Err(TimeError::OutOfRange(_))
        ));
        assert!(matches!(ms_to_tick(-1.0), Err(TimeError::OutOfRange(_))));
        assert_eq!(ms_to_tick(1e18), Err(TimeError::Overflow));
        assert_eq!(
            frame_tick(-1, 30000, 1001),
            Err(TimeError::OutOfRange(-1.0))
        );
        assert_eq!(frame_tick(1, 0, 1), Err(TimeError::OutOfRange(1.0)));
        assert_eq!(
            clip_local_to_media_tick(100.0, 0.0, 0.0, 1000.0),
            Err(TimeError::OutOfRange(100.0))
        );
    }
}
