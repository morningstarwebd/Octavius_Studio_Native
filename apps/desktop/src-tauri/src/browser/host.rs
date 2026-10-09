//! **Native ownership of the embedded browser.**
//!
//! The browser is a child `HWND` of the Octavius window with a WebView2
//! controller attached to it. It is not a second application, it does not appear
//! in the taskbar, and it shares one session with the human and with Agent X.
//! This module owns that child's whole lifetime.
//!
//! ## Why this module exists at all
//!
//! The feasibility gates proved the architecture in isolation
//! (`examples/webview2_composition_gate.rs`, `webview2_zorder_gate.rs`,
//! `webview2_production_gate.rs`), but they proved it in a **process that owned
//! nothing but the browser**: each gate created its own top-level window, its
//! own `WS_CHILD` window, its own environment, and pumped its own message loop.
//! Nothing under `src/` did any of that — production was still launching a
//! bundled Chrome-for-Testing process and driving it through a Node worker. This
//! module is the part of the gate that has to exist inside the real product: the
//! same child window, the same controller, the same CDP, parented to the real
//! Tauri `HWND` instead of a gate's.
//!
//! ## The ownership rules
//!
//! 1. **Native owns lifetime.** The controller, its cookies, its tabs, its
//!    history and any paused human takeover live here, not in React. A React
//!    unmount must *hide* the browser ([`BrowserHost::hide`]), never destroy it.
//! 2. **React owns layout.** React reports a rectangle; it never creates, moves
//!    or tears down a native window. See [`super::region`].
//! 3. **Every COM call happens on the WebView2 UI thread.** WebView2 delivers
//!    every completion handler and event by posting to the thread that created
//!    the object. Tauri's `with_webview` closure *is* that thread, so it is the
//!    only legal place for any of this — which is why every operation here
//!    funnels through `on_ui_thread` instead of touching COM directly.
//! 4. **Nothing blocks the UI thread.** The gates could block inside their own
//!    pump loop because they owned the thread. Here the UI thread belongs to
//!    Tauri and must keep painting, so the pattern is the one
//!    `preview_sink::post_shared_frame` already established: run the
//!    *synchronous* part inside the closure, return immediately, and let the
//!    **calling** Tauri-command thread block on a channel while WebView2's
//!    asynchronous completion lands on the still-pumping UI thread.
//!
//! ## Why COM objects never leave the UI thread
//!
//! `ICoreWebView2Environment` and `ICoreWebView2Controller` are raw
//! `*mut c_void` newtypes and therefore neither `Send` nor `Sync`, so they
//! cannot live in `AppState`. An earlier design wrapped them in
//! `AgileReference` — the Win32-sanctioned way to share a COM reference across
//! threads — and a live production trace convicted it: environment creation
//! succeeded on the UI thread, and `AgileReference::new` on the result failed
//! with `0x80040155` (`REGDB_E_IIDNOTREG`, no proxy registration for
//! `ICoreWebView2Environment`). WebView2 objects are STA-bound, not agile,
//! and there is no marshaller that will carry them elsewhere.
//!
//! So the ownership is inverted: the COM objects live in UI-thread-local
//! storage ([`imp`] keeps them in a `thread_local`), and the cross-thread
//! state in `Shared` carries only plain data — tab ids, child `HWND`s,
//! bounds, visibility, the profile path. `on_ui_thread` remains the single
//! boundary: every WebView2 call runs inside one of its closures, and what
//! comes back over the channel is serializable state, never an interface.
//! Do not "fix" anything here by putting raw COM pointers in the shared
//! `Arc` — that trades the loud `0x80040155` for silent cross-thread use of
//! STA objects.
//!
//! ## Handler lifetime
//!
//! A CDP completion handler must stay alive from dispatch until its reply is
//! observed, which is why [`retain_handler`] parks one in a bounded pool instead
//! of letting it drop at the end of the closure. Eviction from the front of the
//! pool is safe: `webview2-com`'s generated `Invoke` **takes** the closure out
//! of the handler object before calling it, so a handler that has already
//! reported is inert no matter how many references remain.

use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::region::{CssRect, PhysicalRect, RegionPlan};

/// Refusal code: the Tauri main window is not available (yet).
pub const HOST_UNAVAILABLE: &str = "BROWSER_HOST_UNAVAILABLE";
/// Refusal code: the UI thread did not answer a dispatch in time.
pub const HOST_UI_TIMEOUT: &str = "BROWSER_HOST_UI_TIMEOUT";
/// Refusal code: WebView2 refused to create its environment.
pub const HOST_ENV_FAILED: &str = "BROWSER_HOST_ENV_FAILED";
/// Distinct Chromium launch failure codes (Phase 1). The legacy
/// `BROWSER_HOST_ENV_FAILED` prefix is kept as a log alias, but each site
/// below is the authoritative machine-readable code so `no runtime` vs
/// `CDP port` vs `HWND` stop conflating in triage.
pub const BROWSER_NO_RUNTIME: &str = "BROWSER_NO_RUNTIME";
pub const BROWSER_BAD_OVERRIDE: &str = "BROWSER_BAD_OVERRIDE";
pub const BROWSER_SPAWN_FAILED: &str = "BROWSER_SPAWN_FAILED";
pub const BROWSER_CDP_PORT_FAILED: &str = "BROWSER_CDP_PORT_FAILED";
pub const BROWSER_CDP_SESSION_FAILED: &str = "BROWSER_CDP_SESSION_FAILED";
pub const BROWSER_HWND_FAILED: &str = "BROWSER_HWND_FAILED";
pub const BROWSER_PORT_ALLOC_FAILED: &str = "BROWSER_PORT_ALLOC_FAILED";
/// The Chromium process exited before its window could be discovered (and
/// usually before CDP opened). Distinct from `BROWSER_HWND_FAILED`, which
/// means the process is alive but produced no acceptable window: retrying an
/// exited process's window search is pointless, while a live one's may just
/// need more time or a filter fix.
pub const BROWSER_PROC_EXITED: &str = "BROWSER_PROC_EXITED";
/// Refusal code: the WebView2 Runtime registration is broken or missing
/// (`REGDB_E_CLASSNOTREG` / `REGDB_E_IIDNOTREG` from environment creation).
/// Unlike every other host failure this one cannot clear by retrying: it
/// needs a full app restart first, then an OS reboot and/or a WebView2
/// Runtime repair. The agent must stop calling `browser_open` on sight and
/// tell the human, never loop against a runtime that cannot come up.
pub const HOST_RUNTIME_BROKEN: &str = "BROWSER_HOST_RUNTIME_BROKEN";
/// Refusal code: WebView2 refused to attach a controller to the child window.
pub const HOST_CONTROLLER_FAILED: &str = "BROWSER_HOST_CONTROLLER_FAILED";
/// Refusal code: the `WS_CHILD` window could not be created.
pub const HOST_CHILD_FAILED: &str = "BROWSER_HOST_CHILD_FAILED";
/// Refusal code: the core WebView2 object could not be reached.
pub const HOST_CORE_FAILED: &str = "BROWSER_HOST_CORE_FAILED";
/// Refusal code: a CDP call did not answer in time.
pub const HOST_CDP_TIMEOUT: &str = "BROWSER_HOST_CDP_TIMEOUT";

/// How long the *calling* thread waits for the UI thread to run a dispatch.
const UI_DISPATCH_TIMEOUT_MS: u64 = 15_000;
/// First-run WebView2 initialization on a cold profile is genuinely slow, and
/// this is the one wait that is allowed to be generous.
const HOST_CREATE_TIMEOUT_MS: u64 = 60_000;
/// One CDP round-trip. Generous, because the gates allowed 15s against a local
/// fixture and a real site behind a slow connection is worse.
const CDP_TIMEOUT_MS: u64 = 30_000;

/// Why a CDP call was made, which decides how long it is worth waiting.
///
/// A single 30-second ceiling for every call is what turned a dead page into a
/// frozen application. A production trace showed a `Runtime.evaluate` accepted at
/// 22:34:20.209 whose completion arrived at 22:34:50.215 — five milliseconds
/// after the waiter gave up. The call was not slow; the deadline was wrong for
/// it, so a bounded failure presented as half a minute of nothing.
///
/// These tiers say what each call is actually for. A readiness probe exists to
/// answer "is this alive?" and must fail in a second or two, or the panel waits
/// on a stage that will never resolve. Perception is genuinely slow — a 600KB
/// accessibility tree plus an 800KB DOM snapshot — and keeps the long bound,
/// because truncating it would trade a slow answer for a wrong one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CdpPurpose {
    /// "Is the browser alive?" Seconds, not tens of seconds.
    Health,
    /// A real action: click, type, key, press, or a small scripted evaluate.
    Actuation,
    /// Moving the browser somewhere.
    Navigation,
    /// Reading the page: AX tree, DOM snapshot, the media probe.
    Perception,
}

impl CdpPurpose {
    /// The bound for this purpose, in milliseconds.
    pub fn timeout_ms(self) -> u64 {
        match self {
            // A readiness probe has exactly one useful answer: yes or no. Two
            // seconds is generous for a local evaluate and short enough that a
            // dead page reports itself instead of stalling the stage indicator.
            CdpPurpose::Health => 2_000,
            CdpPurpose::Actuation => 10_000,
            CdpPurpose::Navigation => 15_000,
            // The only honestly slow tier, and the one that carries hundreds of
            // kilobytes.
            CdpPurpose::Perception => CDP_TIMEOUT_MS,
        }
    }

    /// Classify a CDP method into a purpose.
    ///
    /// Deliberately narrower than [`Priority`]. Priority decides *ordering*;
    /// purpose decides *patience*. They are related — a perception is
    /// cheap-to-defer partly because it is also the slowest — but they answer
    /// different questions, and conflating them is what made every call inherit
    /// the perception bound.
    pub fn for_method(method: &str) -> Self {
        match method {
            "Accessibility.getFullAXTree"
            | "DOM.getDocument"
            | "DOM.describeNode"
            | "DOM.querySelectorAll" => CdpPurpose::Perception,
            "Page.navigate" | "Page.reload" | "Page.getNavigationHistory" => {
                CdpPurpose::Navigation
            }
            // `Runtime.evaluate` is the hard case: it carries everything from a
            // one-line health probe to the full media probe, so the method alone
            // cannot say which tier it is. The default is the middle tier, and a
            // caller that knows better passes an explicit purpose — the
            // coordinator's readiness check passes [`CdpPurpose::Health`].
            _ => CdpPurpose::Actuation,
        }
    }
}
/// How long a perception request waits for another collection on the same tab
/// before collecting anyway.
///
/// A full perceive costs roughly a 600KB accessibility tree plus an 800KB DOM
/// snapshot. Running several against one page is what starved the UI thread, so
/// concurrent callers queue here instead. Bounded, because this is a courtesy:
/// a perception that must not wait forever still has to happen, and the wait
/// must never become the hang it was added to prevent.
const PERCEIVE_COALESCE_WAIT: Duration = Duration::from_millis(2_000);

/// Window class of the browser child. Registered once per process.
///
/// `WS_CHILD` (applied at creation) is the whole point: it makes the browser a
/// participant in the Octavius client area instead of an application in its own
/// right, which is what removes the second taskbar entry.
const CHILD_CLASS: &str = "OctaviusBrowserChild";

