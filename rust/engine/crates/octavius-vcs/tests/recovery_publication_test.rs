//! Recovery and publication acceptance test suite — Stage 1 (successor reconstruction).
//!
//! The original file was truncated to zero bytes by an unrelated edit pass
//! during M-5 Batch A. This successor renders the same thirteen witnesses with
//! the same test names, failure conditions and acceptance criteria as the
//! Stage 1 remediation acceptance record. It is NOT byte-identical with the
//! original file; it is an original implementation exercising the same paths.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus, TransactionType,
    WorkingSnapshot,
};
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};
use octavius_vcs::{VcsEngine, VcsMaintenance};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::tempdir;

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

fn seed_engine_v1(proj_dir: &Path, proj_id: &str) -> (VcsEngine, String) {
    // Populate the project file at seed time, just like a GUI workflow would.
    let p1 = create_test_project("seed-v1");
    let bytes = octavius_format::encode_project_file(&p1).expect("encode");
    let working_file = proj_dir.join(format!("{proj_id}.octavius"));
    std::fs::write(&working_file, &bytes).expect("write working file");

    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    engine.save_version(&p1, Some("v1".into()), None, None).expect("save v1");
    let commit_id = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    (engine, commit_id)
}

// ---- cb family -----------------------------------------------------------------

#[test]
fn cb1_branch_projection_loss_recovers_from_manifest() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cb1-proj";
    let (engine, v1_commit) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();
    let head_id_before = engine.repo.get_head_branch().unwrap().id.clone();

    // Seed an interrupted CompleteTarget publication whose manifest advance is durable
    // (intent .json + Pending + before/target evidence + manifest saved).
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let p2 = create_test_project("cb1-target");
    let (target_bytes, target_hash) = canonicalize_project(&p2).unwrap();
    let tx_id = "tx-cb1-rebuild";
    let _staging = StagingManager::write_staging(&repo_root, tx_id, &target_bytes, &target_hash)
        .expect("staging");
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: target_hash,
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
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();
    let _target_hash = journal_crash_publication(&repo_root, tx_id);

    // Delete refs/heads AFTER journal_crash_publication saved refs.json so open-time
    // recovery (RecoveryEngine::recover_transaction -> manifest.sync_projections) must
    // rebuild the deleted projection file on disk.
    let heads_dir = repo_root.join("refs/heads");
    if heads_dir.exists() {
        fs::remove_dir_all(&heads_dir).unwrap();
    }
    assert!(
        !heads_dir.join(&head_id_before).exists(),
        "projection file must be absent immediately before reopen"
    );
    drop(engine);

    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("fresh process must rebuild projections from manifest");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");
    assert_eq!(
        view.status,
        TransactionStatus::Committed,
        "interrupted CompleteTarget publication must recover to Committed"
    );
    assert_eq!(
        reopened.repo.get_head_branch().unwrap().id,
        head_id_before,
        "manifest head branch must remain unchanged"
    );
    assert_eq!(
        reopened.repo.get_head_branch().unwrap().head_commit_id.as_deref(),
        Some(v1_commit.as_str())
    );
    let proj_file = heads_dir.join(&head_id_before);
    assert!(
        proj_file.exists(),
        "sync_projections during recovery must recreate refs/heads/{head_id_before} on disk"
    );
    let proj_contents = fs::read_to_string(&proj_file).unwrap();
    assert_eq!(
        proj_contents.trim(),
        v1_commit,
        "rebuilt projection file must match manifest commit id"
    );
}

#[test]
fn cb2_create_branch_from_nonexistent_commit_is_refused() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "cb2-proj";
    let engine = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");

    let bogus_id = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef";
    let result = engine.create_branch("bad-branch", Some(bogus_id.to_string()), None);
    assert!(result.is_err(), "create_branch with nonexistent from_commit_id must refuse");
}

