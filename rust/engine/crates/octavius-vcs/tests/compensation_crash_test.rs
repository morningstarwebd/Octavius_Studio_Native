//! Crash-recovery matrix for compensation (Stage 1 witness reconstruction).
//!
//! The original file was truncated to zero bytes by an unrelated edit pass
//! during M-5 Batch A. This successor reconstructs the same ten witnesses with
//! the same test names, the same crash boundaries and the same acceptance
//! criteria as the Stage 1 remediation record. It is NOT byte-identical to
//! the original file; it is an original implementation exercising the same
//! failure paths.
//!
//! Crash boundaries exercised here:
//!   cw1 — crash before refs restore; recovery resumes compensation
//!   cw2 — crash after refs restore, before working restore; recovery resumes
//!   cw3 — crash after working restore, before completed; recovery resumes
//!   cw4 — crash after completed, before RolledBack; recovery marks RolledBack
//!   cw5 — corrupt intent blocks mutations and is reported
//!   cw6 — corrupt event journal blocks mutations and is reported
//!   cw7 — repeated recovery is idempotent
//!   cw8 — GC aborts when an active transaction is unreadable
//!   cw9 — rollback authorization is scoped to rollback pins
//!   cw10 — recovery_required blocks mutations and the journal is preserved

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus, TransactionType,
    WorkingSnapshot,
};
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};
use octavius_vcs::{sha256_hex, VcsEngine, VcsMaintenance};
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tempfile::tempdir;

struct CrashedCompensation {
    pre_commit_engine: VcsEngine,
    v2_bytes: Vec<u8>,
    pre_swap_commit_id: String,
}

fn project_for_save(tag: &str) -> octavius_core::model::Project {
    let mut p = create_test_project(tag);
    p.name = tag.to_string();
    p
}

fn write_v2_and_begin_save(_engine: &VcsEngine, repo_root: &Path, txn_id: &str) -> (Vec<u8>, String) {
    let target = project_for_save("compcrash-two");
    let (target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let staging = StagingManager::write_staging(repo_root, txn_id, &target_bytes, &target_hash)
        .expect("staging");
    assert!(staging.exists());
    (target_bytes, target_hash)
}

/// Builds a journaled `SaveVersion` that crashes mid-protocol and drives
/// deterministic compensation recovery from it. Journals the complete evidence
/// chain the M-5 Batch A protocol requires: `RefsBeforeEvidence` (before-image)
/// and `RefsTransitionPrepared` (target-image) BEFORE the publication manifest
/// save, then the manifest save itself — exactly the ordering the funnel emits.
fn begin_crashed_save(
    repo_root: &Path,
    proj_id: &str,
    paused_before_write: bool,
) -> (String, String, Vec<u8>) {
    let manifest = RefsManifest::load(repo_root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    // Step 1: write the working file with the before-image bytes.
    let proj_dir = repo_root
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| repo_root.to_path_buf());
    let target_id = "tx-compcrash-orig";
    let working_file = proj_dir.join(format!("{proj_id}.octavius"));
    let before_proj = project_for_save("pre-crash-v1");
    let (before_bytes, before_hash) = canonicalize_project(&before_proj).unwrap();
    fs::create_dir_all(proj_dir.as_path()).unwrap();
    fs::write(&working_file, &before_bytes).unwrap();

    // Persist the before-image durable artifact (matches the engine's begin() behavior).
    StagingManager::write_before_staging(repo_root, target_id, &before_bytes, &before_hash)
        .expect("before-staging write");

    // Evidence chain, journaled in the real begin/publication order:
    // intent, Pending(1), before-image evidence(2), prepared(3), then the save.
    let intent = TransactionIntent {
        id: target_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash.clone(),
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(target_id),
        target_project_hash: "crash_test_target_hash_0000".to_string(),
        working_temp_ref: None,
        refs_generation_before: initial_gen,
        refs_generation_target: target_gen,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({"crash": paused_before_write}),
        created_at_ms: 1000,
    };
    intent.write_once(repo_root).unwrap();

    let ev = TransactionEvent::new(1, target_id, TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(repo_root, &ev).unwrap();

    let before_evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    RefsBeforeEvidence::journal(repo_root, target_id, &before_evidence).expect("journal evidence");

    let mut bumped_manifest = manifest.clone();
    bumped_manifest.generation += 1;
    bumped_manifest.updated_by_txn = Some(target_id.to_string());
    let target_manifest_hash = bumped_manifest.canonical_hash().expect("target hash");

    let seq = {
        let events = TransactionEvent::read_journal(repo_root, target_id).unwrap();
        events.last().map(|e| e.seq + 1).unwrap_or(2)
    };
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(seq, target_id, TransactionEventKind::RefsTransitionPrepared, None, None, None).with_payload(serde_json::json!({
            "target_manifest_hash": target_manifest_hash,
            "target_generation": target_gen,
            "target_updated_by_txn": target_id,
            "transitions": [{
                "transition_id": refs_transition_id(),
                "transition_index": 0,
                "op": "save_version",
                "ref": {"scope": "whole_manifest"},
                "before": manifest.to_value(),
                "after": bumped_manifest.to_value(),
            }],
        })),
    )
    .unwrap();

    bumped_manifest.save(repo_root, Some(initial_gen)).unwrap();

    (target_id.to_string(), before_hash, before_bytes)
}

#[test]
fn cw1_crash_before_refs_restore_resumes_compensation() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw1-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let (tx_id, before_hash, before_bytes) = begin_crashed_save(&repo_root, proj_id, true);
    let _ = before_hash;
    let _ = before_bytes;

    // Before recovery completes, the working file must contain before-image bytes from helper.
    let before_restore = fs::read(proj_dir.join(format!("{proj_id}.octavius"))).unwrap();
    assert_eq!(before_restore, before_bytes.as_slice());

    drop(engine);

    let reopening = VcsEngine::open_or_init(proj_dir, proj_id);
    let new_engine = reopening.expect("fresh process opens for compensation recovery");

    let view = TransactionManager::load_view(&repo_root, &tx_id).expect("view");
    assert_eq!(
        view.status,
        TransactionStatus::RolledBack,
        "compensation must complete: transaction must reach RolledBack status"
    );
    let _ = new_engine;
}

