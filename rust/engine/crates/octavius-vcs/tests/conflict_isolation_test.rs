//! Verification of Conflict isolation, mutation lockout, and explicit recovery paths (§10.8, §15.8).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::sha256_hex;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus, TransactionType,
    WorkingSnapshot,
};
use octavius_vcs::VcsEngine;
use tempfile::tempdir;

fn setup_conflict_repository(dir: &std::path::Path) -> (String, u64) {
    let engine = VcsEngine::open_or_init(dir, "proj_conflict_iso").unwrap();
    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let working_file = dir.join("proj_conflict_iso.octavius");
    let before_bytes = b"{\"name\":\"Before State\"}";
    let before_hash = sha256_hex(before_bytes);
    std::fs::write(&working_file, before_bytes).unwrap();

    // Step 8 was published to target_gen
    let mut target_manifest = manifest.clone();
    target_manifest.generation = target_gen;
    target_manifest.save(&engine.repo.root, Some(initial_gen)).unwrap();

    let txn_id = "tx_missing_staging_isolated".to_string();
    let intent = TransactionIntent {
        id: txn_id.clone(),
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
            working_project_hash: "target_missing_hash".to_string(),
            dirty: false,
            journal_seq: 1,
        },
        target_project_staging_ref: StagingManager::staging_ref(&txn_id),
        target_project_hash: "target_missing_hash".to_string(),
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
    intent.write_once(&engine.repo.root).unwrap();

    let ev1 = TransactionEvent::new(1, &txn_id, TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&engine.repo.root, &ev1).unwrap();

    (txn_id, target_gen)
}

#[test]
fn test_missing_staging_enters_persistent_conflict_and_blocks_mutations() {
    let dir = tempdir().unwrap();
    let (txn_id, target_gen) = setup_conflict_repository(dir.path());

    // 1. Fresh process opens repository and executes startup recovery
    let engine = VcsEngine::open_or_init(dir.path(), "proj_conflict_iso").unwrap();

    // 2. Must enter persistent Conflict state
    let view = TransactionManager::load_view(&engine.repo.root, &txn_id).unwrap();
    assert_eq!(view.status, TransactionStatus::Conflict);

    // 3. Evidence must be completely preserved
    assert!(TransactionIntent::intent_file_path(&engine.repo.root, &txn_id).exists());
    assert!(TransactionEvent::journal_file_path(&engine.repo.root, &txn_id).exists());

    // 4. Manifest generation must NOT be silently rewound
    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(manifest.generation, target_gen);

    // 5. Must block save, switch, and other state mutations fail-closed
    let p = create_test_project("Attempted Mutation During Conflict");
    let save_res = engine.save_version(&p, None, None, None);
    assert!(save_res.is_err(), "Mutating command must be rejected while Conflict is active");
    let err_str = save_res.unwrap_err().to_string();
    assert!(err_str.contains("Conflict"), "Error must clearly identify Conflict block: {err_str}");

    // 6. Must block project hydration, timeline editing initialization, render/export, and autosave
    let load_res = engine.load_active_project();
    assert!(load_res.is_err(), "load_active_project must fail closed during Conflict");

    // 7. Must block all other VCS operations fail-closed
    assert!(engine.switch_branch("some_branch").is_err(), "switch_branch must fail closed");
    assert!(engine.create_branch("feat", None, None).is_err(), "create_branch must fail closed");
    assert!(engine.combine_branches("cid", None, None).is_err(), "combine_branches must fail closed");
    assert!(engine.restore_version("cid", false).is_err(), "restore_version must fail closed");
    assert!(engine.rollback_branch("main", "cid").is_err(), "rollback_branch must fail closed");
    assert!(engine.revert_commit("cid", None, None).is_err(), "revert_commit must fail closed");
}

#[test]
fn test_explicit_recovery_path_via_abandon_conflict() {
    let dir = tempdir().unwrap();
    let (txn_id, target_gen) = setup_conflict_repository(dir.path());

    let engine = VcsEngine::open_or_init(dir.path(), "proj_conflict_iso").unwrap();
    assert_eq!(TransactionManager::load_view(&engine.repo.root, &txn_id).unwrap().status, TransactionStatus::Conflict);

    // Explicit recovery: Abandon Conflict
    TransactionManager::abandon_conflict(&engine.repo, &txn_id).expect("Abandon conflict must succeed");

    // View must now be terminal RolledBack
    let view_after = TransactionManager::load_view(&engine.repo.root, &txn_id).unwrap();
    assert_eq!(view_after.status, TransactionStatus::RolledBack);

    // Manifest generation must have advanced monotonically (never rewound)
    let manifest_after = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(manifest_after.generation, target_gen + 1);

    // Mutations are now unblocked!
    let p = create_test_project("Post Recovery Clean Operation");
    let save_res = engine.save_version(&p, Some("Clean Version Post Abandon".into()), None, None);
    assert!(save_res.is_ok(), "Repository must be fully operational after explicit conflict abandonment");
}

#[test]
fn test_explicit_recovery_path_via_resolve_conflict() {
    let dir = tempdir().unwrap();
    let (txn_id, _) = setup_conflict_repository(dir.path());

    let engine = VcsEngine::open_or_init(dir.path(), "proj_conflict_iso").unwrap();

    // Valid target project supplied by user resolution
    let resolved_proj = create_test_project("Resolved User State");

    TransactionManager::resolve_conflict(&engine.repo, &txn_id, &resolved_proj)
        .expect("Resolve conflict must succeed with validated project");

    // View must now be terminal Committed
    let view_after = TransactionManager::load_view(&engine.repo.root, &txn_id).unwrap();
    assert_eq!(view_after.status, TransactionStatus::Committed);

    // Working file on disk must now contain the resolved project
    let working_file = dir.path().join("proj_conflict_iso.octavius");
    let bytes = std::fs::read(&working_file).unwrap();
    let loaded = octavius_format::decode(&bytes).unwrap();
    assert_eq!(loaded.project.name, "Resolved User State");

    // Mutations are now unblocked
    let p2 = create_test_project("Subsequent Post-Resolve Save");
    let save_res = engine.save_version(&p2, Some("Clean Post Resolve".into()), None, None);
    assert!(save_res.is_ok());
}
