//! RS-2: the publication gate must cover restore (in-place), rollback,
//! branch switch and conflict resolution — not just save/combine/delta.
//! Invalid snapshots fail closed with refs, generation and the working
//! file untouched; valid (legacy-shaped) snapshots still pass.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::canonical::canonicalize_project;
use octavius_vcs::objects::{CommitObject, CompressionCodec, SnapshotObject};
use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::{TransactionManager, TransactionType, VcsEngine};
use serde_json::json;
use tempfile::tempdir;

fn invalid_project() -> Project {
    // Adapter-Fatal (NEGATIVE_CLIP_DURATION) but relationship-valid, so
    // decode_project accepts it and only the publication gate rejects it.
    let mut p = create_test_project("rs2-gate");
    let clip = p.clips.get_mut("clip-video-interview-1").expect("fixture clip");
    clip.display.from = 5000.0;
    clip.display.to = 0.0;
    p
}

/// Write a snapshot+commit for `project` directly (bypassing the gate, as
/// a historical/legacy writer or corruption could), returning commit id.
fn craft_commit(
    engine: &VcsEngine,
    project: &Project,
    parents: Vec<String>,
    seq: u64,
    branch: &str,
) -> String {
    let (bytes, hash) = canonicalize_project(project).expect("canonicalize");
    let now = 1_700_000_000_000i64;
    let snap = SnapshotObject::new(&bytes, &hash, 1, now, CompressionCodec::Gzip)
        .expect("snapshot object");
    engine.repo.write_snapshot(&snap).expect("write snapshot");
    let commit = CommitObject::create(
        parents,
        hash,
        seq,
        now,
        Some("crafted".to_string()),
        None,
        1,
        engine.repo.meta.application_version.clone(),
        branch.to_string(),
    );
    let id = commit.id.clone();
    engine.repo.write_commit(&commit).expect("write commit");
    id
}

fn generation(engine: &VcsEngine) -> u64 {
    RefsManifest::load(&engine.repo.root).expect("manifest").generation
}

fn working_bytes(dir: &std::path::Path) -> Vec<u8> {
    std::fs::read(dir.join("rs2-gate.octavius")).expect("working file")
}

/// The engine never creates the working file (desktop owns it;
/// `materialize_target` is a verified no-op when absent, and restore's
/// postcondition refuses to report success without it). Seed it with the
/// canonical HEAD bytes, exactly like the shell Fixture does.
fn seed_working_file(dir: &std::path::Path, project: &Project) {
    let (bytes, _hash) = canonicalize_project(project).expect("canonicalize seed");
    std::fs::write(dir.join("rs2-gate.octavius"), bytes).expect("seed working file");
}

fn head_id(engine: &VcsEngine) -> Option<String> {
    engine.repo.get_head_branch().expect("head branch").head_commit_id
}

#[test]
fn rs2_restore_in_place_rejects_invalid_snapshot_without_mutation() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "rs2-gate").unwrap();
    let valid = create_test_project("rs2-gate");
    let v1 = engine.save_version(&valid, Some("v1".into()), None, None).unwrap().commit_id;
    let invalid_id = craft_commit(&engine, &invalid_project(), vec![v1.clone()], 2, "main");
    seed_working_file(dir.path(), &valid);

    let head_before = head_id(&engine);
    let gen_before = generation(&engine);
    let bytes_before = working_bytes(dir.path());

    let err = engine.restore_version(&invalid_id, false).expect_err("gate must reject");
    let msg = format!("{err}");
    assert!(msg.contains("NEGATIVE_CLIP_DURATION"), "gate error expected: {msg}");
    assert_eq!(head_id(&engine), head_before, "HEAD must not move");
    assert_eq!(generation(&engine), gen_before, "refs generation must not advance");
    assert_eq!(working_bytes(dir.path()), bytes_before, "working file untouched");

    // Forward-restore path was already gated via save; pin it too.
    let err2 = engine.restore_version(&invalid_id, true).expect_err("forward restore gated");
    assert!(format!("{err2}").contains("NEGATIVE_CLIP_DURATION"));
    assert_eq!(head_id(&engine), head_before);
}

#[test]
fn rs2_rollback_rejects_invalid_target_without_mutation() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "rs2-gate").unwrap();
    let valid = create_test_project("rs2-gate");
    let v1 = engine.save_version(&valid, Some("v1".into()), None, None).unwrap().commit_id;
    let mut v2proj = valid.clone();
    v2proj.name = "V2".to_string();
    let _v2 = engine.save_version(&v2proj, Some("v2".into()), None, None).unwrap().commit_id;
    let invalid_id = craft_commit(&engine, &invalid_project(), vec![v1.clone()], 2, "main");
    seed_working_file(dir.path(), &v2proj);

    let branch = engine.repo.get_head_branch().unwrap();
    let head_before = head_id(&engine);
    let gen_before = generation(&engine);
    let bytes_before = working_bytes(dir.path());

    let err = engine
        .rollback_branch(&branch.id, &invalid_id)
        .expect_err("gate must reject invalid rollback target");
    assert!(
        format!("{err}").contains("NEGATIVE_CLIP_DURATION"),
        "gate error expected: {err}"
    );
    assert_eq!(head_id(&engine), head_before, "HEAD must not move");
    assert_eq!(generation(&engine), gen_before, "generation must not advance");
    assert_eq!(working_bytes(dir.path()), bytes_before, "working file untouched");
}