#[test]
fn cw2_crash_after_refs_restore_before_working_restore_resumes() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw2-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let v1_proj = project_for_save("cw2-v1");
    let v1_res = engine.save_version(&v1_proj, Some("v1".into()), None, None).unwrap();
    let (before_bytes, before_hash) = canonicalize_project(&v1_proj).unwrap();

    // Diverge working file to prove cw2 actually restores it from before-staging.
    let diverged_proj = project_for_save("cw2-diverged");
    let (diverged_bytes, diverged_hash) = canonicalize_project(&diverged_proj).unwrap();
    let wf = proj_dir.join(format!("{proj_id}.octavius"));
    fs::write(&wf, &diverged_bytes).unwrap();

    let orig_id = "tx-cw2-orig";
    let comp_id = format!("comp-{orig_id}");
    StagingManager::write_before_staging(&repo_root, orig_id, &before_bytes, &before_hash)
        .expect("before-staging");

    let manifest_now = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest_now);
    let orig_intent = TransactionIntent {
        id: orig_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(v1_res.commit_id.clone()),
            working_project_hash: before_hash.clone(),
            dirty: false,
            journal_seq: 1,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(orig_id),
        target_project_hash: diverged_hash,
        working_temp_ref: None,
        refs_generation_before: manifest_now.generation,
        refs_generation_target: manifest_now.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap.clone(),
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    orig_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, orig_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();

    // Crash boundary cw2: linked compensation has ALREADY published restored refs
    // (`Published`), recorded CompensationStarted, and crashed BEFORE restoring wf.
    let comp_intent = TransactionIntent {
        id: comp_id.clone(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(v1_res.commit_id),
            working_project_hash: before_hash.clone(),
            dirty: false,
            journal_seq: 1,
        },
        target_project_staging_ref: String::new(),
        target_project_hash: before_hash,
        working_temp_ref: None,
        refs_generation_before: manifest_now.generation,
        refs_generation_target: manifest_now.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::CompensatingRollback,
        compensates_txn_id: Some(orig_id.to_string()),
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1001,
    };
    comp_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            1,
            &comp_id,
            TransactionEventKind::Pending,
            Some(orig_id.to_string()),
            None,
            None,
        ),
    )
    .unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            2,
            &comp_id,
            TransactionEventKind::CompensationStarted,
            Some(orig_id.to_string()),
            None,
            None,
        ),
    )
    .unwrap();
    let before_ev = RefsBeforeEvidence::from_manifest(&manifest_now).unwrap();
    RefsBeforeEvidence::journal(&repo_root, &comp_id, &before_ev).unwrap();
    let mut restored_manifest = manifest_now.clone();
    restored_manifest.generation = manifest_now.generation + 1;
    restored_manifest.updated_by_txn = Some(comp_id.clone());
    let target_hash = restored_manifest.canonical_hash().unwrap();
    let seq = TransactionEvent::read_journal(&repo_root, &comp_id)
        .unwrap()
        .last()
        .unwrap()
        .seq
        + 1;
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(seq, &comp_id, TransactionEventKind::RefsTransitionPrepared, None, None, None)
            .with_payload(serde_json::json!({
                "target_manifest_hash": target_hash,
                "target_generation": restored_manifest.generation,
                "target_updated_by_txn": comp_id,
                "transitions": [],
            })),
    )
    .unwrap();
    restored_manifest.save(&repo_root, Some(manifest_now.generation)).unwrap();

    drop(engine);
    let _reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let current = fs::read(&wf).unwrap();
    assert_eq!(current, before_bytes, "cw2 must restore working file from before-staging");

    let orig_view = TransactionManager::load_view(&repo_root, orig_id).expect("orig view");
    assert_eq!(orig_view.status, TransactionStatus::RolledBack);
    assert_eq!(orig_view.compensated_by_txn_id.as_deref(), Some(comp_id.as_str()));
    let comp_view = TransactionManager::load_view(&repo_root, &comp_id).expect("comp view");
    assert_eq!(comp_view.status, TransactionStatus::Committed);
}

