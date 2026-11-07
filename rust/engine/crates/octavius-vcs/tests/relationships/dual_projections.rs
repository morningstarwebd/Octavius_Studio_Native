//! Tests for dual-projection reconciliation and concurrent move conflicts (§7.5, §8.2).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::{three_way_merge, MergeResult};
use serde_json::json;

#[test]
fn test_clip_move_direction_v1_to_v2() {
    let base = create_test_project("move_v1_v2");
    let mut ours = base.clone();
    let theirs = base.clone();

    let clip_id = "clip-video-interview-1".to_string();
    // Ours moves clip from track-video-v1 to track-video-v2
    ours.tracks.get_mut("track-video-v1").unwrap().clip_ids.retain(|id| id != &clip_id);
    ours.tracks.get_mut("track-video-v2").unwrap().clip_ids.push(clip_id.clone());
    ours.clips.get_mut(&clip_id).unwrap().track_id = "track-video-v2".to_string();

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert!(!merged_project.tracks["track-video-v1"].clip_ids.contains(&clip_id));
            assert!(merged_project.tracks["track-video-v2"].clip_ids.contains(&clip_id));
            assert_eq!(merged_project.clips[&clip_id].track_id, "track-video-v2");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_clip_move_direction_v2_to_v1_on_theirs() {
    let base = create_test_project("move_v2_v1");
    let ours = base.clone();
    let mut theirs = base.clone();

    let clip_id = "clip-overlay-title-3".to_string();
    // Theirs moves clip from track-video-v2 to track-video-v1
    theirs.tracks.get_mut("track-video-v2").unwrap().clip_ids.retain(|id| id != &clip_id);
    theirs.tracks.get_mut("track-video-v1").unwrap().clip_ids.push(clip_id.clone());
    theirs.clips.get_mut(&clip_id).unwrap().track_id = "track-video-v1".to_string();

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert!(!merged_project.tracks["track-video-v2"].clip_ids.contains(&clip_id));
            assert!(merged_project.tracks["track-video-v1"].clip_ids.contains(&clip_id));
            assert_eq!(merged_project.clips[&clip_id].track_id, "track-video-v1");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_multiple_clips_reordered_and_moved_on_same_track() {
    let base = create_test_project("reorder_track");
    let mut ours = base.clone();
    let theirs = base.clone();

    // In base, track-video-v1 has [clip1, clip2].
    // Ours swaps the order: [clip2, clip1]
    let clip1 = "clip-video-interview-1".to_string();
    let clip2 = "clip-video-broll-2".to_string();
    ours.tracks.get_mut("track-video-v1").unwrap().clip_ids = vec![clip2.clone(), clip1.clone()];

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let tr = &merged_project.tracks["track-video-v1"];
            assert_eq!(tr.clip_ids, vec![clip2.clone(), clip1.clone()]);
            assert_eq!(merged_project.clips[&clip1].track_id, "track-video-v1");
            assert_eq!(merged_project.clips[&clip2].track_id, "track-video-v1");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_concurrent_clip_moves_to_different_tracks_produce_conflict() {
    let base = create_test_project("concurrent_moves");
    let mut ours = base.clone();
    let mut theirs = base.clone();

    let clip_id = "clip-video-interview-1".to_string();
    // In base, clip is on track-video-v1.
    // Ours moves to track-video-v2
    ours.tracks.get_mut("track-video-v1").unwrap().clip_ids.retain(|id| id != &clip_id);
    ours.tracks.get_mut("track-video-v2").unwrap().clip_ids.push(clip_id.clone());
    ours.clips.get_mut(&clip_id).unwrap().track_id = "track-video-v2".to_string();

    // Theirs moves to track-audio-a1 (hypothetical move to different track)
    theirs.tracks.get_mut("track-video-v1").unwrap().clip_ids.retain(|id| id != &clip_id);
    theirs.tracks.get_mut("track-audio-a1").unwrap().clip_ids.push(clip_id.clone());
    theirs.clips.get_mut(&clip_id).unwrap().track_id = "track-audio-a1".to_string();

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { .. } => panic!("Expected concurrent move conflict, got clean merge"),
        MergeResult::Conflicted { conflicts, .. } => {
            let move_conflict = conflicts.iter().find(|c| {
                c.kind == ConflictKind::DanglingReference
                    && c.message.contains("Concurrent conflicting move")
            });
            assert!(
                move_conflict.is_some(),
                "Must emit explicit typed conflict for concurrent moves to different tracks: {:?}",
                conflicts
            );
        }
    }
}

#[test]
fn test_track_deletion_vs_clip_modification_conflict() {
    let base = create_test_project("del_vs_mod_track");
    let mut ours = base.clone();
    let mut theirs = base.clone();

    let clip_id = "clip-video-interview-1".to_string();
    let track_id = "track-video-v1".to_string();

    // Ours modifies clip details on track-video-v1
    ours.clips.get_mut(&clip_id).unwrap().details["volume"] = json!(120);

    // Theirs deletes track-video-v1 and its clips
    theirs.tracks.remove(&track_id);
    theirs.clips.remove(&clip_id);
    theirs.clips.remove("clip-video-broll-2");
    theirs.sequences.get_mut(&theirs.root_sequence_id.clone()).unwrap()
        .track_ids.retain(|id| id != &track_id);

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { .. } => panic!("Expected track deletion vs clip modification conflict"),
        MergeResult::Conflicted { conflicts, .. } => {
            let c = conflicts.iter().find(|c| {
                (c.kind == ConflictKind::ModifiedDeleted || c.kind == ConflictKind::DanglingReference)
                    && (c.entity_id == clip_id || c.entity_id == track_id)
            });
            assert!(
                c.is_some(),
                "Must emit conflict when track is deleted while clip is modified: {:?}",
                conflicts
            );
        }
    }
}

#[test]
fn test_clean_clip_and_track_deletion() {
    let mut base = create_test_project("clean_del");
    base.transitions.clear(); // Clear transitions to avoid dangling transition references to deleted clip
    let mut ours = base.clone();
    let theirs = base.clone();

    let clip_id = "clip-video-interview-1".to_string();
    // Ours explicitly deletes clip-video-interview-1
    ours.clips.remove(&clip_id);
    ours.tracks.get_mut("track-video-v1").unwrap().clip_ids.retain(|id| id != &clip_id);

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert!(!merged_project.clips.contains_key(&clip_id));
            assert!(!merged_project.tracks["track-video-v1"].clip_ids.contains(&clip_id));
            assert!(merged_project.clips.contains_key("clip-video-broll-2"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}
