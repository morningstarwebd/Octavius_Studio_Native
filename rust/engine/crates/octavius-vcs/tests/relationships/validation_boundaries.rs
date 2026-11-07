//! Tests for relationship validation at all system boundaries (§7.6).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::objects::{CompressionCodec, SnapshotObject};
use octavius_vcs::relationships::validation::{validate_project_relationships, RelationshipValidationError};
use octavius_vcs::VcsEngine;
use tempfile::tempdir;

#[test]
fn test_orphaned_clip_rejected() {
    let mut project = create_test_project("orphaned_clip");
    // Clip points to non-existent track
    project.clips.get_mut("clip-video-interview-1").unwrap().track_id = "non-existent-track".to_string();

    let err = validate_project_relationships(&project).unwrap_err();
    match err {
        RelationshipValidationError::OrphanedClip { clip_id, track_id } => {
            assert_eq!(clip_id, "clip-video-interview-1");
            assert_eq!(track_id, "non-existent-track");
        }
        _ => panic!("Expected OrphanedClip error, got: {:?}", err),
    }
}

#[test]
fn test_dangling_clip_in_track_rejected() {
    let mut project = create_test_project("dangling_clip");
    // Track references non-existent clip ID
    project.tracks.get_mut("track-video-v1").unwrap().clip_ids.push("ghost-clip-404".to_string());

    let err = validate_project_relationships(&project).unwrap_err();
    match err {
        RelationshipValidationError::DanglingClipReference { track_id, clip_id } => {
            assert_eq!(track_id, "track-video-v1");
            assert_eq!(clip_id, "ghost-clip-404");
        }
        _ => panic!("Expected DanglingClipReference error, got: {:?}", err),
    }
}

#[test]
fn test_duplicate_clip_membership_rejected() {
    let mut project = create_test_project("duplicate_membership");
    // Place clip-video-interview-1 into both track-video-v1 and track-video-v2
    let clip_id = "clip-video-interview-1".to_string();
    project.tracks.get_mut("track-video-v2").unwrap().clip_ids.push(clip_id.clone());

    let err = validate_project_relationships(&project).unwrap_err();
    match err {
        RelationshipValidationError::DuplicateClipMembership { clip_id: c, track_ids } => {
            assert_eq!(c, clip_id);
            assert_eq!(track_ids.len(), 2);
        }
        _ => panic!("Expected DuplicateClipMembership error, got: {:?}", err),
    }
}

#[test]
fn test_sequence_track_membership_closure() {
    let mut project = create_test_project("seq_closure");
    let root_seq = project.root_sequence_id.clone();
    project.sequences.get_mut(&root_seq).unwrap().track_ids.push("ghost-track-999".to_string());

    let err = validate_project_relationships(&project).unwrap_err();
    match err {
        RelationshipValidationError::DanglingTrackReference { sequence_id, track_id } => {
            assert_eq!(sequence_id, root_seq);
            assert_eq!(track_id, "ghost-track-999");
        }
        _ => panic!("Expected DanglingTrackReference error, got: {:?}", err),
    }
}

#[test]
fn test_invalid_references_cannot_reach_persistence() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "save_closure_repo").unwrap();

    let mut project = create_test_project("save_boundary_closure");
    // Break relationship closure by injecting a dangling track reference in sequence
    let root_seq = project.root_sequence_id.clone();
    project.sequences.get_mut(&root_seq).unwrap().track_ids.push("dangling-track-id".to_string());

    let res = engine.save_version(&project, Some("Corrupt Project".into()), None, None);
    assert!(res.is_err(), "Saving structurally corrupt project must fail closed");
    let err_str = res.unwrap_err().to_string();
    assert!(
        err_str.contains("Relationship closure violation"),
        "Error must describe relationship closure violation: {}",
        err_str
    );
}

#[test]
fn test_corrupt_hydrated_snapshot_fails_closed() {
    let mut project = create_test_project("hydration_boundary");
    // Inject invalid relationship: clip points to non-existent track
    project.clips.get_mut("clip-video-interview-1").unwrap().track_id = "ghost-track".to_string();

    let bytes = serde_json::to_vec(&project).unwrap();
    let hash = octavius_vcs::sha256_hex(&bytes);
    let snapshot = SnapshotObject::new(&bytes, &hash, 1, 0, CompressionCodec::Zstd).unwrap();

    let decode_res = snapshot.decode_project();
    assert!(decode_res.is_err(), "Hydrating corrupt snapshot must fail closed");
    let err_str = decode_res.unwrap_err().to_string();
    assert!(
        err_str.to_lowercase().contains("relationship closure"),
        "Error must specify closure violation: {}",
        err_str
    );
}

