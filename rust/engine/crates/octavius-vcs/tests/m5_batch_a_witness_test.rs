//! M-5 Batch A — acceptance witnesses for the refs-publication protocol
//! (2026-11-12). Permanent witnesses for the remediation's invariants.
//!
//! These witnesses pin behavior the rest of the suite cannot observe:
//! classification of crashed publications, compensation convergence, journal
//! ordering, milestone and migration evidence attribution, and the fail-closed
//! third-party publication case. Every witness asserts the actual state
//! transition and must fail if the corresponding invariant is removed.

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

fn seed_engine(proj_dir: &Path, proj_id: &str) -> (VcsEngine, String) {
    let p1 = create_test_project("m5-witness-v1");
    let bytes = octavius_format::encode_project_file(&p1).expect("encode");
    std::fs::create_dir_all(proj_dir).unwrap();
    std::fs::write(working_file(proj_dir, proj_id), &bytes).expect("write working file");
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    engine
        .save_version(&p1, Some("v1".into()), None, None)
        .expect("save v1");
    let head = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .unwrap();
    (engine, head)
}

/// Journals the full evidence chain of a crash publication for `tx_id`, exactly
/// as the funnel emits it: before-image evidence, prepared target-image
/// evidence (hash of the bumped manifest), then the manifest save itself. The
/// intent must already exist and Pending must already be journaled.
/// Returns the target manifest hash.
fn journal_crash_publication(repo_root: &Path, tx_id: &str) -> String {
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

fn write_intent(repo_root: &Path, tx_id: &str, policy: RecoveryPolicy, target_hash: &str,
                before_hash: &str, initial_gen: u64, refs_before_generation: u64) {
    let manifest = RefsManifest::load(repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash.to_string(),
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: target_hash.to_string(),
        working_temp_ref: None,
        refs_generation_before: refs_before_generation,
        refs_generation_target: refs_before_generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: policy,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(repo_root).unwrap();
    TransactionEvent::append(
        repo_root,
        &TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None),
    )
    .unwrap();
    let _ = initial_gen;
}

#[test]
fn m5_prepared_evidence_bounds_publication_and_journal_order_is_funnel_order() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a1-order";
    let (engine, _) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let target = create_test_project("m5-a1-target");
    let (target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let working = working_file(proj_dir, proj_id);
    let v1_bytes = fs::read(&working).unwrap();
    let before_hash = octavius_vcs::canonical::sha256_hex(&v1_bytes);

    let tx_id = "tx-m5-a1";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let gen_before = manifest.generation;

    // Journal intent + Pending, then the evidence chain PARTIALLY:
    // before-image evidence and prepared target evidence, but the manifest is
    // NEVER saved (crash between RefsTransitionPrepared and the save).
    let p2_path_staging = StagingManager::write_staging(&repo_root, tx_id, &target_bytes, &target_hash)
        .unwrap();
    assert!(p2_path_staging.exists());

    write_intent(&repo_root, tx_id, RecoveryPolicy::Rollback, &target_hash, &before_hash, gen_before, gen_before);

    let before_evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    RefsBeforeEvidence::journal(&repo_root, tx_id, &before_evidence).expect("evidence journal");

    let mut bumped = manifest.clone();
    bumped.generation = gen_before + 1;
    bumped.updated_by_txn = Some(tx_id.to_string());
    let target_manifest_hash = bumped.canonical_hash().expect("target hash");

    let seq = {
        let events = TransactionEvent::read_journal(&repo_root, tx_id).unwrap();
        events.last().map(|e| e.seq + 1).unwrap_or(2)
    };
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(seq, tx_id, TransactionEventKind::RefsTransitionPrepared, None, None, None)
            .with_payload(serde_json::json!({
                "target_manifest_hash": target_manifest_hash,
                "target_generation": gen_before + 1,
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
    // NO manifest save: the crash happened before the save.

    drop(engine);
    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");

    let view = TransactionManager::load_view(&repo_root, tx_id).expect("view");
    assert_eq!(
        view.status,
        TransactionStatus::RolledBack,
        "an announced-but-never-executed publication must roll back in place"
    );

    // Journal order is the funnel order: Pending(1) < RefsBeforeEvidence(2) < RefsTransitionPrepared(3).
    let events = TransactionEvent::read_journal(&repo_root, tx_id).unwrap();
    let find_seq = |kind: TransactionEventKind| {
        events
            .iter()
            .find(|e| e.kind == kind)
            .map(|e| e.seq)
            .unwrap_or_else(|| panic!("journal must contain {kind:?}"))
    };
    assert!(find_seq(TransactionEventKind::Pending) < find_seq(TransactionEventKind::RefsBeforeEvidence));
    assert!(find_seq(TransactionEventKind::RefsBeforeEvidence) < find_seq(TransactionEventKind::RefsTransitionPrepared));

    // Generation is unchanged and refs were not republished: generation must match pre-crash value.
    let manifest_after = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(manifest_after.generation, gen_before);
    let _ = reopened;
}

#[test]
fn m5_interrupted_compensation_publication_converges_to_rolled_back() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a2-midcomp";
    let (engine, v1_head) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let target = create_test_project("m5-a2-target");
    let (target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let working = working_file(proj_dir, proj_id);
    let v1_bytes = fs::read(&working).unwrap();
    let before_hash = octavius_vcs::canonical::sha256_hex(&v1_bytes);

    let tx_id = "tx-m5-a2-orig";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let gen_before = manifest.generation;

    // Staging exists so the only unresolved work is the refs publication + working file.
    let _ = StagingManager::write_staging(&repo_root, tx_id, &target_bytes, &target_hash).unwrap();

    write_intent(&repo_root, tx_id, RecoveryPolicy::Rollback, &target_hash, &before_hash, gen_before, gen_before);
    let _target_hash_str = journal_crash_publication(&repo_root, tx_id);
    let after_crash_manifest = RefsManifest::load(&repo_root).unwrap();
    let gen_after_crash = after_crash_manifest.generation;
    assert_eq!(gen_after_crash, gen_before + 1);

    drop(engine);

    // Hand-craft the MID-compensation crash: the compensation transaction already
    // published its restore (before-image reinstated at monotonic generation)
    // but crashed before closing the original transaction.
    let comp_id = "tx-m5-a2-comp-midcrash";
    let comp_evidence = RefsBeforeEvidence::from_manifest(&after_crash_manifest).expect("comp evidence");

    let current_snap = RefsManifestSnapshot::from_manifest(&after_crash_manifest);
    let comp_intent = TransactionIntent {
        id: comp_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(comp_id),
        target_project_hash: String::new(),
        working_temp_ref: None,
        refs_generation_before: gen_after_crash,
        refs_generation_target: gen_after_crash + 1,
        refs_before: current_snap.clone(),
        refs_target: RefsManifestSnapshot::from_manifest(
            &RefsManifestSnapshot::from_manifest(&after_crash_manifest).to_manifest(gen_after_crash + 1, Some(comp_id.to_string())),
        ),
        kind: TransactionKind::CompensatingRollback,
        compensates_txn_id: Some(tx_id.to_string()),
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({"compensates": tx_id}),
        created_at_ms: 1000,
    };
    comp_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, comp_id, TransactionEventKind::Pending, Some(tx_id.to_string()), None, None),
    )
    .unwrap();
    RefsBeforeEvidence::journal(&repo_root, comp_id, &comp_evidence).expect("comp evidence journal");

    // Persist the restore: before-image re-instated at gen+1, attributed to comp.
    let mut target_manifest = current_snap.to_manifest(gen_after_crash + 1, Some(comp_id.to_string()));
    let target_manifest_hash = target_manifest.canonical_hash().expect("comp target hash");

    let seq = {
        let events = TransactionEvent::read_journal(&repo_root, comp_id).unwrap();
        events.last().map(|e| e.seq + 1).unwrap_or(2)
    };
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(seq, comp_id, TransactionEventKind::RefsTransitionPrepared, Some(tx_id.to_string()), None, None)
            .with_payload(serde_json::json!({
                "target_manifest_hash": target_manifest_hash,
                "target_generation": gen_after_crash + 1,
                "target_updated_by_txn": comp_id,
                "transitions": [{
                    "transition_id": refs_transition_id(),
                    "transition_index": 0,
                    "op": "compensate_rollback",
                    "ref": {"scope": "whole_manifest"},
                    "before": after_crash_manifest.to_value(),
                    "after": target_manifest.to_value(),
                }],
            })),
    )
    .unwrap();
    // The comp's restore IS durably published.
    target_manifest.save(&repo_root, Some(gen_after_crash)).unwrap();

    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");
    let orig_view = TransactionManager::load_view(&repo_root, tx_id).expect("orig view");
    assert_eq!(
        orig_view.status,
        TransactionStatus::RolledBack,
        "an interrupted compensation publication must converge: orig must reach RolledBack, not wedge"
    );
    let manifest_after = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(manifest_after.generation, gen_after_crash + 1);
    let head_after = reopened.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head_after, v1_head, "compensated refs must restore the v1 head");
}

