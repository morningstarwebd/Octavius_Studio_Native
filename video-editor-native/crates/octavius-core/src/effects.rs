//! N6 effects registry API.
//!
//! TS sources (frozen, behavioral spec):
//! - `data/video-effects.ts` — `VIDEO_EFFECTS` (46 entries, order kept),
//!   `EffectControl` shapes, `DISABLED_EFFECT_CATEGORIES`,
//!   `isEffectDisabled(kind)`.
//! - `engine/engine-core.ts` — `APPLY_EFFECT` (append, id-guard dedupe),
//!   `REMOVE_EFFECT`, `UPDATE_EFFECT` (deep merge), `TOGGLE_EFFECT`
//!   (reducer side already closed in N3.6; not re-implemented here).
//! - `engine/commands.ts` — `applyEffect(clipId, kind, params = {},
//!   effectId ?? nanoid())` with `enabled: true`.
//! - `panels/effects-tab.tsx:254` — disabled kinds return early on apply
//!   (panel-level gate; the reducer never rejects).
//! - `player/video-effects-utils.ts` + `buildFilter` closures — empty params
//!   resolve to control defaults via `p(params, key, fallback)`; the native
//!   equivalent is `ner_evaluation::EffectParams::from_browser` canonical
//!   defaults, so the engine stores overrides only (TS-exact).
//!
//! The generated data lives in [`crate::effects_registry`] (exact
//! transcription via `tools/migration/extract-effect-inventory.cjs`); this
//! module owns lookup, the disabled gate, panel defaults, and UI slider
//! clamping (TS slider min/max — engine values are never clamped, matching
//! the TS deep-merge which stores raw values).

use std::collections::HashMap;

/// Mirror of TS `EffectControlType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectControlType {
    Range,
    Color,
    Select,
    Toggle,
}

/// Mirror of a TS control `default` (number | string | boolean).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EffectDefault {
    Num(f64),
    Str(&'static str),
    Bool(bool),
    None,
}

/// Mirror of TS `EffectControl` (presentation keys only; `buildFilter` and
/// `executionProfile` are web-runtime concerns — native evaluation is
/// `ner-evaluation` → `ner-renderer`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectControl {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: EffectControlType,
    pub default: EffectDefault,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: Option<&'static str>,
    pub options: &'static [(&'static str, &'static str)],
    pub animatable: bool,
}

/// Mirror of TS `VideoEffectDef` (data side only).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoEffectDef {
    pub id: &'static str,
    pub kind: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub disabled_category: bool,
    pub controls: &'static [EffectControl],
}

/// Lookup by effect `kind` (the engine/evaluation identity).
pub fn effect_by_kind(kind: &str) -> Option<&'static VideoEffectDef> {
    crate::effects_registry::VIDEO_EFFECTS
        .iter()
        .find(|d| d.kind == kind)
        .copied()
}

/// Lookup by registry `id`.
pub fn effect_by_id(id: &str) -> Option<&'static VideoEffectDef> {
    crate::effects_registry::VIDEO_EFFECTS
        .iter()
        .find(|d| d.id == id)
        .copied()
}

/// Mirror of TS `isEffectDisabled(kind)`: true when the kind's category is
/// product-disabled. Unknown kinds are NOT disabled (TS `Set.has` parity).
/// The gate belongs to the Effects panel; the reducer still applies.
pub fn is_effect_disabled(kind: &str) -> bool {
    effect_by_kind(kind)
        .map(|d| d.disabled_category)
        .unwrap_or(false)
}

/// Control defaults for a kind, in registry order — what the panel shows
/// when the applied effect carries no override (TS `p(params, key, fb)`).
pub fn default_params(kind: &str) -> Option<Vec<(&'static str, ParamDefault)>> {
    effect_by_kind(kind).map(|d| {
        d.controls
            .iter()
            .map(|c| {
                let v = match c.default {
                    EffectDefault::Num(n) => ParamDefault::Num(n),
                    EffectDefault::Str(s) => ParamDefault::Str(s),
                    EffectDefault::Bool(b) => ParamDefault::Bool(b),
                    EffectDefault::None => ParamDefault::None,
                };
                (c.key, v)
            })
            .collect()
    })
}

/// Panel-side default value union (JSON-compatible for UPDATE_EFFECT).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamDefault {
    Num(f64),
    Str(&'static str),
    Bool(bool),
    None,
}

impl ParamDefault {
    pub fn as_json(&self) -> serde_json::Value {
        match self {
            ParamDefault::Num(n) => serde_json::json!(n),
            ParamDefault::Str(s) => serde_json::Value::String(s.to_string()),
            ParamDefault::Bool(b) => serde_json::Value::Bool(*b),
            ParamDefault::None => serde_json::Value::Null,
        }
    }
}

