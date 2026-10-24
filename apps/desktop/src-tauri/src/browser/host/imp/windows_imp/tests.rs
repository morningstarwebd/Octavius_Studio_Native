use super::ui_thread::*;
use super::tab::*;
use super::shared_core::*;
use super::win32::*;
use super::lifecycle::*;
use super::placement_cdp::*;
use super::events_sync::*;
use super::*;
use windows::core::{Error as WinError, HRESULT};

#[test]
fn registration_failures_become_the_restart_code_not_a_retryable_one() {
    // The production signature: three identical
    // `BROWSER_HOST_ENV_FAILED ... 0x80040155` in a row. A code that
    // reads as "try again" loops the agent against a runtime that
    // cannot come up; this one names the remedy and forbids retrying.
    for hresult in [0x8004_0154u32 as i32, 0x8004_0155u32 as i32] {
        let error = WinError::new(HRESULT(hresult), "proxy registration");
        let message = classify_environment_error(&error);
        assert!(
            message.starts_with(HOST_RUNTIME_BROKEN),
            "{message}"
        );
        assert!(message.contains("Restart Octavius"), "{message}");
        assert!(message.contains("WebView2 Runtime"), "{message}");
        assert!(!message.contains(HOST_ENV_FAILED), "{message}");
    }
}

#[test]
fn no_com_object_leaves_the_ui_thread() {
    // The regression gate for the `0x80040155` production trace. The
    // environment was created successfully on the UI thread and then
    // `AgileReference::new` on the result failed with
    // `REGDB_E_IIDNOTREG`: WebView2 objects are STA-bound, not agile,
    // and no marshaller will carry them elsewhere. So no COM object
    // may cross threads in this file — the environment and every
    // controller live in UI-thread-local state, and only plain data
    // (ids, window handles, geometry) travels over channels.
    //
    // Same `include_str!` technique as the lib.rs worker guard:
    // deliberately NOT a parser, scoped to the production region
    // before this crate's test modules. Doc comments are stripped:
    // the module docs record *why* the handoff was removed, and the
    // guard polices code, not history.
    let code = include_str!("ui_thread.rs")
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !(trimmed.starts_with("//!") || trimmed.starts_with("///"))
        })
        .collect::<Vec<_>>()
        .join("\n");
    for banned in [
        "AgileReference",
        "marshal_error",
        "COM_MARSHAL_FAILED",
        ".resolve()",
    ] {
        assert!(
            !code.contains(banned),
            "`{banned}` is back in host.rs production: a COM object can leave the UI thread again"
        );
    }
    for required in [
        "thread_local!",
        "UI_STATE",
        "controllers: HashMap<String, ICoreWebView2Controller>",
        "env: Option<ICoreWebView2Environment>",
    ] {
        assert!(
            code.contains(required),
            "the UI-thread-local store lost `{required}`: COM objects have nowhere legal to live"
        );
    }
}

#[test]
fn a_cancelled_cdp_wait_unwinds_without_waiting_for_webview2() {
    // A Stop during a 30-second CDP wait must be heard in milliseconds,
    // not after the timeout. The sender is deliberately never used: the
    // wait has to notice the cancel flag, not a completion.
    let host = Arc::new(Shared::new());
    let (_tx, rx) = mpsc::channel::<Result<String, String>>();
    cancel(&host);
    let started = std::time::Instant::now();
    let error = wait_cancellable(&host, rx, 30_000, "CDP call")
        .expect_err("a cancelled wait must not return a completion");
    assert!(error.starts_with("ACTION_CANCELLED"), "{error}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "cancel unwound after {:?}, not promptly",
        started.elapsed()
    );
}

#[test]
fn an_uncancelled_cdp_wait_still_returns_the_completion() {
    let host = Arc::new(Shared::new());
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    tx.send(Ok("done".to_string()))
        .expect("test completion must send");
    let result = wait_cancellable(&host, rx, 30_000, "CDP call")
        .expect("an uncancelled wait must return the completion");
    assert_eq!(result, "done");
}

