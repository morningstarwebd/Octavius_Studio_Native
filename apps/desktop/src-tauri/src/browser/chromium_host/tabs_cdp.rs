#![allow(non_snake_case)]

use super::*;
use std::ffi::c_void;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::browser::cdp_client::CdpClient;
use crate::browser::dispatch::{Cancellation, Priority};
use crate::browser::events::DownloadState;
use crate::browser::host::{
    self, BrowserReadiness, CdpPurpose, DownloadRecord, HostSessionInfo, SurfacePlacement, TabInfo,
    TabState, CssRectWire,
};
use crate::browser::interaction::{Attribution, InputSignal, InteractionMonitor};
use crate::browser::region::{self, CssRect, GeometryProof, PhysicalRect, RegionPlan};


pub fn create_tab(
    host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    url: Option<&str>,
) -> Result<TabInfo, String> {
    let client = host.cdp_client().ok_or("no cdp client")?;
    let target = url.unwrap_or("about:blank");
    let id = client.create_target(target)?;
    std::thread::sleep(Duration::from_millis(150));
    let seq = host.next_tab_seq();
    let mut inner = host.lock();
    let new = TabInfo {
        id: id.clone(),
        title: None,
        url: Some(target.to_string()),
        created_seq: seq,
        display_title: "New Tab".to_string(),
        state: TabState::Loading,
        navigation_seq: 0,
        title_seq: 0,
    };
    inner.tabs.push(new.clone());
    inner.active_tab_id = Some(id);
    inner.url = Some(target.to_string());
    inner.title = None;
    Ok(new)
}

pub fn switch_tab(
    host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    id: &str,
) -> Result<TabInfo, String> {
    let client = host.cdp_client().ok_or("no cdp client")?;
    client.activate_target(id)?;
    let mut inner = host.lock();
    inner.active_tab_id = Some(id.to_string());
    inner
        .tabs
        .iter()
        .find(|t| t.id == id)
        .cloned()
        .ok_or(format!("{id}: not found"))
}

pub fn close_tab(
    host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    id: &str,
) -> Result<Vec<TabInfo>, String> {
    let client = host.cdp_client().ok_or("no cdp client")?;
    client.close_target(id)?;
    let mut inner = host.lock();
    inner.tabs.retain(|t| t.id != id);
    if inner.active_tab_id.as_deref() == Some(id) {
        inner.active_tab_id = inner.tabs.first().map(|t| t.id.clone());
    }
    Ok(inner.tabs.clone())
}

/// Project the browser's live targets into Octavius tabs.
///
/// The browser is authoritative: a target it reports is a real tab, and a tab
/// it no longer reports is gone. `previous` only contributes the creation
/// ordinal, so a tab keeps its place in the strip across a refresh — which is
/// why this is not simply "read /json/list and index it".
pub(crate) fn project_tabs(previous: &[TabInfo], targets: &[super::cdp_client::TargetInfo]) -> Vec<TabInfo> {
    // New targets (unknown to `previous`) get deterministic ordinals above the
    // previous max, in list order, so a refresh can never assign two tabs the
    // same created_seq. Live paths (create_tab/targetCreated/ensure) use the
    // atomic tab_seq; this keeps the pure projection consistent with it.
    let base = previous.iter().map(|t| t.created_seq).max().unwrap_or(0);
    let mut fresh = 0u64;
    targets
        .iter()
        .filter(|target| target.is_page())
        .map(|target| {
            let existing = previous.iter().find(|tab| tab.id == target.id);
            let created_seq = match existing {
                Some(tab) => tab.created_seq,
                None => {
                    fresh += 1;
                    base + fresh
                }
            };
            TabInfo {
                id: target.id.clone(),
                title: non_empty(&target.title),
                url: non_empty(&target.url),
                created_seq,
                display_title: non_empty(&target.title)
                    .unwrap_or_else(|| "New Tab".to_string()),
                state: TabState::Ready,
                navigation_seq: 0,
                title_seq: 0,
            }
        })
        .collect()
}

/// Chromium reports `about:blank` and empty titles for a tab that has not
/// navigated yet. Those are "unknown", not "blank", so they stay `None`.
pub(crate) fn non_empty(value: &str) -> Option<String> {
    (!value.is_empty() && value != "about:blank").then(|| value.to_string())
}

pub fn list_tabs(host: &Arc<Shared>, _app: &tauri::AppHandle) -> Vec<TabInfo> {
    if let Some(client) = host.cdp_client() {
        let targets = client.list_targets();
        let mut inner = host.lock();
        inner.tabs = project_tabs(&inner.tabs, &targets);
        let max = inner.tabs.iter().map(|t| t.created_seq).max().unwrap_or(0);
        drop(inner);
        host.sync_tab_seq(max);
        let mut inner = host.lock();
        inner.active_tab_id = inner
            .active_tab_id
            .clone()
            .filter(|id| inner.tabs.iter().any(|t| &t.id == id));
    }
    host.lock().tabs.clone()
}



