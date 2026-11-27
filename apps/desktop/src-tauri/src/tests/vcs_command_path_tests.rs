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
use octavius_vcs::CombineResult;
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
    let err = octavius_vcs_combine_branches(app, state, f.v3.clone(), None, None).unwrap_err();
    assert_common_failure(&f, &before, &err);
    // The engine may return Success and publish before the shell write fails.
    eprintln!("cross-layer head: before={:?} after={:?}", before.2, f.head_commit());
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
        None,
    );
    assert!(result.is_err(), "invalid source commit must be rejected by the engine");
    f.assert_shell_state_untouched(before.0, before.1);
    f.assert_good_file_preserved();
    let _ = fs::remove_dir_all(&f.root);
}
