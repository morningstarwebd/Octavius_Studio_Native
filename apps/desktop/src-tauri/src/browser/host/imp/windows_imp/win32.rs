use super::ui_thread::*;
use super::tab::*;
use super::shared_core::*;
use super::lifecycle::*;
use super::placement_cdp::*;
use super::events_sync::*;
use super::*;

/// Give a controller keyboard focus, natively.
///
/// Visibility is not focus. A visible-but-unfocused WebView2 still accepts a
/// dispatched Enter, still holds the typed query, and still does nothing with
/// it: the document has no focused input, so implicit form submission never
/// runs. The research coordinator could type "city skyline footage" into
/// DuckDuckGo's box, press Enter, and watch the URL never change.
///
/// This is deliberately native. React cannot make the embedded child the
/// keyboard target, and a longer sleep cannot either — the authority is the
/// HWND and the controller that owns it. `MoveFocus` plus a real
/// `SetFocus` on the child window is that authority, so an Enter dispatched
/// afterwards behaves the way it does for a person looking at the screen.
pub(crate) fn focus_child(child: isize, controller: &ICoreWebView2Controller) {
unsafe {
    let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
    if child != 0 {
        let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(HWND(
            child as *mut std::ffi::c_void,
        )));
    }
}
}

/// The active tab's child and controller, if there is one. UI thread only:
/// the controller comes from [`UiState`], which a foreign thread reads as
/// empty.
pub(crate) fn active_tab(host: &Arc<Shared>) -> Option<(isize, ICoreWebView2Controller)> {
    let tabs = lock(&host.tabs);
    let active = *lock(&host.active);
    let tab = tabs.get(active?)?;
    let controller = ui_controller(&tab.id)?;
    Some((tab.child, controller))
}

/// Hide or show the active tab without touching the stored bounds.
///
/// Phase 9: a show also focuses the page. "Show, restore and tab switch all
/// leave the browser focused" is the consolidated native focus policy —
/// without it a restored browser paints on screen and silently sends the
/// next keypress to the editor, which reads as "the browser ignores typing".
/// This must run on the UI thread, and every caller already does.
pub(crate) fn apply_visible(host: &Arc<Shared>, visible: bool) -> Result<(), String> {
    if let Some((child, controller)) = active_tab(host) {
        unsafe {
            let _ = controller.SetIsVisible(visible);
            let _ = ShowWindow(
                HWND(child as *mut std::ffi::c_void),
                if visible { SW_SHOWNOACTIVATE } else { SW_HIDE },
            );
        }
        if visible {
            focus_child(child, &controller);
        }
    }
    *lock(&host.visible) = visible;
    Ok(())
}

/// Resolve `None` to the active tab's controller, or a tab id to its own.
/// Returns the tab index alongside, because callers that navigate-then-act
/// need to name the tab they acted on. UI thread only — every caller runs
/// inside an `on_ui_thread` closure.
pub(crate) fn resolve_controller(
    host: &Arc<Shared>,
    tab: Option<&str>,
) -> Result<(usize, ICoreWebView2Controller), String> {
    let index = tab_index(host, tab)?;
    let id = lock(&host.tabs)
        .get(index)
        .map(|tab| tab.id.clone())
        .ok_or_else(|| {
            format!("{HOST_UNAVAILABLE}: the embedded browser is not running")
        })?;
    let controller = ui_controller(&id).ok_or_else(|| {
        format!("{HOST_UNAVAILABLE}: no live controller for {id}")
    })?;
    Ok((index, controller))
}

