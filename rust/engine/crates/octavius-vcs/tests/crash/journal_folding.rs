//! Tests for transaction intent immutability, event journal append, and view folding (§10.8, §15.12).

use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus,
    TransactionType, TransactionView, WorkingSnapshot,
};
use octavius_vcs::Repository;
use tempfile::tempdir;

fn create_sample_intent(txn_id: &str, gen: u64, repo: &Repository) -> TransactionIntent {
    let manifest = octavius_vcs::repository::RefsManifest::load(&repo.root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    TransactionIntent {
        id: txn_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: format!(".octavius-vcs/tmp/txn/{txn_id}/project.json"),
        target_project_hash: "abcd1234abcd1234".to_string(),
        working_temp_ref: None,
        refs_generation_before: gen,
        refs_generation_target: gen + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({"test": true}),
        created_at_ms: 1000,
    }
}

#[test]
fn test_txn_intent_immutable_and_cannot_be_overwritten() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_immutable").unwrap();

    let intent = create_sample_intent("tx_immut_1", 1, &repo);
    assert!(intent.write_once(&repo.root).is_ok());

    // Second write must fail closed with AlreadyExists
    let res = intent.write_once(&repo.root);
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
}

#[test]
fn test_txn_no_status_field_on_disk_and_fold_authority() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_no_status").unwrap();

    let intent = create_sample_intent("tx_status_1", 1, &repo);
    intent.write_once(&repo.root).unwrap();

    // Verify raw JSON on disk contains no status field
    let path = TransactionIntent::intent_file_path(&repo.root, "tx_status_1");
    let json_str = std::fs::read_to_string(&path).unwrap();
    let json_val: serde_json::Value = serde_json::from_str(&json_str).unwrap();
    assert!(json_val.get("status").is_none(), "TransactionIntent must not contain a status field on disk");

    // Manually tamper JSON by injecting a false status: "committed" into intent file
    let mut tampered_val = json_val;
    tampered_val["status"] = serde_json::json!("committed");
    std::fs::write(&path, serde_json::to_string_pretty(&tampered_val).unwrap()).unwrap();

    // Append Pending event to journal
    let ev1 = TransactionEvent::new(1, "tx_status_1", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();

    // Load view: Must ignore the injected status in intent and fold truth (Pending) from events!
    let view = TransactionManager::load_view(&repo.root, "tx_status_1").unwrap();
    assert_eq!(view.status, TransactionStatus::Pending, "Derived view must fold from event stream, never reading status from intent");
}

#[test]
fn test_txn_event_fold_determinism_and_idempotence() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_idempotent").unwrap();

    let intent = create_sample_intent("tx_idem_1", 1, &repo);
    intent.write_once(&repo.root).unwrap();

    let ev1 = TransactionEvent::new(1, "tx_idem_1", TransactionEventKind::Pending, None, None, None);
    let ev2 = TransactionEvent::new(2, "tx_idem_1", TransactionEventKind::Committed, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();
    TransactionEvent::append(&repo.root, &ev2).unwrap();

    // First fold
    let view1 = TransactionManager::load_view(&repo.root, "tx_idem_1").unwrap();
    assert_eq!(view1.status, TransactionStatus::Committed);

    // Replaying journal a second time must produce identical view
    let events = TransactionEvent::read_journal(&repo.root, "tx_idem_1").unwrap();
    let view2 = TransactionView::fold(&events, &intent).unwrap();
    assert_eq!(view1, view2);

    // Duplicate append of identical event (e.g. retry) is idempotent
    let ev2_dup = TransactionEvent::new(2, "tx_idem_1", TransactionEventKind::Committed, None, None, None);
    TransactionEvent::append(&repo.root, &ev2_dup).unwrap();
    let view3 = TransactionManager::load_view(&repo.root, "tx_idem_1").unwrap();
    assert_eq!(view3.status, TransactionStatus::Committed);
}

#[test]
fn test_txn_journal_truncated_line_fails_closed() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_truncate").unwrap();

    let intent = create_sample_intent("tx_trunc_1", 1, &repo);
    intent.write_once(&repo.root).unwrap();

    let ev1 = TransactionEvent::new(1, "tx_trunc_1", TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();

    // Inject truncated / malformed JSON line into .events.jsonl
    let journal_path = TransactionEvent::journal_file_path(&repo.root, "tx_trunc_1");
    let mut f = std::fs::OpenOptions::new().append(true).open(&journal_path).unwrap();
    use std::io::Write;
    writeln!(f, "{{\"seq\":2,\"txn_id\":\"tx_trunc_1\",\"kind\":\"commit").unwrap();

    // Reading journal must fail closed with InvalidData
    let res = TransactionEvent::read_journal(&repo.root, "tx_trunc_1");
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
}

#[test]
fn test_txn_journal_commit_without_intent_refused() {
    let dir = tempdir().unwrap();
    let repo = Repository::open_or_init(dir.path(), "proj_no_intent").unwrap();

    // Write events journal without intent
    let ev1 = TransactionEvent::new(1, "tx_orphan_1", TransactionEventKind::Committed, None, None, None);
    TransactionEvent::append(&repo.root, &ev1).unwrap();

    // Loading view must fail closed because intent is missing
    let res = TransactionManager::load_view(&repo.root, "tx_orphan_1");
    assert!(res.is_err());
    assert_eq!(res.unwrap_err().kind(), std::io::ErrorKind::NotFound);
}
