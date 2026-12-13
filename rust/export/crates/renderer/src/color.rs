use crate::*;

/// HUE blend: rotate the hue of `src` by `angle` (radians),
/// then use the result as the blend color. Matches the WGSL
/// `hue_rotate()` shader helper.
pub fn hue_rotate(r: f64, g: f64, b: f64, angle: f64) -> (f64, f64, f64) {
    let cos_a = angle.cos();
    let sin_a = angle.sin();
    let lum = [0.213_f64, 0.715, 0.072];
    let t = [
        lum[0] + cos_a * (1.0 - lum[0]) + sin_a * (-lum[0]),
        lum[1] + cos_a * (-lum[1]) + sin_a * (-lum[1]),
        lum[2] + cos_a * (-lum[2]) + sin_a * (1.0 - lum[2]),
    ];
    let t2 = [
        lum[0] + cos_a * (-lum[0]) + sin_a * 0.143,
        lum[1] + cos_a * (1.0 - lum[1]) + sin_a * 0.140,
        lum[2] + cos_a * (-lum[2]) + sin_a * (-0.283),
    ];
    let t3 = [
        lum[0] + cos_a * (-lum[0]) + sin_a * (-(1.0 - lum[0])),
        lum[1] + cos_a * (-lum[1]) + sin_a * lum[1],
        lum[2] + cos_a * (1.0 - lum[2]) + sin_a * lum[2],
    ];
    (
        r * t[0] + g * t[1] + b * t[2],
        r * t2[0] + g * t2[1] + b * t2[2],
        r * t3[0] + g * t3[1] + b * t3[2],
    )
}

/// SATURATION blend: scale the saturation of `src` by `factor`.
/// Matches the WGSL `adjust_saturation()` shader helper.
pub fn adjust_saturation(r: f64, g: f64, b: f64, factor: f64) -> (f64, f64, f64) {
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    (
        lum + factor * (r - lum),
        lum + factor * (g - lum),
        lum + factor * (b - lum),
    )
}

/// COLOR blend: shift the color of `src` toward the hue/saturation
/// of `src` by `factor`. Matches the WGSL `adjust_color()` shader helper.
pub fn adjust_color(r: f64, g: f64, b: f64, factor: f64) -> (f64, f64, f64) {
    let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    (
        lum + factor * (r - lum),
        lum + factor * (g - lum),
        lum + factor * (b - lum),
    )
}

/// W3C non-separable blend helpers (Hue/Saturation/Color/Luminosity).
/// Lum = 0.3 R + 0.59 G + 0.11 B per compositing spec.
#[inline]
pub(crate) fn w3c_lum(r: f64, g: f64, b: f64) -> f64 {
    0.3 * r + 0.59 * g + 0.11 * b
}
#[inline]
pub(crate) fn w3c_sat(r: f64, g: f64, b: f64) -> f64 {
    r.max(g).max(b) - r.min(g).min(b)
}
pub(crate) fn w3c_clip_color(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let l = w3c_lum(r, g, b);
    let n = r.min(g).min(b);
    let x = r.max(g).max(b);
    let (mut rr, mut gg, mut bb) = (r, g, b);
    if n < 0.0 {
        rr = l + ((rr - l) * l) / (l - n);
        gg = l + ((gg - l) * l) / (l - n);
        bb = l + ((bb - l) * l) / (l - n);
    }
    if x > 1.0 {
        rr = l + ((rr - l) * (1.0 - l)) / (x - l);
        gg = l + ((gg - l) * (1.0 - l)) / (x - l);
        bb = l + ((bb - l) * (1.0 - l)) / (x - l);
    }
    (rr, gg, bb)
}
pub(crate) fn w3c_set_sat(c: (f64, f64, f64), s: f64) -> (f64, f64, f64) {
    let (r, g, b) = c;
    let cmin = r.min(g).min(b);
    let cmax = r.max(g).max(b);
    if cmax > cmin {
        (
            (r - cmin) * s / (cmax - cmin),
            (g - cmin) * s / (cmax - cmin),
            (b - cmin) * s / (cmax - cmin),
        )
    } else {
        (0.0, 0.0, 0.0)
    }
}
pub(crate) fn w3c_set_lum(c: (f64, f64, f64), l: f64) -> (f64, f64, f64) {
    let (r, g, b) = c;
    let d = l - w3c_lum(r, g, b);
    w3c_clip_color(r + d, g + d, b + d)
}

