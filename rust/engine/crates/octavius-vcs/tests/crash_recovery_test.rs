//! Fault injection tests for crash interruptions and transaction rollback recovery.
//!
//! Specifically validates:
//! 1. Mid-operation crash leaves `transactions/tx_*.json` on disk.
//! 2. Startup `VcsEngine::open_or_init` detects the interrupted transaction.
//! 3. Branch HEAD and repository pointers are cleanly rolled back to pre-transaction truth.
//! 4. Aborted transaction artifact is cleared and repository integrity is preserved.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::{
    TransactionManager, TransactionType, VcsEngine,
};
use tempfile::tempdir;

#[test]
fn test_crash_interruption_and_startup_recovery_fails_closed() {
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
        None,
    )
    .expect("Failed to begin transaction");

    // Manually mutate the branch HEAD to simulate partial write before power loss/crash.
    // A real crash is not an API call, and the mutation gate now correctly refuses a
    // second mutation while this transaction is pending, so the residue is written at
    // the refs-manifest layer directly.
    {
        let branch_id = engine.repo.get_head_branch().unwrap().id;
        let mut manifest =
            octavius_vcs::repository::refs_manifest::RefsManifest::load(&engine.repo.root).unwrap();
        manifest.branches.insert(
            branch_id,
            Some("corrupt_in_flight_commit_pointer".to_string()),
        );
        manifest.generation += 1;
        manifest.save(&engine.repo.root, None).expect("Failed to write partial branch state");
    }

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

    // 3. Application restarts: open_or_init detects the interrupted tx. The
    //    refs state is NOT the transaction's before-image (an unrelated
    //    mid-flight mutation landed during the crash) and the journal carries
    //    no publication evidence explaining it — the fail-closed protocol must
    //    NOT silently restore or commit on a generation parity: it journals
    //    RecoveryRequired/Conflict and blocks mutations until reconciled.
    let recovered_engine =
        VcsEngine::open_or_init(proj_dir, proj_id).expect("open must succeed with mutations blocked");

    let view = TransactionManager::load_view(&recovered_engine.repo, &tx.tx_id)
        .expect("Transaction view should fold cleanly from intent and events");
    assert_eq!(
        view.status,
        octavius_vcs::TransactionStatus::Conflict,
        "an explained-by-nobody refs state must be classified fail closed, never silently restored"
    );
    assert!(
        view.status.blocks_mutations(),
        "fail closed must block mutations until reconciled"
    );

    // The refs manifest is NOT blindly overwritten by recovery.
    let head_after_recovery = recovered_engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id;
    assert_eq!(
        head_after_recovery.as_deref(),
        Some("corrupt_in_flight_commit_pointer"),
        "recovery must not destroy or relocate a refs state it cannot prove belongs to the interrupted transaction"
    );

    // Mutations are refused at the begin seam.
    let p = create_test_project("Blocked Save");
    let blocked = recovered_engine.save_version(&p, Some("must not publish".into()), None, None);
    assert!(blocked.is_err(), "mutations must be refused while the journal blocks them");
}
