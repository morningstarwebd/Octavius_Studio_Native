//! Native input attribution for the hosted Chromium window.
//!
//! The page-level trusted-input marker (`poll_human_marker` in
//! `chromium_host.rs`) only sees input inside web content. Clicks on the
//! browser's own chrome — tab strip, omnibox, menus — never reach the page,
//! so they were invisible to the ownership model.
//!
//! The previous mechanism (`SetWindowSubclass` on the Chromium HWND) cannot
//! work: subclassing installs a window procedure, and a window procedure must
//! live in the window's own process. Chromium is a different process, so the
//! call fails. This module instead uses low-level hooks (`WH_MOUSE_LL` +
//! `WH_KEYBOARD_LL`), which are explicitly designed for cross-process input
//! observation: the OS calls our hook proc in OUR process for every system
//! input event, and we attribute only events that land on the hosted
//! Chromium window:
//!
//! - mouse: `WindowFromPoint` → walk the parent chain; attribute when it
//!   reaches the hosted HWND, or when the hit window belongs to the Chromium
//!   PID we spawned.
//! - keyboard: LL hooks carry no target window; attribute only while a window
//!   of the Chromium PID is foreground (the person is typing/clicking INTO
//!   the browser, not into the editor).
//!
//! Classification matches the old contract:
//! - button-down / key-down are **deliberate**;
//! - wheel is **incidental** (never enough alone, same as the page marker);
//! - mouse-move is ignored entirely (too noisy).
//!
//! A deliberate signal outside the agent's suppression window promotes the
//! tab to `Owner::User` via `chromium_host::observe_native_input`, exactly
//! the promotion rule `interaction.rs` already implements.

#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetAncestor, GetForegroundWindow, GetParent, GetWindowThreadProcessId,
    SetForegroundWindow, SetWindowsHookExW, UnhookWindowsHookEx, GA_ROOT, HHOOK, KBDLLHOOKSTRUCT,
    MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MBUTTONDOWN,
    WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_SYSKEYDOWN, WM_XBUTTONDOWN,
};

/// HHOOK is a raw pointer and therefore not Send; the hooks are only ever
/// touched from the pump thread (install/uninstall serialize through STATE),
/// so store them as integers.
struct HookState {
    host: Arc<crate::browser::chromium_host::Shared>,
    /// The hosted (reparented) Chromium HWND.
    hwnd: isize,
    /// The Chromium PID we spawned.
    pid: u32,
    mouse_hook: isize,
    key_hook: isize,
    thread_id: u32,
}

static STATE: Mutex<Option<HookState>> = Mutex::new(None);

/// Last deliberate pointer-down landed inside the hosted browser. This is the
/// keyboard-attribution truth for a WS_CHILD surface: `GetForegroundWindow`
/// always names the root (the editor), never the Chromium PID, so the old
/// foreground check could never attribute keystrokes to the browser.
static USER_IN_BROWSER: AtomicBool = AtomicBool::new(false);

/// Move OS keyboard focus into the hosted Chromium window.
///
/// The browser is a cross-process `WS_CHILD`: a click reaches Chrome (mouse
/// works) but keyboard focus stays on the editor's WebView2, so every
/// keystroke went to the editor. `SetFocus` alone cannot cross threads —
/// the input queues must be attached first (`AttachThreadInput`), and the
/// foreground window must be the root ancestor for the rules to allow it.
/// This is the standard hosted-browser focus transfer; without it the
/// browser can never receive typing.
pub(crate) fn focus_hosted_browser(hwnd: isize) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
    if hwnd == 0 {
        return;
    }
    unsafe {
        let child = HWND(hwnd as *mut _);
        let root = GetAncestor(child, GA_ROOT);
        if !root.0.is_null() {
            let _ = SetForegroundWindow(root);
        }
        let chrome_tid = GetWindowThreadProcessId(child, None);
        let my_tid = GetCurrentThreadId();
        let attached = chrome_tid != 0
            && chrome_tid != my_tid
            && AttachThreadInput(my_tid, chrome_tid, true).as_bool();
        let _ = SetFocus(Some(child));
        if attached {
            let _ = AttachThreadInput(my_tid, chrome_tid, false);
        }
    }
}

