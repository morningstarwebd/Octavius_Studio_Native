//! N11 keyframe model + canonical snapshot conversion.
//!
//! Source authority:
//! - `engine/keyframe-engine.ts` (track model, mutations, easing/preset math,
//!   clip-local time semantics, source-time speed integration);
//! - `engine/property-registry.ts` (property ids, defaults, effect-param path);
//! - `render/export/types.ts` (`CANONICAL_KEYFRAME_PROPERTIES`, aliases);
//! - `render/export/snapshot-canonicalize.ts` (`canonicalizeClipKeyframes`,
//!   crop canonicalization boundary).
//!
//! TTR failed (`Unsupported ExportNamedDeclaration`, recorded in cycle-18). The
//! evaluator used for pixels stays `ner-evaluation` — this module owns only the
//! native state/serialization boundary so preview, UI and export consume one
//! representation.
//!
//! Property ids are TS-compatible (`positionX`, `scale`, `effect.<id>.<param>`)
//! and canonical conversion happens only at the runtime bridge.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use uuid::Uuid;

pub const EFFECT_PROPERTY_PREFIX: &str = "effect.";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueTypeName {
    Number,
    Color,
    Boolean,
    Enum,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyframeHandle {
    pub r#in: [f64; 2],
    pub out: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EasingPresetRef {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub params: Option<BTreeMap<String, f64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Keyframe {
    pub id: String,
    pub time: f64,
    pub value: Value,
    pub interpolation: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub handles: Option<KeyframeHandle>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub incoming_interpolation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub outgoing_interpolation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub out_handle: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub in_handle: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub preset_ref: Option<EasingPresetRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyframeTrack {
    pub property: String,
    pub keyframes: Vec<Keyframe>,
    pub default_value: f64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub value_type_name: Option<ValueTypeName>,
}

impl KeyframeTrack {
    pub fn new(property: &str, default_value: f64) -> Self {
        Self {
            property: property.to_string(),
            keyframes: Vec::new(),
            default_value,
            value_type_name: None,
        }
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).expect("keyframe track is serializable")
    }

    pub fn from_json(property: &str, value: &Value) -> Option<Self> {
        if let Some(map) = value.as_object() {
            let mut out = map.clone();
            out.entry("property".to_string())
                .or_insert_with(|| Value::String(property.to_string()));
            let mut track: Self = serde_json::from_value(Value::Object(out)).ok()?;
            track.property = property.to_string();
            Some(track)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyDefinition<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub default_value: f64,
    pub min: f64,
    pub max: f64,
    pub unit: Option<&'a str>,
}

pub const BUILTIN_PROPERTIES: &[PropertyDefinition<'static>] = &[
    PropertyDefinition {
        id: "opacity",
        label: "Opacity",
        default_value: 100.0,
        min: 0.0,
        max: 100.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "positionX",
        label: "Position X",
        default_value: 0.0,
        min: -4000.0,
        max: 4000.0,
        unit: Some("px"),
    },
    PropertyDefinition {
        id: "positionY",
        label: "Position Y",
        default_value: 0.0,
        min: -4000.0,
        max: 4000.0,
        unit: Some("px"),
    },
    PropertyDefinition {
        id: "scale",
        label: "Scale",
        default_value: 100.0,
        min: 1.0,
        max: 500.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "scaleX",
        label: "Scale X",
        default_value: 100.0,
        min: 1.0,
        max: 500.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "scaleY",
        label: "Scale Y",
        default_value: 100.0,
        min: 1.0,
        max: 500.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "rotation",
        label: "Rotation",
        default_value: 0.0,
        min: -360.0,
        max: 360.0,
        unit: Some("°"),
    },
    PropertyDefinition {
        id: "anchorX",
        label: "Anchor X",
        default_value: 50.0,
        min: 0.0,
        max: 100.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "anchorY",
        label: "Anchor Y",
        default_value: 50.0,
        min: 0.0,
        max: 100.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "volume",
        label: "Volume",
        default_value: 100.0,
        min: 0.0,
        max: 200.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "blur",
        label: "Blur",
        default_value: 0.0,
        min: 0.0,
        max: 100.0,
        unit: None,
    },
    PropertyDefinition {
        id: "brightness",
        label: "Brightness",
        default_value: 100.0,
        min: 0.0,
        max: 200.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "contrast",
        label: "Contrast",
        default_value: 100.0,
        min: 0.0,
        max: 200.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "saturation",
        label: "Saturation",
        default_value: 100.0,
        min: 0.0,
        max: 200.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "cropLeft",
        label: "Crop Left",
        default_value: 0.0,
        min: 0.0,
        max: 100.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "cropRight",
        label: "Crop Right",
        default_value: 0.0,
        min: 0.0,
        max: 100.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "cropTop",
        label: "Crop Top",
        default_value: 0.0,
        min: 0.0,
        max: 100.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "cropBottom",
        label: "Crop Bottom",
        default_value: 0.0,
        min: 0.0,
        max: 100.0,
        unit: Some("%"),
    },
    PropertyDefinition {
        id: "timeRemap",
        label: "Speed",
        default_value: 100.0,
        min: 0.0,
        max: 1000.0,
        unit: Some("%"),
    },
];

pub fn property_default(id: &str) -> f64 {
    BUILTIN_PROPERTIES
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.default_value)
        .unwrap_or(0.0)
}

pub fn is_effect_property(id: &str) -> bool {
    id.starts_with(EFFECT_PROPERTY_PREFIX) && id[EFFECT_PROPERTY_PREFIX.len()..].contains('.')
}

pub fn make_effect_property(effect_id: &str, param: &str) -> String {
    format!("{EFFECT_PROPERTY_PREFIX}{effect_id}.{param}")
}

pub fn parse_effect_property(id: &str) -> Option<(&str, &str)> {
    if !is_effect_property(id) {
        return None;
    }
    let rest = &id[EFFECT_PROPERTY_PREFIX.len()..];
    let (effect_id, param) = rest.split_once('.')?;
    Some((effect_id, param))
}

pub fn add_keyframe(
    mut track: KeyframeTrack,
    time: f64,
    value: Value,
    interpolation: &str,
) -> KeyframeTrack {
    let kf = Keyframe {
        id: Uuid::new_v4().to_string(),
        time,
        value,
        interpolation: interpolation.to_string(),
        handles: None,
        incoming_interpolation: None,
        outgoing_interpolation: None,
        out_handle: None,
        in_handle: None,
        preset_ref: None,
    };
    if let Some(idx) = track.keyframes.iter().position(|k| k.time == time) {
        track.keyframes[idx] = kf;
    } else {
        track.keyframes.push(kf);
        sort_keyframes(&mut track.keyframes);
    }
    track
}

pub fn remove_keyframe(mut track: KeyframeTrack, id: &str) -> KeyframeTrack {
    track.keyframes.retain(|k| k.id != id);
    track
}

pub fn move_keyframe(mut track: KeyframeTrack, id: &str, new_time: f64) -> KeyframeTrack {
    for k in track.keyframes.iter_mut() {
        if k.id == id {
            k.time = new_time;
        }
    }
    sort_keyframes(&mut track.keyframes);
    track
}

pub fn update_keyframe_value(mut track: KeyframeTrack, id: &str, value: Value) -> KeyframeTrack {
    for k in track.keyframes.iter_mut() {
        if k.id == id {
            k.value = value.clone();
        }
    }
    track
}

pub fn update_interpolation(
    mut track: KeyframeTrack,
    id: &str,
    interpolation: &str,
) -> KeyframeTrack {
    for k in track.keyframes.iter_mut() {
        if k.id == id {
            k.interpolation = interpolation.to_string();
        }
    }
    track
}

pub fn update_handle(
    mut track: KeyframeTrack,
    id: &str,
    side: &str,
    dx: f64,
    dy: f64,
) -> KeyframeTrack {
    let x = clamp01(dx);
    for k in track.keyframes.iter_mut() {
        if k.id != id {
            continue;
        }
        if side == "out" {
            k.out_handle = Some([x, dy]);
            k.outgoing_interpolation = Some("bezier".to_string());
        } else {
            k.in_handle = Some([x, dy]);
            k.incoming_interpolation = Some("bezier".to_string());
        }
    }
    track
}

pub fn update_preset(
    mut track: KeyframeTrack,
    id: &str,
    preset: Option<EasingPresetRef>,
) -> KeyframeTrack {
    for k in track.keyframes.iter_mut() {
        if k.id != id {
            continue;
        }
        match preset {
            Some(ref p) => {
                k.preset_ref = Some(p.clone());
                k.outgoing_interpolation = Some("preset".to_string());
            }
            None => {
                k.preset_ref = None;
                if k.outgoing_interpolation.as_deref() == Some("preset")
                    || k.interpolation == "preset"
                {
                    k.interpolation = "linear".to_string();
                    k.outgoing_interpolation = Some("linear".to_string());
                }
            }
        }
    }
    track
}

pub fn sample_number(track: &KeyframeTrack, time_ms: f64) -> f64 {
    if track.keyframes.is_empty() {
        return track.default_value;
    }
    let sorted = sorted_keyframes(&track.keyframes);
    if sorted.len() == 1 {
        return number_value(&sorted[0].value);
    }
    if time_ms <= sorted[0].time {
        return number_value(&sorted[0].value);
    }
    let last = sorted.last().unwrap();
    if time_ms >= last.time {
        return number_value(&last.value);
    }
    let idx = binary_segment(&sorted, time_ms);
    let a = &sorted[idx];
    let b = &sorted[idx + 1];
    if time_ms == a.time {
        return number_value(&a.value);
    }
    let span = b.time - a.time;
    if span == 0.0 || is_hold(&segment_interpolation(a)) {
        return number_value(&a.value);
    }
    let u = (time_ms - a.time) / span;
    let y = segment_progress(a, b, u);
    let y = if y.is_finite() { y } else { u };
    lerp(number_value(&a.value), number_value(&b.value), y)
}

pub fn source_time_at_frame(track: &KeyframeTrack, output_time_ms: f64, steps: usize) -> f64 {
    if track.keyframes.is_empty() {
        return output_time_ms * (track.default_value / 100.0);
    }
    let sorted = sorted_keyframes(&track.keyframes);
    if output_time_ms <= sorted[0].time {
        return output_time_ms * (number_value(&sorted[0].value) / 100.0);
    }
    let last = sorted.last().unwrap();
    if output_time_ms >= last.time {
        let mut acc = integrate_up_to(&sorted, last.time, track.default_value, steps.max(1));
        acc += (output_time_ms - last.time) * (number_value(&last.value) / 100.0);
        return acc;
    }
    integrate_up_to(&sorted, output_time_ms, track.default_value, steps.max(1))
}

fn integrate_up_to(sorted: &[Keyframe], target: f64, default_value: f64, steps: usize) -> f64 {
    let mut acc = 0.0;
    if target <= sorted[0].time {
        return target * (number_value(&sorted[0].value) / 100.0);
    }
    acc += sorted[0].time * (number_value(&sorted[0].value) / 100.0);
    for i in 0..sorted.len() - 1 {
        let a = &sorted[i];
        let b = &sorted[i + 1];
        let seg_start = a.time;
        let seg_end = b.time;
        if seg_end <= 0.0 || seg_start >= target {
            break;
        }
        let end = target.min(seg_end);
        let step = ((end - seg_start) / steps.max(1) as f64).max(1e-9);
        let mut t = seg_start;
        let mut prev_speed = speed_at(a, b, t) / 100.0;
        while t < end {
            let nt = (t + step).min(end);
            let speed = speed_at(a, b, nt) / 100.0;
            acc += (nt - t) * (prev_speed + speed) / 2.0;
            t = nt;
            prev_speed = speed;
        }
    }
    let _ = default_value;
    acc
}

fn speed_at(a: &Keyframe, b: &Keyframe, time_ms: f64) -> f64 {
    let va = number_value(&a.value);
    let vb = number_value(&b.value);
    if time_ms <= a.time {
        return va;
    }
    if time_ms >= b.time {
        return vb;
    }
    let span = (b.time - a.time).max(1e-9);
    let u = (time_ms - a.time) / span;
    let y = segment_progress(a, b, u);
    lerp(va, vb, if y.is_finite() { y } else { u })
}

fn sorted_keyframes(keyframes: &[Keyframe]) -> Vec<Keyframe> {
    let mut out = keyframes.to_vec();
    sort_keyframes(&mut out);
    out
}

fn sort_keyframes(keyframes: &mut Vec<Keyframe>) {
    keyframes.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

fn binary_segment(sorted: &[Keyframe], time_ms: f64) -> usize {
    let mut lo = 0usize;
    let mut hi = sorted.len() - 2;
    while lo < hi {
        let mid = (lo + hi + 1) >> 1;
        if sorted[mid].time <= time_ms {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

fn segment_interpolation(k: &Keyframe) -> String {
    k.outgoing_interpolation
        .clone()
        .unwrap_or(k.interpolation.clone())
}

fn is_hold(mode: &str) -> bool {
    mode == "hold"
}

pub fn segment_progress(k0: &Keyframe, k1: &Keyframe, u: f64) -> f64 {
    match segment_interpolation(k0).as_str() {
        "hold" => 0.0,
        "bezier" => {
            let out = k0
                .out_handle
                .or_else(|| k0.handles.as_ref().map(|h| h.out))
                .unwrap_or([0.42, 0.0]);
            let inn = k1
                .in_handle
                .or_else(|| k0.handles.as_ref().map(|h| h.r#in))
                .unwrap_or([0.58, 1.0]);
            cubic_bezier(u, out[0], out[1], inn[0], inn[1])
        }
        "preset" => {
            let Some(ref p) = k0.preset_ref else { return u };
            evaluate_preset_progress(&p.id, u)
        }
        "ease-in" => cubic_bezier(u, 0.42, 0.0, 1.0, 1.0),
        "ease-out" => cubic_bezier(u, 0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => cubic_bezier(u, 0.42, 0.0, 0.58, 1.0),
        _ => u,
    }
}

fn cubic_bezier(t: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> f64 {
    let cx = 3.0 * p1x;
    let bx = 3.0 * (p2x - p1x) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * p1y;
    let by = 3.0 * (p2y - p1y) - cy;
    let ay = 1.0 - cy - by;
    let sample_x = |t: f64| ((ax * t + bx) * t + cx) * t;
    let sample_dx = |t: f64| (3.0 * ax * t + 2.0 * bx) * t + cx;
    let mut t2 = t;
    for _ in 0..8 {
        let x2 = sample_x(t2) - t;
        if x2.abs() < 1e-6 {
            break;
        }
        let d2 = sample_dx(t2);
        if d2.abs() < 1e-12 {
            break;
        }
        t2 -= x2 / d2;
    }
    ((ay * t2 + by) * t2 + cy) * t2
}

fn evaluate_preset_progress(id: &str, u: f64) -> f64 {
    let t = clamp01(u);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    match id {
        "linear" => t,
        "quadIn" => t.powi(2),
        "quadOut" => 1.0 - (1.0 - t).powi(2),
        "quadInOut" => {
            if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
            }
        }
        "cubicIn" => t.powi(3),
        "cubicOut" => 1.0 - (1.0 - t).powi(3),
        "cubicInOut" => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        "sineIn" => 1.0 - ((t * std::f64::consts::PI) / 2.0).cos(),
        "sineOut" => ((t * std::f64::consts::PI) / 2.0).sin(),
        "sineInOut" => -((std::f64::consts::PI * t).cos() - 1.0) / 2.0,
        "expoIn" => 2.0f64.powf(10.0 * t - 10.0),
        "expoOut" => 1.0 - 2.0f64.powf(-10.0 * t),
        "expoInOut" => {
            if t < 0.5 {
                2.0f64.powf(20.0 * t - 10.0) / 2.0
            } else {
                (2.0 - 2.0f64.powf(-20.0 * t + 10.0)) / 2.0
            }
        }
        "ease" => cubic_bezier(t, 0.25, 0.1, 0.25, 1.0),
        "easeIn" => cubic_bezier(t, 0.42, 0.0, 1.0, 1.0),
        "easeOut" => cubic_bezier(t, 0.0, 0.0, 0.58, 1.0),
        "easeInOut" => cubic_bezier(t, 0.42, 0.0, 0.58, 1.0),
        "snappy" => cubic_bezier(t, 0.22, 1.0, 0.36, 1.0),
        _ => t,
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn clamp01(v: f64) -> f64 {
    v.max(0.0).min(1.0)
}

fn number_value(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.parse().unwrap_or(0.0),
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

pub fn canonical_keyframe_tracks(
    project_tracks: &Map<String, Value>,
    applied_effects: &[crate::model::AppliedEffect],
) -> BTreeMap<String, ner_snapshot::KeyframeTrack> {
    let mut prop_map: BTreeMap<String, KeyframeTrack> = BTreeMap::new();
    for (prop, track) in project_tracks {
        if let Some(parsed) = KeyframeTrack::from_json(prop, track) {
            prop_map.insert(prop.clone(), parsed);
        }
    }
    let mut expanded_from_scale = BTreeMap::new();
    let mut out: BTreeMap<String, ner_snapshot::KeyframeTrack> = BTreeMap::new();
    if let Some(scale) = prop_map.get("scale") {
        expanded_from_scale.insert("scaleX".to_string(), scale.clone());
        expanded_from_scale.insert("scaleY".to_string(), scale.clone());
        out.insert("scaleX".to_string(), emit_canonical(scale, "scaleX", 0.01));
        out.insert("scaleY".to_string(), emit_canonical(scale, "scaleY", 0.01));
    }
    for (prop, track) in &prop_map {
        if prop == "scale" {
            continue;
        }
        let alias = legacy_alias(prop);
        if !alias.is_empty() {
            out.insert(alias.to_string(), emit_canonical(track, alias, 1.0));
            continue;
        }
        if let Some(scale) = percent_scale(prop) {
            expanded_from_scale.remove(prop.as_str());
            out.insert(prop.clone(), emit_canonical(track, prop, *scale));
            continue;
        }
        if ["x", "y", "rotate"].contains(&prop.as_str()) {
            out.insert(prop.clone(), emit_canonical(track, prop, 1.0));
            continue;
        }
        if ["volume", "playbackRate", "timeRemap"].contains(&prop.as_str()) {
            out.insert(prop.clone(), emit_canonical(track, prop, 1.0));
            continue;
        }
        if let Some((effect, param)) = parse_effect_property(prop) {
            let _ = effect;
            let _ = param;
            out.insert(prop.clone(), emit_canonical(track, prop, 1.0));
            continue;
        }
        if let Some(def) = adjustment_effect(prop, applied_effects) {
            let _ = def;
            out.insert(prop.clone(), emit_canonical(track, prop, 1.0));
            continue;
        }
        out.insert(prop.clone(), emit_canonical(track, prop, 1.0));
    }
    out
}

fn emit_canonical(
    track: &KeyframeTrack,
    property: &str,
    scale: f64,
) -> ner_snapshot::KeyframeTrack {
    ner_snapshot::KeyframeTrack {
        property: property.to_string(),
        default_value: track.default_value * scale,
        keyframes: track
            .keyframes
            .iter()
            .map(|k| ner_snapshot::Keyframe {
                time: k.time,
                value: number_value(&k.value) * scale,
                interpolation: segment_interpolation(k),
                out_handle: k
                    .out_handle
                    .or_else(|| k.handles.as_ref().map(|h| h.out))
                    .map(|[x, y]| [x, y]),
                in_handle: k
                    .in_handle
                    .or_else(|| k.handles.as_ref().map(|h| h.r#in))
                    .map(|[x, y]| [x, y]),
                preset_id: k.preset_ref.as_ref().map(|p| p.id.clone()),
                preset_params: k.preset_ref.as_ref().and_then(|p| {
                    p.params
                        .as_ref()
                        .map(|m| m.iter().map(|(k, v)| (k.clone(), *v)).collect())
                }),
            })
            .collect(),
    }
}

fn percent_scale(prop: &str) -> Option<&'static f64> {
    static SCALES: &[(&str, f64)] = &[
        ("opacity", 0.01),
        ("scaleX", 0.01),
        ("scaleY", 0.01),
        ("anchorX", 0.01),
        ("anchorY", 0.01),
        ("cropTop", 0.01),
        ("cropRight", 0.01),
        ("cropBottom", 0.01),
        ("cropLeft", 0.01),
    ];
    SCALES.iter().find(|(p, _)| *p == prop).map(|(_, s)| s)
}

fn legacy_alias(prop: &str) -> &'static str {
    match prop {
        "positionX" => "x",
        "positionY" => "y",
        "rotation" => "rotate",
        _ => "",
    }
}

fn adjustment_effect<'a>(
    prop: &str,
    applied_effects: &'a [crate::model::AppliedEffect],
) -> Option<&'a crate::model::AppliedEffect> {
    let kinds = [
        ("brightness", "brightness"),
        ("contrast", "contrast"),
        ("saturation", "saturation"),
        ("blur", "blur"),
    ];
    let (prop_key, kind) = kinds.into_iter().find(|(k, _)| *k == prop)?;
    applied_effects
        .iter()
        .find(|e| e.kind == kind && e.params.get(&format!("params.{prop_key}")).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn property_defaults_and_aliases_match_source() {
        assert_eq!(property_default("opacity"), 100.0);
        assert_eq!(property_default("timeRemap"), 100.0);
        assert_eq!(property_default("unknown"), 0.0);
        assert_eq!(legacy_alias("positionX"), "x");
        assert_eq!(legacy_alias("rotation"), "rotate");
        assert!(is_effect_property("effect.e1.blur"));
        assert_eq!(
            parse_effect_property("effect.e1.blur"),
            Some(("e1", "blur"))
        );
    }

    #[test]
    fn keyframe_mutations_follow_one_timestamp_one_key_rule() {
        let t = KeyframeTrack::new("opacity", 100.0);
        let t = add_keyframe(t, 0.0, json!(0.0), "linear");
        let t = add_keyframe(t, 1000.0, json!(100.0), "linear");
        assert_eq!(t.keyframes.len(), 2);
        let first_time = t.keyframes[0].time;
        let t = add_keyframe(t, first_time, json!(50.0), "hold");
        assert_eq!(t.keyframes.len(), 2);
        assert_eq!(number_value(&t.keyframes[0].value), 50.0);
    }

    #[test]
    fn sampling_matches_source_edges_and_easing() {
        let mut t = KeyframeTrack::new("opacity", 100.0);
        let a = Keyframe {
            id: "a".into(),
            time: 0.0,
            value: json!(0.0),
            interpolation: "ease-in".into(),
            handles: None,
            incoming_interpolation: None,
            outgoing_interpolation: None,
            out_handle: None,
            in_handle: None,
            preset_ref: None,
        };
        let b = Keyframe {
            interpolation: "ease-in".into(),
            ..a.clone()
        };
        t.keyframes.push(a);
        let mut b = b;
        b.id = "b".into();
        b.time = 1000.0;
        b.value = json!(100.0);
        t.keyframes.push(b);
        assert_eq!(sample_number(&t, -10.0), 0.0);
        assert_eq!(sample_number(&t, 0.0), 0.0);
        let sample = sample_number(&t, 500.0);
        assert!((sample - 31.535681250589302).abs() < 1e-9);
        assert_eq!(sample_number(&t, 1000.0), 100.0);
        assert_eq!(sample_number(&t, 2000.0), 100.0);
    }

    #[test]
    fn canonical_scale_expands_percent_to_runtime_factor() {
        let mut project_tracks = Map::new();
        let track = add_keyframe(
            KeyframeTrack::new("scale", 100.0),
            0.0,
            json!(150.0),
            "linear",
        );
        project_tracks.insert("scale".into(), track.to_json());
        let canonical = canonical_keyframe_tracks(&project_tracks, &[]);
        assert_eq!(canonical["scaleX"].keyframes[0].value, 1.5);
        assert_eq!(canonical["scaleY"].keyframes[0].value, 1.5);
    }
}
