//! G1 / finding V3: persisted ref ids are filesystem path components.
//!
//! `refs.json` is persisted data and must be treated as adversarial input. A
//! branch, milestone or safety id containing `..` must never be able to make
//! projection synchronisation create files outside the repository root.
//!
//! Each test keeps a sentinel directory OUTSIDE the repository root and proves
//! it is untouched.

use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::repository::SafetyRef;
use std::fs;
use std::path::{Path, PathBuf};

fn scaffold(tag: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().join("repo");
    fs::create_dir_all(root.join("refs/heads")).unwrap();
    let sentinel = base.path().join("sentinel");
    fs::create_dir_all(&sentinel).unwrap();
    fs::write(sentinel.join("keep.txt"), b"keep").unwrap();
    let _ = tag;
    (base, root, sentinel)
}

fn write_manifest(root: &Path, manifest: &RefsManifest) {
    fs::write(
        root.join("refs.json"),
        serde_json::to_vec_pretty(manifest).unwrap(),
    )
    .unwrap();
}

fn load_and_sync(root: &Path) -> std::io::Result<()> {
    let manifest = RefsManifest::load(root)?;
    manifest.sync_projections(root)
}

fn assert_sentinel_intact(sentinel: &Path) {
    assert!(
        sentinel.join("keep.txt").is_file(),
        "sentinel outside the repository was modified or deleted"
    );
    assert!(
        !sentinel.join("evil").exists(),
        "projection escaped the repository root and wrote into the sentinel"
    );
}

#[test]
fn malicious_branch_id_cannot_escape_repository_root() {
    let (_base, root, sentinel) = scaffold("branch");
    let mut manifest = RefsManifest::new_initial("main", "Main", "#4ECDC4", 0);
    manifest.branches.insert(
        "../../../sentinel/evil".to_string(),
        Some("deadbeef".to_string()),
    );
    write_manifest(&root, &manifest);

    assert!(
        load_and_sync(&root).is_err(),
        "a branch id containing '..' must be rejected"
    );
    assert_sentinel_intact(&sentinel);
}

#[test]
fn malicious_milestone_id_cannot_escape_repository_root() {
    let (_base, root, sentinel) = scaffold("milestone");
    let mut manifest = RefsManifest::new_initial("main", "Main", "#4ECDC4", 0);
    manifest
        .milestones
        .insert("../../../sentinel/evil".to_string(), "deadbeef".to_string());
    write_manifest(&root, &manifest);

    assert!(
        load_and_sync(&root).is_err(),
        "a milestone id containing '..' must be rejected"
    );
    assert_sentinel_intact(&sentinel);
}

#[test]
fn malicious_safety_id_cannot_escape_repository_root() {
    let (_base, root, sentinel) = scaffold("safety");
    let mut manifest = RefsManifest::new_initial("main", "Main", "#4ECDC4", 0);
    manifest.safety.insert(
        "../../../sentinel/evil".to_string(),
        SafetyRef::manual("deadbeef".to_string(), "test".to_string(), 0, None),
    );
    write_manifest(&root, &manifest);

    assert!(
        load_and_sync(&root).is_err(),
        "a safety id containing '..' must be rejected"
    );
    assert_sentinel_intact(&sentinel);
}

#[test]
fn malicious_head_branch_id_cannot_escape_repository_root() {
    let (_base, root, sentinel) = scaffold("head");
    let mut manifest = RefsManifest::new_initial("main", "Main", "#4ECDC4", 0);
    let evil = "../../../sentinel/evil".to_string();
    manifest
        .branches
        .insert(evil.clone(), Some("deadbeef".to_string()));
    manifest.head.branch = Some(evil);
    write_manifest(&root, &manifest);

    assert!(
        load_and_sync(&root).is_err(),
        "a HEAD branch id containing '..' must be rejected"
    );
    assert_sentinel_intact(&sentinel);
}

#[test]
fn legitimate_ids_still_project_normally() {
    let (_base, root, _sentinel) = scaffold("legit");
    let mut manifest = RefsManifest::new_initial("main", "Main", "#4ECDC4", 0);
    manifest
        .branches
        .insert("feature-1".to_string(), Some("deadbeef".to_string()));
    manifest
        .milestones
        .insert("v1.0".to_string(), "deadbeef".to_string());
    write_manifest(&root, &manifest);

    load_and_sync(&root).expect("legitimate ids must still synchronise");

    assert_eq!(
        fs::read_to_string(root.join("refs/heads/feature-1")).unwrap(),
        "deadbeef"
    );
    assert_eq!(
        fs::read_to_string(root.join("refs/milestones/v1.0")).unwrap(),
        "deadbeef"
    );
}
