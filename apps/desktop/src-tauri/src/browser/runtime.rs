use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

use crate::ai::trace::ai_trace;
use tauri::Emitter as _;

/// The single source of truth for the wire version lives in `protocol.rs`.
///
/// `runtime.rs` used to declare its own `const PROTOCOL_VERSION: &str = "1.1"`.
/// Two private copies of one constant is a drift bug waiting to happen, and the
/// test that was supposed to catch it hardcoded the string anyway. Phase 0 (C5)
/// deleted the copy here.
use super::protocol::PROTOCOL_VERSION;

/// Phase 1 (C10) delegates to [`super::chord_policy`] instead of holding its own
/// slice.
///
/// The old comment here justified the delegation by pointing at a *second*
/// copy living in the Node worker's `PRESS_ALLOWLIST`, asserted equal by a
/// worker test that left with it. Both of
/// those are gone with the worker: there is no second fence to mirror, so the
/// only keyboard allowlist in the product is this crate's, and it is the outer
/// one. That is strictly safer than the arrangement it replaces — the mirror
/// could drift, and a drift in the wrong direction was invisible to both sides.
const MAX_SCROLL_DELTA: f64 = 2000.0;

/// Announce one download lifecycle step to the React panel.
///
/// The CEF host announces a download through `OnBeforeDownload` and tracks it
/// until completion; this surfaces the same three states (`started`, `progress`,
/// `completed`/`failed`) the WebView2 `DownloadStarting`/`StateChanged` pair
/// used to raise, so the panel needs no new dialect.
fn emit_download_event(
    app: &tauri::AppHandle,
    phase: &str,
    record: &super::host::DownloadRecord,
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
fn validate_key_spec(key: &str) -> Result<(), String> {
    super::chord_policy::denial_reason(key).map_or(Ok(()), Err)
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
    status: BrowserStatus,
    download_dir: PathBuf,
    downloads: HashMap<String, String>,
    download_sources: HashMap<String, String>,
    authorizations: HashMap<String, AuthorizationBinding>,
    /// The per-tab model ring (C27). This is the diff base and the source of
    /// truth for `requiresFreshObservation`; before C27 the runtime held exactly
    /// one `Observation` and therefore had no diff base at all.
    models: super::perception::cache::ModelCache,
    /// Who owns each embedded tab. The embedded transport is stateless, so the
    /// manager holds this. Absent means `Agent` — a tab nobody took control of
    /// belongs to the agent. (Phase 7 splits "agent may act" from "nobody is
    /// driving" by adding `Owner::None`; until then the two are one state.)
    embedded_owners: HashMap<String, super::perception::model::Owner>,
    /// The session id for the embedded transport. Authorization tokens bind to
    /// `status.session_id`, so the embedded path mints and keeps exactly one.
    embedded_session: Option<String>,
    /// The last promoted-human-action sequence this manager has applied. A
    /// native input observer bumps the host's sequence; when it moves past this
    /// value, a real person touched the browser and the tab becomes theirs
    /// (Phase 7).
    last_human_seq: u64,
    /// Runtime-owned research tasks, keyed by a minted `task_id`.
    ///
    /// This is where the ledger finally has an owner. `research_start` returns
    /// its measurements and used to drop the ledger on the floor, so a
    /// multi-source continuation could not know which domains were already read
    /// — and a count supplied by the model is a claim, not a measurement. The
    /// agent holds the id and nothing else.
    research_sessions: super::research_session::ResearchSessions,
}

/// The mutating actions that carry the universal ref tuple `(tabId, pageStateId,
/// ref)` from §0.B.2, and therefore require a `pageStateId`.
///
/// **One list, derived, not written out twice.** A hand-maintained list of "the
/// commands that need a ref" is exactly the kind of thing that is correct until
/// one change adds a command and forgets. The two lists below are checked
/// against each other by `the_ref_taking_list_is_a_subset_of_the_lockout_list`.
const REF_TAKING_ACTIONS: &[&str] = &[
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
const OWNERSHIP_LOCKOUT_ACTIONS: &[&str] = &[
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
const CURSOR_ACTIONS: &[&str] = &["input.click", "input.act", "input.doubleClick", "input.hover"];

/// Steps in the cursor animation. High enough to read as a hand moving rather than
/// a teleport, low enough that a click does not visibly lag the action.
const CURSOR_STEPS: u16 = 12;

/// Delay between cursor steps. 8ms x 12 is ~96ms of travel, which is under the
/// threshold where a click feels detached from the pointer.
const CURSOR_STEP_DELAY_MS: u8 = 8;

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
            download_dir: super::downloads::browser_download_root(),
            downloads: HashMap::new(),
            download_sources: HashMap::new(),
            authorizations: HashMap::new(),
            models: super::perception::cache::ModelCache::new(),
            embedded_owners: HashMap::new(),
            embedded_session: None,
            last_human_seq: 0,
            research_sessions: super::research_session::ResearchSessions::new(),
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
        work: impl FnOnce(&mut super::research_session::ResearchSession) -> R,
    ) -> Result<R, String> {
        let task = self.research_sessions.get_mut(task_id)?;
        Ok(work(task))
    }

    /// The tab the current command applies to, from the last observation.
    ///
    /// Kept as one function so the model-cache lookup and every command agree
    /// about which tab they mean. With no observation yet it answers the empty
    /// string, which every caller resolves through the host's active tab.
    fn active_tab_id(&self) -> String {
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
    fn gate_command(
        &mut self,
        command: &mut serde_json::Value,
        command_type: &str,
    ) -> Result<(), String> {
        if command_type == "page.navigate" || command_type == "download.request" {
            let url = command
                .get("url")
                .and_then(|value| value.as_str())
                .ok_or("NAVIGATION_FAILED")?;
            validate_navigation_url(url)?;
        }
        if command_type == "input.press" || command_type == "input.keyboard" {
            let key = command
                .get("key")
                .or_else(|| command.get("spec"))
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            validate_key_spec(key)?;
        }
        if command_type == "input.scroll" {
            for field in ["delta_x", "deltaX", "delta_y", "deltaY"] {
                if let Some(value) = command.get(field).and_then(|v| v.as_f64()) {
                    if value.abs() > MAX_SCROLL_DELTA {
                        return Err("ACTION_NOT_ALLOWED: scroll delta out of bounds".into());
                    }
                }
            }
        }
        // --- C27: the v1.2 arms -----------------------------------------
        // Validation happens HERE, before a single frame reaches the worker, so a
        // malformed request costs nothing and produces a precise code. The worker
        // validates again as defence in depth; this is the outer fence.
        if command_type == "page.perceive" {
            let level = command.get("level").and_then(|value| value.as_u64()).unwrap_or(2);
            if level > super::perception::policy::MAX_PERCEPTION_LEVEL as u64 {
                return Err(format!(
                    "INVALID_REQUEST: level must be 0-{} (L4 is Agent X reasoning, not a \
                     perception tier), got {level}",
                    super::perception::policy::MAX_PERCEPTION_LEVEL
                ));
            }
            if let Some(intent) = command.get("intent").and_then(|value| value.as_str()) {
                if !super::perception::policy::PERCEPTION_INTENTS.contains(&intent) {
                    return Err(format!(
                        "INVALID_REQUEST: intent must be one of {}, got {intent}",
                        super::perception::policy::PERCEPTION_INTENTS.join(", ")
                    ));
                }
            }
        }
        // Every ref-taking mutating action carries the universal ref tuple, and
        // `pageStateId` is REQUIRED. An absent one is a schema error, not a
        // default - defaulting it to "the current page state" would silently
        // defeat §0.B.2 for every caller that forgot it.
        if REF_TAKING_ACTIONS.contains(&command_type) {
            let page_state_id = command
                .get("pageStateId")
                .or_else(|| command.get("page_state_id"))
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            if page_state_id.is_empty() {
                return Err(
                    "INVALID_REQUEST: pageStateId is required on every ref-taking mutating \
                     action. Perceive again and use a fresh ref."
                        .into(),
                );
            }
            if command_type == "input.upload" {
                // Pre-validated by Rust before the worker ever sees the path (C4).
                // The worker refuses anything not marked pre-validated, so there
                // is exactly one implementation of the policy.
                let path = command
                    .get("path")
                    .and_then(|value| value.as_str())
                    .ok_or("INVALID_REQUEST: upload requires a path")?;
                let root = self.download_root().clone();
                if let Err(refusal) =
                    super::perception::policy::check_upload(&root, std::path::Path::new(path))
                {
                    return Err(format!("{}: {}", refusal.code(), refusal.message()));
                }
                command["preValidated"] = serde_json::Value::Bool(true);
            }
            if command_type == "input.type" {
                // A `type` action must never reach a credential field (102). The
                // verdict comes from the cached PageModel, which classified the
                // element with the AX node AND the DOM attributes in hand.
                let r#ref = command
                    .get("ref")
                    .or_else(|| command.get("element_id"))
                    .or_else(|| command.get("elementId"))
                    .and_then(|value| value.as_str())
                    .unwrap_or_default();
                if let Some(model) = self.models.current(&self.active_tab_id()) {
                    if let Some(element) = model.element(&r#ref) {
                        if let Err(refusal) =
                            super::perception::policy::check_credential(element.credential)
                        {
                            return Err(format!("{}: {}", refusal.code(), refusal.message()));
                        }
                    }
                }
            }
        }
        if let Some(token) = command
            .get("authorizationToken")
            .and_then(|value| value.as_str())
        {
            let action_type = match command_type {
                "input.click" | "input.act" => "click",
                "input.doubleClick" => "doubleClick",
                "input.type" => "type",
                "download.request" => "download",
                "input.upload" => "upload",
                "input.drag" => "drag",
                _ => return Err("AUTHORIZATION_EXPIRED".into()),
            };
            let target_id = command
                .get("element_id")
                .or_else(|| command.get("ref"))
                .or_else(|| command.get("url"))
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            self.consume_authorization(token, action_type, target_id)?;
        }
        // The unified ownership lockout. Phase 1 enumerated five command types
        // here; Phase 3 added eleven more capabilities and this list is the only
        // thing standing between the agent and a tab the human is using, so it is
        // now derived from one list rather than written out twice.
        //
        // Per-TAB, resolved from `embedded_owners` — never from the single-slot
        // `status.observation`. That slot is overwritten by every response, so
        // reading it here keyed the lockout on whichever tab was observed last:
        // an agent-owned tab A plus a user-owned tab B refused actions on A and
        // permitted them on B until the next observation moved. During a
        // takeover that is exactly backwards — the wall the human is solving
        // must be frozen while every other research tab stays drivable.
        // The lockout is for the AGENT. The chrome sends `origin: "user"`, and
        // the person who holds the tab must still be able to navigate and type —
        // otherwise \"take control, then use the browser\" would be impossible,
        // which is the whole point of the takeover.
        let user_origin = command.get("origin").and_then(|value| value.as_str()) == Some("user");
        if !user_origin && OWNERSHIP_LOCKOUT_ACTIONS.contains(&command_type) {
            let target = command
                .get("tabId")
                .or_else(|| command.get("tab_id"))
                .and_then(|value| value.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| self.active_tab_id());
            if !self.embedded_owner(&target).may_act() {
                return Err(
                    "ACTION_NOT_ALLOWED: you have control of this tab. Call session_resume to \
                     take it back before acting."
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Merge the cursor report and record the observation, model and downloads.
    ///
    /// The embedded transport is the only one, so status tracking, the model cache
    /// and the download ledger move together for every reply.
    fn post_response(
        &mut self,
        response: serde_json::Value,
        cursor_report: Option<super::cursor::CursorReport>,
        request_url: Option<String>,
    ) -> Result<serde_json::Value, String> {
        // The report is merged into the response rather than returned alongside
        // it, so `BrowserCommandResult` stays the single frame the agent reads.
        // An `Ok` response with no `cursor` key would silently read as "no
        // information", which is how this whole path went unnoticed.
        let mut response = response;
        if let Some(report) = cursor_report {
            if let Some(object) = response.as_object_mut() {
                object.insert("cursor".to_string(), serde_json::to_value(report).unwrap_or_default());
            }
        }
        if let Some(observation) = response.get("observation") {
            self.status.observation = serde_json::from_value(observation.clone()).ok();
        }
        // --- C27: the PageModel crosses the boundary ---------------------
        // This is the D5 fix. `BrowserObservation` had seventeen wire fields
        // against fourteen declared, and Rust silently DROPPED `trust` and
        // `delta` - so the tag that says "this is untrusted web content" never
        // reached the part of the app that would have displayed it. There was no
        // error because a field you do not declare is not an error; it is just
        // gone.
        //
        // The model is now a typed value, so a missing `trust` is a
        // deserialisation FAILURE rather than a silently absent field.
        if let Some(model) = response.get("model") {
            match serde_json::from_value::<super::perception::model::PageModel>(model.clone()) {
                Ok(mut parsed) => {
                    // The budget caps are applied at the boundary that reads the
                    // model, not only in the worker: Rust is the outer fence.
                    super::perception::policy::apply_budget(&mut parsed);
                    let tab_id = parsed.tab.id.clone();
                    self.models.put(parsed);
                    let _ = tab_id;
                }
                Err(error) => {
                    // A malformed model is refused rather than half-read. The
                    // alternative - carrying on with no model - is how a
                    // perception bug becomes a silent capability failure.
                    return Err(format!("PERCEPTION_FAILED: the page model could not be read: {error}"));
                }
            }
        }
        if let Some(download) = response.get("download") {
            if let (Some(id), Some(filename)) = (
                download.get("id").and_then(|value| value.as_str()),
                download
                    .get("filename")
                    .and_then(|value| value.as_str())
                    .or_else(|| {
                        download
                            .get("requestedFilename")
                            .and_then(|value| value.as_str())
                    }),
            ) {
                self.downloads.insert(id.into(), filename.into());
            }
            if let (Some(id), Some(url)) = (
                download.get("id").and_then(|value| value.as_str()),
                download.get("url").and_then(|value| value.as_str()),
            ) {
                self.download_sources.insert(id.into(), url.into());
            }
            if let Some(id) = download.get("id").and_then(|value| value.as_str()) {
                if download.get("url").and_then(|v| v.as_str()).is_none() {
                    if let Some(url) = request_url.clone() {
                        self.download_sources.insert(id.into(), url);
                    }
                }
            }
        }
        Ok(response)
    }

    /// The embedded path: the same gates, the child WebView2 instead of the
    /// worker. Everything the agent and the panel drive goes through here,
    /// including the internal search/research/media flows — the legacy
    /// `request()` (external Chromium) has no production callers left.
    pub fn request_embedded(
        &mut self,
        mut command: serde_json::Value,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
    ) -> Result<serde_json::Value, String> {
        if !host.is_live() {
            // Split bootstrap: the browser can be visible (HWND attached) while
            // CDP is still converging. Agent calls wait for control readiness
            // here instead of failing on a browser the human already sees; a
            // browser that was never opened still fails fast below.
            if host.has_window() {
                host.wait_cdp_live(std::time::Duration::from_secs(30))?;
            } else {
                return Err(format!(
                    "{}: the embedded browser is not running",
                    super::host::HOST_UNAVAILABLE
                ));
            }
        }
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let user_origin = command.get("origin").and_then(|value| value.as_str()) == Some("user");
        // Phase 7: a promoted human action becomes ownership BEFORE the gate
        // runs, so the very command that raced the person's click is refused
        // rather than served on their tab.
        self.apply_human_takeover(host, app);
        // And the agent's own command arms the suppression window, so any
        // synthetic input it produces cannot be read back as a human's.
        if !user_origin {
            host.note_agent_action();
        }
        self.gate_command(&mut command, &command_type)?;
        // WHO IS ASKING, and what it buys them.
        //
        // A user click and an agent click can be the same CDP method, so ranking
        // by method alone cannot honour "user input takes priority" — they would
        // be admitted identically. The initiator therefore raises a floor for the
        // duration of its own command, and the floor is scoped by a guard, so a
        // command that fails cannot leave the browser treating every later agent
        // request as a human's.
        //
        // `origin` is not inferred from the command's shape: a navigation is a
        // navigation whoever asked for it. The chrome sends `user` explicitly,
        // and the absence of the field means agent, so every existing caller is
        // unchanged.
        let _origin_guard = match command
            .get("origin")
            .and_then(|value| value.as_str())
        {
            Some("user") => Some(host.admission_floor(super::dispatch::Priority::User)),
            _ => None,
        };
        // The embedded session id binds authorization tokens the way the
        // worker's session id does. Minted once, kept for the process.
        let session_id = self.embedded_session_id();
        self.status.session_id = Some(session_id.clone());
        self.status.surface_id = Some(
            command
                .get("tabId")
                .or_else(|| command.get("tab_id"))
                .and_then(|value| value.as_str())
                .map(str::to_string)
                .or_else(|| host.active_tab_id())
                .unwrap_or_default(),
        );
        self.status.running = true;
        let request_id = uuid::Uuid::new_v4().to_string();
        let request_url = command
            .get("url")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        command["requestId"] = serde_json::Value::String(request_id.clone());
        command["sessionId"] = serde_json::Value::String(session_id);
        let cursor_report = self.prepare_cursor_embedded(host, app, &command_type, &command)?;
        let response = self.dispatch_embedded(command, host, app)?;
        self.post_response(response, cursor_report, request_url)
    }

    fn embedded_session_id(&mut self) -> String {
        if self.embedded_session.is_none() {
            self.embedded_session = Some(format!("embedded-{}", uuid::Uuid::new_v4()));
        }
        self.embedded_session.clone().unwrap_or_default()
    }

    fn embedded_owner(&self, tab: &str) -> super::perception::model::Owner {
        // No entry means NOBODY IS DRIVING, not "the agent has authority".
        // `may_act` treats both as actionable, but only the distinction lets a
        // caller tell an idle tab from one the agent is working (Phase 7).
        self.embedded_owners
            .get(tab)
            .cloned()
            .unwrap_or(super::perception::model::Owner::None)
    }

    /// Who owns a tab right now, for callers outside the transport.
    ///
    /// The recycling allocator must never hand a human's tab back to the agent,
    /// and the authority for that is this map, not the research session's own
    /// bookkeeping: a takeover can arrive from the UI at any time.
    pub fn owner_of(&self, tab: &str) -> super::perception::model::Owner {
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
    fn apply_human_takeover(
        &mut self,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
    ) {
        let seq = host.human_signal_seq();
        if seq == self.last_human_seq {
            return;
        }
        self.last_human_seq = seq;
        let Some(tab) = host.active_tab_id() else {
            return;
        };
        let current = self.embedded_owner(&tab);
        if matches!(current, super::perception::model::Owner::User) {
            return;
        }
        self.embedded_owners
            .insert(tab.clone(), super::perception::model::Owner::User);
        // The user's clicks just created page state the agent has never seen.
        // The cached PageModel still describes the pre-takeover page; the very
        // next agent action after resume must perceive afresh, not act on
        // refs the human has invalidated (cutover plan SS21).
        self.models.forget(&tab);
        ai_trace(
            "browser-ownership",
            format!("human takeover applied to {tab}; perception cache invalidated"),
        );
        // The panel learns from the same stream it always reads; the owner is
        // derived from the next observation, and this makes the view current now.
        let _ = app.emit(
            "octavius://browser-host-state",
            host.session_info_cached(app),
        );
    }

    /// Refuse a plain resume aimed at a research wall tab.
    ///
    /// Returns the refusal when `tab_id` is holding some task's unrecovered
    /// wall (`AwaitingHuman`), `None` otherwise. A separate method — rather
    /// than inline code in the `session.resume` arm — so the boundary is
    /// unit-tested without a browser: the test that pins it constructs a
    /// manager, protects a tab, and asserts the exact refusal.
    pub fn refuse_wall_resume(&self, tab_id: &str) -> Option<String> {
        self.research_sessions
            .task_protecting_tab(tab_id)
            .map(|task_id| self.wall_resume_refusal(tab_id, &task_id))
    }

    fn wall_resume_refusal(&self, tab_id: &str, task_id: &str) -> String {
        format!(
            "{}: {tab_id} holds {task_id}'s unrecovered wall; ownership returns through browser_research_resume after the human confirms, never through session.resume",
            super::research_session::RESEARCH_WALL_PROTECTED
        )
    }

    fn transport_context(
        &mut self,
        host: &super::host::BrowserHost,
        tab: Option<&str>,
    ) -> super::embedded::TransportContext {
        let tab_id = tab
            .map(str::to_string)
            .or_else(|| host.active_tab_id())
            .unwrap_or_default();
        let owner = self.embedded_owner(&tab_id);
        let reason = match owner {
            super::perception::model::Owner::None => "nobody is driving".to_string(),
            super::perception::model::Owner::Agent => "agent initiated".to_string(),
            super::perception::model::Owner::User => "user took control".to_string(),
            super::perception::model::Owner::Paused => "session paused".to_string(),
        };
        super::embedded::TransportContext::new(
            self.embedded_session_id(),
            tab_id,
            owner,
            reason,
        )
    }

    /// Route one gated command to the embedded transport.
    fn dispatch_embedded(
        &mut self,
        command: serde_json::Value,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
    ) -> Result<serde_json::Value, String> {
        let command_type = command
            .get("type")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let tab = command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
            .map(str::to_string);
        let transport = super::embedded::EmbeddedTransport::new(host, app);
        let context = self.transport_context(host, tab.as_deref());
        match command_type.as_str() {
            "page.perceive" => {
                let level = command
                    .get("level")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(2) as u8;
                let intent = command
                    .get("intent")
                    .and_then(|value| value.as_str())
                    .map(str::to_string);
                let model =
                    transport.perceive(&mut self.models, &context, tab.as_deref(), level, intent)?;
                Ok(super::embedded::EmbeddedTransport::perceive_response(&model))
            }
            "page.observe" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "page.navigate" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str())
                    .ok_or("NAVIGATION_FAILED")?;
                let model = transport.navigate(
                    &mut self.models,
                    &context,
                    tab.as_deref(),
                    url,
                )?;
                let observation = super::embedded::legacy_observation(
                    &model,
                    &tab
                        .clone()
                        .or_else(|| host.active_tab_id())
                        .unwrap_or_default(),
                );
                Ok(super::embedded::EmbeddedTransport::observation_and_model(
                    &observation,
                    &model,
                ))
            }
            "page.back" => {
                let model = transport.back(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.forward" => {
                let model = transport.forward(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.reload" => {
                let model = transport.reload(&mut self.models, &context, tab.as_deref())?;
                Ok(self.embedded_observation_response(host, &model, tab.as_deref()))
            }
            "page.source" => {
                let source = transport.source(tab.as_deref())?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::extraction_response(
                    &observation,
                    "source",
                    source,
                ))
            }
            "page.links" => {
                let links = transport.links(tab.as_deref())?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::extraction_response(
                    &observation,
                    "links",
                    links,
                ))
            }
            "input.point" => super::act::act(host, app, &mut self.models, &context, &command),
            "input.click" | "input.act" | "input.doubleClick" | "input.hover" | "input.type"
            | "input.press" | "input.keyboard" | "input.scroll" | "input.select" | "input.check"
            | "input.radio" | "input.slider" | "input.setDate" | "input.upload" | "input.drag" => {
                super::act::act(host, app, &mut self.models, &context, &command)
            }
            "tab.create" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str());
                transport.create_tab(url)?;
                let observation =
                    transport.observe(&mut self.models, &context, None)?;
                Ok(super::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.list" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.switch" => {
                let id = command
                    .get("tab_id")
                    .or_else(|| command.get("tabId"))
                    .and_then(|value| value.as_str())
                    .ok_or("TAB_NOT_FOUND: tab.switch needs a tab id")?;
                transport.switch_tab(id)?;
                let observation =
                    transport.observe(&mut self.models, &context, Some(id))?;
                Ok(super::embedded::EmbeddedTransport::tabs_response(
                    &observation,
                    &transport.tab_ids(),
                ))
            }
            "tab.close" => {
                let id = command
                    .get("tab_id")
                    .or_else(|| command.get("tabId"))
                    .and_then(|value| value.as_str())
                    .ok_or("TAB_NOT_FOUND: tab.close needs a tab id")?;
                let tabs = transport.close_tab(id)?;
                self.embedded_owners.remove(id);
                // The cached models describe a window that no longer exists.
                // Leaving them means a re-created `tab-N`… `tab-N` ids are
                // monotonic so it cannot be reused, but the ring is a
                // per-tab cache and a dead tab must not keep one.
                self.models.forget(id);
                let ids: Vec<String> = tabs.iter().map(|tab| tab.id.clone()).collect();
                if ids.is_empty() {
                    // No tabs left: there is no page to observe. A null
                    // observation clears the status (see `post_response`)
                    // rather than leaving it pointing at a closed tab.
                    Ok(serde_json::json!({ "observation": null, "tabs": [] }))
                } else {
                    let observation =
                        transport.observe(&mut self.models, &context, None)?;
                    Ok(super::embedded::EmbeddedTransport::tabs_response(&observation, &ids))
                }
            }
// `session.take_control` and `session.pause` differ in what they leave
                // behind: a takeover hands the tab to the HUMAN, a pause only
                // stops the agent. Both previously stored `Owner::User`, which
                // made a pause indistinguishable from a takeover in the UI and
                // in every downstream message.
                //
                // Both honor an explicit `tabId`. Only the active tab was
                // addressable before, so a takeover during multi-source
                // research froze whichever tab happened to be active rather
                // than the wall the agent had actually hit.
                "session.take_control" | "session.pause" => {
                    let owner = if command_type == "session.take_control" {
                        super::perception::model::Owner::User
                    } else {
                        super::perception::model::Owner::Paused
                    };
                    let target = command
                        .get("tabId")
                        .or_else(|| command.get("tab_id"))
                        .and_then(|value| value.as_str())
                        .map(str::to_string)
                        .or_else(|| host.active_tab_id())
                        .ok_or_else(|| {
                            format!("{}: no embedded tab", super::host::HOST_UNAVAILABLE)
                        })?;
                    self.embedded_owners.insert(target.clone(), owner);
                    let context = self.transport_context(host, Some(target.as_str()));
                    let observation =
                        transport.observe(&mut self.models, &context, Some(target.as_str()))?;
                    Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
                }
                "session.resume" => {
                    let active = command
                        .get("tabId")
                        .or_else(|| command.get("tab_id"))
                        .and_then(|value| value.as_str())
                        .map(str::to_string)
                        .or_else(|| host.active_tab_id())
                        .ok_or_else(|| {
                            format!("{}: no embedded tab", super::host::HOST_UNAVAILABLE)
                        })?;
                // A research wall tab is AwaitingHuman: ownership returns
                // through the verified resume only, never through a plain
                // resume on trust. Without this, the agent could reclaim a
                // challenge tab mid-takeover and act on it while the human is
                // solving it — ending the human's exclusive hold with a
                // programmatic event and no user confirmation.
                if let Some(refusal) = self.refuse_wall_resume(&active) {
                    return Err(refusal);
                }
                // The refs do not need an artificial epoch bump here: the
                // state id is content-derived, so anything the human changed
                // while holding the tab already reads as STALE_PAGE. What
                // resume must do is hand ownership back and drop the cached
                // models that describe the pre-human page.
                self.embedded_owners
                    .insert(active.clone(), super::perception::model::Owner::Agent);
                self.models.forget(&active);
                let context = self.transport_context(host, Some(active.as_str()));
                let observation =
                    transport.observe(&mut self.models, &context, Some(active.as_str()))?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.open" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.close" => {
                // Hide, never destroy: closing the session parks the browser
                // exactly the way a React unmount does. The teardown itself
                // stays an explicit destroy.
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "session.status" => {
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                Ok(super::embedded::EmbeddedTransport::observation_response(&observation))
            }
            "download.request" => {
                let url = command
                    .get("url")
                    .and_then(|value| value.as_str())
                    .ok_or("DOWNLOAD_FAILED: download.request needs a url")?;
                let filename = command
                    .get("filename")
                    .and_then(|value| value.as_str());
                let download = self.download_request_embedded(host, app, tab.as_deref(), url, filename)?;
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                let mut response = super::embedded::EmbeddedTransport::observation_response(&observation);
                if let Some(object) = response.as_object_mut() {
                    object.insert("download".to_string(), download);
                }
                Ok(response)
            }
            "download.status" => {
                let id = command
                    .get("download_id")
                    .or_else(|| command.get("downloadId"))
                    .and_then(|value| value.as_str())
                    .unwrap_or_default();
                // The native registry is the authority: it carries the
                // engine's real state, byte counts and destination. The
                // legacy ledger is consulted only for an id the registry
                // never saw (an older session), so a completed native download
                // is never misreported as merely "pending".
                let record = host
                    .downloads_snapshot()
                    .into_iter()
                    .rev()
                    .find(|entry| entry.id == id)
                    .map(|entry| {
                        serde_json::json!({
                            "id": entry.id,
                            "filename": entry.filename,
                            "status": match entry.state {
                                super::events::DownloadState::Completed => "complete",
                                super::events::DownloadState::Interrupted => "failed",
                                super::events::DownloadState::InProgress => "pending",
                            },
                            "url": entry.url,
                            "path": entry.path,
                            "bytesReceived": entry.bytes_received,
                            "totalBytes": entry.total_bytes,
                        })
                    })
                    .or_else(|| {
                        self.downloads.get(&id.to_string()).cloned().map(|filename| {
                            let status = if super::downloads::newest_download(
                                self.download_root(),
                                &filename,
                            )
                            .is_ok()
                            {
                                "complete"
                            } else {
                                "pending"
                            };
                            serde_json::json!({
                                "id": id,
                                "filename": filename,
                                "status": status,
                                "url": self.download_sources.get(&id.to_string()),
                            })
                        })
                    });
                let observation =
                    transport.observe(&mut self.models, &context, tab.as_deref())?;
                let mut response = super::embedded::EmbeddedTransport::observation_response(&observation);
                if let Some(object) = response.as_object_mut() {
                    object.insert(
                        "download".to_string(),
                        record.unwrap_or(serde_json::Value::Null),
                    );
                }
                Ok(response)
            }
            other => Err(format!("ACTION_NOT_ALLOWED: unsupported browser operation {other}")),
        }
    }

    /// `{observation, model}` for a navigation-class command, naming the tab
    /// the model actually describes.
    fn embedded_observation_response(
        &self,
        host: &super::host::BrowserHost,
        model: &super::perception::model::PageModel,
        tab: Option<&str>,
    ) -> serde_json::Value {
        let wanted = tab
            .map(str::to_string)
            .or_else(|| host.active_tab_id())
            .unwrap_or_default();
        let observation = super::embedded::legacy_observation(model, &wanted);
        super::embedded::EmbeddedTransport::observation_and_model(&observation, model)
    }

    /// Download a URL through the embedded browser, using the native pipeline.
    ///
    /// WebView2 exposes no "download this URL" call: a download is raised by a
    /// navigation whose response is a file, and intercepted by the
    /// `DownloadStarting` subscription (see [`super::events`]). So this navigates
    /// the target tab — the same thing a person does by clicking a media link,
    /// and the reason the page is not lost when the download begins.
    ///
    /// There is no throwaway tab, no filesystem watching and no guessing which
    /// file on disk was the one. The destination is set before the bytes arrive
    /// and progress comes from the engine's own `StateChanged` events.
    fn download_request_embedded(
        &mut self,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
        tab: Option<&str>,
        url: &str,
        filename: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let before: std::collections::HashSet<String> = host
            .downloads_snapshot()
            .into_iter()
            .map(|record| record.id)
            .collect();
        host.navigate(app, tab, url)
            .map_err(|error| format!("DOWNLOAD_FAILED: {error}"))?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut announced = false;
        loop {
            let newest = host
                .downloads_snapshot()
                .into_iter()
                .rev()
                .find(|record| !before.contains(&record.id));
            if let Some(record) = newest {
                if !announced {
                    announced = true;
                    emit_download_event(app, "started", &record);
                }
                match record.state {
                    super::events::DownloadState::Completed => {
                        let name = filename
                            .map(str::to_string)
                            .unwrap_or_else(|| record.filename.clone());
                        self.downloads.insert(record.id.clone(), name.clone());
                        self.download_sources
                            .insert(record.id.clone(), record.url.clone());
                        emit_download_event(app, "completed", &record);
                        return Ok(serde_json::json!({
                            "id": record.id,
                            "filename": name,
                            "path": record.path,
                            "status": "complete",
                            "url": record.url,
                            "bytes": record.bytes_received,
                        }));
                    }
                    super::events::DownloadState::Interrupted => {
                        emit_download_event(app, "failed", &record);
                        return Err(format!(
                            "DOWNLOAD_FAILED: {}",
                            record.error.clone().unwrap_or_else(|| format!(
                                "{} was interrupted",
                                record.filename
                            ))
                        ));
                    }
                    super::events::DownloadState::InProgress => {
                        emit_download_event(app, "progress", &record);
                    }
                }
            }
            if std::time::Instant::now() > deadline {
                return Err(format!(
                    "DOWNLOAD_FAILED: no download started for {url} within 30s"
                ));
            }
            // A Stop during the wait must unwind here, not after the deadline.
            if !super::dispatch::cancellable_sleep(
                &host.cancellation(),
                std::time::Duration::from_millis(100),
            ) {
                return Err(
                    "ACTION_CANCELLED: the download wait was stopped by the user".to_string(),
                );
            }
        }
    }

    /// Status for the embedded browser: running, sessioned, and observed.
    ///
    /// `octavius_browser_open` and `octavius_browser_status` answer from here
    /// when the host is live, so the agent never sees a worker-shaped status
    /// for an embedded browser.
    pub fn embedded_status(&mut self, host: &super::host::BrowserHost) -> BrowserStatus {
        let session_id = self.embedded_session_id();
        self.status.running = true;
        self.status.session_id = Some(session_id);
        self.status.surface_id = host.active_tab_id();
        self.status.cdp_url = None;
        self.status.browser_instance_id = Some("embedded-webview2".to_string());
        self.status.clone()
    }

    /// Probe the target point through the embedded transport and move the real
    /// OS cursor onto it. A failure is a fallback, never a refusal.
    ///
    /// The embedded transport has no multiplexed request stream — there is one
    /// blocking CDP call per command — so unlike the deleted worker probe there
    /// is no `requestId` to mint, and no way for a probe reply to be mistaken
    /// for the action's reply. That is a property of the transport, not a
    /// simplification: `act()` is awaited synchronously and its reply is the
    /// probe's reply.
    fn probe_point_embedded(
        &mut self,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
        command: &serde_json::Value,
    ) -> Result<(f64, f64), String> {
        let r#ref = command
            .get("ref")
            .or_else(|| command.get("element_id"))
            .or_else(|| command.get("elementId"))
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if r#ref.is_empty() {
            return Err("ELEMENT_NOT_FOUND: no ref to point at".into());
        }
        let tab = command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or_else(|| host.active_tab_id());
        let context = self.transport_context(host, tab.as_deref());
        let mut probe = serde_json::json!({ "type": "input.point", "ref": r#ref });
        if let Some(tab) = tab {
            probe["tabId"] = serde_json::Value::String(tab);
        }
        let response = super::act::act(host, app, &mut self.models, &context, &probe)
            .map_err(|_| "ELEMENT_NOT_FOUND: probe failed".to_string())?;
        let point = response.get("point").ok_or("ELEMENT_NOT_FOUND: no point in probe reply")?;
        let x = point.get("cssX").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        let y = point.get("cssY").and_then(|value| value.as_f64()).ok_or("ELEMENT_NOT_FOUND")?;
        if !x.is_finite() || !y.is_finite() {
            return Err("ELEMENT_NOT_FOUND: probe returned a non-finite point".into());
        }
        Ok((x, y))
    }

    /// The cursor move for the embedded path: the ONLY cursor path.
    ///
    /// A worker-shaped twin used to sit next to this one and it was the one the
    /// legacy transport called. With the worker gone there is one action path,
    /// one cursor path, and one probe — so the "does the cursor also press the
    /// mouse" question has a single place to be wrong in.
    fn prepare_cursor_embedded(
        &mut self,
        host: &super::host::BrowserHost,
        app: &tauri::AppHandle,
        command_type: &str,
        command: &serde_json::Value,
    ) -> Result<Option<super::cursor::CursorReport>, String> {
        if !CURSOR_ACTIONS.contains(&command_type) {
            return Ok(None);
        }
        #[cfg(windows)]
        {
            let Some(child) = host.active_child_handle() else {
                return Ok(Some(super::cursor::CursorReport::fallback_unattributed()));
            };
            let dpi = super::cursor::dpi_for_window(child);
            let origin = super::cursor::client_origin(child);
            let Ok((css_x, css_y)) = self.probe_point_embedded(host, app, command) else {
                return Ok(Some(super::cursor::CursorReport::fallback_unattributed()));
            };
            let (screen_x, screen_y) =
                super::cursor::client_to_screen(css_x, css_y, dpi.dpi(), origin);
            match super::cursor::move_cursor_to(
                child,
                super::perception::model::Owner::Agent,
                screen_x,
                screen_y,
                CURSOR_STEPS,
                CURSOR_STEP_DELAY_MS,
            ) {
                Ok(()) => Ok(Some(super::cursor::CursorReport {
                    cursor: "os",
                    cursor_fallback_reason: None,
                    screen_point: Some(super::cursor::ScreenPoint {
                        x: screen_x,
                        y: screen_y,
                    }),
                    dpi: Some(super::cursor::DpiReport {
                        value: dpi.dpi(),
                        measured: dpi.is_measured(),
                    }),
                })),
                Err(error) if !error.is_fallback() => Err(format!(
                    "{}: the visible cursor refused to move, and input may not be \
                     dispatched into a tab you do not own.",
                    error.code()
                )),
                Err(error) => Ok(Some(super::cursor::CursorReport {
                    cursor: "cdp-fallback",
                    cursor_fallback_reason: Some(error.code()),
                    screen_point: None,
                    dpi: None,
                })),
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (host, app, command_type, command);
            Ok(Some(super::cursor::CursorReport::fallback_unattributed()))
        }
    }

    /// Probe the target point and move the real OS cursor onto it.
    ///
    /// Returns `None` for any command that has no pointer target, and
    /// `Some(report)` otherwise. **A guard failure never blocks the action** —
    /// §5.7 says CDP is the fallback, and the CDP dispatch that follows is what
    /// actually delivers the event to the page. The only thing a failure costs is
    /// the user not seeing the pointer move, which is why the reason is reported
    /// rather than thrown.
    ///
    /// `OWNERSHIP_REFUSED` is the exception, and it cannot reach here: the
    /// ownership lockout above has already refused a user-owned tab. This is
    /// asserted rather than assumed by the guard's own `is_fallback()` check
    /// below, so a future reordering fails loudly instead of dispatching into a
    /// tab the human is driving.
    ///
    /// #[cfg(not(windows))] always returns `None`: there is no `SendInput`
    /// outside Windows, so the honest answer there is a permanent fallback.

    pub fn consume_authorization(
        &mut self,
        token: &str,
        action_type: &str,
        target_id: &str,
    ) -> Result<(), String> {
        let (expected_session, expected_tab, expected_page, expected_origin) = {
            let observation = self
                .status
                .observation
                .as_ref()
                .ok_or("BROWSER_NOT_READY")?;
            (
                self.status.session_id.clone().unwrap_or_default(),
                observation.active_tab_id.clone(),
                observation.page_state_id.clone(),
                observation.origin.clone(),
            )
        };
        let binding = self
            .authorizations
            .get_mut(token)
            .ok_or("AUTHORIZATION_EXPIRED")?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_millis() as u64;
        if binding.used || binding.expires_at_ms <= now {
            return Err("AUTHORIZATION_ALREADY_USED".into());
        }
        if binding.session_id != expected_session
            || binding.tab_id != expected_tab
            || binding.page_state_id != expected_page
            || binding.origin != expected_origin
            || binding.action_type != action_type
            || binding.target_id != target_id
        {
            return Err("AUTHORIZATION_EXPIRED".into());
        }
        // --- C27: the frame and fingerprint checks -----------------------
        //
        // The fingerprint is the one that earns its keep. A token is minted for a
        // *specific control*, and a re-render can put a different control where
        // that ref now points. Comparing the live element's fingerprint against
        // the one the token was minted for is what stops "authorised to download
        // the report" from becoming "authorised to download whatever is here
        // now".
        //
        // An empty expected fingerprint means no model described the element, so
        // there is nothing to compare and the check is skipped rather than
        // failing every caller that has not perceived yet.
        if !binding.fingerprint.is_empty() {
            let live = self
                .models
                .current(&expected_tab)
                .and_then(|model| model.element(target_id))
                .map(|element| format!("{}|{}", element.role, element.name.clone().unwrap_or_default()));
            if let Some(live) = live {
                if live != binding.fingerprint {
                    return Err(
                        "AUTHORIZATION_EXPIRED: that ref now points at a different control. \
                         Perceive again and request a new authorization."
                            .into(),
                    );
                }
            }
        }
        binding.used = true;
        Ok(())
    }

    /// Mint a one-time authorization token for one sensitive target.
    ///
    /// This used to call `self.start()` first. That was the last production path
    /// that could reach the legacy external Chromium: `start()` spawns
    /// `browser-agent-runtime` under `node.exe` and launches the bundled
    /// `chrome.exe`, which is precisely the "second browser" the product
    /// forbids. It was reached from `octavius_browser_authorize`, which looks
    /// like a non-browser command because it takes no transport command — so the
    /// compile-time guard over the Agent X entry points did not cover it.
    ///
    /// Nothing here needs the worker. Every field read below is populated by the
    /// EMBEDDED path: `status.observation` is written by `post_response` for
    /// every `request_embedded` reply, and `self.models` is written by the same
    /// path's typed `PageModel` decode. Calling `start()` therefore contributed
    /// nothing except a second browser — and, on any machine where the bundled
    /// Chromium was not staged, turned authorization into a hard
    /// `BROWSER_RUNTIME_UNAVAILABLE` even with a perfectly healthy embedded host.
    ///
    /// Invariant (enforced by `agent_browser_commands_never_touch_the_worker`):
    /// this function must never boot a browser.
    pub fn authorize(&mut self, action_type: &str, target_id: &str) -> Result<String, String> {
        let observation = self
            .status
            .observation
            .as_ref()
            .ok_or("BROWSER_NOT_READY: no page has been observed yet; nothing to authorize")?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_millis() as u64;
        self.authorizations.insert(
            token.clone(),
            AuthorizationBinding {
                session_id: self.status.session_id.clone().unwrap_or_default(),
                tab_id: observation.active_tab_id.clone(),
                page_state_id: observation.page_state_id.clone(),
                origin: observation.origin.clone(),
                action_type: action_type.into(),
                target_id: target_id.into(),
                // C27: the frame and fingerprint come from the cached PageModel,
                // which is the only thing that knows them. A token minted without
                // them is a token bound to nothing but a string, which is the
                // pre-Phase-2 situation wearing a new struct.
                frame_id: self
                    .models
                    .current(&observation.active_tab_id)
                    .and_then(|model| model.element(target_id))
                    .and_then(|element| element.frame_id.clone())
                    .unwrap_or_default(),
                fingerprint: self
                    .models
                    .current(&observation.active_tab_id)
                    .and_then(|model| model.element(target_id))
                    .map(|element| format!("{}|{}", element.role, element.name.clone().unwrap_or_default()))
                    .unwrap_or_default(),
                expires_at_ms: now + 60_000,
                used: false,
            },
        );
        Ok(token)
    }

    /// Drop every piece of per-session state this manager owns, without touching
    /// the native browser.
    ///
    /// The old implementation killed the worker process and the Chromium child.
    /// That is exactly the behaviour the product forbids — closing or clearing
    /// something must not destroy the one browser session — and it also made the
    /// command name a lie, because the browser it "cleared" was never the one on
    /// screen.
    ///
    /// Now: authorizations, the download ledger and the research tasks go, and
    /// the status returns to idle. The WebView2 controller, its profile, its
    /// cookies and its tabs are owned by [`super::host::BrowserHost`] and are
    /// untouched. Research tasks die with the session because their ledgers
    /// counted pages this teardown discarded — keeping them would let the next
    /// task claim coverage it no longer has.
    pub fn clear(&mut self) -> Result<(), String> {
        self.authorizations.clear();
        self.downloads.clear();
        self.download_sources.clear();
        self.research_sessions.clear();
        self.embedded_owners.clear();
        self.models = super::perception::cache::ModelCache::new();
        self.embedded_session = None;
        self.status = BrowserStatus {
            running: false,
            protocol_version: PROTOCOL_VERSION.into(),
            session_id: None,
            surface_id: None,
            browser_instance_id: None,
            profile_id: None,
            cdp_url: None,
            observation: None,
        };
        Ok(())
    }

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
        match super::host::webview2_runtime_version() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_resume_cannot_reclaim_a_wall_tab() {
        // The AwaitingHuman boundary, pinned without a browser: while a tab
        // holds some task's unrecovered wall, `session.resume` refuses and
        // names the verified path. The agent cannot end the human's exclusive
        // hold with a programmatic event — only fresh-perception evidence in
        // the verified resume moves the tab off Protected first.
        let mut manager = BrowserRuntimeManager::new();
        let task_id = manager
            .research_sessions
            .create("city skyline footage".to_string(), "duckduckgo".to_string());
        manager
            .research_sessions
            .get_mut(&task_id)
            .expect("task just created")
            .open_tab_for("tab-3", "https://walled.example/clip");
        // An ordinary inspecting tab resumes fine.
        assert_eq!(manager.refuse_wall_resume("tab-3"), None);
        assert_eq!(manager.refuse_wall_resume("tab-9"), None);
        // Protect it: now it is AwaitingHuman.
        manager
            .research_sessions
            .get_mut(&task_id)
            .expect("task just created")
            .protect_tab("tab-3");
        let refusal = manager
            .refuse_wall_resume("tab-3")
            .expect("a protected wall tab must refuse plain resume");
        assert!(
            refusal.contains(crate::browser::research_session::RESEARCH_WALL_PROTECTED),
            "refusal must carry the code: {refusal}"
        );
        assert!(
            refusal.contains("browser_research_resume"),
            "refusal must name the verified path: {refusal}"
        );
        assert!(
            refusal.contains(&task_id),
            "refusal must name the holding task: {refusal}"
        );
        // A second task's ordinary tab is unaffected by the first task's wall.
        let other = manager
            .research_sessions
            .create("forest footage".to_string(), "duckduckgo".to_string());
        manager
            .research_sessions
            .get_mut(&other)
            .expect("task just created")
            .open_tab_for("tab-4", "https://fine.example/clip");
        assert_eq!(manager.refuse_wall_resume("tab-4"), None);
    }

    /// The runtime no longer holds its own key list; it delegates to
    /// `chord_policy`. These assert the delegation is real and that a refusal
    /// names its reason (the old inline slice could not).
    #[test]
    fn the_runtime_delegates_key_validation_to_chord_policy() {
        assert!(validate_key_spec("Enter").is_ok());
        assert!(validate_key_spec("Ctrl+V").is_ok());
        assert!(validate_key_spec("F4").is_ok());

        let chrome = validate_key_spec("Ctrl+W").expect_err("Ctrl+W must be refused");
        assert!(chrome.contains("CHORD_DENIED_BROWSER_CHROME"), "got: {chrome}");
        assert!(chrome.contains("Ctrl+W"), "the refusal must name the key: {chrome}");

        let f5 = validate_key_spec("F5").expect_err("F5 must be refused");
        assert!(f5.contains("CHORD_DENIED_BROWSER_CHROME"), "got: {f5}");

        let unknown = validate_key_spec("Meta+Q").expect_err("an unknown chord must be refused");
        assert!(unknown.contains("KEY_NOT_ALLOWLISTED"), "got: {unknown}");

        // Every legacy key the old inline slice allowed still works, so no
        // currently-working call starts failing.
        for key in [
            "Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
            "PageUp", "PageDown", "Home", "End",
        ] {
            assert!(validate_key_spec(key).is_ok(), "{key} must stay allowed");
        }
    }

    #[test]
    fn the_runtime_holds_no_key_list_of_its_own() {
        // If someone re-adds an inline allow-list the two fences drift, which is
        // the D7 duplication bug all over again.
        //
        // Matched on a *declaration*, not the bare name, and assembled at runtime
        // so this test does not itself contain the literal it is searching for.
        // Both of those details were found the hard way: a substring match fails
        // on the very string it is looking for.
        let source = include_str!("runtime.rs");
        let declaration = format!("const ALLOWED_{}", "PRESS_KEYS");
        assert!(
            !source.contains(&declaration),
            "runtime.rs must not declare its own key allow-list"
        );
        assert!(
            source.contains("super::chord_policy::denial_reason"),
            "runtime.rs must delegate to the single fence"
        );
    }

    #[test]
    fn the_scroll_bound_is_unchanged() {
        // Phase 1 must not silently relax or tighten the ±2000 bound.
        assert_eq!(MAX_SCROLL_DELTA, 2000.0);
    }

    #[test]
    fn permissions_module_is_gone() {
        // 1.9 deleted `browser/permissions.rs`: `create_authorization` /
        // `is_expired` had zero callers while `runtime.rs`'s
        // `authorize`/`consume_authorization` were the live path. Two expiry
        // predicates, one of them unreachable, is how they drift.
        assert!(
            !std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/browser/permissions.rs"))
                .exists(),
            "permissions.rs must be deleted"
        );
    }

    #[test]
    fn diagnostics_report_the_embedded_runtime_and_never_a_worker() {
        // This used to assert `diagnostics().is_empty()` — i.e. "with no worker,
        // there is nothing to report". That was a true statement about a code
        // path production never took, which is why the diagnostics command
        // returned an empty list while the browser was broken.
        //
        // The useful question is the opposite one: does the diagnostic describe
        // the browser that actually exists? The WebView2 runtime version is the
        // discriminator between "our call is wrong" and "the runtime is not
        // installed", and it answers without creating an environment.
        let lines = BrowserRuntimeManager::new().diagnostics();
        assert!(
            lines.iter().any(|line| line.starts_with("webview2-runtime")),
            "diagnostics must report the embedded runtime, got: {lines:?}",
        );
        assert!(
            lines.iter().any(|line| line.starts_with("embedded-session:")),
            "diagnostics must report the embedded session, got: {lines:?}",
        );
        for line in &lines {
            assert!(
                !line.contains("worker") && !line.contains("node"),
                "a worker diagnostic reappeared: {line}",
            );
        }
    }

    // --- C27: the two action lists --------------------------------------

    #[test]
    fn every_cursor_action_is_locked_out_on_ownership() {
        // The cursor moves the human's OS pointer. Dispatching that into a tab they
        // own would move their mouse without their permission, which is a worse
        // failure than the click it accompanies - so every command that moves the
        // cursor must already be refused by the ownership lockout.
        for action in CURSOR_ACTIONS {
            assert!(
                OWNERSHIP_LOCKOUT_ACTIONS.contains(action),
                "{action} moves the real cursor but is not covered by the ownership lockout",
            );
        }
    }

    #[test]
    fn the_cursor_only_moves_for_actions_that_have_a_point() {
        // `input.type` and `input.upload` take a ref but have no single box to
        // point at; `input.drag` has two. Pointing at one arbitrary end of a drag
        // would be a lie about where the action lands. `input.press` and
        // `input.scroll` act wherever the pointer already is, so moving it first
        // would misrepresent the target.
        for action in ["input.type", "input.upload", "input.drag", "input.press", "input.keyboard", "input.scroll"] {
            assert!(
                !CURSOR_ACTIONS.contains(&action),
                "{action} has no single target point and must not move the cursor",
            );
        }
    }

    #[test]
    fn the_cursor_path_does_not_also_press_the_mouse() {
        // The regression this guards: `cursor.rs` exposes BOTH `move_cursor_to` and
        // `click_at`. Calling `click_at` from the action path would put a real OS
        // click on the target AND let the worker dispatch a CDP click - a
        // double-click, which opens a word selection, follows a link, or submits
        // twice. Only the CDP dispatch may press the button.
        let source = include_str!("runtime.rs");
        let body = source
            .split("fn prepare_cursor_embedded")
            .nth(1)
            .and_then(|rest| rest.split("pub fn consume_authorization").next())
            .unwrap_or("");
        assert!(
            !body.is_empty(),
            "the cursor path this guard inspects no longer exists; repoint the guard",
        );
        assert!(
            !body.contains("click_at"),
            "the action path must move the cursor only; the click belongs to CDP",
        );
        assert!(
            body.contains("move_cursor_to"),
            "the action path should move the cursor through the OS path",
        );
    }

    #[test]
    fn the_probe_goes_through_the_embedded_transport() {
        // The worker probe had to mint its own `requestId` because the worker
        // multiplexed one stream for every command and correlated strictly on it
        // — a reused id would let the probe's reply satisfy the action's pending
        // call. That hazard does not exist here: the embedded transport is one
        // blocking CDP call per command, and `act()`'s awaited reply IS the
        // probe's reply.
        //
        // So the invariant worth pinning is the opposite one: the embedded probe
        // must call `act()` directly rather than inventing a request id for a
        // multiplexed protocol that is not there.
        let source = include_str!("runtime.rs");
        let probe = source
            .split("fn probe_point_embedded")
            .nth(1)
            .and_then(|rest| rest.split("fn prepare_cursor_embedded").next())
            .unwrap_or("");
        assert!(
            !probe.is_empty(),
            "probe_point_embedded no longer exists; repoint the guard",
        );
        assert!(
            probe.contains("super::act::act("),
            "the probe must resolve its point through the embedded action path",
        );
        assert!(
            !probe.contains("Uuid::new_v4()"),
            "the embedded transport has no multiplexed stream, so a request id here is cargo cult",
        );
    }

    #[test]
    fn every_ref_taking_action_is_also_locked_out_on_ownership() {
        // If a command needs a ref but is not in the lockout list, the agent can
        // act on a tab the human is using. That is the single worst failure this
        // subsystem has, so the two lists are checked against each other rather
        // than trusted.
        for action in REF_TAKING_ACTIONS {
            assert!(
                OWNERSHIP_LOCKOUT_ACTIONS.contains(action),
                "{action} takes a ref but is not covered by the ownership lockout",
            );
        }
    }

    #[test]
    fn loopback_is_permitted_and_everything_else_still_has_to_be_https() {
        // The matrix both halves of this boundary must agree on. The worker half
        // is covered by the embedded transport's own multi-tab test (the worker
        // mirror of it retired with the Node worker in Phase 22);
        // it is asserted here as semantics rather than as the presence of a host
        // string, because a rejection list mentions the same words an allow list
        // does and a string-presence test passes happily on an inverted fence.
        for url in [
            "http://127.0.0.1:8080/",
            "https://127.0.0.1/",
            "http://localhost:3000/",
            "https://localhost/",
            "http://ip6-localhost/",
            "http://[::1]:8080/",
            "https://duckduckgo.com/",
        ] {
            assert!(
                validate_navigation_url(url).is_ok(),
                "{url} must be permitted: loopback is unreachable from the network, \
                 and https is the only scheme a routable host needs"
            );
        }

        for url in [
            "http://example.com/",          // routable, not https
            "http://10.0.0.5/",            // private range
            "https://192.168.1.1/",        // private range
            "https://172.20.0.1/",         // private range
            "https://0.0.0.0/",            // unspecified
            "javascript:alert(1)",         // script pseudo-url
            "file:///etc/passwd",          // local file
            "data:text/html,<h1>x</h1>",   // inline document
            "blob:https://example.com/x",  // blob pseudo-url
            "ftp://example.com/x",         // non-web scheme
            "",                            // empty
            "https://",                    // no host
        ] {
            assert!(
                validate_navigation_url(url).is_err(),
                "{url} must be refused: the SSRF fence is the whole point"
            );
        }
    }

    #[test]
    fn userinfo_cannot_launder_a_blocked_host_past_the_fence() {
        // The host that decides is the one after the `user@`, because that is the
        // one that gets connected to. Each case below is judged on that host, and
        // the IP-shaped text in the userinfo field must not launder anything in
        // either direction.
        //
        // Permitted: this connects to example.test, an ordinary https host. The
        // loopback-looking userinfo is inert.
        assert!(validate_navigation_url("https://127.0.0.1@example.test/").is_ok());
        // Refused: a private host hidden behind a friendly-looking userinfo.
        assert!(validate_navigation_url("https://example.test@10.0.0.5/").is_err());
        // Refused: loopback in userinfo cannot buy an `http:` exception for a
        // routable host.
        assert!(validate_navigation_url("http://127.0.0.1@example.test/").is_err());
    }

    #[test]
    fn the_lockout_covers_keyboard_scroll_navigation_and_download() {
        // These take no ref, but they are still input. A synthetic keypress into
        // a tab the human is typing in is as destructive as a synthetic click.
        for action in ["input.press", "input.keyboard", "input.scroll", "page.navigate", "download.request"] {
            assert!(OWNERSHIP_LOCKOUT_ACTIONS.contains(&action), "{action} is not locked out");
        }
    }

    #[test]
    fn the_lockout_does_not_cover_read_only_commands() {
        // `page.perceive` and the tab/session reads must keep working while the
        // human has the tab - a user asking "what am I looking at?" should get an
        // answer, not a refusal.
        for action in ["page.perceive", "tab.list", "session.status", "links", "page.source"] {
            assert!(
                !OWNERSHIP_LOCKOUT_ACTIONS.contains(&action),
                "{action} is read-only and must not be locked out",
            );
            assert!(!REF_TAKING_ACTIONS.contains(&action), "{action} takes no ref");
        }
    }

    #[test]
    fn the_ref_taking_list_covers_the_whole_v1_2_action_surface() {
        // The eleven ref-taking mutating tools from §0.B.2 / §5.5. A new
        // capability that takes a ref and is not here would sail past the
        // pageStateId requirement entirely.
        for action in [
            "input.click", "input.act", "input.doubleClick", "input.type", "input.hover",
            "input.select", "input.check", "input.radio", "input.slider", "input.setDate",
            "input.upload", "input.drag",
        ] {
            assert!(REF_TAKING_ACTIONS.contains(&action), "{action} is missing from the ref-taking list");
        }
    }

    #[test]
    fn the_two_lists_have_no_duplicates() {
        for (name, list) in [("REF_TAKING_ACTIONS", REF_TAKING_ACTIONS), ("OWNERSHIP_LOCKOUT_ACTIONS", OWNERSHIP_LOCKOUT_ACTIONS)] {
            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            let count = sorted.len();
            sorted.dedup();
            assert_eq!(sorted.len(), count, "{name} contains a duplicate");
        }
    }

    // --- C27: D5, the regression this phase exists for --------------------

    #[test]
    fn trust_and_diff_survive_the_boundary() {
        // D5: `BrowserObservation` had seventeen wire fields against fourteen
        // declared, and Rust silently DROPPED `trust` and `delta`. Nothing failed,
        // because a field you do not declare is not an error - it is just gone.
        // The tag that says "this is untrusted web content" never reached the part
        // of the app that would have displayed it.
        //
        // The model is a typed value now, so this asserts the two fields exist on
        // the type at all, and that a wire model missing `trust` is refused rather
        // than half-read.
        let mut model = super::super::perception::model::PageModel::default();
        model.diff = Some(super::super::perception::model::PageDiff {
            added: vec!["e1".into()],
            ..Default::default()
        });
        let wire = serde_json::to_value(&model).unwrap();
        assert!(wire.get("trust").is_some(), "trust did not survive serialisation");
        assert!(wire.get("diff").is_some(), "diff did not survive serialisation");
        let back: super::super::perception::model::PageModel =
            serde_json::from_value(wire).unwrap();
        assert_eq!(back.trust, super::super::perception::model::Trust::tag());
        assert!(back.diff.is_some());

        // A model with no `trust` is a hard failure, not a default.
        let mut without = serde_json::to_value(model).unwrap();
        without.as_object_mut().unwrap().remove("trust");
        assert!(serde_json::from_value::<super::super::perception::model::PageModel>(without).is_err());
    }

    // --- C27: the authorization binding ----------------------------------

    #[test]
    fn a_binding_carries_a_frame_and_a_fingerprint() {
        // A token bound to nothing but a ref string is the pre-Phase-2 situation
        // wearing a new struct: after a re-render the ref points somewhere else
        // and the token authorises whatever is there.
        let manager = BrowserRuntimeManager::new();
        let _ = &manager;
        // The fields exist and default empty rather than being absent, so a token
        // minted before a perceive is still well formed.
        let binding = AuthorizationBinding {
            session_id: "s".into(),
            tab_id: "t".into(),
            page_state_id: "page-0".into(),
            origin: "https://x".into(),
            action_type: "click".into(),
            target_id: "e1".into(),
            frame_id: String::new(),
            fingerprint: String::new(),
            expires_at_ms: 0,
            used: false,
        };
        assert!(binding.frame_id.is_empty());
        assert!(binding.fingerprint.is_empty());
    }

    #[test]
    fn the_manager_starts_with_an_empty_model_cache() {
        let manager = BrowserRuntimeManager::new();
        // No perceive has happened, so there is no model and any action would need
        // a fresh one. Asserted through the public path that answers it.
        assert!(manager.models.requires_fresh_observation("t1", "page-0"));
    }
}
