//! Sequence SubsystemAdapter conforming to Appendix B, §4 C3, and §5.4.
//!
//! Owns sequence identity, temporal configuration, canvas, background and
//! the shared rational timebase (Batch 5/D4): id, name, fps, duration,
//! canvas.{width,height}, background.{type,value}, track_ids,
//! timebase.{num,den} (merged atomically with fps), pixel_aspect.{num,den}.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};
use crate::schema::property::{
    CollectionKind, IdentityRule, MergePolicy, PropertySchema, SupportLevel, TemporalKind,
    TemporalSemantics, TimeDomain, Unit, ValueType,
};
use octavius_core::model::{Background, CanvasSize, Project, Sequence, SequenceTimebase};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};

pub static SEQUENCE_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "sequence.id", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::EntityId,
        transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "sequence.name", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "sequence.fps", value_type: ValueType::Number, unit: Unit::Frames,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 1,
    },
    PropertySchema {
        // Batch 5 (D4): temporal semantics aligned with the advisory core
        // schema (which always carried Duration/CommonTimeline) — the
        // authoritative adapter now says the same thing.
        path: "sequence.duration", value_type: ValueType::Number, unit: Unit::Milliseconds,
        temporal: Some(TemporalSemantics {
            kind: TemporalKind::Duration,
            domain: TimeDomain::CommonTimeline,
            unit: Unit::Milliseconds,
        }),
        collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 1,
    },
    // Batch 5 (D4): canvas + background ownership. Both are whole values on
    // the Sequence struct; schema paths are per-component for coverage, and
    // merge/resolve treat each pair atomically. `since_schema` descriptive.
    PropertySchema {
        path: "sequence.canvas.width", value_type: ValueType::Integer, unit: Unit::Pixels,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    PropertySchema {
        path: "sequence.canvas.height", value_type: ValueType::Integer, unit: Unit::Pixels,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    PropertySchema {
        path: "sequence.background.type", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    PropertySchema {
        path: "sequence.background.value", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    PropertySchema {
        path: "sequence.track_ids", value_type: ValueType::Reference, unit: Unit::Unitless,
        temporal: None, collection_kind: Some(CollectionKind::OrderedMembership),
        merge_policy: MergePolicy::OrderedSequence, support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None, transient: false, since_schema: 1,
    },
    PropertySchema {
        path: "sequence.timebase.num", value_type: ValueType::Integer, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    PropertySchema {
        path: "sequence.timebase.den", value_type: ValueType::Integer, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    // D9 (Decision A): pixel aspect is sequence-owned temporal configuration,
    // mirroring the timebase pair. `since_schema` is descriptive (media
    // adapter precedent: nothing gates on it); old payloads without the key
    // leave the candidate untouched on write.
    PropertySchema {
        path: "sequence.pixel_aspect.num", value_type: ValueType::Integer, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    PropertySchema {
        path: "sequence.pixel_aspect.den", value_type: ValueType::Integer, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
];

#[derive(Debug, Default, Clone)]
pub struct SequenceAdapter;

impl SequenceAdapter {
    pub fn new() -> Self { Self }
}

impl SubsystemAdapter for SequenceAdapter {
    /// Sequence writes establish structure before entity-dependent adapters run.
    fn write_order(&self) -> u32 { 0 }

    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::SEQUENCE) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { SEQUENCE_SCHEMA }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut map = BTreeMap::new();
        for (seq_id, seq) in &p.sequences {
            let tb = seq.timebase.as_ref().map(|tb| json!({ "num": tb.num, "den": tb.den }));
            let par = seq
                .pixel_aspect
                .as_ref()
                .map(|pa| json!({ "num": pa.num, "den": pa.den }));
            map.insert(
                seq_id.clone(),
                json!({
                    "id": seq.id, "name": seq.name, "fps": seq.fps, "duration": seq.duration,
                    "track_ids": seq.track_ids, "canvas": { "width": seq.canvas.width, "height": seq.canvas.height },
                    "background": { "type": seq.background.bg_type, "value": seq.background.value },
                    "timebase": tb,
                    "pixel_aspect": par,
                }),
            );
        }
        Ok(SubsystemState::new(self.id(), json!({ "sequences": map }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let mut changes = Vec::new();
        let empty = serde_json::Map::new();
        let b_map = base.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);
        let t_map = target.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);

        for (id, val) in t_map {
            if !b_map.contains_key(id) {
                changes.push(Change {
                    path: "sequence".to_string(), entity_id: Some(id.clone()),
                    kind: ChangeKind::Added, before: None, after: Some(val.clone()),
                });
            }
        }
        for (id, val) in b_map {
            if !t_map.contains_key(id) {
                changes.push(Change {
                    path: "sequence".to_string(), entity_id: Some(id.clone()),
                    kind: ChangeKind::Deleted, before: Some(val.clone()), after: None,
                });
            }
        }
        for (id, b_val) in b_map {
            if let Some(t_val) = t_map.get(id) {
                if b_val != t_val {
                    changes.push(Change {
                        path: "sequence".to_string(), entity_id: Some(id.clone()),
                        kind: ChangeKind::Modified, before: Some(b_val.clone()), after: Some(t_val.clone()),
                    });
                }
            }
        }
        Ok(changes)
    }

    fn merge(
        &self, base: &SubsystemState, ours: &SubsystemState, theirs: &SubsystemState,
    ) -> Result<MergeOutcome, AdapterError> {
        let empty = serde_json::Map::new();
        let b_map = base.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);
        let o_map = ours.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);
        let t_map = theirs.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);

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
                            format!("sequence.{}", id), "sequence", id,
                            ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                            "Concurrent addition of divergent sequence",
                        ));
                        merged.insert(id.clone(), ov.clone());
                    }
                }
                (Some(_), None, None) => {}
                (Some(bv), None, Some(tv)) => {
                    if bv != tv {
                        conflicts.push(MergeConflict::new(
                            format!("sequence.{}", id), "sequence", id,
                            ConflictKind::ModifiedDeleted, ConflictSide::Both, 1,
                            "Sequence deleted in ours while modified in theirs",
                        ));
                    }
                }
                (Some(bv), Some(ov), None) => {
                    if bv != ov {
                        conflicts.push(MergeConflict::new(
                            format!("sequence.{}", id), "sequence", id,
                            ConflictKind::ModifiedDeleted, ConflictSide::Both, 1,
                            "Sequence modified in ours while deleted in theirs",
                        ));
                        merged.insert(id.clone(), ov.clone());
                    }
                }
                (Some(bv), Some(ov), Some(tv)) => {
                    if ov == tv || ov == bv { merged.insert(id.clone(), tv.clone()); }
                    else if tv == bv { merged.insert(id.clone(), ov.clone()); }
                    else {
                        conflicts.push(MergeConflict::new(
                            format!("sequence.{}", id), "sequence", id,
                            ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                            "Concurrent divergent modification of sequence",
                        ));
                        merged.insert(id.clone(), ov.clone());
                    }
                }
                (None, None, None) => {}
            }
        }

        let state = SubsystemState::new(self.id(), json!({ "sequences": merged }), 2);
        if conflicts.is_empty() { Ok(MergeOutcome::Merged(state)) }
        else { Ok(MergeOutcome::Conflicted { state, conflicts }) }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let mut plan = RestorePlan::new(self.id());
        let current = self.read(p)?;
        let empty = serde_json::Map::new();
        let cur = current.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);
        let tgt = s.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);

        for (id, val) in tgt {
            if !cur.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityAdded {
                    entity_type: "sequence".to_string(), entity_id: id.clone(), state: val.clone(),
                });
            } else if cur.get(id) != Some(val) {
                plan.mutations.push(RestoreMutation::FieldChanged {
                    entity_type: "sequence".to_string(), entity_id: id.clone(), field: "all".to_string(),
                    before: cur[id].clone(), after: val.clone(),
                });
            }
        }
        for (id, val) in cur {
            if !tgt.contains_key(id) {
                plan.mutations.push(RestoreMutation::EntityRemoved {
                    entity_type: "sequence".to_string(), entity_id: id.clone(), prior_state: val.clone(),
                });
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        let empty = serde_json::Map::new();
        let seqs_obj = s.payload.get("sequences").and_then(|v| v.as_object()).unwrap_or(&empty);

        // Mutate existing sequences from owned state; absent-from-state ids
        // are deletions; missing-from-candidate ids are created minimally.
        // Batch 5 (D4): canvas + background are owned like timebase/PAR —
        // absent/partial/invalid components in the payload leave the
        // candidate's value untouched (never invented, never half-applied);
        // a complete payload pair applies atomically.
        for (id, val) in seqs_obj {
            let name = val.get("name").and_then(|v| v.as_str()).unwrap_or("Sequence").to_string();
            let fps = val.get("fps").and_then(|v| v.as_f64());
            let duration = val.get("duration").and_then(|v| v.as_f64());
            let track_ids: Option<Vec<String>> = val.get("track_ids").and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect());
            let timebase: Option<Option<SequenceTimebase>> = val.get("timebase").map(|tb| {
                if tb.is_null() { None } else {
                    // Phase 4 D4-lite (designed alongside D1): never invent a
                    // rate from a partial payload. Missing/out-of-range
                    // components mean "no timebase in this payload" (None),
                    // leaving any existing candidate timebase untouched via
                    // the outer Option. Full ownership completion is P2.
                    let num = tb.get("num").and_then(|v| v.as_u64()).and_then(|n| u32::try_from(n).ok());
                    let den = tb.get("den").and_then(|v| v.as_u64()).and_then(|d| u32::try_from(d).ok());
                    match (num, den) {
                        (Some(num), Some(den)) => Some(SequenceTimebase { num, den }),
                        _ => None,
                    }
                }
            });
            // D9: same no-invent rule as timebase — a missing key leaves the
            // candidate untouched; explicit null clears; partial/invalid
            // components mean "no PAR in this payload".
            let pixel_aspect: Option<Option<octavius_core::model::PixelAspect>> =
                val.get("pixel_aspect").map(|pa| {
                    if pa.is_null() {
                        None
                    } else {
                        let num = pa.get("num").and_then(|v| v.as_u64()).and_then(|n| u32::try_from(n).ok());
                        let den = pa.get("den").and_then(|v| v.as_u64()).and_then(|d| u32::try_from(d).ok());
                        match (num, den) {
                            (Some(num), Some(den)) => {
                                Some(octavius_core::model::PixelAspect { num, den })
                            }
                            _ => None,
                        }
                    }
                });

            let canvas: Option<CanvasSize> = val.get("canvas").and_then(|c| {
                let w = c.get("width").and_then(|v| v.as_u64()).and_then(|n| u32::try_from(n).ok());
                let h = c.get("height").and_then(|v| v.as_u64()).and_then(|n| u32::try_from(n).ok());
                match (w, h) {
                    (Some(width), Some(height)) => Some(CanvasSize { width, height }),
                    _ => None,
                }
            });
            let background: Option<Background> = val.get("background").and_then(|b| {
                let bg_type = b.get("type").and_then(|v| v.as_str())?;
                let value = b.get("value").and_then(|v| v.as_str())?;
                Some(Background {
                    bg_type: bg_type.to_string(),
                    value: value.to_string(),
                })
            });

            match candidate.sequences.get_mut(id) {
                Some(seq) => {
                    seq.name = name;
                    if let Some(v) = fps { seq.fps = v; }
                    if let Some(v) = duration { seq.duration = v; }
                    if let Some(v) = canvas { seq.canvas = v; }
                    if let Some(v) = background { seq.background = v; }
                    if let Some(v) = track_ids { seq.track_ids = v; }
                    if let Some(v) = timebase { seq.timebase = v; }
                    if let Some(v) = pixel_aspect { seq.pixel_aspect = v; }
                }
                None => {
                    // Payload pair wins when present; TS-parity defaults
                    // (createEmptyProject) only for genuinely absent pairs:
                    // vertical 1080x1920, color #000000.
                    candidate.sequences.insert(
                        id.clone(),
                        Sequence {
                            id: id.clone(), name, duration: duration.unwrap_or(0.0), fps: fps.unwrap_or(30.0),
                            canvas: canvas.unwrap_or(CanvasSize { width: 1080, height: 1920 }),
                            track_ids: track_ids.unwrap_or_default(),
                            background: background.unwrap_or(Background { bg_type: "color".to_string(), value: "#000000".to_string() }),
                            timebase: timebase.flatten(),
                            pixel_aspect: pixel_aspect.flatten(),
                        },
                    );
                }
            }
        }
        let keep: std::collections::HashSet<&str> = seqs_obj.keys().map(|k| k.as_str()).collect();
        candidate.sequences.retain(|id, _| keep.contains(id.as_str()));
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        Ok(super::sequence_validation::validate_sequences(p))
    }
    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        Ok(Vec::new())
    }
}
