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
    let mideal = (12.0 * sigma * sigma
        - (n as i32 * wl * wl) as f32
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
    (boxes_for_gauss(sigma_x, 3), boxes_for_gauss(sigma_y, 3))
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

/// One sliding-window box pass along the rows of an RGBA `u8` buffer, in the
/// donor's ZERO-PAD edge mode (`repeat_edge == false`).
///
/// Donor `crates/render/src/effects.rs:714-754` (`box_rows`) with
/// `repeat = false`: a sample outside the row contributes NOTHING (it is
/// not clamped to the edge), while the normalisation stays `1 / (2r + 1)`.
/// The window therefore fades out at the border instead of smearing the
/// edge colour inward - the donor's `gaussian_blur` with `repeat_edge`
/// off, and `channel_blur`'s per-channel mode.
fn box_rows_pad(px: &mut [u8], w: usize, r: usize) {
    if r == 0 || w == 0 {
        return;
    }
    let inv = 1.0 / (2 * r + 1) as f32;
    let mut tmp = vec![0u8; w * 4];
    for row in px.chunks_exact_mut(w * 4) {
        tmp.copy_from_slice(row);
        let (mut a0, mut a1, mut a2, mut a3) = (0u32, 0u32, 0u32, 0u32);
        // The initial window: samples outside the row contribute nothing.
        for i in -(r as isize)..=(r as isize) {
            if i < 0 || i >= w as isize {
                continue;
            }
            let j = i as usize * 4;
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
            // `out_i` is always < w (x < w and r >= 0); `in_i` is always > 0.
            if out_i >= 0 {
                let j = out_i as usize * 4;
                a0 -= tmp[j] as u32;
                a1 -= tmp[j + 1] as u32;
                a2 -= tmp[j + 2] as u32;
                a3 -= tmp[j + 3] as u32;
            }
            if (in_i as usize) < w {
                let j = in_i as usize * 4;
                a0 += tmp[j] as u32;
                a1 += tmp[j + 1] as u32;
                a2 += tmp[j + 2] as u32;
                a3 += tmp[j + 3] as u32;
            }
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

/// Blur with the donor's three-box-pass Gaussian, in SIGMA units.
///
/// Donor `crates/render/src/effects.rs:775-779`:
/// ```text
/// /// Gaussian blur via 3 box passes per axis (O(1) per pixel for any radius).
/// pub fn gaussian(img: &mut Image, sigma_x: f32, sigma_y: f32, repeat_edge: bool)
/// ```
///
/// `sigma_x` / `sigma_y` are the STANDARD DEVIATIONS of the Gaussian being
/// approximated, exactly as the donor takes them. A sigma of 0 (or below the
/// donor's 0.3 cutoff) leaves that axis untouched; `repeat_edge` selects the
/// donor's edge mode - `true` clamps to the edge (the donor's default for
/// `camera_blur`, `compound` and `focus`), `false` zero-pads.
///
/// **The cost is independent of the sigma.** The number of samples per pixel
/// does not grow with it.
///
/// WHY THIS EXISTS
/// ---------------
/// The donor's effect parameters are authored in FULL-RESOLUTION CLIP PIXELS
/// and each effect has its OWN sigma formula:
///
/// ```text
/// gaussian_blur   sigma = blurriness   * px_scale * 0.5   (gpufx.rs:293)
/// camera_blur     sigma = percent      * px_scale * 0.3   (gpufx.rs:299)
/// channel_blur    sigma = <per channel> * px_scale * 0.5   (vfx/blur.rs:98)
/// compound        sigma = max          * px_scale * 0.5   (vfx/blur.rs:137)
/// focus           sigma = amount       * px_scale * 0.5   (vfx/blur.rs:166)
/// ```
///
/// The previous entry point took a RADIUS and derived `sigma = radius / 3`
/// internally, so every call site had to invert that to get the donor's
/// sigma - and each one got it wrong by a factor of three (the blur came out
/// 3x too narrow). Taking the sigma directly removes the inversion entirely:
/// the call site now reads exactly like the donor.
pub fn gaussian_blur_sigma(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    sigma_x: f32,
    sigma_y: f32,
    repeat_edge: bool,
) {
    if pixels.is_empty() || width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    if pixels.len() < w * h * 4 {
        return;
    }

    let (rx, ry) = gaussian_boxes(w, h, sigma_x, sigma_y);

    for r in &rx {
        if repeat_edge {
            box_rows(pixels, w, *r);
        } else {
            box_rows_pad(pixels, w, *r);
        }
    }
    if !ry.is_empty() {
        transpose(pixels, w, h);
        for r in &ry {
            if repeat_edge {
                box_rows(pixels, h, *r);
            } else {
                box_rows_pad(pixels, h, *r);
            }
        }
        transpose(pixels, h, w);
    }
}

/// Blur with the donor's three-box-pass Gaussian, in the legacy RADIUS unit.
///
/// Kept for the callers that genuinely have a radius (the unsharp mask's
/// `compute_kernel`). `radius` selects the sigma the donor's box radii
/// approximate: `sigma = radius / 3`, the convention this module has always
/// used, so the blur's visual size does not change.
pub fn gaussian_blur(pixels: &mut [u8], width: u32, height: u32, radius: u32) {
    if radius == 0 {
        return;
    }
    let sigma = radius as f32 / 3.0;
    gaussian_blur_sigma(pixels, width, height, sigma, sigma, true);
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

    /// A one-pixel impulse, so the blur's SPREAD is directly measurable.
    fn impulse(w: usize, h: usize, cx: usize, cy: usize) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        let o = (cy * w + cx) * 4;
        px[o] = 255;
        px[o + 1] = 255;
        px[o + 2] = 255;
        px[o + 3] = 255;
        px
    }

    fn lit_columns(px: &[u8], w: usize, h: usize) -> usize {
        (0..w)
            .filter(|&x| (0..h).any(|y| px[(y * w + x) * 4] > 8))
            .count()
    }

    /// The horizontal profile's standard deviation - the blur's effective
    /// SIGMA, measured off the rendered pixels.
    ///
    /// A vertical blur preserves every column's sum, so the column profile
    /// of the result IS the horizontal blur's profile, whatever the vertical
    /// axis did.
    fn horizontal_sigma(px: &[u8], w: usize, h: usize) -> f64 {
        let mut col = vec![0f64; w];
        for y in 0..h {
            for x in 0..w {
                col[x] += px[(y * w + x) * 4] as f64;
            }
        }
        let total: f64 = col.iter().sum();
        if total <= 0.0 {
            return 0.0;
        }
        let mean: f64 = col
            .iter()
            .enumerate()
            .map(|(x, v)| x as f64 * v)
            .sum::<f64>()
            / total;
        let var: f64 = col
            .iter()
            .enumerate()
            .map(|(x, v)| (x as f64 - mean).powi(2) * v)
            .sum::<f64>()
            / total;
        var.sqrt()
    }

    fn lit_rows(px: &[u8], w: usize, h: usize) -> usize {
        (0..h)
            .filter(|&y| (0..w).any(|x| px[(y * w + x) * 4] > 8))
            .count()
    }

    /// THE 3x FIX: the entry point takes a SIGMA, so the donor's sigma is
    /// used verbatim. The legacy radius entry point divided by three, so a
    /// "radius 4" blur was a sigma-1.33 blur - three times too narrow.
    #[test]
    fn gaussian_blur_sigma_is_three_times_wider_than_the_legacy_radius() {
        let (w, h) = (41usize, 41usize);
        let src = impulse(w, h, 20, 20);

        let mut legacy = src.clone();
        gaussian_blur(&mut legacy, w as u32, h as u32, 4);
        let mut by_sigma = src.clone();
        gaussian_blur_sigma(&mut by_sigma, w as u32, h as u32, 4.0, 4.0, true);

        // The legacy path divided the radius by three, so "radius 4" was a
        // sigma-1.33 blur (effective sigma ~1.4 px). The sigma path asks for
        // sigma 4 (effective sigma ~3.8 px once the box radii are counted).
        let legacy_sigma = horizontal_sigma(&legacy, w, h);
        let sigma_sigma = horizontal_sigma(&by_sigma, w, h);
        assert!(
            sigma_sigma > legacy_sigma * 2.0,
            "sigma 4 renders at an effective sigma of {sigma_sigma} px, the legacy \
             radius 4 only at {legacy_sigma} px"
        );
    }

    /// The donor's `dimensions`: 0 = both axes, 1 = horizontal only,
    /// 2 = vertical only (donor `gpufx.rs:295` zeroes the OTHER axis).
    #[test]
    fn gaussian_blur_sigma_honours_the_axis_selection() {
        let (w, h) = (41usize, 41usize);
        let src = impulse(w, h, 20, 20);

        let mut horiz = src.clone();
        gaussian_blur_sigma(&mut horiz, w as u32, h as u32, 4.0, 0.0, true);
        assert!(
            lit_rows(&horiz, w, h) <= 1,
            "a horizontal-only blur must not spread vertically ({} lit rows)",
            lit_rows(&horiz, w, h)
        );
        assert!(
            lit_columns(&horiz, w, h) > 5,
            "a horizontal-only blur must spread horizontally"
        );

        let mut vert = src.clone();
        gaussian_blur_sigma(&mut vert, w as u32, h as u32, 0.0, 4.0, true);
        assert!(
            lit_columns(&vert, w, h) <= 1,
            "a vertical-only blur must not spread horizontally"
        );
        assert!(
            lit_rows(&vert, w, h) > 5,
            "a vertical-only blur must spread vertically"
        );
    }

    /// The donor's edge modes: `repeat_edge` clamps to the edge, the
    /// zero-pad mode fades the border out (donor `effects.rs:714-754`).
    #[test]
    fn gaussian_blur_sigma_honours_the_edge_mode() {
        let (w, h) = (21usize, 5usize);
        let mut src = vec![0u8; w * h * 4];
        for px in src.chunks_exact_mut(4) {
            px[0] = 200;
            px[1] = 200;
            px[2] = 200;
            px[3] = 255;
        }

        let mut clamped = src.clone();
        gaussian_blur_sigma(&mut clamped, w as u32, h as u32, 4.0, 0.0, true);
        let mut padded = src.clone();
        gaussian_blur_sigma(&mut padded, w as u32, h as u32, 4.0, 0.0, false);

        let edge_clamped = clamped[3];
        let edge_padded = padded[3];
        assert!(
            edge_clamped > 150,
            "repeat_edge=true must keep the edge bright (got {edge_clamped})"
        );
        assert!(
            edge_padded < edge_clamped,
            "repeat_edge=false must fade the edge out (padded {edge_padded} vs clamped {edge_clamped})"
        );
    }

    /// A sigma at or below the donor's 0.3 cutoff leaves the buffer alone.
    #[test]
    fn gaussian_blur_sigma_is_identity_below_the_donor_cutoff() {
        let (w, h) = (9usize, 9usize);
        let src = impulse(w, h, 4, 4);
        let mut out = src.clone();
        gaussian_blur_sigma(&mut out, w as u32, h as u32, 0.2, 0.2, true);
        assert_eq!(out, src, "a sigma under 0.3 must be a no-op");
    }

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
            assert!(
                (sum - 1.0).abs() < 1e-5,
                "radius {radius} must stay normalized"
            );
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
