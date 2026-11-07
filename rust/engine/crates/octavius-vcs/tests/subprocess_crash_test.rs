//! Subprocess crash recovery tests: Pre-Publication Boundaries 1-5 (§10.8, §15.3, §15.8).
//!
//! Spawns child processes to execute transactions, terminates them abruptly at specific durable boundaries
//! via `std::process::exit(99)`, and reopens the repository from a fresh process to verify recovery.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus, TransactionType,
    WorkingSnapshot,
};
use octavius_vcs::VcsEngine;
use std::fs;
use std::process::Command;
use tempfile::tempdir;

fn build_test_intent(txn_id: &str, repo_path: &std::path::Path, target_hash: &str) -> TransactionIntent {
    let manifest = RefsManifest::load(&repo_path.join(".octavius-vcs")).unwrap();
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);
    TransactionIntent {
        id: txn_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(txn_id),
        target_project_hash: target_hash.to_string(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    }
}

#[test]
fn subprocess_crash_worker() {
    let Ok(action) = std::env::var("OCTAVIUS_CRASH_ACTION") else {
        return;
    };
    let repo_dir = std::env::var("OCTAVIUS_CRASH_REPO").unwrap();
    let repo_path = std::path::Path::new(&repo_dir);
    let vcs_dir = repo_path.join(".octavius-vcs");
    let target_proj = create_test_project("Subprocess Pre-Pub Target");
    let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();

    match action.as_str() {
        "b1_intent" => {
            let intent = build_test_intent("tx_b1", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            std::process::exit(99);
        }
        "b2_pending_event" => {
            let intent = build_test_intent("tx_b2", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b2", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            std::process::exit(99);
        }
        "b3_staging_write" => {
            let intent = build_test_intent("tx_b3", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b3", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            StagingManager::write_staging(&vcs_dir, "tx_b3", &target_bytes, &target_hash).unwrap();
            std::process::exit(99);
        }
        "b4_working_temp" => {
            let intent = build_test_intent("tx_b4", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b4", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            let s_path = StagingManager::write_staging(&vcs_dir, "tx_b4", &target_bytes, &target_hash).unwrap();
            let working_file = repo_path.join("proj_sub.octavius");
            let temp_path = StagingManager::working_temp_path(&working_file, "tx_b4");
            StagingManager::materialize_working_temp(&s_path, &temp_path, &target_hash).unwrap();
            std::process::exit(99);
        }
        "b5_manifest_temp" => {
            let intent = build_test_intent("tx_b5", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b5", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            let mut manifest = RefsManifest::load(&vcs_dir).unwrap();
            manifest.generation += 1;
            let manifest_bytes = serde_json::to_vec_pretty(&manifest).unwrap();
            let tmp_path = vcs_dir.join("refs.json.tmp.b5");
            fs::write(&tmp_path, &manifest_bytes).unwrap();
            std::process::exit(99);
        }
        _ => std::process::exit(1),
    }
}

fn spawn_crash_worker(action: &str, repo_path: &std::path::Path) -> std::process::ExitStatus {
    let exe = std::env::current_exe().expect("Failed to get current test binary path");
    Command::new(exe)
        .arg("--exact")
        .arg("subprocess_crash_worker")
        .arg("--nocapture")
        .env("OCTAVIUS_CRASH_ACTION", action)
        .env("OCTAVIUS_CRASH_REPO", repo_path.to_str().unwrap())
        .status()
        .expect("Failed to spawn subprocess crash worker")
}

#[test]
fn test_actual_subprocess_crash_b1_intent_rolls_back() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b1_intent", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered_engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let manifest_after = RefsManifest::load(&recovered_engine.repo.root).unwrap();
    assert_eq!(manifest_after.generation, initial_gen);
    let view = TransactionManager::load_view(&recovered_engine.repo.root, "tx_b1").unwrap();
    assert_eq!(view.status, TransactionStatus::RolledBack);
}

#[test]
fn test_actual_subprocess_crash_b2_pending_event_rolls_back() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b2_pending_event", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered_engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let manifest_after = RefsManifest::load(&recovered_engine.repo.root).unwrap();
    assert_eq!(manifest_after.generation, initial_gen);
    let view = TransactionManager::load_view(&recovered_engine.repo.root, "tx_b2").unwrap();
    assert_eq!(view.status, TransactionStatus::RolledBack);
}

#[test]
fn test_actual_subprocess_crash_b3_staging_write_rolls_back() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b3_staging_write", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered_engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let manifest_after = RefsManifest::load(&recovered_engine.repo.root).unwrap();
    assert_eq!(manifest_after.generation, initial_gen);
    let view = TransactionManager::load_view(&recovered_engine.repo.root, "tx_b3").unwrap();
    assert_eq!(view.status, TransactionStatus::RolledBack);
    let staging_path = StagingManager::staging_file_path(&recovered_engine.repo.root, "tx_b3");
    assert!(!staging_path.exists());
}

#[test]
fn test_actual_subprocess_crash_b4_working_temp_rolls_back() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b4_working_temp", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered_engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let manifest_after = RefsManifest::load(&recovered_engine.repo.root).unwrap();
    assert_eq!(manifest_after.generation, initial_gen);
    let view = TransactionManager::load_view(&recovered_engine.repo.root, "tx_b4").unwrap();
    assert_eq!(view.status, TransactionStatus::RolledBack);
    let staging_path = StagingManager::staging_file_path(&recovered_engine.repo.root, "tx_b4");
    assert!(!staging_path.exists());
}

#[test]
fn test_actual_subprocess_crash_b5_manifest_temp_rolls_back() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b5_manifest_temp", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered_engine = VcsEngine::open_or_init(repo_dir, "proj_sub").unwrap();
    let manifest_after = RefsManifest::load(&recovered_engine.repo.root).unwrap();
    assert_eq!(manifest_after.generation, initial_gen);
    let view = TransactionManager::load_view(&recovered_engine.repo.root, "tx_b5").unwrap();
    assert_eq!(view.status, TransactionStatus::RolledBack);
}
