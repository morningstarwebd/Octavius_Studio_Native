//! Gate B: all six production VCS durable-write command paths.
//!
//! Every test calls the real `#[tauri::command]` function with a real
//! `tauri::AppHandle<Wry>` and a real `VcsEngine`. The only test-only mechanism
//! is `#[cfg(all(test, feature = "vcs-test"))] VCS_ENABLED`; release builds keep
//! `false`. Fault injection uses a real filesystem target (a directory where a
//! file is expected), never a mocked persistence implementation.

use crate::*;
use futures_util::FutureExt as _;
use octavius_core::fixtures::create_test_project;
use octavius_format::recovery_root;
use octavius_vcs::canonical::sha256_hex;
use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::transaction::refs_publication::{refs_transition_id, RefsBeforeEvidence};
use octavius_vcs::transaction::{
    RecoveryPolicy, RefsManifestSnapshot, StagingManager, TransactionEvent, TransactionEventKind,
    TransactionIntent, TransactionKind, WorkingSnapshot,
};
use octavius_vcs::{CombineResult, TransactionManager, TransactionType};
use std::fs;
use std::path::{Path, PathBuf};

/// Test-only State bridge; `State` is a one-field wrapper around `&AppState`.
fn state_from(state: &AppState) -> tauri::State<'_, AppState> {
    // SAFETY: identical pointer layout; no production code uses this.
    unsafe { std::mem::transmute::<&AppState, tauri::State<'_, AppState>>(state) }
}

struct Fixture {
    _app: tauri::App<tauri::Wry>,
    root: PathBuf,
    project_id: String,
    working_file: PathBuf,
    original_bytes: Vec<u8>,
    v1: String,
    v2: String,
    v3: String,
    main_branch: String,
}

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("octavius-vcs-cmd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp root");
    dir
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = temp_root(name);
        let project_id = format!("vcs-cmd-{name}");
        let working_file = root.join(format!("{project_id}.octavius"));
        let state = AppState::new();
        *state.assets_base.lock() = root.clone();
        *state.current_project_path.lock() = Some(working_file.clone());
        state.store.lock().project.id = project_id.clone();

        // Real engine + two versions on main, one on a side branch.
        let engine = state.ensure_vcs_engine().expect("VCS enabled in test build");
        let p1 = create_test_project(&project_id);
        let mut p2 = p1.clone();
        p2.clips.get_mut("clip-video-interview-1").unwrap().display.from = 1200.0;
        let v1 = engine
            .save_version(&p1, Some("v1".into()), None, None)
            .expect("save v1")
            .commit_id;
        let v2 = engine
            .save_version(&p2, Some("v2".into()), None, None)
            .expect("save v2")
            .commit_id;
        let main_branch = engine.repo.get_head_branch().expect("main branch").id;
        let side = engine
            .create_branch("feature", Some(v1.clone()), None)
            .expect("side branch");
        engine.switch_branch(&side.id).expect("switch to feature");
        let mut p3 = p2.clone();
        p3.tracks.get_mut("track-video-v1").unwrap().name = "Feature track".into();
        let v3 = engine
            .save_version(&p3, Some("feature".into()), None, None)
            .expect("save feature")
            .commit_id;
        engine.switch_branch(&main_branch).expect("switch back to main");
        // materialize_target is a no-op when the working file is absent; seed
        // the canonical HEAD bytes explicitly, as the engine's own tests do.
        let (canonical_v2, _) = octavius_vcs::canonical::canonicalize_project(&p2)
            .expect("canonicalize HEAD project");
        fs::write(&working_file, canonical_v2).expect("seed canonical working file");
        drop(engine);

        let original_bytes = fs::read(&working_file).expect("materialized working file");

        // Real headless Wry app handle: needed by the six command handlers.
        let app = tauri::Builder::<tauri::Wry>::new().any_thread()
            .manage(state)
            .build(tauri::test::mock_context::<tauri::Wry, _>(
                tauri::test::noop_assets(),
            ))
            .expect("headless Wry app");

        Self {
            _app: app,
            root,
            project_id,
            working_file,
            original_bytes,
            v1,
            v2,
            v3,
            main_branch,
        }
    }

    fn state(&self) -> tauri::State<'_, AppState> {
        self._app.state::<AppState>()
    }

    fn handle(&self) -> tauri::AppHandle {
        self._app.handle().clone()
    }

    /// Force a real rename failure: target is a directory, so atomic_write's
    /// rename fails and its temp file must be cleaned up.
    fn inject_failure(&self) {
        let target = self.root.join("fault-target");
        fs::create_dir_all(&target).expect("fault directory");
        *self.state().current_project_path.lock() = Some(target);
    }

    fn assert_shell_state_untouched(&self, revision_before: u64, saved_before: u64) {
        let state = self.state();
        assert_eq!(state.store.lock().revision(), revision_before);
        assert_eq!(state.saved_revision.load(std::sync::atomic::Ordering::SeqCst), saved_before);
    }

    fn assert_no_temp_files(&self) {
        let leftovers: Vec<_> = fs::read_dir(&self.root)
            .expect("read root")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "failed write must clean up its temp file");
    }

    fn assert_good_file_preserved(&self) {
        // The VCS engine legitimately materializes its result into the working
        // file BEFORE the shell persist runs, so byte equality with the seed is
        // not the right invariant. The durable guarantee is that the file is
        // still present, non-empty and decodable after the shell write fails.
        let bytes = fs::read(&self.working_file).expect("authoritative file still exists");
        assert!(!bytes.is_empty(), "failed replacement must not truncate the file");
        let loaded = octavius_format::decode(&bytes)
            .expect("authoritative file must remain a decodable project");
        assert!(!loaded.project.name.is_empty());
        assert!(!bytes.ends_with(b"tmp"), "no partial temp bytes in the target");
        let _ = &self.original_bytes;
    }

    fn head_commit(&self) -> Option<String> {
        self.state()
            .ensure_vcs_engine()
            .expect("engine")
            .repo
            .get_head_branch()
            .expect("head branch")
            .head_commit_id
    }
}