/// Dispatch work onto the WebView2 UI thread and wait for its **synchronous**
/// part. Asynchronous completions answer on their own channel, so the UI
/// thread is never blocked.
///
/// COM is initialized here, on the thread that will run the work — the
/// only thread whose apartment matters for WebView2 creation. A second
/// call on an already-initialized STA thread is a harmless `S_FALSE`.
///
/// This is also where UI-thread ownership is claimed: the first dispatch
/// records which thread owns [`UiState`], and every later dispatch
/// verifies it. If Tauri ever moved the webview to another OS thread, the
/// failure is loud and names the cause instead of reading an empty
/// stranger's thread-local.
pub(crate) fn on_ui_thread<T, F>(app: &tauri::AppHandle, what: &str, work: F) -> Result<T, String>
where
    F: FnOnce(PlatformWebview) -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    let window = app.get_webview_window("main").ok_or_else(|| {
        format!("{HOST_UNAVAILABLE}: the main window is not available ({what})")
    })?;
    let (tx, rx) = mpsc::channel::<Result<T, String>>();
    let label = what.to_string();
    let work_label = label.clone();
    let claim = what.to_string();
    if let Err(error) = window.with_webview(move |platform| {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        if let Err(error) = UI_STATE.with(|state| state.borrow_mut().claim(&claim)) {
            ai_trace(
                "browser-ui-stage",
                format!("claim rejected: {work_label} err={error}"),
            );
            let _ = tx.send(Err(error));
            return;
        }
        ai_trace(
            "browser-ui-stage",
            format!("running on UI thread: {work_label}"),
        );
        let outcome = work(platform);
        ai_trace(
            "browser-ui-stage",
            format!("UI work returned: {work_label} ok={}", outcome.is_ok()),
        );
        let _ = tx.send(outcome);
    }) {
        ai_trace(
            "browser-ui-stage",
            format!("dispatch REJECTED: {label} err={error}"),
        );
        return Err(format!(
            "{HOST_UNAVAILABLE}: could not reach the UI thread for {label}"
        ));
    }
    ai_trace("browser-ui-stage", format!("dispatch posted: {label}"));
    match rx.recv_timeout(Duration::from_millis(UI_DISPATCH_TIMEOUT_MS)) {
        Ok(result) => result,
        Err(_) => {
            ai_trace(
                "browser-ui-stage",
                format!("dispatch TIMED OUT: {label} after {UI_DISPATCH_TIMEOUT_MS}ms"),
            );
            Err(format!("{HOST_UI_TIMEOUT}: {label} did not complete"))
        }
    }
}

pub(crate) fn wait<T>(
    rx: mpsc::Receiver<Result<T, String>>,
    timeout_ms: u64,
    what: &str,
) -> Result<T, String> {
    rx.recv_timeout(Duration::from_millis(timeout_ms))
        .map_err(|_| format!("{HOST_CDP_TIMEOUT}: {what} did not complete in {timeout_ms}ms"))?
}

/// Wait for a WebView2 completion while remaining stoppable.
///
/// The plain `wait` above is correct for setup paths, but a Stop that
/// arrives during a 30-second CDP wait must not wait 30 seconds to be
/// heard. Poll the channel in short slices and check the out-of-band
/// cancel flag between slices: the late completion still resolves into
/// the channel harmlessly, while the waiting command unwinds promptly.
pub(crate) fn wait_cancellable<T>(
    host: &Arc<Shared>,
    rx: mpsc::Receiver<Result<T, String>>,
    timeout_ms: u64,
    what: &str,
) -> Result<T, String> {
    const SLICE_MS: u64 = 25;
    let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        if is_cancelled(host) {
            ai_trace(
                "browser-cancel",
                format!("{what} abandoned while waiting for WebView2"),
            );
            return Err(format!("ACTION_CANCELLED: {what} stopped by the user"));
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        match rx.recv_timeout(remaining.min(Duration::from_millis(SLICE_MS))) {
            Ok(result) => return result,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if std::time::Instant::now() >= deadline {
                    return Err(format!(
                        "{HOST_CDP_TIMEOUT}: {what} did not complete in {timeout_ms}ms"
                    ));
                }
            }
            Err(_) => {
                return Err(format!(
                    "{HOST_CDP_TIMEOUT}: {what} did not complete in {timeout_ms}ms"
                ));
            }
        }
    }
}

pub(crate) fn parent_window(app: &tauri::AppHandle) -> Result<isize, String> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| format!("{HOST_UNAVAILABLE}: the main window is not available"))?;
    let hwnd = window
        .hwnd()
        .map_err(|error| format!("{HOST_UNAVAILABLE}: {error}"))?;
    Ok(hwnd.0 as isize)
}

/// The parent window's client area — the only space the browser may occupy.
pub(crate) fn client_viewport(parent: isize) -> Result<Viewport, String> {
    let mut rect = RECT::default();
    let read = unsafe { GetClientRect(HWND(parent as *mut std::ffi::c_void), &mut rect) };
    if read.is_err() {
        return Err(format!("{HOST_UNAVAILABLE}: GetClientRect failed"));
    }
    let width = i64::from(rect.right - rect.left).max(0) as u32;
    let height = i64::from(rect.bottom - rect.top).max(0) as u32;
    Ok(Viewport::new(width, height))
}

