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
    /// Value used outside the keyframed range. Older projects (and the native
    /// tracker's per-channel writes) may omit it; 0.0 keeps the track loadable
    /// instead of silently dropping it during deserialization.
    #[serde(default)]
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

/// Editor-side easing preset evaluator — the full TS catalog.
///
/// Authority: `apps/editor-ui/src/features/editor/curves/curve-evaluator.ts`
/// (36 presets in `curves/easing-catalog.ts`). This table previously covered
/// only 16 ids (linear/poly-quad+cubic/sine/expo/ease/snappy) and fell through
/// to linear for quart, quint, circ, back, elastic, bounce, overshoot and
/// spring — the gap recorded in ledger §6.
///
/// `ner_evaluation::easing_catalog::evaluate_preset` is the pixel-side
/// authority; a dev-only parity test in this crate asserts the two tables agree
/// across a dense grid, so a change to one without the other fails CI.
fn evaluate_preset_progress(id: &str, u: f64) -> f64 {
    let t = clamp01_progress(u);
    // Endpoint guards — every preset is exactly endpoint-correct (TS contract).
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    match id {
        // ── linear ──────────────────────────────────────────────────────────
        "linear" => t,

        // ── polynomial (power 2..5, direction in|out|inout) ─────────────────
        "quadIn" => poly_in(t, 2.0),
        "quadOut" => poly_out(t, 2.0),
        "quadInOut" => poly_in_out(t, 2.0),
        "cubicIn" => poly_in(t, 3.0),
        "cubicOut" => poly_out(t, 3.0),
        "cubicInOut" => poly_in_out(t, 3.0),
        "quartIn" => poly_in(t, 4.0),
        "quartOut" => poly_out(t, 4.0),
        "quartInOut" => poly_in_out(t, 4.0),
        "quintIn" => poly_in(t, 5.0),
        "quintOut" => poly_out(t, 5.0),
        "quintInOut" => poly_in_out(t, 5.0),

        // ── sine ────────────────────────────────────────────────────────────
        "sineIn" => 1.0 - ((t * std::f64::consts::PI) / 2.0).cos(),
        "sineOut" => ((t * std::f64::consts::PI) / 2.0).sin(),
        "sineInOut" => -((std::f64::consts::PI * t).cos() - 1.0) / 2.0,

        // ── expo ────────────────────────────────────────────────────────────
        "expoIn" => 2.0f64.powf(10.0 * t - 10.0),
        "expoOut" => 1.0 - 2.0f64.powf(-10.0 * t),
        "expoInOut" => {
            if t < 0.5 {
                2.0f64.powf(20.0 * t - 10.0) / 2.0
            } else {
                (2.0 - 2.0f64.powf(-20.0 * t + 10.0)) / 2.0
            }
        }

        // ── circ ────────────────────────────────────────────────────────────
        "circIn" => 1.0 - (1.0 - t * t).sqrt(),
        "circOut" => (1.0 - (t - 1.0).powi(2)).sqrt(),
        "circInOut" => {
            if t < 0.5 {
                (1.0 - (1.0 - (2.0 * t).powi(2)).sqrt()) / 2.0
            } else {
                ((1.0 - (-2.0 * t + 2.0).powi(2)).sqrt() + 1.0) / 2.0
            }
        }

        // ── ease family (CSS cubic-bezier presets) ───────────────────────────
        "ease" => cubic_bezier(t, 0.25, 0.1, 0.25, 1.0),
        "easeIn" => cubic_bezier(t, 0.42, 0.0, 1.0, 1.0),
        "easeOut" => cubic_bezier(t, 0.0, 0.0, 0.58, 1.0),
        "easeInOut" => cubic_bezier(t, 0.42, 0.0, 0.58, 1.0),
        "snappy" => cubic_bezier(t, 0.22, 1.0, 0.36, 1.0),

        // ── physics (defaults only — this signature carries no param overrides;
        //    param-aware evaluation lives in `ner_evaluation::easing_catalog`) ──
        "backIn" => back_in(t, BACK_AMOUNT),
        "backOut" => back_out(t, BACK_AMOUNT),
        "backInOut" => back_in_out(t, BACK_AMOUNT),
        "overshoot" => back_out(t, OVERSHOOT_AMOUNT),
        "elastic" | "elasticOut" => elastic_out(t, 1.0, 2.5, 2.0),
        "elasticIn" => elastic_in(t, 1.0, 2.5, 2.0),
        "elasticInOut" => elastic_in_out(t, 1.0, 2.5, 2.0),
        "bounceIn" => bounce_in(t),
        "bounceOut" => bounce_out(t),
        "bounceInOut" => bounce_in_out(t),
        "spring" => elastic_out(
            t,
            1.0,
            (SPRING_STIFFNESS / 70.0).clamp(0.5, 8.0),
            (SPRING_DAMPING / 6.0).clamp(0.2, 6.0),
        ),

        // Unknown id ⇒ linear (ledger H.7 `unknown → linear`).
        _ => t,
    }
}

