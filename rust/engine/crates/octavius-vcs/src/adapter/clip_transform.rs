//! Clip transform & core details SubsystemAdapter (Phase 3, Item 3).
//!
//! Owns `clip.transform.position.x/y`, `clip.transform.scale.x/y`, `clip.transform.rotation`,
//! `clip.transform.opacity`, `clip.details.speed/volume/muted`, plus the top-level model
//! fields `clip.label` / `clip.link_group_id` (they exist on `Clip` directly, NOT inside
//! `details`; the paths reflect that model reality).
//!
//! Does NOT own clip identity, core properties, temporal boundaries or the track projection
//! (those belong to `ClipAdapter`, Phase 2). Does NOT merge unrelated `details` keys â€” they
//! remain the domain merge engine's open-JSON-bag responsibility.
//!
//! Adapter-read normalization: an ABSENT details scalar reads as its default (speed 1.0,
//! volume 100.0, muted false); a present-but-non-number value is preserved verbatim in the
//! view so diffs/merges see the divergence instead of hiding it. Deleting a details key is
//! indistinguishable from never setting it (TS treats absent as default), so delete-vs-modify
//! semantics are carried by the domain merge engine; at the adapter boundary the
//! presence-aware branches in `merge_entity` cover the same matrix for external states.
//!
//! Backward compatibility: missing transform/details keys in old snapshots read as defaults
//! and pass validation; missing label/link_group_id read as null. Absent fields are never
//! corrupt and never block publication. A present-but-non-object `details` IS corrupt (Fatal).
//! `write` upgrades a null `details` to `{}` on the candidate (nothing to lose).

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::adapter::clip_transform_merge::{merge_entity, owned_scalars, presence_conflict};
use crate::merge::conflict::ConflictSide;
use crate::schema::clip_transform_schema::CLIP_TRANSFORM_SCHEMA;
use crate::schema::property::PropertySchema;

use octavius_core::model::Project;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

const DEFAULT_SPEED: f64 = 1.0;
const DEFAULT_VOLUME: f64 = 100.0;
const MAX_SPEED: f64 = 100.0;
const MAX_LABEL_LEN: usize = 512;


#[derive(Debug, Default, Clone)]
pub struct ClipTransformAdapter;

impl ClipTransformAdapter {
    pub fn new() -> Self { Self }

    /// Owned subview of one clip â€” normalized read for diff/merge/plan_restore.
    fn owned_view(clip: &octavius_core::model::Clip) -> Value {
        let d = &clip.details;
        json!({
            "transform": {
                "x": clip.transform.x, "y": clip.transform.y,
                "scaleX": clip.transform.scale_x, "scaleY": clip.transform.scale_y,
                "rotate": clip.transform.rotate, "opacity": clip.transform.opacity,
                "flipX": clip.transform.flip_x, "flipY": clip.transform.flip_y,
                "anchorX": clip.transform.anchor_x, "anchorY": clip.transform.anchor_y,
            },
            "details": {
                "speed": d.get("speed").cloned().unwrap_or(json!(DEFAULT_SPEED)),
                "volume": d.get("volume").cloned().unwrap_or(json!(DEFAULT_VOLUME)),
                "muted": d.get("muted").cloned().unwrap_or(json!(false)),
            },
            "label": clip.label,
            "link_group_id": clip.link_group_id,
        })
    }
    fn to_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("clips").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }

}
fn describe_json_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}
fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}


