//! P0-7: the project save command handler accepts only a dialog capability,
//! never a renderer-supplied path. These invoke the real `#[tauri::command]`
//! function with a genuine `tauri::State` (built via the same test-only bridge
//! used by the recovery handler tests).

use std::fs;
use std::path::PathBuf;

use tauri::Manager as _;

use crate::commands::project::{
    octavius_project_load, octavius_project_save, octavius_project_save_current,
};
use crate::state::{ProjectIoCapabilities, ProjectIoOperation};
use crate::AppState;

/// Test-only bridge to `tauri::State` without tauri's `test` feature (a
/// dependency change). `State` is a one-field wrapper around `&AppState`.
fn state_from(state: &AppState) -> tauri::State<'_, AppState> {
    // SAFETY: single-field tuple struct around &T; identical pointer layout.
    unsafe { std::mem::transmute::<&AppState, tauri::State<'_, AppState>>(state) }
}

fn tmp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("octavius-project-io-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp root");
    dir
}

fn issue(app: &AppState, path: PathBuf, operation: ProjectIoOperation) -> String {
    app.project_io_caps.lock().issue(path, operation).token
}

#[test]
fn path_shaped_input_is_rejected_and_creates_nothing() {
    let root = tmp_root("path-input");
    let app = AppState::new();
    let victim = root.join("victim.octavius");
    let result = tauri::async_runtime::block_on(octavius_project_save(
        state_from(&app),
        victim.to_string_lossy().into_owned(),
    ));
    assert!(result.is_err(), "a path must never be accepted as a token");
    assert!(!victim.exists(), "no file may be written to the path string");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn wrong_operation_token_is_rejected_by_the_save_handler() {
    let root = tmp_root("wrong-op");
    let app = AppState::new();
    let target = root.join("target.octavius");
    let token = issue(&app, target.clone(), ProjectIoOperation::Load);
    let err = tauri::async_runtime::block_on(octavius_project_save(state_from(&app), token)).unwrap_err();
    assert!(err.contains("presented for save"), "{err}");
    assert!(!target.exists(), "wrong-operation use must not write");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn valid_token_writes_only_its_dialog_selected_path_and_is_single_use() {
    let root = tmp_root("valid");
    let app = AppState::new();
    let selected = root.join("selected.octavius");
    let alternative = root.join("alternative.octavius");
    let token = issue(&app, selected.clone(), ProjectIoOperation::Save);

    let saved = tauri::async_runtime::block_on(octavius_project_save(state_from(&app), token.clone()))
        .expect("dialog-issued capability must work");
    assert_eq!(saved.path, selected.to_string_lossy());
    assert!(selected.is_file(), "the dialog-selected path receives the write");
    assert!(!alternative.exists(), "no other path may be written");

    let reused = tauri::async_runtime::block_on(octavius_project_save(state_from(&app), token)).unwrap_err();
    assert!(reused.contains("already-used"), "{reused}");
    let _ = fs::remove_dir_all(&root);
}

/// P0-2 regression: a plain file save must write the user file WITHOUT
/// advancing `saved_revision`. `saved_revision` is the VCS-clean claim
/// (`is_dirty = current_revision != saved_revision`); advancing it on a
/// plain save lets a branch switch silently discard unversioned edits.
#[test]
fn plain_file_save_writes_without_claiming_vcs_clean() {
    let root = tmp_root("plain-save-dirty");
    let app = AppState::new();
    // Clean baseline, then simulate an unsaved edit (revision advances,
    // saved_revision stays behind).
    let rev_clean = app.store.lock().revision();
    app.saved_revision.store(rev_clean, std::sync::atomic::Ordering::SeqCst);
    let edited = app.store.lock().project.clone();
    app.store.lock().replace_project(edited);
    let dirty_saved = app.saved_revision.load(std::sync::atomic::Ordering::SeqCst);
    assert_ne!(app.store.lock().revision(), dirty_saved, "fixture must start dirty");

    let target = root.join("plain.octavius");
    *app.current_project_path.lock() = Some(target.clone());
    let saved = tauri::async_runtime::block_on(octavius_project_save_current(state_from(&app)))
        .expect("plain save must succeed")
        .expect("a current path yields ProjectIo");
    assert_eq!(saved.path, target.to_string_lossy());
    assert!(target.is_file(), "plain save still writes the user file");
    assert_eq!(
        app.saved_revision.load(std::sync::atomic::Ordering::SeqCst),
        dirty_saved,
        "plain save must not advance saved_revision (the VCS-clean claim)"
    );
    let _ = fs::remove_dir_all(&root);
}

/// RS-2: File Open is a load path into live state — a gate-invalid
/// project file must be refused before the store is touched, while a
/// valid legacy project loads exactly as before.
fn headless_app() -> tauri::App<tauri::Wry> {
    tauri::Builder::<tauri::Wry>::new()
        .any_thread()
        .manage(AppState::new())
        .build(tauri::test::mock_context::<tauri::Wry, _>(
            tauri::test::noop_assets(),
        ))
        .expect("headless app")
}

#[test]
fn rs2_load_rejects_gate_invalid_project_without_touching_store() {
    let root = tmp_root("rs2-load-invalid");
    let app = headless_app();
    let state = app.state::<AppState>();
    let mut invalid = octavius_core::fixtures::create_test_project("rs2-load");
    let clip = invalid
        .clips
        .get_mut("clip-video-interview-1")
        .expect("fixture clip");
    clip.display.from = 5000.0;
    clip.display.to = 0.0;
    let file = root.join("invalid.octavius");
    fs::write(
        &file,
        octavius_format::encode_project_file(&invalid).expect("encode invalid"),
    )
    .expect("write invalid file");

    let rev_before = state.store.lock().revision();
    let name_before = state.store.lock().project.name.clone();
    let token = issue(state.inner(), file, ProjectIoOperation::Load);
    let err = octavius_project_load(app.handle().clone(), app.state::<AppState>(), token)
        .expect_err("gate must reject the invalid project file");
    assert!(err.contains("NEGATIVE_CLIP_DURATION"), "gate error expected: {err}");
    assert_eq!(state.store.lock().revision(), rev_before, "store revision untouched");
    assert_eq!(state.store.lock().project.name, name_before, "store project untouched");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rs2_load_accepts_valid_legacy_project() {
    let root = tmp_root("rs2-load-ok");
    let app = headless_app();
    let state = app.state::<AppState>();
    let valid = octavius_core::fixtures::create_test_project("rs2-load-ok");
    let file = root.join("valid.octavius");
    fs::write(
        &file,
        octavius_format::encode_project_file(&valid).expect("encode valid"),
    )
    .expect("write valid file");

    let token = issue(state.inner(), file, ProjectIoOperation::Load);
    let loaded = octavius_project_load(app.handle().clone(), app.state::<AppState>(), token)
        .expect("valid legacy project must load");
    assert!(loaded.is_object());
    assert_eq!(state.store.lock().project.id, valid.id, "store holds the loaded project");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn project_name_survives_save_as_load_rename_and_repeat_save() {
    let root = tmp_root("project-name-roundtrip");
    let app = headless_app();
    let state = app.state::<AppState>();
    let file = root.join("named-project.octavius");

    let mut project = state.store.lock().project.clone();
    project.name = "First Cut".into();
    state.store.lock().replace_project(project);
    let save_token = issue(state.inner(), file.clone(), ProjectIoOperation::Save);
    tauri::async_runtime::block_on(octavius_project_save(app.state::<AppState>(), save_token))
        .expect("Save As must write the named native project");

    let mut other = state.store.lock().project.clone();
    other.name = "Temporary".into();
    state.store.lock().replace_project(other);
    let load_token = issue(state.inner(), file.clone(), ProjectIoOperation::Load);
    octavius_project_load(app.handle().clone(), app.state::<AppState>(), load_token)
        .expect("reopen saved project");
    assert_eq!(state.store.lock().project.name, "First Cut");

    let mut renamed = state.store.lock().project.clone();
    renamed.name = "Second Cut".into();
    state.store.lock().replace_project(renamed);
    tauri::async_runtime::block_on(octavius_project_save_current(app.state::<AppState>()))
        .expect("repeat save after rename")
        .expect("loaded project has a current path");

    let mut other = state.store.lock().project.clone();
    other.name = "Temporary Again".into();
    state.store.lock().replace_project(other);
    let load_token = issue(state.inner(), file, ProjectIoOperation::Load);
    octavius_project_load(app.handle().clone(), app.state::<AppState>(), load_token)
        .expect("reopen renamed project");
    assert_eq!(state.store.lock().project.name, "Second Cut");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn capability_token_contains_no_path_material() {
    let mut caps = ProjectIoCapabilities::new();
    let response = caps.issue(
        PathBuf::from("C:\\users\\private\\secret.octavius"),
        ProjectIoOperation::Save,
    );
    assert!(!response.token.contains("private"), "token must be opaque");
    assert!(!response.token.contains("secret"), "token must be opaque");
    assert_eq!(response.display, "secret.octavius");
}
