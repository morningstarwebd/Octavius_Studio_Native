//! Gate A: real Tauri IPC boundary tests for P0-2 and P0-7.
//!
//! These go through `tauri::test::get_ipc_response`, which exercises registered
//! command dispatch, command-name matching, camelCase argument lookup, serde
//! deserialization, managed `State`, ACL/origin checks and the JSON response
//! envelope. They deliberately do NOT use the older `transmute` State bridge.
//!
//! Native file dialogs are not involved: capability tokens are issued directly
//! into Rust-managed state, which models the post-dialog state only. Dialog
//! consent/cancellation remains a separate interactive verification requirement.

use crate::*; // brings the `#[tauri::command]`-generated macros into scope
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use octavius_format::{recovery_root, SNAPSHOT_FILE};
use serde_json::{json, Value};
use tauri::Manager as _;

use crate::state::{ProjectIoCapabilities, ProjectIoOperation};
use crate::AppState;

type MockApp = tauri::App<tauri::test::MockRuntime>;
type MockWebview = tauri::WebviewWindow<tauri::test::MockRuntime>;

/// Uses the PRODUCTION registration macro, not a test-only command list.
fn harness() -> (MockApp, MockWebview) {
    let app = tauri::test::mock_builder()
        .invoke_handler(crate::app::octavius_registered_commands!())
        .manage(AppState::new())
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("mock shell app");
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview");
    (app, webview)
}

fn call(
    webview: &MockWebview,
    cmd: &str,
    args: Value,
    url: &str,
) -> Result<Value, Value> {
    let request = tauri::webview::InvokeRequest {
        cmd: cmd.into(),
        callback: tauri::ipc::CallbackFn(0),
        error: tauri::ipc::CallbackFn(1),
        url: url.parse().expect("valid URL"),
        body: tauri::ipc::InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: tauri::test::INVOKE_KEY.to_string(),
    };
    tauri::test::get_ipc_response(webview, request)
        .map(|body| body.deserialize::<Value>().expect("JSON response"))
}

fn invoke(webview: &MockWebview, cmd: &str, args: Value) -> Result<Value, Value> {
    call(webview, cmd, args, "http://tauri.localhost")
}

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("octavius-ipc-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp root");
    dir
}

fn issue(state: &AppState, path: PathBuf, operation: ProjectIoOperation) -> String {
    state.project_io_caps.lock().issue(path, operation).token
}

// ---------------------------------------------------------------------------
// Registration, deserialization, origin/ACL
// ---------------------------------------------------------------------------

#[test]
fn registered_command_is_reachable_through_real_ipc_dispatch() {
    let (_app, webview) = harness();
    let response = invoke(&webview, "octavius_ping", json!({}));
    assert!(response.is_ok(), "registered command must dispatch: {response:?}");
}

#[test]
fn frontend_camel_case_arguments_are_deserialized() {
    let (app, webview) = harness();
    *app.state::<AppState>().assets_base.lock() = temp_root("camel");

    // Correct camelCase key reaches the handler, which fails closed on the
    // unknown operation BEFORE any native dialog is opened.
    let err = invoke(
        &webview,
        "octavius_project_io_begin",
        json!({ "operation": "not-a-real-operation" }),
    )
    .expect_err("unknown operation must be rejected");
    assert!(format!("{err}").contains("unknown project I/O operation"), "{err}");

    // PascalCase does NOT satisfy the camelCase key: deserialization fails
    // before the handler runs, so no dialog can be opened.
    let err = invoke(
        &webview,
        "octavius_project_io_begin",
        json!({ "Operation": "save" }),
    )
    .expect_err("wrong-cased key must not satisfy the argument");
    assert!(format!("{err}").contains("operation"), "{err}");
}

#[test]
fn missing_and_malformed_arguments_are_rejected() {
    let (_app, webview) = harness();
    let missing = invoke(&webview, "octavius_vcs_discard_recovery_candidate", json!({}));
    assert!(missing.is_err(), "missing candidatePath must fail: {missing:?}");

    let malformed = invoke(
        &webview,
        "octavius_vcs_discard_recovery_candidate",
        json!({ "candidatePath": 42 }),
    );
    assert!(malformed.is_err(), "non-string candidatePath must fail");
}

#[test]
fn unexpected_arguments_do_not_change_the_result() {
    let (_app, webview) = harness();
    let plain = invoke(&webview, "octavius_ping", json!({}));
    let extra = invoke(
        &webview,
        "octavius_ping",
        json!({ "somethingUnexpected": "ignored" }),
    );
    assert_eq!(plain, extra, "unknown keys must not change dispatch");
}

#[test]
fn remote_origin_is_rejected_by_the_acl_boundary() {
    let (_app, webview) = harness();
    let err = call(
        &webview,
        "octavius_ping",
        json!({}),
        "https://evil.example",
    )
    .expect_err("remote origin must not reach a custom command");
    assert!(format!("{err}").contains("not allowed"), "{err}");
}

