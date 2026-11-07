//! Metadata, journal security, and stream bounded reading test suite (§10.1, §10.2, §15.8).

use octavius_vcs::migration::MigrationActiveMarker;
use octavius_vcs::repository::secure_path::{open_secure_file, verify_secure_path};
use octavius_vcs::repository::{reflog, VCS_DIR};
use octavius_vcs::transaction::event::TransactionEvent;
use octavius_vcs::transaction::intent::TransactionIntent;
use octavius_vcs::transaction::staging::StagingManager;
use octavius_vcs::VcsEngine;
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use tempfile::tempdir;

#[test]
fn test_reflog_streaming_bounded_line_rejection() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_reflog_bounded").unwrap();
    let repo_root = &engine.repo.root;

    let branch = "feature";
    let reflog_path = repo_root.join(format!("reflog/heads/{branch}"));
    fs::create_dir_all(reflog_path.parent().unwrap()).unwrap();

    // Write a line that exceeds MAX_REFLOG_LINE_BYTES (64 KiB)
    let mut file = File::create(&reflog_path).unwrap();
    let oversized_payload = "a".repeat(70 * 1024);
    writeln!(file, "{oversized_payload}").unwrap();

    let res = reflog::read_reflog(repo_root, branch);
    assert!(res.is_err(), "Oversized reflog line must fail closed");
    let err = res.unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    assert!(
        err.to_string().contains("Line exceeds limit"),
        "Error message should mention line limit, got: {err}"
    );
}

#[test]
fn test_journal_streaming_bounded_line_rejection() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_journal_bounded").unwrap();
    let repo_root = &engine.repo.root;

    let txn_id = "txn_oversized_test";
    let journal_path = TransactionEvent::journal_file_path(repo_root, txn_id);
    fs::create_dir_all(journal_path.parent().unwrap()).unwrap();

    // Write a line that exceeds MAX_JOURNAL_LINE_BYTES (64 KiB)
    let mut file = File::create(&journal_path).unwrap();
    let oversized_payload = "x".repeat(70 * 1024);
    writeln!(file, "{oversized_payload}").unwrap();

    let res = TransactionEvent::read_journal(repo_root, txn_id);
    assert!(res.is_err(), "Oversized journal line must fail closed");
    let err = res.unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    assert!(
        err.to_string().contains("Line exceeds limit"),
        "Error message should mention line limit, got: {err}"
    );
}

#[test]
fn test_metadata_readers_reject_path_traversal() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_traversal").unwrap();
    let repo_root = &engine.repo.root;

    let traversal_ids = ["../escaped", "..\\escaped", "subdir/../../escape"];
    for id in traversal_ids {
        assert!(TransactionEvent::read_journal(repo_root, id).is_err());
        assert!(TransactionIntent::load(repo_root, id).is_err());
        assert!(reflog::read_reflog(repo_root, id).is_err());
        assert!(reflog::read_safety_reflog(repo_root, id).is_err());
    }
}

#[test]
fn test_staging_manager_security_and_bounds() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_staging").unwrap();
    let repo_root = &engine.repo.root;

    let txn_id = "txn_stage_test";
    let staging_path = StagingManager::staging_file_path(repo_root, txn_id);
    fs::create_dir_all(staging_path.parent().unwrap()).unwrap();

    // Missing file fails NotFound
    let missing_res = StagingManager::read_staging(&staging_path, "anyhash");
    assert!(missing_res.is_err());
    assert_eq!(missing_res.unwrap_err().kind(), std::io::ErrorKind::NotFound);

    // Corrupted hash fails InvalidData
    fs::write(&staging_path, b"test staging content").unwrap();
    let mismatch_res = StagingManager::read_staging(&staging_path, "0000000000000000000000000000000000000000000000000000000000000000");
    assert!(mismatch_res.is_err());
    assert_eq!(mismatch_res.unwrap_err().kind(), std::io::ErrorKind::InvalidData);

    // Valid hash succeeds
    let correct_hash = octavius_vcs::canonical::sha256_hex(b"test staging content");
    let ok_res = StagingManager::read_staging(&staging_path, &correct_hash);
    assert!(ok_res.is_ok());
    assert_eq!(ok_res.unwrap(), b"test staging content");
}

