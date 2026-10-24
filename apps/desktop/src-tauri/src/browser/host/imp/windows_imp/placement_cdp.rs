use super::ui_thread::*;
use super::tab::*;
use super::shared_core::*;
use super::win32::*;
use super::lifecycle::*;
use super::events_sync::*;
use super::*;

/// Show or hide one child window. The controller's own visibility flag is
/// set alongside, because WebView2 consults both.
pub(crate) fn set_child_visible(child: isize, visible: bool) -> Result<(), String> {
    if child == 0 {
        return Ok(());
    }
    unsafe {
        let _ = ShowWindow(
            HWND(child as *mut std::ffi::c_void),
            if visible { SW_SHOWNOACTIVATE } else { SW_HIDE },
        );
    }
    Ok(())
}

pub fn set_region(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    rect: CssRect,
    scale: f64,
) -> Result<RegionPlan, String> {
    let captured = Arc::clone(host);
    let parent = parent_window(app)?;
    on_ui_thread(app, "region", move |platform| {
        let viewport = client_viewport(parent)?;
        let origin = webview_origin(&platform);
        let plan = region::plan(rect, scale, viewport, origin)
            .map_err(|error| error.code().to_string())?;
        apply_plan(&captured, plan)?;
        Ok(plan)
    })
}

pub fn set_visible(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    visible: bool,
) -> Result<(), String> {
    let captured = Arc::clone(host);
    on_ui_thread(app, "visibility", move |_platform| apply_visible(&captured, visible))?;
    note_view(host);
    // Visibility is a lifecycle stage. Hiding deliberately changes nothing
    // (see the `Hidden` rule); showing advances when there are bounds to show.
    note_readiness(
        host,
        if visible { ReadinessEvent::Shown } else { ReadinessEvent::Hidden },
    );
    Ok(())
}

/// Give the active tab's controller keyboard focus.
///
/// Must run on the WebView2 UI thread: `SetFocus` is only meaningful for the
/// thread that owns the window, and `MoveFocus` is a controller call whose
/// COM object is UI-thread-local.
pub fn focus_active_tab(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
) -> Result<(), String> {
    let captured = Arc::clone(host);
    on_ui_thread(app, "focus", move |_platform| {
        match active_tab(&captured) {
            Some((child, controller)) => {
                focus_child(child, &controller);
                Ok(())
            }
            None => Err(format!(
                "{HOST_UNAVAILABLE}: the embedded browser has no live tab to focus"
            )),
        }
    })
}

/// Placement and visibility decided together, in one dispatch.
///
/// Ordering is the whole point and it is deliberate:
///
/// 1. Plan first, on the UI thread, so the viewport and the webview origin
///    used to convert the rectangle are the same ones the placement is
///    measured against.
/// 2. Apply the plan. A degenerate plan hides and keeps the stored bounds.
/// 3. Apply the *requested* visibility last, so it always wins.
///
/// Step 3 is why this is not just `set_region` followed by `set_visible`. In
/// that pair a show could land before the new bounds and put the window back
/// at the old rectangle; here the two cannot be observed apart.
pub fn set_surface(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    rect: CssRect,
    scale: f64,
    visible: bool,
) -> Result<SurfacePlacement, String> {
    let captured = Arc::clone(host);
    let requested = CssRectWire::from(rect);
    // `on_ui_thread` consumes the handle it dispatches on, and the closure
    // needs its own to ask for the parent window.
    let closure_app = app.clone();
    let placement = on_ui_thread(app, "surface", move |platform| {
        let viewport = client_viewport(parent_window(&closure_app)?)?;
        let origin = webview_origin(&platform);
        let plan = region::plan(rect, scale, viewport, origin)
            .map_err(|error| error.code().to_string())?;
        apply_plan(&captured, plan)?;
        // The caller knows whether the panel is on screen. Honouring it here
        // — after the plan, never before — is what makes the pair atomic.
        if visible != plan.visible {
            apply_visible(&captured, visible)?;
        }
        let applied = *lock(&captured.bounds);
        Ok(SurfacePlacement {
            requested,
            scale,
            plan,
            applied,
            visible: *lock(&captured.visible),
        })
    })?;
    // One structural mutation, one sequence bump: React sees the new
    // geometry as one coherent view rather than two half-applied ones.
    note_view(host);
    // And one readiness update, because geometry is a lifecycle stage, not
    // just a rectangle. A placement that lands advances the story;
    // visibility decides how far.
    note_readiness(host, ReadinessEvent::BoundsApplied);
    if placement.visible {
        note_readiness(host, ReadinessEvent::Shown);
    }
    ai_trace(
        "browser-surface",
        format!(
            "requested css={}x{}+{}+{} scale={scale} applied={}x{}+{}+{} visible={}",
            requested.width,
            requested.height,
            requested.x,
            requested.y,
            placement.applied.width,
            placement.applied.height,
            placement.applied.x,
            placement.applied.y,
            placement.visible,
        ),
    );
    Ok(placement)
}

