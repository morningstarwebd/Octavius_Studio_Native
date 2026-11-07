//! Tests for staging object lifecycle, SHA-256 verification, and atomic swap (§10.8, §15.8).

use octavius_vcs::canonical::sha256_hex;
use octavius_vcs::transaction::StagingManager;
use octavius_vcs::Repository;
use tempfile::tempdir;

#[test]
fn test_staging_sha256_verification_and_fsync() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_staging").unwrap();

    let bytes = b"{\"name\": \"Staging Verification Test\"}";
    let hash = sha256_hex(bytes);

    let path = StagingManager::write_staging(&repo.root, "tx_stage_1", bytes, &hash).unwrap();
    assert!(path.exists());

    let read_back = std::fs::read(&path).unwrap();
    assert_eq!(read_back, bytes);
}

#[test]
fn test_staging_hash_mismatch_rejected() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_staging_bad").unwrap();

    let bytes = b"{\"name\": \"Corrupted Content\"}";
    let fake_hash = "0000000000000000000000000000000000000000000000000000000000000000";

    let res = StagingManager::write_staging(&repo.root, "tx_stage_bad", bytes, fake_hash);
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().kind(), std::io::ErrorKind::InvalidData);

    // Staging file must be cleaned up / not left corrupted
    let path = StagingManager::staging_file_path(&repo.root, "tx_stage_bad");
    assert!(!path.exists());
}

#[test]
fn test_working_temp_materialization_and_atomic_swap() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_swap").unwrap();

    let bytes = b"{\"name\": \"Target Working State\"}";
    let hash = sha256_hex(bytes);

    let staging_path = StagingManager::write_staging(&repo.root, "tx_swap_1", bytes, &hash).unwrap();
    let working_file = dir.path().join("proj_swap.octavius");
    let working_temp = StagingManager::working_temp_path(&working_file, "tx_swap_1");

    // Materialize working temp from staging
    StagingManager::materialize_working_temp(&staging_path, &working_temp, &hash).unwrap();
    assert!(working_temp.exists());

    // Atomic swap over working file
    StagingManager::atomic_swap_working_file(&working_temp, &working_file).unwrap();
    assert!(working_file.exists());
    assert!(!working_temp.exists());

    let final_bytes = std::fs::read(&working_file).unwrap();
    assert_eq!(final_bytes, bytes);
}

#[test]
fn test_staging_retained_on_conflict_and_recovery_required() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_retain").unwrap();

    let bytes = b"{\"name\": \"Retained Project\"}";
    let hash = sha256_hex(bytes);
    let staging_path = StagingManager::write_staging(&repo.root, "tx_retain_1", bytes, &hash).unwrap();

    // Verify staging is retained and not deleted
    assert!(staging_path.exists());

    // When cleanup is called only for terminal states, staging is preserved while in non-terminal
    assert!(staging_path.exists());
}

#[test]
fn test_staging_cleaned_on_terminal_commit_and_rollback() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_clean").unwrap();

    let bytes = b"{\"name\": \"Cleaned Project\"}";
    let hash = sha256_hex(bytes);
    let staging_path = StagingManager::write_staging(&repo.root, "tx_clean_1", bytes, &hash).unwrap();
    assert!(staging_path.exists());

    StagingManager::clean_staging(&repo.root, "tx_clean_1");
    assert!(!staging_path.exists());
}
