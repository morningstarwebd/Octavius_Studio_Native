//! Relationship-preserving transition and keyframe retargeting for atomic
//! structural edits: SPLIT / MERGE / UNMERGE / CLEAR_ALL / DELETE_CLIP /
//! REMOVE_TRACK / overwrite_clip.
//!
//! Contract (user decision 2026-11-09): a transition survives when its
//! semantic boundaries still exist; its endpoint is re-pointed at the
//! replacement clip(s). A transition is deleted only when an endpoint's
//! boundary genuinely disappeared. An ambiguous mapping must reject the
//! candidate operation instead of guessing.

use super::super::*;
use super::helpers::{clip, track};
use crate::commands::EditorCommand;
use crate::model::{create_empty_project, Project, TransitionPlacement, TransitionHandles, TransitionAlignment, TransitionEasing};
use serde_json::json;
use std::collections::HashMap;

fn project_with_clips(clips: &[(&str, f64, f64)]) -> Project {
    let mut p = create_empty_project("retarget_test");
    let t1 = track("t1", 0);
    p.tracks.insert("t1".to_string(), t1);
    p.tracks.get_mut("t1").unwrap().clip_ids = clips.iter().map(|(id, _, _)| id.to_string()).collect();
    for (id, from, to) in clips {
        let c = clip(id, *from, *to);
        p.clips.insert(id.to_string(), c);
    }
    p
}

fn transition(id: &str, placement: TransitionPlacement, outgoing: &str, incoming: Option<&str>) -> crate::model::Transition {
    crate::model::Transition {
        id: id.to_string(),
        kind: "crossfade".to_string(),
        outgoing_clip_id: outgoing.to_string(),
        incoming_clip_id: incoming.map(str::to_string),
        placement,
        duration_ms: 250.0,
        alignment: TransitionAlignment::Center,
        easing: TransitionEasing::EaseInOut,
        params: HashMap::new(),
        reverse: false,
        handles: TransitionHandles { left_available_ms: 9_999.0, right_available_ms: 9_999.0, warning: false },
    }
}

fn with_transition(p: &mut Project, t: crate::model::Transition) { p.transitions.insert(t.id.clone(), t); }

fn kf_bag(kfs: &[(f64, f64)]) -> serde_json::Value {
    json!({
        "transform.opacity": {
            "property": "transform.opacity",
            "keyframes": kfs.iter().map(|(t, v)| json!({"time": t, "value": v, "interpolation": "linear"})).collect::<Vec<_>>()
        }
    })
}

// ---------- SPLIT ----------

#[test]
fn test_split_clip_retargets_transition_endpoints_to_surviving_halves() {
    // Clip c [0, 4000); split at 1500 -> L [0,1500) R [1500,4000)
    let mut p = project_with_clips(&[("c", 0.0, 4000.0), ("d", 4000.0, 7000.0)]);
    with_transition(&mut p, transition("t-in", TransitionPlacement::In, "c", None));      // entrance -> L
    with_transition(&mut p, transition("t-out", TransitionPlacement::Out, "c", None));    // exit     -> R
    with_transition(&mut p, transition("t-cd", TransitionPlacement::Between, "c", Some("d"))); // outgoing exit -> R
    with_transition(&mut p, transition("t-dc", TransitionPlacement::Between, "d", Some("c"))); // incoming entrance -> L
    with_transition(&mut p, transition("t-c2d", TransitionPlacement::Between, "c", Some("d")));

    let ok = reduce(&mut p, EditorCommand::SplitClip { clipId: "c".into(), splitTimeMs: 1500.0, temporaryIds: None });
    assert!(ok);
    assert!(!p.clips.contains_key("c"));

    let l = p.clips.keys().find(|id| id.starts_with(|_: char| true) && p.clips[*id].display.from == 0.0).cloned().unwrap();
    let r = p.clips.keys().find(|id| p.clips[*id].display.from == 1500.0).cloned().unwrap();

    let assert_props = |t: &crate::model::Transition| {
        assert_eq!(t.kind, "crossfade");
        assert_eq!(t.duration_ms, 250.0);
        assert_eq!(t.easing, TransitionEasing::EaseInOut);
        assert_eq!(t.handles.left_available_ms, 9_999.0);
    };
    let t_in = &p.transitions["t-in"];
    assert_eq!(t_in.outgoing_clip_id, l, "IN transition must follow the entrance (left) half");
    assert_props(t_in);
    assert_eq!(p.transitions["t-out"].outgoing_clip_id, r, "OUT transition must follow the exit (right) half");
    assert_eq!(p.transitions["t-cd"].outgoing_clip_id, r, "BETWEEN outgoing must follow the exit half");
    assert_eq!(p.transitions["t-dc"].incoming_clip_id.as_deref(), Some(l.as_str()), "BETWEEN incoming must follow the entrance half");
    assert!(p.clips.contains_key("d"), "unrelated clip untouched");
}

