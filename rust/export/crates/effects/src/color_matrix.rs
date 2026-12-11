use crate::blur::compute_kernel;

pub fn apply_brightness(pixels: &mut [u8], amount: f32) {
    let factor = 1.0 + amount;
    for chunk in pixels.chunks_exact_mut(4) {
        chunk[0] = (chunk[0] as f32 * factor).clamp(0.0, 255.0) as u8;
        chunk[1] = (chunk[1] as f32 * factor).clamp(0.0, 255.0) as u8;
        chunk[2] = (chunk[2] as f32 * factor).clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_contrast(pixels: &mut [u8], amount: f32) {
    let factor = (1.0 + amount) / (1.001 - amount);
    for chunk in pixels.chunks_exact_mut(4) {
        chunk[0] = (factor * (chunk[0] as f32 - 128.0) + 128.0).clamp(0.0, 255.0) as u8;
        chunk[1] = (factor * (chunk[1] as f32 - 128.0) + 128.0).clamp(0.0, 255.0) as u8;
        chunk[2] = (factor * (chunk[2] as f32 - 128.0) + 128.0).clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_saturate(pixels: &mut [u8], amount: f32) {
    let s = 1.0 + amount;
    for chunk in pixels.chunks_exact_mut(4) {
        let gray = 0.2126 * chunk[0] as f32 + 0.7152 * chunk[1] as f32 + 0.0722 * chunk[2] as f32;
        chunk[0] = (gray + s * (chunk[0] as f32 - gray)).clamp(0.0, 255.0) as u8;
        chunk[1] = (gray + s * (chunk[1] as f32 - gray)).clamp(0.0, 255.0) as u8;
        chunk[2] = (gray + s * (chunk[2] as f32 - gray)).clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_invert(pixels: &mut [u8], amount: f32) {
    for chunk in pixels.chunks_exact_mut(4) {
        chunk[0] = (chunk[0] as f32 + (255.0 - 2.0 * chunk[0] as f32) * amount) as u8;
        chunk[1] = (chunk[1] as f32 + (255.0 - 2.0 * chunk[1] as f32) * amount) as u8;
        chunk[2] = (chunk[2] as f32 + (255.0 - 2.0 * chunk[2] as f32) * amount) as u8;
    }
}

pub fn apply_hue_rotate(pixels: &mut [u8], degrees: f32) {
    let angle = degrees * std::f32::consts::PI / 180.0;
    let cos_a = angle.cos();
    let sin_a = angle.sin();

    let matrix = [
        0.213 + cos_a * 0.787 - sin_a * 0.213,
        0.715 - cos_a * 0.715 - sin_a * 0.715,
        0.072 - cos_a * 0.072 + sin_a * 0.928,
        0.213 - cos_a * 0.213 + sin_a * 0.143,
        0.715 + cos_a * 0.285 + sin_a * 0.140,
        0.072 - cos_a * 0.072 - sin_a * 0.283,
        0.213 - cos_a * 0.213 - sin_a * 0.787,
        0.715 - cos_a * 0.715 + sin_a * 0.715,
        0.072 + cos_a * 0.928 + sin_a * 0.072,
    ];

    for chunk in pixels.chunks_exact_mut(4) {
        let r = chunk[0] as f32;
        let g = chunk[1] as f32;
        let b = chunk[2] as f32;
        chunk[0] = (matrix[0] * r + matrix[1] * g + matrix[2] * b).clamp(0.0, 255.0) as u8;
        chunk[1] = (matrix[3] * r + matrix[4] * g + matrix[5] * b).clamp(0.0, 255.0) as u8;
        chunk[2] = (matrix[6] * r + matrix[7] * g + matrix[8] * b).clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_sepia(pixels: &mut [u8], amount: f32) {
    let a = amount.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    for chunk in pixels.chunks_exact_mut(4) {
        let r = chunk[0] as f32;
        let g = chunk[1] as f32;
        let b = chunk[2] as f32;
        let sr = r * 0.393 + g * 0.769 + b * 0.189;
        let sg = r * 0.349 + g * 0.686 + b * 0.168;
        let sb = r * 0.272 + g * 0.534 + b * 0.131;
        chunk[0] = (r * inv + sr * a).clamp(0.0, 255.0) as u8;
        chunk[1] = (g * inv + sg * a).clamp(0.0, 255.0) as u8;
        chunk[2] = (b * inv + sb * a).clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_grayscale(pixels: &mut [u8], amount: f32) {
    let a = amount.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    for chunk in pixels.chunks_exact_mut(4) {
        let gray = 0.2126 * chunk[0] as f32 + 0.7152 * chunk[1] as f32 + 0.0722 * chunk[2] as f32;
        chunk[0] = (chunk[0] as f32 * inv + gray * a).clamp(0.0, 255.0) as u8;
        chunk[1] = (chunk[1] as f32 * inv + gray * a).clamp(0.0, 255.0) as u8;
        chunk[2] = (chunk[2] as f32 * inv + gray * a).clamp(0.0, 255.0) as u8;
    }
}

/// Tint duotone (identical to the browser preview's applyTintEffect):
/// luminance 0 -> `tint_black`, luminance 1 -> `tint_white`, blended by
/// `amount` (0..1). Colors are 0..255 RGB.
pub fn apply_tint(pixels: &mut [u8], amount: f32, tint_black: [f32; 3], tint_white: [f32; 3]) {
    let a = amount.clamp(0.0, 1.0);
    for chunk in pixels.chunks_exact_mut(4) {
        let r = chunk[0] as f32 / 255.0;
        let g = chunk[1] as f32 / 255.0;
        let b = chunk[2] as f32 / 255.0;
        let l = 0.299 * r + 0.587 * g + 0.114 * b;
        let tinted_r = (tint_black[0] + (tint_white[0] - tint_black[0]) * l) / 255.0;
        let tinted_g = (tint_black[1] + (tint_white[1] - tint_black[1]) * l) / 255.0;
        let tinted_b = (tint_black[2] + (tint_white[2] - tint_black[2]) * l) / 255.0;
        chunk[0] = ((r + (tinted_r - r) * a) * 255.0).clamp(0.0, 255.0) as u8;
        chunk[1] = ((g + (tinted_g - g) * a) * 255.0).clamp(0.0, 255.0) as u8;
        chunk[2] = ((b + (tinted_b - b) * a) * 255.0).clamp(0.0, 255.0) as u8;
    }
}

/// Standalone sharpen, identical to the preview: 2-texel Laplacian
/// `c - (l+r+t+b)*0.25`, scaled by amount*10 (canonical sharpen 0..1).
pub fn apply_sharpen(pixels: &mut [u8], width: u32, height: u32, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let amount_scale = amount * 10.0;
    let original = pixels.to_vec();
    let sample = |x: i64, y: i64, c: usize| -> f32 {
        let sx = x.clamp(0, width as i64 - 1) as usize;
        let sy = y.clamp(0, height as i64 - 1) as usize;
        original[((sy * width as usize + sx) * 4) + c] as f32
    };
    for y in 0..height as i64 {
        for x in 0..width as i64 {
            let idx = ((y * width as i64 + x) * 4) as usize;
            for c in 0usize..3 {
                let center = original[idx + c] as f32;
                let left = sample(x - 2, y, c);
                let right = sample(x + 2, y, c);
                let top = sample(x, y - 2, c);
                let bottom = sample(x, y + 2, c);
                let laplacian = center - (left + right + top + bottom) * 0.25;
                pixels[idx + c] = (center + laplacian * amount_scale).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Three-way color balance, identical to the preview: smoothstep tonal masks
/// (Rec.709 luma), normalized weights, additive offsets in -1..1.
pub fn apply_color_balance(
    pixels: &mut [u8],
    shadow_red: f32,
    shadow_green: f32,
    shadow_blue: f32,
    midtone_red: f32,
    midtone_green: f32,
    midtone_blue: f32,
    highlight_red: f32,
    highlight_green: f32,
    highlight_blue: f32,
) {
    let smoothstep = |e0: f32, e1: f32, x: f32| -> f32 {
        let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for chunk in pixels.chunks_exact_mut(4) {
        let r = chunk[0] as f32 / 255.0;
        let g = chunk[1] as f32 / 255.0;
        let b = chunk[2] as f32 / 255.0;
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let mut shadow_mask = 1.0 - smoothstep(0.18, 0.45, luma);
        let mut highlight_mask = smoothstep(0.55, 0.82, luma);
        let mut midtone_mask = smoothstep(0.20, 0.45, luma) * (1.0 - smoothstep(0.55, 0.80, luma));
        let total = shadow_mask + midtone_mask + highlight_mask + 1e-6;
        shadow_mask /= total;
        midtone_mask /= total;
        highlight_mask /= total;
        let dr =
            shadow_red * shadow_mask + midtone_red * midtone_mask + highlight_red * highlight_mask;
        let dg = shadow_green * shadow_mask
            + midtone_green * midtone_mask
            + highlight_green * highlight_mask;
        let db = shadow_blue * shadow_mask
            + midtone_blue * midtone_mask
            + highlight_blue * highlight_mask;
        chunk[0] = ((r + dr) * 255.0).clamp(0.0, 255.0) as u8;
        chunk[1] = ((g + dg) * 255.0).clamp(0.0, 255.0) as u8;
        chunk[2] = ((b + db) * 255.0).clamp(0.0, 255.0) as u8;
    }
}

/// Lumetri basic correction, ported 1:1 from the preview grading shader
/// (gpu-video-wrapper.tsx main()): temperature -> tint -> exposure ->
/// contrast -> saturation -> blacks -> shadows -> highlights -> whites.
/// All tonal masks and the saturation mix use the luma captured BEFORE the
/// white-balance/exposure adjustments, exactly like the preview.
/// Contrast arrives as the raw slider value (-100..100) and reproduces the
/// preview's effective gain (1 + raw*0.0004).
pub fn apply_lumetri_basic(
    pixels: &mut [u8],
    temperature: f32,
    tint: f32,
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    whites: f32,
    blacks: f32,
    saturation: f32,
) {
    let smooth = |e0: f32, e1: f32, x: f32| -> f32 {
        let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for chunk in pixels.chunks_exact_mut(4) {
        let r0 = chunk[0] as f32 / 255.0;
        let g0 = chunk[1] as f32 / 255.0;
        let b0 = chunk[2] as f32 / 255.0;

        // Luma captured before any correction (preview: `float lum = getLuma(color)`).
        let lum = 0.2126 * r0 + 0.7152 * g0 + 0.0722 * b0;

        // White balance — temperature
        let mut r = r0 + temperature * 0.0008;
        let mut g = g0;
        let mut b = b0 - temperature * 0.001;
        r = r.clamp(0.0, 1.0);
        b = b.clamp(0.0, 1.0);

        // White balance — tint (green-magenta axis)
        let tint_shift = tint * 0.0004;
        r -= tint_shift;
        g += tint_shift * 2.0;
        b -= tint_shift;
        r = r.clamp(0.0, 1.0);
        g = g.clamp(0.0, 1.0);
        b = b.clamp(0.0, 1.0);

        // Exposure
        let exp_factor = 1.0 + exposure * 0.05;
        r *= exp_factor;
        g *= exp_factor;
        b *= exp_factor;

        // Contrast (raw slider; matches preview effective gain 1 + raw*0.0004)
        let contrast_gain = 1.0 + contrast * 0.0004;
        r = (r - 0.5) * contrast_gain + 0.5;
        g = (g - 0.5) * contrast_gain + 0.5;
        b = (b - 0.5) * contrast_gain + 0.5;

        // Saturation (mix with the PRE-correction luma, factor 0..2)
        r = lum + (r - lum) * saturation;
        g = lum + (g - lum) * saturation;
        b = lum + (b - lum) * saturation;

        // Tonal range — masks from the pre-correction luma.
        // Blacks: deepest shadows (0.0-0.2 luma), additive.
        let black_mask = 1.0 - smooth(0.0, 0.2, lum);
        let black_off = blacks * 0.01;
        r += black_off * black_mask;
        g += black_off * black_mask;
        b += black_off * black_mask;

        // Shadows: dark areas (0.0-0.5 luma), multiplicative.
        let shadow_mask = 1.0 - smooth(0.0, 0.5, lum);
        let shadow_gain = 1.0 + shadows * 0.03 * shadow_mask;
        r *= shadow_gain;
        g *= shadow_gain;
        b *= shadow_gain;

        // Highlights: bright areas (0.4-1.0 luma), multiplicative.
        let highlight_mask = smooth(0.4, 1.0, lum);
        let highlight_gain = 1.0 + highlights * 0.005 * highlight_mask;
        r *= highlight_gain;
        g *= highlight_gain;
        b *= highlight_gain;

        // Whites: brightest areas only (0.8-1.0 luma), additive.
        let white_mask = smooth(0.8, 1.0, lum);
        let white_off = whites * 0.01;
        r += white_off * white_mask;
        g += white_off * white_mask;
        b += white_off * white_mask;

        chunk[0] = (r * 255.0).clamp(0.0, 255.0) as u8;
        chunk[1] = (g * 255.0).clamp(0.0, 255.0) as u8;
        chunk[2] = (b * 255.0).clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_asc_cdl(
    pixels: &mut [u8],
    slope_r: f32,
    slope_g: f32,
    slope_b: f32,
    offset_r: f32,
    offset_g: f32,
    offset_b: f32,
    power_r: f32,
    power_g: f32,
    power_b: f32,
    saturation: f32,
) {
    for chunk in pixels.chunks_exact_mut(4) {
        // SOP: Slope * pixel + Offset, raised to Power, clamped to [0, 1]
        let r = (((slope_r * (chunk[0] as f32 / 255.0) + offset_r).max(0.0)).powf(power_r) * 255.0)
            .clamp(0.0, 255.0);
        let g = (((slope_g * (chunk[1] as f32 / 255.0) + offset_g).max(0.0)).powf(power_g) * 255.0)
            .clamp(0.0, 255.0);
        let b = (((slope_b * (chunk[2] as f32 / 255.0) + offset_b).max(0.0)).powf(power_b) * 255.0)
            .clamp(0.0, 255.0);

        // Saturation
        let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        chunk[0] = (gray + saturation * (r - gray)).clamp(0.0, 255.0) as u8;
        chunk[1] = (gray + saturation * (g - gray)).clamp(0.0, 255.0) as u8;
        chunk[2] = (gray + saturation * (b - gray)).clamp(0.0, 255.0) as u8;
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge0 - edge1).abs() < f32::EPSILON {
        return if x >= edge0 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn apply_extract(
    pixels: &mut [u8],
    black_input: f32,
    white_input: f32,
    softness: f32,
    invert: bool,
) {
    let b = (black_input / 255.0).clamp(0.0, 1.0);
    let w = (white_input / 255.0).clamp(0.0, 1.0);
    let s = (softness / 200.0).clamp(0.0, 0.5);

    for chunk in pixels.chunks_exact_mut(4) {
        // Rec.601 luminance (same as browser canonical implementation)
        let l =
            (0.299 * chunk[0] as f32 + 0.587 * chunk[1] as f32 + 0.114 * chunk[2] as f32) / 255.0;

        let alpha = if s > 0.0001 {
            let low_mask = smoothstep(b - s, b + s, l);
            let high_mask = 1.0 - smoothstep(w - s, w + s, l);
            low_mask * high_mask
        } else {
            // Hard threshold
            if l >= b && l <= w {
                1.0
            } else {
                0.0
            }
        };

        let alpha = if invert { 1.0 - alpha } else { alpha };

        // Output is grayscale * alpha (luminance matte)
        let out = (l * alpha * 255.0).clamp(0.0, 255.0);
        chunk[0] = out as u8;
        chunk[1] = out as u8;
        chunk[2] = out as u8;
        // Alpha channel preserved from source
    }
}

pub fn apply_brightness_contrast(pixels: &mut [u8], brightness: f32, contrast: f32) {
    // Apply brightness first, then contrast
    apply_brightness(pixels, brightness - 1.0);
    let amount = ((1.001 * contrast as f64 - 1.0) / (contrast as f64 + 1.0)) as f32;
    apply_contrast(pixels, amount);
}

pub fn apply_levels(
    pixels: &mut [u8],
    input_black: f32,
    input_white: f32,
    gamma: f32,
    output_black: f32,
    output_white: f32,
) {
    let ib = (input_black / 255.0).clamp(0.0, 1.0);
    let iw = (input_white / 255.0).clamp(0.0, 1.0);
    let range = (iw - ib).max(0.0001);
    let ob = (output_black / 255.0).clamp(0.0, 1.0);
    let ow = (output_white / 255.0).clamp(0.0, 1.0);
    let gamma_inv = 1.0 / gamma.max(0.0001);
    for chunk in pixels.chunks_exact_mut(4) {
        let r = (chunk[0] as f32 / 255.0 - ib) / range;
        let g = (chunk[1] as f32 / 255.0 - ib) / range;
        let b = (chunk[2] as f32 / 255.0 - ib) / range;
        // F-07: clamp the normalized base at 0 before the fractional power,
        // exactly like the GPU shader (`max(base, 0.0)` — WGSL pow is
        // undefined for x < 0). Without this, below-black inputs produce
        // NaN (→ 0 as u8) instead of the output-black level.
        let r = (r.max(0.0).powf(gamma_inv) * (ow - ob) + ob) * 255.0;
        let g = (g.max(0.0).powf(gamma_inv) * (ow - ob) + ob) * 255.0;
        let b = (b.max(0.0).powf(gamma_inv) * (ow - ob) + ob) * 255.0;
        chunk[0] = r.clamp(0.0, 255.0) as u8;
        chunk[1] = g.clamp(0.0, 255.0) as u8;
        chunk[2] = b.clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_procamp(pixels: &mut [u8], brightness: f32, contrast: f32, saturation: f32, hue: f32) {
    apply_brightness_contrast(pixels, brightness, contrast);
    apply_saturate(pixels, saturation - 1.0);
    apply_hue_rotate(pixels, hue);
}

pub fn apply_posterize(pixels: &mut [u8], levels: f32) {
    // Donor def absolute range 2..255 (effect.rs:550; slider 2..32).
    // The old 32 cap diverged from the GPU shader (unbounded above) inside
    // the panel's own 2..64 range; clamp at the donor absolute max so CPU
    // and GPU agree everywhere the UI can reach.
    let levels = levels.max(2.0).min(255.0);
    let step = 255.0 / (levels - 1.0);
    for chunk in pixels.chunks_exact_mut(4) {
        chunk[0] = ((chunk[0] as f32 / step).round() * step) as u8;
        chunk[1] = ((chunk[1] as f32 / step).round() * step) as u8;
        chunk[2] = ((chunk[2] as f32 / step).round() * step) as u8;
    }
}

pub fn apply_video_limiter(pixels: &mut [u8], max_luma: f32, min_luma: f32) {
    let max_l = (max_luma / 100.0).clamp(0.0, 1.09);
    let min_l = (min_luma / 100.0).clamp(-0.07, 0.075);
    for chunk in pixels.chunks_exact_mut(4) {
        let l = 0.2126 * chunk[0] as f32 + 0.7152 * chunk[1] as f32 + 0.0722 * chunk[2] as f32;
        let target_l = l.clamp(min_l * 255.0, max_l * 255.0);
        if l > 0.0 {
            let scale = target_l / l;
            chunk[0] = (chunk[0] as f32 * scale).clamp(0.0, 255.0) as u8;
            chunk[1] = (chunk[1] as f32 * scale).clamp(0.0, 255.0) as u8;
            chunk[2] = (chunk[2] as f32 * scale).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Typed lighting effects, identical to the WGSL arm and the preview WebGL
/// section: gain(uv) = ambient + intensity*0.7*falloff tinted by the light
/// color. Type 0 = spot (radial falloff), 1 = directional (uniform),
/// 2 = omni (soft radial glow).
pub fn apply_lighting_effects(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    intensity: f32,
    ambient: f32,
    light_type: u32,
    light_color: [f32; 3],
) {
    let intensity = intensity.clamp(0.0, 3.0);
    let ambient = ambient.clamp(0.0, 1.0);
    let light_norm = [
        (light_color[0] / 255.0).clamp(0.0, 1.0),
        (light_color[1] / 255.0).clamp(0.0, 1.0),
        (light_color[2] / 255.0).clamp(0.0, 1.0),
    ];
    let smooth = |e0: f32, e1: f32, x: f32| -> f32 {
        let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            // Normalized uv coordinates matching the shader (pixel centers).
            let uvx = (x as f32 + 0.5) / width as f32;
            let uvy = (y as f32 + 0.5) / height as f32;
            let d = ((uvx - 0.5).hypot(uvy - 0.5)) * 1.41421356;
            let falloff = match light_type {
                0 => 1.0 - smooth(0.25, 0.85, d),
                2 => (-d * d * 4.0).exp(),
                _ => 1.0,
            };
            let mut gain = [
                ambient + intensity * 0.7 * falloff * light_norm[0],
                ambient + intensity * 0.7 * falloff * light_norm[1],
                ambient + intensity * 0.7 * falloff * light_norm[2],
            ];
            for g in gain.iter_mut() {
                *g = g.max(0.05);
            }
            chunk_apply(idx, pixels, gain);
        }
    }
}

fn chunk_apply(idx: usize, pixels: &mut [u8], gain: [f32; 3]) {
    for c in 0..3 {
        let v = pixels[idx + c] as f32 / 255.0 * gain[c] * 255.0;
        pixels[idx + c] = v.clamp(0.0, 255.0) as u8;
    }
}

pub fn apply_glow(pixels: &mut [u8], amount: f32, radius: f32, width: u32, height: u32) {
    if amount <= 0.0 || radius <= 0.0 {
        return;
    }
    let blurred = gaussian_blur_pixels(pixels, width, height, (radius * 0.5) as u32);
    for i in (0..pixels.len()).step_by(4) {
        pixels[i] = ((pixels[i] as f32 + blurred[i] as f32 * amount * 0.5) as u8).min(255);
        pixels[i + 1] =
            ((pixels[i + 1] as f32 + blurred[i + 1] as f32 * amount * 0.5) as u8).min(255);
        pixels[i + 2] =
            ((pixels[i + 2] as f32 + blurred[i + 2] as f32 * amount * 0.5) as u8).min(255);
    }
}

fn gaussian_blur_pixels(pixels: &[u8], width: u32, height: u32, radius: u32) -> Vec<u8> {
    if radius == 0 || pixels.is_empty() {
        return pixels.to_vec();
    }
    let mut temp = vec![0u8; pixels.len()];
    let kernel = compute_kernel(radius);
    for y in 0..height {
        for x in 0..width {
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;
            let mut weight_sum = 0.0f32;
            for k in -(radius as i32)..=(radius as i32) {
                let sx = (x as i32 + k).clamp(0, width as i32 - 1) as u32;
                let idx = ((y * width + sx) * 4) as usize;
                let w = kernel[(k + radius as i32) as usize];
                r += pixels[idx] as f32 * w;
                g += pixels[idx + 1] as f32 * w;
                b += pixels[idx + 2] as f32 * w;
                a += pixels[idx + 3] as f32 * w;
                weight_sum += w;
            }
            let idx = ((y * width + x) * 4) as usize;
            temp[idx] = (r / weight_sum) as u8;
            temp[idx + 1] = (g / weight_sum) as u8;
            temp[idx + 2] = (b / weight_sum) as u8;
            temp[idx + 3] = (a / weight_sum) as u8;
        }
    }
    let mut result = vec![0u8; pixels.len()];
    for y in 0..height {
        for x in 0..width {
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;
            let mut weight_sum = 0.0f32;
            for k in -(radius as i32)..=(radius as i32) {
                let sy = (y as i32 + k).clamp(0, height as i32 - 1) as u32;
                let idx = ((sy * width + x) * 4) as usize;
                let w = kernel[(k + radius as i32) as usize];
                r += temp[idx] as f32 * w;
                g += temp[idx + 1] as f32 * w;
                b += temp[idx + 2] as f32 * w;
                a += temp[idx + 3] as f32 * w;
                weight_sum += w;
            }
            let idx = ((y * width + x) * 4) as usize;
            result[idx] = (r / weight_sum) as u8;
            result[idx + 1] = (g / weight_sum) as u8;
            result[idx + 2] = (b / weight_sum) as u8;
            result[idx + 3] = (a / weight_sum) as u8;
        }
    }
    result
}

/// Bilinear sample in texel coordinates (matches the GPU filtering sampler's
/// ClampToEdge behavior). `fx`/`fy` are texel-space coordinates where an
/// integer value lands on a texel center.
fn bilinear_sample(src: &[u8], width: u32, height: u32, fx: f32, fy: f32, c: usize) -> f32 {
    let x0f = fx.floor();
    let y0f = fy.floor();
    let tx = fx - x0f;
    let ty = fy - y0f;
    let x0 = (x0f as i64).clamp(0, width as i64 - 1) as usize;
    let y0 = (y0f as i64).clamp(0, height as i64 - 1) as usize;
    let x1 = (x0 + 1).min(width as usize - 1);
    let y1 = (y0 + 1).min(height as usize - 1);
    let v = |x: usize, y: usize| src[((y * width as usize + x) * 4) + c] as f32;
    v(x0, y0) * (1.0 - tx) * (1.0 - ty)
        + v(x1, y0) * tx * (1.0 - ty)
        + v(x0, y1) * (1.0 - tx) * ty
        + v(x1, y1) * tx * ty
}

/// The donor's clamp-to-edge bilinear sampler.
///
/// Donor `crates/render/src/image.rs:64-81` (`sample_bilinear_clamped`).
/// The donor puts pixel centres at +0.5, so the sample coordinate is shifted
/// by -0.5 and then CLAMPED to the last texel BEFORE the floor. That is the
/// difference from a plain index clamp: a sample beyond the last texel
/// returns that texel exactly (a GPU clamp-to-edge sampler), instead of
/// interpolating towards it.
///
/// `x` / `y` are in the donor's convention: the centre of pixel 0 is `0.5`.
fn sample_clamped(src: &[u8], w: usize, h: usize, x: f32, y: f32) -> [f32; 4] {
    let fx = (x - 0.5).clamp(0.0, w as f32 - 1.0);
    let fy = (y - 0.5).clamp(0.0, h as f32 - 1.0);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let at = |xx: usize, yy: usize, c: usize| src[(yy * w + xx) * 4 + c] as f32;
    let mut o = [0f32; 4];
    for k in 0..4 {
        let top = at(x0, y0, k) + (at(x1, y0, k) - at(x0, y0, k)) * tx;
        let bot = at(x0, y1, k) + (at(x1, y1, k) - at(x0, y1, k)) * tx;
        o[k] = top + (bot - top) * ty;
    }
    o
}

/// Directional blur - the DONOR's algorithm.
///
/// Donor `crates/render/src/gpufx.rs:303-311` (the parameter maths) plus
/// `crates/render/src/effects.rs:824-847` (`directional_taps`, the sampling):
///
/// ```text
/// let len = f(e, "length", cx) * cx.px_scale * 2.0;
/// let dir = (f(e, "direction", cx) as f64).to_radians();
/// if len < 0.5 { FxOp::DirectionalBlur { dx: 0.0, dy: 0.0, steps: 0 } }
/// else {
///     let steps = (len.ceil() as usize).clamp(2, 64) as u32;
///     FxOp::DirectionalBlur { dx: (dir.sin() as f32) * len, dy: (-dir.cos() as f32) * len, steps }
/// }
/// ```
///
/// ```text
/// for s in 0..steps {
///     let t = s as f32 / (steps - 1) as f32 - 0.5;
///     let p = src.sample_bilinear_clamped(x as f32 + 0.5 + dx * t, y as f32 + 0.5 + dy * t);
///     for k in 0..4 { acc[k] += p[k]; }
/// }
/// row[x * 4 + k] = acc[k] / steps as f32;
/// ```
///
/// Host px_scale = 1 (the kernels run at the clip's own raster resolution).
///
/// THREE differences from the previous host implementation, all of them
/// donor-faithfulness fixes:
///
/// 1. **DIRECTION.** The donor's vector is `(sin(dir), -cos(dir))`; the host
///    used `(cos(dir), sin(dir))`. The donor's angle 0 blurs UPWARD (-y);
///    the host's blurred RIGHTWARD (+x). The host was rotated 90 degrees.
/// 2. **WEIGHTS.** The donor averages UNIFORMLY over its taps; the host used
///    triangular weights that faded out towards the ends of the smear.
/// 3. **EDGES.** The donor CLAMPS out-of-range samples to the edge; the host
///    SKIPPED them, so the host's smear faded out at the frame border while
///    the donor's reaches the edge colour.
///
/// The LENGTH was already right: the donor's taps span `t in [-0.5, 0.5]`
/// along a vector of length `length * 2`, so the smear is `length` px on each
/// side of the pixel - the same total span the host produced.
pub fn apply_directional_blur(
    pixels: &mut [u8],
    angle: f32,
    blur_length: f32,
    width: u32,
    height: u32,
) {
    if width == 0 || height == 0 || !blur_length.is_finite() {
        return;
    }
    // Donor: `len = length * px_scale * 2.0`.
    let len = blur_length * 2.0;
    if len < 0.5 {
        return;
    }
    let rad = angle * std::f32::consts::PI / 180.0;
    // Donor: `dx = sin(dir) * len`, `dy = -cos(dir) * len`.
    let dx = rad.sin() * len;
    let dy = -rad.cos() * len;
    // Donor: `steps = (len.ceil() as usize).clamp(2, 64)`.
    let steps = (len.ceil() as usize).clamp(2, 64);

    let original = pixels.to_vec();
    let w = width as usize;
    let h = height as usize;
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0f32; 4];
            for s in 0..steps {
                let t = s as f32 / (steps - 1) as f32 - 0.5;
                let p = sample_clamped(
                    &original,
                    w,
                    h,
                    x as f32 + 0.5 + dx * t,
                    y as f32 + 0.5 + dy * t,
                );
                for c in 0..4 {
                    acc[c] += p[c];
                }
            }
            let idx = (y * w + x) * 4;
            for c in 0..4 {
                pixels[idx + c] = (acc[c] / steps as f32 + 0.5) as u8;
            }
        }
    }
}

/// Unsharp mask, identical to the preview's applyUnsharpMask: Gaussian edge
/// extraction (sigma = radius, 1-texel taps, edge-clamped), threshold against
/// the max-channel difference normalized to 0..1, amount scale 0..5.
pub fn apply_unsharp_mask(
    pixels: &mut [u8],
    amount: f32,
    radius: f32,
    threshold: f32,
    width: u32,
    height: u32,
) {
    if amount <= 0.0 || radius <= 0.0 {
        return;
    }
    let original = pixels.to_vec();
    let sigma = radius.max(0.1);
    let kernel_size = (sigma * 3.0).ceil().clamp(1.0, 16.0) as i64;
    let w = width as i64;
    let h = height as i64;
    // The 2D Gaussian `exp(-(kx²+ky²)/(2σ²))` is SEPARABLE: it factors into
    // two 1D passes. The old nested 2D loop cost O(w*h*(2k+1)²) — about a
    // BILLION taps per 720p frame at the clamped k=16 — so one frame at the
    // UI's allowed radius took over 100 s and stalled export. Two 1D passes
    // cost O(w*h*(2k+1)) and produce the same edge-clamped blur.
    let mut weights = Vec::with_capacity((2 * kernel_size + 1) as usize);
    let mut wsum = 0.0f32;
    for k in -kernel_size..=kernel_size {
        let weight = (-(k * k) as f32 / (2.0 * sigma * sigma)).exp();
        weights.push(weight);
        wsum += weight;
    }
    let inv_wsum = 1.0 / wsum.max(0.001);
    for weight in &mut weights {
        *weight *= inv_wsum;
    }
    // Horizontal pass: source pixels -> temporary float plane.
    let mut tmp = vec![0.0f32; (width as usize * height as usize) * 3];
    for y in 0..h {
        for x in 0..w {
            let base = ((y * w + x) * 3) as usize;
            for c in 0..3i64 {
                let mut acc = 0.0f32;
                for (ki, weight) in weights.iter().enumerate() {
                    let sx = (x + ki as i64 - kernel_size).clamp(0, w - 1);
                    acc += original[((y * w + sx) * 4 + c) as usize] as f32 * weight;
                }
                tmp[base + c as usize] = acc;
            }
        }
    }
    // Vertical pass: temporary plane -> blurred float plane.
    let mut blurred = vec![0.0f32; (width as usize * height as usize) * 3];
    for y in 0..h {
        for x in 0..w {
            let base = ((y * w + x) * 3) as usize;
            for c in 0..3i64 {
                let mut acc = 0.0f32;
                for (ki, weight) in weights.iter().enumerate() {
                    let sy = (y + ki as i64 - kernel_size).clamp(0, h - 1);
                    acc += tmp[((sy * w + x) * 3 + c) as usize] * weight;
                }
                blurred[base + c as usize] = acc;
            }
        }
    }
    // Output = original + (original - blurred) * amount * thresholdMask.
    let threshold_norm = threshold / 255.0;
    for y in 0..height as i64 {
        for x in 0..width as i64 {
            let idx = ((y * width as i64 + x) * 4) as usize;
            let bbase = ((y * width as i64 + x) * 3) as usize;
            for c in 0..3 {
                let o = original[idx + c] as f32;
                let edge = o - blurred[bbase + c];
                let max_diff = edge.abs();
                // Preview: thresholdMask = step(threshold, max-channel |diff|).
                let mask = if threshold_norm <= max_diff { 1.0 } else { 0.0 };
                pixels[idx + c] = (o + edge * amount * mask).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Camera blur, identical to the preview's applyCameraBlur: radial disc blur
/// from center with linear falloff, radius = blurPercent * 0.1. True-PSF
/// kernel: the 13x13 tap lattice is spaced radius/6 texels apart so it tiles
/// the disc contiguously (the old lattice spaced taps `radius` texels apart
/// while weighting by tap index -> net/grid artifact at full resolution);
/// weights come from the ACTUAL texel distance. Bilinear taps, edge-clamped.
pub fn apply_camera_blur(pixels: &mut [u8], width: u32, height: u32, blur_percent: f32) {
    let radius = blur_percent * 0.1;
    if radius < 0.001 {
        return;
    }
    let spacing = radius / 6.0;
    let original = pixels.to_vec();
    for y in 0..height as i64 {
        for x in 0..width as i64 {
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0f32;
            let mut ky = -6i64;
            while ky <= 6 {
                let mut kx = -6i64;
                while kx <= 6 {
                    let ox = kx as f32 * spacing;
                    let oy = ky as f32 * spacing;
                    let dist = (ox * ox + oy * oy).sqrt();
                    if dist > radius {
                        kx += 1;
                        continue;
                    }
                    let w = 1.0 - dist / radius.max(0.001);
                    let fx = x as f32 + ox;
                    let fy = y as f32 + oy;
                    // Alpha averages too: text/overlay textures carry their
                    // edges in alpha (CSS parity).
                    for c in 0..4 {
                        acc[c] += bilinear_sample(&original, width, height, fx, fy, c) * w;
                    }
                    wsum += w;
                    kx += 1;
                }
                ky += 1;
            }
            let idx = ((y * width as i64 + x) * 4) as usize;
            let inv = 1.0 / wsum.max(0.001);
            for c in 0..4 {
                pixels[idx + c] = (acc[c] * inv).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Gaussian blur, identical to the preview's applyGaussianBlur:
/// sigma = max(0.5, radius*0.15), true-PSF kernel — weights from the tap's
/// ACTUAL texel distance (d = |offset|*spacing), spacing = max(0.5, sigma/2)
/// keeps >= 2 taps per sigma (the old index-weighted lattice spaced taps
/// sigma texels apart -> moire/net at full resolution), span ±3*sigma,
/// `dimensions` (0=both, 1=horizontal, 2=vertical) and `repeat_edge`
/// (clamp vs skip out-of-bounds).
pub fn apply_gaussian_blur_ex(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    radius: f32,
    dimensions: f32,
    repeat_edge: bool,
) {
    if radius < 0.001 {
        return;
    }
    let sigma = (radius * 0.15).max(0.5);
    let spacing = (sigma * 0.5).max(0.5);
    let taps = ((sigma * 3.0 / spacing).ceil() as i64).clamp(1, 15);
    let horizontal_only = dimensions > 0.5 && dimensions < 1.5;
    let vertical_only = dimensions > 1.5;
    let original = pixels.to_vec();
    for y in 0..height as i64 {
        for x in 0..width as i64 {
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0f32;
            let mut ky = -taps;
            while ky <= taps {
                if horizontal_only && ky != 0 {
                    ky += 1;
                    continue;
                }
                let mut kx = -taps;
                while kx <= taps {
                    if vertical_only && kx != 0 {
                        kx += 1;
                        continue;
                    }
                    let d2 = ((kx * kx + ky * ky) as f32) * spacing * spacing;
                    let w = (-d2 / (2.0 * sigma * sigma)).exp();
                    let fx = x as f32 + kx as f32 * spacing;
                    let fy = y as f32 + ky as f32 * spacing;
                    let in_bounds = fx >= 0.0
                        && fx <= (width - 1) as f32
                        && fy >= 0.0
                        && fy <= (height - 1) as f32;
                    let take = if repeat_edge { true } else { in_bounds };
                    if take {
                        // Alpha averages too: text/overlay textures carry
                        // their edges in alpha (CSS parity).
                        for c in 0..4 {
                            acc[c] += bilinear_sample(&original, width, height, fx, fy, c) * w;
                        }
                        wsum += w;
                    }
                    kx += 1;
                }
                ky += 1;
            }
            let idx = ((y * width as i64 + x) * 4) as usize;
            let inv = 1.0 / wsum.max(0.001);
            for c in 0..4 {
                pixels[idx + c] = (acc[c] * inv).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

pub fn apply_reduce_interlace_flicker(pixels: &mut [u8], softness: f32, width: u32, height: u32) {
    if softness <= 0.0 {
        return;
    }
    let radius = (softness * 2.0) as u32;
    let blurred = gaussian_blur_pixels(pixels, width, height, radius);
    for i in 0..pixels.len() {
        pixels[i] = (pixels[i] as f32 * 0.7 + blurred[i] as f32 * 0.3) as u8;
    }
}

#[cfg(test)]
mod unsharp_tests {
    use super::apply_unsharp_mask;

    #[test]
    fn separable_kernel_leaves_a_uniform_frame_unchanged() {
        let mut px = vec![100u8; 64 * 64 * 4];
        apply_unsharp_mask(&mut px, 1.0, 12.0, 0.0, 64, 64);
        assert!(px.iter().all(|v| *v == 100), "flat area must not be altered");
    }

    #[test]
    fn separable_kernel_sharpen_an_edge() {
        let w = 64usize;
        let h = 64usize;
        let mut px = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in w / 2..w {
                let o = (y * w + x) * 4;
                px[o] = 200;
                px[o + 1] = 200;
                px[o + 2] = 200;
                px[o + 3] = 255;
            }
        }
        apply_unsharp_mask(&mut px, 1.0, 4.0, 0.0, w as u32, h as u32);
        let edge_changed = (0..h).any(|y| px[(y * w + w / 2) * 4] != 200);
        let far_flat = px[0] == 0;
        assert!(edge_changed && far_flat, "only the edge may change");
    }
}

#[cfg(test)]
mod directional_tests {
    use super::apply_directional_blur;

    /// A small bright SQUARE in the middle of a dark frame, so the smear's
    /// axis is directly measurable.
    fn block(w: usize, h: usize) -> Vec<u8> {
        let mut px = vec![0u8; w * h * 4];
        for y in (h / 2 - 1)..(h / 2 + 2) {
            for x in (w / 2 - 1)..(w / 2 + 2) {
                let o = (y * w + x) * 4;
                px[o] = 255;
                px[o + 1] = 255;
                px[o + 2] = 255;
                px[o + 3] = 255;
            }
        }
        px
    }

    fn lit_rows(px: &[u8], w: usize, h: usize) -> usize {
        (0..h)
            .filter(|&y| (0..w).any(|x| px[(y * w + x) * 4] > 8))
            .count()
    }

    fn lit_cols(px: &[u8], w: usize, h: usize) -> usize {
        (0..w)
            .filter(|&x| (0..h).any(|y| px[(y * w + x) * 4] > 8))
            .count()
    }

    /// THE DIRECTION FIX: the donor's vector is `(sin(dir), -cos(dir))`, so
    /// angle 0 smears VERTICALLY (up/down). The host used `(cos, sin)`, so
    /// angle 0 smeared HORIZONTALLY - a 90 degree error.
    #[test]
    fn angle_zero_smears_vertically_like_the_donor() {
        let (w, h) = (31usize, 31usize);
        let src = block(w, h);
        let mut out = src.clone();
        apply_directional_blur(&mut out, 0.0, 10.0, w as u32, h as u32);
        assert!(
            lit_rows(&out, w, h) > lit_cols(&out, w, h),
            "angle 0 must smear vertically (donor dx=sin, dy=-cos): {} rows vs {} cols",
            lit_rows(&out, w, h),
            lit_cols(&out, w, h)
        );
    }

    #[test]
    fn angle_ninety_smears_horizontally_like_the_donor() {
        let (w, h) = (31usize, 31usize);
        let src = block(w, h);
        let mut out = src.clone();
        apply_directional_blur(&mut out, 90.0, 10.0, w as u32, h as u32);
        assert!(
            lit_cols(&out, w, h) > lit_rows(&out, w, h),
            "angle 90 must smear horizontally: {} cols vs {} rows",
            lit_cols(&out, w, h),
            lit_rows(&out, w, h)
        );
    }

    /// A zero length is a no-op in the donor (`len < 0.5`).
    #[test]
    fn a_zero_length_is_a_no_op() {
        let (w, h) = (16usize, 16usize);
        let src = block(w, h);
        let mut out = src.clone();
        apply_directional_blur(&mut out, 45.0, 0.0, w as u32, h as u32);
        assert_eq!(out, src);
    }
}

#[cfg(test)]
mod levels_tests {
    use super::apply_levels;

    /// The GPU shader's mathematical contract (executor/effects/shader.rs
    /// "levels" arm), restated independently: normalized base clamped at 0
    /// before pow, output remapped, final clamp 0..1. Params are given in
    /// the shared 0..255 / gamma form both paths receive.
    fn gpu_reference(c: u8, ib: f32, iw: f32, gamma: f32, ob: f32, ow: f32) -> f32 {
        let ib = ib / 255.0;
        let iw = iw / 255.0;
        let range = (iw - ib).max(0.0001);
        let ob = ob / 255.0;
        let ow = ow / 255.0;
        let gamma_inv = 1.0 / gamma.max(0.0001);
        let base = ((c as f32 / 255.0) - ib) / range;
        (base.max(0.0).powf(gamma_inv) * (ow - ob) + ob).clamp(0.0, 1.0) * 255.0
    }

    fn run_pixel(px: [u8; 4], ib: f32, iw: f32, gamma: f32, ob: f32, ow: f32) -> [u8; 4] {
        let mut buf = px;
        apply_levels(&mut buf, ib, iw, gamma, ob, ow);
        buf
    }

    fn assert_close(out: u8, expected: f32, what: &str) {
        let diff = (out as f32 - expected).abs();
        assert!(diff <= 1.0, "{what}: cpu={out} gpu={expected:.2} diff={diff:.2} exceeds u8 truncation tolerance");
    }

    #[test]
    fn negative_base_with_fractional_gamma_lands_on_output_black_f07() {
        // ib=51 (0.2), channel 0 → normalized base −1/3. GPU clamps base to
        // 0 → pow(0, 1/2.2) = 0 → output = outputBlack (51). Pre-fix CPU
        // produced NaN → 0.
        let out = run_pixel([0, 25, 50, 200], 51.0, 204.0, 2.2, 51.0, 204.0);
        for &ch in &out[..3] {
            assert_eq!(ch, 51, "below-black input must map to output black, not 0");
        }
        assert_eq!(out[3], 200, "alpha preserved");
    }

    #[test]
    fn zero_base_at_input_black_maps_to_output_black() {
        let out = run_pixel([51, 51, 51, 255], 51.0, 204.0, 0.5, 30.0, 220.0);
        for &ch in &out[..3] {
            assert_close(ch, gpu_reference(51, 51.0, 204.0, 0.5, 30.0, 220.0), "zero base");
            assert_eq!(ch, 30, "pow(0, positive) = 0 → output black exactly");
        }
    }

    #[test]
    fn positive_and_above_white_inputs_match_gpu_contract() {
        for &gamma in &[0.5f32, 1.0, 2.2, 4.0] {
            for &c in &[128u8, 204, 255] {
                let out = run_pixel([c, c, c, 77], 51.0, 204.0, gamma, 51.0, 204.0);
                let expected = gpu_reference(c, 51.0, 204.0, gamma, 51.0, 204.0);
                for &ch in &out[..3] {
                    assert_close(ch, expected, &format!("c={c} gamma={gamma}"));
                }
                assert_eq!(out[3], 77, "alpha preserved");
            }
        }
    }

    #[test]
    fn input_white_point_maps_to_output_white() {
        let out = run_pixel([204, 204, 204, 255], 51.0, 204.0, 2.2, 30.0, 220.0);
        for &ch in &out[..3] {
            assert_eq!(ch, 220, "normalized 1.0 → pow = 1 → output white");
        }
    }

    #[test]
    fn identity_levels_are_a_no_op_at_any_gamma() {
        for &gamma in &[0.5f32, 1.0, 2.2] {
            let out = run_pixel([0, 128, 255, 90], 0.0, 255.0, gamma, 0.0, 255.0);
            assert_eq!(out[3], 90);
            assert_eq!(out[0], 0);
            assert_eq!(out[2], 255);
            assert_close(out[1], gpu_reference(128, 0.0, 255.0, gamma, 0.0, 255.0), "identity mid");
        }
    }

    #[test]
    fn full_byte_sweep_matches_gpu_contract_for_representative_params_f07() {
        // Every input byte × representative (gamma, black point) combos —
        // pins CPU==GPU-math including below-black negatives with ob > 0,
        // where the pre-fix NaN→0 divergence lived.
        for &(gamma, ib) in &[(0.5f32, 51.0f32), (1.0, 51.0), (2.2, 51.0), (4.0, 128.0), (2.2, 0.0)] {
            let mut buf: Vec<u8> = (0u16..=255).flat_map(|c| [c as u8, c as u8, c as u8, 123]).collect();
            apply_levels(&mut buf, ib, 204.0, gamma, 51.0, 220.0);
            for c in 0u16..=255 {
                let expected = gpu_reference(c as u8, ib, 204.0, gamma, 51.0, 220.0);
                let got = buf[(c as usize) * 4] as f32;
                assert!(
                    (got - expected).abs() <= 1.0,
                    "c={c} gamma={gamma} ib={ib}: cpu={got} gpu={expected:.2}"
                );
                assert_eq!(buf[(c as usize) * 4 + 3], 123, "alpha preserved");
            }
        }
    }
}
