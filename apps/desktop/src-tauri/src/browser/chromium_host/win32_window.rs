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

#[cfg(windows)]
pub(crate) fn hwnd_of(app: &tauri::AppHandle) -> Option<*mut c_void> {
    use tauri::Manager;
    let window = app.get_webview_window("main")?;
    window.hwnd().ok().map(|hwnd| hwnd.0 as *mut c_void)
}

#[cfg(windows)]
pub(crate) fn parent_client_size(app: &tauri::AppHandle) -> Option<(u32, u32)> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    let hwnd = hwnd_of(app)?;
    let mut rect = RECT::default();
    unsafe { GetClientRect(HWND(hwnd), &mut rect).ok()? };
    Some((
        (rect.right - rect.left).max(0) as u32,
        (rect.bottom - rect.top).max(0) as u32,
    ))
}

/// Find the Chromium main window owned by `pid`.
///
/// Hardened per the cutover plan (§12): the first visible top-level window is
/// NOT enough — on a multi-window Chromium it can pick a popup, on a packaged
/// build it can pick the empty-title "Initial preferences" window that appears
/// before the main window, and neither is the browser. The match is strict:
///
/// 1. PID must equal the spawned PID.
/// 2. Window must be visible.
/// 3. Class must be exactly `Chrome_WidgetWin_1` (the Chromium main-window
///    class on recent stable) — no popup, no Crashpad helper, no bubble.
/// 4. Title must be non-empty (the pre-main preferences window has none).
/// 5. Of the candidates, the LARGEST by window-rect area wins, because the
///    main browser window is always the largest top-level window the process
///    owns.
#[cfg(windows)]
pub(crate) fn find_browser_hwnd_by_pid(pid: u32) -> Option<isize> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
        GetWindowThreadProcessId, IsWindowVisible, GWL_STYLE, WS_CAPTION,
    };

    struct Candidate {
        hwnd: isize,
        area: i64,
        class: String,
    }
    struct FindCtx {
        pid: u32,
        candidates: Vec<Candidate>,
    }

    let mut ctx = Box::new(FindCtx {
        pid,
        candidates: Vec::new(),
    });

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut FindCtx) };
        let mut window_pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut window_pid)) };
        if window_pid != ctx.pid {
            return BOOL(1);
        }
        if !unsafe { IsWindowVisible(hwnd).as_bool() } {
            return BOOL(1);
        }

        // Must be a real Chromium main window, not a popup, not a hidden
        // Crashpad helper, not a Chrome-internal floating bubble.
        let mut class = [0u16; 256];
        let n = unsafe { GetClassNameW(hwnd, &mut class) };
        if n == 0 {
            return BOOL(1);
        }
        let class = String::from_utf16_lossy(&class[..n as usize]);
        if class != "Chrome_WidgetWin_1" {
            return BOOL(1);
        }

        // Must have a title: the empty-title "Initial preferences" window
        // appears BEFORE the main window — refuse it.
        let title_len = unsafe { GetWindowTextLengthW(hwnd) };
        if title_len == 0 {
            return BOOL(1);
        }

        // No caption -> not the browser window.
        let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
        if style & WS_CAPTION.0 == 0 {
            return BOOL(1);
        }

        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return BOOL(1);
        }
        let area = ((rect.right - rect.left).max(0) as i64)
            * ((rect.bottom - rect.top).max(0) as i64);

        ctx.candidates.push(Candidate {
            hwnd: hwnd.0 as isize,
            area,
            class,
        });
        BOOL(1)
    }

    let _ = unsafe { EnumWindows(Some(callback), LPARAM(&mut *ctx as *mut FindCtx as isize)) };
    let best = ctx
        .candidates
        .iter()
        .max_by_key(|c| c.area)
        .map(|c| (c.hwnd, c.area, c.class.clone()));
    if let Some((hwnd, area, class)) = best {
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!("hwnd-candidate-selected hwnd={hwnd:x} class={class} area={area}"),
        );
        return Some(hwnd);
    }
    None
}



