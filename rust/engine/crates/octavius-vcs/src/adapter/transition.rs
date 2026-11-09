//! Transitions SubsystemAdapter (Phase 3, Item 7).
//!
//! Owns exactly two schema paths:
//!   - `project.transitions` — top-level `Project.transitions` keyed by transition
//!     id, typed `HashMap<String, Transition>`. Materialized ownership: independent
//!     transitions with disjoint ids merge cleanly; per-key presence semantics
//!     (added on one side kept; same-key divergent adds conflict; delete-vs-modify
//!     keeps the modifier).
//!   - `clip.details.transition` — opaque legacy residue (TS `details.transitionId`
//!     style pointer). Read verbatim, presence-merge followed by generic detail
//!     merge; never authoritative.
//!
//! Spec: `VCS Production Architecture v3.1`, §14.7 / §"Transitions (top-level;
//! details.transition as residue)". Deleting an endpoint clip cascade-deletes the
//! dependent transition atomically (reducer mutations, not the adapter).
//!
//! Validation rules (gate-participating):
//!   - TRANSITION_ID_MISSING / TRANSITION_DUPLICATE_ID — adapter structural errors
//!   - TRANSITION_DANGLING_REF — outgoing/incoming clip does not exist
//!   - TRANSITION_SELF_REF — outgoing == incoming
//!   - TRANSITION_BETWEEN_NO_INCOMING — BETWEEN without incoming clip
//!   - TRANSITION_DURATION_INVALID — duration <= 0 / non-finite
//!   - TRANSITION_HANDLES_NEGATIVE — left/rightAvailableMs < 0
//!   - TRANSITION_KIND_EMPTY — kind empty string
//!   - TRANSITION_DURATION_EXCEEDS_HANDLES — duration exceeds combined available
//!     handles (warning, since TS applies a clamp rather than failing a whole save)
//!   - handles.warning — advisory flag from editor telemetry, Warning only
//!
//! Validation participates via `validate_publication_gate()`.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::merge::json_object::merge_keyed_map;
use crate::schema::transition_schema::TRANSITION_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{Project, Transition, TransitionEasing, TransitionPlacement, TransitionAlignment};
use serde_json::{json, Map, Value};
use std::collections::HashSet;

#[derive(Debug, Default, Clone)]
pub struct TransitionAdapter;

impl TransitionAdapter {
    pub fn new() -> Self { Self }

    fn owned_transition(t: &Transition) -> Value {
        serde_json::to_value(t).unwrap_or(Value::Null)
    }

    fn owned_view(p: &Project) -> Value {
        json!({
            "transitions": p.transitions.iter().map(|(k, v)| (k.clone(), Self::owned_transition(v))).collect::<Map<_, _>>(),
            "legacy_clip_transitions": p.clips.iter().filter_map(|(id, c)| {
                c.details.get("transition").map(|v| (id.clone(), v.clone()))
            }).collect::<Map<_, _>>(),
        })
    }

    fn to_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("transitions").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }

    fn clip_details_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("legacy_clip_transitions").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

