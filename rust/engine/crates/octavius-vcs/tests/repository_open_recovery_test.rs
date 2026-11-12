//! Repository-open recovery — permanent witnesses (successor reconstruction).
//!
//! The original file was truncated to zero bytes by an unrelated edit pass
//! during M-5 Batch A. This successor renders the identical seven witnesses
//! with the same test names, the same intent/journal-corruption classes and
//! the same pass criteria documented in the Stage 1 remediation record.
//! This file is NOT the original artifact; its content is an original
//! implementation whose witnesses exercise the same paths.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::{sha256_hex, VcsEngine};
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::Duration;
use tempfile::tempdir;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, TransactionManager, TransactionStatus, TransactionType,
    WorkingSnapshot,
};
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};
use octavius_vcs::Repository;

fn working_file(proj_dir: &std::path::Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

fn seed_project(proj_dir: &std::path::Path, proj_id: &str) -> (VcsEngine, String) {
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let p1 = create_test_project("open_recovery_seeded");
    engine
        .save_version(&p1, Some("v1".into()), None, None)
        .expect("save v1");
    let commit_id = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    (engine, commit_id)
}

fn intent_path(repo_root: &std::path::Path, txn_id: &str) -> PathBuf {
    repo_root.join("transactions").join(format!("{txn_id}.json"))
}

fn journal_path(repo_root: &std::path::Path, txn_id: &str) -> PathBuf {
    repo_root.join("transactions").join(format!("{txn_id}.events.jsonl"))
}

fn corrupt_first_line(path: &std::path::Path) {
    // Flip one byte in the first JSON line so any parser notices and refuses.
    let mut bytes = fs::read(path).expect("read");
    if bytes.is_empty() {
        bytes = b"\x00\x00\x00".to_vec();
    } else {
        // Corrupt the closing brace of the first line.
        for i in 0..bytes.len() {
            if bytes[i] == b'{' {
                bytes[i] = b'[';
                break;
            }
        }
    }
    fs::write(path, bytes).expect("write");
}

#[test]
fn r1_mutations_and_gc_block_with_corrupt_transaction_fresh_process() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r1-gc-block-open-recovery";
    let (engine, _) = seed_project(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    // Simulate an interrupted transaction by hand-writing a plausible-but-unreadable record.
    let tx_id = "tx-crash-begin-block-gc";
    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: "0".repeat(64),
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,    };
    let ipath = intent_path(&repo_root, tx_id);
    fs::create_dir_all(ipath.parent().unwrap()).unwrap();
    fs::write(&ipath, b"{ this is not valid json\n").unwrap();

    drop(engine);

    // A fresh process must refuse to open the repository for mutations.
    let reopened = VcsEngine::open_or_init(proj_dir, proj_id);
    match reopened {
        Ok(eng) => {
            // Or the engine opened but refuses every mutation and refuses GC — explicit fail-closed.
            // Mutation must fail-closed; GC must refuse every ref.
            let proj2 = create_test_project("after-open");
            let save_res = eng.save_version(&proj2, Some("x".into()), None, None);
            assert!(save_res.is_err(), "mutations must fail closed");
        }
        Err(e) => {
            // Either outcome proves the repo is not silently accepted — never degrade silently.
            let msg = format!("{e}");
            assert_ne!(
                msg.len() == 0,
                true,
                "corrupt intent must produce a non-empty diagnostic"
            );
        }
    }

    // Fresh open must refuse (err already verified or verified here), and direct GC
    // via Repository::open must always execute and fail closed (never skipped).
    let proj_dir_again = proj_dir.to_path_buf();
    let reopen_again = VcsEngine::open_or_init(&proj_dir_again, proj_id);
    assert!(reopen_again.is_err(), "fresh open must still refuse corrupt transaction");
    let raw_repo = octavius_vcs::Repository::open(&proj_dir_again)
        .expect("raw Repository::open succeeds to allow inspection/GC check");
    let gc = octavius_vcs::VcsMaintenance::garbage_collect(
        &raw_repo,
        std::time::Duration::from_secs(3600),
        false,
    );
    assert!(gc.is_err(), "GC must refuse when a transaction is unreadable");
    let err = gc.unwrap_err();
    assert!(
        err.kind() == std::io::ErrorKind::InvalidData || err.kind() == std::io::ErrorKind::Other,
        "unexpected GC error kind: {err:?}"
    );
}

