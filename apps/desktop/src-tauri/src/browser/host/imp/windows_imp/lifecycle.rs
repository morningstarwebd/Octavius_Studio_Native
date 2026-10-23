use super::ui_thread::*;
use super::tab::*;
use super::shared_core::*;
use super::win32::*;
use super::placement_cdp::*;
use super::events_sync::*;
use super::*;

pub fn ensure(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    profile: PathBuf,
) -> Result<(), String> {
    let _gate = lock(&host.gate);
    *lock(&host.app_handle) = Some(app.clone());
    if is_live(host) {
        // Already live. This is the path a React remount takes, and taking
        // it without touching any controller is the entire point: the
        // session must survive the panel being closed and reopened.
        return Ok(());
    }
    // Creation begins. From here on every stage is recorded, because a
    // first open that fails must be able to say WHERE it failed — "the
    // browser is black" is not a diagnosis.
    note_readiness(host, ReadinessEvent::EnsureStarted);
    // COM is initialized on the UI thread inside `on_ui_thread`, where the
    // WebView2 objects are actually created — never here. Initializing the
    // *command* thread's apartment did nothing for the creation call and
    // hid which thread the failure belonged to.
    *lock(&host.profile) = Some(profile.clone());
    // The profile dir rides along on every environment failure: it is the
    // one piece of state that survives app restarts *and* rebuilds (it
    // lives under app-data, not target/), so a poisoned profile — stale
    // lock, half-written Default/ — fails identically forever while
    // looking like a runtime problem. Naming it tells the human exactly
    // which folder to move aside.
    //
    // ONE bounded self-heal before giving up, because a poisoned profile is
    // otherwise permanent and indistinguishable from a broken install. The
    // external Chromium had exactly this (`quarantine_default_profile`,
    // reproduced 3/3: a real profile killed launch, a fresh one did not), and
    // losing it with the worker would have been a silent robustness
    // regression rather than a removal.
    //
    // The distinction that matters: this must NOT touch a profile on the way
    // to `HOST_RUNTIME_BROKEN`. A missing runtime fails identically on a
    // pristine directory, so quarantining there would rename the user's
    // cookies for nothing — and cookies are the session.
    let mut quarantined = false;
    let environment = loop {
        match ensure_environment(host, app, &profile) {
            Ok(()) => break Ok(()),
            Err(error) => {
                let runtime_broken = error.starts_with(HOST_RUNTIME_BROKEN);
                if quarantined || runtime_broken || !quarantine_profile(&profile) {
                    break Err(format!("{error} profile={}", profile.display()));
                }
                quarantined = true;
            }
        }
    };
    environment?;
    create_tab_inner(host, app, None)?;
    // The host just transitioned dead→live: a new session generation, and
    // the first view of it. Panels holding a previous generation must drop
    // everything they cached about the old browser.
    note_session(host);
    note_view(host);
    if is_live(host) {
        note_readiness(host, ReadinessEvent::HostLive);
        Ok(())
    } else {
        note_readiness(host, ReadinessEvent::HostFailed);
        Err(format!(
            "{HOST_CONTROLLER_FAILED}: the embedded browser did not come up"
        ))
    }
}

/// `REGDB_E_CLASSNOTREG`: WebView2's COM class is not registered.
const REGDB_E_CLASSNOTREG: u32 = 0x8004_0154;
/// `REGDB_E_IIDNOTREG`: WebView2's COM interface is not registered.
const REGDB_E_IIDNOTREG: u32 = 0x8004_0155;

/// Classify a WebView2 environment-creation failure.
///
/// Registration HRESULTs mean the WebView2 Runtime cannot be activated in
/// this process at all — missing/corrupt runtime registration, or a
/// pending OS update holding it. Three identical failures in a row are the
/// signature: the same call will keep failing until something *outside*
/// the process changes. Those get `HOST_RUNTIME_BROKEN`, whose message
/// names the remedy and tells the caller not to retry; everything else
/// keeps `HOST_ENV_FAILED`.
///
/// One caveat, kept from the `0x80040155` production trace: when the
/// loader query (`runtime_version`) answers, the runtime is present, so a
/// registration HRESULT from *creation* is evidence about our call — its
/// thread, its apartment, its state — not about the install. The staged
/// `browser-env-stage` traces (dispatch → create-call → callback →
/// thread-local store) exist to tell those two apart.
pub(crate) fn classify_environment_error(error: &windows::core::Error) -> String {
    let code = error.code().0 as u32;
    if code == REGDB_E_CLASSNOTREG || code == REGDB_E_IIDNOTREG {
        return format!(
            "{HOST_RUNTIME_BROKEN}: WebView2 refused to create its environment \
             (HRESULT {code:#X}): the WebView2 Runtime registration is broken or \
             missing in this process. Restart Octavius completely; if it persists, \
             restart Windows, then repair or reinstall the WebView2 Runtime. \
             Retrying browser_open without that changes nothing: {error:?}"
        );
    }
    format!("{HOST_ENV_FAILED}: {error:?}")
}

