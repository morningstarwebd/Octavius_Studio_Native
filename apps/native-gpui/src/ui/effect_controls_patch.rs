//! Typed write model for React's Effect Controls inspector.
//!
//! Ground truth: `effect-controls-inner.tsx:38-45` (details patch), `:65-71`
//! (transform patch), `:53-63` (volume clamp), `motion-section.tsx:46-142`,
//! `time-opacity-section.tsx:36-57`, `adjustments-crop-section.tsx:24-150`,
//! `applied-effects-section.tsx:124-145` (bypass).
//!
//! The Store owns every property. This module only builds typed commands and
//! refuses to build one for an empty clip/effect id (the P02 invariant).
//! No rendering lives here.

use crate::ui::effect_controls_model as model;
use octavius_core::commands::{EditorCommand, TransformPatch};
use octavius_core::model::AppliedEffect;
use serde_json::{Map, Value, json};

/// A typed, atomic `UPDATE_CLIP` payload for one property row.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyPatch {
    pub clip_id: String,
    pub details: Value,
    pub transform: Option<TransformPatch>,
}

impl PropertyPatch {
    pub fn into_command(self) -> EditorCommand {
        EditorCommand::UpdateClip {
            clipId: self.clip_id,
            details: Some(self.details),
            transform: self.transform,
            display: None,
            trim: None,
            name: None,
            appliedEffects: None,
        }
    }
}

/// React `dispatchEdit`: `Number.isFinite(value) ? value : 0`, then the
/// PropertyRow min/max clamp. Non-finite values never reach the Store.
pub fn sanitized(value: f64, min: f64, max: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else {
        value.clamp(min, max)
    }
}

/// Every `Some` field is applied by the reducer, so an untouched axis MUST be
/// `None`. Supplying `(v, 0.0)` for Anchor X would silently zero Anchor Y.
fn transform_with(
    x: Option<f64>,
    y: Option<f64>,
    scale: Option<f64>,
    rotate: Option<f64>,
    opacity: Option<f64>,
    anchor_x: Option<f64>,
    anchor_y: Option<f64>,
) -> TransformPatch {
    TransformPatch {
        x,
        y,
        scale_x: scale,
        scale_y: scale,
        rotate,
        opacity,
        flip_x: None,
        flip_y: None,
        anchor_x,
        anchor_y,
    }
}

/// Build the exact typed patch React dispatches for one inspector row.
/// `min`/`max` are the row bounds from the React `PropertyRow` props.
/// Returns `None` for an empty clip id or an unknown label — fail closed.
pub fn property_patch(clip_id: &str, label: &str, value: f64, min: f64, max: f64) -> Option<PropertyPatch> {
    if clip_id.is_empty() {
        return None;
    }
    let v = sanitized(value, min, max);
    let (details, transform) = match label {
        model::ROW_POSITION_X => (json!({ "left": v }), Some(transform_with(Some(v), None, None, None, None, None, None))),
        model::ROW_POSITION_Y => (json!({ "top": v }), Some(transform_with(None, Some(v), None, None, None, None, None))),
        model::ROW_SCALE => (json!({ "scale": v }), Some(transform_with(None, None, Some(v / 100.0), None, None, None, None))),
        model::ROW_ROTATION => (json!({ "rotate": v }), Some(transform_with(None, None, None, Some(v), None, None, None))),
        model::ROW_ANCHOR_X => (json!({ "anchorX": v / 100.0 }), Some(transform_with(None, None, None, None, None, Some(v / 100.0), None))),
        model::ROW_ANCHOR_Y => (json!({ "anchorY": v / 100.0 }), Some(transform_with(None, None, None, None, None, None, Some(v / 100.0)))),
        model::ROW_OPACITY => (json!({ "opacity": v / 100.0 }), Some(transform_with(None, None, None, None, Some(v / 100.0), None, None))),
        model::ROW_BLUR => (json!({ "blur": v }), None),
        model::ROW_BRIGHTNESS => (json!({ "brightness": v }), None),
        model::ROW_CONTRAST => (json!({ "contrast": v }), None),
        model::ROW_SATURATION => (json!({ "saturation": v }), None),
        model::ROW_VOLUME => (json!({ "volume": v }), None),
        model::ROW_LEFT => (json!({ "cropLeft": v }), None),
        model::ROW_RIGHT => (json!({ "cropRight": v }), None),
        model::ROW_TOP => (json!({ "cropTop": v }), None),
        model::ROW_BOTTOM => (json!({ "cropBottom": v }), None),
        _ => return None,
    };
    Some(PropertyPatch { clip_id: clip_id.to_string(), details, transform })
}