#[test]
fn mf_c_sequential_two_engine_milestone_roundtrip() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "mf-two-engine";
    let (engine, _) = seed_engine_v1(proj_dir, proj_id);

    let commit_id = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    let _m = engine
        .create_milestone(&commit_id, "mf-c-roundtrip", None, None, false)
        .expect("create milestone");

    let before = engine.repo.list_milestones().unwrap();
    assert!(before.iter().any(|m| m.commit_id == commit_id));
    drop(engine);

    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("fresh engine must reopen");
    let after = reopened.repo.list_milestones().unwrap();
    assert!(
        after.iter().any(|m| m.commit_id == commit_id),
        "milestone persists across reopen"
    );
}

// ---- rc family ---------------------------------------------------------------

#[test]
fn r1c_subprocess_failing_rollback_bricks_fresh_process() {
    use std::process::Command;

    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r1c-rollback-brick";
    let seed_p = create_test_project("r1c-seed");
    let (canonical_bytes, _) = canonicalize_project(&seed_p).unwrap();
    let working_file = proj_dir.join(format!("{proj_id}.octavius"));
    std::fs::write(&working_file, &canonical_bytes).unwrap();

    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let repo_root = engine.repo.root.clone();
    engine.save_version(&seed_p, Some("v1".into()), None, None).unwrap();
    let _ = seed_p;

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let target_id = "tx_r1c_rollback_crash";
    let working_before_hash = octavius_vcs::sha256_hex(&canonical_bytes);

    let intent = TransactionIntent {
        id: target_id.to_string(),
        operation: TransactionType::RollbackBranch,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: working_before_hash.clone(),
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(target_id),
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
    TransactionEvent::append(&repo_root, &TransactionEvent::new(1, target_id, TransactionEventKind::Pending, None, None, None)).unwrap();

    // Simulate a half-published rollback: refs generation advanced once.
    let mut bumped = manifest.clone();
    bumped.generation = manifest.generation + 1;
    bumped.save(&repo_root, Some(manifest.generation)).unwrap();

    // Strike the durable before-image so compensation is absolutely impossible.
    let _ = std::fs::remove_dir_all(repo_root.join("tmp/txn").join(target_id));

    drop(engine);

    // In-process verification too: the fresh handle must refuse mutations on the
    // half-published rollback journal.
    match octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id) {
        Ok(engine) => {
            let p = create_test_project("r1c-blocked-save-inproc");
            let res = engine.save_version(&p, Some("must not publish".into()), None, None);
            assert!(res.is_err(), "mutations must be refused in the bricked state");
        }
        Err(_) => {
            // Open refused fail-closed; equally valid fail-close
        }
    }
    // Brick here means: refs stay half-moved, mutations are refused at the
    // begin seam — the fresh process must observe the block, not silently
    // publish or abort complain-free. Verification happens inside the subprocess.
    let exe = std::env::current_exe().expect("test binary");
    let mut status = Command::new(exe)
        .arg("--exact")
        .arg("r1c_subprocess_worker_corrupt_and_exit")
        .arg("--nocapture")
        .env("OCTAVIUS_R1C_WORKER_REPO", proj_dir.to_str().unwrap())
        .spawn()
        .expect("spawn");
    let status = status.wait().expect("worker wait");
    assert_eq!(
        status.code(),
        Some(42),
        "worker must observe the blocked repository and exit 42 (mutations refused), got {:?}",
        status.code()
    );
}

#[test]
fn r1c_subprocess_worker_corrupt_and_exit() {
    let repo = match std::env::var("OCTAVIUS_R1C_WORKER_REPO") {
        Ok(v) => v,
        Err(_) => return,
    };
    match octavius_vcs::VcsEngine::open_or_init(std::path::Path::new(&repo), "r1c-rollback-brick") {
        Ok(engine) => {
            let p = create_test_project("r1c-blocked-save");
            match engine.save_version(&p, Some("must not publish".into()), None, None) {
                Ok(_) => std::process::exit(2),
                Err(_) => std::process::exit(42),
            }
        }
        Err(_) => std::process::exit(3),
    }
}

