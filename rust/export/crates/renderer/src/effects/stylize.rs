use crate::*;
use rayon::prelude::*;

/// Logo Cutout (`vendor::color`, donor `color::logo_cutout`): background
/// differencing matte with fringe unmultiply and optional invert.
#[allow(clippy::too_many_arguments)]
pub fn apply_logo_cutout(
    pixels: &mut [u8],
    bg_mode: f32,
    bg_color_255: [f32; 3],
    threshold_pct: f32,
    softness_pct: f32,
    unmult: bool,
    invert: bool,
) {
    use vendor::color::logo_foreground_ratio;
    let bg = match bg_mode as u32 {
        1 => [0.0, 0.0, 0.0],
        2 => [
            bg_color_255[0] / 255.0,
            bg_color_255[1] / 255.0,
            bg_color_255[2] / 255.0,
        ],
        _ => [1.0, 1.0, 1.0],
    };
    let th = (threshold_pct / 100.0).clamp(0.0, 1.0);
    let soft = (softness_pct / 100.0).max(1e-3);
    for p in pixels.chunks_exact_mut(4) {
        let src_a = p[3] as f32 / 255.0;
        if src_a <= 1e-6 {
            continue;
        }
        let v = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        let a0 = logo_foreground_ratio(v, bg);
        let mut a = ((a0 - th) / ((1.0 - th).max(1e-3) * soft)).clamp(0.0, 1.0);
        if invert {
            a = 1.0 - a;
        }
        let col = if unmult && a0 > 1e-4 && !invert {
            [0, 1, 2].map(|k| (bg[k] + (v[k] - bg[k]) / a0).clamp(0.0, 1.0))
        } else {
            v
        };
        let na = a * src_a;
        p[0] = (col[0] * na * 255.0).clamp(0.0, 255.0) as u8;
        p[1] = (col[1] * na * 255.0).clamp(0.0, 255.0) as u8;
        p[2] = (col[2] * na * 255.0).clamp(0.0, 255.0) as u8;
        p[3] = (na * 255.0).clamp(0.0, 255.0) as u8;
    }
}

/// Load a straight sRGB `u8` buffer into linear-light premultiplied
/// `f32` (donor `Image` convention via `dec` on unpremultiplied colour).
/// Fallible: allocation pressure returns Err (callers skip the effect)
/// instead of aborting the process.
pub(crate) fn load_linear_premult(pixels: &[u8]) -> anyhow::Result<Vec<f32>> {
    let mut buf = try_zeroed_f32("cpu_linear_premult", pixels.len())?;
    buf.par_chunks_exact_mut(4)
        .zip(pixels.par_chunks_exact(4))
        .for_each(|(out, p)| {
            let a = p[3] as f32 / 255.0;
            let c = vendor::stylize::dec([
                p[0] as f32 / 255.0,
                p[1] as f32 / 255.0,
                p[2] as f32 / 255.0,
            ]);
            out[0] = c[0] * a;
            out[1] = c[1] * a;
            out[2] = c[2] * a;
            out[3] = a;
        });
    Ok(buf)
}

