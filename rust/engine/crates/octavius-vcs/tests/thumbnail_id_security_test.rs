//! G1 / finding V4: thumbnail APIs interpolate unvalidated commit ids.
//!
//! `Repository::{write,read}_thumbnail` are public library APIs. A commit id
//! containing path separators must not address files outside `thumbnails/`.

use octavius_vcs::Repository;
use std::fs;

#[test]
fn thumbnail_apis_reject_path_traversal_commit_ids() {
    let base = tempfile::tempdir().unwrap();
    let project_dir = base.path().join("project");
    fs::create_dir_all(&project_dir).unwrap();
    let repo = Repository::open_or_init(&project_dir, "p1").unwrap();

    // `thumbnails/../../sentinel` resolves next to the project directory.
    let outside = project_dir.join("sentinel.jpg");

    assert!(
        repo.write_thumbnail("../../sentinel", b"evil").is_err(),
        "write_thumbnail must reject a traversal commit id"
    );
    assert!(!outside.exists(), "write escaped the thumbnails directory");

    fs::write(&outside, b"secret").unwrap();
    assert!(
        repo.read_thumbnail("../../sentinel").is_none(),
        "read_thumbnail must not read outside the thumbnails directory"
    );
    assert_eq!(fs::read(&outside).unwrap(), b"secret");
}

#[test]
fn thumbnail_apis_still_work_for_valid_commit_ids() {
    let base = tempfile::tempdir().unwrap();
    let project_dir = base.path().join("project");
    fs::create_dir_all(&project_dir).unwrap();
    let repo = Repository::open_or_init(&project_dir, "p1").unwrap();

    let commit_id = "a".repeat(64);
    repo.write_thumbnail(&commit_id, b"thumb").unwrap();
    assert_eq!(repo.read_thumbnail(&commit_id).unwrap(), b"thumb");
}
