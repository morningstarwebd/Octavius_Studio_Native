use crate::*;

/// Bokeh Blur (`vendor::blur`): iris-shaped gather blur with highlight boost.
/// Large radii downsample by 2x steps like the donor (smooth result).
pub fn apply_bokeh_blur(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    amount: f32,
    shape: f32,
    rotation_deg: f32,
    highlight_pct: f32,
    threshold_pct: f32,
) {
    use vendor::blur::{bokeh_sides, bokeh_taps, luma_srgb, smoothstep};
    if width == 0 || height == 0 || !amount.is_finite() || amount < 0.5 {
        return;
    }
    let sides = bokeh_sides(shape);
    let rot = rotation_deg.to_radians();
    let boost = (highlight_pct.clamp(0.0, 100.0) / 100.0 * 6.0).max(0.0);
    let th = (threshold_pct.clamp(0.0, 100.0) / 100.0).max(0.0);

    // THE DONOR'S LARGE-RADIUS PATH (donor `vfx/blur.rs:33-37`).
    //
    // The donor's comment says it outright: "Large radii run on a reduced
    // image (the result is smooth)." It halves the working image until the
    // EFFECTIVE radius is 12 px or less, gathers there, and scales the
    // result back up.
    //
    // WITHOUT THIS STEP THE PORT IS NOT THE DONOR. The iris gather costs
    // O(radius^2) samples per pixel, so a 60 px radius is 625 taps per
    // pixel - and running that at the preview raster measured 11.1 SECONDS
    // per frame (336x over the 33 ms budget). On the reduced image the same
    // radius is 8 rings, and the frame costs single-digit milliseconds.
    //
    // This is the same class of defect as the Gaussian: the donor's SHAPE was
    // ported and the donor's ALGORITHM was not.
    let (work_w, work_h, down) = bokeh_work_size(width, height, amount);
    let gather_radius = amount / down;
    let Some(taps) = bokeh_taps(gather_radius, sides, rot) else {
        return;
    };
    // Gather on the reduced image. Fallible clones: allocation pressure
    // skips this effect (pixels untouched — writes land only at the end).
    let Ok(mut work) = try_clone_bytes("cpu_bokeh_work", pixels) else {
        return;
    };
    if down > 1.0 {
        match downsample_rgba(&work, width, height, down) {
            Ok(w) => work = w,
            Err(_) => return,
        }
    }
    let (gw, gh) = (work_w, work_h);
    let (w, h) = (gw as usize, gh as usize);

    // Highlight boost on the WORKING buffer (energy, verbatim donor).
    //
    // It runs on the REDUCED image, as the donor does (donor
    // `vfx/blur.rs:39-51` boosts `work` AFTER the downsample). Boosting the
    // full-resolution buffer instead would cost more AND be thrown away by
    // the gather, which reads the reduced image.
    if boost > 0.0 {
        for p in work.chunks_exact_mut(4) {
            let a = p[3] as f32 / 255.0;
            if a <= 1e-6 {
                continue;
            }
            let l = luma_srgb(
                p[0] as f32 / 255.0,
                p[1] as f32 / 255.0,
                p[2] as f32 / 255.0,
            );
            let k = 1.0 + boost * smoothstep(th, 1.0, l);
            for c in p.iter_mut().take(3) {
                *c = ((*c as f32 * k).clamp(0.0, 255.0)) as u8;
            }
        }
    }

    // The iris gather. The bilinear fetch is INLINED rather than reached
    // through nested closures: the closure form cost 87 ms for a single
    // 180x320 frame, because every one of the ~254k samples paid three
    // levels of indirection to read four bytes.
    let inv = 1.0 / taps.len() as f32;
    let Ok(src) = try_clone_bytes("cpu_bokeh_src", &work) else {
        return;
    };
    let max_x = (w - 1) as f32;
    let max_y = (h - 1) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0.0f32; 4];
            for (dx, dy) in &taps {
                let xi = (x as f32 + 0.5 + dx).clamp(0.0, max_x);
                let yi = (y as f32 + 0.5 + dy).clamp(0.0, max_y);
                let x0 = xi.floor() as usize;
                let y0 = yi.floor() as usize;
                let x1 = (x0 + 1).min(w - 1);
                let y1 = (y0 + 1).min(h - 1);
                let fx = xi - x0 as f32;
                let fy = yi - y0 as f32;
                let o00 = (y0 * w + x0) * 4;
                let o01 = (y0 * w + x1) * 4;
                let o10 = (y1 * w + x0) * 4;
                let o11 = (y1 * w + x1) * 4;
                let w00 = (1.0 - fx) * (1.0 - fy);
                let w01 = fx * (1.0 - fy);
                let w10 = (1.0 - fx) * fy;
                let w11 = fx * fy;
                acc[0] += src[o00] as f32 * w00
                    + src[o01] as f32 * w01
                    + src[o10] as f32 * w10
                    + src[o11] as f32 * w11;
                acc[1] += src[o00 + 1] as f32 * w00
                    + src[o01 + 1] as f32 * w01
                    + src[o10 + 1] as f32 * w10
                    + src[o11 + 1] as f32 * w11;
                acc[2] += src[o00 + 2] as f32 * w00
                    + src[o01 + 2] as f32 * w01
                    + src[o10 + 2] as f32 * w10
                    + src[o11 + 2] as f32 * w11;
                acc[3] += src[o00 + 3] as f32 * w00
                    + src[o01 + 3] as f32 * w01
                    + src[o10 + 3] as f32 * w10
                    + src[o11 + 3] as f32 * w11;
            }
            let o = (y * w + x) * 4;
            for k in 0..4 {
                work[o + k] = (acc[k] * inv).clamp(0.0, 255.0) as u8;
            }
        }
    }
    // Scale the reduced result back up to the frame size (the donor's
    // `work.transformed(fw, fh, scale)`, donor `vfx/blur.rs:80`).
    if down > 1.0 {
        let Ok(upscaled) = upsample_rgba(&work, gw, gh, width, height) else {
            return;
        };
        pixels.copy_from_slice(&upscaled);
    } else {
        pixels.copy_from_slice(&work);
    }
}

