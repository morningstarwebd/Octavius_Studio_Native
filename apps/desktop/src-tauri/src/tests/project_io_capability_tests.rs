//! P0-7: the project save command handler accepts only a dialog capability,
//! never a renderer-supplied path. These invoke the real `#[tauri::command]`
//! function with a genuine `tauri::State` (built via the same test-only bridge
//! used by the recovery handler tests).

use std::fs;
use std::path::PathBuf;

use crate::commands::project::octavius_project_save;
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
