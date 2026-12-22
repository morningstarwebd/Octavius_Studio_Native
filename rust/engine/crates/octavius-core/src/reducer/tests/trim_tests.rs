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

// ── F-01: split/trim source-time mapping (rate + reverse) ──────────────────

fn sped_clip(
    id: &str,
    display: (f64, f64),
    trim: (f64, f64),
    details: serde_json::Value,
) -> Clip {
    let mut c = trim_clip(id, display, trim);
    c.details = details;
    c
}

fn split_pieces(p: &Project, prefix: &str) -> Vec<Clip> {
    let mut v: Vec<Clip> = p
        .clips
        .values()
        .filter(|c| c.name.starts_with(prefix))
        .cloned()
        .collect();
    v.sort_by(|a, b| a.display.from.partial_cmp(&b.display.from).unwrap());
    v
}

#[test]
fn f01_split_1x_forward_unchanged() {
    let mut p = create_empty_project("t");
    p.clips
        .insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
    assert!(crate::reducer::clips::split_clip(&mut p, "A", 4000.0));
    let pieces = split_pieces(&p, "A");
    assert_eq!(pieces.len(), 2);
    assert_eq!(pieces[0].trim, TimeRange { from: 0.0, to: 4000.0 });
    assert_eq!(pieces[1].trim, TimeRange { from: 4000.0, to: 10000.0 });
}

#[test]
fn f01_split_2x_maps_display_delta_through_rate() {
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip("A", (0.0, 5000.0), (0.0, 10000.0), json!({"playbackRate": 2.0})),
    );
    assert!(crate::reducer::clips::split_clip(&mut p, "A", 2000.0));
    let pieces = split_pieces(&p, "A");
    assert_eq!(pieces[0].trim, TimeRange { from: 0.0, to: 4000.0 });
    assert_eq!(pieces[0].display, TimeRange { from: 0.0, to: 2000.0 });
    assert_eq!(pieces[1].trim, TimeRange { from: 4000.0, to: 10000.0 });
    assert_eq!(pieces[1].display, TimeRange { from: 2000.0, to: 5000.0 });
}

#[test]
fn f01_split_half_speed_maps_display_delta_through_rate() {
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip("A", (0.0, 10000.0), (0.0, 5000.0), json!({"playbackRate": 0.5})),
    );
    assert!(crate::reducer::clips::split_clip(&mut p, "A", 4000.0));
    let pieces = split_pieces(&p, "A");
    assert_eq!(pieces[0].trim, TimeRange { from: 0.0, to: 2000.0 });
    assert_eq!(pieces[1].trim, TimeRange { from: 2000.0, to: 5000.0 });
}

#[test]
fn f01_split_reverse_mirrors_boundary_inside_trim_window() {
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip("A", (0.0, 10000.0), (0.0, 10000.0), json!({"reverse": true})),
    );
    assert!(crate::reducer::clips::split_clip(&mut p, "A", 4000.0));
    let pieces = split_pieces(&p, "A");
    // Display head plays the source tail: first piece keeps [6000,10000],
    // second keeps [0,6000] — both still reversed.
    assert_eq!(pieces[0].trim, TimeRange { from: 6000.0, to: 10000.0 });
    assert_eq!(pieces[0].display, TimeRange { from: 0.0, to: 4000.0 });
    assert_eq!(pieces[1].trim, TimeRange { from: 0.0, to: 6000.0 });
    assert_eq!(pieces[1].display, TimeRange { from: 4000.0, to: 10000.0 });
}

#[test]
fn f01_split_reverse_at_2x_combines_rate_and_mirror() {
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip(
            "A",
            (0.0, 5000.0),
            (0.0, 10000.0),
            json!({"reverse": true, "playbackRate": 2.0}),
        ),
    );
    assert!(crate::reducer::clips::split_clip(&mut p, "A", 2000.0));
    let pieces = split_pieces(&p, "A");
    assert_eq!(pieces[0].trim, TimeRange { from: 6000.0, to: 10000.0 });
    assert_eq!(pieces[1].trim, TimeRange { from: 0.0, to: 6000.0 });
}

#[test]
fn f01_split_at_exact_boundaries_is_declined() {
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip("A", (0.0, 5000.0), (0.0, 10000.0), json!({"playbackRate": 2.0})),
    );
    assert!(!crate::reducer::clips::split_clip(&mut p, "A", 0.0));
    assert!(!crate::reducer::clips::split_clip(&mut p, "A", 5000.0));
    assert!(p.clips.contains_key("A"), "boundary splits leave the clip intact");
}

#[test]
fn f01_trim_right_2x_derives_display_through_rate() {
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip("A", (0.0, 5000.0), (0.0, 10000.0), json!({"playbackRate": 2.0})),
    );
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Right,
        TimeRange {
            from: 0.0,
            to: 6000.0,
        },
        false,
        None,
    );
    assert_eq!(clips["A"].trim, TimeRange { from: 0.0, to: 6000.0 });
    assert_eq!(clips["A"].display, TimeRange { from: 0.0, to: 3000.0 });
}