#[cfg(windows)]
pub(crate) fn attach_browser_window(parent: *mut c_void, child: isize) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetAncestor, GetWindowLongPtrW, SetParent, SetWindowLongPtrW, ShowWindow, GWL_EXSTYLE,
        GWL_STYLE, GA_ROOT, SW_SHOW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
        WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_VISIBLE,
    };
    let parent = HWND(parent);
    let child = HWND(child as *mut _);
    unsafe {
        let style_before = GetWindowLongPtrW(child, GWL_STYLE) as u32;
        let exstyle_before = GetWindowLongPtrW(child, GWL_EXSTYLE) as u32;
        let parent_before = GetAncestor(child, GA_ROOT).0 as isize;
        let new_style = (style_before & !WS_CAPTION.0)
            | (WS_CHILD.0 | WS_CLIPCHILDREN.0 | WS_CLIPSIBLINGS.0 | WS_VISIBLE.0);
        SetWindowLongPtrW(child, GWL_STYLE, new_style as isize);
        let ex = GetWindowLongPtrW(child, GWL_EXSTYLE) as u32;
        SetWindowLongPtrW(
            child,
            GWL_EXSTYLE,
            ((ex & !WS_EX_APPWINDOW.0) | WS_EX_TOOLWINDOW.0) as isize,
        );
        if SetParent(child, Some(parent)).is_err() {
            return Err("SetParent failed".to_string());
        }
        let _ = ShowWindow(child, SW_SHOW);
        let style_after = GetWindowLongPtrW(child, GWL_STYLE) as u32;
        let exstyle_after = GetWindowLongPtrW(child, GWL_EXSTYLE) as u32;
        let parent_after = GetAncestor(child, GA_ROOT).0 as isize;
        // The eight named launch fields the cutover doc (§12) demands; the
        // smoke acceptance greps for them.
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!(
                "hwnd-attached hwnd={:x} style_before={style_before:x} style_after={style_after:x} exstyle_before={exstyle_before:x} exstyle_after={exstyle_after:x} parent_before={parent_before:x} parent_after={parent_after:x}",
                child.0 as usize
            ),
        );
    }
    Ok(())
}

/// Post-attach ownership audit: enumerate EVERY top-level window owned by the
/// Chromium PID and log HWND/class/title/parent/owner/style/exstyle/visible.
/// The attached window must be the only taskbar-eligible one; any other
/// visible top-level `Chrome_WidgetWin_1` of the same PID is a second
/// taskbar icon the user never asked for, so it is hidden (logged).
/// `expected_parent` must be the Octavius main window — a mismatch means we
/// parented into the wrong surface.
#[cfg(windows)]
pub(crate) fn audit_chromium_windows(pid: u32, attached: isize, expected_parent: *mut c_void) {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetAncestor, GetClassNameW, GetParent, GetWindow, GetWindowLongPtrW,
        GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
        ShowWindow, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, SW_HIDE, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    };

    struct Win {
        hwnd: isize,
        class: String,
        title: String,
        parent: isize,
        owner: isize,
        root: isize,
        style: u32,
        exstyle: u32,
        visible: bool,
    }
    struct Ctx {
        pid: u32,
        wins: Vec<Win>,
    }
    let mut ctx = Box::new(Ctx { pid, wins: Vec::new() });

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        let mut wpid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut wpid)) };
        if wpid != ctx.pid {
            return BOOL(1);
        }
        let mut class = [0u16; 256];
        let n = unsafe { GetClassNameW(hwnd, &mut class) };
        let class = String::from_utf16_lossy(&class[..n as usize]);
        let tlen = unsafe { GetWindowTextLengthW(hwnd) };
        let mut tbuf = vec![0u16; (tlen.max(0) + 1) as usize];
        let t = unsafe { GetWindowTextW(hwnd, &mut tbuf) };
        let title = String::from_utf16_lossy(&tbuf[..t as usize]);
        let null_hwnd = HWND(std::ptr::null_mut());
        let (parent, owner, root) = unsafe {
            (
                GetParent(hwnd).unwrap_or(null_hwnd).0 as isize,
                GetWindow(hwnd, GW_OWNER).unwrap_or(null_hwnd).0 as isize,
                GetAncestor(hwnd, GA_ROOT).0 as isize,
            )
        };
        let (style, exstyle) = unsafe {
            (
                GetWindowLongPtrW(hwnd, GWL_STYLE) as u32,
                GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32,
            )
        };
        let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        ctx.wins.push(Win {
            hwnd: hwnd.0 as isize,
            class,
            title,
            parent,
            owner,
            root,
            style,
            exstyle,
            visible,
        });
        BOOL(1)
    }

    let _ = unsafe { EnumWindows(Some(callback), LPARAM(&mut *ctx as *mut Ctx as isize)) };
    for w in &ctx.wins {
        // Taskbar eligibility (documented rule): visible + top-level (no
        // parent) + unowned + (APPWINDOW set OR TOOLWINDOW clear).
        let taskbar = w.visible
            && w.parent == 0
            && w.owner == 0
            && (w.exstyle & WS_EX_APPWINDOW.0 != 0 || w.exstyle & WS_EX_TOOLWINDOW.0 == 0);
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!(
                "hwnd-tree hwnd={:x} class={} title={:?} parent={:x} owner={:x} root={:x} style={:x} exstyle={:x} visible={} taskbar={} {}",
                w.hwnd,
                w.class,
                w.title.chars().take(48).collect::<String>(),
                w.parent,
                w.owner,
                w.root,
                w.style,
                w.exstyle,
                w.visible,
                taskbar,
                if w.hwnd == attached { "[attached]" } else { "" }
            ),
        );
    }
    crate::ai::trace::ai_trace(
        "browser-launch",
        format!(
            "hwnd-parent-verify attached={:x} expected_parent={:x} match={}",
            attached,
            expected_parent as isize,
            ctx.wins
                .iter()
                .find(|w| w.hwnd == attached)
                .map(|w| w.parent == expected_parent as isize || w.root == expected_parent as isize)
                .unwrap_or(false)
        ),
    );
    // Hide stray visible top-level Chrome windows of OUR pid (fresh profile:
    // nothing legitimately lives there yet). Each hidden one is logged.
    for w in ctx.wins.iter().filter(|w| {
        w.hwnd != attached
            && w.visible
            && w.parent == 0
            && w.class == "Chrome_WidgetWin_1"
    }) {
        unsafe {
            let _ = ShowWindow(HWND(w.hwnd as *mut _), SW_HIDE);
        }
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!("hwnd-stray-hidden hwnd={:x} title={:?}", w.hwnd, w.title),
        );
    }
}

