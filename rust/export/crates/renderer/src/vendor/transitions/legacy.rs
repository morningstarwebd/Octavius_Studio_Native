//! Vendored donor LEGACY transitions.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/legacy.rs`
//! (260 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's legacy transitions are IMAGE-LEVEL: they paint whole frames,
//! resample A and B away from the current pixel (a push SLIDES the frames, a
//! flip SQUEEZES them, a page turn draws a diagonal fold) and composite
//! them. Octavius's original transition path was per-pixel and could not
//! express that at all.
//!
//! The adaptations, all of them the ones listed in
//! `docs/DONOR_TRANSITION_PORTING.md`:
//!
//!   - the donor's `Tx` becomes Octavius's `Ctx` (`c`), which derefs to the
//!     parameter accessor, so `c.num("softness")` reads as `t.num("softness")`;
//!   - the donor's `Image` becomes Octavius's `vendor::transitions::Image`
//!     (linear-light premultiplied `f32`, the donor's own layout), built
//!     from the two source frames with `Image::from_frame`;
//!   - the donor's `paint` returns a flat `Vec<f32>` of the same layout;
//!   - `rayon` parallelism becomes sequential loops;
//!   - the donor's `Image::transformed` (the `Affine` resample) and
//!     `Image::downsample2` are re-implemented HERE, because the vendored
//!     `Image` does not carry them (the vendored `geom::Affine` is the
//!     donor's own `filmcraft_geom::Affine`, copied verbatim);
//!   - the donor's `crate::blend::composite(dst, src, 1.0, Blend::Normal)`
//!     is Octavius's `super::over` (premultiplied `src` over premultiplied
//!     `dst`) - the SAME maths, applied per pixel;
//!   - the donor's `crate::effects::gaussian` is Octavius's vendored
//!     `vendor::lights::gaussian_f32` (the same three-box-pass Gaussian on
//!     the same buffer layout).
//!
//! NOTE ON THE RESAMPLE (`Image::transformed`)
//! ------------------------------------------
//! The donor's `transformed` samples the source with `sample_bilinear`,
//! which is TRANSPARENT outside the frame - that is what makes a pushed
//! frame leave a transparent gap instead of smearing its edge column. The
//! port therefore uses the transparent-outside bilinear sampler, NOT
//! `sample_bilinear_clamped`: clamping would break the donor's `p = 0 is
//! exactly A` / `p = 1 is exactly B` contract for every transition that
//! shifts a frame off the edge (push, whip, slide, cross zoom, flip over,
//! cube spin, centre split, band slide, split).
//!
//! The donor's maths is verbatim.

use crate::vendor::geom::Affine;

use super::frame::{Ctx, Image};
use super::over;

/// The donor transition ids this file owns (the donor's own `known` list,
/// donor `legacy.rs:55-84`).
///
/// The `_legacy` ids are the donor's ALIASES: `legacy::apply` strips the
/// suffix and dispatches on the BASE id, so `cross_dissolve_legacy` renders
/// with the `cross_dissolve` kernel.
pub const KINDS: &[&str] = &[
    "cross_dissolve",
    "cross_dissolve_legacy",
    "morph_cut",
    "film_dissolve",
    "film_dissolve_legacy",
    "additive_dissolve",
    "additive_dissolve_legacy",
    "dip_to_black",
    "dip_to_black_legacy",
    "dip_to_white",
    "dip_to_white_legacy",
    "wipe",
    "clock_wipe_legacy",
    "radial_wipe_legacy",
    "venetian_blinds",
    "checker_wipe",
    "gradient_wipe",
    "center_split",
    "split_legacy",
    "band_slide",
    "push_legacy",
    "whip_legacy",
    "slide_legacy",
    "cross_zoom_legacy",
    "flip_over",
    "cube_spin",
    "page_turn",
];

/// The donor's `dir` (donor `legacy.rs:11-15`): the `direction` choice, and
/// 3 ("From West") when the instance does not carry it.
///
/// The donor hard-codes the 3, so this reads the instance value and falls
/// back to the donor's own default - the same value the donor's
/// definitions give `direction()`.
fn dir(c: &Ctx<'_, '_>) -> u32 {
    match c.params.get("direction") {
        Some(v) if v.is_finite() && *v >= 0.0 => *v as u32,
        _ => 3,
    }
}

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

/// Mask-based mix: out = A·(1-m) + B·m with m = f(x, y) ∈ [0,1].
///
/// Donor `legacy.rs:19-34`, verbatim (sequential).
fn masked(a: &Image, b: &Image, m: impl Fn(f32, f32) -> f32 + Sync) -> Image {
    let (w, h) = (a.w, a.h);
    let mut out = Image::new(w, h);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let k = m(u, v).clamp(0.0, 1.0);
            let i = (y * w + x) * 4;
            for c in 0..4 {
                out.px[i + c] = a.px[i + c] * (1.0 - k) + b.px[i + c] * k;
            }
        }
    }
    out
}