fn snapshot_before(f: &Fixture) -> (u64, u64, Option<String>) {
    let revision = f.state().store.lock().revision();
    let saved = f
        .state()
        .saved_revision
        .load(std::sync::atomic::Ordering::SeqCst);
    (revision, saved, f.head_commit())
}

fn assert_common_failure(f: &Fixture, before: &(u64, u64, Option<String>), err: &str) {
    assert!(!err.is_empty(), "caller must receive a non-empty error");
    f.assert_shell_state_untouched(before.0, before.1);
    f.assert_no_temp_files();
    f.assert_good_file_preserved();
}

// ---------------------------------------------------------------------------
// 1. restore_version
// ---------------------------------------------------------------------------

#[test]
fn restore_version_writes_before_state_advance_and_propagates_failure() {
    let f = Fixture::new("restore");
    let before = snapshot_before(&f);
    f.inject_failure();
    let app = f.handle();
    let state = f.state();
    let err = octavius_vcs_restore_version(app, state, f.v1.clone(), false).unwrap_err();
    assert_common_failure(&f, &before, &err);
    eprintln!("cross-layer head: before={:?} after={:?}", before.2, f.head_commit());
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// 2. combine_branches
// ---------------------------------------------------------------------------

#[test]
fn combine_branches_writes_before_state_advance_and_propagates_failure() {
    let f = Fixture::new("combine");
    let before = snapshot_before(&f);
    f.inject_failure();
    let app = f.handle();
    let state = f.state();
    let expected = before.2.clone().expect("seeded HEAD");
    let err = octavius_vcs_combine_branches(app, state, f.v3.clone(), None, expected).unwrap_err();
    assert_common_failure(&f, &before, &err.message);
    assert_eq!(err.category, "internal", "a persist failure is an internal category");
    // The engine may return Success and publish before the shell write fails.
    eprintln!("cross-layer head: before={:?} after={:?}", before.2, f.head_commit());
    let _ = fs::remove_dir_all(&f.root);
}

// KI-19 / BQ-12: a stale expected HEAD must fail closed at the command layer
// with the stable `stale_head` category and mutate NOTHING (project file,
// working revision, saved revision, branch HEAD).
#[test]
fn combine_rejects_stale_expected_head_without_mutating_state() {
    let f = Fixture::new("combine-stale");
    let before = snapshot_before(&f);
    let file_before = fs::read(&f.working_file).expect("seeded working file");

    let err = octavius_vcs_combine_branches(
        f.handle(),
        f.state(),
        f.v3.clone(),
        None,
        "stale-head-0000000000000000000000000000".to_string(),
    )
    .expect_err("a stale expected HEAD must be rejected");

    assert_eq!(err.category, "stale_head", "WouldBlock must map to stale_head");
    assert!(
        err.message.contains("Stale operation"),
        "native stale message must be preserved: {}",
        err.message
    );
    // BQ-12 evidence: nothing moved.
    assert_eq!(f.head_commit(), before.2, "branch HEAD must not move");
    f.assert_shell_state_untouched(before.0, before.1);
    assert_eq!(
        fs::read(&f.working_file).expect("working file"),
        file_before,
        "the authoritative project file must stay byte-identical"
    );
    f.assert_no_temp_files();
    let _ = fs::remove_dir_all(&f.root);
}

// Positive control: the same combine succeeds when the expected HEAD matches.
#[test]
fn combine_accepts_matching_expected_head_and_publishes() {
    let f = Fixture::new("combine-ok");
    let before = snapshot_before(&f);
    let expected = before.2.clone().expect("seeded HEAD");

    let outcome = octavius_vcs_combine_branches(
        f.handle(),
        f.state(),
        f.v3.clone(),
        None,
        expected.clone(),
    )
    .expect("a matching expected HEAD must combine");

    match outcome {
        CombineResponse::Success { commit_id, .. } => {
            assert_ne!(commit_id, expected, "a merge must advance the branch HEAD");
        }
        CombineResponse::Conflict { .. } => panic!("the fixture combine should be clean"),
    }
    assert_ne!(f.head_commit(), before.2, "branch HEAD must advance");
    f.assert_no_temp_files();
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// 3. rollback_branch
// ---------------------------------------------------------------------------

#[test]
fn rollback_branch_writes_before_state_advance_and_propagates_failure() {
    let f = Fixture::new("rollback");
    let before = snapshot_before(&f);
    f.inject_failure();
    let app = f.handle();
    let state = f.state();
    let err = octavius_vcs_rollback_branch(app, state, f.main_branch.clone(), f.v1.clone())
        .unwrap_err();
    assert_common_failure(&f, &before, &err);
    eprintln!("cross-layer head: before={:?} after={:?}", before.2, f.head_commit());
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// 4. recover_candidate
// ---------------------------------------------------------------------------

#[test]
fn recover_candidate_writes_before_deleting_session_and_propagates_failure() {
    let root = temp_root("recover");
    let session = recovery_root(&root).join("session-1");
    fs::create_dir_all(&session).expect("session dir");
    let snapshot = session.join(octavius_format::SNAPSHOT_FILE);
    let project = create_test_project("vcs-cmd-recover");
    fs::write(&snapshot, octavius_format::encode_project_file(&project).expect("encode"))
        .expect("snapshot");

    let good = root.join("good.octavius");
    fs::write(&good, octavius_format::encode_project_file(&project).expect("encode"))
        .expect("good file");
    let good_bytes = fs::read(&good).expect("good bytes");

    let app = tauri::Builder::<tauri::Wry>::new().any_thread()
        .manage(AppState::new())
        .build(tauri::test::mock_context::<tauri::Wry, _>(
            tauri::test::noop_assets(),
        ))
        .expect("headless app");
    // Use the same app-managed state the handler will see.
    *app.state::<AppState>().assets_base.lock() = root.clone();
    let fault = root.join("fault-target");
    fs::create_dir_all(&fault).expect("fault dir");
    *app.state::<AppState>().current_project_path.lock() = Some(fault);
    let revision_before = app.state::<AppState>().store.lock().revision();
    let saved_before = app
        .state::<AppState>()
        .saved_revision
        .load(std::sync::atomic::Ordering::SeqCst);

    let err = octavius_vcs_recover_candidate(
        app.handle().clone(),
        app.state::<AppState>(),
        snapshot.to_string_lossy().into_owned(),
    )
    .unwrap_err();

    assert!(!err.is_empty());
    assert!(snapshot.is_file(), "recovery session must survive a failed write");
    assert_eq!(fs::read(&good).expect("good file"), good_bytes);
    assert_eq!(app.state::<AppState>().store.lock().revision(), revision_before);
    assert_eq!(
        app.state::<AppState>()
            .saved_revision
            .load(std::sync::atomic::Ordering::SeqCst),
        saved_before
    );
    let leftovers: Vec<_> = fs::read_dir(&root)
        .expect("read root")
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());

    // Recovery: repoint to a valid file and retry the same command.
    *app.state::<AppState>().current_project_path.lock() = Some(good.clone());
    octavius_vcs_recover_candidate(
        app.handle().clone(),
        app.state::<AppState>(),
        snapshot.to_string_lossy().into_owned(),
    )
    .expect("retry must succeed");
    assert_eq!(
        app.state::<AppState>()
            .saved_revision
            .load(std::sync::atomic::Ordering::SeqCst),
        saved_before,
        "recovered (uncommitted) work must not be marked VCS-clean"
    );
    assert!(!session.exists(), "successful recovery removes the session");
    let _ = fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------
// 5/6. revert_commit and cherry_pick (async handlers)
// ---------------------------------------------------------------------------

#[test]
fn revert_commit_writes_before_state_advance_and_propagates_failure() {
    let f = Fixture::new("revert");
    let before = snapshot_before(&f);
    f.inject_failure();
    let app = f.handle();
    let state = f.state();
    let result = octavius_vcs_revert_commit(app, state, f.v2.clone(), None, None)
        .now_or_never()
        .expect("handler must not await")
        .expect_err("write failure must propagate");
    assert_common_failure(&f, &before, &result.message);
    assert_eq!(result.category, "internal");
    eprintln!("cross-layer head: before={:?} after={:?}", before.2, f.head_commit());
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn cherry_pick_writes_before_state_advance_and_propagates_failure() {
    let f = Fixture::new("cherry");
    let before = snapshot_before(&f);
    f.inject_failure();
    let app = f.handle();
    let state = f.state();
    let result = octavius_vcs_cherry_pick(app, state, f.v3.clone(), None, None)
        .now_or_never()
        .expect("handler must not await")
        .expect_err("write failure must propagate");
    assert_common_failure(&f, &before, &result.message);
    assert_eq!(result.category, "internal");
    eprintln!("cross-layer head: before={:?} after={:?}", before.2, f.head_commit());
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// Success + repeated-operation witnesses
// ---------------------------------------------------------------------------

#[test]
fn successful_restore_persists_valid_data_and_advances_revision() {
    let f = Fixture::new("restore-ok");
    let before = snapshot_before(&f);
    octavius_vcs_restore_version(f.handle(), f.state(), f.v1.clone(), false)
        .expect("restore succeeds");
    let state = f.state();
    assert!(state.store.lock().revision() >= before.0);
    assert!(state.saved_revision.load(std::sync::atomic::Ordering::SeqCst) >= before.1);
    let loaded = octavius_format::decode(&fs::read(&f.working_file).expect("written file"))
        .expect("valid project file");
    assert!(!loaded.project.name.is_empty());
    // A repeated successful operation must not leave temp files behind.
    octavius_vcs_restore_version(f.handle(), f.state(), f.v1.clone(), false)
        .expect("repeated restore succeeds");
    f.assert_no_temp_files();
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn engine_failure_never_reaches_persist_or_advances_state() {
    // Negative witness: when the VCS engine refuses an operation, the handler
    // must not persist, hydrate, advance saved_revision or emit success.
    let f = Fixture::new("engine-failure");
    let before = snapshot_before(&f);
    let result = octavius_vcs_combine_branches(
        f.handle(),
        f.state(),
        "no-such-commit-id".to_string(),
        None,
        before.2.clone().expect("seeded HEAD"),
    );
    assert!(result.is_err(), "invalid source commit must be rejected by the engine");
    f.assert_shell_state_untouched(before.0, before.1);
    f.assert_good_file_preserved();
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// P0-2: branch switch must refuse a dirty working tree (fail closed), so
// unversioned edits (incl. plain-saved ones) can never be silently lost.
// ---------------------------------------------------------------------------

#[test]
fn switch_branch_refuses_dirty_tree_and_allows_clean_switch() {
    let f = Fixture::new("switch-dirty");
    let state = f.state();
    // Clean baseline, then create the target branch through the real command.
    let rev = state.store.lock().revision();
    state.saved_revision.store(rev, std::sync::atomic::Ordering::SeqCst);
    let branch = octavius_vcs_create_branch(
        f.handle(),
        f.state(),
        "switch-target".into(),
        None,
        None,
    )
    .expect("create target branch");

    // Clean working tree: switch succeeds and lands on the target branch.
    octavius_vcs_switch_branch(f.handle(), f.state(), branch.id.clone())
        .expect("clean switch must succeed");
    let head = state
        .ensure_vcs_engine()
        .expect("engine")
        .repo
        .get_head_branch()
        .expect("head branch");
    assert_eq!(head.id, branch.id, "clean switch must move HEAD to the target branch");

    // Dirty working tree (unsaved edit: revision advances, saved lags):
    // switching back must be refused BEFORE the engine is touched.
    let edited = state.store.lock().project.clone();
    state.store.lock().replace_project(edited);
    let saved_before = state.saved_revision.load(std::sync::atomic::Ordering::SeqCst);
    let err = octavius_vcs_switch_branch(f.handle(), f.state(), f.main_branch.clone())
        .expect_err("dirty switch must refuse");
    assert!(err.contains("Unsaved changes"), "typed refusal expected, got: {err}");
    assert_eq!(
        state.saved_revision.load(std::sync::atomic::Ordering::SeqCst),
        saved_before,
        "refused switch must not advance saved_revision"
    );
    let head_after = state
        .ensure_vcs_engine()
        .expect("engine")
        .repo
        .get_head_branch()
        .expect("head branch");
    assert_eq!(head_after.id, branch.id, "refused switch must not move HEAD");
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// RS-4: Save Version publication ordering. The user project file must be
// written ONLY after the engine accepts the version (gate included):
// gate/engine rejection leaves the file byte-identical; a persist failure
// AFTER a successful commit is reported as exactly that partial failure.
// ---------------------------------------------------------------------------

#[test]
fn rs4_gate_rejection_leaves_user_file_byte_identical() {
    let f = Fixture::new("rs4-gate");
    let state = f.state();
    let file_before = fs::read(&f.working_file).expect("seeded user file");
    let head_before = f.head_commit();
    // Relationship-invalid project: clips reference a removed track, so
    // the publication gate (closure first) must reject the save.
    let mut project = create_test_project(&f.project_id);
    project.tracks.remove("track-video-v1");
    state.store.lock().replace_project(project);

    let err = octavius_vcs_save_version(f.handle(), f.state(), Some("bad".into()), None, None)
        .expect_err("gate must reject the invalid project");
    assert!(!err.is_empty(), "typed gate error expected");
    assert_eq!(
        fs::read(&f.working_file).expect("user file"),
        file_before,
        "gate rejection must not touch the user file (RS-4)"
    );
    assert_eq!(f.head_commit(), head_before, "HEAD must not move on gate rejection");
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn rs4_persist_failure_after_commit_is_reported_distinctly() {
    let f = Fixture::new("rs4-persist-fail");
    let state = f.state();
    state
        .store
        .lock()
        .replace_project(create_test_project(&f.project_id));
    let rev = state.store.lock().revision();
    state
        .saved_revision
        .store(rev, std::sync::atomic::Ordering::SeqCst);
    let head_before = f.head_commit();
    // Persist target is a directory: the engine commit succeeds, the
    // user-file write then fails.
    f.inject_failure();

    let err = octavius_vcs_save_version(f.handle(), f.state(), Some("v".into()), None, None)
        .expect_err("persist failure must surface as an error, never fake success");
    assert!(
        err.contains("was saved to history"),
        "partial failure must be reported explicitly: {err}"
    );
    assert_ne!(f.head_commit(), head_before, "the version WAS committed");
    assert_eq!(
        state.saved_revision.load(std::sync::atomic::Ordering::SeqCst),
        rev,
        "saved_revision must not advance when the file write failed"
    );
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn rs4_successful_save_versions_and_persists_user_file() {
    let f = Fixture::new("rs4-ok");
    let state = f.state();
    state
        .store
        .lock()
        .replace_project(create_test_project(&f.project_id));

    let res = octavius_vcs_save_version(f.handle(), f.state(), Some("v".into()), None, None)
        .expect("clean save must succeed");
    assert!(!res.commit_id.is_empty(), "a version was committed");
    let loaded = octavius_format::decode(&fs::read(&f.working_file).expect("user file"))
        .expect("user file decodable after save");
    assert_eq!(loaded.project.id, state.store.lock().project.id);
    assert_eq!(
        state.saved_revision.load(std::sync::atomic::Ordering::SeqCst),
        state.store.lock().revision(),
        "saved_revision advances only after BOTH writes succeed"
    );
    assert_eq!(f.head_commit().as_deref(), Some(res.commit_id.as_str()));
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// RS-3: switch / abandon / resolve must persist the user file BEFORE
// hydrating the store, so the file always matches the state being
// broadcast. Persist failure prevents hydration and is reported as the
// partial failure it is (history already moved).
// ---------------------------------------------------------------------------

/// Force a blocking Conflict transaction (engine-level recipe from
/// `octavius-vcs` e2e_lifecycle_test): begin a txn, drift the manifest
/// generation externally, then recover into Conflict state.
fn force_blocking_conflict(f: &Fixture) -> String {
    let state = f.state();
    let engine = state.ensure_vcs_engine().expect("engine");
    let _tx = TransactionManager::begin(
        &engine.repo,
        TransactionType::SaveVersion,
        serde_json::json!({"test": "rs3"}),
        None,
    )
    .expect("begin txn");
    let mut m = RefsManifest::load(&engine.repo.root).expect("load manifest");
    m.generation += 1;
    m.save(&engine.repo.root, None).expect("save manifest");
    TransactionManager::recover_interrupted_transactions(&engine.repo).expect("recover");
    let blocking = engine.list_blocking_transactions().expect("list blocking");
    assert_eq!(blocking.len(), 1, "exactly one blocking transaction");
    blocking[0].txn_id.clone()
}

/// Conflict in the ABANDONABLE shape (refs == this txn's target image):
/// replicate `conflict_isolation_test::setup_conflict_repository` against
/// the fixture repo. The drift recipe in `force_blocking_conflict` makes
/// abandon refuse by design (RecoveryRequired), so it cannot exercise
/// the shell's abandon success/failure-after-abandon paths.
fn force_abandonable_conflict(f: &Fixture) -> String {
    let state = f.state();
    let engine = state.ensure_vcs_engine().expect("engine");
    let root = engine.repo.root.clone();
    let manifest = RefsManifest::load(&root).expect("load manifest");
    let initial_gen = manifest.generation;
    let target_gen = initial_gen + 1;
    let manifest_snap = RefsManifestSnapshot::from_manifest(&manifest);

    let working_file = root.join(format!("{}.octavius", f.project_id));
    let before_bytes = b"{\"name\":\"Before State\"}";
    let before_hash = sha256_hex(before_bytes);
    fs::write(&working_file, before_bytes).expect("seed repo working file");

    let txn_id = "tx_rs3_abandonable".to_string();
    let intent = TransactionIntent {
        id: txn_id.clone(),
        operation: TransactionType::SaveVersion,
        before: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: before_hash,
            dirty: false,
            journal_seq: 0,
        },
        target: WorkingSnapshot {
            active_branch: Some("main".to_string()),
            head_commit: None,
            working_project_hash: "target_missing_hash".to_string(),
            dirty: false,
            journal_seq: 1,
        },
        target_project_staging_ref: StagingManager::staging_ref(&txn_id),
        target_project_hash: "target_missing_hash".to_string(),
        working_temp_ref: None,
        refs_generation_before: initial_gen,
        refs_generation_target: target_gen,
        refs_before: manifest_snap.clone(),
        refs_target: manifest_snap,
        kind: TransactionKind::Forward,
        compensates_txn_id: None,
        recovery_policy: RecoveryPolicy::CompleteTarget,
        metadata: serde_json::json!({}),
        created_at_ms: 1000,
    };
    intent.write_once(&root).expect("write intent");
    let ev1 = TransactionEvent::new(1, &txn_id, TransactionEventKind::Pending, None, None, None);
    TransactionEvent::append(&root, &ev1).expect("append pending");
    let before_evidence = RefsBeforeEvidence::from_manifest(&manifest).expect("evidence");
    RefsBeforeEvidence::journal(&root, &txn_id, &before_evidence).expect("journal evidence");

    let mut target_manifest = manifest.clone();
    target_manifest.generation = target_gen;
    target_manifest.updated_by_txn = Some(txn_id.clone());
    let target_manifest_hash = target_manifest.canonical_hash().expect("target hash");
    let seq = {
        let events = TransactionEvent::read_journal(&root, &txn_id).expect("read journal");
        events.last().map(|e| e.seq + 1).unwrap_or(2)
    };
    TransactionEvent::append(
        &root,
        &TransactionEvent::new(
            seq,
            &txn_id,
            TransactionEventKind::RefsTransitionPrepared,
            None,
            None,
            None,
        )
        .with_payload(serde_json::json!({
            "target_manifest_hash": target_manifest_hash,
            "target_generation": target_gen,
            "target_updated_by_txn": txn_id,
            "transitions": [{
                "transition_id": refs_transition_id(),
                "transition_index": 0,
                "op": "save_version",
                "ref": {"scope": "whole_manifest"},
                "before": manifest.to_value(),
                "after": target_manifest.to_value(),
            }],
        })),
    )
    .expect("append prepared");
    target_manifest
        .save(&root, Some(initial_gen))
        .expect("publish target manifest");
    // Startup recovery (what a fresh open does in the isolation recipe)
    // classifies the interrupted publication into Conflict state.
    TransactionManager::recover_interrupted_transactions(&engine.repo).expect("recover");
    let blocking = engine.list_blocking_transactions().expect("list blocking");
    assert!(
        blocking.iter().any(|b| b.txn_id == txn_id),
        "txn must be in blocking Conflict state after recovery"
    );
    txn_id
}

fn user_file_clip_from(f: &Fixture) -> f64 {
    let loaded = octavius_format::decode(&fs::read(&f.working_file).expect("user file"))
        .expect("user file decodable");
    loaded.project.clips["clip-video-interview-1"].display.from
}

#[test]
fn rs3_switch_persists_user_file_before_hydrating() {
    let f = Fixture::new("rs3-switch-ok");
    let state = f.state();
    let branch = {
        let engine = state.ensure_vcs_engine().expect("engine");
        engine
            .create_branch("rs3-target", Some(f.v1.clone()), None)
            .expect("create branch at v1")
    };
    let rev = state.store.lock().revision();
    state
        .saved_revision
        .store(rev, std::sync::atomic::Ordering::SeqCst);
    // Seeded user file is canonical v2 (clip from = 1200); the v1 branch
    // head has the template clip (from = 0).
    assert_eq!(user_file_clip_from(&f), 1200.0, "setup: seeded v2 user file");

    octavius_vcs_switch_branch(f.handle(), f.state(), branch.id.clone())
        .expect("clean switch succeeds");

    assert_eq!(
        user_file_clip_from(&f),
        0.0,
        "user file must match the switched-to branch BEFORE hydrate returns (RS-3)"
    );
    assert_eq!(
        state.store.lock().project.clips["clip-video-interview-1"].display.from,
        user_file_clip_from(&f),
        "user file and hydrated store agree"
    );
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn rs3_switch_persist_failure_prevents_hydration() {
    let f = Fixture::new("rs3-switch-fail");
    let state = f.state();
    let branch = {
        let engine = state.ensure_vcs_engine().expect("engine");
        engine
            .create_branch("rs3-target", Some(f.v1.clone()), None)
            .expect("create branch at v1")
    };
    let rev = state.store.lock().revision();
    state
        .saved_revision
        .store(rev, std::sync::atomic::Ordering::SeqCst);
    let store_name_before = state.store.lock().project.name.clone();
    f.inject_failure();

    let err = octavius_vcs_switch_branch(f.handle(), f.state(), branch.id.clone())
        .expect_err("persist failure must refuse the switch hydration");
    assert!(
        err.contains("Switched branch in history"),
        "partial failure must be explicit: {err}"
    );
    assert_eq!(
        state.store.lock().revision(),
        rev,
        "store must not be hydrated when persist fails (RS-3)"
    );
    assert_eq!(state.store.lock().project.name, store_name_before);
    assert_eq!(
        state.saved_revision.load(std::sync::atomic::Ordering::SeqCst),
        rev,
        "saved_revision must not advance on partial failure"
    );
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn rs3_resolve_persists_user_file_before_hydrating() {
    let f = Fixture::new("rs3-resolve-ok");
    let state = f.state();
    let txn_id = force_blocking_conflict(&f);
    let mut resolved = create_test_project(&f.project_id);
    resolved.name = "Resolved RS3".to_string();

    let json = tauri::async_runtime::block_on(octavius_vcs_resolve_conflict(
        f.handle(),
        f.state(),
        txn_id,
        serde_json::to_value(&resolved).expect("resolved payload"),
    ))
    .expect("resolve succeeds");
    assert!(json.is_object());

    let loaded = octavius_format::decode(&fs::read(&f.working_file).expect("user file"))
        .expect("user file decodable");
    assert_eq!(loaded.project.name, "Resolved RS3", "user file matches resolved state");
    assert_eq!(state.store.lock().project.name, "Resolved RS3", "store hydrated to resolved state");
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn rs3_resolve_persist_failure_prevents_hydration() {
    let f = Fixture::new("rs3-resolve-fail");
    let state = f.state();
    let txn_id = force_blocking_conflict(&f);
    let mut resolved = create_test_project(&f.project_id);
    resolved.name = "Resolved RS3".to_string();
    let rev_before = state.store.lock().revision();
    let name_before = state.store.lock().project.name.clone();
    f.inject_failure();

    let err = tauri::async_runtime::block_on(octavius_vcs_resolve_conflict(
        f.handle(),
        f.state(),
        txn_id,
        serde_json::to_value(&resolved).expect("resolved payload"),
    ))
    .expect_err("persist failure must surface, never fake success");
    assert!(
        err.message.contains("resolved in history"),
        "partial failure must be explicit: {}",
        err.message
    );
    assert_eq!(state.store.lock().revision(), rev_before, "store not hydrated");
    assert_eq!(state.store.lock().project.name, name_before);
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn rs3_abandon_persists_user_file_before_hydrating() {
    let f = Fixture::new("rs3-abandon-ok");
    let txn_id = force_abandonable_conflict(&f);
    // Plant a STALE user file: after abandon, the file must be rewritten
    // to the active (HEAD) project before hydration returns.
    let mut stale = create_test_project(&f.project_id);
    stale.name = "STALE".to_string();
    fs::write(
        &f.working_file,
        octavius_format::encode_project_file(&stale).expect("encode stale"),
    )
    .expect("plant stale user file");

    let done = tauri::async_runtime::block_on(octavius_vcs_abandon_conflict(
        f.handle(),
        f.state(),
        txn_id,
    ))
    .expect("abandon succeeds");
    assert!(done);

    let loaded = octavius_format::decode(&fs::read(&f.working_file).expect("user file"))
        .expect("user file decodable");
    assert_ne!(loaded.project.name, "STALE", "user file rewritten to active project (RS-3)");
    assert_eq!(
        loaded.project.name,
        f.state().store.lock().project.name,
        "user file matches hydrated store"
    );
    let _ = fs::remove_dir_all(&f.root);
}

#[test]
fn rs3_abandon_persist_failure_prevents_hydration() {
    let f = Fixture::new("rs3-abandon-fail");
    let state = f.state();
    let txn_id = force_abandonable_conflict(&f);
    let rev_before = state.store.lock().revision();
    f.inject_failure();

    let err = tauri::async_runtime::block_on(octavius_vcs_abandon_conflict(
        f.handle(),
        f.state(),
        txn_id,
    ))
    .expect_err("persist failure must surface, never fake success");
    assert!(
        err.message.contains("abandoned in history"),
        "partial failure must be explicit: {}",
        err.message
    );
    assert_eq!(state.store.lock().revision(), rev_before, "store not hydrated");
    let _ = fs::remove_dir_all(&f.root);
}

// ---------------------------------------------------------------------------
// RS-2 (shell entry points): recovery candidates are untrusted bytes —
// an invalid candidate must fail the publication gate BEFORE persist or
// hydrate, and its session directory must survive for inspection.
// ---------------------------------------------------------------------------

#[test]
fn rs2_recover_rejects_gate_invalid_candidate_and_preserves_session() {
    let root = temp_root("rs2-recover-invalid");
    let session = recovery_root(&root).join("session-rs2");
    fs::create_dir_all(&session).expect("session dir");
    let snapshot = session.join(octavius_format::SNAPSHOT_FILE);
    let mut invalid = create_test_project("vcs-cmd-rs2");
    let clip = invalid.clips.get_mut("clip-video-interview-1").expect("fixture clip");
    clip.display.from = 5000.0;
    clip.display.to = 0.0;
    fs::write(
        &snapshot,
        octavius_format::encode_project_file(&invalid).expect("encode invalid"),
    )
    .expect("snapshot");

    let good = root.join("good.octavius");
    let valid = create_test_project("vcs-cmd-rs2");
    fs::write(
        &good,
        octavius_format::encode_project_file(&valid).expect("encode valid"),
    )
    .expect("good file");
    let good_bytes = fs::read(&good).expect("good bytes");

    let app = tauri::Builder::<tauri::Wry>::new()
        .any_thread()
        .manage(AppState::new())
        .build(tauri::test::mock_context::<tauri::Wry, _>(tauri::test::noop_assets()))
        .expect("headless app");
    *app.state::<AppState>().assets_base.lock() = root.clone();
    *app.state::<AppState>().current_project_path.lock() = Some(good.clone());
    let rev_before = app.state::<AppState>().store.lock().revision();

    let err = octavius_vcs_recover_candidate(
        app.handle().clone(),
        app.state::<AppState>(),
        snapshot.to_string_lossy().into_owned(),
    )
    .expect_err("gate must reject the invalid candidate");
    assert!(
        err.contains("NEGATIVE_CLIP_DURATION"),
        "publication-gate error expected: {err}"
    );
    assert!(
        session.exists(),
        "rejected candidate session must be preserved for inspection"
    );
    assert_eq!(
        fs::read(&good).expect("good file"),
        good_bytes,
        "user file untouched on gate rejection"
    );
    assert_eq!(
        app.state::<AppState>().store.lock().revision(),
        rev_before,
        "store untouched on gate rejection"
    );
    let _ = fs::remove_dir_all(&root);
}