/// `curves/easing-catalog.ts` BACK_AMOUNT default.
const BACK_AMOUNT: f64 = 1.70158;
/// `curves/easing-catalog.ts` OVERSHOOT_AMOUNT default.
const OVERSHOOT_AMOUNT: f64 = 1.2;
/// `curves/easing-catalog.ts` SPRING_PARAMS defaults.
const SPRING_STIFFNESS: f64 = 170.0;
const SPRING_DAMPING: f64 = 12.0;

fn poly_in(t: f64, power: f64) -> f64 {
    t.powf(power)
}
fn poly_out(t: f64, power: f64) -> f64 {
    1.0 - (1.0 - t).powf(power)
}
fn poly_in_out(t: f64, power: f64) -> f64 {
    if t < 0.5 {
        2.0f64.powf(power - 1.0) * t.powf(power)
    } else {
        1.0 - (-2.0 * t + 2.0).powf(power) / 2.0
    }
}

fn back_in(t: f64, s: f64) -> f64 {
    t * t * ((s + 1.0) * t - s)
}
fn back_out(t: f64, s: f64) -> f64 {
    let tt = t - 1.0;
    tt * tt * ((s + 1.0) * tt + s) + 1.0
}
fn back_in_out(t: f64, s: f64) -> f64 {
    let s1 = s * 1.525;
    if t < 0.5 {
        let tt = t * 2.0;
        (tt * tt * ((s1 + 1.0) * tt - s1)) / 2.0
    } else {
        let tt = t * 2.0 - 2.0;
        (tt * tt * ((s1 + 1.0) * tt + s1) + 2.0) / 2.0
    }
}
fn elastic_out(t: f64, amp: f64, freq: f64, damp: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let a = amp.max(0.1);
    let f = freq.clamp(0.5, 8.0);
    let d = damp.clamp(0.2, 10.0);
    let p = 0.3 * (2.0 / f);
    let s = p / 4.0;
    let decay = (-d * t * 1.2).exp();
    let base =
        a * 2.0f64.powf(-10.0 * t) * (((t - s) * (2.0 * std::f64::consts::PI)) / p).sin() + 1.0;
    decay * base + (1.0 - decay) * t
}
fn elastic_in(t: f64, amp: f64, freq: f64, damp: f64) -> f64 {
    1.0 - elastic_out(1.0 - t, amp, freq, damp)
}
fn elastic_in_out(t: f64, amp: f64, freq: f64, damp: f64) -> f64 {
    if t < 0.5 {
        elastic_in(t * 2.0, amp, freq, damp) / 2.0
    } else {
        elastic_out(t * 2.0 - 1.0, amp, freq, damp) / 2.0 + 0.5
    }
}
fn bounce_out(t: f64) -> f64 {
    const N1: f64 = 7.5625;
    const D1: f64 = 2.75;
    let mut tt = t;
    if tt < 1.0 / D1 {
        return N1 * tt * tt;
    }
    if tt < 2.0 / D1 {
        tt -= 1.5 / D1;
        return N1 * tt * tt + 0.75;
    }
    if tt < 2.5 / D1 {
        tt -= 2.25 / D1;
        return N1 * tt * tt + 0.9375;
    }
    tt -= 2.625 / D1;
    N1 * tt * tt + 0.984375
}
fn bounce_in(t: f64) -> f64 {
    1.0 - bounce_out(1.0 - t)
}
fn bounce_in_out(t: f64) -> f64 {
    if t < 0.5 {
        bounce_in(t * 2.0) / 2.0
    } else {
        bounce_out(t * 2.0 - 1.0) / 2.0 + 0.5
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn clamp01(v: f64) -> f64 {
    v.max(0.0).min(1.0)
}

/// TS-faithful clamp for the preset evaluator.
///
/// `curves/curve-evaluator.ts` clamps with `Math.max(0, Math.min(1, u))`.
/// JavaScript's `Math.min`/`Math.max` **propagate** NaN (any NaN operand makes
/// the result NaN), but Rust's `f64::min`/`f64::max` **collapse** NaN to the
/// other operand — so `clamp01(NaN)` would silently become `0.0` instead of
/// `NaN`. That divergence is observable: TS lets NaN reach the formula (and
/// relies on `sanitizeProgress` at the call site), so the mirror must too.
///
/// `f64::clamp` has the required NaN-propagating semantics. It is kept separate
/// from `clamp01` so handle-drag clamping (`update_handle`) keeps its
/// NaN-rejecting behaviour.
fn clamp01_progress(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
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

    // ═══════════════════════════════════════════════════════════════════════
    // Easing parity lock (ledger §6 / hard rule §1.15)
    // ═══════════════════════════════════════════════════════════════════════
    //
    // Two Rust tables implement the same 36-preset catalog:
    //   • `ner_evaluation::easing_catalog::evaluate_preset`  — pixel-side authority
    //   • `evaluate_preset_progress` (this file)             — editor-state mirror
    //
    // TS authority: `apps/editor-ui/src/features/editor/curves/curve-evaluator.ts`
    // (`evaluatePreset`) driven by the `EASING_PRESETS` list in `easing-catalog.ts`.
    //
    // The tests below are the only thing preventing silent drift between the two
    // Rust copies. They are intentionally exhaustive rather than sampled: a
    // one-line change to either table that alters *any* point on *any* curve
    // fails here. `ner-evaluation` is a dev-dependency (see Cargo.toml) so the
    // production dependency direction stays one-way.

    /// The 36 ids in `curves/easing-catalog.ts::EASING_PRESETS` (24 observed +
    /// 12 inferred/proposed), in catalog order.
    const CATALOG_PRESET_IDS: &[&str] = &[
        // ── 24 source-observed ──
        "quadOut",
        "expoOut",
        "quadIn",
        "easeOut",
        "ease",
        "quartOut",
        "cubicInOut",
        "easeInOut",
        "snappy",
        "sineInOut",
        "sineIn",
        "sineOut",
        "quadInOut",
        "linear",
        "cubicIn",
        "cubicOut",
        "quartIn",
        "easeIn",
        "quartInOut",
        "quintIn",
        "quintOut",
        "elastic",
        "quintInOut",
        "expoIn",
        // ── 12 inferred / proposed ──
        "expoInOut",
        "backIn",
        "backOut",
        "backInOut",
        "bounceOut",
        "bounceIn",
        "bounceInOut",
        "elasticOut",
        "elasticIn",
        "overshoot",
        "circOut",
        "spring",
    ];

    /// Direction variants the *evaluator* implements but the catalog does not
    /// currently expose as pickable presets (`circIn`/`circInOut` come from the
    /// `circ` direction switch, `elasticInOut` from the `elastic` switch in
    /// `curve-evaluator.ts`). They are reachable ids and must evaluate, but they
    /// are NOT catalog entries — kept separate so the distinction stays explicit.
    const EVALUATOR_ONLY_PRESET_IDS: &[&str] = &["circIn", "circInOut", "elasticInOut"];

    /// Tolerance for cross-table comparison.
    ///
    /// Both tables implement the same closed-form formulas, so differences come
    /// only from libm ulp-level noise (e.g. `t*t` vs `t.powf(2.0)`,
    /// `Math.pow`-equivalent ordering). 1e-10 is ~6 orders of magnitude below
    /// anything a timeline UI or a rendered frame could observe, yet still
    /// tight enough that any real formula change fails loudly. It is deliberately
    /// not 0.0 so the test does not become flaky across MSVC/glibc libm builds.
    const PARITY_EPS: f64 = 1e-10;

    #[test]
    fn catalog_is_exactly_the_ts_catalog_plus_evaluator_only_variants() {
        // 36 catalog entries is the number asserted by the TS comment
        // ("36 presets — 24 observed + 12 provisional"). If someone adds a
        // preset to the catalog, this count changes and forces the mirror
        // tables to be revisited.
        assert_eq!(CATALOG_PRESET_IDS.len(), 36, "catalog must be 36 presets");
        assert_eq!(EVALUATOR_ONLY_PRESET_IDS.len(), 3);

        for id in CATALOG_PRESET_IDS.iter().chain(EVALUATOR_ONLY_PRESET_IDS) {
            assert!(
                ner_evaluation::easing_catalog::is_known_preset_id(id),
                "{id} is evaluatable but not recognised by is_known_preset_id"
            );
        }
        // No duplicates, and the two lists are disjoint.
        let mut all: Vec<&str> = CATALOG_PRESET_IDS
            .iter()
            .chain(EVALUATOR_ONLY_PRESET_IDS)
            .copied()
            .collect();
        let before = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(before, all.len(), "preset id lists must not overlap");
        assert!(!ner_evaluation::easing_catalog::is_known_preset_id(
            "definitely-not-a-preset"
        ));
    }

    /// The lock: every preset, every sampled u, both Rust implementations must
    /// agree with each other. Defaults only (no param overrides), because
    /// `evaluate_preset_progress` deliberately carries no param surface — the
    /// param-aware path is `ner_evaluation` and is exercised in that crate.
    #[test]
    fn core_mirror_matches_pixel_authority_across_full_grid() {
        // Dense interior grid + exact endpoints + out-of-range clamps.
        let samples: Vec<f64> = (0..=1000)
            .map(|i| i as f64 / 1000.0)
            .chain([
                -1.0,
                -0.001,
                0.0,
                1.0,
                1.001,
                2.0,
                1e-9,
                1.0 - 1e-9,
                f64::NAN,
                f64::INFINITY,
            ])
            .collect();

        for id in CATALOG_PRESET_IDS.iter().chain(EVALUATOR_ONLY_PRESET_IDS) {
            for &u in &samples {
                let mirror = evaluate_preset_progress(id, u);
                let authority = ner_evaluation::easing_catalog::evaluate_preset(id, None, u);

                // NaN input must not poison either side (TS `clamp01` on NaN
                // yields NaN → `t <= 0` false, `t >= 1` false, so both tables
                // fall through to the formula; assert both agree, whatever it is).
                if u.is_nan() {
                    assert_eq!(
                        mirror.is_nan(),
                        authority.is_nan(),
                        "{id} NaN handling diverged: mirror={mirror} authority={authority}"
                    );
                    continue;
                }

                assert!(
                    mirror.is_finite() && authority.is_finite(),
                    "{id}@u={u} produced a non-finite value: mirror={mirror} authority={authority}"
                );
                assert!(
                    (mirror - authority).abs() <= PARITY_EPS,
                    "easing drift on '{id}' at u={u}: mirror={mirror} authority={authority} \
                     (delta={}) — update BOTH tables",
                    (mirror - authority).abs()
                );
            }
        }
    }

    /// Endpoint contract is shared: exactly 0 at u<=0 and exactly 1 at u>=1 for
    /// every preset, in both implementations. This mirrors the TS guards at
    /// `curve-evaluator.ts:143-145`.
    #[test]
    fn both_tables_are_endpoint_exact() {
        for id in CATALOG_PRESET_IDS.iter().chain(EVALUATOR_ONLY_PRESET_IDS) {
            for &(u, expected) in &[(0.0f64, 0.0f64), (1.0, 1.0), (-5.0, 0.0), (5.0, 1.0)] {
                assert_eq!(evaluate_preset_progress(id, u), expected, "mirror {id}@{u}");
                assert_eq!(
                    ner_evaluation::easing_catalog::evaluate_preset(id, None, u),
                    expected,
                    "authority {id}@{u}"
                );
            }
        }
    }

    /// Regression lock for the specific bug that motivated the §6 fix:
    /// `elasticInOut` had a body but no dispatch arm, so it silently returned
    /// `t`. Every non-linear preset must deviate from the identity somewhere.
    ///
    /// The check is distance-from-identity over the domain, NOT "differs from
    /// 0.5 at u=0.5" — symmetric presets (`quadInOut`, `cubicInOut`,
    /// `sineInOut`, `expoInOut`, `circInOut`, `bounceInOut`, `ease`,
    /// `easeInOut`, `snappy`, `elasticInOut`) are exactly 0.5 at the midpoint
    /// by design and would false-positive.
    #[test]
    fn no_preset_silently_falls_through_to_linear() {
        for id in CATALOG_PRESET_IDS.iter().chain(EVALUATOR_ONLY_PRESET_IDS) {
            let deviation = (1..100)
                .map(|i| {
                    let u = i as f64 / 100.0;
                    (evaluate_preset_progress(id, u) - u).abs()
                })
                .fold(0.0_f64, f64::max);

            if *id == "linear" {
                assert!(
                    deviation < 1e-12,
                    "linear must be the identity, deviation={deviation}"
                );
            } else {
                assert!(
                    deviation > 1e-3,
                    "{id} tracks the identity (max deviation {deviation}) — \
                     missing dispatch arm in the mirror table"
                );
            }
        }
    }

    /// Tracks written without `defaultValue` (older projects and the native
    /// tracker's per-channel affine writes) must load with a 0.0 default
    /// instead of being dropped by deserialization.
    #[test]
    fn keyframe_track_loads_without_default_value() {
        let json = serde_json::json!({
            "property": "mask.abc.a",
            "keyframes": [{ "id": "k1", "time": 0.0, "value": 1.0, "interpolation": "linear" }]
        });
        let track: KeyframeTrack = serde_json::from_value(json).expect("track loads");
        assert_eq!(track.default_value, 0.0);
        assert_eq!(track.keyframes.len(), 1);
    }
}
