//! Same-process failure recovery after publication boundary (§10.8, §15.12).

use octavius_vcs::canonical::{canonicalize_project, sha256_hex};
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    PostPublicationResolution, RecoveryEngine, RecoveryPolicy, RefsManifestSnapshot,
    StagingManager, TransactionEvent, TransactionEventKind, TransactionIntent, TransactionKind,
    TransactionManager, TransactionStatus, TransactionType, WorkingSnapshot,
};
use octavius_vcs::Repository;
use tempfile::tempdir;
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};

/// Journals the full evidence chain of a crash publication for `tx_id`, exactly
/// as the funnel emits it: before-image evidence, prepared target-image evidence
/// (hash of the bumped manifest), then the manifest save itself. The intent must
/// already exist and Pending must already be journaled.
fn journal_crash_publication(repo_root: &std::path::Path, tx_id: &str) {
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
}

#[test]
fn test_post_publication_resolution_complete() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_postpub_complete").unwrap();

    let manifest = RefsManifest::load(&repo.root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let working_file = repo.project_dir.join("proj_postpub_complete.octavius");
    let target_proj = octavius_core::fixtures::create_test_project("Target State");
    let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();

    let staging_path = StagingManager::write_staging(&repo.root, "tx_post_comp", &target_bytes, &target_hash).unwrap();
    assert!(staging_path.exists());

    let intent = TransactionIntent {
        id: "tx_post_comp".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx_post_comp"),
        target_project_hash: target_hash,
        working_temp_ref: None,
        refs_generation_before: initial_gen,
        refs_generation_target: target_gen,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo.root).unwrap();

    let ev1 = TransactionEvent::new(1, "tx_post_comp", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();

    let view = TransactionManager::load_view(&repo.root, "tx_post_comp").unwrap();

    // Failure after step 9 (e.g. step 10 journal write failure)
    let res = RecoveryEngine::resolve_post_publication_failure(&repo.root, &working_file, &view, 10);
    assert_eq!(res, PostPublicationResolution::Complete);

    let final_view = TransactionManager::load_view(&repo.root, "tx_post_comp").unwrap();
    assert_eq!(final_view.status, TransactionStatus::Committed);
}

#[test]
fn test_post_publication_resolution_compensate() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_postpub_compensate").unwrap();

    let manifest = RefsManifest::load(&repo.root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    // Step 8 succeeded: refs published as a durable publication with full evidence;
    // working file remains unswapped.
    let working_file = repo.project_dir.join("proj_postpub_compensate.octavius");
    let before_bytes = b"{\"name\":\"Before State\"}";
    let before_hash = sha256_hex(before_bytes);
    std::fs::write(&working_file, before_bytes).unwrap();

    let intent = TransactionIntent {
        id: "tx_post_fail9".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash,
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx_post_fail9"),
        target_project_hash: "target_hash_dummy".to_string(),
        working_temp_ref: None,
        refs_generation_before: initial_gen,
        refs_generation_target: target_gen,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::Rollback,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo.root).unwrap();

    let ev1 = TransactionEvent::new(1, "tx_post_fail9", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();
    journal_crash_publication(&repo.root, "tx_post_fail9");

    let view = TransactionManager::load_view(&repo.root, "tx_post_fail9").unwrap();

    // Persistent failure at step 9 (before file rename) -> Compensate
    let res = RecoveryEngine::resolve_post_publication_failure(&repo.root, &working_file, &view, 8);
    assert_eq!(res, PostPublicationResolution::Compensate);

    let manifest_after = RefsManifest::load(&repo.root).unwrap();
    assert_eq!(manifest_after.generation, target_gen + 1);
}

#[test]
fn test_recovery_required_blocks_state_mutations() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_rec_req").unwrap();

    let manifest = RefsManifest::load(&repo.root).unwrap();
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let intent = TransactionIntent {
        id: "tx_blocked_1".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx_blocked_1"),
        target_project_hash: "dummy_hash".to_string(),
        working_temp_ref: None,
        refs_generation_before: 1,
        refs_generation_target: 2,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo.root).unwrap();

    // Append RecoveryRequired event
    let ev1 = TransactionEvent::new(1, "tx_blocked_1", TransactionEventKind::RecoveryRequired, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();

    // Verify view has RecoveryRequired
    let view = TransactionManager::load_view(&repo.root, "tx_blocked_1").unwrap();
    assert_eq!(view.status, TransactionStatus::RecoveryRequired);

    // Any attempt to begin a new transaction must be refused with RecoveryRequired error!
    let res = TransactionManager::begin(&repo, TransactionType::SaveVersion, serde_json::json!({}), None);
    assert!(res.is_err());
    let err_msg = res.unwrap_err().to_string();
    assert!(err_msg.contains("RecoveryRequired"), "Expected RecoveryRequired error message, got: {err_msg}");
}
