#![allow(non_snake_case)]

use super::super::*;
use super::helpers::trim_clip;
use super::helpers::*;
use crate::commands::*;
use crate::model::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[test]
fn trim_edge_soft_recovery_clamps_to_insertion_bounds() {
    let mut p = create_empty_project("t");
    let mut a = trim_clip("A", (0.0, 30000.0), (10000.0, 40000.0));
    a.insertion_in = Some(10000.0);
    a.insertion_out = Some(40000.0);
    p.clips.insert("A".into(), a);
    let (clips, transitions, removed) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Right,
        TimeRange {
            from: 10000.0,
            to: 60000.0,
        },
        false,
        Some(TrimRecovery::Soft),
    );
    assert!(transitions.is_empty());
    assert!(removed.is_empty());
    assert_eq!(clips["A"].trim.to, 40000.0);
    assert_eq!(clips["A"].display.to, 30000.0);
}

#[test]
fn trim_edge_full_recovery_reaches_master_source() {
    let mut p = create_empty_project("t");
    let mut a = trim_clip("A", (0.0, 30000.0), (10000.0, 40000.0));
    a.insertion_in = Some(10000.0);
    a.insertion_out = Some(40000.0);
    p.clips.insert("A".into(), a);
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Right,
        TimeRange {
            from: 10000.0,
            to: 60000.0,
        },
        false,
        Some(TrimRecovery::Full),
    );
    assert_eq!(clips["A"].trim.to, 60000.0);
    assert_eq!(clips["A"].display.to, 50000.0);
}

#[test]
fn trim_edge_left_ripple_moves_head_and_keeps_downstream_anchored() {
    let mut p = create_empty_project("t");
    p.clips
        .insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
    p.clips.insert(
        "B".into(),
        trim_clip("B", (10000.0, 20000.0), (0.0, 10000.0)),
    );
    let mut cap = trim_clip("Cap", (10000.0, 15000.0), (0.0, 5000.0));
    cap.clip_type = ClipType::Caption;
    p.clips.insert("Cap".into(), cap);
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Left,
        TimeRange {
            from: 2000.0,
            to: 10000.0,
        },
        true,
        None,
    );
    assert_eq!(clips["A"].display.from, 2000.0);
    assert_eq!(clips["A"].display.to, 10000.0);
    assert!(!clips.contains_key("B"));
    assert!(!clips.contains_key("Cap"));
}

#[test]
fn trim_edge_right_ripple_shifts_all_downstream_clips_across_tracks() {
    let mut p = create_empty_project("t");
    p.clips
        .insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
    p.clips.insert(
        "B".into(),
        trim_clip("B", (10000.0, 20000.0), (0.0, 10000.0)),
    );
    let mut cap = trim_clip("Cap", (10000.0, 15000.0), (0.0, 5000.0));
    cap.clip_type = ClipType::Caption;
    p.clips.insert("Cap".into(), cap);
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Right,
        TimeRange {
            from: 0.0,
            to: 12000.0,
        },
        true,
        None,
    );
    assert_eq!(clips["A"].display.to, 12000.0);
    assert_eq!(clips["B"].display.from, 12000.0);
    assert_eq!(clips["B"].display.to, 22000.0);
    assert_eq!(clips["Cap"].display.from, 12000.0);
    assert_eq!(clips["Cap"].display.to, 17000.0);
}

#[test]
fn trim_edge_syncs_linked_audio_to_same_source_delta() {
    let mut p = create_empty_project("t");
    let mut v = trim_clip("V", (0.0, 10000.0), (0.0, 10000.0));
    v.link_group_id = Some("g1".into());
    let mut a = trim_clip("A", (0.0, 10000.0), (0.0, 10000.0));
    a.link_group_id = Some("g1".into());
    p.clips.insert("V".into(), v);
    p.clips.insert("A".into(), a);
    let (clips, _, _) = compute_trim_edge(
        &p,
        "V",
        TrimEdge::Right,
        TimeRange {
            from: 0.0,
            to: 8000.0,
        },
        false,
        None,
    );
    assert_eq!(clips["V"].trim.to, 8000.0);
    assert_eq!(clips["A"].trim.to, 8000.0);
    assert_eq!(clips["A"].display.to, 8000.0);
}

/// D20: a linked pair must trim together on the HEAD edge too. The companion
/// adjustment used the tail delta, which is zero for a head trim - so the
/// linked audio silently stayed put.
#[test]
fn trim_edge_syncs_linked_audio_on_head_trim() {
    let mut p = create_empty_project("t");
    let mut v = trim_clip("V", (0.0, 10000.0), (0.0, 10000.0));
    v.link_group_id = Some("g1".into());
    let mut a = trim_clip("A", (0.0, 10000.0), (0.0, 10000.0));
    a.link_group_id = Some("g1".into());
    p.clips.insert("V".into(), v);
    p.clips.insert("A".into(), a);
    let (clips, _, _) = compute_trim_edge(
        &p,
        "V",
        TrimEdge::Left,
        TimeRange {
            from: 2000.0,
            to: 10000.0,
        },
        false,
        None,
    );
    assert_eq!(clips["V"].trim.from, 2000.0);
    assert_eq!(clips["V"].display.from, 2000.0);
    assert_eq!(clips["A"].trim.from, 2000.0, "linked audio head must follow");
    assert_eq!(clips["A"].display.from, 2000.0);
    assert_eq!(clips["A"].display.to, 10000.0);
}

#[test]
fn trim_edge_shrinks_touching_transition_but_never_grows_it() {
    let mut p = create_empty_project("t");
    p.clips
        .insert("A".into(), trim_clip("A", (0.0, 500.0), (0.0, 12000.0)));
    p.clips
        .insert("B".into(), trim_clip("B", (500.0, 10500.0), (0.0, 10000.0)));
    p.transitions.insert(
        "T1".into(),
        crate::model::Transition {
            id: "T1".into(),
            kind: "fade".into(),
            outgoing_clip_id: "A".into(),
            incoming_clip_id: Some("B".into()),
            placement: crate::model::TransitionPlacement::Between,
            duration_ms: 2000.0,
            alignment: crate::model::TransitionAlignment::Center,
            easing: crate::model::TransitionEasing::Linear,
            params: HashMap::new(),
            reverse: false,
            handles: crate::model::TransitionHandles::default(),
        },
    );
    let (_, transitions, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Right,
        TimeRange {
            from: 0.0,
            to: 500.0,
        },
        false,
        None,
    );
    assert_eq!(transitions["T1"].duration_ms, 1000.0);
}

#[test]
fn trim_edge_left_reveal_never_produces_negative_display() {
    let mut p = create_empty_project("t");
    p.clips
        .insert("A".into(), trim_clip("A", (0.0, 3000.0), (0.0, 12000.0)));
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Left,
        TimeRange {
            from: -5000.0,
            to: 12000.0,
        },
        false,
        Some(TrimRecovery::Full),
    );
    assert!(clips["A"].display.from >= 0.0);
    assert!(clips["A"].display.to > clips["A"].display.from);
}
