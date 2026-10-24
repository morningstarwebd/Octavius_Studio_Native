use tauri::Emitter as _;
use crate::browser::protocol::PROTOCOL_VERSION;
use std::collections::HashMap;
use std::path::PathBuf;
use crate::ai::trace::ai_trace;

use super::types::*;

impl BrowserRuntimeManager {
    pub(crate) fn gate_command(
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
            if level > crate::browser::perception::policy::MAX_PERCEPTION_LEVEL as u64 {
                return Err(format!(
                    "INVALID_REQUEST: level must be 0-{} (L4 is Agent X reasoning, not a \
                     perception tier), got {level}",
                    crate::browser::perception::policy::MAX_PERCEPTION_LEVEL
                ));
            }
            if let Some(intent) = command.get("intent").and_then(|value| value.as_str()) {
                if !crate::browser::perception::policy::PERCEPTION_INTENTS.contains(&intent) {
                    return Err(format!(
                        "INVALID_REQUEST: intent must be one of {}, got {intent}",
                        crate::browser::perception::policy::PERCEPTION_INTENTS.join(", ")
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
                    crate::browser::perception::policy::check_upload(&root, std::path::Path::new(path))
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
                            crate::browser::perception::policy::check_credential(element.credential)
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
    pub(crate) fn post_response(
        &mut self,
        response: serde_json::Value,
        cursor_report: Option<crate::browser::cursor::CursorReport>,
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
            match serde_json::from_value::<crate::browser::perception::model::PageModel>(model.clone()) {
                Ok(mut parsed) => {
                    // The budget caps are applied at the boundary that reads the
                    // model, not only in the worker: Rust is the outer fence.
                    crate::browser::perception::policy::apply_budget(&mut parsed);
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
    pub(crate) fn apply_human_takeover(
        &mut self,
        host: &crate::browser::host::BrowserHost,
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
        if matches!(current, crate::browser::perception::model::Owner::User) {
            return;
        }
        self.embedded_owners
            .insert(tab.clone(), crate::browser::perception::model::Owner::User);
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

    pub(crate) fn wall_resume_refusal(&self, tab_id: &str, task_id: &str) -> String {
        format!(
            "{}: {tab_id} holds {task_id}'s unrecovered wall; ownership returns through browser_research_resume after the human confirms, never through session.resume",
            crate::browser::research_session::RESEARCH_WALL_PROTECTED
        )
    }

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
        self.models = crate::browser::perception::cache::ModelCache::new();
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

}
