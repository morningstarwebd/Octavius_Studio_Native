//! Vendored donor DISSOLVE transitions.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/dissolve.rs`
//! (99 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's dissolves are IMAGE-LEVEL: they paint a whole frame and some
//! of them resample A and B at positions other than the current pixel
//! (`mosaic_transition` samples at a block centre, `blur_dissolve` gathers a
//! BLURRED copy of A). Octavius's transition path is per-pixel, so this
//! module provides the donor's maths in the donor's colour space
//! (linear-light premultiplied `[f32; 4]`) and the RENDERER owns the bridge
//! and the sampling.
//!
//! The donor's maths is verbatim.
//!
//! License: MIT OR Apache-2.0, Ac 2026 ArtCraft Team and the FilmCraft
//! contributors.

use super::{add_light, fbm, luma, mix, perceptual_luma, scale4, smoothstep, Tx};

/// The donor's dissolve kinds, in the donor's own snake_case ids.
///
/// The renderer maps these onto Octavius's kebab-case kind strings.
pub const DONOR_IDS: &[&str] = &[
    "burn_alpha",
    "dip_to_color",
    "luma_fade",
    "non_additive_dissolve",
];

/// The donor's `burn_alpha` (donor `dissolve.rs:24-42`).
///
/// A burn-through: the dark areas of A and a noise field go first, the
/// burnt edge glows in `burn_color`, and B is revealed behind.
///
/// `a` and `b` are the donor's `t.pa(x, y)` and `t.pb(x, y)` - the A and B
/// samples at THIS pixel. `x`/`y` are the pixel centre.
pub fn burn_alpha(t: &Tx, a: [f32; 4], b: [f32; 4], x: f32, y: f32) -> [f32; 4] {
    let p = t.p;
    let col = t.color("burn_color");
    let soft = t.frac("softness").clamp(0.01, 1.0) * 0.3;
    let seed = t.seed();
    let scale = (220.0 * t.unit()).max(1.0);
    let thr = -soft + p * (1.0 + 2.0 * soft);
    let fade = (p * 10.0).min((1.0 - p) * 10.0).min(1.0);
    // burn order: dark areas of A and the noise go first
    let g = 0.55 * fbm(x / scale, y / scale, seed) + 0.45 * (1.0 - perceptual_luma(a));
    let d = g - thr; // < 0 burnt through
    let k = 1.0 - smoothstep(-soft * 0.3, soft * 0.3, d);
    let base = mix(a, b, k);
    let edge = (-(d / (soft * 0.6)).powi(2)).exp() * fade;
    let charred = if d > 0.0 {
        1.0 - 0.6 * (-(d / soft).powi(2)).exp() * fade
    } else {
        1.0
    };
    add_light(
        [base[0] * charred, base[1] * charred, base[2] * charred, base[3]],
        col,
        edge * 2.0,
    )
}

/// The donor's `dip_to_color` (donor `dissolve.rs:43-56`).
///
/// A holds for a moment in the middle, with the colour dipped through.
pub fn dip_to_color(t: &Tx, a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let p = t.p;
    let col = t.color("color");
    let hold = t.frac("hold").clamp(0.0, 0.9);
    let half = (1.0 - hold) / 2.0;
    if p < half {
        mix(a, col, p / half)
    } else if p > 1.0 - half {
        mix(col, b, (p - (1.0 - half)) / half)
    } else {
        col
    }
}

/// The donor's `luma_fade` (donor `dissolve.rs:57-68`).
///
/// The wipe boundary follows the LUMINANCE of one of the two frames, with a
/// soft edge.
pub fn luma_fade(t: &Tx, a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let p = t.p;
    let soft = t.frac("softness").clamp(0.005, 1.0) * 0.5;
    let from_b = t.choice("source") == 1;
    let inv = t.flag("invert");
    let thr = -soft + p * (1.0 + 2.0 * soft);
    let l = perceptual_luma(if from_b { b } else { a });
    let g = if inv { l } else { 1.0 - l };
    mix(a, b, smoothstep(-soft, soft, thr - g))
}

