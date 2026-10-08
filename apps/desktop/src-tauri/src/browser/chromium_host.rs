//! **Chromium-backed browser transport.**
//!
//! Same public contract as the old CEF module, but the browser underneath is
//! a real, packaged Chromium process that owns its own window UI: real tabs,
//! real omnibox, real downloads. Rust only manages the process, hosts the
//! browser's HWND inside the Octavius browser workspace, and talks to it over
//! CDP.
//!
//! Everything upper layers already relied on — `BrowserHost`, the research
//! pipeline, the perception engine, Agent X's tool dialect — is preserved;
//! only the substrate changed.

use std::ffi::c_void;
use std::collections::HashMap;
use std::path::PathBuf;
#[cfg(not(windows))]
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::cdp_client::CdpClient;
use super::dispatch::{Cancellation, Priority};
use super::events::DownloadState;
use super::host::{
    self, BrowserReadiness, CdpPurpose, DownloadRecord, HostSessionInfo, SurfacePlacement, TabInfo,
    TabState,
};
use super::interaction::{Attribution, InputSignal, InteractionMonitor};
use super::region::{self, CssRect, GeometryProof, PhysicalRect, RegionPlan};
use super::host::CssRectWire;
use super::region::CssRectWire as RegionCssRectWire;

/// Shared Chromium-side browser state. Plain data plus a few Arcs, so it
/// stays `Send + Sync` and cheap to clone, exactly like the CEF version.
pub struct Shared {
    inner: Mutex<Inner>,
    pub cancel: Cancellation,
    pub origin_floor: std::sync::atomic::AtomicU8,
    perceiving: crate::browser::dispatch::PerceiveSlots,
    agent_seq: AtomicU64,
    human_seq: AtomicU64,
    /// Single-flight generation for the background CDP bringup (see
    /// `ensure`). Incremented on every fresh spawn and on destroy; the
    /// bringup thread checks it and exits when it no longer matches, so a
    /// stale thread can never mark a newer session live.
    cdp_gen: AtomicU64,
    /// Last CDP bringup failure for this session, if any. Kept (not cleared
    /// on read) so agent calls can report WHY the visible browser is not yet
    /// drivable instead of a bare "not running".
    cdp_error: Mutex<Option<String>>,
    /// Singleflight for CDP bringup: held while deciding to start (or skip)
    /// the background bringup thread, so concurrent ensures never start two.
    bringup_lock: Mutex<()>,
    /// The CDP port of the current child, recorded at spawn so the background
    /// bringup thread can find it without racy re-derivation.
    bringup_port: AtomicU64,
    /// The PID of the current child, recorded at spawn for the same reason
    /// (HWND verify/repair needs it long after `ensure` returned).
    bringup_pid: AtomicU32,
    /// Single authority for TabInfo.created_seq. Previously both create_tab
    /// (sleep+push) and the targetCreated event computed max+1 locally, so two
    /// concurrent creates could assign the same ordinal. All assignment now
    /// goes through next_tab_seq().
    tab_seq: AtomicU64,
    cdp: Mutex<Option<Arc<CdpClient>>>,
    /// The event channel the CDP event stream feeds. `Option` so `destroy()`
    /// can take the receiver away: the old pump exits when it sees `None`, and
    /// the next `ensure()` allocates a fresh channel so events are never split
    /// between two pumps (§25).
    browser_events: Mutex<Option<mpsc::Receiver<serde_json::Value>>>,
    browser_events_tx: Mutex<mpsc::Sender<serde_json::Value>>,
    downloads: Mutex<Vec<DownloadRecord>>,
    process: Mutex<Option<BrowserProc>>,
    hwnd: Mutex<Option<isize>>,
    pending_auth: Mutex<Option<(i64, String)>>,
    last_agent_action: Mutex<Option<Instant>>,
    agent_window_ms: AtomicU64,
    session_generation: AtomicU64,
    view_seq: AtomicU64,
    destroyed: std::sync::atomic::AtomicBool,
    /// Deliberate-vs-incidental classifier for native (non-page) input on the
    /// hosted Chromium window: tab strip, omnibox, menus. Fed by the window
    /// subclass in `native_input.rs`; promoted signals bump `human_seq`.
    interaction: Mutex<InteractionMonitor>,
    /// sessionId/targetId -> targetId map built from `Target.attachedToTarget`
    /// (auto-attach), used to attribute `Browser.downloadWillBegin` to the tab
    /// that started it.
    frame_to_tab: Mutex<HashMap<String, String>>,
}

impl Shared {
    pub fn new() -> Self {
        let (events_tx, events_rx) = mpsc::channel();
        Self {
            inner: Mutex::new(Inner::default()),
            cancel: Cancellation::new(),
            origin_floor: std::sync::atomic::AtomicU8::new(0),
            perceiving: crate::browser::dispatch::PerceiveSlots::new(Duration::from_millis(750)),
            agent_seq: AtomicU64::new(0),
            human_seq: AtomicU64::new(0),
            cdp_gen: AtomicU64::new(0),
            cdp_error: Mutex::new(None),
            bringup_lock: Mutex::new(()),
            bringup_port: AtomicU64::new(0),
            bringup_pid: AtomicU32::new(0),
            tab_seq: AtomicU64::new(0),
            cdp: Mutex::new(None),
            browser_events: Mutex::new(Some(events_rx)),
            browser_events_tx: Mutex::new(events_tx),
            downloads: Mutex::new(Vec::new()),
            process: Mutex::new(None),
            hwnd: Mutex::new(None),
            pending_auth: Mutex::new(None),
            last_agent_action: Mutex::new(None),
            agent_window_ms: AtomicU64::new(750),
            session_generation: AtomicU64::new(0),
            view_seq: AtomicU64::new(0),
            destroyed: std::sync::atomic::AtomicBool::new(false),
            interaction: Mutex::new(InteractionMonitor::new()),
            frame_to_tab: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn cdp_client(&self) -> Option<Arc<CdpClient>> {
        self.cdp.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Single-authority tab ordinal. Atomic fetch_add so concurrent
    /// create_tab calls and targetCreated events never collide.
    fn next_tab_seq(&self) -> u64 {
        self.tab_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Sync tab_seq forward after bulk seeding (ensure path) so later
    /// assignments continue monotonically.
    fn sync_tab_seq(&self, max_seen: u64) {
        let mut cur = self.tab_seq.load(Ordering::SeqCst);
        while cur < max_seen {
            match self.tab_seq.compare_exchange(
                cur,
                max_seen,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => break,
                Err(v) => cur = v,
            }
        }
    }

    fn is_live_internal(&self) -> bool {
        self.lock().live
    }
}

#[derive(Default)]
struct Inner {
    live: bool,
    initialized: bool,
    profile: Option<PathBuf>,
    bounds: PhysicalRect,
    visible: bool,
    active_tab_id: Option<String>,
    tabs: Vec<TabInfo>,
    url: Option<String>,
    title: Option<String>,
}

// ---------------------------------------------------------------------------
// Process / window management
// ---------------------------------------------------------------------------

fn browser_exe_path() -> Result<PathBuf, String> {
    // 1. Explicit override (only when a developer really means it).
    if let Ok(path) = std::env::var("OCTAVIUS_BROWSER_EXE") {
        let path = PathBuf::from(path);
        if path.exists() {
            return Ok(path);
        }
        return Err(format!(
            "{} ({}): OCTAVIUS_BROWSER_EXE points at {}, which does not exist",
            host::BROWSER_BAD_OVERRIDE,
            host::HOST_ENV_FAILED,
            path.display()
        ));
    }

    // 2. Packaged location: <exe-dir>/browser/chrome.exe OR chromium.exe.
    //    The manifest lists which one (chrome.exe for Chromium for Testing);
    //    both are accepted because old packages in the wild may still ship
    //    chromium.exe. This is the only location in a packaged install.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for exe_name in ["browser/chrome.exe", "browser/chromium.exe"] {
                let candidate = dir.join(exe_name);
                if candidate.exists() {
                    return Ok(candidate);
                }
            }
        }
    }

    // 3. Development location: the ONLY alternative, pinned to the repo via
    //    CARGO_MANIFEST_DIR at compile time so a non-default checkout still
    //    works. Exactly ONE path — there is deliberately no other fallback.
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("browser-runtime")
        .join("chrome.exe");
    if dev.exists() {
        return Ok(dev);
    }

    Err(format!(
        "{} ({}): no browser runtime found (set OCTAVIUS_BROWSER_EXE or place chrome.exe in apps/desktop/src-tauri/browser-runtime) current_exe_dir={} dev_path={}",
        host::BROWSER_NO_RUNTIME,
        host::HOST_ENV_FAILED,
        std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|p| p.display().to_string()))
            .unwrap_or_else(|| "<unknown>".to_string()),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("browser-runtime")
            .join("chrome.exe")
            .display()
    ))
}

