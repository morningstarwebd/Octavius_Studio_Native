//! Keyframes SubsystemAdapter (Phase 3, Item 5) — Option 1 (deferred migration).
//!
//! Owns exactly three schema paths:
//! - `project.keyframes_by_clip` — typed per-clip tracks `{ clip_id -> { property -> KeyframeTrack } }`.
//!   Composite identity `(clip_id, canonical_property_path)`. Whole-track presence merge; divergent
//!   concurrent edits to one track conflict; distinct property paths merge independently. Keyframe
//!   values, interpolation strings, Bézier handles and preset_ref are preserved verbatim.
//! - `clip.keyframe_ids` — opaque legacy projection (U13). NOT authoritative; NOT rebuilt from
//!   keyframes_by_clip; preserved verbatim always; non-empty -> Warning UnverifiedLegacyProjection.
//! - `project.keyframes` — legacy retired map; preserved verbatim (per-key presence merge); non-empty
//!   -> Warning LegacyKeyframesPresent. Never migrated here.
//!
//! Commitments (Option 1, 2026-11-08): no legacy→typed migration on write; no dedup/reorder of
//! keyframes; warnings NEVER block publication; structural corruption (unparseable track, dangling
//! track) is Error fail-closed; bytes preserved through save/branch/merge/restore/reopen is proven
//! by an end-to-end test.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::merge::json_object::merge_keyed_map;
use crate::adapter::keyframe_merge::{merge_track_map, validate_track};
use crate::schema::keyframe_schema::KEYFRAME_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::Project;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

const MAX_TRACKS_PER_CLIP: usize = 1024;

#[derive(Debug, Default, Clone)]
pub struct KeyframeAdapter;

impl KeyframeAdapter {
    pub fn new() -> Self { Self }

    fn key_map_of(s: &SubsystemState, name: &str) -> Result<HashMap<String, Value>, AdapterError> {
        match s.payload.get(name) {
            None => Ok(HashMap::new()),
            Some(v) => serde_json::from_value(v.clone()).map_err(|_| AdapterError::MalformedProject {
                subsystem: "keyframe".to_string(),
                details: format!("'{}' is present but not an object keyed by strings", name),
            }),
        }
    }

    fn clips_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("clips").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }

}

