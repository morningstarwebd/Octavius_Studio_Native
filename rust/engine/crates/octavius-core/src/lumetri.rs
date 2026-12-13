//! N9 Lumetri model, source-derived path bridge and clamp/reset semantics.
//!
//! Source authority:
//! - `engine/lumetri-types.ts` (defaults, options, clamp/reset functions);
//! - `panels/color-workspace/grading-bridge.ts` (workspace flat path ↔
//!   canonical nested effect path and auto-effect behavior);
//! - `render/export/types.ts` / `crates/evaluation` (flat canonical keys
//!   consumed by native runtime).
//!
//! TTR failed (`Unsupported ExportNamedDeclaration`); the model is generated
//! byte-exactly as JSON and this module is the minimal semantic bridge. The
//! renderer itself remains `ner-renderer::lumetri` — this module never creates
//! a second grading implementation.

use serde_json::{json, Map, Value};

include!("lumetri_registry.rs");

pub const LUMETRI_KIND: &str = "ocx-color-grade";
pub const LEGACY_LUMETRI_KIND: &str = "cc-lumetri";

pub fn defaults() -> Value {
    serde_json::from_str(LUMETRI_DEFAULTS_JSON).expect("generated Lumetri defaults must parse")
}

pub fn input_lut_options() -> Vec<Value> {
    parse_array(LUMETRI_INPUT_LUT_OPTIONS_JSON)
}

pub fn creative_look_options() -> Vec<Value> {
    parse_array(LUMETRI_CREATIVE_LOOK_OPTIONS_JSON)
}

pub fn color_space_options() -> Vec<Value> {
    parse_array(LUMETRI_COLOR_SPACE_OPTIONS_JSON)
}

fn parse_array(raw: &str) -> Vec<Value> {
    serde_json::from_str(raw).expect("generated Lumetri options must parse")
}

pub fn translate_path(path: &str) -> String {
    // Source PATH_MAP, ordered exactly as grading-bridge.ts declares it.
    const MAP: &[(&str, &str)] = &[
        ("whiteBalance.", "basicCorrection.whiteBalance."),
        ("light.", "basicCorrection.light."),
        ("inputLut", "basicCorrection.inputLut"),
        ("inputLUT", "basicCorrection.inputLut"),
        ("rgbCurves.", "curves.rgbCurves."),
        ("hueSatCurves.", "curves.hueSatCurves."),
        ("adjustments.", "creative.adjustments."),
        ("tint.", "creative.tint."),
        ("look", "creative.look"),
        ("colorSpace", "creative.colorSpace"),
        ("qualifier.", "hslSecondary.qualifier."),
        ("lut.", "lut."),
    ];
    if path == "inputLut" {
        return "basicCorrection.inputLut".to_string();
    }
    if path == "inputLUT" {
        return "basicCorrection.inputLut".to_string();
    }
    if path == "look" {
        return "creative.look".to_string();
    }
    if path == "colorSpace" {
        return "creative.colorSpace".to_string();
    }
    for (prefix, target) in MAP {
        if path.starts_with(prefix) {
            return format!("{target}{}", &path[prefix.len()..]);
        }
    }
    path.to_string()
}

pub fn deep_get<'a>(params: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(params, |cur, key| cur.get(key))
}

