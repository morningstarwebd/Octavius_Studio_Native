//! Lumetri Color — full per-clip CPU pipeline.
//!
//! Port of the preview's per-clip grading shader (gpu-video-wrapper.tsx) and
//! the GPU WGSL arm (executor.rs `lumetri-color`), in the preview's exact
//! section order: temp → tint → exposure → contrast → saturation → RGB curves
//! → hue/sat curves → creative sharpen → color wheels → tonal → creative →
//! HSL secondary → vignette. `lum0` is the luma captured BEFORE grading; the
//! preview uses it for the saturation mixes and all tonal/tint masks.

use ner_evaluation::types::EffectParams;

#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn hue2rgb(mut t: f32, p: f32, q: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 1.0 / 2.0 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

#[inline]
fn hsl2rgb(c: [f32; 3]) -> [f32; 3] {
    if c[1] == 0.0 {
        return [c[2], c[2], c[2]];
    }
    let q = if c[2] < 0.5 {
        c[2] * (1.0 + c[1])
    } else {
        c[2] + c[1] - c[2] * c[1]
    };
    let p = 2.0 * c[2] - q;
    [
        hue2rgb(c[0] + 1.0 / 3.0, p, q),
        hue2rgb(c[0], p, q),
        hue2rgb(c[0] - 1.0 / 3.0, p, q),
    ]
}

#[inline]
fn rgb2hsl(c_in: [f32; 3]) -> [f32; 3] {
    let c = [
        c_in[0].clamp(0.0, 1.0),
        c_in[1].clamp(0.0, 1.0),
        c_in[2].clamp(0.0, 1.0),
    ];
    let max_c = c[0].max(c[1]).max(c[2]);
    let min_c = c[0].min(c[1]).min(c[2]);
    let l = (max_c + min_c) / 2.0;
    let mut h = 0.0f32;
    let mut s = 0.0f32;
    if max_c != min_c {
        let d = max_c - min_c;
        let denom = if l > 0.5 {
            2.0 - max_c - min_c
        } else {
            max_c + min_c
        };
        s = d / denom.max(0.00001);
        if max_c == c[0] {
            h = (c[1] - c[2]) / d + if c[1] < c[2] { 6.0 } else { 0.0 };
        } else if max_c == c[1] {
            h = (c[2] - c[0]) / d + 2.0;
        } else {
            h = (c[0] - c[1]) / d + 4.0;
        }
        h /= 6.0;
    }
    [h, s, l]
}

/// Build a monotone-cubic curve LUT from Octavius's flat (x,y) point store.
/// Anchored at black (0,0) and white (1,1) as the previous linear evaluator
/// was; the adopted Fritsch–Carlson math removes kinks and overshoot.
fn rgb_curve_lut(pts: &[f32], count: usize) -> Vec<f32> {
    // `count` originates in a f64 map and is clamped by `from_browser`, but a
    // manually constructed EffectParams must not be able to index past the
    // 64-float point store.
    let n = count.min(8);
    if n == 0 {
        return Vec::new();
    }
    let mut points = Vec::with_capacity(n + 2);
    points.push([0.0, 0.0]);
    // Canonicalization shared with the WGSL curve (`lc_rgb_curve`): skip
    // endpoint duplicates and near-duplicate x values. Without this the CPU
    // dedups them (inside `curve_lut`) while the GPU kept a zero-width
    // segment, which changed the tangents and diverged by >10 LSB.
    let mut last_x = 0.0f32;
    for i in 0..n {
        let x = pts[i * 2];
        let y = pts[i * 2 + 1];
        if x <= 1e-6 || x >= 1.0 - 1e-6 || (x - last_x).abs() < 1e-6 {
            continue;
        }
        points.push([x, y]);
        last_x = x;
    }
    points.push([1.0, 1.0]);
    ner_color::curve::curve_lut(&points, 1024)
}