/// Verify the attached browser window is still the authoritative one and
/// repair it if Chromium recreated its windows (it does during startup:
/// the HWND found at attach time can be destroyed and replaced by a new
/// top-level window, which is exactly the "separate minimizable Chromium
/// window" symptom). After this call, EITHER `host.hwnd` names a live
/// visible child of `expected_parent`, OR an error is returned.
///
/// Checks, in order: stored HWND still a window → direct parent is the
/// expected Octavius window → still visible. Any failure re-runs discovery
/// (largest titled `Chrome_WidgetWin_1` of our PID) and attaches the winner.


#[cfg(windows)]
pub fn verify_attachment(
    host: &Arc<Shared>,
    pid: u32,
    expected_parent: *mut c_void,
) -> Result<isize, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetParent, IsWindow, IsWindowVisible};

    let stored = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
    let expected = expected_parent as isize;
    let good = match stored {
        Some(h) => unsafe {
            let hwnd = HWND(h as *mut _);
            !hwnd.0.is_null()
                && IsWindow(Some(hwnd)).as_bool()
                && GetParent(hwnd).map(|p| p.0 as isize).unwrap_or(0) == expected
                && IsWindowVisible(hwnd).as_bool()
        },
        None => false,
    };
    if good {
        return Ok(stored.unwrap_or(0));
    }
    crate::ai::trace::ai_trace(
        "browser-launch",
        format!(
            "hwnd-repair stored={:x} invalid-or-reparented, rediscovering pid={pid}",
            stored.unwrap_or(0)
        ),
    );
    let hwnd = find_browser_hwnd_by_pid(pid).ok_or_else(|| {
        format!("{BROWSER_HWND_REPAIR_FAILED}: no live Chromium window for pid={pid}")
    })?;
    attach_browser_window(expected_parent, hwnd).map_err(|e| {
        format!("{BROWSER_HWND_REPAIR_FAILED}: re-attach hwnd={hwnd:x} failed: {e}")
    })?;
    {
        let mut guard = host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(hwnd);
    }
    audit_chromium_windows(pid, hwnd, expected_parent);
    crate::ai::trace::ai_trace(
        "browser-launch",
        format!("hwnd-repaired hwnd={hwnd:x} pid={pid}"),
    );
    Ok(hwnd)
}

#[cfg(windows)]
pub(crate) const BROWSER_HWND_REPAIR_FAILED: &str = "BROWSER_HWND_REPAIR_FAILED";

#[cfg(not(windows))]
pub fn verify_attachment(
    _host: &Arc<Shared>,
    _pid: u32,
    _expected_parent: *mut c_void,
) -> Result<isize, String> {
    Ok(0)
}



#[cfg(windows)]
pub(crate) fn set_child_bounds(child: isize, x: i32, y: i32, width: i32, height: i32) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::MoveWindow;
    unsafe {
        let _ = MoveWindow(HWND(child as *mut _), x, y, width, height, true);
    }
}