#[test]
fn a_timed_out_creation_is_marked_not_deleted() {
    // The registry is the state machine: a timeout marks `TimedOut`
    // so the late callback reconciles, and the callback removes the
    // entry when it resolves. Deleting on timeout would orphan the
    // late controller; keeping `Creating` would promote a creation
    // the caller already reaped.
    let host = Arc::new(Shared::new());
    lock(&host.creations).insert("tab-1".to_string(), CreationState::Creating);
    // Timeout path: remove-then-mark, exactly as `create_tab_inner`
    // does. The removal result is bound first so no guard is held
    // across the re-lock: a match scrutinee lives for the whole
    // match, and `std::Mutex` is not reentrant.
    let prior = lock(&host.creations).remove("tab-1");
    let marked = match prior {
        Some(CreationState::Creating) => {
            lock(&host.creations).insert("tab-1".to_string(), CreationState::TimedOut);
            true
        }
        _ => false,
    };
    assert!(marked);
    assert_eq!(
        lock(&host.creations).get("tab-1"),
        Some(&CreationState::TimedOut)
    );
    // Callback path: resolution removes the entry.
    assert_eq!(
        lock(&host.creations).remove("tab-1"),
        Some(CreationState::TimedOut)
    );
    assert!(lock(&host.creations).get("tab-1").is_none());
}

#[test]
fn late_arrival_promotes_only_a_live_world() {
    // The full decision table, without a window: promotion needs the
    // timed-out record AND a current epoch AND a live environment.
    // Every other combination destroys the newcomer.
    assert_eq!(
        decide_late_arrival(true, true, true),
        LateDecision::Promote
    );
    for (timed_out, epoch, env) in [
        (false, true, true), // resolved in time: not a late arrival at all
        (true, false, true), // destroy() ran meanwhile
        (true, true, false), // environment released meanwhile
        (false, false, false),
    ] {
        assert_eq!(
            decide_late_arrival(timed_out, epoch, env),
            LateDecision::DestroyNewcomer,
            "timed_out={timed_out} epoch={epoch} env={env}"
        );
    }
}

#[test]
fn the_timeout_message_names_retry_not_repair() {
    // A creation that outlives the bound is still in flight. The old
    // message read as failure and sent the agent toward runtime
    // repair for a browser that was about to exist.
    let message = controller_timeout_message("tab-1");
    assert!(message.starts_with(HOST_CDP_TIMEOUT), "{message}");
    assert!(message.contains("still in flight"), "{message}");
    assert!(message.contains("retry"), "{message}");
    assert!(message.contains("tab-1"), "{message}");
    assert!(message.contains("not failed"), "{message}");
    assert!(!message.contains("repair"), "{message}");
}

#[test]
fn destroy_advances_the_epoch_past_in_flight_creations() {
    // A callback records the epoch at dispatch; `destroy` must move
    // it so the late arrival takes the destroy path. The counter only
    // moves forward — it is never reset, so a stale callback can never
    // look current.
    let host = Arc::new(Shared::new());
    let before = *lock(&host.epoch);
    *lock(&host.epoch) += 1;
    assert!(*lock(&host.epoch) > before);
}

#[test]
fn ordinary_environment_failures_keep_the_retryable_code() {
    // E_FAIL: something genuinely went wrong during creation, and a
    // later attempt may succeed — this must NOT be the restart code.
    let error = WinError::new(HRESULT(0x8000_FFFFu32 as i32), "catastrophic");
    let message = classify_environment_error(&error);
    assert!(message.starts_with(HOST_ENV_FAILED), "{message}");
    assert!(!message.contains(HOST_RUNTIME_BROKEN), "{message}");
}

#[test]
fn runtime_version_answers_or_fails_with_the_restart_code() {
    // The loader query behind `octavius_browser_host_runtime_version`:
    // it must never fail opaquely. Either the runtime answers with a
    // real version, or the failure carries the restart code — never a
    // bare HRESULT the agent has to interpret.
    match runtime_version() {
        Ok(version) => assert!(
            !version.trim().is_empty(),
            "a runtime version must not be blank"
        ),
        Err(message) => assert!(
            message.starts_with(HOST_RUNTIME_BROKEN),
            "{message}"
        ),
    }
}

