//! N-1 remediation — permanent regression witnesses (2026-11-11).
//!
//! Defect under test: `Repository::open_or_init` used to pick `init()` whenever
//! `repository.json` was absent — silently destroying an existing store's refs,
//! projections, safety pins and milestone projections while presenting a
//! "healthy" empty repository. The remediation makes initialization fail-closed:
//!
//! - Missing `repository.json` + any evidence of prior use → `DataLossPrecondition`
//!   error, zero writes of any kind. Empty scaffold (directories only) remains
//!   valid fresh-repo behaviour (S5).
//! - `repository.json` present + `refs.json` missing → `MissingRefsManifest`
//!   error, zero writes. Distinct diagnostic. Engines never open such a repo.
//!
//! Byte-preservation is asserted by full tree walk + SHA-256 of every file,
//! comparing before/after refusal attempts with the deliberately-removed file
//! excluded from the comparison.
//!
//! Crash-boundary honesty: nothing here injects a live filesystem failure;
//! refusal scenarios are constructed byte-verified fixtures through the real
//! `VcsEngine::open_or_init` entry point.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::repository::RefsManifest;
use octavius_vcs::transaction::TransactionManager;
use octavius_vcs::{sha256_hex, Repository, VcsEngine, VcsMaintenance};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tempfile::tempdir;

fn repo_root(proj_dir: &Path) -> PathBuf {
    proj_dir.join(".octavius-vcs")
}

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

/// Full-tree walk; map from repo-relative path to `<sha256>` of every file.
/// Directory order is made deterministic via BTreeMap.
fn walk_sha256(root: &Path) -> BTreeMap<String, String> {
    fn rec(dir: &Path, prefix: &str, out: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let rel = format!(
                "{prefix}{}",
                path.file_name().unwrap().to_string_lossy().replace('\\', "/")
            );
            if path.is_dir() {
                rec(&path, &format!("{rel}/"), out);
            } else {
                let bytes = fs::read(&path).unwrap();
                out.insert(rel, sha256_hex(&bytes));
            }
        }
    }
    let mut map = BTreeMap::new();
    if root.exists() {
        rec(root, "", &mut map);
    }
    map
}

/// Assert refusal preserved every file except those deliberately removed beforehand.
fn assert_walk_preserved(before: &BTreeMap<String, String>, after: &BTreeMap<String, String>, removed_keys: &[&str]) {
    let mut before = before.clone();
    for k in removed_keys {
        before.remove(*k);
    }
    assert_eq!(&before, after, "refusal must not modify any repository file");
}

fn save_v1_v2(proj_dir: &Path, proj_id: &str) -> VcsEngine {
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    let p1 = create_test_project(proj_id);
    fs::write(
        working_file(proj_dir, proj_id),
        octavius_format::encode_project_file(&p1).expect("encode"),
    )
    .expect("write working file");
    engine.save_version(&p1, Some("v1".into()), None, None).expect("save v1");
    let mut p2 = p1.clone();
    p2.name = "v2".into();
    engine.save_version(&p2, Some("v2".into()), None, None).expect("save v2");
    engine
}

// ---------------------------------------------------------- case 1

#[test]
fn n1_missing_metadata_over_populated_store_refuses() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-missing-meta";
    save_v1_v2(&proj_dir, proj_id);
    let before = walk_sha256(&repo_root(&proj_dir));
    assert!(before.keys().any(|k| k.starts_with("objects/commits/")), "fixture must contain a populated store");
    fs::remove_file(repo_root(&proj_dir).join("repository.json")).expect("delete meta");

    let open = VcsEngine::open_or_init(&proj_dir, proj_id);
    let err = open.err().expect("must refuse");
    let msg = err.to_string();
    assert!(msg.contains("DataLossPrecondition"), "{msg}");
    assert!(msg.contains("evidence"), "{msg}");
    assert!(!msg.contains("MissingRefsManifest"), "must be distinct: {msg}");

    let after = walk_sha256(&repo_root(&proj_dir));
    assert_walk_preserved(&before, &after, &["repository.json"]);

    // Repeat — refusal is idempotent.
    let open2 = VcsEngine::open_or_init(&proj_dir, proj_id);
    assert!(open2.is_err());
    let after2 = walk_sha256(&repo_root(&proj_dir));
    assert_eq!(after, after2);
}

// ---------------------------------------------------------- case 2