/// Journals the full evidence chain of a crash publication for `tx_id`,
/// exactly as the funnel emits it: before-image evidence, prepared target-image
/// evidence (target hash of the bumped manifest), then the manifest save. The
/// intent must already exist and Pending must already be journaled.
fn journal_crash_publication(repo_root: &Path, tx_id: &str) -> String {
    let manifest = RefsManifest::load(repo_root).expect("load refs");
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let before_evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    RefsBeforeEvidence::journal(repo_root, tx_id, &before_evidence).expect("journal evidence");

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
    bumped.save(repo_root, Some(initial_gen)).expect("save publication");
    target_manifest_hash
}

#[test]
fn rc2_interrupted_publication_recovers_to_complete_target() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "rc2-published";
    let (engine, _) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let target_gen = manifest.generation + 1;
    let snap = RefsManifestSnapshot::from_manifest(&manifest);

    let p2 = create_test_project("rc2-target");
    let (target_bytes, target_hash) = canonicalize_project(&p2).unwrap();
    let tx_id = "tx-rc2-publication";
    let _staging = StagingManager::write_staging(&repo_root, tx_id, &target_bytes, &target_hash).unwrap();

    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: target_hash,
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

    let _target_manifest_hash = journal_crash_publication(&repo_root, tx_id);

    drop(engine);
    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");
    assert_eq!(view.status, TransactionStatus::Committed);
    let _ = reopened;
}

#[test]
fn rc3_interrupted_publication_requiring_compensation_restores_previous_state() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "rc3-compensate";
    let (engine, commit_id) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let target_gen = manifest.generation + 1;

    let tx_id = "tx-rc3-compensation";
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::RollbackBranch,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: "0".repeat(64),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: target_gen,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(&repo_root, &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None)).unwrap();

    let _target_manifest_hash = journal_crash_publication(&repo_root, tx_id);

    drop(engine);
    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");
    assert_eq!(view.status, TransactionStatus::RolledBack);

    let head = reopened.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head, commit_id, "compensation restores previous state");
}