impl SubsystemAdapter for ClipTransformAdapter {
    /// Requires clip entities to exist; ClipAdapter writes at order 0.
    fn write_order(&self) -> u32 { 10 }

    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::CLIP_TRANSFORM) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { CLIP_TRANSFORM_SCHEMA }
    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut map = Map::new();
        for (id, clip) in &p.clips {
            map.insert(id.clone(), Self::owned_view(clip));
        }
        Ok(SubsystemState::new(self.id(), json!({ "clips": map }), 2))
    }
    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b_map, t_map) = (Self::to_map(base), Self::to_map(target));
        let mut changes = Vec::new();
        for (id, tv) in &t_map {
            match b_map.get(id) {
                None => changes.push(Change { path: "clip.transform".into(), entity_id: Some(id.clone()), kind: ChangeKind::Added, before: None, after: Some(tv.clone()) }),
                Some(bv) if bv != tv => {
                    let b_scalars: std::collections::HashMap<_, _> = owned_scalars(bv).into_iter().collect();
                    for (k, av) in owned_scalars(tv) {
                        let before = b_scalars.get(&k).cloned();
                        if before.as_ref() != Some(&av) {
                            changes.push(Change { path: k, entity_id: Some(id.clone()), kind: ChangeKind::Modified, before, after: Some(av) });
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, bv) in &b_map {
            if !t_map.contains_key(id) {
                changes.push(Change { path: "clip.transform".into(), entity_id: Some(id.clone()), kind: ChangeKind::Deleted, before: Some(bv.clone()), after: None });
            }
        }
        Ok(changes)
    }
    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let (b_map, o_map, t_map) = (Self::to_map(base), Self::to_map(ours), Self::to_map(theirs));
        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(b_map.keys().cloned()); ids.extend(o_map.keys().cloned()); ids.extend(t_map.keys().cloned());

        let mut merged = Map::new();
        let mut conflicts = Vec::new();

        for id in ids {
            let (b, o, t) = (b_map.get(&id), o_map.get(&id), t_map.get(&id));
            match (b, o, t) {
                (None, Some(ov), None) => { merged.insert(id, ov.clone()); }
                (None, None, Some(tv)) => { merged.insert(id, tv.clone()); }
                (None, Some(ov), Some(tv)) => {
                    merged.insert(id.clone(), if ov == tv { ov.clone() } else {
                        merge_entity(None, ov, tv, &id, &mut conflicts) });
                }
                (Some(_), None, None) => {}
                (Some(bv), None, Some(tv)) => {
                    if bv != tv {
                        conflicts.push(presence_conflict("clip.transform", &id, ConflictSide::Ours, "Clip transform subview deleted in ours but modified in theirs; modifier kept"));
                        merged.insert(id, tv.clone()); // keep the modifier's subview
                    }
                }
                (Some(bv), Some(ov), None) => {
                    if bv != ov {
                        conflicts.push(presence_conflict("clip.transform", &id, ConflictSide::Theirs, "Clip transform subview modified in ours but deleted in theirs; modifier kept"));
                        merged.insert(id, ov.clone());
                    }
                }
                (Some(bv), Some(ov), Some(tv)) => {
                    merged.insert(id.clone(), merge_entity(Some(bv), ov, tv, &id, &mut conflicts));
                }
                _ => {}
            }
        }

        let state = SubsystemState::new(self.id(), json!({ "clips": merged }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }
    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur, tgt) = (Self::to_map(&current), Self::to_map(s));
        let mut plan = RestorePlan::new(self.id());
        for (id, tv) in &tgt {
            match cur.get(id) {
                None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "clip".to_string(), entity_id: id.clone(), state: tv.clone() }),
                Some(cv) if cv != tv => {
                    let cur_scalars: std::collections::HashMap<_, _> = owned_scalars(cv).into_iter().collect();
                    for (k, av) in owned_scalars(tv) {
                        let before = cur_scalars.get(&k).cloned();
                        if before.as_ref() != Some(&av) {
                            plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "clip".to_string(), entity_id: id.clone(), field: k, before: before.unwrap_or(Value::Null), after: av });
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, cv) in &cur {
            if !tgt.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "clip".to_string(), entity_id: id.clone(), prior_state: cv.clone() });
            }
        }
        Ok(plan)
    }
    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        for (id, val) in Self::to_map(s) {
            let Some(clip) = candidate.clips.get_mut(&id) else {
                return Err(AdapterError::InvalidReference {
                    subsystem: self.id().to_string(),
                    details: format!("clip '{}' missing; ClipTransformAdapter::write cannot create clips; apply the ClipAdapter candidate first", id),
                });
            };
            if let Some(t) = val.get("transform") {
                let Some(t) = t.as_object() else {
                    return Err(AdapterError::MalformedProject {
                        subsystem: self.id().to_string(),
                        details: format!("clip '{}' transform is present but not an object", id),
                    });
                };
                if let Some(x) = t.get("x").and_then(|v| v.as_f64()) { clip.transform.x = x; }
                if let Some(y) = t.get("y").and_then(|v| v.as_f64()) { clip.transform.y = y; }
                if let Some(v) = t.get("scaleX").and_then(|v| v.as_f64()) { clip.transform.scale_x = v; }
                if let Some(v) = t.get("scaleY").and_then(|v| v.as_f64()) { clip.transform.scale_y = v; }
                if let Some(v) = t.get("rotate").and_then(|v| v.as_f64()) { clip.transform.rotate = v; }
                if let Some(v) = t.get("opacity").and_then(|v| v.as_f64()) { clip.transform.opacity = v; }
                if let Some(v) = t.get("flipX").and_then(|v| v.as_bool()) { clip.transform.flip_x = v; }
                if let Some(v) = t.get("flipY").and_then(|v| v.as_bool()) { clip.transform.flip_y = v; }
                if let Some(v) = t.get("anchorX").and_then(|v| v.as_f64()) { clip.transform.anchor_x = v; }
                if let Some(v) = t.get("anchorY").and_then(|v| v.as_f64()) { clip.transform.anchor_y = v; }
            }
            if let Some(d) = val.get("details") {
                let Some(d_obj) = d.as_object() else {
                    return Err(AdapterError::MalformedProject {
                        subsystem: self.id().to_string(),
                        details: format!("clip '{}' details is present but not an object", id),
                    });
                };
                // Legacy snapshots with a missing `details` field (`Value::Null`) are a valid
                // pre-Phase-3 state; upgrade to {} in place â€” nothing to lose. A present but
                // non-object value is corrupt and fails closed (MalformedProject).
                if clip.details.is_null() {
                    clip.details = json!({});
                }
                let obj = clip.details.as_object_mut().ok_or_else(|| AdapterError::MalformedProject {
                    subsystem: self.id().to_string(),
                    details: format!("clip '{}' has non-object details", id),
                })?;
                if let Some(v) = d_obj.get("speed") { obj.insert("speed".into(), v.clone()); }
                if let Some(v) = d_obj.get("volume") { obj.insert("volume".into(), v.clone()); }
                if let Some(v) = d_obj.get("muted") { obj.insert("muted".into(), v.clone()); }
            }
            patch_optional_string(&mut clip.label, val.get("label"))?;
            patch_optional_string(&mut clip.link_group_id, val.get("link_group_id"))?;
        }
        Ok(())
    }
    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (id, clip) in &p.clips {
            let t = &clip.transform;
            for (name, val) in [("x", t.x), ("y", t.y), ("scale_x", t.scale_x), ("scale_y", t.scale_y), ("rotate", t.rotate), ("opacity", t.opacity), ("anchor_x", t.anchor_x), ("anchor_y", t.anchor_y)] {
                if !val.is_finite() {
                    violations.push(vcode("TRANSFORM_NON_FINITE", &format!("clip.{}.transform.{}", id, name), format!("Clip '{}' transform.{} is not finite ({})", id, name, val), ViolationSeverity::Fatal));
                }
            }
            // `details` must be an object or absent (JSON null / serde default). Anything
            // else (string, number, array, bool) is corrupt and blocks publication.
            if !clip.details.is_object() && !clip.details.is_null() {
                violations.push(vcode("DETAILS_NOT_OBJECT", &format!("clip.{}.details", id), format!("Clip '{}' details must be an object or absent, got {}", id, describe_json_type(&clip.details)), ViolationSeverity::Fatal));
            }
            if t.opacity.is_finite() && !(0.0..=1.0).contains(&t.opacity) {
                violations.push(vcode("TRANSFORM_OPACITY_OUT_OF_RANGE", &format!("clip.{}.transform.opacity", id), format!("Clip '{}' opacity {} outside [0.0, 1.0]", id, t.opacity), ViolationSeverity::Error));
            }
            for (name, val) in [("anchor_x", t.anchor_x), ("anchor_y", t.anchor_y)] {
                if val.is_finite() && !(0.0..=1.0).contains(&val) {
                    violations.push(vcode("TRANSFORM_ANCHOR_OUT_OF_RANGE", &format!("clip.{}.transform.{}", id, name), format!("Clip '{}' {} {} outside [0.0, 1.0]", id, name, val), ViolationSeverity::Error));
                }
            }
            if t.scale_x == 0.0 || t.scale_y == 0.0 {
                violations.push(vcode("TRANSFORM_DEGENERATE_SCALE", &format!("clip.{}.transform.scale", id), format!("Clip '{}' has a zero scale axis (clip collapses to a point)", id), ViolationSeverity::Error));
            }
            let d = &clip.details;
            match d.get("speed") {
                Some(v) => match v.as_f64() {
                    Some(s) if s.is_finite() && s > 0.0 && s <= MAX_SPEED => {}
                    Some(s) if s.is_finite() && s > 0.0 => violations.push(vcode("DETAILS_SPEED_OUT_OF_RANGE", &format!("clip.{}.details.speed", id), format!("Clip '{}' speed {} exceeds MAX_SPEED {}", id, s, MAX_SPEED), ViolationSeverity::Error)),
                    _ => violations.push(vcode("DETAILS_SPEED_INVALID", &format!("clip.{}.details.speed", id), format!("Clip '{}' details.speed must be a finite number in (0, {}]", id, MAX_SPEED), ViolationSeverity::Error)),
                },
                None => {}
            }
            match d.get("volume") {
                Some(v) => match v.as_f64() {
                    Some(s) if s.is_finite() && (0.0..=200.0).contains(&s) => {}
                    _ => violations.push(vcode("DETAILS_VOLUME_OUT_OF_RANGE", &format!("clip.{}.details.volume", id), format!("Clip '{}' details.volume must be a finite percent in [0, 200]", id), ViolationSeverity::Error)),
                },
                None => {}
            }
            match d.get("muted") {
                Some(v) if !v.is_boolean() => violations.push(vcode("DETAILS_MUTED_INVALID", &format!("clip.{}.details.muted", id), format!("Clip '{}' details.muted must be a boolean", id), ViolationSeverity::Error)),
                _ => {}
            }
            if let Some(l) = &clip.label {
                if l.chars().count() > MAX_LABEL_LEN {
                    violations.push(vcode("LABEL_TOO_LONG", &format!("clip.{}.label", id), format!("Clip '{}' label has {} characters (max {})", id, l.chars().count(), MAX_LABEL_LEN), ViolationSeverity::Error));
                }
            }
            if let Some(l) = &clip.link_group_id {
                if l.is_empty() {
                    violations.push(vcode("LINK_GROUP_ID_EMPTY", &format!("clip.{}.link_group_id", id), format!("Clip '{}' link_group_id is an empty string; clear it instead", id), ViolationSeverity::Error));
                } else if l.chars().count() > MAX_LABEL_LEN {
                    violations.push(vcode("LINK_GROUP_ID_TOO_LONG", &format!("clip.{}.link_group_id", id), format!("Clip '{}' link_group_id exceeds {} characters", id, MAX_LABEL_LEN), ViolationSeverity::Error));
                }
            }
        }
        Ok(violations)
    }
    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        // Transform & core details reference no external assets/plugins/fonts.
        Ok(Vec::new())
    }
}
fn patch_optional_string(target: &mut Option<String>, patch: Option<&Value>) -> Result<(), AdapterError> {
    match patch {
        None => {} // key absent -> leave unchanged
        Some(v) if v.is_null() => *target = None, // explicit null -> clear field
        Some(v) => {
            let Some(s) = v.as_str() else {
                return Err(AdapterError::MalformedProject { subsystem: "clip-transform".to_string(), details: "label/link_group_id must be a string or null".to_string() });
            };
            *target = Some(s.to_string());
        }
    }
    Ok(())
}
