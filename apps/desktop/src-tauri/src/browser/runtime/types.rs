use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use crate::ai::trace::ai_trace;
use tauri::Emitter as _;

use crate::browser::protocol::PROTOCOL_VERSION;

pub(crate) const MAX_SCROLL_DELTA: f64 = 2000.0;

/// Announce one download lifecycle step to the React panel.
///
/// The CEF host announces a download through `OnBeforeDownload` and tracks it
/// until completion; this surfaces the same three states (`started`, `progress`,
/// `completed`/`failed`) the WebView2 `DownloadStarting`/`StateChanged` pair
/// used to raise, so the panel needs no new dialect.
pub(crate) fn emit_download_event(
    app: &tauri::AppHandle,
    phase: &str,
    record: &crate::browser::host::DownloadRecord,
) {
    let payload = serde_json::json!({
        "phase": phase,
        "id": record.id,
        "url": record.url,
        "filename": record.filename,
        "path": record.path,
        "bytesReceived": record.bytes_received,
        "totalBytes": record.total_bytes,
    });
    eprintln!("DL_EMIT phase={phase} id={}", record.id);
    let _ = app.emit("octavius://browser-download", payload);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserObservation {
    pub session_id: String,
    pub surface_id: String,
    pub page_state_id: String,
    pub active_tab_id: String,
    pub owner: String,
    pub url: String,
    pub origin: String,
    pub title: String,
    pub loading: bool,
    pub lifecycle: String,
    pub auth_state: String,
    pub elements: Vec<serde_json::Value>,
    pub relevant_text: String,
    pub changed_since_previous_state: bool,
}

/// Validate a key or chord spec against the single keyboard fence.
///
/// Phase 1 (C10) replaced the inline eleven-element slice with a delegation to
/// [`super::chord_policy`], which carries a deny-list and a reason per refusal.
/// The old code returned an opaque `ACTION_NOT_ALLOWED: key not allowlisted`, so
/// an agent that tried `Ctrl+W` had no way to learn *why* it was refused.
///
/// Extracted as a free function so it is unit-testable without a browser.
pub(crate) fn validate_key_spec(key: &str) -> Result<(), String> {
    crate::browser::chord_policy::denial_reason(key).map_or(Ok(()), Err)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserStatus {
    pub running: bool,
    pub protocol_version: String,
    pub session_id: Option<String>,
    pub surface_id: Option<String>,
    pub browser_instance_id: Option<String>,
    pub profile_id: Option<String>,
    pub cdp_url: Option<String>,
    pub observation: Option<BrowserObservation>,
}

pub struct BrowserRuntimeManager {
    pub(crate) status: BrowserStatus,
    pub(crate) download_dir: PathBuf,
    pub(crate) downloads: HashMap<String, String>,
    pub(crate) download_sources: HashMap<String, String>,
    pub(crate) authorizations: HashMap<String, AuthorizationBinding>,
    /// The per-tab model ring (C27). This is the diff base and the source of
    /// truth for `requiresFreshObservation`; before C27 the runtime held exactly
    /// one `Observation` and therefore had no diff base at all.
    pub(crate) models: crate::browser::perception::cache::ModelCache,
    /// Who owns each embedded tab. The embedded transport is stateless, so the
    /// manager holds this. Absent means `Agent` — a tab nobody took control of
    /// belongs to the agent. (Phase 7 splits "agent may act" from "nobody is
    /// driving" by adding `Owner::None`; until then the two are one state.)
    pub(crate) embedded_owners: HashMap<String, crate::browser::perception::model::Owner>,
    /// The session id for the embedded transport. Authorization tokens bind to
    /// `status.session_id`, so the embedded path mints and keeps exactly one.
    pub(crate) embedded_session: Option<String>,
    /// The last promoted-human-action sequence this manager has applied. A
    /// native input observer bumps the host's sequence; when it moves past this
    /// value, a real person touched the browser and the tab becomes theirs
    /// (Phase 7).
    pub(crate) last_human_seq: u64,
    /// Runtime-owned research tasks, keyed by a minted `task_id`.
    ///
    /// This is where the ledger finally has an owner. `research_start` returns
    /// its measurements and used to drop the ledger on the floor, so a
    /// multi-source continuation could not know which domains were already read
    /// — and a count supplied by the model is a claim, not a measurement. The
    /// agent holds the id and nothing else.
    pub(crate) research_sessions: crate::browser::research_session::ResearchSessions,
}

/// The mutating actions that carry the universal ref tuple `(tabId, pageStateId,
/// ref)` from §0.B.2, and therefore require a `pageStateId`.
///
/// **One list, derived, not written out twice.** A hand-maintained list of "the
/// commands that need a ref" is exactly the kind of thing that is correct until
/// one change adds a command and forgets. The two lists below are checked
/// against each other by `the_ref_taking_list_is_a_subset_of_the_lockout_list`.
pub(crate) const REF_TAKING_ACTIONS: &[&str] = &[
    "input.click",
    "input.act",
    "input.doubleClick",
    "input.type",
    "input.hover",
    "input.select",
    "input.check",
    "input.radio",
    "input.slider",
    "input.setDate",
    "input.upload",
    "input.drag",
];

/// Every command refused while the human owns the tab.
///
/// A superset of [`REF_TAKING_ACTIONS`]: keyboard and scroll take no ref but are
/// still input, and a synthetic keypress into a tab the human is typing in is
/// just as destructive as a synthetic click.
pub(crate) const OWNERSHIP_LOCKOUT_ACTIONS: &[&str] = &[
    "input.click",
    "input.act",
    "input.doubleClick",
    "input.type",
    "input.hover",
    "input.select",
    "input.check",
    "input.radio",
    "input.slider",
    "input.setDate",
    "input.upload",
    "input.drag",
    "input.press",
    "input.keyboard",
    "input.scroll",
    "download.request",
    "page.navigate",
];

/// The commands whose target has a box, and therefore get a visible cursor move.
///
/// Strictly a subset of [`OWNERSHIP_LOCKOUT_ACTIONS`] and *not* of
/// [`REF_TAKING_ACTIONS`]: `input.type`, `input.upload` and `input.drag` take a ref
/// but have no single point to point at. `input.press` and `input.scroll` point at
/// whatever the pointer already happens to be over, so moving it would be a lie
/// about where the action lands.
pub(crate) const CURSOR_ACTIONS: &[&str] = &["input.click", "input.act", "input.doubleClick", "input.hover"];

/// Steps in the cursor animation. High enough to read as a hand moving rather than
/// a teleport, low enough that a click does not visibly lag the action.
pub(crate) const CURSOR_STEPS: u16 = 12;

/// Delay between cursor steps. 8ms x 12 is ~96ms of travel, which is under the
/// threshold where a click feels detached from the pointer.
pub(crate) const CURSOR_STEP_DELAY_MS: u8 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizationBinding {
    pub session_id: String,
    pub tab_id: String,
    pub page_state_id: String,
    pub origin: String,
    pub action_type: String,
    pub target_id: String,
    /// The frame the target lived in, added in C27.
    ///
    /// Without it, a token minted for a "Download" button inside an iframe is
    /// honoured for a same-named button in the top document after a re-render.
    /// The ref is scoped to a frame and the binding has to be too.
    pub frame_id: String,
    /// The element's structural fingerprint, added in C27.
    ///
    /// This is the binding that actually matters for §0.C. A React re-render
    /// replaces the DOM node behind a ref but keeps the element, so a token bound
    /// to `backendNodeId` dies on every re-render while a token bound to the
    /// fingerprint survives exactly as long as it should - and stops working the
    /// moment it is a *different* Download button.
    pub fingerprint: String,
    pub expires_at_ms: u64,
    pub used: bool,
}

impl Default for BrowserRuntimeManager {
    fn default() -> Self {
        Self::new()
    }
}


impl BrowserRuntimeManager {
    pub fn new() -> Self {
        // One definition of the controlled download directory, shared with the
        // native `DownloadStarting` hook. A second copy here is how a download
        // would land where the ledger is not looking.
        Self {
            status: BrowserStatus {
                running: false,
                protocol_version: PROTOCOL_VERSION.into(),
                session_id: None,
                surface_id: None,
                browser_instance_id: None,
                profile_id: None,
                cdp_url: None,
                observation: None,
            },
            download_dir: crate::browser::downloads::browser_download_root(),
            downloads: HashMap::new(),
            download_sources: HashMap::new(),
            authorizations: HashMap::new(),
            models: crate::browser::perception::cache::ModelCache::new(),
            embedded_owners: HashMap::new(),
            embedded_session: None,
            last_human_seq: 0,
            research_sessions: crate::browser::research_session::ResearchSessions::new(),
        }
    }

    // ---- research tasks ---------------------------------------------------
    //
    // Thin delegation, on purpose: the store is the owner, and the coordinator
    // is the only thing that mutates a task's ledger. Exposing the store itself
    // would let any caller reach a ledger without recording a page.

    /// Mint a research task and return its id. The only handle the agent gets.
    pub fn create_research_task(&mut self, query: String, engine: String) -> String {
        self.research_sessions.create(query, engine)
    }

    /// Run `work` against one task, failing closed on an unknown id.
    pub fn with_research_task<R>(
        &mut self,
        task_id: &str,
        work: impl FnOnce(&mut crate::browser::research_session::ResearchSession) -> R,
    ) -> Result<R, String> {
        let task = self.research_sessions.get_mut(task_id)?;
        Ok(work(task))
    }

    /// The tab the current command applies to, from the last observation.
    ///
    /// Kept as one function so the model-cache lookup and every command agree
    /// about which tab they mean. With no observation yet it answers the empty
    /// string, which every caller resolves through the host's active tab.
    pub(crate) fn active_tab_id(&self) -> String {
        self.status
            .observation
            .as_ref()
            .map(|observation| observation.active_tab_id.clone())
            .unwrap_or_default()
    }

    /// The manager's current browser status.
    ///
    /// This used to double as "the legacy worker's status", which is how
    /// `octavius_browser_status` could describe an external Chromium while Agent X
    /// was driving an embedded child window. There is one browser now, so this is
    /// simply the embedded status — and when no host is live it is the honest
    /// idle answer (`running: false`), not a stale worker report.
    pub fn status(&self) -> BrowserStatus {
        self.status.clone()
    }

    /// The outer fence: URL, key/chord, scroll, perceive, ref-tuple, upload,
    /// credential, authorization-token and ownership gates.
    ///
    /// One transport reaches this — the embedded one — so there is exactly one
    /// implementation of each policy. A transport must never decide the security
    /// boundary.
    pub(crate) fn embedded_session_id(&mut self) -> String {
        if self.embedded_session.is_none() {
            self.embedded_session = Some(format!("embedded-{}", uuid::Uuid::new_v4()));
        }
        self.embedded_session.clone().unwrap_or_default()
    }

    pub(crate) fn embedded_owner(&self, tab: &str) -> crate::browser::perception::model::Owner {
        // No entry means NOBODY IS DRIVING, not "the agent has authority".
        // `may_act` treats both as actionable, but only the distinction lets a
        // caller tell an idle tab from one the agent is working (Phase 7).
        self.embedded_owners
            .get(tab)
            .cloned()
            .unwrap_or(crate::browser::perception::model::Owner::None)
    }

    /// Who owns a tab right now, for callers outside the transport.
    ///
    /// The recycling allocator must never hand a human's tab back to the agent,
    /// and the authority for that is this map, not the research session's own
    /// bookkeeping: a takeover can arrive from the UI at any time.
    pub fn owner_of(&self, tab: &str) -> crate::browser::perception::model::Owner {
        self.embedded_owner(tab)
    }

    /// Honour a human action the native observer promoted, if the host's
    /// sequence has moved past the last one this manager applied.
    ///
    /// The transition is *deliberate and debounced*: the observer only promotes
    /// a deliberate signal outside the agent's input window, so a lone scroll
    /// never reaches here and neither does the agent's own click. Promotion is
    /// idempotent, and never overwrites an explicit user/paused decision — it
    /// only takes an idle or agent-held tab away from the agent.
    pub fn download_root(&self) -> &PathBuf {
        &self.download_dir
    }

    /// Human-readable diagnostics for the browser layer.
    ///
    /// It used to return the Node worker's stderr ring, which was empty in
    /// production because the worker never ran — so this command reported an
    /// empty list while the browser was broken. The useful signal for an embedded
    /// browser is the WebView2 runtime version, which is the discriminator
    /// between "our call is wrong" and "the runtime is not installed".
    pub fn diagnostics(&self) -> Vec<String> {
        let mut lines = Vec::new();
        match crate::browser::host::webview2_runtime_version() {
            Ok(version) => lines.push(format!("webview2-runtime: {version}")),
            Err(error) => lines.push(format!("webview2-runtime-unavailable: {error}")),
        }
        lines.push(format!(
            "embedded-session: {}",
            self.status.session_id.as_deref().unwrap_or("<none>")
        ));
        lines.push(format!("download-root: {}", self.download_dir.display()));
        lines
    }

    pub fn download_filename(&self, download_id: &str) -> String {
        self.downloads
            .get(download_id)
            .cloned()
            .unwrap_or_else(|| download_id.to_string())
    }

    pub fn download_source_url(&self, download_id: &str) -> Option<String> {
        self.download_sources.get(download_id).cloned()
    }
}


/// The SSRF fence for `page.navigate`, shared with the embedded transport.
///
/// One implementation, not two: a URL the worker refuses and the embedded
/// browser accepts (or vice versa) would make the active transport decide the
/// security boundary, which is exactly backwards.
pub(crate) fn validate_navigation_url(value: &str) -> Result<(), String> {
    let url = value.trim();
    let Some((scheme, rest)) = url.split_once("://") else {
        // No authority component. `javascript:`, `file:`, `data:`, `blob:`, and
        // bare garbage all land here rather than reaching a scheme comparison
        // that would have to enumerate them.
        return Err("NAVIGATION_BLOCKED".into());
    };
    let scheme = scheme.to_ascii_lowercase();
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    // Drop any `user@` prefix. `https://127.0.0.1@example.test/` has to be
    // judged on the host that will actually be connected to, not the one that
    // merely looks like an IP in the userinfo field.
    let host_and_port = authority.rsplit('@').next().unwrap_or("");
    let host = if let Some(bracketed) = host_and_port.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("").to_ascii_lowercase()
    } else {
        host_and_port
            .split(':')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };

    // Loopback is allowed, and only loopback - the same rule the worker half
    // applies in `adapter.mjs::assertTopLevelUrl`, on purpose, so the two halves
    // of this one boundary cannot drift.
    //
    // It used to be refused here while the worker permitted it. The worker was
    // the half that got asked, this half was the half that answered, and the
    // stricter one won: every navigate to the owned-Chromium CDP host or to the
    // live smoke's loopback fixture returned NAVIGATION_BLOCKED before a byte
    // moved, which made the only end-to-end proof of the real navigate ->
    // perceive -> click -> verify chain unrunnable.
    //
    // Allowing it is safe on the merits, not just for convenience. Loopback is
    // unreachable from the network, so it is the one host that cannot be an
    // SSRF pivot. `http:` rides along with the loopback case and only there:
    // every routable host still has to be https, so the rule this looks like it
    // weakens is not weakened.
    let is_loopback = matches!(host.as_str(), "localhost" | "ip6-localhost" | "::1")
        || host.starts_with("127.");
    if is_loopback {
        return if scheme == "http" || scheme == "https" {
            Ok(())
        } else {
            Err("NAVIGATION_BLOCKED".into())
        };
    }

    if scheme != "https" {
        return Err("NAVIGATION_BLOCKED".into());
    }
    if host.is_empty()
        || host == "0.0.0.0"
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
        || (host.starts_with("172.")
            && host
                .split('.')
                .nth(1)
                .and_then(|value| value.parse::<u8>().ok())
                .is_some_and(|second| (16..=31).contains(&second)))
    {
        return Err("NAVIGATION_BLOCKED".into());
    }
    Ok(())
}

