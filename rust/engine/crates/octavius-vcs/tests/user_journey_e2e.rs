//! End-to-End Acceptance QA Suite for Octavius Version Control System.

use octavius_core::fixtures::create_test_project;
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

    // 1. REPOSITORY CREATION & INITIALIZATION
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("Failed to initialize VCS");
    let initial_branch = engine.repo.get_head_branch().unwrap();
    assert_eq!(initial_branch.name, "Main");
    assert!(initial_branch.head_commit_id.is_none());

    // 2. SAVE INITIAL VERSION (v1)
    let mut p1 = create_test_project("Feature Documentary");
    p1.id = proj_id.to_string();
    let dummy_thumb = b"FAKE_JPEG_THUMBNAIL_BYTES";
    let save_v1 = engine
        .save_version(&p1, Some("Initial Rough Cut".into()), Some("Lead Editor".into()), Some(dummy_thumb))
        .expect("Failed to save initial version");
    assert!(save_v1.is_new);
    assert_eq!(save_v1.summary.sequence_number, 1);
    let v1_commit_id = save_v1.commit_id;
    assert_eq!(engine.repo.read_thumbnail(&v1_commit_id).as_deref(), Some(&dummy_thumb[..]));

    // 3. DEDUPLICATION (Unchanged save is a no-op)
    let dup_save = engine.save_version(&p1, Some("Duplicate Save".into()), None, None).unwrap();
    assert!(!dup_save.is_new);
    assert_eq!(dup_save.commit_id, v1_commit_id);

    // 4. EDIT & SAVE v2
    let mut p2 = p1.clone();
    let mut broll_clip = p1.clips["clip-video-interview-1"].clone();
    broll_clip.id = "clip-broll-mountain".to_string();
    broll_clip.name = "Mountain B-Roll".to_string();
    broll_clip.display.from = 15000.0;
    broll_clip.display.to = 22000.0;
    p2.clips.insert("clip-broll-mountain".to_string(), broll_clip);
    p2.tracks.get_mut("track-video-v1").unwrap().clip_ids.push("clip-broll-mountain".to_string());
    let save_v2 = engine.save_version(&p2, Some("Added Mountain B-Roll".into()), None, None).unwrap();
    assert!(save_v2.is_new);
    let v2_commit_id = save_v2.commit_id;
    assert_eq!(save_v2.summary.diff_summary.clips_added, 1);

    // 5. BRANCHING: Create "Director-Cut"
    let branch_dir = engine.create_branch("Director-Cut", Some(v2_commit_id.clone()), Some("#FF6B6B".into())).unwrap();
    assert_eq!(branch_dir.name, "Director-Cut");
    assert_eq!(branch_dir.head_commit_id.as_deref(), Some(v2_commit_id.as_str()));

    // 6. EDIT & SAVE ON "Director-Cut"
    let switched_dir = engine.switch_branch(&branch_dir.id).unwrap().unwrap();
    assert_eq!(switched_dir.id, p2.id);
    let mut p_dir = p2.clone();
    if let Some(clip) = p_dir.clips.get_mut("clip-video-interview-1") {
        clip.trim.to -= 1000.0;
        clip.display.to -= 1000.0;
    }
    let save_dir_v3 = engine.save_version(&p_dir, Some("Paced interview tighter".into()), None, None).unwrap();
    assert!(save_dir_v3.is_new);
    let dir_commit_id = save_dir_v3.commit_id;

    // 7. SWITCH BACK TO "Main" & VERIFY RESTORATION
    let main_branch = engine.repo.list_branches().unwrap().into_iter().find(|b| b.name == "Main").unwrap();
    let restored_main = engine.switch_branch(&main_branch.id).unwrap().unwrap();
    assert_eq!(restored_main.clips.get("clip-video-interview-1").unwrap().display.to, p2.clips.get("clip-video-interview-1").unwrap().display.to);

    // 8. DAG GRAPH VIEW & LANES
    let graph = engine.get_graph_view().expect("Failed to generate graph view");
    assert_eq!(graph.nodes.len(), 3);
    assert_eq!(graph.active_branch_id, main_branch.id);
    let main_node = graph.nodes.iter().find(|n| n.commit_id == v2_commit_id).unwrap();
    assert_eq!(main_node.lane, 0);

    // 9. COMPARE CHANGES (Main vs Director-Cut)
    let diff = engine.compare_versions(&v2_commit_id, &dir_commit_id).unwrap();
    assert_eq!(diff.summary.clips_modified, 1);
    assert_eq!(diff.clip_diffs[0].clip_id, "clip-video-interview-1");

    // 10. PREVIEW VERSION WITHOUT ALTERING HEAD
    let previewed = engine.preview_version(&v1_commit_id).unwrap();
    assert!(!previewed.clips.contains_key("clip-broll-mountain"));
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id.as_deref(), Some(v2_commit_id.as_str()));

    // 11. RESTORE PREVIOUS VERSION (Forward Save)
    let restored_forward = engine.restore_version(&v1_commit_id, true).unwrap();
    assert!(!restored_forward.clips.contains_key("clip-broll-mountain"));
    let head_after_restore = engine.repo.get_head_branch().unwrap();
    let restore_commit = engine.repo.read_commit(head_after_restore.head_commit_id.as_ref().unwrap()).unwrap();
    assert_eq!(restore_commit.sequence_number, 3);

    // 12. COMBINE (Clean 3-Way Merge)
    let combine_res = engine.combine_branches(&dir_commit_id, None, None).unwrap();
    let clean_merge_commit_id: String;
    match combine_res {
        octavius_vcs::CombineResult::Success { commit_id, merged_project } => {
            clean_merge_commit_id = commit_id.clone();
            let merge_commit = engine.repo.read_commit(&commit_id).unwrap();
            assert_eq!(merge_commit.parents.len(), 2);
            assert_eq!(merge_commit.parents[1], dir_commit_id);
            assert_eq!(merged_project.clips.get("clip-video-interview-1").unwrap().display.to, p_dir.clips.get("clip-video-interview-1").unwrap().display.to);
        }
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => panic!("Unexpected conflicts: {:?}", conflicts),
    }

    // Multi-parent merge commits revert/pick against their FIRST PARENT
    // (operations/delta_apply.rs; git -m 1 semantics). The merge commit is
    // already incorporated in this branch, so cherry-picking it is refused by
    // the ancestry guard. Dedicated multi-parent coverage lives in
    // `delta_apply_test.rs` (revert/pick an on-branch merge commit there):
    assert_eq!(octavius_vcs::VcsOperations::cherry_pick(&engine.repo, &clean_merge_commit_id, None, None).unwrap_err().kind(), std::io::ErrorKind::InvalidInput);

    // 13. COMBINE WITH CONFLICT RESOLUTION
    let branch_alt = engine.create_branch("Alt-Pacing", Some(v2_commit_id.clone()), None).unwrap();
    let _ = engine.switch_branch(&branch_alt.id).unwrap();
    let mut p_alt = p2.clone();
    p_alt.clips.get_mut("clip-video-interview-1").unwrap().display.from = 3000.0;
    let save_alt = engine.save_version(&p_alt, Some("Alt Pacing Start".into()), None, None).unwrap();

    let _ = engine.switch_branch(&main_branch.id).unwrap();
    let mut p_main_conflict = engine.preview_version(&engine.repo.get_head_branch().unwrap().head_commit_id.unwrap()).unwrap();
    p_main_conflict.clips.get_mut("clip-video-interview-1").unwrap().display.from = 2500.0;
    let _ = engine.save_version(&p_main_conflict, Some("Main Pacing Start".into()), None, None).unwrap();

    // Test Stale-HEAD rejection
    assert_eq!(engine.combine_branches(&save_alt.commit_id, None, Some("stale_base")).unwrap_err().kind(), std::io::ErrorKind::WouldBlock);

    // Combine Alt-Pacing into Main -> Detect Conflict
    let conflict_combine = engine.combine_branches(&save_alt.commit_id, None, None).unwrap();
    let mut resolution_map = ConflictResolutionMap { choices: std::collections::HashMap::new() };
    match conflict_combine {
        octavius_vcs::CombineResult::Success { .. } => panic!("Expected conflict"),
        octavius_vcs::CombineResult::Conflict { ref conflicts, .. } => {
            assert!(!conflicts.is_empty());
            for c in conflicts {
                resolution_map.choices.insert(c.conflict_id.clone(), ResolutionChoice::Theirs);
            }
        }
    }

    let resolved_combine = engine.combine_branches(&save_alt.commit_id, Some(&resolution_map), None).unwrap();
    match resolved_combine {
        octavius_vcs::CombineResult::Success { merged_project, .. } => {
            assert_eq!(merged_project.clips.get("clip-video-interview-1").unwrap().display.from, 3000.0);
        }
        octavius_vcs::CombineResult::Conflict { .. } => panic!("Expected resolved merge to succeed"),
    }

    // 14. MILESTONES (§10.1.1, §10.6, Invariant I16)
    let milestone = engine.create_milestone(&v1_commit_id, "Picture Lock", Some("Approved".into()), Some("#FFD166".into()), true).unwrap();
    assert_eq!(milestone.name, "Picture Lock");
    assert!(milestone.protected);
    assert_eq!(engine.repo.list_milestones().unwrap().len(), 1);
    // Invariant I16: Protected milestone cannot be deleted directly
    assert!(engine.delete_milestone(&milestone.id).is_err());
    // Unprotect milestone then delete
    engine.unprotect_milestone(&milestone.id).unwrap();
    engine.delete_milestone(&milestone.id).unwrap();
    assert!(engine.repo.list_milestones().unwrap().is_empty());

    // 15. ROLLBACK BRANCH WITH SAFETY REFERENCE
    let _ = engine.rollback_branch(&main_branch.id, &v2_commit_id).unwrap();
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id.as_deref(), Some(v2_commit_id.as_str()));
    assert!(engine.repo.root.join("refs/safety").exists());

    // 16. REPOSITORY INTEGRITY & MAINTENANCE
    let report = engine.verify_integrity().unwrap();
    assert!(report.is_healthy && report.corrupt_commits.is_empty() && report.corrupt_snapshots.is_empty());
    let gc_report = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();
    assert!(gc_report.reachable_commits > 0 && gc_report.reachable_snapshots > 0);
}
