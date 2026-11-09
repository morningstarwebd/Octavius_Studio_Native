//! Markers SubsystemAdapter (Phase 3, Item 13).
//!
//! Owns `project.timeline_markers` — timeline marker records, project-global
//! scope (the model has no Sequence-scoped marker list). Identity is
//! membership-presence on `id`; output order is canonical `(time_ms, id)`.
//!
//! `clip_id` is OWNED here (clip-linked markers). The clip record itself
//! stays ClipAdapter territory; markers reference clips by id. A marker
//! referencing an absent clip fails the publication gate
//! (`MARKER_REFERENCE_DANGLING`) — deletion can never silently orphan a
//! clip-linked marker. The user-facing alternative — cascade-deleting the
//! marker — is rejected by design (never silently discard user data).
//!
//! `project.markers` is NOT owned: a dead/legacy map the reducer clears on
//! marker-clear operations, never writes, and nothing reads. Preserved
//! verbatim; no ownership claimed.
//!
//! Marker time is `f64` milliseconds — deliberately not rational; marker
//! precision does not share SequenceTimebase tick semantics.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::markers_schema::MARKER_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{Project, TimelineMarker};
use serde_json::{json, Value};

const FIELDS: [&str; 7] = ["label", "time_ms", "end_time_ms", "color", "type", "clip_id", "notes"];

#[derive(Debug, Default, Clone)]
pub struct MarkerAdapter;

impl MarkerAdapter {
    pub fn new() -> Self { Self }

