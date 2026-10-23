use super::ui_thread::*;
use super::tab::*;
use super::shared_core::*;
use super::win32::*;
use super::lifecycle::*;
use super::placement_cdp::*;
use super::*;

pub fn destroy(host: &Arc<Shared>, app: &tauri::AppHandle) -> Result<(), String> {
    let captured = Arc::clone(host);
    on_ui_thread(app, "destroy", move |_platform| {
        let mut tabs = lock(&captured.tabs);
        // The epoch moves first: any creation callback still in flight
        // arrives under a stale epoch and tears its newcomer down instead
        // of storing it into a world that no longer has an environment.
        // Its registry entry is cleared with it, so the callback reads
        // "gone" and takes the destroy path through the same decision.
        *lock(&captured.epoch) += 1;
        lock(&captured.creations).clear();
        // The UI thread releases what it owns: every controller is closed
        // on the apartment that created it, and the environment is dropped
        // here too — its `Release` runs on the creating thread, which is
        // the only place it is legal.
        let controllers = with_ui("destroy", |ui| {
            let controllers: Vec<ICoreWebView2Controller> =
                ui.controllers.values().cloned().collect();
            ui.controllers.clear();
            ui.env = None;
            Ok(controllers)
        })?;
        for tab in tabs.drain(..) {
            unsafe {
                if tab.child != 0 {
                    let _ = DestroyWindow(HWND(tab.child as *mut std::ffi::c_void));
                }
            }
        }
        for controller in controllers {
            unsafe {
                let _ = controller.Close();
            }
        }
        *lock(&captured.active) = None;
        *lock(&captured.visible) = false;
        *lock(&captured.env_ready) = false;
        *lock(&captured.app_handle) = None;
        // The new generation owns a fresh registry: no completed download
        // or waiting prompt from the old browser addresses anything now.
        lock(&captured.downloads).clear();
        lock(&captured.attention).clear();
        ai_trace("browser-env-stage", "destroy: controllers closed, environment released on the UI thread");
        Ok(())
    })?;
    // A new generation and a new view: nothing any panel cached about the
    // old browser — tabs, URLs, titles — addresses anything anymore.
    note_session(host);
    note_view(host);
    note_readiness(host, ReadinessEvent::Destroyed);
    Ok(())
}

// ---- native events (Phase 5) ------------------------------------------

