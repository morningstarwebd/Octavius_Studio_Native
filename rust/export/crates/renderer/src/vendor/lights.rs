//! Vendored donor math: Lights & Glows (Echo / Edge / Glint / Light Leaks /
//! RGB Split / Volumetric Rays / Wonder Glow / Lens Flare).
//!
//! Sources:
//! - `filmcraft-main/crates/render/src/vfx/lights.rs:1-383` (all eight
//!   effects plus the `blurred`/`add_image`/`saturate_image`/`tint`/
//!   `edges`/`streak` helpers)
//! - `filmcraft-main/crates/render/src/vfx/mod.rs:223-262,381-409`
//!   (`luma`, `lerp3`, `smoothstep`, `blend_simple`, `highlights`,
//!   `generate`)
//! - `filmcraft-main/crates/render/src/image.rs:121-136` (`downsample2`)
//! - `filmcraft-main/crates/color/src/lib.rs:180-186,252-254`
//!   (`srgb_to_linear`, `linear_to_srgb`, `luma709`)
//!
//! Donor defs: `filmcraft-main/crates/project/src/effect/vfx.rs:474-568`
//! (echo `threshold,echoes,radius,spread,intensity,decay,color`; edge
//! `threshold,width,radius,intensity,color,only`; glint
//! `threshold,rays,length,rotation,intensity,color,colorize`; leaks
//! `c1,c2,intensity,scale,direction,speed,seed,mode`; rgb
//! `mode,amount,angle,center,blend`; volumetric
//! `center,threshold,length,intensity,color,only`; wonder
//! `threshold,radius,intensity,saturation,use_color,color,mode`) and
//! `filmcraft-main/crates/project/src/effect.rs:776-785` + `effect/vfx.rs`
//! `:1032-1037` (lens_flare `center,brightness,blend` +
//! `lens_type,color,size,ghosts`).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: shared scalar/noise/transfer helpers live in
//! `super::stylize` (same donor originals, cited there) and are reused
//! here — no second implementation. This module holds only lights-specific
//! math. Pixel loops run in linear-light premultiplied `f32` through the
//! renderer's `load/store_linear_premult` pair, exactly like Batch 1.

use super::stylize::{hash01, linear_to_srgb, luma709, smoothstep, srgb_to_linear};

/// sRGB-encoded colour param → linear RGB, verbatim donor `lin`
/// (`vfx/mod.rs:237`).
#[inline]
pub fn lin(c: [f32; 4]) -> [f32; 3] {
    [
        srgb_to_linear(c[0].clamp(0.0, 1.0)),
        srgb_to_linear(c[1].clamp(0.0, 1.0)),
        srgb_to_linear(c[2].clamp(0.0, 1.0)),
    ]
}

/// Display-luma edge sample weight, donor `edges()` inner (`lights.rs:81-84`).
#[inline]
pub fn edge_sample_weight(l_enc: f32, alpha: f32) -> f32 {
    linear_to_srgb(l_enc.clamp(0.0, 1.0)) * alpha.min(1.0)
}

/// Sobel magnitude normalised by 4, donor (`lights.rs:87`).
#[inline]
pub fn edge_magnitude(gx: f32, gy: f32) -> f32 {
    (gx * gx + gy * gy).sqrt() / 4.0
}

/// Highlight isolation factor, donor `highlights` (`mod.rs:382-397`):
/// smoothstep from `threshold` over `soft`, applied to display luma.
#[inline]
pub fn highlight_factor(l_enc: f32, threshold: f32, soft: f32) -> f32 {
    smoothstep(threshold, threshold + soft.max(1e-3), l_enc)
}

/// Streak decay base for a streak length, donor (`lights.rs:119`).
#[inline]
pub fn streak_atten(len: f32) -> f32 {
    (-1.0 / len.max(1.0)).exp()
}

/// Streak normalisation, donor (`lights.rs:137-138`).
#[inline]
pub fn streak_norm(a: f32) -> f32 {
    1.0 - a
}

/// Glint ray count from the donor `rays` choice, donor (`lights.rs:145`):
/// ["2", "4", "6", "8"][choice].
#[inline]
pub fn glint_ray_count(choice: u32) -> usize {
    [2usize, 4, 6, 8][(choice.min(3)) as usize]
}