/// Installed WebView2 Runtime version, without creating an environment,
/// tab, or window — pure loader query, no UI thread involved.
///
/// The discriminator for `HOST_RUNTIME_BROKEN`: if this answers, the
/// runtime is present and activatable, so an environment failure is in
/// our call or our state (prime suspect: the user-data dir named on the
/// error); if this fails too, the runtime itself needs repair/reinstall.
pub fn runtime_version() -> Result<String, String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString;
    let mut version = windows::core::PWSTR::null();
    unsafe {
        GetAvailableCoreWebView2BrowserVersionString(
            windows::core::PCWSTR::null(),
            &mut version,
        )
    }
    .map_err(|error| {
        format!("{HOST_RUNTIME_BROKEN}: no WebView2 Runtime version answered ({error:?})")
    })?;
    if version.is_null() {
        return Err(format!(
            "{HOST_RUNTIME_BROKEN}: WebView2 answered with no version"
        ));
    }
    let text = unsafe { version.to_hstring() }.to_string();
    unsafe {
        windows::Win32::System::Com::CoTaskMemFree(Some(
            version.as_ptr() as *const std::ffi::c_void,
        ));
    }
    if text.trim().is_empty() {
        return Err(format!(
            "{HOST_RUNTIME_BROKEN}: WebView2 answered with a blank version"
        ));
    }
    Ok(text)
}

/// Move a poisoned browser profile aside so WebView2 can rebuild it.
///
/// **Renamed, never removed.** This is the user's machine and the directory
/// holds their cookies, logins and history. A quarantine they cannot undo is
/// data loss dressed as a fix.
///
/// Returns `false` when there is nothing to quarantine or the move failed,
/// which keeps the caller from looping. The one-shot guarantee lives in the
/// caller, not here: this function has no memory.
pub fn quarantine_profile(profile: &std::path::Path) -> bool {
    let default = profile.join("EBWebView");
    if !default.is_dir() {
        return false;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis())
        .unwrap_or(0);
    let target = profile.join(format!("EBWebView.quarantine-{stamp}"));
    match std::fs::rename(&default, &target) {
        Ok(()) => {
            crate::ai::trace::ai_trace(
                "browser-profile-quarantined",
                format!(
                    "moved={} to={} (cookies and logins only, reversible)",
                    default.display(),
                    target.display()
                ),
            );
            true
        }
        Err(error) => {
            crate::ai::trace::ai_trace(
                "browser-profile-quarantine-failed",
                format!("path={} err={error}", default.display()),
            );
            false
        }
    }
}