/// Subscribe the native event layer to one tab's webview.
///
/// Called once per controller, on the UI thread that created it. WebView2
/// delivers every event on the creating thread, so this is also the only
/// thread the callbacks can assume. Each handler is retained in the
/// UI-thread pool; the webview holds its own reference either way, so the
/// pool is a safety net, not the subscription's lifetime.
///
/// The callbacks do the minimum the engine requires and never block: no CDP,
/// no dispatch back to this thread (which would deadlock the message pump),
/// no filesystem walks beyond the destination the hook must set. Navigation
/// updates the tab cache and republishes the view; a popup hands tab
/// creation to a worker thread; a download records itself and sets its
/// destination; a permission applies the policy and, when sensitive, marks
/// the tab as waiting for the human.
pub(crate) fn subscribe_tab_events(
    controller: &ICoreWebView2Controller,
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab_id: &str,
) {
    let core = match unsafe { controller.CoreWebView2() } {
        Ok(core) => core,
        Err(error) => {
            ai_trace(
                "browser-event",
                format!("subscribe failed: no core for {tab_id}: {error:?}"),
            );
            return;
        }
    };

    // NavigationStarting: record the target, mark the tab loading.
    let started_host = Arc::clone(host);
    let started_app = app.clone();
    let started_tab = tab_id.to_string();
    let mut token = 0i64;
    let started = NavigationStartingEventHandler::create(Box::new(move |_sender, args| {
        if let Some(args) = args {
            let mut raw = PWSTR::null();
            if unsafe { args.Uri(&mut raw) }.is_ok() {
                let url = take_pwstr(raw);
                note_navigation_started(&started_host, &started_app, &started_tab, &url);
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = core.add_NavigationStarting(&started, &mut token);
    }
    retain_handler(Box::new(started));

    // NavigationCompleted: ready or failed. The URL was recorded at start.
    let done_host = Arc::clone(host);
    let done_app = app.clone();
    let done_tab = tab_id.to_string();
    let mut done_token = 0i64;
    let done = NavigationCompletedEventHandler::create(Box::new(move |_sender, args| {
        let success = match args {
            Some(args) => {
                let mut ok = BOOL(0);
                unsafe { args.IsSuccess(&mut ok) }.is_ok() && ok.as_bool()
            }
            None => false,
        };
        note_navigation_completed(&done_host, &done_app, &done_tab, success);
        Ok(())
    }));
    unsafe {
        let _ = core.add_NavigationCompleted(&done, &mut done_token);
    }
    retain_handler(Box::new(done));

    // DocumentTitleChanged: read the title off the sender.
    let title_host = Arc::clone(host);
    let title_app = app.clone();
    let title_tab = tab_id.to_string();
    let mut title_token = 0i64;
    let title = DocumentTitleChangedEventHandler::create(Box::new(move |sender, _args| {
        if let Some(sender) = sender {
            let mut raw = PWSTR::null();
            if unsafe { sender.DocumentTitle(&mut raw) }.is_ok() {
                let title = take_pwstr(raw);
                note_title(&title_host, &title_app, &title_tab, &title);
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = core.add_DocumentTitleChanged(&title, &mut title_token);
    }
    retain_handler(Box::new(title));

    // NewWindowRequested: the same browser, never an external popup.
    let popup_host = Arc::clone(host);
    let popup_app = app.clone();
    let mut popup_token = 0i64;
    let popup = NewWindowRequestedEventHandler::create(Box::new(move |_sender, args| {
        if let Some(args) = args {
            let mut raw = PWSTR::null();
            let url = if unsafe { args.Uri(&mut raw) }.is_ok() {
                take_pwstr(raw)
            } else {
                String::new()
            };
            let mut user_initiated = BOOL(0);
            let _ = unsafe { args.IsUserInitiated(&mut user_initiated) };
            // Handled unconditionally: WebView2 must not open its own
            // window. The route is pinned by a test in `events.rs`.
            let _ = unsafe { args.SetHandled(true) };
            let _ = events::route_new_window(Some(url.as_str()), user_initiated.as_bool());
            // Creation must NOT run on this thread: it dispatches back to
            // the UI thread and this callback IS the UI thread, so waiting
            // here would deadlock the pump. A worker does it and the tab
            // appears when the controller lands.
            let tab_host = Arc::clone(&popup_host);
            let tab_app = popup_app.clone();
            std::thread::spawn(move || {
                let target = if url.is_empty() { None } else { Some(url.as_str()) };
                let _ = create_tab(&tab_host, &tab_app, target);
            });
        }
        Ok(())
    }));
    unsafe {
        let _ = core.add_NewWindowRequested(&popup, &mut popup_token);
    }
    retain_handler(Box::new(popup));

    // PermissionRequested: policy for safe kinds, the human for sensitive.
    let perm_host = Arc::clone(host);
    let perm_app = app.clone();
    let perm_tab = tab_id.to_string();
    let mut perm_token = 0i64;
    let permission = PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
        if let Some(args) = args {
            let mut kind_raw = COREWEBVIEW2_PERMISSION_KIND(0);
            let _ = unsafe { args.PermissionKind(&mut kind_raw) };
            let mut user_initiated = BOOL(0);
            let _ = unsafe { args.IsUserInitiated(&mut user_initiated) };
            let kind = events::permission_kind_name(kind_raw.0);
            let decision = events::decide_permission(kind, user_initiated.as_bool());
            let state = match decision {
                PermissionDecision::Allow => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                PermissionDecision::Deny => COREWEBVIEW2_PERMISSION_STATE_DENY,
                PermissionDecision::AskUser => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
            };
            let _ = unsafe { args.SetState(state) };
            ai_trace(
                "browser-permission",
                format!("{kind} -> {decision:?}"),
            );
            if decision == PermissionDecision::AskUser {
                note_attention(
                    &perm_host,
                    &perm_app,
                    &perm_tab,
                    Some(AttentionKind::Permission),
                );
            }
        }
        Ok(())
    }));
    unsafe {
        let _ = core.add_PermissionRequested(&permission, &mut perm_token);
    }
    retain_handler(Box::new(permission));

    // DownloadStarting (ICoreWebView2_4): the real download pipeline.
    let core4 = match core.cast::<ICoreWebView2_4>() {
        Ok(core4) => core4,
        Err(error) => {
            ai_trace(
                "browser-download",
                format!("downloads unavailable (no ICoreWebView2_4): {error:?}"),
            );
            return;
        }
    };
    let dl_host = Arc::clone(host);
    let dl_app = app.clone();
    let dl_tab = tab_id.to_string();
    let mut dl_token = 0i64;
    let download = DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
        let Some(args) = args else { return Ok(()) };
        let operation = match unsafe { args.DownloadOperation() } {
            Ok(operation) => operation,
            Err(_) => return Ok(()),
        };
        let mut raw = PWSTR::null();
        let url = if unsafe { operation.Uri(&mut raw) }.is_ok() {
            take_pwstr(raw)
        } else {
            String::new()
        };
        // Our destination, before the engine picks one, and no browser
        // download UI: the product owns the shelf.
        let root = downloads::browser_download_root();
        let _ = std::fs::create_dir_all(&root);
        let filename = events::filename_from_uri(&url);
        let path = events::unique_download_path(&root, &filename, |candidate| {
            candidate.exists()
        });
        let _ = unsafe {
            args.SetResultFilePath(&HSTRING::from(path.to_string_lossy().as_ref()))
        };
        let _ = unsafe { args.SetHandled(true) };
        let id = next_download_id(&dl_host);
        let filename = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("download")
            .to_string();
        record_download(
            &dl_host,
            DownloadRecord {
                id: id.clone(),
                tab_id: dl_tab.clone(),
                url: url.clone(),
                filename,
                path: Some(path.to_string_lossy().to_string()),
                state: DownloadState::InProgress,
                bytes_received: 0,
                total_bytes: 0,
                error: None,
            },
        );
        subscribe_download_progress(&operation, &dl_host, &dl_app, &id, &url);
        emit_cached_host_state(&dl_host, &dl_app);
        Ok(())
    }));
    unsafe {
        let _ = core4.add_DownloadStarting(&download, &mut dl_token);
    }
    retain_handler(Box::new(download));

    ai_trace(
        "browser-event",
        format!("subscribed: navigation, title, popups, permissions, downloads for {tab_id}"),
    );
}

/// Observe one download operation until it settles.
///
/// `StateChanged` fires on every transition. The operation is queried for
/// real progress on this (UI) thread and only plain data reaches the
/// registry, so a completion on the command thread never touches COM.
pub(crate) fn subscribe_download_progress(
    operation: &ICoreWebView2DownloadOperation,
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    id: &str,
    url: &str,
) {
    let progress_host = Arc::clone(host);
    let progress_app = app.clone();
    let progress_id = id.to_string();
    let progress_url = url.to_string();
    let mut token = 0i64;
    let handler = StateChangedEventHandler::create(Box::new(move |sender, _args| {
        if let Some(operation) = sender {
            update_download_from_operation(
                &progress_host,
                &progress_app,
                &progress_id,
                &progress_url,
                &operation,
            );
        }
        Ok(())
    }));
    unsafe {
        let _ = operation.add_StateChanged(&handler, &mut token);
    }
    retain_handler(Box::new(handler));
}

/// Read the operation's truth into the registry and republish.
pub(crate) fn update_download_from_operation(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    id: &str,
    url: &str,
    operation: &ICoreWebView2DownloadOperation,
) {
    let mut state_raw = COREWEBVIEW2_DOWNLOAD_STATE(0);
    let _ = unsafe { operation.State(&mut state_raw) };
    let state = events::download_state_of(state_raw.0);
    let mut bytes = 0i64;
    let _ = unsafe { operation.BytesReceived(&mut bytes) };
    let mut total = 0i64;
    let _ = unsafe { operation.TotalBytesToReceive(&mut total) };
    let mut result = PWSTR::null();
    let path = if unsafe { operation.ResultFilePath(&mut result) }.is_ok() {
        Some(take_pwstr(result))
    } else {
        None
    };
    let error = if state == DownloadState::Interrupted {
        let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON(0);
        let _ = unsafe { operation.InterruptReason(&mut reason) };
        Some(format!("interrupted (reason {})", reason.0))
    } else {
        None
    };
    {
        let mut downloads = lock(&host.downloads);
        if let Some(record) = downloads.iter_mut().find(|record| record.id == id) {
            record.state = state;
            record.bytes_received = bytes;
            record.total_bytes = total;
            if let Some(path) = path {
                record.path = Some(path);
            }
            record.error = error;
        } else if let Some(record) = downloads.iter_mut().rev().find(|record| {
            !record.url.is_empty() && record.url == url
        }) {
            // A `StateChanged` that outran its `DownloadStarting` record.
            record.state = state;
            record.bytes_received = bytes;
            record.total_bytes = total;
            record.error = error;
        }
    }
    emit_cached_host_state(host, app);
}

/// Record the target and republish the view.
pub(crate) fn note_navigation_started(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab_id: &str,
    url: &str,
) {
    {
        let mut tabs = lock(&host.tabs);
        if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
            tab.note_navigation_started(url);
        }
    }
    note_view(host);
    emit_cached_host_state(host, app);
}

/// Mark the tab ready or failed and republish.
///
/// A download aborts the navigation it was triggered from, so WebView2
/// reports "navigation failed" for a request that in fact succeeded as a
/// file. When the tab has a live download record, that failure is not a
/// broken page and must not paint the tab as one — a real browser does not
/// show an error for clicking a download link.
pub(crate) fn note_navigation_completed(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab_id: &str,
    success: bool,
) {
    let downloading = lock(&host.downloads)
        .iter()
        .any(|record| record.tab_id == tab_id && record.state != DownloadState::Interrupted);
    {
        let mut tabs = lock(&host.tabs);
        if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
            tab.note_navigation_completed(success || downloading);
        }
    }
    note_view(host);
    emit_cached_host_state(host, app);
}

