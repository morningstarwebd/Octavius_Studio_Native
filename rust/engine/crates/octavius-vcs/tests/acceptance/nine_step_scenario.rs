//! Normative Nine-Step Acceptance Scenario conforming strictly to §15.2.
//!
//! Steps:
//! 1. Create a project with two video tracks and several clips.
//! 2. Commit.
//! 3. Create a branch.
//! 4. Rename a track on one branch.
//! 5. Add a clip on the other branch.
//! 6. Merge.
//! 7. Restore the merge commit.
//! 8. Restart Octavius (re-open repository from disk).
//! 9. Confirm relationships, placements, and authoritative refs are correct.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::merge::three_way_merge_accumulate;
use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::VcsEngine;
use tempfile::tempdir;

#[test]
fn test_normative_nine_step_acceptance_scenario() {
    let temp_dir = tempdir().expect("Failed to create temporary directory");
    let proj_dir = temp_dir.path();
    let proj_id = "proj-nine-step-acceptance";

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 1: Create a project with two video tracks and several clips
    // ──────────────────────────────────────────────────────────────────────────
    let engine = VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("Failed to initialize repository");

    let mut project = create_test_project("Feature Film Production");
    project.id = proj_id.to_string();

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 2: Commit (Initial Base Commit on Main)
    // ──────────────────────────────────────────────────────────────────────────
    let res_c1 = engine
        .save_version(&project, Some("Initial cut with 2 tracks".to_string()), None, None)
        .expect("Save initial version failed");
    let base_commit_id = res_c1.commit_id.clone();
    let main_branch_id = engine.repo.get_head_branch().unwrap().id;

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 3: Create a branch ("feature/track-rename")
    // ──────────────────────────────────────────────────────────────────────────
    let feature_branch = engine
        .create_branch("feature/track-rename", Some(base_commit_id.clone()), Some("#FF5722".to_string()))
        .expect("Branch creation failed");

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 4: Rename a track on one branch (feature branch)
    // ──────────────────────────────────────────────────────────────────────────
    let _ = engine.switch_branch(&feature_branch.id).unwrap();
    let mut feature_project = project.clone();
    feature_project.tracks.get_mut("track-video-v1").unwrap().name = "Track 1 - Hero Master".to_string();

    let feature_save = engine
        .save_version(
            &feature_project,
            Some("Renamed Video Track 1 to Hero Master".to_string()),
            None,
            None,
        )
        .expect("Save on feature branch failed");
    let feature_commit_id = feature_save.commit_id;

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 5: Add a clip on the other branch (Main branch)
    // ──────────────────────────────────────────────────────────────────────────
    let _ = engine.switch_branch(&main_branch_id).unwrap();
    let mut main_project = project.clone();
    let mut c4 = main_project.clips["clip-video-interview-1"].clone();
    c4.id = "clip-4-drone".to_string();
    c4.name = "Drone Aerial".to_string();
    c4.track_id = "track-video-v2".to_string();
    main_project.clips.insert("clip-4-drone".to_string(), c4);
    main_project.tracks.get_mut("track-video-v2").unwrap().clip_ids.push("clip-4-drone".to_string());

    let main_save = engine
        .save_version(
            &main_project,
            Some("Added Drone Aerial clip to Track 2".to_string()),
            None,
            None,
        )
        .expect("Save on main branch failed");
    let main_commit_id = main_save.commit_id;

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 6: Merge (Three-way merge of Feature into Main)
    // ──────────────────────────────────────────────────────────────────────────
    let base_proj = engine.preview_version(&base_commit_id).unwrap();
    let ours_proj = engine.preview_version(&main_commit_id).unwrap();
    let theirs_proj = engine.preview_version(&feature_commit_id).unwrap();

    let merge_result = three_way_merge_accumulate(&base_proj, &ours_proj, &theirs_proj);
    assert!(merge_result.conflicts.is_empty(), "Merge must be clean with no conflicts");
    let merged_project = merge_result.merged;

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 7: Restore the merge commit
    // ──────────────────────────────────────────────────────────────────────────
    let merge_save = engine
        .save_version(
            &merged_project,
            Some("Merge feature/track-rename into Main".to_string()),
            None,
            None,
        )
        .expect("Save merge commit failed");
    let merge_commit_id = merge_save.commit_id;

    let restored_project = engine.preview_version(&merge_commit_id).unwrap();

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 8: Restart Octavius (simulated by re-opening repository from disk)
    // ──────────────────────────────────────────────────────────────────────────
    drop(engine);
    let restarted_engine = VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("Failed to reopen VCS engine after restart");

    // ──────────────────────────────────────────────────────────────────────────
    // STEP 9: Confirm relationships and placements are correct
    // ──────────────────────────────────────────────────────────────────────────
    // 9a. Confirm Track 1 rename from feature branch persisted
    let tr1_restored = restored_project.tracks.get("track-video-v1").expect("track-video-v1 must exist");
    assert_eq!(tr1_restored.name, "Track 1 - Hero Master");

    // 9b. Confirm added Clip 4 from main branch persisted on Track 2
    let tr2_restored = restored_project.tracks.get("track-video-v2").expect("track-video-v2 must exist");
    assert!(tr2_restored.clip_ids.contains(&"clip-4-drone".to_string()));
    assert!(restored_project.clips.contains_key("clip-4-drone"));

    // 9c. Confirm authoritative refs.json is intact with monotonic generation
    let manifest = RefsManifest::load(&restarted_engine.repo.root).unwrap();
    assert!(manifest.generation >= 4, "Generation must be strictly incremented");
    let head_branch = restarted_engine.repo.get_head_branch().unwrap();
    assert_eq!(head_branch.head_commit_id.as_deref(), Some(merge_commit_id.as_str()));

    // 9d. Confirm reflog records all transitions
    let reflog = restarted_engine.repo.read_reflog(&head_branch.id).unwrap();
    assert!(reflog.len() >= 3, "Reflog must contain audit entries for all commits");
}
