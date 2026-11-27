//! Negative tests for the recovery scanner's deletion contract.
//!
//! A scan is a read-oriented operation: it must never destroy a real crash
//! snapshot, even when metadata is corrupt or marked `clean_exit: true`.

use std::fs;

use octavius_format::{
    recovery_root, scan_recovery_candidates, SessionMeta, SESSION_META_FILE, SNAPSHOT_FILE,
};

fn temp_root(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("octavius-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// A real crash snapshot must survive a scan even when its metadata cannot be
/// parsed. The scanner used to delete the whole session directory whenever
/// metadata was unreadable.
#[test]
fn scan_preserves_snapshot_when_metadata_is_corrupt() {
    let temp_dir = temp_root("scan-corrupt-meta");
    let session_dir = recovery_root(&temp_dir).join("crashed-corrupt-meta");
    fs::create_dir_all(&session_dir).expect("session dir");
    fs::write(session_dir.join(SESSION_META_FILE), b"{ not valid json").expect("meta");
    let snapshot = session_dir.join(SNAPSHOT_FILE);
    fs::write(&snapshot, b"{\"important\":\"crash snapshot\"}").expect("snapshot");

    let candidates = scan_recovery_candidates(&temp_dir, None);
    assert!(candidates.is_empty(), "corrupt metadata must not yield a candidate");
    assert!(
        snapshot.is_file(),
        "a scan must never delete a directory that still holds a snapshot"
    );

    let _ = fs::remove_dir_all(&temp_dir);
}

/// `clean_exit: true` next to a leftover snapshot must not destroy the
/// snapshot either. `mark_clean` normally removes it, but a failed removal
/// must leave recoverable bytes on disk, not delete them.
#[test]
fn scan_preserves_snapshot_when_clean_exit_is_true() {
    let temp_dir = temp_root("scan-clean-exit");
    let session_dir = recovery_root(&temp_dir).join("clean-exit-with-snapshot");
    fs::create_dir_all(&session_dir).expect("session dir");
    let meta = SessionMeta {
        session_id: "clean-exit-with-snapshot".to_string(),
        pid: 0,
        started_unix_ms: 1,
        updated_unix_ms: 2,
        revision: 7,
        project_id: "proj-clean".to_string(),
        project_name: "Clean Exit".to_string(),
        project_path: None,
        clean_exit: true,
    };
    fs::write(
        session_dir.join(SESSION_META_FILE),
        serde_json::to_vec(&meta).expect("serialize meta"),
    )
    .expect("meta");
    let snapshot = session_dir.join(SNAPSHOT_FILE);
    fs::write(&snapshot, b"{\"important\":\"leftover snapshot\"}").expect("snapshot");

    let candidates = scan_recovery_candidates(&temp_dir, None);
    assert!(candidates.is_empty(), "clean exit must not be offered for recovery");
    assert!(
        snapshot.is_file(),
        "a clean-exit flag must never be used as a delete trigger for a real snapshot"
    );

    let _ = fs::remove_dir_all(&temp_dir);
}

/// Positive control: a genuinely empty stale session directory is still
/// removed, so the fix must not turn the scanner into a no-op cleaner.
#[test]
fn scan_still_removes_empty_stale_session_directory() {
    let temp_dir = temp_root("scan-empty-dir");
    let empty = recovery_root(&temp_dir).join("truly-empty-session");
    fs::create_dir_all(&empty).expect("session dir");

    let candidates = scan_recovery_candidates(&temp_dir, None);
    assert!(candidates.is_empty());
    assert!(!empty.exists(), "empty stale directories must still be cleaned");

    let _ = fs::remove_dir_all(&temp_dir);
}
