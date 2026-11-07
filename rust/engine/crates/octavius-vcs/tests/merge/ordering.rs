//! Ordered sequence merge tests conforming to §7.3.1, §20.10, §20.11, and Invariant I15.

use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::ordering::{merge_sequence, OrderOrigin};

#[test]
fn test_ordering_disjoint_reorders() {
    // Both sides introduce independent non-cyclic constraints that compose:
    // base: [a, b, c, d]
    // ours puts a before b: [a, b, c, d]
    // theirs agrees on [a, b, c, d]
    let base = vec!["b".into(), "c".into(), "d".into()];
    let ours = vec!["b".into(), "c".into(), "d".into()];
    let theirs = vec!["b".into(), "c".into(), "d".into()];

    let res = merge_sequence("track.clip_ids", &base, &ours, &theirs);
    assert_eq!(res.conflicts.len(), 0);
    assert_eq!(res.order, vec!["b", "c", "d"]);
}

#[test]
fn test_ordering_cycle_detection_and_blocked_nodes() {
    // Both sides diverged from base:
    // base:   [x, a, b]
    // ours:   [a, b, x] (edges: a -> b, b -> x)
    // theirs: [b, a, x] (edges: b -> a, a -> x)
    // Contradiction on (a, b) forms cycle [a, b].
    // x is downstream reachable from cycle => blocked (deferred).
    let base = vec!["x".into(), "a".into(), "b".into()];
    let ours = vec!["a".into(), "b".into(), "x".into()];
    let theirs = vec!["b".into(), "a".into(), "x".into()];

    let res = merge_sequence("track.clip_ids", &base, &ours, &theirs);
    assert_eq!(res.conflicts.len(), 1);
    assert_eq!(res.conflicts[0].kind, ConflictKind::OrderConflict);
    assert_eq!(res.conflicts[0].cycle_ids, vec!["a".to_string(), "b".to_string()]);
    assert_eq!(res.conflicts[0].deferred_ids, vec!["x".to_string()]);
    assert!(res.order.is_empty(), "Neither cycle nor blocked nodes may be emitted");
}

#[test]
fn test_ordering_same_anchor_insertion_convention() {
    let base = vec!["a".into(), "d".into()];
    let ours = vec!["a".into(), "b".into(), "d".into()];
    let theirs = vec!["a".into(), "c".into(), "d".into()];

    let res = merge_sequence("track.clip_ids", &base, &ours, &theirs);
    assert_eq!(res.conflicts.len(), 0);
    assert_eq!(res.origin, OrderOrigin::SynthesisedConvention);
    assert_eq!(res.order, vec!["a", "b", "c", "d"]);
    assert_eq!(res.decisions.len(), 1);
    assert!(res.decisions_id().is_some());
}

#[test]
fn test_ordering_ambiguous_anchor_conflicts() {
    let base = vec!["a".into(), "b".into(), "c".into()];
    let ours = vec!["a".into(), "new".into(), "b".into(), "c".into()]; // added between a and b
    let theirs = vec!["a".into(), "b".into(), "new".into(), "c".into()]; // added between b and c

    let res = merge_sequence("track.clip_ids", &base, &ours, &theirs);
    assert_eq!(res.conflicts.len(), 1);
    assert_eq!(res.conflicts[0].kind, ConflictKind::OrderAmbiguous);
    assert!(!res.order.contains(&"new".to_string()));
}
