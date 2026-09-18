use std::collections::HashMap;

use ner_protocol::snapshot::Effect;
use ner_snapshot::KeyframeTrack;

use super::keyframe_eval;
use super::types::*;

pub fn evaluate_effect(
    effect: &Effect,
    order: u32,
    keyframe_tracks: Option<&HashMap<String, KeyframeTrack>>,
    clip_time_ms: f64,
    clip_id: &str,
    frame_idx: u64,
    is_representative: bool,
) -> EvaluatedEffect {
    let mut params: HashMap<String, f64> = effect
        .params
        .iter()
        .filter_map(|(k, v)| v.as_f64().map(|f| (k.clone(), f)))
        .collect();

    // Hex color params don't survive the f64 filter above. Decode them into
    // per-channel numeric keys so the canonical parser can consume them.
    let hex_targets: &[(&str, &str)] = match effect.kind.as_str() {
        // lighting-effects lightColor -> lightColorR/G/B (canonical light tint)
        "lighting-effects" => &[("lightColor", "lightColor")],
        // fi-stroke-fx outline color -> colorR/G/B
        "fi-stroke-fx" => &[("color", "color")],
        // tint duotone endpoints -> tintBlackR/G/B + tintWhiteR/G/B
        "tint" => &[("mapBlack", "tintBlack"), ("mapWhite", "tintWhite")],
        _ => &[],
    };
    for (src_key, dst_prefix) in hex_targets {
        if let Some(hex) = effect.params.get(*src_key).and_then(|v| v.as_str()) {
            let h = hex.trim_start_matches('#');
            if h.len() == 6 {
                let ch = |s: &str| u8::from_str_radix(s, 16).map(|b| b as f64).unwrap_or(255.0);
                params.insert(format!("{}R", dst_prefix), ch(&h[0..2]));
                params.insert(format!("{}G", dst_prefix), ch(&h[2..4]));
                params.insert(format!("{}B", dst_prefix), ch(&h[4..6]));
            }
        }
    }
    if effect.kind == "lighting-effects" {
        // Select controls store strings ("spot" | "directional" | "omni");
        // map to the canonical light-type indices (0/1/2).
        let light_type = match effect.params.get("lightType").and_then(|v| v.as_str()) {
            Some("directional") => 1.0,
            Some("omni") => 2.0,
            _ => 0.0,
        };
        params.insert("lightType".to_string(), light_type);
    }
    if effect.kind == "gaussian-blur" {
        // Select/toggle controls store non-numeric values; encode them into
        // numeric keys from_browser reads (0=both, 1=horizontal, 2=vertical).
        let dims = match effect.params.get("dimensions").and_then(|v| v.as_str()) {
            Some("horizontal") => 1.0,
            Some("vertical") => 2.0,
            _ => 0.0,
        };
        params.insert("__gb_dimensions".to_string(), dims);
        let repeat = match effect.params.get("repeatEdgePixels") {
            Some(serde_json::Value::Bool(false)) => 0.0,
            _ => 1.0,
        };
        params.insert("__gb_repeat_edge".to_string(), repeat);
    }
    if effect.kind == "lumetri-color" {
        // LumetriColorPanel deep-merges NESTED objects into effect.params
        // (basicCorrection.light.exposure etc.), which the f64 filter drops.
        // Flatten the nested basic-correction schema into the flat keys
        // from_browser reads. Nested values win over legacy flat keys only
        // when present, so old flat saves keep working.
        if let Some(basic) = effect
            .params
            .get("basicCorrection")
            .and_then(|v| v.as_object())
        {
            if let Some(wb) = basic.get("whiteBalance").and_then(|v| v.as_object()) {
                if let Some(t) = wb.get("temperature").and_then(|v| v.as_f64()) {
                    params.insert("temperature".to_string(), t);
                }
                if let Some(t) = wb.get("tint").and_then(|v| v.as_f64()) {
                    params.insert("tint".to_string(), t);
                }
                if let Some(s) = wb.get("saturation").and_then(|v| v.as_f64()) {
                    // Browser stores 0..200 percent; canonical saturation is a
                    // factor (1.0 = identity).
                    params.insert("saturation".to_string(), s / 100.0);
                }
            }
            if let Some(light) = basic.get("light").and_then(|v| v.as_object()) {
                for (src, dst) in [
                    ("exposure", "exposure"),
                    ("contrast", "contrast"),
                    ("highlights", "highlights"),
                    ("shadows", "shadows"),
                    ("whites", "whites"),
                    ("blacks", "blacks"),
                ] {
                    if let Some(v) = light.get(src).and_then(|v| v.as_f64()) {
                        params.insert(dst.to_string(), v);
                    }
                }
            }
        }

        // ── Phase B: wheels / creative / vignette / HSL secondary / curves ──
        // Same nested → flat strategy. Booleans encode as 1.0/0.0; ABSENT
        // section-enabled keys default to enabled in from_browser (the panel
        // displays `true` as fallback and only persists on toggle).
        if let Some(wheels) = effect
            .params
            .get("colorWheelsAndMatch")
            .and_then(|v| v.as_object())
        {
            for (section, prefix) in [
                ("shadows", "wheelShadow"),
                ("midtones", "wheelMidtone"),
                ("highlights", "wheelHighlight"),
            ] {
                if let Some(w) = wheels.get(section).and_then(|v| v.as_object()) {
                    for (src, dst) in [("r", "R"), ("g", "G"), ("b", "B")] {
                        if let Some(v) = w.get(src).and_then(|v| v.as_f64()) {
                            params.insert(format!("{prefix}{dst}"), v);
                        }
                    }
                }
            }
        }
        if let Some(creative) = effect.params.get("creative").and_then(|v| v.as_object()) {
            if let Some(adj) = creative.get("adjustments").and_then(|v| v.as_object()) {
                for (src, dst) in [
                    ("saturation", "creativeSaturation"),
                    ("vibrance", "creativeVibrance"),
                    ("fadedFilm", "creativeFadedFilm"),
                    ("sharpen", "creativeSharpen"),
                ] {
                    if let Some(v) = adj.get(src).and_then(|v| v.as_f64()) {
                        params.insert(dst.to_string(), v);
                    }
                }
            }
            for (section, prefix) in [
                ("shadowTint", "shadowTint"),
                ("highlightTint", "highlightTint"),
            ] {
                if let Some(t) = creative.get(section).and_then(|v| v.as_object()) {
                    for (src, dst) in [("r", "R"), ("g", "G"), ("b", "B")] {
                        if let Some(v) = t.get(src).and_then(|v| v.as_f64()) {
                            params.insert(format!("{prefix}{dst}"), v);
                        }
                    }
                }
            }
            if let Some(v) = creative.get("tintBalance").and_then(|v| v.as_f64()) {
                params.insert("tintBalance".to_string(), v);
            }
        }
        if let Some(vig) = effect.params.get("vignette").and_then(|v| v.as_object()) {
            params.insert(
                "vignetteEnabled".to_string(),
                match vig.get("enabled") {
                    Some(serde_json::Value::Bool(false)) => 0.0,
                    _ => 1.0,
                },
            );
            for key in ["amount", "midpoint", "roundness", "feather"] {
                if let Some(v) = vig.get(key).and_then(|v| v.as_f64()) {
                    params.insert(format!("vignette_{key}"), v);
                }
            }
            params.insert(
                "vignette_invert".to_string(),
                match vig.get("invert") {
                    Some(serde_json::Value::Bool(true)) => 1.0,
                    _ => 0.0,
                },
            );
        }
        if let Some(hsl) = effect
            .params
            .get("hslSecondary")
            .and_then(|v| v.as_object())
        {
            params.insert(
                "hslEnabled".to_string(),
                match hsl.get("enabled") {
                    Some(serde_json::Value::Bool(false)) => 0.0,
                    _ => 1.0,
                },
            );
            if let Some(sel) = hsl.get("selector").and_then(|v| v.as_object()) {
                if let Some(r) = sel.get("hueRange").and_then(|v| v.as_object()) {
                    if let Some(v) = r.get("min").and_then(|v| v.as_f64()) {
                        params.insert("hslHueMin".to_string(), v);
                    }
                    if let Some(v) = r.get("max").and_then(|v| v.as_f64()) {
                        params.insert("hslHueMax".to_string(), v);
                    }
                }
                if let Some(r) = sel.get("saturationRange").and_then(|v| v.as_object()) {
                    if let Some(v) = r.get("min").and_then(|v| v.as_f64()) {
                        params.insert("hslSatMin".to_string(), v);
                    }
                    if let Some(v) = r.get("max").and_then(|v| v.as_f64()) {
                        params.insert("hslSatMax".to_string(), v);
                    }
                }
                if let Some(r) = sel.get("lumaRange").and_then(|v| v.as_object()) {
                    if let Some(v) = r.get("min").and_then(|v| v.as_f64()) {
                        params.insert("hslLumMin".to_string(), v);
                    }
                    if let Some(v) = r.get("max").and_then(|v| v.as_f64()) {
                        params.insert("hslLumMax".to_string(), v);
                    }
                }
            }
            if let Some(corr) = hsl.get("correction").and_then(|v| v.as_object()) {
                if let Some(c) = corr.get("color").and_then(|v| v.as_object()) {
                    for (src, dst) in [("r", "hslColorR"), ("g", "hslColorG"), ("b", "hslColorB")] {
                        if let Some(v) = c.get(src).and_then(|v| v.as_f64()) {
                            params.insert(dst.to_string(), v);
                        }
                    }
                }
                for (src, dst) in [
                    ("saturation", "hslSaturation"),
                    ("contrast", "hslContrast"),
                    ("temperature", "hslTemperature"),
                    ("tint", "hslTint"),
                    ("sharpen", "hslSharpen"),
                ] {
                    if let Some(v) = corr.get(src).and_then(|v| v.as_f64()) {
                        params.insert(dst.to_string(), v);
                    }
                }
            }
            if let Some(refine) = hsl.get("refine").and_then(|v| v.as_object()) {
                if let Some(v) = refine.get("denoise").and_then(|v| v.as_f64()) {
                    params.insert("hslDenoise".to_string(), v);
                }
                if let Some(v) = refine.get("blur").and_then(|v| v.as_f64()) {
                    params.insert("hslBlur".to_string(), v);
                }
            }
            params.insert(
                "hslInvert".to_string(),
                match hsl.get("invertMask") {
                    Some(serde_json::Value::Bool(true)) => 1.0,
                    _ => 0.0,
                },
            );
        }

        // RGB curves (true per-channel piecewise-linear): flatten each
        // channel's sorted points into __lc_rgb_<ch>_<i>_<x|y> keys with a
        // __lc_rgb_<ch>_n count. Points arrive in 0..255 UI space; normalize
        // to 0..1 here. Cap 8 points per channel (sorted by input).
        if let Some(curves) = effect.params.get("curves").and_then(|v| v.as_object()) {
            if let Some(rgb) = curves.get("rgbCurves").and_then(|v| v.as_object()) {
                for (ch, name) in [(0usize, "master"), (1, "red"), (2, "green"), (3, "blue")] {
                    if let Some(c) = rgb.get(name).and_then(|v| v.as_object()) {
                        if let Some(pts) = c.get("points").and_then(|v| v.as_array()) {
                            let mut norm: Vec<(f64, f64)> = pts
                                .iter()
                                .filter_map(|p| {
                                    let x = p.get("x").and_then(|v| v.as_f64())? / 255.0;
                                    let y = p.get("y").and_then(|v| v.as_f64())? / 255.0;
                                    Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
                                })
                                .collect();
                            norm.sort_by(|a, b| {
                                a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
                            });
                            norm.truncate(8);
                            if norm.is_empty() {
                                continue;
                            }
                            params.insert(format!("__lc_rgb_{ch}_n"), norm.len() as f64);
                            for (i, (x, y)) in norm.iter().enumerate() {
                                params.insert(format!("__lc_rgb_{ch}_{i}_x"), *x);
                                params.insert(format!("__lc_rgb_{ch}_{i}_y"), *y);
                            }
                        }
                    }
                }
            }
            // Hue/sat curves: 5 types × up to 10 points in RAW 0..255 UI
            // space (the preview interpolation math is defined in that space).
            if let Some(hs) = curves.get("hueSatCurves").and_then(|v| v.as_object()) {
                if hs.get("enabled").and_then(|v| v.as_bool()) != Some(false) {
                    for (ci, name) in [
                        (0usize, "hueVsSat"),
                        (1, "hueVsHue"),
                        (2, "hueVsLuma"),
                        (3, "lumaVsSat"),
                        (4, "satVsSat"),
                    ] {
                        if let Some(c) = hs.get(name).and_then(|v| v.as_object()) {
                            if let Some(pts) = c.get("points").and_then(|v| v.as_array()) {
                                let mut sorted: Vec<(f64, f64)> = pts
                                    .iter()
                                    .filter_map(|p| {
                                        let x = p.get("x").and_then(|v| v.as_f64())?;
                                        let y = p.get("y").and_then(|v| v.as_f64())?;
                                        Some((x, y))
                                    })
                                    .collect();
                                sorted.sort_by(|a, b| {
                                    a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)
                                });
                                sorted.truncate(10);
                                if sorted.is_empty() {
                                    continue;
                                }
                                params.insert(format!("__lc_hs_{ci}_n"), sorted.len() as f64);
                                for (i, (x, y)) in sorted.iter().enumerate() {
                                    params.insert(format!("__lc_hs_{ci}_{i}_x"), *x);
                                    params.insert(format!("__lc_hs_{ci}_{i}_y"), *y);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Sample keyframes for effect parameters
    // Keyframe property convention: effect.{effectId}.{paramName}
    if let Some(tracks) = keyframe_tracks {
        for (prop_name, _default_val) in params.clone().iter() {
            let kf_property = format!("effect.{}.{}", effect.id, prop_name);
            if let Some(track) = tracks.get(&kf_property) {
                // Preset-aware sampling. The legacy tuple shim
                // (`interpolate_keyframes`) flattens each keyframe to
                // (time, value, interpolation) and therefore cannot see
                // `preset_id`/`preset_params`; its `apply_easing_legacy` maps
                // "preset" => linear, so an effect parameter animated with a
                // preset silently rendered as a straight line while the SAME
                // preset on a transform property (clip_eval →
                // easing_catalog::segment_progress) rendered correctly. Effect
                // parameters, transform parameters and export all resolve
                // through one preset-aware sampler now.
                let resolved = keyframe_eval::sample_track(track, clip_time_ms);
                if is_representative {
                    tracing::info!(
                        "[EFFECT_KEYFRAME] frame={} clip={} effect={} param={} time_ms={:.2} resolved={}",
                        frame_idx, clip_id, effect.id, prop_name, clip_time_ms, resolved
                    );
                }
                params.insert(prop_name.clone(), resolved);
            }
        }
    }

    let kind = effect.kind.clone();
    // Normalize browser-space params (percent/UI units) into canonical factor space.
    let canonical = EffectParams::from_browser(&kind, &params);

    // Canonical per-effect masks (`effect.params.effectMasks`) — same ClipMasks
    // schema and parser as clip-level opacity masks. Mask = spatial selector
    // for the effect; the effect implementation itself is untouched.
    let masks = super::clip_eval::parse_mask_bag(effect.params.get("effectMasks"));

    EvaluatedEffect {
        effect_id: effect.id.clone(),
        kind: kind.clone(),
        params: canonical,
        order,
        technology_family: TechnologyFamily::classify(&kind),
        pipeline_stage: PipelineStage::for_effect(&kind),
        masks,
    }
}
