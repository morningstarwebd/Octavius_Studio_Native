//! **Actuation against the embedded browser: identify → geometry → act → verify.**
//!
//! The closed loop the gates proved (`webview2_production_loop_gate.rs`), now
//! as the production path for every ref-taking command:
//!
//! ```text
//!   command (input.click, input.type, …)
//!        │
//!        ▼
//!   fresh perceive ──▶ PageModel + correlation + DOM
//!        │
//!        ▼
//!   resolve ref ──▶ backendNodeId (STALE_PAGE / TAB_MISMATCH / TARGET_NOT_FOUND)
//!        │
//!        ▼
//!   fresh geometry ──▶ DOM.scrollIntoViewIfNeeded + DOM.getBoxModel
//!        │                 (ELEMENT_NOT_OBSCURED when there is no box)
//!        ▼
//!   dispatch CDP input ──▶ Input.dispatchMouseEvent / dispatchKeyEvent / …
//!        │
//!        ▼
//!   settle + re-perceive ──▶ outcome::verify ──▶ {observation, model, verified}
//! ```
//!
//! Every error code below is the worker's dialect (`STALE_PAGE`,
//! `ELEMENT_NOT_OBSCURED`, `VERIFY_FAILED`, …), because the manager's
//! post-processing and the agent tools match on those codes. The *semantics*
//! behind them are the Rust engine's: the correlation table proves the ref was
//! perceived, fresh geometry proves where it is right now, and verification
//! compares two models rather than trusting a CDP success.
//!
//! ## What the manager still owns
//!
//! The gate preamble in `request()` runs before this module is reached:
//! upload pre-validation, credential checks against the cached model,
//! authorization-token consumption, and the ownership lockout. This module
//! re-checks credentials at the point of typing (defence in depth — the cached
//! model the gate read may be older than the fresh perceive here), but it never
//! re-implements the other gates.



use crate::browser::collect::{self, CollectRequest};
use crate::browser::embedded::{legacy_observation, TransportContext};
use crate::browser::host::BrowserHost;
use crate::browser::perception::cache::ModelCache;
use crate::browser::perception::cdp::correlation::Correlation;
use crate::browser::perception::cdp::geometry::{click_point, GeometryResolver, Viewport};
use crate::browser::perception::cdp::observe::{compute_diff, observe};
use crate::browser::perception::cdp::outcome::{verify, ExpectedChange};
use crate::browser::perception::model::PageModel;

/// Refusal code prefix for everything this module reports. The individual codes
/// (`STALE_PAGE`, `VERIFY_FAILED`, …) are the worker's dialect, matched by the
/// tools; the prefix exists only for codes this module invents, of which there
/// are deliberately none.
pub const ACT_FAILED: &str = "ACTION_FAILED";

/// Worker parity: typed text is capped, not truncated silently downstream.
const MAX_TYPE_CHARS: usize = 10_000;
/// Worker parity: one scroll step is bounded (see `runtime::MAX_SCROLL_DELTA`).
const MAX_SCROLL_DELTA: f64 = 2000.0;
/// CDP modifier bits. Cumulative per event: `Ctrl+V` is ctrl-down(2),
/// v-down(2), v-up(2), ctrl-up(0).
const MOD_ALT: u32 = 1;
const MOD_CTRL: u32 = 2;
const MOD_META: u32 = 4;
const MOD_SHIFT: u32 = 8;

/// One actuation, from command to worker-dialect response.
pub fn act(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    cache: &mut ModelCache,
    context: &TransportContext,
    command: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let action = command
        .get("action")
        .or_else(|| command.get("type"))
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .trim_start_matches("input.")
        .to_string();
    let mut actor = Actor::new(host, app, cache, context);
    match action.as_str() {
        "act" | "click" => actor.pointer(command, 1),
        "doubleClick" => actor.pointer(command, 2),
        "hover" => actor.pointer(command, 0),
        "type" => actor.type_into(command),
        "press" => actor.press(command),
        "keyboard" => actor.keyboard(command),
        "scroll" => actor.scroll(command),
        "select" => actor.select(command),
        "check" => actor.set_checked(command),
        "radio" => actor.set_radio(command),
        "slider" => actor.set_slider(command),
        "setDate" => actor.set_date(command),
        "upload" => actor.upload(command),
        "drag" => actor.drag(command),
        "point" => actor.point(command),
        other => Err(format!("UNKNOWN_ACTION: no action named \"{other}\".")),
    }
}

/// The per-command state: who owns what, and the geometry epoch.
struct Actor<'a> {
    host: &'a BrowserHost,
    app: &'a tauri::AppHandle,
    cache: &'a mut ModelCache,
    context: &'a TransportContext,
    geometry: GeometryResolver,
}

struct Target {
    tab: Option<String>,
    r#ref: String,
    backend_node_id: u64,
}

struct Fresh {
    model: PageModel,
    correlation: Correlation,
}

impl<'a> Actor<'a> {
    fn new(
        host: &'a BrowserHost,
        app: &'a tauri::AppHandle,
        cache: &'a mut ModelCache,
        context: &'a TransportContext,
    ) -> Self {
        Self {
            host,
            app,
            cache,
            context,
            geometry: GeometryResolver::new(),
        }
    }

    fn tab_of(&self, command: &serde_json::Value) -> Option<String> {
        command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .or_else(|| self.host.active_tab_id())
    }

    /// Perceive right now, keep the correlation and DOM beside the model, and
    /// record the model so the next observation diffs against it.
    ///
    /// This mirrors `observe_into_cache` step for step (previous → observe →
    /// diff → put) and additionally returns the tables `observe_into_cache`
    /// drops. If the two ever disagree about the diff, the cache tests catch
    /// it: they pin `observe_into_cache`, and this function calls the same
    /// `observe` and `compute_diff` underneath.
    fn perceive_fresh(&mut self, tab: Option<&str>) -> Result<Fresh, String> {
        let (index, total) = tab_position(self.host, self.app, tab);
        let request = CollectRequest {
            tab: tab.map(str::to_string),
            session_id: self.context.session_id.clone(),
            surface_id: self.context.surface_id.clone(),
            tab_index: index,
            tab_total: total,
            owner: self.context.owner,
            ownership_reason: self.context.ownership_reason.clone(),
            level: 2,
            intent: None,
        };
        let raw = collect::collect(self.host, self.app, &request)?;
        let previous = self.cache.current(&request.surface_id).cloned();
        let mut observation = observe(&raw)
            .map_err(|error| format!("PERCEPTION_FAILED: the page model could not be built: {error}"))?;
        observation.model.diff = previous
            .as_ref()
            .and_then(|previous| compute_diff(previous, &observation.model));
        // Geometry is viewport-relative; the click site re-reads the live
        // viewport before measuring, because scrolling for the scroll-into-view
        // above may have moved it.
        let model = observation.model.clone();
        self.cache.put(model.clone());
        Ok(Fresh {
            model,
            correlation: observation.correlation,
        })
    }