/// The reduced working size the bokeh gather runs at.
///
/// Donor `crates/render/src/vfx/blur.rs:33-37`: halve until the EFFECTIVE
/// radius is 12 px or less, never below an 8x8 working image.
pub(crate) fn bokeh_work_size(width: u32, height: u32, radius: f32) -> (u32, u32, f32) {
    let mut down = 1.0f32;
    while radius / down > 12.0 && (width as f32 / down) >= 8.0 && (height as f32 / down) >= 8.0 {
        down *= 2.0;
    }
    let w = ((width as f32 / down).floor() as u32).max(1);
    let h = ((height as f32 / down).floor() as u32).max(1);
    (w, h, down)
}

/// Halve-resample an RGBA `u8` buffer by `factor` (a power of two).
///
/// A box average over the reduced footprint. The donor downsamples in
/// linear-light premultiplied space; this module works in Octavius's
/// straight-alpha sRGB space, and the donor's own `downsample2` is a plain
/// box average in ITS space - so the operation matches, the colour space
/// does not.
pub(crate) fn downsample_rgba(
    src: &[u8],
    width: u32,
    height: u32,
    factor: f32,
) -> anyhow::Result<Vec<u8>> {
    let f = factor.max(1.0) as u32;
    let w = ((width as f32 / factor).floor() as u32).max(1);
    let h = ((height as f32 / factor).floor() as u32).max(1);
    let mut out = try_zeroed_rgba("cpu_downsample", rgba8_len(w, h)?)?;
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            for dy in 0..f {
                let sy = y * f + dy;
                if sy >= height {
                    break;
                }
                for dx in 0..f {
                    let sx = x * f + dx;
                    if sx >= width {
                        break;
                    }
                    let i = ((sy * width + sx) * 4) as usize;
                    for k in 0..4 {
                        acc[k] += src[i + k] as u32;
                    }
                    n += 1;
                }
            }
            let n = n.max(1);
            let o = ((y * w + x) * 4) as usize;
            for k in 0..4 {
                out[o + k] = (acc[k] / n) as u8;
            }
        }
    }
    Ok(out)
}

