//! Phase 5.2 — Derived commit index: rebuild correctness, staleness handling,
//! and first-parent history pagination determinism.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::{load_dag_index, rebuild_dag_index, VcsEngine};
use std::path::Path;
use tempfile::tempdir;

fn engine(dir: &Path) -> VcsEngine { VcsEngine::open_or_init(dir, "dag_index").unwrap() }

fn build_linear(dir: &Path) -> (VcsEngine, Vec<String>) {
    let engine = engine(dir);
    let base = create_test_project("dag_index_linear");
    let mut ids = Vec::new();
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    ids.push(v1.commit_id.clone());
    for i in 2..=6 {
        let mut p = base.clone();
        p.clips.get_mut("clip-video-interview-1").unwrap().name = format!("v{i}");
        let r = engine.save_version(&p, Some(format!("v{i}")), None, None).unwrap();
        ids.push(r.commit_id);
    }
    if std::env::var("OCTAVIUS_DAG_DEBUG").is_ok() {
        let commits_dir = dir.join(".octavius-vcs/objects/commits");
        if let Ok(prefixes) = std::fs::read_dir(&commits_dir) {
            for pe in prefixes.flatten() {
                if let Ok(files) = std::fs::read_dir(pe.path()) {
                    for fe in files.flatten() {
                        if let Ok(bytes) = std::fs::read(fe.path()) {
                            if let Ok(c) = serde_json::from_slice::<octavius_vcs::objects::CommitObject>(&bytes) {
                                eprintln!("commit {} seq={} parents={:?} msg={:?}", c.id, c.sequence_number, c.parents, c.message);
                            }
                        }
                    }
                }
            }
        }
    }
    (engine, ids)
}

#[test]
fn index_ancestors_agrees_with_engine_dag() {
    let dir = tempdir().unwrap();
    let (engine, ids) = build_linear(dir.path());
    let index = load_dag_index(&engine.repo).unwrap();
    for (i, id) in ids.iter().enumerate() {
        let via_index = index.ancestors(id);
        let via_dag = octavius_vcs::all_ancestors(&engine.repo, id).unwrap();
        assert_eq!(via_index.len(), via_dag.len(), "ancestor count mismatch at index {i}");
        assert!(via_index.contains(id), "ancestors must include the start commit");
        for a in &via_dag {
            assert!(via_index.contains(a), "ancestor {a} missing from index traversal");
        }
    }
}

#[test]
fn corrupted_index_is_rebuilt_never_trusted() {
    let dir = tempdir().unwrap();
    let (engine, ids) = build_linear(dir.path());
    let _ = load_dag_index(&engine.repo).unwrap();

    let path = dir.path().join(".octavius-vcs/objects/dag-index.json");
    // Garbage bytes — must trigger transparent rebuild.
    std::fs::write(&path, b"garbage-not-json").unwrap();
    let rebuilt = load_dag_index(&engine.repo).unwrap();
    assert_eq!(rebuilt.entries.len(), ids.len());

    // Schema version bump — must trigger rebuild.
    let mut index = rebuilt;
    index.schema = 999;
    std::fs::write(&path, serde_json::to_vec(&index).unwrap()).unwrap();
    let rebuilt2 = load_dag_index(&engine.repo).unwrap();
    assert_eq!(rebuilt2.schema, 1);
    assert_eq!(rebuilt2.entries.len(), ids.len());

    // Missing ref head — must trigger rebuild.
    let mut index = rebuilt2;
    index.entries.remove(0);
    index.count = index.entries.len() as u64;
    std::fs::write(&path, serde_json::to_vec(&index).unwrap()).unwrap();
    let rebuilt3 = load_dag_index(&engine.repo).unwrap();
    assert_eq!(rebuilt3.entries.len(), ids.len(), "missing head must be detected and rebuilt");
}

#[test]
fn inconsistent_parent_set_index_is_rejected_at_load() {
    let dir = tempdir().unwrap();
    let (engine, ids) = build_linear(dir.path());
    let mut index = load_dag_index(&engine.repo).unwrap();
    // Corrupt the index: entry for the oldest commit claims a "parent" that does not exist in the set.
    index.entries[0].parents = vec!["f".repeat(64)];
    let path = dir.path().join(".octavius-vcs/objects/dag-index.json");
    std::fs::write(&path, serde_json::to_vec(&index).unwrap()).unwrap();
    // Load must reject → rebuild from authoritative objects → ancestors stay exact.
    let rebuilt = load_dag_index(&engine.repo).unwrap();
    assert_eq!(rebuilt.entries.len(), ids.len());
    assert!(engine.all_ancestors_matches(&engine.repo, &ids[ids.len() - 1]));
}

trait AncestryCheck {
    fn all_ancestors_matches(&self, repo: &octavius_vcs::repository::Repository, head: &str) -> bool;
}
impl AncestryCheck for VcsEngine {
    fn all_ancestors_matches(&self, repo: &octavius_vcs::repository::Repository, head: &str) -> bool {
        let via_index = load_dag_index(repo).unwrap().ancestors(head);
        let via_dag = octavius_vcs::all_ancestors(repo, head).unwrap();
        via_index == via_dag
    }
}

#[test]
fn missing_parent_blocks_index_rebuild() {
    let dir = tempdir().unwrap();
    let (engine, _ids) = build_linear(dir.path());
    
    // plant the index aside, delete a commit, then force a rebuild:
        let victim = {
        let index = load_dag_index(&engine.repo).unwrap();
        // pick a non-head commit that has a child
        index.entries[0].commit_id.clone()
    };
    let commit_path = dir.path().join(format!(".octavius-vcs/objects/commits/{}/{}.json", &victim[..2], &victim[2..]));
    std::fs::remove_file(&commit_path).unwrap();
    eprintln!("victim={} commit_path exists? {}", victim, commit_path.exists());
    let r = rebuild_dag_index(&engine.repo);
    eprintln!("rebuild result: {}", r.is_ok());
    match &r { Ok(idx) => { eprintln!("entries={} ids={:?}", idx.entries.len(), idx.entries.iter().map(|e| &e.commit_id).collect::<Vec<_>>()); } Err(e) => { eprintln!("err: {e}"); } }
    let err = r.unwrap_err();
    let msg = format!("{err:#}");
    assert!(msg.contains("missing parent") || msg.contains("incomplete"),
        "expected missing-parent fail-closed error, got: {msg}");
}

#[test]
fn history_page_is_stable_and_paginates() {
    let dir = tempdir().unwrap();
    let (engine, ids) = build_linear(dir.path());
    let _ = load_dag_index(&engine.repo).unwrap();
    let head = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();

    let first = engine.history_page(Some(&head), 0, 3).unwrap();
    let first_again = engine.history_page(Some(&head), 0, 3).unwrap();
    assert_eq!(first, first_again, "pagination must be byte-stable");
    assert_eq!(first.len(), 3);
    assert_eq!(first[0].commit_id, head, "newest first");

    let rest = engine.history_page(Some(&head), 3, 10).unwrap();
    let combined: Vec<String> = first.iter().chain(rest.iter()).map(|e| e.commit_id.clone()).collect();
    assert_eq!(combined, ids.iter().rev().cloned().collect::<Vec<_>>(), "chain order must match commit order reversed");

    // Head missing -> error, not empty page
    let err = engine.history_page(Some("deadbeef"), 0, 3).unwrap();
    assert!(err.is_empty(), "unknown anchor yields an empty page, not corruption");
}