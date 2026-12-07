//! G2 lifecycle integrity tests for the transaction state machine.
//!
//! Covers the G2 findings:
//! - V8: oversized journal handling (must reject, never silently truncate).
//! - V10: terminal-state transitions must be refused before journaling.
//! - V11: a corrupt transaction must not prevent recovery of unrelated ones.
//! - V12: an unresolved pending transaction must block new mutations.
//!
//! Also verifies recovery idempotency.

use octavius_vcs::repository::Repository;
use octavius_vcs::transaction::{TransactionEvent, TransactionManager, TransactionType};
use std::fs::{self, OpenOptions};
use std::io::Write;

fn test_repo(tag: &str) -> (tempfile::TempDir, Repository) {
    let dir = tempfile::tempdir().unwrap();
    let project_dir = dir.path().join(format!("project-{tag}"));
    fs::create_dir_all(&project_dir).unwrap();
    let repo = Repository::open_or_init(&project_dir, "p1").unwrap();
    (dir, repo)
}

fn begin(repo: &Repository, op: TransactionType) -> octavius_vcs::transaction::TransactionRecord {
    TransactionManager::begin(repo, op, serde_json::json!({ "test": true }), None).unwrap()
}

// ── V8 ──────────────────────────────────────────────────────────────────────

/// A journal larger than the 16 MiB read bound must be an explicit error.
/// `open_secure_file` already enforces the bound, so this is a guard test:
/// it passes on the baseline and must keep passing after hardening.
#[test]
fn oversized_journal_is_rejected_never_truncated() {
    let (_dir, repo) = test_repo("oversized");
    let tx = begin(&repo, TransactionType::SaveVersion);
    let path = TransactionEvent::journal_file_path(&repo.root, &tx.tx_id);

    let note = "x".repeat(60_000);
    let mut f = OpenOptions::new().append(true).open(&path).unwrap();
    for seq in 2..302u64 {
        writeln!(
            f,
            "{{\"seq\":{seq},\"txn_id\":\"{}\",\"kind\":\"verified\",\"note\":\"{note}\",\"timestamp_ms\":0}}",
            tx.tx_id
        )
        .unwrap();
    }
    f.sync_all().unwrap();
    drop(f);

    let len = fs::metadata(&path).unwrap().len();
    assert!(len > 16 * 1024 * 1024, "fixture must exceed the read bound: {len}");

    let err = TransactionEvent::read_journal(&repo.root, &tx.tx_id)
        .expect_err("an oversized journal must never be silently truncated");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
}

// ── V10 ─────────────────────────────────────────────────────────────────────

#[test]
fn commit_after_rollback_is_refused_and_journal_stays_foldable() {
    let (_dir, repo) = test_repo("commit-after-rollback");
    let tx = begin(&repo, TransactionType::SaveVersion);
    TransactionManager::rollback(&repo, tx.clone(), "user cancelled").unwrap();

    let err = TransactionManager::commit(&repo, tx.clone(), None, None, None)
        .expect_err("a terminal transaction must not be committed again");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    TransactionManager::load_view(&repo.root, &tx.tx_id)
        .expect("the journal must remain foldable after the refused transition");
}

#[test]
fn rollback_after_commit_is_refused_and_journal_stays_foldable() {
    let (_dir, repo) = test_repo("rollback-after-commit");
    let tx = begin(&repo, TransactionType::SaveVersion);
    TransactionManager::commit(&repo, tx.clone(), None, None, None).unwrap();

    let err = TransactionManager::rollback(&repo, tx.clone(), "late failure")
        .expect_err("a terminal transaction must not be rolled back again");
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    TransactionManager::load_view(&repo.root, &tx.tx_id)
        .expect("the journal must remain foldable after the refused transition");
}

// ── V12 ─────────────────────────────────────────────────────────────────────