/// Volumetric ray tap weight, donor (`lights.rs:257`).
#[inline]
pub fn ray_tap_weight(i: usize, n: usize) -> f32 {
    1.0 - i as f32 / n as f32 * 0.6
}

/// 2×2 box-average downsample (clamp-to-edge), verbatim donor
/// (`image.rs:121-136`). Returns `(pixels, w, h)`.
pub fn downsample2_avg(buf: &[f32], w: usize, h: usize) -> (Vec<f32>, usize, usize) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let get = |x: isize, y: isize| {
        let x = x.clamp(0, w as isize - 1) as usize;
        let y = y.clamp(0, h as isize - 1) as usize;
        let i = (y * w + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };
    let mut out = vec![0.0f32; nw * nh * 4];
    for y in 0..nh {
        for x in 0..nw {
            let a = get(2 * x as isize, 2 * y as isize);
            let b = get(2 * x as isize + 1, 2 * y as isize);
            let c = get(2 * x as isize, 2 * y as isize + 1);
            let d = get(2 * x as isize + 1, 2 * y as isize + 1);
            let o = (y * nw + x) * 4;
            for k in 0..4 {
                out[o + k] = (a[k] + b[k] + c[k] + d[k]) * 0.25;
            }
        }
    }
    (out, nw, nh)
}

/// Lens-flare core falloff width per lens type, donor (`lights.rs:305`):
/// 50-300mm Zoom, 35mm Prime, 105mm Prime, Anamorphic.
#[inline]
pub fn lens_core_k(lens: u32) -> f64 {
    [18.0, 26.0, 14.0, 22.0][(lens.min(3)) as usize]
}

/// Ghost parameters `(t, radius, hue)` for ghost `i`, donor
/// (`lights.rs:306-313`).
pub fn ghost_params(i: usize, lens: u32) -> (f64, f64, [f32; 3]) {
    let t = 0.35 + i as f64 * 0.42 + hash01(i as i64, lens as i64, 0, 7) as f64 * 0.2;
    let r = 0.02 + hash01(i as i64, lens as i64, 1, 7) as f64 * 0.07;
    let hue = [
        [0.4, 0.6, 1.0],
        [1.0, 0.5, 0.3],
        [0.4, 1.0, 0.5],
        [0.9, 0.4, 1.0],
    ][i % 4];
    (t, r, hue)
}

/// Light-leak entry-bias, donor (`lights.rs:183`).
#[inline]
pub fn leak_bias(along: f32) -> f32 {
    smoothstep(-0.2, 1.0, -along)
}

/// Screen blend of straight linear RGB, donor `blend_simple` mode 2
/// (`mod.rs:244-263`); Add/Multiply/Overlay/Normal shared for leaks.
#[inline]
pub fn blend_simple(mode: u32, base: [f32; 3], src: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for k in 0..3 {
        let (b, s) = (base[k], src[k]);
        o[k] = match mode {
            1 => b + s,
            2 => 1.0 - (1.0 - b.min(1.0)) * (1.0 - s.min(1.0)),
            3 => b * s,
            4 => {
                if b < 0.5 {
                    2.0 * b * s
                } else {
                    1.0 - 2.0 * (1.0 - b.min(1.0)) * (1.0 - s.min(1.0))
                }
            }
            _ => s,
        };
    }
    o
}

/// Add light to a premultiplied pixel, verbatim donor `add_light`
/// (`mod.rs:277-283`): glows extend past alpha.
#[inline]
pub fn add_light(p: &mut [f32], add: [f32; 3]) {
    let m = add[0].max(add[1]).max(add[2]).clamp(0.0, 1.0);
    for k in 0..3 {
        p[k] += add[k];
    }
    p[3] = p[3] + (1.0 - p[3]) * m;
}