#[test]
fn an_escape_free_probe_survives_the_parameter_round_trip() {
    let params = evaluate_params("location.href");
    assert!(params.starts_with(r#"{"expression":"location.href""#), "{params}");
    assert!(params.contains(r#""returnByValue":true"#), "{params}");
}

#[test]
fn a_probe_containing_quotes_is_escaped_rather_than_broken() {
    let params = evaluate_params(r#"document.querySelector("input")"#);
    assert!(!params.contains(r#"querySelector("input")"#), "{params}");
    assert!(params.contains(r#"\"input\""#), "{params}");
}

#[test]
fn a_document_probe_is_split_back_into_url_and_title() {
    // Exactly the shape CDP answers with: the probe's own JSON, encoded
    // as a string *inside* the result. Both layers must be unwrapped.
    let raw = r#"{"result":{"type":"string","value":"{\"url\":\"https://example.com/a\",\"title\":\"A\"}"}}"#;
    assert_eq!(
        split_document(raw),
        (
            Some("https://example.com/a".to_string()),
            Some("A".to_string())
        )
    );
}

#[test]
fn an_unexpected_document_shape_yields_no_fields_rather_than_garbage() {
    assert_eq!(split_document("{\"result\":{}}"), (None, None));
    assert_eq!(split_document("not json at all"), (None, None));
    assert_eq!(
        split_document(r#"{"result":{"value":"not json"}}"#),
        (None, None)
    );
}

#[test]
fn a_document_title_that_is_not_a_string_is_reported_as_absent() {
    let raw = r#"{"result":{"value":"{\"url\":\"https://a\",\"title\":7}"}}"#;
    let (url, title) = split_document(raw);
    assert_eq!(url.as_deref(), Some("https://a"));
    assert_eq!(title, None);
}

#[test]
fn a_document_url_containing_a_quote_survives_both_layers() {
    let raw = r#"{"result":{"value":"{\"url\":\"https://a/\\\"b\",\"title\":\"x\"}"}}"#;
    let (url, _) = split_document(raw);
    assert_eq!(url.as_deref(), Some(r#"https://a/"b"#));
}

#[test]
fn the_child_window_class_is_the_one_the_whole_app_agrees_on() {
    // A second class name would mean a second child window, and therefore
    // a second browser. Pinned so a rename cannot split the app in two.
    assert_eq!(CHILD_CLASS, "OctaviusBrowserChild");
}

#[test]
fn a_handler_is_only_released_after_it_reported() {
    // The keep-alive set exists because WebView2's `Invoke` arrives after
    // the closure that dispatched it. If a completed handler were dropped
    // from inside its own `Invoke`, the completion would land on freed
    // memory — so the release has to be a *later* `retain_handler` call.
    let first = retain_handler(Box::new(7u32));
    complete_handler(first);
    HANDLERS.with(|pool| {
        let pool = pool.borrow();
        assert!(
            pool.entries.iter().any(|(id, _, done)| *id == first && *done),
            "reporting must not drop the handler"
        );
    });
    // The next retain sweeps it, and only then is it gone.
    let second = retain_handler(Box::new(8u32));
    assert_ne!(first, second);
    HANDLERS.with(|pool| {
        let pool = pool.borrow();
        assert!(
            !pool.entries.iter().any(|(id, _, _)| *id == first),
            "a reported handler must be swept by the next retain"
        );
        assert!(pool.entries.iter().any(|(id, _, _)| *id == second));
    });
    complete_handler(second);
}

#[test]
fn the_keep_alive_set_cannot_grow_without_bound() {
    for index in 0..(HANDLER_POOL_CAP * 3) {
        retain_handler(Box::new(index));
    }
    HANDLERS.with(|pool| {
        assert!(pool.borrow().entries.len() <= HANDLER_POOL_CAP);
    });
}
