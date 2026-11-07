//! Authoritative `refs.json` manifest and projection tests conforming to §10.1, §10.6, and §15.3.

use octavius_vcs::repository::refs_manifest::{RefsManifest, REFS_MANIFEST_FILE};
use octavius_vcs::repository::Repository;
use std::fs;
use std::path::PathBuf;

fn temp_repo_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("octavius-refs-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn test_refs_manifest_initialization_and_projections() {
    let proj_dir = temp_repo_dir("init");
    let repo = Repository::init(&proj_dir, "proj-refs-test").unwrap();

    let manifest_path = repo.root.join(REFS_MANIFEST_FILE);
    assert!(manifest_path.is_file(), "refs.json manifest must exist as single authority");

    let manifest = RefsManifest::load(&repo.root).unwrap();
    assert_eq!(manifest.format, "octavius.refs");
    assert_eq!(manifest.generation, 1);
    assert_eq!(manifest.head.branch.as_deref(), Some("main"));
    assert!(manifest.branches.contains_key("main"));

    // Verify projections were written
    let head_proj = fs::read_to_string(repo.root.join("HEAD")).unwrap();
    assert_eq!(head_proj.trim(), "ref: refs/heads/main");

    let meta_proj = repo.root.join("refs/heads/main.meta.json");
    assert!(meta_proj.is_file());

    let _ = fs::remove_dir_all(&proj_dir);
}

#[test]
fn test_refs_manifest_strictly_monotonic_generation() {
    let proj_dir = temp_repo_dir("monotonic");
    let repo = Repository::init(&proj_dir, "proj-mono-test").unwrap();

    let mut manifest = RefsManifest::load(&repo.root).unwrap();
    assert_eq!(manifest.generation, 1);

    // Save with incremented generation succeeds
    manifest.generation = 2;
    assert!(manifest.save(&repo.root, Some(1)).is_ok());

    // Attempting to save with non-increasing generation fails closed
    manifest.generation = 2; // Not greater than 2
    let err = manifest.save(&repo.root, Some(2));
    assert!(err.is_err(), "Non-monotonic generation update must be rejected");

    let _ = fs::remove_dir_all(&proj_dir);
}

#[test]
fn test_refs_manifest_corrupt_fails_closed_no_silent_fallback() {
    let proj_dir = temp_repo_dir("corrupt");
    let repo = Repository::init(&proj_dir, "proj-corrupt-test").unwrap();

    // Corrupt the refs.json file
    let manifest_path = repo.root.join(REFS_MANIFEST_FILE);
    fs::write(&manifest_path, b"invalid garbage json").unwrap();

    let res = RefsManifest::load(&repo.root);
    assert!(res.is_err(), "Corrupt refs.json must return error, never silently reconstruct from projections");

    let _ = fs::remove_dir_all(&proj_dir);
}
