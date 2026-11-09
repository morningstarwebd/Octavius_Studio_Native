//! Effects SubsystemAdapter (Phase 3, Item 4).
//!
//! Owns exactly three schema paths:
//! - `clip.applied_effects` — the ordered, identity-keyed effect stack. Array order is
//!   application order. `AppliedEffect = { id, kind, params, enabled }`.
//! - `clip.effect_ids` — derived projection of `applied_effects` (mirrors `Clip.track_id`
//!   vs `Track.clip_ids`). Merged by reconstruction, never independently.
//! - `project.effects` — project-local effect definition map (`String` → opaque definition
//!   object). The web writer never writes this map (native-only); entries are validated as
//!   JSON objects only — the VCS does not invent fields for the unspecified definition shape.
//!
//! Model facts (verified 2026-11-08): there are NO instance→definition reference edges in
//! the model. `AppliedEffect.kind` names built-in effect families (static definitions in
//! the editor's `video-effects/categories/*`), NOT `project.effects` keys, and no code path
//! joins them. `effect_ids` is never read by the web UI; it is an initialization-only
//! mirror. Concurrent divergence in `applied_effects`/`project.effects` is merged by
//! identity with explicit conflicts — never silent "ours".
//!
//! Does NOT own clip identity/temporal fields (ClipAdapter), transform/details (ClipTransformAdapter),
//! or keyframes/metadata (Phase 5+). Unknown `kind` strings are NOT invalid — the VCS has no
//! built-in effect registry; only structural validity is enforced.

use crate::adapter::clip_transform_merge::presence_conflict;
use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};
use crate::merge::effects::{merge_effect_stack, merge_effects_map};
use crate::schema::effect_schema::EFFECT_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{AppliedEffect, Project};
use serde_json::{json, Map, Value};
use std::collections::{HashSet, BTreeMap};

const MAX_EFFECT_ID_LEN: usize = 512;
const MAX_KIND_LEN: usize = 128;

#[derive(Debug, Default, Clone)]
pub struct EffectAdapter;

impl EffectAdapter {
    pub fn new() -> Self { Self }

    /// Normalized read view. Whole-stack snapshot per clip + the full project map.
    fn owned_view(clip: &octavius_core::model::Clip) -> Value {
        json!({
            "applied_effects": clip.applied_effects,
            "effect_ids": clip.effect_ids,
        })
    }

    fn to_clips_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("clips").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }

    fn to_effects_map(s: &SubsystemState) -> std::collections::HashMap<String, Value> {
        s.payload.get("project_effects")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default()
    }

    fn parse_effects(v: Option<&Value>) -> Vec<AppliedEffect> {
        v.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
    }

}

