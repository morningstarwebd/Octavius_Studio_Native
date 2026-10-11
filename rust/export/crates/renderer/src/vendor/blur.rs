//! Vendored donor math: Blur & Sharpen (Bokeh / Channel / Compound / Focus).
//!
//! Source: `filmcraft-main/crates/render/src/vfx/blur.rs` (full file, 195 lines)
//! with `gaussian`/`gaussian_boxes`/`box_blur` from
//! `filmcraft-main/crates/render/src/effects.rs:699-812` and `smoothstep`,
//! `luma` from `filmcraft-main/crates/render/src/vfx/mod.rs`.
//!
//! Donor params (see `filmcraft-main/crates/project/src/effect/vfx.rs:212-262`):
//! bokeh `amount,shape,rotation,highlight,threshold`; channel
//! `red,green,blue,alpha,repeat_edge,dimensions`; compound
//! `layer,max,stretch,invert`; focus
//! `shape,center,angle,size,feather,amount,show`.
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: donor operates on linear-light premultiplied `Image` with a
//! `FxCtx` (px_scale, env tracks). Octavius operates on straight-alpha sRGB
//! `u8` buffers at native resolution (px_scale = 1). This module holds the
//! verbatim sampling math (iris tap layout, per-channel axes, variable-blur
//! level stack, focus distance field); the renderer owns pixel conversion and
//! calls `ner_effects::blur::gaussian_blur` for the Gaussian stages, exactly
//! as the donor calls its own `gaussian`. Compound blur's cross-track `layer`
//! input is NOT adopted here: Octavius scope is own-luminance mapping only
//! (donor `layer > 0` requires the donor timeline env); requesting another
//! track is an explicit Unsupported, not a silent substitution.

use std::f32::consts::TAU;

/// Radius of a regular `n`-gon (circumradius 1, rotated by `rot`) in direction
/// `theta`; `n == 0` is a circle. Verbatim donor (`blur.rs:11-18`).
pub fn poly_radius(n: u32, theta: f32, rot: f32) -> f32 {
    if n == 0 {
        return 1.0;
    }
    let seg = TAU / n as f32;
    let a = (theta - rot).rem_euclid(seg) - seg / 2.0;
    (std::f32::consts::PI / n as f32).cos() / a.cos()
}

/// Iris tap offsets for Bokeh, in working pixels. Verbatim donor ring layout
/// (`blur.rs:52-62`): center tap + `rings = clamp(ceil(r),1,12)` rings,
/// `max(ring*8,6)` taps per ring, staggered half-step on odd rings, radius
/// scaled by `poly_radius`. `None` when `radius < 0.5` (donor early return).
pub fn bokeh_taps(radius_px: f32, sides: u32, rot_rad: f32) -> Option<Vec<(f32, f32)>> {
    if !(radius_px >= 0.5) || !radius_px.is_finite() {
        return None;
    }
    let rings = (radius_px.ceil() as usize).clamp(1, 12);
    let mut taps: Vec<(f32, f32)> = vec![(0.0, 0.0)];
    for ring in 1..=rings {
        let rad = radius_px * ring as f32 / rings as f32;
        let n = (ring * 8).max(6);
        for i in 0..n {
            let th = TAU * (i as f32 + 0.5 * (ring % 2) as f32) / n as f32;
            let pr = rad * poly_radius(sides, th, rot_rad);
            taps.push((th.cos() * pr, th.sin() * pr));
        }
    }
    Some(taps)
}

/// Map donor iris-shape choice index to polygon sides. Donor table
/// (`blur.rs:27`): `[0,3,4,5,6,8][choice.min(5)]`.
pub fn bokeh_sides(choice: f32) -> u32 {
    [0u32, 3, 4, 5, 6, 8][(choice as usize).min(5)]
}

/// smoothstep, verbatim donor (`vfx/mod.rs`).
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// sRGB 0..1 luminance (donor `luma` on the encoded signal).
pub fn luma_srgb(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Variable-blur level stack, verbatim donor (`blur.rs:109`).
pub const VARIABLE_LEVELS: [f32; 5] = [0.0, 0.125, 0.25, 0.5, 1.0];

/// Interpolate within the level stack for a per-pixel amount 0..1, verbatim
/// donor (`blur.rs:122-130`). Returns `(lower_index, upper_index, t)`.
pub fn variable_mix(amount: f32) -> (usize, usize, f32) {
    let a = amount.clamp(0.0, 1.0);
    let i = VARIABLE_LEVELS
        .iter()
        .position(|&l| l > a)
        .unwrap_or(VARIABLE_LEVELS.len() - 1)
        .max(1)
        .min(VARIABLE_LEVELS.len() - 1);
    let (l0, l1) = (VARIABLE_LEVELS[i - 1], VARIABLE_LEVELS[i]);
    let t = ((a - l0) / (l1 - l0)).clamp(0.0, 1.0);
    (i - 1, i, t)
}

/// Focus distance field 0..1, verbatim donor (`blur.rs:173-177`).
/// `(dx,dy)` in pixels from focus center; linear uses the perpendicular
/// distance to the focus line, radial uses Euclidean distance.
pub fn focus_field(
    dx: f64,
    dy: f64,
    linear: bool,
    angle_sin: f64,
    angle_cos: f64,
    size_px: f64,
    feather_px: f64,
) -> f32 {
    let d = if linear {
        (-dx * angle_sin + dy * angle_cos).abs()
    } else {
        dx.hypot(dy)
    };
    (((d - size_px) / feather_px.max(1.0)).clamp(0.0, 1.0)) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bokeh_identity_below_half_pixel() {
        assert!(bokeh_taps(0.49, 0, 0.0).is_none());
        assert!(bokeh_taps(0.5, 0, 0.0).is_some());
    }

    #[test]
    fn bokeh_shape_table_matches_donor() {
        assert_eq!(
            [
                bokeh_sides(0.0),
                bokeh_sides(1.0),
                bokeh_sides(5.0),
                bokeh_sides(99.0)
            ],
            [0, 3, 8, 8]
        );
    }

    #[test]
    fn variable_mix_endpoints() {
        assert_eq!(variable_mix(0.0), (0, 1, 0.0));
        let (_, _, t) = variable_mix(1.0);
        assert!((t - 1.0).abs() < 1e-6);
    }

    #[test]
    fn focus_field_inside_is_zero_outside_is_one() {
        assert_eq!(focus_field(0.0, 0.0, false, 0.0, 1.0, 100.0, 10.0), 0.0);
        assert_eq!(focus_field(500.0, 0.0, false, 0.0, 1.0, 100.0, 10.0), 1.0);
    }
}