/// Bilinear upsample an RGBA `u8` buffer back to `width` x `height`.
pub(crate) fn upsample_rgba(
    src: &[u8],
    sw: u32,
    sh: u32,
    width: u32,
    height: u32,
) -> anyhow::Result<Vec<u8>> {
    let mut out = try_zeroed_rgba("cpu_upsample", rgba8_len(width, height)?)?;
    let fx = sw as f32 / width as f32;
    let fy = sh as f32 / height as f32;
    for y in 0..height {
        let sy = ((y as f32 + 0.5) * fy - 0.5).clamp(0.0, sh as f32 - 1.0);
        let y0 = sy.floor() as u32;
        let y1 = (y0 + 1).min(sh.saturating_sub(1));
        let ty = sy - y0 as f32;
        for x in 0..width {
            let sx = ((x as f32 + 0.5) * fx - 0.5).clamp(0.0, sw as f32 - 1.0);
            let x0 = sx.floor() as u32;
            let x1 = (x0 + 1).min(sw.saturating_sub(1));
            let tx = sx - x0 as f32;
            let o = ((y * width + x) * 4) as usize;
            let i00 = ((y0 * sw + x0) * 4) as usize;
            let i01 = ((y0 * sw + x1) * 4) as usize;
            let i10 = ((y1 * sw + x0) * 4) as usize;
            let i11 = ((y1 * sw + x1) * 4) as usize;
            let t0 = 1.0 - tx;
            let t1 = 1.0 - ty;
            let mut v = [0f32; 4];
            for k in 0..4usize {
                let top = src[i00 + k] as f32 * t0 + src[i01 + k] as f32 * tx;
                let bot = src[i10 + k] as f32 * t0 + src[i11 + k] as f32 * tx;
                v[k] = top * t1 + bot * ty;
            }
            out[o] = v[0].clamp(0.0, 255.0) as u8;
            out[o + 1] = v[1].clamp(0.0, 255.0) as u8;
            out[o + 2] = v[2].clamp(0.0, 255.0) as u8;
            out[o + 3] = v[3].clamp(0.0, 255.0) as u8;
        }
    }
    Ok(out)
}

/// Channel Blur (`vendor::blur`): independent Gaussian per R/G/B/A.
pub fn apply_channel_blur(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    blurriness: [f32; 4],
    repeat_edge: bool,
    dimensions: f32,
) {
    for (ch, v) in blurriness.iter().enumerate() {
        if !v.is_finite() || *v < 0.6 {
            continue;
        }
        // Donor `vfx/blur.rs:94-101`:
        //   let s = fv(e, id, cx) * cx.px_scale * 0.5;
        //   blur_channel(img, ch, if dims == 2 { 0.0 } else { s },
        //                            if dims == 1 { 0.0 } else { s }, repeat);
        //
        // Host px_scale = 1 (the kernels run at the clip's own raster
        // resolution). `dimensions`: 0 = both, 1 = horizontal only,
        // 2 = vertical only - the donor zeroes the OTHER axis.
        let sigma = v * 0.5;
        let (sx, sy) = match dimensions as u32 {
            1 => (sigma, 0.0),
            2 => (0.0, sigma),
            _ => (sigma, sigma),
        };
        if sx <= 0.0 && sy <= 0.0 {
            continue;
        }
        // Per-channel: extract plane, blur, write back (verbatim donor structure).
        // Fallible plane: pressure stops the effect (prior channels already
        // written keep valid pixels; this channel stays unblurred).
        let Ok(len) = rgba8_len(width, height) else {
            return;
        };
        let Ok(mut plane) = try_zeroed_rgba("cpu_channel_plane", len) else {
            return;
        };
        for (i, p) in pixels.chunks_exact(4).enumerate() {
            plane[i * 4] = p[ch];
            plane[i * 4 + 3] = 255;
        }
        ner_effects::blur::gaussian_blur_sigma(&mut plane, width, height, sx, sy, repeat_edge);
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            p[ch] = plane[i * 4];
        }
    }
}

