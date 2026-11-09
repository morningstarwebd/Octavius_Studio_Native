//! Reference lifecycle, milestone immutability, and reflog tests (§10.1.1, §10.6, §15.14, Task 4.3).

use octavius_vcs::objects::ReflogEntry;
use octavius_vcs::repository::refs_manifest::{HeadRef, RefsManifest};
use octavius_vcs::repository::Repository;
use std::fs;
use std::path::PathBuf;

fn temp_repo_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("octavius-ref-lifecycle-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn test_milestone_creation_and_protection_immutability() {
    let proj_dir = temp_repo_dir("milestone-prot");
    let repo = Repository::init(&proj_dir, "proj-milestone-test").unwrap();
    let commit_id = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    // 1. Create protected milestone with tags
    let m_prot = repo
        .create_milestone_with_tags(
            commit_id,
            "v1.0.0-gold",
            true,
            Some("Protected Release Candidate"),
            vec!["release".into(), "gold".into()],
        )
        .unwrap();

    assert!(m_prot.protected);
    assert_eq!(m_prot.name, "v1.0.0-gold");
    assert_eq!(m_prot.commit_id, commit_id);

    // Verify milestone projection files exist on disk
    let m_ref_proj = repo.root.join("refs/milestones").join(&m_prot.id);
    let m_meta_proj = repo.root.join("refs/milestones").join(format!("{}.meta.json", m_prot.id));
    assert!(m_ref_proj.is_file(), "Milestone ref projection must exist");
    assert!(m_meta_proj.is_file(), "Milestone meta projection must exist");
    assert_eq!(fs::read_to_string(&m_ref_proj).unwrap(), commit_id);

    // 2. Invariant I16: Attempting to delete protected milestone must be refused
    let del_res = repo.delete_milestone(&m_prot.id);
    assert!(del_res.is_err(), "Protected milestone deletion must fail closed");
    assert_eq!(del_res.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);

    // Verify milestone is still present
    let list = repo.list_milestones().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].protected);

    // 3. Create unprotected milestone and verify it can be deleted
    let m_temp = repo
        .create_milestone_with_tags(commit_id, "draft-1", false, None, vec![])
        .unwrap();
    assert!(!m_temp.protected);

    let list2 = repo.list_milestones().unwrap();
    assert_eq!(list2.len(), 2);

    assert!(repo.delete_milestone(&m_temp.id).is_ok());
    let list3 = repo.list_milestones().unwrap();
    assert_eq!(list3.len(), 1);
    assert_eq!(list3[0].id, m_prot.id);

    let _ = fs::remove_dir_all(&proj_dir);
}

#[test]
fn test_head_reference_validity_invariant_i15() {
    let proj_dir = temp_repo_dir("head-validity");
    let repo = Repository::init(&proj_dir, "proj-head-test").unwrap();
    let mut manifest = RefsManifest::load(&repo.root).unwrap();

    // Valid attached head
    assert!(manifest.validate_head_ref().is_ok());

    // Valid detached head
    manifest.head = HeadRef {
        branch: None,
        detached_commit: Some("deadbeef".to_string()),
    };
    assert!(manifest.validate_head_ref().is_ok());

    // Missing branch violation
    manifest.head = HeadRef {
        branch: Some("non_existent_branch_xyz".to_string()),
        detached_commit: None,
    };
    let err_missing = manifest.validate_head_ref();
    assert!(err_missing.is_err(), "HEAD pointing to non-existent branch must fail");

    // Both branch and detached commit specified violation
    manifest.head = HeadRef {
        branch: Some("main".to_string()),
        detached_commit: Some("deadbeef".to_string()),
    };
    let err_both = manifest.validate_head_ref();
    assert!(err_both.is_err(), "HEAD specifying both branch and detached commit must fail");

    // Neither specified violation
    manifest.head = HeadRef {
        branch: None,
        detached_commit: None,
    };
    let err_none = manifest.validate_head_ref();
    assert!(err_none.is_err(), "HEAD specifying neither must fail");

    let _ = fs::remove_dir_all(&proj_dir);
}

