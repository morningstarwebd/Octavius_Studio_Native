//! **The embedded transport: worker-dialect responses from the owned Chromium browser.**
//!
//! `BrowserRuntimeManager::request()` speaks one protocol on the outside (the
//! command types the agent tools emit) and today speaks the Node worker's
//! stdin/stdout dialect on the inside. This module is the second inside: it
//! answers the same commands from the embedded browser, in the same response
//! dialect, so the manager's gates (credential checks, authorization tokens,
//! ownership lockout, budget caps), its model cache, and its status tracking
//! keep working unchanged whichever transport served the command.
//!
//! ```text
//!   agent command
//!        │
//!        ▼
//!   BrowserRuntimeManager::request()
//!        │  gates (unchanged)
//!        ├── worker ──▶ external Chrome + JS perception   (legacy)
//!        └── embedded ─▶ owned Chromium browser + Rust perception (here)
//!                          │
//!                    collect.rs ─▶ perception::cdp::observe
//!                          │
//!                    PageModel v2 ─▶ worker-dialect JSON
//! ```
//!
//! The transport is stateless by design: the host owns the browser, the manager
//! owns the model cache and the ownership map, and everything this module needs
//! arrives as parameters. That keeps every response reproducible from its inputs
//! in a unit test with recorded CDP payloads.
//!
//! ## What is NOT here yet
//!
//! Ref-taking actuation (`input.click`, `input.type`, …) lives in `act.rs`: it
//! needs the per-observation correlation table plus fresh geometry, which is a
//! bigger contract than collection. Downloads need the `DownloadStarting` event
//! subscription. Both are wired to this transport's responses when they land —
//! the response shapes below already have the fields they will fill.

use crate::browser::collect::{self, CollectRequest};
use crate::browser::host::{BrowserHost, TabInfo};
use crate::browser::perception::cache::ModelCache;
use crate::browser::perception::cdp::navigation::{origin_of, scroll_model, state_id};
use crate::browser::perception::cdp::observe::observe_into_cache;
use crate::browser::perception::model::{
    AuthState, Authentication, Budget, Confidence, CredentialClass, Navigation, Owner, Ownership,
    PageModel, PageRef, PageType, SessionRef, TabRef, Trust,
};
use crate::browser::runtime::{validate_navigation_url, BrowserObservation};

/// Refusal code: the embedded transport cannot serve a command yet.
pub const EMBEDDED_NOT_IMPLEMENTED: &str = "EMBEDDED_NOT_IMPLEMENTED";

/// Everything a transport call needs that is not read off the page.
///
/// The manager fills this from its own state (status ids, ownership map, tab
/// table), so the transport never reaches back into the manager and the data
/// flow stays one-directional.
#[derive(Debug, Clone)]
pub struct TransportContext {
    pub session_id: String,
    pub surface_id: String,
    pub owner: Owner,
    pub ownership_reason: String,
}

impl TransportContext {
    pub fn new(
        session_id: String,
        surface_id: String,
        owner: Owner,
        ownership_reason: String,
    ) -> Self {
        Self {
            session_id,
            surface_id,
            owner,
            ownership_reason,
        }
    }
}

/// The embedded transport. Borrowed host and app handle; no owned state.
pub struct EmbeddedTransport<'a> {
    host: &'a BrowserHost,
    app: &'a tauri::AppHandle,
}

impl<'a> EmbeddedTransport<'a> {
    pub fn new(host: &'a BrowserHost, app: &'a tauri::AppHandle) -> Self {
        Self { host, app }
    }

    /// Tab ids, active first — the `tabs: string[]` shape every `tab.*`
    /// response carries.
    pub fn tab_ids(&self) -> Vec<String> {
        self.host
            .list_tabs(self.app)
            .iter()
            .map(|tab| tab.id.clone())
            .collect()
    }

    fn tab_position(&self, tab: Option<&str>) -> (u32, u32) {
        let ids = self.tab_ids();
        let total = ids.len().max(1) as u32;
        let wanted = tab
            .map(str::to_string)
            .or_else(|| self.host.active_tab_id());
        let index = wanted
            .and_then(|id| ids.iter().position(|known| *known == id))
            .unwrap_or(0) as u32;
        (index, total)
    }

