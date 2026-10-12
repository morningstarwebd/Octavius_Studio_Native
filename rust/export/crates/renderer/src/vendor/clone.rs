//! Vendored donor math: `clone` (Utility).
//!
//! Source: `filmcraft-main/crates/render/src/vfx/distort.rs:419-448`,
//! dispatched at `vfx/mod.rs:482`. Donor def:
//! `filmcraft-main/crates/project/src/effect/vfx.rs:766-776`.
//! Sampler: `lights::sample_transparent` (donor `image.rs:41-62` `sample_bilinear`,
//! i.e. transparent outside the source rect).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: the donor runs the whole frame in linear-light premultiplied
//! `f32` (`Image`). Octavius buffers are sRGB straight-alpha, so we
//! `load_linear_premult` the frame, run the donor resample verbatim, and
//! `store_linear_premult` back to sRGB. `columns`/`rows` must already be
//! clamped to 1..16; `gap` is pixels. A 1×1 grid is a donor early-out.

use super::lights::sample_transparent;
use crate::{load_linear_premult, store_linear_premult};

/// Apply `clone` in place on `pixels` (RGBA8, straight alpha).
///
/// `columns`/`rows` must already be clamped to 1..16; `gap` is pixels.
pub fn clone_fx(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    columns: u32,
    rows: u32,
    gap: f32,
    mirror: bool,
) {
    // Donor early-out: a single tile is the identity.
    if columns == 1 && rows == 1 {
        return;
    }
    let (w, h) = (width as f64, height as f64);
    let gap = gap as f64;
    let tw = ((w - gap * (columns - 1) as f64) / columns as f64).max(1.0);
    let th = ((h - gap * (rows - 1) as f64) / rows as f64).max(1.0);
    // One common scale for both axes so tiles never stretch.
    let s = (tw / w).min(th / h);
    let src_f = load_linear_premult(pixels);
    let len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|p| p.checked_mul(4))
        .unwrap_or(0);
    if len == 0 || src_f.len() < len {
        return;
    }
    let mut out_f = vec![0.0f32; len];

    let cols = columns as usize;
    let rws = rows as usize;
    for y in 0..height as usize {
        for x in 0..width as usize {
            let i = (y * width as usize + x) * 4;
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let (mut ci, mut ri) = (
                (px / (tw + gap)).floor() as usize,
                (py / (th + gap)).floor() as usize,
            );
            ci = ci.min(cols - 1);
            ri = ri.min(rws - 1);
            let (ox, oy) = (
                ci as f64 * (tw + gap) + (tw - w * s) / 2.0,
                ri as f64 * (th + gap) + (th - h * s) / 2.0,
            );
            let mut u = (px - ox) / s;
            let v = (py - oy) / s;
            if mirror && (ci + ri) % 2 == 1 {
                u = w - u;
            }
            let p = if u < 0.0 || v < 0.0 || u > w || v > h {
                [0.0; 4]
            } else {
                sample_transparent(&src_f, width as usize, height as usize, u as f32, v as f32)
            };
            out_f[i..i + 4].copy_from_slice(&p);
        }
    }
    store_linear_premult(pixels, &out_f);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, v: u8) -> Vec<u8> {
        let mut p = vec![v; (w * h * 4) as usize];
        for px in p.chunks_exact_mut(4) {
            px[3] = 255;
        }
        p
    }

    #[test]
    fn two_columns_are_identical_halves() {
        // A 2×1 clone with no gap splits the frame into two identical halves
        // (the source scaled to half width). Both halves must agree.
        let mut dst = solid(8, 4, 200);
        clone_fx(&mut dst, 8, 4, 2, 1, 0.0, false);
        for y in 0..4u32 {
            let l = ((y * 8) * 4) as usize;
            let r = ((y * 8 + 4) * 4) as usize;
            let a = dst[l..l + 3].to_vec();
            let b = dst[r..r + 3].to_vec();
            assert_eq!(a, b, "row {y}: halves differ ({a:?} vs {b:?})");
        }
    }

    #[test]
    fn gap_leaves_a_transparent_seam() {
        let mut dst = solid(8, 2, 200);
        // 2 columns with a 4px gap: the seam is transparent.
        clone_fx(&mut dst, 8, 2, 2, 1, 4.0, false);
        // Columns span 0..3 and 4..7 in an 8px frame, so the seam is at x=3/4.
        let seam = [
            dst[(3 * 4) + 3], // row 0, column 3
            dst[(4 * 4) + 3], // row 0, column 4
        ];
        assert!(
            seam.contains(&0),
            "expected a transparent seam, got {seam:?}"
        );
    }

    #[test]
    fn mirrored_grid_preserves_a_uniform_source() {
        // Mirroring a uniform source is a no-op: every tile is uniform, so
        // any leftover pixel proves a coordinate bug.
        let mut dst = solid(8, 4, 200);
        clone_fx(&mut dst, 8, 4, 2, 2, 0.0, true);
        for px in dst.chunks_exact(4) {
            assert_eq!(px[0], 200, "mirror broke a uniform tile: {:?}", px);
        }
    }

    #[test]
    fn one_tile_is_a_no_op() {
        let mut dst = solid(8, 4, 200);
        let before = dst.clone();
        clone_fx(&mut dst, 8, 4, 1, 1, 0.0, false);
        assert_eq!(before, dst, "1x1 must leave the frame untouched");
    }
}
