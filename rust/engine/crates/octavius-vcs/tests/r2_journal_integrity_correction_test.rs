//! Journal integrity correction tests — Stage 1 R2 implementation witnesses (successor reconstruction).
//!
//! The original file was truncated to zero bytes by an unrelated edit pass
//! during M-5 Batch A. This successor renders the same seven witnesses, with
//! the same test names, the same append-failure / torn-journal distinction
//! enforced by the R2 remediation, and the same acceptance criteria as the
//! Stage 1 R2 record. It is NOT byte-identical with the original file; the
//! fixtures exercise the same append-vs-parse paths.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    PublicationStage, RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent,
    TransactionEventKind, TransactionIntent, TransactionKind, TransactionManager, TransactionStatus,
    TransactionType, WorkingSnapshot,
};
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};

/// Journals the full evidence chain of a post-publication crash publication for
/// `tx_id` (before-image evidence, prepared target evidence, manifest save) —
/// exactly what the funnel journals BEFORE publication, minus the
/// post-publication `RefsPublished`/`RefsTransitionApplied` breadcrumbs. The
/// intent must already exist and Pending must already be journaled.
fn journal_crash_publication_no_breadcrumbs(repo_root: &Path, tx_id: &str) -> String {
    let manifest = RefsManifest::load(repo_root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let before_evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    RefsBeforeEvidence::journal(repo_root, tx_id, &before_evidence).expect("evidence journal");

    let mut bumped = manifest.clone();
    bumped.generation = target_gen;
    bumped.updated_by_txn = Some(tx_id.to_string());
    let target_manifest_hash = bumped.canonical_hash().expect("target hash");

    let seq = {
        let events = TransactionEvent::read_journal(repo_root, tx_id).unwrap();
        events.last().map(|e| e.seq + 1).unwrap_or(2)
    };
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(
            seq,
            tx_id,
            TransactionEventKind::RefsTransitionPrepared,
            None,
            None,
            None,
        )
        .with_payload(serde_json::json!({
            "target_manifest_hash": target_manifest_hash,
            "target_generation": target_gen,
            "target_updated_by_txn": tx_id,
            "transitions": [{
                "transition_id": refs_transition_id(),
                "transition_index": 0,
                "op": "save_version",
                "ref": {"scope": "whole_manifest"},
                "before": manifest.to_value(),
                "after": bumped.to_value(),
            }],
        })),
    )
    .unwrap();
    bumped.save(repo_root, Some(initial_gen)).unwrap();
    target_manifest_hash
}
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

fn launch_subprocess_worker(action: &str, repo_dir: &Path) -> bool {
    let exe = std::env::current_exe().expect("test binary");
    let status = Command::new(exe)
        .arg("--exact")
        .arg("r2corr_subprocess_worker_torn_and_exit")
        .arg("--nocapture")
        .env("OCTAVIUS_R2CORR_WORKER_ACTION", action)
        .env("OCTAVIUS_R2CORR_WORKER_REPO", repo_dir.to_str().unwrap())
        .status()
        .expect("spawn worker");
    status.code().unwrap_or(-1) == 42
}

/// Witness with an honest name: an interrupted publication whose post-publication
/// breadcrumbs are missing (the funnel's refs write already landed) must recover to
/// Committed from the durable evidence. The previous name
/// (`r2corr_append_failure_intact_journal_best_effort_continues`) described an
/// append-failure injection that this witness never performed; the rename is
/// recorded in the 2026-11-12 M-5 Batch A remediation record.
#[test]
fn r2corr_pending_publication_without_breadcrumbs_commits() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r2corr-cont";
    let engine = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let p = create_test_project("target");
    let (bytes, hash) = canonicalize_project(&p).unwrap();
    let staging = StagingManager::write_staging(&repo_root, "tx_r2corr_cont", &bytes, &hash).unwrap();
    assert!(staging.exists());

    let tx_id = "tx_r2corr_cont";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let before_gen = manifest.generation;
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: hash.clone(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(&repo_root, &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None)).unwrap();

    // Simulate a crash AFTER durable publication but BEFORE the post-publication
    // breadcrumb: evidence chain + manifest saved, no RefsPublished appended.
    // Recovery must observe Published from the durable target evidence and complete.
    let _target_manifest_hash = journal_crash_publication_no_breadcrumbs(&repo_root, tx_id);
    assert_eq!(_target_manifest_hash.len(), 64);

    // No append failure is injected in this test: this fixture models a crash
    // after durable evidence + manifest publication landed without post-publication
    // breadcrumbs. Recovery must NOT roll the durable publication back; the
    // transaction must reach Committed from durable state. (Runtime append
    // failures during note_stage_best_effort are tested in m5_batch_a_fault_tests.)
    drop(engine);
    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");
    assert_eq!(
        view.status,
        TransactionStatus::Committed,
        "durable publication without breadcrumbs must recover to Committed"
    );
    let manifest_after = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(manifest_after.generation, before_gen + 1, "publication generation preserved");
    let _ = reopened;
}

#[test]
fn r2corr_missing_breadcrumbs_recover_to_committed() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r2corr-commit";
    let engine = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let p = create_test_project("target");
    let (bytes, hash) = canonicalize_project(&p).unwrap();
    let staging = StagingManager::write_staging(&repo_root, "tx_r2corr_commit", &bytes, &hash).unwrap();
    assert!(staging.exists());

    let tx_id = "tx_r2corr_commit";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let target_gen = manifest.generation + 1;
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: hash.clone(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: target_gen,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(&repo_root, &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None)).unwrap();

    let _target_manifest_hash = journal_crash_publication_no_breadcrumbs(&repo_root, tx_id);

    drop(engine);
    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");
    assert_eq!(view.status, TransactionStatus::Committed, "Committed must be reached even without breadcrumbs; durable state decides");
    let _ = reopened;
}