#[test]
fn n1_missing_metadata_with_branch_projections_and_reflog_preserved() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-branch-projections";
    let engine = save_v1_v2(&proj_dir, proj_id);

    let root = repo_root(&proj_dir);
    let refs_heads_main = fs::read(root.join("refs/heads/main")).expect("main projection");
    let refs_heads_meta = fs::read(root.join("refs/heads/main.meta.json")).expect("main.meta.json");
    let reflog = fs::read(root.join("reflog/heads/main")).expect("reflog");
    let head_file = fs::read(root.join("HEAD")).expect("HEAD");
    let before = walk_sha256(&root);
    drop(engine);
    fs::remove_file(root.join("repository.json")).expect("delete meta");

    let err = VcsEngine::open_or_init(&proj_dir, proj_id).err().expect("must refuse");
    assert!(err.to_string().contains("DataLossPrecondition"));

    assert_eq!(fs::read(root.join("refs/heads/main")).unwrap(), refs_heads_main);
    assert_eq!(fs::read(root.join("refs/heads/main.meta.json")).unwrap(), refs_heads_meta);
    assert_eq!(fs::read(root.join("reflog/heads/main")).unwrap(), reflog);
    assert_eq!(fs::read(root.join("HEAD")).unwrap(), head_file);
    let after = walk_sha256(&root);
    assert_walk_preserved(&before, &after, &["repository.json"]);
}

// ---------------------------------------------------------- case 3

#[test]
fn n1_missing_metadata_with_milestone_and_safety_evidence_refuses() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-milestones-safety";
    save_v1_v2(&proj_dir, proj_id);
    let root = repo_root(&proj_dir);

    // Synthetic evidence fixtures (labelled as constructed): intact milestone
    // and safety-ref projections and metadata, as the migration/rollback paths leave them.
    let ms = root.join("refs/milestones");
    let sa = root.join("refs/safety");
    fs::create_dir_all(&ms).expect("milestones dir");
    fs::create_dir_all(&sa).expect("safety dir");
    fs::write(ms.join("m_ev1"), b"d072496e215ed7d2d4bd4051abd40cf60bcfe978a9eca43ae72527eb7d8f8ce9").expect("milestone projection");
    fs::write(ms.join("m_ev1.meta.json"), br#"{"id":"m_ev1","name":"EvidenceMS"}"#).expect("milestone meta");
    fs::write(sa.join("pin_ev1"), b"b46de9c0dc17afde19568649d721592ce2cfe76d6e6e80888d7e397313e564ac").expect("safety projection");
    fs::write(sa.join("pin_ev1.meta.json"), br#"{"id":"pin_ev1","reason":"rollback_pin","commit":"b46de9c0dc17afde19568649d721592ce2cfe76d6e6e80888d7e397313e564ac"}"#).expect("safety meta");
    let before = walk_sha256(&root);

    fs::remove_file(root.join("repository.json")).expect("delete meta");
    let err = VcsEngine::open_or_init(&proj_dir, proj_id).err().expect("must refuse");
    let msg = err.to_string();
    assert!(msg.contains("DataLossPrecondition"), "{msg}");

    assert_eq!(fs::read(ms.join("m_ev1")).unwrap(), b"d072496e215ed7d2d4bd4051abd40cf60bcfe978a9eca43ae72527eb7d8f8ce9");
    assert_eq!(fs::read(sa.join("pin_ev1")).unwrap(), b"b46de9c0dc17afde19568649d721592ce2cfe76d6e6e80888d7e397313e564ac");
    let after = walk_sha256(&root);
    assert_walk_preserved(&before, &after, &["repository.json"]);
}

// ---------------------------------------------------------- case 4

#[test]
fn n1_missing_metadata_with_pending_transaction_preserves_journal() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-pending-txn";
    let engine = save_v1_v2(&proj_dir, proj_id);
    let tx = TransactionManager::begin(
        &engine.repo,
        octavius_vcs::transaction::TransactionType::SaveVersion,
        serde_json::json!({"test": "n1-pending"}),
        Some("pending_target_hash".to_string()),
    )
    .expect("begin");
    let root = repo_root(&proj_dir);
    let journal = root.join("transactions").join(format!("{}.events.jsonl", tx.tx_id));
    let intent = root.join("transactions").join(format!("{}.json", tx.tx_id));
    let journal_before = fs::read(&journal).expect("journal");
    let intent_before = fs::read(&intent).expect("intent");
    let before = walk_sha256(&root);
    drop(engine);

    // The pending transaction must survive untouched.
    fs::remove_file(root.join("repository.json")).expect("delete meta");
    let err = VcsEngine::open_or_init(&proj_dir, proj_id).err().expect("must refuse");
    assert!(err.to_string().contains("DataLossPrecondition"));
    assert_eq!(fs::read(&journal).unwrap(), journal_before);
    assert_eq!(fs::read(&intent).unwrap(), intent_before);

    // Journal still folds to the pending transaction (byte-integrity observable
    // engine-independently).
    let views = TransactionManager::scan_all_views(&root).expect("scan must succeed on intact journal");
    assert!(views.iter().any(|v| v.intent.id == tx.tx_id && !v.status.is_terminal()));

    // Byte preservation — every file except the deliberately deleted meta intact.
    let after = walk_sha256(&root);
    assert_walk_preserved(&before, &after, &["repository.json"]);
}