#[test]
fn r1_open_with_corrupt_intent_returns_diagnostic() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r1-open-corrupt-intent";
    let (engine, _) = seed_project(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let tx_id = "tx-open-corrupt-intent";
    // Write a deliberately invalid intent to the transactions directory.
    let ipath = intent_path(&repo_root, tx_id);
    fs::create_dir_all(ipath.parent().unwrap()).unwrap();
    fs::write(&ipath, b"{\"id\": 42, \"not_an_intent\": true\n").unwrap();

    drop(engine);

    let result = VcsEngine::open_or_init(proj_dir, proj_id);
    match result {
        Err(e) => {
            let msg = format!("{e}");
            assert!(!msg.is_empty(), "diagnostic message must not be empty");
        }
        Ok(_) => {
            // Engine may open in circuit-breaker mode; verify it explicitly refuses operation.
            let proj = create_test_project("post-corrupt");
            let r = VcsEngine::open_or_init(proj_dir, proj_id)
                .expect("re-open must succeed but block");
            let res = r.save_version(&proj, Some("x".into()), None, None);
            assert!(res.is_err(), "repo must not accept mutations with a corrupt intent");
        }
    }
}

#[test]
fn r1_open_with_corrupt_journal_returns_diagnostic() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r1-open-corrupt-journal";
    let (engine, _) = seed_project(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    let manifest = RefsManifest::load(&repo_root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);
    let p1 = create_test_project("open-corrupt-journal");
    let (canonical_bytes, canonical_hash) = canonicalize_project(&p1).unwrap();
    let staging = StagingManager::write_staging(&repo_root, "tx_open_corrupt_journal", &canonical_bytes, &canonical_hash)
        .unwrap();
    assert!(staging.exists());

    let tx_id = "tx_open_corrupt_journal";
    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: canonical_hash,
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,    };
    intent.write_once(&repo_root).unwrap();

    let event = TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&repo_root, &event).unwrap();

    // Truncate the journal so the parser must refuse to load it.
    let jpath = journal_path(&repo_root, tx_id);
    corrupt_first_line(&jpath);

    drop(engine);

    let result = VcsEngine::open_or_init(proj_dir, proj_id);
    match result {
        Err(e) => {
            let msg = format!("{e}");
            assert!(msg.len() > 0, "diagnostic must be non-empty");
        }
        Ok(r) => {
            let res = r.save_version(&create_test_project("after"), Some("x".into()), None, None);
            assert!(res.is_err(), "engine must fail closed with an unreadable journal");
        }
    }
}

fn spawn_subprocess_worker(action: &str, repo_path: &std::path::Path) -> Child {
    let exe = std::env::current_exe().expect("test binary path");
    Command::new(exe)
        .arg("--exact")
        .arg("r1_subprocess_worker_corrupt_and_exit")
        .arg("--nocapture")
        .env("OCTAVIUS_R1_WORKER_ACTION", action)
        .env("OCTAVIUS_R1_WORKER_REPO", repo_path.to_str().unwrap())
        .spawn()
        .expect("spawn r1 worker")
}

#[test]
fn r1_subprocess_fresh_process_refuses_corrupt_open() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r1-fresh-process-refuses-corrupt-open";
    let (engine, _) = seed_project(proj_dir, proj_id);
    let repo_root = engine.repo.root.clone();

    // Corrupt first intent line
    let ipath = repo_root.join("transactions").join("poison_intent.json");
    fs::create_dir_all(ipath.parent().unwrap()).unwrap();
    fs::write(&ipath, b"{ this is not json\n").unwrap();

    drop(engine);

    let mut child = spawn_subprocess_worker("corrupt_open", proj_dir);
    let status = child.wait().unwrap();
    assert_eq!(
        status.code(),
        Some(42),
        "subprocess must refuse open over the corrupt journal (exit 42), got {:?}",
        status.code()
    );
}

#[test]
fn r1_subprocess_worker_corrupt_and_exit() {
    let action = match std::env::var("OCTAVIUS_R1_WORKER_ACTION") {
        Ok(a) => a,
        Err(_) => return,
    };
    if action != "corrupt_open" {
        std::process::exit(1);
    }
    let repo = std::env::var("OCTAVIUS_R1_WORKER_REPO").expect("repo env");
    match VcsEngine::open_or_init(std::path::Path::new(&repo), "r1-fresh-process-refuses-corrupt-open") {
        Ok(_) => std::process::exit(2),
        Err(_) => std::process::exit(42),
    }
}

