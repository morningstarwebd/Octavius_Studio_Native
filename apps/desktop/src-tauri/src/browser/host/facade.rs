use std::path::PathBuf;
use std::sync::Arc;
use crate::browser::region::{CssRect, PhysicalRect, RegionPlan, Viewport};
use crate::browser::dispatch::{Cancellation, FairQueue, PerceiveSlotGuard, PerceiveSlots, Priority, TabQueues};
use super::types::*;

pub const HANDLER_POOL_CAP: usize = 64;

/// The browser child, as owned by native code.
///
/// Cheap to clone and safe to keep in `AppState`: every field is atomic or a
/// mutex over plain data — tab ids, child window handles, geometry. The
/// WebView2 COM objects themselves live in UI-thread-local storage and are
/// never here; see the module docs for the production trace that proved any
/// cross-thread handoff of them fails with `0x80040155`.
#[derive(Clone)]
pub struct BrowserHost {
    inner: Arc<crate::browser::chromium_host::Shared>,
}

impl std::fmt::Debug for BrowserHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrowserHost")
            .field("live", &self.is_live())
            .finish()
    }
}

impl Default for BrowserHost {
    fn default() -> Self {
        Self::new()
    }
}

/// Installed WebView2 Runtime version, without creating anything (see
/// `crate::browser::chromium_host::runtime_version` for what an answer proves).
#[cfg(windows)]
pub fn webview2_runtime_version() -> Result<String, String> {
    crate::browser::chromium_host::runtime_version()
}

/// Non-Windows: there is no WebView2 to version.
#[cfg(not(windows))]
pub fn webview2_runtime_version() -> Result<String, String> {
    Err(format!(
        "{}: the embedded browser is Windows-only",
        HOST_UNAVAILABLE
    ))
}

impl BrowserHost {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(crate::browser::chromium_host::Shared::new()),
        }
    }

    /// Whether any tab is attached right now.