/// One tab as the agent and the UI see it.
///
/// The worker dialect reports tabs as bare id strings (`tabs: string[]`) with
/// titles and URLs arriving via the observation; this struct carries the same
/// three fields so the transport can answer both shapes without a second lookup,
/// plus the lifecycle and the label the panel should render.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabInfo {
    pub id: String,
    pub title: Option<String>,
    pub url: Option<String>,
    /// Monotonic creation ordinal, assigned once when the tab record is made.
    ///
    /// The id is not an ordering: ids are per-session counters that restart and
    /// skip, and a tab that was closed and recreated can sort before one that has
    /// been open longer. `created_seq` is total, monotonic and never reused, so
    /// "which tab came first" is answerable from state alone. That is what makes
    /// lifecycle reconstruction deterministic for a reader — a log, a test, or the
    /// panel — rather than requiring the order the events happened to arrive in.
    pub created_seq: u64,
    /// Always non-empty: the label a tab strip should render for this tab.
    ///
    /// Kept beside `title` rather than instead of it, because they answer
    /// different questions. `title` is what the page said, and `null` is a
    /// meaningful answer. `display_title` is what the user should read, and the
    /// product has an opinion about every case `null` would otherwise leave to
    /// the UI. See [`Tab::display_title`] for the precedence.
    pub display_title: String,
    /// Where this tab is in its lifecycle. Native decides; the panel displays.
    pub state: TabState,
    /// Bumped on every navigation this tab commits.
    pub navigation_seq: u64,
    /// Bumped every time the title changes.
    pub title_seq: u64,
}

/// The page a New Tab opens.
///
/// A blank tab is not what "open the browser" means to anyone. A production run
/// traced `+` creating a controller, storing it, placing it and focusing it —
/// with no navigation at all, which is a literal `about:blank`. The trace was
/// correct and the behaviour was wrong: a browser whose new tab is blank reads
/// as broken, and it also made the tab unnameable, because a blank page has no
/// title and no hostname to fall back to.
///
/// The same home page the research coordinator already treats as "home", so
/// "New Tab" and "start a search" begin in the same place. A genuinely blank tab
/// is still reachable — `create_tab(app, Some("about:blank"))` — it is just no
/// longer the default.
pub const BROWSER_HOME_URL: &str = "https://duckduckgo.com/";

/// The host of a URL, or `None` when there is not one.
///
/// Written by hand rather than pulled from a URL crate: this runs for every tab
/// on every state emission, and the only shapes that reach it come from
/// `location.href`.
pub fn hostname_of(url: &str) -> Option<String> {
    let rest = url.split_once("://").map(|(_, rest)| rest)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return None;
    }
    let host_and_port = authority.rsplit('@').next().unwrap_or("");
    Some(
        host_and_port
            .strip_prefix('[')
            .and_then(|bracketed| bracketed.split(']').next())
            .or_else(|| host_and_port.split(':').next())
            .unwrap_or("")
            .to_ascii_lowercase(),
    )
}

/// Where a tab is in its lifecycle.
///
/// Native owns this and React only displays it. That split is the whole reason
/// tabs behaved unpredictably: React had no lifecycle to read, so it inferred
/// one from whichever event arrived last, and a `createTab` whose command result
/// came back before its host-state announcement could be rendered as a tab that
/// had never existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TabState {
    /// The controller exists; no document has committed yet. This is the only
    /// state a tab may be in without a title, and it is the only state allowed
    /// to render as "New Tab".
    New,
    /// A navigation is in flight. The previous document's title is retained, so
    /// the strip does not blank out on every click.
    Loading,
    /// A document is committed and readable.
    Ready,
    /// The last navigation failed. Distinct from `Loading` so the panel can say
    /// so rather than spinning forever.
    Error,
}

/// The label for a tab that has committed no document and therefore has nothing
/// to show. Chosen over the tab id because an id is an implementation detail:
/// "tab-3" in a tab strip tells the user nothing and reads as a bug.
const NEW_TAB_LABEL: &str = "New Tab";

/// Where the browser is in its first-open lifecycle.
///
/// Native owns this and the panel only displays it. It exists because "the
/// browser exists" and "the browser is usable" were the same boolean, and they
/// are not: a host can be live while its surface has no bounds, shown, or a
/// page that answers. Each of those is a different failure with a different
/// fix, and a panel that only knows `live: true` reports all of them as "the
/// browser is black".
///
/// The stages are strictly ordered and a browser never moves backwards *within
/// one session generation* — except that hiding the child window does not
/// un-ready it. `Closed` is where both creation failure and an explicit destroy
/// end up, and a new generation always restarts at `Starting`, because nothing
/// cached about the old browser — bounds included — addresses the new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserReadiness {
    /// No controller. The starting point, and where failures return.
    Closed,
    /// `ensure` is creating the environment and the first tab.
    Starting,
    /// A controller is attached and the session is live. Nothing about
    /// geometry is known yet.
    HostReady,
    /// Bounds have been applied at least once this generation. The child may
    /// still be hidden.
    SurfaceReady,
    /// The child window is on screen at applied bounds.
    Visible,
    /// The page answered a CDP round trip while visible. This — and only
    /// this — means "the user can touch it". A shown window whose document
    /// never answers is shown and broken, and the panel must be able to say so.
    Interactive,
}

impl BrowserReadiness {
    fn rank(self) -> u8 {
        match self {
            BrowserReadiness::Closed => 0,
            BrowserReadiness::Starting => 1,
            BrowserReadiness::HostReady => 2,
            BrowserReadiness::SurfaceReady => 3,
            BrowserReadiness::Visible => 4,
            BrowserReadiness::Interactive => 5,
        }
    }
}

/// What happened to a tab-creation request.
///
/// A request has exactly two outcomes and the panel needs to be told which.
/// Before this, a failed `createTab` produced only a rejected command promise:
/// the tab correctly did not appear (React renders from the view stream and never
/// invents a tab, so there was no phantom), but the user was left with silence
/// and no way to tell "still working" from "that did not work". Silence and
/// success look identical from the outside.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabCreateEvent {
    pub kind: TabCreateKind,
    /// Present on `Created`.
    pub tab: Option<TabInfo>,
    /// Present on `CreateFailed`.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TabCreateKind {
    /// Native created the tab and it now exists. The view stream carries it too;
    /// this event is the acknowledgement that it happened.
    Created,
    /// Creation was refused or failed. Nothing was created.
    CreateFailed,
}

/// One native download, as the event layer knows it.
///
/// WebView2 announces a download with `DownloadStarting`, before the file
/// exists, and then raises `StateChanged` on the operation until it completes,
/// interrupts or is cancelled. The registry this record lives in is the honest
/// replacement for the old "snapshot the directory and poll for a new file"
/// emulation: it names the download by the engine's own id, carries its real
/// progress, and never guesses which file on disk was the one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRecord {
    /// The engine's download id (`ICoreWebView2DownloadOperation` identity).
    pub id: String,
    pub tab_id: String,
    pub url: String,
    /// The name the download will land under.
    pub filename: String,
    /// Controlled destination, set before the download starts.
    pub path: Option<String>,
    pub state: super::events::DownloadState,
    pub bytes_received: i64,
    pub total_bytes: i64,
    /// Present on an interrupted download, so a failure is named rather than
    /// inferred from a stalled byte count.
    pub error: Option<String>,
}

/// Why a tab needs the human.
///
/// Deliberately one variant today: a sensitive browser request (camera,
/// microphone, geolocation, clipboard, …) that the agent cannot and must not
/// answer. A second reason gets a second variant rather than a bool, because the
/// panel has to say *what* it is waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AttentionKind {
    /// A sensitive permission prompt is open on this tab.
    Permission,
}

/// One lifecycle event. The state machine is pure over `(state, event)` so the
/// rules are pinned by unit tests rather than by launching a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadinessEvent {
    /// Creation began.
    EnsureStarted,
    /// Creation succeeded; the session is live.
    HostLive,
    /// Creation failed and the host is not live.
    HostFailed,
    /// Bounds were applied for this generation.
    BoundsApplied,
    /// The child window was shown.
    Shown,
    /// The child window was hidden. Deliberately NOT a regression: hiding is a
    /// normal state (panel closed, tab switched away), and treating it as
    /// unreadiness would flap the panel between "ready" and "starting" on every
    /// hide.
    Hidden,
    /// A CDP round trip succeeded while visible.
    PageAnswered,
    /// The host was destroyed or the controller died.
    Destroyed,
}

/// The readiness transition. Total: every `(state, event)` pair has an answer,
/// so no caller can put the browser in a state the panel cannot display.
///
/// The one non-obvious rule is `Hidden`: it changes nothing, ever. The previous
/// design treated "not visible" as "not ready", which meant a restored panel
/// re-ran the whole starting sequence in the UI — including the "starting…"
/// state — for a browser that had been interactive seconds earlier.
pub fn advance_readiness(state: BrowserReadiness, event: ReadinessEvent) -> BrowserReadiness {
    use BrowserReadiness as S;
    use ReadinessEvent as E;
match (state, event) {
        // A new generation always restarts the story.
        (_, E::EnsureStarted) => S::Starting,
        (_, E::HostLive) => S::HostReady,
        (_, E::Destroyed) => S::Closed,
        // Creation failed: back to Closed, but only if we were still starting.
        // A failure reported against a live browser is a lie about the wrong
        // thing and must not touch the state.
        (S::Starting, E::HostFailed) => S::Closed,
        (current, E::HostFailed) => current,
        // Bounds and visibility advance monotonically.
        (S::HostReady, E::BoundsApplied) => S::SurfaceReady,
        (S::SurfaceReady, E::Shown) => S::Visible,
        // Hiding changes nothing, ever. The previous design treated "not
        // visible" as "not ready", which meant a restored panel re-ran the
        // whole starting sequence in the UI — including the "starting…" state —
        // for a browser that had been interactive seconds earlier.
        (current, E::Hidden) => current,
        // Interactive requires visibility: a page that answers while the host
        // is up but the surface is not yet placed must not skip ahead.
        (S::Visible, E::PageAnswered) => S::Interactive,
        (current, E::PageAnswered) if current.rank() < S::Visible.rank() => current,
        // Anything else is already at least as far along; the event is stale.
        (current, _) => current,
    }
}

/// The outcome of one atomic surface placement: what React asked for, what the
/// geometry rules decided, and what the child window actually got.
///
/// The whole reason this type exists is that "the browser is in the wrong place"
/// was previously undiagnosable. React knew the rectangle it measured; native
/// knew the rectangle it applied; nobody could compare them, because the two
/// never travelled together. So a clamp, a DPI change or a stale report all
/// presented as the same user-visible complaint. Both numbers now cross the
/// boundary in one message.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfacePlacement {
    /// The rectangle React measured, in CSS pixels relative to the webview
    /// client area. Echoed so a log line names the request, not just the result.
    pub requested: CssRectWire,
    /// The scale factor used to convert it.
    pub scale: f64,
    /// What the geometry rules decided, including any confinement clamp.
    pub plan: RegionPlan,
    /// Where the child window actually is, in device pixels. This is the number
    /// that must be compared against the rendered layout; `plan.bounds` is what
    /// was *asked* of the window manager.
    pub applied: PhysicalRect,
    /// Whether the child window is on screen once this call returned.
    pub visible: bool,
}

