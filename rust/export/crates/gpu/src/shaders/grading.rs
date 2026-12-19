/// FP16 variant of `GLOBAL_GRADING_FRAG`: the grading math is unchanged
/// (it operates in display/byte space), but the input is a linear premultiplied
/// `Rgba16Float` texture: `sample_byte` unpremultiplies before sRGB encoding
/// and `emit_byte` premultiplies the linear result.
pub fn fp16_grading_fragment() -> String {
    const RGBA8_SAMPLE: &str = "fn sample_byte(uv: vec2<f32>) -> vec4<f32> {\n    let s = textureSample(input_texture, input_sampler, uv);\n    return vec4(linear_to_srgb(s.r), linear_to_srgb(s.g), linear_to_srgb(s.b), s.a);\n}";
    const FP16_SAMPLE: &str = "fn sample_byte(uv: vec2<f32>) -> vec4<f32> {\n    let s = textureSample(input_texture, input_sampler, uv);\n    let straight = select(vec3<f32>(0.0), s.rgb / max(s.a, 0.000001), s.a > 0.000001);\n    return vec4(linear_to_srgb(straight.r), linear_to_srgb(straight.g), linear_to_srgb(straight.b), s.a);\n}";
    const RGBA8_EMIT: &str = "fn emit_byte(rgb: vec3<f32>, a: f32) -> vec4<f32> {\n    return vec4(srgb_to_linear(rgb.r), srgb_to_linear(rgb.g), srgb_to_linear(rgb.b), a);\n}";
    const FP16_EMIT: &str = "fn emit_byte(rgb: vec3<f32>, a: f32) -> vec4<f32> {\n    let aa = clamp(a, 0.0, 1.0);\n    return vec4(srgb_to_linear(rgb.r) * aa, srgb_to_linear(rgb.g) * aa, srgb_to_linear(rgb.b) * aa, aa);\n}";
    GLOBAL_GRADING_FRAG
        .replace(RGBA8_SAMPLE, FP16_SAMPLE)
        .replace(RGBA8_EMIT, FP16_EMIT)
}

/// Global color grading pass. Faithful WGSL port of the `GLOBAL COLOR GRADING
/// PASS` block in `gpu-video-wrapper.tsx` (white balance → exposure → contrast
/// → highlights/shadows/whites/blacks → saturation → color wheels → creative →
/// RGB curves → global HSL secondary → vignette). The uniform field order MUST
/// stay in sync with `GlobalGradingParams::to_uniform_vec`.
///
/// Like the effect shaders, this works on stored display values (byte space):
/// `sample_byte` recovers them from the sRGB render target and `emit_byte`
/// pre-decodes so the sRGB store reproduces the exact bytes.
pub const GLOBAL_GRADING_FRAG: &str = r"
@group(0) @binding(0) var input_texture: texture_2d<f32>;
@group(0) @binding(1) var input_sampler: sampler;