#[test]
fn test_reflog_branch_and_head_audit_trail() {
    let proj_dir = temp_repo_dir("reflog-trail");
    let repo = Repository::init(&proj_dir, "proj-reflog-test").unwrap();

    // 1. Branch reflog
    let entry1 = ReflogEntry {
        timestamp: 1700000000,
        old_commit_id: None,
        new_commit_id: Some("commit_1".to_string()),
        action: "commit: initial".to_string(),
        message: Some("Initial commit".to_string()),
    };
    repo.append_reflog("main", &entry1).unwrap();

    let entry2 = ReflogEntry {
        timestamp: 1700000100,
        old_commit_id: Some("commit_1".to_string()),
        new_commit_id: Some("commit_2".to_string()),
        action: "commit: feature".to_string(),
        message: Some("Second commit".to_string()),
    };
    repo.append_reflog("main", &entry2).unwrap();

    let branch_logs = repo.read_reflog("main").unwrap();
    assert_eq!(branch_logs.len(), 2);
    assert_eq!(branch_logs[0], entry1);
    assert_eq!(branch_logs[1], entry2);

    // 2. HEAD reflog
    let head_entry = ReflogEntry {
        timestamp: 1700000200,
        old_commit_id: Some("commit_2".to_string()),
        new_commit_id: Some("commit_3".to_string()),
        action: "checkout: moving to detached HEAD".to_string(),
        message: None,
    };
    repo.append_head_reflog(&head_entry).unwrap();

    let head_logs = repo.read_head_reflog().unwrap();
    assert_eq!(head_logs.len(), 1);
    assert_eq!(head_logs[0], head_entry);

    let _ = fs::remove_dir_all(&proj_dir);
}

#[test]
fn test_safety_reference_lifecycle_and_reflog_audit() {
    let proj_dir = temp_repo_dir("safety-lifecycle");
    let repo = Repository::init(&proj_dir, "proj-safety-test").unwrap();
    let commit_id = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let fake_commit_id = "feedfacefeedfacefeedfacefeedfacefeedfacefeedfacefeedfacefeedface";

    let commit_dir = repo.root.join("objects/commits/01");
    fs::create_dir_all(&commit_dir).unwrap();
    fs::write(
        commit_dir.join("23456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.json"),
        b"{}",
    )
    .unwrap();

    // 1. Rejection of invalid commit ID
    let err_invalid = repo.create_safety_ref("safety_1", fake_commit_id, "test rollback", None);
    assert!(err_invalid.is_err(), "Target commit does not exist, must fail closed");

    // 2. Successful creation of safety ref
    let sref = repo
        .create_safety_ref("safety_1", commit_id, "pre-merge backup", None)
        .unwrap();
    assert_eq!(sref.commit, commit_id);
    assert_eq!(sref.reason, "pre-merge backup");

    let proj_file = repo.root.join("refs/safety/safety_1");
    assert!(proj_file.is_file());
    assert_eq!(fs::read_to_string(&proj_file).unwrap(), commit_id);

    // 3. Move safety ref to a new commit
    let commit_id2 = "123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0";
    let commit_dir2 = repo.root.join("objects/commits/12");
    fs::create_dir_all(&commit_dir2).unwrap();
    fs::write(
        commit_dir2.join("3456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef0.json"),
        b"{}",
    )
    .unwrap();

    let moved = repo.move_safety_ref("safety_1", commit_id2, "re-targeted").unwrap();
    assert_eq!(moved.commit, commit_id2);
    assert_eq!(fs::read_to_string(&proj_file).unwrap(), commit_id2);

    // 4. Verify reflog contains creation and move audits
    let safety_logs = repo.read_safety_reflog("safety_1").unwrap();
    assert_eq!(safety_logs.len(), 2);
    assert_eq!(safety_logs[0].action, "safety_create");
    assert_eq!(safety_logs[1].action, "safety_move");
    assert_eq!(safety_logs[1].old_commit_id.as_deref(), Some(commit_id));
    assert_eq!(safety_logs[1].new_commit_id.as_deref(), Some(commit_id2));

    // 5. Delete safety ref
    assert!(repo.delete_safety_ref("safety_1").is_ok());
    assert!(!proj_file.exists());
    let list = repo.list_safety_refs().unwrap();
    assert!(list.is_empty());

    let _ = fs::remove_dir_all(&proj_dir);
}