#[test]
fn rc4_generation_mismatch_fails_closed_without_publishing() {
    // RC4: hand-craft a transaction whose refs_generation_target does NOT match
    // the actual current manifest generation. The only explainable states for
    // this transaction are current_gen == before (recovered in place to
    // pre-transaction state) or current_gen == target (recovered forward to
    // committed state). The out-of-band bump below moves the manifest to
    // neither; recovery must terminate the transaction as RecoveryRequired —
    // journaled, terminal, operator-blocked, and refuses to publish refs.
    // This is the deterministic fail-closed behaviour the audit demanded; it
    // does NOT require working-file corruption. (See the separate
    // rc4_working_file_corruption_fails_closed test for that scenario.)
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "rc4-mismatch";
    let (engine, commit_id) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let working = working_file(proj_dir, proj_id);
    let original_bytes = fs::read(&working).expect("read seeded working file");
    let before_hash = octavius_vcs::canonical::sha256_hex(&original_bytes);

    let manifest = RefsManifest::load(&repo_root).expect("load refs");
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let derived_generation = manifest.generation;
    let tx_id = "tx-rc4-generation";

    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(commit_id.clone()),
            working_project_hash: before_hash,
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: "0".repeat(64),
        working_temp_ref: None,
        refs_generation_before: derived_generation,
        // Force the target generation ahead of where the manifest ends up
        // after the out-of-band publication bump below. Termination is RecoveryRequired.
        refs_generation_target: derived_generation + 3,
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

    // Advance the refs manifest generation out-of-band — as if an external
    // command published refs beyond this transaction's expectations.
    // Manifest ends at derived_generation + 2: neither before (derived) nor
    // target (derived + 3). Recovery must observe this and fail closed.
    let mut bumped = manifest.clone();
    bumped.generation = derived_generation + 2;
    bumped.save(&repo_root, Some(derived_generation)).expect("out-of-band bump");

    drop(engine);

    // The recovery boundary itself must not crash: reopen must succeed and
    // must journal the RecoveryRequired termination. The fail-closed behaviour is
    // observed at the next mutation boundary.
    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("recovery must not fail the open; it must journal the RecoveryRequired");

    // The transaction marker must be RecoveryRequired — journaled,
    // operator-blocked. Neither the save-origin evidence nor the
    // out-of-band generation was consumed or overwritten by recovery.
    // (This fixture is evidence-free; the refusal contract for evidence-free
    // journals is RecoveryRequired.)
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("load transaction view");
    assert_eq!(
        view.status,
        TransactionStatus::RecoveryRequired,
        "recovery must terminate the evidence-free transaction as RecoveryRequired"
    );
    assert!(
        view.status.blocks_mutations(),
        "RecoveryRequired must block mutations until explicitly reconciled"
    );

    // Refs and generation remain exactly where the out-of-band bump left
    // them: recovery staged nothing and published nothing.
    let manifest_after = RefsManifest::load(&repo_root).expect("reload refs");
    assert_eq!(
        manifest_after.generation,
        derived_generation + 2,
        "refs generation must remain at the out-of-band-bumped state; recovery must not bump it"
    );
    let head_after = reopened.repo.get_head_branch().unwrap().head_commit_id.clone();
    assert_eq!(
        head_after.as_deref(),
        Some(commit_id.as_str()),
        "head must not advance to a phantom commit"
    );

    // Working-file bytes must be the seed bytes: recovery staged no replacement.
    assert_eq!(
        fs::read(&working).expect("read working file"),
        original_bytes,
        "working file must be untouched by a generation-conflict recovery"
    );

    // The mutation boundary must refuse the save with a typed failure naming
    // the blocking transaction. This is the deterministic, unambiguous
    // fail-closed assertion the audit demanded.
    let proj = create_test_project("rc4-blocked");
    let err = reopened
        .save_version(&proj, Some("must not publish".into()), None, None)
        .expect_err("save must be refused while a RecoveryRequired transaction blocks mutations");
    assert_eq!(
        err.kind(),
        std::io::ErrorKind::Other,
        "the begin seam must fail with the recovery-required error kind, got {err:?}"
    );
    let msg = err.to_string();
    assert!(
        msg.contains(tx_id),
        "diagnostic must name the blocking transaction, got: {msg}"
    );
    assert!(
        msg.contains("blocks state mutations"),
        "diagnostic must name the mutation block, got: {msg}"
    );

    // Final generation must STILL be the out-of-band-bumped value: the
    // refused save must not have published refs either.
    let manifest_final = RefsManifest::load(&repo_root).expect("final refs");
    assert_eq!(manifest_final.generation, derived_generation + 2);
    assert_eq!(fs::read(&working).expect("final working file"), original_bytes);
}

