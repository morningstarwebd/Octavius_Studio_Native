use super::ui_thread::*;
use super::tab::*;
use super::win32::*;
use super::lifecycle::*;
use super::placement_cdp::*;
use super::events_sync::*;
use super::*;

/// The live browser. Plain data: every operation is a free function taking
/// `&Arc<Shared>` so it can hand an `Arc` of itself to a `'static`
/// `with_webview` closure, which is the only thread allowed to touch
/// WebView2. The COM objects themselves are in [`UiState`], never here.
pub struct Shared {

    /// Whether the UI thread holds an environment. A mirror, set only by
    /// the UI thread that owns the truth — it lets `create_tab` fail fast
    /// without a dispatch when nothing was ever created.
    pub(crate) env_ready: Mutex<bool>,
    pub(crate) tabs: Mutex<Vec<Tab>>,
    /// Index into `tabs` of the visible tab. `None` means "no tabs".
    pub(crate) active: Mutex<Option<usize>>,
    /// Tab id counter. Tab ids (`tab-1`, `tab-2`, …) are never reused, so a
    /// ref minted against a closed tab can never accidentally address its
    /// replacement.
    pub(crate) next_tab: Mutex<u64>,
    /// The region React reported, in device pixels. Applied to whichever tab
    /// is active; a hidden tab keeps no geometry of its own because it has
    /// no visible window to be wrong about.
    pub(crate) bounds: Mutex<PhysicalRect>,
    pub(crate) visible: Mutex<bool>,
    pub(crate) profile: Mutex<Option<PathBuf>>,
    /// Serializes `ensure` and tab creation, so two callers racing cannot
    /// create two first tabs or two environments.
    pub(crate) gate: Mutex<()>,
    /// In-flight controller creations by tab id. The completion callback
    /// removes its entry when it resolves; a timeout marks it `TimedOut`
    /// instead of deleting it, so a late callback reconciles rather than
    /// orphans. `destroy` clears it.
    pub(crate) creations: Mutex<HashMap<String, CreationState>>,
    /// The Tauri app that owns the always-on browser event subscribers.
    /// Stored exactly once per ensure/create so native lifecycle callbacks
    /// can publish on the same `octavius://browser-event` stream as every
    /// command result.
    pub(crate) app_handle: Mutex<Option<tauri::AppHandle>>,
    /// Bumped by `destroy`. A creation records the epoch at dispatch; a
    /// callback that arrives under a newer epoch finds a world where its
    /// environment was released, so its controller is torn down, never
    /// stored.
    pub(crate) epoch: Mutex<u64>,
    /// The native download registry: every download WebView2 has announced,
    /// newest last. Filled by the `DownloadStarting`/`StateChanged`
    /// subscriptions, read by `download.request` and the panel.
    pub(crate) downloads: Mutex<Vec<DownloadRecord>>,
    /// Tabs waiting for the human because a sensitive permission prompt is
    /// open on them. Distinct from ownership: the agent still owns the tab,
    /// but it cannot proceed until the person answers.
    pub(crate) attention: Mutex<HashMap<String, AttentionKind>>,
    /// Human-vs-agent input attribution (Phase 7). Fed by the native input
    /// observer on each child window; read by the runtime's ownership
    /// transition.
    pub(crate) interaction: Mutex<InteractionMonitor>,
    /// Bumped once per promoted human action. The runtime compares it to its
    /// last-seen value to notice a takeover it has not applied yet.
    pub(crate) human_seq: std::sync::atomic::AtomicU64,
    /// Fair, priority-ordered CDP admission, one queue per tab.
    ///
    /// Every CDP call lands on ONE WebView2 UI thread, and that thread is
    /// also the process's message pump. With a plain FIFO, a run of
    /// perceptions (~600KB AX tree + ~800KB DOM each) could sit ahead of the
    /// click or Stop that the user was waiting on for the full dispatch
    /// timeout — which is precisely the observed freeze. Ordering by
    /// priority costs nothing and removes that failure mode entirely.
    pub(crate) queues: TabQueues,
    /// Set by Stop, polled by long-running work between steps.
    ///
    /// Deliberately independent of every lock in this struct: Stop must
    /// return while a CDP request is mid-dispatch, not after it.
    pub(crate) cancel: Cancellation,
    /// The single in-flight full perception per tab.
    ///
    /// A full perceive is the most expensive thing the browser does (a
    /// ~600KB accessibility tree plus an ~800KB DOM snapshot), and the
    /// coordinator's readiness poll plus the agent's own observes would
    /// otherwise run several against one page at once. Late arrivals wait
    /// for the current collection instead of starting their own.
    pub(crate) perceiving: PerceiveSlots,
    /// Browser-view sequence for [`HostSessionInfo::view_seq`]. Bumped on
    /// every structural mutation so React can order snapshots and drop
    /// stale ones. Lock-free on purpose: reading it must never wait on
    /// the UI thread or a tab lock.
    pub(crate) view_seq: std::sync::atomic::AtomicU64,
/// Session generation for [`HostSessionInfo::session_generation`].
/// Bumped on dead→live transitions and on destroy.
pub(crate) session_generation: std::sync::atomic::AtomicU64,
    /// First-open lifecycle stage. Advanced only; never regressed except by
    /// destroy and by a new generation. See [`advance_readiness`] for why
    /// each stage exists and what failing in it means.
    pub(crate) readiness: Mutex<BrowserReadiness>,
    /// Next creation ordinal for [`TabInfo::created_seq`]. Monotonic across
    /// the process, deliberately NOT reset on destroy: a browser restarted
    /// underneath the panel must not hand out an ordinal the panel has already
    /// seen, or two different tabs would claim the same creation order.
    pub(crate) tab_seq: std::sync::atomic::AtomicU64,
    /// Monotonic download id counter. Ids are minted on the UI thread when
    /// `DownloadStarting` fires and never reused, so a completion cannot be
    /// attributed to a later download.
    pub(crate) download_seq: std::sync::atomic::AtomicU64,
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
pub(crate) fn note_view(host: &Arc<Shared>) {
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
pub(crate) fn note_session(host: &Arc<Shared>) {
    host.session_generation
        .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}

/// Record one readiness stage. Bumps the view sequence exactly when the
/// stage actually moved, so React cannot miss a transition and is never
/// woken for a non-transition.
pub(crate) fn note_readiness(host: &Arc<Shared>, event: ReadinessEvent) {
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
pub(crate) fn queue_for(host: &Arc<Shared>, tab: Option<&str>) -> Arc<FairQueue> {
    let name = tab
        .map(str::to_string)
        .or_else(|| active_tab_id(host))
        .unwrap_or_default();
    host.queues.for_tab(&name)
}

/// Hold the tab's single perception slot for one collection.
pub(crate) fn acquire_perceive(host: &Arc<Shared>, tab: Option<&str>) -> PerceiveSlotGuard {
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
pub(crate) fn tab_index(host: &Arc<Shared>, tab: Option<&str>) -> Result<usize, String> {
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