/// Create the environment once. Asynchronous by nature: the closure returns
/// immediately and the *calling* thread waits while the UI thread pumps.
///
/// The created environment is stored in UI-thread-local state by the
/// completion itself — it is born on the UI thread and never leaves it.
/// There is no marshalling step to fail: the `0x80040155` production trace
/// convicted exactly that step, so it no longer exists.
///
/// A failed `ensure` leaves no wedge behind: the UI state holds no
/// environment, no tabs exist, `is_live` is false and the gate is
/// released, so retrying is *safe*. Whether it is *useful* depends on the
/// failure — see [`classify_environment_error`]: registration failures
/// never clear by retrying the same call.
pub(crate) fn ensure_environment(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    profile: &PathBuf,
) -> Result<(), String> {
    let _ = std::fs::create_dir_all(profile);
    let dir = profile.to_string_lossy().to_string();

    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let captured = Arc::clone(host);
    ai_trace("browser-env-stage", "dispatch: environment creation entering the UI thread");
    on_ui_thread(app, "environment", move |_platform| {
        if with_ui("environment", |ui| Ok(ui.env.is_some()))? {
            ai_trace("browser-env-stage", "dispatch: environment already live on the UI thread");
            let _ = tx.send(Ok(()));
            return Ok(());
        }
        let wide = wide(&dir);
        let id = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let done = Arc::clone(&id);
        let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result: windows::core::Result<()>, env: Option<ICoreWebView2Environment>| {
                match (&result, &env) {
                    (Ok(()), Some(_)) => ai_trace(
                        "browser-env-stage",
                        "callback: creation reported Ok with an environment; storing it thread-locally",
                    ),
                    (Err(error), _) => ai_trace(
                        "browser-env-stage",
                        format!("callback: creation reported Err: {error:?}"),
                    ),
                    (Ok(()), None) => ai_trace(
                        "browser-env-stage",
                        "callback: creation reported Ok but returned no environment",
                    ),
                }
                let outcome = match (result, env) {
                    (Ok(()), Some(env)) => {
                        with_ui("environment completion", |ui| {
                            ui.env = Some(env);
                            Ok(())
                        })
                        .map(|_| {
                            *lock(&captured.env_ready) = true;
                            ai_trace(
                                "browser-env-stage",
                                "stored: environment is live on the UI thread; browser host live",
                            );
                        })
                    }
                    (Err(error), _) => Err(classify_environment_error(&error)),
                    (Ok(()), None) => {
                        Err(format!("{HOST_ENV_FAILED}: no environment was returned"))
                    }
                };
                complete_handler(done.load(std::sync::atomic::Ordering::SeqCst));
                let _ = tx.send(outcome);
                Ok(())
            },
        ));
        let create_result = unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                None,
                PCWSTR(wide.as_ptr()),
                None,
                &handler,
            )
        };
        match &create_result {
            Ok(()) => ai_trace(
                "browser-env-stage",
                "create-call: dispatched to WebView2; waiting for the completion callback",
            ),
            Err(error) => ai_trace(
                "browser-env-stage",
                format!("create-call: WebView2 refused synchronously: {error:?}"),
            ),
        }
        create_result.map_err(|error| classify_environment_error(&error))?;
        // Parked *after* the call: WebView2 takes its own reference before
        // returning, so moving our reference into the keep-alive set cannot
        // race the completion.
        id.store(retain_handler(Box::new(handler)), std::sync::atomic::Ordering::SeqCst);
        Ok(())
    })?;
    wait(rx, HOST_CREATE_TIMEOUT_MS, "WebView2 environment")
}

