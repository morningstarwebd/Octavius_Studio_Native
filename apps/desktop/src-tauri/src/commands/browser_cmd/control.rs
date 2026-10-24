//! Domain module: control.rs

use crate::*;
use super::super::*;

#[tauri::command]
pub(crate) fn octavius_browser_status(
    _app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> browser::runtime::BrowserStatus {
    if state.browser_host.is_live() {
        return state.browser.lock().embedded_status(&state.browser_host);
    }
    state.browser.lock().status()
}

/// Opens the embedded browser.
///
/// **Async on purpose.** A sync Tauri command runs on the main thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same
/// thread that must service the WebView2 message pump. Blocking that thread on
/// the controller-creation channel starves the very callback the caller is
/// waiting for: the completion could not be delivered until the 60s timeout
/// released the waiter, which then arrived with nobody to receive it. Running
/// the body on the async runtime keeps the pump free, so the controller callback
/// is delivered the moment WebView2 produces it.
#[tauri::command]
pub(crate) async fn octavius_browser_open(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<browser::runtime::BrowserStatus, String> {
    // The embedded browser is the product browser. Opening it ensures the
    // child WebView2, never an external Chrome window. The legacy worker
    // launch path (`BrowserRuntimeManager::start`) has no production callers
    // left ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â not from Agent X, not from the internal search/research/media
    // flows, which all ensure and drive the embedded host. It is retained for
    // unit tests and the ignored live smoke only.
    let was_live = state.browser_host.is_live();
    let profile = browser_host_profile_dir(&app);
    if let Err(error) = state
        .browser_host
        .ensure_with_entry(&app, profile, "agent-open")
    {
        // Terminal-observable: a tool failure only reaches the model, so
        // without this line the next debugging session starts from "it didn't
        // open" with the HRESULT nowhere in the log. The full string (code +
        // HRESULT + profile dir) is what distinguishes a broken runtime from
        // a bad call ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and the profile dir is the folder to move aside when
        // the failure survives restarts and rebuilds.
        crate::ai::trace::ai_trace("browser-open-failed", &error);
        return Err(error);
    }
    if !was_live {
        // A fresh ensure always leaves a blank tab behind
        // (`host::ensure` creates one with no URL). Land it on a real search
        // engine so the agent ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and the user watching ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â sees a search box,
        // not void. Resumed sessions are never touched: their tabs, cookies
        // and auth survive intact. A failed landing (offline, slow first
        // paint) must not fail the open itself, so the error is dropped.
        let _ = agent_browser_request(
            &app,
            &state,
            serde_json::json!({ "type": "page.navigate", "url": DEFAULT_SEARCH_ENGINE }),
        );
    }
    // One observation, so the status below carries the page the browser
    // actually opened on ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the way the worker's `session.open` answers with an
    // observation rather than an empty status.
    let _ = agent_browser_request(
        &app,
        &state,
        serde_json::json!({ "type": "page.observe" }),
    );
    let status = state.browser.lock().embedded_status(&state.browser_host);
    crate::ai::trace::ai_trace(
        "browser-open",
        format!(
            "transport=embedded-webview2 url={}",
            status
                .observation
                .as_ref()
                .map(|observation| observation.url.as_str())
                .unwrap_or("-")
        ),
    );
    // A cancelled run must not leave the next open born cancelled. Reset here,
    // where a new browser session genuinely begins.
    state.browser_host.reset_cancel();
    if let Some(observation) = &status.observation {
        app.emit("octavius://browser-event", observation)
            .map_err(|error| error.to_string())?;
    }
    // The panel may have hydrated `running = false` seconds ago and be
    // rendering nothing. Tell it the browser is up, so the workspace appears
    // immediately ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â before the page has finished loading.
    emit_browser_host_state(&app, &state);
    Ok(status)
}

#[tauri::command]
pub(crate) async fn octavius_browser_close(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    // Hide, never destroy: closing parks the browser exactly the way a React
    // unmount does. The session ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â cookies, auth, tabs, takeover state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
    // survives, and the teardown itself stays an explicit destroy.
    if state.browser_host.is_live() {
        state.browser_host.hide(&app)?;
    }
    emit_browser_host_state(&app, &state);
    state.browser.lock().clear().map(|_| true)
}

/// Agent X browser transport: the embedded BrowserHost ONLY.
///
/// Spawn policy (single browser): `octavius_browser_open` and
/// `octavius_browser_host_ensure` are the sole authorized spawn routes into
/// `BrowserHost::ensure()`. Entry workflows (`research_start`, `web_search`,
/// `research_extract`) may ensure the existing owned session via the same
/// `browser.open` capability; pure drive paths (`command/perceive/act/stop`)
/// below never spawn — `request_embedded` fails closed with HOST_UNAVAILABLE
/// and the caller must open the browser first. There is deliberately no worker
/// fallback and no second browser: Agent X operates the already-running
/// packaged Chromium session through CDP, shared with the human.
pub(crate) fn agent_browser_request(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
    command: serde_json::Value,
) -> Result<serde_json::Value, String> {
    state
        .browser
        .lock()
        .request_embedded(command, &state.browser_host, app)
}

/// One browser command (navigate / click / type / perceive / ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦).
///
/// Async for the same reason as [`octavius_browser_open`]: the embedded CDP path
/// blocks on WebView2 completion channels, and a sync command would do that
/// blocking on the main thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the thread whose message pump delivers those
/// completions. Self-starvation, bounded by exactly the timeout being waited on.
#[tauri::command]
pub(crate) async fn octavius_browser_command(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	command: serde_json::Value,
) -> Result<serde_json::Value, String> {
	let result = agent_browser_request(&app, &state, command)?;
	if let Some(observation) = result.get("observation") {
		app.emit("octavius://browser-event", observation)
			.map_err(|error| error.to_string())?;
	}
	// The authoritative view snapshot after every command: tabs, active tab,
	// URL and title with a sequence number, so the panel renders from a
	// compact state stream instead of waiting for a full perception to learn
	// where the browser is. Announcing never fails the command it follows.
	emit_browser_host_state(&app, &state);
	Ok(result)
}

/// Perceive the page and return the typed `PageModel` (C27).
///
/// Separate from `octavius_browser_command` because it returns a **typed** value
/// rather than `serde_json::Value`. Like every other Agent X entry point it
/// goes through `agent_browser_request` (embedded only): the internal
/// search/research flows reach the worker by calling
/// `BrowserRuntimeManager::request` directly, never through here. A caller
/// that asks for a model gets one Rust has already validated - including
/// the `trust` tag, which the old untyped path silently dropped (D5).
#[tauri::command]
pub(crate) async fn octavius_browser_perceive(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    _session_id: String,
    tab_id: Option<String>,
    level: Option<u8>,
    intent: Option<String>,
) -> Result<browser::perception::model::PageModel, String> {
    let mut command = serde_json::json!({ "type": "page.perceive" });
    if let Some(level) = level {
        command["level"] = serde_json::json!(level);
    }
    if let Some(intent) = intent {
        command["intent"] = serde_json::json!(intent);
    }
    if let Some(tab_id) = tab_id {
        command["tabId"] = serde_json::json!(tab_id);
    }
    let result = agent_browser_request(&app, &state, command)?;
    let model = result
        .get("model")
        .cloned()
        .ok_or("PERCEPTION_FAILED: the browser returned no model")?;
    // A malformed model is refused here rather than handed on half-read.
    let parsed: browser::perception::model::PageModel =
        serde_json::from_value(model).map_err(|error| {
            format!("PERCEPTION_FAILED: the page model could not be read: {error}")
        })?;
    app.emit("octavius://browser-model", &parsed)
        .map_err(|error| error.to_string())?;
    Ok(parsed)
}

/// Perform one action through the validated v1.2 path (C27).
///
/// Every refusal either transport can produce - `STALE_PAGE`, `VERIFY_FAILED`,
/// `CREDENTIAL_FIELD_BLOCKED`, the chord codes - arrives here as a typed error
/// string with its code intact, so the editor can branch on the code rather than
/// string-matching a message.
#[tauri::command]
pub(crate) async fn octavius_browser_act(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	command: serde_json::Value,
) -> Result<serde_json::Value, String> {
	let result = agent_browser_request(&app, &state, command)?;
	if let Some(observation) = result.get("observation") {
		app.emit("octavius://browser-event", observation)
			.map_err(|error| error.to_string())?;
	}
	// Same authoritative snapshot as `octavius_browser_command`: an act can
	// navigate (link click, form submit), switch context, or close popups, and
	// the panel must learn the new view without a fresh PageModel.
	emit_browser_host_state(&app, &state);
	Ok(result)
}

/// Worker stderr plus the protocol version and model-cache state (C27).
#[tauri::command]
pub(crate) fn octavius_browser_diagnostics(state: State<'_, AppState>) -> serde_json::Value {
    let manager = state.browser.lock();
    serde_json::json!({
        "stderr": manager.diagnostics(),
        "protocolVersion": browser::protocol::PROTOCOL_VERSION,
        "running": manager.status().running,
    })
}

/// Permanent browser diagnostics snapshot: real native state (process, CDP,
/// window, last error) plus the recent correlated event ring and the durable
/// trace path. This is what the in-app Browser Diagnostics panel renders —
/// never a React checkbox — and what gets pasted into bug reports.
#[tauri::command]
pub(crate) fn octavius_browser_diag_snapshot(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> serde_json::Value {
    let snap = state.browser_host.diag_snapshot(&app);
    let ring = browser::diag::snapshot_envelope();
    serde_json::json!({
        "snapshot": snap,
        "events": ring.events.iter().rev().take(120).collect::<Vec<_>>(),
        "lastFailure": ring.last_failure,
        "tracePath": ring.trace_path,
    })
}

/// On-demand spawn-matrix: replays every Chromium `CreateProcess` recipe
/// variant against throwaway profiles and logs which ones survive with CDP.
/// Fire-and-forget (takes ~1 minute in the background); results land in the
/// `browser-spawn-matrix` / `browser-chrome-log` diag lines and the in-memory
/// ring the diagnostics panel reads. Auto-runs once per process after the
/// first `BROWSER_PROC_EXITED`; this command re-runs it on demand.
#[tauri::command]
pub(crate) fn octavius_browser_spawn_matrix() -> bool {
    std::thread::spawn(|| {
        crate::browser::chromium_host::run_matrix_and_log("on-demand command");
    });
    true
}

/// On-demand minimal reproducer: runs the standalone `chrome_launch_probe`
/// (ordinary `Command`-style spawn, no custom flags) as our child and logs
/// its verdict. Fire-and-forget (~30s background); results land in the
/// `browser-reproducer*` diag lines. See the verdict semantics on
/// `chromium_host::run_reproducer_and_log`.
#[tauri::command]
pub(crate) fn octavius_browser_spawn_reproducer() -> bool {
    std::thread::spawn(|| {
        crate::browser::chromium_host::run_reproducer_and_log("on-demand command");
    });
    true
}

/// Recent correlated browser/agent diagnostic events, oldest first.
/// Optional filters: `subsystem` ("browser"|"agent"), `launchId` substring,
/// `limit` (default 200, max 300).
#[tauri::command]
pub(crate) fn octavius_browser_diag_events(
    subsystem: Option<String>,
    launch_id: Option<String>,
    limit: Option<usize>,
) -> serde_json::Value {
    let cap = limit.unwrap_or(200).clamp(1, 300);
    let events: Vec<_> = browser::diag::snapshot()
        .into_iter()
        .filter(|r| {
            subsystem.as_ref().map(|s| &r.subsystem == s).unwrap_or(true)
                && launch_id
                    .as_ref()
                    .map(|q| r.launch_id.contains(q.as_str()))
                    .unwrap_or(true)
        })
        .collect();
    let start = events.len().saturating_sub(cap);
    serde_json::json!({
        "events": &events[start..],
        "tracePath": crate::ai::trace::ai_trace_path(),
    })
}

#[tauri::command]
pub(crate) async fn octavius_browser_stop(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    // Out of band FIRST, before anything that can wait.
    //
    // Stop used to be an ordinary browser command, so it queued behind whatever
    // the user was trying to abandon ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a pending CDP read, the perception queue,
    // a research loop ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and the button looked dead for as long as that work took
    // to finish. This is one atomic store with no lock and no dispatch, so the
    // press is acknowledged immediately and the work unwinds at its next
    // checkpoint. Long-running loops poll it via `browser_host::is_cancelled`.
    state.browser_host.cancel();
    ai::trace::ai_trace("browser-stop", "cancel requested out of band");

    // The cooperative pause still runs, so the session state ends up honest
    // (no run marked in-flight after the user stopped it). Its failure must not
    // turn a successful Stop into an error: the user asked to stop, and they
    // have. The flag above already guarantees it. The elapsed time is traced
    // because STOP_CLICK-to-idle latency is the production measurement, not
    // search speed.
    let pause_started = std::time::Instant::now();
    let paused =
        agent_browser_request(&app, &state, serde_json::json!({ "type": "session.pause" }));
    match &paused {
        Ok(_) => ai::trace::ai_trace(
            "browser-stop",
            format!(
                "pause acknowledged in {}ms; out-of-band cancel already set",
                pause_started.elapsed().as_millis()
            ),
        ),
        Err(error) => ai::trace::ai_trace(
            "browser-stop",
            format!(
                "pause refused after {}ms ({error}); out-of-band cancel already set",
                pause_started.elapsed().as_millis()
            ),
        ),
    }
    Ok(true)
}

#[tauri::command]
pub(crate) async fn octavius_browser_authorize(
    state: State<'_, AppState>,
    action_type: String,
    target_id: String,
) -> Result<String, String> {
    state.browser.lock().authorize(&action_type, &target_id)
}

#[tauri::command]
pub(crate) fn octavius_browser_list_sessions(
    _app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Vec<browser::runtime::BrowserStatus> {
    // Embedded only. A non-live host means no sessions ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never a worker
    // status, which would imply an external Chromium owns the session.
    if state.browser_host.is_live() {
        return vec![state.browser.lock().embedded_status(&state.browser_host)];
    }
    Vec::new()
}

#[tauri::command]
pub(crate) async fn octavius_browser_clear_session(state: State<'_, AppState>) -> Result<bool, String> {
    state.browser.lock().clear().map(|_| true)
}

/// Focus the embedded browser's active tab.
///
/// This used to resolve a *process* window handle for the external Chromium and
/// raise that top-level window. On the embedded browser there is no such window —
/// the page is a `WS_CHILD` of the editor — so it returned
/// `BROWSER_WINDOW_NOT_READY` and the chrome's focus button was dead. The real
/// operation is giving the WebView2 controller keyboard focus.
#[tauri::command]
pub(crate) async fn octavius_browser_window_front(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    state.browser_host.focus_active_tab(&app).map(|_| true)
}

/// Minimize the embedded browser = hide it.
///
/// Contract: hide ≠ destroy. Cookies, auth state and tabs live in the WebView2
/// controller and the profile, so minimizing keeps the session exactly as
/// closing the panel does. Only `octavius_browser_host_destroy` tears it down.
#[tauri::command]
pub(crate) async fn octavius_browser_window_minimize(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    state.browser_host.hide(&app).map(|_| true)
}