pub fn set_nested_patch(path: &str, value: Value) -> Value {
    let keys = path.split('.').collect::<Vec<_>>();
    let mut patch = Map::new();
    let mut current = &mut patch;
    for (i, key) in keys.iter().enumerate() {
        if i + 1 == keys.len() {
            current.insert((*key).to_string(), value);
            break;
        }
        let entry = current
            .entry((*key).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        current = entry.as_object_mut().unwrap();
    }
    Value::Object(patch)
}

pub fn flatten(params: &Value) -> Value {
    let get = |path: &str| deep_get(params, path).cloned().unwrap_or(Value::Null);
    let mut out = Map::new();
    out.insert("whiteBalance".into(), get("basicCorrection.whiteBalance"));
    out.insert("light".into(), get("basicCorrection.light"));
    out.insert("inputLUT".into(), get("basicCorrection.inputLut"));
    out.insert("adjustments".into(), get("creative.adjustments"));
    out.insert("tint".into(), get("creative.tint"));
    out.insert("look".into(), get("creative.look"));
    out.insert("colorSpace".into(), get("creative.colorSpace"));
    out.insert("colorWheelsAndMatch".into(), get("colorWheelsAndMatch"));
    out.insert("vignette".into(), get("vignette"));
    out.insert("rgbCurves".into(), get("curves.rgbCurves"));
    out.insert("hueSatCurves".into(), get("curves.hueSatCurves"));
    out.insert("key".into(), get("hslSecondary.key"));
    out.insert("selector".into(), get("hslSecondary.selector"));
    out.insert("refine".into(), get("hslSecondary.refine"));
    out.insert("correction".into(), get("hslSecondary.correction"));
    out.insert("hslSecondary".into(), get("hslSecondary"));
    out.insert("mask".into(), get("mask"));
    out.insert(
        "lut".into(),
        json!({
            "input": get("basicCorrection.inputLut"),
            "creative": get("creative.look"),
            "intensity": get("creative.intensity"),
        }),
    );
    Value::Object(out)
}

pub fn clamp_params(params: &Value) -> Value {
    let mut result = params.clone();
    let clamps = parse_array(LUMETRI_CLAMPS_JSON);
    for c in clamps {
        let path = c["path"].as_str().unwrap_or_default();
        let min = c["min"].as_f64().unwrap_or(0.0);
        let max = c["max"].as_f64().unwrap_or(0.0);
        if let Some(v) = deep_get(params, path).and_then(|v| v.as_f64()) {
            let clamped = v.max(min).min(max);
            result = apply_deep_set(&result, path, json!(clamped));
        }
    }
    result
}

pub fn module_reset_patch(module: &str) -> Option<Value> {
    if !LUMETRI_MODULES.contains(&module) {
        return None;
    }
    Some(set_nested_patch(
        module,
        deep_get(&defaults(), module)?.clone(),
    ))
}

pub fn path_reset_patch(path: &str) -> Option<Value> {
    let value = deep_get(&defaults(), path)?.clone();
    Some(set_nested_patch(path, value))
}

pub fn module_active(params: &Value, module: &str) -> bool {
    deep_get(params, module) != deep_get(&defaults(), module)
}

pub fn apply_deep_set(target: &Value, path: &str, value: Value) -> Value {
    let mut result = target.clone();
    let keys = path.split('.').collect::<Vec<_>>();
    let mut cur = &mut result;
    for key in &keys[..keys.len() - 1] {
        if !cur.is_object() {
            *cur = Value::Object(Map::new());
        }
        cur = cur
            .as_object_mut()
            .unwrap()
            .entry((*key).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    if !cur.is_object() {
        *cur = Value::Object(Map::new());
    }
    cur.as_object_mut()
        .unwrap()
        .insert(keys[keys.len() - 1].to_string(), value);
    result
}

pub fn rgb_curve_points(params: &Value, channel: &str) -> Vec<(f64, f64)> {
    curve_points(deep_get(
        params,
        &format!("curves.rgbCurves.{channel}.points"),
    ))
}

pub fn hue_curve_points(params: &Value, channel: &str) -> Vec<(f64, f64)> {
    curve_points(deep_get(
        params,
        &format!("curves.hueSatCurves.{channel}.points"),
    ))
}

fn curve_points(value: Option<&Value>) -> Vec<(f64, f64)> {
    value
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|p| Some((p.get("x")?.as_f64()?, p.get("y")?.as_f64()?)))
                .collect()
        })
        .unwrap_or_default()
}

pub fn points_value(points: &[(f64, f64)]) -> Value {
    Value::Array(
        points
            .iter()
            .map(|(x, y)| json!({"x": x, "y": y}))
            .collect(),
    )
}