#[test]
fn m5_corrupt_compensation_journal_fails_closed() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a3-corrupt-comp";
    let (engine, _) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let working = working_file(proj_dir, proj_id);
    let v1_bytes = fs::read(&working).unwrap();
    let target = create_test_project("m5-a3-target");
    let (_target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let before_hash = octavius_vcs::canonical::sha256_hex(&v1_bytes);

    let tx_id = "tx-m5-a3-orig";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let gen_before = manifest.generation;
    write_intent(&repo_root, tx_id, RecoveryPolicy::Rollback, &target_hash, &before_hash, gen_before, gen_before);
    let _ = journal_crash_publication(&repo_root, tx_id);

    drop(engine);

    // Corrupt the compensation handoff directory: a torn journal for the original
    // transaction must refuse open — recovery must not assume anything.
    let journal_path = repo_root.join("transactions").join(format!("{tx_id}.events.jsonl"));
    let mut bytes = fs::read(&journal_path).unwrap();
    bytes.truncate(bytes.len() / 2);
    fs::write(&journal_path, bytes).unwrap();

    let reopened = VcsEngine::open_or_init(proj_dir, proj_id);
    assert!(
        reopened.is_err(),
        "a torn journal must refuse open — recovery never guesses"
    );
}

#[test]
fn m5_save_journal_order_matches_funnel_protocol() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-w8-order";
    let (engine, _) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let tx_dir = repo_root.join("transactions");
    let snapshot_journals = |dir_path: &Path| -> std::collections::BTreeSet<String> {
        if !dir_path.exists() {
            return std::collections::BTreeSet::new();
        }
        fs::read_dir(dir_path)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".events.jsonl"))
            .collect()
    };
    let before = snapshot_journals(&tx_dir);

    let p2 = create_test_project("m5-w8-v2");
    let saved = engine.save_version(&p2, Some("v2".into()), None, None).expect("save v2");
    let _ = saved;

    let after = snapshot_journals(&tx_dir);
    let new_journals: Vec<&String> = after.difference(&before).collect();
    assert_eq!(new_journals.len(), 1, "one journal for the v2 save");
    let tx_id = new_journals[0].trim_end_matches(".events.jsonl").to_string();

    let events = TransactionEvent::read_journal(&repo_root, &tx_id).unwrap();
    let find_seq = |kind: TransactionEventKind| {
        events
            .iter()
            .find(|e| e.kind == kind)
            .map(|e| e.seq)
            .unwrap_or_else(|| panic!("journal must contain {kind:?}"))
    };
    assert_eq!(find_seq(TransactionEventKind::Pending), 1);
    assert!(find_seq(TransactionEventKind::Pending) < find_seq(TransactionEventKind::RefsBeforeEvidence));
    assert!(find_seq(TransactionEventKind::RefsBeforeEvidence) < find_seq(TransactionEventKind::RefsTransitionPrepared));
    assert!(find_seq(TransactionEventKind::RefsTransitionPrepared) < find_seq(TransactionEventKind::RefsPublished));
    assert!(find_seq(TransactionEventKind::RefsPublished) < find_seq(TransactionEventKind::Committed));
    assert_eq!(
        events.last().unwrap().kind,
        TransactionEventKind::Committed,
        "Committed must be the terminal journal entry for a clean save"
    );
}