pub fn set_region(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    rect: CssRect,
    scale: f64,
) -> Result<RegionPlan, String> {
    let viewport = parent_client_size(app)
        .map(|(w, h)| region::Viewport::new(w.max(1), h.max(1)))
        .unwrap_or_else(|| {
            let inner = host.lock();
            region::Viewport::new(inner.bounds.width.max(1), inner.bounds.height.max(1))
        });
    let plan = region::plan(rect, scale, viewport, (0, 0)).map_err(|e| e.code().to_string())?;
    if let Some(hwnd) = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) {
        set_child_bounds(
            hwnd,
            plan.bounds.x,
            plan.bounds.y,
            plan.bounds.width as i32,
            plan.bounds.height as i32,
        );
    }
    {
        let mut inner = host.lock();
        inner.bounds = plan.bounds;
        inner.visible = plan.visible;
    }
    Ok(plan)
}

pub fn set_visible(host: &Arc<Shared>, app: &tauri::AppHandle, visible: bool) -> Result<(), String> {
    // Showing is the restore path (menu reopen, editor restore): the stored
    // HWND may be stale if Chromium recreated its windows while hidden, and
    // showing a dead handle is exactly the "can't bring it back" report.
    // Repair first, then re-place (a repaired window starts at Chromium's
    // default placement, not in our rectangle), then show.
    let launch_id = host
        .last_launch_id
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| "b-000000-visibility".to_string());
    #[cfg(windows)]
    if visible {
        let pid = host.bringup_pid.load(Ordering::SeqCst);
        if pid != 0 {
            if let Some(parent) = hwnd_of(app) {
                let _ = verify_attachment(host, pid, parent);
            }
        }
        if let Some(hwnd) = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) {
            let b = host.lock().bounds;
            set_child_bounds(hwnd, b.x, b.y, b.width as i32, b.height as i32);
            show_or_restore_child(hwnd);
        }
        host.lock().visible = true;
        super::diag::info(
            "browser-visibility-changed",
            &launch_id,
            format!(
                "visible=true pid={pid} hwnd={:?} live={}",
                *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()),
                host.lock().live
            ),
        );
        return Ok(());
    }
    #[cfg(windows)]
    let mut hide_diag: Option<(u32, bool, u32, bool)> = None;
    #[cfg(windows)]
    if !visible {
        // Repair-then-hide: the stored HWND may be dead — Chromium recreates
        // its windows while hidden, and hiding a dead handle is a silent
        // no-op that leaves the LIVE window on screen, on top of the webview,
        // swallowing every click in its rectangle (the "tick does nothing and
        // the dropdown is frozen" report). Repair first exactly like the show
        // path, then hide the attached child plus any visible top-level
        // strays of our PID. The before-state is recorded for the
        // `hwnd-hide-verify` trace below, which proves on the running machine
        // whether the hide landed.
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};
        let pid = host.bringup_pid.load(Ordering::SeqCst);
        let mut repaired = false;
        let mut strays = 0u32;
        if pid != 0 {
            if let Some(parent) = hwnd_of(app) {
                repaired = verify_attachment(host, pid, parent).is_ok();
            }
            strays = hide_pid_top_levels(pid);
        }
        let was_visible = (*host.hwnd.lock().unwrap_or_else(|e| e.into_inner()))
            .map(|h| unsafe {
                let w = HWND(h as *mut _);
                IsWindow(Some(w)).as_bool() && IsWindowVisible(w).as_bool()
            })
            .unwrap_or(false);
        hide_diag = Some((pid, repaired, strays, was_visible));
    }
    if let Some(hwnd) = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) {
        show_child(hwnd, visible);
    }
    #[cfg(windows)]
    if !visible {
        // The check: re-query AFTER the hide above. `now_visible=true` here
        // is the smoking gun — it names the exact HWND that refused to hide.
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};
        if let Some((pid, repaired, strays, was_visible)) = hide_diag {
            let stored = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            let now_visible = stored
                .map(|h| unsafe {
                    let w = HWND(h as *mut _);
                    IsWindow(Some(w)).as_bool() && IsWindowVisible(w).as_bool()
                })
                .unwrap_or(false);
            crate::ai::trace::ai_trace(
                "browser-launch",
                format!(
                    "hwnd-hide-verify stored={:x} pid={pid} repaired={repaired} strays_hidden={strays} was_visible={was_visible} now_visible={now_visible}",
                    stored.unwrap_or(0),
                ),
            );
        }
    }
    host.lock().visible = visible;
    super::diag::info(
        "browser-visibility-changed",
        &launch_id,
        format!("visible={visible} live={}", host.lock().live),
    );
    #[cfg(windows)]
    if !visible {
        // Hide hammer: a hidden Chromium can resurface within a second or
        // two (a late `setSurface(visible=true)` still in flight, Chromium
        // re-showing its own window after repair). This thread re-hides for
        // ~2s and then reports the final state — but it NEVER fights a
        // restore: the moment the user visibly reopens, `inner.visible`
        // flips true and the hammer stops.
        let hammer_host = Arc::clone(host);
        let hammer_app = app.clone();
        std::thread::spawn(move || {
            use windows::Win32::Foundation::HWND;
            use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};
            for _ in 0..10 {
                std::thread::sleep(std::time::Duration::from_millis(200));
                if hammer_host.lock().visible {
                    break;
                }
                let pid = hammer_host.bringup_pid.load(Ordering::SeqCst);
                let mut strays = 0u32;
                if pid != 0 {
                    if let Some(parent) = hwnd_of(&hammer_app) {
                        let _ = verify_attachment(&hammer_host, pid, parent);
                    }
                    strays = hide_pid_top_levels(pid);
                }
                let stored =
                    *hammer_host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(h) = stored {
                    show_child(h, false);
                }
                let still_visible = stored
                    .map(|h| unsafe {
                        let w = HWND(h as *mut _);
                        IsWindow(Some(w)).as_bool() && IsWindowVisible(w).as_bool()
                    })
                    .unwrap_or(false);
                if !still_visible && strays == 0 {
                    break;
                }
            }
            crate::ai::trace::ai_trace("browser-launch", "hwnd-hide-hammer-done");
        });
    }
    Ok(())
}