/// Hue/sat curve: linear (non-circular) interpolation — port of the preview's
/// interpolateLinearCurve (0..255 UI space, neutral = 128).
fn hs_linear(pts: &[f32], count: usize, input_x: f32) -> f32 {
    if count == 0 {
        return 128.0;
    }
    if count == 1 {
        if input_x < pts[0] {
            return 128.0 + (pts[1] - 128.0) * (input_x / (pts[0] + 0.001));
        }
        return pts[1] + (128.0 - pts[1]) * ((input_x - pts[0]) / (255.0 - pts[0] + 0.001));
    }
    for i in 0..(count - 1) {
        let x0 = pts[i * 2];
        let x1 = pts[i * 2 + 2];
        if input_x >= x0 && input_x <= x1 {
            let denom = (x1 - x0).abs().max(0.001);
            let t = ((input_x - x0) / denom).clamp(0.0, 1.0);
            return pts[i * 2 + 1] + (pts[i * 2 + 3] - pts[i * 2 + 1]) * t;
        }
    }
    if input_x < pts[0] {
        return 128.0;
    }
    if input_x > pts[(count - 1) * 2] {
        return 128.0;
    }
    pts[(count - 1) * 2 + 1].clamp(0.0, 255.0)
}

/// Hue/sat curve: circular (hue wraparound) interpolation — port of the
/// preview's interpolateHueCurveFixed.
fn hs_hue(pts: &[f32], count: usize, input_x: f32) -> f32 {
    if count == 0 {
        return 128.0;
    }
    if count == 1 {
        return pts[1];
    }
    for i in 0..(count - 1) {
        let x0 = pts[i * 2];
        let y0 = pts[i * 2 + 1];
        let x1 = pts[i * 2 + 2];
        let y1 = pts[i * 2 + 3];
        let wrap = x1 < x0 || (x1 - x0).abs() > 200.0;
        if wrap {
            if input_x >= x0 || input_x <= x1 {
                let span = 255.0 - x0 + x1 + 0.001;
                let t = if input_x >= x0 {
                    (input_x - x0) / span
                } else {
                    (input_x + 255.0 - x0) / span
                };
                return y0 + (y1 - y0) * t;
            }
        } else if input_x >= x0 && input_x <= x1 {
            return y0 + (y1 - y0) * ((input_x - x0) / (x1 - x0 + 0.001));
        }
    }
    // Edge blend toward the first/last point near the hue wraparound
    // (preview's 0-10 / 245-255 fixups; unused slots default to neutral 128).
    if input_x < 10.0 {
        let t = (input_x + 10.0) / 10.0;
        return pts[19] + (pts[1] - pts[19]) * t;
    }
    if input_x > 245.0 {
        let t = (input_x - 245.0) / 10.0;
        return pts[19] + (pts[1] - pts[19]) * t;
    }
    // Neutral-outside-range guards — mirror `interpolateHueCurveFixed`
    // (gpu-video-wrapper.tsx:923-925) and the sibling `hs_linear` above. Without
    // these, an input hue outside the control-point span returned the last
    // point's y instead of neutral 128, so hueVsHue/hueVsSat/hueVsLuma shifted
    // colours the frozen TS app leaves untouched.
    if input_x < pts[0] {
        return 128.0;
    }
    if input_x > pts[(count - 1) * 2] {
        return 128.0;
    }
    pts[(count - 1) * 2 + 1].clamp(0.0, 255.0)
}

/// Gaussian hue-selective weight (circular distance, sigma 25) — port of the
/// preview's computeGaussianHueWeight.
fn hue_weight(pts: &[f32], count: usize, pixel_hue: f32) -> f32 {
    if count == 0 {
        return 0.0;
    }
    let two_sigma_sq = 2.0 * 25.0 * 25.0;
    let mut max_w = 0.0f32;
    for i in 0..count {
        let mut d = (pixel_hue - pts[i * 2]).abs();
        d = d.min(255.0 - d);
        let wgt = (-(d * d) / two_sigma_sq).exp();
        max_w = max_w.max(wgt);
    }
    max_w
}

