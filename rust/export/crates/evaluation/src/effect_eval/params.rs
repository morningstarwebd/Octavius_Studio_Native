use std::collections::HashMap;

use crate::types::*;

/// Returns `None` when the path does not exist or does not address a number
/// (booleans / strings / selects are discrete and are never interpolated).
pub fn resolve_effect_param(
    params: &HashMap<String, serde_json::Value>,
    path: &str,
) -> Option<f64> {
    let mut segments = path.split('.');
    let first = segments.next()?;
    let mut current = params.get(first)?;
    for segment in segments {
        current = current.as_object()?.get(segment)?;
    }
    current.as_f64()
}

/// Write a value into an effect's NESTED params bag at a (possibly dotted)
/// path, creating the intermediate objects. Returns `false` when the path
/// cannot be written (a segment is occupied by a non-object), in which case
/// the params bag is left untouched.
pub fn set_effect_param(
    params: &mut HashMap<String, serde_json::Value>,
    path: &str,
    value: f64,
) -> bool {
    let segments: Vec<&str> = path.split('.').collect();
    if segments.is_empty() {
        return false;
    }
    if segments.len() == 1 {
        params.insert(segments[0].to_string(), serde_json::Value::from(value));
        return true;
    }
    let key = segments[0].to_string();
    let entry = params
        .entry(key)
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    match entry {
        serde_json::Value::Object(child) => {
            set_effect_param_in(child, &segments[1..], serde_json::Value::from(value))
        }
        _ => false,
    }
}

pub fn set_effect_param_in(
    params: &mut serde_json::Map<String, serde_json::Value>,
    segments: &[&str],
    value: serde_json::Value,
) -> bool {
    match segments.split_first() {
        None => false,
        Some((last, [])) => {
            params.insert((*last).to_string(), value);
            true
        }
        Some((head, rest)) => {
            let entry = params
                .entry((*head).to_string())
                .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
            match entry {
                serde_json::Value::Object(child) => set_effect_param_in(child, rest, value),
                _ => false,
            }
        }
    }
}

/// Whether the native pipeline can execute an effect kind.
///
/// The policy is explicit: a kind the native pipeline does not know is
/// UNSUPPORTED. It is never silently replaced by a browser approximation
/// (wrong pixels are worse than a reported gap).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectSupport {
    /// The kind is dispatched natively (pixels, samples, clip time or
    /// analysis).
    Supported,
    /// No native implementation exists for this kind.
    Unsupported { reason: &'static str },
}

impl EffectSupport {
    /// True for the supported variant.
    pub fn is_supported(&self) -> bool {
        matches!(self, EffectSupport::Supported)
    }
}

/// Classify an effect kind against the native pipeline.
///
/// The classification is the evaluation boundary's authority
/// (`effect_domain`): an unknown kind is reported as unsupported instead of
/// defaulting to "a pixel effect that renders as a no-op".
pub fn effect_support(kind: &str) -> EffectSupport {
    match crate::effect_domain::effect_domain(kind) {
        crate::effect_domain::EffectDomain::VideoPixel
        | crate::effect_domain::EffectDomain::AudioDsp
        | crate::effect_domain::EffectDomain::ClipTime
        | crate::effect_domain::EffectDomain::AnalysisOnly => EffectSupport::Supported,
        crate::effect_domain::EffectDomain::Unknown => EffectSupport::Unsupported {
            reason: "no native implementation for this effect kind",
        },
    }
}