#[test]
fn pending_transaction_blocks_a_new_transaction_until_resolved() {
    let (_dir, repo) = test_repo("pending-blocks");
    let tx = begin(&repo, TransactionType::SaveVersion);

    let err = TransactionManager::begin(
        &repo,
        TransactionType::SaveVersion,
        serde_json::json!({ "second": true }),
        None,
    )
    .expect_err("an unresolved pending transaction must block a new mutation");
    assert!(
        err.to_string().contains(&tx.tx_id),
        "the refusal must name the pending transaction: {err}"
    );

    TransactionManager::rollback(&repo, tx, "cleanup").unwrap();
    begin(&repo, TransactionType::SaveVersion); // allowed again once terminal
}

// ── V11 ─────────────────────────────────────────────────────────────────────

#[test]
fn corrupt_transaction_does_not_block_recovery_of_a_healthy_one() {
    let (_dir, repo) = test_repo("corrupt-isolation");
    let committed = begin(&repo, TransactionType::SaveVersion);
    TransactionManager::commit(&repo, committed.clone(), None, None, None).unwrap();
    let healthy = begin(&repo, TransactionType::SaveVersion);

    // Corrupt the already-terminal transaction's journal.
    let corrupt_path = TransactionEvent::journal_file_path(&repo.root, &committed.tx_id);
    fs::write(&corrupt_path, b"{\"seq\":1,\"kind\":\"Pending\"\n").unwrap();

    let err = TransactionManager::recover_interrupted_transactions(&repo)
        .expect_err("the corrupt transaction must still be reported");
    assert!(
        err.to_string().contains(&committed.tx_id) || err.to_string().contains("Unreadable transaction"),
        "the error must identify the corrupt transaction: {err}"
    );

    let recovered = TransactionManager::load_view(&repo.root, &healthy.tx_id)
        .expect("healthy transaction view");
    assert!(
        recovered.status.is_terminal(),
        "the healthy transaction must have been recovered, got {:?}",
        recovered.status
    );
}

// ── Concurrency and malformed identity ─────────────────────────────────────

#[test]
fn concurrent_begins_allow_exactly_one_pending_transaction() {
    use std::sync::Arc;

    let (_dir, repo) = test_repo("concurrent-begin");
    let repo = Arc::new(repo);
    let mut handles = Vec::new();
    for _ in 0..4 {
        let repo = Arc::clone(&repo);
        handles.push(std::thread::spawn(move || {
            TransactionManager::begin(
                &repo,
                TransactionType::SaveVersion,
                serde_json::json!({}),
                None,
            )
            .is_ok()
        }));
    }
    let winners = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .filter(|ok| *ok)
        .count();
    assert_eq!(
        winners, 1,
        "exactly one transaction may be pending at a time"
    );
}

#[test]
fn journal_event_with_foreign_transaction_identity_is_rejected() {
    let (_dir, repo) = test_repo("foreign-identity");
    let tx = begin(&repo, TransactionType::SaveVersion);
    let path = TransactionEvent::journal_file_path(&repo.root, &tx.tx_id);
    let mut f = OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(
        f,
        "{{\"seq\":2,\"txn_id\":\"some-other-transaction\",\"kind\":\"committed\",\"timestamp_ms\":0}}"
    )
    .unwrap();
    f.sync_all().unwrap();
    drop(f);

    let err = TransactionManager::load_view(&repo.root, &tx.tx_id)
        .expect_err("an event belonging to another transaction must be rejected");
    assert!(
        err.to_string().contains("mismatch"),
        "diagnostic must name the identity mismatch: {err}"
    );
}

#[test]
fn repeated_recovery_is_idempotent() {
    let (_dir, repo) = test_repo("idempotent");
    let tx = begin(&repo, TransactionType::SaveVersion);

    let first = TransactionManager::recover_interrupted_transactions(&repo).unwrap();
    assert_eq!(first, 1);
    let after_first = TransactionManager::load_view(&repo.root, &tx.tx_id).unwrap();

    let second = TransactionManager::recover_interrupted_transactions(&repo).unwrap();
    assert_eq!(second, 0, "a second recovery must find nothing to do");
    let after_second = TransactionManager::load_view(&repo.root, &tx.tx_id).unwrap();
    assert_eq!(after_first.status, after_second.status);
    assert_eq!(after_first.last_seq, after_second.last_seq);
}