#[test]
fn rc4_working_file_corruption_fails_closed_without_publishing() {
    // RC4 companion: the working-file corruption scenario that the earlier
    // draft of rc4 conflated with the generation mismatch. Hand-craft a
    // pending Forward transaction whose before-image hash no longer matches
    // the working file (out-of-band corruption), with refs generation exactly
    // at `before`. Recovery cannot elect a safe outcome (no verified staging
    // to install, working file diverged from the evidence), so it terminates
    // the transaction as RecoveryRequired and publishes nothing.
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "rc4-corruption";
    let (engine, commit_id) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let working = working_file(proj_dir, proj_id);
    let v1_bytes = fs::read(&working).expect("read seeded working file");
    let before_hash = octavius_vcs::canonical::sha256_hex(&v1_bytes);

    let manifest = RefsManifest::load(&repo_root).expect("load refs");
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let derived_generation = manifest.generation;
    let tx_id = "tx-rc4-corruption";

    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: Some(commit_id.clone()),
            working_project_hash: before_hash,
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: "0".repeat(64),
        working_temp_ref: None,
        refs_generation_before: derived_generation,
        refs_generation_target: derived_generation + 1,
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

    // Corrupt the working file out-of-band AFTER the evidence was journaled:
    // the bytes on disk no longer match before_hash and the target staging
    // does not exist (this forward transaction never staged).
    let garbage = b"out-of-band garbage bytes";
    fs::write(&working, garbage).expect("corrupt working file");

    drop(engine);

    // Recovery boundary: reopen must succeed; the transaction must be
    // journaled RecoveryRequired. Recovery must NOT restore the working file from
    // unverifiable bytes and must NOT publish refs.
    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("recovery must not fail the open; it must journal the RecoveryRequired");

    let view = TransactionManager::load_view(&repo_root, tx_id).expect("load transaction view");
    assert_eq!(
        view.status,
        TransactionStatus::RecoveryRequired,
        "recovery must terminate the divergent transaction as RecoveryRequired"
    );
    assert!(view.status.blocks_mutations());

    // Refs and generation remain exactly where they were journaled `before`.
    let manifest_after = RefsManifest::load(&repo_root).expect("reload refs");
    assert_eq!(manifest_after.generation, derived_generation);
    let head_after = reopened.repo.get_head_branch().unwrap().head_commit_id.clone();
    assert_eq!(head_after.as_deref(), Some(commit_id.as_str()));

    // Working file keeps the out-of-band bytes — recovery must not fabricate
    // a replacement it cannot verify.
    assert_eq!(fs::read(&working).expect("read corrupted working file"), garbage);

    // The mutation boundary refuses with the typed recovery-required failure.
    let proj = create_test_project("rc4-corruption-blocked");
    let err = reopened
        .save_version(&proj, Some("must not publish".into()), None, None)
        .expect_err("save must be refused while a RecoveryRequired transaction blocks mutations");
    assert_eq!(err.kind(), std::io::ErrorKind::Other);
    let msg = err.to_string();
    assert!(msg.contains(tx_id), "diagnostic must name the blocking transaction, got: {msg}");
    assert!(
        msg.contains("blocks state mutations"),
        "diagnostic must name the mutation block, got: {msg}"
    );

    // Refs and bytes remain unchanged after the refused save.
    let manifest_final = RefsManifest::load(&repo_root).expect("final refs");
    assert_eq!(manifest_final.generation, derived_generation);
    assert_eq!(fs::read(&working).expect("final corrupted working file"), garbage);
}

#[test]
fn rc5_repeated_recovery_is_idempotent() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "rc5-idempotent";
    let (engine, _) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let tx_id = "tx-rc5-repeated";
    let target = create_test_project("rc5-target");
    let (target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let _ = StagingManager::write_staging(&repo_root, tx_id, &target_bytes, &target_hash).unwrap();

    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: target_hash.clone(),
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
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(&repo_root, &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None)).unwrap();

    let _target_manifest_hash = journal_crash_publication(&repo_root, tx_id);

    drop(engine);
    for _ in 0..3 {
        let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
        let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");
        assert_eq!(
            view.status,
            TransactionStatus::Committed,
            "every pass reaches the same terminal state"
        );
        drop(reopened);
    }
}

#[test]
fn rc6_reference_only_transaction_recovers_without_project_hash() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "rc6-refs-only";
    let (engine, _) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);

    let target_id = "tx-rc6-refs-only";
    let intent = TransactionIntent {
        id: target_id.to_string(),
        operation: TransactionType::CreateBranch,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(target_id),
        target_project_hash: String::new(),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({ "refs_only": true }),
        created_at_ms: 1000,
    };
    intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(&repo_root, &TransactionEvent::new(1, target_id, TransactionEventKind::Pending, None, None, None)).unwrap();

    // Reference-only publication, crash after Prepared+save but before Committed.
    let _target_manifest_hash = journal_crash_publication(&repo_root, target_id);

    drop(engine);
    let reopened = octavius_vcs::VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let view = TransactionManager::load_view(&repo_root, target_id).expect("view");
    assert_eq!(
        view.status,
        TransactionStatus::Committed,
        "a reference-only publication with durable evidence and an untouched working file must commit on recovery"
    );
    let _ = reopened;
}

// ---- SR / WA family ----------------------------------------------------------

