//! Regression tests for the confirmed repository-integrity defects found during
//! the 2026-11-11 architecture investigation (see
//! `docs/20_SUBSYSTEM_SPECS/Version_control_subsystem/VCS_ARCHITECTURE_DISCOVERY_REPORT_2026-11-11.md`
//! and `BACKEND_READINESS_AND_INTEGRITY_REMEDIATION_PLAN_2026-11-11.md`).
//!
//! These tests are intentionally RED at HEAD `184ce970` (branch
//! `typescript-cleanup`) and must turn GREEN only after the Stage 1/2 integrity
//! remediation lands. Each test names the defect it pins down:
//!
//! * R-1a/b/d/f — `rollback_branch` publishes branch ref, safety ref and reflog
//!   *before* the target commit is read or validated. A failed rollback corrupts
//!   the branch pointer and strands a `Pending` transaction that blocks every
//!   subsequent mutation (see `operations/history.rs:62–118`).
//! * MF-1     — `create_milestone` accepts a `commit_id` without validating
//!   shape or existence (`repository/milestones.rs:20–58`).
//! * RC-1     — a rejected `rollback_branch` leaves the repository unable to
//!   load or accept mutations after a fresh-process reopen.
//!
//! No production source was modified to write these tests; where HEAD fails, the
//! failure is the defect itself.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::{sha256_hex, VcsEngine};
use std::fs;
use std::path::Path;
use tempfile::tempdir;

const BOGUS_ID: &str = "deadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef";

fn working_file_path(proj_dir: &Path, proj_id: &str) -> std::path::PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

fn refs_json_bytes(proj_dir: &Path) -> Vec<u8> {
    fs::read(proj_dir.join(".octavius-vcs").join("refs.json")).expect("refs.json readable")
}

fn save_initial(engine: &VcsEngine, name: &str) -> String {
    let mut project = create_test_project(name);
    project.id = name.to_string();
    engine
        .save_version(&project, Some("v1".into()), None, None)
        .expect("initial save")
        .commit_id
}

// ---------------------------------------------------------------- R-1a
// A rollback to a nonexistent commit must refuse BEFORE mutating refs.
// At HEAD: the error is returned, but only after the branch ref moved and
// refs.json generation advanced — so the byte comparison fails.
#[test]
fn r1_a_rollback_to_nonexistent_commit_leaves_refs_untouched() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path();
    let proj_id = "r1a-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init");
    let _v1 = save_initial(&engine, proj_id);

    let before = refs_json_bytes(proj_dir);

    let result = engine.rollback_branch("main", BOGUS_ID);
    assert!(result.is_err(), "rollback to a nonexistent commit must fail");

    assert_eq!(
        refs_json_bytes(proj_dir),
        before,
        "R-1a: a rejected rollback mutated refs.json (branch head and/or generation). \
         `update_branch_head` ran before `read_commit` (operations/history.rs:96/98)."
    );
}

// ---------------------------------------------------------------- R-1b
// Same contract when the target commit object exists on disk but is corrupt
// (hash verification fails on read). At HEAD the ref still moves first.
#[test]
fn r1_b_rollback_to_corrupt_commit_leaves_refs_untouched() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path();
    let proj_id = "r1b-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init");
    let v1 = save_initial(&engine, proj_id);

    let commit_path = engine.repo.commit_path(&v1);
    let original = fs::read(&commit_path).expect("commit file exists");
    // Flip one byte so the commit no longer hashes to `v1`.
    let mut corrupted = original.clone();
    let mid = corrupted.len() / 2;
    corrupted[mid] ^= 0x01;
    fs::write(&commit_path, &corrupted).expect("corrupt commit written");

    let before = refs_json_bytes(proj_dir);

    let result = engine.rollback_branch("main", &v1);
    assert!(result.is_err(), "rollback to a corrupt commit must fail");

    assert_eq!(
        refs_json_bytes(proj_dir),
        before,
        "R-1b: a rejected rollback to a corrupt commit mutated refs.json. \
         The target object must be read and verified before any reference is published."
    );
}

// ---------------------------------------------------------------- R-1d
// Rollback must refuse while the working file has unsaved modifications,
// exactly as `switch_branch` does. At HEAD there is no dirty-tree check on the
// rollback path, so the operation proceeds (and mutates refs).
#[test]
fn r1_d_rollback_with_unsaved_working_file_is_refused() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path();
    let proj_id = "r1d-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init");

    let v1 = save_initial(&engine, proj_id);
    let mut p2 = create_test_project(proj_id);
    p2.id = proj_id.to_string();
    p2.name = format!("{proj_id}-edited");
    engine
        .save_version(&p2, Some("v2".into()), None, None)
        .expect("second save");

    // Simulate the desktop app creating the working file, then an unsaved edit.
    let working = working_file_path(proj_dir, proj_id);
    fs::write(&working, octavius_format::encode_project_file(&p2).expect("encode"))
        .expect("write working file");
    let mut dirty = fs::read(&working).expect("working file readable");
    dirty.push(b'\n'); // unsaved edit simulation
    fs::write(&working, &dirty).expect("working file modified");

    let before = refs_json_bytes(proj_dir);

    let result = engine.rollback_branch("main", &v1);
    assert!(
        result.is_err(),
        "R-1d: rollback proceeded despite unsaved working-file modifications; \
         expected WorkingTreeDirty-style refusal"
    );
    assert_eq!(refs_json_bytes(proj_dir), before);
}

