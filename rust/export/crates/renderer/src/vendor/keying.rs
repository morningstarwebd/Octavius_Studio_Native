//! Vendored donor math: Keying (Ultra Key / Color Key / Luma Key).
//!
//! Source: `filmcraft-main/crates/render/src/vfx/color.rs:261-365`
//! (`ultra_key`, the routed implementation — `vfx/mod.rs:466` dispatches
//! `"ultra_key"` here, NOT to `effects.rs::key()`), `effects.rs:327-347`
//! (`color_key` dispatch, `luma_key` arm) and `:530-576` (`key()`, used only
//! by `color_key`), with `enc`/`dec` at `:72-78`.
//! Donor defs: `filmcraft-main/crates/project/src/effect.rs:688-727`.
//! Color helpers: `filmcraft-main/crates/color/src/lib.rs:153-158`
//! (`rgb_to_ycbcr` Bt709), `:257-295` (`rgb_to_hsl`, `hsl_to_rgb`).
//!
//! Donor params: ultra `key_color,output,setting,transparency,highlight,
//! shadow,tolerance,pedestal,choke,soften,spill`; color
//! `color,tolerance,thin,feather`; luma `threshold,cutoff`.
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: donor works on linear-light premultiplied pixels and converts
//! to sRGB (`enc`) before keying. Octavius buffers are straight-alpha sRGB
//! `u8`, so keying runs directly in sRGB space with the same BT.709 matrix
//! and the same projection/keyness/gain/pedestal/matte-cleanup/spill
//! formulas; premultiplication is a straight scale by the output alpha.
//! Donor-only advanced params absent from the donor def (`contrast`,
//! `mid_point`, `desaturate`, `range`, `spill_luma`, `cc_*`) stay at their
//! neutral values, exactly as the donor does when they are unset. `thin` is
//! accepted and ignored because the donor implementation never consumes it.
//! Cleanup blurs (choke/soften) run through the host Gaussian on the alpha
//! plane, documented in the renderer.

/// BT.709 YCbCr from sRGB 0..1 (donor `filmcraft_color::rgb_to_ycbcr`, Matrix::Bt709).
/// Bt709: kr=0.2126, kb=0.0722 → Cb=(b-y)/1.8556, Cr=(r-y)/1.5748.
pub fn rgb_to_ycbcr_bt709(r: f32, g: f32, b: f32) -> [f32; 3] {
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    [y, (b - y) / 1.8556, (r - y) / 1.5748]
}

