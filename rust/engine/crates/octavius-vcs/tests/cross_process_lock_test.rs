//! Multi-process exclusive repository lock integration tests (§10.6, §10.8, §10.9).
//!
//! Spawns real OS child processes to prove that lock ownership is strictly tied to
//! OS kernel-managed file handles, rejecting concurrent mutations, releasing handles
//! on forced termination, and blocking GC during active transactions.

use octavius_vcs::transaction::RepoLock;
use octavius_vcs::{VcsEngine, VcsMaintenance};
use std::fs;
use std::path::Path;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::Duration;
use tempfile::tempdir;

#[test]
fn subprocess_lock_worker() {
    let Ok(action) = std::env::var("OCTAVIUS_LOCK_ACTION") else {
        return;
    };
    let repo_dir = std::env::var("OCTAVIUS_LOCK_REPO").unwrap();
    let repo_root = Path::new(&repo_dir).join(".octavius-vcs");
    let ready_file = Path::new(&repo_dir).join("child_ready.flag");

    match action.as_str() {
        "hold_and_sleep" => {
            let _lock = RepoLock::acquire(&repo_root, "child_holder").expect("Child acquire");
            fs::write(&ready_file, b"ready").unwrap();
            sleep(Duration::from_secs(10));
        }
        "hold_and_exit" => {
            let _lock = RepoLock::acquire(&repo_root, "child_quick").expect("Child acquire");
            fs::write(&ready_file, b"ready").unwrap();
            sleep(Duration::from_millis(50));
            std::process::exit(0);
        }
        "hold_and_abort" => {
            let _lock = RepoLock::acquire(&repo_root, "child_abort").expect("Child acquire");
            fs::write(&ready_file, b"ready").unwrap();
            sleep(Duration::from_millis(50));
            std::process::exit(88);
        }
        _ => std::process::exit(1),
    }
}

fn spawn_lock_worker(action: &str, repo_path: &Path) -> Child {
    let exe = std::env::current_exe().expect("test binary path");
    Command::new(exe)
        .arg("--exact")
        .arg("subprocess_lock_worker")
        .arg("--nocapture")
        .env("OCTAVIUS_LOCK_ACTION", action)
        .env("OCTAVIUS_LOCK_REPO", repo_path.to_str().unwrap())
        .spawn()
        .expect("spawn lock worker")
}

fn wait_for_child_ready(repo_path: &Path) {
    let flag = repo_path.join("child_ready.flag");
    for _ in 0..50 {
        if flag.exists() {
            return;
        }
        sleep(Duration::from_millis(20));
    }
    panic!("Child process failed to signal ready within 1s");
}

#[test]
fn test_cross_process_exclusive_lock_and_concurrent_rejection() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_xproc_lock").unwrap();

    // 1. Spawn child process to acquire and hold OS lock
    let mut child = spawn_lock_worker("hold_and_sleep", dir.path());
    wait_for_child_ready(dir.path());

    // 2. Parent process attempts to acquire lock concurrently -> MUST fail with WouldBlock
    let parent_res = RepoLock::acquire(&engine.repo.root, "parent_attempt");
    assert!(parent_res.is_err());
    assert_eq!(
        parent_res.err().unwrap().kind(),
        std::io::ErrorKind::WouldBlock,
        "Parent process must be rejected with WouldBlock while child holds kernel lock"
    );

    // 3. Kill child process abruptly
    let _ = child.kill();
    let _ = child.wait();

    // 4. Once child process terminates, OS kernel releases file handle -> Parent acquires successfully
    let parent_lock_after = RepoLock::acquire(&engine.repo.root, "parent_after_kill");
    assert!(parent_lock_after.is_ok(), "Lock must be immediately re-acquirable once process dies");
}

#[test]
fn test_cross_process_lock_released_on_normal_exit() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_xproc_exit").unwrap();

    let mut child = spawn_lock_worker("hold_and_exit", dir.path());
    let status = child.wait().unwrap();
    assert!(status.success());

    // Lock must be released cleanly after normal exit
    let lock = RepoLock::acquire(&engine.repo.root, "parent_clean");
    assert!(lock.is_ok());
}

#[test]
fn test_cross_process_lock_released_on_forced_termination() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_xproc_abort").unwrap();

    let mut child = spawn_lock_worker("hold_and_abort", dir.path());
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(88));

    // Lock must be immediately free without any timestamp-based heuristic
    let lock = RepoLock::acquire(&engine.repo.root, "parent_after_abort");
    assert!(lock.is_ok(), "Kernel handle cleanup must allow immediate lock re-acquisition");
}

#[test]
fn test_cross_process_gc_rejected_while_child_holds_lock() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_xproc_gc").unwrap();

    let mut child = spawn_lock_worker("hold_and_sleep", dir.path());
    wait_for_child_ready(dir.path());

    // Garbage collection in parent process must refuse to run if lock cannot be acquired
    let gc_res = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(3600), false);
    assert!(gc_res.is_err());
    assert_eq!(gc_res.err().unwrap().kind(), std::io::ErrorKind::WouldBlock);

    let _ = child.kill();
    let _ = child.wait();

    // After child dies, GC can acquire lock and succeed
    let gc_after = VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(3600), false);
    assert!(gc_after.is_ok());
}
