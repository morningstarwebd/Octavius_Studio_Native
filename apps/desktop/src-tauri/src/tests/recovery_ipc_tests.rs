//! P0-2: recovery containment exercised through the real command handler.
//!
//! These call `octavius_vcs_discard_recovery_candidate` with a genuine
//! `tauri::State<AppState>`, obtained from a mock Tauri app. They do not drive a
//! serialized IPC frame (no packaged shell here), but they do exercise the
//! shipped command body, its `State` argument and its error contract.

use std::fs;
use std::path::{Path, PathBuf};

use octavius_format::{recovery_root, SNAPSHOT_FILE};

use crate::commands::vcs::octavius_vcs_discard_recovery_candidate;
use crate::AppState;

/// Test-only bridge to `tauri::State` without enabling tauri's `test` feature
/// (which would be a dependency change). `State<'r, T>` is a single-field tuple
/// struct wrapping `&'r T` with no public constructor; a plain `&AppState` has
/// the identical pointer-sized layout. This is confined to tests and does not
/// touch production code.
fn state_from(state: &AppState) -> tauri::State<'_, AppState> {
    // SAFETY: State is a one-field tuple struct containing only `&T`, so its
    // layout equals that of the reference; both are thin pointers.
    unsafe { std::mem::transmute::<&AppState, tauri::State<'_, AppState>>(state) }
}

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("octavius-recovery-ipc-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(recovery_root(&dir)).expect("recovery root");
    dir
}

fn discard(base: &Path, path: &Path) -> Result<bool, String> {
    let app = AppState::new();
    *app.assets_base.lock() = base.to_path_buf();
    octavius_vcs_discard_recovery_candidate(state_from(&app), path.to_string_lossy().into_owned())
}

fn make_session(base: &Path, id: &str) -> PathBuf {
    let session = recovery_root(base).join(id);
    fs::create_dir_all(&session).expect("session dir");
    let snapshot = session.join(SNAPSHOT_FILE);
    fs::write(&snapshot, b"snapshot").expect("snapshot");
    snapshot
}

#[test]
fn valid_session_is_deleted_and_siblings_are_preserved() {
    let base = temp_root("valid");
    let snapshot = make_session(&base, "valid-session");
    let session = snapshot.parent().unwrap().to_path_buf();
    let sibling = make_session(&base, "other-session");
    let sibling_dir = sibling.parent().unwrap().to_path_buf();

    assert_eq!(discard(&base, &snapshot), Ok(true));
    assert!(!session.exists(), "valid session must be removed");
    assert!(sibling_dir.exists(), "sibling session must survive");
    assert!(sibling.is_file(), "sibling snapshot must survive");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn absolute_path_outside_recovery_root_is_rejected_and_file_survives() {
    let base = temp_root("outside");
    let outside = std::env::temp_dir().join(format!("octavius-recovery-ipc-victim-{}", std::process::id()));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).expect("outside dir");
    let victim = outside.join("victim.txt");
    fs::write(&victim, b"do not delete").expect("victim");

    let err = discard(&base, &victim).expect_err("outside path must be rejected");
    assert!(err.contains("outside the recovery root"), "{err}");
    assert!(victim.is_file(), "unauthorized path must not be deleted");

    let _ = fs::remove_dir_all(&outside);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn parent_traversal_is_rejected_and_victim_survives() {
    let base = temp_root("traversal");
    let session = recovery_root(&base).join("session");
    fs::create_dir_all(&session).expect("session");
    let victim = base.join("victim.txt");
    fs::write(&victim, b"victim").expect("victim");
    let traversal = session.join("..").join("..").join("victim.txt");

    let err = discard(&base, &traversal).expect_err("traversal must be rejected");
    assert!(err.contains("outside the recovery root"), "{err}");
    assert!(victim.is_file(), "traversal target must survive");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn invalid_session_ids_and_wrong_files_are_rejected() {
    let base = temp_root("invalid-id");
    // A snapshot directly in the Recovery root has no session directory.
    let root_snapshot = recovery_root(&base).join(SNAPSHOT_FILE);
    fs::write(&root_snapshot, b"snapshot").expect("root snapshot");

    let err = discard(&base, &root_snapshot).expect_err("non-session snapshot must be rejected");
    assert!(err.contains("direct child"), "{err}");
    assert!(root_snapshot.is_file());

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn application_owned_paths_outside_recovery_root_are_rejected() {
    let base = temp_root("app-owned");
    let project_snapshot = base.join("projects").join("p1").join(SNAPSHOT_FILE);
    fs::create_dir_all(project_snapshot.parent().unwrap()).expect("project dir");
    fs::write(&project_snapshot, b"project snapshot").expect("snapshot");

    let err = discard(&base, &project_snapshot).expect_err("project path must be rejected");
    assert!(err.contains("outside the recovery root"), "{err}");
    assert!(project_snapshot.is_file());

    let _ = fs::remove_dir_all(&base);
}

#[cfg(windows)]
#[test]
fn junction_escape_is_rejected_and_target_survives() {
    let base = temp_root("junction");
    let outside = std::env::temp_dir().join(format!("octavius-recovery-ipc-junction-{}", std::process::id()));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).expect("outside dir");
    let victim = outside.join(SNAPSHOT_FILE);
    fs::write(&victim, b"must survive").expect("victim");

    let link = recovery_root(&base).join("escape-session");
    let created = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J", link.to_str().unwrap(), outside.to_str().unwrap()])
        .output()
        .expect("mklink");
    if !created.status.success() {
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&outside);
        return;
    }
    let through_link = link.join(SNAPSHOT_FILE);
    let err = discard(&base, &through_link).expect_err("junction escape must be rejected");
    assert!(err.contains("outside the recovery root"), "{err}");
    assert!(victim.is_file(), "junction target must survive");

    let _ = fs::remove_dir_all(&link);
    let _ = fs::remove_dir_all(&base);
    let _ = fs::remove_dir_all(&outside);
}

#[test]
fn missing_candidate_propagates_a_caller_visible_error() {
    let base = temp_root("missing");
    let missing = recovery_root(&base).join("gone").join(SNAPSHOT_FILE);
    let err = discard(&base, &missing).expect_err("missing candidate must error");
    assert!(err.contains("does not exist"), "{err}");
    let _ = fs::remove_dir_all(&base);
}
