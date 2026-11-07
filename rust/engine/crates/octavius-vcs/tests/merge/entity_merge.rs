//! Entity and property merge tests conforming to §5.5, §C4, and Invariant I1/I4.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::merge::{three_way_merge, MergeResult};
use serde_json::json;

#[test]
fn test_clip_details_non_conflicting_edits_merge() {
    let base = create_test_project("test_base");
    let mut ours = base.clone();
    let mut theirs = base.clone();

    let clip_id = "clip-video-interview-1";

    // Ours edits volume without modifying or deleting other keys
    ours.clips.get_mut(clip_id).unwrap().details["volume"] = json!(150);

    // Theirs edits fadeInMs without modifying volume
    theirs.clips.get_mut(clip_id).unwrap().details["audio"]["fadeInMs"] = json!(500);

    let res = three_way_merge(&base, &ours, &theirs);
    match res {
        MergeResult::Clean { merged_project } => {
            let c = merged_project.clips.get(clip_id).unwrap();
            assert_eq!(c.details["volume"], 150);
            assert_eq!(c.details["audio"]["fadeInMs"], 500);
        }
        MergeResult::Conflicted { conflicts, .. } => {
            panic!("Expected clean merge, got conflicts: {:?}", conflicts);
        }
    }
}

#[test]
fn test_added_clip_is_never_invisible() {
    let base = create_test_project("test_base");
    let ours = base.clone();
    let mut theirs = base.clone();

    // Theirs adds a new clip to track-video-v1
    let mut new_clip = theirs.clips.get("clip-video-interview-1").unwrap().clone();
    new_clip.id = "clip-new-added-999".to_string();
    new_clip.name = "Newly Added Clip".to_string();
    theirs.clips.insert(new_clip.id.clone(), new_clip.clone());
    theirs
        .tracks
        .get_mut("track-video-v1")
        .unwrap()
        .clip_ids
        .push(new_clip.id.clone());

    let res = three_way_merge(&base, &ours, &theirs);
    match res {
        MergeResult::Clean { merged_project } => {
            assert!(merged_project.clips.contains_key("clip-new-added-999"));
            let tr = merged_project.tracks.get("track-video-v1").unwrap();
            assert!(
                tr.clip_ids.contains(&"clip-new-added-999".to_string()),
                "Added clip must be present in track.clip_ids (Defect D3 fix)"
            );
        }
        MergeResult::Conflicted { conflicts, .. } => {
            panic!("Expected clean merge, got conflicts: {:?}", conflicts);
        }
    }
}