    fn to_vec(s: &SubsystemState) -> Vec<TimelineMarker> {
        s.payload.get("timeline_markers").and_then(|v| v.as_array()).map(|arr| {
            arr.iter().filter_map(|m| serde_json::from_value::<TimelineMarker>(m.clone()).ok()).collect()
        }).unwrap_or_default()
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

impl SubsystemAdapter for MarkerAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::MARKERS) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { MARKER_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut vec = p.timeline_markers.clone();
        vec.sort_by(|a, b| {
            a.time_ms
                .partial_cmp(&b.time_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.id.cmp(&b.id))
        });
        Ok(SubsystemState::new(self.id(), json!({ "timeline_markers": vec }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let b = Self::to_vec(base);
        let t = Self::to_vec(target);
        // Compare by id between base and target.
        let b_map: std::collections::HashMap<&str, &TimelineMarker> = b.iter().map(|m| (m.id.as_str(), m)).collect();
        let t_map: std::collections::HashMap<&str, &TimelineMarker> = t.iter().map(|m| (m.id.as_str(), m)).collect();
        let mut changes = Vec::new();
        let mut ids: Vec<&str> = b_map.keys().chain(t_map.keys()).copied().collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            match (b_map.get(id), t_map.get(id)) {
                (None, Some(m)) => changes.push(Change {
                    path: format!("project.timeline_markers.{}", id), entity_id: Some(id.to_string()),
                    kind: ChangeKind::Added, before: None, after: serde_json::to_value(m).ok(),
                }),
                (Some(m), None) => changes.push(Change {
                    path: format!("project.timeline_markers.{}", id), entity_id: Some(id.to_string()),
                    kind: ChangeKind::Deleted, before: serde_json::to_value(m).ok(), after: None,
                }),
                (Some(bb), Some(tt)) => {
                    if bb == tt { continue; }
                    for f in FIELDS.iter() {
                        let bv = field_value(bb, f);
                        let tv = field_value(tt, f);
                        if bv != tv {
                            changes.push(Change { path: format!("timeline_marker.{}", f), entity_id: Some(id.to_string()), kind: ChangeKind::Modified, before: Some(bv), after: Some(tv) });
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(changes)
    }

    fn merge(&self, _base: &SubsystemState, _ours: &SubsystemState, _theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        // Contract-only. Production merge is the central engine (`merge/markers.rs`).
        Ok(MergeOutcome::Merged(_ours.clone()))
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let cur_vec = Self::to_vec(&current);
        let tgt_vec = Self::to_vec(s);
        let cur: std::collections::HashMap<&str, &TimelineMarker> = cur_vec.iter().map(|m| (m.id.as_str(), m)).collect();
        let tgt: std::collections::HashMap<&str, &TimelineMarker> = tgt_vec.iter().map(|m| (m.id.as_str(), m)).collect();
        let mut plan = RestorePlan::new(self.id());
        let mut ids: Vec<&str> = cur.keys().chain(tgt.keys()).copied().collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            match (cur.get(id), tgt.get(id)) {
                (None, Some(m)) => plan.mutations.push(RestoreMutation::EntityAdded {
                    entity_type: "timeline_marker".to_string(), entity_id: id.to_string(),
                    state: serde_json::to_value(m).unwrap_or(Value::Null),
                }),
                (Some(m), None) => plan.mutations.push(RestoreMutation::EntityRemoved {
                    entity_type: "timeline_marker".to_string(), entity_id: id.to_string(),
                    prior_state: serde_json::to_value(m).unwrap_or(Value::Null),
                }),
                (Some(c), Some(t)) => {
                    if c == t { continue; }
                    plan.mutations.push(RestoreMutation::FieldChanged {
                        entity_type: "timeline_marker".to_string(), entity_id: id.to_string(),
                        field: "project.timeline_markers".to_string(),
                        before: serde_json::to_value(c).unwrap_or(Value::Null),
                        after: serde_json::to_value(t).unwrap_or(Value::Null),
                    });
                }
                _ => {}
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        let mut vec = Self::to_vec(s);
        vec.sort_by(|a, b| {
            a.time_ms
                .partial_cmp(&b.time_ms)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.id.cmp(&b.id))
        });
        candidate.timeline_markers = vec;
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (i, m) in p.timeline_markers.iter().enumerate() {
            let path = format!("project.timeline_markers[{}]", i);
            if m.id.trim().is_empty() {
                violations.push(vcode("MARKER_ID_EMPTY", &path, "timeline marker id must be non-empty".to_string(), ViolationSeverity::Error));
            }
            if !seen.insert(m.id.as_str()) {
                violations.push(vcode("MARKER_ID_DUPLICATE", &path, format!("timeline marker id '{}' is duplicated", m.id), ViolationSeverity::Error));
            }
            if !m.time_ms.is_finite() || m.time_ms < 0.0 {
                violations.push(vcode("MARKER_TIME_INVALID", &path, format!("timeline marker '{}' time_ms must be finite and >= 0, got {}", m.id, m.time_ms), ViolationSeverity::Error));
            }
            if let Some(end) = m.end_time_ms {
                if !end.is_finite() || end < m.time_ms {
                    violations.push(vcode("MARKER_TIME_INVALID", &path, format!("timeline marker '{}' end_time_ms must be finite and >= time_ms, got {}", m.id, end), ViolationSeverity::Error));
                }
            }
            if let Some(clip_id) = &m.clip_id {
                if !p.clips.contains_key(clip_id) {
                    violations.push(vcode(
                        "MARKER_REFERENCE_DANGLING", &format!("timeline_marker.{}.clip_id", m.id),
                        format!("timeline marker '{}' references clip '{}' which does not exist; publication blocked", m.id, clip_id),
                        ViolationSeverity::Error,
                    ));
                }
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        let mut deps = Vec::new();
        for m in &p.timeline_markers {
            if let Some(clip_id) = &m.clip_id {
                deps.push(Dependency {
                    id: clip_id.clone(),
                    kind: crate::adapter::types::DependencyKind::Custom("clip".to_string()),
                    path_or_uri: format!("clips/{}", clip_id),
                    required: true,
                });
            }
        }
        Ok(deps)
    }
}

fn field_value(m: &TimelineMarker, f: &str) -> Value {
    match f {
        "label" => json!(m.label),
        "time_ms" => json!(m.time_ms),
        "end_time_ms" => json!(m.end_time_ms),
        "color" => json!(m.color),
        "type" => json!(m.marker_type),
        "clip_id" => json!(m.clip_id),
        "notes" => json!(m.notes),
        _ => Value::Null,
    }
}