/// Flatten the NESTED Lumetri params into the flat canonical param map.
///
/// The Lumetri panel deep-merges nested objects into `effect.params`
/// (`basicCorrection.whiteBalance.temperature` etc.), which the flat f64
/// param map cannot see. This is the ONE nested -> flat mapping: the static
/// values and the KEYFRAMED ones go through it, so an animated nested
/// parameter lands on exactly the canonical key its static counterpart would.
///
/// Browser-space values are normalised exactly once, here and in
/// `EffectParams::from_browser` (1.0 = identity).
pub fn flatten_lumetri_params(
    nested: &HashMap<String, serde_json::Value>,
    out: &mut HashMap<String, f64>,
) {
    // LumetriColorPanel deep-merges NESTED objects into effect.params
    // (basicCorrection.light.exposure etc.), which the f64 filter drops.
    // Flatten the nested basic-correction schema into the flat keys
    // from_browser reads. Nested values win over legacy flat keys only
    // when present, so old flat saves keep working.
    if let Some(basic) = nested.get("basicCorrection").and_then(|v| v.as_object()) {
        if let Some(wb) = basic.get("whiteBalance").and_then(|v| v.as_object()) {
            if let Some(t) = wb.get("temperature").and_then(|v| v.as_f64()) {
                out.insert("temperature".to_string(), t);
            }
            if let Some(t) = wb.get("tint").and_then(|v| v.as_f64()) {
                out.insert("tint".to_string(), t);
            }
            if let Some(s) = wb.get("saturation").and_then(|v| v.as_f64()) {
                // Browser stores 0..200 percent; canonical saturation is a
                // factor (1.0 = identity).
                out.insert("saturation".to_string(), s / 100.0);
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
                    out.insert(dst.to_string(), v);
                }
            }
        }
    }

    // ── Phase B: wheels / creative / vignette / HSL secondary / curves ──
    // Same nested → flat strategy. Booleans encode as 1.0/0.0; ABSENT
    // section-enabled keys default to enabled in from_browser (the panel
    // displays `true` as fallback and only persists on toggle).
    if let Some(wheels) = nested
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
                        out.insert(format!("{prefix}{dst}"), v);
                    }
                }
            }
        }
    }
    if let Some(creative) = nested.get("creative").and_then(|v| v.as_object()) {
        if let Some(adj) = creative.get("adjustments").and_then(|v| v.as_object()) {
            for (src, dst) in [
                ("saturation", "creativeSaturation"),
                ("vibrance", "creativeVibrance"),
                ("fadedFilm", "creativeFadedFilm"),
                ("sharpen", "creativeSharpen"),
            ] {
                if let Some(v) = adj.get(src).and_then(|v| v.as_f64()) {
                    out.insert(dst.to_string(), v);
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
                        out.insert(format!("{prefix}{dst}"), v);
                    }
                }
            }
        }
        if let Some(v) = creative.get("tintBalance").and_then(|v| v.as_f64()) {
            out.insert("tintBalance".to_string(), v);
        }
    }
    if let Some(vig) = nested.get("vignette").and_then(|v| v.as_object()) {
        out.insert(
            "vignetteEnabled".to_string(),
            match vig.get("enabled") {
                Some(serde_json::Value::Bool(false)) => 0.0,
                _ => 1.0,
            },
        );
        for key in ["amount", "midpoint", "roundness", "feather"] {
            if let Some(v) = vig.get(key).and_then(|v| v.as_f64()) {
                out.insert(format!("vignette_{key}"), v);
            }
        }
        out.insert(
            "vignette_invert".to_string(),
            match vig.get("invert") {
                Some(serde_json::Value::Bool(true)) => 1.0,
                _ => 0.0,
            },
        );
    }
    if let Some(hsl) = nested.get("hslSecondary").and_then(|v| v.as_object()) {
        out.insert(
            "hslEnabled".to_string(),
            match hsl.get("enabled") {
                Some(serde_json::Value::Bool(false)) => 0.0,
                _ => 1.0,
            },
        );
        if let Some(sel) = hsl.get("selector").and_then(|v| v.as_object()) {
            if let Some(r) = sel.get("hueRange").and_then(|v| v.as_object()) {
                if let Some(v) = r.get("min").and_then(|v| v.as_f64()) {
                    out.insert("hslHueMin".to_string(), v);
                }
                if let Some(v) = r.get("max").and_then(|v| v.as_f64()) {
                    out.insert("hslHueMax".to_string(), v);
                }
            }
            if let Some(r) = sel.get("saturationRange").and_then(|v| v.as_object()) {
                if let Some(v) = r.get("min").and_then(|v| v.as_f64()) {
                    out.insert("hslSatMin".to_string(), v);
                }
                if let Some(v) = r.get("max").and_then(|v| v.as_f64()) {
                    out.insert("hslSatMax".to_string(), v);
                }
            }
            if let Some(r) = sel.get("lumaRange").and_then(|v| v.as_object()) {
                if let Some(v) = r.get("min").and_then(|v| v.as_f64()) {
                    out.insert("hslLumMin".to_string(), v);
                }
                if let Some(v) = r.get("max").and_then(|v| v.as_f64()) {
                    out.insert("hslLumMax".to_string(), v);
                }
            }
        }
        if let Some(corr) = hsl.get("correction").and_then(|v| v.as_object()) {
            if let Some(c) = corr.get("color").and_then(|v| v.as_object()) {
                for (src, dst) in [("r", "hslColorR"), ("g", "hslColorG"), ("b", "hslColorB")] {
                    if let Some(v) = c.get(src).and_then(|v| v.as_f64()) {
                        out.insert(dst.to_string(), v);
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
                    out.insert(dst.to_string(), v);
                }
            }
        }
        if let Some(refine) = hsl.get("refine").and_then(|v| v.as_object()) {
            if let Some(v) = refine.get("denoise").and_then(|v| v.as_f64()) {
                out.insert("hslDenoise".to_string(), v);
            }
            if let Some(v) = refine.get("blur").and_then(|v| v.as_f64()) {
                out.insert("hslBlur".to_string(), v);
            }
            // The HSL key-mask FEATHER, as a percentage of the range
            // width. It was hard-coded to 2 % in the CPU renderer, in the
            // WGSL kernel and in the browser GLSL, so the control the
            // panel exposes had no effect on the native render.
            //
            // The canonical field is `hslSecondary.refine.feather`
            // (0..100), matching the TypeScript model
            // (`engine/lumetri-types.ts`). The default of 2 reproduces
            // the retired hard-coded behaviour exactly.
            if let Some(v) = refine.get("feather").and_then(|v| v.as_f64()) {
                out.insert("hslFeather".to_string(), v.clamp(0.0, 100.0));
            }
        }
        out.insert(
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
    if let Some(curves) = nested.get("curves").and_then(|v| v.as_object()) {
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
                        out.insert(format!("__lc_rgb_{ch}_n"), norm.len() as f64);
                        for (i, (x, y)) in norm.iter().enumerate() {
                            out.insert(format!("__lc_rgb_{ch}_{i}_x"), *x);
                            out.insert(format!("__lc_rgb_{ch}_{i}_y"), *y);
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
                            out.insert(format!("__lc_hs_{ci}_n"), sorted.len() as f64);
                            for (i, (x, y)) in sorted.iter().enumerate() {
                                out.insert(format!("__lc_hs_{ci}_{i}_x"), *x);
                                out.insert(format!("__lc_hs_{ci}_{i}_y"), *y);
                            }
                        }
                    }
                }
            }
        }
    }
}