pub fn cdp(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab: Option<&str>,
    method: &str,
    params: &str,
) -> Result<String, String> {
    cdp_for(host, app, tab, method, params, CdpPurpose::for_method(method))
}

/// A CDP call with a caller-chosen purpose, and therefore a caller-chosen
/// deadline.
pub fn cdp_for(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab: Option<&str>,
    method: &str,
    params: &str,
    purpose: CdpPurpose,
) -> Result<String, String> {
    let captured = Arc::clone(host);
    let label = method.to_string();
    let method_name = label.clone();
    let body = params.to_string();
    let wanted = tab.map(str::to_string);
    let priority = Priority::resolve(
        Priority::for_method(method),
        Priority::from_rank(
            captured
                .origin_floor
                .load(std::sync::atomic::Ordering::SeqCst),
        ),
    );
    // Fair admission BEFORE the dispatch, not after. Every request here ends
    // up on the one WebView2 UI thread, so a backlog of cheap-to-defer
    // perception reads would otherwise sit in front of the click or the Stop
    // the user was waiting on. Stop outranks everything, so the queue can
    // never be the reason the app looks frozen.
    let queue = queue_for(&captured, wanted.as_deref());
    let admission = queue.acquire(priority);
    ai_trace(
        "browser-cdp-stage",
        format!(
            "request created: {label} tab={} priority={priority:?} queued={}",
            wanted.as_deref().unwrap_or("active"),
            queue.waiting()
        ),
    );
    let (tx, rx) = mpsc::channel::<Result<String, String>>();
    let dispatched = on_ui_thread(app, "cdp", move |_platform| {
        ai_trace("browser-cdp-stage", format!("entering UI thread: {label}"));
        let controller = match resolve_controller(&captured, wanted.as_deref()) {
            Ok((_, controller)) => controller,
            Err(error) => {
                ai_trace(
                    "browser-cdp-stage",
                    format!("controller unresolved: {label} err={error}"),
                );
                let _ = tx.send(Err(error));
                return Ok(());
            }
        };
        let core = match unsafe { controller.CoreWebView2() } {
            Ok(core) => core,
            Err(error) => {
                ai_trace(
                    "browser-cdp-stage",
                    format!("core unavailable: {label} err={error:?}"),
                );
                let _ = tx.send(Err(format!("{HOST_CORE_FAILED}: {error:?}")));
                return Ok(());
            }
        };
        let reply = tx.clone();
        // Shared with the completion closure. A `Cell<u64>` would be
        // `Copy`, so `id.clone()` handed the callback an INDEPENDENT cell
        // that stayed 0 forever: every completion released handler id 0
        // (never a real id — the pool starts at 1) and the real handler was
        // never marked done. An `Arc<AtomicU64>` is genuinely shared, so the
        // completion now marks the handler it actually belongs to.
        let id = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let done = Arc::clone(&id);
        let named = label.clone();
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
            move |result: windows::core::Result<()>, json: String| {
                ai_trace(
                    "browser-cdp-stage",
                    format!(
                        "completion entered: {named} result={:?} bytes={} handler_id={}",
                        result.is_ok(),
                        json.len(),
                        done.load(std::sync::atomic::Ordering::SeqCst),
                    ),
                );
                // The UI-thread rule, in order: release the COM handler,
                // hand the raw string to the waiting command thread, and
                // return. Nothing that parses, scores, allocates a model or
                // touches a filesystem lock belongs in here — this closure
                // runs on the thread that must keep pumping messages, and
                // work added to it delays every other browser request plus
                // the editor's own repaint.
                let outcome = match result {
                    Ok(()) => Ok(json),
                    Err(error) => Err(format!("{named} failed: {error:?}")),
                };
                complete_handler(done.load(std::sync::atomic::Ordering::SeqCst));
                let sent = reply.send(outcome).is_ok();
                ai_trace(
                    "browser-cdp-stage",
                    format!("waiter resolved: {named} delivered={sent}"),
                );
                Ok(())
            },
        ));
        let dispatched = unsafe {
            core.CallDevToolsProtocolMethod(
                &HSTRING::from(label.as_str()),
                &HSTRING::from(body.as_str()),
                &handler,
            )
        };
        let retained = retain_handler(Box::new(handler));
        id.store(retained, std::sync::atomic::Ordering::SeqCst);
        ai_trace(
            "browser-cdp-stage",
            format!(
                "command dispatched: {label} accepted={} handler_id={retained}",
                dispatched.is_ok()
            ),
        );
        if let Err(error) = dispatched {
            let _ = tx.send(Err(format!("could not dispatch {label}: {error:?}")));
        }
        Ok(())
    });
    // Release admission on every path, including the dispatch-failure one.
    // Dropping the guard would also do it, but stating it here makes the
    // boundary obvious: the permit covers the wait below, not the dispatch.
    let outcome = match dispatched {
        Err(error) => Err(error),
        Ok(()) => wait_cancellable(
            host,
            rx,
            purpose.timeout_ms(),
            &format!("CDP {method_name} ({purpose:?})"),
        ),
    };
    // A completed round trip is proof the page is drivable. The transition
    // only advances from `Visible`, so probes that run while the child is
    // hidden — session listings, background tabs — cannot skip the browser
    // ahead to Interactive.
    if outcome.is_ok() {
        note_readiness(host, ReadinessEvent::PageAnswered);
    }
    ai_trace(
        "browser-cdp-stage",
        format!(
            "request settled: {method_name} ok={} priority={priority:?} purpose={purpose:?} (waited up to {}ms)",
            outcome.is_ok(),
            purpose.timeout_ms()
        ),
    );
    admission.done();
    outcome
}