/// The donor's `non_additive_dissolve` (donor `dissolve.rs:89-96`).
///
/// Both frames are scaled by their own mix weight and the BRIGHTER one
/// wins - the classic non-additive dissolve.
pub fn non_additive_dissolve(t: &Tx, a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let p = t.p;
    let (ka, kb) = ((2.0 * (1.0 - p)).min(1.0), (2.0 * p).min(1.0));
    let a = scale4(a, ka);
    let b = scale4(b, kb);
    if luma(a) >= luma(b) {
        a
    } else {
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendor::transitions::Tx;
    use std::collections::HashMap;

    fn map(params: &[(&str, f64)]) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for (k, v) in params {
            m.insert((*k).to_string(), *v);
        }
        m
    }

    fn tx<'a>(p: f32, params: &'a HashMap<String, f64>) -> Tx<'a> {
        Tx {
            p,
            params,
            w: 64,
            h: 64,
        }
    }

    const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

    #[test]
    fn the_colour_bridge_round_trips_a_byte_pixel() {
        // The donor's maths is LINEAR-LIGHT PREMULTIPLIED, so the bridge
        // (decode sRGB -> linear -> premultiply, then the inverse) must be
        // lossless enough that an untouched pixel comes back as it went in.
        for (r, g, b, a) in [(0u8, 0, 0, 255), (255, 255, 255, 255), (12, 200, 90, 255), (0, 0, 0, 0)] {
            let c = crate::vendor::transitions::decode(r, g, b, a);
            let (r2, g2, b2, a2) = crate::vendor::transitions::encode(c);
            assert!(
                (r as i32 - r2 as i32).abs() <= 1
                    && (g as i32 - g2 as i32).abs() <= 1
                    && (b as i32 - b2 as i32).abs() <= 1
                    && (a as i32 - a2 as i32).abs() <= 1,
                "the bridge must round trip ({r},{g},{b},{a}) -> ({r2},{g2},{b2},{a2})"
            );
        }
    }

    #[test]
    fn dip_to_color_holds_the_colour_in_the_middle() {
        // The donor's `dip_to_color` holds the dip colour across the middle
        // of the transition (the `hold` window) and mixes into it on the way
        // in and out. At the midpoint the result IS the colour.
        let m = map(&[("color_r", 1.0), ("color_g", 0.0), ("color_b", 0.0), ("hold", 0.4)]);
        let t = tx(0.5, &m);
        let c = dip_to_color(&t, BLACK, WHITE);
        assert!(c[0] > 0.9, "the midpoint must be the dip colour, got {c:?}");
        assert!(c[1] < 0.1 && c[2] < 0.1, "the midpoint must be the dip colour, got {c:?}");
    }

    #[test]
    fn luma_fade_follows_the_luminance_of_the_source_frame() {
        // The donor's `luma_fade` puts the WIPE BOUNDARY on the source
        // frame's luminance: a bright source has already been passed, so B
        // shows; a dark source has not, so A still shows.
        //
        // The donor's maths, with softness 20% (so soft = 0.1) at p = 0.5:
        //   thr = -0.1 + 0.5 * 1.2 = 0.5
        //   bright A: l = 1, g = 1 - l = 0, smoothstep(-0.1, 0.1, 0.5) = 1
        //             -> the result is B
        //   dark   A: l = 0, g = 1 - l = 1, smoothstep(-0.1, 0.1, -0.5) = 0
        //             -> the result is A
        const GREY: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
        let m = map(&[("softness", 20.0)]);

        let bright = luma_fade(&tx(0.5, &m), WHITE, GREY);
        assert!(
            (bright[0] - 0.5).abs() < 0.02,
            "a bright source has been passed, so B (grey) shows, got {bright:?}"
        );

        let dark = luma_fade(&tx(0.5, &m), BLACK, GREY);
        assert!(
            dark[0] < 0.02,
            "a dark source has not been passed, so A (black) still shows, got {dark:?}"
        );
    }

    #[test]
    fn non_additive_dissolve_keeps_the_brighter_frame() {
        // The donor's non-additive dissolve scales each frame by its own mix
        // weight and keeps the BRIGHTER one.
        let m = map(&[]);
        let t = tx(0.5, &m);
        let c = non_additive_dissolve(&t, WHITE, BLACK);
        assert!(
            c[0] > 0.5,
            "the brighter frame must win, got {c:?}"
        );
    }

    #[test]
    fn burn_alpha_burns_through_as_the_progress_rises() {
        // The donor's burn starts in the DARK areas of A. With a black A, the
        // burn has already opened at a higher progress than at a lower one.
        let m = map(&[("softness", 30.0), ("seed", 7.0)]);
        let early = burn_alpha(&tx(0.05, &m), BLACK, WHITE, 10.5, 10.5);
        let late = burn_alpha(&tx(0.9, &m), BLACK, WHITE, 10.5, 10.5);
        assert!(
            late[0] > early[0],
            "the burn must open more as the progress rises, early={early:?} late={late:?}"
        );
    }
}