#[test]
fn m5_compensation_refused_refuses_unexplained_compensation_state() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-w10-refused";
    let (engine, _) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let target = create_test_project("m5-w10-target");
    let (_target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let working = working_file(proj_dir, proj_id);
    let v1_bytes = fs::read(&working).unwrap();
    let before_hash = octavius_vcs::canonical::sha256_hex(&v1_bytes);

    let tx_id = "tx-m5-w10-orig";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let gen_before = manifest.generation;
    write_intent(&repo_root, tx_id, RecoveryPolicy::Rollback, &target_hash, &before_hash, gen_before, gen_before);
    let _ = journal_crash_publication(&repo_root, tx_id);
    let gen_after_crash = RefsManifest::load(&repo_root).unwrap().generation;

    drop(engine);

    // Hand-craft a compensation transaction whose journaled before-image evidence
    // does NOT describe the on-disk manifest — an unexplainable compensation
    // publication. Recovery must refuse rather than overwrite anything.
    let comp_id = "tx-m5-w10-comp";
    let mut bogus = RefsManifest::load(&repo_root).unwrap();
    bogus.generation = gen_after_crash + 123;
    bogus.updated_by_txn = Some("intruder".to_string());
    let bogus_evidence = RefsBeforeEvidence::from_manifest(&bogus).expect("bogus evidence");

    let bogus_snap = RefsManifestSnapshot::from_manifest(&bogus);
    let comp_intent = TransactionIntent {
        id: comp_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(comp_id),
        target_project_hash: String::new(),
        working_temp_ref: None,
        refs_generation_before: gen_after_crash,
        refs_generation_target: gen_after_crash + 1,
        refs_before: bogus_snap.clone(),
        refs_target: bogus_snap,
        kind: TransactionKind::CompensatingRollback,
        compensates_txn_id: Some(tx_id.to_string()),
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({"compensates": tx_id}),
        created_at_ms: 1000,
    };
    comp_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, comp_id, TransactionEventKind::Pending, Some(tx_id.to_string()), None, None),
    )
    .unwrap();
    RefsBeforeEvidence::journal(&repo_root, comp_id, &bogus_evidence).expect("bogus evidence journal");

    let reopened = VcsEngine::open_or_init(proj_dir, proj_id);
    assert!(
        reopened.is_err(),
        "an unexplainable compensation publication must fail closed, not open cleanly"
    );

    let comp_view = TransactionManager::load_view(&repo_root, comp_id).expect("comp view");
    assert_eq!(
        comp_view.status,
        TransactionStatus::RecoveryRequired,
        "compensation refusal must mark the compensation transaction RecoveryRequired"
    );

    // Refs stay at the crash-publication generation: nothing was rolled back or overwritten.
    let manifest_after = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(manifest_after.generation, gen_after_crash);

    let comp_journal = fs::read_to_string(repo_root.join("transactions").join(format!("{comp_id}.events.jsonl"))).unwrap();
    assert!(
        comp_journal.contains("CompensationRefused"),
        "the journal must carry the CompensationRefused diagnostic, got: {comp_journal}"
    );
}

