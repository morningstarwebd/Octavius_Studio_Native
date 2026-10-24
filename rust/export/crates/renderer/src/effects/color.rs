use crate::*;

/// Black & White (`vendor::color`, donor `FxOp::BlackWhite`): linear-luma gray.
pub fn apply_black_white(pixels: &mut [u8]) {
    use vendor::color::donor_gray;
    for p in pixels.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let g = (donor_gray(
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ) * 255.0)
            .clamp(0.0, 255.0) as u8;
        p[0] = g;
        p[1] = g;
        p[2] = g;
    }
}

/// Color Pass (`vendor::color`, donor `FxOp::ColorPass`): keeps pixels near
/// the key color, grays the rest (optionally reversed).
pub fn apply_color_pass(pixels: &mut [u8], key_255: [f32; 3], similarity_pct: f32, reverse: bool) {
    use vendor::color::{color_pass_keep, donor_gray};
    let key = [key_255[0] / 255.0, key_255[1] / 255.0, key_255[2] / 255.0];
    let sim = (similarity_pct / 100.0).max(0.0);
    for p in pixels.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let c = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        if !color_pass_keep(c, key, sim, reverse) {
            let g = (donor_gray(c[0], c[1], c[2]) * 255.0).clamp(0.0, 255.0) as u8;
            p[0] = g;
            p[1] = g;
            p[2] = g;
        }
    }
}

