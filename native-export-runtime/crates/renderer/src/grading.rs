//! CPU global color grading — faithful port of the `GLOBAL COLOR GRADING PASS`
//! block in `video-editor/src/features/editor/render/gpu-video-wrapper.tsx`
//! (and its WGSL twin in `crates/gpu/src/shaders.rs::GLOBAL_GRADING_FRAG`).
//!
//! Operates on stored display bytes (0..255) exactly like the browser preview
//! shader, so the CPU path matches the GPU path pixel-for-pixel.

use ner_evaluation::grading::GlobalGradingParams;

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn wmod(x: f32, y: f32) -> f32 {
    x - y * (x / y).floor()
}

fn apply_curve(value: f32, curve_value: f32) -> f32 {
    let deviation = curve_value * 0.004;
    value + deviation * (value - 0.5) * 2.0
}

/// Apply global grading to a u8 RGBA canvas in place.
pub fn apply_global_grading(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    params: &GlobalGradingParams,
) {
    if !params.enabled {
        return;
    }
    let w = width as i64;
    let h = height as i64;

    // Snapshot of the pre-grading frame. The shader's global sharpen samples
    // the untouched input texture for its neighbors, so the CPU must read the
    // original bytes here, not the in-progress graded color.
    let input = rgba.to_vec();
    let idx = |x: i64, y: i64| -> usize {
        let cx = x.clamp(0, w - 1);
        let cy = y.clamp(0, h - 1);
        ((cy * w + cx) * 4) as usize
    };

    let lum = [0.2126f32, 0.7152, 0.0722];
    for y in 0..h {
        for x in 0..w {
            let p = idx(x, y);
            let (r0, g0, b0, a0) = (input[p], input[p + 1], input[p + 2], input[p + 3]);
            let mut r = r0 as f32 / 255.0;
            let mut g = g0 as f32 / 255.0;
            let mut b = b0 as f32 / 255.0;

            // White balance
            r += params.temperature * 0.01;
            b -= params.temperature * 0.01;
            g += params.tint * 0.005;
            r = r.clamp(0.0, 1.0);
            g = g.clamp(0.0, 1.0);
            b = b.clamp(0.0, 1.0);

            // Exposure
            let expo = 2.0f32.powf(params.exposure);
            r *= expo;
            g *= expo;
            b *= expo;

            // Contrast
            r = (r - 0.5) * (1.0 + params.contrast) + 0.5;
            g = (g - 0.5) * (1.0 + params.contrast) + 0.5;
            b = (b - 0.5) * (1.0 + params.contrast) + 0.5;

            // Highlights / Shadows / Whites / Blacks (luma-weighted)
            let luma = r * lum[0] + g * lum[1] + b * lum[2];
            let hl = params.highlights * smoothstep(0.5, 1.0, luma);
            let sh = params.shadows * (1.0 - smoothstep(0.0, 0.5, luma));
            let wh = params.whites * smoothstep(0.8, 1.0, luma);
            let bl = params.blacks * (1.0 - smoothstep(0.0, 0.2, luma));
            r += hl + sh + wh - bl;
            g += hl + sh + wh - bl;
            b += hl + sh + wh - bl;

            // Saturation (white-balance saturation)
            let gray = r * lum[0] + g * lum[1] + b * lum[2];
            r = mix(gray, r, params.saturation);
            g = mix(gray, g, params.saturation);
            b = mix(gray, b, params.saturation);

            // Color wheels
            let luma_cw = r * lum[0] + g * lum[1] + b * lum[2];
            let shadow_w = 1.0 - smoothstep(0.25, 0.45, luma_cw);
            let highlight_w = smoothstep(0.55, 0.75, luma_cw);
            let midtone_w = 1.0 - shadow_w - highlight_w;
            r = luma_cw
                + (r - luma_cw)
                + params.shadows_rgb[0] * shadow_w * 0.01
                + params.midtones_rgb[0] * midtone_w * 0.01
                + params.highlights_rgb[0] * highlight_w * 0.01;
            g = luma_cw
                + (g - luma_cw)
                + params.shadows_rgb[1] * shadow_w * 0.01
                + params.midtones_rgb[1] * midtone_w * 0.01
                + params.highlights_rgb[1] * highlight_w * 0.01;
            b = luma_cw
                + (b - luma_cw)
                + params.shadows_rgb[2] * shadow_w * 0.01
                + params.midtones_rgb[2] * midtone_w * 0.01
                + params.highlights_rgb[2] * highlight_w * 0.01;

            // ===== GLOBAL CREATIVE =====
            let luma_creative = r * lum[0] + g * lum[1] + b * lum[2];

            // Creative saturation: 0=grayscale, 100=normal, 200=2x
            if params.creative_saturation != 100.0 {
                let csat = (params.creative_saturation / 100.0).clamp(0.0, 2.0);
                r = mix(luma_creative, r, csat);
                g = mix(luma_creative, g, csat);
                b = mix(luma_creative, b, csat);
            }

            // Shadow/Highlight tint with balance
            let mut shadow_tw = 1.0f32;
            let mut highlight_tw = 1.0f32;
            if params.tint_balance != 0.0 {
                let bal = params.tint_balance / 100.0;
                if bal < 0.0 {
                    shadow_tw = 1.0 + bal.abs();
                    highlight_tw = 1.0 - bal.abs() * 0.5;
                } else {
                    highlight_tw = 1.0 + bal.abs();
                    shadow_tw = 1.0 - bal.abs() * 0.5;
                }
            }

            if params.shadow_tint[0] != 0.0
                || params.shadow_tint[1] != 0.0
                || params.shadow_tint[2] != 0.0
            {
                let st_mask = (1.0 - luma_creative) * 0.9 * shadow_tw;
                let sr = -params.shadow_tint[0] * 0.004 + params.shadow_tint[2] * 0.002;
                let sg = params.shadow_tint[0] * 0.004 - params.shadow_tint[1] * 0.004;
                let sb = params.shadow_tint[1] * 0.004 - params.shadow_tint[2] * 0.002;
                r += sr * st_mask;
                g += sg * st_mask;
                b += sb * st_mask;
            }

            if params.highlight_tint[0] != 0.0
                || params.highlight_tint[1] != 0.0
                || params.highlight_tint[2] != 0.0
            {
                let ht_mask = luma_creative * 0.9 * highlight_tw;
                let hr = -params.highlight_tint[0] * 0.004 + params.highlight_tint[2] * 0.002;
                let hg = params.highlight_tint[0] * 0.004 - params.highlight_tint[1] * 0.004;
                let hb = params.highlight_tint[1] * 0.004 - params.highlight_tint[2] * 0.002;
                r += hr * ht_mask;
                g += hg * ht_mask;
                b += hb * ht_mask;
            }

            // Vibrance
            if params.vibrance != 0.0 {
                let pixel_sat = (r - luma_creative).abs()
                    + (g - luma_creative).abs()
                    + (b - luma_creative).abs();
                let vib = params.vibrance * 0.01;
                let sel = vib * (1.0 - (pixel_sat * 2.0).clamp(0.0, 1.0));
                r += (r - luma_creative) * sel;
                g += (g - luma_creative) * sel;
                b += (b - luma_creative) * sel;
            }

            // Faded film
            if params.faded_film != 0.0 {
                let fade = params.faded_film * 0.001;
                let lift = fade * 0.08;
                r += lift;
                g += lift;
                b += lift;
                let k = 1.0 - fade * 0.4;
                r = (r - 0.5) * k + 0.5;
                g = (g - 0.5) * k + 0.5;
                b = (b - 0.5) * k + 0.5;
            }

            // Global sharpen (neighbor samples from the original canvas bytes)
            if params.sharpen > 0.0 {
                let (lp, rp, tp, bp) = (idx(x - 2, y), idx(x + 2, y), idx(x, y - 2), idx(x, y + 2));
                let n = [
                    [
                        input[lp] as f32 / 255.0,
                        input[lp + 1] as f32 / 255.0,
                        input[lp + 2] as f32 / 255.0,
                    ],
                    [
                        input[rp] as f32 / 255.0,
                        input[rp + 1] as f32 / 255.0,
                        input[rp + 2] as f32 / 255.0,
                    ],
                    [
                        input[tp] as f32 / 255.0,
                        input[tp + 1] as f32 / 255.0,
                        input[tp + 2] as f32 / 255.0,
                    ],
                    [
                        input[bp] as f32 / 255.0,
                        input[bp + 1] as f32 / 255.0,
                        input[bp + 2] as f32 / 255.0,
                    ],
                ];
                let avg = |c: usize| (n[0][c] + n[1][c] + n[2][c] + n[3][c]) * 0.25;
                let lap = [r - avg(0), g - avg(1), b - avg(2)];
                r = (r + lap[0] * params.sharpen * 0.1).clamp(0.0, 1.0);
                g = (g + lap[1] * params.sharpen * 0.1).clamp(0.0, 1.0);
                b = (b + lap[2] * params.sharpen * 0.1).clamp(0.0, 1.0);
            }

            // ===== GLOBAL RGB CURVES =====
            if params.rgb_curve_master != 0.0 {
                r = apply_curve(r, params.rgb_curve_master);
                g = apply_curve(g, params.rgb_curve_master);
                b = apply_curve(b, params.rgb_curve_master);
            }
            if params.rgb_curve_red != 0.0 {
                let eff = params.rgb_curve_red * 0.01;
                r += eff * (1.0 - r);
                g -= eff * 0.3 * r;
                b -= eff * 0.3 * r;
            }
            if params.rgb_curve_green != 0.0 {
                let eff = params.rgb_curve_green * 0.01;
                g += eff * (1.0 - g);
                r -= eff * 0.3 * g;
                b -= eff * 0.3 * g;
            }
            if params.rgb_curve_blue != 0.0 {
                let eff = params.rgb_curve_blue * 0.01;
                b += eff * (1.0 - b);
                r -= eff * 0.3 * b;
                g -= eff * 0.3 * b;
            }

            // ===== GLOBAL HSL SECONDARY CORRECTION =====
            if params.correction_rgb[0] != 0.0
                || params.correction_rgb[1] != 0.0
                || params.correction_rgb[2] != 0.0
                || params.correction_temp != 0.0
                || params.correction_tint != 0.0
                || params.correction_contrast != 0.0
                || params.correction_sat != 0.0
            {
                let hsl_h = params.hsl_h / 360.0;
                let hsl_s = params.hsl_s / 100.0;
                let hsl_l = params.hsl_l / 100.0;

                let cmax = r.max(g).max(b);
                let cmin = r.min(g).min(b);
                let cdelta = cmax - cmin;
                let mut pix_h = 0.0f32;
                if cdelta > 0.001 {
                    if cmax == r {
                        pix_h = wmod((g - b) / cdelta, 6.0);
                    } else if cmax == g {
                        pix_h = (b - r) / cdelta + 2.0;
                    } else {
                        pix_h = (r - g) / cdelta + 4.0;
                    }
                    pix_h /= 6.0;
                    if pix_h < 0.0 {
                        pix_h += 1.0;
                    }
                }
                let pix_l = (cmax + cmin) * 0.5;
                let pix_s = if cdelta > 0.001 {
                    cdelta / (1.0 - (2.0 * pix_l - 1.0).abs())
                } else {
                    0.0
                };

                let mut hue_dist = (pix_h - hsl_h).abs();
                if hue_dist > 0.5 {
                    hue_dist = 1.0 - hue_dist;
                }
                let hue_weight = 1.0 - smoothstep(0.0, 0.15, hue_dist);
                let sat_weight = 1.0 - smoothstep(0.0, 0.3, (pix_s - hsl_s).abs());
                let lum_weight = 1.0 - smoothstep(0.0, 0.3, (pix_l - hsl_l).abs());
                let mask_weight = hue_weight * sat_weight * lum_weight;

                if mask_weight > 0.01 {
                    r += (params.correction_rgb[0] * 0.01 + params.correction_temp * 0.0008)
                        * mask_weight;
                    g += (params.correction_rgb[1] * 0.01 + params.correction_tint * 0.0006)
                        * mask_weight;
                    b += (params.correction_rgb[2] * 0.01 - params.correction_temp * 0.001)
                        * mask_weight;

                    if params.correction_contrast != 0.0 {
                        let k = 1.0 + params.correction_contrast * 0.04;
                        let cr = (r - 0.5) * k + 0.5;
                        let cg = (g - 0.5) * k + 0.5;
                        let cb = (b - 0.5) * k + 0.5;
                        r = mix(r, cr, mask_weight);
                        g = mix(g, cg, mask_weight);
                        b = mix(b, cb, mask_weight);
                    }
                    if params.correction_sat != 0.0 {
                        let cgray = r * lum[0] + g * lum[1] + b * lum[2];
                        let factor = 1.0 + params.correction_sat * 0.01;
                        let sr = mix(cgray, r, factor);
                        let sg = mix(cgray, g, factor);
                        let sb = mix(cgray, b, factor);
                        r = mix(r, sr, mask_weight);
                        g = mix(g, sg, mask_weight);
                        b = mix(b, sb, mask_weight);
                    }
                }
            }

            // Global vignette
            if params.vig_amount != 0.0 {
                let u = (x as f32 + 0.5) / w as f32;
                let v = (y as f32 + 0.5) / h as f32;
                let centered_x = u - 0.5;
                let centered_y = v - 0.5;
                let round_f = 1.0 + params.vig_roundness / 100.0;
                let dist = (centered_x * centered_x
                    + (centered_y * round_f) * (centered_y * round_f))
                    .sqrt()
                    * 2.0;
                let inner = params.vig_midpoint / 100.0;
                let outer = (inner + params.vig_feather / 100.0).min(1.0);
                let mut vig = 1.0 - smoothstep(inner, outer, dist);
                if params.vig_invert > 0.5 {
                    vig = 1.0 - vig;
                }
                let norm_amt = params.vig_amount / 100.0;
                if norm_amt > 0.0 {
                    let k = 1.0 - vig * norm_amt;
                    r *= k;
                    g *= k;
                    b *= k;
                } else {
                    let k = vig * norm_amt.abs();
                    r += (1.0 - r) * k;
                    g += (1.0 - g) * k;
                    b += (1.0 - b) * k;
                }
            }

            // Final clamp + store
            rgba[p] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[p + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[p + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[p + 3] = a0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(rgb: [u8; 3]) -> Vec<u8> {
        let mut v = Vec::with_capacity(4 * 4 * 4);
        for _ in 0..16 {
            v.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        v
    }

    fn dominant(canvas: &[u8]) -> (u8, u8, u8, u8) {
        (canvas[0], canvas[1], canvas[2], canvas[3])
    }

    fn at(canvas: &[u8], x: usize, y: usize) -> (u8, u8, u8, u8) {
        let i = (y * 4 + x) * 4;
        (canvas[i], canvas[i + 1], canvas[i + 2], canvas[i + 3])
    }

    #[test]
    fn disabled_grading_leaves_canvas_untouched() {
        let mut canvas = solid([123, 45, 67]);
        let p = GlobalGradingParams::disabled();
        apply_global_grading(&mut canvas, 4, 4, &p);
        assert_eq!(dominant(&canvas), (123, 45, 67, 255));
    }

    #[test]
    fn exposure_one_stop_doubles_brightness() {
        let mut canvas = solid([128, 128, 128]);
        let mut p = GlobalGradingParams::default();
        p.enabled = true;
        p.exposure = 1.0;
        apply_global_grading(&mut canvas, 4, 4, &p);
        let (r, g, b, a) = dominant(&canvas);
        assert_eq!((r, g, b), (255, 255, 255), "gray * 2 must clamp to white");
        assert_eq!(a, 255, "alpha must pass through untouched");
    }

    #[test]
    fn white_balance_temperature_warms_gray() {
        let mut canvas = solid([128, 128, 128]);
        let mut p = GlobalGradingParams::default();
        p.enabled = true;
        p.temperature = 25.0;
        apply_global_grading(&mut canvas, 4, 4, &p);
        let (r, g, b, _) = dominant(&canvas);
        // temp 25 -> r += 0.25 (0.752), b -= 0.25 (0.252), green untouched
        assert_eq!((r, g, b), (192, 128, 64));
    }

    #[test]
    fn saturation_zero_desaturates_red_to_luma() {
        let mut canvas = solid([255, 0, 0]);
        let mut p = GlobalGradingParams::default();
        p.enabled = true;
        p.saturation = 0.0;
        apply_global_grading(&mut canvas, 4, 4, &p);
        let (r, g, b, _) = dominant(&canvas);
        // Rec.709 luma of pure red = 0.2126 * 255 = 54.21
        assert_eq!((r, g, b), (54, 54, 54));
    }

    #[test]
    fn negative_exposure_darkens_gray() {
        let mut canvas = solid([128, 128, 128]);
        let mut p = GlobalGradingParams::default();
        p.enabled = true;
        p.exposure = -1.0;
        apply_global_grading(&mut canvas, 4, 4, &p);
        let (r, _, _, _) = dominant(&canvas);
        // 0.50196 * 0.5 = 0.25098 -> 64
        assert_eq!(r, 64);
    }

    #[test]
    fn vignette_negative_amount_lightens_center() {
        // amount -30 lifts color toward white by vig*0.3, strongest inside the
        // inner radius. Pixel (1,1) of a 4x4 canvas has uv (0.375,0.375), dist
        // 0.3536 < inner 0.6, so vig = 1 -> +0.3 toward white.
        let mut canvas = solid([128, 128, 128]);
        let mut p = GlobalGradingParams::default();
        p.enabled = true;
        p.vig_amount = -30.0;
        p.vig_midpoint = 60.0;
        p.vig_roundness = -20.0;
        p.vig_feather = 70.0;
        apply_global_grading(&mut canvas, 4, 4, &p);
        let (r, g, b, a) = at(&canvas, 1, 1);
        assert_eq!(
            (r, g, b),
            (166, 166, 166),
            "0.50196 + 0.498*0.3 = 0.651 -> 166"
        );
        assert_eq!(a, 255, "alpha passes through untouched");
        // Corners stay near-unaffected by the vignette.
        let corner = at(&canvas, 0, 0);
        assert!(
            corner.0 < 140,
            "corner vignette lift must be much smaller: {:?}",
            corner
        );
    }

    #[test]
    fn vignette_positive_amount_darkens_center() {
        // amount +30 multiplies by (1 - vig*0.3). Pixel (1,1) has vig=1.
        let mut canvas = solid([255, 255, 255]);
        let mut p = GlobalGradingParams::default();
        p.enabled = true;
        p.vig_amount = 30.0;
        p.vig_midpoint = 50.0;
        p.vig_feather = 50.0;
        apply_global_grading(&mut canvas, 4, 4, &p);
        let (r, g, b, _) = at(&canvas, 1, 1);
        assert_eq!(
            (r, g, b),
            (179, 179, 179),
            "white * (1 - 0.3) = 0.7 -> 178.5 rounds to 179"
        );
    }
}