#[test]
fn m5_compensation_reseal_missing_before_evidence_converges() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-w5-reseal";
    let (engine, v1_head) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let working = working_file(proj_dir, proj_id);
    let v1_bytes = fs::read(&working).unwrap();
    let target = create_test_project("m5-w5-target");
    let (_target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let before_hash = octavius_vcs::canonical::sha256_hex(&v1_bytes);

    let tx_id = "tx-m5-w5-orig";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let gen_before = manifest.generation;
    write_intent(&repo_root, tx_id, RecoveryPolicy::Rollback, &target_hash, &before_hash, gen_before, gen_before);
    let _target_hash_str = journal_crash_publication(&repo_root, tx_id);
    let gen_after_crash = {
        let m = RefsManifest::load(&repo_root).unwrap();
        assert_eq!(m.generation, gen_before + 1);
        m.generation
    };

    drop(engine);

    // Hand-craft a compensation journal that crashed before its before-image
    // evidence could be journaled: intent without `RefsBeforeEvidence`, Pending only.
    let comp_id = "tx-m5-w5-comp-reseal";
    let current_snap = RefsManifestSnapshot::from_manifest(&RefsManifest::load(&repo_root).unwrap());
    let comp_intent = TransactionIntent {
        id: comp_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(comp_id),
        target_project_hash: String::new(),
        working_temp_ref: None,
        refs_generation_before: gen_after_crash,
        refs_generation_target: gen_after_crash + 1,
        refs_before: current_snap.clone(),
        refs_target: current_snap,
        kind: TransactionKind::CompensatingRollback,
        compensates_txn_id: Some(tx_id.to_string()),
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({"compensates": tx_id}),
        created_at_ms: 1000,
    };
    comp_intent.write_once(&repo_root).unwrap();
    TransactionEvent::append(
        &repo_root,
        &TransactionEvent::new(1, comp_id, TransactionEventKind::Pending, Some(tx_id.to_string()), None, None),
    )
    .unwrap();
    // Deliberately NO RefsBeforeEvidence journaled for the compensation.

    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");

    let orig_view = TransactionManager::load_view(&repo_root, tx_id).expect("orig view");
    assert_eq!(
        orig_view.status,
        TransactionStatus::RolledBack,
        "a compensation missing its before-image evidence must reseal and converge, not wedge"
    );
    let manifest_after = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(manifest_after.generation, gen_after_crash + 1);
    let head_after = reopened.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head_after, v1_head, "compensated refs must restore the v1 head");

    // The resealed before-image evidence must now be present in the comp journal.
    let comp_events = TransactionEvent::read_journal(&repo_root, comp_id).unwrap();
    assert!(
        comp_events.iter().any(|e| e.kind == TransactionEventKind::RefsBeforeEvidence),
        "the reseal must journal a fresh RefsBeforeEvidence for the compensation"
    );
}