fn checked_parse(id: &str, v: &Value, side: ConflictSide, conflicts: &mut Vec<MergeConflict>) -> Vec<AppliedEffect> {
    match serde_json::from_value(v.get("applied_effects").cloned().unwrap_or(json!([]))) {
        Ok(l) => l,
        Err(_) => {
            conflicts.push(MergeConflict::new("clip.applied_effects", "clip", id, ConflictKind::ScalarDivergence, side, 1, "Effect stack in state failed to parse; fail-closed"));
            Vec::new()
        }
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

fn entry_changed(path: &str, o: &AppliedEffect, t: &AppliedEffect, out: &mut Vec<(String, Value, Value)>) {
    if o.kind != t.kind { out.push((format!("{}.kind", path), json!(o.kind), json!(t.kind))); }
    if o.enabled != t.enabled { out.push((format!("{}.enabled", path), json!(o.enabled), json!(t.enabled))); }
    if o.params != t.params { out.push((format!("{}.params", path), o.params.clone(), t.params.clone())); }
}

impl SubsystemAdapter for EffectAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::EFFECT) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { EFFECT_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut clips = Map::new();
        for (id, clip) in &p.clips {
            clips.insert(id.clone(), Self::owned_view(clip));
        }
        Ok(SubsystemState::new(
            self.id(),
            json!({ "clips": clips, "project_effects": p.effects }),
            2,
        ))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b_map, t_map) = (Self::to_clips_map(base), Self::to_clips_map(target));
        let mut changes = Vec::new();
        for (id, tv) in &t_map {
            match b_map.get(id) {
                None => changes.push(Change { path: "clip.applied_effects".into(), entity_id: Some(id.clone()), kind: ChangeKind::Added, before: None, after: Some(tv.clone()) }),
                Some(bv) if bv != tv => {
                    let b_effects = Self::parse_effects(bv.get("applied_effects"));
                    let t_effects = Self::parse_effects(tv.get("applied_effects"));
                    let b_ids: Vec<&str> = b_effects.iter().map(|e| e.id.as_str()).collect();
                    let t_ids: Vec<&str> = t_effects.iter().map(|e| e.id.as_str()).collect();
                    if b_ids != t_ids {
                        changes.push(Change { path: "clip.applied_effects".into(), entity_id: Some(id.clone()), kind: ChangeKind::Modified,
                            before: Some(json!(b_ids)), after: Some(json!(t_ids)) });
                    }
                    let b_by: BTreeMap<_, _> = b_effects.iter().map(|e| (e.id.as_str(), e)).collect();
                    let t_by: BTreeMap<_, _> = t_effects.iter().map(|e| (e.id.as_str(), e)).collect();
                    for (eid, te) in &t_by {
                        match b_by.get(eid) {
                            None => changes.push(Change { path: "clip.applied_effects.instance".into(), entity_id: Some(format!("{id}:{eid}")), kind: ChangeKind::Added, before: None, after: Some(json!(te)) }),
                            Some(be) => {
                                let mut out = Vec::new();
                                entry_changed(&format!("clip.applied_effects.{eid}"), be, te, &mut out);
                                for (p, b, a) in out {
                                    changes.push(Change { path: p, entity_id: Some(id.clone()), kind: ChangeKind::Modified, before: Some(b), after: Some(a) });
                                }
                            }
                        }
                    }
                    for (eid, be) in &b_by {
                        if !t_by.contains_key(eid) {
                            changes.push(Change { path: "clip.applied_effects.instance".into(), entity_id: Some(format!("{id}:{eid}")), kind: ChangeKind::Deleted, before: Some(json!(be)), after: None });
                        }
                    }
                }
                _ => {}
            }
        }
        for (id, bv) in &b_map {
            if !t_map.contains_key(id) {
                changes.push(Change { path: "clip.applied_effects".into(), entity_id: Some(id.clone()), kind: ChangeKind::Deleted, before: Some(bv.clone()), after: None });
            }
        }
        // Project-local definitions
        let (b_eff, t_eff) = (Self::to_effects_map(base), Self::to_effects_map(target));
        for (k, v) in &t_eff {
            match b_eff.get(k) {
                None => changes.push(Change { path: "project.effects".into(), entity_id: Some(k.clone()), kind: ChangeKind::Added, before: None, after: Some(v.clone()) }),
                Some(bv) if bv != v => changes.push(Change { path: "project.effects".into(), entity_id: Some(k.clone()), kind: ChangeKind::Modified, before: Some(bv.clone()), after: Some(v.clone()) }),
                _ => {}
            }
        }
        for (k, bv) in &b_eff {
            if !t_eff.contains_key(k) {
                changes.push(Change { path: "project.effects".into(), entity_id: Some(k.clone()), kind: ChangeKind::Deleted, before: Some(bv.clone()), after: None });
            }
        }
        Ok(changes)
    }

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let (b_map, o_map, t_map) = (Self::to_clips_map(base), Self::to_clips_map(ours), Self::to_clips_map(theirs));
        let (b_eff, o_eff, t_eff) = (Self::to_effects_map(base), Self::to_effects_map(ours), Self::to_effects_map(theirs));
        let mut conflicts = Vec::new();

        let effects = merge_effects_map(&b_eff, &o_eff, &t_eff, "project", &mut conflicts);

        let mut ids: HashSet<String> = HashSet::new();
        ids.extend(b_map.keys().cloned()); ids.extend(o_map.keys().cloned()); ids.extend(t_map.keys().cloned());

        let mut merged_clips = Map::new();
        for id in ids {
            let (b, o, t) = (b_map.get(&id), o_map.get(&id), t_map.get(&id));
            let build = |list: Vec<AppliedEffect>| json!({
                "applied_effects": list,
                "effect_ids": list.iter().map(|e| e.id.clone()).collect::<Vec<_>>(),
            });
            match (b, o, t) {
                (None, Some(ov), None) => { merged_clips.insert(id.clone(), ov.clone()); }
                (None, None, Some(tv)) => { merged_clips.insert(id.clone(), tv.clone()); }
                (None, Some(ov), Some(tv)) => {
                    if ov == tv { merged_clips.insert(id.clone(), ov.clone()); } else {
                        let l = merge_effect_stack(&id, None, &checked_parse(&id, ov, ConflictSide::Ours, &mut conflicts), &checked_parse(&id, tv, ConflictSide::Theirs, &mut conflicts), &mut conflicts);
                        merged_clips.insert(id.to_string(), build(l));
                    }
                }
                (Some(_), None, None) => {}
                (Some(bv), None, Some(tv)) => {
                    if bv != tv {
                        conflicts.push(presence_conflict("clip.applied_effects", &id, ConflictSide::Ours, "Effect subview deleted in ours but modified in theirs; modifier kept"));
                        merged_clips.insert(id.clone(), tv.clone());
                    }
                }
                (Some(bv), Some(ov), None) => {
                    if bv != ov { conflicts.push(presence_conflict("clip.applied_effects", &id, ConflictSide::Theirs, "Effect subview modified in ours but deleted in theirs; modifier kept")); merged_clips.insert(id.clone(), ov.clone()); }
                }
                (Some(bv), Some(ov), Some(tv)) => {
                    let base_list = checked_parse(&id, bv, ConflictSide::Both, &mut conflicts);
                    let o_list = checked_parse(&id, ov, ConflictSide::Ours, &mut conflicts);
                    let t_list = checked_parse(&id, tv, ConflictSide::Theirs, &mut conflicts);
                    let l = merge_effect_stack(&id, Some(&base_list), &o_list, &t_list, &mut conflicts);
                    merged_clips.insert(id.to_string(), build(l));
                }
                _ => {}
            }
        }

        let state = SubsystemState::new(self.id(), json!({ "clips": merged_clips, "project_effects": effects }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur, tgt) = (Self::to_clips_map(&current), Self::to_clips_map(s));
        let cur_eff = Self::to_effects_map(&current);
        let tgt_eff = Self::to_effects_map(s);
        let mut plan = RestorePlan::new(self.id());
        for (id, tv) in &tgt {
            match cur.get(id) {
                None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "clip".to_string(), entity_id: id.clone(), state: tv.clone() }),
                Some(cv) if cv != tv => {
                    plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "clip".to_string(), entity_id: id.clone(), field: "clip.applied_effects".to_string(), before: cv.get("applied_effects").cloned().unwrap_or(Value::Null), after: tv.get("applied_effects").cloned().unwrap_or(Value::Null) });
                }
                _ => {}
            }
        }
        for (id, cv) in &cur {
            if !tgt.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "clip".to_string(), entity_id: id.clone(), prior_state: cv.clone() });
            }
        }
        for (k, tv) in &tgt_eff {
            match cur_eff.get(k) {
                None => plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "effect_definition".to_string(), entity_id: k.clone(), state: tv.clone() }),
                Some(cv) if cv != tv => plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "effect_definition".to_string(), entity_id: k.clone(), field: format!("project.effects.{k}"), before: cv.clone(), after: tv.clone() }),
                _ => {}
            }
        }
        for (k, cv) in &cur_eff {
            if !tgt_eff.contains_key(k) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "effect_definition".to_string(), entity_id: k.clone(), prior_state: cv.clone() });
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        for (id, val) in Self::to_clips_map(s) {
            let Some(clip) = candidate.clips.get_mut(&id) else {
                return Err(AdapterError::InvalidReference {
                    subsystem: self.id().to_string(),
                    details: format!("clip '{}' missing; EffectAdapter::write cannot create clips; apply the ClipAdapter candidate first", id),
                });
            };
            // The owned subview MUST carry the applied_effects key; absence is corrupt
            // candidate state, not a no-op silently skipped.
            let Some(list) = val.get("applied_effects") else {
                return Err(AdapterError::MalformedProject {
                    subsystem: self.id().to_string(),
                    details: format!("clip '{}' effect state is missing the applied_effects key", id),
                });
            };
            let Some(effects) = list.as_array() else {
                return Err(AdapterError::MalformedProject { subsystem: self.id().to_string(), details: format!("clip '{}' applied_effects is not an array", id) });
            };
            {
                let mut out = Vec::with_capacity(effects.len());
                for e in effects {
                    let Ok(parsed) = serde_json::from_value::<AppliedEffect>(e.clone()) else {
                        return Err(AdapterError::MalformedProject { subsystem: self.id().to_string(), details: format!("clip '{}' has an effect entry that failed to parse", id) });
                    };
                    out.push(parsed);
                }
                clip.effect_ids = out.iter().map(|e| e.id.clone()).collect();
                clip.applied_effects = out;
            }
        }
        let effects = Self::to_effects_map(s);
        candidate.effects = effects;
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (id, clip) in &p.clips {
            let mut seen = HashSet::new();
            for (i, e) in clip.applied_effects.iter().enumerate() {
                if e.id.trim().is_empty() {
                    violations.push(vcode("EFFECT_ID_EMPTY", &format!("clip.{}.applied_effects", id), format!("Clip '{}' effect #{} has an empty id", id, i), ViolationSeverity::Error));
                } else if e.id.chars().count() > MAX_EFFECT_ID_LEN {
                    violations.push(vcode("EFFECT_ID_TOO_LONG", &format!("clip.{}.applied_effects", id), format!("Clip '{}' effect '{}' id exceeds {} characters", id, e.id, MAX_EFFECT_ID_LEN), ViolationSeverity::Error));
                }
                if !seen.insert(e.id.as_str()) {
                    violations.push(vcode("EFFECT_DUPLICATE_ID", &format!("clip.{}.applied_effects", id), format!("Clip '{}' has duplicate effect id '{}'", id, e.id), ViolationSeverity::Error));
                }
                if e.kind.trim().is_empty() {
                    violations.push(vcode("EFFECT_KIND_EMPTY", &format!("clip.{}.applied_effects", id), format!("Clip '{}' effect '{}' has an empty kind", id, e.id), ViolationSeverity::Error));
                } else if e.kind.chars().count() > MAX_KIND_LEN {
                    violations.push(vcode("EFFECT_KIND_TOO_LONG", &format!("clip.{}.applied_effects", id), format!("Clip '{}' effect '{}' kind exceeds {} characters", id, e.id, MAX_KIND_LEN), ViolationSeverity::Error));
                }
                if !e.params.is_null() && !e.params.is_object() {
                    violations.push(vcode("EFFECT_PARAMS_NOT_OBJECT", &format!("clip.{}.applied_effects", id), format!("Clip '{}' effect '{}' params must be an object or absent, got {}", id, e.id, describe_json_type(&e.params)), ViolationSeverity::Error));
                }
            }
            // Derived projection must agree with the stack; legacy mirrors may
            // disagree, so this is a non-blocking Warning.
            let derived: Vec<String> = clip.applied_effects.iter().map(|e| e.id.clone()).collect();
            if !clip.effect_ids.is_empty() && clip.effect_ids != derived {
                violations.push(vcode("EFFECT_IDS_OUT_OF_ORDER", &format!("clip.{}.effect_ids", id), format!("Clip '{}' effect_ids is stale relative to applied_effects; it is a derived projection and will be rebuilt on merge/write", id), ViolationSeverity::Warning));
            }
        }
        for (k, v) in &p.effects {
            if !v.is_object() {
                violations.push(vcode("EFFECT_DEFINITION_NOT_OBJECT", &format!("project.effects.{}", k), format!("Project effect definition '{}' must be a JSON object, got {}", k, describe_json_type(v)), ViolationSeverity::Error));
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        // No external references: effect kinds are built-in static families, not project-local
        // resources, and no instance→definition edge exists in the model.
        Ok(Vec::new())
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
