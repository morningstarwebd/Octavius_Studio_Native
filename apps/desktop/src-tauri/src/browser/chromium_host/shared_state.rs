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

/// Shared Chromium-side browser state. Plain data plus a few Arcs, so it
/// stays `Send + Sync` and cheap to clone, exactly like the CEF version.
pub struct Shared {
    pub(crate) inner: Mutex<Inner>,
    pub cancel: Cancellation,
    pub origin_floor: std::sync::atomic::AtomicU8,
    pub(crate) perceiving: crate::browser::dispatch::PerceiveSlots,
    pub(crate) agent_seq: AtomicU64,
    pub(crate) human_seq: AtomicU64,
    /// Single-flight generation for the background CDP bringup (see
    /// `ensure`). Incremented on every fresh spawn and on destroy; the
    /// bringup thread checks it and exits when it no longer matches, so a
    /// stale thread can never mark a newer session live.
    pub(crate) cdp_gen: AtomicU64,
    /// Last CDP bringup failure for this session, if any. Kept (not cleared
    /// on read) so agent calls can report WHY the visible browser is not yet
    /// drivable instead of a bare "not running".
    pub(crate) cdp_error: Mutex<Option<String>>,
    /// Singleflight for CDP bringup: held while deciding to start (or skip)
    /// the background bringup thread, so concurrent ensures never start two.
    pub(crate) bringup_lock: Mutex<()>,
    /// The CDP port of the current child, recorded at spawn so the background
    /// bringup thread can find it without racy re-derivation.
    pub(crate) bringup_port: AtomicU64,
    /// The PID of the current child, recorded at spawn for the same reason
    /// (HWND verify/repair needs it long after `ensure` returned).
    pub(crate) bringup_pid: AtomicU32,
    /// Single authority for TabInfo.created_seq. Previously both create_tab
    /// (sleep+push) and the targetCreated event computed max+1 locally, so two
    /// concurrent creates could assign the same ordinal. All assignment now
    /// goes through next_tab_seq().
    pub(crate) tab_seq: AtomicU64,
    pub(crate) cdp: Mutex<Option<Arc<CdpClient>>>,
    /// The event channel the CDP event stream feeds. `Option` so `destroy()`
    /// can take the receiver away: the old pump exits when it sees `None`, and
    /// the next `ensure()` allocates a fresh channel so events are never split
    /// between two pumps (§25).
    pub(crate) browser_events: Mutex<Option<mpsc::Receiver<serde_json::Value>>>,
    pub(crate) browser_events_tx: Mutex<mpsc::Sender<serde_json::Value>>,
    pub(crate) downloads: Mutex<Vec<DownloadRecord>>,
    pub(crate) process: Mutex<Option<BrowserProc>>,
    pub(crate) hwnd: Mutex<Option<isize>>,
    pub(crate) pending_auth: Mutex<Option<(i64, String)>>,
    pub(crate) last_agent_action: Mutex<Option<Instant>>,
    pub(crate) agent_window_ms: AtomicU64,
    pub(crate) session_generation: AtomicU64,
    pub(crate) view_seq: AtomicU64,
    pub(crate) destroyed: std::sync::atomic::AtomicBool,
    /// Deliberate-vs-incidental classifier for native (non-page) input on the
    /// hosted Chromium window: tab strip, omnibox, menus. Fed by the window
    /// subclass in `native_input.rs`; promoted signals bump `human_seq`.
    pub(crate) interaction: Mutex<InteractionMonitor>,
    /// sessionId/targetId -> targetId map built from `Target.attachedToTarget`
    /// (auto-attach), used to attribute `Browser.downloadWillBegin` to the tab
    /// that started it.
    pub(crate) frame_to_tab: Mutex<HashMap<String, String>>,
    /// Diagnostics: current/last launch correlation, resolved executable,
    /// last failure text, and last ensure duration. All plain data so the
    /// in-app panel can render real native state, not React guesses.
    pub last_launch_id: Mutex<Option<String>>,
    pub last_exe: Mutex<Option<String>>,
    pub last_error: Mutex<Option<String>>,
    pub last_ensure_ms: AtomicU64,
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
            last_launch_id: Mutex::new(None),
            last_exe: Mutex::new(None),
            last_error: Mutex::new(None),
            last_ensure_ms: AtomicU64::new(0),
        }
    }

    pub(crate) fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn cdp_client(&self) -> Option<Arc<CdpClient>> {
        self.cdp.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Single-authority tab ordinal. Atomic fetch_add so concurrent
    /// create_tab calls and targetCreated events never collide.
    pub(crate) fn next_tab_seq(&self) -> u64 {
        self.tab_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Sync tab_seq forward after bulk seeding (ensure path) so later
    /// assignments continue monotonically.
    pub(crate) fn sync_tab_seq(&self, max_seen: u64) {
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

    pub(crate) fn is_live_internal(&self) -> bool {
        self.lock().live
    }
}

#[derive(Default)]
pub(crate) struct Inner {
    pub(crate) live: bool,
    pub(crate) initialized: bool,
    pub(crate) profile: Option<PathBuf>,
    pub(crate) bounds: PhysicalRect,
    pub(crate) visible: bool,
    pub(crate) active_tab_id: Option<String>,
    pub(crate) tabs: Vec<TabInfo>,
    pub(crate) url: Option<String>,
    pub(crate) title: Option<String>,
}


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