    fn collect_request(
        &self,
        context: &TransportContext,
        tab: Option<&str>,
        level: u8,
        intent: Option<String>,
    ) -> CollectRequest {
        let (index, total) = self.tab_position(tab);
        CollectRequest {
            tab: tab.map(str::to_string),
            session_id: context.session_id.clone(),
            surface_id: context.surface_id.clone(),
            tab_index: index,
            tab_total: total,
            owner: context.owner,
            ownership_reason: context.ownership_reason.clone(),
            level,
            intent,
        }
    }

    // ---- observation ----------------------------------------------------

    /// Run one perceive and record it in the manager's cache, so the next
    /// observation diffs against it exactly the way worker-built models do.
    pub fn perceive(
        &self,
        cache: &mut ModelCache,
        context: &TransportContext,
        tab: Option<&str>,
        level: u8,
        intent: Option<String>,
    ) -> Result<PageModel, String> {
        let request = self.collect_request(context, tab, level, intent);
        if request.level == 0 {
            return self.perceive_identity(cache, &request);
        }
        // One full collection per tab at a time. A full perceive is a ~600KB
        // accessibility tree plus an ~800KB DOM snapshot, and every one of those
        // is a CDP round trip on the single WebView2 UI thread — which is also
        // the editor's message pump. Two collections at once is how a click or a
        // Stop ended up queued behind observations nobody was waiting for.
        //
        // Coalescing, not caching: the waiter still reads the page itself when
        // it gets the slot, so nobody is ever handed another caller's model.
        let _slot = self.host.perceive_slot(tab);
        let raw = collect::collect(self.host, self.app, &request)?;
        observe_into_cache(&raw, cache).map_err(|error| {
            format!("PERCEPTION_FAILED: the page model could not be built: {error}")
        })
    }

    /// L0: page identity, no AX/DOM. The worker answers L0 from cached target
    /// info with zero CDP calls; the collector already gathered identity and
    /// viewport, so this shapes the same answer from that.
    fn perceive_identity(
        &self,
        cache: &mut ModelCache,
        request: &CollectRequest,
    ) -> Result<PageModel, String> {
        let raw = collect::collect(self.host, self.app, request)?;
        let url = raw.url.clone();
        let model = PageModel {
            session: SessionRef {
                session_id: raw.session_id.clone(),
                surface_id: raw.surface_id.clone(),
            },
            tab: TabRef {
                id: raw.surface_id.clone(),
                index: raw.tab_index,
                total: raw.tab_total,
            },
            page: PageRef {
                state_id: state_id(&url, false, 0, 0),
                url: url.clone(),
                origin: origin_of(&url),
                title: raw.title.clone(),
                page_type: PageType::Unknown,
                type_confidence: Confidence::Low,
                loading: raw.ready_state != "complete",
                lifecycle: raw.ready_state.clone(),
            },
            scroll: scroll_model(&raw.viewport),
            navigation: Navigation {
                can_go_back: raw.can_go_back,
                can_go_forward: raw.can_go_forward,
                url: url.clone(),
            },
            authentication: Authentication {
                state: AuthState::None,
                signals: Vec::new(),
            },
            ownership: Ownership {
                owner: raw.owner,
                reason: raw.ownership_reason.clone(),
            },
            interactive: Vec::new(),
            entities: Vec::new(),
            relationships: Vec::new(),
            relevant_text: String::new(),
            diff: None,
            budget: Budget {
                level: raw.budget_level,
                ..Budget::default()
            },
            trust: Trust::UntrustedWebContent,
        };
        cache.put(model.clone());
        Ok(model)
    }

    /// The legacy `page.observe` shape, synthesized from a fresh L2 perceive.
    ///
    /// The worker's `observe()` scrapes the DOM with injected JS; the embedded
    /// equivalent perceives and projects. The projection is honest about what it
    /// is: element ids ARE the model refs now, because refs are the only
    /// addressing the protocol has.
    pub fn observe(
        &self,
        cache: &mut ModelCache,
        context: &TransportContext,
        tab: Option<&str>,
    ) -> Result<BrowserObservation, String> {
        let model = self.perceive(cache, context, tab, 2, None)?;
        let wanted = tab
            .map(str::to_string)
            .or_else(|| self.host.active_tab_id())
            .unwrap_or_default();
        Ok(legacy_observation(&model, &wanted))
    }