/// Store a linear-light premultiplied `f32` buffer back to straight sRGB
/// `u8` (donor `enc` on unpremultiplied colour).
pub(crate) fn store_linear_premult(pixels: &mut [u8], buf: &[f32]) {
    pixels
        .par_chunks_exact_mut(4)
        .zip(buf.par_chunks_exact(4))
        .for_each(|(p, px)| {
            let a = px[3].clamp(0.0, 1.0);
            if a <= 1e-6 {
                p[0] = 0;
                p[1] = 0;
                p[2] = 0;
                p[3] = 0;
                return;
            }
            p[0] = (vendor::stylize::linear_to_srgb((px[0] / a).clamp(0.0, 1.0)) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            p[1] = (vendor::stylize::linear_to_srgb((px[1] / a).clamp(0.0, 1.0)) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            p[2] = (vendor::stylize::linear_to_srgb((px[2] / a).clamp(0.0, 1.0)) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8;
            p[3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        });
}

/// Brush Strokes (`vendor::stylize`): painterly directional strokes with
/// bristle texture and paint-surface modes.
#[allow(clippy::too_many_arguments)]
pub fn apply_brush_strokes(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    angle_deg: f32,
    size: f32,
    length: f32,
    density: f32,
    randomness: f32,
    surface: f32,
    blend_pct: f32,
) {
    use vendor::stylize::{
        brush_bristle, brush_cell, brush_coverage, brush_jitter, brush_surface, sample_clamped,
    };
    if width == 0 || height == 0 {
        return;
    }
    if length < 0.5 && size < 0.5 {
        return;
    }
    let density = density.max(0.05);
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0);
    let base_ang = angle_deg.to_radians();
    let cell = (length.max(2.0) / density).max(2.0);
    let steps = (length.ceil() as usize).clamp(2, 24);
    let (w, h) = (width as usize, height as usize);
    let Ok(src) = load_linear_premult(pixels) else { return; };
    let mut out = src.clone();
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (cxi, cyi) = brush_cell(px, py, cell);
            let a = base_ang + brush_jitter(cxi, cyi, randomness);
            let (dx, dy) = (a.cos(), -a.sin());
            let (nx, ny) = (-dy, dx);
            let mut acc = [0.0f32; 4];
            let mut n = 0.0;
            for i in 0..steps {
                let t = (i as f32 / (steps - 1) as f32 - 0.5) * length;
                for s in [-0.5f32, 0.0, 0.5] {
                    let q = sample_clamped(
                        &src,
                        w,
                        h,
                        px + dx * t + nx * s * size,
                        py + dy * t + ny * s * size,
                    );
                    for k in 0..4 {
                        acc[k] += q[k];
                    }
                    n += 1.0;
                }
            }
            let mut o = acc.map(|v| v / n);
            let bristle = brush_bristle(px, py, dx, dy, nx, ny, size, length, cxi);
            for v in &mut o[..3] {
                *v *= bristle;
            }
            let cov = brush_coverage(cxi, cyi);
            let o = brush_surface(o, cov, surface as u32);
            let oi = (y * w + x) * 4;
            let orig = [src[oi], src[oi + 1], src[oi + 2], src[oi + 3]];
            for k in 0..4 {
                out[oi + k] = o[k] + (orig[k] - o[k]) * blend;
            }
        }
    }
    store_linear_premult(pixels, &out);
}

/// Color Emboss (`vendor::stylize`): emboss relief in the picture's colours.
pub fn apply_color_emboss(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    dir_deg: f32,
    relief: f32,
    contrast_pct: f32,
    blend_pct: f32,
) {
    use vendor::stylize::{dec, emboss_offset, emboss_out, enc, luma709, sample_clamped, unpremul};
    if width == 0 || height == 0 {
        return;
    }
    let relief = relief * 1.0f32.max(0.25);
    let contrast = contrast_pct / 100.0;
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0);
    let (dx, dy) = emboss_offset(dir_deg.to_radians(), relief);
    let (w, h) = (width as usize, height as usize);
    let Ok(src) = load_linear_premult(pixels) else { return; };
    let mut out = src.clone();
    for y in 0..h {
        for x in 0..w {
            let oi = (y * w + x) * 4;
            let a = sample_clamped(&src, w, h, x as f32 + 0.5 + dx, y as f32 + 0.5 + dy);
            let b = sample_clamped(&src, w, h, x as f32 + 0.5 - dx, y as f32 + 0.5 - dy);
            let d = luma709(unpremul(a)[0], unpremul(a)[1], unpremul(a)[2])
                - luma709(unpremul(b)[0], unpremul(b)[1], unpremul(b)[2]);
            let c = [src[oi], src[oi + 1], src[oi + 2]];
            let o = emboss_out(enc(c), d, contrast, blend);
            let lin = dec(o);
            let alpha = src[oi + 3];
            out[oi] = lin[0] * alpha;
            out[oi + 1] = lin[1] * alpha;
            out[oi + 2] = lin[2] * alpha;
        }
    }
    store_linear_premult(pixels, &out);
}

