//! Domain module: host.rs

use crate::*;
use super::super::*;

/// Announce the embedded host's lifecycle to the React panel.
///
/// `status()` stays what it always was: an introspection call. A panel that
/// reads it **once** can sit on a stale `running = false` indefinitely, because
/// nothing ever tells it that Agent X has just opened the browser ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the panel
/// keeps rendering nothing while native creates the child, places it, focuses
/// it and drives it. That is the whole invisible-browser failure: two state
/// realities, with React winning visually because it decided the panel does not
/// exist.
///
/// This event is the missing edge. It carries the same `HostSessionInfo` the
/// panel already understands, so there is no second shape to keep in sync.
pub(crate) fn emit_browser_host_state(app: &tauri::AppHandle, state: &AppState) {
    // Announcing is never allowed to fail the command that announced it: the
    // browser opened successfully whether or not the UI heard about it.
    let _ = app.emit(
        "octavius://browser-host-state",
        state.browser_host.session_info(app),
    );
    crate::ai::trace::ai_trace("browser-host-state", "emitted");
}

#[tauri::command]
pub(crate) async fn octavius_browser_host_ensure(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    entry: Option<String>,
    request_id: Option<String>,
) -> Result<browser::host::HostSessionInfo, String> {
    let profile = browser_host_profile_dir(&app);
    let origin = entry.unwrap_or_else(|| "manual-ui".to_string());
    if let Some(req) = request_id {
        crate::browser::diag::emit_agent(
            "INFO",
            "browser-ensure-request",
            &format!("request_id={req}"),
            format!("entry={origin}"),
        );
    }
    if let Err(error) = state
        .browser_host
        .ensure_with_entry(&app, profile, &origin)
    {
        crate::ai::trace::ai_trace("browser-host-ensure-failed", &error);
        return Err(error);
    }
    // The manual-open path must announce the host state exactly like
    // `octavius_browser_open` does: after a plain `ensureEmbedded()` the React
    // panel otherwise never learns the browser came up (amendment A0.3.1).
    emit_browser_host_state(&app, &state);
    Ok(state.browser_host.session_info(&app))
}

#[tauri::command]
pub(crate) async fn octavius_browser_host_set_bounds(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<browser::region::RegionPlan, String> {
    use tauri::Manager as _;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    let rect = browser::region::CssRect::new(x, y, width, height);
    state.browser_host.set_region(&app, rect, scale)
}

#[tauri::command]
pub(crate) async fn octavius_browser_host_set_surface(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
) -> Result<browser::host::SurfacePlacement, String> {
    use tauri::Manager as _;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    let rect = browser::region::CssRect::new(x, y, width, height);
    // Geometry and visibility leave together, or not at all: two commands meant
    // two moments where a native event or a second report could slip between a
    // placement and the show that used it.
    let placement = state.browser_host.set_surface(&app, rect, scale, visible);
    // The surface placement is a host mutation the panel must hear about,
    // same as the ensure path above (amendment A0.3.2).
    emit_browser_host_state(&app, &state);
    placement
}

/// The origin of an open HTTP basic/digest auth challenge, if any.
///
/// The embedded Chromium browser shows the credential dialog itself (a
/// browser-owned prompt); this lets the panel know a login wall is up without
/// owning the browser's auth state.
#[tauri::command]
pub(crate) fn octavius_browser_auth_prompt(state: State<'_, AppState>) -> Option<String> {
    state.browser_host.auth_prompt()
}

/// Set how new-window/popup requests are handled: `same_browser` (default),
/// `allow_window`, or `deny`.
#[tauri::command]
pub(crate) fn octavius_browser_set_popup_policy(
    state: State<'_, AppState>,
    policy: String,
) -> Result<String, String> {
    state.browser_host.set_popup_policy(&policy)
}

/// Every rectangle involved in placing the browser, in one comparable space.
///
/// This exists so the "the browser is clipped" question has an arithmetic answer
/// instead of a screenshot argument. It compares what React measured against what
/// Windows actually did with the child window, both in screen coordinates, and
/// returns the deltas plus a verdict.
///
/// Read `within_tolerance` like this:
///
/// * `true`  ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the child window is where the layout asked for it. If the page is
///   still clipped, geometry is exonerated and the fault is input routing or
///   paint order.
/// * `false` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a named axis disagrees, so the CSSÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢deviceÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢screen transform or the
///   placement is wrong, and `dom_css` vs `expected_screen` says which leg.
/// * `null`  ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â there is no child window to measure, so nothing was proven.
#[tauri::command]
pub(crate) async fn octavius_browser_host_geometry_proof(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<browser::region::GeometryProof, String> {
    use tauri::Manager as _;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    state
        .browser_host
        .geometry_proof(&app, browser::region::CssRect::new(x, y, width, height), scale)
}

#[tauri::command]
pub(crate) async fn octavius_browser_host_set_visible(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    visible: bool,
) -> Result<bool, String> {
    if visible {
        state.browser_host.show(&app)?;
    } else {
        state.browser_host.hide(&app)?;
    }
    emit_browser_host_state(&app, &state);
    Ok(visible)
}

/// OS-level facts about the attached browser window (exists / visible /
/// minimized) for the Window menu tick: the user can minimize or close the
/// native window behind React's back through its own title-bar buttons, and
/// the tick must follow the window, not the other way around.
#[tauri::command]
pub(crate) fn octavius_browser_host_window_state(
    state: State<'_, AppState>,
) -> browser::chromium_host::NativeWindowState {
    state.browser_host.native_window_state()
}

#[tauri::command]
pub(crate) fn octavius_browser_host_session_info(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> browser::host::HostSessionInfo {
    state.browser_host.session_info(&app)
}

#[tauri::command]
pub(crate) async fn octavius_browser_host_destroy(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    state.browser_host.destroy(&app).map(|_| true)
        .inspect(|_| emit_browser_host_state(&app, &state))
}

/// Installed WebView2 Runtime version, without creating an environment, tab,
/// or window. The discriminator for `BROWSER_HOST_RUNTIME_BROKEN`: if this
/// answers, the runtime is present and the environment failure is in our call
/// or our state (prime suspect: the profile dir named on the error); if this
/// fails too, repair or reinstall the runtime.
#[tauri::command]
pub(crate) fn octavius_browser_host_runtime_version() -> Result<String, String> {
    browser::host::webview2_runtime_version()
}