/// Gamma Correction (`vendor::color`, donor `FxOp::Gamma`): sRGB power curve
/// with exponent `gamma/10` (donor `f("gamma")/10`, def 10 = identity).
pub fn apply_gamma_correction(pixels: &mut [u8], gamma_1_28: f32) {
    let g = (gamma_1_28 / 10.0).max(0.01);
    if (g - 1.0).abs() < 1e-6 {
        return;
    }
    for p in pixels.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        for c in p.iter_mut().take(3) {
            *c = (((*c as f32 / 255.0).max(0.0).powf(g)) * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Channel Mix (`vendor::color`, donor `FxOp::ChannelMix`): 3x3 matrix plus
/// per-row constant over sRGB, clamped; monochrome reuses the red row.
pub fn apply_channel_mix(pixels: &mut [u8], matrix_pct_12: [f32; 12], mono: bool) {
    let m: [[f32; 4]; 3] =
        std::array::from_fn(|r| std::array::from_fn(|c| matrix_pct_12[r * 4 + c] / 100.0));
    let rows: [[f32; 4]; 3] = if mono { [m[0], m[0], m[0]] } else { m };
    for p in pixels.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let v = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        for k in 0..3 {
            p[k] = ((rows[k][0] * v[0] + rows[k][1] * v[1] + rows[k][2] * v[2] + rows[k][3])
                .clamp(0.0, 1.0)
                * 255.0) as u8;
        }
    }
}

/// Color Replace (`vendor::color`, donor `FxOp::ColorReplace`): pixels near
/// the target (smoothstep weight) take the replacement color — solid, or the
/// replacement hue/saturation at the pixel's own luma.
pub fn apply_color_replace(
    pixels: &mut [u8],
    similarity_pct: f32,
    solid: bool,
    target_255: [f32; 3],
    replace_255: [f32; 3],
) {
    use vendor::color::color_replace_weight;
    use vendor::keying::{hsl_to_rgb, rgb_to_hsl};
    let sim = (similarity_pct / 100.0 * 1.2).max(0.0);
    let t = [
        target_255[0] / 255.0,
        target_255[1] / 255.0,
        target_255[2] / 255.0,
    ];
    let r = [
        replace_255[0] / 255.0,
        replace_255[1] / 255.0,
        replace_255[2] / 255.0,
    ];
    let rh = rgb_to_hsl(r[0], r[1], r[2]);
    for p in pixels.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        let v = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        let d = ((v[0] - t[0]).powi(2) + (v[1] - t[1]).powi(2) + (v[2] - t[2]).powi(2)).sqrt();
        let k = color_replace_weight(d, sim);
        if k <= 0.0 {
            continue;
        }
        let target = if solid {
            r
        } else {
            let l = rgb_to_hsl(v[0], v[1], v[2])[2];
            hsl_to_rgb(rh[0], rh[1], l)
        };
        for k3 in 0..3 {
            p[k3] = ((v[k3] + (target[k3] - v[k3]) * k) * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Alpha Adjust (`vendor::color`, donor `FxOp::AlphaAdjust`): opacity scale
/// with ignore/invert/mask-only modes.
pub fn apply_alpha_adjust(
    pixels: &mut [u8],
    opacity_pct: f32,
    ignore: bool,
    invert: bool,
    mask_only: bool,
) {
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    for p in pixels.chunks_exact_mut(4) {
        let mut a = if ignore { 1.0 } else { p[3] as f32 / 255.0 };
        if invert {
            a = 1.0 - a;
        }
        a = (a * op).clamp(0.0, 1.0);
        if mask_only {
            let g = (a * 255.0).clamp(0.0, 255.0) as u8;
            p[0] = g;
            p[1] = g;
            p[2] = g;
            p[3] = 255;
        } else {
            // Straight-alpha buffer: scale color by the alpha ratio so the
            // displayed color is preserved under the new alpha.
            let old_a = p[3] as f32 / 255.0;
            let k = if old_a > 1e-6 { a / old_a } else { 0.0 };
            for c in p.iter_mut().take(3) {
                *c = ((*c as f32 * k).clamp(0.0, 255.0)) as u8;
            }
            p[3] = (a * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Vignette (`vendor::color`, donor `vfx/color.rs:193-218`): darkens the
/// frame edges towards Color (negative Amount) or towards white (positive).
/// The donor blends in encoded (sRGB) space, and Octavius buffers are
/// already sRGB, so the blend is applied directly with no colour conversion.
pub fn apply_vignette(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    amount_pct: f32,
    midpoint_pct: f32,
    roundness: f32,
    feather_pct: f32,
    color_255: [f32; 3],
) {
    use vendor::color::{vignette_distance, vignette_mix, vignette_target};
    let amt = amount_pct / 100.0;
    if amt.abs() < 1e-5 {
        return;
    }
    let mid = midpoint_pct / 100.0;
    let round = roundness / 100.0;
    let feather = (feather_pct / 100.0).max(0.01);
    let col = [
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
    ];
    let target = vignette_target(amt, col);
    let (w, h) = (width as f32, height as f32);
    let aspect = w / h;
    for (y, p) in pixels.chunks_exact_mut(width as usize * 4).enumerate() {
        let ny = (y as f32 + 0.5) / h * 2.0 - 1.0;
        for (x, p) in p.chunks_exact_mut(4).enumerate() {
            if p[3] == 0 {
                continue;
            }
            let nx = (x as f32 + 0.5) / w * 2.0 - 1.0;
            let d = vignette_distance(nx, ny, aspect, round);
            let edge = vendor::stylize::smoothstep(mid - feather * 0.5, mid + feather * 0.5, d);
            let c = [
                p[0] as f32 / 255.0,
                p[1] as f32 / 255.0,
                p[2] as f32 / 255.0,
            ];
            let o = vignette_mix(c, target, edge, amt);
            p[0] = (o[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            p[1] = (o[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            p[2] = (o[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
}

/// Cineon Converter (`vendor::color`, donor `vfx/color.rs:398-436`): Kodak
/// Cineon printing-density conversion. The donor brackets the conversion
/// with `enc`/`dec` around a linear-light buffer; Octavius buffers are
/// already sRGB, so `cineon_value` is applied directly to each channel.
#[allow(clippy::too_many_arguments)]
pub fn apply_cineon(
    pixels: &mut [u8],
    mode: f64,
    black10: f64,
    white10: f64,
    black_internal: f64,
    white_internal: f64,
    gamma: f64,
    rolloff: f64,
) {
    use vendor::color::cineon_value;
    // Donor: `white10` is raised to at least `black10 + 1`.
    let black = black10 as f32;
    let white = (white10 as f32).max(black + 1.0);
    let (ib, iw) = (black_internal as f32 / 255.0, white_internal as f32 / 255.0);
    let g = (gamma as f32).max(0.1);
    let roll = rolloff as f32 / 255.0;
    let m = mode as u32;
    for p in pixels.chunks_exact_mut(4) {
        if p[3] == 0 {
            continue;
        }
        for c in p.iter_mut().take(3) {
            let v = *c as f32 / 255.0;
            let o = cineon_value(v, m, black, white, ib, iw, g, roll);
            *c = (o.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
}

/// Noise (`vendor::color`, donor `vfx/color.rs:439-471`): per-frame random
/// grain added in display space. The donor works in linear light premultiplied
/// alpha; Octavius buffers are sRGB straight-alpha, and since the donor's own
/// `enc`/`dec` bracket cancels on display, adding grain in sRGB reproduces
/// the same displayed pixels with no colour conversion.
pub fn apply_noise(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    amount_pct: f32,
    colored: bool,
    clip: bool,
    grain_size: f32,
    seconds: f64,
) {
    use vendor::color::{grain_cell, grain_frame_index, grain_offset};
    let amt = amount_pct / 100.0;
    if amt <= 0.0 || width == 0 || height == 0 {
        return;
    }
    // Donor grain size: `max(grain_size, 1)`, at least one pixel per cell.
    let grain = grain_size.max(1.0).max(1.0);
    let frame = grain_frame_index(seconds);
    let w = width as usize;
    for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            let a = p[3] as f32 / 255.0;
            if a <= 0.0 {
                continue;
            }
            let (gx, gy) = grain_cell(x, y, grain);
            let n0 = grain_offset(gx, gy, frame, 0);
            let ns = if colored {
                [
                    n0,
                    grain_offset(gx, gy, frame, 7777),
                    grain_offset(gx, gy, frame, 99_991),
                ]
            } else {
                [n0; 3]
            };
            for c in 0..3 {
                let mut o = p[c] as f32 / 255.0 + ns[c] * amt;
                if clip {
                    o = o.clamp(0.0, 1.0);
                }
                p[c] = (o.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }
}