/// HSL key mask — port of the preview's gHSLKeyMask: boundary-feathered
/// hue/sat/luma windows (feather = a percentage of the range width, floor
/// 0.005 in fraction space), hue wraps. Selector ranges in UI units (hue
/// 0..360, sat/luma 0..100) normalized exactly like the preview shader.
///
/// `feather_pct` is the canonical `hslSecondary.refine.feather` control
/// (0..100). It was hard-coded to 2 % here, in the WGSL kernel and in the
/// browser GLSL, so the slider the panel exposes did nothing on the native
/// path. The default of 2 reproduces the retired behaviour exactly.
fn hsl_key_mask(rgb: &[f32; 3], ranges: &[f32; 6], feather_pct: f32) -> f32 {
    let feather = (feather_pct.clamp(0.0, 100.0) / 100.0) as f32;
    let rec_luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let hsl = rgb2hsl(*rgb);
    let pix_h = hsl[0];
    let pix_s = hsl[1];

    let h_mn = ranges[0] / 360.0;
    let h_mx = ranges[1] / 360.0;
    let s_mn = ranges[2] / 100.0;
    let s_mx = ranges[3] / 100.0;
    let l_mn = ranges[4] / 100.0;
    let l_mx = ranges[5] / 100.0;

    let h_width = h_mx - h_mn;
    let h_feather = (h_width * feather).max(0.005);
    let hue_mask = if h_mn > h_mx {
        smoothstep(h_mn - h_feather, h_mn, pix_h)
            .max(1.0 - smoothstep(h_mx, h_mx + h_feather, pix_h))
    } else {
        smoothstep(h_mn - h_feather, h_mn, pix_h)
            * (1.0 - smoothstep(h_mx, h_mx + h_feather, pix_h))
    };
    let s_width = s_mx - s_mn;
    let s_feather = (s_width * feather).max(0.005);
    let sat_mask = smoothstep(s_mn - s_feather, s_mn, pix_s)
        * (1.0 - smoothstep(s_mx, s_mx + s_feather, pix_s));
    let l_width = l_mx - l_mn;
    let l_feather = (l_width * feather).max(0.005);
    let lum_mask = smoothstep(l_mn - l_feather, l_mn, rec_luma)
        * (1.0 - smoothstep(l_mx, l_mx + l_feather, rec_luma));
    hue_mask * sat_mask * lum_mask
}

/// Separable box blur over an f32 plane — exact (2r+1)² average, matching the
/// preview's gHSLCleanedMask window.
fn box_blur_f32(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0.0f32; w * h];
    // Horizontal
    for y in 0..h {
        for x in 0..w {
            let lo = x.saturating_sub(r);
            let hi = (x + r).min(w - 1);
            let mut acc = 0.0f32;
            for xx in lo..=hi {
                acc += src[y * w + xx];
            }
            tmp[y * w + x] = acc / ((hi - lo + 1) as f32);
        }
    }
    // Vertical
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        let lo = y.saturating_sub(r);
        let hi = (y + r).min(h - 1);
        for x in 0..w {
            let mut acc = 0.0f32;
            for yy in lo..=hi {
                acc += tmp[yy * w + x];
            }
            out[y * w + x] = acc / ((hi - lo + 1) as f32);
        }
    }
    out
}

