//! Parameter buffer serialization for GPU effect shaders.

use super::super::*;

impl RenderGraphExecutor {
    pub(crate) fn build_effect_params(&self, effect: &EffectOp) -> Vec<u8> {
        // 248 floats = 992 bytes, matching the WGSL EffectParams struct
        // (p0..p19 scalars + the Lumetri Phase B vec4 block). Kinds that use
        // fewer floats zero-fill the rest.
        let mut params = vec![0.0f32; 248];
        let p = &effect.params;
        match effect.kind.as_str() {
            "brightness" => {
                params[0] = p.brightness;
            }
            "contrast" => {
                params[0] = p.contrast;
            }
            "saturate" | "saturation" => {
                params[0] = p.saturation;
            }
            "hue-rotate" => {
                params[0] = p.hue_rotate_deg;
            }
            "sepia" => {
                params[0] = p.sepia;
            }
            "grayscale" => {
                params[0] = p.grayscale;
            }
            "invert" => {
                params[0] = p.invert;
            }
            "tint" => {
                // Duotone endpoints normalized to 0..1 for the shader.
                params[0] = p.tint_black[0] / 255.0;
                params[1] = p.tint_black[1] / 255.0;
                params[2] = p.tint_black[2] / 255.0;
                params[3] = p.tint_white[0] / 255.0;
                params[4] = p.tint_white[1] / 255.0;
                params[5] = p.tint_white[2] / 255.0;
                params[6] = p.tint_amount;
            }
            "blur" | "gaussian-blur" => {
                params[0] = p.blur_radius;
                params[1] = p.gaussian_dimensions;
                params[2] = if p.gaussian_repeat_edge { 1.0 } else { 0.0 };
            }
            "sharpen" => {
                params[0] = p.sharpen;
            }
            "color-balance" => {
                params[0] = p.shadows[0];
                params[1] = p.shadows[1];
                params[2] = p.shadows[2];
                params[3] = p.midtones[0];
                params[4] = p.midtones[1];
                params[5] = p.midtones[2];
                params[6] = p.highlights[0];
                params[7] = p.highlights[1];
                params[8] = p.highlights[2];
            }
            "extract" => {
                params[0] = p.extract_black;
                params[1] = p.extract_white;
                params[2] = p.extract_softness;
                params[3] = if p.extract_invert { 1.0 } else { 0.0 };
            }
            "lumetri-color" => {
                for i in 0..7 {
                    params[i] = p.lumetri[i];
                }
                params[7] = p.lumetri_temperature;
                params[8] = p.lumetri_tint;

                // ── Phase B (flat indices mirror the WGSL vec4 layout) ──
                params[20] = p.lumetri_wheel_shadows[0];
                params[21] = p.lumetri_wheel_shadows[1];
                params[22] = p.lumetri_wheel_shadows[2];
                params[24] = p.lumetri_wheel_midtones[0];
                params[25] = p.lumetri_wheel_midtones[1];
                params[26] = p.lumetri_wheel_midtones[2];
                params[28] = p.lumetri_wheel_highlights[0];
                params[29] = p.lumetri_wheel_highlights[1];
                params[30] = p.lumetri_wheel_highlights[2];
                // Creative Look: internal selector + static 0..100 intensity
                // live in the padding of l_hsl_d (slots 70/71); the uniform
                // layout does not grow.
                params[70] = p.lumetri_creative_look as f32;
                params[71] = p.lumetri_creative_look_intensity;
                params[32] = p.lumetri_creative_saturation;
                params[33] = p.lumetri_vibrance;
                params[34] = p.lumetri_faded_film;
                params[35] = p.lumetri_sharpen;
                params[36] = p.lumetri_shadow_tint[0];
                params[37] = p.lumetri_shadow_tint[1];
                params[38] = p.lumetri_shadow_tint[2];
                params[40] = p.lumetri_highlight_tint[0];
                params[41] = p.lumetri_highlight_tint[1];
                params[42] = p.lumetri_highlight_tint[2];
                params[44] = p.lumetri_tint_balance;
                params[45] = if p.lumetri_vignette_enabled { 1.0 } else { 0.0 };
                params[46] = if p.lumetri_vignette_invert { 1.0 } else { 0.0 };
                params[47] = p.lumetri_vignette_amount;
                params[48] = p.lumetri_vignette_midpoint;
                params[49] = p.lumetri_vignette_roundness;
                params[50] = p.lumetri_vignette_feather;
                params[51] = if p.lumetri_hsl_enabled { 1.0 } else { 0.0 };
                params[52] = if p.lumetri_hsl_invert { 1.0 } else { 0.0 };
                params[53] = p.lumetri_hsl_sharpen;
                params[54] = p.lumetri_hsl_ranges[0];
                params[55] = p.lumetri_hsl_ranges[1];
                params[56] = p.lumetri_hsl_ranges[2];
                params[57] = p.lumetri_hsl_ranges[3];
                params[58] = p.lumetri_hsl_ranges[4];
                params[59] = p.lumetri_hsl_ranges[5];
                params[60] = p.lumetri_hsl_color[0];
                params[61] = p.lumetri_hsl_color[1];
                params[62] = p.lumetri_hsl_color[2];
                params[63] = p.lumetri_hsl_saturation;
                params[64] = p.lumetri_hsl_contrast;
                params[65] = p.lumetri_hsl_temperature;
                params[66] = p.lumetri_hsl_tint;
                params[67] = p.lumetri_hsl_denoise;
                params[68] = p.lumetri_hsl_blur;
                // The HSL key-mask feather as a FRACTION (0..1) — the canonical
                // hslSecondary.refine.feather control. It lives in the
                // l_hsl_d padding slot, so the uniform does not grow.
                params[69] = (p.lumetri_hsl_feather.clamp(0.0, 100.0) / 100.0) as f32;
                for i in 0..4 {
                    params[72 + i] = p.lumetri_rgb_curve_counts[i];
                }
                // RGB curve points: 4 channels × 8 points × (x, y), packed as
                // vec4 pairs (x0, y0, x1, y1) — matches l_rgb_pts[16].
                for i in 0..64 {
                    params[76 + i] = p.lumetri_rgb_curves[i];
                }
                params[140] = p.lumetri_hue_sat_counts[0];
                params[141] = p.lumetri_hue_sat_counts[1];
                params[142] = p.lumetri_hue_sat_counts[2];
                params[143] = p.lumetri_hue_sat_counts[3];
                params[144] = p.lumetri_hue_sat_counts[4];
                // Hue/sat points: 5 curves × 10 points × (x, y), vec4 pairs —
                // matches l_hs_pts[25].
                for i in 0..100 {
                    params[148 + i] = p.lumetri_hue_sat_curves[i];
                }
            }
            "asc-cdl" => {
                for i in 0..10 {
                    params[i] = p.asc_cdl[i];
                }
            }
            "brightness-contrast" => {
                params[0] = p.brightness;
                params[1] = p.contrast;
            }
            "levels" => {
                params[0] = p.levels_input_black;
                params[1] = p.levels_input_white;
                params[2] = p.levels_gamma;
                params[3] = p.levels_output_black;
                params[4] = p.levels_output_white;
            }
            "procamp" => {
                params[0] = p.procamp_brightness;
                params[1] = p.procamp_contrast;
                params[2] = p.procamp_saturation;
                params[3] = p.procamp_hue;
            }
            "posterize" => {
                params[0] = p.posterize_levels;
            }
            "video-limiter" => {
                params[0] = p.video_limiter_max_luma;
                params[1] = p.video_limiter_min_luma;
            }
            "lighting-effects" => {
                params[0] = p.lighting_intensity;
                params[1] = p.lighting_ambient;
                params[2] = p.lighting_light_type as f32;
                params[3] = p.lighting_light_color[0];
                params[4] = p.lighting_light_color[1];
                params[5] = p.lighting_light_color[2];
            }
            "glow" => {
                params[0] = p.glow_amount;
                params[1] = p.glow_radius;
            }
            "camera-blur" => {
                params[0] = p.camera_blur_percent;
            }
            "directional-blur" => {
                params[0] = p.directional_blur_angle;
                params[1] = p.directional_blur_length;
            }
            "unsharp-mask" => {
                params[0] = p.unsharp_amount;
                params[1] = p.unsharp_radius;
                params[2] = p.unsharp_threshold;
            }
            "reduce-interlace-flicker" => {
                params[0] = p.reduce_flicker_softness;
            }
            // â”€â”€ CSS-FX family: generic param packing â”€â”€
            // p0 opacity, p1 scale, p2 flip_x, p3/4 translate px, p5 rotate deg,
            // p6 blur px, p7 brightness, p8 saturation-1, p9 hue deg,
            // p10 mosaic px, p11 corner %, p12 vig amount, p13 vig mid,
            // p14 ring px, p15 spare, p16-18 ring RGB.
            "lens-distortion"
            | "magnify"
            | "mirror"
            | "offset"
            | "spherize"
            | "turbulent-displace"
            | "twirl"
            | "wave-warp"
            | "fi-camera-shake-fx"
            | "fi-alpha-fx"
            | "fi-blur-fx"
            | "fi-vignette-fx"
            | "fi-mosaic-fx"
            | "fi-rounded-crop-fx"
            | "fi-stroke-fx"
            | "fi-long-shadow-fx"
            | "fi-echo-glow-fx"
            | "fi-edge-glow-fx"
            | "fi-rgb-split-fx"
            | "fi-bokeh-blur-fx"
            | "fi-focus-blur-fx"
            | "fi-glint-fx"
            | "fi-light-leaks-fx"
            | "fi-volumetric-rays-fx"
            | "fi-wonder-glow-fx"
            // Plain aliases of the same CSS-FX kernel (Phase 1).
            | "edge-glow"
            | "wonder-glow"
            | "bokeh-blur"
            | "focus-blur"
            | "glint"
            | "light-leaks"
            | "rgb-split"
            | "volumetric-rays"
            | "echo-glow"
            | "camera-shake"
            | "long-shadow"
            | "mosaic"
            | "stroke"
            | "rounded-crop"
            | "vignette"
            | "alpha-glow" => {
                params[0] = p.fx_opacity;
                params[1] = p.fx_scale;
                params[2] = if p.fx_flip_x { 1.0 } else { 0.0 };
                params[3] = p.fx_translate[0];
                params[4] = p.fx_translate[1];
                params[5] = p.fx_rotate_deg;
                params[6] = p.blur_radius.max(0.0);
                params[7] = p.brightness;
                params[8] = p.saturation - 1.0;
                params[9] = p.hue_rotate_deg;
                params[10] = p.fx_mosaic_block;
                params[11] = p.fx_corner_radius_pct;
                params[12] = p.fx_vignette_amount;
                params[13] = p.fx_vignette_mid;
                params[14] = p.fx_ring_size_px;
                params[16] = p.fx_ring_color[0];
                params[17] = p.fx_ring_color[1];
                params[18] = p.fx_ring_color[2];
            }
            other_kind => {
                let _ = super::coverage::pack_extra_params(other_kind, p, &mut params);
            }
        }
        bytemuck::cast_slice(&params[..]).to_vec()
    }
}
