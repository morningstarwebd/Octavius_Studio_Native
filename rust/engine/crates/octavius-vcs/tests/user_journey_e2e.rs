//! End-to-End Acceptance QA Suite for Octavius Version Control System.
//!
//! Tests the full user journey:
//! 1. Repository creation & initialization
//! 2. Save initial version (v1) with thumbnail & metadata
//! 3. Deduplication: Unchanged project save is a no-op
//! 4. Edit project (add clip, change transform) and save version (v2)
//! 5. Branching: Create new version line "Director-Cut"
//! 6. Edit & save on "Director-Cut"
//! 7. Branch switching: Switch between version lines and verify project state restoration
//! 8. DAG visualization: Retrieve graph view and verify branch lanes & HEAD pointer
//! 9. Compare: Generate semantic diff report between two version lines
//! 10. Preview: Inspect a previous version snapshot without moving HEAD
//! 11. Restore: Non-destructive forward version creation ("Restored from v1")
//! 12. Combine (Clean Merge): 3-way merge using LCA, producing 2-parent merge commit
//! 13. Combine (Conflicted Merge): Detect overlapping clip edits and resolve with user choices
//! 14. Milestones: Create, list, protect, and delete independent milestone tags
//! 15. Rollback: Move branch pointer backwards with automatic safety reference
//! 16. Maintenance: Cryptographic repository integrity verification & reachability GC

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{Clip, ClipType, TimeRange, Transform};
use octavius_vcs::{
    ConflictResolutionMap, ResolutionChoice, VcsEngine, VcsMaintenance,
};
use std::time::Duration;
use tempfile::tempdir;

