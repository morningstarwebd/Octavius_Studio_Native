//! Transaction journal integrity and fault rejection tests (§10.8, §15.12).

use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus,
    TransactionType, TransactionView, WorkingSnapshot,
};
use octavius_vcs::Repository;
use std::fs::OpenOptions;
use std::io::Write;
use tempfile::tempdir;

fn create_test_intent(txn_id: &str, repo: &Repository) -> TransactionIntent {
    let manifest = octavius_vcs::repository::RefsManifest::load(&repo.root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    TransactionIntent {
        id: txn_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: format!(".octavius-vcs/tmp/txn/{txn_id}/project.json"),
        target_project_hash: "target_hash_hex".to_string(),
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
    }
}

#[test]
fn test_journal_seq_monotonicity_enforced() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_seq_mono").unwrap();
    let intent = create_test_intent("tx_mono", &repo);

    let ev1 = TransactionEvent::new(1, "tx_mono", TransactionEventKind::Pending, None, None, None);
    let ev2_out_of_order = TransactionEvent::new(0, "tx_mono", TransactionEventKind::Committed, None, None, None);

    // Folding an event with non-monotonic seq must fail closed with InvalidData
    let res = TransactionView::fold(&[ev1, ev2_out_of_order], &intent);
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn test_corrupt_middle_record_fails_closed_never_commits() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_middle_corrupt").unwrap();
    let intent = create_test_intent("tx_middle", &repo);
    intent.write_once(&repo.root).unwrap();

    let journal_path = TransactionEvent::journal_file_path(&repo.root, "tx_middle");
    let mut file = OpenOptions::new().create(true).append(true).open(&journal_path).unwrap();

    // Line 1: valid Pending
    let ev1 = TransactionEvent::new(1, "tx_middle", TransactionEventKind::Pending, None, None, None);
    writeln!(file, "{}", serde_json::to_string(&ev1).unwrap()).unwrap();

    // Line 2: Corrupted middle record
    writeln!(file, "{{\"seq\": 2, \"txn_id\": \"tx_middle\", \"kind\": INVALID_JSON}}").unwrap();

    // Line 3: valid Committed
    let ev3 = TransactionEvent::new(3, "tx_middle", TransactionEventKind::Committed, None, None, None);
    writeln!(file, "{}", serde_json::to_string(&ev3).unwrap()).unwrap();

    // Attempting to read journal or load view must fail closed
    let read_res = TransactionEvent::read_journal(&repo.root, "tx_middle");
    assert!(read_res.is_err(), "Corrupted middle line must fail closed");
    assert_eq!(read_res.unwrap_err().kind(), std::io::ErrorKind::InvalidData);

    // TransactionManager::load_view must refuse to produce Committed status
    let view_res = TransactionManager::load_view(&repo.root, "tx_middle");
    assert!(view_res.is_err());
}

#[test]
fn test_duplicate_terminal_events_idempotent() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_dup_term").unwrap();
    let intent = create_test_intent("tx_dup_term", &repo);
    intent.write_once(&repo.root).unwrap();

    let ev1 = TransactionEvent::new(1, "tx_dup_term", TransactionEventKind::Pending, None, None, None);
    let ev2_a = TransactionEvent::new(2, "tx_dup_term", TransactionEventKind::Committed, None, None, None);
    let ev2_b = TransactionEvent::new(2, "tx_dup_term", TransactionEventKind::Committed, None, None, None);

    TransactionEvent::append(&repo.root, &ev1).unwrap();
    TransactionEvent::append(&repo.root, &ev2_a).unwrap();
    TransactionEvent::append(&repo.root, &ev2_b).unwrap();

    // View must fold cleanly without error
    let view = TransactionManager::load_view(&repo.root, "tx_dup_term").unwrap();
    assert_eq!(view.status, TransactionStatus::Committed);
}

#[test]
fn test_partially_appended_trailing_line_detected_fail_closed() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_partial_tail").unwrap();
    let intent = create_test_intent("tx_partial_tail", &repo);
    intent.write_once(&repo.root).unwrap();

    let journal_path = TransactionEvent::journal_file_path(&repo.root, "tx_partial_tail");
    let mut file = OpenOptions::new().create(true).append(true).open(&journal_path).unwrap();

    let ev1 = TransactionEvent::new(1, "tx_partial_tail", TransactionEventKind::Pending, None, None, None);
    writeln!(file, "{}", serde_json::to_string(&ev1).unwrap()).unwrap();

    // Incomplete unclosed trailing line
    write!(file, "{{\"seq\": 2, \"txn_id\": \"tx_partial_tail\", \"kind\": \"committed\"").unwrap();

    let read_res = TransactionEvent::read_journal(&repo.root, "tx_partial_tail");
    assert!(read_res.is_err(), "Truncated trailing line without proper JSON framing must fail closed");
}