/// Record a title change and republish.
pub(crate) fn note_title(host: &Arc<Shared>, app: &tauri::AppHandle, tab_id: &str, title: &str) {
    if title.trim().is_empty() {
        return;
    }
    {
        let mut tabs = lock(&host.tabs);
        if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == tab_id) {
            tab.note_title(title);
        }
    }
    note_view(host);
    emit_cached_host_state(host, app);
}

/// Set or clear a tab's waiting-for-human marker, and republish.
pub(crate) fn note_attention(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab_id: &str,
    kind: Option<AttentionKind>,
) {
    match kind {
        Some(kind) => {
            lock(&host.attention).insert(tab_id.to_string(), kind);
        }
        None => {
            lock(&host.attention).remove(tab_id);
        }
    }
    note_view(host);
    emit_cached_host_state(host, app);
}

/// Mint a download id. Monotonic, never reused.
pub(crate) fn next_download_id(host: &Arc<Shared>) -> String {
    let seq = host
        .download_seq
        .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        + 1;
    format!("dl-{seq}")
}

/// Upsert one download record.
pub(crate) fn record_download(host: &Arc<Shared>, record: DownloadRecord) {
    let mut downloads = lock(&host.downloads);
    if let Some(existing) = downloads.iter_mut().find(|entry| entry.id == record.id) {
        *existing = record;
    } else {
        downloads.push(record);
    }
}