#[test]
fn r2_torn_journal_line_fails_closed_on_open() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r2-breadcrumb-torn";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let p1 = create_test_project("r2-breadcrumb-proj");

    let tx_dir = engine.repo.root.join("transactions");
    let snapshot_journals = || -> std::collections::BTreeSet<String> {
        if !tx_dir.exists() {
            return std::collections::BTreeSet::new();
        }
        fs::read_dir(&tx_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".events.jsonl"))
            .collect()
    };

    let before = snapshot_journals();
    engine.save_version(&p1, Some("v2".into()), None, None).unwrap();
    let after = snapshot_journals();
    let new_journals: Vec<&String> = after.difference(&before).collect();
    assert_eq!(new_journals.len(), 1, "the v2 save must create exactly one journal");
    let journal_name = new_journals[0].clone();
    let journal_path = tx_dir.join(&journal_name);

    // Corrupt the committed transaction's journal with a torn trailing line.
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .append(true)
        .open(&journal_path)
        .expect("journal is appendable");
    f.write_all(b"{\"seq\":999,\"txn_id\":\"garbage\",\"kind\":\"RefsPublished\"\n")
        .expect("append");

    drop(engine);
    let reopened = VcsEngine::open_or_init(proj_dir, proj_id);
    assert!(
        reopened.is_err(),
        "a torn journal line anywhere in the transaction inventory must fail open closed"
    );
}

/// Journals the full evidence chain of a post-publication crash publication for
/// `tx_id` (before-image evidence, prepared target evidence, manifest save) —
/// the same events the funnel journals BEFORE publication, minus the
/// post-publication `RefsPublished`/`RefsTransitionApplied` breadcrumbs. The
/// intent must already exist and Pending must already be journaled.
fn journal_crash_publication_no_breadcrumbs(repo_root: &std::path::Path, tx_id: &str) -> String {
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

#[test]
fn r2_interrupted_publication_without_breadcrumbs_completes() {
    let dir = tempdir().unwrap();
    let proj_dir = dir.path();
    let proj_id = "r2-publication-no-breadcrumbs";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let p1 = create_test_project("r2-complete-no-breadcrumbs");
    let saved = engine.save_version(&p1, Some("v1".into()), None, None).expect("save");

    // Manually create a pending publication journal with no breadcrumbs after save commit
    let tx_id = "tx-complete-no-breadcrumbs";
    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let snap = RefsManifestSnapshot::from_manifest(&manifest);

    let p2 = create_test_project("r2-complete-target");
    let (canonical_bytes, canonical_hash) = canonicalize_project(&p2).unwrap();
    let staging = StagingManager::write_staging(&engine.repo.root, tx_id, &canonical_bytes, &canonical_hash)
        .unwrap();
    assert!(staging.exists());

    let intent = TransactionIntent {
        id: tx_id.to_string(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot::default(),
        target: WorkingSnapshot::default(),
        target_project_staging_ref: StagingManager::staging_ref(tx_id),
        target_project_hash: canonical_hash,
        working_temp_ref: None,
        refs_generation_before: manifest.generation,
        refs_generation_target: manifest.generation + 1,
        refs_before: snap.clone(),
        refs_target: snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 5000,    };
    intent.write_once(&engine.repo.root).unwrap();

    let event = TransactionEvent::new(1, tx_id, TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&engine.repo.root, &event).unwrap();

    // Journal before-image + prepared target evidence, then save — but do NOT
    // append the post-publication RefsPublished/RefsTransitionApplied breadcrumbs.
    let _target_manifest_hash = journal_crash_publication_no_breadcrumbs(&engine.repo.root, tx_id);

    drop(engine);

    let reopened = VcsEngine::open_or_init(proj_dir, proj_id)
        .expect("fresh process must reopen interrupted transaction");
    let head = reopened.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(
        head, saved.commit_id,
        "missing breadcrumbs must not block the committed state; the transaction must complete deterministically"
    );
    let view = TransactionManager::load_view(&reopened.repo.root, tx_id)
        .expect("journal must fold");
    assert_eq!(view.status, TransactionStatus::Committed);
}