/// Screen-mode `add_image` for one pixel, donor (`lights.rs:16-29`).
#[inline]
pub fn screen_light(p: &mut [f32], l: [f32; 4], gain: [f32; 3]) {
    let add = [l[0] * gain[0], l[1] * gain[1], l[2] * gain[2]];
    let a = [add[0].min(1.0), add[1].min(1.0), add[2].min(1.0)];
    for k in 0..3 {
        p[k] = p[k] + a[k] - p[k].min(1.0) * a[k];
    }
    p[3] = p[3] + (1.0 - p[3]) * a[0].max(a[1]).max(a[2]);
}

/// Saturate a linear pixel in place, donor `saturate_image`
/// (`lights.rs:31-41`).
#[inline]
pub fn saturate_px(p: &mut [f32; 3], sat: f32) {
    if (sat - 1.0).abs() < 1e-4 {
        return;
    }
    let l = luma709(p[0], p[1], p[2]);
    for v in p.iter_mut() {
        *v = (l + (*v - l) * sat).max(0.0);
    }
}

/// Tint a light buffer toward `c` keeping luminance, donor `tint`
/// (`lights.rs:44-54`).
#[inline]
pub fn tint_px(p: &mut [f32; 3], c: [f32; 3], k: f32) {
    if k <= 0.0 {
        return;
    }
    let l = luma709(p[0], p[1], p[2]);
    for i in 0..3 {
        p[i] += (l * c[i] * 1.5 - p[i]) * k;
    }
}

/// Re-export the shared compositing helper for kernels (same donor
/// `over`, cited in `stylize.rs`).
pub use super::stylize::over;

/// Bilinear sample at continuous pixel coords (centres at +0.5),
/// transparent outside, verbatim donor (`image.rs:43-62`).
pub fn sample_transparent(buf: &[f32], w: usize, h: usize, x: f32, y: f32) -> [f32; 4] {
    let get = |x: isize, y: isize| {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            [0.0; 4]
        } else {
            let i = (y as usize * w + x as usize) * 4;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        }
    };
    let fx = x - 0.5;
    let fy = y - 0.5;
    let x0 = fx.floor();
    let y0 = fy.floor();
    let tx = fx - x0;
    let ty = fy - y0;
    let (x0, y0) = (x0 as isize, y0 as isize);
    let (a, b, c, d) = (
        get(x0, y0),
        get(x0 + 1, y0),
        get(x0, y0 + 1),
        get(x0 + 1, y0 + 1),
    );
    let mut o = [0.0; 4];
    for k in 0..4 {
        let top = a[k] + (b[k] - a[k]) * tx;
        let bot = c[k] + (d[k] - c[k]) * tx;
        o[k] = top + (bot - top) * ty;
    }
    o
}

// ---------------------------------------------------------------- gaussian core

/// Box radii for an n-pass box blur approximating a Gaussian of sigma,
/// verbatim donor (`effects.rs:701-712`, Kovesi / Wells).
pub fn boxes_for_gauss(sigma: f32, n: usize) -> Vec<usize> {
    // Non-finite or sub-threshold sigma means "no blur" (same guard as the
    // donor wrapper `effects/blur.rs::gaussian_boxes`). A NaN/inf sigma used
    // to saturate the float→int casts and then overflow the integer math
    // below ("attempt to multiply with overflow" panics the preview render
    // task in debug builds).
    if !(sigma > 0.3) || n == 0 {
        return Vec::new();
    }
    let wideal = ((12.0 * sigma * sigma / n as f32) + 1.0).sqrt();
    // i64 with a sanity cap: a radius past ~1M px is meaningless for any
    // real image, and the cap keeps `wl * wl` / `n * wl * wl` inside i64 for
    // any f32 input (including a saturated cast of +inf).
    let mut wl = (wideal.floor() as i64).min(1 << 20);
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let mideal = (12.0 * sigma * sigma
        - (n as i64 * wl * wl) as f32
        - 4.0 * n as f32 * wl as f32
        - 3.0 * n as f32)
        / (-4.0 * wl as f32 - 4.0);
    let m = mideal.round() as i64;
    (0..n as i64)
        .map(|i| (((if i < m { wl } else { wu }) - 1) / 2).max(0) as usize)
        .collect()
}