#[test]
fn rs2_switch_rejects_invalid_branch_head_without_mutation() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "rs2-gate").unwrap();
    let valid = create_test_project("rs2-gate");
    let v1 = engine.save_version(&valid, Some("v1".into()), None, None).unwrap().commit_id;
    let invalid_id = craft_commit(&engine, &invalid_project(), vec![v1.clone()], 2, "main");
    seed_working_file(dir.path(), &valid);
    let bad_branch = engine
        .create_branch("invalid-line", Some(invalid_id), None)
        .expect("create branch at crafted commit");

    let main_before = engine.repo.get_head_branch().unwrap();
    let gen_before = generation(&engine);
    let bytes_before = working_bytes(dir.path());

    let err = engine
        .switch_branch(&bad_branch.id)
        .expect_err("gate must reject switch to invalid head");
    assert!(
        format!("{err}").contains("NEGATIVE_CLIP_DURATION"),
        "gate error expected: {err}"
    );
    let main_after = engine.repo.get_head_branch().unwrap();
    assert_eq!(main_after.id, main_before.id, "active branch must not move");
    assert_eq!(main_after.head_commit_id, main_before.head_commit_id);
    assert_eq!(generation(&engine), gen_before, "generation must not advance");
    assert_eq!(working_bytes(dir.path()), bytes_before, "working file untouched");
}

#[test]
fn rs2_resolve_rejects_invalid_resolved_project_and_stays_blocking() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "rs2-gate").unwrap();
    let valid = create_test_project("rs2-gate");
    let _v1 = engine.save_version(&valid, Some("v1".into()), None, None).unwrap();
    seed_working_file(dir.path(), &valid);

    // Force a blocking Conflict (drift recipe from e2e lifecycle test).
    let _tx = TransactionManager::begin(
        &engine.repo,
        TransactionType::SaveVersion,
        json!({"test": "rs2-resolve"}),
        None,
    )
    .unwrap();
    let mut m = RefsManifest::load(&engine.repo.root).unwrap();
    m.generation += 1;
    m.save(&engine.repo.root, None).unwrap();
    TransactionManager::recover_interrupted_transactions(&engine.repo).unwrap();
    let blocking = engine.list_blocking_transactions().unwrap();
    assert_eq!(blocking.len(), 1);
    let txn_id = blocking[0].txn_id.clone();

    let bytes_before = working_bytes(dir.path());
    let err = engine
        .resolve_conflict(&txn_id, &invalid_project())
        .expect_err("gate must reject invalid resolution");
    let msg = format!("{err}");
    assert!(msg.contains("Invalid resolution"), "resolution context expected: {msg}");
    assert!(msg.contains("NEGATIVE_CLIP_DURATION"), "gate error expected: {msg}");

    let still = engine.list_blocking_transactions().unwrap();
    assert!(
        still.iter().any(|b| b.txn_id == txn_id),
        "transaction must remain blocking after a rejected resolution"
    );
    assert_eq!(working_bytes(dir.path()), bytes_before, "working file untouched");
}

#[test]
fn rs2_valid_legacy_snapshots_still_restore_and_switch() {
    // Requirement: valid legacy snapshots remain accepted where they
    // satisfy current publication rules.
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "rs2-gate").unwrap();
    let v1proj = create_test_project("rs2-gate");
    let v1 = engine.save_version(&v1proj, Some("v1".into()), None, None).unwrap().commit_id;
    let mut v2proj = v1proj.clone();
    v2proj.name = "V2".to_string();
    let _v2 = engine.save_version(&v2proj, Some("v2".into()), None, None).unwrap().commit_id;
    seed_working_file(dir.path(), &v2proj);

    // Switch first (working file still equals HEAD v2, so the switch
    // dirty-guard passes), then in-place restore on the new line.
    let branch = engine.create_branch("legacy-line", Some(v1.clone()), None).unwrap();
    let switched = engine.switch_branch(&branch.id).expect("valid legacy switch passes gate");
    assert_eq!(switched.expect("project").name, v1proj.name);

    let restored = engine.restore_version(&v1, false).expect("valid legacy restore passes gate");
    assert_eq!(restored.name, v1proj.name);
    assert_eq!(working_bytes(dir.path()).is_empty(), false);
}
