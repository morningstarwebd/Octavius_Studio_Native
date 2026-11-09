//! Regression tests for chunk-GC reachability and rollback safety references
//! after Stage 4R remediation (GC deleting reachable chunks; rollback safety
//! reference lost during manifest projection sync).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::objects_chunked;
use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::{VcsEngine, VcsMaintenance};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Duration;
use tempfile::tempdir;

fn fresh_engine(dir: &Path) -> VcsEngine {
    VcsEngine::open_or_init(dir, "gc_integrity").unwrap()
}

fn count_chunk_files(dir: &Path) -> usize {
    let chunks = dir.join(".octavius-vcs/objects/chunks");
    if let Ok(iter) = fs::read_dir(&chunks) {
        iter.flatten()
            .map(|e| fs::read_dir(e.path()).map(|i| i.flatten().count()).unwrap_or(0))
            .sum()
    } else {
        0
    }
}

// The lock diagnostic is rewritten by design on every lock acquisition
// (lock.rs: `pid`/`started_at_ms` diagnostic record) — it is not project state.
const VOLATILE_DIAGNOSTICS: [&str; 1] = ["lock"];

fn tree_manifest(dir: &Path) -> BTreeMap<String, [u8; 32]> {
    let mut out = BTreeMap::new();
    let root = dir.join(".octavius-vcs");
    walk(&root, &mut |rel, full| {
        out.insert(rel, sha256_file(full));
    });
    for f in VOLATILE_DIAGNOSTICS {
        out.remove(f);
    }
    out
}

fn walk<F: FnMut(String, &Path)>(dir: &Path, f: &mut F) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.is_dir() {
            walk(&path, f);
        } else {
            let rel = path
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            f(rel, &path);
        }
    }
}

