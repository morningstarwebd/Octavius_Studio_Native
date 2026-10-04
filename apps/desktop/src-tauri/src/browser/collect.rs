//! **Gather one observation from the embedded browser.**
//!
//! The Rust perception engine (`perception::cdp::observe`) is pure: raw CDP
//! payloads in, one `PageModel` out. Somebody has to do the gathering, and that
//! somebody is this module. It issues exactly the CDP calls the Node worker's
//! `perceive()` issues for the same level — no more, no fewer — so the
//! migration changes *where* the model is built without changing *what* the
//! browser is asked for:
//!
//! ```text
//!   worker L2                           embedded L2 (here)
//!   ─────────                           ───────────────────
//!   Accessibility.getFullAXTree  ───▶    Accessibility.getFullAXTree
//!   DOM attributes (per node)    ───▶    DOM.getDocument (whole tree, once)
//!   DOM.getBoxModel (batched)    ───▶    (on demand, at act time — see geometry.rs)
//!   Runtime.evaluate (text)      ───▶    (from the AX tree — see navigation.rs)
//! ```
//!
//! Two deliberate differences from the worker, both documented where they occur:
//!
//! 1. **The DOM comes as one document, not per-node attributes.** The worker
//!    walks the AX tree's `backendDOMNodeId`s and fetches attributes node by
//!    node; the Rust `parse_document` wants the whole `DOM.getDocument` tree.
//!    One call instead of N, and the correlation the gates proved (`ax.rs` +
//!    `dom.rs` + `correlation.rs`) is defined over exactly this shape.
//! 2. **Geometry is not collected.** The worker batches `DOM.getBoxModel` for
//!    every node at perceive time; the Rust engine resolves a fresh box for one
//!    ref at act time. A collected box would be stale before the agent reads it,
//!    so collecting it would spend CDP calls on numbers that must never be used.
//!
//! ## Levels
//!
//! The worker prices perception at L0 (identity, zero CDP calls — it reads cached
//! target info), L1 (links, one call), and L2+ (the workhorse). The Rust adapter
//! is level-agnostic: it always builds the full model from one AX tree and one
//! DOM document. So the levels collapse here, honestly rather than silently:
//!
//! * L0 → identity and viewport only, no AX/DOM. The transport builds an
//!   identity-only model itself; `observe()` is never called with empty payloads
//!   because an empty payload is an error there, not a level.
//! * L1+ → the full collection. L1's links-only optimisation does not survive
//!   the migration: the search helper that consumed it is replaced by real
//!   browser search in the routing slice, and a full model is a superset of a
//!   links list anyway.
//!
//! `intent` is validated upstream (the worker's `validatePerceptionRequest`
//! rejects unknown intents) and recorded on the request, but the Rust adapter
//! takes no intent: it never filters controls out of the model. Filtering
//! reorders attention; it must never hide a control, so until an intent-aware
//! grouping exists on the Rust side the model carries everything.

use crate::browser::host::BrowserHost;
use crate::browser::perception::cdp::ax::{DEFAULT_MAX_ELEMENTS, DEFAULT_MAX_ENTITIES};
use crate::browser::perception::cdp::geometry::Viewport;
use crate::browser::perception::cdp::observe::RawObservation;
use crate::browser::perception::model::Owner;

/// Refusal code: the page did not answer a collection probe.
pub const COLLECT_FAILED: &str = "BROWSER_COLLECT_FAILED";
/// Refusal code: the caller asked for a perception level that does not exist.
pub const COLLECT_BAD_LEVEL: &str = "BROWSER_COLLECT_BAD_LEVEL";

/// Everything one collection needs that is not read off the page.
#[derive(Debug, Clone)]
pub struct CollectRequest {
    /// `None` addresses the active tab.
    pub tab: Option<String>,
    pub session_id: String,
    pub surface_id: String,
    pub tab_index: u32,
    pub tab_total: u32,
    pub owner: Owner,
    pub ownership_reason: String,
    /// Worker levels 0–3. Anything else is refused, the way the worker's
    /// `validatePerceptionRequest` refuses it.
    pub level: u8,
    /// Validated upstream; recorded, not acted on (see the module docs).
    pub intent: Option<String>,
}

