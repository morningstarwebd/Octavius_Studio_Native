//! Vendored donor math: `auto-align` (Utility).
//!
//! Source: `filmcraft-main/crates/render/src/vfx/distort.rs:452-487`
//! (with `affine_warp` at `vfx/mod.rs:412-417` → `image.rs:83-118`
//! `transformed`), dispatched at `vfx/mod.rs:478`. Donor def:
//! `filmcraft-main/crates/project/src/effect/vfx.rs:741-751`.
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: the donor finds the alpha bounding box, computes an integer
//! translate, and resamples through an affine. Octavius does the same two
//! steps but keeps the buffer in sRGB straight-alpha: the bbox comes from
//! the alpha channel, and the translate is an integer copy (equivalent to
//! the donor's `transformed` with a rounded translation, whose bilinear
//! taps land exactly on source texels). Choice indices: horizontal
//! 0=None/1=Left/2=Center/3=Right, vertical 0=None/1=Top/2=Center/3=Bottom.

/// Apply `auto-align` in place on `pixels` (RGBA8, straight alpha).
///
/// `horizontal`/`vertical` are donor choice indices; `margin_x`/`margin_y`
/// are pixels.
#[allow(clippy::too_many_arguments)]
pub fn auto_align(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    horizontal: u32,
    vertical: u32,
    margin_x: f32,
    margin_y: f32,
) {
    // Donor early-out: no axis selected.
    if horizontal == 0 && vertical == 0 {
        return;
    }
    let (w, h) = (width as usize, height as usize);

    // Alpha bounding box over the source (donor `distort.rs:458-470`).
    let mut x0 = usize::MAX;
    let mut x1 = 0usize;
    let mut y0 = usize::MAX;
    let mut y1 = 0usize;
    for y in 0..h {
        for x in 0..w {
            let a = pixels[(y * w + x) * 4 + 3];
            // donor threshold: `> 0.01` on normalized alpha → 2/255 here.
            if a > 2 {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    // Nothing visible → donor early-out.
    if x0 == usize::MAX {
        return;
    }
    let (x0, x1) = (x0 as f64, x1 as f64 + 1.0);
    let (y0, y1) = (y0 as f64, y1 as f64 + 1.0);
    let (mx, my) = (margin_x as f64, margin_y as f64);
    let (fw, fh) = (width as f64, height as f64);

    let dx = match horizontal {
        1 => mx - x0,
        2 => (fw - (x1 - x0)) / 2.0 - x0,
        3 => fw - mx - x1,
        _ => 0.0,
    };
    let dy = match vertical {
        1 => my - y0,
        2 => (fh - (y1 - y0)) / 2.0 - y0,
        3 => fh - my - y1,
        _ => 0.0,
    };
    // Donor rounds the translate; integer taps make the resample exact.
    let (dx, dy) = (dx.round() as i64, dy.round() as i64);

    // Snapshot the source, then rewrite the frame as the translated copy.
    // (The donor's `transformed` skips out-of-bounds taps, leaving them
    // transparent.)
    let src = pixels.to_vec();
    for px in pixels.chunks_exact_mut(4) {
        px.fill(0);
    }
    for y in 0..h {
        let src_y = y as i64 - dy;
        if src_y < 0 || src_y >= h as i64 {
            continue;
        }
        for x in 0..w {
            let src_x = x as i64 - dx;
            if src_x < 0 || src_x >= w as i64 {
                continue;
            }
            let si = ((src_y as usize) * w + src_x as usize) * 4;
            let di = (y * w + x) * 4;
            pixels[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 2×2 opaque square exactly centred in a transparent frame
    /// (4px margin all round, so centring is a no-op and the left/right
    /// moves are exact).
    fn centred_square(w: u32, h: u32) -> Vec<u8> {
        let mut p = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                if (4..6).contains(&x) && (4..6).contains(&y) {
                    let i = ((y * w + x) * 4) as usize;
                    p[i] = 200;
                    p[i + 1] = 100;
                    p[i + 2] = 50;
                    p[i + 3] = 255;
                }
            }
        }
        p
    }

    fn alpha_at(p: &[u8], w: u32, x: u32, y: u32) -> u8 {
        p[((y * w + x) * 4 + 3) as usize]
    }

    #[test]
    fn centre_alignment_is_a_no_op_for_centred_content() {
        let mut dst = centred_square(10, 10);
        let orig = dst.clone();
        auto_align(&mut dst, 10, 10, 2, 2, 0.0, 0.0);
        assert_eq!(orig, dst, "centring centred content must be a no-op");
    }

    #[test]
    fn left_alignment_touches_the_margin() {
        let mut dst = centred_square(10, 10);
        auto_align(&mut dst, 10, 10, 1, 0, 2.0, 0.0);
        // Content is 2px wide and moves left so its left edge is at the margin.
        assert_eq!(
            alpha_at(&dst, 10, 2, 5),
            255,
            "left edge must be at the margin"
        );
        assert_eq!(alpha_at(&dst, 10, 1, 5), 0, "nothing left of the margin");
        assert_eq!(alpha_at(&dst, 10, 3, 5), 255);
        assert_eq!(alpha_at(&dst, 10, 4, 5), 0, "content is 2px wide");
    }

    #[test]
    fn right_alignment_touches_the_far_margin() {
        let mut dst = centred_square(10, 10);
        auto_align(&mut dst, 10, 10, 3, 0, 2.0, 0.0);
        assert_eq!(
            alpha_at(&dst, 10, 7, 5),
            255,
            "right edge must meet the far margin"
        );
        assert_eq!(alpha_at(&dst, 10, 8, 5), 0, "nothing right of the margin");
        assert_eq!(alpha_at(&dst, 10, 6, 5), 255);
        assert_eq!(alpha_at(&dst, 10, 5, 5), 0, "content is 2px wide");
    }

    #[test]
    fn no_axis_selected_is_a_no_op() {
        let mut dst = centred_square(10, 10);
        let orig = dst.clone();
        auto_align(&mut dst, 10, 10, 0, 0, 0.0, 0.0);
        assert_eq!(orig, dst, "no axis selected must leave the frame untouched");
    }

    #[test]
    fn fully_transparent_source_is_a_no_op() {
        let mut dst = vec![0u8; 4 * 10 * 10];
        let orig = dst.clone();
        auto_align(&mut dst, 10, 10, 1, 1, 0.0, 0.0);
        assert_eq!(orig, dst, "nothing visible must leave the frame untouched");
    }
}