#[test]
fn f01_trim_left_2x_head_moves_source_in_by_rate_scaled_delta() {
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip("A", (0.0, 5000.0), (0.0, 10000.0), json!({"playbackRate": 2.0})),
    );
    // Head drag +2000ms display → source in +4000 (handler contract: newTrim
    // already carries source times; reducer derives display via rate).
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Left,
        TimeRange {
            from: 4000.0,
            to: 10000.0,
        },
        false,
        None,
    );
    assert_eq!(clips["A"].trim, TimeRange { from: 4000.0, to: 10000.0 });
    assert_eq!(clips["A"].display, TimeRange { from: 2000.0, to: 5000.0 });
}

#[test]
fn f01_trim_reverse_head_and_tail_follow_display_edges() {
    // Head (display-left) drag on a reversed clip moves the SOURCE tail.
    let mut p = create_empty_project("t");
    p.clips.insert(
        "A".into(),
        sped_clip("A", (0.0, 10000.0), (0.0, 10000.0), json!({"reverse": true})),
    );
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Left,
        TimeRange {
            from: 0.0,
            to: 8000.0,
        },
        false,
        None,
    );
    assert_eq!(clips["A"].trim, TimeRange { from: 0.0, to: 8000.0 });
    assert_eq!(clips["A"].display, TimeRange { from: 2000.0, to: 10000.0 });

    // Tail (display-right) drag on reversed moves the SOURCE head.
    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Right,
        TimeRange {
            from: 2000.0,
            to: 10000.0,
        },
        false,
        None,
    );
    assert_eq!(clips["A"].trim, TimeRange { from: 2000.0, to: 10000.0 });
    assert_eq!(clips["A"].display, TimeRange { from: 0.0, to: 8000.0 });
}

#[test]
fn f01_trim_linked_partner_uses_its_own_rate() {
    let mut p = create_empty_project("t");
    let mut v = sped_clip("V", (0.0, 5000.0), (0.0, 10000.0), json!({"playbackRate": 2.0}));
    v.link_group_id = Some("g1".into());
    let mut a = sped_clip("A", (0.0, 5000.0), (0.0, 10000.0), json!({"playbackRate": 2.0}));
    a.link_group_id = Some("g1".into());
    p.clips.insert("V".into(), v);
    p.clips.insert("A".into(), a);
    let (clips, _, _) = compute_trim_edge(
        &p,
        "V",
        TrimEdge::Right,
        TimeRange {
            from: 0.0,
            to: 6000.0,
        },
        false,
        None,
    );
    assert_eq!(clips["V"].display.to, 3000.0);
    assert_eq!(clips["A"].trim.to, 6000.0, "partner source follows at its own rate");
    assert_eq!(clips["A"].display.to, 3000.0, "partner display stays in sync");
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

#[test]
fn d03_ripple_trim_declines_when_downstream_clip_sits_on_locked_track() {
    let mut p = create_empty_project("t");
    let t2 = Track {
        id: "t2".into(),
        name: "Locked".into(),
        track_type: TrackType::Video,
        group: TrackGroup::Video,
        order: 1,
        muted: false,
        hidden: false,
        locked: true,
        solo: false,
        clip_ids: vec!["B".into()],
        applied_effects: vec![],
        paired_track_id: None,
        format: None,
    };
    p.tracks.insert("t2".into(), t2);
    p.clips.insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
    let mut b = trim_clip("B", (10000.0, 20000.0), (0.0, 10000.0));
    b.track_id = "t2".into();
    p.clips.insert("B".into(), b);

    let (clips, _, _) = compute_trim_edge(
        &p,
        "A",
        TrimEdge::Right,
        TimeRange { from: 0.0, to: 12000.0 },
        true,
        None,
    );
    assert!(clips.is_empty(), "D-03: ripple trim touching a locked track must decline");
}

#[test]
fn tl_n01_delete_unknown_clip_declines() {
    let mut p = create_empty_project("t");
    assert!(!reduce(&mut p, delete_clips(vec!["does-not-exist".into()])));
}

#[test]
fn tl_n02_move_clip_onto_locked_destination_track_declines() {
    let mut p = create_empty_project("t");
    p.tracks.insert(
        "t2".into(),
        Track {
            id: "t2".into(),
            name: "Locked".into(),
            track_type: TrackType::Video,
            group: TrackGroup::Video,
            order: 1,
            muted: false,
            hidden: false,
            locked: true,
            solo: false,
            clip_ids: vec![],
            applied_effects: vec![],
            paired_track_id: None,
            format: None,
        },
    );
    p.clips.insert("A".into(), trim_clip("A", (0.0, 5000.0), (0.0, 5000.0)));
    assert!(!reduce(&mut p, crate::commands::move_clip("A", 1000.0, Some("t2".into()))));
}
