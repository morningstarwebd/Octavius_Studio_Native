use super::ui_thread::*;
use super::shared_core::*;
use super::win32::*;
use super::lifecycle::*;
use super::placement_cdp::*;
use super::events_sync::*;
use super::*;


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
pub(crate) enum CreationState {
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
pub(crate) enum LateDecision {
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
pub(crate) fn decide_late_arrival(record_timed_out_or_gone: bool, epoch_current: bool, env_present: bool) -> LateDecision {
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
pub(crate) fn controller_timeout_message(tab_id: &str) -> String {
    format!(
        "{HOST_CDP_TIMEOUT}: WebView2 controller creation for {tab_id} is still in flight \
         after 60000ms — not failed. A late controller is adopted automatically; retry \
         browser_open once rather than looping it."
    )
}