/// Create one tab: a hidden `WS_CHILD` window plus a controller attached to
/// it, then make it active. The child starts hidden at 1x1; the first real
/// placement comes from `set_region`, so there is never a flash of browser
/// in the wrong place.
///
/// The tab id is minted on the calling thread *before* dispatch, so the UI
/// thread never invents identity — it stores the finished controller under
/// the id it was given. Gaps in the counter (a creation that failed after
/// minting) are harmless: ids are never reused by design.
///
/// Completion is callback-authoritative: the controller-creation callback
/// resolves the creation however late it arrives, and the 60s bound only
/// releases the caller. A late success is promoted into a live tab the
/// next `browser_open` adopts; a late arrival after `destroy` is torn
/// down. Nothing is ever silently left live while the caller believes it
/// failed.
///
/// Callers must hold `gate` when creating the *first* tab (see `ensure`);
/// later tabs are independent and need no serialisation.
pub(crate) fn create_tab_inner(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    url: Option<&str>,
) -> Result<String, String> {
    let parent = parent_window(app)?;
    *lock(&host.app_handle) = Some(app.clone());
    let id = {
        let mut next = lock(&host.next_tab);
        *next += 1;
        format!("tab-{}", *next)
    };
    let epoch = *lock(&host.epoch);
    lock(&host.creations).insert(id.clone(), CreationState::Creating);
    let (tx, rx) = mpsc::channel::<Result<isize, String>>();
    // Moved into the dispatch closure; `id` itself stays here for the
    // tab-table insert after the controller comes back.
    let dispatch_id = id.clone();
    let captured = Arc::clone(host);
    ai_trace("browser-env-stage", format!("controller-request: DISPATCHED tab={id}"));
    let dispatch = on_ui_thread(app, "tab", move |_platform| {
        let child = create_child(parent)?;
        let has_env = with_ui("tab", |ui| Ok(ui.env.is_some()))?;
        if !has_env {
            unsafe {
                let _ = DestroyWindow(HWND(child as *mut std::ffi::c_void));
            }
            let _ = tx.send(Err(format!("{HOST_ENV_FAILED}: no environment")));
            return Ok(());
        }
        let tab_id = dispatch_id.clone();
        let created = Arc::clone(&captured);
        let handler_id = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let done = Arc::clone(&handler_id);
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
            move |result: windows::core::Result<()>, ctl: Option<ICoreWebView2Controller>| {
                // Every arm owns its cleanup: a controller that is not
                // stored is closed and its window destroyed right here, so
                // no path — in-time, late, or torn-down — can orphan one.
                let outcome: Result<isize, String> = match (result, ctl) {
                    (Err(error), _) => Err(format!("{HOST_CONTROLLER_FAILED}: {error:?}")),
                    (Ok(()), None) => {
                        unsafe {
                            let _ = DestroyWindow(HWND(child as *mut std::ffi::c_void));
                        }
                        Err(format!("{HOST_CONTROLLER_FAILED}: no controller was returned"))
                    }
                    (Ok(()), Some(ctl)) => {
                        // The record is removed first: from here on, this
                        // callback owns the outcome, in-time or late.
                        let prior = lock(&created.creations).remove(&tab_id);
                        let in_time = matches!(prior, Some(CreationState::Creating));
                        let epoch_current = *lock(&created.epoch) == epoch;
                        let env_present =
                            with_ui("controller completion", |ui| Ok(ui.env.is_some()))
                                .unwrap_or(false);
                        if in_time && epoch_current && env_present {
                            // Subscribe BEFORE the controller moves into the
                            // store, from a clone that outlives the move.
                            // The callbacks are wired the moment the tab
                            // exists, so the very first navigation a page
                            // makes is observed rather than polled.
                            let events_ctl = ctl.clone();
                            ui_store_or_close(&tab_id, child, ctl, "controller completion")
                                .map(|_| {
                                    ai_trace(
                                        "browser-env-stage",
                                        format!("controller-callback: OK; controller-stored: {tab_id}"),
                                    );
                                    if let Some(app) = lock(&created.app_handle).clone() {
                                        subscribe_tab_events(
                                            &events_ctl,
                                            &created,
                                            &app,
                                            &tab_id,
                                        );
                                    }
                                    child
                                })
                        } else {
                            // Late, or the world moved on: decide, never orphan.
                            // A missing record means `destroy` cleared it —
                            // which also bumped the epoch, so the decision
                            // below destroys rather than promotes.
                            match decide_late_arrival(!in_time, epoch_current, env_present) {
                                LateDecision::Promote => {
                                    let events_ctl = ctl.clone();
                                    ui_store_or_close(&tab_id, child, ctl, "late controller arrival")
                                    .map(|_| {
                                        let mut tabs = lock(&created.tabs);
                                        if !tabs.iter().any(|tab| tab.id == tab_id) {
                                            tabs.push(Tab::new(
                                                tab_id.clone(),
                                                child,
                                                next_created_seq(&created),
                                            ));
                                            if lock(&created.active).is_none() {
                                                *lock(&created.active) = Some(tabs.len() - 1);
                                            }
                                        }
                                        drop(tabs);
                                        if let Some(app) = lock(&created.app_handle).clone() {
                                            subscribe_tab_events(
                                                &events_ctl,
                                                &created,
                                                &app,
                                                &tab_id,
                                            );
                                        }
                                        install_input_observer(child, &created);
                                        ai_trace(
                                            "browser-env-stage",
                                            format!("late controller promoted: {tab_id}; next browser_open adopts it"),
                                        );
                                        child
                                    })
                                }
                                LateDecision::DestroyNewcomer => {
                                    unsafe {
                                        let _ = ctl.Close();
                                        let _ = DestroyWindow(HWND(
                                            child as *mut std::ffi::c_void,
                                        ));
                                    }
                                    ai_trace(
                                        "browser-env-stage",
                                        format!("late controller destroyed: {tab_id} outlived its creation"),
                                    );
                                    Err(format!(
                                        "{HOST_CONTROLLER_FAILED}: {tab_id} was destroyed while its controller arrived"
                                    ))
                                }
                            }
                        }
                    }
                };
                complete_handler(done.load(std::sync::atomic::Ordering::SeqCst));
                let _ = tx.send(outcome);
                Ok(())
            },
        ));
        let create_result = with_ui("tab", |ui| {
            let environment = ui.env.as_ref().ok_or_else(|| {
                format!("{HOST_ENV_FAILED}: no environment")
            })?;
            unsafe {
                environment.CreateCoreWebView2Controller(
                    HWND(child as *mut std::ffi::c_void),
                    &handler,
                )
            }
            .map_err(|error| format!("{HOST_CONTROLLER_FAILED}: {error:?}"))
        });
        if let Err(error) = create_result {
            unsafe {
                let _ = DestroyWindow(HWND(child as *mut std::ffi::c_void));
            }
            return Err(error);
        }
        handler_id.store(retain_handler(Box::new(handler)), std::sync::atomic::Ordering::SeqCst);
        Ok(())
    });
    if let Err(error) = dispatch {
        // The request never reached WebView2: no callback can arrive, so
        // the record is removed rather than timed out.
        lock(&host.creations).remove(&id);
        return Err(error);
    }
    let outcome = match rx.recv_timeout(Duration::from_millis(HOST_CREATE_TIMEOUT_MS)) {
        Ok(outcome) => outcome,
        Err(_) => {
            // Timeout is not failure: mark it so the late callback
            // reconciles, then check once more for a callback that won
            // the race with the deadline.
            let marked = {
                let mut creations = lock(&host.creations);
                match creations.remove(&id) {
                    Some(CreationState::Creating) => {
                        creations.insert(id.clone(), CreationState::TimedOut);
                        true
                    }
                    _ => false,
                }
            };
            match rx.try_recv() {
                Ok(outcome) => outcome,
                Err(_) => {
                    if marked {
                        ai_trace(
                            "browser-env-stage",
                            format!("controller timed out: {id} still in flight; late arrival will be adopted"),
                        );
                    }
                    return Err(controller_timeout_message(&id));
                }
            }
        }
    };
    let child = outcome?;
    {
        let mut tabs = lock(&host.tabs);
        match tabs.iter().position(|tab| tab.id == id) {
            // Promoted while we waited: the late path already seated it.
            // Keep its seat — never steal focus from a tab that arrived
            // through adoption.
            Some(position) => {
                if lock(&host.active).is_none() {
                    *lock(&host.active) = Some(position);
                }
            }
            // The normal path: a fresh tab takes the active seat, exactly
            // as before.
            None => {
                tabs.push(Tab::new(id.clone(), child, next_created_seq(host)));
                *lock(&host.active) = Some(tabs.len() - 1);
            }
        }
    }
    // Observe human input on this tab's child window (Phase 7). Installed
    // before the tab can be shown, so the very first click is attributed.
    install_input_observer(child, host);
    if let Some(target) = url {
        // Best-effort: a tab that failed to navigate is still a tab, and the
        // caller learns about it on the first perceive.
        let _ = navigate(host, app, Some(id.as_str()), target);
    }
    // The new tab is active, so it owns the region immediately — placed on
    // the UI thread, where the controller lives. (This used to run inline
    // on the calling thread, which only worked because the controller was
    // marshalled out. It is not anymore.)
    let captured = Arc::clone(host);
    let _ = on_ui_thread(app, "place tab", move |_platform| {
        // Read the geometry into locals FIRST. Written inline, the two
        // `MutexGuard`s are temporaries of the whole `apply_plan(..)`
        // statement, so they would still be held when `apply_plan` reaches
        // `apply_visible` and does `*lock(&host.visible) = visible`. That is
        // a self-deadlock on a non-reentrant `Mutex`, on the UI thread,
        // which wedged every later dispatch in the process — the browser
        // looked permanently broken with no error anywhere.
        let bounds = *lock(&captured.bounds);
        let visible = *lock(&captured.visible);
        apply_plan(&captured, RegionPlan { bounds, visible })
    });
    // The tab exists and is seated; make it the keyboard target before the
    // caller starts typing into it. A newly created tab that is visible but
    // not focused accepts an Enter and ignores it.
    let seated = Arc::clone(host);
    let _ = on_ui_thread(app, "focus tab", move |_platform| {
        if let Some((child, controller)) = active_tab(&seated) {
            focus_child(child, &controller);
        }
        Ok(())
    });
    Ok(id)
}