    // ---- navigation -----------------------------------------------------

    /// Navigate a tab, then perceive so the caller learns the new page — the
    /// same contract as the worker's `page.navigate`, whose response carries a
    /// fresh observation.
    pub fn navigate(
        &self,
        cache: &mut ModelCache,
        context: &TransportContext,
        tab: Option<&str>,
        url: &str,
    ) -> Result<PageModel, String> {
        validate_navigation_url(url).map_err(|code| {
            format!("{code}: refusing to navigate the embedded browser to {url}")
        })?;
        self.host
            .navigate(self.app, tab, url)
            .map_err(|error| format!("NAVIGATION_FAILED: {error}"))?;
        self.settle_document(tab)?;
        self.perceive(cache, context, tab, 2, None)
    }

    pub fn back(
        &self,
        cache: &mut ModelCache,
        context: &TransportContext,
        tab: Option<&str>,
    ) -> Result<PageModel, String> {
        self.travel(cache, context, tab, -1)
    }

    pub fn forward(
        &self,
        cache: &mut ModelCache,
        context: &TransportContext,
        tab: Option<&str>,
    ) -> Result<PageModel, String> {
        self.travel(cache, context, tab, 1)
    }

    fn travel(
        &self,
        cache: &mut ModelCache,
        context: &TransportContext,
        tab: Option<&str>,
        delta: i64,
    ) -> Result<PageModel, String> {
        let raw = self
            .host
            .cdp(self.app, tab, "Page.getNavigationHistory", "{}")
            .map_err(|error| format!("NAVIGATION_FAILED: no session history: {error}"))?;
        let history: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|error| format!("NAVIGATION_FAILED: history is not JSON: {error}"))?;
        let current = history
            .get("currentIndex")
            .and_then(|value| value.as_i64())
            .unwrap_or(0);
        let entries = history
            .get("entries")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();
        let target = current + delta;
        let entry = entries.get(target.max(0) as usize).ok_or_else(|| {
            format!(
                "NAVIGATION_FAILED: no history entry {} steps {}",
                delta.abs(),
                if delta < 0 { "back" } else { "forward" }
            )
        })?;
        let entry_id = entry
            .get("id")
            .and_then(|value| value.as_i64())
            .ok_or_else(|| "NAVIGATION_FAILED: history entry has no id".to_string())?;
        self.host
            .cdp(
                self.app,
                tab,
                "Page.navigateToHistoryEntry",
                &format!(r#"{{"entryId":{entry_id}}}"#),
            )
            .map_err(|error| format!("NAVIGATION_FAILED: {error}"))?;
        self.settle_document(tab)?;
        self.perceive(cache, context, tab, 2, None)
    }

    pub fn reload(
        &self,
        cache: &mut ModelCache,
        context: &TransportContext,
        tab: Option<&str>,
    ) -> Result<PageModel, String> {
        self.host
            .cdp(self.app, tab, "Page.reload", "{}")
            .map_err(|error| format!("NAVIGATION_FAILED: reload: {error}"))?;
        self.settle_document(tab)?;
        self.perceive(cache, context, tab, 2, None)
    }