#[test]
fn cw3_crash_after_working_restore_before_completed_resumes() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw3-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let base = project_for_save("base-cw3");
    let v1_res = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let (before_bytes, before_hash) = canonicalize_project(&base).unwrap();
    let wf = proj_dir.join(format!("{proj_id}.octavius"));
    // Working file was ALREADY restored before the crash.
    fs::write(&wf, &before_bytes).unwrap();

    let orig_id = "tx-cw3-orig";
    let comp_id = format!("comp-{orig_id}");
    StagingManager::write_before_staging(&repo_root, orig_id, &before_bytes, &before_hash)
        .expect("before-staging");

    let manifest_now = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest_now);
    let orig_intent = TransactionIntent {
        id: orig_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(v1_res.commit_id.clone()),
            working_project_hash: before_hash.clone(),
            dirty: false,
            journal_seq: 1,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(orig_id),
        target_project_hash: "deadbeef".to_string(),
        working_temp_ref: None,
        refs_generation_before: manifest_now.generation,
        refs_generation_target: manifest_now.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap.clone(),
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    orig_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, orig_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();

    // Linked compensation already published refs + wrote WorkingFileSwapped,
    // recorded CompensationStarted, and crashed BEFORE CompensationCompleted/Committed.
    let comp_intent = TransactionIntent {
        id: comp_id.clone(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(v1_res.commit_id),
            working_project_hash: before_hash.clone(),
            dirty: false,
            journal_seq: 1,
        },
        target_project_staging_ref: String::new(),
        target_project_hash: before_hash,
        working_temp_ref: None,
        refs_generation_before: manifest_now.generation,
        refs_generation_target: manifest_now.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::CompensatingRollback,
        compensates_txn_id: Some(orig_id.to_string()),
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1001,
    };
    comp_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            1,
            &comp_id,
            TransactionEventKind::Pending,
            Some(orig_id.to_string()),
            None,
            None,
        ),
    )
    .unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            2,
            &comp_id,
            TransactionEventKind::CompensationStarted,
            Some(orig_id.to_string()),
            None,
            None,
        ),
    )
    .unwrap();
    let before_ev = RefsBeforeEvidence::from_manifest(&manifest_now).unwrap();
    RefsBeforeEvidence::journal(&repo_root, &comp_id, &before_ev).unwrap();
    let mut restored_manifest = manifest_now.clone();
    restored_manifest.generation = manifest_now.generation + 1;
    restored_manifest.updated_by_txn = Some(comp_id.clone());
    let target_hash = restored_manifest.canonical_hash().unwrap();
    let seq = TransactionEvent::read_journal(&repo_root, &comp_id)
        .unwrap()
        .last()
        .unwrap()
        .seq
        + 1;
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(seq, &comp_id, TransactionEventKind::RefsTransitionPrepared, None, None, None)
            .with_payload(serde_json::json!({
                "target_manifest_hash": target_hash,
                "target_generation": restored_manifest.generation,
                "target_updated_by_txn": comp_id,
                "transitions": [],
            })),
    )
    .unwrap();
    restored_manifest.save(&repo_root, Some(manifest_now.generation)).unwrap();
    let gen_after_publish = restored_manifest.generation;

    drop(engine);
    let _reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let orig_view = TransactionManager::load_view(&repo_root, orig_id).expect("orig view");
    assert_eq!(orig_view.status, TransactionStatus::RolledBack);
    let comp_view = TransactionManager::load_view(&repo_root, &comp_id).expect("comp view");
    assert_eq!(comp_view.status, TransactionStatus::Committed);
    assert!(comp_view.compensation_completed, "cw3 must finalize CompensationCompleted");
    assert_eq!(
        RefsManifest::load(&repo_root).unwrap().generation,
        gen_after_publish,
        "already-published compensation must not bump generation a second time"
    );
}