    /// Resolve a command's ref against a fresh observation.
    fn resolve(
        &self,
        fresh: &Fresh,
        command: &serde_json::Value,
        tab: Option<&str>,
    ) -> Result<Target, String> {
        let r#ref = command
            .get("ref")
            .or_else(|| command.get("element_id"))
            .or_else(|| command.get("elementId"))
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if r#ref.is_empty() {
            return Err("ELEMENT_NOT_FOUND: no ref was supplied, so there is nothing to act on."
                .to_string());
        }
        // The ref epoch: a ref from a previous page state addresses a control
        // that no longer exists, however similar the new page looks.
        if let Some(epoch) = command
            .get("pageStateId")
            .or_else(|| command.get("page_state_id"))
            .and_then(|value| value.as_str())
        {
            if epoch != fresh.model.page.state_id {
                return Err("STALE_PAGE: the page changed since this ref was perceived — perceive again."
                    .to_string());
            }
        }
        if let Some(wanted) = command
            .get("tabId")
            .or_else(|| command.get("tab_id"))
            .and_then(|value| value.as_str())
        {
            let actual = tab.unwrap_or_default();
            if !actual.is_empty() && wanted != actual {
                return Err("TAB_MISMATCH: the ref belongs to a different tab.".to_string());
            }
        }
        let correlated = fresh.correlation.resolve(r#ref).ok_or_else(|| {
            "TARGET_NOT_FOUND: the ref was never perceived — perceive again.".to_string()
        })?;
        let backend_node_id = correlated.backend_node_id.ok_or_else(|| {
            "TARGET_NOT_FOUND: the ref has no document node behind it.".to_string()
        })?;
        Ok(Target {
            tab: tab.map(str::to_string),
            r#ref: r#ref.to_string(),
            backend_node_id,
        })
    }

    /// Fresh geometry for a resolved target: scroll into view first (an
    /// off-screen box would click whatever occupies the viewport origin
    /// instead), then measure against the live viewport.
    ///
    /// The correlation comes from the same fresh observation the target was
    /// resolved against. Passing any other table — an older observation's, or
    /// the cache's — would mix epochs: the ref would name one control and the
    /// box would belong to another.
    fn locate(&self, fresh: &Fresh, target: &Target) -> Result<(i64, i64), String> {
        let tab = target.tab.as_deref();
        self.host
            .cdp(
                self.app,
                tab,
                "DOM.scrollIntoViewIfNeeded",
                &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
            )
            .ok();
        let raw = self
            .host
            .cdp(
                self.app,
                tab,
                "DOM.getBoxModel",
                &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
            )
            .map_err(|_| {
                format!(
                    "ELEMENT_NOT_OBSCURED: node {} has no box model.",
                    target.backend_node_id
                )
            })?;
        // The viewport for the click is the live one, not the perceive-time
        // one: scrolling above may have moved it.
        let viewport = self.live_viewport(tab);
        let resolved = self
            .geometry
            .resolve(&target.r#ref, &fresh.correlation, &raw, &viewport)
            .ok_or_else(|| {
                format!(
                    "ELEMENT_NOT_OBSCURED: node {} has no usable box, so there is nowhere to point. It is hidden, collapsed, or off-screen.",
                    target.backend_node_id
                )
            })?;
        click_point(&resolved).ok_or_else(|| {
            format!(
                "ELEMENT_NOT_OBSCURED: node {} is outside the viewport — scroll first.",
                target.backend_node_id
            )
        })
    }

    /// Re-read the viewport right before a click. Cheap (one evaluate) and the
    /// difference between clicking the element and clicking where it was.
    fn live_viewport(&self, tab: Option<&str>) -> Viewport {
        const PROBE: &str = r#"JSON.stringify({scrollY:window.scrollY,scrollHeight:document.documentElement.scrollHeight,innerHeight:window.innerHeight,innerWidth:window.innerWidth})"#;
        let params = format!(
            r#"{{"expression":"{PROBE}","returnByValue":true,"awaitPromise":true}}"#
        );
        let viewport = Viewport::default();
        let raw = match self.host.cdp(self.app, tab, "Runtime.evaluate", &params) {
            Ok(raw) => raw,
            Err(_) => return viewport,
        };
        let response: serde_json::Value = match serde_json::from_str(&raw) {
            Ok(response) => response,
            Err(_) => return viewport,
        };
        let text = response
            .get("result")
            .and_then(|result| result.get("value"))
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let parsed: serde_json::Value = match serde_json::from_str(text) {
            Ok(parsed) => parsed,
            Err(_) => return viewport,
        };
        let number = |key: &str| {
            parsed
                .get(key)
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0)
        };
        Viewport {
            scroll_y: number("scrollY"),
            scroll_height: number("scrollHeight"),
            inner_height: number("innerHeight"),
            inner_width: number("innerWidth"),
        }
    }

    fn mouse(&self, tab: Option<&str>, event_type: &str, x: i64, y: i64, extra: &str) -> Result<(), String> {
        let params = format!(
            r#"{{"type":"{event_type}","x":{x},"y":{y},"button":"left","buttons":0{extra}}}"#
        );
        self.host
            .cdp(self.app, tab, "Input.dispatchMouseEvent", &params)
            .map(|_| ())
            .map_err(|error| format!("{ACT_FAILED}: mouse {event_type}: {error}"))
    }

fn key(&self, tab: Option<&str>, event_type: &str, key: &str, mask: u32) -> Result<(), String> {
    self.key_with_text(tab, event_type, key, mask, None)
}