pub fn navigate(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab: Option<&str>,
    url: &str,
) -> Result<(), String> {
    let captured = Arc::clone(host);
    let target = url.to_string();
    let wanted = tab.map(str::to_string);
    on_ui_thread(app, "navigate", move |_platform| {
        let (index, controller) = resolve_controller(&captured, wanted.as_deref())?;
        let core = unsafe { controller.CoreWebView2() }
            .map_err(|error| format!("{HOST_CORE_FAILED}: {error:?}"))?;
        // Mark the tab loading *before* dispatching, and on failure roll it
        // back to `Error`. The title is deliberately left alone: a tab keeps
        // showing the document it is leaving until the new one commits, which
        // is what stops the strip blanking on every click.
        if let Some(tab) = lock(&captured.tabs).get_mut(index) {
            tab.state = TabState::Loading;
        }
        match unsafe { core.Navigate(&HSTRING::from(target.as_str())) } {
            Ok(_) => Ok(()),
            Err(error) => {
                if let Some(tab) = lock(&captured.tabs).get_mut(index) {
                    tab.state = TabState::Error;
                }
                Err(format!("navigate failed: {error:?}"))
            }
        }
    })?;
    note_view(host);
    Ok(())
}

pub fn session_info(host: &Arc<Shared>, app: &tauri::AppHandle) -> HostSessionInfo {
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
    if active.is_none() {
        return HostSessionInfo {
            live: false,
            child_handle: None,
            profile_dir: profile,
            bounds,
            visible: false,
            url: None,
            title: None,
            session_generation,
            view_seq,
            tabs: Vec::new(),
            active_tab_id: None,
            // No controller at all: Closed is the only honest stage,
            // whatever the rest of the record says.
            readiness: BrowserReadiness::Closed,
            waiting_for_user: false,
        };
    }
    // One probe, for the active tab only — and its answer is cached onto the tab
    // record, so every *inactive* tab is rendered from the cache rather than
    // from `None`. Before the cache existed this line built `title: None`
    // for every non-active tab, and React, which must not invent tab state,
    // fell back to the raw id: that is where "tab-1" and "tab-2" in the tab
    // strip came from.
    let active_id = active.clone().unwrap_or_default();
    let waiting_for_user = lock(&host.attention).contains_key(&active_id);
    let info = describe_tab(host, app, &active_id);
    let tabs = cached_tabs(host, Some(&active_id));
    HostSessionInfo {
        live: true,
        child_handle: active_child(host),
        profile_dir: profile,
        bounds,
        visible,
        url: info.url,
        title: info.title,
        session_generation,
        view_seq,
        tabs,
        active_tab_id: active,
        waiting_for_user,
        // Read from the lock, not derived here: every transition above
        // went through `note_readiness`, and re-deriving it from `visible`
        // would be a second authority disagreeing with the first.
        readiness: *lock(&host.readiness),
    }
}

