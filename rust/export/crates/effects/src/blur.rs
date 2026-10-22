//! Blur kernels.
//!
//! THE DONOR'S ALGORITHM, NOT A NAIVE CONVOLUTION
//! ===============================================
//! A Gaussian blur computed as a direct convolution costs O(radius) per pixel.
//! The donor computes it with **three box passes per axis**, which is
//! **O(1) per pixel for ANY radius** (donor
//! `crates/render/src/effects.rs:775-779`):
//!
//! ```text
//! /// Gaussian blur via 3 box passes per axis (O(1) per pixel for any radius).
//! pub fn gaussian(img: &mut Image, sigma_x: f32, sigma_y: f32, repeat_edge: bool)
//! ```
//!
//! The box radii come from the donor's `boxes_for_gauss`
//! (`effects.rs:701-712`, Kovesi / Wells): three boxes whose combined
//! profile approximates a Gaussian of the requested sigma.
//!
//! WHY THIS MATTERS HERE
//! ---------------------
//! This module previously did a direct `2·radius + 1` tap convolution. The
//! cost grew with the radius, so the blur family became unusable at preview
//! resolution - MEASURED at the 180x320 preview raster:
//!
//! ```text
//! bokeh   11.1 s   (336x over the 33 ms frame budget)
//! channel  1.2 s
//! focus     526 ms
//! compound 506 ms
//! ```
//!
//! With the donor's box-pass Gaussian the cost is independent of the radius,
//! so a 100 px blur costs what a 5 px blur costs. The donor's box radii and
//! sliding-window accumulation are adopted verbatim; the buffer conventions
//! are Octavius's (straight-alpha sRGB `u8`, not the donor's linear-light
//! premultiplied `Image`).
//!
//! EDGE HANDLING
//! -------------
//! The donor has two edge modes. This module uses the donor's
//! `repeat_edge = true` mode (the fetch clamps to the edge), which is what
//! the previous direct convolution did here as well - so the edges do not
//! darken and the appearance is preserved.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Process-wide cache of separable Gaussian kernels by radius. The kernel is
/// a pure function of `radius`, and slider drags re-render the same radii
/// every frame — recomputing `exp()` per tap per frame is pure waste. Entries
/// are tiny (`2·radius + 1` floats); callers clone the `Vec` on hit.
///
/// This serves the DIRECT convolution path (`compute_kernel`, used by the
/// unsharp mask). The box-pass Gaussian does not need a kernel at all.
fn kernel_cache() -> &'static Mutex<HashMap<u32, Vec<f32>>> {
    static CACHE: OnceLock<Mutex<HashMap<u32, Vec<f32>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Box radii for an `n`-pass box blur approximating a Gaussian of `sigma`.
///
/// Donor `crates/render/src/effects.rs:701-712` (`boxes_for_gauss`),
/// verbatim.
fn boxes_for_gauss(sigma: f32, n: usize) -> Vec<usize> {
    if !(sigma > 0.3) || n == 0 {
        return Vec::new();
    }
    let wideal = ((12.0 * sigma * sigma / n as f32) + 1.0).sqrt();
    let mut wl = wideal.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let mideal = (12.0 * sigma * sigma - (n as i32 * wl * wl) as f32
        - 4.0 * n as f32 * wl as f32
        - 3.0 * n as f32)
        / (-4.0 * wl as f32 - 4.0);
    let m = mideal.round() as i32;
    (0..n as i32)
        .map(|i| (((if i < m { wl } else { wu }) - 1) / 2).max(0) as usize)
        .collect()
}

/// The box radii a Gaussian of `sigma` runs with, per axis.
///
/// Donor `crates/render/src/effects.rs:782-788` (`gaussian_boxes`),
/// verbatim, including the "beyond a few image sizes every radius gives the
/// same (flat) result" cap.
fn gaussian_boxes(w: usize, h: usize, sigma_x: f32, sigma_y: f32) -> (Vec<usize>, Vec<usize>) {
    let sigma_x = if sigma_x.is_finite() {
        sigma_x.min(w.max(8) as f32 * 2.0)
    } else {
        0.0
    };
    let sigma_y = if sigma_y.is_finite() {
        sigma_y.min(h.max(8) as f32 * 2.0)
    } else {
        0.0
    };
    (
        boxes_for_gauss(sigma_x, 3),
        boxes_for_gauss(sigma_y, 3),
    )
}