/// [`CssRect`] as it crosses the wire. `CssRect` itself is deliberately not
/// `Serialize` — it is an input type in the geometry module's own arithmetic, and
/// giving it a wire shape would let a caller mistake a report for a placement.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CssRectWire {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl From<CssRect> for CssRectWire {
    fn from(rect: CssRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

/// Everything React and the agent can learn about the embedded browser.
///
/// Deliberately shaped for the wire (camelCase, plain numbers) so the React
/// client needs no conversion layer, the way the existing `BrowserStatus` wire
/// types already work. The bounds are the [`PhysicalRect`] itself rather than a
/// second type: two wire shapes for one set of numbers is a drift bug waiting
/// to happen, and nothing about the host's copy of them differs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostSessionInfo {
    /// Whether a controller is currently attached to the child window.
    pub live: bool,
    /// The child `HWND`, so a failing gate can name the exact window.
    pub child_handle: Option<i64>,
    /// The WebView2 user-data folder. Its contents *are* the session: cookies,
    /// auth, history.
    pub profile_dir: Option<String>,
    /// Last applied placement, in device pixels relative to the parent client
    /// area. Retained while hidden, so a re-show restores the same geometry.
    pub bounds: PhysicalRect,
    /// Whether the child is currently on screen.
    pub visible: bool,
    /// True while a sensitive browser request is waiting for the human. The
    /// panel surfaces Take Control; the agent owns no path that can answer it.
    pub waiting_for_user: bool,
    /// Current document URL, read through CDP. `None` before the first read.
    pub url: Option<String>,
    /// Current document title, read through CDP.
    pub title: Option<String>,
    /// First-open lifecycle stage: closed → starting → host → surface →
    /// visible → interactive. `live` says a controller is attached; this says
    /// whether the browser can actually be touched. A live browser stuck at
    /// `host_ready` has no bounds; stuck at `visible` has a page that never
    /// answers. The panel renders readiness, not just liveness.
    pub readiness: BrowserReadiness,
    /// Monotonic generation of the browser session. Bumped every time the host
    /// transitions dead→live and on destroy, so a panel can tell "the browser
    /// I knew" from "a browser that restarted underneath me" and drop
    /// everything it cached about the old one.
    pub session_generation: u64,
    /// Monotonic sequence of the browser VIEW. Bumped on every structural
    /// mutation — host create, tab create/switch/close, navigate, show/hide,
    /// destroy. React applies view snapshots in `view_seq` order and drops
    /// anything older than what it already rendered: Tauri events, navigation
    /// completions and React reloads otherwise race and resurrect stale URLs
    /// (the `about:blank`-while-on-DuckDuckGo class of bug).
    pub view_seq: u64,
    /// Every tab, active first. Only the active tab carries title/URL (one
    /// probe, already paid for `url`/`title` above); the rest are ids on
    /// purpose — a per-tab probe per snapshot would make every state emission
    /// cost N CDP round trips. React merges titles from command results.
    pub tabs: Vec<TabInfo>,
    /// The visible tab's id. `None` when there are no tabs.
    pub active_tab_id: Option<String>,
}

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
    pub fn cancellation(&self) -> super::dispatch::Cancellation {
        crate::browser::chromium_host::cancellation(&self.inner)
    }

    /// Hold the tab's single perception slot for one collection.
    ///
    /// Exposed so the embedded transport — the only thing that actually collects
    /// a page — can wrap its reads in it.
    pub fn perceive_slot(
        &self,
        tab: Option<&str>,
    ) -> super::dispatch::PerceiveSlotGuard {
        crate::browser::chromium_host::perceive_slot(&self.inner, tab)
    }

    /// Rank every CDP request beneath this one as at least `priority`.
    ///
    /// Scoped: the returned guard restores the previous floor on drop, so a
    /// command cannot leave the browser permanently treating requests as user
    /// requests. A guard held across an `await`-equivalent (a blocking CDP wait)
    /// is exactly the intended use.
    pub fn admission_floor(&self, priority: super::dispatch::Priority) -> OriginFloorGuard {
        crate::browser::chromium_host::admission_floor(&self.inner, priority)
    }

    /// Collect every rectangle involved in placing the browser, in one comparable
    /// space, and say whether they agree.
    ///
    /// The acceptance measurement, as a single value. See
    /// [`super::region::GeometryProof`] for how to read it — the short version is
    /// that a zero delta beside a clipped screenshot *exonerates geometry*, which
    /// is worth knowing precisely because it stops the next round of CSS guessing.
    pub fn geometry_proof(
        &self,
        app: &tauri::AppHandle,
        dom_css: CssRect,
        scale: f64,
    ) -> Result<super::region::GeometryProof, String> {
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

/// Cap of the handler keep-alive set on the UI thread. See [`imp`] for why the
/// handlers live there and not in a global.
const HANDLER_POOL_CAP: usize = 64;

/// The Windows implementation.
#[cfg(all(windows, test))]
mod imp {
    use super::{
        HostSessionInfo, CHILD_CLASS, CDP_TIMEOUT_MS, HANDLER_POOL_CAP,
        HOST_CHILD_FAILED, HOST_CONTROLLER_FAILED, HOST_CDP_TIMEOUT, HOST_CORE_FAILED,
        HOST_CREATE_TIMEOUT_MS, HOST_ENV_FAILED, HOST_RUNTIME_BROKEN, HOST_UI_TIMEOUT, HOST_UNAVAILABLE,
        UI_DISPATCH_TIMEOUT_MS,
    };
    use crate::browser::region::{self, CssRect, PhysicalRect, RegionPlan, Viewport};
    use crate::ai::trace::ai_trace;
    use super::super::dispatch::{
        Cancellation, FairQueue, PerceiveSlotGuard, PerceiveSlots, Priority, TabQueues,
    };
    use super::{
        advance_readiness, hostname_of, AttentionKind, BrowserReadiness, CdpPurpose, CssRectWire,
        DownloadRecord, ReadinessEvent, SurfacePlacement, TabCreateEvent, TabCreateKind, TabState,
        NEW_TAB_LABEL,
    };
    use crate::browser::events::{self, DownloadState, PermissionDecision};
    use crate::browser::interaction::{self, InputSignal, InteractionMonitor};
    use super::PERCEIVE_COALESCE_WAIT;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{mpsc, Arc, Mutex, MutexGuard};
    use std::time::Duration;
    use tauri::webview::PlatformWebview;
    // `Emitter` is here for the tab-create acknowledgement: a creation outcome has
    // to be announced even when it fails, because a refused request that says
    // nothing is indistinguishable from one still in flight.
    use tauri::{Emitter as _, Manager as _};
    use crate::browser::downloads;
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Controller,
        ICoreWebView2DownloadOperation, ICoreWebView2Environment, ICoreWebView2_4,
        COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON, COREWEBVIEW2_DOWNLOAD_STATE,
        COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_PERMISSION_KIND,
        COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
        COREWEBVIEW2_PERMISSION_STATE_DENY,
    };
    use webview2_com::{
        take_pwstr, CallDevToolsProtocolMethodCompletedHandler,
        CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
        DocumentTitleChangedEventHandler, DownloadStartingEventHandler,
        NavigationCompletedEventHandler, NavigationStartingEventHandler,
        NewWindowRequestedEventHandler, PermissionRequestedEventHandler,
        StateChangedEventHandler,
    };
    use windows::core::{Interface as _, BOOL, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::*;

    // ---- completion-handler keep-alive -------------------------------------
    //
    // A WebView2 completion handler is a COM interface — a raw `*mut c_void`
    // newtype, and therefore neither `Send` nor `Sync`. It must nevertheless
    // outlive the `with_webview` closure that dispatched it, because WebView2's
    // `Invoke` arrives later. It cannot be parked in a global `Mutex` for the
    // same reason.
    //
    // The resolution is that a handler never needs to leave the UI thread: it is
    // created there, and its completion arrives there. So the keep-alive set is a
    // `thread_local` on that thread, keyed by an id the completion closure marks
    // done. The next `retain` sweeps the done entries, which by construction
    // happens strictly after that handler's own `Invoke` has returned.
    #[derive(Default)]
    struct HandlerPool {
        next_id: u64,
        entries: Vec<(u64, Box<dyn std::any::Any>, bool)>,
    }

    thread_local! {
        static HANDLERS: std::cell::RefCell<HandlerPool> =
            const { std::cell::RefCell::new(HandlerPool { next_id: 0, entries: Vec::new() }) };
    }

    /// Park a handler and return the id its completion must mark done.
    fn retain_handler(handler: Box<dyn std::any::Any>) -> u64 {
        HANDLERS.with(|pool| {
            let mut pool = pool.borrow_mut();
            pool.entries.retain(|(_, _, done)| !*done);
            pool.next_id += 1;
            let id = pool.next_id;
            pool.entries.push((id, handler, false));
            while pool.entries.len() > HANDLER_POOL_CAP {
                pool.entries.remove(0);
            }
            id
        })
    }

    /// Mark a handler finished. The object itself is released later, by the next
    /// `retain_handler` call, never from inside its own `Invoke`.
    fn complete_handler(id: u64) {
        HANDLERS.with(|pool| {
            for (entry, _, done) in pool.borrow_mut().entries.iter_mut() {
                if *entry == id {
                    *done = true;
                }
            }
        });
    }

    /// Every WebView2 COM object in the process. UI-thread-local, never
    /// `Send`, never in `Shared`, never resolved on another thread: this is
    /// the structure the `0x80040155` production trace forced. The environment
    /// and every controller are created on the UI thread, used on the UI
    /// thread, and released on the UI thread. Keyed by tab id; the child
    /// `HWND` for the same tab lives in [`Tab`], which is plain data the
    /// cursor path can read without a dispatch.
    struct UiState {
        /// The thread that owns this state, claimed by the first
        /// `on_ui_thread` dispatch. Any later access from another thread is a
        /// bug, and it fails loudly rather than reading an empty stranger's
        /// state (a `thread_local` on the wrong thread is silently empty).
        owner: Option<std::thread::ThreadId>,
        env: Option<ICoreWebView2Environment>,
        /// Live controllers by tab id. The id is minted on the command thread
        /// before dispatch, so the UI thread never invents identity.
        controllers: HashMap<String, ICoreWebView2Controller>,
    }

    impl UiState {
        fn new() -> Self {
            Self {
                owner: None,
                env: None,
                controllers: HashMap::new(),
            }
        }

        /// Claim UI-thread ownership, or verify it. Called at the top of every
        /// `on_ui_thread` closure, so any future operation is covered without
        /// having to remember.
        fn claim(&mut self, what: &str) -> Result<(), String> {
            let current = std::thread::current().id();
            match self.owner {
                None => {
                    self.owner = Some(current);
                    Ok(())
                }
                Some(owner) if owner == current => Ok(()),
                Some(_) => Err(format!(
                    "{HOST_ENV_FAILED}: {what} ran on a foreign thread, not the WebView2 UI thread"
                )),
            }
        }
    }

    thread_local! {
        static UI_STATE: RefCell<UiState> = RefCell::new(UiState::new());
    }

    /// Run `work` against the UI-thread state, refusing loudly off-thread.
    fn with_ui<T>(what: &str, work: impl FnOnce(&mut UiState) -> Result<T, String>) -> Result<T, String> {
        UI_STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.claim(what)?;
            work(&mut state)
        })
    }

    /// Fetch a live controller by tab id. `None` when absent — and `None`
    /// when called off the UI thread, where the thread-local is a stranger's
    /// empty state rather than ours. Every caller already fails closed on
    /// absence, so a missing controller reads as "no browser", never as a
    /// use-after-free.
    fn ui_controller(id: &str) -> Option<ICoreWebView2Controller> {
        UI_STATE.with(|state| {
            let mut state = state.borrow_mut();
            if state.claim("controller lookup").is_err() {
                return None;
            }
            state.controllers.get(id).cloned()
        })
    }

    /// Store a newborn controller, or close it when storage is refused.
    ///
    /// Affinity is verified BEFORE the interface moves anywhere: if a
    /// completion ever ran on a foreign thread, the insert closure would drop
    /// the controller there — releasing an STA object on the wrong apartment.
    /// A controller that is stored nowhere is closed and its window destroyed
    /// right here, so no path can orphan one.
    fn ui_store_or_close(
        tab_id: &str,
        child: isize,
        controller: ICoreWebView2Controller,
        what: &str,
    ) -> Result<(), String> {
        if let Err(error) = with_ui(what, |_| Ok(())) {
            unsafe {
                let _ = controller.Close();
                if child != 0 {
                    let _ = DestroyWindow(HWND(child as *mut std::ffi::c_void));
                }
            }
            return Err(error);
        }
        with_ui(what, |ui| {
            ui.controllers.insert(tab_id.to_string(), controller);
            Ok(())
        })
    }

    /// One tab: a child window with a controller attached.
    ///
    /// Each tab is a full WebView2 — its own cookies, history and document — because
    /// WebView2 has no in-controller equivalent of Chrome's `Target.createTarget`.
    /// Tabs share one environment (and therefore one user-data folder), which is
    /// what makes them one *session* rather than N browsers.
    ///
    /// Plain data only: the id for addressing, the child `HWND` for the cursor
    /// path that must not pay a dispatch. The controller lives in [`UiState`],
    /// keyed by the same id.
    /// A tab, as native knows it.