/// Full Lumetri pipeline on an RGBA8 buffer (byte space, alpha untouched).
pub fn apply_lumetri_full(pixels: &mut [u8], width: u32, height: u32, p: &EffectParams) {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || pixels.len() < w * h * 4 {
        return;
    }

    // ── Input LUT (adopted FilmCraft colour science) ──
    // Log footage is converted to display Rec.709 through the donor's
    // InputTransform (per-channel decode table + gamut matrix + BT.2390 tone
    // map + out-of-gamut compression). The transform is built once per frame,
    // never per pixel. Unsupported/legacy wire values are identity, not an
    // approximation of a different camera curve.
    let input_lut = ner_color::builtin::input_lut_color_space(p.lumetri_input_lut as u32).map(|cs| {
        ner_color::InputTransform::new(
            cs,
            ner_color::Range::Limited,
            &ner_color::ColorPipeline::REC709,
            None,
        )
    });

    // ── Tone curves (adopted monotone-cubic math) ──
    // Built once per frame; an empty LUT means the section is inactive.
    let master_curve =
        rgb_curve_lut(&p.lumetri_rgb_curves[..16], p.lumetri_rgb_curve_counts[0] as usize);
    let channel_curves = [
        rgb_curve_lut(&p.lumetri_rgb_curves[16..32], p.lumetri_rgb_curve_counts[1] as usize),
        rgb_curve_lut(&p.lumetri_rgb_curves[32..48], p.lumetri_rgb_curve_counts[2] as usize),
        rgb_curve_lut(&p.lumetri_rgb_curves[48..64], p.lumetri_rgb_curve_counts[3] as usize),
    ];

    // ── Pre-pass: HSL secondary key mask from the ORIGINAL pixels ──
    // (the preview samples the source texture for mask evaluation)
    let hsl_mask: Option<Vec<f32>> = if p.lumetri_hsl_enabled {
        let mut m: Vec<f32> = pixels
            .chunks_exact(4)
            .take(w * h)
            .map(|c| {
                let rgb = [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                ];
                hsl_key_mask(&rgb, &p.lumetri_hsl_ranges, p.lumetri_hsl_feather)
            })
            .collect();
        let total_r = ((p.lumetri_hsl_denoise * 0.25).floor()
            + (p.lumetri_hsl_blur * 0.25).floor())
        .min(25.0);
        if total_r >= 0.5 {
            m = box_blur_f32(&m, w, h, total_r as usize);
        }
        Some(m)
    } else {
        None
    };

    // Original snapshot for the sharpen taps (preview samples the source
    // texture for neighbor pixels while the center uses the running color).
    let original: Vec<u8> = pixels.to_vec();
    let sample = |x: i64, y: i64| -> [f32; 3] {
        let sx = x.clamp(0, width as i64 - 1) as usize;
        let sy = y.clamp(0, height as i64 - 1) as usize;
        let o = (sy * w + sx) * 4;
        [
            original[o] as f32 / 255.0,
            original[o + 1] as f32 / 255.0,
            original[o + 2] as f32 / 255.0,
        ]
    };

    // Hue/sat curve point slices (per-curve 10-point views into the flat array).
    let hs = |ci: usize| -> (&[f32], usize) {
        let count = p.lumetri_hue_sat_counts[ci] as usize;
        (&p.lumetri_hue_sat_curves[ci * 20..ci * 20 + 20], count)
    };

    for py in 0..h {
        for px in 0..w {
            let idx = (py * w + px) * 4;
            let mut r = pixels[idx] as f32 / 255.0;
            let mut g = pixels[idx + 1] as f32 / 255.0;
            let mut b = pixels[idx + 2] as f32 / 255.0;

            // Input LUT: sRGB signal → scene-linear → display Rec.709.
            // This is the donor's `log_to_rec709`, hoisted out of the loop as
            // a precomputed transform.
            if let Some(t) = &input_lut {
                let lin = t.convert([r, g, b]);
                r = ner_color::linear_to_srgb(lin[0].clamp(0.0, 1.0));
                g = ner_color::linear_to_srgb(lin[1].clamp(0.0, 1.0));
                b = ner_color::linear_to_srgb(lin[2].clamp(0.0, 1.0));
            }

            // Luma captured before any correction.
            let lum0 = 0.2126 * r + 0.7152 * g + 0.0722 * b;

            // ── Basic: white balance ──
            if p.lumetri_temperature != 0.0 {
                r = (r + p.lumetri_temperature * 0.0008).clamp(0.0, 1.0);
                b = (b - p.lumetri_temperature * 0.001).clamp(0.0, 1.0);
            }
            if p.lumetri_tint != 0.0 {
                let ts = p.lumetri_tint * 0.0004;
                r = (r - ts).clamp(0.0, 1.0);
                g = (g + ts * 2.0).clamp(0.0, 1.0);
                b = (b - ts).clamp(0.0, 1.0);
            }
            // ── Basic: light ──
            if p.lumetri[0] != 0.0 {
                let f = 1.0 + p.lumetri[0] * 0.05;
                r *= f;
                g *= f;
                b *= f;
            }
            if p.lumetri[1] != 0.0 {
                let cg = 1.0 + p.lumetri[1] * 0.0004;
                r = (r - 0.5) * cg + 0.5;
                g = (g - 0.5) * cg + 0.5;
                b = (b - 0.5) * cg + 0.5;
            }
            // ── Basic: saturation (pre-grading luma) ──
            let sat = p.lumetri[6];
            r = lum0 + (r - lum0) * sat;
            g = lum0 + (g - lum0) * sat;
            b = lum0 + (b - lum0) * sat;

            // ── RGB curves (adopted monotone-cubic; master first, then
            // per-channel — preview order) ──
            let mut rgb = [r, g, b];
            if !master_curve.is_empty() {
                for v in &mut rgb {
                    *v = ner_color::curve::sample_lut(&master_curve, *v);
                }
            }
            for ch in 0..3usize {
                if !channel_curves[ch].is_empty() {
                    rgb[ch] = ner_color::curve::sample_lut(&channel_curves[ch], rgb[ch]);
                }
            }
            r = rgb[0];
            g = rgb[1];
            b = rgb[2];

            // ── Hue/saturation curves ──
            let (hs0, hs1, hs2, hs3, hs4) = (
                p.lumetri_hue_sat_counts[0] as usize,
                p.lumetri_hue_sat_counts[1] as usize,
                p.lumetri_hue_sat_counts[2] as usize,
                p.lumetri_hue_sat_counts[3] as usize,
                p.lumetri_hue_sat_counts[4] as usize,
            );
            if hs0 > 0 || hs1 > 0 || hs2 > 0 || hs3 > 0 || hs4 > 0 {
                let hsl = rgb2hsl([r, g, b]);
                if hsl[2] >= 0.01 {
                    let hue = hsl[0] * 255.0;
                    let mut sat_in = hsl[1];
                    let mut luma_h = hsl[2];
                    let mut hue_out = hsl[0];
                    if hs0 > 0 {
                        let (pts, n) = hs(0);
                        let fh = hs_hue(pts, n, hue);
                        let mut multiplier = (1.0 + (fh - 128.0) / 64.0).clamp(0.0, 3.0);
                        if hue < 30.0 || hue > 225.0 {
                            multiplier = 1.0 + (multiplier - 1.0) * 0.3;
                        }
                        sat_in = (sat_in * multiplier).clamp(0.0, 1.0);
                    }
                    if hs1 > 0 {
                        let (pts, n) = hs(1);
                        let offset = hs_hue(pts, n, hue);
                        let mut hue_shift = (offset - 128.0) / 255.0 * 0.6;
                        if hue < 30.0 || hue > 225.0 {
                            hue_shift *= 0.3;
                        }
                        hue_out = (hue_out + hue_shift + 1.0) % 1.0;
                    }
                    if hs2 > 0 {
                        let (pts, n) = hs(2);
                        let offset = hs_linear(pts, n, hue).clamp(0.0, 255.0);
                        let luma_shift = (offset - 128.0) / 255.0;
                        let hw = hue_weight(pts, n, hue);
                        luma_h = (luma_h + luma_shift * hw).clamp(0.0, 1.0);
                    }
                    if hs3 > 0 {
                        let (pts, n) = hs(3);
                        let fl = hs_linear(pts, n, luma_h * 255.0);
                        let multiplier = (0.5 + fl / 255.0).clamp(0.25, 1.5);
                        sat_in = (sat_in * multiplier).clamp(0.0, 1.0);
                    }
                    if hs4 > 0 {
                        let (pts, n) = hs(4);
                        let fs = hs_linear(pts, n, sat_in * 255.0);
                        let multiplier = (0.5 + fs / 255.0).clamp(0.25, 1.5);
                        sat_in = (sat_in * multiplier).clamp(0.0, 1.0);
                    }
                    let out = hsl2rgb([hue_out, sat_in, luma_h]);
                    r = out[0].clamp(0.0, 1.0);
                    g = out[1].clamp(0.0, 1.0);
                    b = out[2].clamp(0.0, 1.0);
                }
            }

            // ── Creative Look (Octavius-owned, after curves, before the
            // remaining creative controls) ──
            if p.lumetri_creative_look != 0 {
                let looked = ner_color::look::apply_code(
                    p.lumetri_creative_look,
                    p.lumetri_creative_look_intensity,
                    [r, g, b],
                );
                r = looked[0];
                g = looked[1];
                b = looked[2];
            }

            // ── Creative: sharpen (2-texel Laplacian vs ORIGINAL neighbors) ──
            if p.lumetri_sharpen > 0.0 {
                let c = [r, g, b];
                let l = sample(px as i64 - 2, py as i64);
                let rr = sample(px as i64 + 2, py as i64);
                let t = sample(px as i64, py as i64 - 2);
                let bt = sample(px as i64, py as i64 + 2);
                for k in 0..3 {
                    let lap = c[k] - (l[k] + rr[k] + t[k] + bt[k]) * 0.25;
                    let v = c[k] + lap * (p.lumetri_sharpen * 0.1);
                    rgb[k] = v.clamp(0.0, 1.0);
                }
                r = rgb[0];
                g = rgb[1];
                b = rgb[2];
            }

            // ── Color wheels: luma-preserving chroma bias ──
            if p.lumetri_wheel_shadows != [0.0, 0.0, 0.0]
                || p.lumetri_wheel_midtones != [0.0, 0.0, 0.0]
                || p.lumetri_wheel_highlights != [0.0, 0.0, 0.0]
            {
                let y_w = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let c_w = [r - y_w, g - y_w, b - y_w];
                let mut ws = 1.0 - smoothstep(0.25, 0.45, y_w);
                let mut wh = smoothstep(0.55, 0.75, y_w);
                let mut wm = (1.0 - ws - wh).max(0.0);
                let wsum = ws + wm + wh + 1e-6;
                ws /= wsum;
                wm /= wsum;
                wh /= wsum;
                let bias = |v: &[f32; 3]| -> [f32; 3] {
                    // Scale to 0..1 FIRST, then strip the luma component
                    // (mirrors the WGSL/preview order — subtracting the luma
                    // of the unscaled -100..100 vector is a 100× error).
                    let s = [v[0] * 0.01, v[1] * 0.01, v[2] * 0.01];
                    let y = 0.2126 * s[0] + 0.7152 * s[1] + 0.0722 * s[2];
                    [
                        (s[0] - y).clamp(-0.5, 0.5),
                        (s[1] - y).clamp(-0.5, 0.5),
                        (s[2] - y).clamp(-0.5, 0.5),
                    ]
                };
                let bs = bias(&p.lumetri_wheel_shadows);
                let bm = bias(&p.lumetri_wheel_midtones);
                let bh = bias(&p.lumetri_wheel_highlights);
                for k in 0..3 {
                    let c2 = c_w[k] + ws * bs[k] + wm * bm[k] + wh * bh[k];
                    rgb[k] = (y_w + c2).clamp(0.0, 1.0);
                }
                r = rgb[0];
                g = rgb[1];
                b = rgb[2];
            }

            // ── Tonal range (masks from the PRE-grading luma) ──
            if p.lumetri[5] != 0.0 {
                let m = 1.0 - smoothstep(0.0, 0.2, lum0);
                let off = p.lumetri[5] * 0.01;
                r += off * m;
                g += off * m;
                b += off * m;
            }
            if p.lumetri[3] != 0.0 {
                let m = 1.0 - smoothstep(0.0, 0.5, lum0);
                let gain = 1.0 + p.lumetri[3] * 0.03 * m;
                r *= gain;
                g *= gain;
                b *= gain;
            }
            if p.lumetri[2] != 0.0 {
                let m = smoothstep(0.4, 1.0, lum0);
                let gain = 1.0 + p.lumetri[2] * 0.005 * m;
                r *= gain;
                g *= gain;
                b *= gain;
            }
            if p.lumetri[4] != 0.0 {
                let m = smoothstep(0.8, 1.0, lum0);
                let off = p.lumetri[4] * 0.01;
                r += off * m;
                g += off * m;
                b += off * m;
            }

            // ── Creative: saturation / tints / vibrance / faded film ──
            if p.lumetri_creative_saturation != 100.0 {
                let csat = (p.lumetri_creative_saturation / 100.0).clamp(0.0, 2.0);
                r = lum0 + (r - lum0) * csat;
                g = lum0 + (g - lum0) * csat;
                b = lum0 + (b - lum0) * csat;
            }
            let (mut shadow_weight, mut highlight_weight) = (1.0f32, 1.0f32);
            if p.lumetri_tint_balance != 0.0 {
                let balance = p.lumetri_tint_balance / 100.0;
                if balance < 0.0 {
                    shadow_weight = 1.0 + balance.abs();
                    highlight_weight = 1.0 - balance.abs() * 0.5;
                } else {
                    highlight_weight = 1.0 + balance.abs();
                    shadow_weight = 1.0 - balance.abs() * 0.5;
                }
            }
            if p.lumetri_shadow_tint != [0.0, 0.0, 0.0] {
                let m = (1.0 - lum0) * 0.9 * shadow_weight;
                let t = p.lumetri_shadow_tint;
                r += (-t[0] * 0.004 + t[2] * 0.002) * m;
                g += (t[0] * 0.004 - t[1] * 0.004) * m;
                b += (t[1] * 0.004 - t[2] * 0.002) * m;
            }
            if p.lumetri_highlight_tint != [0.0, 0.0, 0.0] {
                let m = lum0 * 0.9 * highlight_weight;
                let t = p.lumetri_highlight_tint;
                r += (-t[0] * 0.004 + t[2] * 0.002) * m;
                g += (t[0] * 0.004 - t[1] * 0.004) * m;
                b += (t[1] * 0.004 - t[2] * 0.002) * m;
            }
            if p.lumetri_vibrance != 0.0 {
                let pixel_sat = (r - lum0).abs() + (g - lum0).abs() + (b - lum0).abs();
                let boost = p.lumetri_vibrance * 0.01 * (1.0 - (pixel_sat * 2.0).clamp(0.0, 1.0));
                r += (r - lum0) * boost;
                g += (g - lum0) * boost;
                b += (b - lum0) * boost;
            }
            if p.lumetri_faded_film != 0.0 {
                let fade = p.lumetri_faded_film * 0.001;
                r = (r + fade * 0.08 - 0.5) * (1.0 - fade * 0.4) + 0.5;
                g = (g + fade * 0.08 - 0.5) * (1.0 - fade * 0.4) + 0.5;
                b = (b + fade * 0.08 - 0.5) * (1.0 - fade * 0.4) + 0.5;
            }

            // ── HSL Secondary: correction masked by the pre-computed key ──
            if p.lumetri_hsl_enabled {
                let mut mask = hsl_mask.as_ref().map(|m| m[py * w + px]).unwrap_or(0.0);
                if p.lumetri_hsl_invert {
                    mask = 1.0 - mask;
                }
                if mask > 0.001 {
                    let hsl = rgb2hsl([r, g, b]);
                    let pix_h = hsl[0];
                    let pix_s = hsl[1];
                    let pix_l = hsl[2];
                    let mut corrected = [r, g, b];
                    if p.lumetri_hsl_color != [0.0, 0.0, 0.0] {
                        let hue_shift = (p.lumetri_hsl_color[0] - p.lumetri_hsl_color[1]) * 0.005;
                        let h_new = (pix_h + hue_shift + 1.0) % 1.0;
                        corrected = hsl2rgb([h_new, pix_s, pix_l]);
                    }
                    if p.lumetri_hsl_saturation != 0.0 {
                        let gray =
                            0.2126 * corrected[0] + 0.7152 * corrected[1] + 0.0722 * corrected[2];
                        let k = 1.0 + p.lumetri_hsl_saturation * 0.015;
                        for v in corrected.iter_mut() {
                            *v = gray + (*v - gray) * k;
                        }
                    }
                    if p.lumetri_hsl_contrast != 0.0 {
                        let cg = 1.0 + p.lumetri_hsl_contrast * 0.015;
                        for v in corrected.iter_mut() {
                            *v = (*v - 0.5) * cg + 0.5;
                        }
                    }
                    if p.lumetri_hsl_temperature != 0.0 {
                        let k = p.lumetri_hsl_temperature * 0.008;
                        corrected[0] += k * (1.0 - corrected[0]);
                        corrected[2] -= k * (1.0 - corrected[2]);
                    }
                    if p.lumetri_hsl_tint != 0.0 {
                        let k = p.lumetri_hsl_tint * 0.006;
                        corrected[1] -= k * (1.0 - corrected[1]);
                        corrected[0] += k * 0.5 * (1.0 - corrected[0]);
                        corrected[2] += k * 0.5 * (1.0 - corrected[2]);
                    }
                    if p.lumetri_hsl_sharpen > 0.5 {
                        let mut blur = [0.0f32; 3];
                        for (dx, dy, wt) in [
                            (-1i64, -1i64, 1.0f32),
                            (0, -1, 1.0),
                            (1, -1, 1.0),
                            (-1, 0, 1.0),
                            (0, 0, 4.0),
                            (1, 0, 1.0),
                            (-1, 1, 1.0),
                            (0, 1, 1.0),
                            (1, 1, 1.0),
                        ] {
                            let s = sample(px as i64 + dx, py as i64 + dy);
                            for k in 0..3 {
                                blur[k] += s[k] * wt;
                            }
                        }
                        let amount = p.lumetri_hsl_sharpen * 0.01;
                        for k in 0..3 {
                            corrected[k] = (corrected[k]
                                + (corrected[k] - blur[k] / 12.0) * amount)
                                .clamp(0.0, 1.0);
                        }
                    }
                    r = r + (corrected[0] - r) * mask;
                    g = g + (corrected[1] - g) * mask;
                    b = b + (corrected[2] - b) * mask;
                }
            }

            // ── Vignette ──
            if p.lumetri_vignette_enabled && p.lumetri_vignette_amount != 0.0 {
                let cx = (px as f32 + 0.5) / width as f32 - 0.5;
                let cy = (py as f32 + 0.5) / height as f32 - 0.5;
                let round_f = 1.0 + p.lumetri_vignette_roundness / 100.0;
                let dist = (cx * cx + (cy * round_f) * (cy * round_f)).sqrt() * 2.0;
                let inner = p.lumetri_vignette_midpoint / 100.0;
                let outer = (inner + p.lumetri_vignette_feather / 100.0).min(1.0);
                // Corrected vignette semantics (was inverted): 0 at center,
                // 1 at the outer edge — darkens the frame edges.
                let mut vig = smoothstep(inner, outer, dist);
                if p.lumetri_vignette_invert {
                    vig = 1.0 - vig;
                }
                let amt = p.lumetri_vignette_amount / 100.0;
                if amt > 0.0 {
                    r *= 1.0 - vig * amt;
                    g *= 1.0 - vig * amt;
                    b *= 1.0 - vig * amt;
                } else {
                    let a = amt.abs();
                    r += (1.0 - r) * vig * a;
                    g += (1.0 - g) * vig * a;
                    b += (1.0 - b) * vig * a;
                }
            }

            pixels[idx] = (r.clamp(0.0, 1.0) * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = (g.clamp(0.0, 1.0) * 255.0).round().clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = (b.clamp(0.0, 1.0) * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two control points spanning a sub-range of the 0..255 hue circle, padded
    /// to the full 10-slot (20-float) uniform array the shader port uses.
    fn two_points(x0: f32, y0: f32, x1: f32, y1: f32) -> ([f32; 20], usize) {
        let mut p = [128.0f32; 20];
        p[0] = x0;
        p[1] = y0;
        p[2] = x1;
        p[3] = y1;
        (p, 2)
    }

    #[test]
    fn hs_hue_returns_neutral_outside_the_control_range() {
        // Port of `interpolateHueCurveFixed` (gpu-video-wrapper.tsx:923-925):
        // an input hue outside the control-point span must return neutral 128,
        // NOT the last control point's y. Before this guard the native returned
        // the last point's y, shifting colours the TS app leaves untouched.
        let (pts, n) = two_points(60.0, 200.0, 180.0, 40.0);

        // Inside the span → interpolated, not neutral (precondition: the guard
        // must not swallow the in-range path).
        let inside = hs_hue(&pts, n, 120.0);
        assert!(
            (inside - 120.0).abs() < 1.0,
            "in-range hue must interpolate (expected ~120), got {inside}"
        );

        // Below p0.x (but past the 0-10 wraparound edge blend) → neutral.
        assert_eq!(
            hs_hue(&pts, n, 30.0),
            128.0,
            "hue below the first control point must be neutral 128"
        );
        // Above p_last.x (but below the 245-255 wraparound edge blend) → neutral.
        assert_eq!(
            hs_hue(&pts, n, 220.0),
            128.0,
            "hue above the last control point must be neutral 128"
        );
    }

    #[test]
    fn hs_linear_also_returns_neutral_outside_the_control_range() {
        // The sibling linear curve already had the guards — pin it so a future
        // refactor cannot drop them from one side only.
        let (pts, n) = two_points(60.0, 200.0, 180.0, 40.0);
        assert_eq!(hs_linear(&pts, n, 30.0), 128.0);
        assert_eq!(hs_linear(&pts, n, 220.0), 128.0);
    }
}