/// The view a native event can publish without a single CDP round trip.
///
/// `session_info` probes the active tab, which is illegal inside an event
/// callback (the probe dispatches back to this thread). This reads only the
/// cache the event just wrote, which is exactly the data the panel needs.
pub fn session_info_cached(host: &Arc<Shared>, _app: &tauri::AppHandle) -> HostSessionInfo {
    let profile = lock(&host.profile)
        .as_ref()
        .map(|path| path.to_string_lossy().to_string());
    let bounds = *lock(&host.bounds);
    let visible = *lock(&host.visible);
    let session_generation = host
        .session_generation
        .load(std::sync::atomic::Ordering::SeqCst);
    let view_seq = host.view_seq.load(std::sync::atomic::Ordering::SeqCst);
    let active = active_tab_id(host);
    let waiting_for_user = active
        .as_deref()
        .map(|id| lock(&host.attention).contains_key(id))
        .unwrap_or(false);
    if active.is_none() {
        return HostSessionInfo {
            live: false,
            child_handle: None,
            profile_dir: profile,
            bounds,
            visible: false,
            url: None,
            title: None,
            readiness: BrowserReadiness::Closed,
            session_generation,
            view_seq,
            tabs: Vec::new(),
            active_tab_id: None,
            waiting_for_user: false,
        };
    }
    let active_id = active.clone().unwrap_or_default();
    let (url, title) = {
        let tabs = lock(&host.tabs);
        tabs.iter()
            .find(|tab| tab.id == active_id)
            .map(|tab| (tab.url.clone(), tab.title.clone()))
            .unwrap_or((None, None))
    };
    HostSessionInfo {
        live: true,
        child_handle: active_child(host),
        profile_dir: profile,
        bounds,
        visible,
        url,
        title,
        readiness: *lock(&host.readiness),
        session_generation,
        view_seq,
        tabs: cached_tabs(host, Some(&active_id)),
        active_tab_id: active,
        waiting_for_user,
    }
}