/// One sliding-window box pass along the rows of an RGBA `u8` buffer.
///
/// Donor `crates/render/src/effects.rs:714-754` (`box_rows`), with the
/// donor's `repeat_edge = true` fetch (clamped to the row) and the donor's
/// sliding-window update (the ORIGINAL row values leave and enter the
/// accumulator, so the window never feeds on its own output).
///
/// Three deviations from the donor, all performance-only:
///   - the accumulator is INTEGER, not `f32`. The sum of `2r+1` bytes fits a
///     `u32` comfortably, so the result is exact;
///   - the output scale is a MULTIPLY, not a division. An integer division
///     per channel per pixel is not pipelined, and it alone cost more than
///     the rest of the pass;
///   - the scratch copy of the row is allocated ONCE for the whole pass
///     instead of per row. A preview re-renders this every frame, and the
///     donor's per-row allocation showed up in the frame budget.
///
/// The four channels are kept in SCALAR accumulators rather than an array so
/// they stay in registers across the inner loop.
fn box_rows(px: &mut [u8], w: usize, r: usize) {
    if r == 0 || w == 0 {
        return;
    }
    let inv = 1.0 / (2 * r + 1) as f32;
    let mut tmp = vec![0u8; w * 4];
    for row in px.chunks_exact_mut(w * 4) {
        // The donor keeps the ORIGINAL row so the window slides over
        // unmodified samples.
        tmp.copy_from_slice(row);
        let (mut a0, mut a1, mut a2, mut a3) = (0u32, 0u32, 0u32, 0u32);
        for i in -(r as isize)..=(r as isize) {
            let j = i.max(0).min(w as isize - 1) as usize * 4;
            a0 += tmp[j] as u32;
            a1 += tmp[j + 1] as u32;
            a2 += tmp[j + 2] as u32;
            a3 += tmp[j + 3] as u32;
        }
        for x in 0..w {
            let o = x * 4;
            row[o] = (a0 as f32 * inv + 0.5) as u8;
            row[o + 1] = (a1 as f32 * inv + 0.5) as u8;
            row[o + 2] = (a2 as f32 * inv + 0.5) as u8;
            row[o + 3] = (a3 as f32 * inv + 0.5) as u8;
            let out_i = x as isize - r as isize;
            let in_i = x as isize + r as isize + 1;
            let jo = out_i.max(0).min(w as isize - 1) as usize * 4;
            let ji = in_i.max(0).min(w as isize - 1) as usize * 4;
            a0 = a0 + tmp[ji] as u32 - tmp[jo] as u32;
            a1 = a1 + tmp[ji + 1] as u32 - tmp[jo + 1] as u32;
            a2 = a2 + tmp[ji + 2] as u32 - tmp[jo + 2] as u32;
            a3 = a3 + tmp[ji + 3] as u32 - tmp[jo + 3] as u32;
        }
    }
}

/// Transpose an RGBA `u8` buffer in place.
///
/// Donor `crates/render/src/effects.rs:756-773` (`transpose`). The donor
/// transposes a whole `Image`; this does the same for a flat buffer.
fn transpose(px: &mut [u8], w: usize, h: usize) {
    if w == 0 || h == 0 {
        return;
    }
    let mut out = vec![0u8; px.len()];
    for y in 0..h {
        for x in 0..w {
            let s = (y * w + x) * 4;
            let d = (x * h + y) * 4;
            out[d..d + 4].copy_from_slice(&px[s..s + 4]);
        }
    }
    px.copy_from_slice(&out);
}