pub fn focus_active_tab(host: &Arc<Shared>, _app: &tauri::AppHandle) -> Result<(), String> {
    if let Some(hwnd) = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) {
        focus_child(hwnd);
    }
    Ok(())
}

pub fn set_surface(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    rect: CssRect,
    scale: f64,
    visible: bool,
) -> Result<SurfacePlacement, String> {
    let requested = CssRectWire::from(rect);
    let plan = set_region(host, app, rect, scale)?;
    if visible != plan.visible {
        set_visible(host, app, visible)?;
    }
    let inner = host.lock();
    Ok(SurfacePlacement {
        requested,
        scale,
        plan,
        applied: inner.bounds,
        visible: inner.visible,
    })
}



pub fn cdp(
    host: &Arc<Shared>,
    app: &tauri::AppHandle,
    tab: Option<&str>,
    method: &str,
    params: &str,
) -> Result<String, String> {
    cdp_for(host, app, tab, method, params, CdpPurpose::Actuation)
}

pub fn cdp_for(
    host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    tab: Option<&str>,
    method: &str,
    params: &str,
    purpose: CdpPurpose,
) -> Result<String, String> {
    let client = host
        .cdp_client()
        .ok_or_else(|| format!("{method}: no cdp client"))?;
    let timeout = Duration::from_millis(purpose.timeout_ms());
    let tab_id = tab
        .map(str::to_string)
        .or_else(|| host.lock().active_tab_id.clone());
    client.call(tab_id.as_deref(), method, params, timeout)
}

pub fn navigate(
    host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    tab: Option<&str>,
    url: &str,
) -> Result<(), String> {
    let client = host.cdp_client().ok_or("no cdp client")?;
    let tab_id = tab
        .map(str::to_string)
        .or_else(|| host.lock().active_tab_id.clone());
    let params = format!(r#"{{"url":{}}}"#, serde_json::to_string(url).unwrap());
    client.call(
        tab_id.as_deref(),
        "Page.navigate",
        &params,
        Duration::from_millis(30000),
    )?;
    let mut inner = host.lock();
    if let Some(tab_id) = tab_id {
        if let Some(t) = inner.tabs.iter_mut().find(|t| t.id == tab_id) {
            t.url = Some(url.to_string());
            t.state = TabState::Loading;
        }
    }
    Ok(())
}

pub fn session_info(host: &Arc<Shared>, app: &tauri::AppHandle) -> HostSessionInfo {
    if let Some(client) = host.cdp_client() {
        let targets = client.list_targets();
        let mut inner = host.lock();
        inner.tabs = project_tabs(&inner.tabs, &targets);
        let max = inner.tabs.iter().map(|t| t.created_seq).max().unwrap_or(0);
        drop(inner);
        host.sync_tab_seq(max);
        let mut inner = host.lock();
        inner.active_tab_id = inner
            .active_tab_id
            .clone()
            .filter(|id| inner.tabs.iter().any(|t| &t.id == id));
        inner.url = inner
            .tabs
            .iter()
            .find(|t| Some(&t.id) == inner.active_tab_id.as_ref())
            .and_then(|t| t.url.clone());
        inner.title = inner
            .tabs
            .iter()
            .find(|t| Some(&t.id) == inner.active_tab_id.as_ref())
            .and_then(|t| t.title.clone());
        let hwnd = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
        let pending = host
            .pending_auth
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some();
        return HostSessionInfo {
            live: inner.live,
            child_handle: hwnd.map(|value| value as i64),
            profile_dir: inner
                .profile
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
            bounds: inner.bounds,
            visible: inner.visible,
            waiting_for_user: pending,
            url: inner.url.clone(),
            title: inner.title.clone(),
            readiness: if inner.live {
                BrowserReadiness::Visible
            } else if host.hwnd.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
                // Attached but CDP not converged yet: the human sees the real
                // browser while the agent stack is still coming up.
                BrowserReadiness::Starting
            } else {
                BrowserReadiness::Closed
            },
            session_generation: host.session_generation.load(Ordering::SeqCst),
            view_seq: host.view_seq.load(Ordering::SeqCst),
            tabs: inner.tabs.clone(),
            active_tab_id: inner.active_tab_id.clone(),
        };
    }
    session_info_cached(host, app)
}

