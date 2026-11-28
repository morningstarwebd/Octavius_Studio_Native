//! P0-4: controlled filesystem write failures on the single durable-write path
//! used by all six VCS publication commands.
//!
//! The commands themselves require a VCS engine (compile-time disabled in this
//! build), so these tests exercise the exact helper every one of them calls
//! BEFORE hydrating the store, advancing `saved_revision` or emitting success.

use std::fs;
use std::path::PathBuf;

use crate::commands::vcs::persist_project_file;
use crate::AppState;

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("octavius-vcs-write-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp root");
    dir
}

fn state_with_target(target: PathBuf) -> AppState {
    let app = AppState::new();
    *app.current_project_path.lock() = Some(target);
    app
}

#[test]
fn successful_persist_writes_a_readable_project_file() {
    let root = temp_root("success");
    let path = root.join("project.octavius");
    let state = state_with_target(path.clone());
    let project = octavius_core::model::create_empty_project("durable-write-test");

    persist_project_file(&state, &project).expect("write should succeed");
    let bytes = fs::read(&path).expect("file exists");
    let loaded = octavius_format::decode(&bytes).expect("valid project file");
    assert_eq!(loaded.project.name, "durable-write-test");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failed_write_returns_a_caller_visible_error_without_touching_state() {
    let root = temp_root("failure");
    let directory_target = root.join("not-a-file");
    fs::create_dir_all(&directory_target).expect("directory target");
    let state = state_with_target(directory_target);

    let revision_before = state.store.lock().revision();
    let saved_before = state.saved_revision.load(std::sync::atomic::Ordering::SeqCst);
    let project = octavius_core::model::create_empty_project("must-not-persist");

    let err = persist_project_file(&state, &project).expect_err("directory target must fail");
    assert!(!err.is_empty(), "caller must receive a non-empty error");

    assert_eq!(state.store.lock().revision(), revision_before);
    assert_eq!(state.saved_revision.load(std::sync::atomic::Ordering::SeqCst), saved_before);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failed_write_preserves_existing_valid_data() {
    let root = temp_root("preserve");
    let good = root.join("good.octavius");
    let original = octavius_core::model::create_empty_project("original-data");
    let original_bytes = octavius_format::encode_project_file(&original).expect("encode");
    fs::write(&good, &original_bytes).expect("seed valid file");

    // A directory target forces failure while the valid file stays untouched.
    let bad = root.join("bad-target");
    fs::create_dir_all(&bad).expect("bad target");
    let state = state_with_target(bad);
    let replacement = octavius_core::model::create_empty_project("replacement-data");

    assert!(persist_project_file(&state, &replacement).is_err());
    assert_eq!(fs::read(&good).expect("valid file still readable"), original_bytes);
    let loaded = octavius_format::decode(&fs::read(&good).unwrap()).expect("still valid");
    assert_eq!(loaded.project.name, "original-data");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failed_write_leaves_no_partial_temp_file_and_recovers_on_next_success() {
    let root = temp_root("recovery");
    let bad = root.join("bad-target");
    fs::create_dir_all(&bad).expect("bad target");
    let state = state_with_target(bad.clone());
    let project = octavius_core::model::create_empty_project("recovery-test");
    assert!(persist_project_file(&state, &project).is_err());

    // The temp file is named `.bad-target.<pid>-<n>.tmp`, NOT "octavius...".
    // Filtering on "octavius" was a false negative; match the actual suffix.
    let leftover: Vec<_> = fs::read_dir(&root)
        .expect("read root")
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftover.is_empty(), "failed write must not leave a temp artifact");

    *state.current_project_path.lock() = Some(root.join("recovered.octavius"));
    persist_project_file(&state, &project).expect("subsequent write must succeed");
    let loaded = octavius_format::decode(&fs::read(root.join("recovered.octavius")).unwrap())
        .expect("recovered file valid");
    assert_eq!(loaded.project.name, "recovery-test");

    let _ = fs::remove_dir_all(&root);
}