///
/// This is the answer to "did a React unmount destroy my session?", and it is
/// the invariant the embedding slice exists to establish: after a hide and a
/// later show, this must still be `true`.
    pub fn is_live(&self) -> bool {
        crate::browser::chromium_host::is_live(&self.inner)
    }

    /// Whether the native browser window is attached (visible to the human),
    /// independent of CDP/agent readiness.
    pub fn has_window(&self) -> bool {
        crate::browser::chromium_host::has_window(&self.inner)
    }

    /// Block for CDP/agent-control readiness (see `chromium_host::wait_cdp_live`).
    pub fn wait_cdp_live(&self, timeout: std::time::Duration) -> Result<(), String> {
        crate::browser::chromium_host::wait_cdp_live(&self.inner, timeout)
    }

    /// The active tab's id, if there is one.
    pub fn active_tab_id(&self) -> Option<String> {
        crate::browser::chromium_host::active_tab_id(&self.inner)
    }

    /// The active tab's child window handle, without any CDP round trip.
    ///
    /// The visible-cursor path needs a window to move the pointer over, and it
    /// needs it without perceiving first: the probe that finds the point is
    /// what triggers the perceive. `session_info` would work but costs a
    /// document probe on every click.
    pub fn active_child_handle(&self) -> Option<isize> {
        crate::browser::chromium_host::active_child_handle(&self.inner)
    }

    /// Create the environment and the first tab if they do not exist yet.
    /// Idempotent: on a live host it returns immediately, because the browser
    /// has to survive a React remount.
    ///
    /// Dispatched onto the WebView2 UI thread internally, so it is safe to call
    /// from a Tauri command thread.
    pub fn ensure(&self, app: &tauri::AppHandle, profile: PathBuf) -> Result<(), String> {
        crate::browser::chromium_host::ensure(&self.inner, app, profile)
    }

    /// Same as `ensure` but names the caller for diagnostics (`manual-ui`,
    /// `agent-open`, `research-start`, ...). Every Tauri entry point must pass
    /// its own origin so manual and agent launches trace separately even
    /// though they share the native runtime.
    pub fn ensure_with_entry(
        &self,
        app: &tauri::AppHandle,
        profile: PathBuf,
        entry: &str,
    ) -> Result<(), String> {
        crate::browser::chromium_host::ensure_with_entry(&self.inner, app, profile, entry)
    }

    /// Current native diagnostic snapshot (process, CDP, window, last error).
    /// The panel renders this, never a React checkbox, as browser truth.
    pub fn diag_snapshot(
        &self,
        _app: &tauri::AppHandle,
    ) -> crate::browser::chromium_host::BrowserDiagSnapshot {
        crate::browser::chromium_host::diag_snapshot(&self.inner)
    }

    /// Open a tab. The new tab becomes active, the way a `Ctrl+T` tab does —
    /// the page the user sees is the page the agent will act on next.
    pub fn create_tab(
        &self,
        app: &tauri::AppHandle,
        url: Option<&str>,
    ) -> Result<TabInfo, String> {
        // A New Tab lands on the browser home, not on `about:blank`. An explicit
        // URL is honoured exactly as given, so a genuinely blank tab remains
        // available to anything that actually wants one.
        let target = url.map(str::to_string).or_else(|| {
            Some(BROWSER_HOME_URL.to_string())
        });
        crate::browser::chromium_host::create_tab(&self.inner, app, target.as_deref())
    }

    /// Make a tab active. The previously active child window hides; the new one
    /// shows at the stored region. Hidden tabs keep their controllers, so their
    /// sessions survive the switch.
    pub fn switch_tab(&self, app: &tauri::AppHandle, id: &str) -> Result<TabInfo, String> {
        crate::browser::chromium_host::switch_tab(&self.inner, app, id)
    }

    /// Close a tab for good. If it was active, a surviving tab becomes active;
    /// if none survives, the host goes quiet but keeps its environment, so a
    /// later `ensure` is fast.
    pub fn close_tab(&self, app: &tauri::AppHandle, id: &str) -> Result<Vec<TabInfo>, String> {
        crate::browser::chromium_host::close_tab(&self.inner, app, id)
    }

    /// Every tab, active first. Never fails: with no tabs this is empty.
    pub fn list_tabs(&self, app: &tauri::AppHandle) -> Vec<TabInfo> {
        crate::browser::chromium_host::list_tabs(&self.inner, app)
    }

    /// Place the browser at the region React reported.
    ///
    /// The viewport and the webview's own origin are read on the UI thread inside
    /// the same closure that applies the placement, so the plan React is told
    /// about is the plan the window was actually given — including any clamp
    /// [`super::region`] applied.
    pub fn set_region(
        &self,
        app: &tauri::AppHandle,
        rect: CssRect,
        scale: f64,
    ) -> Result<RegionPlan, String> {
        crate::browser::chromium_host::set_region(&self.inner, app, rect, scale)
    }

    /// Place the surface and set its visibility in ONE UI-thread dispatch.
    ///
    /// `set_region` followed by `set_visible` used to be two commands, two
    /// dispatches, and therefore two moments a native event or a second
    /// reporter could slip between. Reporting a rectangle while the child was
    /// still hidden, then showing it, means the window can appear against the
    /// *previous* rectangle; reporting and hiding means it can stay visible at
    /// a rectangle the panel has already given up. Neither is exotic — it is
    /// the ordinary ordering of two independent commands — and both look
    /// identical from the outside: a browser that is cut off, offset, or
    /// painted where it no longer belongs.
    ///
    /// One dispatch makes the pair unobservable. The returned
    /// [`SurfacePlacement`] also states what was *applied* as well as what was
    /// asked for, so a divergence is a number in a log rather than a screenshot
    /// somebody has to interpret.
    pub fn set_surface(
        &self,
        app: &tauri::AppHandle,
        rect: CssRect,
        scale: f64,
        visible: bool,
    ) -> Result<SurfacePlacement, String> {
        crate::browser::chromium_host::set_surface(&self.inner, app, rect, scale, visible)
    }

    /// Hide without destroying.
    ///
    /// The single most important method in this file. Cookies, auth state, tabs,
    /// scroll position and a paused human takeover all live in the controller,
    /// so a React unmount that destroyed instead of hid would throw away exactly
    /// the state the user is meant to keep.
    pub fn hide(&self, app: &tauri::AppHandle) -> Result<(), String> {
        crate::browser::chromium_host::set_visible(&self.inner, app, false)
    }

    /// Show again at the last applied bounds. The same session comes back.
    pub fn show(&self, app: &tauri::AppHandle) -> Result<(), String> {
        crate::browser::chromium_host::set_visible(&self.inner, app, true)
    }

    /// OS-level facts about the attached window (exists / visible /
    /// minimized) for the Window menu tick: the user can minimize or close
    /// the native window behind React's back, and the tick must follow the
    /// window, not the other way around.
    pub fn native_window_state(
        &self,
    ) -> crate::browser::chromium_host::NativeWindowState {
        crate::browser::chromium_host::native_window_state(&self.inner)
    }

    /// Give the active tab's controller keyboard focus, natively.
    ///
    /// This is what the chrome's "focus the browser" control calls. It used to
    /// call `BrowserRuntimeManager::bring_to_front`, which resolved a *process*
    /// window handle for the external Chromium — so on the embedded browser it
    /// returned `BROWSER_WINDOW_NOT_READY` every time and the button was dead.
    ///
    /// The authority is the HWND and the controller that owns it: `MoveFocus`
    /// plus a real `SetFocus` on the child. React cannot do this, and a sleep
    /// cannot either — a visible-but-unfocused WebView2 accepts a dispatched
    /// Enter, holds the typed query, and does nothing with it.
    ///
    /// Deliberately idempotent and cheap: the panel calls this whenever the user
    /// asks for the browser, and Phase 9 widens it to the lifecycle transitions
    /// (show, restore, tab switch) that currently have no focus path.
    pub fn focus_active_tab(&self, app: &tauri::AppHandle) -> Result<(), String> {
        crate::browser::chromium_host::focus_active_tab(&self.inner, app)
    }

    /// Issue one CDP command against a tab's controller and return its raw JSON
    /// result. `None` addresses the active tab.
    ///
    /// This is the transport the Rust perception engine speaks instead of the
    /// Node worker's. It was wired while the host was being built, so the
    /// perception migration inherited a transport instead of needing a second
    /// browser.
    pub fn cdp(
        &self,
        app: &tauri::AppHandle,
        tab: Option<&str>,
        method: &str,
        params: &str,
    ) -> Result<String, String> {
        crate::browser::chromium_host::cdp(&self.inner, app, tab, method, params)
    }

    /// A CDP call whose patience is chosen by the caller rather than inferred
    /// from the method name.
    ///
    /// Needed because `Runtime.evaluate` is the transport for everything: a
    /// one-line readiness probe and a 1.4MB perception both arrive as the same
    /// method. Classifying by method alone gave both the same 30-second wait,
    /// which is how a health check became half a minute of apparent freezing.
    pub fn cdp_for(
        &self,
        app: &tauri::AppHandle,
        tab: Option<&str>,
        method: &str,
        params: &str,
        purpose: CdpPurpose,
    ) -> Result<String, String> {
        crate::browser::chromium_host::cdp_for(&self.inner, app, tab, method, params, purpose)
    }

    /// Navigate a tab (`None` for the active one).
    pub fn navigate(
        &self,
        app: &tauri::AppHandle,
        tab: Option<&str>,
        url: &str,
    ) -> Result<(), String> {
        crate::browser::chromium_host::navigate(&self.inner, app, tab, url)
    }

    /// Everything React needs to describe the browser, without assuming it is
    /// alive. Never fails: a dead host reports `live: false` rather than an
    /// error, because "the browser is not up yet" is a normal state.
    pub fn session_info(&self, app: &tauri::AppHandle) -> HostSessionInfo {
        crate::browser::chromium_host::session_info(&self.inner, app)
    }

    /// The same view, read only from cached state — no CDP.
    ///
    /// This is what a *native event* is allowed to publish. `session_info`
    /// probes the active tab, and a probe from inside an event callback would
    /// dispatch back to the UI thread the callback is already on. Nothing in the
    /// browser calls this from a command; it exists for the event layer.
    pub fn session_info_cached(&self, app: &tauri::AppHandle) -> HostSessionInfo {
        crate::browser::chromium_host::session_info_cached(&self.inner, app)
    }

    /// Every download the engine has announced, newest last.
    ///
    /// Plain data, safe from any thread: the registry is written on the UI
    /// thread by the `DownloadStarting`/`StateChanged` subscriptions and read
    /// here by `download.request` and the panel.
    pub fn downloads_snapshot(&self) -> Vec<DownloadRecord> {
        crate::browser::chromium_host::downloads_snapshot(&self.inner)
    }

    /// Whether a sensitive request on the active tab is waiting for the human.
    pub fn waiting_for_user(&self) -> bool {
        crate::browser::chromium_host::waiting_for_user(&self.inner)
    }

    /// The origin of the open basic/digest auth challenge, if any.
    pub fn auth_prompt(&self) -> Option<String> {
        crate::browser::chromium_host::auth_prompt(&self.inner)
    }

    /// Set how the CEF host routes popups/new windows.
    pub fn set_popup_policy(&self, policy: &str) -> Result<String, String> {
        crate::browser::chromium_host::set_popup_policy(policy)
    }

    /// A tab's last-known URL, from the cache the native event layer maintains.
    ///
    /// No CDP: the `NavigationStarting` subscription writes this before the
    /// network even answers, so `research_start` can wait on a real navigation
    /// signal instead of polling `location.href` every 750 ms. `None` means no
    /// event has landed for the tab yet, which callers must treat as "unknown",
    /// never as "unchanged".
    pub fn tab_url(&self, tab: &str) -> Option<String> {
        crate::browser::chromium_host::tab_url(&self.inner, tab)
    }

    /// A tab's last-known title, with the same cache contract as [`tab_url`].
    pub fn tab_title(&self, tab: &str) -> Option<String> {
        crate::browser::chromium_host::tab_title(&self.inner, tab)
    }

    /// Tell the input monitor an agent command is starting, so the agent's own
    /// synthetic input cannot be mistaken for a person's (Phase 7).
    pub fn note_agent_action(&self) {
        crate::browser::chromium_host::note_agent_action(&self.inner)
    }

    /// How many human actions have been promoted. The runtime compares this to
    /// its last-seen value to apply a takeover it has not honoured yet.
    pub fn human_signal_seq(&self) -> u64 {
        crate::browser::chromium_host::human_seq(&self.inner)
    }

    /// Tear the child window and controller down for good.
    ///
    /// Reserved for application shutdown and for an explicit user-facing "reset
    /// this browser" affordance. **Never** for a React unmount.
    pub fn destroy(&self, app: &tauri::AppHandle) -> Result<(), String> {
        crate::browser::chromium_host::destroy(&self.inner, app)
    }

    /// Ask long-running browser work to stop. Returns immediately.
    ///
    /// This is the out-of-band Stop signal, and it deliberately touches nothing
    /// that can block. Stop used to be another browser command, so it waited
    /// behind whatever the user was trying to abandon — a research loop, a
    /// pending CDP read, the perception queue — and the button appeared dead for
    /// as long as the work it was cancelling took. Setting one atomic means the
    /// press is acknowledged in microseconds and the work unwinds at its next
    /// checkpoint.
    pub fn cancel(&self) {
        crate::browser::chromium_host::cancel(&self.inner);
    }

    /// Clear the cancel flag, at the start of the next run.
    ///
    /// Separate from [`BrowserHost::cancel`] so a cancelled run cannot cancel
    /// the run that follows it.
    pub fn reset_cancel(&self) {
        crate::browser::chromium_host::reset_cancel(&self.inner);
    }

    /// True once [`BrowserHost::cancel`] has been called.
    pub fn is_cancelled(&self) -> bool {
        crate::browser::chromium_host::is_cancelled(&self.inner)
    }

    /// A clone of the signal, for code that polls it across an await.
    pub fn cancellation(&self) -> crate::browser::dispatch::Cancellation {
        crate::browser::chromium_host::cancellation(&self.inner)
    }

    /// Hold the tab's single perception slot for one collection.
    ///
    /// Exposed so the embedded transport — the only thing that actually collects
    /// a page — can wrap its reads in it.
    pub fn perceive_slot(
        &self,
        tab: Option<&str>,
    ) -> crate::browser::dispatch::PerceiveSlotGuard {
        crate::browser::chromium_host::perceive_slot(&self.inner, tab)
    }

    /// Rank every CDP request beneath this one as at least `priority`.
    ///
    /// Scoped: the returned guard restores the previous floor on drop, so a
    /// command cannot leave the browser permanently treating requests as user
    /// requests. A guard held across an `await`-equivalent (a blocking CDP wait)
    /// is exactly the intended use.
    pub fn admission_floor(&self, priority: crate::browser::dispatch::Priority) -> OriginFloorGuard {
        crate::browser::chromium_host::admission_floor(&self.inner, priority)
    }

    /// Collect every rectangle involved in placing the browser, in one comparable
    /// space, and say whether they agree.
    ///
    /// The acceptance measurement, as a single value. See
    /// [`crate::browser::region::GeometryProof`] for how to read it — the short version is
    /// that a zero delta beside a clipped screenshot *exonerates geometry*, which
    /// is worth knowing precisely because it stops the next round of CSS guessing.
    pub fn geometry_proof(
        &self,
        app: &tauri::AppHandle,
        dom_css: CssRect,
        scale: f64,
    ) -> Result<crate::browser::region::GeometryProof, String> {
        crate::browser::chromium_host::geometry_proof(&self.inner, app, dom_css, scale)
    }

    /// Whether a full collection is currently in flight for `tab`.
    pub fn perception_in_flight(&self, tab: Option<&str>) -> bool {
        crate::browser::chromium_host::perception_in_flight(&self.inner, tab)
    }
}

/// Restores the CDP admission floor when dropped.
///
/// Owning the restoration in `Drop` is the point: a command that returns early,
/// or fails, must not leave the next command ranking itself as a human's.
pub struct OriginFloorGuard {
    pub(crate) host: Arc<crate::browser::chromium_host::Shared>,
    pub(crate) previous: u8,
}

impl Drop for OriginFloorGuard {
    fn drop(&mut self) {
        self.host
            .origin_floor
            .store(self.previous, std::sync::atomic::Ordering::SeqCst);
    }
}