impl CollectRequest {
    /// The full-collection path. L0 never reaches the collector's CDP calls:
    /// the transport answers it from identity alone.
    pub fn needs_full_collection(&self) -> bool {
        self.level >= 1
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.level > 3 {
            return Err(format!(
                "{COLLECT_BAD_LEVEL}: level must be one of 0, 1, 2, 3, got {}",
                self.level
            ));
        }
        Ok(())
    }
}

/// Gather a [`RawObservation`] from the embedded browser.
///
/// Every CDP call goes through the host, so every call lands on the WebView2 UI
/// thread and every completion is awaited by the calling thread — the collector
/// itself is synchronous and owns no threads.
pub fn collect(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    request: &CollectRequest,
) -> Result<RawObservation, String> {
    request.validate()?;

    let tab = request.tab.as_deref();
    let identity = collect_identity(host, app, tab)?;
    let viewport = collect_viewport(host, app, tab)?;
    let (ax_tree, dom_document) = if request.needs_full_collection() {
        (
            host.cdp(app, tab, "Accessibility.getFullAXTree", "{}")
                .map_err(|error| format!("{COLLECT_FAILED}: AX tree: {error}"))?,
            host.cdp(app, tab, "DOM.getDocument", r#"{"depth":-1,"pierce":false}"#)
                .map_err(|error| format!("{COLLECT_FAILED}: DOM document: {error}"))?,
        )
    } else {
        (String::new(), String::new())
    };

    Ok(RawObservation {
        ax_tree,
        dom_document,
        url: identity.url,
        title: identity.title,
        ready_state: identity.ready_state,
        viewport,
        session_id: request.session_id.clone(),
        surface_id: request.surface_id.clone(),
        tab_index: request.tab_index,
        tab_total: request.tab_total,
        can_go_back: identity.can_go_back,
        can_go_forward: identity.can_go_forward,
        owner: request.owner,
        ownership_reason: request.ownership_reason.clone(),
        budget_level: request.level,
        max_elements: DEFAULT_MAX_ELEMENTS,
        max_entities: DEFAULT_MAX_ENTITIES,
    })
}

/// Page identity: URL, title and readiness, in one `Runtime.evaluate`.
struct Identity {
    url: String,
    title: String,
    ready_state: String,
    can_go_back: bool,
    can_go_forward: bool,
}

fn collect_identity(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab: Option<&str>,
) -> Result<Identity, String> {
    // One round trip for all five fields. `history.length` is a heuristic for
    // back/forward — exact history comes from `Page.getNavigationHistory` below
    // and overwrites it — but a page that refuses the history call still gets
    // an honest approximation rather than a hardcoded false.
    const PROBE: &str = r#"JSON.stringify({url:location.href,title:document.title,readyState:document.readyState,entries:history.length})"#;
    let raw = host
        .cdp(app, tab, "Runtime.evaluate", &evaluate_params(PROBE))
        .map_err(|error| format!("{COLLECT_FAILED}: identity: {error}"))?;
    let value = evaluate_string(&raw)
        .ok_or_else(|| format!("{COLLECT_FAILED}: identity probe returned no value"))?;
    let parsed: serde_json::Value = serde_json::from_str(&value)
        .map_err(|error| format!("{COLLECT_FAILED}: identity is not JSON: {error}"))?;

    let entries = parsed
        .get("entries")
        .and_then(|value| value.as_u64())
        .unwrap_or(0);
    let (back, forward) = navigation_history(host, app, tab, entries);

    Ok(Identity {
        url: parsed
            .get("url")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string(),
        title: parsed
            .get("title")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string(),
        ready_state: parsed
            .get("readyState")
            .and_then(|value| value.as_str())
            .unwrap_or("unknown")
            .to_string(),
        can_go_back: back,
        can_go_forward: forward,
    })
}

/// Exact back/forward from the session history. Falls back to the
/// `history.length` heuristic when the page refuses the call.
fn navigation_history(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab: Option<&str>,
    entries: u64,
) -> (bool, bool) {
    let raw = match host.cdp(app, tab, "Page.getNavigationHistory", "{}") {
        Ok(raw) => raw,
        Err(_) => return (entries > 1, false),
    };
    let parsed: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(parsed) => parsed,
        Err(_) => return (entries > 1, false),
    };
    let current = parsed
        .get("currentIndex")
        .and_then(|value| value.as_u64())
        .unwrap_or(0);
    let total = parsed
        .get("entries")
        .and_then(|value| value.as_array())
        .map(|entries| entries.len() as u64)
        .unwrap_or(entries);
    (current > 0, total > 0 && current + 1 < total)
}