/// The active tab's child window, for diagnostics.
pub(crate) fn active_child(host: &Arc<Shared>) -> Option<i64> {
    active_child_handle(host).map(|child| child as i64)
}

/// The active tab's child window handle. Lock-only, no CDP: safe to call
/// from any thread, including the cursor path that runs before perceiving.
pub fn active_child_handle(host: &Arc<Shared>) -> Option<isize> {
    let tabs = lock(&host.tabs);
    let active = *lock(&host.active);
    active
        .and_then(|index| tabs.get(index))
        .map(|tab| tab.child)
        .filter(|child| *child != 0)
}

/// Describe one tab. A tab whose probe fails keeps its id with no title,
/// rather than failing the whole listing — a hung renderer must not take
/// down tab switching.
/// Probe one tab and cache what it says.
///
/// The cache write is the point. A probe is a CDP round trip, so it cannot
/// run for every tab on every state emission, but its *result* must still
/// reach the panel for tabs that are not active. So: probe the active tab,
/// write both answers back onto the tab record, and let everything else read
/// the cache. `title_seq` advances only when the title actually changed, so
/// a panel can tell a new title from a re-read of the same one.
pub(crate) fn describe_tab(host: &Arc<Shared>, app: &tauri::AppHandle, id: &str) -> super::TabInfo {
    const PROBE: &str = r#"JSON.stringify({url:location.href,title:document.title})"#;
    // Health, not perception. This probe answers "is there a document, and what is
    // it called?" — a few dozen bytes back. It runs on every state
    // emission, including the ones a user triggers by switching tabs, so it
    // must not inherit the 30-second perception bound: with it, a page that
    // never answered held the tab-switch for half a minute, which is
    // indistinguishable from a frozen application.
    let (url, title) = match cdp_for(
        host,
        app,
        Some(id),
        "Runtime.evaluate",
        &evaluate_params(PROBE),
        CdpPurpose::Health,
    ) {
        Ok(raw) => split_document(&raw),
        Err(_) => (None, None),
    };
    let mut tabs = lock(&host.tabs);
    let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) else {
        // The tab closed while we were probing it. Answering with the id and
        // no title is the honest shape: the panel drops it on the next
        // sequence, and inventing state for a dead tab is how ghost tabs
        // used to appear.
        return super::TabInfo {
            id: id.to_string(),
            title: None,
            url: None,
            display_title: NEW_TAB_LABEL.to_string(),
            created_seq: 0,
            state: TabState::New,
            navigation_seq: 0,
            title_seq: 0,
        };
    };
    // One shared sequence rule with the native event path (`note_document`),
    // so "the URL changed" means the same thing whichever path observed it.
    tab.note_document(url.as_deref(), title.as_deref());
    tab.info()
}

/// The cached view of every tab, active first, without probing any of them.
///
/// Used by `session_info`, where a probe per tab would make every state
/// emission cost N round trips. [`list_tabs`] is the command that probes;
/// this is the one that must not.
pub(crate) fn cached_tabs(host: &Arc<Shared>, active_id: Option<&str>) -> Vec<super::TabInfo> {
    let tabs = lock(&host.tabs);
    let mut out: Vec<super::TabInfo> = tabs.iter().map(|tab| tab.info()).collect();
    if let Some(active) = active_id {
        out.sort_by_key(|tab| if tab.id == active { 0 } else { 1 });
    }
    out
}