pub(crate) fn blend_channel(
    src: f64,
    dst: f64,
    src_rgb: (f64, f64, f64),
    dst_rgb: (f64, f64, f64),
    mode: BlendMode,
    _blend_param: f64,
) -> (f64, f64, f64) {
    match mode {
        BlendMode::Normal => (src, src, src),
        BlendMode::Dissolve => (src, src, src), // handled per-pixel in composite site via hash/opacity
        BlendMode::Multiply => (src * dst, src * dst, src * dst),
        BlendMode::Screen => (
            1.0 - (1.0 - src) * (1.0 - dst),
            1.0 - (1.0 - src) * (1.0 - dst),
            1.0 - (1.0 - src) * (1.0 - dst),
        ),
        BlendMode::Overlay => {
            let r = if dst < 0.5 {
                2.0 * src * dst
            } else {
                1.0 - 2.0 * (1.0 - src) * (1.0 - dst)
            };
            (r, r, r)
        }
        BlendMode::Darken => (src.min(dst), src.min(dst), src.min(dst)),
        BlendMode::Lighten => (src.max(dst), src.max(dst), src.max(dst)),
        BlendMode::ColorDodge => {
            let r = if src >= 1.0 {
                1.0
            } else {
                (dst / (1.0 - src)).min(1.0)
            };
            (r, r, r)
        }
        BlendMode::ColorBurn => {
            let r = if src <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - dst) / src).min(1.0)
            };
            (r, r, r)
        }
        BlendMode::HardLight => {
            let r = if src < 0.5 {
                2.0 * src * dst
            } else {
                1.0 - 2.0 * (1.0 - src) * (1.0 - dst)
            };
            (r, r, r)
        }
        BlendMode::SoftLight => {
            let r = if src < 0.5 {
                dst - (1.0 - 2.0 * src) * dst * (1.0 - dst)
            } else {
                let d = if dst < 0.25 {
                    ((16.0 * dst - 12.0) * dst + 4.0) * dst
                } else {
                    dst.sqrt()
                };
                dst + (2.0 * src - 1.0) * (d - dst)
            };
            (r, r, r)
        }
        BlendMode::Difference => ((src - dst).abs(), (src - dst).abs(), (src - dst).abs()),
        BlendMode::Exclusion => (
            src + dst - 2.0 * src * dst,
            src + dst - 2.0 * src * dst,
            src + dst - 2.0 * src * dst,
        ),
        BlendMode::Hue => {
            // W3C non-separable: Hue of source, Sat+Lum of backdrop
            let sat_b = w3c_sat(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            let lum_b = w3c_lum(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            let tmp = w3c_set_sat((src_rgb.0, src_rgb.1, src_rgb.2), sat_b);
            w3c_set_lum(tmp, lum_b)
        }
        BlendMode::Saturation => {
            let sat_s = w3c_sat(src_rgb.0, src_rgb.1, src_rgb.2);
            let lum_b = w3c_lum(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            let tmp = w3c_set_sat((dst_rgb.0, dst_rgb.1, dst_rgb.2), sat_s);
            w3c_set_lum(tmp, lum_b)
        }
        BlendMode::Color => {
            let lum_b = w3c_lum(dst_rgb.0, dst_rgb.1, dst_rgb.2);
            w3c_set_lum((src_rgb.0, src_rgb.1, src_rgb.2), lum_b)
        }
        BlendMode::Luminosity => {
            let lum_s = w3c_lum(src_rgb.0, src_rgb.1, src_rgb.2);
            w3c_set_lum((dst_rgb.0, dst_rgb.1, dst_rgb.2), lum_s)
        }
        // ── Premiere 27 extensions (linear-light, consistent with pipeline) ──
        BlendMode::LinearBurn => {
            let r = (dst + src - 1.0).max(0.0);
            (r, r, r)
        }
        BlendMode::DarkerColor => {
            let s_sum = src_rgb.0 + src_rgb.1 + src_rgb.2;
            let d_sum = dst_rgb.0 + dst_rgb.1 + dst_rgb.2;
            if d_sum < s_sum {
                dst_rgb
            } else if s_sum < d_sum {
                src_rgb
            } else {
                dst_rgb
            }
        }
        BlendMode::LinearDodge => {
            let r = (dst + src).min(1.0);
            (r, r, r)
        }
        BlendMode::LighterColor => {
            let s_sum = src_rgb.0 + src_rgb.1 + src_rgb.2;
            let d_sum = dst_rgb.0 + dst_rgb.1 + dst_rgb.2;
            if d_sum > s_sum {
                dst_rgb
            } else if s_sum > d_sum {
                src_rgb
            } else {
                dst_rgb
            }
        }
        BlendMode::VividLight => {
            let r = if src <= 0.5 {
                if src <= 1e-6 {
                    0.0
                } else {
                    1.0 - ((1.0 - dst) / (2.0 * src)).min(1.0)
                }
            } else {
                if src >= 1.0 - 1e-6 {
                    1.0
                } else {
                    (dst / (2.0 * (1.0 - src))).min(1.0)
                }
            };
            (r, r, r)
        }
        BlendMode::LinearLight => {
            let r = (dst + 2.0 * src - 1.0).clamp(0.0, 1.0);
            (r, r, r)
        }
        BlendMode::PinLight => {
            let r = if src <= 0.5 {
                dst.min(2.0 * src)
            } else {
                dst.max(2.0 * src - 1.0)
            };
            (r, r, r)
        }
        BlendMode::HardMix => {
            let r = if dst + src >= 1.0 { 1.0 } else { 0.0 };
            (r, r, r)
        }
        BlendMode::Subtract => {
            let r = (dst - src).max(0.0);
            (r, r, r)
        }
        BlendMode::Divide => {
            let r = if src.abs() < 1e-6 {
                1.0
            } else {
                (dst / src).min(1.0).max(0.0)
            };
            (r, r, r)
        }
    }
}

pub(crate) fn composite_blend(
    dst_r: f64,
    dst_g: f64,
    dst_b: f64,
    dst_a: f64,
    src_r: f64,
    src_g: f64,
    src_b: f64,
    src_a: f64,
    mode: BlendMode,
    blend_param: f64,
) -> (f64, f64, f64, f64) {
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    // F-03 contract: Normal blends in LINEAR light, exactly like every
    // other mode below and like the GPU fs_composite shader (Rgba8UnormSrgb
    // textures auto-decode on sample and re-encode on write). The previous
    // gamma-space Normal special case made semi-transparent Normal layers
    // render differently on CPU (e.g. 50% red over blue = 0.50 encoded)
    // than on GPU/the non-Normal CPU modes (0.7354 encoded). Normal now
    // falls through: blend_channel(Normal) = src, so the generic W3C
    // formula below reduces to linear source-over.

    // For non-Normal modes: convert sRGBâ†’linear, blend in linear, convert back.
    // This matches the GPU shader which receives linear values from Rgba8UnormSrgb sampling.
    let src_lin = (
        srgb_to_linear(src_r),
        srgb_to_linear(src_g),
        srgb_to_linear(src_b),
    );
    let dst_lin = (
        srgb_to_linear(dst_r),
        srgb_to_linear(dst_g),
        srgb_to_linear(dst_b),
    );

    // Per-channel blend, matching the GPU shader (blend_channel per r/g/b).
    // For per-channel modes (1-11) the scalar src/dst drives each channel;
    // for HSL modes (12-15) the full rgb tuples drive the result and we pick
    // the matching component.
    let (blend_r, _, _) = blend_channel(src_lin.0, dst_lin.0, src_lin, dst_lin, mode, blend_param);
    let (_, blend_g, _) = blend_channel(src_lin.1, dst_lin.1, src_lin, dst_lin, mode, blend_param);
    let (_, _, blend_b) = blend_channel(src_lin.2, dst_lin.2, src_lin, dst_lin, mode, blend_param);

    let out_lin_r = (blend_r * src_a * dst_a
        + src_lin.0 * src_a * (1.0 - dst_a)
        + dst_lin.0 * dst_a * (1.0 - src_a))
        / out_a;
    let out_lin_g = (blend_g * src_a * dst_a
        + src_lin.1 * src_a * (1.0 - dst_a)
        + dst_lin.1 * dst_a * (1.0 - src_a))
        / out_a;
    let out_lin_b = (blend_b * src_a * dst_a
        + src_lin.2 * src_a * (1.0 - dst_a)
        + dst_lin.2 * dst_a * (1.0 - src_a))
        / out_a;

    // Convert linearâ†’sRGB for output (matches wgpu auto-conversion on Rgba8UnormSrgb write)
    (
        linear_to_srgb(out_lin_r),
        linear_to_srgb(out_lin_g),
        linear_to_srgb(out_lin_b),
        out_a,
    )
}

/// Hard-edge rounded-rect containment test in rect-local pixel coordinates.
/// Mirrors the `Mask` rounded-rect geometry so shapes and masks share the same
/// corner semantics.
pub(crate) fn pixel_in_rounded_rect(px: f64, py: f64, w: f64, h: f64, radius_px: f64) -> bool {
    let hw = w / 2.0;
    let hh = h / 2.0;
    let r = (radius_px / hw.min(hh)).clamp(0.0, 1.0);
    if r <= 0.0 {
        return px >= 0.0 && px <= w && py >= 0.0 && py <= h;
    }
    let ax = ((px - hw) / hw).abs();
    let ay = ((py - hh) / hh).abs();
    if ax <= 1.0 - r && ay <= 1.0 - r {
        return true;
    }
    if ax > 1.0 || ay > 1.0 {
        return false;
    }
    let dx = ax - (1.0 - r);
    let dy = ay - (1.0 - r);
    dx * dx + dy * dy <= r * r
}

pub(crate) fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Precomputed sRGB→linear decode for every 8-bit channel value.
///
/// `SRGB_TO_LINEAR_LUT[b] == srgb_to_linear(b as f64 / 255.0)` bit-for-bit:
/// the table is built by that same pure function over the same input
/// expression, so lookups reproduce the scalar path exactly while avoiding a
/// `powf` per texel fetch. Neighboring destination pixels resample
/// overlapping source texels, so without this table the same 256 conversions
/// are re-evaluated millions of times per frame (12 per pixel in
/// `sample_bilinear`). The reverse direction uses `LINEAR_TO_SRGB_LUT`
/// below; its inputs are interpolated floats, so the table quantizes them
/// (bounded deviation — see its docs), while this forward table is exact.
static SRGB_TO_LINEAR_LUT: std::sync::LazyLock<[f64; 256]> = std::sync::LazyLock::new(|| {
    let mut table = [0.0f64; 256];
    for (b, slot) in table.iter_mut().enumerate() {
        *slot = srgb_to_linear(b as f64 / 255.0);
    }
    table
});

/// Precomputed linear→sRGB encode over 2^16 uniform steps.
///
/// `LINEAR_TO_SRGB_LUT[i] == linear_to_srgb(i as f64 / 65535.0)` bit-for-bit
/// (same construction argument as the forward table). This removes the 3
/// `powf` evaluations per resampled pixel in `sample_bilinear` plus the 3
/// per-pixel encodes on the additive-blend path — the dominant ALU cost in
/// the composite loop (see `measure_linear_to_srgb_cost`).
///
/// Deviation vs the scalar path is input quantization only: at most half a
/// table step (1/131070), i.e. ≤ ~0.03 LSB at the steepest point of the
/// curve. Callers keep their own output rounding (`* 255.0 + 0.5) as u8`
/// vs truncation), so rendered bytes differ from scalar by at most 1 LSB,
/// and only for interpolated values landing within ~0.03 LSB of a rounding
/// boundary. The `linear_to_srgb_lut_*` tests bound this empirically, and
/// the round-trip over all 256 real byte values is asserted separately.
/// Inputs must be finite (all call sites feed clamped or provably
/// nonnegative interpolations); values outside [0, 1] are clamped.
static LINEAR_TO_SRGB_LUT: std::sync::LazyLock<Box<[f64; 65536]>> =
    std::sync::LazyLock::new(|| {
        // Boxed throughout: a 512 KiB array value would overflow debug/test
        // stacks both as an initializer temporary and as a return value.
        let mut table = Box::new([0.0f64; 65536]);
        for (i, slot) in table.iter_mut().enumerate() {
            *slot = linear_to_srgb(i as f64 / 65535.0);
        }
        table
    });

#[inline]
pub(crate) fn linear_to_srgb_lut(c: f64) -> f64 {
    // Linear branch is exact and `powf`-free — keep it scalar.
    if c <= 0.0031308 {
        return c * 12.92;
    }
    let clamped = c.clamp(0.0, 1.0);
    LINEAR_TO_SRGB_LUT[(clamped * 65535.0 + 0.5) as usize]
}

#[inline]
pub(crate) fn srgb_byte_to_linear(b: u8) -> f64 {
    SRGB_TO_LINEAR_LUT[b as usize]
}

pub(crate) fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Dissolve hash: deterministic per-pixel 0..1 based on canvas coords + clip seed.
/// Integer hash (same as WGSL) so CPU/GPU agree. Seed is 0..1 from evaluator.
pub(crate) fn dissolve_hash(x: i64, y: i64, seed: f64) -> f64 {
    let su = (seed * 1000000.0) as u32;
    let mut h: u32 = (x as u32)
        .wrapping_mul(374761393)
        .wrapping_add((y as u32).wrapping_mul(668265263))
        .wrapping_add(su.wrapping_mul(1274126177));
    h ^= h >> 13;
    h = h.wrapping_mul(1274126177);
    h ^= h >> 16;
    ((h & 0x00FFFFFF) as f64) / 16777215.0
}

// â•â•â• CSS-FX family (distort + Octavius looks) â•â•â•
// One canonical stage chain shared by every effect in the family, executed in
// the SAME order as the GPU generic shader and reproducing the browser's CSS
// buildFilter semantics:
//   geometry remap â†’ corner-radius alpha â†’ mosaic â†’ blur â†’ color â†’ vignette
//   â†’ ring â†’ opacity.
// Stages are skipped when their parameter is at identity.

/// Inverse-map geometry resample: output(x,y) = source(Tâ»Â¹(x,y)) with bilinear
/// sampling. Forward transform is scaleÂ·flip about center + rotate + translate,
/// matching the CSS `transform` style these effects emit.
pub(crate) fn css_geom_remap(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    scale: f32,
    flip_x: bool,
    tx: f32,
    ty: f32,
    rot_deg: f32,
) {
    let (w, h) = (width as i64, height as i64);
    let src = pixels.to_vec();
    let rad = (rot_deg as f64) * std::f64::consts::PI / 180.0;
    let (cos_r, sin_r) = (rad.cos(), rad.sin());
    let sx = if flip_x {
        -(scale as f64)
    } else {
        scale as f64
    };
    let sy = scale as f64;
    // Guard against degenerate scales.
    let sx = if sx.abs() < 1e-6 {
        1e-6 * sx.signum()
    } else {
        sx
    };
    let sy = if sy.abs() < 1e-6 { 1e-6 } else { sy };
    let (cx, cy) = ((w - 1) as f64 / 2.0, (h - 1) as f64 / 2.0);

    let sample = |x: f64, y: f64| -> [u8; 4] {
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let xi = x0 as i64;
        let yi = y0 as i64;
        let px = |xx: i64, yy: i64| -> [f64; 4] {
            let xc = xx.clamp(0, w - 1);
            let yc = yy.clamp(0, h - 1);
            let idx = ((yc * w + xc) * 4) as usize;
            [
                src[idx] as f64,
                src[idx + 1] as f64,
                src[idx + 2] as f64,
                src[idx + 3] as f64,
            ]
        };
        let a = px(xi, yi);
        let b = px(xi + 1, yi);
        let c = px(xi, yi + 1);
        let d = px(xi + 1, yi + 1);
        let mut out = [0u8; 4];
        for k in 0..4 {
            let top = a[k] * (1.0 - fx) + b[k] * fx;
            let bot = c[k] * (1.0 - fx) + d[k] * fx;
            out[k] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
        }
        out
    };

    for y in 0..h {
        for x in 0..w {
            // Output position relative to center; invert the forward transform.
            let ox = x as f64 - cx - tx as f64;
            let oy = y as f64 - cy - ty as f64;
            // Rotate by âˆ’Î¸.
            let rx = ox * cos_r + oy * sin_r;
            let ry = -ox * sin_r + oy * cos_r;
            // Divide by scale.
            let ix = cx + rx / sx;
            let iy = cy + ry / sy;
            let val = sample(ix, iy);
            let idx = ((y * w + x) * 4) as usize;
            pixels[idx..idx + 4].copy_from_slice(&val);
        }
    }
}

/// Rounded-rect alpha mask (CSS `borderRadius` + `overflow:hidden`): pixels
/// outside the rounded rectangle become fully transparent.
pub(crate) fn css_corner_radius_alpha(pixels: &mut [u8], width: u32, height: u32, pct: f32) {
    if pct <= 0.0 {
        return;
    }
    let r_frac = (pct.clamp(0.0, 100.0) / 100.0) as f64;
    let rx = r_frac * width as f64;
    let ry = r_frac * height as f64;
    let (w, h) = (width as f64, height as f64);
    for y in 0..height as usize {
        for x in 0..width as usize {
            // Distance from the nearest corner center (for corners only).
            let dx = if (x as f64) < rx {
                rx - x as f64
            } else if (x as f64) > w - rx {
                x as f64 - (w - rx)
            } else {
                0.0
            };
            let dy = if (y as f64) < ry {
                ry - y as f64
            } else if (y as f64) > h - ry {
                y as f64 - (h - ry)
            } else {
                0.0
            };
            if dx > 0.0 && dy > 0.0 && (dx * dx) / (rx * rx) + (dy * dy) / (ry * ry) > 1.0 {
                let idx = (y * width as usize + x) * 4;
                pixels[idx + 3] = 0;
            }
        }
    }
}

/// Mosaic/pixelation (CSS `image-rendering: pixelated` down/up-scale):
/// nearest-block sampling â€” each block takes its center pixel's value.
pub(crate) fn css_mosaic(pixels: &mut [u8], width: u32, height: u32, block_px: f32) {
    let block = block_px.max(1.0).round() as i64;
    if block <= 1 {
        return;
    }
    let src = pixels.to_vec();
    let (w, h) = (width as i64, height as i64);
    for y in 0..h {
        let by = ((y / block) * block + block / 2).clamp(0, h - 1);
        for x in 0..w {
            let bx = ((x / block) * block + block / 2).clamp(0, w - 1);
            let si = ((by * w + bx) * 4) as usize;
            let di = ((y * w + x) * 4) as usize;
            pixels[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
}

/// Vignette approximation of the CSS `inset 0 0 blur spread black` box shadow:
/// darkening ramps from the vignette midpoint toward the edges.
pub(crate) fn css_vignette(pixels: &mut [u8], width: u32, height: u32, amount: f32, mid: f32) {
    if amount <= 0.0 {
        return;
    }
    let a = amount.clamp(0.0, 1.0) as f64;
    let m = mid.clamp(0.05, 0.95) as f64;
    let (w, h) = (width as f64, height as f64);
    for y in 0..height as usize {
        let ny = y as f64 / h;
        for x in 0..width as usize {
            let nx = x as f64 / w;
            // Normalized distance from center: 0 at center, 1 at edge.
            let dxn = (nx - 0.5).abs() * 2.0;
            let dynn = (ny - 0.5).abs() * 2.0;
            let d = (dxn * dxn + dynn * dynn).sqrt() / std::f64::consts::SQRT_2;
            // Ramp starts at the midpoint radius, saturates at the edge.
            let t = ((d - m) / (1.0 - m)).clamp(0.0, 1.0);
            let mult = 1.0 - a * t;
            if mult >= 1.0 {
                continue;
            }
            let idx = (y * width as usize + x) * 4;
            for c in 0..3 {
                pixels[idx + c] = (pixels[idx + c] as f64 * mult).round() as u8;
            }
        }
    }
}

/// Inner rectangular frame band (CSS `outline` with negative offset): a solid
/// color band of `size_px` inside all four edges composited over the content.
pub(crate) fn css_ring_band(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    size_px: f32,
    color: [f32; 3],
) {
    let s = size_px.round().max(0.0) as i64;
    if s <= 0 {
        return;
    }
    let (w, h) = (width as i64, height as i64);
    for y in 0..h {
        for x in 0..w {
            let dist = x.min(w - 1 - x).min(y.min(h - 1 - y));
            if dist < s {
                let idx = ((y * w + x) * 4) as usize;
                pixels[idx] = color[0].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 1] = color[1].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 2] = color[2].round().clamp(0.0, 255.0) as u8;
                pixels[idx + 3] = 255;
            }
        }
    }
}
