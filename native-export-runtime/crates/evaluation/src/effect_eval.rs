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

#[cfg(test)]
mod tests {
    use super::*;
    use ner_protocol::snapshot::Effect;
    use serde_json::json;

    /// The property key convention `evaluate_effect` reads.
    fn prop(effect_id: &str, param: &str) -> String {
        format!("effect.{effect_id}.{param}")
    }

    fn kf(
        time: f64,
        value: f64,
        interpolation: &str,
        preset_id: Option<&str>,
    ) -> ner_snapshot::Keyframe {
        ner_snapshot::Keyframe {
            time,
            value,
            interpolation: interpolation.to_string(),
            out_handle: None,
            in_handle: None,
            preset_id: preset_id.map(|s| s.to_string()),
            preset_params: None,
        }
    }

    fn track(property: &str, default_value: f64, keyframes: Vec<ner_snapshot::Keyframe>) -> KeyframeTrack {
        KeyframeTrack {
            property: property.to_string(),
            default_value,
            keyframes,
        }
    }

    /// A 0 -> 100 ramp on `param`, eased with `preset_id` on the outgoing
    /// segment. Browser-space values, exactly as the panel would persist them.
    fn ramp_track(effect_id: &str, param: &str, preset_id: &str) -> (String, KeyframeTrack) {
        let key = prop(effect_id, param);
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "preset", Some(preset_id)),
                kf(1000.0, 100.0, "preset", None),
            ],
        );
        (key, t)
    }

    fn brightness_effect(effect_id: &str, brightness: f64) -> Effect {
        Effect {
            id: effect_id.to_string(),
            kind: "brightness".to_string(),
            params: [("brightness".to_string(), json!(brightness))]
                .into_iter()
                .collect(),
            enabled: true,
        }
    }

    fn tracks_with(key: String, t: KeyframeTrack) -> HashMap<String, KeyframeTrack> {
        let mut m = HashMap::new();
        m.insert(key, t);
        m
    }

    #[test]
    fn an_effect_param_preset_renders_its_curve_not_a_line() {
        // The effect half of the B-regression. `brightness` animated 0 -> 100
        // with circOut must resolve at 500 ms to circOut(0.5) * 100 = 86.6025,
        // then be normalized by from_browser into a factor:
        //   86.6025 / 100 = 0.866025
        // The pre-fix behavior (the legacy tuple shim's "preset" => linear)
        // would have produced exactly 0.5. That difference IS the bug.
        let effect = brightness_effect("fx-1", 0.0);
        let (key, t) = ramp_track("fx-1", "brightness", "circOut");
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.brightness - 0.866_025_4).abs() < 1e-5,
            "brightness must follow circOut (0.866025), got {}",
            out.params.brightness
        );
        // Negative control in the same assertion: a straight line would be 0.5.
        assert!(
            (out.params.brightness - 0.5).abs() > 0.3,
            "brightness must not be the linear midpoint"
        );
    }

    #[test]
    fn an_effect_param_linear_preset_still_renders_the_line() {
        // Negative control for the preceding test: with `linear` the SAME ramp
        // must land exactly on the midpoint, so the previous assertion cannot
        // be passing for an unrelated reason.
        let effect = brightness_effect("fx-1", 0.0);
        let (key, t) = ramp_track("fx-1", "brightness", "linear");
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.brightness - 0.5).abs() < 1e-6,
            "linear must stay linear, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn an_effect_param_hold_segment_holds_then_releases() {
        // `hold`/`step` must resolve to the segment START for the whole
        // segment (progress 0.0), then jump at the next keyframe.
        let effect = brightness_effect("fx-1", 0.0);
        let key = prop("fx-1", "brightness");
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "hold", None),
                kf(1000.0, 80.0, "hold", None),
            ],
        );
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            999.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            out.params.brightness.abs() < 1e-6,
            "hold must hold the 0.0 start value, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn an_effect_param_keeps_its_static_value_when_unrelated_tracks_exist() {
        // A track for a DIFFERENT effect must not leak into this one: the
        // property key is namespaced by effect id, which is also what keeps
        // two same-kind effect instances independent (fix 5's data half).
        let effect = brightness_effect("fx-1", 140.0);
        let (other_key, other) = ramp_track("fx-2", "brightness", "circOut");
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(other_key, other)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.brightness - 1.4).abs() < 1e-6,
            "an unmatched effect id must leave the static param alone, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn an_effect_param_without_a_track_reads_the_static_value() {
        let effect = brightness_effect("fx-1", 55.0);
        let out = evaluate_effect(&effect, 0, None, 500.0, "clip-1", 15, false);
        assert!(
            (out.params.brightness - 0.55).abs() < 1e-6,
            "no tracks means the static param, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn two_effect_instances_of_the_same_kind_resolve_independently() {
        // Fix 5's data guarantee, asserted at the evaluation layer: two
        // brightness instances on one clip, each with its OWN animated ramp,
        // must not collapse to a single shared value. If the property key were
        // ever kind-keyed instead of id-keyed, these two would be identical.
        let a = brightness_effect("fx-a", 0.0);
        let b = brightness_effect("fx-b", 0.0);
        let (ka, ta) = ramp_track("fx-a", "brightness", "circOut");
        let (kb, tb) = ramp_track("fx-b", "brightness", "circIn");

        let mut tracks = HashMap::new();
        tracks.insert(ka, ta);
        tracks.insert(kb, tb);

        let out_a = evaluate_effect(&a, 0, Some(&tracks), 500.0, "clip-1", 15, false);
        let out_b = evaluate_effect(&b, 1, Some(&tracks), 500.0, "clip-1", 15, false);

        let linear = 0.5_f32;
        assert!(
            (out_a.params.brightness - linear).abs() > 0.05,
            "circOut instance must leave the midpoint, got {}",
            out_a.params.brightness
        );
        assert!(
            (out_b.params.brightness - linear).abs() > 0.05,
            "circIn instance must leave the midpoint, got {}",
            out_b.params.brightness
        );
        // circIn(0.5) = 1 - sqrt(1 - 0.25) = 0.133975; circOut = 0.866025.
        // Their sum is 1.0 — a property of this particular pair, asserted so a
        // future swap of either instance's track would be caught.
        assert!(
            (out_a.params.brightness + out_b.params.brightness - 1.0).abs() < 1e-4,
            "the two instances must resolve to their own curves, got {} and {}",
            out_a.params.brightness,
            out_b.params.brightness
        );
        assert_ne!(
            out_a.params.brightness, out_b.params.brightness,
            "same-kind instances must not collapse to one value"
        );
    }

    #[test]
    fn the_evaluated_effect_carries_the_instance_id_and_kind() {
        // The render graph keys per-instance state off `effect_id`; this pins
        // that the id survives evaluation rather than being replaced by kind.
        let effect = brightness_effect("fx-42", 100.0);
        let out = evaluate_effect(&effect, 3, None, 0.0, "clip-1", 0, false);
        assert_eq!(out.effect_id, "fx-42");
        assert_eq!(out.kind, "brightness");
        assert_eq!(out.order, 3);
    }
}