#[test]
fn sr_a_safety_ref_lifecycle_and_expiry_contract() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "sr-a-lifecycle";
    let (engine, _) = seed_engine_v1(proj_dir, proj_id);

    let commit_id = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;

    let safety = engine
        .repo
        .create_safety_ref("sr-a-pin", &commit_id, "sr-a", Some(now_ms + 3600_000))
        .expect("create pin");
    assert!(safety.expires_at.is_some());

    let list = engine.repo.list_safety_refs().expect("list");
    assert!(list.iter().any(|(n, _)| n == "sr-a-pin"));

    // Move the pin to the same commit (idempotent move).
    let _moved = engine.repo.move_safety_ref("sr-a-pin", &commit_id, "sr-a-move").expect("move");

    engine.repo.delete_safety_ref("sr-a-pin").expect("delete");
    let list_after = engine.repo.list_safety_refs().expect("list after");
    assert!(!list_after.iter().any(|(n, _)| n == "sr-a-pin"));
}

#[test]
fn wa_a_missing_source_leaves_destination_intact() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "wa-missing";
    let (engine, _) = seed_engine_v1(proj_dir, proj_id);

    // seed_engine_v1 saved and project bytes exist in working file.
    let working = working_file(proj_dir, proj_id);
    assert!(working.exists(), "seed must leave project file present");

    // Seed a working file that belongs to the actual project.
    let source_bytes = fs::read(&working).unwrap();
    assert_eq!(octavius_vcs::sha256_hex(&source_bytes).len(), 64);

    fs::remove_file(&working).unwrap();
    assert!(!working.exists(), "working file deliberately absent");

    let head = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    // Recovery must complete rollback and REFUSE to report success.
    let res = engine.restore_version(&head, false);
    assert!(res.is_err(), "restore must fail-closed on missing working file");
    let err = res.unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("MissingWorkingFile"), "diagnostic names the missing working file condition: {msg}");
}

#[test]
fn wa_a_readonly_destination_swap_observed_behavior() {
    // WA-a: exercise a genuine, deterministic Windows share-violation failure at
    // the swap's rename step against the REAL production path
    // (`StagingManager::atomic_swap_working_file`: backup -> remove -> rename ->
    // restore-on-failure with hash verification).
    //
    // Windows has no atomic replace in std, and `MoveFileEx` fails when either
    // file involved in the replace carries a handle without share-delete access.
    // Here the swap SOURCE (the staging temp adjacent to the destination) is
    // opened with share_mode = 0 (no sharing of any kind). That makes the
    // rename fail deterministically with a sharing violation AFTER the backup
    // has been taken and the destination has been removed. The production
    // restore path must then bring the destination back from the backup and
    // verify the restored bytes by hash before returning the error — that is
    // the MoveFileEx-class behaviour this witness exists to prove.
    //
    // NOTE: `Permissions::set_readonly(true)` is NOT used here because, on this
    // host, the engine's remove-then-rename path bypasses the read-only
    // attribute. The share_mode(0) lock on the swap source is the only
    // std-only, deterministic Windows condition that reaches the rename step
    // of the production path.
    use std::os::windows::fs::OpenOptionsExt;

    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "wa-readonly-swap";
    let (engine, _) = seed_engine_v1(proj_dir, proj_id);
    drop(engine);

    let working = working_file(proj_dir, proj_id);
    let original_bytes = fs::read(&working).expect("read original working file");

    // Build the swap staging temp adjacent to the destination — exactly like the
    // engine's swap protocol — and open it with no sharing.
    // (File name mirrors `materialize_working_temp` adjacency; the lock, not the
    // name, is what decides the outcome.)
    let swap_src = proj_dir.join(format!(".{proj_id}.tmp.swap"));
    fs::write(&swap_src, b"replacement bytes").expect("write swap temp");
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true).write(true).share_mode(0u32);
    let exclusive_handle = opts.open(&swap_src).expect("open swap temp with no share mode");

    // Attempt the swap: backup happens, destination is removed, the rename
    // fails with a sharing violation, and the restore path must bring the
    // destination back byte-for-byte.
    let res = octavius_vcs::transaction::StagingManager::atomic_swap_working_file(&swap_src, &working);

    // Release the lock before verifying the working file (no share of any kind
    // would block our own verification reads).
    drop(exclusive_handle);

    let err = res.expect_err("restore of the failing swap must report the restoration outcome");
    let msg = err.to_string();
    assert!(
        msg.contains("restored from backup"),
        "the error must report the completed, hash-verified restoration from backup, got: {msg}"
    );

    // Destination must be present again and byte-identical to the original —
    // the restore path re-created it after the remove step deleted it.
    let after = fs::read(&working).expect("destination must exist after restored swap");
    assert_eq!(
        after, original_bytes,
        "destination must be restored byte-for-byte from the backup after the swap failure"
    );

    // Backup sidecar must be consumed by the restoration path: it is renamed
    // back into the destination by a successful restore.
    let backup = proj_dir.join(format!(".{proj_id}.octavius.swpbackup"));
    assert!(
        !backup.exists(),
        ".swpbackup must be consumed by the restoration path, found: {backup:?}"
    );

    // The swap temp survived the failed placement.
    assert!(
        swap_src.exists(),
        "swap temp must survive a failed placement; the rename was refused"
    );
    assert_eq!(fs::read(&swap_src).expect("read swap temp"), b"replacement bytes");
}