#[test]
fn test_symlink_or_junction_escape_rejection() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_symlink").unwrap();
    let repo_root = &engine.repo.root;

    let outside_dir = tempdir().unwrap();
    let external_file = outside_dir.path().join("external_secret.json");
    fs::write(&external_file, b"{\"secret\": true}").unwrap();

    // Create a junction / link pointing outside the repo
    let link_dir = repo_root.join("external_link");
    let linked = create_junction_or_symlink(outside_dir.path(), &link_dir);

    if linked {
        let target_in_link = link_dir.join("external_secret.json");
        let res = verify_secure_path(repo_root, &target_in_link);
        assert!(
            res.is_err(),
            "Path via external junction/symlink must be rejected by verify_secure_path"
        );
        assert_eq!(res.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    }
}

#[test]
fn test_migration_active_marker_load_contract() {
    let dir = tempdir().unwrap();
    let root = dir.path().join(VCS_DIR);
    fs::create_dir_all(&root).unwrap();

    // Missing marker returns Ok(None)
    assert!(MigrationActiveMarker::load(&root).unwrap().is_none());

    // Corrupted marker returns Err(InvalidData)
    let marker_path = MigrationActiveMarker::marker_path(&root);
    fs::write(&marker_path, b"not valid json").unwrap();
    assert!(MigrationActiveMarker::load(&root).is_err());

    // Valid marker loads successfully
    let marker = MigrationActiveMarker {
        active: true,
        started_at: 1000,
        backup_path: root.join("backup"),
        source_version: 1,
        target_version: 2,
    };
    let bytes = serde_json::to_vec(&marker).unwrap();
    fs::write(&marker_path, &bytes).unwrap();
    let loaded = MigrationActiveMarker::load(&root).unwrap().unwrap();
    assert_eq!(loaded.started_at, 1000);
    assert_eq!(loaded.target_version, 2);
}

#[test]
fn test_open_secure_file_handle_size_and_reparse_check() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_handle_test").unwrap();
    let repo_root = &engine.repo.root;

    // Normal valid file opens and reports exact size from handle
    let valid_file = repo_root.join("transactions/test_file.dat");
    fs::create_dir_all(valid_file.parent().unwrap()).unwrap();
    fs::write(&valid_file, b"1234567890").unwrap();

    let (file, len) = open_secure_file(repo_root, &valid_file, 1024).unwrap();
    assert_eq!(len, 10);
    drop(file);

    // File exceeding max_bytes ceiling is rejected on handle size inspection
    let oversized_err = open_secure_file(repo_root, &valid_file, 5);
    assert!(oversized_err.is_err());
    assert_eq!(oversized_err.unwrap_err().kind(), std::io::ErrorKind::InvalidData);

    // Reparse point / junction target access via handle-based check fails closed
    let outside_dir = tempdir().unwrap();
    let external_payload = outside_dir.path().join("payload.dat");
    fs::write(&external_payload, b"sensitive data").unwrap();

    let link_path = repo_root.join("transactions/reparse_link");
    if create_junction_or_symlink(outside_dir.path(), &link_path) {
        let inside_reparse = link_path.join("payload.dat");
        let res = open_secure_file(repo_root, &inside_reparse, 1024);
        assert!(res.is_err(), "Access through junction/reparse point must be rejected");
        assert_eq!(res.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);
    }
}

fn create_junction_or_symlink(target: &Path, link: &Path) -> bool {
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd")
            .args(&["/c", "mklink", "/J", link.to_str().unwrap(), target.to_str().unwrap()])
            .output();
        match status {
            Ok(output) => output.status.success(),
            Err(_) => false,
        }
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).is_ok()
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (target, link);
        false
    }
}
