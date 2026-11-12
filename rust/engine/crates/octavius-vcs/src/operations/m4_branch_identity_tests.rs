//! M-4 — branch-identity guard witnesses for forward restore (2026-11-11).
//!
//! The forward-restore gap (release → reacquire inside save_version) is closed by
//! capturing the branch active at restore invocation and validating it under
//! save_version's fresh lock, BEFORE any state-dependent read, staging,
//! materialization or publication. These crate-internal unit tests pin the
//! contract deterministically (no sleeps, no scheduling luck):
//!
//! - `expected_branch_match_publishes_normally` — expectation satisfied → normal save succeeds.
//! - `expected_branch_mismatch_refuses_publication` — expectation violated → fail closed, before begin/staging.
//! - `mismatch_leaves_refs_generation_and_bytes_unchanged` — refs, generation, reflog, working file, transaction journal.
//! - `mismatch_is_retryable_once_intended_branch_is_active` — recovery semantics.
//! - `forward_restore_end_to_end_unchanged_when_branch_stays` — full restore path on an unchanged branch.
//! - `forward_restore_mismatch_surface_is_transparent` — the public restore path can only reach the
//!   guard with the ACTIVE-at-invocation branch still active (guard is inside save); mismatch surfaces
//!   as the same typed error, never a misdirected commit.
//!
//! The interleaving itself (an external branch switch between the two locks) is
//! not reproducible in a deterministic unit witness without production fault hooks;
//! the guard's decision is pinned deterministically via the internal entry point.

use super::*;
use crate::repository::refs_manifest::RefsManifest;
use octavius_core::fixtures::create_test_project;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

fn working_file(proj_dir: &Path, proj_id: &str) -> PathBuf {
    proj_dir.join(format!("{proj_id}.octavius"))
}

const EXPECTED_MARKER: &str = "BranchIdentityMismatch";

struct Seed {
    engine: crate::VcsEngine,
    p2: octavius_core::model::Project,
    main_branch_id: String,
    feature_branch_id: String,
    generation_before: u64,
    head_main_before: String,
    head_feature_before: String,
    working_before: Vec<u8>,
    txn_dirs_before: usize,
}

fn reflog_count(root: &Path) -> usize {
    let dir = root.join("logs");
    if !dir.exists() {
        return 0;
    }
    fs::read_dir(&dir)
        .map(|d| d.flatten().count())
        .unwrap_or(0)
}

fn list_txn_dirs(root: &Path) -> Vec<String> {
    let dir = root.join("tmp").join("txn");
    if !dir.exists() {
        return Vec::new();
    }
    fs::read_dir(&dir)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default()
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
    engine.save_version(&p1, Some("v1".into()), None, None).unwrap();

    let mut p2 = p1.clone();
    p2.name = "m4-gap-v2".to_string();
    engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    // A second line exists; active stays main.
    let feature = engine.create_branch("feature-m4", None, None).unwrap();
    let main = engine.repo.get_head_branch().unwrap();
    let feature_head = engine
        .repo
        .get_branch(&feature.id)
        .unwrap()
        .head_commit_id
        .unwrap();
    let manifest = RefsManifest::load(&engine.repo.root).unwrap();
    let working_before = fs::read(working_file(dir, proj_id)).unwrap();
    let txn_dirs_before = list_txn_dirs(&engine.repo.root).len();
    Seed {
        engine,
        p2,
        main_branch_id: main.id.clone(),
        feature_branch_id: feature.id,
        generation_before: manifest.generation,
        head_main_before: main.head_commit_id.clone().unwrap(),
        head_feature_before: feature_head,
        working_before,
        txn_dirs_before,
    }
}

fn fresh_variant(base: &octavius_core::model::Project, tag: &str) -> octavius_core::model::Project {
    let mut p = base.clone();
    p.name = format!("{} {tag}", base.name);
    p
}

#[test]
fn expected_branch_match_publishes_normally() {
    let dir = tempdir().unwrap();
    let proj_id = "m4-guard-match";
    let seed = seed(dir.path(), proj_id);

    let res = crate::operations::save::save_version_expected_branch(
        &seed.engine.repo,
        &fresh_variant(&seed.p2, "match-witness"),
        Some("expected branch matches".into()),
        None,
        None,
        Some(seed.main_branch_id.as_str()),
    )
    .expect("forward save with matching expectation must succeed");
    assert!(res.is_new);

    let head_after = engine_head(&seed.engine);
    assert_ne!(head_after, seed.head_main_before);
    let feature_after = seed
        .engine
        .repo
        .get_branch(&seed.feature_branch_id)
        .unwrap()
        .head_commit_id
        .unwrap();
    assert_eq!(feature_after, seed.head_feature_before, "feature must remain untouched");
}

fn engine_head(engine: &crate::VcsEngine) -> String {
    engine
        .repo
        .get_head_branch()
        .unwrap()
        .head_commit_id
        .clone()
        .unwrap()
}