fn collect_viewport(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab: Option<&str>,
) -> Result<Viewport, String> {
    const PROBE: &str = r#"JSON.stringify({scrollY:window.scrollY,scrollHeight:document.documentElement.scrollHeight,innerHeight:window.innerHeight,innerWidth:window.innerWidth})"#;
    let raw = host
        .cdp(app, tab, "Runtime.evaluate", &evaluate_params(PROBE))
        .map_err(|error| format!("{COLLECT_FAILED}: viewport: {error}"))?;
    let value = evaluate_string(&raw)
        .ok_or_else(|| format!("{COLLECT_FAILED}: viewport probe returned no value"))?;
    let parsed: serde_json::Value = serde_json::from_str(&value)
        .map_err(|error| format!("{COLLECT_FAILED}: viewport is not JSON: {error}"))?;
    let number = |key: &str| {
        parsed
            .get(key)
            .and_then(|value| value.as_f64())
            .unwrap_or(0.0)
    };
    Ok(Viewport {
        scroll_y: number("scrollY"),
        scroll_height: number("scrollHeight"),
        inner_height: number("innerHeight"),
        inner_width: number("innerWidth"),
    })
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

/// Unwrap one `Runtime.evaluate` response to its string value.
///
/// `returnByValue` answers `{"result":{"type":"string","value":"…"}}`; the
/// inner JSON the probe produced is the `value`. Anything else — an object, an
/// exception, a refusal — is `None`, and the caller decides whether that is
/// fatal or a fallback.
fn evaluate_string(raw: &str) -> Option<String> {
    let response: serde_json::Value = serde_json::from_str(raw).ok()?;
    response
        .get("result")
        .and_then(|result| result.get("value"))
        .and_then(|value| value.as_str())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(level: u8) -> CollectRequest {
        CollectRequest {
            tab: None,
            session_id: "session-1".to_string(),
            surface_id: "surface-1".to_string(),
            tab_index: 0,
            tab_total: 1,
            owner: Owner::Agent,
            ownership_reason: "agent initiated".to_string(),
            level,
            intent: None,
        }
    }

    #[test]
    fn l0_needs_no_ax_or_dom_collection() {
        assert!(!request(0).needs_full_collection());
    }

    #[test]
    fn l1_and_above_collect_everything() {
        for level in [1, 2, 3] {
            assert!(request(level).needs_full_collection(), "L{level}");
        }
    }

    #[test]
    fn levels_stop_at_three_the_way_the_worker_stops_at_three() {
        assert!(request(3).validate().is_ok());
        let error = request(4).validate().expect_err("L4 must be refused");
        assert!(error.starts_with(COLLECT_BAD_LEVEL), "{error}");
    }

    #[test]
    fn an_evaluate_response_unwraps_to_its_string_value() {
        let raw = r#"{"result":{"type":"string","value":"{\"url\":\"https://a\"}"}}"#;
        assert_eq!(
            evaluate_string(raw).as_deref(),
            Some(r#"{"url":"https://a"}"#)
        );
    }

    #[test]
    fn an_evaluate_exception_unwraps_to_nothing_rather_than_garbage() {
        let raw = r#"{"result":{"type":"string"},"exceptionDetails":{"text":"boom"}}"#;
        assert_eq!(evaluate_string(raw), None);
        assert_eq!(evaluate_string("not json"), None);
    }

    #[test]
    fn a_probe_containing_quotes_is_escaped_rather_than_broken() {
        let params = evaluate_params(r#"document.querySelector("input")"#);
        assert!(params.contains(r#"\"input\""#), "{params}");
        assert!(params.contains(r#""returnByValue":true"#), "{params}");
    }
}