#[test]
fn test_end_to_end_user_journey() {
    let temp_dir = tempdir().expect("Failed to create tempdir");
    let proj_dir = temp_dir.path();
    let proj_id = "proj-e2e-octavius";

    // ──────────────────────────────────────────────────────────────────────────
    // 1. REPOSITORY CREATION & INITIALIZATION
    // ──────────────────────────────────────────────────────────────────────────
    let engine = VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("Failed to initialize VCS repository");

    let initial_branch = engine.repo.get_head_branch().unwrap();
    assert_eq!(initial_branch.name, "Main");
    assert!(initial_branch.head_commit_id.is_none()); // Nullable HEAD on fresh repo

    // ──────────────────────────────────────────────────────────────────────────
    // 2. SAVE INITIAL VERSION (v1)
    // ──────────────────────────────────────────────────────────────────────────
    let mut p1 = create_test_project("Feature Documentary");
    p1.id = proj_id.to_string();

    let dummy_thumb = b"FAKE_JPEG_THUMBNAIL_BYTES";
    let save_v1 = engine
        .save_version(
            &p1,
            Some("Initial Rough Cut".into()),
            Some("Lead Editor".into()),
            Some(dummy_thumb),
        )
        .expect("Failed to save initial version");

    assert!(save_v1.is_new);
    assert_eq!(save_v1.summary.sequence_number, 1);
    assert_eq!(save_v1.summary.message.as_deref(), Some("Initial Rough Cut"));

    let v1_commit_id = save_v1.commit_id;

    // Verify thumbnail written
    let thumb_read = engine.repo.read_thumbnail(&v1_commit_id);
    assert_eq!(thumb_read.as_deref(), Some(&dummy_thumb[..]));

    // ──────────────────────────────────────────────────────────────────────────
    // 3. DEDUPLICATION (Unchanged save is a no-op)
    // ──────────────────────────────────────────────────────────────────────────
    let dup_save = engine
        .save_version(&p1, Some("Duplicate Save Attempt".into()), None, None)
        .expect("Failed to run duplicate save check");

    assert!(!dup_save.is_new);
    assert_eq!(dup_save.commit_id, v1_commit_id);
    assert_eq!(dup_save.summary.sequence_number, 1);

    // ──────────────────────────────────────────────────────────────────────────
    // 4. EDIT & SAVE v2
    // ──────────────────────────────────────────────────────────────────────────
    let mut p2 = p1.clone();
    // Add a new B-Roll clip
    let broll_clip = Clip {
        id: "clip-broll-mountain".to_string(),
        clip_type: ClipType::Video,
        track_id: "track-video-v1".to_string(),
        asset_id: None,
        name: "Mountain B-Roll".to_string(),
        display: TimeRange {
            from: 15000.0,
            to: 22000.0,
        },
        trim: TimeRange {
            from: 0.0,
            to: 7000.0,
        },
        transform: Transform::default(),
        details: serde_json::json!({}),
        applied_effects: vec![],
        effect_ids: vec![],
        keyframe_ids: vec![],
        metadata: None,
        link_group_id: None,
        is_rotoscope_subject: false,
        rotoscope_source_track_id: None,
        rotoscope_matte_set_id: None,
        rotoscope_matte_version: None,
        rotoscope_matte_quality: None,
        label: None,
        is_merged: false,
        merged_clip_data: None,
        source_fps: None,
        source_duration: None,
        insertion_in: None,
        insertion_out: None,
    };
    p2.clips.insert("clip-broll-mountain".to_string(), broll_clip);

    let save_v2 = engine
        .save_version(&p2, Some("Added Mountain B-Roll".into()), None, None)
        .expect("Failed to save v2");

    assert!(save_v2.is_new);
    assert_eq!(save_v2.summary.sequence_number, 2);
    let v2_commit_id = save_v2.commit_id;

    // Verify diff summary: 1 clip added
    assert_eq!(save_v2.summary.diff_summary.clips_added, 1);

    // ──────────────────────────────────────────────────────────────────────────
    // 5. BRANCHING: Create "Director-Cut" Version Line
    // ──────────────────────────────────────────────────────────────────────────
    let branch_dir = engine
        .create_branch("Director-Cut", Some(v2_commit_id.clone()), Some("#FF6B6B".into()))
        .expect("Failed to create Director-Cut branch");

    assert_eq!(branch_dir.name, "Director-Cut");
    assert_eq!(branch_dir.head_commit_id.as_deref(), Some(v2_commit_id.as_str()));

    // ──────────────────────────────────────────────────────────────────────────
    // 6. EDIT & SAVE ON "Director-Cut"
    // ──────────────────────────────────────────────────────────────────────────
    let switched_dir = engine
        .switch_branch(&branch_dir.id)
        .expect("Failed to switch branch")
        .expect("Expected restored project");
    assert_eq!(switched_dir.id, p2.id);

    let mut p_dir = p2.clone();
    // Trim an interview clip in Director-Cut
    if let Some(clip) = p_dir.clips.get_mut("clip-video-interview-1") {
        clip.trim.to -= 1000.0;
        clip.display.to -= 1000.0;
    }

    let save_dir_v3 = engine
        .save_version(&p_dir, Some("Paced interview tighter".into()), None, None)
        .expect("Failed to save on Director-Cut");

    assert!(save_dir_v3.is_new);
    let dir_commit_id = save_dir_v3.commit_id;

    // ──────────────────────────────────────────────────────────────────────────
    // 7. SWITCH BACK TO "Main" & VERIFY RESTORATION
    // ──────────────────────────────────────────────────────────────────────────
    let main_branch = engine
        .repo
        .list_branches()
        .unwrap()
        .into_iter()
        .find(|b| b.name == "Main")
        .unwrap();

    let restored_main = engine
        .switch_branch(&main_branch.id)
        .expect("Failed to switch back to Main")
        .expect("Expected restored project on Main");

    // In Main, clip-video-interview-1 was not trimmed!
    assert_eq!(
        restored_main
            .clips
            .get("clip-video-interview-1")
            .unwrap()
            .display
            .to,
        p2.clips.get("clip-video-interview-1").unwrap().display.to
    );

    // ──────────────────────────────────────────────────────────────────────────
    // 8. DAG GRAPH VIEW & LANES
    // ──────────────────────────────────────────────────────────────────────────
    let graph = engine.get_graph_view().expect("Failed to generate graph view");
    assert_eq!(graph.nodes.len(), 3); // v1, v2 on Main, and v3 on Director-Cut
    assert_eq!(graph.active_branch_id, main_branch.id);
    assert_eq!(graph.active_commit_id.as_deref(), Some(v2_commit_id.as_str()));

    // Verify lanes allocated: Main in lane 0, Director-Cut in lane 1
    let main_node = graph.nodes.iter().find(|n| n.commit_id == v2_commit_id).unwrap();
    assert_eq!(main_node.lane, 0);

    // ──────────────────────────────────────────────────────────────────────────
    // 9. COMPARE CHANGES (Main vs Director-Cut)
    // ──────────────────────────────────────────────────────────────────────────
    let diff = engine
        .compare_versions(&v2_commit_id, &dir_commit_id)
        .expect("Failed to compare versions");

    assert_eq!(diff.summary.clips_modified, 1);
    assert_eq!(diff.clip_diffs[0].clip_id, "clip-video-interview-1");

    // ──────────────────────────────────────────────────────────────────────────
    // 10. PREVIEW VERSION WITHOUT ALTERING HEAD
    // ──────────────────────────────────────────────────────────────────────────
    let previewed = engine
        .preview_version(&v1_commit_id)
        .expect("Failed to preview v1");
    // In v1, Mountain B-roll does not exist
    assert!(!previewed.clips.contains_key("clip-broll-mountain"));
    // Active HEAD on Main is still v2
    let current_head = engine.repo.get_head_branch().unwrap();
    assert_eq!(current_head.head_commit_id.as_deref(), Some(v2_commit_id.as_str()));

    // ──────────────────────────────────────────────────────────────────────────
    // 11. RESTORE PREVIOUS VERSION (Forward Save)
    // ──────────────────────────────────────────────────────────────────────────
    let restored_forward = engine
        .restore_version(&v1_commit_id, true)
        .expect("Failed to forward restore v1");
    assert!(!restored_forward.clips.contains_key("clip-broll-mountain"));

    let head_after_restore = engine.repo.get_head_branch().unwrap();
    let restore_commit = engine
        .repo
        .read_commit(head_after_restore.head_commit_id.as_ref().unwrap())
        .unwrap();
    // Restored commit is sequence number 3 on Main
    assert_eq!(restore_commit.sequence_number, 3);
    assert!(restore_commit.message.as_ref().unwrap().contains("Restored from Version 1"));

    // ──────────────────────────────────────────────────────────────────────────
    // 12. COMBINE (Clean 3-Way Merge)
    // ──────────────────────────────────────────────────────────────────────────
    // Create an independent addition on Director-Cut
    let combine_res = engine
        .combine_branches(&dir_commit_id, None, None)
        .expect("Failed to combine Director-Cut");

    let clean_merge_commit_id: String;
    match combine_res {
        octavius_vcs::CombineResult::Success {
            commit_id,
            merged_project,
        } => {
            clean_merge_commit_id = commit_id.clone();
            let merge_commit = engine.repo.read_commit(&commit_id).unwrap();
            // Merge commit has 2 parents: restore_commit and dir_commit_id!
            assert_eq!(merge_commit.parents.len(), 2);
            assert_eq!(merge_commit.parents[1], dir_commit_id);
            // Director-Cut's trimmed timing is merged
            assert_eq!(
                merged_project
                    .clips
                    .get("clip-video-interview-1")
                    .unwrap()
                    .display
                    .to,
                p_dir.clips.get("clip-video-interview-1").unwrap().display.to
            );
        }
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => {
            panic!("Expected clean merge, got conflicts: {:?}", conflicts);
        }
    }

    // Verify multi-parent merge commit cannot be ambiguously cherry-picked or reverted
    let cp_err = octavius_vcs::VcsOperations::cherry_pick(&engine.repo, &clean_merge_commit_id);
    assert!(cp_err.is_err());
    assert_eq!(cp_err.unwrap_err().kind(), std::io::ErrorKind::InvalidInput);

    let rev_err = octavius_vcs::VcsOperations::revert_commit(&engine.repo, &clean_merge_commit_id);
    assert!(rev_err.is_err());
    assert_eq!(rev_err.unwrap_err().kind(), std::io::ErrorKind::InvalidInput);

    // ──────────────────────────────────────────────────────────────────────────
    // 13. COMBINE WITH CONFLICT RESOLUTION
    // ──────────────────────────────────────────────────────────────────────────
    // Create a new branch with a conflicting change to test resolution flow
    let branch_alt = engine
        .create_branch("Alt-Pacing", Some(v2_commit_id.clone()), None)
        .unwrap();
    let _ = engine.switch_branch(&branch_alt.id).unwrap();

    let mut p_alt = p2.clone();
    p_alt.clips.get_mut("clip-video-interview-1").unwrap().display.from = 3000.0;
    let save_alt = engine
        .save_version(&p_alt, Some("Alt Pacing Start".into()), None, None)
        .unwrap();

    // Switch back to Main and modify the same clip start
    let _ = engine.switch_branch(&main_branch.id).unwrap();
    let mut p_main_conflict = engine.preview_version(&engine.repo.get_head_branch().unwrap().head_commit_id.unwrap()).unwrap();
    p_main_conflict.clips.get_mut("clip-video-interview-1").unwrap().display.from = 8000.0;
    let _save_main_conflict = engine
        .save_version(&p_main_conflict, Some("Main Pacing Start".into()), None, None)
        .unwrap();

    // Test Stale-HEAD rejection: If user's review started on old HEAD, combine fails safely
    let stale_err = engine.combine_branches(
        &save_alt.commit_id,
        None,
        Some("stale_nonexistent_base_commit_id"),
    );
    assert!(stale_err.is_err());
    assert_eq!(stale_err.unwrap_err().kind(), std::io::ErrorKind::WouldBlock);

    // Combine Alt-Pacing into Main -> Detect Conflict
    let conflict_combine = engine
        .combine_branches(&save_alt.commit_id, None, None)
        .unwrap();

    let mut resolution_map = ConflictResolutionMap {
        choices: std::collections::HashMap::new(),
    };

    match conflict_combine {
        octavius_vcs::CombineResult::Success { .. } => panic!("Expected conflict"),
        octavius_vcs::CombineResult::Conflict { ref conflicts, .. } => {
            assert!(!conflicts.is_empty());
            for c in conflicts {
                // Choose incoming (theirs) resolution
                resolution_map
                    .choices
                    .insert(c.conflict_id.clone(), ResolutionChoice::Theirs);
            }
        }
    }

    // Re-combine applying resolutions
    let resolved_combine = engine
        .combine_branches(&save_alt.commit_id, Some(&resolution_map), None)
        .unwrap();

    match resolved_combine {
        octavius_vcs::CombineResult::Success { merged_project, .. } => {
            // Resolution 'theirs' took the 3000.0 start time
            assert_eq!(
                merged_project
                    .clips
                    .get("clip-video-interview-1")
                    .unwrap()
                    .display
                    .from,
                3000.0
            );
        }
        octavius_vcs::CombineResult::Conflict { .. } => {
            panic!("Expected resolved merge to succeed");
        }
    }

    // ──────────────────────────────────────────────────────────────────────────
    // 14. MILESTONES (Create, List, Delete)
    // ──────────────────────────────────────────────────────────────────────────
    let milestone = engine
        .create_milestone(
            &v1_commit_id,
            "Picture Lock",
            Some("Approved by Executive Producer".into()),
            Some("#FFD166".into()),
            true,
        )
        .expect("Failed to create milestone");

    assert_eq!(milestone.name, "Picture Lock");
    assert!(milestone.protected);

    let list_ms = engine.repo.list_milestones().unwrap();
    assert_eq!(list_ms.len(), 1);
    assert_eq!(list_ms[0].commit_id, v1_commit_id);

    // Delete milestone
    engine.delete_milestone(&milestone.id).unwrap();
    assert!(engine.repo.list_milestones().unwrap().is_empty());

    // ──────────────────────────────────────────────────────────────────────────
    // 15. ROLLBACK BRANCH WITH SAFETY REFERENCE
    // ──────────────────────────────────────────────────────────────────────────
    let _rolled_back_proj = engine
        .rollback_branch(&main_branch.id, &v2_commit_id)
        .expect("Failed to rollback branch");

    // Main HEAD is now back to v2
    let branch_after_rollback = engine.repo.get_head_branch().unwrap();
    assert_eq!(branch_after_rollback.head_commit_id.as_deref(), Some(v2_commit_id.as_str()));

    // Verify safety reference file was generated
    let safety_dir = engine.repo.root.join("refs/safety");
    assert!(safety_dir.exists());
    let safety_files: Vec<_> = std::fs::read_dir(safety_dir).unwrap().collect();
    assert!(!safety_files.is_empty());

    // ──────────────────────────────────────────────────────────────────────────
    // 16. REPOSITORY INTEGRITY & MAINTENANCE
    // ──────────────────────────────────────────────────────────────────────────
    let report = engine.verify_integrity().expect("Integrity check failed");
    assert!(report.is_healthy);
    assert!(report.corrupt_commits.is_empty());
    assert!(report.corrupt_snapshots.is_empty());
    assert!(report.dangling_references.is_empty());

    // GC check with 0 grace period
    let gc_report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false)
        .expect("GC failed");
    assert!(gc_report.reachable_commits > 0);
    assert!(gc_report.reachable_snapshots > 0);
}
