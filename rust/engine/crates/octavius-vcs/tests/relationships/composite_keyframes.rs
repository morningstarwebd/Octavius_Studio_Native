//! Tests for composite keyframe track identity (clip_id, property_path) and 3-way merge (§7.5, §C4).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::{three_way_merge, MergeResult};
use serde_json::json;

fn make_track(prop: &str, kfs: Vec<serde_json::Value>) -> serde_json::Value {
    json!({
        "property": prop,
        "keyframes": kfs
    })
}

fn make_kf(id: &str, time: f64, val: f64, interp: &str, handles: Option<serde_json::Value>) -> serde_json::Value {
    let mut obj = json!({
        "id": id,
        "time": time,
        "value": val,
        "interpolation": interp
    });
    if let Some(h) = handles {
        obj["handles"] = h;
    }
    obj
}

#[test]
fn test_independent_clips_same_property_merge_cleanly() {
    let mut base = create_test_project("kfs_indep_clips");
    let clip1 = "clip-video-interview-1";
    let clip2 = "clip-video-broll-2";

    base.keyframes_by_clip.insert(
        clip1.to_string(),
        json!({ "opacity": make_track("opacity", vec![make_kf("k1", 0.0, 1.0, "linear", None)]) }),
    );
    base.keyframes_by_clip.insert(
        clip2.to_string(),
        json!({ "opacity": make_track("opacity", vec![make_kf("k2", 0.0, 1.0, "linear", None)]) }),
    );

    let mut ours = base.clone();
    let mut theirs = base.clone();

    // Ours edits clip1 opacity
    ours.keyframes_by_clip.get_mut(clip1).unwrap()["opacity"]["keyframes"]
        .as_array_mut()
        .unwrap()
        .push(make_kf("k1_edit", 1000.0, 0.5, "linear", None));

    // Theirs edits clip2 opacity
    theirs.keyframes_by_clip.get_mut(clip2).unwrap()["opacity"]["keyframes"]
        .as_array_mut()
        .unwrap()
        .push(make_kf("k2_edit", 2000.0, 0.2, "linear", None));

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let kfs1 = merged_project.keyframes_by_clip[clip1]["opacity"]["keyframes"].as_array().unwrap();
            let kfs2 = merged_project.keyframes_by_clip[clip2]["opacity"]["keyframes"].as_array().unwrap();
            assert_eq!(kfs1.len(), 2);
            assert_eq!(kfs2.len(), 2);
            assert_eq!(kfs1[1]["id"], "k1_edit");
            assert_eq!(kfs2[1]["id"], "k2_edit");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_same_clip_independent_properties_merge_cleanly() {
    let mut base = create_test_project("kfs_indep_props");
    let clip1 = "clip-video-interview-1";

    base.keyframes_by_clip.insert(
        clip1.to_string(),
        json!({
            "opacity": make_track("opacity", vec![make_kf("k1", 0.0, 1.0, "linear", None)]),
            "scale": make_track("scale", vec![make_kf("k2", 0.0, 1.0, "linear", None)]),
        }),
    );

    let mut ours = base.clone();
    let mut theirs = base.clone();

    // Ours modifies opacity
    ours.keyframes_by_clip.get_mut(clip1).unwrap()["opacity"]["keyframes"][0]["value"] = json!(0.8);

    // Theirs modifies scale
    theirs.keyframes_by_clip.get_mut(clip1).unwrap()["scale"]["keyframes"][0]["value"] = json!(1.5);

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let tracks = &merged_project.keyframes_by_clip[clip1];
            assert_eq!(tracks["opacity"]["keyframes"][0]["value"], json!(0.8));
            assert_eq!(tracks["scale"]["keyframes"][0]["value"], json!(1.5));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_same_clip_same_property_identical_edits_merge_cleanly() {
    let mut base = create_test_project("kfs_identical");
    let clip1 = "clip-video-interview-1";

    base.keyframes_by_clip.insert(
        clip1.to_string(),
        json!({ "opacity": make_track("opacity", vec![make_kf("k1", 0.0, 1.0, "linear", None)]) }),
    );

    let mut ours = base.clone();
    let mut theirs = base.clone();

    // Both change opacity value to 0.75 identically
    ours.keyframes_by_clip.get_mut(clip1).unwrap()["opacity"]["keyframes"][0]["value"] = json!(0.75);
    theirs.keyframes_by_clip.get_mut(clip1).unwrap()["opacity"]["keyframes"][0]["value"] = json!(0.75);

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let kf = &merged_project.keyframes_by_clip[clip1]["opacity"]["keyframes"][0];
            assert_eq!(kf["value"], json!(0.75));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_same_clip_same_property_divergent_edits_conflict() {
    let mut base = create_test_project("kfs_divergent");
    let clip1 = "clip-video-interview-1";

    base.keyframes_by_clip.insert(
        clip1.to_string(),
        json!({ "opacity": make_track("opacity", vec![make_kf("k1", 0.0, 1.0, "linear", None)]) }),
    );

    let mut ours = base.clone();
    let mut theirs = base.clone();

    // Ours modifies value to 0.2
    ours.keyframes_by_clip.get_mut(clip1).unwrap()["opacity"]["keyframes"][0]["value"] = json!(0.2);

    // Theirs modifies value to 0.9
    theirs.keyframes_by_clip.get_mut(clip1).unwrap()["opacity"]["keyframes"][0]["value"] = json!(0.9);

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { .. } => panic!("Expected divergent keyframe conflict, got clean merge"),
        MergeResult::Conflicted { conflicts, .. } => {
            let c = conflicts.iter().find(|c| {
                c.kind == ConflictKind::ScalarDivergence
                    && c.path == format!("keyframes.{}.opacity", clip1)
            });
            assert!(c.is_some(), "Must report ScalarDivergence conflict: {:?}", conflicts);
        }
    }
}

#[test]
fn test_keyframe_track_delete_vs_modify_conflict() {
    let mut base = create_test_project("kfs_del_mod");
    let clip1 = "clip-video-interview-1";

    base.keyframes_by_clip.insert(
        clip1.to_string(),
        json!({ "opacity": make_track("opacity", vec![make_kf("k1", 0.0, 1.0, "linear", None)]) }),
    );

    let mut ours = base.clone();
    let mut theirs = base.clone();

    // Ours modifies keyframe
    ours.keyframes_by_clip.get_mut(clip1).unwrap()["opacity"]["keyframes"][0]["value"] = json!(0.5);

    // Theirs deletes the keyframe track
    theirs.keyframes_by_clip.get_mut(clip1).unwrap().as_object_mut().unwrap().remove("opacity");

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { .. } => panic!("Expected delete-vs-modify keyframe conflict"),
        MergeResult::Conflicted { conflicts, .. } => {
            let c = conflicts.iter().find(|c| {
                c.kind == ConflictKind::ModifiedDeleted
                    && c.path == format!("keyframes.{}.opacity", clip1)
            });
            assert!(c.is_some(), "Must report ModifiedDeleted conflict: {:?}", conflicts);
        }
    }
}

#[test]
fn test_clip_deletion_prunes_keyframe_tracks() {
    let mut base = create_test_project("kfs_clip_del");
    base.transitions.clear(); // Clear transitions to avoid dangling transition references to deleted clip
    let clip1 = "clip-video-interview-1";

    base.keyframes_by_clip.insert(
        clip1.to_string(),
        json!({ "opacity": make_track("opacity", vec![make_kf("k1", 0.0, 1.0, "linear", None)]) }),
    );

    let mut ours = base.clone();
    let theirs = base.clone();

    // Ours explicitly deletes clip1 from clips and track.clip_ids
    ours.clips.remove(clip1);
    ours.tracks.get_mut("track-video-v1").unwrap().clip_ids.retain(|id| id != clip1);

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert!(!merged_project.clips.contains_key(clip1));
            assert!(
                !merged_project.keyframes_by_clip.contains_key(clip1),
                "Deleted clip's keyframes must be pruned to preserve relationship closure"
            );
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_keyframe_bezier_interpolation_and_tangents_preserved() {
    let mut base = create_test_project("kfs_tangents");
    let clip1 = "clip-video-interview-1";

    let handle = json!({
        "in": [-0.25, -10.0],
        "out": [0.35, 15.5],
    });
    let kf_bezier = make_kf("kf_bez", 1234.56, 42.0, "bezier", Some(handle));
    base.keyframes_by_clip.insert(
        clip1.to_string(),
        json!({ "custom_prop": make_track("custom_prop", vec![kf_bezier]) }),
    );

    let ours = base.clone();
    let theirs = base.clone();

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let kf = &merged_project.keyframes_by_clip[clip1]["custom_prop"]["keyframes"][0];
            assert_eq!(kf["time"], 1234.56);
            assert_eq!(kf["interpolation"], "bezier");
            let h = &kf["handles"];
            assert_eq!(h["in"][0], -0.25);
            assert_eq!(h["in"][1], -10.0);
            assert_eq!(h["out"][0], 0.35);
            assert_eq!(h["out"][1], 15.5);
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}
