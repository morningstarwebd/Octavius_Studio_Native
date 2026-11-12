//! Deterministic crash recovery matrix testing all durable boundaries (§10.8, §15.3, §15.8).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::{canonicalize_project, sha256_hex};
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryEngine, RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent,
    TransactionEventKind, TransactionIntent, TransactionKind, TransactionManager,
    TransactionStatus, TransactionType, WorkingSnapshot,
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
fn test_crash_before_step_8_rolls_back_in_place() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_crash_pre8").unwrap();

    let manifest = RefsManifest::load(&repo.root).unwrap();
    let initial_gen = manifest.generation;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let working_file = repo.project_dir.join("proj_crash_pre8.octavius");
    let before_bytes = b"{\"name\":\"Before State\"}";
    std::fs::write(&working_file, before_bytes).unwrap();
    let before_hash = sha256_hex(before_bytes);

    // Intent prepared, generation not yet bumped on manifest (step 8 not reached)
    let intent = TransactionIntent {
        id: "tx_pre8".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash.clone(),
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx_pre8"),
        target_project_hash: "target_hash_dummy".to_string(),
        working_temp_ref: None,
        refs_generation_before: initial_gen,
        refs_generation_target: initial_gen + 1,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&repo.root).unwrap();

    let ev1 = TransactionEvent::new(1, "tx_pre8", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();

    let view = TransactionManager::load_view(&repo.root, "tx_pre8").unwrap();

    // Run recovery
    let status = RecoveryEngine::recover_transaction(&repo.root, &working_file, &view, &[view.clone()]).unwrap();
    assert_eq!(status, TransactionStatus::RolledBack, "Crash before step 8 must roll back in place");

    // Manifest generation must remain unchanged
    let manifest_after = RefsManifest::load(&repo.root).unwrap();
    assert_eq!(manifest_after.generation, initial_gen);
}

#[test]
fn test_crash_between_step_8_and_9_complete_target() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_crash_post8").unwrap();

    let manifest = RefsManifest::load(&repo.root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let working_file = repo.project_dir.join("proj_crash_post8.octavius");
    let before_proj = create_test_project("Before State");
    let (before_bytes, before_hash) = canonicalize_project(&before_proj).unwrap();
    std::fs::write(&working_file, &before_bytes).unwrap();

    let target_proj = create_test_project("Target Completed State");
    let (target_bytes, target_hash) = canonicalize_project(&target_proj).unwrap();

    // Stage target project
    let staging_path = StagingManager::write_staging(&repo.root, "tx_post8", &target_bytes, &target_hash).unwrap();
    assert!(staging_path.exists());

    let intent = TransactionIntent {
        id: "tx_post8".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash,
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: target_hash.clone(),
            dirty: false,
            journal_seq: 1,
        },
        target_project_staging_ref: StagingManager::staging_ref("tx_post8"),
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

    let ev1 = TransactionEvent::new(1, "tx_post8", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();

    // Step 8 publication: evidence chain + manifest save, minus post-publication breadcrumbs.
    journal_crash_publication(&repo.root, "tx_post8");

    let view = TransactionManager::load_view(&repo.root, "tx_post8").unwrap();

    // Run recovery: Must complete target installation from verified staging!
    let status = RecoveryEngine::recover_transaction(&repo.root, &working_file, &view, &[view.clone()]).unwrap();
    assert_eq!(status, TransactionStatus::Committed, "Crash with intact staging must complete target installation");

    // Working file must now contain target bytes
    let current_bytes = std::fs::read(&working_file).unwrap();
    assert_eq!(current_bytes, target_bytes);
}

#[test]
fn test_crash_between_step_8_and_9_missing_staging_conflicts() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_crash_missing_staging").unwrap();

    let manifest = RefsManifest::load(&repo.root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let working_file = repo.project_dir.join("proj_crash_missing_staging.octavius");
    let before_bytes = b"{\"name\":\"Before State\"}";
    let before_hash = sha256_hex(before_bytes);
    std::fs::write(&working_file, before_bytes).unwrap();

    // Step 8 succeeded (publication happened); staging was lost — evidence still proves publication.
    let intent = TransactionIntent {
        id: "tx_nostage".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash,
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx_nostage"),
        target_project_hash: "target_hash_missing".to_string(),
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

    let ev1 = TransactionEvent::new(1, "tx_nostage", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();
    journal_crash_publication(&repo.root, "tx_nostage");

    let view = TransactionManager::load_view(&repo.root, "tx_nostage").unwrap();

    // Recovery must detect missing staging and fail-closed into Conflict
    let status = RecoveryEngine::recover_transaction(&repo.root, &working_file, &view, &[view.clone()]).unwrap();
    assert_eq!(status, TransactionStatus::Conflict, "Missing staging must trigger Conflict, never guessing target");
}

#[test]
fn test_crash_between_step_8_and_9_compensating_rollback_monotonic_generation() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_crash_comp").unwrap();

    let manifest = RefsManifest::load(&repo.root).unwrap();
    let initial_gen = manifest.generation; // e.g. 1
    let target_gen = initial_gen + 1;      // e.g. 2
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let working_file = repo.project_dir.join("proj_crash_comp.octavius");
    let before_bytes = b"{\"name\":\"Before State\"}";
    let before_hash = sha256_hex(before_bytes);
    std::fs::write(&working_file, before_bytes).unwrap();

    // Intent specifies Rollback recovery policy
    let intent = TransactionIntent {
        id: "tx_comp_orig".to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash,
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref("tx_comp_orig"),
        target_project_hash: "target_dummy_hash".to_string(),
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

    let ev1 = TransactionEvent::new(1, "tx_comp_orig", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();
    journal_crash_publication(&repo.root, "tx_comp_orig");

    let view = TransactionManager::load_view(&repo.root, "tx_comp_orig").unwrap();

    // Run recovery: Must execute CompensatingRollback at target_gen + 1 (3)
    let status = RecoveryEngine::recover_transaction(&repo.root, &working_file, &view, &[view.clone()]).unwrap();
    assert_eq!(status, TransactionStatus::RolledBack);

    // Generation MUST be strictly increasing: 1 -> 2 -> 3. Generation 1 was NEVER rewritten!
    let manifest_after = RefsManifest::load(&repo.root).unwrap();
    assert_eq!(manifest_after.generation, target_gen + 1, "Compensating rollback must publish at target_gen + 1");
    assert!(manifest_after.generation > target_gen);
    assert!(manifest_after.generation > initial_gen);

    // Original view must now reflect RolledBack with compensated_by link
    let final_orig_view = TransactionManager::load_view(&repo.root, "tx_comp_orig").unwrap();
    assert_eq!(final_orig_view.status, TransactionStatus::RolledBack);
    assert!(final_orig_view.compensated_by_txn_id.is_some());
}