/// Marker stamped into `dwExtraInfo` of every OS-level input event Agent X
/// injects via `SendInput` (cursor moves/clicks in `cursor.rs`, e2e driver in
/// `lib.rs`). Injected events are re-broadcast system-wide, so the hooks
/// below would otherwise read the agent's own clicks as a human takeover —
/// the exact `input.click → promoted → ACTION_NOT_ALLOWED` loop that broke
/// research. Events carrying this marker are NEVER attributed to the human;
/// only unmarked physical input promotes to `Owner::User`.
///
/// Value: arbitrary, nonzero (physical devices report 0), namespaced to
/// Octavius Agent (`0x0C7A` = Octavius tag used elsewhere).
pub const AGENT_EXTRA_INFO: usize = 0x0C7A_A6E7;

/// True when an injected event carries the Agent X marker.
pub fn is_agent_marked(extra_info: usize) -> bool {
    extra_info == AGENT_EXTRA_INFO
}

fn state() -> std::sync::MutexGuard<'static, Option<HookState>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Install the low-level input observer for the hosted Chromium window.
/// Idempotent per HWND; re-installing for a new browser replaces the old.
/// Best-effort: never fatal to the launch.
pub fn install(
    host: Arc<crate::browser::chromium_host::Shared>,
    hwnd: isize,
    pid: u32,
) -> Result<(), String> {
    {
        let guard = state();
        if let Some(s) = guard.as_ref() {
            if s.hwnd == hwnd && s.pid == pid {
                return Ok(());
            }
        }
    }
    uninstall();
    let host_thread = Arc::clone(&host);
    let handle = std::thread::Builder::new()
        .name("octavius-browser-input-hook".to_string())
        .spawn(move || hook_thread(host_thread, hwnd, pid))
        .map_err(|e| format!("input hook thread: {e}"))?;
    // The thread installs the hooks and records its state; wait briefly for
    // confirmation so install() reports real failures. Detached afterwards:
    // it exits on uninstall's WM_QUIT.
    std::mem::forget(handle);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        {
            let guard = state();
            if let Some(s) = guard.as_ref() {
                if s.hwnd == hwnd && s.pid == pid {
                    return Ok(());
                }
            }
        }
        if std::time::Instant::now() >= deadline {
            return Err("input hooks did not install in time".to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Remove the hooks and stop the pump thread. Safe to call when absent.
pub fn uninstall() {
    use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
    let taken = state().take();
    if let Some(s) = taken {
        unsafe {
            let _ = UnhookWindowsHookEx(HHOOK(s.mouse_hook as *mut _));
            let _ = UnhookWindowsHookEx(HHOOK(s.key_hook as *mut _));
            let _ = PostThreadMessageW(s.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

fn hook_thread(host: Arc<crate::browser::chromium_host::Shared>, hwnd: isize, pid: u32) {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG};
    unsafe extern "system" fn mouse_proc(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if ncode >= 0 {
            classify_mouse(wparam.0 as u32, lparam);
        }
        unsafe { CallNextHookEx(None, ncode, wparam, lparam) }
    }
    unsafe extern "system" fn key_proc(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if ncode >= 0 {
            classify_key(wparam.0 as u32, lparam);
        }
        unsafe { CallNextHookEx(None, ncode, wparam, lparam) }
    }
    unsafe {
        let mouse_hook =
            SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), None, 0).unwrap_or_default();
        let key_hook =
            SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), None, 0).unwrap_or_default();
        if mouse_hook.is_invalid() && key_hook.is_invalid() {
            crate::ai::trace::ai_trace(
                "browser-launch",
                "native-input-hooks-failed error=both hooks rejected",
            );
            return;
        }
        let thread_id = GetCurrentThreadId();
        *state() = Some(HookState {
            host,
            hwnd,
            pid,
            mouse_hook: mouse_hook.0 as isize,
            key_hook: key_hook.0 as isize,
            thread_id,
        });
        let mut msg = MSG::default();
        // GetMessageW returns 0 on WM_QUIT (uninstall), -1 on error.
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
    }
}

fn with_host(f: impl FnOnce(&Arc<crate::browser::chromium_host::Shared>, isize, u32)) {
    let guard = state();
    if let Some(s) = guard.as_ref() {
        f(&s.host, s.hwnd, s.pid);
    }
}

/// True when the point lands inside the hosted browser (subtree walk) or on
/// any window owned by the Chromium PID we spawned.
fn point_in_browser(hwnd: isize, pid: u32, x: i32, y: i32) -> bool {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::WindowFromPoint;
    unsafe {
        let hit = WindowFromPoint(POINT { x, y });
        if hit.0.is_null() {
            return false;
        }
        // Walk up: the hosted window is a child after SetParent, so raw
        // WindowFromPoint returns a deep descendant.
        let null_hwnd = HWND(std::ptr::null_mut());
        let mut cur = hit;
        loop {
            if cur.0 as isize == hwnd {
                return true;
            }
            let parent = GetParent(cur).unwrap_or(null_hwnd);
            if parent.0.is_null() || parent == cur {
                break;
            }
            cur = parent;
        }
        // Fallback: any window of our Chromium PID (covers popups/children
        // whose chain we cannot walk).
        let mut wpid: u32 = 0;
        GetWindowThreadProcessId(hit, Some(&mut wpid));
        if wpid == pid && pid != 0 {
            return true;
        }
        // Final fallback: same root as the hosted window.
        let root = GetAncestor(HWND(hwnd as *mut _), GA_ROOT);
        let hit_root = GetAncestor(hit, GA_ROOT);
        !root.0.is_null() && root == hit_root
    }
}

/// True when the foreground window belongs to the Chromium PID (the person is
/// interacting with the browser, not the editor). Used for keyboard, which
/// carries no position/target.
fn chromium_foreground(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let mut wpid: u32 = 0;
        GetWindowThreadProcessId(fg, Some(&mut wpid));
        wpid == pid
    }
}

#[allow(dead_code)]
fn emit(signal: crate::browser::interaction::InputSignal) {
    with_host(|host, _, _| {
        crate::browser::chromium_host::observe_native_input(host, signal);
    });
}

fn emit_for_point(signal: crate::browser::interaction::InputSignal, x: i32, y: i32) {
    with_host(|host, hwnd, pid| {
        if point_in_browser(hwnd, pid, x, y) {
            crate::browser::chromium_host::observe_native_input(host, signal);
        }
    });
}

fn classify_mouse(msg: u32, lparam: LPARAM) {
    use crate::browser::interaction::InputSignal;
    // Injected agent input re-enters here through the system broadcast.
    // Never attribute it: the agent must not take over from itself.
    let info = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
    if is_agent_marked(info.dwExtraInfo) {
        return;
    }
    match msg {
        m if m == WM_LBUTTONDOWN
            || m == WM_RBUTTONDOWN
            || m == WM_MBUTTONDOWN
            || m == WM_XBUTTONDOWN =>
        {
            // Click-to-focus: a deliberate press inside the browser surface
            // transfers OS keyboard focus to the hosted window (mouse
            // already lands there; without this, typing goes to the editor).
            // A press anywhere else returns typing ownership to the editor.
            let inside_hwnd = {
                let guard = state();
                guard.as_ref().and_then(|s| {
                    point_in_browser(s.hwnd, s.pid, info.pt.x, info.pt.y).then_some(s.hwnd)
                })
            };
            USER_IN_BROWSER.store(inside_hwnd.is_some(), Ordering::Relaxed);
            if let Some(hwnd) = inside_hwnd {
                focus_hosted_browser(hwnd);
                emit_for_point(InputSignal::Deliberate, info.pt.x, info.pt.y);
            }
        }
        m if m == WM_MOUSEWHEEL || m == WM_MOUSEHWHEEL => {
            emit_for_point(InputSignal::Incidental, info.pt.x, info.pt.y);
        }
        _ => {}
    }
}

fn classify_key(msg: u32, lparam: LPARAM) {
    use crate::browser::interaction::InputSignal;
    if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
        // Same marker rule as mouse: agent-injected keys (SendInput with
        // dwExtraInfo) must not promote. KBDLLHOOKSTRUCT carries it too.
        let marked = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) }.dwExtraInfo;
        if is_agent_marked(marked) {
            return;
        }
        with_host(|host, _, pid| {
            // WS_CHILD surfaces never own the foreground window (the root —
            // the editor — does), so the click-tracked flag is the primary
            // signal; the foreground check still covers top-level popups.
            if USER_IN_BROWSER.load(Ordering::Relaxed) || chromium_foreground(pid) {
                crate::browser::chromium_host::observe_native_input(host, InputSignal::Deliberate);
            }
        });
    }
}
