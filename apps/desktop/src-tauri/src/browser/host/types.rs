use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;
use crate::browser::region::{CssRect, PhysicalRect, RegionPlan};
use crate::browser::events::DownloadState;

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
pub const UI_DISPATCH_TIMEOUT_MS: u64 = 15_000;
/// First-run WebView2 initialization on a cold profile is genuinely slow, and
/// this is the one wait that is allowed to be generous.
pub const HOST_CREATE_TIMEOUT_MS: u64 = 60_000;
/// One CDP round-trip. Generous, because the gates allowed 15s against a local
/// fixture and a real site behind a slow connection is worse.
pub const CDP_TIMEOUT_MS: u64 = 30_000;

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
pub const PERCEIVE_COALESCE_WAIT: Duration = Duration::from_millis(2_000);

/// Window class of the browser child. Registered once per process.
///
/// `WS_CHILD` (applied at creation) is the whole point: it makes the browser a
/// participant in the Octavius client area instead of an application in its own
/// right, which is what removes the second taskbar entry.
pub const CHILD_CLASS: &str = "OctaviusBrowserChild";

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
pub const NEW_TAB_LABEL: &str = "New Tab";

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
    pub state: DownloadState,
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

pub const HOST_TAB_NOT_FOUND: &str = "BROWSER_HOST_TAB_NOT_FOUND";