pub fn rgb_curve_patch(channel: &str, points: &[(f64, f64)]) -> Value {
    set_nested_patch(
        &format!("curves.rgbCurves.{channel}.points"),
        points_value(points),
    )
}

pub fn hue_curve_patch(channel: &str, points: &[(f64, f64)]) -> Value {
    set_nested_patch(
        &format!("curves.hueSatCurves.{channel}.points"),
        points_value(points),
    )
}

pub const RGB_CURVE_CHANNELS: [&str; 4] = ["master", "red", "green", "blue"];
pub const HUE_CURVE_CHANNELS: [&str; 5] =
    ["hueVsSat", "hueVsHue", "hueVsLuma", "lumaVsSat", "satVsSat"];

#[derive(Debug, Clone, PartialEq)]
pub struct LumetriControl {
    pub path: String,
    pub label: String,
    pub minimum: f64,
    pub maximum: f64,
    pub value: Value,
    pub kind: &'static str,
}

pub fn bool_controls(params: &Value) -> Vec<LumetriControl> {
    let mut out = Vec::new();
    collect_controls(
        params,
        &defaults(),
        "",
        &mut out,
        "bool",
        &parse_array(LUMETRI_CLAMPS_JSON),
    );
    out
}

pub fn numeric_controls(params: &Value) -> Vec<LumetriControl> {
    let mut out = Vec::new();
    collect_controls(
        params,
        &defaults(),
        "",
        &mut out,
        "number",
        &parse_array(LUMETRI_CLAMPS_JSON),
    );
    out
}