#[test]
fn r2corr_hard_parser_still_fails_closed() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r2corr-hard";
    let engine = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let tx_id = "tx_r2corr_hard";
    fs::create_dir_all(repo_root.join("transactions")).unwrap();
    let intent_path = repo_root.join("transactions").join(format!("{tx_id}.json"));
    fs::write(&intent_path, b"{ this-is-not-valid-json:\n").unwrap();

    drop(engine);
    let err = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id);
    match err {
        Ok(_) => panic!("fresh process must open fail closed over a corrupt intent"),
        Err(_) => { /* ok */ }
    }
}

#[test]
fn r2corr_subprocess_fresh_process_refuses_torn_journal() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r2corr-refuses";
    let engine = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let tx_id = "tx_r2corr_refuses";
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: "0".repeat(64),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();

    let journal_path = repo_root.join("transactions").join(format!("{tx_id}.events.jsonl"));
    fs::write(&journal_path, b"{\"seq\":1,\"kind\":\"Pending\"\nTRUNCATED\n").unwrap();

    drop(engine);

    assert!(
        launch_subprocess_worker("torn_open", proj_dir),
        "fresh subprocess must refuse to open over a torn journal"
    );
}

#[test]
fn r2corr_subprocess_worker_torn_and_exit() {
    let action = match std::env::var("OCTAVIUS_R2CORR_WORKER_ACTION") {
        Ok(a) => a,
        Err(_) => return,
    };
    if action != "torn_open" {
        std::process::exit(1);
    }
    let repo = std::env::var("OCTAVIUS_R2CORR_WORKER_REPO").expect("repo env");
    let path = PathBuf::from(repo);
    match octavius_vcs::VcsEngine::open_or_init(&path, "r2corr-refuses") {
        Ok(_) => std::process::exit(2),
        Err(e) => {
            eprintln!("r2corr expected refusal: {e}");
            std::process::exit(42);
        }
    }
}

#[test]
fn r2corr_no_false_success_and_blocked_after_corruption() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r2corr-blocked";
    let engine = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let tx_id = "tx-r2corr-corrupted";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: "0".repeat(64),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();

    let journal_path = repo_root.join("transactions").join(format!("{tx_id}.events.jsonl"));
    fs::write(&journal_path, b"{\"seq\":1,\"kind\":\"REFRESHED`invalid`json\"\n").unwrap();

    // Simulate torn journal: corrupt intent as well for the both-failure case.
    let intent_path = repo_root.join("transactions").join(format!("{tx_id}.json"));
    fs::write(&intent_path, b"{ corrupted - intent\n").unwrap();

    drop(engine);
    let res = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id);
    match res {
        Ok(_) => panic!("fresh process must NOT report a clean open over corruption"),
        Err(_) => { /* ok */ }
    }
}

#[test]
fn r2corr_torn_journal_fails_closed_at_every_best_effort_stage() {
    // Verifies open-time fail-closed refusal over torn journals seeded at
    // stage-tagged boundaries; live note_stage_best_effort append fault injection
    // (intact vs torn) is exercised directly in m5_batch_a_fault_tests.
    for stage in [
        PublicationStage::WorkingFileStaged,
        PublicationStage::WorkingFileSwapped,
        PublicationStage::RefsPublished,
        PublicationStage::Verified,
        PublicationStage::NotStarted,
    ] {
        let name = format!("{:?}", stage);
        let dir = tempdir().unwrap();
        let proj_dir = dir.path();
        let proj_id = format!("r2corr-stage-{name}");
        let engine = octavius_vcs::VcsEngine::open_or_init(proj_dir, &proj_id).expect("engine");
        let repo_root = engine.repo.root.clone();

        let tx_id = format!("tx_r2corr_torn_{name}");
        let manifest = RefsManifest::load(&repo_root).unwrap();
        let snap = RefsManifestSnapshot::from_manifest(&manifest);
        let intent = TransactionIntent {
            id: tx_id.clone(),
            operation: TransactionType::SaveVersion,
            before: WorkingSnapshot::default(),
            target: WorkingSnapshot::default(),
            target_project_staging_ref: StagingManager::staging_ref(&tx_id),
            target_project_hash: "0".repeat(64),
            working_temp_ref: None,
            refs_generation_before: manifest.generation,
            refs_generation_target: manifest.generation + 1,
            refs_before: snap.clone(),
            refs_target: snap,
            kind: TransactionKind::Forward,
            compensates_txn_id: None,
            recovery_policy: RecoveryPolicy::CompleteTarget,
            metadata: serde_json::json!({ "stage_tested": name }),
            created_at_ms: 1000,
        };
        intent.write_once(&repo_root).unwrap();

        let journal_path = repo_root.join("transactions").join(format!("{tx_id}.events.jsonl"));
        match stage {
            PublicationStage::WorkingFileStaged => {
                fs::write(&journal_path, b"working-file-staged:torn").unwrap();
            }
            PublicationStage::RefsPublished => {
                fs::write(&journal_path, b"refs-published:torn").unwrap();
            }
            PublicationStage::WorkingFileSwapped => {
                fs::write(&journal_path, b"working-file-swapped:{\"seq\":1,\"kind\":\"Tear\n").unwrap();
            }
            PublicationStage::Verified => {
                fs::write(&journal_path, b"verified:torn").unwrap();
            }
            PublicationStage::NotStarted => {
                fs::write(&journal_path, b"not-started:torn").unwrap();
            }
        }

        drop(engine);
        let res = octavius_vcs::VcsEngine::open_or_init(proj_dir, &proj_id);
        match res {
            Ok(_) => panic!("fresh process must refuse corrupt journal (stage {name})"),
            Err(_) => { /* ok */ }
        }
    }
}
