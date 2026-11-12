//! Conflict representation and deterministic ordering conforming to §9.4 and §C5.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConflictSide {
    Ours,
    Theirs,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ConflictKind {
    ScalarDivergence,
    ModifiedDeleted,
    OrderConflict,
    OrderAmbiguous,
    DanglingReference,
    DuplicateOrderEntry,
    UnsupportedSubsystem,
    TemporalKindMismatch,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MergeConflict {
    pub id: String,
    pub conflict_id: String,
    pub path: String,
    pub entity_type: String,
    pub entity_id: String,
    pub kind: ConflictKind,
    pub side: ConflictSide,
    pub base_value: Option<Value>,
    pub ours_value: Option<Value>,
    pub theirs_value: Option<Value>,
    pub cycle_ids: Vec<String>,
    pub deferred_ids: Vec<String>,
    pub candidates: Vec<String>,
    pub occurrence: u32,
    pub message: String,
}

impl MergeConflict {
    pub fn new(
        path: impl Into<String>,
        entity_type: impl Into<String>,
        entity_id: impl Into<String>,
        kind: ConflictKind,
        side: ConflictSide,
        occurrence: u32,
        message: impl Into<String>,
    ) -> Self {
        let p = path.into();
        let et = entity_type.into();
        let ei = entity_id.into();
        let id = if p.is_empty() {
            format!("{}:{}:{:?}:{}", et, ei, kind, occurrence)
        } else {
            format!("{}:{}:{}:{:?}:{}", et, ei, p, kind, occurrence)
        };
        Self {
            conflict_id: id.clone(),
            id,
            path: p,
            entity_type: et,
            entity_id: ei,
            kind,
            side,
            base_value: None,
            ours_value: None,
            theirs_value: None,
            cycle_ids: Vec::new(),
            deferred_ids: Vec::new(),
            candidates: Vec::new(),
            occurrence,
            message: message.into(),
        }
    }
}

pub fn conflict_subsystem_rank(entity_type: &str) -> u32 {
    match entity_type {
        "project" => 0,
        "sequence" => 1,
        "track" => 2,
        "clip" => 3,
        "effect" => 4,
        "keyframe" => 5,
        "mask" => 6,
        "transition" => 7,
        "audio" => 8,
        "caption" => 9,
        "marker" => 10,
        "asset" => 11,
        _ => 99,
    }
}

pub fn conflict_order_key(a: &MergeConflict, b: &MergeConflict) -> std::cmp::Ordering {
    conflict_subsystem_rank(&a.entity_type)
        .cmp(&conflict_subsystem_rank(&b.entity_type))
        .then_with(|| a.entity_type.cmp(&b.entity_type))
        .then_with(|| a.entity_id.cmp(&b.entity_id))
        .then_with(|| a.path.cmp(&b.path))
        .then_with(|| a.kind.cmp(&b.kind))
        .then_with(|| a.occurrence.cmp(&b.occurrence))
}
