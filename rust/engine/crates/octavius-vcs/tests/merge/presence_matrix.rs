//! Presence matrix test suite conforming to §5.5, §7.4, and Invariant I2.

use std::collections::HashMap;
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::presence::merge_membership;

#[test]
fn test_presence_additions() {
    let base: HashMap<String, String> = HashMap::new();
    let mut ours = HashMap::new();
    let mut theirs = HashMap::new();

    ours.insert("c1".to_string(), "clip1".to_string());
    theirs.insert("c2".to_string(), "clip2".to_string());

    let result = merge_membership(
        &base,
        &ours,
        &theirs,
        "clip",
        |a, b| a == b,
        |_id, _b, o, _t| (o.clone(), Vec::new()),
    );

    assert_eq!(result.conflicts.len(), 0, "Disjoint additions must not conflict");
    assert_eq!(result.entities.get("c1"), Some(&"clip1".to_string()));
    assert_eq!(result.entities.get("c2"), Some(&"clip2".to_string()));
}

#[test]
fn test_presence_deletion_one_sided_untouched() {
    let base: HashMap<String, String> = {
        let mut m = HashMap::new();
        m.insert("c1".to_string(), "clip1".to_string());
        m
    };
    let ours: HashMap<String, String> = HashMap::new(); // deleted in ours
    let mut theirs = HashMap::new();
    theirs.insert("c1".to_string(), "clip1".to_string());

    let result = merge_membership(
        &base,
        &ours,
        &theirs,
        "clip",
        |a, b| a == b,
        |_id, _b, o, _t| (o.clone(), Vec::new()),
    );

    assert_eq!(result.conflicts.len(), 0);
    assert!(!result.entities.contains_key("c1"), "One-sided deletion against untouched must be deleted");
}

#[test]
fn test_presence_both_deleted() {
    let mut base = HashMap::new();
    let ours: HashMap<String, String> = HashMap::new();
    let theirs: HashMap<String, String> = HashMap::new();

    base.insert("c1".to_string(), "clip1".to_string());

    let result = merge_membership(
        &base,
        &ours,
        &theirs,
        "clip",
        |a, b| a == b,
        |_id, _b, o, _t| (o.clone(), Vec::new()),
    );

    assert_eq!(result.conflicts.len(), 0);
    assert!(!result.entities.contains_key("c1"), "Both deleted must cleanly delete");
}

#[test]
fn test_presence_deletion_against_modification_conflicts() {
    let mut base = HashMap::new();
    let ours: HashMap<String, String> = HashMap::new(); // deleted in ours
    let mut theirs = HashMap::new();

    base.insert("c1".to_string(), "original".to_string());
    theirs.insert("c1".to_string(), "modified_by_theirs".to_string());

    let result = merge_membership(
        &base,
        &ours,
        &theirs,
        "clip",
        |a, b| a == b,
        |_id, _b, o, _t| (o.clone(), Vec::new()),
    );

    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(result.conflicts[0].kind, ConflictKind::ModifiedDeleted);
    assert!(!result.entities.contains_key("c1"), "Conflicted entity absent from partial state");
}

#[test]
fn test_presence_identical_modifications_merge_cleanly() {
    let mut base = HashMap::new();
    let mut ours = HashMap::new();
    let mut theirs = HashMap::new();

    base.insert("c1".to_string(), "v1".to_string());
    ours.insert("c1".to_string(), "v2".to_string());
    theirs.insert("c1".to_string(), "v2".to_string());

    let result = merge_membership(
        &base,
        &ours,
        &theirs,
        "clip",
        |a, b| a == b,
        |_id, _b, o, _t| (o.clone(), Vec::new()),
    );

    assert_eq!(result.conflicts.len(), 0);
    assert_eq!(result.entities.get("c1"), Some(&"v2".to_string()));
}
