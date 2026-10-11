//! Vendored donor math: Generate (Gradient / 4-Color Gradient).
//!
//! Sources:
//! - `filmcraft-main/crates/render/src/vfx/stylize.rs:305-338`
//!   (`gradient`: linear / radial / reflected / diamond ramp with midpoint
//!   and scatter)
//! - `filmcraft-main/crates/render/src/effects.rs:348-367`
//!   (`four_color_gradient`: inverse-distance weighting of 4 corner colours)
//!
//! Donor defs: `filmcraft-main/crates/project/src/effect/vfx.rs:390-405`
//! (gradient `start,start_color,end,end_color,shape,scatter,midpoint,
//! blend`; auto points start (0.5, 0.0), end (0.5, 1.0) per `:64-65`) and
//! `filmcraft-main/crates/project/src/effect.rs:728-740` (four_color
//! `c1..c4,blend,opacity`).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: shared scalars (hash01, lerp3, dec, EOTF) live in
//! `super::stylize` (same donor originals) and are reused here. Pixel loops
//! run in linear-light premultiplied `f32` through the renderer's
//! `load/store_linear_premult` pair.

use super::stylize::{dec, hash01, lerp3};

/// Gradient parameter `t` 0..1 before midpoint shaping, donor
/// (`stylize.rs:323-328`). `shape`: 0 linear, 1 radial, 2 reflected,
/// 3 diamond. `along`/`across` are the start-relative coords projected on
/// the start→end vector (normalised by `l2`), `r` the radial distance,
/// `l` the vector length.
#[inline]
pub fn gradient_t(shape: u32, along: f32, across: f32, r: f32, l: f32) -> f32 {
    match shape {
        1 => r / l,
        2 => along.abs(),
        3 => along.abs() + across.abs(),
        _ => along,
    }
}

/// Midpoint gamma shaping, donor (`stylize.rs:314,332`): `mid` is the
/// 0..1 midpoint, `t` the clamped parameter (scatter already applied).
#[inline]
pub fn gradient_shaped_t(t: f32, mid: f32) -> f32 {
    let mid = mid.clamp(0.01, 0.99);
    let gamma = (0.5f32).ln() / mid.ln();
    t.clamp(0.0, 1.0).powf(gamma)
}

/// Scatter jitter added to `t`, donor (`stylize.rs:329-331`).
#[inline]
pub fn gradient_scatter(x: usize, y: usize, scatter: f32) -> f32 {
    if scatter > 0.0 {
        (hash01(x as i64, y as i64, 0, 13) - 0.5) * scatter * 0.1
    } else {
        0.0
    }
}

/// Gradient colour at shaped `t` (linear), donor (`stylize.rs:333-335`).
/// Colours are sRGB-encoded params; alpha interpolates linearly.
pub fn gradient_color(sc: [f32; 4], ec: [f32; 4], t: f32) -> [f32; 4] {
    let c = dec(lerp3([sc[0], sc[1], sc[2]], [ec[0], ec[1], ec[2]], t));
    let a = sc[3] + (ec[3] - sc[3]) * t;
    [c[0] * a, c[1] * a, c[2] * a, a]
}

/// Four-color inverse-distance mix (linear), donor (`effects.rs:354-366`).
/// `pts` are the four fixed relative anchors
/// (0.25/0.75 × 0.25/0.75); `blend_exp = 1 + blend/100`.
pub fn four_color_mix(
    cs: [[f32; 4]; 4],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    blend_exp: f32,
) -> [f32; 3] {
    let pts = [
        (0.25 * w, 0.25 * h),
        (0.75 * w, 0.25 * h),
        (0.25 * w, 0.75 * h),
        (0.75 * w, 0.75 * h),
    ];
    let mut acc = [0.0f32; 3];
    let mut wsum = 0.0;
    for (i, p) in pts.iter().enumerate() {
        let d = ((x - p.0).powi(2) + (y - p.1).powi(2)).sqrt().max(1.0);
        let wgt = 1.0 / d.powf(blend_exp);
        for k in 0..3 {
            acc[k] += cs[i][k] * wgt;
        }
        wsum += wgt;
    }
    dec(acc.map(|v| v / wsum))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradient_shapes_match_donor_branches() {
        // Linear: along; radial: r/l; reflected: |along|; diamond: |a|+|c|.
        assert_eq!(gradient_t(0, 0.3, 0.9, 5.0, 10.0), 0.3);
        assert_eq!(gradient_t(1, 0.3, 0.9, 5.0, 10.0), 0.5);
        assert_eq!(gradient_t(2, -0.3, 0.9, 5.0, 10.0), 0.3);
        assert!((gradient_t(3, 0.3, 0.4, 5.0, 10.0) - 0.7).abs() < 1e-6);
    }

    #[test]
    fn midpoint_gamma_maps_mid_to_half() {
        // By construction t=mid maps to 0.5 for any mid.
        for mid in [0.2, 0.5, 0.8] {
            let t = gradient_shaped_t(mid, mid);
            assert!((t - 0.5).abs() < 1e-6, "mid {mid}: {t}");
        }
    }

    #[test]
    fn scatter_zero_is_zero_and_bounded() {
        assert_eq!(gradient_scatter(3, 7, 0.0), 0.0);
        for i in 0..32 {
            let s = gradient_scatter(i, i * 2, 1.0);
            assert!(s.abs() <= 0.05, "{s}");
        }
    }

    #[test]
    fn four_color_centroid_is_average() {
        // At the frame center all four anchors are equidistant: mean colour.
        let cs = [
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0, 1.0],
        ];
        let m = four_color_mix(cs, 50.0, 50.0, 100.0, 100.0, 2.0);
        // Mean in sRGB param space is (0.5, 0.5, 0.5); linear dec(0.5).
        let e = super::super::stylize::srgb_to_linear(0.5);
        for k in 0..3 {
            assert!((m[k] - e).abs() < 1e-4, "{m:?}");
        }
    }
}
