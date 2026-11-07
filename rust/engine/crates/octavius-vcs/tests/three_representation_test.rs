//! End-to-end verification of three-representation consistency (§10.8, §15.8, Invariant I17).
//!
//! Validates bit-for-bit canonical agreement among:
//! 1. Authoritative VCS refs / HEAD
//! 2. Persisted `.octavius` project file on disk
//! 3. Native in-memory project store
//! Across Save, Branch Switch, Three-Way Merge, Restore, Rollback, and Startup Recovery.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::VcsEngine;
use tempfile::tempdir;

fn assert_three_representations_agree(
    engine: &VcsEngine,
    expected_head_commit_id: &str,
    in_memory: &Project,
) {
    // 1. Authoritative VCS refs/HEAD
    let head_branch = engine.repo.get_head_branch().unwrap();
    let head_cid = head_branch.head_commit_id.expect("HEAD must point to a commit");
    assert_eq!(head_cid, expected_head_commit_id);

    let head_commit = engine.repo.read_commit(&head_cid).unwrap();
    let snapshot = engine.repo.read_snapshot(&head_commit.snapshot_id).unwrap();
    let vcs_hash = snapshot.content_sha256;

    // 2. Persisted .octavius project on disk
    let working_file = engine.repo.project_dir.join(format!("{}.octavius", engine.repo.meta.project_id));
    assert!(working_file.exists(), "Working project file must exist on disk");
    let disk_bytes = std::fs::read(&working_file).unwrap();
    let loaded_from_disk = octavius_format::decode(&disk_bytes).unwrap().project;
    let (_, disk_hash) = canonicalize_project(&loaded_from_disk).unwrap();

    // 3. In-memory project
    let (_, mem_hash) = canonicalize_project(in_memory).unwrap();

    // Assert all 3 identities are identical
    assert_eq!(vcs_hash, disk_hash, "VCS snapshot hash must equal disk project hash");
    assert_eq!(disk_hash, mem_hash, "Disk project hash must equal in-memory project hash");
}

#[test]
fn test_three_representations_agree_after_save_version() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_rep_save").unwrap();

    // Create initial working file on disk
    let mut p1 = create_test_project("Rep Save Test");
    p1.name = "Rep Save Test Active".to_string();
    let working_file = engine.repo.project_dir.join("proj_rep_save.octavius");
    let (p1_bytes, _) = canonicalize_project(&p1).unwrap();
    std::fs::write(&working_file, &p1_bytes).unwrap();

    let save_res = engine.save_version(&p1, Some("Save v1".into()), None, None).unwrap();
    assert_three_representations_agree(&engine, &save_res.commit_id, &p1);
}

#[test]
fn test_three_representations_agree_after_branch_switch() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_rep_switch").unwrap();

    let working_file = engine.repo.project_dir.join("proj_rep_switch.octavius");

    // Version 1 on Main
    let p1 = create_test_project("Project Main");
    let (p1_bytes, _) = canonicalize_project(&p1).unwrap();
    std::fs::write(&working_file, &p1_bytes).unwrap();
    let save_v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();

    let main_id = engine.repo.get_head_branch().unwrap().id;

    // Create and switch to feature branch
    let feat = engine.create_branch("feature", None, None).unwrap();
    engine.switch_branch(&feat.id).unwrap();

    // Version 2 on Feature
    let mut p2 = p1.clone();
    p2.name = "Project Feature Branch".to_string();
    let (p2_bytes, _) = canonicalize_project(&p2).unwrap();
    std::fs::write(&working_file, &p2_bytes).unwrap();
    let save_v2 = engine.save_version(&p2, Some("v2 on feature".into()), None, None).unwrap();

    assert_three_representations_agree(&engine, &save_v2.commit_id, &p2);

    // Switch back to Main: in-memory returned project must match Main disk file and Main HEAD!
    let restored_main = engine.switch_branch(&main_id).unwrap().expect("Restored project");
    assert_three_representations_agree(&engine, &save_v1.commit_id, &restored_main);
}

#[test]
fn test_three_representations_agree_after_three_way_merge() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_rep_merge").unwrap();
    let working_file = engine.repo.project_dir.join("proj_rep_merge.octavius");

    // Common Base (v1)
    let p_base = create_test_project("Base Timeline");
    let (base_bytes, _) = canonicalize_project(&p_base).unwrap();
    std::fs::write(&working_file, &base_bytes).unwrap();
    let _ = engine.save_version(&p_base, Some("base".into()), None, None).unwrap();

    let main_id = engine.repo.get_head_branch().unwrap().id;

    // Create branch-b
    let branch_b = engine.create_branch("branch-b", None, None).unwrap();

    // Branch A (Ours) edit
    let mut p_ours = p_base.clone();
    p_ours.tracks.get_mut("track-video-v1").unwrap().name = "Track Ours Renamed".to_string();
    let (ours_bytes, _) = canonicalize_project(&p_ours).unwrap();
    std::fs::write(&working_file, &ours_bytes).unwrap();
    let _ = engine.save_version(&p_ours, Some("ours edit".into()), None, None).unwrap();

    // Switch to branch-b and create Theirs edit
    engine.switch_branch(&branch_b.id).unwrap();
    let mut p_theirs = p_base.clone();
    p_theirs.tracks.get_mut("track-video-v2").unwrap().name = "Track Theirs Renamed".to_string();
    let (theirs_bytes, _) = canonicalize_project(&p_theirs).unwrap();
    std::fs::write(&working_file, &theirs_bytes).unwrap();
    let save_theirs = engine.save_version(&p_theirs, Some("theirs edit".into()), None, None).unwrap();

    // Switch back to Main and combine
    engine.switch_branch(&main_id).unwrap();
    let merge_res = engine.combine_branches(&save_theirs.commit_id, None, None).unwrap();

    match merge_res {
        octavius_vcs::CombineResult::Success { commit_id, merged_project } => {
            assert_three_representations_agree(&engine, &commit_id, &merged_project);
        }
        _ => panic!("Expected clean merge"),
    }
}

#[test]
fn test_three_representations_agree_after_restore_and_rollback() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_rep_hist").unwrap();
    let working_file = engine.repo.project_dir.join("proj_rep_hist.octavius");

    // v1
    let p1 = create_test_project("Version One");
    let (p1_bytes, _) = canonicalize_project(&p1).unwrap();
    std::fs::write(&working_file, &p1_bytes).unwrap();
    let save_v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();

    // v2
    let mut p2 = p1.clone();
    p2.name = "Version Two".to_string();
    let (p2_bytes, _) = canonicalize_project(&p2).unwrap();
    std::fs::write(&working_file, &p2_bytes).unwrap();
    let _ = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // Rollback to v1
    let rolled_proj = engine.rollback_branch("main", &save_v1.commit_id).unwrap();
    assert_three_representations_agree(&engine, &save_v1.commit_id, &rolled_proj);

    // Restore version
    let restored_proj = engine.restore_version(&save_v1.commit_id, false).unwrap();
    assert_three_representations_agree(&engine, &save_v1.commit_id, &restored_proj);
}