/// Resolve the panel value for one control: applied override wins, else the
/// TS control default (mirrors `p(params, key, fallback)`).
pub fn resolve_param(
    kind: &str,
    key: &str,
    params: &serde_json::Value,
) -> Option<serde_json::Value> {
    if let Some(v) = params.get(key) {
        if !v.is_null() {
            return Some(v.clone());
        }
    }
    effect_by_kind(kind).and_then(|d| {
        d.controls
            .iter()
            .find(|c| c.key == key)
            .map(|c| match c.default {
                EffectDefault::Num(n) => serde_json::json!(n),
                EffectDefault::Str(s) => serde_json::Value::String(s.to_string()),
                EffectDefault::Bool(b) => serde_json::Value::Bool(b),
                EffectDefault::None => serde_json::Value::Null,
            })
    })
}

/// Clamp a slider value into the control's `[min, max]` (TS slider behavior
/// — panel-level only; the engine stores raw merged values).
pub fn clamp_param_to_range(kind: &str, key: &str, value: f64) -> f64 {
    match effect_by_kind(kind).and_then(|d| d.controls.iter().find(|c| c.key == key)) {
        Some(c) => {
            let mut v = value;
            if let Some(min) = c.min {
                v = v.max(min);
            }
            if let Some(max) = c.max {
                v = v.min(max);
            }
            v
        }
        None => value,
    }
}

/// Applied-effect params as the string→JSON map the bridge forwards.
/// Unknown kinds pass through untouched (evaluation owns support).
pub fn applied_params_map(params: &serde_json::Value) -> HashMap<String, serde_json::Value> {
    params
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_count_matches_ts_video_effects() {
        assert_eq!(
            crate::effects_registry::VIDEO_EFFECTS.len(),
            46,
            "native == ts VIDEO_EFFECTS entries"
        );
    }

    #[test]
    fn registry_ids_and_kinds_unique_and_ordered_like_ts() {
        let defs = crate::effects_registry::VIDEO_EFFECTS;
        let mut ids = std::collections::HashSet::new();
        let mut kinds = std::collections::HashSet::new();
        for d in defs {
            assert!(ids.insert(d.id), "duplicate id {}", d.id);
            assert!(kinds.insert(d.kind), "duplicate kind {}", d.kind);
            assert!(!d.controls.is_empty(), "effect {} has no controls", d.kind);
        }
        // Source order anchors (first/last entries of VIDEO_EFFECTS).
        assert_eq!(defs.first().unwrap().kind, "extract");
        assert_eq!(defs.last().unwrap().kind, "glow");
    }

    #[test]
    fn spot_defaults_match_ts_controls() {
        let b = effect_by_kind("brightness").unwrap();
        assert_eq!(b.id, "adjust-brightness");
        let c = b.controls.iter().find(|c| c.key == "brightness").unwrap();
        assert_eq!(c.default, EffectDefault::Num(100.0));
        assert_eq!((c.min, c.max, c.step), (Some(0.0), Some(200.0), Some(1.0)));
        let gb = effect_by_kind("gaussian-blur").unwrap();
        let dims = gb.controls.iter().find(|c| c.key == "dimensions").unwrap();
        assert_eq!(dims.kind, EffectControlType::Select);
        assert_eq!(dims.default, EffectDefault::Str("both"));
    }

    #[test]
    fn disabled_gate_mirrors_ts_product_decision() {
        // blur-sharpen / adjust / color-correction stay applicable.
        assert!(!is_effect_disabled("gaussian-blur"));
        assert!(!is_effect_disabled("brightness"));
        assert!(!is_effect_disabled("extract"));
        // FilmImpact, distort, stylize are panel-disabled but renderable.
        assert!(is_effect_disabled("fi-blur-fx"));
        assert!(is_effect_disabled("fi-camera-shake-fx"));
        assert!(is_effect_disabled("lens-distortion"));
        assert!(is_effect_disabled("posterize"));
        assert!(is_effect_disabled("sepia"));
        // Unknown kinds are not disabled (TS Set.has parity).
        assert!(!is_effect_disabled("nope"));
    }

    #[test]
    fn resolve_param_prefers_override_then_ts_default() {
        let params = serde_json::json!({"brightness": 150});
        assert_eq!(
            resolve_param("brightness", "brightness", &params).and_then(|v| v.as_f64()),
            Some(150.0)
        );
        assert_eq!(
            resolve_param("brightness", "brightness", &serde_json::json!({}))
                .and_then(|v| v.as_f64()),
            Some(100.0)
        );
        assert_eq!(resolve_param("brightness", "missing", &params), None);
        // Overrides win even for unknown kinds (TS p() reads params first);
        // defaults need a known kind.
        assert_eq!(
            resolve_param("nope", "brightness", &params).and_then(|v| v.as_f64()),
            Some(150.0)
        );
        assert_eq!(resolve_param("nope", "missing", &params), None);
    }

    #[test]
    fn slider_clamp_uses_ts_control_range() {
        assert_eq!(
            clamp_param_to_range("brightness", "brightness", 999.0),
            200.0
        );
        assert_eq!(clamp_param_to_range("brightness", "brightness", -5.0), 0.0);
        assert_eq!(
            clamp_param_to_range("brightness", "brightness", 120.0),
            120.0
        );
        // Unknown control passes through (engine stores raw).
        assert_eq!(clamp_param_to_range("brightness", "nope", 999.0), 999.0);
    }
}
