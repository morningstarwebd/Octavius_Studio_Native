//! Typed three-way merge for `Project.global_grading`.
//!
//! Design (Phase 3, Item 11): presence merge, not whole-object fail-closed.
//!   - `enabled` merges as a scalar (`merge_scalar`), like any bool.
//!   - `params` merges with `merge_json_object` at presence granularity:
//!     independent sub-key edits on both branches merge cleanly; divergent
//!     edits at a shared sub-key raise a typed `ScalarDivergence` at
//!     `project.global_grading.params.<key>` (ours kept, publication blocked).
//!     `Value::Null` global vs object params fails closed with the standard
//!     type-divergence conflict (adversarial data must not pass silently).

use super::conflict::MergeConflict;
use super::entity::merge_scalar;
use super::json_object::merge_json_object;
use octavius_core::model::GlobalGradingState;

pub fn merge_global_grading(
    base: &GlobalGradingState,
    ours: &GlobalGradingState,
    theirs: &GlobalGradingState,
    project_id: &str,
    conflicts: &mut Vec<MergeConflict>,
) -> GlobalGradingState {
    let enabled = merge_scalar(
        "project.global_grading.enabled", "project", project_id,
        Some(&base.enabled), &ours.enabled, &theirs.enabled, conflicts);
    let mut params = ours.params.clone();
    merge_json_object(
        "project.global_grading.params",
        "project",
        project_id,
        Some(&base.params),
        &ours.params,
        &theirs.params,
        &mut params,
        conflicts,
    );
    GlobalGradingState { enabled, params }
}
