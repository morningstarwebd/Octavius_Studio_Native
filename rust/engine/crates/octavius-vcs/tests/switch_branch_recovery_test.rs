//! Switch-branch crash-recovery witnesses (2026-11-12).
//!
//! Requested as the targeted interruption/reopen test for the `switch_branch`
//! target-hash audit observation: an interrupted switch must remain safe across
//! input variants — an uncommitted target branch (no target hash is recorded),
//! a missing working file (target hash recorded but no staging exists, the
//! exact audit path), and the normal interrupted install.
//!
//! Each witness hands-crafts the interrupted transaction journal with the full
//! publication evidence chain (Pending → RefsBeforeEvidence →
//! RefsTransitionPrepared → manifest save), leaving the transaction short of
//! its authoritative Committed entry, then reopens a fresh process and
//! asserts the recovery contract. A green witness here is evidence of crash
//! behaviour, nothing more — no target-hash branch may silently commit.
//!
//! Disposition of the audit note is written into the execution log
//! (M5_BACKEND_COMPLETION_EXECUTION_LOG_2026-11-12.md, 2026-11-12 addendum):
//! the missing-staging case is fail-closed (Conflict, mutations blocked, refs
//! untouched), never a blind restore.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus, TransactionType,
    WorkingSnapshot,
};
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};
use octavius_vcs::VcsEngine;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

fn seed_engine_v1(proj_dir: &Path, proj_id: &str) -> (VcsEngine, Vec<u8>, String) {
    let p1 = create_test_project("sw-recovery-v1");
    let bytes = octavius_format::encode_project_file(&p1).expect("encode");
    fs::create_dir_all(proj_dir).unwrap();
    fs::write(working_file(proj_dir, proj_id), &bytes).expect("write working file");
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    engine
        .save_version(&p1, Some("v1".into()), None, None)
        .expect("save v1");
    let main_id = engine.repo.get_head_branch().unwrap().id.clone();
    let working_bytes = fs::read(working_file(proj_dir, proj_id)).expect("canonical working file");
    (engine, working_bytes, main_id)
}

fn journal_crash_switch(repo_root: &Path, tx_id: &str, head_branch: &str) {
    let manifest = RefsManifest::load(repo_root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let before_evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    RefsBeforeEvidence::journal(repo_root, tx_id, &before_evidence).expect("evidence journal");

    let mut bumped = manifest.clone();
    bumped.generation = target_gen;
    bumped.head.branch = Some(head_branch.to_string());
    bumped.head.detached_commit = None;
    bumped.updated_by_txn = Some(tx_id.to_string());
    let target_manifest_hash = bumped.canonical_hash().expect("target hash");

    let seq = {
        let events = TransactionEvent::read_journal(repo_root, tx_id).unwrap();
        events.last().map(|e| e.seq + 1).unwrap_or(2)
    };
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(seq, tx_id, TransactionEventKind::RefsTransitionPrepared, None, None, None)
            .with_payload(serde_json::json!({
                "target_manifest_hash": target_manifest_hash,
                "target_generation": target_gen,
                "target_updated_by_txn": tx_id,
                "transitions": [{
                    "transition_id": refs_transition_id(),
                    "transition_index": 0,
                    "op": "head_branch",
                    "ref": {"kind": "head_branch"},
                    "before": manifest.to_value(),
                    "after": bumped.to_value(),
                }],
            })),
    )
    .unwrap();
    bumped.save(repo_root, Some(initial_gen)).unwrap();
}

fn write_switch_intent(
    repo_root: &Path,
    tx_id: &str,
    policy: RecoveryPolicy,
    target_project_hash: &str,
    before_working_hash: &str,
    gen_before: u64,
) {
    let manifest = RefsManifest::load(repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SwitchBranch,
        before: WorkingSnapshot {
            active_branch: manifest.head.branch.clone(),
            head_commit: None,
            working_project_hash: before_working_hash.to_string(),
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: target_project_hash.to_string(),
        working_temp_ref: None,
        refs_generation_before: gen_before,
        refs_generation_target: gen_before + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: policy,
        metadata: serde_json::json!({"switch": true}),
        created_at_ms: 1000,
    };
    intent.write_once(repo_root).unwrap();
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();
}

fn active_branch_id(repo_root: &Path) -> Option<String> {
    RefsManifest::load(repo_root).unwrap().head.branch
}

#[test]
fn switch_to_uncommitted_branch_crash_after_publication_recovers_committed() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "sw-recovery-a-empty";
    let (engine, working_bytes, _main_id) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();
    let target = engine
        .repo
        .create_branch("sw-recovery-empty-b", None, None)
        .expect("create uncommitted branch at the repository layer");
    assert!(target.head_commit_id.is_none(), "the witness requires an uncommitted target branch");

    let gen_before = RefsManifest::load(&repo_root).unwrap().generation;
    let before_hash = octavius_vcs::canonical::sha256_hex(&working_bytes);
    let tx_id = "tx-sw-recovery-a";
    // No working-file bytes exist to install: no recorded target hash, Rollback policy,
    // reference-only publication — the switch is a pure refs head move.
    write_switch_intent(&repo_root, tx_id, RecoveryPolicy::Rollback, "", &before_hash, gen_before);
    journal_crash_switch(&repo_root, tx_id, &target.id);

    drop(engine);
    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("fresh process open");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");

    assert_eq!(
        view.status,
        TransactionStatus::Committed,
        "a reference-only interrupted switch with durable publication evidence commits on recovery"
    );
    assert_eq!(active_branch_id(&repo_root).as_deref(), Some(target.id.as_str()));
    // The working file is untouched by recovery — nothing was ever staged or owed.
    assert_eq!(
        fs::read(working_file(proj_dir, proj_id)).unwrap(),
        working_bytes
    );
    let _ = reopened;
}