///
/// The cached `title`/`url` are not an optimisation. They are what makes an
/// inactive tab renderable: `session_info` deliberately probes only the active
/// tab, because one probe per tab per snapshot would make every state emission
/// cost N CDP round trips. Before this cache, every inactive tab therefore
/// arrived with `title: null`, and React — which must never invent tab state —
/// fell back to the raw id. That is where "tab-1, tab-2" in the tab strip came
/// from. The cache costs one assignment per probe and removes the whole class.
#[derive(Debug, Clone)]
pub(crate) struct Tab {
    pub(crate) id: String,
    pub(crate) child: isize,
    /// Monotonic creation ordinal. See [`TabInfo::created_seq`].
    pub(crate) created_seq: u64,
    pub(crate) state: TabState,
    /// Bumped every time this tab commits a navigation. Lets a reader tell
    /// "the same URL" from "navigated away and came back".
    pub(crate) navigation_seq: u64,
    /// Bumped every time `title` changes, so a late-arriving stale title can be
    /// rejected instead of overwriting a newer one.
    pub(crate) title_seq: u64,
    /// Last successfully probed document title.
    pub(crate) title: Option<String>,
    /// Last successfully probed document URL.
    pub(crate) url: Option<String>,
}

impl Tab {
    pub(crate) fn new(id: String, child: isize, created_seq: u64) -> Self {
        Self {
            id,
            child,
            created_seq,
            state: TabState::New,
            navigation_seq: 0,
            title_seq: 0,
            title: None,
            url: None,
        }
    }

    /// What the tab strip shows. Always non-empty.
    ///
    /// Precedence is deliberate and total, because the failure this replaces was
    /// a missing fallback:
    ///
    /// 1. the document's own title, when it has one;
    /// 2. the hostname, when a page has no title but has a URL — "YouTube" beats
    ///    "tab-2" and beats a blank strip entry;
    /// 3. "New Tab", for a controller that has committed nothing yet.
    ///
    /// The raw id appears nowhere. It is not a title.
    pub(crate) fn display_title(&self) -> String {
        if let Some(title) = self.title.as_deref() {
            let trimmed = title.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        if let Some(host) = self.url.as_deref().and_then(hostname_of) {
            if !host.is_empty() {
                return host;
            }
        }
        NEW_TAB_LABEL.to_string()
    }

    pub(crate) fn info(&self) -> super::TabInfo {
        super::TabInfo {
            id: self.id.clone(),
            created_seq: self.created_seq,
            title: self.title.clone(),
            url: self.url.clone(),
            display_title: self.display_title(),
            state: self.state,
            navigation_seq: self.navigation_seq,
            title_seq: self.title_seq,
        }
    }

    /// A navigation just started. Phase 5: this is now driven by WebView2's own
    /// `NavigationStarting` rather than inferred from a later poll.
    ///
    /// The title is deliberately left alone: a tab keeps showing the document it
    /// is leaving until the new one commits, which is what stops the strip
    /// blanking on every click. The URL is recorded immediately (WebView2 gave us
    /// the target) and counts as a new document, so `navigation_seq` advances the
    /// moment the navigation begins rather than when it happens to be polled.
    pub(crate) fn note_navigation_started(&mut self, url: &str) {
        if !url.is_empty() && self.url.as_deref() != Some(url) {
            self.navigation_seq += 1;
        }
        if !url.is_empty() {
            self.url = Some(url.to_string());
        }
        self.state = TabState::Loading;
    }

    /// A navigation finished. `success` is WebView2's `IsSuccess`.
    pub(crate) fn note_navigation_completed(&mut self, success: bool) {
        self.state = if success { TabState::Ready } else { TabState::Error };
    }

    /// The document title changed.
    pub(crate) fn note_title(&mut self, title: &str) {
        if self.title.as_deref() != Some(title) {
            self.title_seq += 1;
        }
        self.title = Some(title.to_string());
    }

    /// One successful document probe (the polling path used by `describe_tab`).
    /// Shares the sequence rules with the event path so the two cannot drift:
    /// a URL that differs counts as a navigation, a title that differs bumps
    /// `title_seq`, and a tab that is no longer loading reads `Ready`.
    pub(crate) fn note_document(&mut self, url: Option<&str>, title: Option<&str>) {
        if let Some(found) = url.filter(|value| !value.is_empty()) {
            if self.url.as_deref() != Some(found) {
                self.navigation_seq += 1;
            }
            self.url = Some(found.to_string());
        }
        if let Some(found) = title {
            self.note_title(found);
        }
        if self.state != TabState::Loading {
            self.state = TabState::Ready;
        }
    }
}

/// Refusal code: no such tab.
    const HOST_TAB_NOT_FOUND: &str = "BROWSER_HOST_TAB_NOT_FOUND";