#[test]
fn m5_intervening_third_party_publication_fails_closed() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a4-third-party";
    let (engine, v1_head) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let target = create_test_project("m5-a4-target");
    let (_target_bytes, target_hash) = canonicalize_project(&target).unwrap();
    let working = working_file(proj_dir, proj_id);
    let v1_bytes = fs::read(&working).unwrap();
    let before_hash = octavius_vcs::canonical::sha256_hex(&v1_bytes);

    let tx_id = "tx-m5-a4-orig";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let gen_before = manifest.generation;

    write_intent(&repo_root, tx_id, RecoveryPolicy::Rollback, &target_hash, &before_hash, gen_before, gen_before);
    // Crash publication: refs acknowledged at gen+1 but tx_orig never completed
    // its working-file installation.
    let _ = journal_crash_publication(&repo_root, tx_id);

    // An independent publication lands on top (generation + 1). It is written
    // at the manifest layer because the mutation gate now correctly refuses a
    // second engine operation while the crafted transaction is unresolved.
    let third_party_commit = "third_party_publication_commit";
    {
        let mut manifest = RefsManifest::load(&repo_root).unwrap();
        let branch = manifest.head.branch.clone().expect("branch head");
        manifest
            .branches
            .insert(branch, Some(third_party_commit.to_string()));
        manifest.generation += 1;
        manifest.save(&repo_root, None).unwrap();
    }

    drop(engine);

    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).expect("reopen");

    let orig_view = TransactionManager::load_view(&repo_root, tx_id).expect("orig view");
    assert_eq!(
        orig_view.status,
        TransactionStatus::Conflict,
        "a third-party publication that consumed this transaction's generation must not satisfy its commit condition"
    );
    assert!(orig_view.status.blocks_mutations());

    let head_after = reopened.repo.get_head_branch().unwrap().head_commit_id.clone().unwrap();
    assert_eq!(
        head_after, third_party_commit,
        "the intervening publication must be left in place, not rolled back"
    );
    let _ = v1_head;
}

