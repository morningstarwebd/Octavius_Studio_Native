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
//! The module has TWO paths:
//!
//!   - the PER-PIXEL kernels ([`burn_alpha`], [`dip_to_color`],
//!     [`luma_fade`], [`non_additive_dissolve`]), which the renderer calls
//!     from its per-pixel path;
//!   - the IMAGE-LEVEL kernels ([`blur_dissolve`], [`mosaic_transition`]),
//!     which the renderer calls through [`apply_frame`] - they resample A
//!     and B away from the current pixel, so they cannot run per pixel.
//!
//! The donor's maths is verbatim.

use super::frame::{Ctx, Image};
use super::{
    add_light, bell, fbm, hash, luma, mid_mix, mix, paint, perceptual_luma, scale4, smoothstep, Tx,
};

/// The donor transition ids this module owns, in the donor's own snake_case
/// ids.
///
/// The renderer maps these onto Octavius's kebab-case kind strings.
pub const KINDS: &[&str] = &[
    "blur_dissolve",
    "burn_alpha",
    "dip_to_color",
    "luma_fade",
    "mosaic_transition",
    "non_additive_dissolve",
];

/// The IMAGE-LEVEL ids of this module - the ones that need the frame-level
/// path (they resample A and B away from the current pixel).
///
/// The other four are PER-PIXEL kernels: the renderer calls them from its
/// per-pixel path, NOT from the frame-level dispatch. The shared
/// `vendor::transitions::mod::is_frame_level_kind` must use THIS list, not
/// [`KINDS`].
pub const FRAME_KINDS: &[&str] = &["blur_dissolve", "mosaic_transition"];

/// The donor's dissolve kinds, in the donor's own snake_case ids.
///
/// The renderer maps these onto Octavius's kebab-case kind strings.
///
/// These are the PER-PIXEL kinds of this module - see [`KINDS`] for the
/// full list and [`FRAME_KINDS`] for the image-level ones.
pub const DONOR_IDS: &[&str] = &[
    "burn_alpha",
    "dip_to_color",
    "luma_fade",
    "non_additive_dissolve",
];

/// The donor's `e.f64_at(id, Tick::ZERO)`: the INSTANCE value, else the
/// donor's DEFINITION default.
///
/// `c.num` already reads "instance, then the shared `donor_default` table,
/// then 0"; the explicit fallback below is the donor's definition default
/// for the rows that table does not carry yet (the porting report lists
/// them), so the kernel is faithful either way.
fn def_num(c: &Ctx<'_, '_>, id: &str, def: f32) -> f32 {
    match c.params.get(id) {
        Some(v) if v.is_finite() => *v as f32,
        _ => def,
    }
}

/// The donor's `t.flag`: the INSTANCE value, else the donor's DEFINITION
/// default.
fn def_flag(c: &Ctx<'_, '_>, id: &str, def: bool) -> bool {
    match c.params.get(id) {
        Some(v) if v.is_finite() => *v != 0.0,
        _ => def,
    }
}

/// Render the IMAGE-LEVEL donor dissolves: returns `Some` for the kinds
/// this file owns at the frame level.
///
/// The donor's `dissolve::apply` handles these two kinds; they need the
/// WHOLE frames (a blurred copy of A, a block-centre sample), so they
/// cannot run in the renderer's per-pixel path.
pub fn apply_frame(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    let mut canon = id;
    for p in ["ocx-tr-", "ocx-", "fi-"] { if let Some(s) = canon.strip_prefix(p) { canon = s; break; } }
    let id_owned = canon.replace('-', "_");
    let id = id_owned.as_str();

    Some(match id {
        "blur_dissolve" => blur_dissolve(c),
        "mosaic_transition" => mosaic_transition(c),
        _ => return None,
    })
}

/// The donor's `blur_dissolve` (donor `dissolve.rs:15-23`).
///
/// A blur dissolve: both frames are blurred by a progress-dependent amount
/// and cross-faded. The blur needs a WHOLE COPY of each frame, so this is
/// an IMAGE-LEVEL kernel.
fn blur_dissolve(c: &Ctx<'_, '_>) -> Vec<f32> {
    let p = c.p;
    let sigma = def_num(c, "blur", 40.0).max(0.0) * c.scale * 0.5;
    let k = smoothstep(0.25, 0.75, p);
    let sa = sigma * smoothstep(0.0, 0.6, p);
    let sb = sigma * (1.0 - smoothstep(0.4, 1.0, p));
    let a = Image::from_frame(&c.a);
    let b = Image::from_frame(&c.b);
    let ba = if k < 1.0 {
        super::blurred(&a, sa)
    } else {
        a.clone()
    };
    let bb = if k > 0.0 {
        super::blurred(&b, sb)
    } else {
        b.clone()
    };
    // `Image::lerp` (donor `image.rs:139-147`): `self × (1 − w) + other × w`.
    let mut out = ba.px.clone();
    for (o, s) in out.iter_mut().zip(&bb.px) {
        *o += (*s - *o) * k;
    }
    out
}