/// Where the Tauri webview's client area starts inside the parent client
/// area.
///
/// Taken from the main controller's own bounds rather than by searching for a
/// child window by class name: WebView2 knows exactly where it is and
/// recomputes that itself on every DPI or theme change. Assuming `(0, 0)`
/// would place the browser a titlebar's height too high on a decorated
/// window, which is the classic embedded-WebView bug.
pub(crate) fn webview_origin(platform: &PlatformWebview) -> (i32, i32) {
    let mut rect = RECT::default();
    let read = unsafe { platform.controller().Bounds(&mut rect) };
    if read.is_err() {
        return (0, 0);
    }
    (rect.left, rect.top)
}

/// The parent window's client-area origin in **screen** coordinates.
///
/// The last transform in the chain, and the easiest to forget: every rectangle
/// native stores is relative to the parent client area, which is itself offset
/// from the screen by the title bar and window frame. The geometry proof
/// converts into screen space with exactly this, which is what finally makes
/// the expected and the actual rectangle comparable.
pub(crate) fn parent_client_to_screen(parent: isize) -> (i32, i32) {
    let mut point = POINT { x: 0, y: 0 };
    // Fails on a destroyed window; (0, 0) is then the only answer available,
    // and the proof's `None` cases stop that reading as a match.
    let _ = unsafe { ClientToScreen(HWND(parent as *mut std::ffi::c_void), &mut point) };
    (point.x, point.y)
}

/// Where a child window actually is, in screen coordinates.
///
/// `GetWindowRect`, never a re-read of our own stored bounds. The whole point
/// is to ask Windows what it did with our instruction, independently of what
/// we believe we asked for — re-deriving it from `host.bounds` would compare a
/// number with itself and always agree, which is the exact illusion this
/// diagnostic exists to remove.
pub(crate) fn child_screen_rect(child: isize) -> Option<crate::browser::region::PhysicalRect> {
    if child == 0 {
        return None;
    }
    let mut rect = RECT::default();
    let read =
        unsafe { GetWindowRect(HWND(child as *mut std::ffi::c_void), &mut rect) };
    if read.is_err() {
        return None;
    }
    Some(crate::browser::region::PhysicalRect::new(
        rect.left,
        rect.top,
        (rect.right - rect.left).max(0) as u32,
        (rect.bottom - rect.top).max(0) as u32,
    ))
}

/// Collect every rectangle involved in placing the browser, in one comparable
/// space, and say whether they agree.
///
/// The acceptance measurement, as a single value. "The browser is clipped"
/// has been argued from screenshots, and screenshots cannot distinguish a CSS
/// problem from a coordinate-transform problem from a window-placement
/// problem. This returns all four rectangles plus the deltas, so the layer
/// that is wrong is identified by arithmetic rather than by opinion.
///
/// Read it like this:
///
/// * `delta` zero on every axis and the screenshot is still clipped →
///   geometry is exonerated; look at input routing or paint order.
/// * a non-zero `delta.x` or `delta.y` → the CSS→device→screen transform is
///   wrong, and `dom_css` versus `expected_screen` says which leg.
/// * `within_tolerance: null` → there is no child window to measure, so
///   nothing was proven.
pub fn geometry_proof(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    dom_css: CssRect,
    scale: f64,
) -> Result<super::super::region::GeometryProof, String> {
    let parent = parent_window(app)?;
    let platform_origin = on_ui_thread(app, "geometry", |platform| Ok(webview_origin(&platform)))?;
    let applied = *lock(&host.bounds);
    let child = lock(&host.active).and_then(|index| {
        lock(&host.tabs).get(index).map(|tab| tab.child)
    });
    // Screen offset of the parent client area, plus the webview's own origin
    // inside it: everything the CSS rect still has to cross.
    let (screen_x, screen_y) = parent_client_to_screen(parent);
    let expected_client = super::super::region::plan(
        dom_css,
        scale,
        client_viewport(parent)?,
        platform_origin,
    )
    .map_err(|error| error.code().to_string())?
    .bounds;
    let expected_screen = crate::browser::region::PhysicalRect::new(
        expected_client.x + screen_x,
        expected_client.y + screen_y,
        expected_client.width,
        expected_client.height,
    );
    let actual_screen = child.and_then(child_screen_rect);
    let (delta, within_tolerance) =
        super::super::region::compare_geometry(expected_screen, actual_screen);
    let proof = super::super::region::GeometryProof {
        dom_css: super::super::region::CssRectWire::from(dom_css),
        scale,
        expected_screen,
        applied_client: applied,
        actual_screen,
        delta,
        within_tolerance,
    };
    ai_trace(
        "browser-geometry-proof",
        format!(
            "dom_css={}x{}+{}+{} scale={scale} expected_screen={}x{}+{}+{} applied_client={}x{}+{}+{} actual_screen={} delta={} within_tolerance={:?}",
            proof.dom_css.width,
            proof.dom_css.height,
            proof.dom_css.x,
            proof.dom_css.y,
            expected_screen.width,
            expected_screen.height,
            expected_screen.x,
            expected_screen.y,
            applied.width,
            applied.height,
            applied.x,
            applied.y,
            proof.actual_screen
                .map(|r| format!("{}x{}+{}+{}", r.width, r.height, r.x, r.y))
                .unwrap_or_else(|| "none".to_string()),
            delta
                .map(|d| format!("dx={} dy={} dw={} dh={}", d.x, d.y, d.width, d.height))
                .unwrap_or_else(|| "none".to_string()),
            within_tolerance,
        ),
    );
    Ok(proof)
}

