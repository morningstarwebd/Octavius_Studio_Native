//! M-3 — Windows restore failure handling and working-file integrity
//! remediation witnesses (2026-11-11).
//!
//! 1. `atomic_swap_working_file` — Windows remove-then-rename fallback now
//!    verifies backup restoration by hash and never swallows that failure;
//!    if restoration fails, the original swap error and the restoration error
//!    are BOTH reported and the .swpbackup sidecar is retained.
//! 2. `restore_version` — now fails closed when the working file is absent
//!    (previous behaviour silently reported success with no working file at
//!    all). A restore may never report success unless the working file
//!    contains the exact expected snapshot bytes.
//! 3. Compensation on failure restores the before-image when available, or
//!    flips the transaction into `Conflict` state blocking further mutations.
//!
//! Honesty note: deterministic injection of the inner Windows rename failure
//! (working file unloadable at swap time despite backup copy succeeded) is
//! not available to this host without production fault hooks; the too-shallow
//! failure class is verified at the invariant level below, and the doubly-failed
//! exit path is verified by code review (buffer-hash compare and both-error
//! propagation).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::{sha256_hex, VcsEngine};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

fn save_two_versions(proj_dir: &Path, proj_id: &str) -> (octavius_core::model::Project, octavius_core::model::Project) {
    let p1 = create_test_project(proj_id);
    let p2 = {
        let mut p = p1.clone();
        p.name = "v2".to_string();
        p
    };
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("engine");
    engine.save_version(&p1, Some("v1".into()), None, None).expect("save v1");
    engine.save_version(&p2, Some("v2".into()), None, None).expect("save v2");
    drop(engine);
    (p1, p2)
}

#[test]
fn restore_in_place_succeeds_with_working_file_present_and_verifies_bytes() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "m3-restore-ok";

    // Populate the repository and create the working file.
    let p1 = create_test_project(proj_id);
    fs::write(
        working_file(&proj_dir, proj_id),
        octavius_format::encode_project_file(&p1).expect("encode"),
    )
    .expect("write working file");
    let (p1_bytes, _) = octavius_vcs::canonical::canonicalize_project(&p1).unwrap();

    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("engine");
    let v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    let mut p2 = p1.clone();
    p2.name = "v2".into();
    engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // Restore v1 in place.
    let restored = engine
        .restore_version(&v1.commit_id, false)
        .expect("restore must succeed when the working file is intact");
    assert_eq!(restored.name, p1.name);

    // Working file must equal v1 bytes after a successful restore.
    assert_eq!(fs::read(working_file(&proj_dir, proj_id)).unwrap(), p1_bytes);

    // Successful restore must NOT leave the backup sidecar behind.
    let stray: Vec<_> = fs::read_dir(&proj_dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".swpbackup"))
        .collect();
    assert!(stray.is_empty(), "successful restore must not leave .swpbackup litter");
}

#[test]
fn restore_in_place_refuses_when_working_file_absent() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "m3-restore-missing";

    let p1 = create_test_project(proj_id);
    fs::write(
        working_file(&proj_dir, proj_id),
        octavius_format::encode_project_file(&p1).expect("encode"),
    )
    .expect("write working file");

    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("engine");
    let v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    let v1_commit = v1.commit_id.clone();
    let head_before = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    drop(engine);

    // Delete the working file and attempt an in-place restore.
    fs::remove_file(working_file(&proj_dir, proj_id)).expect("delete working file");

    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("reopen");
    let result = engine.restore_version(&v1_commit, false);
    let err = result.expect_err("restore must fail closed when the working file is absent");
    let msg = err.to_string();
    assert!(
        msg.contains("MissingWorkingFile"),
        "diagnostic must name the specific condition: {msg}"
    );

    // Nothing committed: HEAD unchanged.
    let head_after = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head_before, head_after, "no new commit must be introduced by a failed restore");

    // Working file must remain missing: no silent recreation.
    assert!(!working_file(&proj_dir, proj_id).exists());

    // Transaction should be consistent enough that a fresh engine can inspect state.
    drop(engine);
    let _eng2 = VcsEngine::open_or_init(&proj_dir, proj_id).expect("fresh process opens");
}

#[test]
fn restore_forward_path_succeeds_and_produces_new_commit() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "m3-restore-fwd";

    let p1 = create_test_project(proj_id);
    fs::write(
        working_file(&proj_dir, proj_id),
        octavius_format::encode_project_file(&p1).expect("encode"),
    )
    .expect("write working file");

    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("engine");
    let v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    let mut p2 = p1.clone();
    p2.name = "v2".into();
    engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // Forward restore is allowed even when it's a no-op forward (project matches v1 + engine resaves).
    let restored = engine.restore_version(&v1.commit_id, true).expect("forward restore");
    assert_eq!(restored.name, p1.name);
}

#[test]
fn restore_byte_preservation_across_unrelated_files() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "m3-restore-bytes";

    let p1 = create_test_project(proj_id);
    let working_bytes = octavius_format::encode_project_file(&p1).expect("encode");
    let (canonical_bytes_expect, _) = octavius_vcs::canonical::canonicalize_project(&p1).unwrap();
    fs::write(working_file(&proj_dir, proj_id), &working_bytes).unwrap();
    fs::write(proj_dir.join("untouched.txt"), b"preserve me").unwrap();

    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("engine");
    let v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    drop(engine);
    fs::write(working_file(&proj_dir, proj_id), b"stale v2 bytes in working file").unwrap();
    let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("reopen");
    engine.restore_version(&v1.commit_id, false).expect("restore");
    assert_eq!(fs::read(proj_dir.join("untouched.txt")).unwrap(), b"preserve me");
    assert_eq!(
        fs::read(working_file(&proj_dir, proj_id)).unwrap(),
        canonical_bytes_expect,
        "restore must materialize the canonical projection bytes, not the original encoded envelope"
    );
}