pub fn create_tab(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    url: Option<&str>,
) -> Result<super::TabInfo, String> {
    let _gate = lock(&host.gate);
    if !*lock(&host.env_ready) {
        // Every outcome is announced, including this one. A refused request
        // that says nothing is indistinguishable from a request still in
        // flight, and the user is left waiting for a tab that will never
        // exist.
        let error = format!(
            "{HOST_ENV_FAILED}: the embedded browser is not running"
        );
        let _ = app.emit(
            "octavius://browser-tab-event",
            TabCreateEvent {
                kind: TabCreateKind::CreateFailed,
                tab: None,
                error: Some(error.clone()),
            },
        );
        return Err(error);
    }
    let id = match create_tab_inner(host, app, url) {
        Ok(id) => id,
        Err(error) => {
            let _ = app.emit(
                "octavius://browser-tab-event",
                TabCreateEvent {
                    kind: TabCreateKind::CreateFailed,
                    tab: None,
                    error: Some(error.clone()),
                },
            );
            return Err(error);
        }
    };
    note_view(host);
    let info = describe_tab(host, app, &id);
    let _ = app.emit(
        "octavius://browser-tab-event",
        TabCreateEvent {
            kind: TabCreateKind::Created,
            tab: Some(info.clone()),
            error: None,
        },
    );
    Ok(info)
}