impl SubsystemAdapter for TransitionAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::TRANSITION) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { TRANSITION_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        Ok(SubsystemState::new(self.id(), Self::owned_view(p), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b_map, t_map) = (Self::to_map(base), Self::to_map(target));
        let mut changes = Vec::new();
        for (id, tv) in &t_map {
            match b_map.get(id) {
                None => changes.push(Change { path: "project.transitions".into(), entity_id: Some(id.clone()), kind: ChangeKind::Added, before: None, after: Some(tv.clone()) }),
                Some(bv) if bv != tv => changes.push(Change { path: "project.transitions".into(), entity_id: Some(id.clone()), kind: ChangeKind::Modified, before: Some(bv.clone()), after: Some(tv.clone()) }),
                _ => {}
            }
        }
        for (id, bv) in &b_map {
            if !t_map.contains_key(id) {
                changes.push(Change { path: "project.transitions".into(), entity_id: Some(id.clone()), kind: ChangeKind::Deleted, before: Some(bv.clone()), after: None });
            }
        }
        Ok(changes)
    }

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let (b, o, t) = (Self::to_map(base), Self::to_map(ours), Self::to_map(theirs));
        let b_map: std::collections::HashMap<String, Value> = b.into_iter().collect();
        let o_map: std::collections::HashMap<String, Value> = o.into_iter().collect();
        let t_map: std::collections::HashMap<String, Value> = t.into_iter().collect();
        let mut conflicts = Vec::new();
        let merged = merge_keyed_map("project.transitions", "project", &b_map, &o_map, &t_map, &mut conflicts);
        let mut transitions = Map::new();
        for (k, v) in merged {
            transitions.insert(k, v);
        }
        let mut legacy = Map::new();
        // Legacy residue: exact same presence matrix as the production
        // keyed-map merge (one-sided adds survive; delete-vs-modify keeps the
        // modifier with ModifiedDeleted; delete-vs-unchanged drops the key;
        // same-key divergence raises ScalarDivergence). Deleting this code in
        // favour of per-sub-key recursion was rejected because it loses the
        // "residue deleted vs residue modified" distinction.
        let cl_b = Self::clip_details_map(base);
        let cl_o = Self::clip_details_map(ours);
        let cl_t = Self::clip_details_map(theirs);
        let b_hash: std::collections::HashMap<String, Value> = cl_b.into_iter().collect();
        let o_hash: std::collections::HashMap<String, Value> = cl_o.into_iter().collect();
        let t_hash: std::collections::HashMap<String, Value> = cl_t.into_iter().collect();
        let merged = crate::merge::json_object::merge_keyed_map(
            "clip.details.transition",
            "clip",
            &b_hash,
            &o_hash,
            &t_hash,
            &mut conflicts,
        );
        for (k, v) in merged {
            legacy.insert(k, v);
        }
        let state = SubsystemState::new(self.id(), json!({ "transitions": transitions, "legacy_clip_transitions": legacy }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur, tgt) = (Self::to_map(&current), Self::to_map(s));
        let mut plan = RestorePlan::new(self.id());
        for (id, tv) in &tgt {
            match cur.get(id) {
                None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "transition".to_string(), entity_id: id.clone(), state: tv.clone() }),
                Some(cv) if cv != tv => plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "transition".to_string(), entity_id: id.clone(), field: "project.transitions".to_string(), before: cv.clone(), after: tv.clone() }),
                _ => {}
            }
        }
        for (id, cv) in &cur {
            if !tgt.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "transition".to_string(), entity_id: id.clone(), prior_state: cv.clone() });
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        for (id, val) in Self::to_map(s) {
            let t: Transition = serde_json::from_value(val.clone()).map_err(|e| AdapterError::MalformedProject {
                subsystem: "transition".to_string(),
                details: format!("transition '{}' failed to parse at write time: {}", id, e),
            })?;
            candidate.transitions.insert(id.clone(), t);
        }
        for (id, val) in Self::clip_details_map(s) {
            let Some(clip) = candidate.clips.get_mut(&id) else {
                return Err(AdapterError::InvalidReference {
                    subsystem: "transition".to_string(),
                    details: format!("clip '{}' missing; cannot apply legacy transition reference", id),
                });
            };
            let Some(obj) = clip.details.as_object_mut() else {
                return Err(AdapterError::MalformedProject { subsystem: "transition".to_string(), details: format!("clip '{}' has non-object details", id) });
            };
            if val.is_null() { obj.remove("transition"); } else { obj.insert("transition".to_string(), val.clone()); }
        }
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for (id, t) in &p.transitions {
            if t.id != *id {
                violations.push(vcode("TRANSITION_ID_MISMATCH", &format!("project.transitions.{}", id), format!("Map key '{}' does not match transition.id '{}'", id, t.id), ViolationSeverity::Error));
            }
            if !seen.insert(t.id.as_str()) {
                violations.push(vcode("TRANSITION_DUPLICATE_ID", &format!("project.transitions.{}", id), format!("Duplicate transition id '{}'", t.id), ViolationSeverity::Error));
            }
            if t.id.is_empty() {
                violations.push(vcode("TRANSITION_ID_EMPTY", &format!("project.transitions.{}", id), "Transition id is empty".to_string(), ViolationSeverity::Error));
            }
            if t.kind.is_empty() {
                violations.push(vcode("TRANSITION_KIND_EMPTY", &format!("project.transitions.{}.kind", id), format!("Transition '{}' has an empty kind", id), ViolationSeverity::Error));
            }
            if t.outgoing_clip_id.is_empty() {
                violations.push(vcode("TRANSITION_OUTGOING_EMPTY", &format!("project.transitions.{}.outgoing_clip_id", id), format!("Transition '{}' has an empty outgoing clip reference", id), ViolationSeverity::Error));
            } else if !p.clips.contains_key(&t.outgoing_clip_id) {
                violations.push(vcode("TRANSITION_DANGLING_REF", &format!("project.transitions.{}.outgoing_clip_id", id), format!("Transition '{}' outgoing clip '{}' does not exist", id, t.outgoing_clip_id), ViolationSeverity::Error));
            }
            if let Some(ic) = &t.incoming_clip_id {
                if ic.is_empty() {
                    violations.push(vcode("TRANSITION_INCOMING_EMPTY", &format!("project.transitions.{}.incoming_clip_id", id), format!("Transition '{}' has an empty incoming clip reference", id), ViolationSeverity::Error));
                } else if !p.clips.contains_key(ic) {
                    violations.push(vcode("TRANSITION_DANGLING_REF", &format!("project.transitions.{}.incoming_clip_id", id), format!("Transition '{}' incoming clip '{}' does not exist", id, ic), ViolationSeverity::Error));
                }
            }
            if t.placement == TransitionPlacement::Between && t.incoming_clip_id.is_none() {
                violations.push(vcode("TRANSITION_BETWEEN_NO_INCOMING", &format!("project.transitions.{}.incoming_clip_id", id), format!("BETWEEN transition '{}' requires an incoming clip reference", id), ViolationSeverity::Error));
            }
            if let Some(ic) = &t.incoming_clip_id {
                if ic == &t.outgoing_clip_id {
                    violations.push(vcode("TRANSITION_SELF_REF", &format!("project.transitions.{}", id), format!("Transition '{}' joins clip '{}' to itself", id, ic), ViolationSeverity::Error));
                }
            }
            if !t.duration_ms.is_finite() || t.duration_ms <= 0.0 {
                violations.push(vcode("TRANSITION_DURATION_INVALID", &format!("project.transitions.{}.duration_ms", id), format!("Transition '{}' duration_ms must be finite and > 0, got {}", id, t.duration_ms), ViolationSeverity::Error));
            }
            if t.handles.left_available_ms < 0.0 || t.handles.right_available_ms < 0.0 {
                violations.push(vcode("TRANSITION_HANDLES_NEGATIVE", &format!("project.transitions.{}.handles", id), format!("Transition '{}' has negative handle time (left={}, right={})", id, t.handles.left_available_ms, t.handles.right_available_ms), ViolationSeverity::Error));
            }
            let budget = t.handles.left_available_ms + t.handles.right_available_ms;
            if t.duration_ms > budget && budget > 0.0 {
                violations.push(vcode("TRANSITION_DURATION_EXCEEDS_HANDLES", &format!("project.transitions.{}.duration_ms", id), format!("Transition '{}' duration {}ms exceeds combined handle budget {}ms; renderer will fall back", id, t.duration_ms, budget), ViolationSeverity::Warning));
            }
            if t.handles.warning {
                violations.push(vcode("TRANSITION_HANDLE_WARNING", &format!("project.transitions.{}.handles.warning", id), format!("Transition '{}' flagged by editor handle telemetry", id), ViolationSeverity::Warning));
            }
            let _ = TransitionEasing::Linear;
            let _ = TransitionAlignment::Center;
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        Ok(Vec::new())
    }
}
