//! Subprocess crash recovery matrix for v1 -> v2 migration (§10.1, §10.3, §15.14, Runbook F).
//!
//! Enforces genuine subprocess crashes (`std::process::exit(99)`) across all 11 persistence
//! boundaries, verifies fail-closed refusal to open, deterministic fresh-process recovery,
//! history preservation, idempotence, and safe migration retry.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::migration::{
    migrate_v1_to_v2, MigrationRecoveryOutcome, CRASH_ENV_VAR,
};
use octavius_vcs::repository::Repository;
use octavius_vcs::VcsEngine;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

#[test]
fn subprocess_migration_worker() {
    let Ok(_boundary) = std::env::var(CRASH_ENV_VAR) else {
        return;
    };
    let Ok(dir_str) = std::env::var("OCTAVIUS_MIGRATION_PROJECT_DIR") else {
        return;
    };
    let proj_dir = PathBuf::from(dir_str);
    let mut repo = Repository::open(&proj_dir).expect("Child process must open pristine repo");
    let _ = migrate_v1_to_v2(&mut repo);
    std::process::exit(0);
}

fn setup_v1_repo(proj_dir: &Path) -> (String, String) {
    let engine = VcsEngine::open_or_init(proj_dir, "proj_mig_crash").unwrap();
    let mut project = create_test_project("proj_mig_crash");
    let root_seq = project.root_sequence_id.clone();
    project.sequences.get_mut(&root_seq).unwrap().fps = 24.0;
    project.sequences.get_mut(&root_seq).unwrap().timebase = None;

    let save = engine.save_version(&project, Some("Commit 1".into()), None, None).unwrap();
    let _milestone = engine
        .create_milestone(&save.commit_id, "v1.0-alpha", Some("First milestone".into()), None, false)
        .unwrap();

    let commit = engine.repo.read_commit(&save.commit_id).unwrap();
    (save.commit_id, commit.snapshot_id)
}

fn run_crash_boundary_scenario(boundary: &str) {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path().to_path_buf();

    let (c1_id, _) = setup_v1_repo(&proj_dir);

    // Spawn child process with crash boundary set
    let current_exe = std::env::current_exe().unwrap();
    let status = Command::new(current_exe)
        .arg("subprocess_migration_worker")
        .arg("--")
        .arg("--exact")
        .arg("--nocapture")
        .env("OCTAVIUS_MIGRATION_PROJECT_DIR", &proj_dir)
        .env(CRASH_ENV_VAR, boundary)
        .status()
        .expect("Failed to spawn child worker");

    assert_eq!(status.code(), Some(99), "Subprocess must abruptly terminate at {boundary}");

    // 1. Normal opening fails closed: migration detected as incomplete
    let open_res = Repository::open(&proj_dir);
    assert!(open_res.is_err(), "Opening incomplete migration repo must fail closed");
    assert_eq!(open_res.unwrap_err().kind(), std::io::ErrorKind::PermissionDenied);

    // 2. Recovery deterministically handles interrupted migration
    let recovery = Repository::recover_interrupted_migration(&proj_dir);
    if boundary == "b11_after_schema_pub" {
        assert_eq!(recovery.unwrap(), MigrationRecoveryOutcome::CompletedTargetVersion(2));
    } else if boundary == "b8_during_reflog_rewrite"
        || boundary == "b9_after_ledger"
        || boundary == "b10_before_schema_pub"
    {
        // The refs rewrite landed durably (after b7). Recovery must NOT wipe it:
        // the repository is blocked pending manual reconciliation. The refs image
        // and the evidence journal are preserved for that reconciliation.
        assert!(
            recovery.is_err(),
            "recovery over a durable refs-publication must refuse the backup-restore wipe"
        );

        let refs_path = proj_dir.join(".octavius-vcs").join("refs.json");
        let refs_after = std::fs::read_to_string(&refs_path).expect("refs manifest must survive refusal");
        assert!(!refs_after.is_empty(), "refs manifest must be preserved on refusal");

        let j = std::fs::read_to_string(proj_dir.join(".octavius-vcs").join("transactions").join("migration_v1_to_v2.events.jsonl"))
            .expect("migration journal must be preserved on refusal");
        assert!(j.contains("recovery_required"), "journal must carry RecoveryRequired after refusal");

        // Open still fails closed.
        assert!(Repository::open(&proj_dir).is_err(), "open must remain refused after refusal");

        // The migration.active marker must be preserved — recovery refused to
        // wipe, and the boot-time gate must still hold.
        assert!(
            octavius_vcs::migration::has_active_migration(&proj_dir.join(".octavius-vcs")),
            "migration.active marker must remain present after recovery refusal"
        );
        return;
    } else {
        assert_eq!(recovery.unwrap(), MigrationRecoveryOutcome::RestoredSourceVersion(1));
    }

    // 3. Fresh process reopen succeeds
    let mut repo = Repository::open(&proj_dir).unwrap();

    // 4. Commit history and refs preserved
    if boundary != "b11_after_schema_pub" {
        assert_eq!(repo.meta.repo_schema_version, 1);
        let branches = repo.list_branches().unwrap();
        assert_eq!(branches[0].head_commit_id.as_deref(), Some(c1_id.as_str()));
    } else {
        assert_eq!(repo.meta.repo_schema_version, 2);
    }

    // 5. Migration retry succeeds
    let retry_res = migrate_v1_to_v2(&mut repo).unwrap();
    assert!(retry_res.success);
    assert_eq!(repo.meta.repo_schema_version, 2);

    // 6. Recovery is idempotent
    let recovery2 = Repository::recover_interrupted_migration(&proj_dir).unwrap();
    assert_eq!(recovery2, MigrationRecoveryOutcome::NoInterruptedMigration);
}

#[test] fn test_migration_crash_b1_before_backup() { run_crash_boundary_scenario("b1_before_backup"); }
#[test] fn test_migration_crash_b2_during_backup() { run_crash_boundary_scenario("b2_during_backup"); }
#[test] fn test_migration_crash_b3_after_backup() { run_crash_boundary_scenario("b3_after_backup"); }
#[test] fn test_migration_crash_b4_during_snapshots() { run_crash_boundary_scenario("b4_during_snapshots"); }
#[test] fn test_migration_crash_b5_during_commits() { run_crash_boundary_scenario("b5_during_commits"); }
#[test] fn test_migration_crash_b6_during_id_mapping() { run_crash_boundary_scenario("b6_during_id_mapping"); }
#[test] fn test_migration_crash_b7_during_refs_rewrite() { run_crash_boundary_scenario("b7_during_refs_rewrite"); }
#[test] fn test_migration_crash_b8_during_reflog_rewrite() { run_crash_boundary_scenario("b8_during_reflog_rewrite"); }
#[test] fn test_migration_crash_b9_after_ledger() { run_crash_boundary_scenario("b9_after_ledger"); }
#[test] fn test_migration_crash_b10_before_schema_pub() { run_crash_boundary_scenario("b10_before_schema_pub"); }
#[test] fn test_migration_crash_b11_after_schema_pub() { run_crash_boundary_scenario("b11_after_schema_pub"); }