#[test]
fn test_split_clip_preserves_unrelated_transitions_identity() {
    let mut p = project_with_clips(&[("c", 0.0, 4000.0), ("d", 4000.0, 7000.0)]);
    with_transition(&mut p, transition("t", TransitionPlacement::Between, "d", Some("c")));
    let before = p.transitions["t"].clone();
    let ok = reduce(&mut p, EditorCommand::SplitClip { clipId: "c".into(), splitTimeMs: 1000.0, temporaryIds: None });
    assert!(ok);
    assert_ne!(p.transitions["t"].incoming_clip_id.as_deref(), Some("c"));
    assert_eq!(p.transitions["t"].id, "t", "transition identity preserved");
    assert_eq!(p.transitions["t"].kind, before.kind);
}

// ---------- MERGE ----------

#[test]
fn test_merge_clips_retargets_surviving_boundaries_and_deletes_lost_ones() {
    // A [0,2000), B [2000,4000) merge into M [0,4000).
    let mut p = project_with_clips(&[("c", 0.0, 2000.0), ("d", 2000.0, 4000.0)]);
    with_transition(&mut p, transition("t-in-a", TransitionPlacement::In, "c", None));       // -> M
    with_transition(&mut p, transition("t-out-a", TransitionPlacement::Out, "c", None));     // lost -> delete
    with_transition(&mut p, transition("t-in-b", TransitionPlacement::In, "d", None));       // lost -> delete
    with_transition(&mut p, transition("t-out-b", TransitionPlacement::Out, "d", None));     // -> M
    with_transition(&mut p, transition("t-between", TransitionPlacement::Between, "c", Some("d"))); // cut lost -> delete
    with_transition(&mut p, transition("t-in-x", TransitionPlacement::Between, "x", Some("c"))); // incoming A -> M
    with_transition(&mut p, transition("t-out-x", TransitionPlacement::Between, "d", Some("x"))); // outgoing B -> M

    let ok = reduce(&mut p, EditorCommand::MergeClips { clipIds: vec!["c".into(), "d".into()] });
    assert!(ok);
    assert!(!p.clips.contains_key("c") && !p.clips.contains_key("d"));
    let merged = p.clips.values().find(|c| c.is_merged).expect("merged clip must exist");
    let mid = merged.id.clone();

    assert_eq!(p.transitions["t-in-a"].outgoing_clip_id, mid);
    assert!(!p.transitions.contains_key("t-out-a"), "a transition anchored to a lost boundary must be deleted");
    assert!(!p.transitions.contains_key("t-in-b"));
    assert_eq!(p.transitions["t-out-b"].outgoing_clip_id, mid);
    assert!(!p.transitions.contains_key("t-between"), "the cut joined both endpoints; the transition must be deleted");
    assert_eq!(p.transitions["t-in-x"].incoming_clip_id.as_deref(), Some(mid.as_str()));
    assert_eq!(p.transitions["t-out-x"].outgoing_clip_id, mid);
    assert_eq!(p.transitions["t-in-a"].id, "t-in-a", "surviving transitions keep identity");
}

#[test]
fn test_merge_clips_merges_keyframe_bags_with_time_shift() {
    let mut p = project_with_clips(&[("c", 0.0, 2000.0), ("d", 2000.0, 4000.0)]);
    p.keyframes_by_clip.insert("c".into(), kf_bag(&[(100.0, 1.0), (800.0, 0.5)]));
    p.keyframes_by_clip.insert("d".into(), kf_bag(&[(50.0, 0.75), (1000.0, 0.0)]));
    let ok = reduce(&mut p, EditorCommand::MergeClips { clipIds: vec!["c".into(), "d".into()] });
    assert!(ok);
    let mid = p.clips.values().find(|c| c.is_merged).unwrap().id.clone();
    let bag = &p.keyframes_by_clip[&mid];
    let kfs = bag["transform.opacity"]["keyframes"].as_array().unwrap();
    let times: Vec<f64> = kfs.iter().map(|k| k["time"].as_f64().unwrap()).collect();
    assert_eq!(times, vec![100.0, 800.0, 2050.0, 3000.0], "second half's times must shift by the first half's span (2000ms), sorted");
    assert!(!p.keyframes_by_clip.contains_key("c") && !p.keyframes_by_clip.contains_key("d"));
}

// ---------- MERGE -> UNMERGE round trip ----------

