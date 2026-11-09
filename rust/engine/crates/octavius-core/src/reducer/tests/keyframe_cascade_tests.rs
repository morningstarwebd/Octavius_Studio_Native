//! A2 deletion-contract cascade: deleting a clip must atomically delete its
//! dependent typed keyframe tracks (`keyframes_by_clip`). No dangling tracks
//! may survive any candidate-project deletion path.

use super::super::*;
use super::helpers::{clip, track};
use crate::commands::EditorCommand;
use crate::model::create_empty_project;
use serde_json::json;

fn kf_track_obj() -> serde_json::Value {
    json!({
        "property": "transform.opacity",
        "keyframes": [{"time": 100.0, "value": 1.0, "interpolation": "linear"}]
    })
}

fn project_with_two_clips() -> crate::model::Project {
    let mut p = create_empty_project("cascade_test");
    let t1 = track("t1", 0);
    p.tracks.insert("t1".to_string(), t1);
    let mut t = p.tracks.get_mut("t1").unwrap();
    t.clip_ids = vec!["c1".to_string(), "c2".to_string()];
    let c1 = clip("c1", 100.0, 1100.0);
    let c2 = clip("c2", 2000.0, 3000.0);
    let mut c1 = c1;
    c1.track_id = "t1".into();
    let mut c2 = c2;
    c2.track_id = "t1".into();
    p.clips.insert("c1".to_string(), c1);
    p.clips.insert("c2".to_string(), c2);
    p.keyframes_by_clip.insert(
        "c1".to_string(),
        json!({"transform.opacity": kf_track_obj()}),
    );
    p.keyframes_by_clip.insert(
        "c2".to_string(),
        json!({"transform.opacity": kf_track_obj()}),
    );
    p
}

#[test]
fn test_delete_clip_cascades_dependent_keyframe_tracks() {
    let mut p = project_with_two_clips();
    let changed = reduce(&mut p, EditorCommand::DeleteClip { clipIds: vec!["c1".to_string()] });
    assert!(changed);
    assert!(!p.clips.contains_key("c1"), "deleted clip must be gone");
    assert!(!p.keyframes_by_clip.contains_key("c1"), "dependent keyframe tracks must be deleted with the clip");
    assert!(p.keyframes_by_clip.contains_key("c2"), "other clips' keyframe tracks must survive");
    assert!(p.clips.contains_key("c2"), "other clips must survive");
}

#[test]
fn test_delete_clip_without_keyframes_succeeds() {
    let mut p = create_empty_project("cascade_test_no_kf");
    let t1 = track("t1", 0);
    p.tracks.insert("t1".to_string(), t1);
    p.tracks.get_mut("t1").unwrap().clip_ids = vec!["c1".to_string()];
    let mut c = clip("c1", 100.0, 1100.0);
    c.track_id = "t1".into();
    p.clips.insert("c1".to_string(), c);

    let changed = reduce(&mut p, EditorCommand::DeleteClip { clipIds: vec!["c1".to_string()] });
    assert!(changed);
    assert!(!p.clips.contains_key("c1"));
    assert!(p.keyframes_by_clip.is_empty());
}

#[test]
fn test_remove_track_cascades_keyframes_for_all_clips_on_track() {
    let mut p = project_with_two_clips();
    let changed = reduce(&mut p, EditorCommand::RemoveTrack { trackId: "t1".to_string() });
    assert!(changed);
    assert!(!p.clips.contains_key("c1"));
    assert!(!p.clips.contains_key("c2"));
    assert!(!p.keyframes_by_clip.contains_key("c1"));
    assert!(!p.keyframes_by_clip.contains_key("c2"));
    assert!(!p.tracks.contains_key("t1"));
}

#[test]
fn test_overwrite_clip_cascade_deletes_dependent_tracks() {
    // `overwrite_clip` trims/removes overwritten clips; those deletions must cascade too.
    let mut p = project_with_two_clips();
    // Insert a new clip fully covering the c1 range: the overwrite deletes c1.
    let new_clip = clip("replacement", 0.0, 1500.0);
    let _ = crate::timeline_ops::overwrite_clip(&mut p, "t1", new_clip);

    assert!(!p.clips.contains_key("c1"), "overwritten clip must be gone");
    assert!(!p.keyframes_by_clip.contains_key("c1"), "overwritten clip's keyframe tracks must be gone");
    assert!(p.clips.contains_key("c2") && p.keyframes_by_clip.contains_key("c2"), "c2 untouched");
}
