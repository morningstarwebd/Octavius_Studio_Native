//! Concurrency and OS-level repository lock tests (§10.6, §10.8, §10.9).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::transaction::RepoLock;
use octavius_vcs::{VcsEngine, VcsMaintenance};
use std::time::Duration;
use tempfile::tempdir;

#[test]
fn test_os_repository_lock_prevents_concurrent_overlapping_transactions() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_lock").unwrap();

    // Acquire lock 1
    let lock1 = RepoLock::acquire(&engine.repo.root, "operation_1").unwrap();

    // Attempting to acquire lock 2 concurrently must fail closed
    let lock2_res = RepoLock::acquire(&engine.repo.root, "operation_2");
    assert!(lock2_res.is_err());
    assert_eq!(lock2_res.err().unwrap().kind(), std::io::ErrorKind::WouldBlock);

    // Drop lock 1
    drop(lock1);

    // Now acquiring lock 2 must succeed cleanly
    let lock2 = RepoLock::acquire(&engine.repo.root, "operation_2");
    assert!(lock2.is_ok());
}

#[test]
fn test_dirty_working_tree_branch_switch_refused() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_dirty").unwrap();

    // Create v1
    let p1 = create_test_project("Clean Base");
    engine.save_version(&p1, Some("v1".into()), None, None).unwrap();

    // Create branch 2
    engine.create_branch("feature", None, None).unwrap();

    // Write working file on disk representing uncommitted changes (dirty)
    let working_file = engine.repo.project_dir.join("proj_dirty.octavius");
    std::fs::write(&working_file, b"{\"name\": \"Uncommitted Edits Dirty\"}").unwrap();

    // Switching branch must be refused with WorkingTreeDirty error
    let res = engine.switch_branch("feature");
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(
        err_msg.contains("WorkingTreeDirty"),
        "Expected WorkingTreeDirty error, got: {err_msg}"
    );
}

#[test]
fn test_gc_refuses_when_repository_locked() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_gc_lock").unwrap();

    // Hold repository lock
    let _lock = RepoLock::acquire(&engine.repo.root, "in_flight_tx").unwrap();

    // GC must refuse to run if lock cannot be acquired (§10.9)
    let gc_res = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(3600), false);
    assert!(gc_res.is_err());
    assert_eq!(gc_res.err().unwrap().kind(), std::io::ErrorKind::WouldBlock);
}
