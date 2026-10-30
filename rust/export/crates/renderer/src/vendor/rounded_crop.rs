//! Vendored donor math: `rounded-crop` (Image-Control).
//!
//! Source: `filmcraft-main/crates/render/src/vfx/distort.rs:389-416`,
//! dispatched at `vfx/mod.rs:469`. Donor def:
//! `filmcraft-main/crates/project/src/effect/vfx.rs:437-452`.
//! Helpers (as called by the donor): `distort.rs:362-370` `round_rect_sdf`
//! and `mod.rs:266-272` `over`, both re-exported verbatim from the
//! Octavius `vendor` modules.
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: the donor runs on a linear-light premultiplied `f32` buffer.
//! Octavius buffers are sRGB straight-alpha, so we `load_linear_premult`
//! the frame, run the donor pixel loop verbatim (the border `over` and the
//! feather alpha scale both operate on premultiplied values), and
//! `store_linear_premult` back to sRGB. Params: `left/top/right/bottom` are
//! percents of frame size, `radius/feather/border` are pixels.

use super::color::srgb_to_linear;
use super::stylize::over;
use super::transform::round_rect_sdf;
use crate::{load_linear_premult, store_linear_premult};

/// Apply `rounded-crop` in place on `pixels` (RGBA8, straight alpha).
///
/// `left/top/right/bottom` are 0..100 percents; `radius/feather/border` are
/// pixels; `border_color` arrives 0..255 sRGB (EffectParams convention) and
/// is normalized then linearized, verbatim donor `bc = lin(cv(..))`
/// (`distort.rs:395`): the border is composited into the linear-light
/// premultiplied buffer, so raw sRGB here would render too bright.
#[allow(clippy::too_many_arguments)]
pub fn rounded_crop(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
    feather: f32,
    border: f32,
    border_color: [f32; 3],
) {
    let (w, h) = (width as f32, height as f32);
    // Donor geometry: percentages are of frame size; radius is clamped to
    // half the smallest side of the crop rect.
    let l = left / 100.0 * w;
    let t = top / 100.0 * h;
    let r = w - right / 100.0 * w;
    let b = h - bottom / 100.0 * h;
    let rad = radius.min(((r - l).min(b - t) / 2.0).max(0.0));
    // Donor `lin(cv("border_color"))`: 0..255 sRGB -> 0..1 -> linear light.
    // Values already 0..1 pass through unchanged.
    let norm = |v: f32| {
        let s = if v > 1.0 {
            (v / 255.0).clamp(0.0, 1.0)
        } else {
            v.clamp(0.0, 1.0)
        };
        srgb_to_linear(s)
    };
    let bc = [
        norm(border_color[0]),
        norm(border_color[1]),
        norm(border_color[2]),
    ];

    let mut px = load_linear_premult(pixels);
    for (y, row) in px.chunks_exact_mut(width as usize * 4).enumerate() {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let d = round_rect_sdf(x as f32 + 0.5, y as f32 + 0.5, l, t, r, b, rad);
            if border > 0.0 {
                // coverage of the band −border < d < 0 just inside the edge
                let k = (0.5 - d).clamp(0.0, 1.0) - (0.5 - d - border).clamp(0.0, 1.0);
                if k > 0.0 {
                    over(p, [bc[0] * k, bc[1] * k, bc[2] * k, k]);
                }
            }
            let a = if feather > 0.0 {
                (-d / feather).clamp(0.0, 1.0)
            } else {
                (0.5 - d).clamp(0.0, 1.0)
            };
            if a < 1.0 {
                for v in p.iter_mut() {
                    *v *= a;
                }
            }
        }
    }
    store_linear_premult(pixels, &px);
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: u8 = 255;

    fn solid(w: u32, h3: u32) -> Vec<u8> {
        let mut p = vec![F; (w * h3 * 4) as usize];
        for px in p.chunks_exact_mut(4) {
            px[3] = 255;
        }
        p
    }

    #[test]
    fn interior_is_identity() {
        // A full-frame crop with no feather and no border leaves every pixel
        // untouched: the SDF is ≥ 0.5 inside everywhere... rather, the alpha
        // ramp covers 0..1 across the frame and the frame edge is the rect
        // edge, so only the outermost pixel centres are borderline. Use a
        // fully-interior-sized rect to make the identity exact.
        let mut src = solid(8, 8);
        let orig = src.clone();
        rounded_crop(
            &mut src,
            8,
            8,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            [0.0, 0.0, 0.0],
        );
        // With no feather, alpha = (0.5 − d).clamp(0,1). At the rect corner
        // (0.5,0.5) with an 8×8 rect: d = round_rect_sdf(0.5,0.5,0,0,8,8,0)
        // = −3.5, so a = 1 → untouched.
        assert_eq!(src, orig, "full-frame crop must be the identity");
    }

    #[test]
    fn crop_shrinks_the_alpha_bbox() {
        // Cropping 25% on every side of an 8×8 frame leaves the middle
        // quarter (x 2..6, y 2..6) opaque — 16 of 64 pixels.
        let mut src = solid(8, 8);
        rounded_crop(
            &mut src,
            8,
            8,
            25.0,
            25.0,
            25.0,
            25.0,
            0.0,
            0.0,
            0.0,
            [0.0, 0.0, 0.0],
        );
        let opaque = src.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert_eq!(opaque, 16, "expected a quarter opaque, got {opaque}");
        assert_eq!(src[3], 0, "corner pixel must be transparent");
        assert_eq!(src[(8 * 2 + 2) * 4 + 3], 255, "rect corner must be opaque");
    }

    #[test]
    fn border_color_is_linearized_like_donor() {
        // Donor `bc = lin(cv("border_color"))` (`distort.rs:395`): a mid-gray
        // 0-255 border must composite darker than raw sRGB would — i.e. the
        // stored border pixel must be below the naive sRGB value.
        let mut lin = vec![0u8; 4 * 8 * 8];
        for px in lin.chunks_exact_mut(4) {
            px[3] = 255;
        }
        rounded_crop(
            &mut lin,
            8,
            8,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            2.0,
            [128.0, 128.0, 128.0],
        );
        let top: Vec<u8> = lin.chunks_exact(4).take(8).map(|p| p[0]).collect();
        assert!(top.iter().any(|&v| v > 0), "border must paint, got {top:?}");
        // Linearized 128/255 (~0.216 linear -> ~0.502*edge coverage) stays
        // well under the raw 128 sRGB the old code composited.
        assert!(
            top.iter().all(|&v| v <= 128),
            "border must be linearized, got {top:?}"
        );
    }

    #[test]
    fn border_paints_an_edge_band() {
        let mut src = vec![0u8; 4 * 8 * 8];
        for px in src.chunks_exact_mut(4) {
            px[3] = 255;
        }
        // White 2px border on a black frame.
        rounded_crop(
            &mut src,
            8,
            8,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            2.0,
            [1.0, 1.0, 1.0],
        );
        // The row inside the border band can no longer be pure black.
        let any_bright = src.chunks_exact(4).take(8).any(|p| p[0] > 20);
        assert!(any_bright, "top row must contain a border highlight");
    }

    #[test]
    fn feather_softens_the_edge() {
        let mut src = solid(8, 8);
        // Crop 25% left/right (rect x 2..6) with a 1px feather.
        rounded_crop(
            &mut src,
            8,
            8,
            25.0,
            0.0,
            25.0,
            0.0,
            0.0,
            1.0,
            0.0,
            [0.0, 0.0, 0.0],
        );
        let y = 4;
        // x=3 is 1.5px inside the rect (d ≤ −1) → fully opaque.
        assert_eq!(src[(y * 8 + 3) * 4 + 3], 255, "1px inside must be opaque");
        // x=2 sits 0.5px inside (d = −0.5) → half coverage.
        let a_edge = src[(y * 8 + 2) * 4 + 3];
        assert!(
            a_edge > 0 && a_edge < 255,
            "edge pixel must ramp, got {a_edge}"
        );
        // x=1 is 1.5px outside (d = +0.5) → transparent.
        assert_eq!(src[(y * 8 + 1) * 4 + 3], 0, "outside must be transparent");
    }
}