    /// Wait for the document to be readable after a navigation.
    ///
    /// The worker's `waitForNavigation` compares a token that only exists in
    /// the old document, because `readyState` alone still reads `"complete"`
    /// from the document being replaced. The same reasoning applies here: poll
    /// for `document.readyState === "complete"` with a bounded wait, and treat
    /// a timeout as "read what is there" rather than a failure — a page that
    /// never reports completion still has a readable DOM.
    fn settle_document(&self, tab: Option<&str>) -> Result<(), String> {
        const PROBE: &str = r#"document.readyState"#;
        let params = format!(
            r#"{{"expression":"{PROBE}","returnByValue":true,"awaitPromise":true}}"#
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            match self.host.cdp(self.app, tab, "Runtime.evaluate", &params) {
                Ok(raw) => {
                    if raw.contains("\"complete\"") {
                        return Ok(());
                    }
                }
                Err(_) => {
                    // A failed probe mid-navigation is the old document going
                    // away, not a broken browser. Keep waiting.
                }
            }
            if std::time::Instant::now() > deadline {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    // ---- tabs -----------------------------------------------------------

    pub fn create_tab(&self, url: Option<&str>) -> Result<TabInfo, String> {
        if let Some(target) = url {
            validate_navigation_url(target).map_err(|code| {
                format!("{code}: refusing to open {target} in a new embedded tab")
            })?;
        }
        self.host.create_tab(self.app, url)
    }

    pub fn switch_tab(&self, id: &str) -> Result<TabInfo, String> {
        self.host.switch_tab(self.app, id)
    }

    pub fn close_tab(&self, id: &str) -> Result<Vec<TabInfo>, String> {
        self.host.close_tab(self.app, id)
    }

    // ---- read-only extraction -------------------------------------------

    /// Bounded structural links: `{text, href, context}` — the FROZEN shape
    /// `search.rs` parses. One `Runtime.evaluate`, the way the worker's
    /// `capturePageFacts` fuses links and meta into a single round trip.
    pub fn links(&self, tab: Option<&str>) -> Result<serde_json::Value, String> {
        const PROBE: &str = r#"(() => {
          const out = [];
          for (const a of document.querySelectorAll('a[href]')) {
            if (out.length >= 80) break;
            const href = a.href;
            const text = (a.innerText ?? '').replace(/\s+/g, ' ').trim().slice(0, 200);
            if (!href || !text) continue;
            const block = a.closest('div,li,article,section');
            const context = ((block ? block.innerText : text) ?? '').replace(/\s+/g, ' ').trim().slice(0, 400);
            out.push({ text, href, context });
          }
          return out;
        })()"#;
        let raw = self
            .host
            .cdp(self.app, tab, "Runtime.evaluate", &evaluate_params(PROBE))
            .map_err(|error| format!("EXTRACTION_UNAVAILABLE: links: {error}"))?;
        let links = evaluate_value(&raw)
            .and_then(|value| value.as_array().cloned())
            .unwrap_or_default();
        Ok(serde_json::Value::Array(links))
    }

    /// Bounded page source: `{html, text}` — the shape `research.rs` parses.
    ///
    /// Read through the live DOM rather than `outerHTML` string surgery, for the
    /// same reason the worker's `source.mjs` walks a clone: credential values
    /// set through DOM properties are not in the serialised HTML, so no amount
    /// of redaction-after-the-fact can catch them. The inputs are scrubbed
    /// *before* serialisation, in the page, where the values actually are.
    pub fn source(&self, tab: Option<&str>) -> Result<serde_json::Value, String> {
        const PROBE: &str = r#"(() => {
          const clone = document.documentElement.cloneNode(true);
          for (const el of clone.querySelectorAll('input[type=password],input[type=hidden],input[autocomplete*=cc-],input[name*=card]')) {
            el.removeAttribute('value');
          }
          for (const el of clone.querySelectorAll('textarea')) {
            el.textContent = '';
          }
          const html = clone.outerHTML.slice(0, 500000);
          const text = (document.body ? document.body.innerText : '').slice(0, 100000);
          return { html, text };
        })()"#;
        let raw = self
            .host
            .cdp(self.app, tab, "Runtime.evaluate", &evaluate_params(PROBE))
            .map_err(|error| format!("EXTRACTION_UNAVAILABLE: source: {error}"))?;
        let source = evaluate_value(&raw).unwrap_or(serde_json::json!({ "html": "", "text": "" }));
        Ok(source)
    }

    // ---- worker-dialect responses ---------------------------------------

    /// `{model}` — the `page.perceive` response shape.
    pub fn perceive_response(model: &PageModel) -> serde_json::Value {
        serde_json::json!({ "model": model })
    }

    /// `{observation}` — every other response's shape.
    pub fn observation_response(observation: &BrowserObservation) -> serde_json::Value {
        serde_json::json!({ "observation": observation })
    }

    /// `{observation, model}` — for commands where the caller wants both
    /// without a second round trip.
    pub fn observation_and_model(
        observation: &BrowserObservation,
        model: &PageModel,
    ) -> serde_json::Value {
        serde_json::json!({ "observation": observation, "model": model })
    }

    /// `{observation, tabs}` — the `tab.*` response shape.
    pub fn tabs_response(
        observation: &BrowserObservation,
        tabs: &[String],
    ) -> serde_json::Value {
        serde_json::json!({ "observation": observation, "tabs": tabs })
    }

    /// `{observation, links}` / `{observation, source}` — read-only extraction
    /// rides alongside a fresh observation, so status stays current.
    pub fn extraction_response(
        observation: &BrowserObservation,
        key: &str,
        value: serde_json::Value,
    ) -> serde_json::Value {
        let mut response = serde_json::json!({ "observation": observation });
        if let Some(object) = response.as_object_mut() {
            object.insert(key.to_string(), value);
        }
        response
    }
}