impl SubsystemAdapter for KeyframeAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::KEYFRAME) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { KEYFRAME_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut clips = Map::new();
        for (id, clip) in &p.clips {
            clips.insert(id.clone(), json!({ "keyframe_ids": clip.keyframe_ids }));
        }
        Ok(SubsystemState::new(
            self.id(),
            json!({ "clips": clips, "keyframes_by_clip": p.keyframes_by_clip, "keyframes": p.keyframes }),
            2,
        ))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b_c, t_c) = (Self::clips_map(base), Self::clips_map(target));
        let mut changes = Vec::new();
        for (id, tv) in &t_c {
            match b_c.get(id) {
                None => changes.push(Change { path: "clip.keyframe_ids".into(), entity_id: Some(id.clone()), kind: ChangeKind::Added, before: None, after: Some(tv.clone()) }),
                Some(bv) if bv != tv => changes.push(Change { path: "clip.keyframe_ids".into(), entity_id: Some(id.clone()), kind: ChangeKind::Modified, before: Some(bv.clone()), after: Some(tv.clone()) }),
                _ => {}
            }
        }
        for (id, bv) in &b_c {
            if !t_c.contains_key(id) {
                changes.push(Change { path: "clip.keyframe_ids".into(), entity_id: Some(id.clone()), kind: ChangeKind::Deleted, before: Some(bv.clone()), after: None });
            }
        }
        for map_name in ["keyframes_by_clip", "keyframes"] {
            let (b_m, t_m) = (Self::key_map_of(base, map_name)?, Self::key_map_of(target, map_name)?);
            for (k, v) in &t_m {
                match b_m.get(k) {
                    None => changes.push(Change { path: format!("project.{}", map_name), entity_id: Some(k.clone()), kind: ChangeKind::Added, before: None, after: Some(v.clone()) }),
                    Some(bv) if bv != v => changes.push(Change { path: format!("project.{}", map_name), entity_id: Some(k.clone()), kind: ChangeKind::Modified, before: Some(bv.clone()), after: Some(v.clone()) }),
                    _ => {}
                }
            }
            for (k, bv) in &b_m {
                if !t_m.contains_key(k) {
                    changes.push(Change { path: format!("project.{}", map_name), entity_id: Some(k.clone()), kind: ChangeKind::Deleted, before: Some(bv.clone()), after: None });
                }
            }
        }
        Ok(changes)
    }

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let (b_c, o_c, t_c) = (Self::clips_map(base), Self::clips_map(ours), Self::clips_map(theirs));
        let (b_k, o_k, t_k) = (Self::key_map_of(base, "keyframes_by_clip")?, Self::key_map_of(ours, "keyframes_by_clip")?, Self::key_map_of(theirs, "keyframes_by_clip")?);
        let mut conflicts = Vec::new();

        // clip.keyframe_ids: opaque legacy, preserved verbatim (ours wins; no semantic merge claimed).
        let mut merged_clips = Map::new();
        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(b_c.keys().cloned()); ids.extend(o_c.keys().cloned()); ids.extend(t_c.keys().cloned());
        for id in ids {
            if let Some(v) = o_c.get(&id) {
                merged_clips.insert(id, v.clone());
            } else if let Some(v) = t_c.get(&id) {
                merged_clips.insert(id, v.clone());
            }
        }

        // keyframes_by_clip: whole-track presence merge, distinct property paths independent.
        let mut merged_kfc = Map::new();
        let mut clip_ids: HashSet<String> = HashSet::new();
        clip_ids.extend(b_k.keys().cloned()); clip_ids.extend(o_k.keys().cloned()); clip_ids.extend(t_k.keys().cloned());
        for clip_id in clip_ids {
            let sub = merge_track_map("project.keyframes_by_clip", &clip_id,
                b_k.get(&clip_id), o_k.get(&clip_id).unwrap_or(&Value::Null), t_k.get(&clip_id).unwrap_or(&Value::Null),
                &mut conflicts);
            let sub_json = if sub.is_empty() { None } else { Some(Value::Object(sub)) };
            let Some(sub) = sub_json else { continue };
            merged_kfc.insert(clip_id, sub);
        }

        // project.keyframes (legacy retired map): per-key presence merge, preserved verbatim.
        let keyframes = {
            let b = Self::key_map_of(base, "keyframes")?;
            let o = Self::key_map_of(ours, "keyframes")?;
            let t = Self::key_map_of(theirs, "keyframes")?;
            merge_keyed_map("project.keyframes", "project", &b, &o, &t, &mut conflicts)
        };

        let state = SubsystemState::new(self.id(), json!({ "clips": merged_clips, "keyframes_by_clip": merged_kfc, "keyframes": keyframes }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur_c, tgt_c) = (Self::clips_map(&current), Self::clips_map(s));
        let cur_k = Self::key_map_of(&current, "keyframes_by_clip")?;
        let tgt_k = Self::key_map_of(s, "keyframes_by_clip")?;
        let cur_l = Self::key_map_of(&current, "keyframes")?;
        let tgt_l = Self::key_map_of(s, "keyframes")?;
        let mut plan = RestorePlan::new(self.id());
        for (id, tv) in &tgt_c {
            match cur_c.get(id) {
                None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "clip".to_string(), entity_id: id.clone(), state: tv.clone() }),
                Some(cv) if cv != tv => plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "clip".to_string(), entity_id: id.clone(), field: "clip.keyframe_ids".to_string(), before: cv.clone(), after: tv.clone() }),
                _ => {}
            }
        }
        for (id, cv) in &cur_c {
            if !tgt_c.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "clip".to_string(), entity_id: id.clone(), prior_state: cv.clone() });
            }
        }
        // Nested (clip -> property -> track-json) diff per map. keyframes_by_clip plans per track; legacy map plans per key.
        let nested = |cur_map: &HashMap<String, Value>, tgt_map: &HashMap<String, Value>, plan: &mut RestorePlan| {
            for (k, tv) in tgt_map {
                match cur_map.get(k) {
                    None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "keyframe_track".to_string(), entity_id: k.clone(), state: tv.clone() }),
                    Some(cv) if cv != tv => {
                        if let (Value::Object(cur_t), Value::Object(tgt_t)) = (cv, tv) {
                            let mut keys = std::collections::BTreeSet::new();
                            keys.extend(cur_t.keys().cloned());
                            keys.extend(tgt_t.keys().cloned());
                            for prop in keys {
                                match (cur_t.get(&prop), tgt_t.get(&prop)) {
                                    (None, Some(nv)) => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "keyframe_track".to_string(), entity_id: format!("{}.{}", k, prop), state: nv.clone() }),
                                    (Some(ov), None) => plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "keyframe_track".to_string(), entity_id: format!("{}.{}", k, prop), prior_state: ov.clone() }),
                                    (Some(ov), Some(nv)) if ov != nv => plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "keyframe_track".to_string(), entity_id: format!("{}.{}", k, prop), field: format!("project.keyframes_by_clip.{}.{}", k, prop), before: ov.clone(), after: nv.clone() }),
                                    _ => {}
                                }
                            }
                        } else {
                            plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "keyframe_track".to_string(), entity_id: k.clone(), field: format!("project.map.{}", k), before: cv.clone(), after: tv.clone() });
                        }
                    }
                    _ => {}
                }
            }
            for (k, cv) in cur_map {
                if !tgt_map.contains_key(k) {
                    plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "keyframe_track".to_string(), entity_id: k.clone(), prior_state: cv.clone() });
                }
            }
        };
        nested(&cur_k, &tgt_k, &mut plan);
        // Legacy map: top-level key granularity; values are opaque.
        for (k, tv) in &tgt_l {
            match cur_l.get(k) {
                None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "keyframe_track".to_string(), entity_id: k.clone(), state: tv.clone() }),
                Some(cv) if cv != tv => plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "keyframe_track".to_string(), entity_id: k.clone(), field: format!("project.keyframes.{}", k), before: cv.clone(), after: tv.clone() }),
                _ => {}
            }
        }
        for (k, cv) in &cur_l {
            if !tgt_l.contains_key(k) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "keyframe_track".to_string(), entity_id: k.clone(), prior_state: cv.clone() });
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        for (id, val) in Self::clips_map(s) {
            let Some(clip) = candidate.clips.get_mut(&id) else {
                return Err(AdapterError::InvalidReference {
                    subsystem: self.id().to_string(),
                    details: format!("clip '{}' missing; KeyframeAdapter::write cannot create clips; apply the ClipAdapter candidate first", id),
                });
            };
            if let Some(ids) = val.get("keyframe_ids") {
                let Some(list) = ids.as_array() else {
                    return Err(AdapterError::MalformedProject { subsystem: self.id().to_string(), details: format!("clip '{}' keyframe_ids is not an array", id) });
                };
                let mut out = Vec::with_capacity(list.len());
                for e in list {
                    let Some(s) = e.as_str() else {
                        return Err(AdapterError::MalformedProject { subsystem: self.id().to_string(), details: format!("clip '{}' keyframe_ids must be an array of strings", id) });
                    };
                    out.push(s.to_string());
                }
                clip.keyframe_ids = out;
            }
        }
        candidate.keyframes_by_clip = Self::key_map_of(s, "keyframes_by_clip")?;
        candidate.keyframes = Self::key_map_of(s, "keyframes")?;
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (id, clip) in &p.clips {
            if !clip.keyframe_ids.is_empty() {
                violations.push(vcode(
                    "UNVERIFIED_LEGACY_PROJECTION", &format!("clip.{}.keyframe_ids", id),
                    format!("Clip '{}' carries {} legacy keyframe_ids reference(s) whose semantics are unresolved (U13); preserved verbatim", id, clip.keyframe_ids.len()),
                    ViolationSeverity::Warning,
                ));
            }
        }
        if !p.keyframes.is_empty() {
            violations.push(vcode(
                "LEGACY_KEYFRAMES_PRESENT", "project.keyframes",
                format!("Project carries {} legacy project.keyframes entr(ies) from the retired format; preserved verbatim, not migrated", p.keyframes.len()),
                ViolationSeverity::Warning,
            ));
        }
        for (clip_id, tracks) in &p.keyframes_by_clip {
            if !p.clips.contains_key(clip_id) {
                violations.push(vcode(
                    "KF_TRACK_MISSING_CLIP", &format!("project.keyframes_by_clip.{}", clip_id),
                    format!("Dangling keyframes_by_clip entry for missing clip '{}'", clip_id),
                    ViolationSeverity::Error,
                ));
                continue;
            }
            if let Some(obj) = tracks.as_object() {
                if obj.len() > MAX_TRACKS_PER_CLIP {
                    violations.push(vcode(
                        "KF_TOO_MANY_TRACKS", &format!("project.keyframes_by_clip.{}", clip_id),
                        format!("Clip '{}' carries {} tracks (max {})", clip_id, obj.len(), MAX_TRACKS_PER_CLIP),
                        ViolationSeverity::Error,
                    ));
                }
                for (prop, val) in obj {
                    validate_track(clip_id, prop, val, &mut violations);
                }
            } else {
                violations.push(vcode(
                    "KF_TRACK_NOT_PARSEABLE", &format!("project.keyframes_by_clip.{}", clip_id),
                    format!("Clip '{}' keyframes_by_clip value must be a JSON object of property tracks", clip_id),
                    ViolationSeverity::Error,
                ));
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        // Keyframe stores no external references.
        Ok(Vec::new())
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}