// ---- window creation ---------------------------------------------------

unsafe extern "system" fn child_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // The child exists to host a controller and to be positioned. It has no
    // behaviour of its own, so everything goes to the default handler.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

pub(crate) fn create_child(parent: isize) -> Result<isize, String> {
    let instance = unsafe { GetModuleHandleW(None) }
        .map_err(|error| format!("{HOST_CHILD_FAILED}: GetModuleHandleW: {error:?}"))?;
    let class = wide(CHILD_CLASS);
    // Registering the same class twice across a process is expected and
    // harmless, which is why the return value is deliberately ignored.
    unsafe {
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(child_window_proc),
            hInstance: HINSTANCE(instance.0),
            lpszClassName: PCWSTR(class.as_ptr()),
            ..Default::default()
        });
    }
    let title = wide("browser");
    // Created hidden and 1x1: the first real placement comes from React, and
    // a flash of browser in the wrong place is exactly what this architecture
    // exists to eliminate.
    let child = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            WINDOW_STYLE(WS_CHILD.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0),
            0,
            0,
            1,
            1,
            Some(HWND(parent as *mut std::ffi::c_void)),
            None,
            Some(HINSTANCE(instance.0)),
            None,
        )
    }
    .map_err(|error| format!("{HOST_CHILD_FAILED}: CreateWindowExW: {error:?}"))?;
    Ok(child.0 as isize)
}

// ---- small helpers -----------------------------------------------------

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

pub(crate) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) fn evaluate_params(expression: &str) -> String {
    format!(
        r#"{{"expression":{},"returnByValue":true,"awaitPromise":true}}"#,
        json_string(expression)
    )
}

pub(crate) fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Pull `url` and `title` back out of a `Runtime.evaluate` result.
///
/// `Runtime.evaluate` with `returnByValue` answers with the value *JSON-encoded
/// inside* the result, so this has to unwrap two layers. Both are parsed with
/// `serde_json` rather than by scanning for `"url":`: the inner payload is a
/// quoted string whose own quotes are escaped, so a textual search for
/// `"url":` does not match the escaped `\"url\":` that is actually there — and
/// a scan that quietly returns nothing would report an empty URL on every
/// status poll, which looks exactly like a browser that failed to navigate.
pub(crate) fn split_document(raw: &str) -> (Option<String>, Option<String>) {
    let response: serde_json::Value = match serde_json::from_str(raw) {
        Ok(value) => value,
        Err(_) => return (None, None),
    };
    let inner = match response
        .get("result")
        .and_then(|result| result.get("value"))
        .and_then(|value| value.as_str())
    {
        Some(text) => text,
        None => return (None, None),
    };
    let document: serde_json::Value = match serde_json::from_str(inner) {
        Ok(value) => value,
        Err(_) => return (None, None),
    };
    (
        document
            .get("url")
            .and_then(|value| value.as_str())
            .map(str::to_string),
        document
            .get("title")
            .and_then(|value| value.as_str())
            .map(str::to_string),
    )
}