/// Premultiplied `src` over `dst` (the donor's `over`).
///
/// The donor calls `crate::blend::composite(dst, src, 1.0, Blend::Normal)`,
/// which for `Blend::Normal` computes `dst = src + dst · (1 - src.a)` - the
/// same maths as Octavius's `super::over`, applied per pixel.
fn over_image(dst: &mut Image, src: &Image) {
    let n = dst.px.len().min(src.px.len());
    for i in (0..n).step_by(4) {
        let d = [dst.px[i], dst.px[i + 1], dst.px[i + 2], dst.px[i + 3]];
        let s = [src.px[i], src.px[i + 1], src.px[i + 2], src.px[i + 3]];
        dst.px[i..i + 4].copy_from_slice(&over(d, s));
    }
}

/// Multiply every channel by `a` (the donor's `Image::scale_alpha`).
///
/// The donor's image is PREMULTIPLIED, so scaling the alpha and the
/// premultiplied colour together is exactly the donor's own loop.
fn scale_alpha(img: &mut Image, a: f32) {
    if (a - 1.0).abs() < 1e-6 {
        return;
    }
    for v in img.px.iter_mut() {
        *v *= a;
    }
}

/// An image of one flat colour (the donor's `Image::filled`).
fn filled(w: usize, h: usize, c: [f32; 4]) -> Image {
    let mut img = Image::new(w, h);
    for i in 0..(w * h) {
        img.px[i * 4..i * 4 + 4].copy_from_slice(&c);
    }
    img
}

/// The donor's `Image::downsample2` (donor `image.rs:121-136`), verbatim.
fn downsample2(src: &Image) -> Image {
    let (w, h) = ((src.w / 2).max(1), (src.h / 2).max(1));
    let mut out = Image::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let a = src.get_clamped(2 * x as isize, 2 * y as isize);
            let b = src.get_clamped(2 * x as isize + 1, 2 * y as isize);
            let c = src.get_clamped(2 * x as isize, 2 * y as isize + 1);
            let d = src.get_clamped(2 * x as isize + 1, 2 * y as isize + 1);
            for k in 0..4 {
                out.px[(y * w + x) * 4 + k] = (a[k] + b[k] + c[k] + d[k]) * 0.25;
            }
        }
    }
    out
}

/// Resample `src` into a `w`×`h` image through `m` (maps source pixels →
/// destination pixels). Uses bilinear filtering, with a box pre-filter
/// (mip level) when minifying by more than 2×.
///
/// Donor `image.rs:83-118`, verbatim.
///
/// The donor's destination-bounds optimisation (skip the rows and columns
/// the source cannot reach) is not needed: the pixels it skips are exactly
/// the ones the transparent-outside bilinear sampler returns as zero.
fn transformed(src: &Image, w: usize, h: usize, m: &Affine) -> Image {
    let Some(inv) = m.inverse() else {
        return Image::new(w, h);
    };
    // minification factor
    let sx = (m.a * m.a + m.b * m.b).sqrt();
    let sy = (m.c * m.c + m.d * m.d).sqrt();
    let minify = 1.0 / sx.min(sy).max(1e-6);
    if minify >= 2.0 && src.w >= 4 && src.h >= 4 {
        let half = downsample2(src);
        let m2 = m.then_apply(&Affine::scale(2.0, 2.0));
        return transformed(&half, w, h, &m2);
    }
    let mut out = Image::new(w, h);
    let axis_aligned = m.b == 0.0 && m.c == 0.0;
    for y in 0..h {
        let py = y as f64 + 0.5;
        for x in 0..w {
            let px = x as f64 + 0.5;
            let (u, v) = if axis_aligned {
                (inv.a * px + inv.e, inv.d * py + inv.f)
            } else {
                (
                    inv.a * px + inv.c * py + inv.e,
                    inv.b * px + inv.d * py + inv.f,
                )
            };
            if u < -1.0 || v < -1.0 || u > src.w as f64 + 1.0 || v > src.h as f64 + 1.0 {
                continue;
            }
            let s = src.sample_bilinear(u as f32, v as f32);
            out.px[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&s);
        }
    }
    out
}

/// The donor's `shifted` (donor `legacy.rs:40-42`): the image, translated.
fn shifted(img: &Image, dx: f64, dy: f64) -> Image {
    transformed(img, img.w, img.h, &Affine::translate(dx, dy))
}

/// The donor's `crate::effects::gaussian` (three box passes per axis).
fn gaussian(img: &mut Image, sigma_x: f32, sigma_y: f32) {
    crate::vendor::lights::gaussian_f32(&mut img.px, img.w, img.h, sigma_x, sigma_y, true);
}

/// Soft edge width in uv units.
///
/// Donor `legacy.rs:45`, verbatim.
const EDGE: f32 = 0.004;

/// The donor's `step` (donor `legacy.rs:47-49`), verbatim.
fn step(edge: f32, x: f32) -> f32 {
    ((x - edge) / EDGE + 0.5).clamp(0.0, 1.0)
}

