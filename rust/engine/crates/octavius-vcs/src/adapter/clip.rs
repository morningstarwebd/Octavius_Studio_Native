//! Clip SubsystemAdapter conforming to Appendix B, §5, §7, and §8.
//!
//! Owns clip identity, core properties, temporal boundaries, and derived track reference:
//! `clip.id`, `clip.name`, `clip.track_id`, `clip.asset_id`,
//! `clip.display.from`, `clip.display.to`, `clip.source.from`, `clip.source.to`, `clip.type`.
//!
//! # Architectural Invariant (§7.5, §8.2)
//! `Clip.track_id` is a derived, validated projection conforming to authoritative `Track.clip_ids`.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, DependencyKind, MergeOutcome, RestoreMutation, RestorePlan,
    SubsystemId, SubsystemState, Violation, ViolationSeverity,
};
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};
use crate::schema::property::{
    IdentityRule, MergePolicy, PropertySchema, SupportLevel, TemporalKind, TemporalSemantics,
    TimeDomain, Unit, ValueType,
};
use octavius_core::model::{Clip, ClipType, Project, TimeRange, Transform};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

pub static CLIP_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "clip.id", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::EntityId,
        transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.name", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.track_id", value_type: ValueType::Reference, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Reference,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.asset_id", value_type: ValueType::Reference, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Reference,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.display.from", value_type: ValueType::Number, unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Position, domain: TimeDomain::CommonTimeline, unit: Unit::Milliseconds }),
        collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None, transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.display.to", value_type: ValueType::Number, unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Position, domain: TimeDomain::CommonTimeline, unit: Unit::Milliseconds }),
        collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None, transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.source.from", value_type: ValueType::Number, unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Position, domain: TimeDomain::SourceMedia, unit: Unit::Milliseconds }),
        collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None, transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.source.to", value_type: ValueType::Number, unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics { kind: TemporalKind::Position, domain: TimeDomain::SourceMedia, unit: Unit::Milliseconds }),
        collection_kind: None, merge_policy: MergePolicy::Scalar, support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None, transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "clip.type", value_type: ValueType::Enum, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 1,
    },
];

#[derive(Debug, Default, Clone)]
pub struct ClipAdapter;

impl ClipAdapter {
    pub fn new() -> Self { Self }
}

