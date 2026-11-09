//! Typed three-way merge for `Project.captions`.
//!
//! Thin wrapper over `merge_keyed_map` (presence matrix identical to
//! `project.effects` / `project.transitions`): keys are caption ids; values
//! are opaque records. Same-key adds conflict; independent adds merge;
//! delete-vs-modify keeps the modifier.

use std::collections::HashMap;

use super::conflict::MergeConflict;
use super::json_object::merge_keyed_map;

pub fn merge_captions(
    base: &HashMap<String, serde_json::Value>,
    ours: &HashMap<String, serde_json::Value>,
    theirs: &HashMap<String, serde_json::Value>,
    project_id: &str,
    conflicts: &mut Vec<MergeConflict>,
) -> HashMap<String, serde_json::Value> {
    merge_keyed_map("project.captions", project_id, base, ours, theirs, conflicts)
}