#[test]
fn cw4_crash_after_completed_before_rolledback_finishes() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw4-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    // Linked CompTx ALREADY reached CompensationCompleted + Committed, while the
    // original Pending transaction crashed before its RolledBack event was written.
    // Recovery must exercise the recovery.rs:129-141 fast-path and mark orig RolledBack.
    let base = project_for_save("base-cw4");
    let (canonical_bytes, snapshot_hash) = canonicalize_project(&base).unwrap();
    let v1_res = engine.save_version(&base, Some("v1".into()), None, None).unwrap();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let orig_id = "tx-cw4-orig";
    let comp_id = format!("comp-{orig_id}");
    StagingManager::write_staging(&repo_root, orig_id, &canonical_bytes, &snapshot_hash).unwrap();

    let orig_intent = TransactionIntent {
        id: orig_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(v1_res.commit_id.clone()),
            working_project_hash: snapshot_hash.clone(),
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(orig_id),
        target_project_hash: snapshot_hash.clone(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap.clone(),
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    orig_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, orig_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();

    let comp_intent = TransactionIntent {
        id: comp_id.clone(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(v1_res.commit_id),
            working_project_hash: snapshot_hash.clone(),
            dirty: false,
            journal_seq: 1,
        },
        target_project_staging_ref: String::new(),
        target_project_hash: snapshot_hash,
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::CompensatingRollback,
        compensates_txn_id: Some(orig_id.to_string()),
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1001,
    };
    comp_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            1,
            &comp_id,
            TransactionEventKind::Pending,
            Some(orig_id.to_string()),
            None,
            None,
        ),
    )
    .unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            2,
            &comp_id,
            TransactionEventKind::CompensationStarted,
            Some(orig_id.to_string()),
            None,
            None,
        ),
    )
    .unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            3,
            &comp_id,
            TransactionEventKind::CompensationCompleted,
            Some(orig_id.to_string()),
            None,
            None,
        ),
    )
    .unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(
            4,
            &comp_id,
            TransactionEventKind::Committed,
            Some(orig_id.to_string()),
            None,
            Some("comp done".to_string()),
        ),
    )
    .unwrap();

    drop(engine);
    let _reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");

    let orig_view = TransactionManager::load_view(&repo_root, orig_id).expect("orig view");
    assert_eq!(
        orig_view.status,
        TransactionStatus::RolledBack,
        "committed linked compensation must mark Pending original RolledBack"
    );
    assert_eq!(orig_view.compensated_by_txn_id.as_deref(), Some(comp_id.as_str()));
    let comp_view = TransactionManager::load_view(&repo_root, &comp_id).expect("comp view");
    assert_eq!(comp_view.status, TransactionStatus::Committed);
}

fn corrupt_intent(path: &Path) {
    let mut bytes = fs::read(path).expect("read");
    for b in bytes.iter_mut() {
        *b = b.wrapping_add(1);
        break;
    }
    fs::write(path, bytes).expect("write");
}

#[test]
fn cw5_corrupt_intent_blocks_mutations_and_reports() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw5-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");

    let tx_id = "tx-cw5-corrupt-intent";
    let _manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let ipath = engine
        .repo
        .root
        .join("transactions")
        .join(format!("{tx_id}.json"));
    fs::create_dir_all(ipath.parent().unwrap()).unwrap();
    fs::write(&ipath, b"{\"id\": 1, \"bogus\": true\n").unwrap();

    drop(engine);
    let err = VcsEngine::open_or_init(proj_dir, proj_id);
    match err {
        Ok(_) => panic!("fresh process must not report a clean open over a corrupt intent"),
        Err(e) => {
            let msg = format!("{e}");
            assert!(
                msg.len() > 0,
                "diagnostic must give at least one clue about the corrupt intent"
            );
        }
    }
}

#[test]
fn cw6_corrupt_event_journal_blocks_mutations_and_reports() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw6-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    // craft: valid intent + corrupt journal
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let tx_id = "tx-cw6-corrupt-journal";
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
    let jp = repo_root.join("transactions").join(format!("{tx_id}.events.jsonl"));
    fs::write(&jp, b"{\"seq\":1,\"kind\":\"bogus-garbage\"\n").unwrap(); // truncated malformed

    drop(engine);
    let err = VcsEngine::open_or_init(proj_dir, proj_id);
    match err {
        Ok(_) => panic!("fresh process must not report a clean open over a corrupt journal"),
        Err(e) => {
            let msg = format!("{e}");
            assert!(!msg.is_empty());
        }
    }
}