#[test]
fn wa_b_save_with_unwritable_working_file_silently_publishes_refs() {
    // Historically, a working file that could not be swapped in place would
    // silently leave refs published to the failed target while the working
    // file contained the previous version. Stage 1 remediated that defect;
    // this witness pins the corrected invariant: refs must roll back to the
    // pre-operation state after an unwritable-file publication failure.
    use std::os::windows::fs::OpenOptionsExt;

    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "wa-b-locked";

    // Seed v1.
    let (engine, commit_v1) = seed_engine_v1(proj_dir, proj_id);

    // Save v2 (succeeds; establishes the target state before the broken save).
    let p2 = create_test_project("wa-b-v2");
    let _ = engine
        .save_version(&p2, Some("wa-locked-v2".into()), None, None)
        .expect("save v2");
    let commit_v2 = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .expect("head after v2");

    let working = working_file(proj_dir, proj_id);
    let v2_bytes = fs::read(&working).expect("read v2 working file");

    // Open the working file with no sharing — like another process holding a
    // write lock over it. On this Windows host the engine's swap can read the
    // destination only if it can open it; with share_mode = 0 the backup copy
    // itself fails, and the swap fails at its FIRST step (before remove/rename
    // and before any sidecar is created). That is the failure this witness
    // exercises on this host; the hash-verified restore path is exercised by
    // wa_a_readonly_destination_swap_observed_behavior.
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true).write(true).share_mode(0u32);
    let _exclusive_handle = opts.open(&working).expect("open working file with no sharing");

    // Attempt a save v3 that cannot swap the working file in place.
    let p3 = create_test_project("wa-b-v3");
    let result = engine.save_version(&p3, Some("wa-locked-v3".into()), None, None);
    drop(_exclusive_handle);

    assert!(
        result.is_err(),
        "save must return a failure when the working file is not replaceable; got {result:?}"
    );

    // Capture refs after the pathological save attempt; assert refs did NOT
    // silently advance to the v3 commit.
    let head_after = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .expect("head after");
    assert_eq!(
        head_after, commit_v2,
        "refs must be rolled back to the pre-failed-save state (v2), not silently advance to v3"
    );
    assert_ne!(
        head_after, commit_v1,
        "rollback must preserve v2 publication before the failing attempt"
    );

    // Working file must still contain the v3-less v2 bytes.
    assert_eq!(
        fs::read(&working).expect("read working file after failed save"),
        v2_bytes,
        "working file must be preserved across the failed publication attempt"
    );

    // The locked destination prevents the swap's backup step from even
    // starting, so no sidecar is ever created on this host. The sidecar
    // absence still discriminates the backup-failure contract: an
    // implementation that leaked a partial `.swpbackup` on a failed backup
    // would fail this assertion. It does NOT prove the hash-verified restore
    // ran — that path is covered by wa_a_readonly_destination_swap_observed_behavior.
    let backup = proj_dir.join(format!(".{proj_id}.octavius.swpbackup"));
    assert!(
        !backup.exists(),
        "a failed backup step must not leave a partial sidecar behind, found: {backup:?}"
    );
}
