//! Generation monotonicity, compensation history, and GC safety verification (§10.8, §10.9, Invariants I7, I8).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionType, WorkingSnapshot,
};
use octavius_vcs::{VcsEngine, VcsMaintenance};
use std::time::Duration;
use tempfile::tempdir;

#[test]
fn test_consecutive_compensations_generation_strictly_monotonic() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_mono_gen").unwrap();

    let mut gen_history = Vec::new();
    let g0 = RefsManifest::load(&engine.repo.root).unwrap().generation;
    gen_history.push(g0);

    // Save 1
    let p1 = create_test_project("Gen 1 Project");
    let save1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    let g1 = RefsManifest::load(&engine.repo.root).unwrap().generation;
    gen_history.push(g1);

    // Save 2
    let mut p2 = p1.clone();
    p2.name = "Gen 2 Project".to_string();
    let save2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();
    let g2 = RefsManifest::load(&engine.repo.root).unwrap().generation;
    gen_history.push(g2);

    // Rollback to v1 (Compensating rollback)
    let _ = engine.rollback_branch("main", &save1.commit_id).unwrap();
    let g3 = RefsManifest::load(&engine.repo.root).unwrap().generation;
    gen_history.push(g3);

    // Rollback again to v2
    let _ = engine.rollback_branch("main", &save2.commit_id).unwrap();
    let g4 = RefsManifest::load(&engine.repo.root).unwrap().generation;
    gen_history.push(g4);

    // Save 3
    let mut p3 = p1.clone();
    p3.name = "Gen 3 Project".to_string();
    let _ = engine.save_version(&p3, Some("v3".into()), None, None).unwrap();
    let g5 = RefsManifest::load(&engine.repo.root).unwrap().generation;
    gen_history.push(g5);

    // Assert strictly monotonic: g0 < g1 < g2 < g3 < g4 < g5
    for i in 1..gen_history.len() {
        assert!(
            gen_history[i] > gen_history[i - 1],
            "Generation must be strictly monotonic: {} <= {}",
            gen_history[i],
            gen_history[i - 1]
        );
    }

    // Assert no generation was ever reused
    let mut deduped = gen_history.clone();
    deduped.sort();
    deduped.dedup();
    assert_eq!(gen_history.len(), deduped.len(), "Generations must never be reused");
}

#[test]
fn test_gc_safety_preserves_pending_conflict_and_recovery_required_snapshots() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_gc_safety").unwrap();

    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    // 1. Create a SnapshotObject on disk that is only referenced by an active/pending transaction
    let p_orphan = create_test_project("Protected By Transaction");
    let (p_bytes, p_hash) = canonicalize_project(&p_orphan).unwrap();
    let snap_obj = octavius_vcs::SnapshotObject::new(
        &p_bytes,
        &p_hash,
        1,
        1000,
        octavius_vcs::CompressionCodec::Gzip,
    )
    .unwrap();
    engine.repo.write_snapshot(&snap_obj).unwrap();
    assert!(engine.repo.read_snapshot(&p_hash).is_ok());

    // 2. Register intent with target_project_hash = p_hash, status = Conflict
    let txn_id = "tx_protect_snap".to_string();
    let intent = TransactionIntent {
        id: txn_id.clone(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: p_hash.clone(),
            dirty: false,
            journal_seq: 1,
        },
        target_project_staging_ref: StagingManager::staging_ref(&txn_id),
        target_project_hash: p_hash.clone(),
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
    intent.write_once(&engine.repo.root).unwrap();

    // Event: Conflict
    let ev1 = TransactionEvent::new(1, &txn_id, TransactionEventKind::Conflict, None, None, None);
    TransactionEvent::append(&engine.repo.root, &ev1).unwrap();

    // Staging file
    let staging_path = StagingManager::write_staging(&engine.repo.root, &txn_id, &p_bytes, &p_hash).unwrap();
    assert!(staging_path.exists());

    // 3. Run Garbage Collection with zero grace period
    let gc_report = VcsMaintenance::garbage_collect(&engine.repo, Duration::ZERO, false)
        .expect("GC must complete cleanly");

    // 4. Verify that the snapshot and staging file were protected by the Conflict transaction!
    assert!(
        engine.repo.read_snapshot(&p_hash).is_ok(),
        "Snapshot referenced by Conflict transaction must be protected from GC pruning"
    );
    assert!(
        staging_path.exists(),
        "Staging object referenced by Conflict transaction must not be pruned"
    );
    assert!(gc_report.pruned_snapshots == 0);
}

#[test]
fn test_committed_transaction_cannot_be_rolled_back_by_stale_recovery() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "proj_stale_rec").unwrap();

    let p = create_test_project("Committed Project");
    let save = engine.save_version(&p, Some("Initial".into()), None, None).unwrap();

    // Reopen repository
    let recovered_engine = VcsEngine::open_or_init(dir.path(), "proj_stale_rec").unwrap();
    let head = recovered_engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head, save.commit_id);

    // Verify repeated startup recovery is completely idempotent
    let recovered_engine_2 = VcsEngine::open_or_init(dir.path(), "proj_stale_rec").unwrap();
    let head_2 = recovered_engine_2.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head_2, save.commit_id);
}
