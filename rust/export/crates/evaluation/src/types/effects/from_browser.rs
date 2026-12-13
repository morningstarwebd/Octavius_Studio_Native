use super::*;
use std::collections::HashMap;

impl EffectParams {
    /// Normalize browser-space effect params (already keyframe-resolved,
    /// still in browser UI units) into canonical factor space.
    ///
    /// Browser semantics (from video-effects.ts controls):
    /// - brightness/contrast/saturation: percent, 0..200, 100 = identity
    /// - sepia `amount`: percent 0..100 → 0..1
    /// - invert `invertAmount`: percent 0..100 → 0..1
    /// - tint `tintAmount`: percent 0..100 → 0..1
    /// - gaussian-blur `bluriness`: px
    /// - hue-rotate `hueRotate`: degrees
    /// - color-balance `shadow*/midtone*/highlight*`: offset -100..100
    /// - extract `blackInput`/`whiteInput`: 0..255
    pub fn from_browser(kind: &str, browser: &HashMap<String, f64>) -> Self {
        let mut p = Self::default();
        let get = |k: &str, def: f64| browser.get(k).copied().unwrap_or(def);
        match kind {
            "brightness" => p.brightness = (get("brightness", 100.0) / 100.0) as f32,
            "contrast" => p.contrast = (get("contrast", 100.0) / 100.0) as f32,
            "saturate" | "saturation" => {
                p.saturation = (get("saturation", 100.0) / 100.0) as f32;
            }
            "hue-rotate" => p.hue_rotate_deg = get("hueRotate", 0.0) as f32,
            "sepia" => p.sepia = (get("amount", 100.0) / 100.0) as f32,
            "grayscale" => p.grayscale = (get("grayscale", 0.0) / 100.0).clamp(0.0, 1.0) as f32,
            "invert" => p.invert = (get("invertAmount", 100.0) / 100.0) as f32,
            "blur" | "gaussian-blur" => {
                p.blur_radius = get("bluriness", 0.0).max(get("radius", 0.0)) as f32;
                let dims = get("__gb_dimensions", 0.0);
                p.gaussian_dimensions = (dims.clamp(0.0, 2.0)) as f32;
                p.gaussian_repeat_edge = get("__gb_repeat_edge", 1.0) > 0.5;
            }
            "sharpen" => p.sharpen = (get("sharpenAmount", 0.0) / 100.0) as f32,
            "tint" => {
                // Duotone (matches the browser preview): luminance 0 maps to
                // tintBlack, luminance 1 maps to tintWhite, blended by amount.
                // mapBlack/mapWhite arrive as hex strings and are decoded into
                // tintBlackR/G/B + tintWhiteR/G/B by evaluate_effect.
                p.tint_black = [
                    get("tintBlackR", 0.0).clamp(0.0, 255.0) as f32,
                    get("tintBlackG", 0.0).clamp(0.0, 255.0) as f32,
                    get("tintBlackB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.tint_white = [
                    get("tintWhiteR", 255.0).clamp(0.0, 255.0) as f32,
                    get("tintWhiteG", 255.0).clamp(0.0, 255.0) as f32,
                    get("tintWhiteB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.tint_amount = (get("tintAmount", 100.0) / 100.0).clamp(0.0, 1.0) as f32;
                // Legacy multiply-tint fields stay identity so nothing else
                // accidentally applies them.
                p.tint = [255.0, 255.0, 255.0];
            }
            "color-balance" => {
                // Browser sliders are -100..100 percent; canonical offsets are
                // -1..1 so the same additive math works in 0..1 shader space.
                p.shadows = [
                    (get("shadowRed", 0.0) / 100.0) as f32,
                    (get("shadowGreen", 0.0) / 100.0) as f32,
                    (get("shadowBlue", 0.0) / 100.0) as f32,
                ];
                p.midtones = [
                    (get("midtoneRed", 0.0) / 100.0) as f32,
                    (get("midtoneGreen", 0.0) / 100.0) as f32,
                    (get("midtoneBlue", 0.0) / 100.0) as f32,
                ];
                p.highlights = [
                    (get("highlightRed", 0.0) / 100.0) as f32,
                    (get("highlightGreen", 0.0) / 100.0) as f32,
                    (get("highlightBlue", 0.0) / 100.0) as f32,
                ];
            }
            "extract" => {
                p.extract_black = get("blackInput", 0.0) as f32;
                p.extract_white = get("whiteInput", 255.0) as f32;
                p.extract_softness = get("softness", 0.0) as f32;
                p.extract_invert = get("invert", 0.0) > 0.5;
            }
            "ocx-color-grade" => {
                // Flat keys are filled by evaluate_effect's nested extraction
                // (LumetriColorPanel deep-merges nested objects). Saturation
                // arrives already normalized to factor space (1.0 = identity).
                p.lumetri = [
                    get("exposure", 0.0) as f32,
                    get("contrast", 0.0) as f32,
                    get("highlights", 0.0) as f32,
                    get("shadows", 0.0) as f32,
                    get("whites", 0.0) as f32,
                    get("blacks", 0.0) as f32,
                    get("saturation", 1.0) as f32,
                ];
                p.lumetri_temperature = get("temperature", 0.0) as f32;
                p.lumetri_tint = get("tint", 0.0) as f32;
                // Encoded by the string-select bridge in `effect_eval/bridges.rs`.
                // Unknown/unsupported wire values arrive as 0 (identity).
                p.lumetri_input_lut = get("__lumetri_input_lut", 0.0) as f32;

                // ── Phase B ──
                p.lumetri_wheel_shadows = [
                    get("wheelShadowR", 0.0) as f32,
                    get("wheelShadowG", 0.0) as f32,
                    get("wheelShadowB", 0.0) as f32,
                ];
                p.lumetri_wheel_midtones = [
                    get("wheelMidtoneR", 0.0) as f32,
                    get("wheelMidtoneG", 0.0) as f32,
                    get("wheelMidtoneB", 0.0) as f32,
                ];
                p.lumetri_wheel_highlights = [
                    get("wheelHighlightR", 0.0) as f32,
                    get("wheelHighlightG", 0.0) as f32,
                    get("wheelHighlightB", 0.0) as f32,
                ];
                p.lumetri_creative_look = get("__lumetri_creative_look", 0.0) as u8;
                p.lumetri_creative_look_intensity =
                    get("__lumetri_creative_look_intensity", 100.0) as f32;
                p.lumetri_creative_saturation = get("creativeSaturation", 100.0) as f32;
                p.lumetri_vibrance = get("creativeVibrance", 0.0) as f32;
                p.lumetri_faded_film = get("creativeFadedFilm", 0.0) as f32;
                p.lumetri_sharpen = get("creativeSharpen", 0.0) as f32;
                p.lumetri_shadow_tint = [
                    get("shadowTintR", 0.0) as f32,
                    get("shadowTintG", 0.0) as f32,
                    get("shadowTintB", 0.0) as f32,
                ];
                p.lumetri_highlight_tint = [
                    get("highlightTintR", 0.0) as f32,
                    get("highlightTintG", 0.0) as f32,
                    get("highlightTintB", 0.0) as f32,
                ];
                p.lumetri_tint_balance = get("tintBalance", 0.0) as f32;
                p.lumetri_vignette_enabled = get("vignetteEnabled", 0.0) > 0.5;
                p.lumetri_vignette_invert = get("vignette_invert", 0.0) > 0.5;
                p.lumetri_vignette_amount = get("vignette_amount", 0.0) as f32;
                p.lumetri_vignette_midpoint = get("vignette_midpoint", 50.0) as f32;
                p.lumetri_vignette_roundness = get("vignette_roundness", 0.0) as f32;
                p.lumetri_vignette_feather = get("vignette_feather", 50.0) as f32;
                p.lumetri_hsl_enabled = get("hslEnabled", 0.0) > 0.5;
                p.lumetri_hsl_invert = get("hslInvert", 0.0) > 0.5;
                p.lumetri_hsl_ranges = [
                    get("hslHueMin", 0.0) as f32,
                    get("hslHueMax", 360.0) as f32,
                    get("hslSatMin", 0.0) as f32,
                    get("hslSatMax", 100.0) as f32,
                    get("hslLumMin", 0.0) as f32,
                    get("hslLumMax", 100.0) as f32,
                ];
                p.lumetri_hsl_color = [
                    get("hslColorR", 0.0) as f32,
                    get("hslColorG", 0.0) as f32,
                    get("hslColorB", 0.0) as f32,
                ];
                p.lumetri_hsl_saturation = get("hslSaturation", 0.0) as f32;
                p.lumetri_hsl_contrast = get("hslContrast", 0.0) as f32;
                p.lumetri_hsl_temperature = get("hslTemperature", 0.0) as f32;
                p.lumetri_hsl_tint = get("hslTint", 0.0) as f32;
                p.lumetri_hsl_sharpen = get("hslSharpen", 0.0) as f32;
                p.lumetri_hsl_denoise = get("hslDenoise", 0.0) as f32;
                p.lumetri_hsl_blur = get("hslBlur", 0.0) as f32;
                // The key-mask feather, a percentage of the range width. The
                // default of 2 reproduces the retired hard-coded 2 %.
                p.lumetri_hsl_feather = (get("hslFeather", 2.0) as f32).clamp(0.0, 100.0);

                // RGB curve points (normalized 0..1, sorted, capped at 8 per
                // channel by the flattener).
                for ch in 0..4usize {
                    let n_key = format!("__lc_rgb_{ch}_n");
                    let count = get(&n_key, 0.0).min(8.0).max(0.0);
                    p.lumetri_rgb_curve_counts[ch] = count as f32;
                    for i in 0..8usize {
                        let x = get(&format!("__lc_rgb_{ch}_{i}_x"), 0.0).clamp(0.0, 1.0) as f32;
                        let y = get(&format!("__lc_rgb_{ch}_{i}_y"), 0.0).clamp(0.0, 1.0) as f32;
                        p.lumetri_rgb_curves[ch * 16 + i * 2] = x;
                        p.lumetri_rgb_curves[ch * 16 + i * 2 + 1] = y;
                    }
                }
                // Hue/sat curve points (raw 0..255 UI space, sorted, capped
                // at 10 per curve by the flattener).
                for ci in 0..5usize {
                    let n_key = format!("__lc_hs_{ci}_n");
                    let count = get(&n_key, 0.0).min(10.0).max(0.0);
                    p.lumetri_hue_sat_counts[ci] = count as f32;
                    for i in 0..10usize {
                        let x = get(&format!("__lc_hs_{ci}_{i}_x"), 0.0) as f32;
                        let y = get(&format!("__lc_hs_{ci}_{i}_y"), 128.0) as f32;
                        p.lumetri_hue_sat_curves[ci * 20 + i * 2] = x;
                        p.lumetri_hue_sat_curves[ci * 20 + i * 2 + 1] = y;
                    }
                }
            }
            "asc-cdl" => {
                p.asc_cdl = [
                    get("slopeR", 1.0) as f32,
                    get("slopeG", 1.0) as f32,
                    get("slopeB", 1.0) as f32,
                    get("offsetR", 0.0) as f32,
                    get("offsetG", 0.0) as f32,
                    get("offsetB", 0.0) as f32,
                    get("powerR", 1.0) as f32,
                    get("powerG", 1.0) as f32,
                    get("powerB", 1.0) as f32,
                    get("saturation", 1.0) as f32,
                ];
            }
            // ── Adjust family (browser offset-percent → canonical factor) ──
            "brightness-contrast" => {
                p.brightness = (1.0 + get("brightness", 0.0) / 100.0) as f32;
                p.contrast = (1.0 + get("contrast", 0.0) / 100.0) as f32;
            }
            "levels" => {
                p.levels_input_black = get("inputBlack", 0.0) as f32;
                p.levels_input_white = get("inputWhite", 255.0) as f32;
                p.levels_gamma = get("gamma", 1.0) as f32;
                p.levels_output_black = get("outputBlack", 0.0) as f32;
                p.levels_output_white = get("outputWhite", 255.0) as f32;
            }
            "procamp" => {
                p.procamp_brightness = (1.0 + get("brightness", 0.0) / 100.0) as f32;
                p.procamp_contrast = (1.0 + get("contrast", 0.0) / 100.0) as f32;
                p.procamp_saturation = (1.0 + get("saturation", 0.0) / 100.0) as f32;
                p.procamp_hue = get("hue", 0.0) as f32;
            }
            "posterize" => {
                p.posterize_levels = get("levels", 6.0) as f32;
            }
            "video-limiter" => {
                p.video_limiter_max_luma = get("maxLuma", 100.0) as f32;
                p.video_limiter_min_luma = get("minLuma", 0.0) as f32;
            }
            "lighting-effects" => {
                p.lighting_intensity = (get("intensity", 100.0) / 100.0) as f32;
                p.lighting_ambient = (get("ambientLight", 30.0) / 100.0) as f32;
                p.lighting_light_type = get("lightType", 0.0) as u32;
                p.lighting_light_color = [
                    get("lightColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("lightColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("lightColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "glow" => {
                p.glow_amount = (get("amount", 20.0) / 100.0) as f32;
                p.glow_radius = get("radius", 10.0) as f32;
            }
            // ── Blur & sharpen family ──
            "camera-blur" => {
                p.camera_blur_percent = get("blurPercent", 0.0) as f32;
            }
            "directional-blur" => {
                p.directional_blur_angle = get("angle", 0.0) as f32;
                p.directional_blur_length = get("blurLength", 10.0) as f32;
            }
            "unsharp-mask" => {
                p.unsharp_amount = (get("amount", 0.0) / 100.0) as f32;
                p.unsharp_radius = get("radius", 1.0) as f32;
                p.unsharp_threshold = get("threshold", 0.0) as f32;
            }
            "reduce-interlace-flicker" => {
                p.reduce_flicker_softness = get("softness", 0.0) as f32;
            }
            "bokeh-blur" => {
                p.bokeh_amount = get("amount", 60.0).max(0.0) as f32;
                p.bokeh_shape = get("__bokeh_shape", 4.0).clamp(0.0, 5.0) as f32;
                p.bokeh_rotation_deg = get("rotation", 0.0) as f32;
                p.bokeh_highlight = get("highlight", 50.0).clamp(0.0, 100.0) as f32;
                p.bokeh_threshold = get("threshold", 80.0).clamp(0.0, 100.0) as f32;
            }
            "channel-blur" => {
                p.channel_blur = [
                    get("red", 100.0).max(0.0) as f32,
                    get("green", 100.0).max(0.0) as f32,
                    get("blue", 100.0).max(0.0) as f32,
                    get("alpha", 100.0).max(0.0) as f32,
                ];
                p.channel_repeat_edge = get("__channel_repeat", 0.0) > 0.5;
                p.channel_dimensions = get("__channel_dimensions", 0.0).clamp(0.0, 2.0) as f32;
            }
            "compound-blur" => {
                p.compound_max = get("max", 100.0).max(0.0) as f32;
                p.compound_invert = get("__compound_invert", 0.0) > 0.5;
            }
            "focus-blur" => {
                p.focus_amount = get("amount", 100.0).max(0.0) as f32;
                p.focus_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.focus_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.focus_shape = get("__focus_shape", 0.0).clamp(0.0, 1.0) as f32;
                p.focus_angle_deg = get("angle", 0.0) as f32;
                p.focus_size_px = get("size", 1000.0).max(0.0) as f32;
                p.focus_feather_px = get("feather", 1000.0).max(1.0) as f32;
                p.focus_show = get("__focus_show", 0.0) > 0.5;
            }
            "ultra-key" => {
                p.ultra_key_color = [
                    get("keyColorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("keyColorG", 204.0).clamp(0.0, 255.0) as f32,
                    get("keyColorB", 51.0).clamp(0.0, 255.0) as f32,
                ];
                p.ultra_output = get("__ultra_output", 0.0).clamp(0.0, 2.0) as f32;
                p.ultra_setting = get("__ultra_setting", 0.0).clamp(0.0, 3.0) as f32;
                p.ultra_transparency = get("transparency", 45.0) as f32;
                p.ultra_highlight = get("highlight", 10.0) as f32;
                p.ultra_shadow = get("shadow", 50.0) as f32;
                p.ultra_tolerance = get("tolerance", 50.0) as f32;
                p.ultra_pedestal = get("pedestal", 10.0) as f32;
                p.ultra_choke = get("choke", 0.0) as f32;
                p.ultra_soften = get("soften", 0.0) as f32;
                p.ultra_spill = get("spill", 50.0) as f32;
                p.ultra_contrast = get("contrast", 0.0).clamp(0.0, 100.0) as f32;
                p.ultra_mid_point = get("mid_point", 50.0).clamp(0.0, 100.0) as f32;
                p.ultra_desaturate = get("desaturate", 25.0).clamp(0.0, 100.0) as f32;
                p.ultra_spill_range = get("range", 50.0).clamp(0.0, 100.0) as f32;
                p.ultra_spill_luma = get("spill_luma", 50.0).clamp(0.0, 100.0) as f32;
                p.ultra_cc_saturation = get("cc_saturation", 100.0).clamp(0.0, 200.0) as f32;
                p.ultra_cc_hue = get("cc_hue", 0.0).clamp(-180.0, 180.0) as f32;
                p.ultra_cc_luminance = get("cc_luminance", 100.0).clamp(0.0, 200.0) as f32;
            }
            "color-key" => {
                p.color_key_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.color_tolerance = get("tolerance", 0.0).clamp(0.0, 255.0) as f32;
                p.color_feather = get("feather", 0.0).clamp(0.0, 50.0) as f32;
            }
            "luma-key" => {
                p.luma_threshold = get("threshold", 0.0).clamp(0.0, 100.0) as f32;
                p.luma_cutoff = get("cutoff", 0.0).clamp(0.0, 100.0) as f32;
            }
            // ── Wave 1: image-control / alpha / flips / logo ──
            "black-white" => {}
            "horizontal-flip" => {}
            "vertical-flip" => {}
            "color-pass" => {
                p.pass_key_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.pass_similarity = get("similarity", 10.0).clamp(0.0, 100.0) as f32;
                p.pass_reverse = get("__pass_reverse", 0.0) > 0.5;
            }
            "gamma-correction" => {
                p.gamma_value = get("gamma", 10.0).clamp(1.0, 28.0) as f32;
            }
            "channel-mix" => {
                p.mix_matrix = [
                    get("rr", 100.0) as f32,
                    get("rg", 0.0) as f32,
                    get("rb", 0.0) as f32,
                    get("rc", 0.0) as f32,
                    get("gr", 0.0) as f32,
                    get("gg", 100.0) as f32,
                    get("gb", 0.0) as f32,
                    get("gc", 0.0) as f32,
                    get("br", 0.0) as f32,
                    get("bg", 0.0) as f32,
                    get("bb", 100.0) as f32,
                    get("bc", 0.0) as f32,
                ];
                p.mix_mono = get("__mix_mono", 0.0) > 0.5;
            }
            "color-replace" => {
                p.replace_similarity = get("similarity", 10.0).clamp(0.0, 100.0) as f32;
                p.replace_solid = get("__replace_solid", 0.0) > 0.5;
                p.replace_target = [
                    get("targetR", 255.0).clamp(0.0, 255.0) as f32,
                    get("targetG", 0.0).clamp(0.0, 255.0) as f32,
                    get("targetB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.replace_color = [
                    get("replaceR", 0.0).clamp(0.0, 255.0) as f32,
                    get("replaceG", 0.0).clamp(0.0, 255.0) as f32,
                    get("replaceB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "alpha-adjust" => {
                p.alpha_opacity = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.alpha_ignore = get("__alpha_ignore", 0.0) > 0.5;
                p.alpha_invert = get("__alpha_invert", 0.0) > 0.5;
                p.alpha_mask_only = get("__alpha_mask_only", 0.0) > 0.5;
            }
            "logo-cutout" => {
                p.logo_bg = get("__logo_bg", 0.0).clamp(0.0, 2.0) as f32;
                p.logo_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.logo_threshold = get("threshold", 5.0).clamp(0.0, 100.0) as f32;
                p.logo_softness = get("softness", 10.0).clamp(0.0, 100.0) as f32;
                p.logo_unmult = get("__logo_unmult", 1.0) > 0.5;
                p.logo_invert = get("__logo_invert", 0.0) > 0.5;
            }
            // ── Wave 3: stylize + stroke (donor 1:1 param ids) ──
            "brush-strokes" => {
                p.brush_angle_deg = get("angle", 135.0) as f32;
                p.brush_size = get("size", 2.0).max(0.0) as f32;
                p.brush_length = get("length", 10.0).max(0.0) as f32;
                p.brush_density = get("density", 1.0).max(0.0) as f32;
                p.brush_randomness = get("randomness", 1.0).max(0.0) as f32;
                p.brush_surface = get("__brush_surface", 0.0).clamp(0.0, 3.0) as f32;
                p.brush_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "color-emboss" => {
                p.emboss_dir_deg = get("direction", 45.0) as f32;
                p.emboss_relief = get("relief", 1.0).max(0.0) as f32;
                p.emboss_contrast = get("contrast", 100.0).max(0.0) as f32;
                p.emboss_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "roughen-edges" => {
                p.rough_edge_type = get("__rough_edge_type", 0.0).clamp(0.0, 7.0) as f32;
                p.rough_edge_color = [
                    get("edgeColorR", 204.0).clamp(0.0, 255.0) as f32,
                    get("edgeColorG", 128.0).clamp(0.0, 255.0) as f32,
                    get("edgeColorB", 51.0).clamp(0.0, 255.0) as f32,
                ];
                p.rough_border_px = get("border", 8.0).max(0.0) as f32;
                p.rough_sharp = get("sharpness", 1.0).max(0.0) as f32;
                p.rough_influence = get("influence", 1.0).clamp(0.0, 1.0) as f32 * 100.0;
                p.rough_scale_pct = get("scale", 100.0).clamp(10.0, 1000.0) as f32;
                p.rough_stretch = get("stretch", 0.0).clamp(-10.0, 10.0) as f32;
                p.rough_off_x = get("offsetX", 0.0) as f32;
                p.rough_off_y = get("offsetY", 0.0) as f32;
                p.rough_complexity = get("complexity", 2.0).clamp(1.0, 10.0) as f32;
                p.rough_evolution_deg = get("evolution", 0.0) as f32;
                p.rough_seed = get("seed", 0.0).max(0.0) as f32;
            }
            "mosaic" => {
                p.mosaic_bx = get("horizontal", 10.0).max(1.0) as f32;
                p.mosaic_by = get("vertical", 10.0).max(1.0) as f32;
                p.mosaic_soft = get("softness", 0.0).clamp(0.0, 100.0) as f32;
            }
            "find-edges" => {
                p.edge_invert = get("__edge_invert", 0.0) > 0.5;
                p.edge_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "strobe" => {
                p.strobe_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.strobe_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
                // strobe_on is eval-time only (clip-local gate in
                // evaluate_effect); from_browser keeps the default off.
            }
            "stroke" => {
                p.stroke_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.stroke_width_px = get("width", 4.0).max(0.0) as f32;
                p.stroke_position = get("__stroke_position", 0.0).clamp(0.0, 2.0) as f32;
                p.stroke_opacity = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.stroke_only = get("__stroke_only", 0.0) > 0.5;
            }
            // ── Wave 3 Batch 2: lights (donor 1:1 param ids) ──
            "echo-glow" => {
                p.echo_threshold = get("threshold", 60.0).clamp(0.0, 100.0) as f32;
                p.echo_count = get("echoes", 4.0).clamp(1.0, 12.0) as f32;
                p.echo_radius_px = get("radius", 12.0).max(0.0) as f32;
                p.echo_spread = get("spread", 1.8).max(1.0) as f32;
                p.echo_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.echo_decay = get("decay", 50.0).clamp(0.0, 100.0) as f32;
                p.echo_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 217.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 153.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "edge-glow" => {
                p.edge_threshold = get("threshold", 20.0).clamp(0.0, 100.0) as f32;
                p.edge_width_px = get("width", 2.0).max(0.0) as f32;
                p.edge_radius_px = get("radius", 10.0).max(0.0) as f32;
                p.edge_intensity = get("intensity", 150.0).max(0.0) as f32;
                p.edge_color = [
                    get("colorR", 77.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 204.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.edge_only = get("__edge_only", 0.0) > 0.5;
            }
            "glint" => {
                p.glint_threshold = get("threshold", 75.0).clamp(0.0, 100.0) as f32;
                p.glint_rays = get("__glint_rays", 1.0).clamp(0.0, 3.0) as f32;
                p.glint_length_px = get("length", 60.0).max(0.0) as f32;
                p.glint_rotation_deg = get("rotation", 45.0) as f32;
                p.glint_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.glint_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.glint_colorize = get("colorize", 0.0).clamp(0.0, 100.0) as f32;
            }
            "light-leaks" => {
                p.leaks_c1 = [
                    get("c1R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c1G", 115.0).clamp(0.0, 255.0) as f32,
                    get("c1B", 26.0).clamp(0.0, 255.0) as f32,
                ];
                p.leaks_c2 = [
                    get("c2R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c2G", 38.0).clamp(0.0, 255.0) as f32,
                    get("c2B", 89.0).clamp(0.0, 255.0) as f32,
                ];
                p.leaks_intensity = get("intensity", 70.0).clamp(0.0, 100.0) as f32;
                p.leaks_scale_pct = get("scale", 100.0).clamp(10.0, 1000.0) as f32;
                p.leaks_direction_deg = get("direction", 30.0) as f32;
                p.leaks_seed = get("seed", 0.0).max(0.0) as f32;
                p.leaks_mode = get("__leaks_mode", 0.0).clamp(0.0, 2.0) as f32;
            }
            "rgb-split" => {
                p.rgb_radial = get("__rgb_radial", 0.0) > 0.5;
                p.rgb_amount_px = get("amount", 10.0).max(0.0) as f32;
                p.rgb_angle_deg = get("angle", 0.0) as f32;
                p.rgb_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.rgb_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.rgb_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "volumetric-rays" => {
                p.vol_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.vol_cy_pct = get("centerY", 25.0).clamp(0.0, 100.0) as f32;
                p.vol_threshold = get("threshold", 60.0).clamp(0.0, 100.0) as f32;
                p.vol_length_pct = get("length", 50.0).clamp(0.0, 100.0) as f32;
                p.vol_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.vol_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 242.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 204.0).clamp(0.0, 255.0) as f32,
                ];
                p.vol_only = get("__vol_only", 0.0) > 0.5;
            }
            "wonder-glow" => {
                p.wonder_threshold = get("threshold", 60.0).clamp(0.0, 100.0) as f32;
                p.wonder_radius_px = get("radius", 25.0).max(0.0) as f32;
                p.wonder_intensity = get("intensity", 100.0).max(0.0) as f32;
                p.wonder_saturation = get("saturation", 100.0).max(0.0) as f32;
                p.wonder_use_color = get("__wonder_use_color", 0.0) > 0.5;
                p.wonder_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 204.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 128.0).clamp(0.0, 255.0) as f32,
                ];
                p.wonder_screen = get("__wonder_screen", 0.0) > 0.5;
            }
            "lens-flare" => {
                p.flare_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.flare_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.flare_brightness = get("brightness", 100.0).clamp(0.0, 300.0) as f32;
                p.flare_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
                p.flare_lens_type = get("__flare_lens_type", 0.0).clamp(0.0, 3.0) as f32;
                p.flare_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 230.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 191.0).clamp(0.0, 255.0) as f32,
                ];
                p.flare_size_pct = get("size", 100.0).clamp(10.0, 400.0) as f32;
                p.flare_ghosts = get("ghosts", 3.0).clamp(0.0, 8.0) as f32;
            }
            // ── Wave 3 Batch 3: generate + perspective (donor 1:1 ids) ──
            "gradient" => {
                p.grad_start_x_pct = get("startX", 50.0).clamp(0.0, 100.0) as f32;
                p.grad_start_y_pct = get("startY", 0.0).clamp(0.0, 100.0) as f32;
                p.grad_start_color = [
                    get("startColorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.grad_end_x_pct = get("endX", 50.0).clamp(0.0, 100.0) as f32;
                p.grad_end_y_pct = get("endY", 100.0).clamp(0.0, 100.0) as f32;
                p.grad_end_color = [
                    get("endColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.grad_shape = get("__grad_shape", 0.0).clamp(0.0, 3.0) as f32;
                p.grad_scatter = get("scatter", 0.0).clamp(0.0, 100.0) as f32;
                p.grad_midpoint = get("midpoint", 50.0).clamp(1.0, 99.0) as f32;
                p.grad_blend = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "four-color-gradient" => {
                p.four_c1 = [
                    get("c1R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c1G", 255.0).clamp(0.0, 255.0) as f32,
                    get("c1B", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_c2 = [
                    get("c2R", 0.0).clamp(0.0, 255.0) as f32,
                    get("c2G", 255.0).clamp(0.0, 255.0) as f32,
                    get("c2B", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_c3 = [
                    get("c3R", 255.0).clamp(0.0, 255.0) as f32,
                    get("c3G", 0.0).clamp(0.0, 255.0) as f32,
                    get("c3B", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_c4 = [
                    get("c4R", 0.0).clamp(0.0, 255.0) as f32,
                    get("c4G", 0.0).clamp(0.0, 255.0) as f32,
                    get("c4B", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.four_blend = get("blend", 100.0).clamp(1.0, 1000.0) as f32;
                p.four_opacity = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "long-shadow" => {
                p.long_angle_deg = get("angle", 135.0) as f32;
                p.long_length_px = get("length", 100.0).max(0.0) as f32;
                p.long_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.long_opacity = get("opacity", 50.0).clamp(0.0, 100.0) as f32;
                p.long_fade = get("__long_fade", 1.0) > 0.5;
                p.long_only = get("__long_only", 0.0) > 0.5;
            }
            "drop-shadow" => {
                p.drop_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.drop_opacity = get("opacity", 50.0).clamp(0.0, 100.0) as f32;
                p.drop_direction_deg = get("direction", 135.0) as f32;
                p.drop_distance_px = get("distance", 5.0).max(0.0) as f32;
                p.drop_softness = get("softness", 0.0).max(0.0) as f32;
                p.drop_only = get("__drop_only", 0.0) > 0.5;
            }
            "basic-3d" => {
                p.basic_swivel_deg = get("swivel", 0.0) as f32;
                p.basic_tilt_deg = get("tilt", 0.0) as f32;
                p.basic_distance = get("distance", 0.0) as f32;
            }
            // ── Transform presets (donor 1:1 ids) ──
            "grow" => {
                p.grow_scale_pct = get("__grow_scale", 100.0) as f32;
                p.grow_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.grow_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
            }
            "shrink" => {
                p.shrink_scale_pct = get("__shrink_scale", 100.0) as f32;
                p.shrink_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.shrink_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
            }
            "move" => {
                p.move_from_x = get("fromX", -100.0) as f32;
                p.move_from_y = get("fromY", 0.0) as f32;
                p.move_to_x = get("toX", 0.0) as f32;
                p.move_to_y = get("toY", 0.0) as f32;
                p.move_easing = get("__move_easing", 3.0).clamp(0.0, 3.0) as f32;
                p.move_progress = get("__move_progress", 0.0).clamp(0.0, 1.0) as f32;
                p.move_blur = get("motionBlur", 0.0).clamp(0.0, 100.0) as f32;
                p.move_span = get("__move_span", 0.0).max(0.0) as f32;
            }
            "spin" => {
                p.spin_angle_deg = get("__spin_angle", 0.0) as f32;
                p.spin_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.spin_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.spin_scale_pct = get("scale", 100.0).clamp(1.0, 1000.0) as f32;
            }
            "wiggle" => {
                p.wiggle_t = get("__wiggle_t", 0.0);
                p.wiggle_seed = get("seed", 0.0).max(0.0) as f32;
                p.wiggle_amount_px = get("amount", 20.0).max(0.0) as f32;
                p.wiggle_rotation_deg = get("rotation", 0.0).max(0.0) as f32;
                p.wiggle_scale_pct = get("scale", 0.0).clamp(0.0, 100.0) as f32;
                p.wiggle_dims = get("__wiggle_dims", 0.0).clamp(0.0, 2.0) as f32;
            }
            "camera-shake" => {
                p.shake_t0 = get("__shake_t0", 0.0);
                p.shake_freq = get("frequency", 4.0).clamp(0.1, 60.0) as f32;
                p.shake_seed = get("seed", 0.0).max(0.0) as f32;
                p.shake_amount_px = get("amount", 20.0).max(0.0) as f32;
                p.shake_rotation_deg = get("rotation", 1.0).max(0.0) as f32;
                p.shake_zoom_pct = get("zoom", 5.0).clamp(0.0, 100.0) as f32;
                p.shake_octaves = get("complexity", 3.0).clamp(1.0, 6.0) as f32;
                p.shake_blur = get("motionBlur", 0.0).clamp(0.0, 100.0) as f32;
                p.shake_fps = get("__shake_fps", 30.0).clamp(1.0, 240.0) as f32;
            }
            "rotate-3d" => {
                p.rot3d_ax_deg = get("rotX", 0.0) as f32;
                p.rot3d_ay_deg = get("rotY", 0.0) as f32;
                p.rot3d_az_deg = get("rotZ", 0.0) as f32;
                p.rot3d_z = get("z", 0.0) as f32;
                p.rot3d_persp = get("perspective", 50.0).clamp(0.0, 100.0) as f32;
                p.rot3d_hide_back = get("__rot3d_hide_back", 0.0) > 0.5;
            }
            // ── Wave 3 Batch 4 donors (vendor/color.rs) ──
            "vignette" => {
                p.vignette_amount = get("amount", -50.0).clamp(-100.0, 100.0) as f32;
                p.vignette_midpoint = get("midpoint", 50.0).clamp(0.0, 100.0) as f32;
                p.vignette_roundness = get("roundness", 0.0).clamp(-100.0, 100.0) as f32;
                p.vignette_feather = get("feather", 50.0).clamp(0.0, 100.0) as f32;
                p.vignette_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "cineon-converter" => {
                p.cineon_mode = get("__cineon_mode", 0.0);
                p.cineon_black10 = get("black10", 95.0).clamp(0.0, 1023.0);
                let white = get("white10", 685.0).clamp(0.0, 1023.0);
                p.cineon_white10 = white.max(p.cineon_black10 + 1.0);
                p.cineon_black_internal = get("blackInternal", 0.0).clamp(0.0, 255.0);
                p.cineon_white_internal = get("whiteInternal", 255.0).clamp(0.0, 255.0);
                p.cineon_gamma = get("gamma", 1.7).max(0.1);
                p.cineon_rolloff = get("rolloff", 20.0).clamp(0.0, 255.0);
            }
            "noise" => {
                p.noise_amount = get("amount", 10.0).clamp(0.0, 100.0) as f32;
                p.noise_colored = get("__noise_color", 0.0) > 0.5;
                p.noise_clip = get("__noise_clip", 0.0) > 0.5;
                p.noise_grain_size = get("grainSize", 1.0).max(1.0) as f32;
                // Donor `cx.seconds` — resolved time, not wall clock.
                p.noise_t = get("__noise_t", 0.0);
            }
            // ── Wave 3 Batch 4 donors (vendor/rounded_crop.rs, clone.rs,
            // vendor/auto_align.rs) ──
            "rounded-crop" => {
                p.rp_left = get("left", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_top = get("top", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_right = get("right", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_bottom = get("bottom", 0.0).clamp(0.0, 100.0) as f32;
                p.rp_radius = get("radius", 40.0).max(0.0) as f32;
                p.rp_feather = get("feather", 0.0).max(0.0) as f32;
                p.rp_border = get("border", 0.0).max(0.0) as f32;
                p.rp_border_color = [
                    get("borderColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("borderColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("borderColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "clone" => {
                p.clone_columns = get("columns", 2.0).clamp(1.0, 16.0);
                p.clone_rows = get("rows", 1.0).clamp(1.0, 16.0);
                p.clone_gap = get("gap", 0.0).max(0.0) as f32;
                p.clone_mirror = get("__clone_mirror", 0.0) > 0.5;
            }
            "auto-align" => {
                p.aa_horizontal = get("__aa_horizontal", 2.0).clamp(0.0, 3.0);
                p.aa_vertical = get("__aa_vertical", 2.0).clamp(0.0, 3.0);
                p.aa_margin_x = get("marginX", 0.0).max(0.0) as f32;
                p.aa_margin_y = get("marginY", 0.0).max(0.0) as f32;
            }
            "spacer" => {
                p.spacer_left = get("left", 40.0).max(0.0) as f32;
                p.spacer_top = get("top", 40.0).max(0.0) as f32;
                p.spacer_right = get("right", 40.0).max(0.0) as f32;
                p.spacer_bottom = get("bottom", 40.0).max(0.0) as f32;
                p.spacer_uniform = get("__spacer_uniform", 1.0) > 0.5;
                p.spacer_radius = get("radius", 0.0).max(0.0) as f32;
                p.spacer_fill = get("__spacer_fill", 0.0) > 0.5;
                p.spacer_color = [
                    get("colorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
            }
            "linear-wipe" => {
                p.linear_wipe_completion_pct = get("completion", 0.0).clamp(0.0, 100.0) as f32;
                p.linear_wipe_angle_deg = get("angle", 90.0) as f32;
                p.linear_wipe_feather_px = get("feather", 0.0).max(0.0) as f32;
            }
            // ── CSS-FX family: distort + Octavius looks ──
            // Each arm reproduces the exact buildFilter math from
            // video-effects.ts (the preview's rendering contract).
            "lens-distortion" => {
                // True warp params (donor 1:1). Legacy fx_* writes kept so
                // the GPU generic path renders exactly as before.
                let curv = get("curvature", 0.0);
                p.lens_curvature = curv as f32;
                p.lens_h_dec = get("horizontalDecentering", 0.0) as f32;
                p.lens_v_dec = get("verticalDecentering", 0.0) as f32;
                p.fx_scale = (1.0 + curv * 0.005) as f32;
                if curv > 0.0 {
                    p.fx_corner_radius_pct = (curv * 0.5) as f32;
                }
            }
            "magnify" => {
                p.mag_pct = get("magnification", 100.0) as f32;
                p.mag_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.mag_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.mag_size_px = get("size", 100.0).max(0.0) as f32;
                p.mag_square = get("__mag_shape", 0.0) > 0.5;
                p.mag_feather_px = get("feather", 0.0).max(0.0) as f32;
                p.mag_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.mag_mode = get("__mag_mode", 0.0).clamp(0.0, 4.0) as f32;
                p.fx_scale = (get("magnification", 100.0) / 100.0) as f32;
            }
            "mirror" => {
                let angle = get("reflectionAngle", 0.0);
                p.mirror_angle_deg = angle as f32;
                p.mirror_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.mirror_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.fx_flip_x = angle >= 90.0 && angle <= 270.0;
            }
            "offset" => {
                p.offset_shift_x = get("shiftX", 0.0) as f32;
                p.offset_shift_y = get("shiftY", 0.0) as f32;
                p.offset_blend_pct = get("blend", 0.0).clamp(0.0, 100.0) as f32;
                p.fx_translate = [get("shiftX", 0.0) as f32, get("shiftY", 0.0) as f32];
            }
            "spherize" => {
                let r = get("radius", 100.0);
                p.spherize_radius_pct = r as f32;
                p.spherize_axis = get("__spherize_axis", 0.0).clamp(0.0, 2.0) as f32;
                p.spherize_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.spherize_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.fx_scale = (1.0 + r * 0.003) as f32;
                p.fx_corner_radius_pct = (r.abs() * 0.5) as f32;
            }
            "turbulent-displace" => {
                p.turb_kind = get("__turb_kind", 0.0).clamp(0.0, 8.0) as f32;
                p.turb_amount = get("displacement", 50.0) as f32;
                p.turb_size = get("size", 50.0).max(0.5) as f32;
                // New point controls win when present; otherwise the legacy
                // scalar keeps its exact historical behavior.
                p.turb_offset_point =
                    browser.contains_key("offsetX") || browser.contains_key("offsetY");
                p.turb_offset_x_pct = get("offsetX", 50.0).clamp(0.0, 100.0) as f32;
                p.turb_offset_y_pct = get("offsetY", 50.0).clamp(0.0, 100.0) as f32;
                p.turb_offset = get("offset", 0.0) as f32;
                p.turb_complexity = get("complexity", 1.0).clamp(1.0, 10.0) as f32;
                p.turb_evolution_deg = get("evolution", 0.0) as f32;
                p.turb_cycle = get("__turb_cycle", 0.0) > 0.5;
                p.turb_cycle_revs = get("cycleRevs", 1.0).max(1.0) as f32;
                p.turb_seed = get("seed", 1.0).max(0.0) as f32;
                p.turb_pinning = get("__turb_pinning", 1.0).clamp(0.0, 3.0) as f32;
                p.blur_radius = (get("displacement", 50.0) * 0.02) as f32;
            }
            "twirl" => {
                // True warp params for the CPU kernel (angle 0 / radius 0 =
                // identity). The legacy fx_* writes are kept so the GPU
                // generic path renders exactly as before this change.
                let angle = get("angle", 0.0);
                p.twirl_angle_deg = angle as f32;
                p.twirl_radius_px = get("radius", 100.0).max(0.0) as f32;
                p.twirl_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.twirl_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.fx_rotate_deg = (angle * 0.1) as f32;
                p.fx_scale = (1.0 + angle.abs() * 0.0002) as f32;
            }
            "wave-warp" => {
                // True warp params; phase resolved per-frame in
                // `evaluate_effect` (needs clip time). Legacy blur write kept
                // for the GPU generic path.
                p.wave_height_px = get("waveHeight", 50.0) as f32;
                p.wave_width_px = get("waveWidth", 120.0).max(1.0) as f32;
                p.wave_dir_deg = get("direction", 90.0) as f32;
                p.wave_speed = get("waveSpeed", 1.0) as f32;
                p.wave_phase_deg = get("phase", 0.0) as f32;
                p.wave_shape = get("__wave_shape", 0.0).clamp(0.0, 3.0) as f32;
                p.blur_radius = (get("waveHeight", 50.0) * 0.01) as f32;
            }
            // ── Temporal (Phase 6 donor ports: vendor/temporal.rs) ──
            "posterize-time" => {
                // Donor `rate`: fps 0.1..99, default 12 (vfx.rs:628).
                p.posterize_rate = get("rate", 12.0).clamp(0.1, 99.0);
            }
            "echo" => {
                // Donor temporal Echo (NOT Echo Glow): time seconds −2..2
                // (default −0.033), count 0..30 (default 1), start intensity
                // 0..1 (default 1), decay 0..2 (default 1), operator index
                // (vfx.rs:806-815; the string select is encoded upstream).
                p.echo_op_time = get("time", -0.033).clamp(-2.0, 2.0);
                p.echo_op_count = get("count", 1.0).clamp(0.0, 30.0);
                p.echo_op_start = get("startIntensity", 1.0).clamp(0.0, 1.0) as f32;
                p.echo_op_decay = get("decay", 1.0).clamp(0.0, 2.0) as f32;
                p.echo_op_operator = get("__echo_operator", 0.0).clamp(0.0, 6.0);
            }
            // ── Batch-8 text burn-in (vendor/adopted.rs) ──
            "simple-text" => {
                p.simple_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.simple_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.simple_size_px = get("size", 64.0).max(2.0) as f32;
                p.simple_align = get("__simple_align", 1.0).clamp(0.0, 2.0) as f32;
                p.simple_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.simple_bg_opacity_pct = get("backgroundOpacity", 0.0).clamp(0.0, 100.0) as f32;
            }
            "timecode" => {
                p.timecode_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.timecode_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.timecode_size_pct = get("size", 15.0).clamp(0.0, 100.0) as f32;
                p.timecode_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "clip-name" => {
                p.clipname_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.clipname_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.clipname_size_pct = get("size", 15.0).clamp(0.0, 100.0) as f32;
            }
            "lightning" => {
                p.lightning_start_x_pct = get("startX", 10.0).clamp(0.0, 100.0) as f32;
                p.lightning_start_y_pct = get("startY", 10.0).clamp(0.0, 100.0) as f32;
                p.lightning_end_x_pct = get("endX", 90.0).clamp(0.0, 100.0) as f32;
                p.lightning_end_y_pct = get("endY", 90.0).clamp(0.0, 100.0) as f32;
                p.lightning_segments = get("segments", 7.0).clamp(1.0, 100.0) as f32;
                p.lightning_amplitude_pct = get("amplitude", 10.0).clamp(0.0, 100.0) as f32;
                p.lightning_detail = get("detail", 2.0).clamp(0.0, 6.0) as f32;
                p.lightning_detail_amp = get("detailAmplitude", 0.3).clamp(0.0, 1.0) as f32;
                p.lightning_branching = get("branching", 0.3).clamp(0.0, 1.0) as f32;
                p.lightning_speed = get("speed", 10.0).max(0.0) as f32;
                p.lightning_width_px = get("width", 10.0).max(0.5) as f32;
                p.lightning_core = get("core", 0.4).clamp(0.0, 1.0) as f32;
                p.lightning_outside = [
                    get("outsideR", 89.0).clamp(0.0, 255.0) as f32,
                    get("outsideG", 77.0).clamp(0.0, 255.0) as f32,
                    get("outsideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.lightning_inside = [
                    get("insideR", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideG", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.lightning_seed = get("seed", 0.0).max(0.0) as f32;
                p.lightning_mode = get("__lightning_mode", 1.0).clamp(0.0, 4.0) as f32;
            }
            "metadata-burnin" => {
                p.burnin_source = get("__burnin_source", 0.0).clamp(0.0, 2.0) as f32;
                p.burnin_align = get("__burnin_align", 0.0).clamp(0.0, 7.0) as f32;
                p.burnin_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.burnin_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.burnin_size_pct = get("size", 6.0).clamp(0.0, 100.0) as f32;
                p.burnin_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.burnin_opacity_pct = get("opacity", 60.0).clamp(0.0, 100.0) as f32;
            }
            // ── Batch-7 stylize adoptions (vendor/adopted.rs) ──
            "ellipse" => {
                p.ellipse_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.ellipse_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.ellipse_width_px = get("width", 200.0).max(1.0) as f32;
                p.ellipse_height_px = get("height", 200.0).max(1.0) as f32;
                p.ellipse_thickness_px = get("thickness", 8.0).max(0.5) as f32;
                p.ellipse_softness_pct = get("softness", 15.0).clamp(0.0, 100.0) as f32;
                p.ellipse_inside = [
                    get("insideR", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideG", 255.0).clamp(0.0, 255.0) as f32,
                    get("insideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.ellipse_outside = [
                    get("outsideR", 0.0).clamp(0.0, 255.0) as f32,
                    get("outsideG", 128.0).clamp(0.0, 255.0) as f32,
                    get("outsideB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.ellipse_composite = get("__ellipse_composite", 0.0) > 0.5;
            }
            "checkerboard" => {
                p.checker_anchor_x_pct = get("anchorX", 0.0).clamp(0.0, 100.0) as f32;
                p.checker_anchor_y_pct = get("anchorY", 0.0).clamp(0.0, 100.0) as f32;
                p.checker_width_px = get("width", 64.0).max(1.0) as f32;
                p.checker_height_px = get("height", 64.0).max(1.0) as f32;
                p.checker_square = get("__checker_square", 1.0) > 0.5;
                p.checker_feather_px = get("feather", 0.0).max(0.0) as f32;
                p.checker_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.checker_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.checker_mode = get("__checker_mode", 0.0).clamp(0.0, 5.0) as f32;
            }
            "cell-pattern" => {
                p.cell_pattern = get("__cell_pattern", 0.0).clamp(0.0, 7.0) as f32;
                p.cell_invert = get("__cell_invert", 0.0) > 0.5;
                p.cell_contrast_pct = get("contrast", 100.0).max(0.0) as f32;
                p.cell_overflow = get("__cell_overflow", 0.0).clamp(0.0, 2.0) as f32;
                p.cell_disperse = get("disperse", 1.0).clamp(0.0, 1.5) as f32;
                p.cell_size_px = get("size", 60.0).max(1.0) as f32;
                p.cell_offset_x_px = get("offsetX", 0.0) as f32;
                p.cell_offset_y_px = get("offsetY", 0.0) as f32;
                p.cell_evolution_deg = get("evolution", 0.0) as f32;
                p.cell_seed = get("seed", 0.0).max(0.0) as f32;
            }
            "paint-bucket" => {
                p.paint_point_x_pct = get("pointX", 50.0).clamp(0.0, 100.0) as f32;
                p.paint_point_y_pct = get("pointY", 50.0).clamp(0.0, 100.0) as f32;
                p.paint_selector = get("__paint_selector", 0.0).clamp(0.0, 3.0) as f32;
                p.paint_tolerance = get("tolerance", 10.0).clamp(0.0, 255.0) as f32;
                p.paint_invert = get("__paint_invert", 0.0) > 0.5;
                p.paint_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.paint_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
                p.paint_mode = get("__paint_mode", 0.0).clamp(0.0, 4.0) as f32;
            }
            "bevel-alpha" => {
                p.bevel_thickness_px = get("thickness", 2.0).max(0.0) as f32;
                p.bevel_angle_deg = get("angle", -60.0) as f32;
                p.bevel_intensity_pct = get("intensity", 40.0).clamp(0.0, 100.0) as f32;
            }
            "alpha-glow" => {
                p.aglow_radius = get("glow", 30.0).max(0.0) as f32;
                p.aglow_brightness = get("brightness", 252.0).clamp(0.0, 255.0) as f32;
                p.aglow_start = [
                    get("startColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("startColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("startColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.aglow_end = [
                    get("endColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.aglow_use_end = get("__aglow_use_end", 0.0) > 0.5;
                p.aglow_fade_out = get("__aglow_fade_out", 1.0) > 0.5;
            }
            "block-dissolve" => {
                p.block_completion_pct = get("completion", 0.0).clamp(0.0, 100.0) as f32;
                p.block_w_px = get("blockW", 1.0).max(1.0) as f32;
                p.block_h_px = get("blockH", 1.0).max(1.0) as f32;
                p.block_feather_pct = get("feather", 0.0).clamp(0.0, 100.0) as f32;
                p.block_soft = get("__block_soft", 1.0) > 0.5;
            }
            // ── Batch-6 gpufx adoptions (vendor/adopted.rs) ──
            "crop" => {
                p.crop_left_pct = get("left", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_top_pct = get("top", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_right_pct = get("right", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_bottom_pct = get("bottom", 0.0).clamp(0.0, 100.0) as f32;
                p.crop_zoom = get("__crop_zoom", 0.0) > 0.5;
                p.crop_feather_px = get("feather", 0.0).max(0.0) as f32;
            }
            "edge-feather" => {
                p.edge_feather_amount = get("amount", 0.0).clamp(0.0, 100.0) as f32;
            }
            "leave-color" => {
                p.leave_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.leave_amount_pct = get("amount", 0.0).clamp(0.0, 100.0) as f32;
                p.leave_tolerance_pct = get("tolerance", 15.0).clamp(0.0, 100.0) as f32;
                p.leave_softness = get("softness", 0.0).clamp(0.0, 100.0) as f32;
            }
            "change-to-color" => {
                p.change_from_color = [
                    get("fromR", 255.0).clamp(0.0, 255.0) as f32,
                    get("fromG", 0.0).clamp(0.0, 255.0) as f32,
                    get("fromB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.change_to_color = [
                    get("toR", 0.0).clamp(0.0, 255.0) as f32,
                    get("toG", 0.0).clamp(0.0, 255.0) as f32,
                    get("toB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.change_hue_tol_pct = get("hueTolerance", 5.0).clamp(0.0, 100.0) as f32;
                p.change_softness_pct = get("softness", 50.0).clamp(0.0, 100.0) as f32;
            }
            "transform" => {
                p.transform_anchor_x_pct = get("anchorX", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_anchor_y_pct = get("anchorY", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_pos_x_pct = get("positionX", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_pos_y_pct = get("positionY", 50.0).clamp(0.0, 100.0) as f32;
                p.transform_uniform = get("__transform_uniform", 1.0) > 0.5;
                p.transform_scale_w_pct = get("scaleWidth", 100.0).max(0.0) as f32;
                p.transform_scale_h_pct = get("scaleHeight", 100.0).max(0.0) as f32;
                p.transform_skew_deg = get("skew", 0.0).clamp(-70.0, 70.0) as f32;
                p.transform_skew_axis_deg = get("skewAxis", 0.0) as f32;
                p.transform_rotation_deg = get("rotation", 0.0) as f32;
                p.transform_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            // ── Batch-5 generate adoptions (vendor/adopted.rs) ──
            "grid" => {
                p.grid_size_px = get("size", 60.0).max(1.0) as f32;
                p.grid_border_px = get("border", 2.0).max(0.0) as f32;
                p.grid_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.grid_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "circle" => {
                p.circle_cx_pct = get("centerX", 50.0).clamp(0.0, 100.0) as f32;
                p.circle_cy_pct = get("centerY", 50.0).clamp(0.0, 100.0) as f32;
                p.circle_radius_px = get("radius", 75.0).max(0.0) as f32;
                p.circle_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.circle_opacity_pct = get("opacity", 100.0).clamp(0.0, 100.0) as f32;
            }
            "replicate" => {
                p.replicate_count = get("count", 2.0).clamp(1.0, 16.0) as f32;
            }
            "median" => {
                p.median_radius = get("radius", 0.0).clamp(0.0, 4.0) as f32;
            }
            "ramp" => {
                p.ramp_start_x_pct = get("startX", 50.0).clamp(0.0, 100.0) as f32;
                p.ramp_start_y_pct = get("startY", 0.0).clamp(0.0, 100.0) as f32;
                p.ramp_start_color = [
                    get("startColorR", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorG", 0.0).clamp(0.0, 255.0) as f32,
                    get("startColorB", 0.0).clamp(0.0, 255.0) as f32,
                ];
                p.ramp_end_x_pct = get("endX", 50.0).clamp(0.0, 100.0) as f32;
                p.ramp_end_y_pct = get("endY", 50.0).clamp(0.0, 100.0) as f32;
                p.ramp_end_color = [
                    get("endColorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("endColorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
                p.ramp_radial = get("__ramp_radial", 0.0) > 0.5;
                p.ramp_blend_pct = get("blend", 0.0).clamp(0.0, 100.0) as f32;
            }
            "corner-pin" => {
                // Percent corners, identity defaults.
                let g = |k: &str, d: f64| get(k, d).clamp(0.0, 100.0) as f32;
                p.corner_pin = [
                    g("upperLeftX", 0.0),
                    g("upperLeftY", 0.0),
                    g("upperRightX", 100.0),
                    g("upperRightY", 0.0),
                    g("lowerRightX", 100.0),
                    g("lowerRightY", 100.0),
                    g("lowerLeftX", 0.0),
                    g("lowerLeftY", 100.0),
                ];
            }
            "ocx-fx-alpha-regal" => {
                p.fx_opacity = (get("alpha", 100.0) / 100.0).clamp(0.0, 1.0) as f32;
            }
            "ocx-fx-velvet-blur" => {
                p.blur_radius = (get("amount", 0.0) * 0.3) as f32;
            }
            "ocx-fx-noir-vignette" => {
                p.fx_vignette_amount = (get("amount", 50.0) / 100.0).clamp(0.0, 1.0) as f32;
                p.fx_vignette_mid = (get("midpoint", 50.0) / 100.0).clamp(0.0, 1.0) as f32;
            }
            "ocx-fx-marble-mosaic" => {
                p.fx_mosaic_block = get("blockWidth", 20.0).max(1.0) as f32;
            }
            "ocx-fx-arched-crop" => {
                p.fx_corner_radius_pct = get("radius", 0.0) as f32;
            }
            "ocx-fx-gilded-stroke" => {
                p.fx_ring_size_px = get("size", 4.0).max(0.0) as f32;
                // CSS element opacity multiplies content AND outline together.
                p.fx_opacity = (get("opacity", 100.0) / 100.0).clamp(0.0, 1.0) as f32;
                p.fx_ring_color = [
                    get("colorR", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorG", 255.0).clamp(0.0, 255.0) as f32,
                    get("colorB", 255.0).clamp(0.0, 255.0) as f32,
                ];
            }
            // fi-long-shadow-fx / fi-echo-glow-fx / fi-edge-glow-fx: the CSS
            // drop-shadow/boxShadow parts render BEHIND the opaque full-frame
            // media, so they are invisible in the preview too; only the alpha
            // component is visible and exported.
            "ocx-fx-regal-shadow" => {}
            "ocx-fx-echo-halo" => {}
            "ocx-fx-halo-edge" => {
                p.fx_opacity =
                    (0.5 + get("glowIntensity", 50.0) / 100.0 * 0.5).clamp(0.0, 1.0) as f32;
            }
            "ocx-fx-prism-split" => {
                let amt = get("amount", 0.0);
                p.blur_radius = (amt * 0.05) as f32;
                p.saturation = (1.0 + amt * 0.02) as f32;
            }
            "ocx-fx-bokeh-velvet" => {
                p.blur_radius = (get("amount", 0.0) * 0.2) as f32;
                p.brightness = (1.0 + get("highlightBoost", 0.0) / 100.0 * 0.3) as f32;
            }
            "ocx-fx-velvet-focus" => {
                p.blur_radius = (get("amount", 0.0) * 0.1) as f32;
            }
            "ocx-fx-diamond-glint" => {
                p.brightness = 1.1;
            }
            "ocx-fx-aurora-leaks" => {
                let intensity = get("intensity", 50.0) / 100.0;
                let warmth = get("warmth", 0.0);
                let hue = if warmth > 0.0 { -20.0 } else { 180.0 };
                p.brightness = (1.0 + intensity * 0.3) as f32;
                p.hue_rotate_deg = (hue * (warmth.abs() / 100.0)) as f32;
                p.saturation = (1.0 + intensity * 0.5) as f32;
            }
            "ocx-fx-celestial-rays" => {
                let intensity = get("intensity", 50.0) / 100.0;
                p.brightness = (1.0 + intensity * 0.4) as f32;
                p.blur_radius = intensity as f32;
            }
            "ocx-fx-stardust-glow" => {
                let amt = get("glowAmount", 50.0) / 100.0;
                let r = get("glowRadius", 15.0);
                p.blur_radius = (r * 0.2) as f32;
                p.brightness = (1.0 + amt * 0.3) as f32;
            }
            "ocx-fx-tempest-shake" => {
                let intensity = get("intensity", 10.0);
                p.fx_translate = [(intensity * 0.05) as f32, (intensity * 0.03) as f32];
            }
            _ => {}
        }
        p
    }
}