struct GradingParams {
    enabled: f32,
    temperature: f32,
    tint: f32,
    saturation: f32,
    exposure: f32,
    contrast: f32,
    highlights: f32,
    shadows: f32,
    whites: f32,
    blacks: f32,
    shadows_r: f32,
    shadows_g: f32,
    shadows_b: f32,
    midtones_r: f32,
    midtones_g: f32,
    midtones_b: f32,
    highlights_r: f32,
    highlights_g: f32,
    highlights_b: f32,
    creative_saturation: f32,
    vibrance: f32,
    faded_film: f32,
    sharpen: f32,
    shadow_tint_r: f32,
    shadow_tint_g: f32,
    shadow_tint_b: f32,
    highlight_tint_r: f32,
    highlight_tint_g: f32,
    highlight_tint_b: f32,
    tint_balance: f32,
    rgb_curve_master: f32,
    rgb_curve_red: f32,
    rgb_curve_green: f32,
    rgb_curve_blue: f32,
    hsl_h: f32,
    hsl_s: f32,
    hsl_l: f32,
    correction_r: f32,
    correction_g: f32,
    correction_b: f32,
    correction_temp: f32,
    correction_tint: f32,
    correction_contrast: f32,
    correction_sat: f32,
    vig_amount: f32,
    vig_midpoint: f32,
    vig_roundness: f32,
    vig_feather: f32,
    vig_invert: f32,
};
@group(0) @binding(2) var<uniform> params: GradingParams;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn srgb_to_linear(c: f32) -> f32 {
    if (c <= 0.04045) {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn linear_to_srgb(c: f32) -> f32 {
    if (c <= 0.0031308) {
        return c * 12.92;
    }
    return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
}

// Rgba8UnormSrgb textures auto-decode sRGB->linear on textureSample; recover
// the stored display bytes so grading matches the browser preview and CPU.
fn sample_byte(uv: vec2<f32>) -> vec4<f32> {
    let s = textureSample(input_texture, input_sampler, uv);
    return vec4(linear_to_srgb(s.r), linear_to_srgb(s.g), linear_to_srgb(s.b), s.a);
}

fn emit_byte(rgb: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4(srgb_to_linear(rgb.r), srgb_to_linear(rgb.g), srgb_to_linear(rgb.b), a);
}

// GLSL mod is not a WGSL builtin; float modulo via floor.
fn wmod(x: f32, y: f32) -> f32 {
    return x - y * floor(x / y);
}

fn apply_curve(value: f32, curve_value: f32) -> f32 {
    let deviation = curve_value * 0.004;
    return value + deviation * (value - 0.5) * 2.0;
}

@fragment
fn fs_grading(input: VertexOutput) -> @location(0) vec4<f32> {
    let texel = vec2<f32>(textureDimensions(input_texture));
    let texel_size = vec2<f32>(1.0) / texel;
    let c = sample_byte(input.uv);
    var color = c.rgb;

    if (params.enabled > 0.5) {
        // White balance
        color.r += params.temperature * 0.01;
        color.b -= params.temperature * 0.01;
        color.g += params.tint * 0.005;
        color = clamp(color, vec3(0.0), vec3(1.0));

        // Exposure
        color = color * pow(vec3(2.0), vec3(params.exposure));

        // Contrast
        color = (color - vec3(0.5)) * (1.0 + params.contrast) + vec3(0.5);

        // Highlights / Shadows / Whites / Blacks
        let g_luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
        color += vec3(params.highlights * smoothstep(0.5, 1.0, g_luma));
        color += vec3(params.shadows * (1.0 - smoothstep(0.0, 0.5, g_luma)));
        color += vec3(params.whites * smoothstep(0.8, 1.0, g_luma));
        color -= vec3(params.blacks * (1.0 - smoothstep(0.0, 0.2, g_luma)));

        // Saturation
        let g_gray = dot(color, vec3(0.2126, 0.7152, 0.0722));
        color = mix(vec3(g_gray), color, params.saturation);

        // Color wheels
        let g_luma_cw = dot(color, vec3(0.2126, 0.7152, 0.0722));
        let g_shadow_w = 1.0 - smoothstep(0.25, 0.45, g_luma_cw);
        let g_highlight_w = smoothstep(0.55, 0.75, g_luma_cw);
        let g_midtone_w = 1.0 - g_shadow_w - g_highlight_w;
        var g_c = color - vec3(g_luma_cw);
        g_c += vec3(params.shadows_r, params.shadows_g, params.shadows_b) * g_shadow_w * 0.01;
        g_c += vec3(params.midtones_r, params.midtones_g, params.midtones_b) * g_midtone_w * 0.01;
        g_c += vec3(params.highlights_r, params.highlights_g, params.highlights_b) * g_highlight_w * 0.01;
        color = vec3(g_luma_cw) + g_c;

        // ===== GLOBAL CREATIVE =====
        let g_lum_creative = dot(color, vec3(0.2126, 0.7152, 0.0722));

        if (params.creative_saturation != 100.0) {
            let g_csat = clamp(params.creative_saturation / 100.0, 0.0, 2.0);
            color = mix(vec3(g_lum_creative), color, g_csat);
        }

        var g_shadow_tw = 1.0;
        var g_highlight_tw = 1.0;
        if (params.tint_balance != 0.0) {
            let g_bal = params.tint_balance / 100.0;
            if (g_bal < 0.0) {
                g_shadow_tw = 1.0 + abs(g_bal);
                g_highlight_tw = 1.0 - abs(g_bal) * 0.5;
            } else {
                g_highlight_tw = 1.0 + abs(g_bal);
                g_shadow_tw = 1.0 - abs(g_bal) * 0.5;
            }
        }

        if (params.shadow_tint_r != 0.0 || params.shadow_tint_g != 0.0 || params.shadow_tint_b != 0.0) {
            let g_st_mask = (1.0 - g_lum_creative) * 0.9 * g_shadow_tw;
            let g_stint = vec3(
                -params.shadow_tint_r * 0.004 + params.shadow_tint_b * 0.002,
                params.shadow_tint_r * 0.004 - params.shadow_tint_g * 0.004,
                params.shadow_tint_g * 0.004 - params.shadow_tint_b * 0.002
            );
            color += g_stint * g_st_mask;
        }

        if (params.highlight_tint_r != 0.0 || params.highlight_tint_g != 0.0 || params.highlight_tint_b != 0.0) {
            let g_ht_mask = g_lum_creative * 0.9 * g_highlight_tw;
            let g_htint = vec3(
                -params.highlight_tint_r * 0.004 + params.highlight_tint_b * 0.002,
                params.highlight_tint_r * 0.004 - params.highlight_tint_g * 0.004,
                params.highlight_tint_g * 0.004 - params.highlight_tint_b * 0.002
            );
            color += g_htint * g_ht_mask;
        }

        if (params.vibrance != 0.0) {
            let g_pixel_sat = abs(color.r - g_lum_creative) + abs(color.g - g_lum_creative) + abs(color.b - g_lum_creative);
            let g_vib = params.vibrance * 0.01;
            let g_sel = g_vib * (1.0 - clamp(g_pixel_sat * 2.0, 0.0, 1.0));
            color += (color - vec3(g_lum_creative)) * g_sel;
        }

        if (params.faded_film != 0.0) {
            let g_fade = params.faded_film * 0.001;
            color += vec3(g_fade * 0.08);
            color = (color - vec3(0.5)) * (1.0 - g_fade * 0.4) + vec3(0.5);
        }

        if (params.sharpen > 0.0) {
            let g_left = sample_byte(input.uv - vec2(texel_size.x * 2.0, 0.0)).rgb;
            let g_right = sample_byte(input.uv + vec2(texel_size.x * 2.0, 0.0)).rgb;
            let g_top = sample_byte(input.uv - vec2(0.0, texel_size.y * 2.0)).rgb;
            let g_bottom = sample_byte(input.uv + vec2(0.0, texel_size.y * 2.0)).rgb;
            let g_lap = color - (g_left + g_right + g_top + g_bottom) * 0.25;
            color = clamp(color + g_lap * params.sharpen * 0.1, vec3(0.0), vec3(1.0));
        }

        // ===== GLOBAL RGB CURVES =====
        if (params.rgb_curve_master != 0.0) {
            color.r = apply_curve(color.r, params.rgb_curve_master);
            color.g = apply_curve(color.g, params.rgb_curve_master);
            color.b = apply_curve(color.b, params.rgb_curve_master);
        }
        if (params.rgb_curve_red != 0.0) {
            let g_eff = params.rgb_curve_red * 0.01;
            color.r += g_eff * (1.0 - color.r);
            color.g -= g_eff * 0.3 * color.r;
            color.b -= g_eff * 0.3 * color.r;
        }
        if (params.rgb_curve_green != 0.0) {
            let g_eff = params.rgb_curve_green * 0.01;
            color.g += g_eff * (1.0 - color.g);
            color.r -= g_eff * 0.3 * color.g;
            color.b -= g_eff * 0.3 * color.g;
        }
        if (params.rgb_curve_blue != 0.0) {
            let g_eff = params.rgb_curve_blue * 0.01;
            color.b += g_eff * (1.0 - color.b);
            color.r -= g_eff * 0.3 * color.b;
            color.g -= g_eff * 0.3 * color.b;
        }

        // ===== GLOBAL HSL SECONDARY CORRECTION =====
        if (params.correction_r != 0.0 || params.correction_g != 0.0 || params.correction_b != 0.0 ||
            params.correction_temp != 0.0 || params.correction_tint != 0.0 ||
            params.correction_contrast != 0.0 || params.correction_sat != 0.0) {
            let g_hsl_h = params.hsl_h / 360.0;
            let g_hsl_s = params.hsl_s / 100.0;
            let g_hsl_l = params.hsl_l / 100.0;

            let g_cmax = max(max(color.r, color.g), color.b);
            let g_cmin = min(min(color.r, color.g), color.b);
            let g_cdelta = g_cmax - g_cmin;
            var g_pix_h = 0.0;
            if (g_cdelta > 0.001) {
                if (g_cmax == color.r) {
                    g_pix_h = wmod((color.g - color.b) / g_cdelta, 6.0);
                } else if (g_cmax == color.g) {
                    g_pix_h = (color.b - color.r) / g_cdelta + 2.0;
                } else {
                    g_pix_h = (color.r - color.g) / g_cdelta + 4.0;
                }
                g_pix_h /= 6.0;
                if (g_pix_h < 0.0) {
                    g_pix_h += 1.0;
                }
            }
            let g_pix_l = (g_cmax + g_cmin) * 0.5;
            let g_pix_s = select(0.0, g_cdelta / (1.0 - abs(2.0 * g_pix_l - 1.0)), g_cdelta > 0.001);

            var g_hue_dist = abs(g_pix_h - g_hsl_h);
            if (g_hue_dist > 0.5) {
                g_hue_dist = 1.0 - g_hue_dist;
            }
            let g_hue_weight = 1.0 - smoothstep(0.0, 0.15, g_hue_dist);
            let g_sat_weight = 1.0 - smoothstep(0.0, 0.3, abs(g_pix_s - g_hsl_s));
            let g_lum_weight = 1.0 - smoothstep(0.0, 0.3, abs(g_pix_l - g_hsl_l));
            let g_mask_weight = g_hue_weight * g_sat_weight * g_lum_weight;

            if (g_mask_weight > 0.01) {
                color.r += (params.correction_r * 0.01 + params.correction_temp * 0.0008) * g_mask_weight;
                color.g += (params.correction_g * 0.01 + params.correction_tint * 0.0006) * g_mask_weight;
                color.b += (params.correction_b * 0.01 - params.correction_temp * 0.001) * g_mask_weight;

                if (params.correction_contrast != 0.0) {
                    color = mix(color, (color - vec3(0.5)) * (1.0 + params.correction_contrast * 0.04) + vec3(0.5), g_mask_weight);
                }
                if (params.correction_sat != 0.0) {
                    let g_corr_gray = dot(color, vec3(0.2126, 0.7152, 0.0722));
                    let g_corr_factor = 1.0 + params.correction_sat * 0.01;
                    color = mix(color, mix(vec3(g_corr_gray), color, g_corr_factor), g_mask_weight);
                }
            }
        }

        // Global vignette
        if (params.vig_amount != 0.0) {
            let g_centered = input.uv - vec2(0.5);
            let g_round_f = 1.0 + (params.vig_roundness / 100.0);
            let g_adjusted = g_centered * vec2(1.0, g_round_f);
            let g_dist = length(g_adjusted) * 2.0;
            let g_inner = params.vig_midpoint / 100.0;
            let g_feather_n = params.vig_feather / 100.0;
            let g_outer = min(1.0, g_inner + g_feather_n);
            var g_vig = 1.0 - smoothstep(g_inner, g_outer, g_dist);
            if (params.vig_invert > 0.5) {
                g_vig = 1.0 - g_vig;
            }
            let g_norm_amt = params.vig_amount / 100.0;
            if (g_norm_amt > 0.0) {
                color = color * (1.0 - g_vig * g_norm_amt);
            } else {
                color = color + (1.0 - color) * g_vig * abs(g_norm_amt);
            }
        }
    }

    color = clamp(color, vec3(0.0), vec3(1.0));
    return emit_byte(color, c.a);
}
";