/// Time Interpolation is a static enum row, not a numeric `property_patch`.
/// An unknown wire value is refused (fail closed) so the Store can never
/// carry a mode the native renderer would silently ignore.
pub fn time_interpolation_patch(clip_id: &str, mode: &str) -> Option<PropertyPatch> {
    if clip_id.is_empty() || !model::is_known_time_interpolation(mode) {
        return None;
    }
    Some(PropertyPatch {
        clip_id: clip_id.to_string(),
        details: json!({ "timeInterpolation": mode }),
        transform: None,
    })
}

/// React `handleToggleBypassAll`: the mute truth lives in every effect's
/// `params.__muted`. One `UPDATE_CLIP` replaces the whole ordered stack.
pub fn bypass_command(clip_id: &str, effects: &[AppliedEffect], all_bypassed: bool) -> Option<EditorCommand> {
    if clip_id.is_empty() || effects.is_empty() {
        return None;
    }
    let next_muted = !all_bypassed;
    let updated: Vec<AppliedEffect> = effects
        .iter()
        .map(|effect| {
            let mut params: Map<String, Value> = effect.params.as_object().cloned().unwrap_or_default();
            params.insert("__muted".to_string(), Value::Bool(next_muted));
            AppliedEffect { params: Value::Object(params), ..effect.clone() }
        })
        .collect();
    Some(EditorCommand::UpdateClip {
        clipId: clip_id.to_string(),
        details: None,
        transform: None,
        display: None,
        trim: None,
        name: None,
        appliedEffects: Some(updated),
    })
}

/// Per-effect mute. React's `applied-effect-row.tsx:61,115-117` keeps the
/// truth in `params.__muted` and dispatches `UPDATE_EFFECT` with a params
/// patch — not `TOGGLE_EFFECT` (which would write `enabled` and diverge from
/// the bypass derivation). The reducer deep-merges params. Empty ids fail closed.
pub fn mute_effect_command(clip_id: &str, effect_id: &str, muted: bool) -> Option<EditorCommand> {
    if clip_id.is_empty() || effect_id.is_empty() {
        return None;
    }
    Some(EditorCommand::UpdateEffect {
        clipId: clip_id.to_string(),
        effectId: effect_id.to_string(),
        params: json!({ "__muted": muted }),
    })
}