#[cfg(windows)]
pub(crate) fn show_child(child: isize, visible: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOW};
    unsafe {
        let _ = ShowWindow(HWND(child as *mut _), if visible { SW_SHOW } else { SW_HIDE });
    }
}

/// Hide every VISIBLE top-level `Chrome_WidgetWin_1` owned by `pid`.
///
/// The hide path's belt and braces: if Chromium recreated its windows while
/// hidden, the replacement is a top-level window our stored HWND does not
/// name. Leaving it visible leaves a live Chromium surface on top of the
/// webview that swallows every click in its rectangle — the "menu tick does
/// nothing and the dropdown is frozen" report. Each hidden window is logged.
/// Returns how many were hidden, for the hide-verify trace in `set_visible`.
#[cfg(windows)]
pub(crate) fn hide_pid_top_levels(pid: u32) -> u32 {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetParent, GetWindowThreadProcessId, IsWindowVisible,
        ShowWindow, SW_HIDE,
    };

    struct Ctx {
        pid: u32,
        hidden: u32,
    }
    let mut ctx = Box::new(Ctx { pid, hidden: 0 });

    unsafe extern "system" fn callback(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = unsafe { &mut *(lparam.0 as *mut Ctx) };
        let mut wpid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut wpid)) };
        if wpid != ctx.pid {
            return BOOL(1);
        }
        if !unsafe { IsWindowVisible(hwnd).as_bool() } {
            return BOOL(1);
        }
        let mut class = [0u16; 256];
        let n = unsafe { GetClassNameW(hwnd, &mut class) };
        if String::from_utf16_lossy(&class[..n as usize]) != "Chrome_WidgetWin_1" {
            return BOOL(1);
        }
        let null_hwnd = HWND(std::ptr::null_mut());
        if unsafe { GetParent(hwnd).unwrap_or(null_hwnd).0 }.is_null() {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            ctx.hidden += 1;
            crate::ai::trace::ai_trace(
                "browser-launch",
                format!("hwnd-hide-stray hwnd={:x}", hwnd.0 as isize),
            );
        }
        BOOL(1)
    }

    let _ = unsafe { EnumWindows(Some(callback), LPARAM(&mut *ctx as *mut Ctx as isize)) };
    let hidden = ctx.hidden;
    if hidden > 0 {
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!("hwnd-hide-strays-done pid={pid} hidden={hidden}"),
        );
    }
    hidden
}

#[cfg(windows)]
pub(crate) fn show_or_restore_child(child: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindow, SW_RESTORE, SW_SHOW};
    unsafe {
        let hwnd = HWND(child as *mut _);
        // An externally minimized (iconic) window ignores SW_SHOW for
        // restore purposes — SW_RESTORE un-minimizes, SW_SHOW shows.
        let _ = ShowWindow(
            hwnd,
            if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW },
        );
    }
}

/// The OS-level truth about the attached browser window, for the menu tick.
///
/// The Window menu tick reads a React store, but the user can minimize or
/// close the native window behind React's back through its own title-bar
/// buttons. `IsWindowVisible` alone cannot see a minimize (an iconic window
/// keeps `WS_VISIBLE`), so this reports all three facts and the panel polls
/// the command built on it.



#[cfg(windows)]
pub fn native_window_state(host: &Arc<Shared>) -> NativeWindowState {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow, IsWindowVisible};
    let stored = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
    match stored {
        Some(h) => unsafe {
            let hwnd = HWND(h as *mut _);
            let exists = IsWindow(Some(hwnd)).as_bool();
            NativeWindowState {
                exists,
                visible: exists && IsWindowVisible(hwnd).as_bool(),
                minimized: exists && IsIconic(hwnd).as_bool(),
            }
        },
        None => NativeWindowState {
            exists: false,
            visible: false,
            minimized: false,
        },
    }
}

#[cfg(not(windows))]
pub fn native_window_state(host: &Arc<Shared>) -> NativeWindowState {
    let inner = host.lock();
    NativeWindowState {
        exists: inner.initialized,
        visible: inner.visible,
        minimized: false,
    }
}

#[cfg(windows)]
pub(crate) fn focus_child(child: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    unsafe {
        let _: windows::core::BOOL = SetForegroundWindow(HWND(child as *mut _));
        let _: Result<HWND, _> = SetFocus(Some(HWND(child as *mut _)));
    }
}

// ---------------------------------------------------------------------------
// CDP event pumping
// ---------------------------------------------------------------------------
