//! M-3 — deterministic failure-injection witnesses for the Windows working-file
//! swap protocol (2026-11-11, corrected 2026-11-11 for findings F-M3-6/F-M3-7).
//!
//! Crate-internal, compiled only under `#[cfg(test)]`. Each armed fault plan is
//! owned by the calling thread and by the exact operation it was armed for
//! (single-shot, self-clearing); fixtures are untouched. Tests may run on any
//! scheduler and in any order — the plans never cross threads or operations.
//! These tests are not reachable from any production or downstream API.

use super::*;
use crate::transaction::staging::{
    swap_fault_snapshot, SwapFaultGuard, SwapFaults,
};
use octavius_core::fixtures::create_test_project;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}
fn backup_sidecar(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!(".{proj_id}.octavius.swpbackup"))
}

struct Seed {
    engine: crate::VcsEngine,
    before_bytes: Vec<u8>,
    head_commit: String,
    v1_commit: String,
}

fn seed(dir: &Path, proj_id: &str) -> Seed {
    fs::create_dir_all(dir).expect("create project dir");
    let engine = crate::VcsEngine::open_or_init(dir, proj_id).expect("engine");

    let p1 = create_test_project(proj_id);
    fs::write(
        working_file(dir, proj_id),
        octavius_format::encode_project_file(&p1).expect("encode p1"),
    )
    .expect("write working file");
    let v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();

    let mut p2 = p1.clone();
    p2.name = "m3-faultinject-v2".to_string();
    engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    let before_bytes = fs::read(working_file(dir, proj_id)).expect("before bytes");
    let head_commit = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .expect("head");
    Seed {
        engine,
        before_bytes,
        head_commit,
        v1_commit: v1.commit_id,
    }
}

fn assert_no_publication(head_before: &str, engine: &crate::VcsEngine) {
    let head_after = engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .expect("head after");
    assert_eq!(
        head_before, head_after,
        "a failed restore must not move the branch head"
    );
}

fn assert_snapshot_consumed(expected: SwapFaults) {
    assert_eq!(
        swap_fault_snapshot(),
        Some(expected),
        "armed fault plan must be consumed exactly by the intended operation (fixture ops unaffected)"
    );
}

const FULLY_CONSUMED: SwapFaults = SwapFaults {
    temp_rename_fail: false,
    restore_fail: false,
    restore_corrupt: false,
};

#[test]
fn temp_rename_fail_restore_fail_reports_both_and_retains_backup() {
    let dir = tempdir().unwrap();
    let proj_id = "m3-inj-double-fail";
    let seed = seed(dir.path(), proj_id);
    let _guard = SwapFaultGuard::arm(SwapFaults {
        temp_rename_fail: true,
        restore_fail: true,
        ..SwapFaults::default()
    });

    let restore = seed.engine.restore_version(&seed.v1_commit, false);

    assert_snapshot_consumed(FULLY_CONSUMED);

    let err = restore.expect_err("double failure must not surface as a successful restore");
    let msg = err.to_string();
    assert!(
        msg.contains("injected temp→working rename failure (m3 fault injection)"),
        "original swap error must be preserved: {msg}"
    );
    assert!(
        msg.contains("injected backup→working restoration failure (m3 fault injection)"),
        "restoration error must be preserved: {msg}"
    );
    assert!(
        msg.contains("Backup retained"),
        "the retained sidecar must be named for manual repair: {msg}"
    );

    let sidecar = fs::read(backup_sidecar(dir.path(), proj_id))
        .expect("backup sidecar must be retained after double failure");
    assert_eq!(
        sidecar, seed.before_bytes,
        "retained backup must be byte-identical to the pre-swap working file"
    );

    assert_no_publication(&seed.head_commit, &seed.engine);

    // Compensation must have repaired the working file from the before-image.
    assert_eq!(
        fs::read(working_file(dir.path(), proj_id)).expect("restored working file"),
        seed.before_bytes,
        "compensation must restore the pre-operation working file bytes"
    );

    drop(seed.engine);
    drop(_guard);
    let reopened = crate::VcsEngine::open_or_init(dir.path(), proj_id).expect("fresh process opens");
    drop(reopened);
}

#[test]
fn temp_rename_fail_with_corrupt_restore_reports_invaliddata_and_compensates() {
    let dir = tempdir().unwrap();
    let proj_id = "m3-inj-corrupt-restore";
    let seed = seed(dir.path(), proj_id);
    let _guard = SwapFaultGuard::arm(SwapFaults {
        temp_rename_fail: true,
        restore_corrupt: true,
        ..SwapFaults::default()
    });

    let restore = seed.engine.restore_version(&seed.v1_commit, false);

    assert_snapshot_consumed(FULLY_CONSUMED);

    let err = restore.expect_err("a failed verification must not report a successful restore");
    assert_eq!(
        err.kind(),
        std::io::ErrorKind::InvalidData,
        "hash-mismatch after restore must surface as an InvalidData integrity error"
    );
    let msg = err.to_string();
    assert!(
        msg.contains("integrity FAILURE"),
        "message must name the restoration integrity failure: {msg}"
    );

    assert_no_publication(&seed.head_commit, &seed.engine);

    // Compensation restores the pre-operation before-image bytes.
    assert_eq!(
        fs::read(working_file(dir.path(), proj_id)).expect("compensated working file"),
        seed.before_bytes,
        "compensation must restore the pre-operation before-image bytes"
    );
    assert!(
        !backup_sidecar(dir.path(), proj_id).exists()
            || fs::read(backup_sidecar(dir.path(), proj_id)).ok().as_deref() == Some(seed.before_bytes.as_slice()),
        "any retained sidecar must hold the verbatim before-image bytes"
    );

    drop(seed.engine);
    drop(_guard);
    let reopened = crate::VcsEngine::open_or_init(dir.path(), proj_id).expect("fresh process opens");
    drop(reopened);
}

#[test]
fn temp_rename_fail_alone_restores_from_backup_and_blocks_publication() {
    let dir = tempdir().unwrap();
    let proj_id = "m3-inj-swap-only";
    let seed = seed(dir.path(), proj_id);
    let _guard = SwapFaultGuard::arm(SwapFaults {
        temp_rename_fail: true,
        ..SwapFaults::default()
    });

    let restore = seed.engine.restore_version(&seed.v1_commit, false);

    assert_snapshot_consumed(FULLY_CONSUMED);

    let err = restore.expect_err("temp rename failure must not report a successful restore");
    let msg = err.to_string();
    assert!(
        msg.contains("operation was not performed"),
        "error must state no publication happened: {msg}"
    );
    assert!(
        msg.contains("restored from backup"),
        "error must state the working file was restored from backup: {msg}"
    );

    assert_no_publication(&seed.head_commit, &seed.engine);
    assert_eq!(
        fs::read(working_file(dir.path(), proj_id)).expect("restored working file"),
        seed.before_bytes,
        "restore path must have returned the working file to its pre-operation bytes"
    );
    assert!(
        !backup_sidecar(dir.path(), proj_id).exists(),
        "a successful restore must not leave the sidecar behind"
    );

    drop(seed.engine);
    drop(_guard);
    let reopened = crate::VcsEngine::open_or_init(dir.path(), proj_id).expect("fresh process opens");
    drop(reopened);
}