#[test]
fn test_degraded_external_media_dependency_does_not_destroy_project_structure() {
    let mut project = create_test_project("degraded_media");
    // Point clip to external asset_id that does not exist in project.assets
    project.clips.get_mut("clip-video-interview-1").unwrap().asset_id = Some("missing-asset-uuid-offline".to_string());

    // Internal structural closure must still succeed (external media degradation is non-fatal for project topology)
    let res = validate_project_relationships(&project);
    assert!(res.is_ok(), "External media absence must not fail internal structural closure");
}

#[test]
fn test_branch_switch_rejects_invalid_relationship_graph() {
    let dir = tempdir().unwrap();
    let proj_id = "test_branch_switch_proj";
    let engine = VcsEngine::open_or_init(dir.path(), proj_id).unwrap();

    // 1. Initial valid project saved on Main
    let mut p1 = create_test_project("main_proj");
    p1.id = proj_id.to_string();
    let save_v1 = engine.save_version(&p1, Some("v1 on Main".into()), None, None).unwrap();
    let main_branch = engine.repo.get_head_branch().unwrap();
    assert_eq!(main_branch.name, "Main");

    // 2. Synthesize a commit on target branch pointing to a corrupt snapshot (orphaned clip)
    let mut corrupt_proj = p1.clone();
    corrupt_proj.clips.get_mut("clip-video-interview-1").unwrap().track_id = "non-existent-track".to_string();
    let corrupt_bytes = serde_json::to_vec(&corrupt_proj).unwrap();
    let corrupt_hash = octavius_vcs::sha256_hex(&corrupt_bytes);
    let corrupt_snapshot = SnapshotObject::new(&corrupt_bytes, &corrupt_hash, 1, 0, CompressionCodec::Zstd).unwrap();
    engine.repo.write_snapshot(&corrupt_snapshot).unwrap();

    let corrupt_commit = octavius_vcs::objects::CommitObject::create(
        vec![save_v1.commit_id.clone()],
        corrupt_hash,
        2,
        0,
        Some("Corrupt commit".into()),
        None,
        1,
        engine.repo.meta.application_version.clone(),
        "corrupt-branch-id".to_string(),
    );
    let corrupt_commit_id = corrupt_commit.id.clone();
    engine.repo.write_commit(&corrupt_commit).unwrap();

    // Create branch "Corrupt-Target" pointing to corrupt_commit
    let corrupt_branch = engine.create_branch("Corrupt-Target", Some(corrupt_commit_id), None).unwrap();

    // 3. Attempt to switch to Corrupt-Target: must fail closed
    let switch_res = engine.switch_branch(&corrupt_branch.id);
    assert!(switch_res.is_err(), "Branch switch to invalid relationship graph must fail closed");
    let err_msg = switch_res.unwrap_err().to_string();
    assert!(
        err_msg.to_lowercase().contains("relationship closure"),
        "Error must report relationship closure violation: {}",
        err_msg
    );

    // 4. Verify currently active branch remains 'Main' and HEAD has not moved
    let active_after_fail = engine.repo.get_head_branch().unwrap();
    assert_eq!(active_after_fail.id, main_branch.id);
    assert_eq!(active_after_fail.name, "Main");
    assert_eq!(active_after_fail.head_commit_id, Some(save_v1.commit_id.clone()));

    // 5. Restart engine and verify consistent state (no partially applied switch)
    let restarted = VcsEngine::open_or_init(dir.path(), proj_id).unwrap();
    let active_on_restart = restarted.repo.get_head_branch().unwrap();
    assert_eq!(active_on_restart.id, main_branch.id);
    assert_eq!(active_on_restart.name, "Main");
    assert_eq!(active_on_restart.head_commit_id, Some(save_v1.commit_id));
}

#[test]
fn test_branch_switch_succeeds_with_valid_relationship_graph() {
    let dir = tempdir().unwrap();
    let proj_id = "test_valid_switch_proj";
    let engine = VcsEngine::open_or_init(dir.path(), proj_id).unwrap();

    let mut p1 = create_test_project("main_proj");
    p1.id = proj_id.to_string();
    let save_v1 = engine.save_version(&p1, Some("v1 on Main".into()), None, None).unwrap();

    let branch = engine.create_branch("Feature-Valid", Some(save_v1.commit_id), None).unwrap();
    let switched = engine.switch_branch(&branch.id).unwrap().unwrap();
    assert_eq!(switched.id, p1.id);
    assert!(validate_project_relationships(&switched).is_ok());

    let active_branch = engine.repo.get_head_branch().unwrap();
    assert_eq!(active_branch.name, "Feature-Valid");
}