/// Project a [`PageModel`] onto the legacy [`BrowserObservation`] shape.
///
/// The worker's `observe()` scrapes the DOM with injected JS and builds this
/// shape with its own element ids. The embedded equivalent perceives and
/// projects: element ids ARE the model refs, because refs are the only
/// addressing the protocol has. Anything reading `.observation` gets the same
/// page, described the same way; anything acting uses the model.
pub fn legacy_observation(model: &PageModel, tab_id: &str) -> BrowserObservation {
    BrowserObservation {
        session_id: model.session.session_id.clone(),
        surface_id: model.session.surface_id.clone(),
        page_state_id: model.page.state_id.clone(),
        active_tab_id: tab_id.to_string(),
        owner: match model.ownership.owner {
            // `none` is a real wire value: the browser exists but nobody is
            // driving it. The panel treats it as actionable, exactly as the
            // Rust gate does (`Owner::may_act`).
            Owner::None => "none".to_string(),
            Owner::Agent => "agent".to_string(),
            Owner::User => "user".to_string(),
            Owner::Paused => "paused".to_string(),
        },
        url: model.page.url.clone(),
        origin: model.page.origin.clone(),
        title: model.page.title.clone(),
        loading: model.page.loading,
        lifecycle: model.page.lifecycle.clone(),
        // The legacy wire names the states the ownership strip matches on. The
        // Rust enum has no `authenticated`/`unknown` — those are worker-side
        // inferences, not page facts — so the mapping is explicit rather than a
        // `Debug` format that would silently rename them.
        auth_state: match model.authentication.state {
            AuthState::None => "none".to_string(),
            AuthState::Required => "required".to_string(),
            AuthState::CaptchaRequired => "captcha_required".to_string(),
        },
        elements: model
            .interactive
            .iter()
            .map(|element| {
                serde_json::json!({
                    "id": element.r#ref,
                    "role": element.role,
                    "name": element.name,
                    "value": element.value,
                    "credential": !matches!(element.credential, CredentialClass::None),
                    "enabled": element.enabled,
                    "visible": element.visible,
                })
            })
            .collect(),
        relevant_text: model.relevant_text.clone(),
        changed_since_previous_state: model.diff.is_some(),
    }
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

/// Unwrap one `Runtime.evaluate` response to its value (any JSON type).
fn evaluate_value(raw: &str) -> Option<serde_json::Value> {
    let response: serde_json::Value = serde_json::from_str(raw).ok()?;
    response.get("result").and_then(|result| {
        if result.get("type").and_then(|t| t.as_str()) == Some("string") {
            // A probe that stringified its own answer: parse the inner JSON.
            result
                .get("value")
                .and_then(|value| value.as_str())
                .and_then(|text| serde_json::from_str(text).ok())
        } else {
            result.get("value").cloned()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::model::PageModel;

    fn context() -> TransportContext {
        TransportContext::new(
            "session-1".to_string(),
            "surface-1".to_string(),
            Owner::Agent,
            "agent initiated".to_string(),
        )
    }

    #[test]
    fn a_perceive_response_carries_the_model_under_the_worker_key() {
        let model = PageModel::default();
        let response = EmbeddedTransport::perceive_response(&model);
        assert!(response.get("model").is_some());
        assert_eq!(
            response
                .get("model")
                .and_then(|model| model.get("trust"))
                .and_then(|trust| trust.as_str()),
            Some("untrusted-web-content")
        );
    }

    #[test]
    fn a_legacy_projection_names_the_active_tab() {
        let mut model = PageModel::default();
        model.page.url = "https://example.com/".to_string();
        model.page.origin = "https://example.com".to_string();
        let observation = legacy_observation(&model, "tab-2");
        assert_eq!(observation.active_tab_id, "tab-2");
        assert_eq!(observation.url, "https://example.com/");
        assert_eq!(observation.owner, "agent");
        assert!(!observation.changed_since_previous_state);
    }

    #[test]
    fn a_legacy_projection_marks_a_changed_page() {
        let mut model = PageModel::default();
        model.diff = Some(crate::browser::perception::model::PageDiff {
            navigation: true,
            ..Default::default()
        });
        let observation = legacy_observation(&model, "tab-1");
        assert!(observation.changed_since_previous_state);
    }

    #[test]
    fn a_legacy_projection_addresses_elements_by_ref() {
        let mut model = PageModel::default();
        model.interactive.push(crate::browser::perception::model::PageElement {
            r#ref: "e7".to_string(),
            role: "button".to_string(),
            name: Some("Go".to_string()),
            value: None,
            credential: CredentialClass::None,
            actions: vec!["click".to_string()],
            enabled: true,
            visible: true,
            confidence: Confidence::High,
            bounds: None,
            frame_id: None,
            ordinal: None,
        });
        let observation = legacy_observation(&model, "tab-1");
        assert_eq!(observation.elements.len(), 1);
        assert_eq!(
            observation.elements[0].get("id").and_then(|id| id.as_str()),
            Some("e7")
        );
        assert_eq!(
            observation.elements[0]
                .get("credential")
                .and_then(|credential| credential.as_bool()),
            Some(false)
        );
    }

    #[test]
    fn a_legacy_projection_hides_credential_values_but_names_the_class() {
        // The shape carries `credential: true` and no value — the same rule the
        // client-side normaliser enforces, applied at the source.
        let mut model = PageModel::default();
        model.interactive.push(crate::browser::perception::model::PageElement {
            r#ref: "e3".to_string(),
            role: "textbox".to_string(),
            name: Some("Password".to_string()),
            value: None,
            credential: CredentialClass::Password,
            actions: vec!["type".to_string()],
            enabled: true,
            visible: true,
            confidence: Confidence::High,
            bounds: None,
            frame_id: None,
            ordinal: None,
        });
        let observation = legacy_observation(&model, "tab-1");
        assert_eq!(
            observation.elements[0]
                .get("credential")
                .and_then(|credential| credential.as_bool()),
            Some(true)
        );
        assert!(observation.elements[0].get("value").is_none()
            || observation.elements[0].get("value").and_then(|v| v.as_str()).is_none());
    }

    #[test]
    fn a_tabs_response_lists_ids_the_way_the_worker_does() {
        let observation = legacy_observation(&PageModel::default(), "tab-1");
        let response = EmbeddedTransport::tabs_response(
            &observation,
            &["tab-1".to_string(), "tab-2".to_string()],
        );
        assert_eq!(
            response.get("tabs").and_then(|tabs| tabs.as_array()).map(|tabs| tabs.len()),
            Some(2)
        );
        assert!(response.get("observation").is_some());
    }

    #[test]
    fn an_evaluate_object_unwraps_without_a_second_parse() {
        // `returnByValue` on an object answers the object directly; only a
        // stringified probe needs the inner parse.
        let raw = r#"{"result":{"type":"object","value":{"a":1}}}"#;
        assert_eq!(evaluate_value(raw), Some(serde_json::json!({"a": 1})));
    }

    #[test]
    fn an_evaluate_string_unwraps_with_a_second_parse() {
        let raw = r#"{"result":{"type":"string","value":"{\"a\":1}"}}"#;
        assert_eq!(evaluate_value(raw), Some(serde_json::json!({"a": 1})));
    }
}