// ---------------------------------------------------------- case 5

#[test]
fn n1_missing_metadata_empty_scaffold_initializes_fresh() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-empty-scaffold";
    let root = repo_root(&proj_dir);
    // Scaffold ONLY directories — a fresh repository in the making.
    fs::create_dir_all(root.join("objects/snapshots")).unwrap();
    fs::create_dir_all(root.join("objects/commits")).unwrap();
    fs::create_dir_all(root.join("transactions")).unwrap();
    fs::create_dir_all(root.join("refs/heads")).unwrap();
    fs::create_dir_all(root.join("reflog/heads")).unwrap();
    assert_eq!(walk_sha256(&root).len(), 0, "scaffold has zero files");

    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("empty scaffold must initialize");
    let p1 = create_test_project(proj_id);
    engine.save_version(&p1, Some("v1".into()), None, None).expect("save works");
    drop(engine);
    VcsEngine::open_or_init(&proj_dir, proj_id).expect("reopen after fresh init");
}

// ---------------------------------------------------------- case 6

#[test]
fn n1_corrupt_metadata_refuses_and_preserves() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-corrupt-meta";
    save_v1_v2(&proj_dir, proj_id);
    let before = walk_sha256(&repo_root(&proj_dir));

    fs::write(repo_root(&proj_dir).join("repository.json"), b"{ not valid json").expect("corrupt meta");
    let after_write = walk_sha256(&repo_root(&proj_dir));

    let err = VcsEngine::open_or_init(&proj_dir, proj_id).err().expect("corrupt meta must refuse");
    let msg = err.to_string();
    assert!(
        !msg.contains("DataLossPrecondition") && !msg.contains("MissingRefsManifest"),
        "corrupt-metadata behaviour preserved, not conflated with N1: {msg}"
    );

    let after = walk_sha256(&repo_root(&proj_dir));
    assert_walk_preserved(&after_write, &after, &[]); // nothing removed at all
    let _ = before;
}

// ---------------------------------------------------------- case 7

#[test]
fn n1_existing_metadata_missing_refs_manifest_refuses() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-missing-refs";
    save_v1_v2(&proj_dir, proj_id);
    let before = walk_sha256(&repo_root(&proj_dir));

    fs::remove_file(repo_root(&proj_dir).join("refs.json")).expect("delete refs.json");

    let err = VcsEngine::open_or_init(&proj_dir, proj_id).err().expect("must refuse");
    let msg = err.to_string();
    assert!(msg.contains("MissingRefsManifest"), "{msg}");
    assert!(!msg.contains("DataLossPrecondition"), "must be distinct: {msg}");

    // Direct Repository::open also refuses (belt-and-braces).
    let raw = Repository::open(&proj_dir);
    assert!(raw.err().expect("raw open must refuse").to_string().contains("MissingRefsManifest"));

    let after = walk_sha256(&repo_root(&proj_dir));
    assert_walk_preserved(&before, &after, &["refs.json"]);
}

// ---------------------------------------------------------- case 8

