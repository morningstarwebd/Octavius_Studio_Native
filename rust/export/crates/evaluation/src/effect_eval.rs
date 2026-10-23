use std::collections::HashMap;

use ner_protocol::snapshot::Effect;
use ner_snapshot::KeyframeTrack;

use super::keyframe_eval;
use super::types::*;

/// Interpolation helper for the Grow/Shrink scale ramp (donor
/// `from + (to - from) * eased`).
fn ease_pair(from: f64, to: f64, eased: f64) -> f64 {
    from + (to - from) * eased
}

thread_local! {
    static CLIP_MS: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    static SEQUENCE_FPS: std::cell::Cell<f64> = const { std::cell::Cell::new(30.0) };
    static CLIP_NAME: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Set by the clip evaluator per frame: the owning clip's duration in ms.
/// Drives the donor clip-progress presets (grow/shrink/move/spin).
pub fn set_clip_duration_ms(duration_ms: f64) {
    CLIP_MS.with(|c| c.set(duration_ms));
}

/// Sequence fps for timecode formatting (donor `cx` sequence rate).

/// Sequence fps for timecode formatting (donor `cx` sequence rate).
/// Set per-clip by `clip_eval` alongside the duration override.
pub fn set_sequence_fps(fps: f64) {
    if fps.is_finite() && fps > 0.0 {
        SEQUENCE_FPS.with(|c| c.set(fps));
    }
}

/// Current sequence fps (default 30 when unset).
pub fn sequence_fps() -> f64 {
    SEQUENCE_FPS.with(|c| c.get())
}

/// Owning clip's display name for name burn-ins (donor `cx.clip_name`).
/// Set per-clip by `clip_eval` alongside the duration override.
pub fn set_clip_name(name: &str) {
    CLIP_NAME.with(|c| *c.borrow_mut() = name.to_string());
}

fn clip_name_override() -> String {
    CLIP_NAME.with(|c| c.borrow().clone())
}

/// Non-drop timecode `HH:MM:SS:FF` from clip-local ms (donor `cx.timecode`
/// display for the Timecode effect).
pub fn format_timecode(time_ms: f64, fps: f64) -> String {
    let fps = if fps.is_finite() && fps > 0.0 {
        fps
    } else {
        30.0
    };
    let fps_u = fps.round() as u64;
    let total_frames = (time_ms.max(0.0) / 1000.0 * fps).floor() as u64;
    let ff = total_frames % fps_u;
    let s = total_frames / fps_u;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        s / 3600,
        (s / 60) % 60,
        s % 60,
        ff
    )
}

/// Metadata burn-in body (donor `burnin_text`, `vfx/text.rs:57-71`): the
/// sources needing timeline env (media timecode, file/sequence names) are
/// NOT exposed — the panel offers only sequence timecode, clip name and
/// frame number, which need no env.
pub fn burnin_text(time_ms: f64, fps: f64, clip_name: &str, prefix: &str, source: &str) -> String {
    let body = match source {
        "clip-name" => clip_name.to_string(),
        "frame-number" => {
            let fps = if fps.is_finite() && fps > 0.0 {
                fps
            } else {
                30.0
            };
            format!("{}", (time_ms.max(0.0) / 1000.0 * fps).round() as i64)
        }
        _ => format_timecode(time_ms, fps),
    };
    if prefix.is_empty() {
        body
    } else {
        format!("{prefix} {body}")
    }
}

fn clip_duration_override() -> f64 {
    CLIP_MS.with(|c| c.get())
}

/// Clip progress 0..1 (donor `clip_progress`, `vfx/mod.rs:439-449`):
/// 0 when the clip duration is unknown.
fn clip_progress(clip_time_ms: f64) -> f64 {
    let dur = clip_duration_override();
    if dur <= 1e-9 {
        return 0.0;
    }
    (clip_time_ms / dur).clamp(0.0, 1.0)
}