#[test]
fn m5_milestone_guarded_publication_journals_evidence_in_order() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a6-milestone";
    let (engine, head) = seed_engine(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let gen_before = RefsManifest::load(&repo_root).unwrap().generation;

    let milestone = engine
        .create_milestone(&head, "m5-a6-ms", Some("release 2026".into()), None, false)
        .expect("create milestone");

    // Exactly one generation bump and updated_by_txn attribution.
    let manifest = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(manifest.generation, gen_before + 1);
    assert!(manifest.updated_by_txn.is_some());
    assert!(manifest.milestones.contains_key(&milestone.id));

    // Locate the milestone transaction intent and verify journal order and attribution.
    let mut milestone_tx_id = None;
    for entry in fs::read_dir(repo_root.join("transactions")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            if let Ok(intent) = TransactionIntent::load(&repo_root, path.file_stem().unwrap().to_str().unwrap()) {
                if intent.operation == TransactionType::CreateMilestone {
                    milestone_tx_id = Some(intent.id.clone());
                    break;
                }
            }
        }
    }
    let milestone_tx_id = milestone_tx_id.expect("milestone journal must exist");
    assert_eq!(manifest.updated_by_txn.as_deref(), Some(milestone_tx_id.as_str()));

    let events = TransactionEvent::read_journal(&repo_root, &milestone_tx_id).unwrap();
    let find_seq = |kind: TransactionEventKind| {
        events
            .iter()
            .find(|e| e.kind == kind)
            .map(|e| e.seq)
            .unwrap_or_else(|| panic!("milestone journal must contain {kind:?}"))
    };
    assert!(find_seq(TransactionEventKind::Pending) < find_seq(TransactionEventKind::RefsBeforeEvidence));
    assert!(find_seq(TransactionEventKind::RefsBeforeEvidence) < find_seq(TransactionEventKind::RefsTransitionPrepared));
    assert!(find_seq(TransactionEventKind::RefsTransitionPrepared) < find_seq(TransactionEventKind::RefsPublished));
    assert!(find_seq(TransactionEventKind::RefsPublished) < find_seq(TransactionEventKind::Committed));
}

#[test]
fn m5_migration_refs_rewrite_is_evidence_attributed() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "m5-a7-migration";
    let mut engine = VcsEngine::open_or_init(proj_dir, proj_id).unwrap();
    assert_eq!(engine.repo.meta.repo_schema_version, 1);

    let p1 = create_test_project("m5-mig-v1");
    engine
        .save_version(&p1, Some("v1 before migration".into()), None, None)
        .expect("save v1");
    let gen_before = RefsManifest::load(&engine.repo.root).unwrap().generation;

    let report = engine.migrate_v1_to_v2().expect("migration");
    assert!(report.success);

    let manifest_after = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(
        manifest_after.generation, gen_before + 1,
        "migration refs rewrite must bump generation exactly once"
    );
    assert_eq!(
        manifest_after.updated_by_txn.as_deref(),
        Some("migration_v1_to_v2"),
        "migration refs rewrite must be attributed to the stable migration transaction id"
    );

    // The migration's evidence journal exists and carries the full funnel sequence.
    let events = TransactionEvent::read_journal(&engine.repo.root, "migration_v1_to_v2")
        .expect("migration journal must be readable");
    let find_seq = |kind: TransactionEventKind| {
        events
            .iter()
            .find(|e| e.kind == kind)
            .map(|e| e.seq)
            .unwrap_or_else(|| panic!("migration journal must contain {kind:?}"))
    };
    assert_eq!(find_seq(TransactionEventKind::Pending), 1, "migrations journal Pending first");
    assert!(find_seq(TransactionEventKind::Pending) < find_seq(TransactionEventKind::RefsBeforeEvidence));
    assert!(find_seq(TransactionEventKind::RefsBeforeEvidence) < find_seq(TransactionEventKind::RefsTransitionPrepared));
    assert!(find_seq(TransactionEventKind::RefsTransitionPrepared) < find_seq(TransactionEventKind::RefsPublished));
    assert!(find_seq(TransactionEventKind::RefsPublished) < find_seq(TransactionEventKind::Committed));
}