#[test]
fn n1_subprocess_fresh_process_refuses_both_conditions() {
    let exe = std::env::current_exe().expect("current exe");

    // N1-1 fixture: populated store, meta deleted.
    let temp1 = tempdir().expect("tempdir");
    let proj1 = temp1.path().to_path_buf();
    let id1 = "n1-subprocess-1";
    save_v1_v2(&proj1, id1);
    fs::remove_file(repo_root(&proj1).join("repository.json")).unwrap();
    let status1 = std::process::Command::new(&exe)
        .arg("--exact")
        .arg("n1_subprocess_worker_missing_metadata")
        .arg("--nocapture")
        .env("OCTAVIUS_N1_REPO", proj1.to_str().unwrap())
        .env("OCTAVIUS_N1_ID", id1)
        .status()
        .expect("spawn worker 1");
    assert_eq!(status1.code(), Some(42));

    // N1-2 fixture: meta present, refs deleted.
    let temp2 = tempdir().expect("tempdir");
    let proj2 = temp2.path().to_path_buf();
    let id2 = "n1-subprocess-2";
    save_v1_v2(&proj2, id2);
    fs::remove_file(repo_root(&proj2).join("refs.json")).unwrap();
    let status2 = std::process::Command::new(&exe)
        .arg("--exact")
        .arg("n1_subprocess_worker_missing_refs")
        .arg("--nocapture")
        .env("OCTAVIUS_N1_REPO", proj2.to_str().unwrap())
        .env("OCTAVIUS_N1_ID", id2)
        .status()
        .expect("spawn worker 2");
    assert_eq!(status2.code(), Some(42));
}

/// Worker for the fresh-process refusal test (N1-1).
#[test]
fn n1_subprocess_worker_missing_metadata() {
    let Ok(repo) = std::env::var("OCTAVIUS_N1_REPO") else {
        return;
    };
    let Ok(id) = std::env::var("OCTAVIUS_N1_ID") else {
        return;
    };
    match VcsEngine::open_or_init(Path::new(&repo), &id) {
        Ok(_) => std::process::exit(1),
        Err(e) => {
            println!("worker N1-1 refusal: {e}");
            std::process::exit(42);
        }
    }
}

/// Worker for the fresh-process refusal test (N1-2).
#[test]
fn n1_subprocess_worker_missing_refs() {
    let Ok(repo) = std::env::var("OCTAVIUS_N1_REPO") else {
        return;
    };
    let Ok(id) = std::env::var("OCTAVIUS_N1_ID") else {
        return;
    };
    match VcsEngine::open_or_init(Path::new(&repo), &id) {
        Ok(_) => std::process::exit(1),
        Err(e) => {
            println!("worker N1-2 refusal: {e}");
            std::process::exit(42);
        }
    }
}

// ---------------------------------------------------------- case 9

#[test]
fn n1_refusal_performs_byte_preservation_walk_hash() {
    let cases: Vec<(&str, &[&str])> = vec![
        ("refs/heads/main", &["repository.json"]),
        ("transactions", &["repository.json"]),
        ("refs.json", &["refs.json"]),
    ];
    // Case 3 (corrupt) is covered in n1_corrupt_metadata_refuses_and_preserves.
    for (anchor, removed) in cases {
        let temp = tempdir().expect("tempdir");
        let proj_dir = temp.path().to_path_buf();
        let proj_id = "n1-byte-preservation";
        save_v1_v2(&proj_dir, proj_id);
        assert!(repo_root(&proj_dir).join(anchor).exists(), "fixture evidence {anchor} must exist");
        let before = walk_sha256(&repo_root(&proj_dir));
        for file in removed {
            fs::remove_file(repo_root(&proj_dir).join(file)).expect("remove fixture evidence");
        }
        let _ = VcsEngine::open_or_init(&proj_dir, proj_id);
        let after = walk_sha256(&repo_root(&proj_dir));
        assert_walk_preserved(&before, &after, removed);
    }
}

// ---------------------------------------------------------- case 10

#[test]
fn n1_healthy_repository_open_and_init_regressions() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "n1-healthy";
    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("fresh repo opens");
    let p1 = create_test_project(proj_id);
    let v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    let head1 = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head1, v1.commit_id);
    let mut p2 = p1.clone();
    p2.name = "v2".into();
    engine.save_version(&p2, Some("v2".into()), None, None).unwrap();
    drop(engine);
    let engine2 = VcsEngine::open_or_init(&proj_dir, proj_id).expect("existing repo reopens");
    let head2 = engine2.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_ne!(head2, v1.commit_id, "v2 must be head");
    assert_eq!(RefsManifest::load(&repo_root(&proj_dir)).unwrap().generation, 3);
    let gc = VcsMaintenance::garbage_collect(&engine2.repo, Duration::ZERO, true);
    assert!(gc.is_ok(), "dry-run GC unaffected");
}