/// Roughen Edges (`vendor::stylize`): fractal-eroded alpha edges.
#[allow(clippy::too_many_arguments)]
pub fn apply_roughen_edges(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    edge_type: f32,
    edge_color_255: [f32; 3],
    border_px: f32,
    sharpness: f32,
    influence_pct: f32,
    scale_pct: f32,
    stretch: f32,
    off_x: f32,
    off_y: f32,
    complexity: f32,
    evolution_deg: f32,
    seed: f32,
) {
    use vendor::stylize::{dec, enc, fbm, lerp3, luma709, roughen_hole_scale, roughen_k, unpremul};
    if width == 0 || height == 0 || border_px < 0.5 {
        return;
    }
    let kind = edge_type as u32;
    let sharp = sharpness.max(0.0);
    let infl = (influence_pct / 100.0).clamp(0.0, 1.0);
    let scale = (scale_pct / 100.0 * 30.0).max(0.5);
    let stretch = 2f32.powf(stretch);
    let cplx = complexity.clamp(1.0, 10.0);
    let evo = evolution_deg / 360.0;
    let seed = seed.max(0.0) as u64;
    let ec = dec([
        edge_color_255[0] / 255.0,
        edge_color_255[1] / 255.0,
        edge_color_255[2] / 255.0,
    ]);
    let colored = matches!(kind, 1 | 5 | 7);
    let (w, h) = (width as usize, height as usize);
    // Blurred-alpha depth (donor `blur_plane`): host Gaussian on a u8 plane.
    let sigma = border_px * 0.5;
    let mut depth: Vec<f32> = pixels
        .chunks_exact(4)
        .map(|p| p[3] as f32 / 255.0)
        .collect();
    if sigma > 0.3 {
        let mut plane = vec![0u8; w * h * 4];
        for (i, p) in pixels.chunks_exact(4).enumerate() {
            plane[i * 4] = p[3];
            plane[i * 4 + 3] = 255;
        }
        let r = (sigma.round() as u32).clamp(1, 64);
        ner_effects::blur::gaussian_blur(&mut plane, width, height, r);
        depth = plane.chunks_exact(4).map(|p| p[0] as f32 / 255.0).collect();
    }
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let oi = i * 4;
            if src[oi + 3] <= 1e-6 {
                continue;
            }
            let (u, v) = (
                (x as f32 + off_x) / (scale * stretch),
                (y as f32 + off_y) * stretch / scale,
            );
            let mut n = fbm(u, v, evo, cplx, seed);
            if kind == 3 {
                n = 1.0 - 2.0 * n.abs();
            }
            let d = depth[i];
            let mut k = roughen_k(kind, d, n, sharp, infl);
            if matches!(kind, 4..=7) {
                let hole = fbm(u * 2.3 + 11.0, v * 2.3, evo, cplx, seed + 1);
                k *= roughen_hole_scale(d, hole);
            }
            if colored && d < 0.97 {
                let t = ((1.0 - d) * 1.5).min(1.0);
                let c = unpremul([src[oi], src[oi + 1], src[oi + 2], src[oi + 3]]);
                let col = lerp3(c, ec, t);
                let a = src[oi + 3];
                for c in 0..3 {
                    src[oi + c] = col[c] * a;
                }
            }
            if matches!(kind, 6 | 7) {
                let c = unpremul([src[oi], src[oi + 1], src[oi + 2], src[oi + 3]]);
                let l = if luma709(enc(c)[0], enc(c)[1], enc(c)[2]) > 0.5 {
                    1.0
                } else {
                    0.0
                };
                if kind == 6 {
                    let a = src[oi + 3];
                    for c in 0..3 {
                        src[oi + c] = l * a;
                    }
                }
            }
            for v in src[oi..oi + 4].iter_mut() {
                *v *= k;
            }
        }
    }
    store_linear_premult(pixels, &src);
}

/// Mosaic (`vendor::stylize`, vfx `distort::mosaic` variant): solid blocks
/// with optional soft interpolation between block colours.
pub fn apply_mosaic(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    blocks_x: f32,
    blocks_y: f32,
    softness_pct: f32,
) {
    use vendor::stylize::mosaic_grid;
    if width == 0 || height == 0 {
        return;
    }
    let soft = (softness_pct / 100.0).clamp(0.0, 1.0);
    let (w, h) = (width as usize, height as usize);
    let (bw, bh, nx, ny) =
        mosaic_grid(w, h, blocks_x.max(1.0) as usize, blocks_y.max(1.0) as usize);
    let src = pixels.to_vec();
    let mut small = vec![0u8; nx * ny * 4];
    for j in 0..ny {
        for i in 0..nx {
            let (r, g, b, a) = sample_bilinear(
                &src,
                width,
                height,
                ((i as f32 + 0.5) * bw) as f64,
                ((j as f32 + 0.5) * bh) as f64,
            );
            let o = (j * nx + i) * 4;
            small[o] = r;
            small[o + 1] = g;
            small[o + 2] = b;
            small[o + 3] = a;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let (ti, tj) = ((x as f32 / bw) as usize, (y as f32 / bh) as usize);
            let ti = ti.min(nx - 1);
            let tj = tj.min(ny - 1);
            let so = (tj * nx + ti) * 4;
            let sharp = [small[so], small[so + 1], small[so + 2], small[so + 3]];
            let o = if soft > 0.0 {
                let (r, g, b, a) = sample_bilinear(
                    &small,
                    nx as u32,
                    ny as u32,
                    ((x as f32 + 0.5) / bw) as f64,
                    ((y as f32 + 0.5) / bh) as f64,
                );
                [
                    sharp[0] as f32 + (r as f32 - sharp[0] as f32) * soft,
                    sharp[1] as f32 + (g as f32 - sharp[1] as f32) * soft,
                    sharp[2] as f32 + (b as f32 - sharp[2] as f32) * soft,
                    sharp[3] as f32 + (a as f32 - sharp[3] as f32) * soft,
                ]
            } else {
                [
                    sharp[0] as f32,
                    sharp[1] as f32,
                    sharp[2] as f32,
                    sharp[3] as f32,
                ]
            };
            let d = (y * w + x) * 4;
            pixels[d] = o[0].clamp(0.0, 255.0) as u8;
            pixels[d + 1] = o[1].clamp(0.0, 255.0) as u8;
            pixels[d + 2] = o[2].clamp(0.0, 255.0) as u8;
            pixels[d + 3] = o[3].clamp(0.0, 255.0) as u8;
        }
    }
}