/// Per-effect removal. Empty ids are declined, never dispatched.
pub fn remove_effect_command(clip_id: &str, effect_id: &str) -> Option<EditorCommand> {
    if clip_id.is_empty() || effect_id.is_empty() {
        return None;
    }
    Some(EditorCommand::RemoveEffect { clipId: clip_id.to_string(), effectId: effect_id.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_app::dispatch::Store;

    fn effect(id: &str, muted: bool) -> AppliedEffect {
        AppliedEffect {
            id: id.to_string(),
            kind: "gaussian-blur".to_string(),
            params: json!({ "amount": 12, "__muted": muted }),
            enabled: true,
        }
    }

    #[test]
    fn motion_rows_write_the_exact_react_details_keys() {
        let patch = property_patch("c1", model::ROW_POSITION_X, 42.0, -4000.0, 4000.0).unwrap();
        assert_eq!(patch.details, json!({ "left": 42.0 }));
        assert_eq!(patch.transform.clone().unwrap().x, Some(42.0));
        let patch = property_patch("c1", model::ROW_POSITION_Y, 7.0, -4000.0, 4000.0).unwrap();
        assert_eq!(patch.details, json!({ "top": 7.0 }));
        // Position Y owns transform.y — asserted literally, not against the builder.
        assert_eq!(patch.transform.unwrap().y, Some(7.0));
    }

    #[test]
    fn scale_anchor_and_opacity_normalize_to_fractions() {
        let scale = property_patch("c1", model::ROW_SCALE, 85.0, 1.0, 500.0).unwrap();
        assert_eq!(scale.details, json!({ "scale": 85.0 }));
        let t = scale.transform.unwrap();
        assert_eq!(t.scale_x, Some(0.85));
        assert_eq!(t.scale_y, Some(0.85));
        assert_eq!(t.x, None); // never leak an unrelated field

        let anchor = property_patch("c1", model::ROW_ANCHOR_X, 50.0, 0.0, 100.0).unwrap();
        assert_eq!(anchor.details, json!({ "anchorX": 0.5 }));
        let anchor_t = anchor.transform.unwrap();
        assert_eq!(anchor_t.anchor_x, Some(0.5));
        assert_eq!(anchor_t.anchor_y, None, "Anchor X must never write Anchor Y");
        let anchor = property_patch("c1", model::ROW_ANCHOR_Y, 20.0, 0.0, 100.0).unwrap();
        let anchor_t = anchor.transform.unwrap();
        assert_eq!(anchor_t.anchor_y, Some(0.2));
        assert_eq!(anchor_t.anchor_x, None, "Anchor Y must never write Anchor X");

        let opacity = property_patch("c1", model::ROW_OPACITY, 100.0, 0.0, 100.0).unwrap();
        assert_eq!(opacity.details, json!({ "opacity": 1.0 }));
        assert_eq!(opacity.transform.unwrap().opacity, Some(1.0));
    }

    #[test]
    fn opacity_and_volume_clamp_to_react_bounds() {
        assert_eq!(property_patch("c1", model::ROW_OPACITY, 150.0, 0.0, 100.0).unwrap().details, json!({ "opacity": 1.0 }));
        assert_eq!(property_patch("c1", model::ROW_OPACITY, -10.0, 0.0, 100.0).unwrap().details, json!({ "opacity": 0.0 }));
        assert_eq!(property_patch("c1", model::ROW_VOLUME, 250.0, 0.0, 200.0).unwrap().details, json!({ "volume": 200.0 }));
        assert_eq!(property_patch("c1", model::ROW_VOLUME, -5.0, 0.0, 200.0).unwrap().details, json!({ "volume": 0.0 }));
    }

    #[test]
    fn crop_and_adjustment_rows_write_details_only() {
        for (label, key) in [
            (model::ROW_BLUR, "blur"),
            (model::ROW_BRIGHTNESS, "brightness"),
            (model::ROW_CONTRAST, "contrast"),
            (model::ROW_SATURATION, "saturation"),
            (model::ROW_LEFT, "cropLeft"),
            (model::ROW_RIGHT, "cropRight"),
            (model::ROW_TOP, "cropTop"),
            (model::ROW_BOTTOM, "cropBottom"),
        ] {
            let patch = property_patch("c1", label, 33.0, 0.0, 100.0).unwrap();
            assert_eq!(patch.details, json!({ key: 33.0 }), "row {label}");
            assert!(patch.transform.is_none(), "row {label} must not write transform");
        }
    }

    #[test]
    fn non_finite_values_become_zero_and_unknown_rows_are_declined() {
        assert_eq!(property_patch("c1", model::ROW_POSITION_X, f64::NAN, -4000.0, 4000.0).unwrap().details, json!({ "left": 0.0 }));
        assert!(property_patch("c1", "Not A Row", 1.0, 0.0, 1.0).is_none());
        assert!(property_patch("", model::ROW_OPACITY, 1.0, 0.0, 100.0).is_none());
        assert!(mute_effect_command("", "e1", true).is_none());
        assert!(mute_effect_command("c1", "", true).is_none());
        assert!(remove_effect_command("c1", "").is_none());
    }

    #[test]
    fn bypass_toggles_muted_without_losing_effects() {
        let effects = vec![effect("e1", false), effect("e2", false)];
        let cmd = bypass_command("c1", &effects, false).unwrap();
        let EditorCommand::UpdateClip { appliedEffects, .. } = cmd else { panic!("expected UPDATE_CLIP") };
        let stack = appliedEffects.unwrap();
        assert_eq!(stack.len(), 2);
        assert_eq!(stack[0].id, "e1");
        assert_eq!(stack[0].params["__muted"], Value::Bool(true));
        assert_eq!(stack[0].params["amount"], json!(12));
        let cmd = bypass_command("c1", &effects, true).unwrap();
        let EditorCommand::UpdateClip { appliedEffects, .. } = cmd else { panic!("expected UPDATE_CLIP") };
        assert_eq!(appliedEffects.unwrap()[1].params["__muted"], Value::Bool(false));
        assert!(bypass_command("c1", &[], false).is_none());
    }

    #[test]
    fn typed_patch_mutates_the_authoritative_store() {
        let mut store = Store::new("P03 Contract");
        store.project = octavius_core::fixtures::create_test_project("P03 Contract");
        let clip_id = "clip-video-interview-1";
        let before = store.revision();
        let patch = property_patch(clip_id, model::ROW_SCALE, 85.0, 1.0, 500.0).unwrap();
        assert!(store.dispatch(patch.into_command()));
        assert!(store.revision() > before, "dispatch must advance the Store revision");
        let clip = &store.project.clips[clip_id];
        assert_eq!(clip.transform.scale_x, 0.85);
        assert_eq!(clip.transform.scale_y, 0.85);
        assert_eq!(clip.details["scale"], json!(85.0));

        // An axis edit must not zero the other axis on the authoritative clip.
        let before_anchor_y = store.project.clips[clip_id].transform.anchor_y;
        let anchor_patch = property_patch(clip_id, model::ROW_ANCHOR_X, 75.0, 0.0, 100.0).unwrap();
        assert!(store.dispatch(anchor_patch.into_command()));
        let anchor_clip = &store.project.clips[clip_id];
        assert_eq!(anchor_clip.transform.anchor_x, 0.75);
        assert_eq!(anchor_clip.transform.anchor_y, before_anchor_y, "opposite anchor axis was clobbered");

        // BYPASS is a single UPDATE_CLIP that preserves the ordered stack.
        let effects = store.project.clips[clip_id].applied_effects.clone();
        let cmd = bypass_command(clip_id, &effects, false)
            .expect("BYPASS command must exist for a clip with effects");
        assert!(store.dispatch(cmd));
        let bypassed = &store.project.clips[clip_id].applied_effects;
        assert_eq!(bypassed.len(), effects.len());
        assert_eq!(bypassed[0].id, effects[0].id);
        let restore = bypass_command(clip_id, bypassed, true).unwrap();
        assert!(store.dispatch(restore));
        // Absent __muted means "not muted" in React (!!params.__muted), so
        // restoring from a full bypass yields an explicit false.
        assert_eq!(store.project.clips[clip_id].applied_effects[0].params["__muted"], Value::Bool(false));
    }

    #[test]
    fn commands_serialize_to_react_wire_names() {
        let patch = property_patch("c1", model::ROW_SCALE, 85.0, 1.0, 500.0).unwrap();
        let wire = serde_json::to_value(patch.into_command()).unwrap();
        assert_eq!(wire["type"], json!("UPDATE_CLIP"));
        assert_eq!(wire["payload"]["clipId"], json!("c1"));
        assert_eq!(wire["payload"]["details"]["scale"], json!(85.0));
        assert_eq!(wire["payload"]["transform"]["scaleX"], json!(0.85));
        assert!(wire["payload"].get("name").is_none()); // no phantom keys
        let mute = serde_json::to_value(mute_effect_command("c1", "e1", true).unwrap()).unwrap();
        assert_eq!(mute["type"], json!("UPDATE_EFFECT"));
        assert_eq!(mute["payload"]["params"]["__muted"], json!(true));
        assert_eq!(serde_json::to_value(remove_effect_command("c1", "e1").unwrap()).unwrap()["type"], json!("REMOVE_EFFECT"));
    }

    #[test]
    fn time_interpolation_patch_is_typed_and_fails_closed() {
        let patch = time_interpolation_patch("c1", model::TIME_INTERPOLATION_OPTICAL_FLOW).unwrap();
        assert_eq!(patch.details, json!({ "timeInterpolation": "opticalFlow" }));
        assert!(patch.transform.is_none());
        let wire = serde_json::to_value(patch.into_command()).unwrap();
        assert_eq!(wire["type"], json!("UPDATE_CLIP"));
        assert_eq!(wire["payload"]["details"]["timeInterpolation"], json!("opticalFlow"));
        assert!(time_interpolation_patch("", model::TIME_INTERPOLATION_FRAME_BLENDING).is_none());
        assert!(time_interpolation_patch("c1", "motionCompensated").is_none());
    }
}