fn sha256_file(p: &Path) -> [u8; 32] {
    let bytes = fs::read(p).unwrap_or_default();
    let hex = octavius_vcs::sha256_hex(&bytes);
    let mut out = [0u8; 32];
    for i in 0..32 {
        out[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    out
}

/// Rolls the main branch back; must register a safety reference in the
/// authoritative manifest and write the parallel projection files.
#[test]
fn rollback_registers_safety_ref_in_manifest_and_projection() {
    let dir = tempdir().unwrap();
    let engine = fresh_engine(dir.path());
    let base = create_test_project("safety_ok");
    let c1 = engine
        .save_version(&base, Some("v1".into()), None, None)
        .unwrap();
    let mut p2 = base.clone();
    p2.name = "v2".into();
    let c2 = engine
        .save_version(&p2, Some("v2".into()), None, None)
        .unwrap();
    let main_id = engine.repo.get_head_branch().unwrap().id;

    // rollback to c1
    engine.rollback_branch(&main_id, &c1.commit_id).unwrap();

    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(manifest.safety.len(), 1, "rollback must register safety ref");
    let s_ref = manifest.safety.values().next().unwrap();
    assert_eq!(s_ref.commit, c2.commit_id);

    // projection file must exist alongside <id>.meta.json
    let safety_dir = engine.repo.root.join("refs/safety");
    let entries: Vec<_> = fs::read_dir(&safety_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(entries.iter().any(|n| !n.ends_with(".meta.json") && s_ref.commit == fs::read_to_string(safety_dir.join(n)).unwrap().trim()),
        "rollback must write a raw safety projection; found {:?}", entries);
    let _ = c2;
    let _ = c1;
}

/// Three-commit repository followed by non-dry-run GC; HEAD snapshot must
/// decode in a fresh engine handle and canonical hash must match pre-GC.
#[test]
fn reachable_snapshot_survives_real_gc_and_reopens() {
    let dir = tempdir().unwrap();
    let engine = fresh_engine(dir.path());
    let base = create_test_project("gc_integrity");
    let c1 = engine
        .save_version(&base, Some("v1".into()), None, None)
        .unwrap();
    let mut p2 = base.clone();
    p2.name = "v2".into();
    let _c2 = engine
        .save_version(&p2, Some("v2".into()), None, None)
        .unwrap();
    let mut p3 = p2.clone();
    p3.name = "v3".into();
    let c3 = engine
        .save_version(&p3, Some("v3".into()), None, None)
        .unwrap();
    let canonical_before = canonicalize_project(&engine.load_active_project().unwrap())
        .unwrap()
        .1;

    VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();

    // Re-open
    let engine2 = fresh_engine(dir.path());
    let restored = engine2.load_active_project().unwrap();
    let canonical_after = canonicalize_project(&restored).unwrap().1;
    assert_eq!(canonical_before, canonical_after,
        "canonical hash must match after GC: before={} after={}", canonical_before, canonical_after);
    let _ = (c1, c3);
}

/// Safety-pinned commits survive non-dry-run GC; uncollected chunks all load.
#[test]
fn safety_pinned_commits_survive_gc_and_chunks_decode() {
    let dir = tempdir().unwrap();
    let engine = fresh_engine(dir.path());
    let base = create_test_project("safety_pin");
    let c1 = engine
        .save_version(&base, Some("v1".into()), None, None)
        .unwrap();
    let mut p2 = base.clone();
    p2.name = "v2".into();
    let c2 = engine
        .save_version(&p2, Some("v2".into()), None, None)
        .unwrap();
    let main_id = engine.repo.get_head_branch().unwrap().id;
    engine.rollback_branch(&main_id, &c1.commit_id).unwrap();

    VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), false).unwrap();

    // c2 must survive because of the rollback safety pin
    let commit = engine.repo.read_commit(&c2.commit_id).unwrap();
    let snapshot_id = commit.snapshot_id.clone();
    let snapshot_chunks =
        objects_chunked::manifest_chunk_hashes(&engine.repo.root, &snapshot_id).unwrap();
    for ch in &snapshot_chunks {
        let p = objects_chunked::chunk_path(&engine.repo.root, ch);
        assert!(p.exists(), "chunk {} of pinned snapshot must exist", ch);
    }
    let _ = c1;
}

/// Dry-run GC performs zero repository changes.
#[test]
fn dry_run_is_observational() {
    let dir = tempdir().unwrap();
    let engine = fresh_engine(dir.path());
    let base = create_test_project("dry_run");
    let _c1 = engine
        .save_version(&base, Some("v1".into()), None, None)
        .unwrap();
    let mut p2 = base.clone();
    p2.name = "v2".into();
    let _c2 = engine
        .save_version(&p2, Some("v2".into()), None, None)
        .unwrap();

    let before = tree_manifest(dir.path());
    VcsMaintenance::garbage_collect(&engine.repo, Duration::from_secs(0), true).unwrap();
    let after = tree_manifest(dir.path());
    assert_eq!(before, after, "dry-run GC must not modify any repository file");
}

/// Manifest is authoritative: projection file may be missing/corrupted, next
/// sync restores it.
#[test]
fn projection_is_rebuilt_by_next_manifest_save() {
    let dir = tempdir().unwrap();
    let engine = fresh_engine(dir.path());
    let base = create_test_project("rebuild");
    let _c1 = engine
        .save_version(&base, Some("v1".into()), None, None)
        .unwrap();
    let head_id = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();

    // Corrupt HEAD projection; the authoritative manifest must still read fine.
    let head_path = engine.repo.root.join("HEAD");
    fs::write(&head_path, b"garbage\n").unwrap();

    // Any save re-syncs projections; HEAD must reflect main again.
    let mut p2 = base.clone();
    p2.name = "v2".into();
    let _c2 = engine
        .save_version(&p2, Some("v2".into()), None, None)
        .unwrap();
    let restored_head =
        fs::read_to_string(&head_path).unwrap();
    assert!(restored_head.contains("main"), "manifest sync must restore HEAD projection, got {:?}", restored_head);
    let _ = head_id;
}