fn free_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("{}: port alloc failed: bind 127.0.0.1:0: {e}", host::BROWSER_PORT_ALLOC_FAILED))?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|e| format!("{}: port alloc failed: {e}", host::BROWSER_PORT_ALLOC_FAILED))
}

#[cfg(windows)]
fn hwnd_of(app: &tauri::AppHandle) -> Option<*mut c_void> {
    use tauri::Manager;
    let window = app.get_webview_window("main")?;
    window.hwnd().ok().map(|hwnd| hwnd.0 as *mut c_void)
}

#[cfg(windows)]
fn parent_client_size(app: &tauri::AppHandle) -> Option<(u32, u32)> {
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
fn find_browser_hwnd_by_pid(pid: u32) -> Option<isize> {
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
fn attach_browser_window(parent: *mut c_void, child: isize) -> Result<(), String> {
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
fn audit_chromium_windows(pid: u32, attached: isize, expected_parent: *mut c_void) {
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
const BROWSER_HWND_REPAIR_FAILED: &str = "BROWSER_HWND_REPAIR_FAILED";

#[cfg(not(windows))]
pub fn verify_attachment(
    _host: &Arc<Shared>,
    _pid: u32,
    _expected_parent: *mut c_void,
) -> Result<isize, String> {
    Ok(0)
}

#[cfg(windows)]
fn set_child_bounds(child: isize, x: i32, y: i32, width: i32, height: i32) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::MoveWindow;
    unsafe {
        let _ = MoveWindow(HWND(child as *mut _), x, y, width, height, true);
    }
}

#[cfg(windows)]
fn show_child(child: isize, visible: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOW};
    unsafe {
        let _ = ShowWindow(HWND(child as *mut _), if visible { SW_SHOW } else { SW_HIDE });
    }
}

#[cfg(windows)]
fn focus_child(child: isize) {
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

fn apply_event(host: &Arc<Shared>, event: &serde_json::Value) {
    let Some(method) = event.get("method").and_then(|v| v.as_str()) else {
        return;
    };
    match method {
        "Target.attachedToTarget" => {
            // Auto-attach flattens every child target into a sessionId; keep the
            // inverted index so downloads can be attributed to their tab.
            if let Some(p) = event.get("params") {
                if let (Some(sid), Some(ti)) = (
                    p.get("sessionId").and_then(|v| v.as_str()),
                    p.get("targetInfo")
                        .and_then(|v| v.get("targetId"))
                        .and_then(|v| v.as_str()),
                ) {
                    host.frame_to_tab
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(sid.to_string(), ti.to_string());
                }
            }
        }
        "Target.detachedFromTarget" => {
            if let Some(sid) = event
                .get("params")
                .and_then(|p| p.get("sessionId"))
                .and_then(|v| v.as_str())
            {
                host.frame_to_tab
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(sid);
            }
        }
        "Target.targetCreated" => {
            // A tab created by a human pressing Ctrl+T arrives here, not on
            // targetInfoChanged; without this arm the human's new tab is
            // invisible to Agent X. Deliberately NOT made active: Chromium
            // opens new tabs as foreground, but the active flag is decided by
            // Page events — inferring it here makes the active tab flicker.
            if let Some(info) = event.get("params").and_then(|p| p.get("targetInfo")) {
                let kind = info.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let id = info.get("targetId").and_then(|v| v.as_str());
                if kind == "page" {
                    if let Some(id) = id {
                        let mut inner = host.lock();
                        if !inner.tabs.iter().any(|t| t.id == id) {
                            let seq = host.next_tab_seq();
                            let title =
                                non_empty(info.get("title").and_then(|v| v.as_str()).unwrap_or(""));
                            inner.tabs.push(TabInfo {
                                id: id.to_string(),
                                title: title.clone(),
                                url: non_empty(info.get("url").and_then(|v| v.as_str()).unwrap_or("")),
                                created_seq: seq,
                                display_title: title.unwrap_or_else(|| "New Tab".to_string()),
                                state: TabState::Loading,
                                navigation_seq: 0,
                                title_seq: 0,
                            });
                        }
                    }
                }
            }
        }
        "Target.targetInfoChanged" => {
            if let Some(info) = event.get("params").and_then(|p| p.get("targetInfo")) {
                let id = info.get("targetId").and_then(|v| v.as_str());
                let url = info.get("url").and_then(|v| v.as_str());
                let title = info.get("title").and_then(|v| v.as_str());
                if let Some(id) = id {
                    let mut inner = host.lock();
                    if let Some(tab) = inner.tabs.iter_mut().find(|t| t.id == id) {
                        if let Some(url) = url {
                            tab.url = Some(url.to_string());
                        }
                        if let Some(title) = title {
                            tab.title = Some(title.to_string());
                            tab.display_title = title.to_string();
                        }
                    }
                }
            }
        }
        "Target.targetDestroyed" => {
            if let Some(id) = event
                .get("params")
                .and_then(|p| p.get("targetId"))
                .and_then(|v| v.as_str())
            {
                let mut inner = host.lock();
                inner.tabs.retain(|t| t.id != id);
                if inner.active_tab_id.as_deref() == Some(id) {
                    inner.active_tab_id = inner.tabs.first().map(|t| t.id.clone());
                }
            }
        }
        "Target.targetActivated" => {
            // Human Ctrl+Tab (or clicking the Chromium tab strip) changes the
            // foreground target without any Octavius command. Without this arm
            // active_tab_id desyncs and Agent X acts on the wrong tab.
            if let Some(id) = event
                .get("params")
                .and_then(|p| p.get("targetId"))
                .and_then(|v| v.as_str())
            {
                let mut inner = host.lock();
                if inner.tabs.iter().any(|t| t.id == id) {
                    inner.active_tab_id = Some(id.to_string());
                }
            }
        }
        "Browser.downloadWillBegin" => {
            if let Some(params) = event.get("params") {
                // Attribute the download to the tab that started it. The event
                // carries a frameId (when Page.enable is on) or a targetId; the
                // inverted index from Target.attachedToTarget maps it to the
                // tab. A download whose origin cannot be proven is refused —
                // an empty tab_id downstream is how tabs got lost (§23).
                let frame_or_target = params
                    .get("frameId")
                    .and_then(|v| v.as_str())
                    .or_else(|| params.get("targetId").and_then(|v| v.as_str()))
                    .unwrap_or("");
                let tab_id = if frame_or_target.is_empty() {
                    String::new()
                } else {
                    host.frame_to_tab
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .get(frame_or_target)
                        .cloned()
                        .unwrap_or_default()
                };
                if tab_id.is_empty() {
                    crate::ai::trace::ai_trace(
                        "download",
                        "no frameId->tab mapping; refusing to record",
                    );
                    return;
                }
                let mut downloads = host.downloads.lock().unwrap_or_else(|e| e.into_inner());
                downloads.push(DownloadRecord {
                    id: params
                        .get("guid")
                        .and_then(|v| v.as_str())
                        .or_else(|| params.get("downloadId").and_then(|v| v.as_str()))
                        .unwrap_or("")
                        .to_string(),
                    tab_id,
                    url: params
                        .get("url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    filename: params
                        .get("suggestedFilename")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    path: None,
                    state: DownloadState::InProgress,
                    bytes_received: 0,
                    total_bytes: params
                        .get("totalBytes")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0),
                    error: None,
                });
            }
        }
        "Browser.downloadProgress" => {
            if let Some(params) = event.get("params") {
                let id = params
                    .get("guid")
                    .and_then(|v| v.as_str())
                    .or_else(|| params.get("downloadId").and_then(|v| v.as_str()))
                    .unwrap_or("")
                    .to_string();
                let mut downloads = host.downloads.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(record) = downloads.iter_mut().find(|d| d.id == id) {
                    record.bytes_received = params
                        .get("receivedBytes")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(record.bytes_received);
                    record.total_bytes = params
                        .get("totalBytes")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(record.total_bytes);
                    record.path = params
                        .get("path")
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                        .or_else(|| record.path.clone());
                    record.state = match params
                        .get("state")
                        .and_then(|v| v.as_str())
                        .unwrap_or("inProgress")
                    {
                        "completed" => DownloadState::Completed,
                        "canceled" | "interrupted" => DownloadState::Interrupted,
                        _ => DownloadState::InProgress,
                    };
                }
            }
        }
        "Fetch.authRequired" => {
            let origin = event
                .get("params")
                .and_then(|p| p.get("request"))
                .and_then(|r| r.get("url"))
                .and_then(|u| u.as_str())
                .map(origin_of)
                .unwrap_or_default();
            let mut pending = host.pending_auth.lock().unwrap_or_else(|e| e.into_inner());
            *pending = Some((
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
                origin,
            ));
        }
        "Network.responseReceived" => {
            if let Some(params) = event.get("params") {
                let status = params
                    .get("response")
                    .and_then(|r| r.get("status"))
                    .and_then(|s| s.as_i64());
                if status == Some(401) || status == Some(407) {
                    let origin = params
                        .get("response")
                        .and_then(|r| r.get("url"))
                        .and_then(|u| u.as_str())
                        .map(origin_of)
                        .unwrap_or_default();
                    let mut pending = host.pending_auth.lock().unwrap_or_else(|e| e.into_inner());
                    *pending = Some((
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0),
                        origin,
                    ));
                }
            }
        }
        "Page.frameNavigated" => {
            let mut pending = host.pending_auth.lock().unwrap_or_else(|e| e.into_inner());
            *pending = None;
        }
        _ => {}
    }
}

fn origin_of(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        if let Some(host_part) = rest.split('/').next() {
            return format!("{scheme}://{host_part}");
        }
    }
    url.to_string()
}

/// Self-binding trusted-input marker probe. It installs the listeners on
/// first call and then atomically consumes the pending flag.
const HUMAN_MARKER_PROBE: &str = r#"(function(){try{if(!window.__octaviusUserInputBound){window.__octaviusUserInputBound=true;window.__octaviusUserInput=false;document.addEventListener("pointerdown",function(e){if(e.isTrusted)window.__octaviusUserInput=true;},true);document.addEventListener("keydown",function(e){if(e.isTrusted)window.__octaviusUserInput=true;},true);}return window.__octaviusUserInput?(window.__octaviusUserInput=false,true):false;}catch(e){return false;}})()"#;

/// Read and consume the page's trusted-input marker. Returns `true` when the
/// poll was suppressed because the agent is mid-action.
fn poll_human_marker(host: &Arc<Shared>) -> bool {
    if let Some(last) = *host
        .last_agent_action
        .lock()
        .unwrap_or_else(|e| e.into_inner())
    {
        let window = Duration::from_millis(host.agent_window_ms.load(Ordering::SeqCst));
        if Instant::now() < last + window {
            return true;
        }
    }
    let Some(client) = host.cdp_client() else {
        return false;
    };
    let tab_id = host.lock().active_tab_id.clone();
    let params = serde_json::json!({"expression": HUMAN_MARKER_PROBE, "returnByValue": true})
        .to_string();
    if let Ok(raw) = client.call(
        tab_id.as_deref(),
        "Runtime.evaluate",
        &params,
        Duration::from_millis(2000),
    ) {
        if raw.contains("\"value\":true") {
            host.human_seq.fetch_add(1, Ordering::SeqCst);
        }
    }
    false
}

fn pump_events(host: Arc<Shared>) {
    loop {
        {
            let events = host
                .browser_events
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let Some(events) = events.as_ref() else {
                // The channel was reset by destroy(): this pump's session is
                // over. The next ensure() spawns a fresh pump on a fresh
                // channel.
                return;
            };
            loop {
                match events.try_recv() {
                    Ok(event) => apply_event(&host, &event),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            }
        }
        if host.is_live_internal() {
            let _suppressed = poll_human_marker(&host);
        }
        if host
            .destroyed
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

// ---------------------------------------------------------------------------
// Public free functions (mirror the old CEF contract)
// ---------------------------------------------------------------------------

pub fn is_live(host: &Arc<Shared>) -> bool {
    host.lock().live
}

/// True when a native browser window is attached (human-visible), even if CDP
/// has not converged yet. This is the "visual readiness" half of the split
/// bootstrap; `is_live` remains the "agent-control readiness" half.
pub fn has_window(host: &Arc<Shared>) -> bool {
    host.hwnd.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// Last CDP bringup failure for this session, if any.
pub fn cdp_error_text(host: &Arc<Shared>) -> Option<String> {
    host.cdp_error
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// Block up to `timeout` for CDP liveness. Used by agent command paths:
/// the human sees the browser immediately after attach, while Agent X waits
/// here for control readiness instead of failing on a still-converging port.
pub fn wait_cdp_live(host: &Arc<Shared>, timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if is_live(host) {
            return Ok(());
        }
        // Child died mid-bringup: no point waiting out the clock.
        if !child_is_alive(host) && !has_window(host) {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if is_live(host) {
        return Ok(());
    }
    Err(match cdp_error_text(host) {
        Some(detail) => format!("{detail} (agent waited for CDP)"),
        None if has_window(host) => format!(
            "{}: browser visible but CDP not ready yet; retry the command",
            host::HOST_UNAVAILABLE
        ),
        None => format!(
            "{}: the embedded browser is not running",
            host::HOST_UNAVAILABLE
        ),
    })
}

pub fn active_tab_id(host: &Arc<Shared>) -> Option<String> {
    host.lock().active_tab_id.clone()
}

pub fn active_child_handle(host: &Arc<Shared>) -> Option<isize> {
    *host.hwnd.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn runtime_version() -> Result<String, String> {
    Ok("chromium-cdp".to_string())
}

/// Owned Chromium child process.
///
/// std `Child` cannot express the spawn recipe Chromium-for-Testing 157
/// requires on Windows: `CREATE_NEW_CONSOLE` + inheritable handles +
/// hidden console window. Proven experimentally (Oct 2026):
/// - `CREATE_NO_WINDOW` + inherited stdio → STATUS_BREAKPOINT when Studio's
///   own stdio are pipes (always true under `tauri dev`, and there is no
///   console at all in the packaged GUI exe);
/// - NUL / pipe / file / redirected stdio → STATUS_BREAKPOINT;
/// - fresh hidden console + inherit → CDP opens, no visible window.
/// Raw `CreateProcessW` is the only API that expresses that combination, and
/// `Child` cannot wrap a raw handle, hence this small owner.
#[cfg(windows)]
pub struct BrowserProc {
    handle: isize,
    pid: u32,
}

#[cfg(windows)]
unsafe impl Send for BrowserProc {}
#[cfg(windows)]
unsafe impl Sync for BrowserProc {}

#[cfg(windows)]
impl BrowserProc {
    fn id(&self) -> u32 {
        self.pid
    }

    fn kill(&mut self) -> std::io::Result<()> {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::TerminateProcess;
        unsafe {
            TerminateProcess(HANDLE(self.handle as *mut _), 0)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?;
        }
        Ok(())
    }

    fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{
            GetExitCodeProcess, WaitForSingleObject, INFINITE,
        };
        use std::os::windows::process::ExitStatusExt;
        unsafe {
            if WaitForSingleObject(HANDLE(self.handle as *mut _), INFINITE) != WAIT_OBJECT_0 {
                return Err(std::io::Error::other("WaitForSingleObject failed"));
            }
            let mut code: u32 = 0;
            GetExitCodeProcess(HANDLE(self.handle as *mut _), &mut code)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?;
            Ok(std::process::ExitStatus::from_raw(code))
        }
    }

    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
        use std::os::windows::process::ExitStatusExt;
        unsafe {
            let r = WaitForSingleObject(HANDLE(self.handle as *mut _), 0);
            if r.0 == 258 {
                // WAIT_TIMEOUT
                return Ok(None);
            }
            if r != WAIT_OBJECT_0 {
                return Err(std::io::Error::other("WaitForSingleObject failed"));
            }
            let mut code: u32 = 0;
            GetExitCodeProcess(HANDLE(self.handle as *mut _), &mut code)
                .map_err(|e| std::io::Error::from_raw_os_error(e.code().0))?;
            Ok(Some(std::process::ExitStatus::from_raw(code)))
        }
    }
}

#[cfg(windows)]
impl Drop for BrowserProc {
    fn drop(&mut self) {
        use windows::Win32::Foundation::HANDLE;
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(HANDLE(self.handle as *mut _));
        }
    }
}

#[cfg(not(windows))]
type BrowserProc = std::process::Child;

/// Spawn Chromium with the production recipe (Windows): fresh hidden console,
/// inheritable handles, stdio inherited (never NUL/pipe/file/redirected).
/// Returns the owned process + pid. Non-Windows keeps plain `Command`.
fn spawn_browser_process(
    exe: &std::path::Path,
    profile: &std::path::Path,
    port: u16,
) -> Result<BrowserProc, String> {
    let args = [
        format!("--user-data-dir={}", profile.to_string_lossy()),
        format!("--remote-debugging-port={port}"),
        "--remote-debugging-address=127.0.0.1".to_string(),
        "--no-first-run".to_string(),
        "--no-default-browser-check".to_string(),
        "--disable-sync".to_string(),
        "--disable-search-engine-choice-screen".to_string(),
        "--disable-features=TranslateUI".to_string(),
    ];
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::{
            CreateProcessW, CREATE_NEW_CONSOLE, PROCESS_INFORMATION, STARTUPINFOW,
            STARTF_USESHOWWINDOW,
        };
        use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
        use windows::core::PWSTR;
        // Quote exe + each arg: profile paths contain spaces.
        let mut cmdline: Vec<u16> = Vec::new();
        let push_quoted = |buf: &mut Vec<u16>, s: &str| {
            buf.push(b'"' as u16);
            buf.extend(s.encode_utf16());
            buf.push(b'"' as u16);
            buf.push(b' ' as u16);
        };
        push_quoted(&mut cmdline, &exe.to_string_lossy());
        for a in &args {
            // Args carry their own `=` values; quote only when spaces present.
            if a.contains(' ') {
                push_quoted(&mut cmdline, a);
            } else {
                cmdline.extend(a.encode_utf16());
                cmdline.push(b' ' as u16);
            }
        }
        cmdline.push(0);
        let mut si = STARTUPINFOW::default();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as u32;
        si.dwFlags = STARTF_USESHOWWINDOW;
        si.wShowWindow = SW_HIDE.0 as u16;
        let mut pi = PROCESS_INFORMATION::default();
        unsafe {
            CreateProcessW(
                None,
                Some(PWSTR(cmdline.as_mut_ptr())),
                None,
                None,
                true, // inherit: Chromium's children need inheritable handles
                CREATE_NEW_CONSOLE,
                None,
                None,
                &si,
                &mut pi,
            )
            .map_err(|e| {
                format!(
                    "{} ({}): spawn browser exe={} profile={} port={port}: {e}",
                    host::BROWSER_SPAWN_FAILED,
                    host::HOST_ENV_FAILED,
                    exe.display(),
                    profile.display()
                )
            })?;
            // We own the process handle; the thread handle is unused.
            windows::Win32::Foundation::CloseHandle(pi.hThread).ok();
            Ok(BrowserProc {
                handle: pi.hProcess.0 as isize,
                pid: pi.dwProcessId,
            })
        }
    }
    #[cfg(not(windows))]
    {
        Command::new(exe)
            .args(&args)
            .spawn()
            .map_err(|e| {
                format!(
                    "{} ({}): spawn browser exe={} profile={} port={port}: {e}",
                    host::BROWSER_SPAWN_FAILED,
                    host::HOST_ENV_FAILED,
                    exe.display(),
                    profile.display()
                )
            })
    }
}

pub fn ensure(host: &Arc<Shared>, app: &tauri::AppHandle, profile: PathBuf) -> Result<(), String> {
    {
        let inner = host.lock();
        if inner.initialized && inner.live {
            return Ok(());
        }
    }
    // Reuse: an earlier ensure already attached a window and a bringup thread
    // is converging (or failed and the human keeps browsing). Never spawn a
    // second browser: re-trigger bringup singleflight and return visible.
    if host.lock().initialized {
        if is_live(host) {
            return Ok(());
        }
        if child_is_alive(host) {
            start_cdp_bringup(host, app, profile);
            return Ok(());
        }
        // Child died without ever going live: fall through to a fresh spawn.
        *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = None;
        host.lock().initialized = false;
    }
    let exe = browser_exe_path()?;
    let port = free_port()?;
    std::fs::create_dir_all(&profile).ok();
    #[cfg(windows)]
    let parent = hwnd_of(app).ok_or_else(|| format!("{}: no main window", host::HOST_UNAVAILABLE))?;
    #[cfg(not(windows))]
    let parent: *mut c_void = std::ptr::null_mut();

    let child = spawn_browser_process(&exe, &profile, port)?;
    let pid = child.id();
    host.bringup_port.store(port as u64, Ordering::SeqCst);
    host.bringup_pid.store(pid, Ordering::SeqCst);
    crate::ai::trace::ai_trace(
        "browser-launch",
        format!(
            "spawn exe={} pid={pid} profile={} port={port} console=new-hidden args=--user-data-dir,--remote-debugging-port={port},--remote-debugging-address=127.0.0.1",
            exe.display(),
            profile.display()
        ),
    );
    {
        let mut proc_guard = host.process.lock().unwrap_or_else(|e| e.into_inner());
        *proc_guard = Some(child);
    }

    // Fresh channel per ensure(): destroy() takes the old receiver away, so
    // a re-ensure must hand the CDP client a new one. Cheap either way.
    let (events_tx, events_rx) = mpsc::channel();
    *host.browser_events.lock().unwrap_or_else(|e| e.into_inner()) = Some(events_rx);
    *host
        .browser_events_tx
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = events_tx;

    // FAST PATH (visual): attach the native window first so the human sees
    // the real browser in ~seconds. CDP readiness no longer gates visibility.
    #[cfg(windows)]
    {
        let attach_deadline = Instant::now() + Duration::from_secs(15);
        let mut attached: Option<isize> = None;
        while Instant::now() < attach_deadline {
            if let Some(hwnd) = find_browser_hwnd_by_pid(pid) {
                if attach_browser_window(parent, hwnd).is_ok() {
                    attached = Some(hwnd);
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let hwnd = match attached {
            Some(h) => h,
            None => {
                // Rollback: nothing visible was ever produced; kill and reap.
                if let Some(mut c) = host
                    .process
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                {
                    let _ = c.kill();
                    let _ = c.wait();
                }
                return Err(format!(
                    "{} ({}): browser main window not found pid={pid} port={port} (no Chrome_WidgetWin_1 in 15s)",
                    host::BROWSER_HWND_FAILED,
                    host::HOST_ENV_FAILED
                ));
            }
        };
        {
            let mut guard = host.hwnd.lock().unwrap_or_else(|e| e.into_inner());
            *guard = Some(hwnd);
        }
        {
            let mut inner = host.lock();
            inner.profile = Some(profile.clone());
            inner.visible = true;
            inner.initialized = true;
        }
        // Window ownership audit: enumerate every top-level window of our
        // Chromium PID, verify the attached parent really is the Octavius
        // main window, and hide stray top-level Chrome windows (each one is
        // a taskbar icon the user never asked for).
        audit_chromium_windows(pid, hwnd, parent);
        // Cross-process input observer (low-level hooks, not subclass: the
        // browser lives in another process). Best-effort, never fatal.
        if let Err(hook_error) =
            crate::browser::native_input::install(Arc::clone(host), hwnd, pid)
        {
            crate::ai::trace::ai_trace(
                "browser-launch",
                format!("native-input-observer-failed error={hook_error}"),
            );
        }
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!("browser-visible hwnd={hwnd} pid={pid} port={port}"),
        );
    }
    #[cfg(not(windows))]
    {
        let _ = (parent, pid);
        {
            let mut inner = host.lock();
            inner.profile = Some(profile.clone());
            inner.visible = true;
            inner.initialized = true;
        }
    }

    // SLOW PATH (control): CDP converges in the background. Agent calls wait
    // for it in `request_embedded`; the human already sees the browser.
    start_cdp_bringup(host, app, profile);
    Ok(())
}

/// True when we own a child process that has not exited.
fn child_is_alive(host: &Arc<Shared>) -> bool {
    match host
        .process
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_mut()
    {
        Some(c) => matches!(c.try_wait(), Ok(None)),
        None => false,
    }
}

/// Start (singleflight) the background CDP bringup for the current session.
/// Never kills the browser on failure: a CDP-dead browser is still a usable
/// visible browser for the human; the failure is recorded for agent calls.
fn start_cdp_bringup(host: &Arc<Shared>, app: &tauri::AppHandle, profile: PathBuf) {
    let _single = host
        .bringup_lock
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if is_live(host) {
        return;
    }
    let gen = host.cdp_gen.fetch_add(1, Ordering::SeqCst) + 1;
    *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let host = Arc::clone(host);
    let app = app.clone();
    std::thread::spawn(move || {
        cdp_bringup_thread(host, app, profile, gen);
    });
}

/// Background CDP convergence. Runs `start_cdp_bringup`'s generation; exits
/// silently when superseded (destroy / fresh spawn) instead of marking a
/// newer session with an older result.
fn cdp_bringup_thread(host: Arc<Shared>, app: tauri::AppHandle, profile: PathBuf, gen: u64) {
    use tauri::Emitter as _;
    if host.cdp_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    // Recover the spawn port: it is the only per-session value the thread
    // needs, and it was fixed at spawn. Re-derive from the child's absence
    // is impossible, so read it from the last spawn trace context stored on
    // the host.
    let port = host.bringup_port.load(Ordering::SeqCst) as u16;
    if port == 0 {
        *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
            Some("no bringup port recorded".to_string());
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut attempts: u32 = 0;
    let mut last_err = String::from("no attempt");
    let mut ready = false;
    while Instant::now() < deadline {
        if host.cdp_gen.load(Ordering::SeqCst) != gen {
            return;
        }
        attempts += 1;
        if CdpClient::probe(port) {
            ready = true;
            break;
        }
        last_err = CdpClient::probe_error(port).unwrap_or_else(|| "unknown".to_string());
        std::thread::sleep(Duration::from_millis(150));
    }
    if host.cdp_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    if !ready {
        let (alive, exit_code) = match host
            .process
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            Some(c) => match c.try_wait() {
                Ok(None) => (true, None),
                Ok(Some(s)) => (false, s.code()),
                Err(_) => (false, None),
            },
            None => (false, None),
        };
        let detail = format!(
            "{} ({}): browser did not open CDP port exe_port={port} attempts={attempts} alive={alive} exit_code={} last={last_err} profile={}",
            host::BROWSER_CDP_PORT_FAILED,
            host::HOST_ENV_FAILED,
            exit_code.map(|c| c.to_string()).unwrap_or_else(|| "<running/none>".to_string()),
            profile.display()
        );
        *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(detail.clone());
        crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
        let _ = app.emit(
            "octavius://browser-host-state",
            session_info(&host, &app),
        );
        return;
    }
    crate::ai::trace::ai_trace("browser-launch", format!("cdp-ready port={port}"));
    let events_tx = host
        .browser_events_tx
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let client = Arc::new(CdpClient::new(
        port,
        events_tx,
        super::downloads::browser_download_root(),
    ));
    {
        let mut guard = host.cdp.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(Arc::clone(&client));
    }
    if let Err(error) = client.start_event_stream() {
        let detail = format!(
            "{} ({}): browser session port={port}: {error}",
            host::BROWSER_CDP_SESSION_FAILED,
            host::HOST_ENV_FAILED
        );
        *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = Some(detail.clone());
        crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
        let _ = app.emit(
            "octavius://browser-host-state",
            session_info(&host, &app),
        );
        return;
    }
    if host.cdp_gen.load(Ordering::SeqCst) != gen {
        return;
    }
    // The window Chromium showed at attach time may already be stale (it
    // recreates top-level windows during startup). Verify BEFORE seeding
    // tabs, so the tab registry and the visible window describe the same
    // browser. A repair re-attaches; a failed repair is fatal to control
    // (the human may still see a window, but we refuse to drive a browser
    // we cannot authoritatively name).
    #[cfg(windows)]
    {
        let pid = host.bringup_pid.load(Ordering::SeqCst);
        let parent = hwnd_of(&app);
        match (pid, parent) {
            (0, _) => {
                let detail = "bringup lost its child before verify".to_string();
                *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(detail.clone());
                crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
                return;
            }
            (_, None) => {
                let detail = "no main window for verify".to_string();
                *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(detail.clone());
                crate::ai::trace::ai_trace("browser-launch", format!("cdp-bringup-failed {detail}"));
                return;
            }
            (pid, Some(parent)) => {
                if let Err(error) = verify_attachment(&host, pid, parent) {
                    *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) =
                        Some(error.clone());
                    crate::ai::trace::ai_trace(
                        "browser-launch",
                        format!("cdp-bringup-failed {error}"),
                    );
                    let _ = app.emit(
                        "octavius://browser-host-state",
                        session_info(&host, &app),
                    );
                    return;
                }
            }
        }
    }
    {
        let targets = client.list_targets();
        let mut inner = host.lock();
        inner.live = true;
        host.session_generation.fetch_add(1, Ordering::SeqCst);
        for t in targets.into_iter().filter(|t| t.is_page()) {
            let seq = host.next_tab_seq();
            inner.tabs.push(TabInfo {
                id: t.id,
                title: if t.title.is_empty() { None } else { Some(t.title.clone()) },
                url: if t.url.is_empty() { None } else { Some(t.url.clone()) },
                created_seq: seq,
                display_title: if t.title.is_empty() {
                    "New Tab".to_string()
                } else {
                    t.title.clone()
                },
                state: TabState::Ready,
                navigation_seq: 0,
                title_seq: 0,
            });
        }
        inner.active_tab_id = inner.tabs.first().map(|t| t.id.clone());
        inner.url = inner.tabs.first().and_then(|t| t.url.clone());
        inner.title = inner.tabs.first().and_then(|t| t.title.clone());
        crate::ai::trace::ai_trace(
            "browser-launch",
            format!(
                "tabs initial={} active={}",
                inner.tabs.len(),
                inner.active_tab_id.as_deref().unwrap_or("none")
            ),
        );
    }
    std::thread::spawn({
        let host = Arc::clone(&host);
        move || pump_events(host)
    });
    let _ = app.emit(
        "octavius://browser-host-state",
        session_info(&host, &app),
    );
}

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
fn project_tabs(previous: &[TabInfo], targets: &[super::cdp_client::TargetInfo]) -> Vec<TabInfo> {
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
fn non_empty(value: &str) -> Option<String> {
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
            show_child(hwnd, true);
        }
        host.lock().visible = true;
        return Ok(());
    }
    if let Some(hwnd) = *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) {
        show_child(hwnd, visible);
    }
    host.lock().visible = visible;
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

pub fn note_agent_action(host: &Arc<Shared>) {
    host.agent_seq.fetch_add(1, Ordering::SeqCst);
    *host
        .last_agent_action
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    // Arm the interaction monitor's suppression window too: the native input
    // observer classifies through the same monitor, and the agent's own
    // synthetic clicks must never be read as a human takeover there either.
    host.interaction
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .note_agent_action(Instant::now());
}

pub fn human_seq(host: &Arc<Shared>) -> u64 {
    host.human_seq.load(Ordering::SeqCst)
}

/// Feed one classified native input signal into the host's interaction
/// monitor. A deliberate signal outside the agent's suppression window is
/// promoted exactly like the page-level marker, and the promotion bumps
/// `human_seq` — which is what the runtime's ownership transition reads.
/// Incidental signals (scroll, pointer motion) are recorded but never
/// promote on their own.
pub fn observe_native_input(host: &Arc<Shared>, signal: InputSignal) {
    let now = Instant::now();
    let promotion = host
        .interaction
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .observe(signal, now);
    if matches!(promotion, Attribution::Human) {
        host.human_seq.fetch_add(1, Ordering::SeqCst);
        crate::ai::trace::ai_trace(
            "browser-ownership",
            "native input promoted to human takeover",
        );
    }
}

pub fn configure_input(agent_window_ms: i32) {
    let _ = agent_window_ms;
}

pub fn destroy(host: &Arc<Shared>, _app: &tauri::AppHandle) -> Result<(), String> {
    // 1. Stop the pump so it cannot race the kill.
    host.destroyed
        .store(true, std::sync::atomic::Ordering::SeqCst);
    // 1b. Cancel any in-flight CDP bringup so a stale thread can never mark
    // the next session live, and drop its hooks.
    host.cdp_gen.fetch_add(1, Ordering::SeqCst);
    *host.cdp_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
    host.bringup_port.store(0, Ordering::SeqCst);
    host.bringup_pid.store(0, Ordering::SeqCst);
    crate::browser::native_input::uninstall();

    // 2. Kill the process we own.
    if let Some(mut child) = host
        .process
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
    {
        let _ = child.kill();
        let _ = child.wait();
    }

    // 3. Clear the session state transactionally so a future ensure() starts
    //    fresh instead of short-circuiting on a stale `live` flag.
    {
        let mut inner = host.lock();
        inner.live = false;
        inner.initialized = false;
        inner.tabs.clear();
        inner.active_tab_id = None;
        inner.url = None;
        inner.title = None;
        inner.profile = None;
        inner.bounds = PhysicalRect::default();
        inner.visible = false;
    }

    // 4. Drop the CDP client, any HWND ref, and the event channel: taking the
    //    receiver ends the pump thread for this session, and the next ensure()
    //    allocates a fresh channel (§25).
    *host.cdp.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *host.hwnd.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *host.browser_events.lock().unwrap_or_else(|e| e.into_inner()) = None;

    // 5. Reset the pump gate AND the per-session bookkeeping, so a fresh
    //    session starts with the same baseline as the very first one. The
    //    pump thread re-reads `destroyed` and exits; the next ensure() spawns
    //    a new one against the cleared flag.
    host.destroyed
        .store(false, std::sync::atomic::Ordering::SeqCst);
    *host.pending_auth.lock().unwrap_or_else(|e| e.into_inner()) = None;
    host.downloads
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    host.frame_to_tab
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clear();
    Ok(())
}

pub fn cancel(host: &Arc<Shared>) {
    host.cancel.cancel();
}

pub fn reset_cancel(host: &Arc<Shared>) {
    host.cancel.reset();
}

pub fn is_cancelled(host: &Arc<Shared>) -> bool {
    host.cancel.is_cancelled()
}

pub fn cancellation(host: &Arc<Shared>) -> Cancellation {
    host.cancel.clone()
}

pub fn perceive_slot(host: &Arc<Shared>, tab: Option<&str>) -> super::dispatch::PerceiveSlotGuard {
    let name = tab
        .map(str::to_string)
        .or_else(|| active_tab_id(host))
        .unwrap_or_default();
    host.perceiving.acquire(&name)
}

pub fn admission_floor(host: &Arc<Shared>, priority: Priority) -> host::OriginFloorGuard {
    let previous = host
        .origin_floor
        .swap(priority.as_rank(), std::sync::atomic::Ordering::SeqCst);
    host::OriginFloorGuard {
        host: Arc::clone(host),
        previous,
    }
}

pub fn perception_in_flight(host: &Arc<Shared>, tab: Option<&str>) -> bool {
    let name = tab
        .map(str::to_string)
        .or_else(|| active_tab_id(host))
        .unwrap_or_default();
    host.perceiving.is_busy(&name)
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

#[cfg(test)]
mod tests {
    use super::super::cdp_client::TargetInfo;
    use super::*;

    fn target(id: &str, kind: &str, url: &str, title: &str) -> TargetInfo {
        TargetInfo {
            id: id.to_string(),
            kind: kind.to_string(),
            url: url.to_string(),
            title: title.to_string(),
            websocket_url: String::new(),
        }
    }

    fn tab(id: &str, created_seq: u64) -> TabInfo {
        TabInfo {
            id: id.to_string(),
            title: None,
            url: None,
            created_seq,
            display_title: "New Tab".to_string(),
            state: TabState::New,
            navigation_seq: 0,
            title_seq: 0,
        }
    }

    #[test]
    fn only_page_targets_become_tabs() {
        // The browser also reports workers and other targets. A worker is not
        // something a person can switch to, so projecting it would invent tabs
        // the user cannot see or close.
        let tabs = project_tabs(
            &[],
            &[
                target("t1", "page", "https://duckduckgo.com/", "DuckDuckGo"),
                target("w1", "service_worker", "https://x/sw.js", ""),
                target("b1", "browser", "", ""),
            ],
        );
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].id, "t1");
        assert_eq!(tabs[0].title.as_deref(), Some("DuckDuckGo"));
        assert_eq!(tabs[0].display_title, "DuckDuckGo");
    }

    #[test]
    fn a_tab_that_has_not_navigated_yet_is_unknown_not_blank() {
        // `about:blank` is a real URL and an empty title is real too, but a
        // strip that renders `about:blank` and `""` looks broken. `None` is the
        // honest answer and the label falls back to "New Tab".
        let tabs = project_tabs(
            &[],
            &[target("t1", "page", "about:blank", "")],
        );
        assert_eq!(tabs[0].title, None);
        assert_eq!(tabs[0].url, None);
        assert_eq!(tabs[0].display_title, "New Tab");
    }

    #[test]
    fn the_creation_ordinal_survives_a_refresh() {
        // The ordinal is what keeps the strip stable while the browser
        // reorders or renames tabs. Recomputing it from list position would
        // renumber every tab on every snapshot.
        let previous = vec![tab("t1", 1), tab("t2", 2)];
        let tabs = project_tabs(
            &previous,
            &[
                target("t2", "page", "https://b.example/", "B"),
                target("t1", "page", "https://a.example/", "A"),
                target("t3", "page", "https://c.example/", "C"),
            ],
        );
        let seq = |id: &str| tabs.iter().find(|t| t.id == id).unwrap().created_seq;
        assert_eq!(seq("t1"), 1);
        assert_eq!(seq("t2"), 2);
        // A tab the browser created behind our back has no ordinal yet; the
        // host assigns the next one rather than pretending it was first.
        assert_eq!(seq("t3"), 3);
    }

    #[test]
    fn a_closed_tab_disappears_because_the_browser_said_so() {
        // React is not the source of truth. If the browser closed a tab, the
        // projection must not resurrect it from cached state.
        let previous = vec![tab("t1", 1), tab("t2", 2)];
        let tabs = project_tabs(&previous, &[target("t1", "page", "https://a/", "A")]);
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].id, "t1");
    }

    #[test]
    fn an_auth_wall_is_detected_from_the_browser_not_from_a_button() {
        let host = Arc::new(Shared::new());
        assert!(!waiting_for_user(&host));
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Network.responseReceived",
                "params": {
                    "response": {"status": 401, "url": "https://example.com/login"}
                }
            }),
        );
        assert!(waiting_for_user(&host));
        // A navigation after the wall means it was answered, one way or another.
        apply_event(&host, &serde_json::json!({"method": "Page.frameNavigated", "params": {}}));
        assert!(!waiting_for_user(&host));
    }

    #[test]
    fn an_agent_action_suppresses_the_human_signal() {
        // The direction that matters: the agent's own synthetic input must
        // never be read as a person taking the browser.
        let host = Arc::new(Shared::new());
        note_agent_action(&host);
        // The poll reports `true` (suppressed) while the agent window is open:
        // nothing inside it may be consumed as a human signal, and the
        // human_seq must not have moved.
        let blocked = poll_human_marker(&host);
        assert!(blocked, "the poll is suppressed inside the agent window");
        assert_eq!(human_seq(&host), 0, "no marker may be consumed inside the agent window");
    }

    #[test]
    fn a_download_keeps_its_identity_across_both_events() {
        let host = Arc::new(Shared::new());
        // The runtime learns frame->tab from auto-attach; without a provable
        // origin the download is refused, so the test seeds the same mapping
        // a live session would have.
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Target.attachedToTarget",
                "params": {"sessionId": "s-1", "targetInfo": {"targetId": "t-1"}}
            }),
        );
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Browser.downloadWillBegin",
                "params": {
                    "guid": "dl-1",
                    "frameId": "s-1",
                    "url": "https://x/a.mp4",
                    "suggestedFilename": "a.mp4",
                    "totalBytes": 100
                }
            }),
        );
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Browser.downloadProgress",
                "params": {"guid": "dl-1", "state": "completed", "receivedBytes": 100, "path": "C:\\tmp\\a.mp4"}
            }),
        );
        let records = downloads_snapshot(&host);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, "dl-1");
        assert_eq!(records[0].filename, "a.mp4");
        assert_eq!(records[0].bytes_received, 100);
        assert!(matches!(records[0].state, DownloadState::Completed));
        assert_eq!(records[0].tab_id, "t-1", "download carries its tab");
        assert_eq!(records[0].path.as_deref(), Some("C:\\tmp\\a.mp4"));
    }

    #[test]
    fn auth_prompt_returns_pending_origin() {
        // §B.6: the prompt must be readable from the host's own state, not
        // answered with a constant `None`.
        let host = Arc::new(Shared::new());
        assert_eq!(auth_prompt(&host), None);
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Network.responseReceived",
                "params": {
                    "response": {"status": 401, "url": "https://example.com/login"}
                }
            }),
        );
        assert_eq!(auth_prompt(&host), Some("https://example.com".to_string()));
        apply_event(
            &host,
            &serde_json::json!({"method": "Page.frameNavigated", "params": {}}),
        );
        assert_eq!(auth_prompt(&host), None);
    }

    #[test]
    fn download_carries_origin_tab_id() {
        // §B.7: a download must name the tab that started it. Without the
        // frame->tab mapping the record used to carry an empty tab_id.
        let host = Arc::new(Shared::new());
        host.frame_to_tab
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert("frame-A".to_string(), "tab-1".to_string());
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Browser.downloadWillBegin",
                "params": {
                    "guid": "dl-1",
                    "frameId": "frame-A",
                    "url": "https://x/a.mp4",
                    "suggestedFilename": "a.mp4"
                }
            }),
        );
        let records = downloads_snapshot(&host);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].tab_id, "tab-1");
    }

    #[test]
    fn a_download_with_no_proven_origin_is_refused() {
        // An unmapped download is not recorded with a blank tab_id; it is
        // refused, because a blank owner is how tabs got lost.
        let host = Arc::new(Shared::new());
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Browser.downloadWillBegin",
                "params": {"guid": "dl-9", "frameId": "unknown-frame"}
            }),
        );
        assert!(downloads_snapshot(&host).is_empty());
    }

    #[test]
    fn target_created_adds_a_tab() {
        // §B.8: Ctrl+T arrives on Target.targetCreated, which used to be
        // unhandled, so a human's new tab was invisible to Agent X.
        let host = Arc::new(Shared::new());
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Target.targetCreated",
                "params": {
                    "targetInfo": {
                        "targetId": "t9",
                        "type": "page",
                        "title": "New Tab",
                        "url": "about:blank"
                    }
                }
            }),
        );
        let inner = host.lock();
        assert_eq!(inner.tabs.len(), 1);
        assert_eq!(inner.tabs[0].id, "t9");
        // Deliberately not made active: the flag is decided by Page events.
        assert_eq!(inner.active_tab_id, None);
    }

    #[test]
    fn target_created_event_for_a_worker_is_ignored() {
        let host = Arc::new(Shared::new());
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Target.targetCreated",
                "params": {
                    "targetInfo": {
                        "targetId": "w1",
                        "type": "service_worker",
                        "url": "https://x/sw.js"
                    }
                }
            }),
        );
        assert!(host.lock().tabs.is_empty());
    }

    #[test]
    fn detached_from_target_drops_its_frame_mapping() {
        let host = Arc::new(Shared::new());
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Target.attachedToTarget",
                "params": {"sessionId": "s1", "targetInfo": {"targetId": "tab-1"}}
            }),
        );
        assert!(host
            .frame_to_tab
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key("s1"));
        apply_event(
            &host,
            &serde_json::json!({
                "method": "Target.detachedFromTarget",
                "params": {"sessionId": "s1"}
            }),
        );
        assert!(!host
            .frame_to_tab
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key("s1"));
    }

    #[test]
    fn native_input_promotes_on_lbuttondown() {
        // §C.2: a deliberate native signal (click on the browser's own chrome)
        // outside the agent window bumps human_seq, which is what the runtime
        // reads to hand the tab to the human.
        let host = Arc::new(Shared::new());
        assert_eq!(human_seq(&host), 0);
        observe_native_input(&host, InputSignal::Deliberate);
        assert_eq!(human_seq(&host), 1);
    }

    #[test]
    fn a_lone_native_scroll_never_promotes() {
        let host = Arc::new(Shared::new());
        for _ in 0..50 {
            observe_native_input(&host, InputSignal::Incidental);
        }
        assert_eq!(human_seq(&host), 0);
    }

    #[test]
    fn an_agent_action_suppresses_the_native_signal_too() {
        let host = Arc::new(Shared::new());
        note_agent_action(&host);
        observe_native_input(&host, InputSignal::Deliberate);
        assert_eq!(human_seq(&host), 0, "the agent's own click is not a takeover");
    }

    #[test]
    fn browser_exe_path_prefers_the_pinned_layout() {        // §A.3: resolution is override -> packaged -> single dev path -> fail.
        // With no env override in the test process, the answer must be the one
        // pinned repo location when it exists, and the failure message must
        // name both remedies when it does not.
        let resolved = browser_exe_path();
        match resolved {
            Ok(path) => {
                let text = path.to_string_lossy().replace('\\', "/");
                assert!(
                    text.ends_with("browser-runtime/chrome.exe"),
                    "unexpected runtime path: {text}"
                );
            }
            Err(message) => {
                assert!(message.contains(host::HOST_ENV_FAILED));
                assert!(message.contains("OCTAVIUS_BROWSER_EXE"));
            }
        }
    }

    /// Live spawn race test (opt-in): proves the production spawn recipe
    /// (`spawn_browser_process`: fresh hidden console + inherit) reaches CDP.
    /// Regression guard for BROWSER_CDP_PORT_FAILED/exit 0x80000003, which was
    /// caused first by an incomplete dev resource copy (missing locales/) and
    /// would recur with NUL/pipe/file/redirected stdio or CREATE_NO_WINDOW.
    /// Run: `$env:OCTAVIUS_LIVE_SPAWN_TEST=1; cargo test --lib live_spawn`
    #[test]
    fn live_spawn_reaches_cdp_with_nul_stdio() {
        if std::env::var("OCTAVIUS_LIVE_SPAWN_TEST").is_err() {
            return;
        }
        let exe = match browser_exe_path() {
            Ok(p) => p,
            Err(e) => panic!("no runtime: {e}"),
        };
        let profile = std::env::temp_dir().join("octavius-live-spawn-test");
        let _ = std::fs::create_dir_all(&profile);
        let port = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let mut child = spawn_browser_process(&exe, &profile, port).expect("spawn");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut ok = false;
        while std::time::Instant::now() < deadline {
            if CdpClient::probe(port) {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let exit = child.try_wait().ok().flatten().map(|s| s.code());
        let _ = child.kill();
        let _ = child.wait();
        assert!(ok, "CDP never opened (exit={exit:?}) — spawn recipe regressed");
    }
}