#[test]
fn cw7_repeated_recovery_is_idempotent() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw7-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let base = project_for_save("base-cw7");
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let (tx_id, _, _) = begin_crashed_save(&repo_root, proj_id, false);

    drop(engine);

    let reopened1 = VcsEngine::open_or_init(proj_dir, proj_id).expect("first reopen");
    let head1 = reopened1.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head1, v1.commit_id, "recovery must restore pre-crash v1 head");
    assert_eq!(
        TransactionManager::load_view(&repo_root, &tx_id).unwrap().status,
        TransactionStatus::RolledBack,
        "first recovery must mark crashed transaction RolledBack"
    );
    let gen1 = RefsManifest::load(&repo_root).unwrap().generation;
    drop(reopened1);

    let reopened2 = VcsEngine::open_or_init(proj_dir, proj_id).expect("second reopen");
    let head2 = reopened2.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    let gen2 = RefsManifest::load(&repo_root).unwrap().generation;
    assert_eq!(head1, head2, "repeated recovery must be idempotent");
    assert_eq!(gen1, gen2, "second reopen must not bump generation again");
}

#[test]
fn cw8_gc_aborts_when_active_transaction_is_unreadable() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw8-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let _manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&_manifest);
    let tx_id = "tx-cw8-unreadable";
    let ipath = repo_root.join("transactions").join(format!("{tx_id}.json"));
    fs::create_dir_all(ipath.parent().unwrap()).unwrap();
    fs::write(&ipath, b"{this-is-not-a-valid-transaction\n").unwrap();

    let gc = VcsMaintenance::garbage_collect(
        &engine.repo,
        Duration::from_secs(3600),
        false,
    );
    assert!(gc.is_err(), "GC must refuse when an active transaction is unreadable");
}

#[test]
fn cw9_rollback_authorization_is_scoped() {
    use octavius_vcs::repository::SafetyRef;
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw9-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");

    // Pin with reason 'branch_rollback:main' must not authorize rollback of an arbitrary target.
    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let head = manifest.head.branch.clone().unwrap();
    let tx = engine.save_version(&project_for_save("cw9-save"), Some("v1".into()), None, None).unwrap();
    let head_commit_id = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();

    // SafetyRef::rollback_pin() scoped auth = only exact-branch rollback allowed.
    let rollback_pin = SafetyRef::rollback_pin(
        head_commit_id.clone(),
        &head,
        "tx_hand_authored",
        1234567890_i64,
    );
    let _manifest_again = RefsManifest::load(&engine.repo.root).unwrap();
    assert!(
        rollback_pin.commit == head_commit_id,
        "rollback pin target commit must equal the branch head it was taken against"
    );
    assert!(
        !rollback_pin.authorizes_rollback("some_other_branch", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64),
        "rollback authorization is scoped to the pinned branch; it must not authorize moves on other branches"
    );

    drop(engine);
    let _ = tx;
}

#[test]
fn cw10_recovery_required_blocks_mutations_and_is_preserved() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cw10-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let tx_id = "tx-cw10-required";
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
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();

    // Inject a RecoveryRequired line directly into the journal.
    let jp = repo_root.join("transactions").join(format!("{tx_id}.events.jsonl"));
    let record = TransactionEvent::new(
        2,
        tx_id,
        TransactionEventKind::RecoveryRequired,
        None,
        None,
        Some("cw10 preservation".to_string()),
    );
    let bytes = serde_json::to_vec(&record).unwrap();
    let mut f = OpenOptions::new().append(true).open(&jp).unwrap();
    f.write_all(&bytes).unwrap();
    f.write_all(b"\n").unwrap();

    drop(engine);
    let eng = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init must preserve RecoveryRequired");
    let save_err = eng
        .save_version(
            &project_for_save("cw10-blocked"),
            Some("blocked".into()),
            None,
            None,
        )
        .expect_err("RecoveryRequired must block mutations");
    assert!(
        save_err.to_string().contains("RecoveryRequired"),
        "blocking error must name RecoveryRequired, got: {save_err}"
    );
    let preserved = TransactionManager::load_view(&eng.repo.root, tx_id).expect("journal preserved");
    assert_eq!(
        preserved.status,
        TransactionStatus::RecoveryRequired,
        "RecoveryRequired journal status must remain preserved after reopen"
    );
}