impl SubsystemAdapter for ClipAdapter {
    /// ClipAdapter materializes clip entities; dependent adapters declare a higher write_order.
    fn write_order(&self) -> u32 { 0 }

    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::CLIP) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { CLIP_SCHEMA }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut map = BTreeMap::new();
        for (clip_id, clip) in &p.clips {
            map.insert(
                clip_id.clone(),
                json!({
                    "id": clip.id, "name": clip.name, "track_id": clip.track_id,
                    "asset_id": clip.asset_id, "clip_type": clip.clip_type,
                    "display": { "from": clip.display.from, "to": clip.display.to },
                    "trim": { "from": clip.trim.from, "to": clip.trim.to },
                    "details": clip.details,
                }),
            );
        }
        Ok(SubsystemState::new(self.id(), json!({ "clips": map }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let mut changes = Vec::new();
        let empty = serde_json::Map::new();
        let b_map = base.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);
        let t_map = target.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);

        for (id, val) in t_map {
            if !b_map.contains_key(id) {
                changes.push(Change { path: "clip".to_string(), entity_id: Some(id.clone()), kind: ChangeKind::Added, before: None, after: Some(val.clone()) });
            }
        }
        for (id, val) in b_map {
            if !t_map.contains_key(id) {
                changes.push(Change { path: "clip".to_string(), entity_id: Some(id.clone()), kind: ChangeKind::Deleted, before: Some(val.clone()), after: None });
            }
        }
        for (id, b_val) in b_map {
            if let Some(t_val) = t_map.get(id) {
                if b_val != t_val {
                    changes.push(Change { path: "clip".to_string(), entity_id: Some(id.clone()), kind: ChangeKind::Modified, before: Some(b_val.clone()), after: Some(t_val.clone()) });
                }
            }
        }
        Ok(changes)
    }

    fn merge(
        &self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState,
    ) -> Result<MergeOutcome, AdapterError> {
        let empty = serde_json::Map::new();
        let b_map = base.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);
        let o_map = ours.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);
        let t_map = theirs.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);

        let mut all_ids = HashSet::new();
        all_ids.extend(b_map.keys());
        all_ids.extend(o_map.keys());
        all_ids.extend(t_map.keys());

        let mut merged = serde_json::Map::new();
        let mut conflicts = Vec::new();

        for id in all_ids {
            let (b, o, t) = (b_map.get(id), o_map.get(id), t_map.get(id));
            match (b, o, t) {
                (None, Some(ov), None) => { merged.insert(id.clone(), ov.clone()); }
                (None, None, Some(tv)) => { merged.insert(id.clone(), tv.clone()); }
                (None, Some(ov), Some(tv)) => {
                    if ov == tv { merged.insert(id.clone(), ov.clone()); }
                    else {
                        conflicts.push(MergeConflict::new(
                            format!("clip.{}", id), "clip", id,
                            ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                            "Concurrent addition of divergent clip",
                        ));
                        merged.insert(id.clone(), ov.clone());
                    }
                }
                (Some(_), None, None) => {}
                (Some(bv), None, Some(tv)) => {
                    if bv != tv {
                        conflicts.push(MergeConflict::new(
                            format!("clip.{}", id), "clip", id,
                            ConflictKind::ModifiedDeleted, ConflictSide::Both, 1,
                            "Clip deleted in ours while modified in theirs",
                        ));
                    }
                }
                (Some(bv), Some(ov), None) => {
                    if bv != ov {
                        conflicts.push(MergeConflict::new(
                            format!("clip.{}", id), "clip", id,
                            ConflictKind::ModifiedDeleted, ConflictSide::Both, 1,
                            "Clip modified in ours while deleted in theirs",
                        ));
                        merged.insert(id.clone(), ov.clone());
                    }
                }
                (Some(bv), Some(ov), Some(tv)) => {
                    let mut clip_merged = ov.clone();
                    for prop in &["name", "track_id", "asset_id", "display", "trim"] {
                        let bp = bv.get(*prop);
                        let op = ov.get(*prop);
                        let tp = tv.get(*prop);
                        if op == tp || op == bp {
                            if let Some(tp_val) = tp { clip_merged[*prop] = tp_val.clone(); }
                        } else if tp == bp {
                            if let Some(op_val) = op { clip_merged[*prop] = op_val.clone(); }
                        } else {
                            let kind = if *prop == "track_id" {
                                ConflictKind::DanglingReference
                            } else {
                                ConflictKind::ScalarDivergence
                            };
                            conflicts.push(MergeConflict::new(
                                format!("clip.{}.{}", id, prop), "clip", id,
                                kind, ConflictSide::Both, 1,
                                format!("Divergent clip property '{}'", prop),
                            ));
                        }
                    }
                    merged.insert(id.clone(), clip_merged);
                }
                (None, None, None) => {}
            }
        }

        let state = SubsystemState::new(self.id(), json!({ "clips": merged }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) }
        else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let mut plan = RestorePlan::new(self.id());
        let current = self.read(p)?;
        let empty = serde_json::Map::new();
        let cur = current.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);
        let tgt = s.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);

        for (id, val) in tgt {
            if !cur.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityAdded { entity_type: "clip".to_string(), entity_id: id.clone(), state: val.clone() });
            } else if cur.get(id) != Some(val) {
                plan.mutations.push(RestoreMutation::FieldChanged { entity_type: "clip".to_string(), entity_id: id.clone(), field: "all".to_string(), before: cur[id].clone(), after: val.clone() });
            }
        }
        for (id, val) in cur {
            if !tgt.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: "clip".to_string(), entity_id: id.clone(), prior_state: val.clone() });
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        let empty = serde_json::Map::new();
        let clips_obj = s.payload.get("clips").and_then(|v| v.as_object()).unwrap_or(&empty);

        // Entities absent from the state are deletions — the state emitted by
        // read() is the complete clip collection. Everything else mutates the
        // candidate entity in place, applying ONLY the owned fields; un-owned
        // persistent data (clip_type, transform, effects, metadata, ...) is
        // never rebuilt from defaults.
        for (id, val) in clips_obj {
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("Clip").to_string();
            let track_id = val.get("track_id").and_then(|v| v.as_str()).map(|s| s.to_string());
            let asset_id = val.get("asset_id").map(|v| v.as_str().map(|s| s.to_string()));
            let d_from = val.get("display").and_then(|d| d.get("from")).and_then(|v| v.as_f64());
            let d_to = val.get("display").and_then(|d| d.get("to")).and_then(|v| v.as_f64());
            let t_from = val.get("trim").and_then(|d| d.get("from")).and_then(|v| v.as_f64());
            let t_to = val.get("trim").and_then(|d| d.get("to")).and_then(|v| v.as_f64());
            let details = val.get("details").cloned();

            match candidate.clips.get_mut(id) {
                Some(clip) => {
                    clip.name = name;
                    if let Some(tid) = track_id { clip.track_id = tid; }
                    match asset_id {
                        Some(Some(a)) => clip.asset_id = Some(a),
                        Some(None) => clip.asset_id = None,
                        None => {}
                    }
                    if let Some(v) = d_from { clip.display.from = v; }
                    if let Some(v) = d_to { clip.display.to = v; }
                    if let Some(v) = t_from { clip.trim.from = v; }
                    if let Some(v) = t_to { clip.trim.to = v; }
                    if let Some(obj) = details {
                        if obj.is_object() { clip.details = obj; }
                    }
                }
                None => {
                    let clip_type = val.get("clip_type")
                        .and_then(|v| serde_json::from_value::<ClipType>(v.clone()).ok())
                        .unwrap_or(ClipType::Video);
                    candidate.clips.insert(
                        id.clone(),
                        Clip {
                            id: id.clone(), clip_type, track_id: track_id.unwrap_or_default(), asset_id: asset_id.flatten(), name,
                            display: TimeRange {
                                from: d_from.unwrap_or(0.0), to: d_to.unwrap_or(1000.0),
                            },
                            trim: TimeRange {
                                from: t_from.unwrap_or(0.0), to: t_to.unwrap_or(1000.0),
                            },
                            transform: Transform::default(), details: details.unwrap_or_else(|| json!({})), applied_effects: Vec::new(),
                            effect_ids: Vec::new(), keyframe_ids: Vec::new(), metadata: None, link_group_id: None,
                            is_rotoscope_subject: false, rotoscope_source_track_id: None, rotoscope_matte_set_id: None,
                            rotoscope_matte_version: None, rotoscope_matte_quality: None, label: None,
                            is_merged: false, merged_clip_data: None, source_fps: None, source_duration: None,
                            insertion_in: None, insertion_out: None,
                        },
                    );
                }
            }
        }
        let keep: std::collections::HashSet<&str> = clips_obj.keys().map(|k| k.as_str()).collect();
        candidate.clips.retain(|id, _| keep.contains(id.as_str()));
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (id, clip) in &p.clips {
            if clip.display.from > clip.display.to {
                violations.push(Violation {
                    code: "NEGATIVE_CLIP_DURATION".to_string(),
                    path: format!("clip.{}.display", id),
                    message: format!("Clip '{}' has display.from ({}) > display.to ({})", id, clip.display.from, clip.display.to),
                    severity: ViolationSeverity::Fatal,
                });
            }
            if !p.tracks.is_empty() && !p.tracks.contains_key(&clip.track_id) {
                violations.push(Violation {
                    code: "ORPHANED_CLIP".to_string(),
                    path: format!("clip.{}.track_id", id),
                    message: format!("Clip '{}' references non-existent track '{}'", id, clip.track_id),
                    severity: ViolationSeverity::Fatal,
                });
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        let mut deps = Vec::new();
        for (_, clip) in &p.clips {
            if let Some(asset_id) = &clip.asset_id {
                deps.push(Dependency {
                    id: asset_id.clone(),
                    kind: DependencyKind::MediaAsset,
                    path_or_uri: format!("assets/{}", asset_id),
                    required: true,
                });
            }
        }
        Ok(deps)
    }
}