/// Resolve a (possibly dotted) parameter path against an effect's NESTED
/// params bag.
///
/// The canonical property name is `effect.{effectId}.{paramPath}` where
/// `paramPath` may itself be dotted (`basicCorrection.whiteBalance.temperature`
/// — Lumetri stores nested objects). The path is resolved against the NESTED
/// params, NEVER against a flattened leaf name: `temperature` alone cannot
/// tell the white-balance temperature apart from another module's
/// temperature.
///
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
fn set_effect_param(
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

fn set_effect_param_in(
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
    match super::effect_domain::effect_domain(kind) {
        super::effect_domain::EffectDomain::VideoPixel
        | super::effect_domain::EffectDomain::AudioDsp
        | super::effect_domain::EffectDomain::ClipTime
        | super::effect_domain::EffectDomain::AnalysisOnly => EffectSupport::Supported,
        super::effect_domain::EffectDomain::Unknown => EffectSupport::Unsupported {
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
fn flatten_lumetri_params(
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
        // ultra-key key color -> keyColorR/G/B
        "ultra-key" => &[("keyColor", "keyColor")],
        // color-key key color -> colorR/G/B
        "color-key" => &[("color", "color")],
        // color-pass key color -> colorR/G/B
        "color-pass" => &[("color", "color")],
        // color-replace target/replace -> targetR/G/B + replaceR/G/B
        "color-replace" => &[("target", "target"), ("replace", "replace")],
        // logo-cutout background color -> colorR/G/B
        "logo-cutout" => &[("color", "color")],
        // Wave 3: roughen-edges edge color -> edgeColorR/G/B,
        // strobe/stroke color -> colorR/G/B
        "roughen-edges" => &[("edgeColor", "edgeColor")],
        "strobe" => &[("color", "color")],
        "stroke" => &[("color", "color")],
        // Wave 3 Batch 2: glow colors -> colorR/G/B; leaks c1/c2.
        "echo-glow" => &[("color", "color")],
        "edge-glow" => &[("color", "color")],
        "glint" => &[("color", "color")],
        "light-leaks" => &[("c1", "c1"), ("c2", "c2")],
        "volumetric-rays" => &[("color", "color")],
        "wonder-glow" => &[("color", "color")],
        "lens-flare" => &[("color", "color")],
        // Wave 3 Batch 3: gradient endpoints, four-color corners,
        // long/drop shadow colors.
        "gradient" => &[("startColor", "startColor"), ("endColor", "endColor")],
        "four-color-gradient" => &[("c1", "c1"), ("c2", "c2"), ("c3", "c3"), ("c4", "c4")],
        "long-shadow" => &[("color", "color")],
        "drop-shadow" => &[("color", "color")],
        // Film Impact shadows/glows: the same donor kernels under FI names.
        "fi-long-shadow-fx" => &[("color", "color")],
        "fi-echo-glow-fx" => &[("glowColor", "glowColor")],
        // Batch-5 hex bridges (donor generate effects).
        "grid" => &[("color", "color")],
        "circle" => &[("color", "color")],
        "ramp" => &[("startColor", "startColor"), ("endColor", "endColor")],
        // Batch-6 hex bridges (donor gpufx color tools).
        "leave-color" => &[("color", "color")],
        "change-to-color" => &[("from", "from"), ("to", "to")],
        // Batch-7 hex bridges (donor stylize/generate).
        "ellipse" => &[("inside", "inside"), ("outside", "outside")],
        "checkerboard" => &[("color", "color")],
        "paint-bucket" => &[("color", "color")],
        "alpha-glow" => &[("startColor", "startColor"), ("endColor", "endColor")],
        // Batch-8 text color bridge.
        "simple-text" => &[("color", "color")],
        "metadata-burnin" => &[("color", "color")],
        "lightning" => &[("outside", "outside"), ("inside", "inside")],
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
        // Nested values win over legacy flat keys (old flat saves keep
        // working).
        flatten_lumetri_params(&effect.params, &mut params);
    }

    // Sample keyframes for effect parameters
    // Keyframe property convention: effect.{effectId}.{paramName}
    if let Some(tracks) = keyframe_tracks {
        for (prop_name, _default_val) in params.clone().iter() {
            // Dotted paths are resolved against the nested params below.
            if prop_name.contains('.') {
                continue;
            }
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

    // ── Keyframe sampling for NESTED (dotted) parameter paths ─────────────
    //
    // The canonical property name is `effect.{effectId}.{paramPath}` where
    // `paramPath` may itself be dotted (nested params — Lumetri stores
    // `basicCorrection.whiteBalance.temperature`). Such a path is resolved
    // against the effect's NESTED params — NEVER against a flattened leaf
    // name: `temperature` alone cannot tell the white-balance temperature
    // apart from another module's temperature.
    //
    // The sampled value is written back into the nested params and the
    // canonical flattening is re-run for them, so the animated value lands on
    // exactly the key its static counterpart occupies (and a legacy flat
    // track with the same leaf name can never shadow it).
    let mut nested_override: Option<HashMap<String, serde_json::Value>> = None;
    if let Some(tracks) = keyframe_tracks {
        let prefix = format!("effect.{}.", effect.id);
        for (prop_name, track) in tracks.iter() {
            let Some(param_path) = prop_name.strip_prefix(prefix.as_str()) else {
                continue;
            };
            // Flat paths address the flat param map and were sampled above.
            if !param_path.contains('.') {
                continue;
            }
            // An empty track animates nothing (the browser preview skips it
            // too) — the static value must survive.
            if track.keyframes.is_empty() {
                continue;
            }
            // The path must address a REAL numeric parameter of this effect.
            let nested_now = nested_override.as_ref().unwrap_or(&effect.params);
            if resolve_effect_param(nested_now, param_path).is_none() {
                continue;
            }
            let resolved = keyframe_eval::sample_track(track, clip_time_ms);
            let nested = nested_override.get_or_insert_with(|| effect.params.clone());
            set_effect_param(nested, param_path, resolved);
            // The flat map keeps the value under its full dotted path too
            // (the generic location for a nested value of ANY kind).
            params.insert(param_path.to_string(), resolved);
            if is_representative {
                tracing::info!(
                    "[EFFECT_KEYFRAME_NESTED] frame={} clip={} effect={} param={} time_ms={:.2} resolved={}",
                    frame_idx, clip_id, effect.id, param_path, clip_time_ms, resolved
                );
            }
        }
    }
    if let Some(ref nested) = nested_override {
        // Re-flatten with the animated nested values: they are canonical and
        // therefore win over a legacy flat key of the same leaf name.
        if effect.kind == "lumetri-color" {
            flatten_lumetri_params(nested, &mut params);
        }
    }

    let kind = effect.kind.clone();
    // Encode string selects the numeric from_browser map cannot see
    // (established pattern: bools arrive as 0.0/1.0, e.g. hslInvert).
    if kind == "wave-warp" {
        let shape = match effect.params.get("waveType").and_then(|v| v.as_str()) {
            Some("square") => 1.0,
            Some("triangle") => 2.0,
            Some("noise") => 3.0,
            _ => 0.0,
        };
        params.insert("__wave_shape".to_string(), shape);
    }
    if kind == "spherize" {
        let axis = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("horizontal") => 1.0,
            Some("vertical") => 2.0,
            _ => 0.0,
        };
        params.insert("__spherize_axis".to_string(), axis);
    }
    if kind == "ramp" {
        // Donor shape (effect.rs:751): Linear Ramp, Radial Ramp -> 0, 1.
        let radial = match effect.params.get("shape").and_then(|v| v.as_str()) {
            Some("radial") => 1.0,
            _ => 0.0,
        };
        params.insert("__ramp_radial".to_string(), radial);
    }
    if kind == "simple-text" {
        // Donor alignment (draw_text): Left, Center, Right -> 0, 1, 2.
        let align = match effect.params.get("alignment").and_then(|v| v.as_str()) {
            Some("left") => 0.0,
            Some("right") => 2.0,
            _ => 1.0,
        };
        params.insert("__simple_align".to_string(), align);
    }
    if kind == "lightning" {
        // Donor SIMPLE_BLEND mode, default Add (vfx.rs:835).
        let mode = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("normal") => 0.0,
            Some("screen") => 2.0,
            Some("multiply") => 3.0,
            Some("overlay") => 4.0,
            _ => 1.0,
        };
        params.insert("__lightning_mode".to_string(), mode);
    }
    if kind == "echo" {
        // Temporal Echo operator select → donor ECHO_OPERATORS index
        // (project/src/effect/vfx.rs:26, kernel temporal.rs:49).
        let op = match effect.params.get("operator").and_then(|v| v.as_str()) {
            Some("maximum") => 1.0,
            Some("minimum") => 2.0,
            Some("screen") => 3.0,
            Some("composite-in-back") => 4.0,
            Some("composite-in-front") => 5.0,
            Some("blend") => 6.0,
            _ => 0.0,
        };
        params.insert("__echo_operator".to_string(), op);
    }
    if kind == "metadata-burnin" {
        // Exposed sources only (env-backed ones stay out): sequence
        // timecode, clip name, frame number -> 0, 1, 2.
        let source = match effect.params.get("source").and_then(|v| v.as_str()) {
            Some("clip-name") => 1.0,
            Some("frame-number") => 2.0,
            _ => 0.0,
        };
        params.insert("__burnin_source".to_string(), source);
        // Donor alignment presets 0..6 + custom position (7).
        let align = match effect.params.get("alignment").and_then(|v| v.as_str()) {
            Some("bottom-left") => 1.0,
            Some("bottom-right") => 2.0,
            Some("top-center") => 3.0,
            Some("top-left") => 4.0,
            Some("top-right") => 5.0,
            Some("custom") => 7.0,
            _ => 0.0,
        };
        params.insert("__burnin_align".to_string(), align);
    }
    if kind == "checkerboard" {
        // Donor mode (vfx.rs:866): None, Normal, Add, Multiply, Screen,
        // Overlay -> 0..5.
        let mode = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("normal") => 1.0,
            Some("add") => 2.0,
            Some("multiply") => 3.0,
            Some("screen") => 4.0,
            Some("overlay") => 5.0,
            _ => 0.0,
        };
        params.insert("__checker_mode".to_string(), mode);
    }
    if kind == "cell-pattern" {
        // Donor pattern (vfx.rs:843): 8-way -> 0..7, default Bubbles (0).
        let pat = match effect.params.get("pattern").and_then(|v| v.as_str()) {
            Some("crystals") => 1.0,
            Some("plates") => 2.0,
            Some("static-plates") => 3.0,
            Some("crystallize") => 4.0,
            Some("pillow") => 5.0,
            Some("mixed-crystals") => 6.0,
            Some("tubular") => 7.0,
            _ => 0.0,
        };
        params.insert("__cell_pattern".to_string(), pat);
        // Donor overflow (vfx.rs:846): Clip, Soft Clamp, Wrap Back -> 0..2.
        let ov = match effect.params.get("overflow").and_then(|v| v.as_str()) {
            Some("soft-clamp") => 1.0,
            Some("wrap-back") => 2.0,
            _ => 0.0,
        };
        params.insert("__cell_overflow".to_string(), ov);
    }
    if kind == "paint-bucket" {
        // Donor selector (vfx.rs:890) and mode (vfx.rs:895).
        let sel = match effect.params.get("selector").and_then(|v| v.as_str()) {
            Some("straight-color") => 1.0,
            Some("transparency") => 2.0,
            Some("opacity") => 3.0,
            _ => 0.0,
        };
        params.insert("__paint_selector".to_string(), sel);
        let mode = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("behind") => 1.0,
            Some("add") => 2.0,
            Some("multiply") => 3.0,
            Some("screen") => 4.0,
            _ => 0.0,
        };
        params.insert("__paint_mode".to_string(), mode);
    }
    if kind == "magnify" {
        // Donor shape (vfx.rs:327): Circle, Square -> 0, 1.
        let shape = match effect.params.get("shape").and_then(|v| v.as_str()) {
            Some("square") => 1.0,
            _ => 0.0,
        };
        params.insert("__mag_shape".to_string(), shape);
        // Donor SIMPLE_BLEND (Normal, Add, Screen, Multiply, Overlay).
        let mode = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("add") => 1.0,
            Some("screen") => 2.0,
            Some("multiply") => 3.0,
            Some("overlay") => 4.0,
            _ => 0.0,
        };
        params.insert("__mag_mode".to_string(), mode);
    }
    if kind == "turbulent-displace" {
        // Donor displacement 9-way (vfx.rs:342-357), default Turbulent (0).
        let tk = match effect
            .params
            .get("displacementKind")
            .and_then(|v| v.as_str())
        {
            Some("bulge") => 1.0,
            Some("twist") => 2.0,
            Some("turbulent-smoother") => 3.0,
            Some("bulge-smoother") => 4.0,
            Some("twist-smoother") => 5.0,
            Some("vertical") => 6.0,
            Some("horizontal") => 7.0,
            Some("cross") => 8.0,
            _ => 0.0,
        };
        params.insert("__turb_kind".to_string(), tk);
        // Donor pinning (vfx.rs:366): None, Pin All, Pin Horizontal,
        // Pin Vertical -> 0..3; donor default Pin All (1).
        let pin = match effect.params.get("pinning").and_then(|v| v.as_str()) {
            Some("none") => 0.0,
            Some("horizontal") => 2.0,
            Some("vertical") => 3.0,
            _ => 1.0,
        };
        params.insert("__turb_pinning".to_string(), pin);
        let cycle = match effect.params.get("cycle") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__turb_cycle".to_string(), cycle);
    }
    // Batch B/C string-select + bool bridges (same pattern: from_browser only
    // sees f64, so strings/bools are encoded here into numeric __ keys).
    if kind == "bokeh-blur" {
        // Donor shape choices (vfx.rs:218): Circle, Triangle, Square,
        // Pentagon, Hexagon, Octagon -> 0..5; donor default Hexagon (4).
        let shape = match effect.params.get("shape").and_then(|v| v.as_str()) {
            Some("triangle") => 1.0,
            Some("square") => 2.0,
            Some("pentagon") => 3.0,
            Some("hexagon") => 4.0,
            Some("octagon") => 5.0,
            Some("circle") => 0.0,
            _ => 4.0,
        };
        params.insert("__bokeh_shape".to_string(), shape);
    }
    if kind == "channel-blur" {
        let dims = match effect.params.get("dimensions").and_then(|v| v.as_str()) {
            Some("horizontal") => 1.0,
            Some("vertical") => 2.0,
            _ => 0.0,
        };
        params.insert("__channel_dimensions".to_string(), dims);
        // Donor default repeat_edge = false (vfx.rs channel_blur).
        let repeat = match effect.params.get("repeatEdgePixels") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__channel_repeat".to_string(), repeat);
    }
    if kind == "compound-blur" {
        let invert = match effect.params.get("invert") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__compound_invert".to_string(), invert);
    }
    if kind == "focus-blur" {
        let shape = match effect.params.get("shape").and_then(|v| v.as_str()) {
            Some("linear") => 1.0,
            _ => 0.0,
        };
        params.insert("__focus_shape".to_string(), shape);
        let show = match effect.params.get("show") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__focus_show".to_string(), show);
    }
    if kind == "ultra-key" {
        // Donor output choices (effect.rs:694): Composite, Alpha Channel,
        // Color Channel -> 0, 1, 2 (impl treats != 1 as composite).
        let output = match effect.params.get("output").and_then(|v| v.as_str()) {
            Some("alpha") => 1.0,
            Some("color") => 2.0,
            _ => 0.0,
        };
        params.insert("__ultra_output".to_string(), output);
        // Donor setting choices: Default, Relaxed, Aggressive, Custom.
        let setting = match effect.params.get("setting").and_then(|v| v.as_str()) {
            Some("relaxed") => 1.0,
            Some("aggressive") => 2.0,
            Some("custom") => 3.0,
            _ => 0.0,
        };
        params.insert("__ultra_setting".to_string(), setting);
    }
    // Wave 1 bool bridges (toggles arrive as JSON bools, not f64).
    for (kind_name, key, target) in [
        ("crop", "zoom", "__crop_zoom"),
        ("transform", "uniformScale", "__transform_uniform"),
        ("ellipse", "composite", "__ellipse_composite"),
        ("checkerboard", "square", "__checker_square"),
        ("cell-pattern", "invert", "__cell_invert"),
        ("paint-bucket", "invert", "__paint_invert"),
        ("alpha-glow", "useEnd", "__aglow_use_end"),
        ("alpha-glow", "fadeOut", "__aglow_fade_out"),
        ("block-dissolve", "soft", "__block_soft"),
        ("color-pass", "reverse", "__pass_reverse"),
        ("channel-mix", "monochrome", "__mix_mono"),
        ("color-replace", "solid", "__replace_solid"),
        ("alpha-adjust", "ignore", "__alpha_ignore"),
        ("alpha-adjust", "invert", "__alpha_invert"),
        ("alpha-adjust", "mask_only", "__alpha_mask_only"),
        ("logo-cutout", "unmultiply", "__logo_unmult"),
        ("logo-cutout", "invert", "__logo_invert"),
        ("find-edges", "invert", "__edge_invert"),
        ("stroke", "only", "__stroke_only"),
        ("edge-glow", "only", "__edge_only"),
        ("volumetric-rays", "only", "__vol_only"),
        ("wonder-glow", "useColor", "__wonder_use_color"),
        ("long-shadow", "only", "__long_only"),
        ("drop-shadow", "only", "__drop_only"),
    ] {
        if kind == kind_name {
            let v = match effect.params.get(key) {
                Some(serde_json::Value::Bool(true)) => 1.0,
                // Logo unmultiply defaults true in the donor def.
                _ if key == "unmultiply" && effect.params.get(key).is_none() => 1.0,
                _ => 0.0,
            };
            params.insert(target.to_string(), v);
        }
    }
    if kind == "logo-cutout" {
        // Donor background choices: White, Black, Custom Color.
        let bg = match effect.params.get("background").and_then(|v| v.as_str()) {
            Some("black") => 1.0,
            Some("custom") => 2.0,
            _ => 0.0,
        };
        params.insert("__logo_bg".to_string(), bg);
    }
    // Wave 3 selects (donor choice indices). These must land in `params`
    // BEFORE from_browser consumes it (same pre-pass as Batch B/C).
    if kind == "brush-strokes" {
        // Donor surface choices (vfx.rs:594): Paint On Original Image,
        // Paint On Transparent, Paint On White, Paint On Black -> 0..3.
        let surface = match effect.params.get("surface").and_then(|v| v.as_str()) {
            Some("transparent") => 1.0,
            Some("white") => 2.0,
            Some("black") => 3.0,
            _ => 0.0,
        };
        params.insert("__brush_surface".to_string(), surface);
    }
    if kind == "roughen-edges" {
        // Donor edge_type choices (vfx.rs:614): Roughen, Roughen Color,
        // Cut, Spiky, Rusty, Rusty Color, Photocopy, Photocopy Color.
        let edge_type = match effect.params.get("edgeType").and_then(|v| v.as_str()) {
            Some("roughen-color") => 1.0,
            Some("cut") => 2.0,
            Some("spiky") => 3.0,
            Some("rusty") => 4.0,
            Some("rusty-color") => 5.0,
            Some("photocopy") => 6.0,
            Some("photocopy-color") => 7.0,
            _ => 0.0,
        };
        params.insert("__rough_edge_type".to_string(), edge_type);
    }
    if kind == "stroke" {
        // Donor position choices (vfx.rs:784): Outside, Center, Inside.
        let position = match effect.params.get("position").and_then(|v| v.as_str()) {
            Some("center") => 1.0,
            Some("inside") => 2.0,
            _ => 0.0,
        };
        params.insert("__stroke_position".to_string(), position);
    }
    // Wave 3 Batch 2 selects (donor choice indices, pre-pass).
    if kind == "glint" {
        // Donor rays choices (vfx.rs:507): 2, 4, 6, 8 -> 0..3.
        // Donor default is 4 rays (index 1).
        let rays = match effect.params.get("rays").and_then(|v| v.as_str()) {
            Some("2") => 0.0,
            Some("6") => 2.0,
            Some("8") => 3.0,
            _ => 1.0,
        };
        params.insert("__glint_rays".to_string(), rays);
    }
    if kind == "light-leaks" {
        // Donor mode choices (vfx.rs:527): Screen, Add, Overlay -> 0..2.
        let mode = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("add") => 1.0,
            Some("overlay") => 2.0,
            _ => 0.0,
        };
        params.insert("__leaks_mode".to_string(), mode);
    }
    if kind == "rgb-split" {
        // Donor mode choices (vfx.rs:535): Linear, Radial.
        let radial = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("radial") => 1.0,
            _ => 0.0,
        };
        params.insert("__rgb_radial".to_string(), radial);
    }
    if kind == "wonder-glow" {
        // Donor mode choices (vfx.rs:566): Add, Screen.
        let screen = match effect.params.get("mode").and_then(|v| v.as_str()) {
            Some("screen") => 1.0,
            _ => 0.0,
        };
        params.insert("__wonder_screen".to_string(), screen);
    }
    if kind == "lens-flare" {
        // Donor lens choices: 50-300mm Zoom, 35mm Prime, 105mm Prime,
        // Anamorphic -> 0..3.
        let lens = match effect.params.get("lensType").and_then(|v| v.as_str()) {
            Some("prime35") => 1.0,
            Some("prime105") => 2.0,
            Some("anamorphic") => 3.0,
            _ => 0.0,
        };
        params.insert("__flare_lens_type".to_string(), lens);
    }
    // Wave 3 Batch 3 selects + bool defaults (pre-pass).
    if kind == "gradient" {
        // Donor shape choices (vfx.rs:400): Linear, Radial, Reflected,
        // Diamond -> 0..3.
        let shape = match effect.params.get("shape").and_then(|v| v.as_str()) {
            Some("radial") => 1.0,
            Some("reflected") => 2.0,
            Some("diamond") => 3.0,
            _ => 0.0,
        };
        params.insert("__grad_shape".to_string(), shape);
    }
    if kind == "long-shadow" {
        // Donor Fade defaults true (vfx.rs:579): absent means faded.
        let fade = match effect.params.get("fade") {
            Some(serde_json::Value::Bool(false)) => 0.0,
            _ => 1.0,
        };
        params.insert("__long_fade".to_string(), fade);
    }
    // Transform preset selects + bool defaults (donor choice indices).
    if kind == "move" {
        let e = match effect.params.get("easing").and_then(|v| v.as_str()) {
            Some("ease-in") => 1.0,
            Some("ease-out") => 2.0,
            Some("ease-in-out") => 3.0,
            _ => 3.0,
        };
        params.insert("__move_easing".to_string(), e);
    }
    if kind == "rotate-3d" {
        let hide = match effect.params.get("hideBack") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__rot3d_hide_back".to_string(), hide);
    }
    if kind == "spacer" {
        let uniform = match effect.params.get("uniform") {
            Some(serde_json::Value::Bool(false)) => 0.0,
            _ => 1.0,
        };
        params.insert("__spacer_uniform".to_string(), uniform);
        let fill = match effect.params.get("fill") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__spacer_fill".to_string(), fill);
    }
    if kind == "wiggle" {
        let dims = match effect.params.get("dimensions").and_then(|v| v.as_str()) {
            Some("horizontal") => 1.0,
            Some("vertical") => 2.0,
            _ => 0.0,
        };
        params.insert("__wiggle_dims".to_string(), dims);
    }
    // Wave 3 Batch 4: string-select + bool bridges for the six new donor
    // effects (same pattern — from_browser only sees f64).
    if kind == "cineon-converter" {
        // Donor conversion choices (vfx.rs:757): Log to Linear,
        // Linear to Log, Log to Log -> 0, 1, 2; donor default 0.
        let mode = match effect.params.get("conversion").and_then(|v| v.as_str()) {
            Some("linearToLog") => 1.0,
            Some("logToLog") => 2.0,
            Some("logToLinear") => 0.0,
            _ => 0.0,
        };
        params.insert("__cineon_mode".to_string(), mode);
    }
    if kind == "noise" {
        let colored = match effect.params.get("color") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__noise_color".to_string(), colored);
        let clip = match effect.params.get("clip") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__noise_clip".to_string(), clip);
    }
    if kind == "clone" {
        let mirror = match effect.params.get("mirror") {
            Some(serde_json::Value::Bool(true)) => 1.0,
            _ => 0.0,
        };
        params.insert("__clone_mirror".to_string(), mirror);
    }
    if kind == "auto-align" {
        // Donor alignment choices (vfx.rs:746): None, Left, Center, Right
        // (and None, Top, Center, Bottom) -> 0..3; donor default 2.
        let horizontal = match effect.params.get("horizontal").and_then(|v| v.as_str()) {
            Some("left") => 1.0,
            Some("center") => 2.0,
            Some("right") => 3.0,
            Some("none") => 0.0,
            _ => 2.0,
        };
        params.insert("__aa_horizontal".to_string(), horizontal);
        let vertical = match effect.params.get("vertical").and_then(|v| v.as_str()) {
            Some("top") => 1.0,
            Some("center") => 2.0,
            Some("bottom") => 3.0,
            Some("none") => 0.0,
            _ => 2.0,
        };
        params.insert("__aa_vertical".to_string(), vertical);
    }
    // Normalize browser-space params (percent/UI units) into canonical factor space.
    let mut canonical = EffectParams::from_browser(&kind, &params);
    if kind == "wave-warp" {
        // Donor phase formula `seconds * speed * TAU` (effects.rs:229) plus
        // the static phase offset control.
        canonical.wave_phase_rad =
            clip_time_ms as f32 / 1000.0 * canonical.wave_speed * std::f32::consts::TAU
                + canonical.wave_phase_deg.to_radians();
    }
    if kind == "strobe" {
        // Donor gate `seconds % period < duration` (effects.rs:202) with
        // the donor's `period.max(0.001)` guard, evaluated at clip-local
        // time so the kernel stays a pure pixel function.
        let seconds = clip_time_ms as f64 / 1000.0;
        let period = effect
            .params
            .get("period")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.5)
            .max(0.001);
        let duration = effect
            .params
            .get("duration")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.05);
        canonical.strobe_on = seconds.rem_euclid(period) < duration;
    }
    if kind == "posterize-time" {
        // Donor quantization `q = floor(t·rate + 1e-6)/rate` (temporal.rs:18)
        // precomputed from clip-local time; the seek delta maps the offset to
        // source ms (static-speed assumption, same as the donor's `env.frame`
        // clip-time lookup). The renderer applies it via the temporal cache.
        let seconds = clip_time_ms as f64 / 1000.0;
        let rate = canonical.posterize_rate.max(0.01);
        let q = (seconds * rate + 1e-6).floor() / rate;
        canonical.posterize_seek_delta_ms = (q - seconds) * 1000.0;
    }
    if kind == "light-leaks" {
        // Donor animation clock `t = seconds * speed` (lights.rs:173)
        // precomputed from clip-local time so the kernel stays a pure
        // pixel function and keyframed speed animates correctly.
        let speed = effect
            .params
            .get("speed")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        canonical.leaks_t = clip_time_ms as f32 / 1000.0 * speed as f32;
    }
    if kind == "noise" {
        // Donor grain frame index `(cx.seconds * 30) as u64` (color.rs:447),
        // precomputed from clip-local time so the kernel stays a pure pixel
        // function and animated grain re-seeds deterministically per frame.
        canonical.noise_t = clip_time_ms as f64 / 1000.0;
    }
    if kind == "lightning" {
        // Donor re-strike clock `(seconds * speed / 10).floor`
        // (`stylize.rs:510`), precomputed from clip-local time so the kernel
        // stays a pure pixel function and bolts re-draw over time.
        let speed = effect
            .params
            .get("speed")
            .and_then(|v| v.as_f64())
            .unwrap_or(10.0)
            .max(0.0);
        canonical.lightning_strike = (clip_time_ms as f64 / 1000.0 * speed / 10.0).floor() as f32;
    }
    // Transform preset clocks/easing — donor easing + clip progress
    // resolved here from clip-local time so the kernels stay pure pixel
    // functions (and keyframed params animate the frame result).
    {
        let seconds = clip_time_ms / 1000.0;
        let progress = clip_progress(clip_time_ms);
        let span = effect
            .params
            .get("__frame_span")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .max(0.0);
        let ease_kind = easing_index_opt(effect.params.get("easing").and_then(|v| v.as_str()));
        let eased = ease_curve(ease_kind, progress);
        match kind.as_str() {
            "grow" => {
                canonical.grow_scale_pct = ease_pair(
                    effect
                        .params
                        .get("from")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(100.0),
                    effect
                        .params
                        .get("to")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(120.0),
                    eased,
                ) as f32;
            }
            "shrink" => {
                canonical.shrink_scale_pct = ease_pair(
                    effect
                        .params
                        .get("from")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(120.0),
                    effect
                        .params
                        .get("to")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(100.0),
                    eased,
                ) as f32;
            }
            "move" => {
                canonical.move_progress = progress as f32;
                canonical.move_span = span as f32;
                canonical.move_easing = ease_kind as f32;
            }
            "spin" => {
                let ang = effect
                    .params
                    .get("amount")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(360.0);
                canonical.spin_angle_deg = (ang * progress) as f32;
            }
            "wiggle" => {
                canonical.wiggle_t = seconds
                    * effect
                        .params
                        .get("frequency")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(2.0);
            }
            "camera-shake" => {
                canonical.shake_t0 = seconds;
            }
            _ => {}
        }
    }

    /// Donor easing curves (`vfx/mod.rs:429-437`): Linear, Ease In, Ease Out,
    /// Ease In and Out. `clamp(0..1)` exactly like the donor.
    pub fn ease_curve(kind: u32, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match kind {
            1 => t * t,
            2 => 1.0 - (1.0 - t) * (1.0 - t),
            3 => t * t * (3.0 - 2.0 * t),
            _ => t,
        }
    }

    /// Donor easing choice (EASINGS: Linear, Ease In, Ease Out, Ease In and
    /// Out) mapped to the kernel's u32 index.
    fn easing_index_opt(s: Option<&str>) -> u32 {
        match s {
            Some("ease-in") => 1,
            Some("ease-out") => 2,
            Some("ease-in-out") => 3,
            _ => 0,
        }
    }

    /// Canonical per-effect masks (`effect.params.effectMasks`) — same ClipMasks
    /// schema and parser as clip-level opacity masks. Mask = spatial selector
    /// for the effect; the effect implementation itself is untouched.
    let masks = super::clip_eval::parse_mask_bag(effect.params.get("effectMasks"));

    EvaluatedEffect {
        effect_id: effect.id.clone(),
        kind: kind.clone(),
        params: canonical,
        // Authored strings (text controls) bypass the f64 param map.
        // Generated texts: timecode from clip time + sequence fps,
        // clip-name/metadata from the owning clip's name
        // (donor `cx.timecode` / `cx.clip_name`).
        text: if kind == "timecode" {
            format_timecode(clip_time_ms, sequence_fps())
        } else if kind == "clip-name" {
            clip_name_override()
        } else if kind == "metadata-burnin" {
            burnin_text(
                clip_time_ms,
                sequence_fps(),
                &clip_name_override(),
                &effect
                    .params
                    .get("prefix")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                effect
                    .params
                    .get("source")
                    .and_then(|v| v.as_str())
                    .unwrap_or("sequence-timecode"),
            )
        } else {
            effect
                .params
                .get("text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        },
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

    fn track(
        property: &str,
        default_value: f64,
        keyframes: Vec<ner_snapshot::Keyframe>,
    ) -> KeyframeTrack {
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

    fn named_effect(kind: &str, params: serde_json::Map<String, serde_json::Value>) -> Effect {
        Effect {
            id: "fx-bc".to_string(),
            kind: kind.to_string(),
            params: params.into_iter().collect(),
            enabled: true,
        }
    }

    fn eval_static(effect: &Effect) -> EvaluatedEffect {
        evaluate_effect(effect, 0, None, 250.0, "clip-1", 7, false)
    }

    #[test]
    fn format_timecode_counts_frames() {
        assert_eq!(format_timecode(0.0, 30.0), "00:00:00:00");
        assert_eq!(format_timecode(1000.0, 30.0), "00:00:01:00");
        assert_eq!(format_timecode(1500.0, 30.0), "00:00:01:15");
        assert_eq!(format_timecode(61_000.0, 25.0), "00:01:01:00");
        assert_eq!(format_timecode(-100.0, 30.0), "00:00:00:00");
    }

    #[test]
    fn timecode_text_comes_from_clip_time_and_fps() {
        set_sequence_fps(25.0);
        let out = evaluate_effect(
            &named_effect("timecode", serde_json::Map::new()),
            0,
            None,
            2000.0,
            "clip-1",
            7,
            false,
        );
        assert_eq!(out.text, "00:00:02:00", "got {}", out.text);
        set_sequence_fps(30.0);
    }

    #[test]
    fn simple_text_carries_the_authored_string() {
        let mut p = serde_json::Map::new();
        p.insert("text".to_string(), json!("Hello"));
        let out = eval_static(&named_effect("simple-text", p));
        assert_eq!(out.text, "Hello");
        assert_eq!(
            eval_static(&named_effect("simple-text", serde_json::Map::new())).text,
            ""
        );
    }

    #[test]
    fn clip_name_comes_from_the_owning_clip() {
        set_clip_name("My Clip");
        let out = eval_static(&named_effect("clip-name", serde_json::Map::new()));
        assert_eq!(out.text, "My Clip");
        set_clip_name("");
    }

    #[test]
    fn burnin_sources_format() {
        set_sequence_fps(30.0);
        set_clip_name("Scene 1");
        let mut p = serde_json::Map::new();
        p.insert("source".to_string(), json!("frame-number"));
        p.insert("prefix".to_string(), json!("F"));
        let out = evaluate_effect(
            &named_effect("metadata-burnin", p),
            0,
            None,
            1000.0,
            "clip-1",
            7,
            false,
        );
        assert_eq!(out.text, "F 30", "got {}", out.text);
        let mut q = serde_json::Map::new();
        q.insert("source".to_string(), json!("clip-name"));
        let out = evaluate_effect(
            &named_effect("metadata-burnin", q),
            0,
            None,
            1000.0,
            "clip-1",
            7,
            false,
        );
        assert_eq!(out.text, "Scene 1", "got {}", out.text);
        set_clip_name("");
    }

    #[test]
    fn batch_bc_string_select_and_bool_bridges_reach_canonical_params() {
        // Bokeh iris shape string -> numeric (donor default hexagon = 4).
        let mut p = serde_json::Map::new();
        p.insert("shape".to_string(), json!("square"));
        p.insert("amount".to_string(), json!(60.0));
        let out = eval_static(&named_effect("bokeh-blur", p));
        assert_eq!(out.params.bokeh_shape, 2.0);
        assert_eq!(out.params.bokeh_amount, 60.0);
        // Missing shape falls back to the donor default (hexagon).
        let out = eval_static(&named_effect("bokeh-blur", serde_json::Map::new()));
        assert_eq!(out.params.bokeh_shape, 4.0);
        // Channel dimensions string + repeat bool.
        let mut p = serde_json::Map::new();
        p.insert("dimensions".to_string(), json!("vertical"));
        p.insert("repeatEdgePixels".to_string(), json!(true));
        p.insert("red".to_string(), json!(50.0));
        let out = eval_static(&named_effect("channel-blur", p));
        assert_eq!(out.params.channel_dimensions, 2.0);
        assert!(out.params.channel_repeat_edge);
        assert_eq!(out.params.channel_blur[0], 50.0);
        // Donor default repeat_edge is false (unlike gaussian-blur's true).
        let out = eval_static(&named_effect("channel-blur", serde_json::Map::new()));
        assert!(!out.params.channel_repeat_edge);
        // Compound invert bool; focus shape/show.
        let mut p = serde_json::Map::new();
        p.insert("invert".to_string(), json!(true));
        let out = eval_static(&named_effect("compound-blur", p));
        assert!(out.params.compound_invert);
        let mut p = serde_json::Map::new();
        p.insert("shape".to_string(), json!("linear"));
        p.insert("show".to_string(), json!(true));
        let out = eval_static(&named_effect("focus-blur", p));
        assert_eq!(out.params.focus_shape, 1.0);
        assert!(out.params.focus_show);
        // Ultra output select + hex key color decode.
        let mut p = serde_json::Map::new();
        p.insert("output".to_string(), json!("alpha"));
        p.insert("setting".to_string(), json!("aggressive"));
        p.insert("keyColor".to_string(), json!("#ff0000"));
        p.insert("highlight".to_string(), json!(20.0));
        p.insert("choke".to_string(), json!(10.0));
        let out = eval_static(&named_effect("ultra-key", p));
        assert_eq!(out.params.ultra_output, 1.0);
        assert_eq!(out.params.ultra_setting, 2.0);
        assert_eq!(out.params.ultra_key_color, [255.0, 0.0, 0.0]);
        assert_eq!(out.params.ultra_highlight, 20.0);
        assert_eq!(out.params.ultra_choke, 10.0);
        // Donor default setting is Default (0).
        let out = eval_static(&named_effect("ultra-key", serde_json::Map::new()));
        assert_eq!(out.params.ultra_setting, 0.0);
        // Color-key hex decode + numeric tolerance/feather passthrough.
        let mut p = serde_json::Map::new();
        p.insert("color".to_string(), json!("#0000ff"));
        p.insert("tolerance".to_string(), json!(100.0));
        let out = eval_static(&named_effect("color-key", p));
        assert_eq!(out.params.color_key_color, [0.0, 0.0, 255.0]);
        assert_eq!(out.params.color_tolerance, 100.0);
        // Wave 1: hex colors, bools and selects reach canonical params.
        let mut p = serde_json::Map::new();
        p.insert("color".to_string(), json!("#ff0000"));
        p.insert("reverse".to_string(), json!(true));
        let out = eval_static(&named_effect("color-pass", p));
        assert_eq!(out.params.pass_key_color, [255.0, 0.0, 0.0]);
        assert!(out.params.pass_reverse);
        let mut p = serde_json::Map::new();
        p.insert("monochrome".to_string(), json!(true));
        p.insert("rr".to_string(), json!(50.0));
        let out = eval_static(&named_effect("channel-mix", p));
        assert!(out.params.mix_mono);
        assert_eq!(out.params.mix_matrix[0], 50.0);
        let mut p = serde_json::Map::new();
        p.insert("target".to_string(), json!("#ff0000"));
        p.insert("replace".to_string(), json!("#0000ff"));
        p.insert("solid".to_string(), json!(true));
        let out = eval_static(&named_effect("color-replace", p));
        assert_eq!(out.params.replace_target, [255.0, 0.0, 0.0]);
        assert_eq!(out.params.replace_color, [0.0, 0.0, 255.0]);
        assert!(out.params.replace_solid);
        let mut p = serde_json::Map::new();
        p.insert("background".to_string(), json!("custom"));
        p.insert("color".to_string(), json!("#123456"));
        p.insert("unmultiply".to_string(), json!(false));
        let out = eval_static(&named_effect("logo-cutout", p));
        assert_eq!(out.params.logo_bg, 2.0);
        assert_eq!(out.params.logo_color, [18.0, 52.0, 86.0]);
        assert!(!out.params.logo_unmult);
        // Logo unmultiply defaults true like the donor def.
        let out = eval_static(&named_effect("logo-cutout", serde_json::Map::new()));
        assert!(out.params.logo_unmult);
    }

    #[test]
    fn wave3_stylize_bridges_reach_canonical_params() {
        // Brush surface select + numeric passthrough.
        let mut p = serde_json::Map::new();
        p.insert("surface".to_string(), json!("white"));
        p.insert("angle".to_string(), json!(90.0));
        let out = eval_static(&named_effect("brush-strokes", p));
        assert_eq!(out.params.brush_surface, 2.0);
        assert_eq!(out.params.brush_angle_deg, 90.0);
        let out = eval_static(&named_effect("brush-strokes", serde_json::Map::new()));
        assert_eq!(out.params.brush_surface, 0.0);
        // Roughen edge-type select + hex edge color.
        let mut p = serde_json::Map::new();
        p.insert("edgeType".to_string(), json!("photocopy"));
        p.insert("edgeColor".to_string(), json!("#cc8033"));
        p.insert("border".to_string(), json!(12.0));
        let out = eval_static(&named_effect("roughen-edges", p));
        assert_eq!(out.params.rough_edge_type, 6.0);
        assert_eq!(out.params.rough_edge_color, [204.0, 128.0, 51.0]);
        assert_eq!(out.params.rough_border_px, 12.0);
        // Find-edges invert bool; mosaic numerics.
        let mut p = serde_json::Map::new();
        p.insert("invert".to_string(), json!(true));
        let out = eval_static(&named_effect("find-edges", p));
        assert!(out.params.edge_invert);
        let mut p = serde_json::Map::new();
        p.insert("horizontal".to_string(), json!(7.0));
        p.insert("softness".to_string(), json!(50.0));
        let out = eval_static(&named_effect("mosaic", p));
        assert_eq!(out.params.mosaic_bx, 7.0);
        assert_eq!(out.params.mosaic_soft, 50.0);
        // Stroke position select + hex color + only bool.
        let mut p = serde_json::Map::new();
        p.insert("position".to_string(), json!("inside"));
        p.insert("color".to_string(), json!("#ff0000"));
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("stroke", p));
        assert_eq!(out.params.stroke_position, 2.0);
        assert_eq!(out.params.stroke_color, [255.0, 0.0, 0.0]);
        assert!(out.params.stroke_only);
        // Strobe hex color + gate at clip-local time: period 0.5 s,
        // duration 0.05 s → open at 10 ms, closed at 300 ms.
        let mut p = serde_json::Map::new();
        p.insert("color".to_string(), json!("#ffffff"));
        p.insert("period".to_string(), json!(0.5));
        p.insert("duration".to_string(), json!(0.05));
        let effect = named_effect("strobe", p);
        let open = evaluate_effect(&effect, 0, None, 10.0, "clip-1", 7, false);
        assert!(open.params.strobe_on);
        assert_eq!(open.params.strobe_color, [255.0, 255.0, 255.0]);
        let closed = evaluate_effect(&effect, 0, None, 300.0, "clip-1", 7, false);
        assert!(!closed.params.strobe_on);
    }

    #[test]
    fn wave3_lights_bridges_reach_canonical_params() {
        // Echo numeric + hex glow color.
        let mut p = serde_json::Map::new();
        p.insert("echoes".to_string(), json!(6.0));
        p.insert("color".to_string(), json!("#ffd999"));
        let out = eval_static(&named_effect("echo-glow", p));
        assert_eq!(out.params.echo_count, 6.0);
        assert_eq!(out.params.echo_color, [255.0, 217.0, 153.0]);
        // Edge only-bool.
        let mut p = serde_json::Map::new();
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("edge-glow", p));
        assert!(out.params.edge_only);
        // Glint rays select + colorize.
        let mut p = serde_json::Map::new();
        p.insert("rays".to_string(), json!("8"));
        p.insert("colorize".to_string(), json!(50.0));
        let out = eval_static(&named_effect("glint", p));
        assert_eq!(out.params.glint_rays, 3.0);
        assert_eq!(out.params.glint_colorize, 50.0);
        let out = eval_static(&named_effect("glint", serde_json::Map::new()));
        assert_eq!(out.params.glint_rays, 1.0);
        // Leaks colors + mode select + clock precompute (speed 2 at
        // 500 ms -> t = 1.0).
        let mut p = serde_json::Map::new();
        p.insert("c1".to_string(), json!("#ff731a"));
        p.insert("c2".to_string(), json!("#ff2659"));
        p.insert("mode".to_string(), json!("overlay"));
        p.insert("speed".to_string(), json!(2.0));
        let effect = named_effect("light-leaks", p);
        let out = evaluate_effect(&effect, 0, None, 500.0, "clip-1", 7, false);
        assert_eq!(out.params.leaks_c1, [255.0, 115.0, 26.0]);
        assert_eq!(out.params.leaks_c2, [255.0, 38.0, 89.0]);
        assert_eq!(out.params.leaks_mode, 2.0);
        assert!((out.params.leaks_t - 1.0).abs() < 1e-6);
        // RGB radial select.
        let mut p = serde_json::Map::new();
        p.insert("mode".to_string(), json!("radial"));
        p.insert("amount".to_string(), json!(20.0));
        let out = eval_static(&named_effect("rgb-split", p));
        assert!(out.params.rgb_radial);
        assert_eq!(out.params.rgb_amount_px, 20.0);
        // Volumetric center defaults to the donor auto point (50, 25).
        let out = eval_static(&named_effect("volumetric-rays", serde_json::Map::new()));
        assert_eq!(out.params.vol_cx_pct, 50.0);
        assert_eq!(out.params.vol_cy_pct, 25.0);
        let mut p = serde_json::Map::new();
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("volumetric-rays", p));
        assert!(out.params.vol_only);
        // Wonder mode select + use-color bool.
        let mut p = serde_json::Map::new();
        p.insert("mode".to_string(), json!("screen"));
        p.insert("useColor".to_string(), json!(true));
        let out = eval_static(&named_effect("wonder-glow", p));
        assert!(out.params.wonder_screen);
        assert!(out.params.wonder_use_color);
        // Flare lens select + ghosts + brightness clamp.
        let mut p = serde_json::Map::new();
        p.insert("lensType".to_string(), json!("anamorphic"));
        p.insert("ghosts".to_string(), json!(5.0));
        p.insert("brightness".to_string(), json!(400.0));
        let out = eval_static(&named_effect("lens-flare", p));
        assert_eq!(out.params.flare_lens_type, 3.0);
        assert_eq!(out.params.flare_ghosts, 5.0);
        assert_eq!(out.params.flare_brightness, 300.0);
    }

    #[test]
    fn wave3_batch3_bridges_reach_canonical_params() {
        // Gradient shape select + endpoint hex colors.
        let mut p = serde_json::Map::new();
        p.insert("shape".to_string(), json!("radial"));
        p.insert("startColor".to_string(), json!("#000000"));
        p.insert("endColor".to_string(), json!("#ffffff"));
        p.insert("midpoint".to_string(), json!(30.0));
        let out = eval_static(&named_effect("gradient", p));
        assert_eq!(out.params.grad_shape, 1.0);
        assert_eq!(out.params.grad_start_color, [0.0, 0.0, 0.0]);
        assert_eq!(out.params.grad_end_color, [255.0, 255.0, 255.0]);
        assert_eq!(out.params.grad_midpoint, 30.0);
        // Gradient start defaults to the donor auto point (50, 0).
        let out = eval_static(&named_effect("gradient", serde_json::Map::new()));
        assert_eq!(out.params.grad_start_x_pct, 50.0);
        assert_eq!(out.params.grad_start_y_pct, 0.0);
        assert_eq!(out.params.grad_end_y_pct, 100.0);
        // Four-color corners + blend/opacity.
        let mut p = serde_json::Map::new();
        p.insert("c1".to_string(), json!("#ffff00"));
        p.insert("c4".to_string(), json!("#0000ff"));
        p.insert("blend".to_string(), json!(200.0));
        let out = eval_static(&named_effect("four-color-gradient", p));
        assert_eq!(out.params.four_c1, [255.0, 255.0, 0.0]);
        assert_eq!(out.params.four_c4, [0.0, 0.0, 255.0]);
        assert_eq!(out.params.four_blend, 200.0);
        // Long shadow: fade defaults true like the donor def.
        let out = eval_static(&named_effect("long-shadow", serde_json::Map::new()));
        assert!(out.params.long_fade);
        assert!(!out.params.long_only);
        let mut p = serde_json::Map::new();
        p.insert("fade".to_string(), json!(false));
        p.insert("only".to_string(), json!(true));
        p.insert("length".to_string(), json!(200.0));
        let out = eval_static(&named_effect("long-shadow", p));
        assert!(!out.params.long_fade);
        assert!(out.params.long_only);
        assert_eq!(out.params.long_length_px, 200.0);
        // Drop shadow numerics + only bool.
        let mut p = serde_json::Map::new();
        p.insert("distance".to_string(), json!(12.0));
        p.insert("softness".to_string(), json!(8.0));
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("drop-shadow", p));
        assert_eq!(out.params.drop_distance_px, 12.0);
        assert_eq!(out.params.drop_softness, 8.0);
        assert!(out.params.drop_only);
        // Basic 3D numerics.
        let mut p = serde_json::Map::new();
        p.insert("swivel".to_string(), json!(30.0));
        p.insert("tilt".to_string(), json!(-15.0));
        let out = eval_static(&named_effect("basic-3d", p));
        assert_eq!(out.params.basic_swivel_deg, 30.0);
        assert_eq!(out.params.basic_tilt_deg, -15.0);
    }

    #[test]
    fn batch_bc_keyframed_amount_animates_through_evaluation() {
        // A blur amount ramp 0 -> 100 over 1 s must resolve mid-ramp at
        // 500 ms (linear), proving keyframe animation reaches the kernels.
        // The static param must be present: tracks only override params the
        // panel persisted (effect_eval samples tracks per existing param).
        let mut p = serde_json::Map::new();
        p.insert("amount".to_string(), json!(20.0));
        let effect = named_effect("bokeh-blur", p);
        let (key, t) = ramp_track("fx-bc", "amount", "linear");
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
            (out.params.bokeh_amount - 50.0).abs() < 1e-6,
            "keyframed amount must hit the ramp midpoint, got {}",
            out.params.bokeh_amount
        );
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
            vec![kf(0.0, 0.0, "hold", None), kf(1000.0, 80.0, "hold", None)],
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

    // ── Nested (dotted) Lumetri parameter paths ─────────────────────────────

    /// A Lumetri effect whose params are NESTED, exactly as the panel stores
    /// them (`basicCorrection.whiteBalance.temperature`).
    fn lumetri_effect(effect_id: &str, temperature: f64) -> Effect {
        let mut params = serde_json::Map::new();
        let mut white_balance = serde_json::Map::new();
        white_balance.insert("temperature".to_string(), json!(temperature));
        white_balance.insert("tint".to_string(), json!(0.0));
        let mut basic = serde_json::Map::new();
        basic.insert("whiteBalance".to_string(), json!(white_balance));
        params.insert("basicCorrection".to_string(), json!(basic));
        Effect {
            id: effect_id.to_string(),
            kind: "lumetri-color".to_string(),
            params: params.into_iter().collect(),
            enabled: true,
        }
    }

    #[test]
    fn a_nested_lumetri_path_resolves_against_the_nested_params() {
        // The canonical track name is `effect.{id}.{dotted.path}`. It must
        // resolve against the NESTED params — the flattened leaf lookup
        // ("effect.{id}.temperature") never matched it, so nested Lumetri
        // keyframes never animated natively.
        let effect = lumetri_effect("fx-lum", 10.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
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
            (out.params.lumetri_temperature - 50.0).abs() < 1e-6,
            "the nested temperature must follow its ramp, got {}",
            out.params.lumetri_temperature
        );
    }

    #[test]
    fn a_nested_path_is_evaluated_at_the_clip_local_time() {
        // The track times are CLIP-LOCAL milliseconds: the evaluator is
        // handed the clip-local time (the clip's `display.from` offset is
        // already subtracted by the caller), so a ramp authored at 500 ms
        // must be at its midpoint for a clip-local time of 500 ms.
        let effect = lumetri_effect("fx-lum", 0.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
        let tracks = tracks_with(key, t);
        let before = evaluate_effect(&effect, 0, Some(&tracks), 0.0, "clip-1", 15, false);
        let at = evaluate_effect(&effect, 0, Some(&tracks), 500.0, "clip-1", 15, false);
        let after = evaluate_effect(&effect, 0, Some(&tracks), 1000.0, "clip-1", 15, false);
        assert!(before.params.lumetri_temperature.abs() < 1e-6);
        assert!((at.params.lumetri_temperature - 50.0).abs() < 1e-6);
        assert!((after.params.lumetri_temperature - 100.0).abs() < 1e-6);
    }

    #[test]
    fn a_nested_path_does_not_collide_with_another_modules_leaf() {
        // `basicCorrection.whiteBalance.temperature` and
        // `hslSecondary.correction.temperature` are DIFFERENT parameters.
        // Resolving a path by its leaf name alone would animate both.
        let mut params = serde_json::Map::new();
        let mut white_balance = serde_json::Map::new();
        white_balance.insert("temperature".to_string(), json!(0.0));
        let mut basic = serde_json::Map::new();
        basic.insert("whiteBalance".to_string(), json!(white_balance));
        params.insert("basicCorrection".to_string(), json!(basic));
        let mut correction = serde_json::Map::new();
        correction.insert("temperature".to_string(), json!(0.0));
        let mut hsl = serde_json::Map::new();
        hsl.insert("correction".to_string(), json!(correction));
        params.insert("hslSecondary".to_string(), json!(hsl));
        let effect = Effect {
            id: "fx-lum".to_string(),
            kind: "lumetri-color".to_string(),
            params: params.into_iter().collect(),
            enabled: true,
        };

        let wb_key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let wb_track = track(
            &wb_key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
        let hsl_key = prop("fx-lum", "hslSecondary.correction.temperature");
        let hsl_track = track(
            &hsl_key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 40.0, "linear", None),
            ],
        );
        let mut tracks = HashMap::new();
        tracks.insert(wb_key, wb_track);
        tracks.insert(hsl_key, hsl_track);

        let out = evaluate_effect(&effect, 0, Some(&tracks), 500.0, "clip-1", 15, false);
        assert!(
            (out.params.lumetri_temperature - 50.0).abs() < 1e-6,
            "the white-balance temperature must follow its own track, got {}",
            out.params.lumetri_temperature
        );
        assert!(
            (out.params.lumetri_hsl_temperature - 20.0).abs() < 1e-6,
            "the HSL temperature must follow its own track, got {}",
            out.params.lumetri_hsl_temperature
        );
    }

    #[test]
    fn a_nested_path_that_addresses_no_parameter_is_ignored() {
        // A track for a path the effect does not have must not invent a
        // value (and must not disturb the static one).
        let effect = lumetri_effect("fx-lum", 12.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.noSuchParam");
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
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
            (out.params.lumetri_temperature - 12.0).abs() < 1e-6,
            "an unknown nested path must leave the static value alone, got {}",
            out.params.lumetri_temperature
        );
    }

    #[test]
    fn an_empty_nested_track_leaves_the_static_value_alone() {
        // An empty track animates nothing — the browser preview skips it too.
        let effect = lumetri_effect("fx-lum", 12.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let t = track(&key, 0.0, vec![]);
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
            (out.params.lumetri_temperature - 12.0).abs() < 1e-6,
            "an empty track must not reset the static value, got {}",
            out.params.lumetri_temperature
        );
    }

    #[test]
    fn an_unknown_effect_kind_is_unsupported_not_silently_rendered() {
        // The policy: an unimplemented kind produces an EXPLICIT unsupported
        // result — never a fallback render (wrong pixels are worse than a
        // reported gap).
        match effect_support("no-such-effect") {
            EffectSupport::Unsupported { reason } => assert!(!reason.is_empty()),
            other => panic!("an unknown kind must be unsupported, got {:?}", other),
        }
        assert!(effect_support("lumetri-color").is_supported());
        assert!(effect_support("compressor").is_supported());
    }

    #[test]
    fn the_nested_resolver_reads_the_nested_branch_only() {
        let effect = lumetri_effect("fx-lum", 7.0);
        assert_eq!(
            resolve_effect_param(&effect.params, "basicCorrection.whiteBalance.temperature"),
            Some(7.0)
        );
        assert_eq!(
            resolve_effect_param(&effect.params, "basicCorrection.whiteBalance.tint"),
            Some(0.0)
        );
        // A leaf name alone does NOT resolve against the nested branch.
        assert_eq!(resolve_effect_param(&effect.params, "temperature"), None);
        assert_eq!(
            resolve_effect_param(&effect.params, "basicCorrection.missing.temperature"),
            None
        );
    }
}