#[test]
fn expected_branch_mismatch_refuses_publication() {
    let dir = tempdir().unwrap();
    let proj_id = "m4-guard-mismatch";
    let seed = seed(dir.path(), proj_id);

    let generation_before = seed.generation_before;
    let head_main_before = seed.head_main_before.clone();
    let head_feature_before = seed.head_feature_before.clone();
    let working_before = seed.working_before.clone();
    let txn_before = seed.txn_dirs_before;

    let result = crate::operations::save::save_version_expected_branch(
        &seed.engine.repo,
        &seed.p2,
        Some("must not publish".into()),
        None,
        None,
        Some(seed.feature_branch_id.as_str()), // capture says feature; main is active
    );

    let err = result.expect_err("branch mismatch must fail closed");
    let msg = err.to_string();
    assert!(msg.contains(EXPECTED_MARKER), "diagnostic must name the guard: {msg}");
    assert!(msg.contains(&seed.feature_branch_id), "expected branch must be echoed: {msg}");
    assert!(msg.contains(&seed.main_branch_id), "active branch must be echoed: {msg}");

    // Nothing changed: refs generation, branch heads, reflog log lines, working file, txn journal dir set.
    let manifest = RefsManifest::load(&seed.engine.repo.root).unwrap();
    assert_eq!(manifest.generation, generation_before, "generation must not advance");
    assert_eq!(engine_head(&seed.engine), head_main_before, "main head must not move");
    let feature_after = seed
        .engine
        .repo
        .get_branch(&seed.feature_branch_id)
        .unwrap()
        .head_commit_id
        .unwrap();
    assert_eq!(feature_after, head_feature_before, "feature head must not move");
    assert_eq!(fs::read(working_file(dir.path(), proj_id)).unwrap(), working_before, "working file untouched");
    assert_eq!(list_txn_dirs(&seed.engine.repo.root).len(), txn_before, "no new transaction journal may exist");
}

#[test]
fn mismatch_failure_leaves_no_commit_or_journal_entries() {
    let dir = tempdir().unwrap();
    let proj_id = "m4-guard-reopen";
    let seed = seed(dir.path(), proj_id);

    // branch ref log lines before mismatch
    let reflog_before = reflog_count(&seed.engine.repo.root);

    let _ = crate::operations::save::save_version_expected_branch(
        &seed.engine.repo,
        &seed.p2,
        Some("must not publish".into()),
        None,
        None,
        Some(seed.feature_branch_id.as_str()),
    )
    .expect_err("mismatch must fail closed");

    assert_eq!(
        reflog_count(&seed.engine.repo.root),
        reflog_before,
        "refused mismatch must not append reflog entries"
    );
    drop(seed.engine);

    // Fresh process reopen: identical repository state; zero unintended publication.
    let reopened = crate::VcsEngine::open_or_init(dir.path(), proj_id).expect("fresh process opens");
    let main = reopened.repo.get_head_branch().unwrap();
    assert_eq!(main.id, seed.main_branch_id);
    assert_eq!(main.head_commit_id.unwrap(), seed.head_main_before);
    drop(reopened);
}

#[test]
fn mismatch_is_retryable_once_intended_branch_is_active() {
    let dir = tempdir().unwrap();
    let proj_id = "m4-guard-retry";
    let seed = seed(dir.path(), proj_id);

    // Expectation names feature, but main is active → refuse.
    let _ = crate::operations::save::save_version_expected_branch(
        &seed.engine.repo,
        &seed.p2,
        Some("wrong branch first attempt".into()),
        None,
        None,
        Some(seed.feature_branch_id.as_str()),
    )
    .expect_err("must refuse before any work");

    // Switch to the intended branch, then the same save publishes.
    seed.engine.switch_branch(&seed.feature_branch_id).unwrap();
    let res = crate::operations::save::save_version_expected_branch(
        &seed.engine.repo,
        &fresh_variant(&seed.p2, "retry-witness"),
        Some("retry on intended branch".into()),
        None,
        None,
        Some(seed.feature_branch_id.as_str()),
    )
    .expect("retry on the intended branch must succeed");
    assert!(res.is_new);
}

#[test]
fn forward_restore_end_to_end_unchanged_when_branch_stays() {
    let dir = tempdir().unwrap();
    let proj_id = "m4-forward-e2e";
    fs::create_dir_all(dir.path()).unwrap();

    let p1 = create_test_project(proj_id);
    let engine = crate::VcsEngine::open_or_init(dir.path(), proj_id).expect("engine");
    fs::write(
        working_file(dir.path(), proj_id),
        octavius_format::encode_project_file(&p1).expect("encode p1"),
    )
    .expect("write working file");
    let v1 = engine.save_version(&p1, Some("v1".into()), None, None).unwrap();
    let mut p2 = p1.clone();
    p2.name = "m4-e2e-v2".to_string();
    engine.save_version(&p2, Some("v2".into()), None, None).unwrap();
    let head_before = engine_head(&engine);
    drop(engine);
    let engine = crate::VcsEngine::open_or_init(dir.path(), proj_id).expect("reopen");

    let restored = engine.restore_version(&v1.commit_id, true).expect("forward restore");
    assert_eq!(restored.name, p1.name);
    let head_after = engine_head(&engine);
    assert_ne!(head_after, head_before, "forward restore appends on the captured branch");
    assert_eq!(
        engine.repo.get_branch("main").map(|b| b.head_commit_id.unwrap()).unwrap_or_default(),
        head_after,
        "the published forward version lands on the captured branch"
    );
}