/// The donor's `ease_in_out` (donor `legacy.rs:258-260`), verbatim.
///
/// NOTE: this is the donor's LOCAL `f64` easing, which does NOT clamp `t`
/// (the shared `super::ease_in_out` does) - the whip arm uses it.
fn ease_in_out(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// The donor's `apply`: returns `Some` for the kinds this file owns.
///
/// Donor `legacy.rs:52-89`, transcribed. The donor strips the `_legacy`
/// suffix and dispatches on the BASE id, so `cross_dissolve_legacy` renders
/// with the `cross_dissolve` kernel.
pub fn apply(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    let mut canon = id;
    for p in ["ocx-tr-", "ocx-", "fi-"] { if let Some(s) = canon.strip_prefix(p) { canon = s; break; } }
    let id_owned = canon.replace('-', "_");
    let id = id_owned.as_str();

    if !KINDS.contains(&id) {
        return None;
    }
    let base = id.strip_suffix("_legacy").unwrap_or(id);
    let p = if c.p.is_finite() {
        c.p.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let a = Image::from_frame(&c.a);
    let b = Image::from_frame(&c.b);
    // The donor's own dispatcher short-circuits the ends (donor
    // `transitions/mod.rs:49-59`): `p <= 0` is exactly A and `p >= 1` is
    // exactly B, so no kernel ever runs at the ends. Reproduced here so
    // the legacy arms keep the donor's exact endpoint contract.
    if p <= 0.0 {
        return Some(a.px);
    }
    if p >= 1.0 {
        return Some(b.px);
    }
    Some(legacy(base, c, &a, &b).px)
}

/// The donor's `legacy` (donor `legacy.rs:91-256), transcribed.
fn legacy(id: &str, c: &Ctx<'_, '_>, a: &Image, b: &Image) -> Image {
    let (w, h) = (a.w as f64, a.h as f64);
    let aspect = (a.w as f32) / (a.h as f32).max(1.0);
    let p = c.p;
    let pd = p as f64;
    match id {
        "cross_dissolve" | "morph_cut" => masked(a, b, |_, _| p),
        "film_dissolve" => {
            // blend in a gamma-2.2-like space for a filmic, less-dippy dissolve
            let mut out = Image::new(a.w, a.h);
            for i in 0..a.px.len().min(b.px.len()) {
                let g = 1.0 / 2.2;
                let v = a.px[i].max(0.0).powf(g) * (1.0 - p) + b.px[i].max(0.0).powf(g) * p;
                out.px[i] = v.powf(2.2);
            }
            out
        }
        "additive_dissolve" => {
            let (ka, kb) = ((2.0 * (1.0 - p)).min(1.0), (2.0 * p).min(1.0));
            let mut out = Image::new(a.w, a.h);
            for i in 0..a.px.len().min(b.px.len()) {
                out.px[i] = (a.px[i] * ka + b.px[i] * kb).min(1.0);
            }
            out
        }
        "dip_to_black" | "dip_to_white" => {
            let col = if id == "dip_to_black" {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };
            let mut out = filled(a.w, a.h, col);
            let (src, k) = if p < 0.5 {
                (a, 1.0 - p * 2.0)
            } else {
                (b, (p - 0.5) * 2.0)
            };
            let mut s = src.clone();
            scale_alpha(&mut s, k);
            over_image(&mut out, &s);
            out
        }
        "wipe" => {
            let d = dir(c);
            masked(a, b, move |u, v| match d {
                0 => 1.0 - step(p, v), // from north: B grows from top
                1 => step(1.0 - p, u),
                2 => step(1.0 - p, v),
                _ => 1.0 - step(p, u),
            })
        }
        "clock_wipe" | "radial_wipe" => masked(a, b, |u, v| {
            let ang = ((u - 0.5) * aspect).atan2(-(v - 0.5)) / std::f32::consts::TAU;
            let ang = ang.rem_euclid(1.0);
            1.0 - step(p, ang)
        }),
        "venetian_blinds" => masked(a, b, |_, v| 1.0 - step(p, (v * 10.0).fract())),
        "checker_wipe" => masked(a, b, |u, v| {
            let cxv = (u * 8.0).floor() as i32 + (v * 8.0).floor() as i32;
            let off = if cxv % 2 == 0 { 0.0 } else { 0.5 };
            1.0 - step((p * 2.0 - off).clamp(0.0, 1.0), (u * 8.0).fract())
        }),
        "gradient_wipe" => {
            let soft = def_num(c, "softness", 10.0) / 100.0 + 0.02;
            masked(a, b, move |u, v| {
                let g = (u * 0.7 + v * 0.3).clamp(0.0, 1.0);
                ((p * (1.0 + soft) - g) / soft).clamp(0.0, 1.0)
            })
        }
        "center_split" => {
            let mut out = b.clone();
            let off_x = w * 0.5 * pd;
            let off_y = h * 0.5 * pd;
            let quads: [(f64, f64, f32, f32); 4] = [
                (-off_x, -off_y, 0.0, 0.0),
                (off_x, -off_y, 0.5, 0.0),
                (-off_x, off_y, 0.0, 0.5),
                (off_x, off_y, 0.5, 0.5),
            ];
            for (dx, dy, qx, qy) in quads {
                let mut q = masked(a, &Image::new(a.w, a.h), move |u, v| {
                    if u >= qx && u < qx + 0.5 && v >= qy && v < qy + 0.5 {
                        0.0
                    } else {
                        1.0
                    }
                });
                q = shifted(&q, dx, dy);
                over_image(&mut out, &q);
            }
            out
        }
        "split" => {
            let mut out = b.clone();
            let left = masked(
                a,
                &Image::new(a.w, a.h),
                |u, _| if u < 0.5 { 0.0 } else { 1.0 },
            );
            let right = masked(
                a,
                &Image::new(a.w, a.h),
                |u, _| if u >= 0.5 { 0.0 } else { 1.0 },
            );
            over_image(&mut out, &shifted(&left, -w * 0.5 * pd, 0.0));
            over_image(&mut out, &shifted(&right, w * 0.5 * pd, 0.0));
            out
        }
        "band_slide" => {
            let mut out = a.clone();
            let bands = 6;
            let bb = masked(&Image::new(a.w, a.h), b, |_, _| 1.0);
            for i in 0..bands {
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                let band = masked(&Image::new(a.w, a.h), &bb, move |_, v| {
                    if (v * bands as f32).floor() as i32 == i {
                        1.0
                    } else {
                        0.0
                    }
                });
                over_image(&mut out, &shifted(&band, sign * w * (1.0 - pd), 0.0));
            }
            out
        }
        "push" | "whip" => {
            let (dx, dy) = match dir(c) {
                0 => (0.0, h),
                1 => (-w, 0.0),
                2 => (0.0, -h),
                _ => (w, 0.0),
            };
            let ease = if id == "whip" { ease_in_out(pd) } else { pd };
            let mut out = shifted(a, dx * ease, dy * ease);
            over_image(&mut out, &shifted(b, dx * (ease - 1.0), dy * (ease - 1.0)));
            if id == "whip" {
                let s = (1.0 - (2.0 * pd - 1.0).abs()) as f32 * 40.0 * (a.w as f32 / 1920.0);
                if s > 0.5 {
                    gaussian(&mut out, s, 0.0);
                }
            }
            out
        }
        "slide" => {
            let (dx, dy) = match dir(c) {
                0 => (0.0, -h),
                1 => (w, 0.0),
                2 => (0.0, h),
                _ => (-w, 0.0),
            };
            let mut out = a.clone();
            over_image(&mut out, &shifted(b, dx * (1.0 - pd), dy * (1.0 - pd)));
            out
        }
        "cross_zoom" => {
            let z = 1.0 + 3.0 * (if pd < 0.5 { pd * 2.0 } else { (1.0 - pd) * 2.0 });
            let src = if pd < 0.5 { a } else { b };
            let m = Affine::translate(w / 2.0, h / 2.0)
                .then_apply(&Affine::scale(z, z))
                .then_apply(&Affine::translate(-w / 2.0, -h / 2.0));
            let mut out = transformed(src, a.w, a.h, &m);
            let blur = (z as f32 - 1.0) * 6.0 * (a.w as f32 / 1920.0);
            if blur > 0.3 {
                gaussian(&mut out, blur, blur);
            }
            out
        }
        "flip_over" | "cube_spin" => {
            // Horizontal squeeze approximating a 3D rotation (A shrinks, then B grows).
            let (src, k) = if pd < 0.5 {
                (a, 1.0 - pd * 2.0)
            } else {
                (b, (pd - 0.5) * 2.0)
            };
            let k = k.max(0.001);
            let cxp = if id == "cube_spin" {
                if pd < 0.5 {
                    0.0
                } else {
                    w
                }
            } else {
                w / 2.0
            };
            let m = Affine::translate(cxp, 0.0)
                .then_apply(&Affine::scale(k, 1.0))
                .then_apply(&Affine::translate(-cxp, 0.0));
            if id == "cube_spin" {
                let ma = Affine::scale(1.0 - pd, 1.0);
                let mb = Affine::translate(w * (1.0 - pd), 0.0)
                    .then_apply(&Affine::scale(pd.max(0.001), 1.0));
                let mut out = transformed(a, a.w, a.h, &ma);
                over_image(&mut out, &transformed(b, a.w, a.h, &mb));
                return out;
            }
            transformed(src, a.w, a.h, &m)
        }
        "page_turn" => {
            // Diagonal fold line sweeping from the bottom-right corner, with a shaded curl band.
            let mut out = masked(a, b, |u, v| {
                step(1.0 - p * 1.1, 1.0 - (u + v) * 0.5 + 0.0) * 0.0
                    + if (u + v) * 0.5 > 1.0 - p { 1.0 } else { 0.0 }
            });
            let w_ = a.w;
            for y in 0..a.h {
                for x in 0..w_ {
                    let u = x as f32 / a.w as f32;
                    let v = y as f32 / a.h as f32;
                    let d = (u + v) * 0.5 - (1.0 - p);
                    if d < 0.0 && d > -0.06 {
                        let shade = 0.75 + 0.25 * (-d / 0.06);
                        for c in 0..3 {
                            out.px[(y * a.w + x) * 4 + c] *= shade;
                        }
                    }
                }
            }
            out
        }
        _ => masked(a, b, |_, _| p),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendor::transitions::frame::Frame;
    use std::collections::HashMap;
    use std::time::Instant;

    const W: usize = 128;
    const H: usize = 72;

    /// Outgoing test frame: warm horizontal ramp with a checker overlay
    /// (the donor's `frame_a`, in Octavius's sRGB u8 straight alpha).
    fn frame_a() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let u = x as f32 / W as f32;
                let cell = W as f32 / 8.0;
                let chk = if ((x as f32 / cell).floor() as i32 + (y as f32 / cell).floor() as i32)
                    % 2
                    == 0
                {
                    0.15
                } else {
                    0.0
                };
                let c = [
                    0.2 + 0.7 * u + chk,
                    0.1 + 0.3 * (y as f32 / H as f32),
                    0.05 + chk,
                ];
                let o = (y * W + x) * 4;
                for k in 0..3 {
                    px[o + k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
                px[o + 3] = 255;
            }
        }
        px
    }

    /// Incoming test frame: cool vertical ramp with a bright disc
    /// (the donor's `frame_b`).
    fn frame_b() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let v = y as f32 / H as f32;
                let d = ((x as f32 - W as f32 * 0.62).powi(2)
                    + (y as f32 - H as f32 * 0.4).powi(2))
                .sqrt();
                let disc = if d < H as f32 * 0.22 { 0.6 } else { 0.0 };
                let c = [0.05 + disc, 0.2 + 0.2 * v + disc, 0.4 + 0.5 * v + disc];
                let o = (y * W + x) * 4;
                for k in 0..3 {
                    px[o + k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                }
                px[o + 3] = 255;
            }
        }
        px
    }

    fn map(params: &[(&str, f64)]) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for (k, v) in params {
            m.insert((*k).to_string(), *v);
        }
        m
    }

    fn ctx<'a, 'b>(
        kind: &'a str,
        p: f32,
        params: &'a HashMap<String, f64>,
        a: &'b [u8],
        b: &'b [u8],
    ) -> Ctx<'a, 'b> {
        Ctx {
            tx: crate::vendor::transitions::Tx::new(kind, p, params, W, H),
            a: Frame::new(W, H, a),
            b: Frame::new(W, H, b),
        }
    }

    fn render(id: &str, p: f32, params: &HashMap<String, f64>, a: &[u8], b: &[u8]) -> Vec<f32> {
        apply(id, &ctx(id, p, params, a, b)).expect("the module owns this id")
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

    /// The donor's linear-light premultiplied copy of a frame.
    fn linear(px: &[u8]) -> Vec<f32> {
        Image::from_frame(&Frame::new(W, H, px)).px
    }

    fn pixel(img: &[f32], x: usize, y: usize) -> [f32; 4] {
        let o = (y * W + x) * 4;
        [img[o], img[o + 1], img[o + 2], img[o + 3]]
    }

    /// True when two pixels are within `eps` on every channel.
    fn close(a: [f32; 4], b: [f32; 4], eps: f32) -> bool {
        (0..4).all(|i| (a[i] - b[i]).abs() < eps)
    }

    #[test]
    fn every_legacy_kind_keeps_the_donor_contract() {
        let (a, b) = (frame_a(), frame_b());
        let la = linear(&a);
        let lb = linear(&b);
        let m = map(&[]);
        for id in KINDS {
            let p0 = render(id, 0.0, &m, &a, &b);
            let p1 = render(id, 1.0, &m, &a, &b);
            assert_eq!(p0, la, "{id}: p=0 must be exactly A");
            assert_eq!(p1, lb, "{id}: p=1 must be exactly B");

            let near_a = render(id, 0.01, &m, &a, &b);
            let near_b = render(id, 0.99, &m, &a, &b);
            assert!(
                near_a.iter().all(|v| v.is_finite()),
                "{id}: the output must be finite"
            );
            assert!(
                near_b.iter().all(|v| v.is_finite()),
                "{id}: the output must be finite"
            );
            let da = mean_abs(&near_a, &la);
            let db = mean_abs(&near_b, &lb);
            assert!(da < 0.06, "{id}: p=0.01 jumps away from A by {da}");
            assert!(db < 0.06, "{id}: p=0.99 jumps away from B by {db}");
        }
    }

    #[test]
    fn every_legacy_kind_is_deterministic_and_sane_in_the_middle() {
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        for id in KINDS {
            let mid = render(id, 0.5, &m, &a, &b);
            assert_eq!(mid.len(), W * H * 4, "{id}: wrong buffer length");
            assert!(
                mid.iter().all(|v| v.is_finite()),
                "{id}: p=0.5 must be finite"
            );
            assert_eq!(
                mid,
                render(id, 0.5, &m, &a, &b),
                "{id}: must be deterministic"
            );
            let la = linear(&a);
            let lb = linear(&b);
            let da = mean_abs(&mid, &la);
            let db = mean_abs(&mid, &lb);
            assert!(
                da > 0.002 && db > 0.002,
                "{id}: the midpoint equals one side (ΔA {da}, ΔB {db})"
            );
        }
    }

    #[test]
    fn the_module_costs_a_bounded_amount_of_time() {
        // A debug build is 15-25x slower than a release build, so this is a
        // GENEROUS bound, not a timing assertion.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let t0 = Instant::now();
        for id in KINDS {
            let _ = render(id, 0.5, &m, &a, &b);
        }
        let elapsed = t0.elapsed();
        assert!(
            elapsed.as_secs_f64() < 30.0,
            "the legacy arms took {elapsed:?} on a {W}x{H} frame"
        );
    }

    #[test]
    fn cross_dissolve_is_a_plain_lerp() {
        // The donor's own test (`transitions/tests.rs:245-248`): the legacy
        // cross dissolve keeps its exact maths - a plain lerp.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("cross_dissolve_legacy", 0.25, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let want: Vec<f32> = la
            .iter()
            .zip(&lb)
            .map(|(x, y)| x + (y - x) * 0.25)
            .collect();
        assert!(
            mean_abs(&out, &want) < 1e-6,
            "the legacy cross dissolve must be a plain lerp"
        );
    }

    #[test]
    fn film_dissolve_blends_in_a_gamma_space() {
        // The donor's film dissolve blends in a gamma-2.2-like space, so it
        // is NOT the plain lerp of the cross dissolve.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("film_dissolve", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let plain = render("cross_dissolve", 0.5, &m, &a, &b);
        assert!(
            mean_abs(&out, &plain) > 1e-4,
            "the film dissolve must differ from the plain lerp"
        );
        let g = 1.0 / 2.2;
        let want: Vec<f32> = la
            .iter()
            .zip(&lb)
            .map(|(x, y)| (x.max(0.0).powf(g) * 0.5 + y.max(0.0).powf(g) * 0.5).powf(2.2))
            .collect();
        assert!(
            mean_abs(&out, &want) < 1e-6,
            "the film dissolve must blend in the gamma space"
        );
    }

    #[test]
    fn additive_dissolve_sums_the_two_frames() {
        // The donor's additive dissolve scales each frame by its own weight
        // (both 1 at the midpoint) and adds them, clamped to 1.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("additive_dissolve", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let want: Vec<f32> = la.iter().zip(&lb).map(|(x, y)| (x + y).min(1.0)).collect();
        assert!(
            mean_abs(&out, &want) < 1e-6,
            "the additive dissolve must add the two frames"
        );
    }

    #[test]
    fn dip_to_black_dips_through_black() {
        // The donor's dip-to-black holds the black frame across the middle
        // of the transition.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("dip_to_black", 0.5, &m, &a, &b);
        for y in 0..H {
            for x in 0..W {
                let c = pixel(&out, x, y);
                assert!(
                    c[0] < 1e-6 && c[1] < 1e-6 && c[2] < 1e-6,
                    "the midpoint of a dip to black must be black, got {c:?}"
                );
            }
        }
        let white = render("dip_to_white", 0.5, &m, &a, &b);
        let c = pixel(&white, 10, 10);
        assert!(
            c[0] > 1.0 - 1e-6 && c[1] > 1.0 - 1e-6 && c[2] > 1.0 - 1e-6,
            "the midpoint of a dip to white must be white, got {c:?}"
        );
    }

    #[test]
    fn the_wipe_reveals_b_from_the_west() {
        // The donor's legacy wipe with the default direction (3, "From
        // West"): B grows from the LEFT.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("wipe", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let left = pixel(&out, 4, H / 2);
        let right = pixel(&out, W - 5, H / 2);
        assert!(
            close(left, pixel(&lb, 4, H / 2), 1e-4),
            "the left edge must be B, got {left:?}"
        );
        assert!(
            close(right, pixel(&la, W - 5, H / 2), 1e-4),
            "the right edge must be A, got {right:?}"
        );
    }

    #[test]
    fn the_legacy_clock_wipe_sweeps_by_angle() {
        // The donor's legacy clock wipe: the angle runs from the TOP
        // (clockwise, `atan2(y = u, x = -v)`), so at the midpoint the top
        // half has already turned into B and the bottom-left corner still
        // shows A.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("clock_wipe_legacy", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let top = pixel(&out, W / 2, 2);
        let bottom = pixel(&out, 4, H - 3);
        assert!(
            close(top, pixel(&lb, W / 2, 2), 1e-4),
            "the top must be B, got {top:?}"
        );
        assert!(
            close(bottom, pixel(&la, 4, H - 3), 1e-4),
            "the bottom corner must be A, got {bottom:?}"
        );
    }

    #[test]
    fn the_venetian_blinds_show_alternating_bands() {
        // The donor's venetian blinds: ten bands down the frame, each one
        // sweeping from its own edge.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("venetian_blinds", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        // Row 1 sits in the first half of band 0 (B), row 4 in its second
        // half (A).
        let first = pixel(&out, W / 2, 1);
        let second = pixel(&out, W / 2, 4);
        assert!(
            close(first, pixel(&lb, W / 2, 1), 1e-4),
            "the first half of a band must be B, got {first:?}"
        );
        assert!(
            close(second, pixel(&la, W / 2, 4), 1e-4),
            "the second half of a band must be A, got {second:?}"
        );
    }

    #[test]
    fn the_checker_wipe_shows_a_checker() {
        // The donor's checker wipe: eight by eight cells, alternating.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("checker_wipe", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let cell = W / 8;
        // Cell (0,0) has an even index (B first), cell (1,0) an odd one.
        let even = pixel(&out, cell / 2, cell / 2);
        let odd = pixel(&out, cell + cell / 2, cell / 2);
        assert!(
            close(even, pixel(&lb, cell / 2, cell / 2), 1e-4),
            "got {even:?}"
        );
        assert!(
            close(odd, pixel(&la, cell + cell / 2, cell / 2), 1e-4),
            "got {odd:?}"
        );
    }

    #[test]
    fn the_gradient_wipe_sweeps_a_diagonal() {
        // The donor's gradient wipe: the mask is `u·0.7 + v·0.3`, so at the
        // midpoint the bottom-left corner has already turned into B.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("gradient_wipe", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let corner = pixel(&out, 1, H - 2);
        let far = pixel(&out, W - 2, 1);
        assert!(
            close(corner, pixel(&lb, 1, H - 2), 1e-4),
            "the swept corner must be B, got {corner:?}"
        );
        assert!(
            close(far, pixel(&la, W - 2, 1), 1e-4),
            "the unswept corner must be A, got {far:?}"
        );
    }

    #[test]
    fn the_center_split_pulls_the_quadrants_inwards() {
        // The donor's centre split: the four quadrants of A slide towards
        // the centre, so at the midpoint only the CORNERS still show A and
        // the middle shows B.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("center_split", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        // The top-left quadrant slid left by w/4 and up by h/4, so the
        // destination (1, 1) shows the source (33, 19).
        let corner = pixel(&out, 1, 1);
        let middle = pixel(&out, W / 2, H / 2);
        assert!(
            close(corner, pixel(&la, 33, 19), 1e-4),
            "the corner must be A, got {corner:?}"
        );
        assert!(
            close(middle, pixel(&lb, W / 2, H / 2), 1e-4),
            "the middle must be B, got {middle:?}"
        );
    }

    #[test]
    fn the_split_slides_the_halves_apart() {
        // The donor's split: the left half of A slides left and the right
        // half slides right, so the middle shows B at the midpoint and the
        // outer quarters still show A (shifted by half a frame).
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("split_legacy", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let middle = pixel(&out, W / 2, H / 2);
        let edge = pixel(&out, 1, H / 2);
        assert!(
            close(middle, pixel(&lb, W / 2, H / 2), 1e-4),
            "the middle must be B, got {middle:?}"
        );
        assert!(
            close(edge, pixel(&la, 33, H / 2), 1e-4),
            "the outer quarter must be A, got {edge:?}"
        );
    }

    #[test]
    fn the_band_slide_moves_alternating_bands() {
        // The donor's band slide: six horizontal bands, the even ones slide
        // right and the odd ones left.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("band_slide", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let band = H / 12;
        let left = pixel(&out, W / 4, band);
        let right = pixel(&out, 3 * W / 4, band);
        assert!(
            close(left, pixel(&la, W / 4, band), 1e-4),
            "the left of band 0 must still be A, got {left:?}"
        );
        assert!(
            close(right, pixel(&lb, 3 * W / 4, band), 1e-4),
            "the right of band 0 must be B, got {right:?}"
        );
    }

    #[test]
    fn the_push_moves_b_in_from_the_west() {
        // The donor's push (legacy arm) with the default direction: B
        // enters from the left, so the left half shows B's RIGHT half and
        // the right half shows A's left half.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("push_legacy", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let left = pixel(&out, 2, H / 2);
        let right = pixel(&out, W - 3, H / 2);
        assert!(
            close(left, pixel(&lb, 66, H / 2), 1e-4),
            "the left must be B, got {left:?}"
        );
        assert!(
            close(right, pixel(&la, 61, H / 2), 1e-4),
            "the right must be A, got {right:?}"
        );
    }

    #[test]
    fn the_whip_blurs_the_middle_of_the_push() {
        // The donor's whip is the push with an EASED distance and a
        // horizontal Gaussian at the middle of the transition. At p = 0.5
        // the easing is 0.5 - the same as the push - so the ONLY difference
        // is the blur.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let push = render("push_legacy", 0.5, &m, &a, &b);
        let whip = render("whip_legacy", 0.5, &m, &a, &b);
        let d = mean_abs(&push, &whip);
        assert!(d > 1e-6, "the whip must blur the push, Δ {d}");
        assert!(d < 0.1, "the whip's blur must stay gentle, Δ {d}");
    }

    #[test]
    fn the_slide_moves_b_in_over_a() {
        // The donor's slide (legacy arm): A stays and B slides in over it
        // from the right, so at the midpoint the left half shows B's right
        // half and the right half still shows A.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("slide_legacy", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let left = pixel(&out, 2, H / 2);
        let right = pixel(&out, W - 3, H / 2);
        assert!(
            close(left, pixel(&lb, 66, H / 2), 1e-4),
            "the left must be B, got {left:?}"
        );
        assert!(
            close(right, pixel(&la, W - 3, H / 2), 1e-4),
            "the right must still be A, got {right:?}"
        );
    }

    #[test]
    fn the_cross_zoom_zooms_the_frame_in() {
        // The donor's cross zoom (legacy arm) zooms the outgoing frame in
        // for the first half, so its CENTRE pixel is still A's centre (the
        // zoom is followed by the donor's Gaussian, so it is close, not
        // exact).
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("cross_zoom_legacy", 0.25, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let centre = pixel(&out, W / 2, H / 2);
        let da = mean_abs(&centre, &pixel(&la, W / 2, H / 2));
        let db = mean_abs(&centre, &pixel(&lb, W / 2, H / 2));
        assert!(
            da < 0.05,
            "the zoomed centre must be A's centre, got {centre:?}"
        );
        assert!(da < db, "the zoomed centre must be A's centre, not B's");
    }

    #[test]
    fn the_flip_over_squeezes_a_to_the_middle() {
        // The donor's flip over: A is squeezed horizontally towards the
        // centre, so the edges become transparent.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("flip_over", 0.25, &m, &a, &b);
        let la = linear(&a);
        assert!(
            pixel(&out, 0, H / 2)[3] < 1e-4,
            "the squeezed edge must be transparent"
        );
        assert!(
            mean_abs(&pixel(&out, W / 2, H / 2), &pixel(&la, W / 2, H / 2)) < 0.05,
            "the centre must be A's centre"
        );
    }

    #[test]
    fn the_cube_spin_swings_a_from_the_left() {
        // The donor's cube spin: A shrinks towards the left edge (scale
        // 1 - p) while B swings in from the right (scale p, offset
        // w·(1 - p)).
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let c = ctx("cube_spin", 0.25, &m, &a, &b);
        let out = render("cube_spin", 0.25, &m, &a, &b);
        // A is scaled by 0.75 about the left edge: destination 12 samples
        // source 12.5 / 0.75.
        let left = pixel(&out, 12, H / 2);
        let want_left = c.sac(12.5 / 0.75, H as f32 / 2.0 + 0.5);
        assert!(
            close(left, want_left, 1e-4),
            "the left must be A, got {left:?} want {want_left:?}"
        );
        // B is scaled by 0.25 at x = 0.75·w: destination 115 samples
        // source (115.5 - 0.75·w) / 0.25. The donor's resample BOX-PRE-
        // FILTERS when it minifies by more than 2x (it halves the source
        // first), so the sample is a 2x2 box average, not the plain
        // bilinear - hence the looser tolerance.
        let right = pixel(&out, 115, H / 2);
        let want_right = c.sbc((115.5 - 0.75 * W as f32) / 0.25, H as f32 / 2.0 + 0.5);
        assert!(
            close(right, want_right, 0.01),
            "the right must be B, got {right:?} want {want_right:?}"
        );
    }

    #[test]
    fn the_page_turn_folds_the_frame_diagonally() {
        // The donor's page turn: a diagonal fold line sweeping from the
        // bottom-right corner, with a shaded curl band just above it.
        let (a, b) = (frame_a(), frame_b());
        let m = map(&[]);
        let out = render("page_turn", 0.5, &m, &a, &b);
        let (la, lb) = (linear(&a), linear(&b));
        let corner = pixel(&out, W - 2, H - 2);
        assert!(
            close(corner, pixel(&lb, W - 2, H - 2), 1e-4),
            "the folded corner must be B, got {corner:?}"
        );
        // Just above the fold line the colour is shaded down.
        let fx = (0.58 * W as f32) as usize;
        let fy = (0.39 * H as f32) as usize;
        let shaded = pixel(&out, fx, fy);
        let plain = pixel(&la, fx, fy);
        assert!(
            shaded[0] < plain[0] * 0.95,
            "the curl band must be shaded down, got {shaded:?} vs {plain:?}"
        );
    }
}