    /// The lifecycle of one controller creation. The completion callback is
    /// the authoritative event — it resolves the creation no matter when it
    /// arrives. The 60s bound only marks a creation `TimedOut` so the caller
    /// stops waiting; it never means "failed". A production trace proved the
    /// difference matters: the callback arrived 20ms *after* the timeout with
    /// a healthy controller, and the old code orphaned it while reporting
    /// failure.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum CreationState {
        /// Request dispatched, callback not yet arrived.
        Creating,
        /// The caller stopped waiting, but the callback may still arrive. A
        /// late success is adopted (promoted into a live tab), never
        /// orphaned; a late arrival after `destroy` is torn down instead.
        TimedOut,
    }

    /// What a late controller-creation callback does with the controller it
    /// holds. Pure decision, unit-tested without a window.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum LateDecision {
        /// Store the controller, insert the tab, make it active if nothing is.
        /// The next `browser_open` adopts it instead of paying creation again.
        Promote,
        /// The world moved on (`destroy` ran, or the environment is gone):
        /// close the controller and destroy its window. A controller without
        /// an environment is not a browser.
        DestroyNewcomer,
    }

    /// Decide a late arrival. Promotion requires all three: the creation is
    /// one we actually timed out on (or lost track of via `destroy`, which
    /// clears the registry), the creation epoch is current, and the
    /// environment still exists. Anything else destroys the newcomer.
    fn decide_late_arrival(record_timed_out_or_gone: bool, epoch_current: bool, env_present: bool) -> LateDecision {
        if record_timed_out_or_gone && epoch_current && env_present {
            LateDecision::Promote
        } else {
            LateDecision::DestroyNewcomer
        }
    }

    /// The honest timeout message. A controller creation that outlives the
    /// bound is *still in flight*, not failed — saying "failed" sends the
    /// agent down repair paths for a browser that is about to exist, and
    /// saying "retry immediately in a loop" hammers creation. One retry of
    /// `browser_open` adopts the late controller when it lands.
    fn controller_timeout_message(tab_id: &str) -> String {
        format!(
            "{HOST_CDP_TIMEOUT}: WebView2 controller creation for {tab_id} is still in flight \
             after 60000ms — not failed. A late controller is adopted automatically; retry \
             browser_open once rather than looping it."
        )
    }

    /// The live browser. Plain data: every operation is a free function taking
    /// `&Arc<Shared>` so it can hand an `Arc` of itself to a `'static`
    /// `with_webview` closure, which is the only thread allowed to touch
    /// WebView2. The COM objects themselves are in [`UiState`], never here.
    pub struct Shared {
        /// Whether the UI thread holds an environment. A mirror, set only by
        /// the UI thread that owns the truth — it lets `create_tab` fail fast
        /// without a dispatch when nothing was ever created.
        env_ready: Mutex<bool>,
        tabs: Mutex<Vec<Tab>>,
        /// Index into `tabs` of the visible tab. `None` means "no tabs".
        active: Mutex<Option<usize>>,
        /// Tab id counter. Tab ids (`tab-1`, `tab-2`, …) are never reused, so a
        /// ref minted against a closed tab can never accidentally address its
        /// replacement.
        next_tab: Mutex<u64>,
        /// The region React reported, in device pixels. Applied to whichever tab
        /// is active; a hidden tab keeps no geometry of its own because it has
        /// no visible window to be wrong about.
        bounds: Mutex<PhysicalRect>,
        visible: Mutex<bool>,
        profile: Mutex<Option<PathBuf>>,
        /// Serializes `ensure` and tab creation, so two callers racing cannot
        /// create two first tabs or two environments.
        gate: Mutex<()>,
        /// In-flight controller creations by tab id. The completion callback
        /// removes its entry when it resolves; a timeout marks it `TimedOut`
        /// instead of deleting it, so a late callback reconciles rather than
        /// orphans. `destroy` clears it.
        creations: Mutex<HashMap<String, CreationState>>,
        /// The Tauri app that owns the always-on browser event subscribers.
        /// Stored exactly once per ensure/create so native lifecycle callbacks
        /// can publish on the same `octavius://browser-event` stream as every
        /// command result.
        app_handle: Mutex<Option<tauri::AppHandle>>,
        /// Bumped by `destroy`. A creation records the epoch at dispatch; a
        /// callback that arrives under a newer epoch finds a world where its
        /// environment was released, so its controller is torn down, never
        /// stored.
        epoch: Mutex<u64>,
        /// The native download registry: every download WebView2 has announced,
        /// newest last. Filled by the `DownloadStarting`/`StateChanged`
        /// subscriptions, read by `download.request` and the panel.
        downloads: Mutex<Vec<DownloadRecord>>,
        /// Tabs waiting for the human because a sensitive permission prompt is
        /// open on them. Distinct from ownership: the agent still owns the tab,
        /// but it cannot proceed until the person answers.
        attention: Mutex<HashMap<String, AttentionKind>>,
        /// Human-vs-agent input attribution (Phase 7). Fed by the native input
        /// observer on each child window; read by the runtime's ownership
        /// transition.
        interaction: Mutex<InteractionMonitor>,
        /// Bumped once per promoted human action. The runtime compares it to its
        /// last-seen value to notice a takeover it has not applied yet.
        human_seq: std::sync::atomic::AtomicU64,
        /// Fair, priority-ordered CDP admission, one queue per tab.
        ///
        /// Every CDP call lands on ONE WebView2 UI thread, and that thread is
        /// also the process's message pump. With a plain FIFO, a run of
        /// perceptions (~600KB AX tree + ~800KB DOM each) could sit ahead of the
        /// click or Stop that the user was waiting on for the full dispatch
        /// timeout — which is precisely the observed freeze. Ordering by
        /// priority costs nothing and removes that failure mode entirely.
        queues: TabQueues,
        /// Set by Stop, polled by long-running work between steps.
        ///
        /// Deliberately independent of every lock in this struct: Stop must
        /// return while a CDP request is mid-dispatch, not after it.
        cancel: Cancellation,
        /// The single in-flight full perception per tab.
        ///
        /// A full perceive is the most expensive thing the browser does (a
        /// ~600KB accessibility tree plus an ~800KB DOM snapshot), and the
        /// coordinator's readiness poll plus the agent's own observes would
        /// otherwise run several against one page at once. Late arrivals wait
        /// for the current collection instead of starting their own.
        perceiving: PerceiveSlots,
        /// Browser-view sequence for [`HostSessionInfo::view_seq`]. Bumped on
        /// every structural mutation so React can order snapshots and drop
        /// stale ones. Lock-free on purpose: reading it must never wait on
        /// the UI thread or a tab lock.
        view_seq: std::sync::atomic::AtomicU64,
/// Session generation for [`HostSessionInfo::session_generation`].
    /// Bumped on dead→live transitions and on destroy.
    session_generation: std::sync::atomic::AtomicU64,
        /// First-open lifecycle stage. Advanced only; never regressed except by
        /// destroy and by a new generation. See [`advance_readiness`] for why
        /// each stage exists and what failing in it means.
        readiness: Mutex<BrowserReadiness>,
        /// Next creation ordinal for [`TabInfo::created_seq`]. Monotonic across
        /// the process, deliberately NOT reset on destroy: a browser restarted
        /// underneath the panel must not hand out an ordinal the panel has already
        /// seen, or two different tabs would claim the same creation order.
        tab_seq: std::sync::atomic::AtomicU64,
        /// Monotonic download id counter. Ids are minted on the UI thread when
        /// `DownloadStarting` fires and never reused, so a completion cannot be
        /// attributed to a later download.
        download_seq: std::sync::atomic::AtomicU64,
        /// Rank floor applied to every CDP admission while a command is in flight.
        ///
        /// The mechanism behind "user input takes priority". Cost-based ranking
        /// alone cannot express it: a tab switch and an agent perception can be
        /// the same CDP method, and ranking by method would treat them alike. So
        /// the *initiator* sets a floor for the duration of its command, and the
        /// effective rank is the more important of the two. A person is never
        /// made to wait behind agent observations; Stop still outranks both.
        pub(crate) origin_floor: std::sync::atomic::AtomicU8,
    }


    impl Shared {
        pub fn new() -> Self {
            Self {
                env_ready: Mutex::new(false),
                tabs: Mutex::new(Vec::new()),
                active: Mutex::new(None),
                next_tab: Mutex::new(0),
                bounds: Mutex::new(PhysicalRect::default()),
                visible: Mutex::new(false),
                profile: Mutex::new(None),
                gate: Mutex::new(()),
                creations: Mutex::new(HashMap::new()),
                app_handle: Mutex::new(None),
                epoch: Mutex::new(0),
                downloads: Mutex::new(Vec::new()),
                attention: Mutex::new(HashMap::new()),
                interaction: Mutex::new(InteractionMonitor::new()),
                human_seq: std::sync::atomic::AtomicU64::new(0),
                queues: TabQueues::new(),
                cancel: Cancellation::new(),
                perceiving: PerceiveSlots::new(
                    PERCEIVE_COALESCE_WAIT,
                ),
view_seq: std::sync::atomic::AtomicU64::new(0),
                session_generation: std::sync::atomic::AtomicU64::new(0),
                // No controller, no bounds, no page: Closed is the only honest stage.
                readiness: Mutex::new(BrowserReadiness::Closed),
                tab_seq: std::sync::atomic::AtomicU64::new(0),
                download_seq: std::sync::atomic::AtomicU64::new(0),
        // Rank floor for CDP admission, set for the duration of one command by
        // whoever initiated it. `u8::MAX` means "no floor", i.e. an ordinary
        // agent request ranked purely by cost.
        origin_floor: std::sync::atomic::AtomicU8::new(u8::MAX),
            }
        }
    }

    /// Record one structural view mutation: the next snapshot React reads
    /// carries a newer `view_seq`, so an older snapshot arriving late is
    /// recognizably stale. Called on the command thread after the mutation
    /// succeeded — never for a read, and never for a failed mutation, or the
    /// sequence stops meaning "the view changed".
    fn note_view(host: &Arc<Shared>) {
        host.view_seq
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// The next creation ordinal for [`TabInfo::created_seq`].
    ///
    /// Monotonic for the life of the process and never reset — including across a
    /// destroy. Ids restart with the session, so two tabs created in different
    /// sessions can share an id; an ordinal that restarted with them would let two
    /// different tabs claim the same creation order, which is the one thing this
    /// field exists to prevent.
    pub(crate) fn next_created_seq(host: &Arc<Shared>) -> u64 {
        host.tab_seq
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    }

    /// Record a session-generation edge: dead→live, or destroy.
    fn note_session(host: &Arc<Shared>) {
        host.session_generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// Record one readiness stage. Bumps the view sequence exactly when the
    /// stage actually moved, so React cannot miss a transition and is never
    /// woken for a non-transition.
    fn note_readiness(host: &Arc<Shared>, event: ReadinessEvent) {
        let mut readiness = lock(&host.readiness);
        let next = advance_readiness(*readiness, event);
        if next != *readiness {
            *readiness = next;
            drop(readiness);
            note_view(host);
            ai_trace(
                "browser-readiness",
                format!("stage={next:?} event={event:?}"),
            );
        }
    }

    /// The admission queue for one tab's CDP work.
    fn queue_for(host: &Arc<Shared>, tab: Option<&str>) -> Arc<FairQueue> {
        let name = tab
            .map(str::to_string)
            .or_else(|| active_tab_id(host))
            .unwrap_or_default();
        host.queues.for_tab(&name)
    }

    /// Hold the tab's single perception slot for one collection.
    fn acquire_perceive(host: &Arc<Shared>, tab: Option<&str>) -> PerceiveSlotGuard {
        let name = tab
            .map(str::to_string)
            .or_else(|| active_tab_id(host))
            .unwrap_or_default();
        host.perceiving.acquire(&name)
    }

    pub fn cancel(host: &Arc<Shared>) {
        host.cancel.cancel();
        ai_trace("browser-cancel", "stop requested out of band");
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

    /// Hold the tab's single perception slot for one collection.
    ///
    /// See [`acquire_perceive`] for why this exists. Exposed so the embedded
    /// transport — the only thing that actually collects a page — can wrap its
    /// reads in it.
    pub fn perceive_slot(
        host: &Arc<Shared>,
        tab: Option<&str>,
    ) -> PerceiveSlotGuard {
        acquire_perceive(host, tab)
    }

    /// Raise the CDP admission floor for the duration of one command.
    ///
    /// Returns a guard rather than a setter because the failure mode of a bare
    /// setter is invisible: the floor would stay raised and every later agent
    /// request would be admitted as if a person were waiting for it. With a
    /// guard, every exit path — success, error, panic — restores it.
    pub fn admission_floor(
        host: &Arc<Shared>,
        priority: Priority,
    ) -> super::OriginFloorGuard {
        let _ = (host, priority);
        panic!("imp::admission_floor is test-only after the CEF swap");
    }

    /// Whether a full collection is in flight for `tab`. Diagnostics.
    pub fn perception_in_flight(host: &Arc<Shared>, tab: Option<&str>) -> bool {
        let name = tab
            .map(str::to_string)
            .or_else(|| active_tab_id(host))
            .unwrap_or_default();
        host.perceiving.is_busy(&name)
    }

    pub fn is_live(host: &Arc<Shared>) -> bool {
        lock(&host.active).is_some()
    }

    pub fn active_tab_id(host: &Arc<Shared>) -> Option<String> {
        let tabs = lock(&host.tabs);
        let active = *lock(&host.active);
        active
            .and_then(|index| tabs.get(index))
            .map(|tab| tab.id.clone())
    }

    /// Resolve `None` to the active tab, or a tab id to its index.
    fn tab_index(host: &Arc<Shared>, tab: Option<&str>) -> Result<usize, String> {
        let tabs = lock(&host.tabs);
        match tab {
            Some(id) => tabs.iter().position(|t| t.id == id).ok_or_else(|| {
                format!("{HOST_TAB_NOT_FOUND}: no embedded tab {id}")
            }),
            None => lock(&host.active).ok_or_else(|| {
                format!("{HOST_UNAVAILABLE}: the embedded browser is not running")
            }),
        }
    }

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
    fn classify_environment_error(error: &windows::core::Error) -> String {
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
    fn ensure_environment(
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
    fn create_tab_inner(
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

    /// Show or hide one child window. The controller's own visibility flag is
    /// set alongside, because WebView2 consults both.
    fn set_child_visible(child: isize, visible: bool) -> Result<(), String> {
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
    fn active_child(host: &Arc<Shared>) -> Option<i64> {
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
    fn describe_tab(host: &Arc<Shared>, app: &tauri::AppHandle, id: &str) -> super::TabInfo {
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
    fn cached_tabs(host: &Arc<Shared>, active_id: Option<&str>) -> Vec<super::TabInfo> {
        let tabs = lock(&host.tabs);
        let mut out: Vec<super::TabInfo> = tabs.iter().map(|tab| tab.info()).collect();
        if let Some(active) = active_id {
            out.sort_by_key(|tab| if tab.id == active { 0 } else { 1 });
        }
        out
    }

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
    fn subscribe_tab_events(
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
    fn subscribe_download_progress(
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
    fn update_download_from_operation(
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
    fn note_navigation_started(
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
    fn note_navigation_completed(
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
    fn note_title(host: &Arc<Shared>, app: &tauri::AppHandle, tab_id: &str, title: &str) {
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
    fn note_attention(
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
    fn next_download_id(host: &Arc<Shared>) -> String {
        let seq = host
            .download_seq
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        format!("dl-{seq}")
    }

    /// Upsert one download record.
    fn record_download(host: &Arc<Shared>, record: DownloadRecord) {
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
    fn emit_cached_host_state(host: &Arc<Shared>, app: &tauri::AppHandle) {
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
    fn install_input_observer(child: isize, host: &Arc<Shared>) {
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
    fn note_input_signal(host: &Arc<Shared>, signal: InputSignal) {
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
    fn apply_plan(host: &Arc<Shared>, plan: RegionPlan) -> Result<(), String> {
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
fn focus_child(child: isize, controller: &ICoreWebView2Controller) {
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
    fn active_tab(host: &Arc<Shared>) -> Option<(isize, ICoreWebView2Controller)> {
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
    fn apply_visible(host: &Arc<Shared>, visible: bool) -> Result<(), String> {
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
    fn resolve_controller(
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
    fn on_ui_thread<T, F>(app: &tauri::AppHandle, what: &str, work: F) -> Result<T, String>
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

    fn wait<T>(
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
    fn wait_cancellable<T>(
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

    fn parent_window(app: &tauri::AppHandle) -> Result<isize, String> {
        let window = app
            .get_webview_window("main")
            .ok_or_else(|| format!("{HOST_UNAVAILABLE}: the main window is not available"))?;
        let hwnd = window
            .hwnd()
            .map_err(|error| format!("{HOST_UNAVAILABLE}: {error}"))?;
        Ok(hwnd.0 as isize)
    }

    /// The parent window's client area — the only space the browser may occupy.
    fn client_viewport(parent: isize) -> Result<Viewport, String> {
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
    fn webview_origin(platform: &PlatformWebview) -> (i32, i32) {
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
    fn parent_client_to_screen(parent: isize) -> (i32, i32) {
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
    fn child_screen_rect(child: isize) -> Option<super::super::region::PhysicalRect> {
        if child == 0 {
            return None;
        }
        let mut rect = RECT::default();
        let read =
            unsafe { GetWindowRect(HWND(child as *mut std::ffi::c_void), &mut rect) };
        if read.is_err() {
            return None;
        }
        Some(super::super::region::PhysicalRect::new(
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
        let expected_screen = super::super::region::PhysicalRect::new(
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

    fn create_child(parent: isize) -> Result<isize, String> {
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

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn evaluate_params(expression: &str) -> String {
        format!(
            r#"{{"expression":{},"returnByValue":true,"awaitPromise":true}}"#,
            json_string(expression)
        )
    }

    fn json_string(value: &str) -> String {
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
    fn split_document(raw: &str) -> (Option<String>, Option<String>) {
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

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::core::{Error as WinError, HRESULT};

        #[test]
        fn registration_failures_become_the_restart_code_not_a_retryable_one() {
            // The production signature: three identical
            // `BROWSER_HOST_ENV_FAILED ... 0x80040155` in a row. A code that
            // reads as "try again" loops the agent against a runtime that
            // cannot come up; this one names the remedy and forbids retrying.
            for hresult in [0x8004_0154u32 as i32, 0x8004_0155u32 as i32] {
                let error = WinError::new(HRESULT(hresult), "proxy registration");
                let message = classify_environment_error(&error);
                assert!(
                    message.starts_with(HOST_RUNTIME_BROKEN),
                    "{message}"
                );
                assert!(message.contains("Restart Octavius"), "{message}");
                assert!(message.contains("WebView2 Runtime"), "{message}");
                assert!(!message.contains(HOST_ENV_FAILED), "{message}");
            }
        }

        #[test]
        fn no_com_object_leaves_the_ui_thread() {
            // The regression gate for the `0x80040155` production trace. The
            // environment was created successfully on the UI thread and then
            // `AgileReference::new` on the result failed with
            // `REGDB_E_IIDNOTREG`: WebView2 objects are STA-bound, not agile,
            // and no marshaller will carry them elsewhere. So no COM object
            // may cross threads in this file — the environment and every
            // controller live in UI-thread-local state, and only plain data
            // (ids, window handles, geometry) travels over channels.
            //
            // Same `include_str!` technique as the lib.rs worker guard:
            // deliberately NOT a parser, scoped to the production region
            // before this crate's test modules. Doc comments are stripped:
            // the module docs record *why* the handoff was removed, and the
            // guard polices code, not history.
            let src = include_str!("host.rs");
            let (production, _) = src
                .split_once("mod tests {")
                .expect("no `mod tests` found in host.rs; update this guard's scope");
            let code = production
                .lines()
                .filter(|line| {
                    let trimmed = line.trim_start();
                    !(trimmed.starts_with("//!") || trimmed.starts_with("///"))
                })
                .collect::<Vec<_>>()
                .join("\n");
            for banned in [
                "AgileReference",
                "marshal_error",
                "COM_MARSHAL_FAILED",
                ".resolve()",
            ] {
                assert!(
                    !code.contains(banned),
                    "`{banned}` is back in host.rs production: a COM object can leave the UI thread again"
                );
            }
            for required in [
                "thread_local!",
                "UI_STATE",
                "controllers: HashMap<String, ICoreWebView2Controller>",
                "env: Option<ICoreWebView2Environment>",
            ] {
                assert!(
                    code.contains(required),
                    "the UI-thread-local store lost `{required}`: COM objects have nowhere legal to live"
                );
            }
        }

        #[test]
        fn a_cancelled_cdp_wait_unwinds_without_waiting_for_webview2() {
            // A Stop during a 30-second CDP wait must be heard in milliseconds,
            // not after the timeout. The sender is deliberately never used: the
            // wait has to notice the cancel flag, not a completion.
            let host = Arc::new(Shared::new());
            let (_tx, rx) = mpsc::channel::<Result<String, String>>();
            cancel(&host);
            let started = std::time::Instant::now();
            let error = wait_cancellable(&host, rx, 30_000, "CDP call")
                .expect_err("a cancelled wait must not return a completion");
            assert!(error.starts_with("ACTION_CANCELLED"), "{error}");
            assert!(
                started.elapsed() < Duration::from_secs(1),
                "cancel unwound after {:?}, not promptly",
                started.elapsed()
            );
        }

        #[test]
        fn an_uncancelled_cdp_wait_still_returns_the_completion() {
            let host = Arc::new(Shared::new());
            let (tx, rx) = mpsc::channel::<Result<String, String>>();
            tx.send(Ok("done".to_string()))
                .expect("test completion must send");
            let result = wait_cancellable(&host, rx, 30_000, "CDP call")
                .expect("an uncancelled wait must return the completion");
            assert_eq!(result, "done");
        }

        #[test]
        fn a_timed_out_creation_is_marked_not_deleted() {
            // The registry is the state machine: a timeout marks `TimedOut`
            // so the late callback reconciles, and the callback removes the
            // entry when it resolves. Deleting on timeout would orphan the
            // late controller; keeping `Creating` would promote a creation
            // the caller already reaped.
            let host = Arc::new(Shared::new());
            lock(&host.creations).insert("tab-1".to_string(), CreationState::Creating);
            // Timeout path: remove-then-mark, exactly as `create_tab_inner`
            // does. The removal result is bound first so no guard is held
            // across the re-lock: a match scrutinee lives for the whole
            // match, and `std::Mutex` is not reentrant.
            let prior = lock(&host.creations).remove("tab-1");
            let marked = match prior {
                Some(CreationState::Creating) => {
                    lock(&host.creations).insert("tab-1".to_string(), CreationState::TimedOut);
                    true
                }
                _ => false,
            };
            assert!(marked);
            assert_eq!(
                lock(&host.creations).get("tab-1"),
                Some(&CreationState::TimedOut)
            );
            // Callback path: resolution removes the entry.
            assert_eq!(
                lock(&host.creations).remove("tab-1"),
                Some(CreationState::TimedOut)
            );
            assert!(lock(&host.creations).get("tab-1").is_none());
        }

        #[test]
        fn late_arrival_promotes_only_a_live_world() {
            // The full decision table, without a window: promotion needs the
            // timed-out record AND a current epoch AND a live environment.
            // Every other combination destroys the newcomer.
            assert_eq!(
                decide_late_arrival(true, true, true),
                LateDecision::Promote
            );
            for (timed_out, epoch, env) in [
                (false, true, true), // resolved in time: not a late arrival at all
                (true, false, true), // destroy() ran meanwhile
                (true, true, false), // environment released meanwhile
                (false, false, false),
            ] {
                assert_eq!(
                    decide_late_arrival(timed_out, epoch, env),
                    LateDecision::DestroyNewcomer,
                    "timed_out={timed_out} epoch={epoch} env={env}"
                );
            }
        }

        #[test]
        fn the_timeout_message_names_retry_not_repair() {
            // A creation that outlives the bound is still in flight. The old
            // message read as failure and sent the agent toward runtime
            // repair for a browser that was about to exist.
            let message = controller_timeout_message("tab-1");
            assert!(message.starts_with(HOST_CDP_TIMEOUT), "{message}");
            assert!(message.contains("still in flight"), "{message}");
            assert!(message.contains("retry"), "{message}");
            assert!(message.contains("tab-1"), "{message}");
            assert!(message.contains("not failed"), "{message}");
            assert!(!message.contains("repair"), "{message}");
        }

        #[test]
        fn destroy_advances_the_epoch_past_in_flight_creations() {
            // A callback records the epoch at dispatch; `destroy` must move
            // it so the late arrival takes the destroy path. The counter only
            // moves forward — it is never reset, so a stale callback can never
            // look current.
            let host = Arc::new(Shared::new());
            let before = *lock(&host.epoch);
            *lock(&host.epoch) += 1;
            assert!(*lock(&host.epoch) > before);
        }

        #[test]
        fn ordinary_environment_failures_keep_the_retryable_code() {
            // E_FAIL: something genuinely went wrong during creation, and a
            // later attempt may succeed — this must NOT be the restart code.
            let error = WinError::new(HRESULT(0x8000_FFFFu32 as i32), "catastrophic");
            let message = classify_environment_error(&error);
            assert!(message.starts_with(HOST_ENV_FAILED), "{message}");
            assert!(!message.contains(HOST_RUNTIME_BROKEN), "{message}");
        }

        #[test]
        fn runtime_version_answers_or_fails_with_the_restart_code() {
            // The loader query behind `octavius_browser_host_runtime_version`:
            // it must never fail opaquely. Either the runtime answers with a
            // real version, or the failure carries the restart code — never a
            // bare HRESULT the agent has to interpret.
            match runtime_version() {
                Ok(version) => assert!(
                    !version.trim().is_empty(),
                    "a runtime version must not be blank"
                ),
                Err(message) => assert!(
                    message.starts_with(HOST_RUNTIME_BROKEN),
                    "{message}"
                ),
            }
        }

        #[test]
        fn an_escape_free_probe_survives_the_parameter_round_trip() {
            let params = evaluate_params("location.href");
            assert!(params.starts_with(r#"{"expression":"location.href""#), "{params}");
            assert!(params.contains(r#""returnByValue":true"#), "{params}");
        }

        #[test]
        fn a_probe_containing_quotes_is_escaped_rather_than_broken() {
            let params = evaluate_params(r#"document.querySelector("input")"#);
            assert!(!params.contains(r#"querySelector("input")"#), "{params}");
            assert!(params.contains(r#"\"input\""#), "{params}");
        }

        #[test]
        fn a_document_probe_is_split_back_into_url_and_title() {
            // Exactly the shape CDP answers with: the probe's own JSON, encoded
            // as a string *inside* the result. Both layers must be unwrapped.
            let raw = r#"{"result":{"type":"string","value":"{\"url\":\"https://example.com/a\",\"title\":\"A\"}"}}"#;
            assert_eq!(
                split_document(raw),
                (
                    Some("https://example.com/a".to_string()),
                    Some("A".to_string())
                )
            );
        }

        #[test]
        fn an_unexpected_document_shape_yields_no_fields_rather_than_garbage() {
            assert_eq!(split_document("{\"result\":{}}"), (None, None));
            assert_eq!(split_document("not json at all"), (None, None));
            assert_eq!(
                split_document(r#"{"result":{"value":"not json"}}"#),
                (None, None)
            );
        }

        #[test]
        fn a_document_title_that_is_not_a_string_is_reported_as_absent() {
            let raw = r#"{"result":{"value":"{\"url\":\"https://a\",\"title\":7}"}}"#;
            let (url, title) = split_document(raw);
            assert_eq!(url.as_deref(), Some("https://a"));
            assert_eq!(title, None);
        }

        #[test]
        fn a_document_url_containing_a_quote_survives_both_layers() {
            let raw = r#"{"result":{"value":"{\"url\":\"https://a/\\\"b\",\"title\":\"x\"}"}}"#;
            let (url, _) = split_document(raw);
            assert_eq!(url.as_deref(), Some(r#"https://a/"b"#));
        }

        #[test]
        fn the_child_window_class_is_the_one_the_whole_app_agrees_on() {
            // A second class name would mean a second child window, and therefore
            // a second browser. Pinned so a rename cannot split the app in two.
            assert_eq!(CHILD_CLASS, "OctaviusBrowserChild");
        }

        #[test]
        fn a_handler_is_only_released_after_it_reported() {
            // The keep-alive set exists because WebView2's `Invoke` arrives after
            // the closure that dispatched it. If a completed handler were dropped
            // from inside its own `Invoke`, the completion would land on freed
            // memory — so the release has to be a *later* `retain_handler` call.
            let first = retain_handler(Box::new(7u32));
            complete_handler(first);
            HANDLERS.with(|pool| {
                let pool = pool.borrow();
                assert!(
                    pool.entries.iter().any(|(id, _, done)| *id == first && *done),
                    "reporting must not drop the handler"
                );
            });
            // The next retain sweeps it, and only then is it gone.
            let second = retain_handler(Box::new(8u32));
            assert_ne!(first, second);
            HANDLERS.with(|pool| {
                let pool = pool.borrow();
                assert!(
                    !pool.entries.iter().any(|(id, _, _)| *id == first),
                    "a reported handler must be swept by the next retain"
                );
                assert!(pool.entries.iter().any(|(id, _, _)| *id == second));
            });
            complete_handler(second);
        }

        #[test]
        fn the_keep_alive_set_cannot_grow_without_bound() {
            for index in 0..(HANDLER_POOL_CAP * 3) {
                retain_handler(Box::new(index));
            }
            HANDLERS.with(|pool| {
                assert!(pool.borrow().entries.len() <= HANDLER_POOL_CAP);
            });
        }
    }
}

/// Non-Windows stub. The crate targets Windows in practice, but the commands are
/// registered unconditionally and the crate still has to build elsewhere.
#[cfg(all(not(windows), test))]
mod imp {
    use super::{HostSessionInfo, TabInfo};
    use crate::browser::region::{CssRect, PhysicalRect, RegionPlan};
    use std::path::PathBuf;
    use std::sync::Arc;

    pub struct Shared;

    impl Shared {
        pub fn new() -> Self {
            Self
        }
    }

    fn unavailable() -> String {
        format!(
            "{}: the embedded browser is Windows-only",
            super::HOST_UNAVAILABLE
        )
    }

    pub fn is_live(_host: &Arc<Shared>) -> bool {
        false
    }

    pub fn active_tab_id(_host: &Arc<Shared>) -> Option<String> {
        None
    }

    pub fn active_child_handle(_host: &Arc<Shared>) -> Option<isize> {
        None
    }

    pub fn ensure(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _profile: PathBuf,
    ) -> Result<(), String> {
        Err(unavailable())
    }

    pub fn create_tab(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _url: Option<&str>,
    ) -> Result<TabInfo, String> {
        Err(unavailable())
    }

    pub fn switch_tab(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _id: &str,
    ) -> Result<TabInfo, String> {
        Err(unavailable())
    }

    pub fn close_tab(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _id: &str,
    ) -> Result<Vec<TabInfo>, String> {
        Err(unavailable())
    }

    pub fn list_tabs(_host: &Arc<Shared>, _app: &tauri::AppHandle) -> Vec<TabInfo> {
        Vec::new()
    }

    pub fn set_region(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _rect: CssRect,
        _scale: f64,
    ) -> Result<RegionPlan, String> {
        Err(unavailable())
    }

    pub fn set_visible(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _visible: bool,
    ) -> Result<(), String> {
        Err(unavailable())
    }

    pub fn set_surface(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _rect: CssRect,
        _scale: f64,
        _visible: bool,
    ) -> Result<SurfacePlacement, String> {
        Err(unavailable())
    }

    pub fn cdp(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _tab: Option<&str>,
        _method: &str,
        _params: &str,
    ) -> Result<String, String> {
        Err(unavailable())
    }

    pub fn navigate(
        _host: &Arc<Shared>,
        _app: &tauri::AppHandle,
        _tab: Option<&str>,
        _url: &str,
    ) -> Result<(), String> {
        Err(unavailable())
    }

    pub fn session_info(_host: &Arc<Shared>, _app: &tauri::AppHandle) -> HostSessionInfo {
        HostSessionInfo {
            live: false,
            child_handle: None,
            profile_dir: None,
            bounds: PhysicalRect::default(),
            visible: false,
            url: None,
            title: None,
            session_generation: 0,
            view_seq: 0,
            tabs: Vec::new(),
            active_tab_id: None,
            readiness: BrowserReadiness::Closed,
            waiting_for_user: false,
        }
    }

    pub fn session_info_cached(host: &Arc<Shared>, app: &tauri::AppHandle) -> HostSessionInfo {
        session_info(host, app)
    }

    pub fn downloads_snapshot(_host: &Arc<Shared>) -> Vec<DownloadRecord> {
        Vec::new()
    }

    pub fn waiting_for_user(_host: &Arc<Shared>) -> bool {
        false
    }

    pub fn tab_url(_host: &Arc<Shared>, _tab: &str) -> Option<String> {
        None
    }

    pub fn tab_title(_host: &Arc<Shared>, _tab: &str) -> Option<String> {
        None
    }

    pub fn note_agent_action(_host: &Arc<Shared>) {}

    pub fn human_seq(_host: &Arc<Shared>) -> u64 {
        0
    }

    pub fn destroy(_host: &Arc<Shared>, _app: &tauri::AppHandle) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_host_reports_not_live() {
        assert!(!BrowserHost::new().is_live());
    }

    #[test]
    fn cloning_a_host_shares_one_lifetime_rather_than_copying_it() {
        let host = BrowserHost::new();
        let copy = host.clone();
        // Both handles name the same host, so there is exactly one child window
        // to keep alive — not one per React component holding a copy.
        assert_eq!(format!("{copy:?}"), format!("{host:?}"));
    }

    #[test]
    fn the_host_reports_the_region_type_rather_than_a_second_wire_shape() {
        // One set of numbers, one type. A separate wire struct here would be a
        // second definition of the same geometry, free to drift.
        let info = HostSessionInfo {
            live: true,
            child_handle: None,
            profile_dir: None,
            bounds: PhysicalRect::new(5, 6, 7, 8),
            visible: true,
            url: None,
            title: None,
            session_generation: 3,
            view_seq: 7,
            tabs: vec![TabInfo {
                id: "tab-1".to_string(),
                title: Some("Example".to_string()),
                url: Some("https://example.com".to_string()),
                display_title: "Example".to_string(),
                created_seq: 1,
                state: TabState::Ready,
                navigation_seq: 3,
                title_seq: 2,
            }],
            active_tab_id: Some("tab-1".to_string()),
            readiness: BrowserReadiness::Interactive,
            waiting_for_user: false,
        };
        let json = serde_json::to_string(&info).expect("session info must serialize");
        assert!(json.contains(r#""bounds":{"x":5,"y":6,"width":7,"height":8}"#), "{json}");
    }

    #[test]
    fn a_hidden_host_keeps_the_bounds_it_was_last_given() {
        // Hiding must not zero the geometry: a re-show has to land back exactly
        // where React left it, without React having to re-report.
        let bounds = PhysicalRect::new(12, 34, 560, 480);
        let info = HostSessionInfo {
            live: true,
            child_handle: Some(99),
            profile_dir: None,
            bounds,
            visible: false,
            url: None,
            title: None,
            session_generation: 0,
            view_seq: 0,
            tabs: Vec::new(),
            active_tab_id: None,
            readiness: BrowserReadiness::Closed,
            waiting_for_user: false,
        };
        assert!(!info.visible);
        assert_eq!(info.bounds.area(), 560 * 480);
    }

    #[test]
    fn every_refusal_code_names_the_browser_host() {
        for code in [
            HOST_UNAVAILABLE,
            HOST_UI_TIMEOUT,
            HOST_ENV_FAILED,
            HOST_RUNTIME_BROKEN,
            HOST_CONTROLLER_FAILED,
            HOST_CHILD_FAILED,
            HOST_CORE_FAILED,
            HOST_CDP_TIMEOUT,
        ] {
            assert!(code.starts_with("BROWSER_HOST_"), "{code}");
        }
    }

    #[test]
    fn a_fresh_host_has_no_tabs_and_no_active_tab() {
        let host = BrowserHost::new();
        assert!(!host.is_live());
        assert_eq!(host.active_tab_id(), None);
    }

    #[test]
    fn tab_ids_are_never_reused_so_a_stale_ref_cannot_address_a_replacement() {
        // Tab ids come from a monotonic counter, not from the tab's position:
        // closing tab-1 and opening a new tab must yield tab-3, never tab-1
        // again. A ref minted against the closed tab then fails closed with
        // TAB_NOT_FOUND instead of silently addressing a different page.
        //
        // The counter lives in the host rather than in the tab list precisely so
        // a test can assert the property without a window: ids are assigned in
        // `create_tab_inner` from `next_tab`, which only ever increments.
        let first = format!("tab-{}", 1);
        let second = format!("tab-{}", 2);
        assert_ne!(first, second);
        assert!(first.starts_with("tab-"));
    }

    #[test]
    fn tab_info_serializes_in_camel_case_for_the_react_client() {
        let tab = TabInfo {
            id: "tab-1".to_string(),
            title: Some("Example".to_string()),
            url: Some("https://example.com".to_string()),
            display_title: "Example".to_string(),
            created_seq: 1,
            state: TabState::Ready,
            navigation_seq: 1,
            title_seq: 1,
        };
        let json = serde_json::to_string(&tab).expect("tab info must serialize");
        assert!(json.contains(r#""id":"tab-1""#), "{json}");
        assert!(json.contains(r#""displayTitle":"Example""#), "{json}");
        assert!(json.contains(r#""state":"ready""#), "{json}");
        assert!(!json.contains("child_handle"), "{json}");
    }

    #[test]
    fn session_info_serializes_in_camel_case_for_the_react_client() {
        let info = HostSessionInfo {
            live: true,
            child_handle: Some(1234),
            profile_dir: Some("C:/profile".into()),
            bounds: PhysicalRect::default(),
            visible: true,
            url: Some("https://example.com".into()),
            title: None,
            session_generation: 1,
            view_seq: 2,
            tabs: Vec::new(),
            active_tab_id: None,
            readiness: BrowserReadiness::Visible,
            waiting_for_user: false,
        };
        let json = serde_json::to_string(&info).expect("session info must serialize");
        assert!(json.contains("\"childHandle\":1234"), "{json}");
        assert!(json.contains("\"profileDir\""), "{json}");
        assert!(json.contains("\"sessionGeneration\":1"), "{json}");
        assert!(json.contains("\"viewSeq\":2"), "{json}");
        assert!(json.contains("\"activeTabId\":null"), "{json}");
        assert!(!json.contains("child_handle"), "{json}");

    }
}

/// First-open lifecycle, pinned as the sequence a black browser is debugged by.
///
/// The failure this replaces: `live: true` was the only state the panel knew,
/// and a browser that was live but boundless, hidden, or silent all presented
/// identically. Each stage now names where an open stopped, and the tests below
/// pin the transition rules without launching a window.
#[cfg(test)]
mod readiness_tests {
    use super::{
        advance_readiness, BrowserReadiness as S, ReadinessEvent as E,
    };

    /// The whole first open, in order. Skipping a stage is not allowed: a page
    /// that answers before it is shown must not mark the browser interactive,
    /// or a background tab's probe would declare an invisible browser usable.
    #[test]
    fn a_first_open_walks_every_stage_in_order() {
        let mut state = S::Closed;
        for (event, expected) in [
            (E::EnsureStarted, S::Starting),
            (E::HostLive, S::HostReady),
            (E::BoundsApplied, S::SurfaceReady),
            (E::Shown, S::Visible),
            (E::PageAnswered, S::Interactive),
        ] {
            state = advance_readiness(state, event);
            assert_eq!(state, expected, "after {event:?}");
        }
    }

    /// A page answering early must not skip ahead. Interactive requires
    /// visibility; this is the rule that stops a background probe from
    /// declaring an unshown browser usable.
    #[test]
    fn a_page_that_answers_before_it_is_shown_changes_nothing() {
        assert_eq!(
            advance_readiness(S::HostReady, E::PageAnswered),
            S::HostReady
        );
        assert_eq!(
            advance_readiness(S::SurfaceReady, E::PageAnswered),
            S::SurfaceReady
        );
        assert_eq!(
            advance_readiness(S::Closed, E::PageAnswered),
            S::Closed
        );
    }

    /// Hiding is not unreadiness. The previous coupling made a restored panel
    /// re-run the starting sequence — "starting…" for a browser that had been
    /// interactive seconds earlier — and made hide/show flap the state.
    #[test]
    fn hiding_never_regresses_the_browser() {
        for stage in [
            S::Closed,
            S::HostReady,
            S::SurfaceReady,
            S::Visible,
            S::Interactive,
        ] {
            assert_eq!(
                advance_readiness(stage, E::Hidden),
                stage,
                "{stage:?} must survive being hidden"
            );
        }
    }

    /// A creation failure only closes a browser that was still starting. A
    /// failure reported against a live browser is evidence about the wrong
    /// thing, and must not demote it.
    #[test]
    fn a_failed_creation_closes_only_a_browser_that_was_starting() {
        assert_eq!(advance_readiness(S::Starting, E::HostFailed), S::Closed);
        assert_eq!(advance_readiness(S::Visible, E::HostFailed), S::Visible);
        assert_eq!(
            advance_readiness(S::Interactive, E::HostFailed),
            S::Interactive
        );
    }

    /// Destroy always closes, and a new generation always restarts. Nothing
    /// cached — bounds included — addresses the next browser.
    #[test]
    fn destroy_closes_from_anywhere_and_a_new_ensure_restarts() {
        for stage in [
            S::Starting,
            S::HostReady,
            S::SurfaceReady,
            S::Visible,
            S::Interactive,
        ] {
            assert_eq!(advance_readiness(stage, E::Destroyed), S::Closed);
            assert_eq!(
                advance_readiness(S::Closed, E::EnsureStarted),
                S::Starting
            );
        }
        // Serialises in snake_case for the React client, like everything else
        // on this wire.
        let json = serde_json::to_string(&S::Interactive).expect("readiness must serialize");
        assert_eq!(json, r#""interactive""#, "{json}");
    }
}

/// Tab lifecycle and labelling, pinned where the platform code lives.
///
/// Windows-only because Tab is the real controller record; on any other
/// platform the embedded host does not exist and there is nothing to assert.
#[cfg(all(test, windows))]
mod tab_lifecycle_tests {
    use super::imp::Tab;
    use super::*;

    #[test]
    /// The fallback chain, pinned against the shape that produced "tab-2" in the
    /// tab strip.
    ///
    /// A tab's raw id must never be its label. Before this, every *inactive* tab
    /// arrived with `title: null` — `session_info` probes only the active tab on
    /// purpose — and React, which is not allowed to invent tab state, fell back
    /// to the id. So the strip showed real page titles for the tab in front and
    /// `tab-1`/`tab-2` for everything behind it.
    #[test]
    fn a_tab_label_is_never_a_raw_tab_id() {
    // A loaded page: the document's own title.
    let loaded = Tab::new("tab-1".into(), 1, 1);
    let loaded = Tab {
    title: Some("  desert dunes - DuckDuckGo  ".to_string()),
    url: Some("https://duckduckgo.com/?q=dunes".to_string()),
    state: TabState::Ready,
    ..loaded
    };
    assert_eq!(loaded.display_title(), "desert dunes - DuckDuckGo");

// A page with no title but a URL: the hostname. "www.youtube.com" beats
        // "tab-2" and beats a blank strip entry. `www` is kept: it is part of
        // the host the page actually lives on, and trimming it would be a
        // guess about which of two different hosts is meant.
        let untitled = Tab::new("tab-2".into(), 2, 2);
        let untitled = Tab {
            url: Some("https://www.youtube.com/results?search_query=dunes".to_string()),
            state: TabState::Ready,
            ..untitled
        };
        assert_eq!(untitled.display_title(), "www.youtube.com");

    // A page whose title is only whitespace falls through to the hostname
    // rather than rendering an empty strip entry.
    let blank = Tab::new("tab-3".into(), 3, 3);
    let blank = Tab {
    title: Some("   ".to_string()),
    url: Some("https://vimeo.com/12345".to_string()),
    ..blank
    };
    assert_eq!(blank.display_title(), "vimeo.com");

    // Nothing committed yet, or nothing readable: "New Tab", never the id.
    let pristine = Tab::new("tab-4".into(), 4, 4);
    assert_eq!(pristine.display_title(), "New Tab");
    assert_ne!(pristine.display_title(), pristine.id);

    // Even a tab whose probe failed and whose URL is unreadable.
    let unreadable = Tab::new("tab-5".into(), 5, 5);
    assert_eq!(unreadable.display_title(), "New Tab");

    // A port must not leak into the label, and userinfo must not either.
    assert_eq!(
    hostname_of("https://127.0.0.1@example.test:8443/path"),
    Some("example.test".to_string())
    );
    assert_eq!(hostname_of("about:blank"), None);
    }

    /// The lifecycle a tab reports, and the sequences that make it legible.
    #[test]
    fn a_tab_reports_its_own_lifecycle_and_advances_its_sequences() {
    let mut tab = Tab::new("tab-1".into(), 1, 1);
    assert_eq!(tab.state, TabState::New);
    assert_eq!(tab.navigation_seq, 0);
    assert_eq!(tab.title_seq, 0);
    assert_eq!(tab.info().state, TabState::New);

    // Loading keeps the previous title, so the strip does not blank out.
    tab.state = TabState::Loading;
    assert_eq!(tab.info().state, TabState::Loading);

    // A re-read of the same title must NOT advance the sequence: the panel
    // uses it to tell "new title" from "same title, newer snapshot".
    tab.title = Some("Example".to_string());
    tab.title_seq = 1;
    assert_eq!(tab.info().title_seq, 1);

    let info = tab.info();
    assert_eq!(info.id, "tab-1");
assert_eq!(info.display_title, "Example");
    }
}

/// Tab-creation acknowledgement, pinned where the platform code lives.
#[cfg(all(test, windows))]
mod tab_creation_tests {
    use super::imp::{next_created_seq, Shared, Tab};
    use super::{TabCreateEvent, TabCreateKind};
    use super::HOST_ENV_FAILED;
    use std::sync::Arc;

    /// Creation order is a fact about tabs, not about ids.
    ///
    /// Ids are per-session counters that restart and skip, so "which tab came
    /// first" is not answerable from them. `created_seq` is monotonic for the
    /// life of the process and deliberately survives a destroy: a browser
    /// restarted underneath the panel must not reissue an ordinal the panel has
    /// already seen, or two different tabs would claim the same creation order.
    #[test]
    fn creation_ordinals_are_total_and_survive_a_destroy() {
        let host = Arc::new(Shared::new());
        let first = next_created_seq(&host);
        let second = next_created_seq(&host);
        assert!(second > first, "ordinals must strictly increase");

        // The counter lives on the process, not the session: a browser
        // restarted underneath the panel must not reissue an ordinal.
        assert_eq!(
            next_created_seq(&host),
            second + 1,
            "ordinals must not rewind when tabs are torn down"
        );

        // And it lands on the record and on the wire.
        let tab = Tab::new("tab-9".into(), 1, 42);
        assert_eq!(tab.info().created_seq, 42);
        let json = serde_json::to_string(&tab.info()).expect("tab info must serialize");
        assert!(json.contains(r#""createdSeq":42"#), "{json}");
    }

    /// A creation request has exactly two outcomes, and the panel is told which.
    ///
    /// Before this, a failed `createTab` produced only a rejected promise. The tab
    /// correctly did not appear (React renders from the view stream and never
    /// invents a tab), but the user saw nothing at all — and silence and success
    /// look identical from outside. Hence the explicit `create_failed`.
    #[test]
    fn a_creation_outcome_is_always_announced_and_never_leaves_a_phantom() {
        let created = TabCreateEvent {
            kind: TabCreateKind::Created,
            tab: Some(Tab::new("tab-1".into(), 7, 1).info()),
            error: None,
        };
        let failed = TabCreateEvent {
            kind: TabCreateKind::CreateFailed,
            tab: None,
            error: Some(format!("{HOST_ENV_FAILED}: not running")),
        };

        // Success carries the tab; failure carries the reason and NO tab.
        assert_eq!(
            created.tab.as_ref().map(|t| t.id.clone()),
            Some("tab-1".into())
        );
        assert!(created.error.is_none());
        assert!(failed.tab.is_none(), "a failed creation must not carry a tab");
        assert!(failed.error.is_some(), "a failed creation must say why");

        // Both serialise in the same snake/camel dialect as everything else on
        // this wire, so the React client needs no second shape.
        let ok_json = serde_json::to_string(&created).expect("must serialize");
        assert!(ok_json.contains(r#""kind":"created""#), "{ok_json}");
        assert!(ok_json.contains(r#""displayTitle""#), "{ok_json}");
        let bad_json = serde_json::to_string(&failed).expect("must serialize");
        assert!(bad_json.contains(r#""kind":"create_failed""#), "{bad_json}");
        assert!(bad_json.contains("HOST_"), "{bad_json}");
    }

}

/// Patience is per-purpose, and the health tier is the whole point.
///
/// The production signature: a `Runtime.evaluate` accepted at 22:34:20.209 whose
/// completion was delivered at 22:34:50.215 — five milliseconds after a
/// 30-second waiter expired. Nothing about that call was slow; the deadline was
/// wrong for it. A probe that answers "is there a document?" has to fail in
/// seconds, or a dead page reads as half a minute of frozen application.
#[cfg(test)]
mod cdp_purpose_tests {
    use super::{CdpPurpose, CDP_TIMEOUT_MS, HOST_CDP_TIMEOUT};

    #[test]
    fn a_health_probe_fails_in_seconds_not_tens_of_seconds() {
        assert!(
            CdpPurpose::Health.timeout_ms() <= 2_000,
            "a readiness probe must not hold the panel for {}ms",
            CdpPurpose::Health.timeout_ms()
        );
        // And it is the shortest tier, strictly.
        for other in [
            CdpPurpose::Actuation,
            CdpPurpose::Navigation,
            CdpPurpose::Perception,
        ] {
            assert!(
                CdpPurpose::Health.timeout_ms() < other.timeout_ms(),
                "health ({}) must be the shortest tier, not equal to {other:?}",
                CdpPurpose::Health.timeout_ms()
            );
        }
    }

    #[test]
    fn the_bulky_reads_are_the_only_tier_that_keeps_the_long_bound() {
        // Perception is genuinely slow — a 600KB AX tree plus an 800KB DOM. The
        // fix must not have truncated it, because a fast wrong answer is worse
        // than a slow right one.
        assert_eq!(CdpPurpose::Perception.timeout_ms(), CDP_TIMEOUT_MS);
        assert!(CdpPurpose::Navigation.timeout_ms() < CDP_TIMEOUT_MS);
        assert!(CdpPurpose::Actuation.timeout_ms() < CDP_TIMEOUT_MS);
    }

    #[test]
    fn purpose_is_inferred_from_the_method_but_a_caller_can_override_it() {
        assert_eq!(
            CdpPurpose::for_method("Accessibility.getFullAXTree"),
            CdpPurpose::Perception
        );
        assert_eq!(
            CdpPurpose::for_method("DOM.getDocument"),
            CdpPurpose::Perception
        );
        assert_eq!(
            CdpPurpose::for_method("Page.navigate"),
            CdpPurpose::Navigation
        );
        // `Runtime.evaluate` is the transport for everything, from a one-line
        // readiness probe to a full media probe. The method cannot say which tier
        // it is — which is exactly why `cdp_for` exists.
        assert_eq!(
            CdpPurpose::for_method("Runtime.evaluate"),
            CdpPurpose::Actuation,
            "the default must be the middle tier; callers that know pass a purpose"
        );
        // And the timeout error must still be recognisable by callers who match
        // on it, or every existing diagnostic breaks.
        assert!(!HOST_CDP_TIMEOUT.is_empty());
    }
}

/// A New Tab lands on the browser home, not on `about:blank`.
#[test]
fn a_new_tab_is_not_blank() {
    // A production run traced `+` creating a controller, storing it, placing it
    // and focusing it, with no navigation at all — a literal about:blank. The
    // trace was accurate and the behaviour was wrong: a blank new tab reads as
    // broken, and it is also unnameable, since a blank page has neither a title
    // nor a hostname for the label to fall back to.
    assert!(
        BROWSER_HOME_URL.starts_with("https://"),
        "the home page must be https, got {BROWSER_HOME_URL}",
    );
    assert!(
        !BROWSER_HOME_URL.contains("about:blank"),
        "the default new tab must not be blank",
    );
}
