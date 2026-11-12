//! Subprocess crash recovery tests: Publication & Post-Publication Boundaries 6-11 (§10.8, §15.3, §15.8).
//!
//! Spawns child processes to execute transactions, terminates them abruptly at specific durable boundaries
//! via `std::process::exit(99)`, and reopens the repository from a fresh process to verify recovery.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, RepoLock, StagingManager, TransactionEvent,
    TransactionEventKind, TransactionIntent, TransactionKind, TransactionManager,
    TransactionStatus, TransactionType, WorkingSnapshot,
};
use octavius_vcs::VcsEngine;
use std::fs::{self, File};
use std::process::Command;
use tempfile::tempdir;
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};

/// Journals the full evidence chain of a publication for `tx_id`, exactly as the
/// funnel emits it: Pending(1), before-image evidence(2), prepared target-image
/// evidence(3), then the manifest save. Handed-crash workers use this in place of
/// bumping the manifest by hand so that the crash boundary is a REAL crashed
/// publication, not an out-of-band manifest edit.
fn journal_crash_publication(vcs_dir: &std::path::Path, tx_id: &str) -> u64 {
    let manifest = RefsManifest::load(vcs_dir).unwrap();
    let old_gen = manifest.generation;
    let evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    RefsBeforeEvidence::journal(vcs_dir, tx_id, &evidence).expect("evidence journal");

    let mut bumped = manifest.clone();
    bumped.generation = old_gen + 1;
    bumped.updated_by_txn = Some(tx_id.to_string());
    let target_manifest_hash = bumped.canonical_hash().expect("target hash");

    let event = TransactionEvent::new(3, tx_id, TransactionEventKind::RefsTransitionPrepared, None, None, None)
        .with_payload(serde_json::json!({
            "target_manifest_hash": target_manifest_hash,
            "target_generation": old_gen + 1,
            "target_updated_by_txn": tx_id,
            "transitions": [{
                "transition_id": refs_transition_id(),
                "transition_index": 0,
                "op": "save_version",
                "ref": {"scope": "whole_manifest"},
                "before": manifest.to_value(),
                "after": bumped.to_value(),
            }],
        }));
    TransactionEvent::append(vcs_dir, &event).unwrap();
    bumped.save(vcs_dir, Some(old_gen)).unwrap();
    old_gen + 1
}