/// RGB 0..1 → HSL, h in 0..1 (donor `filmcraft_color::rgb_to_hsl`).
pub fn rgb_to_hsl(r: f32, g: f32, b: f32) -> [f32; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-7 {
        return [0.0, 0.0, l];
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    [h / 6.0, s, l]
}

/// HSL → RGB 0..1 (donor `filmcraft_color::hsl_to_rgb`).
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s <= 0.0 {
        return [l, l, l];
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

/// smoothstep (donor `vfx/mod.rs:231`).
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Donor tolerance/softness shaping for the simple `key()` path
/// (`effects.rs:534-539`, used only by `color_key`).
/// Returns `(tolerance, softness)`.
pub fn key_alpha_params(tolerance: f32, feather: f32) -> (f32, f32) {
    (tolerance / 255.0 * 0.6 + 0.01, feather / 50.0 * 0.2 + 0.01)
}

/// Chroma distance with the donor's luma coupling (`effects.rs:553`, `color_key`).
pub fn chroma_distance(ycc: [f32; 3], kycc: [f32; 3]) -> f32 {
    ((ycc[1] - kycc[1]).powi(2) + (ycc[2] - kycc[2]).powi(2)).sqrt()
        + (ycc[0] - kycc[0]).abs() * 0.15
}

/// Alpha 0..1 from distance (`effects.rs:554`, `color_key`).
pub fn key_alpha(distance: f32, tolerance: f32, softness: f32) -> f32 {
    ((distance - tolerance) / softness.max(1e-6)).clamp(0.0, 1.0)
}

/// Ultra-key matte parameters from `color.rs:267-278`: setting multipliers,
/// tolerance, pedestal, gain. Returns `(tol, pedestal, gain)`.
pub fn ultra_matte_params(
    setting_idx: f32,
    tolerance_pct: f32,
    transparency_pct: f32,
    pedestal_pct: f32,
) -> (f32, f32, f32) {
    let (g_mul, ped_mul) = match setting_idx as u32 {
        1 => (0.85, 0.7),
        2 => (1.2, 1.5),
        _ => (1.0, 1.0),
    };
    let tol = 0.08 + tolerance_pct / 100.0 * 0.5;
    let pedestal = (pedestal_pct / 100.0 * 0.3 * ped_mul).min(0.9);
    let gain = (1.0 + 2.0 * transparency_pct / 100.0) * g_mul;
    (tol, pedestal, gain)
}

/// Ultra-key per-pixel matte 0..1 (`color.rs:290-303`): chroma projection
/// against the key color with luma-coupled highlight/shadow recovery.
#[allow(clippy::too_many_arguments)]
pub fn ultra_keyness(
    ycc: [f32; 3],
    kycc: [f32; 3],
    kmag2: f32,
    tol: f32,
    pedestal: f32,
    gain: f32,
    highlight: f32,
    shadow: f32,
) -> f32 {
    let proj = (ycc[1] * kycc[1] + ycc[2] * kycc[2]) / kmag2;
    let perp = ((ycc[1] - proj * kycc[1]).powi(2) + (ycc[2] - proj * kycc[2]).powi(2)).sqrt()
        / kmag2.sqrt();
    let keyness = proj.clamp(0.0, 1.5) * (1.0 - smoothstep(0.0, tol, perp));
    let mut m = (1.0 - keyness * gain).clamp(0.0, 1.0);
    m += (ycc[0] - kycc[0]).max(0.0) * highlight * 2.0 * keyness.min(1.0);
    m += (kycc[0] - ycc[0]).max(0.0) * shadow * 2.0 * keyness.min(1.0);
    ((m.clamp(0.0, 1.0) - pedestal) / (1.0 - pedestal)).clamp(0.0, 1.0)
}

/// Ultra-key spill suppression + foreground color correction, verbatim donor
/// (`filmcraft-main/crates/render/src/vfx/color.rs:324-351`).
/// `v` is the sRGB 0..1 foreground triple (donor `enc(unpremul)` domain —
/// identical to the host straight-alpha sRGB buffer, so no conversion).
/// `range/desat/sluma` are 0..1 fractions; `cc_*` is neutral unless the
/// caller passes non-default saturation (1.0), hue rotation (0.0) or
/// luminance gain (1.0).
#[allow(clippy::too_many_arguments)]
pub fn ultra_spill_correct(
    mut v: [f32; 3],
    dom: usize,
    spill: f32,
    range: f32,
    desat: f32,
    sluma: f32,
    cc_sat: f32,
    cc_hue: f32,
    cc_lum: f32,
) -> [f32; 3] {
    let (o1, o2) = (v[(dom + 1) % 3], v[(dom + 2) % 3]);
    // Donor `:334`: limit blends max toward the mean as range opens.
    let limit = o1.max(o2) * (1.0 - range) + (o1 + o2) * 0.5 * range;
    let excess = (v[dom] - limit).max(0.0);
    if excess > 0.0 && spill > 0.0 {
        let l0 = 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
        v[dom] -= excess * spill;
        let lm = 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
        // Donor `:341`: desaturate around the post-spill luma, scaled by
        // `min(excess * 4, 1)` so clean pixels are untouched.
        let k = 1.0 - desat * (excess * 4.0).min(1.0);
        v = [
            lm + (v[0] - lm) * k,
            lm + (v[1] - lm) * k,
            lm + (v[2] - lm) * k,
        ];
        // Donor `:342-343`: luma compensation puts back `sluma` of the
        // brightness lost to the spill subtraction.
        let comp = (l0 - lm) * sluma;
        v = [v[0] + comp, v[1] + comp, v[2] + comp];
    }
    // Donor `:345-351`: foreground color correction (hue rotate, sat/lum gain).
    if (cc_sat - 1.0).abs() > 1e-4 || cc_hue.abs() > 1e-6 || (cc_lum - 1.0).abs() > 1e-4 {
        let mut h = rgb_to_hsl(
            v[0].clamp(0.0, 1.0),
            v[1].clamp(0.0, 1.0),
            v[2].clamp(0.0, 1.0),
        );
        h[0] = (h[0] + cc_hue).rem_euclid(1.0);
        h[1] = (h[1] * cc_sat).clamp(0.0, 1.0);
        h[2] = (h[2] * cc_lum).clamp(0.0, 1.0);
        v = hsl_to_rgb(h[0], h[1], h[2]);
    }
    v
}

/// Ultra-key matte contrast around the mid point, verbatim donor
/// (`color.rs:319-322`): `g = 1 + contrast * 4`, `a = (a - mid) * g + mid`.
/// Both inputs are 0..1 fractions; `contrast = 0` is the identity.
pub fn ultra_contrast(a: f32, contrast: f32, mid: f32) -> f32 {
    if contrast <= 0.0 {
        return a;
    }
    let g = 1.0 + contrast * 4.0;
    ((a - mid) * g + mid).clamp(0.0, 1.0)
}

/// Luma-key alpha 0..1, verbatim donor (`effects.rs:334-343`): sRGB luma
/// against `cutoff..threshold` with a smooth ramp between.
pub fn luma_alpha(luma_srgb: f32, threshold_pct: f32, cutoff_pct: f32) -> f32 {
    let th = threshold_pct / 100.0;
    let cut = cutoff_pct / 100.0;
    if luma_srgb <= cut {
        0.0
    } else if luma_srgb >= th.max(cut + 1e-3) {
        1.0
    } else {
        (luma_srgb - cut) / (th - cut).max(1e-3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_color_keys_out() {
        let k = rgb_to_ycbcr_bt709(0.0, 0.8, 0.2);
        let (tol, soft) = key_alpha_params(50.0, 0.0);
        assert_eq!(key_alpha(chroma_distance(k, k), tol, soft), 0.0);
    }

    #[test]
    fn ultra_keyness_keys_the_key_color_itself() {
        let k = rgb_to_ycbcr_bt709(0.0, 0.8, 0.2);
        let kmag2 = (k[1] * k[1] + k[2] * k[2]).max(1e-6);
        let (tol, ped, gain) = ultra_matte_params(0.0, 50.0, 45.0, 10.0);
        let a = ultra_keyness(k, k, kmag2, tol, ped, gain, 0.1, 0.5);
        assert!(a < 0.05, "key color must key out, got {a}");
        // Far color survives.
        let w = rgb_to_ycbcr_bt709(1.0, 1.0, 1.0);
        let a = ultra_keyness(w, k, kmag2, tol, ped, gain, 0.1, 0.5);
        assert!(a > 0.95, "white must survive, got {a}");
    }

    #[test]
    fn hsl_round_trips_primaries() {
        for (r, g, b) in [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)] {
            let h = rgb_to_hsl(r, g, b);
            let o = hsl_to_rgb(h[0], h[1], h[2]);
            assert!(
                (o[0] - r).abs() + (o[1] - g).abs() + (o[2] - b).abs() < 1e-5,
                "hsl round trip failed for {r},{g},{b}"
            );
        }
    }

    #[test]
    fn luma_ramp_endpoints() {
        assert_eq!(luma_alpha(0.0, 80.0, 20.0), 0.0);
        assert_eq!(luma_alpha(1.0, 80.0, 20.0), 1.0);
        assert!((luma_alpha(0.5, 80.0, 20.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn spill_range_blends_limit_toward_mean() {
        // Donor `color.rs:334`: range=0 limits against the channel max,
        // range=1 against the mean of the other two.
        let v = [0.9, 0.5, 0.5];
        let a = ultra_spill_correct(v, 0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0);
        assert!(
            (a[0] - 0.5).abs() < 1e-6,
            "range 0 pulls red to max, got {a:?}"
        );
        let b = ultra_spill_correct(v, 0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0);
        assert!(
            (b[0] - 0.5).abs() < 1e-6,
            "range 1 pulls red to mean, got {b:?}"
        );
    }

    #[test]
    fn spill_zero_leaves_pixels_untouched() {
        let v = [0.9, 0.2, 0.3];
        let o = ultra_spill_correct(v, 0, 0.0, 0.5, 0.25, 0.5, 1.0, 0.0, 1.0);
        assert_eq!(o, v, "spill 0 must be the identity, got {o:?}");
    }

    #[test]
    fn contrast_zero_is_identity() {
        assert_eq!(ultra_contrast(0.37, 0.0, 0.5), 0.37);
        // Full contrast around mid 0.5 pushes 0.6 outward: (0.6-0.5)*5+0.5 = 1.0.
        assert!((ultra_contrast(0.6, 1.0, 0.5) - 1.0).abs() < 1e-6);
    }
}