#[test]
fn switch_with_missing_working_file_crashes_after_publication_fails_closed() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "sw-recovery-b-missing";
    let (engine, _working_bytes, _main_id) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();
    let target = engine
        .repo
        .create_branch("sw-recovery-missing-b", None, None)
        .expect("create uncommitted branch at the repository layer");

    // Audit scenario: working file is absent, so `switch_branch` stages no install,
    // yet recovery_policy is CompleteTarget with a recorded target hash.
    fs::remove_file(working_file(proj_dir, proj_id)).expect("remove working file");
    let gen_before = RefsManifest::load(&repo_root).unwrap().generation;
    let tx_id = "tx-sw-recovery-b";
    let p1 = create_test_project("sw-recovery-v1");
    let (_bytes, target_hash) = canonicalize_project(&p1).unwrap();
    write_switch_intent(
        &repo_root,
        tx_id,
        RecoveryPolicy::CompleteTarget,
        &target_hash,
        "",
        gen_before,
    );
    journal_crash_switch(&repo_root, tx_id, &target.id);

    drop(engine);
    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("fresh process open");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");

    // Fail closed: no staging was ever written (the working file does not exist),
    // so recovery may not prove the target install. Refuse to claim Committed —
    // journal Conflict and leave refs exactly where the publication left them.
    assert_eq!(
        view.status,
        TransactionStatus::Conflict,
        "an unverifiable interrupted switch with missing staging must be refused, never guessed"
    );
    assert!(view.status.blocks_mutations(), "Conflict must block mutations until reconciled");
    assert_eq!(active_branch_id(&repo_root).as_deref(), Some(target.id.as_str()));
    assert!(
        !working_file(proj_dir, proj_id).exists(),
        "recovery must not fabricate working-file bytes it cannot verify"
    );
    let head = reopened.repo.get_head_branch().unwrap();
    assert_eq!(head.head_commit_id.as_deref(), None, "the uncommitted branch target carries no head commit");
    let _ = reopened;
}

#[test]
fn switch_with_working_file_crash_after_publication_completes_install() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "sw-recovery-c-install";
    let (engine, _v1_bytes, main_id) = seed_engine_v1(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    // Diverge the two branch heads: b2 carries a distinct commit.
    let v1_head = engine.repo.get_head_branch().unwrap().head_commit_id.clone().unwrap();
    let b2 = engine
        .create_branch("sw-recovery-install-b", Some(v1_head), None)
        .expect("create branch from v1");
    engine.switch_branch(&b2.id).expect("switch to b2");
    let p2 = create_test_project("sw-recovery-v2-project");
    engine.save_version(&p2, Some("v2".into()), None, None).expect("save v2");
    engine.switch_branch(&main_id).expect("switch back to main");

    // Hand-craft the interrupted switch main → b2: the staging holds the verified
    // target bytes (v2 canonical), the refs publication lands (head → b2), and
    // the working file install never completes — Committed is unjournaled.
    let gen_before = RefsManifest::load(&repo_root).unwrap().generation;
    let before_bytes = fs::read(working_file(proj_dir, proj_id)).unwrap();
    let before_hash = octavius_vcs::canonical::sha256_hex(&before_bytes);
    let b2_commit = engine.repo.get_branch(&b2.id).unwrap().head_commit_id.unwrap();
    let snapshot = engine.repo.read_snapshot(&engine.repo.read_commit(&b2_commit).unwrap().snapshot_id).unwrap();
    let target_proj = snapshot.decode_project().unwrap();
    let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();

    let tx_id = "tx-sw-recovery-c";
    let _staging = StagingManager::write_staging(&repo_root, tx_id, &target_bytes, &target_hash)
        .expect("staging");
    write_switch_intent(
        &repo_root,
        tx_id,
        RecoveryPolicy::CompleteTarget,
        &target_hash,
        &before_hash,
        gen_before,
    );
    journal_crash_switch(&repo_root, tx_id, &b2.id);

    drop(engine);
    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("fresh process open");
    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");

    assert_eq!(
        view.status,
        TransactionStatus::Committed,
        "the staged interrupted switch completes its install on recovery"
    );
    assert_eq!(active_branch_id(&repo_root).as_deref(), Some(b2.id.as_str()));
    assert_eq!(
        fs::read(working_file(proj_dir, proj_id)).unwrap(),
        target_bytes,
        "recovery must install the staged target bytes, not leave the pre-switch working file in place"
    );
    let _ = reopened;
}