/// Compound Blur, own-luminance mapping (`vendor::blur`): blur amount per
/// pixel from this layer's luminance through the 5-level variable-blur stack.
pub fn apply_compound_blur(pixels: &mut [u8], width: u32, height: u32, max_px: f32, invert: bool) {
    use vendor::blur::{luma_srgb, variable_mix, VARIABLE_LEVELS};
    if width == 0 || height == 0 || !max_px.is_finite() || max_px <= 0.6 {
        return;
    }
    // Donor `vfx/blur.rs:136-144`: `max = fv(e, "max", cx) * px_scale * 0.5`,
    // and `variable_blur` runs `gaussian(&mut c, max_sigma * k, max_sigma * k,
    // true)` for each level - i.e. the sigma SCALES with the level, and the
    // edge mode is repeat.
    let sigma = max_px * 0.5;
    let mut stack: Vec<Vec<u8>> = Vec::with_capacity(VARIABLE_LEVELS.len());
    for &k in &VARIABLE_LEVELS {
        let Ok(mut c) = try_clone_bytes("cpu_compound_level", pixels) else {
            return;
        };
        if k > 0.0 {
            ner_effects::blur::gaussian_blur_sigma(
                &mut c,
                width,
                height,
                sigma * k,
                sigma * k,
                true,
            );
        }
        stack.push(c);
    }
    let Ok(own) = try_clone_bytes("cpu_compound_own", pixels) else {
        return;
    };
    for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
        let o = i * 4;
        let mut l = luma_srgb(
            own[o] as f32 / 255.0,
            own[o + 1] as f32 / 255.0,
            own[o + 2] as f32 / 255.0,
        );
        if invert {
            l = 1.0 - l;
        }
        let (i0, i1, t) = variable_mix(l);
        for k in 0..4 {
            let (a, b) = (stack[i0][o + k] as f32, stack[i1][o + k] as f32);
            p[k] = (a + (b - a) * t).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Focus Blur (`vendor::blur`): sharp inside the focus area, variable-blur
/// outside it through the same 5-level stack.
#[allow(clippy::too_many_arguments)]
pub fn apply_focus_blur(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    amount: f32,
    cx_pct: f32,
    cy_pct: f32,
    shape: f32,
    angle_deg: f32,
    size_px: f32,
    feather_px: f32,
    show: bool,
) {
    use vendor::blur::{focus_field, variable_mix, VARIABLE_LEVELS};
    if width == 0 || height == 0 || !amount.is_finite() || amount <= 0.6 {
        return;
    }
    // Donor `vfx/blur.rs:165-178`: `amount = fv(e, "amount", cx) * px_scale
    // * 0.5`, and `variable_blur` runs `gaussian(&mut c, max_sigma * k,
    // max_sigma * k, true)` for each level - the sigma SCALES with the level,
    // and the edge mode is repeat.
    let sigma = amount * 0.5;
    let mut stack: Vec<Vec<u8>> = Vec::with_capacity(VARIABLE_LEVELS.len());
    for &k in &VARIABLE_LEVELS {
        let Ok(mut c) = try_clone_bytes("cpu_focus_level", pixels) else {
            return;
        };
        if k > 0.0 {
            ner_effects::blur::gaussian_blur_sigma(
                &mut c,
                width,
                height,
                sigma * k,
                sigma * k,
                true,
            );
        }
        stack.push(c);
    }
    let (w, h) = (width as f64, height as f64);
    let (cx, cy) = (cx_pct as f64 / 100.0 * w, cy_pct as f64 / 100.0 * h);
    let (s, co) = (angle_deg as f64).to_radians().sin_cos();
    let linear = (shape as u32) == 1;
    let (w_usize, h_usize) = (width as usize, height as usize);
    for y in 0..h_usize {
        for x in 0..w_usize {
            let a = focus_field(
                x as f64 + 0.5 - cx,
                y as f64 + 0.5 - cy,
                linear,
                s,
                co,
                size_px as f64 * 0.5,
                feather_px as f64,
            );
            let (i0, i1, t) = variable_mix(a);
            let o = (y * w_usize + x) * 4;
            for k in 0..4 {
                let (u, v) = (stack[i0][o + k] as f32, stack[i1][o + k] as f32);
                pixels[o + k] = (u + (v - u) * t).clamp(0.0, 255.0) as u8;
            }
            if show && a < 1.0 {
                let k = (1.0 - a) * 0.35 * 255.0;
                let p = &mut pixels[o..o + 4];
                let (sr, sa) = (k, k);
                p[0] = (sr + p[0] as f32 * (255.0 - sa) / 255.0).clamp(0.0, 255.0) as u8;
                p[1] = (p[1] as f32 * (255.0 - sa) / 255.0).clamp(0.0, 255.0) as u8;
                p[2] = (p[2] as f32 * (255.0 - sa) / 255.0).clamp(0.0, 255.0) as u8;
                p[3] = (sa + p[3] as f32 * (255.0 - sa) / 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
}
