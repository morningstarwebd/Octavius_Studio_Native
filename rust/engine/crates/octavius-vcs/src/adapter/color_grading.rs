//! Color Grading SubsystemAdapter (Phase 3, Item 11).
//!
//! Owns exactly two schema paths:
//!   - `project.global_grading.enabled` — the Color workspace master switch;
//!   - `project.global_grading.params` — the Lumetri-module parameter bag.
//!
//! Clip-level grading (ocx-color-grade applied effects: basicCorrection /
//! creative / colorWheelsAndMatch / curves / hslSecondary / vignette /
//! inputLUT) is OWNED BY EffectAdapter — this adapter never touches
//! `clip.applied_effects` or any key thereof. Keyframed grading properties
//! ride KeyframeAdapter's `keyframes_by_clip` tracks; typography-scale
//! details ride ClipTransformAdapter's details bag. Sequence-level
//! color-space/output does NOT exist in the project model (checked:
//! `Sequence` carries only id/name/fps/duration/track_ids/canvas/background),
//! so nothing invented; nothing owned. `project.fonts` is not a LUT registry;
//! LUT references (`inputLUT` names) live inside lumetri params
//! (presence-merged there; resolution delegated to Item 15 Library).
//!
//! Merge is presence-based (see `merge/grading.rs`): `enabled` scalar;
//! `params` presence merge at leaf level — independent sub-key edits merge;
//! divergence at a shared sub-key fails closed with typed
//! `ScalarDivergence`; `enabled`/`params` mis-typed data fails closed at the
//! gate.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::color_grading_schema::COLOR_GRADING_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::Project;
use serde_json::{json, Map, Value};

const KEYS: [&str; 2] = ["enabled", "params"];

#[derive(Debug, Default, Clone)]
pub struct ColorGradingAdapter;

impl ColorGradingAdapter {
    pub fn new() -> Self { Self }

    fn to_map(s: &SubsystemState) -> Map<String, Value> {
        s.payload.get("global_grading").and_then(|v| v.as_object()).cloned().unwrap_or_default()
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

impl SubsystemAdapter for ColorGradingAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::COLOR_GRADING) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { COLOR_GRADING_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut m = Map::new();
        m.insert("enabled".into(), Value::Bool(p.global_grading.enabled));
        m.insert("params".into(), p.global_grading.params.clone());
        Ok(SubsystemState::new(self.id(), json!({ "global_grading": m }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let (b, t) = (Self::to_map(base), Self::to_map(target));
        let mut changes = Vec::new();
        for key in KEYS {
            let (bv, tv) = (b.get(key), t.get(key));
            match (bv, tv) {
                (Some(bb), Some(tt)) if bb != tt => changes.push(Change { path: format!("project.global_grading.{key}"), entity_id: None, kind: ChangeKind::Modified, before: Some(bb.clone()), after: Some(tt.clone()) }),
                (None, Some(tt)) => changes.push(Change { path: format!("project.global_grading.{key}"), entity_id: None, kind: ChangeKind::Added, before: None, after: Some(tt.clone()) }),
                (Some(bb), None) => changes.push(Change { path: format!("project.global_grading.{key}"), entity_id: None, kind: ChangeKind::Deleted, before: Some(bb.clone()), after: None }),
                _ => {}
            }
        }
        Ok(changes)
    }

    fn merge(&self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        let b = Self::to_map(base);
        let o = Self::to_map(ours);
        let t = Self::to_map(theirs);
        let bs = octavius_core::model::GlobalGradingState {
            enabled: b.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            params: b.get("params").cloned().unwrap_or_else(|| json!({})),
        };
        let os = octavius_core::model::GlobalGradingState {
            enabled: o.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            params: o.get("params").cloned().unwrap_or_else(|| json!({})),
        };
        let ts = octavius_core::model::GlobalGradingState {
            enabled: t.get("enabled").and_then(Value::as_bool).unwrap_or(false),
            params: t.get("params").cloned().unwrap_or_else(|| json!({})),
        };
        let mut conflicts = Vec::new();
        let merged = crate::merge::grading::merge_global_grading(&bs, &os, &ts, "project", &mut conflicts);
        let mut m = Map::new();
        m.insert("enabled".into(), Value::Bool(merged.enabled));
        m.insert("params".into(), merged.params);
        let state = SubsystemState::new(self.id(), json!({ "global_grading": m }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) } else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let (cur, tgt) = (Self::to_map(&current), Self::to_map(s));
        let mut plan = RestorePlan::new(self.id());
        for key in KEYS {
            let (cv, tv) = (cur.get(key), tgt.get(key));
            if cv == tv {
                continue;
            }
            plan.mutations.push(RestoreMutation::FieldChanged {
                entity_type: "project".to_string(),
                entity_id: p.id.clone(),
                field: format!("project.global_grading.{key}"),
                before: cv.cloned().unwrap_or(Value::Null),
                after: tv.cloned().unwrap_or(Value::Null),
            });
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        let m = Self::to_map(s);
        if let Some(v) = m.get("enabled") {
            candidate.global_grading.enabled = v.as_bool().ok_or_else(|| AdapterError::MalformedProject {
                subsystem: "color-grading".into(),
                details: format!("project.global_grading.enabled must be a JSON bool, got {}", v),
            })?;
        }
        if let Some(v) = m.get("params") {
            candidate.global_grading.params = v.clone();
        }
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        if !p.global_grading.params.is_object() {
            violations.push(vcode(
                "GLOBAL_GRADING_PARAMS_NOT_OBJECT",
                "project.global_grading.params",
                format!("project.global_grading.params must be a JSON object, got {}", p.global_grading.params),
                ViolationSeverity::Error,
            ));
        }
        // Reject enables + non-finite numbers inside params (adversarial defence).
        fn walk_finite(path: &str, v: &Value, depth_left: usize, violations: &mut Vec<Violation>) {
            match v {
                Value::Number(n) => {
                    let f = n.as_f64().unwrap_or(f64::NAN);
                    if !f.is_finite() {
                        violations.push(vcode("GLOBAL_GRADING_PARAMS_NOT_FINITE", path, format!("project.global_grading.params at {} holds a non-finite number", path), ViolationSeverity::Error));
                    }
                }
                Value::Array(a) => {
                    for (i, item) in a.iter().enumerate() {
                        if depth_left == 0 { break; }
                        walk_finite(&format!("{}[{}]", path, i), item, depth_left - 1, violations);
                    }
                }
                Value::Object(m) => {
                    if depth_left == 0 { return; }
                    for (k, item) in m {
                        walk_finite(&format!("{}.{}", path, k), item, depth_left - 1, violations);
                    }
                }
                _ => {}
            }
        }
        walk_finite("project.global_grading.params", &p.global_grading.params, 8, &mut violations);
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> { Ok(Vec::new()) }
}