pub fn switch_tab(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    id: &str,
) -> Result<super::TabInfo, String> {
    let index = tab_index(host, Some(id))?;
    let captured = Arc::clone(host);
    on_ui_thread(app, "switch tab", move |_platform| {
        *lock(&captured.active) = Some(index);
        // Only the active tab is ever visible. Inactive tabs keep their
        // controllers — and therefore their sessions — while hidden.
        let tabs = lock(&captured.tabs);
        for (position, tab) in tabs.iter().enumerate() {
            let _ = set_child_visible(tab.child, position == index);
        }
        if let Some(active) = tabs.get(index) {
            if let Some(controller) = ui_controller(&active.id) {
                let bounds = *lock(&captured.bounds);
                let rect = RECT {
                    left: bounds.x,
                    top: bounds.y,
                    right: bounds.x + bounds.width as i32,
                    bottom: bounds.y + bounds.height as i32,
                };
                unsafe {
                    let _ = controller.SetBounds(rect);
                    let _ = controller.SetIsVisible(*lock(&captured.visible));
                }
                focus_child(active.child, &controller);
            }
        }
        Ok(())
    })?;
    note_view(host);
    Ok(describe_tab(host, app, id))
}

pub fn close_tab(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    id: &str,
) -> Result<Vec<super::TabInfo>, String> {
    let index = tab_index(host, Some(id))?;
    let captured = Arc::clone(host);
    on_ui_thread(app, "close tab", move |_platform| {
        let mut tabs = lock(&captured.tabs);
        if index >= tabs.len() {
            return Ok(());
        }
        let tab = tabs.remove(index);
        // The window dies with the tab even if its controller is already
        // gone; the controller is closed when it exists.
        if let Some(controller) = with_ui("close tab", |ui| {
            Ok(ui.controllers.remove(&tab.id))
        })
        .unwrap_or(None)
        {
            unsafe {
                let _ = controller.Close();
            }
        }
        unsafe {
            if tab.child != 0 {
                let _ = DestroyWindow(HWND(tab.child as *mut std::ffi::c_void));
            }
        }
        let next = match *lock(&captured.active) {
            Some(current) if current == index => {
                if tabs.is_empty() {
                    None
                } else {
                    Some(index.min(tabs.len() - 1))
                }
            }
            Some(current) if current > index => Some(current - 1),
            other => other,
        };
        *lock(&captured.active) = next;
        // A surviving tab takes over the region; with no tabs left there is
        // nothing to show, and the host simply goes quiet.
        if let Some(position) = next {
            if let Some(shown) = tabs.get(position) {
                let _ = set_child_visible(shown.child, true);
                if let Some(controller) = ui_controller(&shown.id) {
                    let bounds = *lock(&captured.bounds);
                    let rect = RECT {
                        left: bounds.x,
                        top: bounds.y,
                        right: bounds.x + bounds.width as i32,
                        bottom: bounds.y + bounds.height as i32,
                    };
                    unsafe {
                        let _ = controller.SetBounds(rect);
                        let _ = controller.SetIsVisible(*lock(&captured.visible));
                    }
                }
            }
        }
        Ok(())
    })?;
    note_view(host);
    Ok(list_tabs(host, app))
}

/// Every tab, active first. Titles and URLs come from a CDP probe per tab;
/// a tab that does not answer keeps its id with no title, rather than
/// failing the whole listing.
pub fn list_tabs(host: &Arc<Shared>, app: &tauri::AppHandle) -> Vec<super::TabInfo> {
    let ids: Vec<String> = lock(&host.tabs).iter().map(|tab| tab.id.clone()).collect();
    let active = lock(&host.active).and_then(|index| ids.get(index).cloned());
    let mut ordered = ids.clone();
    if let Some(first) = active {
        ordered.sort_by_key(|id| if *id == first { 0 } else { 1 });
    }
    // Probe every tab: this is the command whose whole job is a fresh
    // listing. `session_info` is the one that must not.
    ordered
        .iter()
        .map(|id| describe_tab(host, app, id))
        .collect()
}