/// Announce the cached view. Never fails the event that produced it.
pub(crate) fn emit_cached_host_state(host: &Arc<Shared>, app: &tauri::AppHandle) {
    let _ = app.emit("octavius://browser-host-state", session_info_cached(host, app));
}

/// Every download the engine has announced, newest last. Plain data.
pub fn downloads_snapshot(host: &Arc<Shared>) -> Vec<DownloadRecord> {
    lock(&host.downloads).clone()
}

/// Whether the active tab is waiting on the human.
pub fn waiting_for_user(host: &Arc<Shared>) -> bool {
    active_tab_id(host)
        .map(|id| lock(&host.attention).contains_key(&id))
        .unwrap_or(false)
}

/// A tab's cached URL. See [`super::BrowserHost::tab_url`].
pub fn tab_url(host: &Arc<Shared>, tab: &str) -> Option<String> {
    lock(&host.tabs)
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.url.clone())
}

/// A tab's cached title. See [`super::BrowserHost::tab_title`].
pub fn tab_title(host: &Arc<Shared>, tab: &str) -> Option<String> {
    lock(&host.tabs)
        .iter()
        .find(|entry| entry.id == tab)
        .and_then(|entry| entry.title.clone())
}

// ---- human input observation (Phase 7) --------------------------------

thread_local! {
    /// Child window → host, for the subclass proc. The proc runs on the UI
    /// thread that installed it, so a thread-local table is the only place
    /// the mapping can live (a `Shared` cannot be recovered from an HWND).
    static INPUT_HOSTS: RefCell<HashMap<isize, Arc<Shared>>> = RefCell::new(HashMap::new());
}

/// Install the human-input observer on one child window.
///
/// Best-effort and non-fatal: if the subclass cannot be installed, human
/// input is simply not detected from native messages — which is the state
/// before Phase 7, and never a reason to fail a browser that works.
pub(crate) fn install_input_observer(child: isize, host: &Arc<Shared>) {
    if child == 0 {
        return;
    }
    INPUT_HOSTS.with(|map| {
        map.borrow_mut().insert(child, Arc::clone(host));
    });
    let installed = unsafe {
        SetWindowSubclass(
            HWND(child as *mut std::ffi::c_void),
            Some(input_subclass_proc),
            INPUT_SUBCLASS_ID,
            0,
        )
    };
    ai_trace(
        "browser-ownership",
        format!("input observer installed={} child={child}", installed.as_bool()),
    );
}