fn box_rows_f32(px: &mut [f32], w: usize, r: usize, repeat: bool) {
    if r == 0 {
        return;
    }
    let h = px.len() / (w * 4);
    let mut tmp = vec![0f32; w * 4];
    for y in 0..h {
        let row = &mut px[y * w * 4..(y + 1) * w * 4];
        tmp.copy_from_slice(row);
        let inv = 1.0 / (2 * r + 1) as f32;
        let fetch = |i: isize| -> usize {
            if repeat {
                i.clamp(0, w as isize - 1) as usize
            } else {
                i as usize
            }
        };
        let mut acc = [0f32; 4];
        for i in -(r as isize)..=(r as isize) {
            if repeat || (i >= 0 && (i as usize) < w) {
                let j = fetch(i);
                for k in 0..4 {
                    acc[k] += tmp[j * 4 + k];
                }
            }
        }
        for x in 0..w {
            for k in 0..4 {
                row[x * 4 + k] = acc[k] * inv;
            }
            let out_i = x as isize - r as isize;
            let in_i = x as isize + r as isize + 1;
            if repeat || out_i >= 0 {
                let j = fetch(out_i);
                for k in 0..4 {
                    acc[k] -= tmp[j * 4 + k];
                }
            }
            if repeat || (in_i as usize) < w {
                let j = fetch(in_i);
                for k in 0..4 {
                    acc[k] += tmp[j * 4 + k];
                }
            }
        }
    }
}

fn transpose_f32(buf: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let s = (y * w + x) * 4;
            let d = (x * h + y) * 4;
            out[d..d + 4].copy_from_slice(&buf[s..s + 4]);
        }
    }
    out
}