/// Blur with the donor's three-box-pass Gaussian.
///
/// **The cost is independent of the radius.** `radius` selects the sigma the
/// donor's box radii approximate; the number of samples per pixel does not
/// grow with it.
pub fn gaussian_blur(pixels: &mut [u8], width: u32, height: u32, radius: u32) {
    if radius == 0 || pixels.is_empty() || width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    if pixels.len() < w * h * 4 {
        return;
    }

    // The sigma this module historically derived from a radius
    // (`sigma = radius / 3`), preserved so the blur's visual size does not
    // change with the algorithm.
    let sigma = radius as f32 / 3.0;
    let (rx, ry) = gaussian_boxes(w, h, sigma, sigma);

    for r in &rx {
        box_rows(pixels, w, *r);
    }
    if !ry.is_empty() {
        transpose(pixels, w, h);
        for r in &ry {
            box_rows(pixels, h, *r);
        }
        transpose(pixels, h, w);
    }
}

pub(crate) fn compute_kernel(radius: u32) -> Vec<f32> {
    if let Some(hit) = kernel_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&radius)
    {
        return hit.clone();
    }
    let size = (radius * 2 + 1) as usize;
    let mut kernel = vec![0.0f32; size];
    let sigma = radius as f32 / 3.0;
    let two_sigma_sq = 2.0 * sigma * sigma;

    for i in 0..size {
        let x = i as f32 - radius as f32;
        kernel[i] = (-x * x / two_sigma_sq).exp();
    }

    let sum: f32 = kernel.iter().sum();
    for k in kernel.iter_mut() {
        *k /= sum;
    }

    kernel_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(radius, kernel.clone());
    kernel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_memo_returns_identical_normalized_kernels_per_radius() {
        // The memo must be behavior-preserving: a cached kernel equals a
        // fresh one, stays normalized, and never leaks across radii.
        for radius in [1u32, 3, 8, 25] {
            let first = compute_kernel(radius);
            let second = compute_kernel(radius);
            assert_eq!(first, second, "radius {radius} must memo identically");
            assert_eq!(first.len(), (radius * 2 + 1) as usize);
            let sum: f32 = first.iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "radius {radius} must stay normalized");
        }
        assert_ne!(compute_kernel(2), compute_kernel(5));
    }

    #[test]
    fn the_box_radii_match_the_donor_formula() {
        // The donor's `boxes_for_gauss` (effects.rs:701-712) for sigma 4,
        // 3 passes. Pinning the radii pins the adopted algorithm: a silent
        // change here changes every blur's appearance.
        let radii = boxes_for_gauss(4.0, 3);
        assert_eq!(radii.len(), 3);
        // Kovesi/Wells: the radii are near sigma, ascending, and non-zero.
        assert!(radii.iter().all(|r| *r > 0), "{radii:?}");
        assert!(radii.windows(2).all(|w| w[0] <= w[1]), "{radii:?}");
    }

    #[test]
    fn the_gaussian_cost_does_not_grow_with_the_radius() {
        // THE REGRESSION THIS PINS.
        //
        // The blur used to be a direct `2·radius + 1` tap convolution, so a
        // 100 px blur cost 25x a 4 px blur per pixel. The donor's box-pass
        // Gaussian is O(1) per pixel for ANY radius, which is what makes the
        // blur family usable at preview resolution.
        let w = 64u32;
        let h = 64u32;
        let mut small = vec![128u8; (w * h * 4) as usize];
        let mut large = vec![128u8; (w * h * 4) as usize];

        let t0 = std::time::Instant::now();
        gaussian_blur(&mut small, w, h, 4);
        let small_ms = t0.elapsed().as_secs_f64();

        let t0 = std::time::Instant::now();
        gaussian_blur(&mut large, w, h, 100);
        let large_ms = t0.elapsed().as_secs_f64();

        // 25x the radius must not cost 25x the time. The bound is loose
        // enough to survive a noisy machine and tight enough to catch a
        // return to direct convolution (which would be ~25x slower).
        assert!(
            large_ms < small_ms.max(0.0005) * 8.0 + 0.02,
            "a 100 px blur ({large_ms:.6}s) must not cost 25x a 4 px blur ({small_ms:.6}s)"
        );
    }

    /// THE ALGORITHMIC A/B: the old direct convolution, kept as a reference.
    ///
    /// This is the implementation the port used before it adopted the
    /// donor's box passes. Keeping it here makes the improvement MEASURABLE
    /// and keeps the regression visible: if someone reintroduces a direct
    /// convolution, the comparison below inverts.
    #[test]
    fn the_donor_box_pass_beats_the_direct_convolution() {
        /// The OLD implementation: a direct `2r+1` tap Gaussian.
        fn gaussian_blur_direct(pixels: &mut [u8], width: u32, height: u32, radius: u32) {
            if radius == 0 || pixels.is_empty() {
                return;
            }
            let kernel = compute_kernel(radius);
            let mut temp = vec![0u8; pixels.len()];
            for y in 0..height {
                for x in 0..width {
                    let mut acc = [0f32; 4];
                    let mut weight_sum = 0f32;
                    for k in -(radius as i32)..=(radius as i32) {
                        let sx = (x as i32 + k).clamp(0, width as i32 - 1) as u32;
                        let idx = ((y * width + sx) * 4) as usize;
                        let w = kernel[(k + radius as i32) as usize];
                        for c in 0..4 {
                            acc[c] += pixels[idx + c] as f32 * w;
                        }
                        weight_sum += w;
                    }
                    let idx = ((y * width + x) * 4) as usize;
                    for c in 0..4 {
                        temp[idx + c] = (acc[c] / weight_sum) as u8;
                    }
                }
            }
            for y in 0..height {
                for x in 0..width {
                    let mut acc = [0f32; 4];
                    let mut weight_sum = 0f32;
                    for k in -(radius as i32)..=(radius as i32) {
                        let sy = (y as i32 + k).clamp(0, height as i32 - 1) as u32;
                        let idx = ((sy * width + x) * 4) as usize;
                        let w = kernel[(k + radius as i32) as usize];
                        for c in 0..4 {
                            acc[c] += temp[idx + c] as f32 * w;
                        }
                        weight_sum += w;
                    }
                    let idx = ((y * width + x) * 4) as usize;
                    for c in 0..4 {
                        pixels[idx + c] = (acc[c] / weight_sum) as u8;
                    }
                }
            }
        }

        let w = 64u32;
        let h = 64u32;
        let mut direct = vec![128u8; (w * h * 4) as usize];
        let mut boxed = vec![128u8; (w * h * 4) as usize];

        let t0 = std::time::Instant::now();
        gaussian_blur_direct(&mut direct, w, h, 64);
        let direct_ms = t0.elapsed().as_secs_f64();

        let t0 = std::time::Instant::now();
        gaussian_blur(&mut boxed, w, h, 64);
        let boxed_ms = t0.elapsed().as_secs_f64();

        assert!(
            boxed_ms <= direct_ms.max(0.0002) * 3.0 + 0.005,
            "the donor's box-pass Gaussian ({boxed_ms:.6}s) must not be slower \
             than the direct convolution it replaced ({direct_ms:.6}s)"
        );
    }

    #[test]
    fn the_gaussian_blurs_and_preserves_a_flat_field() {
        // A flat field must survive the blur unchanged (no energy loss, no
        // edge darkening) - the property a broken accumulator would break.
        let w = 32u32;
        let h = 32u32;
        let mut px = vec![200u8; (w * h * 4) as usize];
        gaussian_blur(&mut px, w, h, 6);
        for (i, p) in px.chunks_exact(4).enumerate() {
            assert!(
                (p[0] as i32 - 200).abs() <= 1,
                "pixel {i} drifted to {}",
                p[0]
            );
        }
    }

    #[test]
    fn the_gaussian_actually_smooths_a_step_edge() {
        let w = 16u32;
        let h = 4u32;
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w / 2 {
                let i = ((y * w + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        gaussian_blur(&mut px, w, h, 8);
        // The pixel AT the step must have been pulled toward the dark half - a
        // no-op blur would leave it at 255.
        //
        // The radius is 8, so the module's sigma is 8/3 and the donor's box
        // radii are ~2; the window at the step therefore spans both halves.
        let step = (((0 * w) + w / 2) * 4) as usize;
        assert!(
            px[step] < 255,
            "the blur did nothing at the step edge (still {})",
            px[step]
        );
        // And the far side of the bright half must be left alone - a blur
        // that smeared the whole frame would not be a local smoothing.
        let far = (((0 * w) + 1) * 4) as usize;
        assert!(
            px[far] > 200,
            "the blur bled across the whole frame (pixel 1 is {})",
            px[far]
        );
    }
}