/// Find Edges (`effects.rs:141-165`): Sobel magnitude as grayscale.
pub fn apply_find_edges(pixels: &mut [u8], width: u32, height: u32, invert: bool, blend_pct: f32) {
    use vendor::stylize::{edge_gray, luma709, sobel_mag};
    if width == 0 || height == 0 {
        return;
    }
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0);
    let (w, h) = (width as usize, height as usize);
    let Ok(src) = load_linear_premult(pixels) else { return; };
    let get = |x: isize, y: isize| {
        let x = x.clamp(0, w as isize - 1) as usize;
        let y = y.clamp(0, h as isize - 1) as usize;
        let i = (y * w + x) * 4;
        [src[i], src[i + 1], src[i + 2], src[i + 3]]
    };
    let mut out = src.clone();
    for y in 0..h {
        for x in 0..w {
            let l = |dx: isize, dy: isize| {
                let p = get(x as isize + dx, y as isize + dy);
                luma709(p[0], p[1], p[2])
            };
            let gx = l(1, -1) + 2.0 * l(1, 0) + l(1, 1) - l(-1, -1) - 2.0 * l(-1, 0) - l(-1, 1);
            let gy = l(-1, 1) + 2.0 * l(0, 1) + l(1, 1) - l(-1, -1) - 2.0 * l(0, -1) - l(1, -1);
            let m = edge_gray(sobel_mag(gx, gy), invert);
            let oi = (y * w + x) * 4;
            let o = [src[oi], src[oi + 1], src[oi + 2], src[oi + 3]];
            let a = o[3];
            for k in 0..3 {
                out[oi + k] = m * a * (1.0 - blend) + o[k] * blend;
            }
        }
    }
    store_linear_premult(pixels, &out);
}

/// Strobe Light (`effects.rs:199-208`): recolour while the eval-time gate
/// is active. The gate is precomputed in evaluation from clip-local time
/// (donor `cx.seconds % period < duration`).
pub fn apply_strobe(pixels: &mut [u8], strobe_on: bool, color_255: [f32; 3], blend_pct: f32) {
    use vendor::stylize::{dec, strobe_mix};
    if !strobe_on || pixels.is_empty() {
        return;
    }
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0);
    let lc = dec([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
    ]);
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    for px in src.chunks_exact_mut(4) {
        let o = [px[0], px[1], px[2]];
        let m = strobe_mix(o, lc, blend);
        px[0] = m[0];
        px[1] = m[1];
        px[2] = m[2];
    }
    store_linear_premult(pixels, &src);
}

/// Stroke (`vendor::stylize`, donor `stylize::stroke`): solid outline
/// around the layer's alpha via an exact Euclidean distance transform.
#[allow(clippy::too_many_arguments)]
pub fn apply_stroke(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    color_255: [f32; 3],
    width_px: f32,
    position: f32,
    opacity_pct: f32,
    only: bool,
) {
    use vendor::stylize::{dec, distance_to, over, stroke_band, stroke_bounds};
    if width == 0 || height == 0 || width_px <= 0.0 {
        return;
    }
    let col = dec([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
    ]);
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    let (lo, hi) = stroke_bounds(position as u32, width_px);
    let (w, h) = (width as usize, height as usize);
    // Pad by one pixel so the frame border counts as an edge (donor).
    let (pw, ph) = (w + 2, h + 2);
    let mut inside = vec![false; pw * ph];
    for y in 0..h {
        for x in 0..w {
            inside[(y + 1) * pw + x + 1] = pixels[(y * w + x) * 4 + 3] > 127;
        }
    }
    let outside: Vec<bool> = inside.iter().map(|b| !b).collect();
    let d_out = distance_to(&inside, pw, ph);
    let d_in = distance_to(&outside, pw, ph);
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    for y in 0..h {
        for x in 0..w {
            let i = (y + 1) * pw + x + 1;
            let s = if inside[i] {
                -(d_in[i] - 0.5)
            } else {
                d_out[i] - 0.5
            };
            let k = stroke_band(s, lo, hi, op);
            let oi = (y * w + x) * 4;
            if only {
                src[oi] = col[0] * k;
                src[oi + 1] = col[1] * k;
                src[oi + 2] = col[2] * k;
                src[oi + 3] = k;
            } else if k > 0.0 {
                let mut p = [src[oi], src[oi + 1], src[oi + 2], src[oi + 3]];
                over(&mut p, [col[0] * k, col[1] * k, col[2] * k, k]);
                src[oi..oi + 4].copy_from_slice(&p);
            }
        }
    }
    store_linear_premult(pixels, &src);
}
