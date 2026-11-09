//! Typed three-way merge for `Project.transitions` (keyed map, EntityId).
//!
//! Delegates to `json_object::merge_keyed_map` on a serialized value map then
//! parses the outcome back to `Transition`. Same-key adds conflict; independent
//! adds merge cleanly; delete-vs-modify keeps the modifier. Values that fail to
//! deserialize raise a typed `ScalarDivergence` conflict — nothing is dropped
//! silently (F-5).

use octavius_core::model::Transition;
use std::collections::HashMap;

use super::conflict::MergeConflict;
use super::json_object::merge_keyed_map;

pub fn merge_transitions(
    base: &HashMap<String, Transition>,
    ours: &HashMap<String, Transition>,
    theirs: &HashMap<String, Transition>,
    project_id: &str,
    conflicts: &mut Vec<MergeConflict>,
) -> HashMap<String, Transition> {
    let to_value = |m: &HashMap<String, Transition>| {
        m.iter()
            .map(|(k, v)| (k.clone(), serde_json::to_value(v).unwrap_or(serde_json::Value::Null)))
            .collect::<HashMap<_, _>>()
    };
    let (b, o, t) = (to_value(base), to_value(ours), to_value(theirs));
    let merged = merge_keyed_map("project.transitions", project_id, &b, &o, &t, conflicts);
    merged
        .into_iter()
        .filter_map(|(k, v)| match serde_json::from_value::<Transition>(v.clone()) {
            Ok(t) => Some((k, t)),
            Err(e) => {
                // F-5: never silently drop a merged value. A value that
                // fails to deserialize is a typed conflict; the candidate is
                // rejected instead of being published with the key missing.
                conflicts.push(MergeConflict::new(
                    &format!("project.transitions.{}", k), "project", project_id,
                    crate::merge::conflict::ConflictKind::ScalarDivergence,
                    crate::merge::conflict::ConflictSide::Both, 1,
                    format!("merged transition '{}' failed to deserialize ({}); publication must be rejected", k, e)));
                None
            }
        })
        .collect()
}