#[test]
fn test_milestone_protection_persists_across_restart() {
    let proj_dir = temp_repo_dir("milestone-restart");
    let repo = Repository::init(&proj_dir, "proj-milestone-restart").unwrap();
    let commit_id = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    let m = repo
        .create_milestone_with_tags(commit_id, "v2.0-locked", true, None, vec!["v2".into()])
        .unwrap();

    // Fresh repository open (simulating restart)
    let repo2 = Repository::open(&proj_dir).unwrap();
    let milestones = repo2.list_milestones().unwrap();
    assert_eq!(milestones.len(), 1);
    assert!(milestones[0].protected);

    // Deletion still forbidden
    assert!(repo2.delete_milestone(&m.id).is_err());

    let _ = fs::remove_dir_all(&proj_dir);
}

fn repo_root(proj_dir: &std::path::Path, id: &str) -> PathBuf {
    proj_dir.join(".octavius-vcs").join("objects").join("commits").join(&id[..2]).join(format!("{}.json", &id[2..]))
}

fn write_test_commit(repo_dir: &std::path::Path, tag: &str, seq: u32) -> String {
    let payload = format!(
        "{{\"format\":\"octavius.commit\",\"schema_version\":1,\"parents\":[],\"snapshot_id\":\"{:0>64}\",\"created_at\":0,\"message\":\"test-{tag}\",\"author\":null,\"project_schema_version\":1,\"application_version\":\"test\",\"branch_id\":\"test-branch\",\"sequence_number\":{seq},\"render_manifest_id\":null,\"order_decisions_id\":null}}",
        "0".repeat(64),
        seq = seq,
    );
    let bytes = payload.into_bytes();
    let id = octavius_vcs::canonical::sha256_hex(&bytes);
    let sub = repo_dir.join("objects/commits").join(&id[..2]);
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join(format!("{}.json", &id[2..])), &bytes).unwrap();
    id
}

#[test]
fn test_gc_milestone_reachability_protected_and_unprotected_across_reopen() {
    let proj_dir = temp_repo_dir("gc-milestone-semantics");
    let repo = Repository::init(&proj_dir, "proj-gc-milestone").unwrap();
    let commit_a = write_test_commit(&repo.root, "a", 1);
    let commit_b = write_test_commit(&repo.root, "b", 2);

    // 1. Both unprotected and protected milestones are GC roots while present in RefsManifest (A 10.1.1)
    let m_unprot = repo.create_milestone(&commit_a, "draft-milestone", false, None).unwrap();
    let m_prot = repo.create_milestone(&commit_b, "v1.0-release", true, None).unwrap();

    // 2. Reopen repository from disk (simulating restart)
    let repo_reopened = Repository::open(&proj_dir).unwrap();
    let milestones = repo_reopened.list_milestones().unwrap();
    assert_eq!(milestones.len(), 2);

    // 3. Run GC: both milestones protect their target commits
    let report1 = octavius_vcs::maintenance::gc::garbage_collect(
        &repo_reopened,
        std::time::Duration::ZERO,
        false,
    )
    .unwrap();
    let path_a = repo_root(&proj_dir, &commit_a);
    let path_b = repo_root(&proj_dir, &commit_b);

    assert!(report1.reachable_commits >= 2);
    assert!(path_a.is_file());
    assert!(path_b.is_file());

    // 4. Deleting protected milestone is refused (Invariant I16)
    assert!(repo_reopened.delete_milestone(&m_prot.id).is_err());

    // 5. Deleting unprotected milestone removes entry from RefsManifest
    assert!(repo_reopened.delete_milestone(&m_unprot.id).is_ok());

    // 6. Run GC: commit_a is pruned, commit_b remains protected
    let report2 = octavius_vcs::maintenance::gc::garbage_collect(
        &repo_reopened,
        std::time::Duration::ZERO,
        false,
    )
    .unwrap();
    assert_eq!(report2.pruned_commits, 1);
    assert!(!path_a.exists());
    assert!(path_b.is_file());

    // 7. Fresh reopen verifies final state
    let repo_final = Repository::open(&proj_dir).unwrap();
    let ms_final = repo_final.list_milestones().unwrap();
    assert_eq!(ms_final.len(), 1);
    assert_eq!(ms_final[0].id, m_prot.id);

    let _ = fs::remove_dir_all(&proj_dir);
}
