//! Resolution validation tests conforming to §9.5 and Invariant I3.

use std::collections::HashMap;
use octavius_vcs::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};
use octavius_vcs::merge::resolution::{
    validate_resolution_completeness, Resolution, ResolutionError,
};

#[test]
fn test_resolution_completeness_all_resolved() {
    let conflicts = vec![
        MergeConflict::new(
            "clip.name", "clip", "c1", ConflictKind::ScalarDivergence, ConflictSide::Both, 1, "divergence",
        ),
        MergeConflict::new(
            "clip", "clip", "c2", ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1, "deleted",
        ),
    ];

    let mut resolutions = HashMap::new();
    resolutions.insert(conflicts[0].id.clone(), Resolution::KeepOurs);
    resolutions.insert(conflicts[1].id.clone(), Resolution::AcceptDeletion);

    let res = validate_resolution_completeness(&conflicts, &resolutions);
    assert!(res.is_ok(), "All conflicts properly resolved");
}

#[test]
fn test_resolution_completeness_unresolved_fails() {
    let conflicts = vec![
        MergeConflict::new(
            "clip.name", "clip", "c1", ConflictKind::ScalarDivergence, ConflictSide::Both, 1, "divergence",
        ),
        MergeConflict::new(
            "clip", "clip", "c2", ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1, "deleted",
        ),
    ];

    let mut resolutions = HashMap::new();
    resolutions.insert(conflicts[0].id.clone(), Resolution::KeepOurs);
    // c2 left unresolved

    let res = validate_resolution_completeness(&conflicts, &resolutions);
    assert_eq!(
        res,
        Err(ResolutionError::UnresolvedConflict(conflicts[1].id.clone()))
    );
}

#[test]
fn test_resolution_completeness_unknown_resolution_fails() {
    let conflicts = vec![MergeConflict::new(
        "clip.name", "clip", "c1", ConflictKind::ScalarDivergence, ConflictSide::Both, 1, "divergence",
    )];

    let mut resolutions = HashMap::new();
    resolutions.insert(conflicts[0].id.clone(), Resolution::KeepOurs);
    resolutions.insert("non_existent_conflict".to_string(), Resolution::KeepTheirs);

    let res = validate_resolution_completeness(&conflicts, &resolutions);
    assert_eq!(
        res,
        Err(ResolutionError::UnknownConflict("non_existent_conflict".to_string()))
    );
}