// ---------------------------------------------------------------- R-1f
// Rolling back to the current HEAD is a no-op and must be refused.
// At HEAD the operation silently "succeeds" (and rewrites refs/reflog).
#[test]
fn r1_f_rollback_to_current_head_is_refused() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path();
    let proj_id = "r1f-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init");
    let v1 = save_initial(&engine, proj_id);

    let before = refs_json_bytes(proj_dir);

    let result = engine.rollback_branch("main", &v1);
    assert!(
        result.is_err(),
        "R-1f: rollback to the current HEAD was not refused"
    );
    assert_eq!(refs_json_bytes(proj_dir), before);
}

// ---------------------------------------------------------------- MF-1a
// Malformed commit id: must be refused at creation time.
// At HEAD the milestone is created without any validation.
#[test]
fn mf1_a_milestone_with_malformed_commit_id_is_refused() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path();
    let proj_id = "mf1a-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init");
    let _v1 = save_initial(&engine, proj_id);

    let result = engine.create_milestone("not-a-commit-id", "Draft", None, None, false);
    assert!(
        result.is_err(),
        "MF-1a: milestone accepted a malformed commit_id ({:?})",
        result.map(|m| m.id)
    );
}

// ---------------------------------------------------------------- MF-1b
// Well-formed but nonexistent commit id: must be refused at creation time.
// At HEAD the milestone is created and pins a bogus object forever; GC then
// aborts ("GC aborted: … unreadable") and the repo loses all forward progress.
#[test]
fn mf1_b_milestone_with_nonexistent_commit_id_is_refused() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path();
    let proj_id = "mf1b-proj";
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init");
    let _v1 = save_initial(&engine, proj_id);

    let result = engine.create_milestone(BOGUS_ID, "Draft", None, None, false);
    assert!(
        result.is_err(),
        "MF-1b: milestone pinned a nonexistent commit_id ({:?})",
        result.map(|m| m.id)
    );
}

// ---------------------------------------------------------------- RC-1
// After a rejected rollback, a fresh process must recover the repository to a
// usable, consistent state (matching HEAD, working file, and journal).
// At HEAD the fresh process folds the stranded Pending transaction to
// Conflict and every subsequent mutation is refused.
#[test]
fn rc1_fresh_process_recovery_after_failed_rollback_restores_mutation() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path().to_path_buf();
    let proj_id = "rc1-proj";

    {
        let engine = VcsEngine::open_or_init(&proj_dir, proj_id).expect("open_or_init");
        let _v1 = save_initial(&engine, proj_id);
        let result = engine.rollback_branch("main", BOGUS_ID);
        assert!(result.is_err(), "rollback to bogus target must fail");
    }

    // Fresh process: repository re-opens; interrupted transaction is recovered.
    let engine2 = VcsEngine::open_or_init(&proj_dir, proj_id).expect("reopen must succeed");

    let load = engine2.load_active_project();
    assert!(
        load.is_ok(),
        "RC-1: after a rejected rollback, a fresh process cannot load the project: {:?}",
        load.err()
    );

    let project = create_test_project(proj_id);
    let mut project = project;
    project.id = proj_id.to_string();
    let save = engine2.save_version(&project, Some("after reopen".into()), None, None);
    assert!(
        save.is_ok(),
        "RC-1: after a rejected rollback, a fresh process cannot save (repository mutation-blocked): {:?}",
        save.err()
    );
}

// ---------------------------------------------------------------- Invariant
// Working-file bytes after a successful save hash to the commit's snapshot id.
// NOTE: `save_version` only updates the working file **if it already exists**
// (operations/save.rs:141) — Octavius (desktop) is responsible for creating it.
// This test therefore creates the working file first, exactly as the app does.
// This one PASSES at HEAD and pins the publication invariant other tests rely on.
#[test]
fn save_version_working_file_hash_matches_snapshot_identity() {
    let temp = tempdir().expect("tempdir");
    let proj_dir = temp.path();
    let proj_id = "inv-proj";

    // Simulate the desktop app creating the project's working file.
    let project = create_test_project(proj_id);
    let working = working_file_path(proj_dir, proj_id);
    fs::write(
        &working,
        octavius_format::encode_project_file(&project).expect("encode working file"),
    )
    .expect("write working file");

    let engine = VcsEngine::open_or_init(proj_dir, proj_id).expect("open_or_init");
    let v1 = save_initial(&engine, proj_id);

    let commit = engine.repo.read_commit(&v1).expect("commit readable");
    let working_bytes = fs::read(&working).expect("working file exists");
    assert_eq!(sha256_hex(&working_bytes), commit.snapshot_id);
}