/// The donor's `mosaic_transition` (donor `dissolve.rs:69-88`).
///
/// The frame is broken into blocks whose size grows with the progress; each
/// block shows the mix of the two frames sampled at the BLOCK CENTRE (the
/// donor's clamped bilinear samplers), so the blocks are flat.
fn mosaic_transition(c: &Ctx<'_, '_>) -> Vec<f32> {
    let p = c.p;
    let max = def_num(c, "block_size", 64.0).max(0.0) * c.scale;
    let max = max.max(1.0);
    let bs = 1.0 + (max - 1.0) * bell(p);
    let k = mid_mix(p);
    let per_block = def_flag(c, "dissolve", true);
    paint(c.w, c.h, |x, y| {
        if bs < 1.5 {
            return mix(c.pa(x, y), c.pb(x, y), k);
        }
        let (bx, by) = ((x / bs).floor(), (y / bs).floor());
        let (sx, sy) = ((bx + 0.5) * bs, (by + 0.5) * bs);
        let kk = if per_block {
            let r = hash(bx as i32, by as i32, 7);
            smoothstep(r - 0.15, r + 0.15, k * 1.3 - 0.15)
        } else {
            k
        };
        mix(c.sac(sx, sy), c.sbc(sx, sy), kk)
    })
}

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
        [
            base[0] * charred,
            base[1] * charred,
            base[2] * charred,
            base[3],
        ],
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

    fn tx<'a>(kind: &'a str, p: f32, params: &'a HashMap<String, f64>) -> Tx<'a> {
        Tx {
            kind,
            p,
            params,
            w: 64,
            h: 64,
            wf: 64.0,
            hf: 64.0,
            scale: 1.0,
        }
    }

    const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

    #[test]
    fn the_colour_bridge_round_trips_a_byte_pixel() {
        // The donor's maths is LINEAR-LIGHT PREMULTIPLIED, so the bridge
        // (decode sRGB -> linear -> premultiply, then the inverse) must be
        // lossless enough that an untouched pixel comes back as it went in.
        for (r, g, b, a) in [
            (0u8, 0, 0, 255),
            (255, 255, 255, 255),
            (12, 200, 90, 255),
            (0, 0, 0, 0),
        ] {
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
        let m = map(&[
            ("colorR", 1.0),
            ("colorG", 0.0),
            ("colorB", 0.0),
            ("hold", 0.4),
        ]);
        let t = tx("dip_to_color", 0.5, &m);
        let c = dip_to_color(&t, BLACK, WHITE);
        assert!(c[0] > 0.9, "the midpoint must be the dip colour, got {c:?}");
        assert!(
            c[1] < 0.1 && c[2] < 0.1,
            "the midpoint must be the dip colour, got {c:?}"
        );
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

        let bright = luma_fade(&tx("luma_fade", 0.5, &m), WHITE, GREY);
        assert!(
            (bright[0] - 0.5).abs() < 0.02,
            "a bright source has been passed, so B (grey) shows, got {bright:?}"
        );

        let dark = luma_fade(&tx("luma_fade", 0.5, &m), BLACK, GREY);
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
        let t = tx("non_additive_dissolve", 0.5, &m);
        let c = non_additive_dissolve(&t, WHITE, BLACK);
        assert!(c[0] > 0.5, "the brighter frame must win, got {c:?}");
    }

    #[test]
    fn burn_alpha_burns_through_as_the_progress_rises() {
        // The donor's burn starts in the DARK areas of A. With a black A, the
        // burn has already opened at a higher progress than at a lower one.
        let m = map(&[("softness", 30.0), ("seed", 7.0)]);
        let early = burn_alpha(&tx("burn_alpha", 0.05, &m), BLACK, WHITE, 10.5, 10.5);
        let late = burn_alpha(&tx("burn_alpha", 0.9, &m), BLACK, WHITE, 10.5, 10.5);
        assert!(
            late[0] > early[0],
            "the burn must open more as the progress rises, early={early:?} late={late:?}"
        );
    }

    // ---- The IMAGE-LEVEL dissolves: blur_dissolve, mosaic_transition ----

    const W: usize = 64;
    const H: usize = 64;

    /// Outgoing test frame: a warm horizontal ramp (sRGB u8 straight alpha).
    fn frame_a() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let u = x as f32 / W as f32;
                let c = [0.2 + 0.7 * u, 0.1 + 0.3 * (y as f32 / H as f32), 0.05];
                let o = (y * W + x) * 4;
                for k in 0..3 {
                    px[o + k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
                px[o + 3] = 255;
            }
        }
        px
    }

    /// Incoming test frame: a cool vertical ramp with a bright disc.
    fn frame_b() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let v = y as f32 / H as f32;
                let d = ((x as f32 - W as f32 * 0.62).powi(2)
                    + (y as f32 - H as f32 * 0.4).powi(2))
                .sqrt();
                let disc = if d < H as f32 * 0.3 { 0.5 } else { 0.0 };
                let c = [0.05 + disc, 0.2 + 0.2 * v + disc, 0.4 + 0.5 * v];
                let o = (y * W + x) * 4;
                for k in 0..3 {
                    px[o + k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
                px[o + 3] = 255;
            }
        }
        px
    }

    fn ctx<'a, 'b>(
        kind: &'a str,
        p: f32,
        params: &'a HashMap<String, f64>,
        a: &'b [u8],
        b: &'b [u8],
    ) -> Ctx<'a, 'b> {
        Ctx {
            tx: Tx::new(kind, p, params, W, H),
            a: crate::vendor::transitions::frame::Frame::new(W, H, a),
            b: crate::vendor::transitions::frame::Frame::new(W, H, b),
        }
    }

    /// The donor's linear-light premultiplied copy of a frame.
    fn linear(px: &[u8]) -> Vec<f32> {
        Image::from_frame(&crate::vendor::transitions::frame::Frame::new(W, H, px)).px
    }

    fn mean_abs(x: &[f32], y: &[f32]) -> f32 {
        let n = x.len().min(y.len());
        if n == 0 {
            return 0.0;
        }
        x[..n]
            .iter()
            .zip(&y[..n])
            .map(|(p, q)| (p - q).abs())
            .sum::<f32>()
            / n as f32
    }

    /// Two buffers must be equal - reporting the FIRST difference instead
    /// of dumping both vectors.
    fn assert_same(actual: &[f32], expected: &[f32], what: &str) {
        assert_eq!(actual.len(), expected.len(), "{what}: wrong buffer length");
        for (i, (x, y)) in actual.iter().zip(expected).enumerate() {
            assert!(
                (x - y).abs() < 1e-6,
                "{what}: value {i} is {x}, expected {y}"
            );
        }
    }

    #[test]
    fn blur_dissolve_keeps_the_donor_contract() {
        // The donor's contract: p = 0 is exactly A, p = 1 is exactly B, and
        // the picture changes continuously near both ends.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let (la, lb) = (linear(&a), linear(&b));
        let p0 = apply_frame("blur_dissolve", &ctx("blur_dissolve", 0.0, &m, &a, &b)).unwrap();
        assert_same(&p0, &la, "p=0 must be exactly A");
        let p1 = apply_frame("blur_dissolve", &ctx("blur_dissolve", 1.0, &m, &a, &b)).unwrap();
        assert_same(&p1, &lb, "p=1 must be exactly B");
        let near_a = apply_frame("blur_dissolve", &ctx("blur_dissolve", 0.01, &m, &a, &b)).unwrap();
        let near_b = apply_frame("blur_dissolve", &ctx("blur_dissolve", 0.99, &m, &a, &b)).unwrap();
        assert!(near_a.iter().all(|v| v.is_finite()));
        assert!(near_b.iter().all(|v| v.is_finite()));
        assert!(mean_abs(&near_a, &la) < 0.06, "p=0.01 must be close to A");
        assert!(mean_abs(&near_b, &lb) < 0.06, "p=0.99 must be close to B");
    }

    #[test]
    fn blur_dissolve_blurs_both_frames_before_the_cross_fade() {
        // The donor blurs a COPY of each frame and cross-fades the two
        // copies - the result is NOT a lerp of the sharp frames.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = apply_frame("blur_dissolve", &ctx("blur_dissolve", 0.5, &m, &a, &b)).unwrap();
        let sigma = 40.0 * 0.5; // `px("blur") * 0.5`, the donor's default blur
        let k = smoothstep(0.25, 0.75, 0.5);
        let sa = sigma * smoothstep(0.0, 0.6, 0.5);
        let sb = sigma * (1.0 - smoothstep(0.4, 1.0, 0.5));
        let ba = crate::vendor::transitions::blurred(
            &Image::from_frame(&crate::vendor::transitions::frame::Frame::new(W, H, &a)),
            sa,
        );
        let bb = crate::vendor::transitions::blurred(
            &Image::from_frame(&crate::vendor::transitions::frame::Frame::new(W, H, &b)),
            sb,
        );
        let want: Vec<f32> = ba
            .px
            .iter()
            .zip(&bb.px)
            .map(|(x, y)| x + (y - x) * k)
            .collect();
        assert!(
            mean_abs(&out, &want) < 1e-6,
            "the blur dissolve must cross-fade the two BLURRED frames"
        );
        // ... and the blur is visible: it is not the sharp lerp.
        let sharp: Vec<f32> = linear(&a)
            .iter()
            .zip(&linear(&b))
            .map(|(x, y)| x + (y - x) * k)
            .collect();
        assert!(
            mean_abs(&out, &sharp) > 1e-4,
            "the blur dissolve must blur the frames"
        );
    }

    #[test]
    fn mosaic_transition_keeps_the_donor_contract() {
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let (la, lb) = (linear(&a), linear(&b));
        let p0 = apply_frame(
            "mosaic_transition",
            &ctx("mosaic_transition", 0.0, &m, &a, &b),
        )
        .unwrap();
        assert_same(&p0, &la, "p=0 must be exactly A");
        let p1 = apply_frame(
            "mosaic_transition",
            &ctx("mosaic_transition", 1.0, &m, &a, &b),
        )
        .unwrap();
        assert_same(&p1, &lb, "p=1 must be exactly B");
        let near_a = apply_frame(
            "mosaic_transition",
            &ctx("mosaic_transition", 0.01, &m, &a, &b),
        )
        .unwrap();
        let near_b = apply_frame(
            "mosaic_transition",
            &ctx("mosaic_transition", 0.99, &m, &a, &b),
        )
        .unwrap();
        assert!(near_a.iter().all(|v| v.is_finite()));
        assert!(near_b.iter().all(|v| v.is_finite()));
        assert!(mean_abs(&near_a, &la) < 0.06, "p=0.01 must be close to A");
        assert!(mean_abs(&near_b, &lb) < 0.06, "p=0.99 must be close to B");
    }

    #[test]
    fn mosaic_transition_samples_the_block_centre() {
        // The donor's mosaic samples A and B at the CENTRE of the block the
        // pixel belongs to (the clamped bilinear samplers), so every pixel
        // of a block shows the same mix.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[("block_size", 8.0), ("dissolve", 0.0)]);
        let c = ctx("mosaic_transition", 0.5, &m, &a, &b);
        let out = apply_frame("mosaic_transition", &c).unwrap();
        let bs = 1.0 + (8.0 - 1.0) * bell(0.5);
        let k = mid_mix(0.5);
        for (x, y) in [(10usize, 10usize), (40, 30), (5, 55)] {
            let bx = ((x as f32 + 0.5) / bs).floor();
            let by = ((y as f32 + 0.5) / bs).floor();
            let sx = (bx + 0.5) * bs;
            let sy = (by + 0.5) * bs;
            let want = mix(c.sac(sx, sy), c.sbc(sx, sy), k);
            let o = (y * W + x) * 4;
            let got = [out[o], out[o + 1], out[o + 2], out[o + 3]];
            for i in 0..4 {
                assert!(
                    (got[i] - want[i]).abs() < 1e-6,
                    "the mosaic must sample the block centre, got {got:?} want {want:?}"
                );
            }
        }
    }

    #[test]
    fn mosaic_transition_dissolves_the_blocks_independently() {
        // With the donor's default ("Dissolve Blocks" on), each block gets
        // its OWN random mix weight, so the picture differs from the plain
        // per-block mix.
        let (a, b) = (frame_a(), frame_b());
        let plain = map(&[("block_size", 8.0), ("dissolve", 0.0)]);
        let per_block = map(&[("block_size", 8.0), ("dissolve", 1.0)]);
        let a1 = apply_frame(
            "mosaic_transition",
            &ctx("mosaic_transition", 0.5, &plain, &a, &b),
        )
        .unwrap();
        let a2 = apply_frame(
            "mosaic_transition",
            &ctx("mosaic_transition", 0.5, &per_block, &a, &b),
        )
        .unwrap();
        assert!(
            mean_abs(&a1, &a2) > 1e-4,
            "the per-block dissolve must differ from the plain mix"
        );
    }
}