fn collect_controls(
    params: &Value,
    defaults: &Value,
    prefix: &str,
    out: &mut Vec<LumetriControl>,
    kind: &str,
    clamps: &[Value],
) {
    let Some(map) = defaults.as_object() else {
        return;
    };
    for (key, def) in map {
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match def {
            Value::Object(_) => collect_controls(params, def, &path, out, kind, clamps),
            Value::Bool(_) if kind == "bool" => {
                out.push(LumetriControl {
                    label: label_for_path(&path),
                    minimum: 0.0,
                    maximum: 1.0,
                    value: deep_get(params, &path)
                        .cloned()
                        .unwrap_or_else(|| def.clone()),
                    path,
                    kind: "bool",
                });
            }
            Value::Number(_) if kind == "number" => {
                let default_min = def.as_f64().unwrap_or(0.0);
                let (minimum, maximum) = clamps
                    .iter()
                    .find_map(|c| {
                        if c["path"].as_str() == Some(path.as_str()) {
                            Some((
                                c["min"].as_f64().unwrap_or(default_min),
                                c["max"].as_f64().unwrap_or(default_min),
                            ))
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| (default_min.min(0.0), default_min.max(200.0)));
                out.push(LumetriControl {
                    label: label_for_path(&path),
                    minimum,
                    maximum,
                    value: deep_get(params, &path)
                        .cloned()
                        .unwrap_or_else(|| def.clone()),
                    path,
                    kind: "number",
                });
            }
            _ => {}
        }
    }
}

fn label_for_path(path: &str) -> String {
    let leaf = path.rsplit('.').next().unwrap_or(path);
    let mut out = String::new();
    for c in leaf.chars() {
        if c.is_uppercase() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.extend(c.to_lowercase());
        } else if c == '_' {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_counts_match_generated_source() {
        assert_eq!(LUMETRI_MODULE_COUNT, 7);
        assert_eq!(
            LUMETRI_INPUT_LUT_OPTIONS_JSON.matches("\"value\"").count(),
            LUMETRI_INPUT_LUT_OPTION_COUNT
        );
        assert_eq!(
            LUMETRI_CREATIVE_LOOK_OPTIONS_JSON.matches("\"value\"").count(),
            LUMETRI_CREATIVE_LOOK_OPTION_COUNT
        );
        assert_eq!(LUMETRI_COLOR_SPACE_OPTION_COUNT, 5);
        // The generated count must agree with the generated clamp data. A
        // literal here silently went stale when the bounds moved to
        // validation-helpers.ts, so derive it from the data instead.
        assert_eq!(LUMETRI_CLAMP_COUNT, parse_array(LUMETRI_CLAMPS_JSON).len());
    }

    #[test]
    fn path_translation_matches_grading_bridge() {
        assert_eq!(
            translate_path("whiteBalance.temperature"),
            "basicCorrection.whiteBalance.temperature"
        );
        assert_eq!(
            translate_path("light.exposure"),
            "basicCorrection.light.exposure"
        );
        assert_eq!(
            translate_path("rgbCurves.master.points"),
            "curves.rgbCurves.master.points"
        );
        assert_eq!(
            translate_path("adjustments.vibrance"),
            "creative.adjustments.vibrance"
        );
        assert_eq!(translate_path("vignette.amount"), "vignette.amount");
    }

    #[test]
    fn patch_and_deep_get_roundtrip_preserve_siblings() {
        let mut params = defaults();
        params = apply_deep_set(&params, "basicCorrection.light.exposure", json!(2.0));
        assert_eq!(
            deep_get(&params, "basicCorrection.light.exposure"),
            Some(&json!(2.0))
        );
        assert_eq!(
            deep_get(&params, "basicCorrection.light.contrast"),
            Some(&json!(0))
        );
        params = apply_deep_set(
            &params,
            "basicCorrection.whiteBalance.temperature",
            json!(30.0),
        );
        assert_eq!(
            deep_get(&params, "basicCorrection.light.exposure"),
            Some(&json!(2.0))
        );
    }

    #[test]
    fn clamp_source_boundaries_are_generated_exact() {
        let mut params = defaults();
        params = apply_deep_set(&params, "basicCorrection.light.exposure", json!(500.0));
        params = apply_deep_set(&params, "vignette.amount", json!(-500.0));
        let c = clamp_params(&params);
        assert_eq!(
            deep_get(&c, "basicCorrection.light.exposure"),
            Some(&json!(5.0))
        );
        assert_eq!(deep_get(&c, "vignette.amount"), Some(&json!(-100.0)));
    }

    #[test]
    fn flatten_provides_workspace_panel_shapes() {
        let f = flatten(&defaults());
        assert_eq!(f["whiteBalance"]["temperature"], 0);
        assert_eq!(f["light"]["exposure"], 0);
        assert_eq!(f["adjustments"]["saturation"], 100);
        assert_eq!(f["vignette"]["midpoint"], 50);
    }

    #[test]
    fn curve_channels_source_counts() {
        assert_eq!(RGB_CURVE_CHANNELS.len(), 4);
        assert_eq!(HUE_CURVE_CHANNELS.len(), 5);
    }

    #[test]
    fn generated_numeric_controls_cover_source_clamp_surface() {
        let controls = numeric_controls(&defaults());
        for path in [
            "basicCorrection.whiteBalance.temperature",
            "basicCorrection.light.exposure",
            "creative.adjustments.vibrance",
            "colorWheelsAndMatch.midtones.r",
            "hslSecondary.correction.saturation",
            "vignette.amount",
        ] {
            assert!(
                controls.iter().any(|c| c.path == path),
                "missing generated Lumetri control {path}"
            );
        }
        let exposure = controls
            .iter()
            .find(|c| c.path.ends_with(".exposure"))
            .unwrap();
        assert_eq!((exposure.minimum, exposure.maximum), (-5.0, 5.0));
    }

    #[test]
    fn generated_bool_controls_cover_source_enables() {
        let controls = bool_controls(&defaults());
        for path in [
            "basicCorrection.enabled",
            "curves.enabled",
            "vignette.enabled",
            "hslSecondary.enabled",
        ] {
            assert!(
                controls.iter().any(|c| c.path == path),
                "missing generated Lumetri bool {path}"
            );
        }
    }
}