fn build_post_intent(txn_id: &str, repo_path: &std::path::Path, target_hash: &str) -> TransactionIntent {
    let manifest = RefsManifest::load(&repo_path.join(".octavius-vcs")).unwrap();
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);
    TransactionIntent {
        id: txn_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: target_hash.to_string(),
            dirty: false,
            journal_seq: 1,
        },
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
fn subprocess_post_pub_worker() {
    let Ok(action) = std::env::var("OCTAVIUS_CRASH_ACTION") else {
        return;
    };
    let repo_dir = std::env::var("OCTAVIUS_CRASH_REPO").unwrap();
    let repo_path = std::path::Path::new(&repo_dir);
    let vcs_dir = repo_path.join(".octavius-vcs");
    let working_file = repo_path.join("proj_post.octavius");

    match action.as_str() {
        "b6_manifest_rename" => {
            let target_proj = create_test_project("Subprocess Target B6");
            let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();
            let intent = build_post_intent("tx_b6", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b6", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            StagingManager::write_staging(&vcs_dir, "tx_b6", &target_bytes, &target_hash).unwrap();
            journal_crash_publication(&vcs_dir, "tx_b6");
            std::process::exit(99);
        }
        "b7_manifest_dir_sync" => {
            let target_proj = create_test_project("Subprocess Target B7");
            let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();
            let intent = build_post_intent("tx_b7", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b7", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            StagingManager::write_staging(&vcs_dir, "tx_b7", &target_bytes, &target_hash).unwrap();
            journal_crash_publication(&vcs_dir, "tx_b7");
            if let Ok(dir) = File::open(&vcs_dir) {
                let _ = dir.sync_all();
            }
            std::process::exit(99);
        }
        "b8_working_swap" => {
            let target_proj = create_test_project("Subprocess Target B8");
            let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();
            let intent = build_post_intent("tx_b8", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b8", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            let s_path = StagingManager::write_staging(&vcs_dir, "tx_b8", &target_bytes, &target_hash).unwrap();
            journal_crash_publication(&vcs_dir, "tx_b8");
            let temp_path = StagingManager::working_temp_path(&working_file, "tx_b8");
            StagingManager::materialize_working_temp(&s_path, &temp_path, &target_hash).unwrap();
            StagingManager::atomic_swap_working_file(&temp_path, &working_file).unwrap();
            std::process::exit(99);
        }
        "b9_working_dir_sync" => {
            let target_proj = create_test_project("Subprocess Target B9");
            let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();
            let intent = build_post_intent("tx_b9", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev = TransactionEvent::new(1, "tx_b9", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev).unwrap();
            let s_path = StagingManager::write_staging(&vcs_dir, "tx_b9", &target_bytes, &target_hash).unwrap();
            journal_crash_publication(&vcs_dir, "tx_b9");
            let temp_path = StagingManager::working_temp_path(&working_file, "tx_b9");
            StagingManager::materialize_working_temp(&s_path, &temp_path, &target_hash).unwrap();
            StagingManager::atomic_swap_working_file(&temp_path, &working_file).unwrap();
            if let Some(parent) = working_file.parent() {
                if let Ok(dir) = File::open(parent) {
                    let _ = dir.sync_all();
                }
            }
            std::process::exit(99);
        }
        "b10_terminal_event" => {
            let target_proj = create_test_project("Subprocess Target B10");
            let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();
            let intent = build_post_intent("tx_b10", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev1 = TransactionEvent::new(1, "tx_b10", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev1).unwrap();
            let s_path = StagingManager::write_staging(&vcs_dir, "tx_b10", &target_bytes, &target_hash).unwrap();
            journal_crash_publication(&vcs_dir, "tx_b10");
            let temp_path = StagingManager::working_temp_path(&working_file, "tx_b10");
            StagingManager::materialize_working_temp(&s_path, &temp_path, &target_hash).unwrap();
            StagingManager::atomic_swap_working_file(&temp_path, &working_file).unwrap();
            let ev2 = TransactionEvent::new(4, "tx_b10", TransactionEventKind::Committed, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev2).unwrap();
            std::process::exit(99);
        }
        "b11_staging_cleanup_lock" => {
            let target_proj = create_test_project("Subprocess Target B11");
            let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();
            let intent = build_post_intent("tx_b11", repo_path, &target_hash);
            intent.write_once(&vcs_dir).unwrap();
            let ev1 = TransactionEvent::new(1, "tx_b11", TransactionEventKind::Pending, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev1).unwrap();
            let _s_path = StagingManager::write_staging(&vcs_dir, "tx_b11", &target_bytes, &target_hash).unwrap();
            journal_crash_publication(&vcs_dir, "tx_b11");
            let ev2 = TransactionEvent::new(4, "tx_b11", TransactionEventKind::Committed, None, None, None);
            TransactionEvent::append(&vcs_dir, &ev2).unwrap();
            StagingManager::clean_staging(&vcs_dir, "tx_b11");
            let _lock = RepoLock::acquire(&vcs_dir, "b11_held_lock").unwrap();
            std::process::exit(99);
        }
        _ => std::process::exit(1),
    }
}

fn spawn_crash_worker(action: &str, repo_path: &std::path::Path) -> std::process::ExitStatus {
    let exe = std::env::current_exe().expect("Failed to get current test binary path");
    Command::new(exe)
        .arg("--exact")
        .arg("subprocess_post_pub_worker")
        .arg("--nocapture")
        .env("OCTAVIUS_CRASH_ACTION", action)
        .env("OCTAVIUS_CRASH_REPO", repo_path.to_str().unwrap())
        .status()
        .expect("Failed to spawn subprocess crash worker")
}

#[test]
fn test_actual_subprocess_crash_b6_manifest_rename_completes() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b6_manifest_rename", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let manifest = RefsManifest::load(&recovered.repo.root).unwrap();
    assert_eq!(manifest.generation, initial_gen + 1);
    let view = TransactionManager::load_view(&recovered.repo.root, "tx_b6").unwrap();
    assert_eq!(view.status, TransactionStatus::Committed);
    let working_file = repo_dir.join("proj_post.octavius");
    let loaded = octavius_format::decode(&fs::read(&working_file).unwrap()).unwrap();
    assert_eq!(loaded.project.name, "Subprocess Target B6");
}

#[test]
fn test_actual_subprocess_crash_b7_manifest_dir_sync_completes() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b7_manifest_dir_sync", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let manifest = RefsManifest::load(&recovered.repo.root).unwrap();
    assert_eq!(manifest.generation, initial_gen + 1);
    let view = TransactionManager::load_view(&recovered.repo.root, "tx_b7").unwrap();
    assert_eq!(view.status, TransactionStatus::Committed);
    let working_file = repo_dir.join("proj_post.octavius");
    let loaded = octavius_format::decode(&fs::read(&working_file).unwrap()).unwrap();
    assert_eq!(loaded.project.name, "Subprocess Target B7");
}

#[test]
fn test_actual_subprocess_crash_b8_working_swap_completes() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b8_working_swap", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let manifest = RefsManifest::load(&recovered.repo.root).unwrap();
    assert_eq!(manifest.generation, initial_gen + 1);
    let view = TransactionManager::load_view(&recovered.repo.root, "tx_b8").unwrap();
    assert_eq!(view.status, TransactionStatus::Committed);
    let working_file = repo_dir.join("proj_post.octavius");
    let loaded = octavius_format::decode(&fs::read(&working_file).unwrap()).unwrap();
    assert_eq!(loaded.project.name, "Subprocess Target B8");
}

#[test]
fn test_actual_subprocess_crash_b9_working_dir_sync_completes() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b9_working_dir_sync", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let manifest = RefsManifest::load(&recovered.repo.root).unwrap();
    assert_eq!(manifest.generation, initial_gen + 1);
    let view = TransactionManager::load_view(&recovered.repo.root, "tx_b9").unwrap();
    assert_eq!(view.status, TransactionStatus::Committed);
    let working_file = repo_dir.join("proj_post.octavius");
    let loaded = octavius_format::decode(&fs::read(&working_file).unwrap()).unwrap();
    assert_eq!(loaded.project.name, "Subprocess Target B9");
}

#[test]
fn test_actual_subprocess_crash_b10_terminal_event_completes() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let initial_gen = RefsManifest::load(&engine.repo.root).unwrap().generation;
    drop(engine);

    let status = spawn_crash_worker("b10_terminal_event", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let manifest = RefsManifest::load(&recovered.repo.root).unwrap();
    assert_eq!(manifest.generation, initial_gen + 1);
    let view = TransactionManager::load_view(&recovered.repo.root, "tx_b10").unwrap();
    assert_eq!(view.status, TransactionStatus::Committed);
    let staging_path = StagingManager::staging_file_path(&recovered.repo.root, "tx_b10");
    assert!(!staging_path.exists());
}

#[test]
fn test_actual_subprocess_crash_b11_staging_cleanup_lock_reaped() {
    let dir = tempdir().unwrap();
    let repo_dir = dir.path();
    let engine = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    drop(engine);

    let status = spawn_crash_worker("b11_staging_cleanup_lock", repo_dir);
    assert_eq!(status.code(), Some(99));

    let recovered = VcsEngine::open_or_init(repo_dir, "proj_post").unwrap();
    let lock_attempt = RepoLock::acquire(&recovered.repo.root, "post_b11_verify");
    assert!(lock_attempt.is_ok(), "Kernel lock must have been automatically reaped by OS on crash");
}
