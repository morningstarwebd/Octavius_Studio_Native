//! Fault injection tests for crash interruptions and transaction rollback recovery.
//!
//! Specifically validates:
//! 1. Mid-operation crash leaves `transactions/tx_*.json` on disk.
//! 2. Startup `VcsEngine::open_or_init` detects the interrupted transaction.
//! 3. Branch HEAD and repository pointers are cleanly rolled back to pre-transaction truth.
//! 4. Aborted transaction artifact is cleared and repository integrity is preserved.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::{
    TransactionManager, TransactionType, VcsEngine, VcsMaintenance,
};
use tempfile::tempdir;

#[test]
fn test_crash_interruption_and_startup_rollback() {
    let temp_dir = tempdir().expect("Failed to create tempdir");
    let proj_dir = temp_dir.path();
    let proj_id = "proj-crash-recovery";

    // 1. Initial clean save v1
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("Failed to init repo");
    let p1 = create_test_project("Crash Test");
    let save_v1 = engine
        .save_version(&p1, Some("Version 1 (Safe Base)".into()), None, None)
        .expect("Failed to save v1");

    let initial_head = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(initial_head, save_v1.commit_id);

    // 2. Simulate start of a risky branch operation (e.g. Combine/Rollback)
    let tx = TransactionManager::begin(
        &engine.repo,
        TransactionType::CombineBranches,
        serde_json::json!({ "source_branch": "Feature-X" }),
    )
    .expect("Failed to begin transaction");

    // Manually mutate the branch HEAD to simulate partial write before power loss/crash
    engine
        .repo
        .update_branch_head(
            &engine.repo.get_head_branch().unwrap().id,
            "corrupt_in_flight_commit_pointer",
            "interrupted",
            Some("interrupted in-flight"),
        )
        .expect("Failed to write partial branch state");

    // Verify corrupt in-flight state is present
    assert_eq!(
        engine.repo.get_head_branch().unwrap().head_commit_id.as_deref(),
        Some("corrupt_in_flight_commit_pointer")
    );

    // Verify uncommitted transaction file exists
    let tx_file = TransactionManager::tx_file_path(&engine.repo, &tx.tx_id);
    assert!(tx_file.exists(), "Transaction file must exist on disk");

    // Drop engine to simulate process termination / crash
    drop(engine);

    // 3. Application restarts: open_or_init must detect interrupted tx and roll back!
    let recovered_engine =
        VcsEngine::open_or_init(proj_dir, proj_id).expect("Failed to reopen and recover repo");

    // Verify HEAD was automatically rolled back to initial_head (v1)
    let head_after_recovery = recovered_engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .unwrap();
    assert_eq!(
        head_after_recovery, initial_head,
        "Branch pointer must be restored to pre-crash initial_head"
    );

    // Verify transaction record was preserved as an audit log and marked RolledBack
    let tx_bytes = std::fs::read(&tx_file).expect("Transaction file must exist as audit record");
    let record: octavius_vcs::TransactionRecord =
        serde_json::from_slice(&tx_bytes).expect("Valid transaction JSON");
    assert_eq!(
        record.status,
        octavius_vcs::TransactionStatus::RolledBack,
        "Interrupted transaction must be transitioned to RolledBack status"
    );

    // 4. Verify cryptographic repository integrity after recovery
    let integrity = VcsMaintenance::verify_integrity(&recovered_engine.repo)
        .expect("Integrity check failed");
    assert!(
        integrity.is_healthy,
        "Repository must be 100% healthy after crash recovery"
    );
}