/// One subclass id for the process; the HWND is the key.
const INPUT_SUBCLASS_ID: usize = 0x4F43_5441;

/// Classify a native input message and feed it to the monitor.
///
/// Never swallows the message: the WebView2 child must still receive every
/// click and keypress exactly as before. This only *observes*.
unsafe extern "system" fn input_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    let signal = match msg {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_KEYDOWN
        | WM_SYSKEYDOWN | WM_PASTE => Some(InputSignal::Deliberate),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_MOUSEMOVE => Some(InputSignal::Incidental),
        _ => None,
    };
    if let Some(signal) = signal {
        let host = INPUT_HOSTS.with(|map| map.borrow().get(&(hwnd.0 as isize)).cloned());
        if let Some(host) = host {
            note_input_signal(&host, signal);
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// Feed one signal to the monitor. A promoted human action bumps the
/// sequence the runtime watches, and republishes the view so the panel shows
/// the new owner as soon as the runtime applies it.
pub(crate) fn note_input_signal(host: &Arc<Shared>, signal: InputSignal) {
    let attribution = lock(&host.interaction).observe(signal, std::time::Instant::now());
    if attribution == interaction::Attribution::Human {
        host.human_seq
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        ai_trace(
            "browser-ownership",
            "human input detected: the tab is the user's",
        );
        note_view(host);
    }
}

/// Tell the monitor an agent command is starting, so its own synthetic
/// input cannot be mistaken for a person's.
pub fn note_agent_action(host: &Arc<Shared>) {
    lock(&host.interaction).note_agent_action(std::time::Instant::now());
}

/// The number of promoted human actions. The runtime compares it to its
/// last-seen value to notice a takeover it has not applied yet.
pub fn human_seq(host: &Arc<Shared>) -> u64 {
    host.human_seq.load(std::sync::atomic::Ordering::SeqCst)
}

// ---- UI-thread helpers -------------------------------------------------

/// Apply a plan to the active tab. The clamp already happened in
/// [`region::plan`], so this never has to reason about what "outside the
/// window" means. Inactive tabs stay hidden; they take over the region when
/// switched to.
pub(crate) fn apply_plan(host: &Arc<Shared>, plan: RegionPlan) -> Result<(), String> {
    if !plan.visible {
        // Degenerate region: hide, keep the last bounds. The stored geometry
        // is what a later re-show lands on.
        return apply_visible(host, false);
    }
    let bounds = plan.bounds;
    let active = active_tab(host);
    if let Some((child, controller)) = active {
        let rect = RECT {
            left: bounds.x,
            top: bounds.y,
            right: bounds.x + bounds.width as i32,
            bottom: bounds.y + bounds.height as i32,
        };
        unsafe {
                // WebView2 consults BOTH the window and the controller's own
                // visibility flag, and only the hide path ever set the flag.
                // A newly created tab was therefore shown as an HWND while its
                // controller stayed invisible: the page rendered nowhere, and
                // because an invisible controller has no focused document, an
                // Enter press did nothing at all. Search typed into the box,
                // Enter was dispatched, and the URL never changed.
                let _ = controller.SetIsVisible(true);
                let _ = controller.SetBounds(rect);
            let _ = SetWindowPos(
                HWND(child as *mut std::ffi::c_void),
                Some(HWND_TOP),
                bounds.x,
                bounds.y,
                bounds.width as i32,
                bounds.height as i32,
                SWP_NOACTIVATE,
            );
            let _ = ShowWindow(HWND(child as *mut std::ffi::c_void), SW_SHOWNOACTIVATE);
        }
    }
    *lock(&host.bounds) = bounds;
    *lock(&host.visible) = true;
    Ok(())
}