#[test]
fn unregistered_command_name_is_not_dispatched() {
    let (_app, webview) = harness();
    let err = invoke(&webview, "octavius_not_a_registered_command", json!({}));
    assert!(err.is_err(), "unknown command name must not dispatch");
}

// ---------------------------------------------------------------------------
// P0-2 through the registered command boundary
// ---------------------------------------------------------------------------

fn seed_session(base: &PathBuf, id: &str) -> PathBuf {
    let session = recovery_root(base).join(id);
    fs::create_dir_all(&session).expect("session dir");
    let snapshot = session.join(SNAPSHOT_FILE);
    fs::write(&snapshot, b"snapshot").expect("snapshot");
    snapshot
}

fn discard(webview: &MockWebview, path: &std::path::Path) -> Result<Value, Value> {
    invoke(
        webview,
        "octavius_vcs_discard_recovery_candidate",
        json!({ "candidatePath": path.to_string_lossy() }),
    )
}

#[test]
fn ipc_recovery_rejects_traversal_and_preserves_victim() {
    let base = temp_root("recovery-traversal");
    let (app, webview) = harness();
    *app.state::<AppState>().assets_base.lock() = base.clone();
    let session = recovery_root(&base).join("session");
    fs::create_dir_all(&session).expect("session");
    let victim = base.join("victim.txt");
    fs::write(&victim, b"keep").expect("victim");

    let err = discard(
        &webview,
        &session.join("..").join("..").join("victim.txt"),
    )
    .expect_err("traversal must be rejected at the IPC boundary");
    assert!(format!("{err}").contains("outside the recovery root"), "{err}");
    assert!(victim.is_file(), "unauthorized path must survive");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn ipc_recovery_rejects_absolute_path_outside_root() {
    let base = temp_root("recovery-absolute");
    let (app, webview) = harness();
    fs::create_dir_all(recovery_root(&base)).expect("recovery root");
    *app.state::<AppState>().assets_base.lock() = base.clone();
    let outside = std::env::temp_dir().join(format!(
        "octavius-ipc-recovery-victim-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).expect("outside dir");
    let victim = outside.join("victim.txt");
    fs::write(&victim, b"keep").expect("victim");

    let err = discard(&webview, &victim).expect_err("outside path must be rejected");
    assert!(format!("{err}").contains("outside the recovery root"), "{err}");
    assert!(victim.is_file());
    let _ = fs::remove_dir_all(&outside);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn ipc_recovery_rejects_invalid_id_and_reports_missing_candidate() {
    let base = temp_root("recovery-ids");
    let (app, webview) = harness();
    *app.state::<AppState>().assets_base.lock() = base.clone();

    fs::create_dir_all(recovery_root(&base)).expect("recovery root");
    let root_snapshot = recovery_root(&base).join(SNAPSHOT_FILE);
    fs::write(&root_snapshot, b"snapshot").expect("root snapshot");
    let err = discard(&webview, &root_snapshot).expect_err("non-session file must fail");
    assert!(format!("{err}").contains("direct child"), "{err}");
    assert!(root_snapshot.is_file());

    let missing = recovery_root(&base).join("gone").join(SNAPSHOT_FILE);
    let err = discard(&webview, &missing).expect_err("missing candidate must fail");
    assert!(format!("{err}").contains("does not exist"), "{err}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn ipc_recovery_removes_valid_session_and_preserves_siblings() {
    let base = temp_root("recovery-valid");
    let (app, webview) = harness();
    *app.state::<AppState>().assets_base.lock() = base.clone();
    let snapshot = seed_session(&base, "valid");
    let session = snapshot.parent().unwrap().to_path_buf();
    let sibling = seed_session(&base, "other");
    let sibling_dir = sibling.parent().unwrap().to_path_buf();

    let ok = discard(&webview, &snapshot).expect("valid discard");
    assert_eq!(ok, json!(true));
    assert!(!session.exists());
    assert!(sibling_dir.exists() && sibling.is_file());
    let _ = fs::remove_dir_all(&base);
}

#[cfg(windows)]
#[test]
fn ipc_recovery_rejects_junction_escape_and_preserves_target() {
    let base = temp_root("recovery-junction");
    let (app, webview) = harness();
    *app.state::<AppState>().assets_base.lock() = base.clone();
    let outside = std::env::temp_dir().join(format!(
        "octavius-ipc-junction-target-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).expect("outside dir");
    let victim = outside.join(SNAPSHOT_FILE);
    fs::write(&victim, b"keep").expect("victim");

    let link = recovery_root(&base).join("escape-session");
    let made = std::process::Command::new("cmd")
        .args([
            "/c",
            "mklink",
            "/J",
            link.to_str().unwrap(),
            outside.to_str().unwrap(),
        ])
        .output()
        .expect("mklink");
    if made.status.success() {
        let err = discard(&webview, &link.join(SNAPSHOT_FILE))
            .expect_err("junction escape must be rejected");
        assert!(format!("{err}").contains("outside the recovery root"), "{err}");
        assert!(victim.is_file());
        let _ = fs::remove_dir_all(&link);
    }
    let _ = fs::remove_dir_all(&outside);
    let _ = fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------------------
// P0-7 capability lifecycle through registered commands
// ---------------------------------------------------------------------------

fn save_via_ipc(webview: &MockWebview, token: &str) -> Result<Value, Value> {
    invoke(webview, "octavius_project_save", json!({ "token": token }))
}

#[test]
fn ipc_project_save_accepts_a_dialog_issued_token() {
    let root = temp_root("save-valid");
    let (app, webview) = harness();
    let target = root.join("selected.octavius");
    let token = issue(&app.state::<AppState>(), target.clone(), ProjectIoOperation::Save);

    let saved = save_via_ipc(&webview, &token).expect("valid token must persist");
    assert_eq!(saved["path"], target.to_string_lossy().as_ref());
    assert!(target.is_file());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ipc_project_load_requires_an_app_handle_not_available_under_mock_runtime() {
    // `octavius_project_load` takes `AppHandle<Wry>`, which cannot be injected
    // into a MockRuntime command. It is therefore excluded from the mock
    // handler list; asserting that proves the wrong runtime cannot invoke it.
    // The real handler's valid-load path stays covered by the direct-handler
    // test suite and by the frontend contract tests. Do NOT claim this as IPC
    // coverage of project load.
    let root = temp_root("load-not-under-mock");
    let (_app, webview) = harness();
    let err = invoke(&webview, "octavius_project_load", json!({ "token": "anything" }));
    assert!(err.is_err(), "MockRuntime must not dispatch a Wry-only command");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ipc_rejects_wrong_operation_expired_replayed_and_substituted_tokens() {
    let root = temp_root("save-negative");
    let (app, webview) = harness();
    let state = app.state::<AppState>();
    let target = root.join("selected.octavius");

    // Wrong operation.
    let load_token = issue(&state, target.clone(), ProjectIoOperation::Load);
    let err = save_via_ipc(&webview, &load_token).expect_err("wrong operation must fail");
    assert!(format!("{err}").contains("presented for save"), "{err}");

    // Path substitution: a path-shaped string is not a token.
    let victim = root.join("victim.octavius");
    let err = save_via_ipc(&webview, &victim.to_string_lossy())
        .expect_err("renderer path must never authorize a write");
    assert!(format!("{err}").contains("token"), "{err}");
    assert!(!victim.exists());

    // Replay after successful single use.
    let token = issue(&state, target.clone(), ProjectIoOperation::Save);
    save_via_ipc(&webview, &token).expect("first use succeeds");
    let err = save_via_ipc(&webview, &token).expect_err("replay must fail");
    assert!(format!("{err}").contains("already-used"), "{err}");

    // Expiry (test-only TTL override; production TTL remains five minutes).
    let mut caps = ProjectIoCapabilities::new();
    caps.set_ttl_for_test(Duration::from_millis(20));
    let expired = caps
        .issue(target, ProjectIoOperation::Save)
        .token;
    *state.project_io_caps.lock() = caps;
    std::thread::sleep(Duration::from_millis(40));
    let err = save_via_ipc(&webview, &expired).expect_err("expired token must fail");
    assert!(format!("{err}").contains("expired"), "{err}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ipc_save_failure_invalidates_token_and_propagates_error() {
    let root = temp_root("save-failure");
    let (app, webview) = harness();
    let state = app.state::<AppState>();
    let bad_target = root.join("not-a-file");
    fs::create_dir_all(&bad_target).expect("directory target forces write failure");
    let token = issue(&state, bad_target, ProjectIoOperation::Save);

    let err = save_via_ipc(&webview, &token).expect_err("write failure must propagate");
    assert!(!format!("{err}").is_empty());
    let replay = save_via_ipc(&webview, &token).expect_err("failure must consume the token");
    assert!(format!("{replay}").contains("already-used"), "{replay}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ipc_direct_save_without_token_cannot_write_a_renderer_path() {
    let root = temp_root("save-unauthorized");
    let (_app, webview) = harness();
    let victim = root.join("unauthorized.octavius");
    let err = invoke(
        &webview,
        "octavius_project_save",
        json!({ "path": victim.to_string_lossy() }),
    )
    .expect_err("a path argument must not authorize a save");
    assert!(format!("{err}").contains("token"), "{err}");
    assert!(!victim.exists(), "unauthorized write must not happen");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ipc_export_save_rejects_unknown_job_and_renderer_supplied_path() {
    let (_app, webview) = harness();
    let unknown = invoke(
        &webview,
        "octavius_export_save",
        json!({ "jobId": "no-such-job", "suggestedName": "x.mp4" }),
    );
    assert!(unknown.is_err(), "unknown job must fail before any dialog");

    // A renderer-supplied path is not a valid substitute for a job id.
    let substituted = invoke(
        &webview,
        "octavius_export_save",
        json!({ "output": "C:\\Windows\\System32\\evil.mp4", "suggestedName": "x.mp4" }),
    );
    assert!(substituted.is_err(), "path substitution must not reach the dialog");
}