#[test]
fn test_unmerge_restores_children_retargets_transitions_and_splits_keyframes() {
    let mut p = project_with_clips(&[("c", 0.0, 2000.0), ("d", 2000.0, 4000.0)]);
    p.keyframes_by_clip.insert("c".into(), kf_bag(&[(100.0, 1.0)]));
    p.keyframes_by_clip.insert("d".into(), kf_bag(&[(100.0, 0.5)]));
    // Transition anchored to the merged clip's entrance and exit.
    with_transition(&mut p, transition("t-prefix", TransitionPlacement::Between, "x", Some("c"))); // to merged entrance
    let ok = reduce(&mut p, EditorCommand::MergeClips { clipIds: vec!["c".into(), "d".into()] });
    assert!(ok);
    let mid = p.clips.values().find(|c| c.is_merged).unwrap().id.clone();
    assert_eq!(p.transitions["t-prefix"].incoming_clip_id.as_deref(), Some(mid.as_str()));

    let ok = reduce(&mut p, EditorCommand::UnmergeClip { clipId: mid.clone() });
    assert!(ok);
    assert!(p.clips.contains_key("c") && p.clips.contains_key("d"), "children restored with original ids");
    assert_eq!(p.transitions["t-prefix"].incoming_clip_id.as_deref(), Some("c"), "entrance boundary followed back to the first child");
    let c_kfs = &p.keyframes_by_clip["c"]["transform.opacity"]["keyframes"].as_array().unwrap();
    let d_kfs = &p.keyframes_by_clip["d"]["transform.opacity"]["keyframes"].as_array().unwrap();
    assert_eq!(c_kfs[0]["time"].as_f64().unwrap(), 100.0, "first-child track restored in place");
    assert_eq!(d_kfs[0]["time"].as_f64().unwrap(), 100.0, "second-child track time-shift reversed correctly");
}

#[test]
fn test_unmerge_retargets_in_out_transition_edges() {
    let mut p = project_with_clips(&[("c", 0.0, 2000.0), ("d", 2000.0, 4000.0)]);
    with_transition(&mut p, transition("t-in", TransitionPlacement::In, "c", None));
    with_transition(&mut p, transition("t-out", TransitionPlacement::Out, "d", None));
    let ok = reduce(&mut p, EditorCommand::MergeClips { clipIds: vec!["c".into(), "d".into()] });
    assert!(ok);
    let mid = p.clips.values().find(|c| c.is_merged).unwrap().id.clone();
    assert_eq!(p.transitions["t-in"].outgoing_clip_id, mid);
    assert_eq!(p.transitions["t-out"].outgoing_clip_id, mid);
    let ok = reduce(&mut p, EditorCommand::UnmergeClip { clipId: mid });
    assert!(ok);
    assert_eq!(p.transitions["t-in"].outgoing_clip_id, "c", "IN edge follows the entrance child");
    assert_eq!(p.transitions["t-out"].outgoing_clip_id, "d", "OUT edge follows the exit child");
}

// ---------- DELETE / REMOVE_TRACK / OVERWRITE / CLEAR_ALL ----------

#[test]
fn test_delete_clip_cascades_transition() {
    let mut p = project_with_clips(&[("c", 0.0, 2000.0), ("d", 2000.0, 4000.0)]);
    with_transition(&mut p, transition("t", TransitionPlacement::Between, "c", Some("d")));
    let ok = reduce(&mut p, EditorCommand::DeleteClip { clipIds: vec!["c".to_string()] });
    assert!(ok);
    assert!(!p.transitions.contains_key("t"), "transition referencing a deleted clip must be removed");
}

#[test]
fn test_remove_track_cascades_transition() {
    let mut p = project_with_clips(&[("c", 0.0, 2000.0)]);
    with_transition(&mut p, transition("t", TransitionPlacement::Between, "c", Some("d")));
    let ok = reduce(&mut p, EditorCommand::RemoveTrack { trackId: "t1".to_string() });
    assert!(ok);
    assert!(!p.transitions.contains_key("t"));
}

#[test]
fn test_overwrite_clip_cascades_transition() {
    let mut p = project_with_clips(&[("c", 0.0, 2000.0), ("d", 1000.0, 3000.0)]);
    with_transition(&mut p, transition("t", TransitionPlacement::Between, "c", Some("d")));
    let new_clip = clip("replacement", 0.0, 2500.0);
    let _ = crate::timeline_ops::overwrite_clip(&mut p, "t1", new_clip);
    assert!(!p.transitions.contains_key("t"), "transition referencing an overwritten clip must cascade");
}

#[test]
fn test_clear_all_clears_transitions_and_keyframes() {
    let mut p = project_with_clips(&[("c", 0.0, 2000.0)]);
    with_transition(&mut p, transition("t", TransitionPlacement::In, "c", None));
    p.keyframes_by_clip.insert("c".into(), kf_bag(&[(100.0, 1.0)]));
    let ok = reduce(&mut p, EditorCommand::ClearAll);
    assert!(ok);
    assert!(p.transitions.is_empty(), "ClearAll must clear transitions");
    assert!(p.keyframes_by_clip.is_empty(), "ClearAll must clear dependent keyframe tracks");
}