pub fn session_info_cached(host: &Arc<Shared>, _app: &tauri::AppHandle) -> HostSessionInfo {
    let inner = host.lock();
    let hwnd = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
    HostSessionInfo {
        live: inner.live,
        child_handle: hwnd.map(|value| value as i64),
        profile_dir: inner
            .profile
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned()),
        bounds: inner.bounds,
        visible: inner.visible,
        waiting_for_user: false,
        url: inner.url.clone(),
        title: inner.title.clone(),
        readiness: if inner.live {
            BrowserReadiness::Visible
        } else if host.hwnd.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            BrowserReadiness::Starting
        } else {
            BrowserReadiness::Closed
        },
        session_generation: host.session_generation.load(Ordering::SeqCst),
        view_seq: host.view_seq.load(Ordering::SeqCst),
        tabs: inner.tabs.clone(),
        active_tab_id: inner.active_tab_id.clone(),
    }
}

pub fn downloads_snapshot(host: &Arc<Shared>) -> Vec<DownloadRecord> {
    host.downloads
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn waiting_for_user(host: &Arc<Shared>) -> bool {
    host.pending_auth
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some()
}

pub fn auth_prompt(host: &Arc<Shared>) -> Option<String> {
    host.pending_auth
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|(_, origin)| origin.clone())
}

pub fn set_popup_policy(policy: &str) -> Result<String, String> {
    Ok(policy.to_string())
}



pub fn tab_url(host: &Arc<Shared>, tab: &str) -> Option<String> {
    host.lock()
        .tabs
        .iter()
        .find(|t| t.id == tab)
        .and_then(|t| t.url.clone())
}

pub fn tab_title(host: &Arc<Shared>, tab: &str) -> Option<String> {
    host.lock()
        .tabs
        .iter()
        .find(|t| t.id == tab)
        .and_then(|t| t.title.clone())
}



pub fn geometry_proof(
    host: &Arc<Shared>,
    _app: &tauri::AppHandle,
    dom_css: CssRect,
    scale: f64,
) -> Result<GeometryProof, String> {
    let applied = host.lock().bounds;
    let expected_screen = PhysicalRect {
        x: (dom_css.x * scale) as i32,
        y: (dom_css.y * scale) as i32,
        width: (dom_css.width * scale).max(0.0) as u32,
        height: (dom_css.height * scale).max(0.0) as u32,
    };
    // Real proof: ask Windows where the child actually is. `None` when there
    // is no child — never a pass. Uses GetWindowRect (screen coords) and the
    // shared compare_geometry tolerance so DOM-vs-HWND stops being a guess.
    #[cfg(windows)]
    let actual_screen: Option<PhysicalRect> = {
        let hwnd_opt = host.hwnd.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match hwnd_opt {
            Some(hwnd) => {
                use windows::Win32::Foundation::{HWND, RECT};
                use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
                let mut rect = RECT::default();
                unsafe {
                    if GetWindowRect(HWND(hwnd as *mut _), &mut rect).is_ok() {
                        Some(PhysicalRect {
                            x: rect.left,
                            y: rect.top,
                            width: (rect.right - rect.left).max(0) as u32,
                            height: (rect.bottom - rect.top).max(0) as u32,
                        })
                    } else {
                        None
                    }
                }
            }
            None => None,
        }
    };
    #[cfg(not(windows))]
    let actual_screen: Option<PhysicalRect> = None;
    let (delta, within_tolerance) =
        super::region::compare_geometry(expected_screen, actual_screen);
    Ok(GeometryProof {
        dom_css: RegionCssRectWire::from(dom_css),
        scale,
        expected_screen,
        applied_client: applied,
        actual_screen,
        delta,
        within_tolerance,
    })
}