/// Gaussian blur via 3 box passes per axis on an `f32` RGBA buffer,
/// verbatim donor (`effects.rs:775-802`), sequential. `repeat_edge`
/// selects clamp vs drop edge handling, exactly like the donor.
pub fn gaussian_f32(
    buf: &mut Vec<f32>,
    w: usize,
    h: usize,
    sigma_x: f32,
    sigma_y: f32,
    repeat: bool,
) {
    let radii = |s: f32| {
        // Clamp to the image size exactly like the donor wrapper
        // (`effects/blur.rs::gaussian_boxes`): "beyond a few image sizes
        // every radius gives the same (flat) result", and it bounds the box
        // radii for huge radius values — glow/edge-glow feed radius params
        // (which can be keyframed to any magnitude) straight in here.
        let s = if s.is_finite() {
            s.min(w.max(8) as f32 * 2.0)
        } else {
            0.0
        };
        if s > 0.3 {
            boxes_for_gauss(s, 3)
        } else {
            Vec::new()
        }
    };
    let (rx, ry) = (radii(sigma_x), radii(sigma_y));
    for r in rx {
        box_rows_f32(buf, w, r, repeat);
    }
    if !ry.is_empty() {
        let mut t = transpose_f32(buf, w, h);
        for r in &ry {
            box_rows_f32(&mut t, h, *r, repeat);
        }
        *buf = transpose_f32(&t, h, w);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlight_factor_ramps_over_soft_band() {
        assert_eq!(highlight_factor(0.5, 0.6, 0.1), 0.0);
        assert_eq!(highlight_factor(0.8, 0.6, 0.1), 1.0);
        let m = highlight_factor(0.65, 0.6, 0.1);
        assert!(m > 0.0 && m < 1.0, "{m}");
    }

    #[test]
    fn glint_ray_table_matches_donor() {
        assert_eq!(
            [
                glint_ray_count(0),
                glint_ray_count(1),
                glint_ray_count(2),
                glint_ray_count(3),
                glint_ray_count(99)
            ],
            [2, 4, 6, 8, 8]
        );
    }

    #[test]
    fn streak_atten_decays_with_length() {
        let short = streak_atten(4.0);
        let long = streak_atten(400.0);
        assert!(short < long);
        assert_eq!(streak_norm(0.25), 0.75);
    }

    #[test]
    fn downsample2_averages_four() {
        // 2x2 distinct corners -> single average pixel.
        let buf: Vec<f32> = [
            1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0,
        ]
        .into_iter()
        .collect();
        let (out, w, h) = downsample2_avg(&buf, 2, 2);
        assert_eq!((w, h), (1, 1));
        assert_eq!(out, vec![0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn ghost_params_are_deterministic_and_hue_cycles() {
        let a = ghost_params(5, 2);
        assert_eq!(a, ghost_params(5, 2));
        assert_eq!(ghost_params(0, 0).2, [0.4, 0.6, 1.0]);
        assert_eq!(ghost_params(4, 0).2, [0.4, 0.6, 1.0]);
    }

    #[test]
    fn lens_core_table_matches_donor() {
        assert_eq!(
            [
                lens_core_k(0),
                lens_core_k(1),
                lens_core_k(2),
                lens_core_k(3)
            ],
            [18.0, 26.0, 14.0, 22.0]
        );
    }

    #[test]
    fn screen_blend_matches_donor_formula() {
        let mut p = [0.5, 0.5, 0.5, 1.0];
        screen_light(&mut p, [0.5, 0.5, 0.5, 0.5], [1.0, 1.0, 1.0]);
        assert!((p[0] - 0.75).abs() < 1e-6);
        assert_eq!(p[3], 1.0);
    }

    #[test]
    fn add_light_extends_past_alpha() {
        let mut p = [0.0, 0.0, 0.0, 0.0];
        add_light(&mut p, [0.5, 0.25, 0.0]);
        assert_eq!((p[0], p[3]), (0.5, 0.5));
    }

    #[test]
    fn leak_bias_favours_entry_edge() {
        assert!(leak_bias(-1.0) > leak_bias(1.0));
    }

    #[test]
    fn lin_converts_srgb_param_to_linear() {
        let c = lin([1.0, 1.0, 1.0, 1.0]);
        assert_eq!(c, [1.0, 1.0, 1.0]);
        let c = lin([0.0, 0.0, 0.0, 1.0]);
        assert_eq!(c, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn gaussian_f32_matches_donor_box_structure() {
        // Sigma <= 0.3 is identity (donor gaussian_boxes: empty radii).
        let mut buf = vec![0.25f32; 4 * 4 * 4];
        let before = buf.clone();
        gaussian_f32(&mut buf, 4, 4, 0.3, 0.3, false);
        assert_eq!(buf, before);
        // A single hot pixel spreads its energy (conserving totalΣ
        // modulo the donor's drop-edge handling on a 1px canvas the
        // single pixel keeps value 1/9 per box pass structure — just
        // assert spread + determinism here).
        let mut buf = vec![0.0f32; 8 * 8 * 4];
        buf[(4 * 8 + 4) * 4] = 1.0;
        gaussian_f32(&mut buf, 8, 8, 2.0, 2.0, false);
        assert!(buf[(4 * 8 + 4) * 4] < 1.0);
        assert!(buf[(4 * 8 + 5) * 4] > 0.0);
        let again = buf.clone();
        gaussian_f32(&mut buf, 8, 8, 0.0, 0.0, false);
        assert_eq!(buf, again);
    }

    #[test]
    fn gaussian_f32_huge_and_nonfinite_sigma_never_overflows() {
        // Regression lock: a huge radius (glow/edge-glow radius params are
        // keyframable, so any magnitude reaches `boxes_for_gauss`) used to
        // overflow the `i32` math at `lights.rs:267` and panic the preview
        // render task ("attempt to multiply with overflow"). The donor
        // wrapper `effects/blur.rs::gaussian_boxes` clamps sigma to the
        // image size; the same cap lives in `gaussian_f32` now.
        let mut buf = vec![0.5f32; 8 * 8 * 4];
        gaussian_f32(&mut buf, 8, 8, 1.0e12, 1.0e12, false);
        // Far past the image-size cap every output is the (flat) row mean.
        assert!(buf.iter().all(|v| v.is_finite()));
        // Non-finite sigma is the donor's "no blur" guard.
        let before = buf.clone();
        gaussian_f32(&mut buf, 8, 8, f32::INFINITY, f32::NAN, false);
        assert_eq!(buf, before);
        // Direct call too — the function is `pub`, so defend its own math
        // against absurd inputs (no panic, sane finite radii).
        let radii = boxes_for_gauss(f32::MAX, 3);
        assert_eq!(radii.len(), 3);
        assert!(radii.iter().all(|r| *r <= (1 << 21)));
    }
}