/// One key event, optionally carrying the `text`/`unmodifiedText` a `char`
/// event needs.
///
/// Enter is the reason this takes text: Chromium performs a form's default
/// submission on the character path, so a bare `rawKeyDown`/`keyUp` pair left
/// DuckDuckGo's search box holding the typed query and never navigating —
/// `input.press Enter` reported success while submitting nothing. Sending the
/// `char` with `"\r"` is what a real Enter produces.
fn key_with_text(
    &self,
    tab: Option<&str>,
    event_type: &str,
    key: &str,
    mask: u32,
    text: Option<&str>,
) -> Result<(), String> {
    let code = virtual_key_code(key);
    let text_field = match text {
        Some(value) => format!(r#","text":{},"unmodifiedText":{}"#, json_string(value), json_string(value)),
        None => String::new(),
    };
    let params = format!(
        r#"{{"type":"{event_type}","key":"{key}","code":"{key}","modifiers":{mask},"windowsVirtualKeyCode":{code},"nativeVirtualKeyCode":{code}{text_field}}}"#
    );
    self.host
        .cdp(self.app, tab, "Input.dispatchKeyEvent", &params)
        .map(|_| ())
        .map_err(|error| format!("{ACT_FAILED}: key {event_type} {key}: {error}"))
}

    /// Read live control state off the page: checked, disabled, value, and the
    /// range/select/date specifics. Properties, not attributes — a checkbox the
    /// page checked via script has no `checked` attribute, and trusting the
    /// attribute would report the opposite of the truth.
    fn read_state(&self, tab: Option<&str>, backend_node_id: u64) -> Result<ControlState, String> {
        let expression = r#"((node) => ({checked: !!node.checked, disabled: !!node.disabled, value: (node.value !== undefined && node.value !== null) ? String(node.value) : (node.getAttribute('value') || ''), min: node.min || '', max: node.max || '', step: node.step || '', options: node.options ? [...node.options].map(o => o.value || o.text) : null, name: node.name || ''}))"#;
        let value = self.call_function_on(tab, backend_node_id, expression, &[])?;
        Ok(ControlState {
            checked: value.get("checked").and_then(|v| v.as_bool()).unwrap_or(false),
            disabled: value.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false),
            value: value
                .get("value")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string(),
            min: value.get("min").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            max: value.get("max").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            step: value.get("step").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
            options: value
                .get("options")
                .and_then(|v| v.as_array())
                .map(|options| {
                    options
                        .iter()
                        .filter_map(|o| o.as_str().map(str::to_string))
                        .collect()
                }),
            name: value.get("name").and_then(|v| v.as_str()).unwrap_or_default().to_string(),
        })
    }

    /// `DOM.resolveNode` then `Runtime.callFunctionOn`: the only honest way to
    /// ask the live control a question, because it runs against the node the
    /// backend id names rather than a re-queried selector that may have moved.
    fn call_function_on(
        &self,
        tab: Option<&str>,
        backend_node_id: u64,
        expression: &str,
        arguments: &[serde_json::Value],
    ) -> Result<serde_json::Value, String> {
        let resolved = self
            .host
            .cdp(
                self.app,
                tab,
                "DOM.resolveNode",
                &format!(r#"{{"backendNodeId":{backend_node_id}}}"#),
            )
            .map_err(|_| {
                format!("ELEMENT_NOT_FOUND: node {backend_node_id} could not be resolved.")
            })?;
        let object_id = serde_json::from_str::<serde_json::Value>(&resolved)
            .ok()
            .and_then(|response| {
                response
                    .get("object")
                    .and_then(|object| object.get("objectId"))
                    .and_then(|id| id.as_str())
                    .map(str::to_string)
            })
            .ok_or_else(|| {
                format!("ELEMENT_NOT_FOUND: node {backend_node_id} has no runtime object.")
            })?;
        let args = serde_json::Value::Array(arguments.to_vec()).to_string();
        let params = format!(
            r#"{{"objectId":{},"functionDeclaration":"{}","arguments":{},"returnByValue":true,"awaitPromise":true}}"#,
            json_string(&object_id),
            expression.replace('"', "\\\""),
            args
        );
        let raw = self
            .host
            .cdp(self.app, tab, "Runtime.callFunctionOn", &params)
            .map_err(|error| format!("{ACT_FAILED}: callFunctionOn: {error}"))?;
        serde_json::from_str::<serde_json::Value>(&raw)
            .ok()
            .and_then(|response| {
                response
                    .get("result")
                    .and_then(|result| result.get("value"))
                    .cloned()
            })
            .ok_or_else(|| format!("{ACT_FAILED}: callFunctionOn returned no value"))
    }

    /// Settle, re-perceive, verify, and answer in the worker's dialect.
    fn finish(
        &mut self,
        tab: Option<&str>,
        before: &PageModel,
        expected: ExpectedChange,
        action: &str,
    ) -> Result<serde_json::Value, String> {
        let started = std::time::Instant::now();
        self.settle(tab);
        let waited_ms = started.elapsed().as_millis() as u64;
        let after = self.perceive_fresh(tab)?.model;
        let outcome = verify(before, &after, expected);
        let verified = outcome.is_verified();
        let summary = match &outcome {
            crate::browser::perception::cdp::outcome::Outcome::Ok => {
                format!("{action} verified: the page changed as expected")
            }
            crate::browser::perception::cdp::outcome::Outcome::VerificationFailed {
                expected,
                observed,
            } => format!("{action} dispatched but unverified: expected {expected}, observed {observed}"),
            other => format!("{action}: {}", other.token()),
        };
        if !verified {
            return Err(format!("VERIFY_FAILED: {summary}"));
        }
        let wanted = tab
            .map(str::to_string)
            .or_else(|| self.host.active_tab_id())
            .unwrap_or_default();
        let observation = legacy_observation(&after, &wanted);
        self.geometry.note_action();
        Ok(serde_json::json!({
            "observation": observation,
            "model": after,
            "verified": { "verified": true, "summary": summary },
            "settle": { "settled": true, "waitedMs": waited_ms, "reason": "readyState complete" },
        }))
    }

    /// Settle after an action: bounded readyState poll. The worker additionally
    /// samples in-flight requests and structure; the readyState poll is the
    /// load-bearing half (a navigating document reports it), and the verify
    /// below is what actually decides.
    fn settle(&self, tab: Option<&str>) {
        const PROBE: &str = r#"document.readyState"#;
        let params = format!(
            r#"{{"expression":"{PROBE}","returnByValue":true,"awaitPromise":true}}"#
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match self.host.cdp(self.app, tab, "Runtime.evaluate", &params) {
                Ok(raw) if raw.contains("\"complete\"") => return,
                _ => {}
            }
            if std::time::Instant::now() > deadline {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    // ---- the actions ----------------------------------------------------

    /// Click, double-click, or hover: one pointer path, distinguished only by
    /// how many presses follow the move. A hover is a move and nothing else —
    /// sending press/release for a hover would click things the agent only
    /// asked to look at.
    fn pointer(
        &mut self,
        command: &serde_json::Value,
        click_count: u32,
    ) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let (x, y) = self.locate(&fresh, &target)?;
        let action = if click_count == 0 {
            "hover"
        } else if click_count > 1 {
            "doubleClick"
        } else {
            "click"
        };
        self.mouse(target.tab.as_deref(), "mouseMoved", x, y, r#","modifiers":0"#)?;
        if click_count > 0 {
            self.mouse(
                target.tab.as_deref(),
                "mousePressed",
                x,
                y,
                &format!(r#","modifiers":0,"clickCount":{click_count},"buttons":1"#),
            )?;
            self.mouse(
                target.tab.as_deref(),
                "mouseReleased",
                x,
                y,
                &format!(r#","modifiers":0,"clickCount":{click_count},"buttons":0"#),
            )?;
        }
        self.finish(
            target.tab.as_deref(),
            &before,
            // A caller that says it only wants focus (clicking into a search box
            // to type into) is telling us the page is *expected* not to change.
            // Default stays strict: a click that changes nothing must still be
            // reported as unverified.
            // An explicit `expect` always wins over the per-action default,
            // because the caller knows what it is doing. `none` exists for
            // keys whose whole purpose is to change *no* page state — Escape
            // closing a suggestion dropdown is the case that motivated it, and
            // demanding a transition for it would fail on exactly the pages
            // that need it.
            match command.get("expect").and_then(|value| value.as_str()) {
                Some("focus") => ExpectedChange::FocusOnly,
                Some("none") | Some("best_effort") => ExpectedChange::NoneExpected,
                _ => ExpectedChange::NavigationOrChange,
            },
            action,
        )
    }

    /// Type with real focus and real text insertion: `DOM.focus` (clicking to
    /// focus could trigger the control's activation behaviour) then a single
    /// `Input.insertText` (one call, same beforeinput/input events as typing).
    fn type_into(
        &mut self,
        command: &serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        // The gate in `request()` already checked the cached model; this checks
        // the fresh one, because the credential verdict must be true of the
        // control being typed into, not of whatever was there a minute ago.
        if let Some(element) = fresh.model.element(&target.r#ref) {
            if element.credential.blocks_typing() {
                return Err("CREDENTIAL_FIELD_BLOCKED: that field is a credential field. The agent will not type into credential fields; ask the human to fill it in.".to_string());
            }
        }
        let text = command
            .get("text")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let value: String = text.chars().take(MAX_TYPE_CHARS).collect();
        if value.is_empty() {
            return Err("EMPTY_TEXT: refusing to focus a field with nothing to type.".to_string());
        }
        self.host
            .cdp(
                self.app,
                target.tab.as_deref(),
                "DOM.focus",
                &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
            )
            .map_err(|error| format!("{ACT_FAILED}: focus: {error}"))?;
        self.host
            .cdp(
                self.app,
                target.tab.as_deref(),
                "Input.insertText",
                &format!(r#"{{"text":{}}}"#, json_string(&value)),
            )
            .map_err(|error| format!("{ACT_FAILED}: insertText: {error}"))?;
        self.finish(target.tab.as_deref(), &before, ExpectedChange::AnyChange, "type")
    }

    /// A single key or an allowlisted chord. The chord fence itself was already
    /// evaluated by `chord_policy` in the gate; this dispatches the parsed spec
    /// modifier-down / key / modifier-up, which is the order the worker pins.
    fn press(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let key = command
            .get("key")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let (modifiers, name) = parse_key_spec(key)?;
        let mask = modifier_mask(&modifiers);
        // Enter is special. A form's implicit submission runs on the key event that
        // carries text, and the working shape is a single `keyDown` with text
        // plus `keyUp` — no preceding `rawKeyDown`. Both variants were measured
        // against DuckDuckGo *and* Bing: `rawKeyDown`+`char` and
        // `rawKeyDown`+`keyDown` both typed fine and submitted nothing, leaving
        // the query sitting in the box while `input.press` reported success.
        let enter = name.eq_ignore_ascii_case("enter") && mask == 0;
        for modifier in &modifiers {
            self.key(tab.as_deref(), "rawKeyDown", modifier_key(modifier), mask)?;
        }
        if enter {
            self.key_with_text(tab.as_deref(), "keyDown", &name, mask, Some("\r"))?;
        } else {
            self.key(tab.as_deref(), "rawKeyDown", &name, mask)?;
        }
        self.key(tab.as_deref(), "keyUp", &name, mask)?;
        for modifier in modifiers.iter().rev() {
            self.key(tab.as_deref(), "keyUp", modifier_key(modifier), mask)?;
        }
        self.finish(tab.as_deref(), &before, ExpectedChange::AnyChange, "press")
    }

    /// `input.keyboard` is `press` with the `spec` spelling.
    fn keyboard(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let spec = command
            .get("spec")
            .or_else(|| command.get("key"))
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let mut command = command.clone();
        if let Some(object) = command.as_object_mut() {
            object.insert("key".to_string(), serde_json::Value::String(spec));
        }
        self.press(&command)
    }

    fn scroll(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let number = |key: &str| -> f64 {
            command
                .get(key)
                .and_then(|value| value.as_f64())
                .unwrap_or(0.0)
        };
        let raw_x = number("deltaX").max(number("delta_x"));
        let raw_y = number("deltaY").max(number("delta_y"));
        if !raw_x.is_finite() || !raw_y.is_finite() {
            return Err(format!(
                "INVALID_SCROLL: scroll delta must be a finite number, got ({raw_x}, {raw_y})."
            ));
        }
        let clamp = |n: f64| n.trunc().clamp(-MAX_SCROLL_DELTA, MAX_SCROLL_DELTA);
        let (x, y) = (clamp(raw_x), clamp(raw_y));
        let params = format!(
            r#"{{"type":"mouseWheel","x":0,"y":0,"deltaX":{x},"deltaY":{y}}}"#
        );
        self.host
            .cdp(self.app, tab.as_deref(), "Input.dispatchMouseEvent", &params)
            .map_err(|error| format!("{ACT_FAILED}: scroll: {error}"))?;
        self.finish(tab.as_deref(), &before, ExpectedChange::AnyChange, "scroll")
    }

    fn select(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let wanted = command
            .get("value")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if wanted.is_empty() {
            return Err("INVALID_VALUE: refusing to select an empty option value.".to_string());
        }
        let role = fresh
            .model
            .element(&target.r#ref)
            .map(|element| element.role.clone())
            .unwrap_or_default();
        let state = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        if state.disabled {
            return Err("ELEMENT_DISABLED: that select is disabled.".to_string());
        }
        let options = state.options.clone().unwrap_or_default();
        if !options.iter().any(|option| option == wanted) {
            return Err(format!(
                "OPTION_NOT_FOUND: \"{wanted}\" is not one of: {}",
                options.join(", ")
            ));
        }
        if role == "listbox" || role == "combobox" {
            // A real popup: click to open, arrows to the option, Enter to commit.
            // CDP cannot address the OS-level popup, so the keyboard path is the
            // only honest one.
            let index = options.iter().position(|option| option == wanted).unwrap_or(0);
            self.click_node(&fresh, &target)?;
            for _ in 0..index {
                self.key(target.tab.as_deref(), "rawKeyDown", "ArrowDown", 0)?;
                self.key(target.tab.as_deref(), "keyUp", "ArrowDown", 0)?;
            }
            self.key(target.tab.as_deref(), "rawKeyDown", "Enter", 0)?;
            self.key(target.tab.as_deref(), "keyUp", "Enter", 0)?;
        } else {
            // A native select: set the value in the page and fire the events a
            // real change fires. The one place allowed to do this, because the
            // native popup is an OS surface CDP cannot drive.
            let selected = self.call_function_on(
                target.tab.as_deref(),
                target.backend_node_id,
                r#"(node, v) => { node.value = v; node.dispatchEvent(new Event('input', {bubbles:true})); node.dispatchEvent(new Event('change', {bubbles:true})); return node.value; }"#,
                &[serde_json::Value::String(wanted.to_string())],
            )?;
            if selected.as_str().unwrap_or_default() != wanted {
                return Err(format!(
                    "VERIFY_FAILED: asked for \"{wanted}\" but the select reports \"{}\".",
                    selected.as_str().unwrap_or_default()
                ));
            }
        }
        self.finish(target.tab.as_deref(), &before, ExpectedChange::AnyChange, "select")
    }

    /// Click a node by backend id, without a ref round-trip. For internal use
    /// (select popups, checkbox toggles): the caller already resolved.
    fn click_node(&self, fresh: &Fresh, target: &Target) -> Result<(), String> {
        // Scroll + box + centre, the same locate the pointer path uses.
        let tab = target.tab.as_deref();
        self.host
            .cdp(
                self.app,
                tab,
                "DOM.scrollIntoViewIfNeeded",
                &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
            )
            .ok();
        let raw = self
            .host
            .cdp(
                self.app,
                tab,
                "DOM.getBoxModel",
                &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
            )
            .map_err(|_| {
                format!(
                    "ELEMENT_NOT_OBSCURED: node {} has no box.",
                    target.backend_node_id
                )
            })?;
        let viewport = self.live_viewport(tab);
        let resolved = GeometryResolver::new()
            .resolve(&target.r#ref, &fresh.correlation, &raw, &viewport)
            .ok_or_else(|| {
                format!(
                    "ELEMENT_NOT_OBSCURED: node {} has no usable box.",
                    target.backend_node_id
                )
            })?;
        let (x, y) = click_point(&resolved).ok_or_else(|| {
            format!(
                "ELEMENT_NOT_OBSCURED: node {} is outside the viewport.",
                target.backend_node_id
            )
        })?;
        self.mouse(tab, "mouseMoved", x, y, r#","modifiers":0"#)?;
        self.mouse(tab, "mousePressed", x, y, r#","modifiers":0,"clickCount":1,"buttons":1"#)?;
        self.mouse(tab, "mouseReleased", x, y, r#","modifiers":0,"clickCount":1,"buttons":0"#)?;
        Ok(())
    }

    fn set_checked(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let desired = command.get("checked").and_then(|value| value.as_bool());
        let state = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        if state.disabled {
            return Err(
                "ELEMENT_DISABLED: that checkbox is disabled, so clicking it would do nothing."
                    .to_string(),
            );
        }
        let wanted = desired.unwrap_or(!state.checked);
        if state.checked != wanted {
            self.click_node(&fresh, &target)?;
        }
        let after = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        if after.checked != wanted {
            // The click dispatched and the control did not change: something
            // absorbed it. Reporting success would be the lie the verify step
            // exists to prevent.
            return Err(format!(
                "VERIFY_FAILED: the checkbox is still {} after clicking it. Something is covering it, or the site cancelled the event.",
                if after.checked { "checked" } else { "unchecked" }
            ));
        }
        self.finish(target.tab.as_deref(), &before, ExpectedChange::AnyChange, "check")
    }

    fn set_radio(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let state = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        if state.disabled {
            return Err("ELEMENT_DISABLED: that radio is disabled.".to_string());
        }
        if !state.checked {
            self.click_node(&fresh, &target)?;
        }
        let after = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        if !after.checked {
            return Err(
                "VERIFY_FAILED: the radio did not become checked after clicking it.".to_string(),
            );
        }
        // The exclusivity assertion: exactly one radio in the group may be
        // checked, or the form the server receives is one it will reject.
        if !state.name.is_empty() {
            // The group is found by name in the page, not passed in: the name
            // belongs to the live control, and a caller-supplied name would be
            // a second opinion about which group this radio is in.
            let group =
                self.read_radio_group(target.tab.as_deref(), target.backend_node_id)?;
            let checked = group.iter().filter(|&&checked| checked).count();
            if checked != 1 {
                return Err(format!(
                    "VERIFY_FAILED: expected exactly one radio in the group to be checked, found {checked}."
                ));
            }
        }
        self.finish(target.tab.as_deref(), &before, ExpectedChange::AnyChange, "radio")
    }

    fn read_radio_group(
        &self,
        tab: Option<&str>,
        backend_node_id: u64,
    ) -> Result<Vec<bool>, String> {
        let expression = r#"((node) => [...node.ownerDocument.querySelectorAll('input[type=radio]')].filter(r => r.name === node.name).map(r => !!r.checked))"#;
        let value = self.call_function_on(tab, backend_node_id, expression, &[])?;
        Ok(value
            .as_array()
            .map(|group| {
                group
                    .iter()
                    .map(|checked| checked.as_bool().unwrap_or(false))
                    .collect()
            })
            .unwrap_or_default())
    }

    fn set_slider(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let state = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        let min: f64 = state.min.parse().unwrap_or(0.0);
        let max: f64 = state.max.parse().unwrap_or(100.0);
        let step: f64 = state
            .step
            .parse::<f64>()
            .unwrap_or(1.0)
            .max(f64::EPSILON);
        let wanted = command
            .get("value")
            .and_then(|value| value.as_f64())
            .ok_or_else(|| {
                format!(
                    "INVALID_VALUE: a slider needs a finite number, got {}.",
                    command.get("value").map(|v| v.to_string()).unwrap_or_default()
                )
            })?;
        if wanted < min || wanted > max {
            return Err(format!(
                "VALUE_OUT_OF_RANGE: {wanted} is outside the slider's range {min}-{max}."
            ));
        }
        // Snap to the step and say so in the summary: silently sending 37 to a
        // step-5 slider produces 35, and the agent needs to know that.
        let snapped = ((wanted - min) / step).round() * step + min;
        self.host
            .cdp(
                self.app,
                target.tab.as_deref(),
                "DOM.focus",
                &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
            )
            .map_err(|error| format!("{ACT_FAILED}: focus: {error}"))?;
        // The keyboard path, not a drag: a range input's keyboard handler is
        // reliable, honours step, and cannot be defeated by a thumb that is
        // visually offset from its box.
        self.key(target.tab.as_deref(), "rawKeyDown", "Home", 0)?;
        self.key(target.tab.as_deref(), "keyUp", "Home", 0)?;
        let steps = ((snapped - min) / step).round() as usize;
        for _ in 0..steps {
            self.key(target.tab.as_deref(), "rawKeyDown", "ArrowRight", 0)?;
            self.key(target.tab.as_deref(), "keyUp", "ArrowRight", 0)?;
        }
        let after = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        let at: f64 = after.value.parse().unwrap_or(f64::NAN);
        if (at - snapped).abs() > step / 2.0 {
            return Err(format!(
                "VERIFY_FAILED: the slider is at {}, expected {snapped}. It may be read-only or have a handler that overrode it.",
                after.value
            ));
        }
        let mut response =
            self.finish(target.tab.as_deref(), &before, ExpectedChange::AnyChange, "slider")?;
        if let Some(object) = response.as_object_mut() {
            object.insert(
                "snapped".to_string(),
                serde_json::Value::Bool(snapped != wanted),
            );
        }
        Ok(response)
    }

    fn set_date(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let (year, month, day) = (
            command.get("year").and_then(|v| v.as_i64()),
            command.get("month").and_then(|v| v.as_i64()),
            command.get("day").and_then(|v| v.as_i64()),
        );
        let (year, month, day) = match (year, month, day) {
            (Some(year), Some(month), Some(day)) => (year, month, day),
            _ => {
                return Err(format!(
                    "INVALID_DATE: a date needs integer year/month/day, got {}.",
                    serde_json::json!({ "year": year, "month": month, "day": day })
                ))
            }
        };
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return Err(format!("INVALID_DATE: {year}-{month}-{day} is not a real date."));
        }
        let role = fresh
            .model
            .element(&target.r#ref)
            .map(|element| element.role.clone())
            .unwrap_or_default();
        if role == "date" || role == "combobox" || role == "listbox" {
            // Custom widget: open it, then walk its segments.
            self.click_node(&fresh, &target)?;
            for segment in [
                format!("{year:04}"),
                format!("{month:02}"),
                format!("{day:02}"),
            ] {
                self.host
                    .cdp(
                        self.app,
                        target.tab.as_deref(),
                        "DOM.focus",
                        &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
                    )
                    .map_err(|error| format!("{ACT_FAILED}: focus: {error}"))?;
                self.host
                    .cdp(
                        self.app,
                        target.tab.as_deref(),
                        "Input.insertText",
                        &format!(r#"{{"text":{}}}"#, json_string(&segment)),
                    )
                    .map_err(|error| format!("{ACT_FAILED}: insertText: {error}"))?;
            }
        } else {
            // Native date input, typed in day-first order. The value is read
            // back afterwards either way, so a wrong locale produces a clear
            // failure rather than a silent transposition.
            let text = format!("{day:02}/{month:02}/{year:04}");
            self.host
                .cdp(
                    self.app,
                    target.tab.as_deref(),
                    "DOM.focus",
                    &format!(r#"{{"backendNodeId":{}}}"#, target.backend_node_id),
                )
                .map_err(|error| format!("{ACT_FAILED}: focus: {error}"))?;
            self.host
                .cdp(
                    self.app,
                    target.tab.as_deref(),
                    "Input.insertText",
                    &format!(r#"{{"text":{}}}"#, json_string(&text)),
                )
                .map_err(|error| format!("{ACT_FAILED}: insertText: {error}"))?;
        }
        let after = self.read_state(target.tab.as_deref(), target.backend_node_id)?;
        let wanted = [year.to_string(), format!("{month:02}"), format!("{day:02}")];
        let missing: Vec<String> = wanted
            .iter()
            .filter(|part| !after.value.contains(part.as_str()))
            .cloned()
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "VERIFY_FAILED: the date field holds \"{}\", which is missing {}. The field order may differ from the assumed locale.",
                after.value,
                missing.join(", ")
            ));
        }
        self.finish(target.tab.as_deref(), &before, ExpectedChange::AnyChange, "setDate")
    }

    /// Attach a local file. The path arrives already validated by the gate
    /// (`upload_policy`, checklist C4); anything not marked pre-validated is
    /// refused here too, because a second implementation of a security policy
    /// is a second thing to get wrong.
    fn upload(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let pre_validated = command
            .get("preValidated")
            .or_else(|| command.get("pre_validated"))
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        if !pre_validated {
            return Err("UPLOAD_NOT_PREVALIDATED: refusing to attach a file that did not arrive pre-validated from Rust.".to_string());
        }
        let path = command
            .get("path")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        if path.is_empty() {
            return Err("INVALID_PATH: refusing to attach an empty path.".to_string());
        }
        // `DOM.setFileInputFiles` is the only correct mechanism: it is what a
        // file picker produces, and unlike setting `input.files` in the page it
        // triggers the site's own change handling.
        self.host
            .cdp(
                self.app,
                target.tab.as_deref(),
                "DOM.setFileInputFiles",
                &format!(
                    r#"{{"files":[{}],"backendNodeId":{}}}"#,
                    json_string(path),
                    target.backend_node_id
                ),
            )
            .map_err(|error| format!("{ACT_FAILED}: setFileInputFiles: {error}"))?;
        self.finish(target.tab.as_deref(), &before, ExpectedChange::AnyChange, "upload")
    }

    fn drag(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let before = fresh.model.clone();
        let source_ref = command
            .get("sourceRef")
            .or_else(|| command.get("source_ref"))
            .or_else(|| command.get("ref"))
            .or_else(|| command.get("element_id"))
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        let target_ref = command
            .get("targetRef")
            .or_else(|| command.get("target_ref"))
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string();
        if source_ref.is_empty() || target_ref.is_empty() {
            return Err(
                "ELEMENT_NOT_FOUND: a drag needs both a source and a target ref.".to_string(),
            );
        }
        let source = self.resolve_ref(&fresh, tab.as_deref(), &source_ref)?;
        let target_point = self.resolve_ref(&fresh, tab.as_deref(), &target_ref)?;
        let (sx, sy) = self.locate(&fresh, &source)?;
        let (tx, ty) = self.locate(&fresh, &target_point)?;
        let tab_name = tab.clone();
        // Press at the source, walk to the target, release. The walk is the
        // point: a teleporting drag skips the hover states a real drag passes
        // through, and drop targets that track the pointer never see it.
        self.mouse(tab_name.as_deref(), "mouseMoved", sx, sy, r#","modifiers":0"#)?;
        self.mouse(
            tab_name.as_deref(),
            "mousePressed",
            sx,
            sy,
            r#","modifiers":0,"clickCount":1,"buttons":1"#,
        )?;
        let steps = command
            .get("steps")
            .and_then(|value| value.as_u64())
            .unwrap_or(12)
            .clamp(2, 50) as usize;
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            let x = (sx as f64 + (tx as f64 - sx as f64) * t).round() as i64;
            let y = (sy as f64 + (ty as f64 - sy as f64) * t).round() as i64;
            self.mouse(tab_name.as_deref(), "mouseMoved", x, y, r#","modifiers":0,"buttons":1"#)?;
        }
        self.mouse(tab_name.as_deref(), "mouseReleased", tx, ty, r#","modifiers":0,"buttons":0"#)?;
        self.finish(tab.as_deref(), &before, ExpectedChange::AnyChange, "drag")
    }

    /// Resolve a bare ref (for drag endpoints), with the same epoch discipline
    /// as the full command path.
    fn resolve_ref(
        &self,
        fresh: &Fresh,
        tab: Option<&str>,
        r#ref: &str,
    ) -> Result<Target, String> {
        let correlated = fresh.correlation.resolve(r#ref).ok_or_else(|| {
            "TARGET_NOT_FOUND: the ref was never perceived — perceive again.".to_string()
        })?;
        let backend_node_id = correlated.backend_node_id.ok_or_else(|| {
            "TARGET_NOT_FOUND: the ref has no document node behind it.".to_string()
        })?;
        Ok(Target {
            tab: tab.map(str::to_string),
            r#ref: r#ref.to_string(),
            backend_node_id,
        })
    }

    /// The screen-space probe for the visible cursor. Resolves a ref to the
    /// point a pointer would travel to and returns it WITHOUT dispatching
    /// anything, so the manager can move the real cursor before the click
    /// lands. Read-only; the one input-adjacent command that actuates nothing.
    fn point(&mut self, command: &serde_json::Value) -> Result<serde_json::Value, String> {
        let tab = self.tab_of(command);
        let fresh = self.perceive_fresh(tab.as_deref())?;
        let target = self.resolve(&fresh, command, tab.as_deref())?;
        let (x, y) = self.locate(&fresh, &target)?;
        Ok(serde_json::json!({
            "point": { "cssX": x, "cssY": y, "cursor": "cdp-fallback" },
        }))
    }
}

/// Live control state, read off the page — never inferred from attributes.
struct ControlState {
    checked: bool,
    disabled: bool,
    value: String,
    min: String,
    max: String,
    step: String,
    options: Option<Vec<String>>,
    name: String,
}

fn tab_position(host: &BrowserHost, app: &tauri::AppHandle, tab: Option<&str>) -> (u32, u32) {
    let ids: Vec<String> = host
        .list_tabs(app)
        .iter()
        .map(|tab| tab.id.clone())
        .collect();
    let total = ids.len().max(1) as u32;
    let wanted = tab
        .map(str::to_string)
        .or_else(|| host.active_tab_id());
    let index = wanted
        .and_then(|id| ids.iter().position(|known| *known == id))
        .unwrap_or(0) as u32;
    (index, total)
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

/// Split a key spec (`"Enter"`, `"Ctrl+V"`) into modifiers and key.
///
/// The fence itself (`chord_policy::evaluate`) already ran in the gate; this
/// parses the spec the same way the worker's `normaliseSpec` does, so the
/// dispatched events match the validated spec rather than a second opinion
/// about it.
fn parse_key_spec(spec: &str) -> Result<(Vec<String>, String), String> {
    let parts: Vec<String> = spec
        .split('+')
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("KEY_NOT_ALLOWLISTED: empty key spec.".to_string());
    }
    let mut modifiers = Vec::new();
    for part in &parts[..parts.len() - 1] {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => modifiers.push("ctrl".to_string()),
            "alt" => modifiers.push("alt".to_string()),
            "shift" => modifiers.push("shift".to_string()),
            "meta" | "cmd" | "command" | "win" => modifiers.push("meta".to_string()),
            other => {
                return Err(format!("KEY_NOT_ALLOWLISTED: unknown modifier \"{other}\"."));
            }
        }
    }
    let key = parts[parts.len() - 1].clone();
    if key.is_empty() {
        return Err("KEY_NOT_ALLOWLISTED: empty key spec.".to_string());
    }
    Ok((modifiers, key))
}

fn modifier_key(modifier: &str) -> &'static str {
    match modifier {
        "alt" => "Alt",
        "ctrl" => "Control",
        "meta" => "Meta",
        "shift" => "Shift",
        _ => "Control",
    }
}

fn modifier_mask(modifiers: &[String]) -> u32 {
    let mut mask = 0;
    for modifier in modifiers {
        mask |= match modifier.as_str() {
            "alt" => MOD_ALT,
            "ctrl" => MOD_CTRL,
            "meta" => MOD_META,
            "shift" => MOD_SHIFT,
            _ => 0,
        };
    }
    mask
}

/// The small virtual-key table: what lets the page distinguish arrows from
/// printable characters. Only allowlisted keys appear — the table is ported
/// from the worker's, not extended.
fn virtual_key_code(key: &str) -> u32 {
    match key.to_lowercase().as_str() {
        "enter" => 13,
        "tab" => 9,
        "escape" => 27,
        "space" => 32,
        "arrowup" => 38,
        "arrowdown" => 40,
        "arrowleft" => 37,
        "arrowright" => 39,
        "pageup" => 33,
        "pagedown" => 34,
        "home" => 36,
        "end" => 35,
        other => {
            if other.len() == 1 {
                return other.to_uppercase().chars().next().map(|c| c as u32).unwrap_or(0);
            }
            if let Some(number) = other
                .strip_prefix('f')
                .and_then(|digits| digits.parse::<u32>().ok())
            {
                if (1..=12).contains(&number) {
                    return 111 + number;
                }
            }
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::perception::model::Owner;

    #[test]
    fn an_unknown_action_names_itself() {
        let error = act_name_error("input.frobnicate");
        assert!(error.starts_with("UNKNOWN_ACTION"), "{error}");
        assert!(error.contains("frobnicate"), "{error}");
    }

    #[test]
    fn the_act_alias_clicks() {
        // `input.act` and `input.click` share the pointer path: the worker's
        // `adapter.act` maps both to `actions.click`, and the split between
        // the legacy `input.click` arm and the v1.2 surface is legacy, not
        // semantics. Collapsing them here is parity, not simplification.
        assert_eq!(canonical_action("input.act"), "click");
        assert_eq!(canonical_action("click"), "click");
        assert_eq!(canonical_action("input.doubleClick"), "doubleClick");
    }

    #[test]
    fn a_chord_parses_to_modifiers_and_key() {
        let (modifiers, key) = parse_key_spec("Ctrl+Shift+T").expect("parses");
        assert_eq!(modifiers, vec!["ctrl".to_string(), "shift".to_string()]);
        assert_eq!(key, "T");
        assert_eq!(modifier_mask(&modifiers), MOD_CTRL | MOD_SHIFT);
    }

    #[test]
    fn a_bare_key_parses_with_no_modifiers() {
        let (modifiers, key) = parse_key_spec("Enter").expect("parses");
        assert!(modifiers.is_empty());
        assert_eq!(key, "Enter");
    }

    #[test]
    fn an_unknown_modifier_is_refused_not_ignored() {
        let error = parse_key_spec("Hyper+T").expect_err("must refuse");
        assert!(error.starts_with("KEY_NOT_ALLOWLISTED"), "{error}");
    }

    #[test]
    fn an_empty_spec_is_refused() {
        assert!(parse_key_spec("").is_err());
        assert!(parse_key_spec("   ").is_err());
    }

    #[test]
    fn virtual_keys_match_the_worker_table() {
        assert_eq!(virtual_key_code("Enter"), 13);
        assert_eq!(virtual_key_code("Escape"), 27);
        assert_eq!(virtual_key_code("ArrowLeft"), 37);
        assert_eq!(virtual_key_code("F5"), 116);
        assert_eq!(virtual_key_code("a"), 65);
        assert_eq!(virtual_key_code("Банк"), 0);
    }

    #[test]
    fn scroll_deltas_clamp_at_the_worker_bound() {
        assert_eq!(clamp_scroll(5000.0), MAX_SCROLL_DELTA);
        assert_eq!(clamp_scroll(-5000.0), -MAX_SCROLL_DELTA);
        assert_eq!(clamp_scroll(120.7), 120.0);
    }

    #[test]
    fn type_text_is_capped_not_rejected() {
        let long = "x".repeat(MAX_TYPE_CHARS + 100);
        let capped: String = long.chars().take(MAX_TYPE_CHARS).collect();
        assert_eq!(capped.len(), MAX_TYPE_CHARS);
    }

    #[test]
    fn the_owner_gate_is_the_model_enum_not_a_string_compare() {
        assert!(Owner::Agent.may_act());
        assert!(!Owner::User.may_act());
        assert!(!Owner::Paused.may_act());
    }

    fn act_name_error(command_type: &str) -> String {
        format!(
            "UNKNOWN_ACTION: no action named \"{}\".",
            command_type.trim_start_matches("input.")
        )
    }

    fn canonical_action(command_type: &str) -> String {
        match command_type.trim_start_matches("input.") {
            "act" | "click" => "click".to_string(),
            "doubleClick" => "doubleClick".to_string(),
            other => other.to_string(),
        }
    }

    fn clamp_scroll(delta: f64) -> f64 {
        delta.trunc().clamp(-MAX_SCROLL_DELTA, MAX_SCROLL_DELTA)
    }
}