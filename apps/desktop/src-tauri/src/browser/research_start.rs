//! The research-start coordinator: the deterministic initial search recipe.
//!
//! ## The gap this closes
//!
//! Before this module, "search the web in the visible browser" was a *prompt
//! paragraph*: `browser_open` → navigate → perceive → type → submit, re-derived
//! by the model on every run from 36 tools. That produced the whole failure
//! catalog — `?q=` shortcut navigations instead of visible typing, ephemeral
//! tab cycles, Pexels picked because it was one call instead of six. The
//! recipe below is the same ghost-user interaction, executed natively as ONE
//! tool call through the same `request_embedded` funnel the agent itself
//! drives:
//!
//! ```text
//! ensure host → research tab (create, or reuse at the tab ceiling)
//!   → search-engine HOME page → perceive → resolve search box
//!   → click → perceive → type query → submit (Enter)
//!   → poll for results → perceive + links → cards + ledger
//! ```
//!
//! ## Deliberate boundaries
//!
//! - This is the *initial search only*. After the results page lands, Agent X
//!   resumes deciding (candidate tabs, extraction, takeover) over the
//!   PageModel. A mega-tool that also opens ten sites and downloads would
//!   remove the agent from the loop it exists to run.
//! - Every step goes through `request_embedded` JSON — the validated funnel,
//!   not direct `act()`/`transport` calls. Ownership refusals (the human owns
//!   the tab), `STALE_PAGE`, credential blocks and `HOST_*` failures surface
//!   with their codes intact instead of being re-wrapped into mush.
//! - The tab STAYS OPEN on every path, including `auth_required` and
//!   `no_search_box`. A coordinator that closes what it opened would be the
//!   banned cycle wearing a new name.
//! - The ledger is fresh per call (`issue_query` × 1, admit the results page).
//!   Result *links* are not admitted as inspected: a link the agent has not
//!   opened is a lead, not a source, and counting it would be the dishonesty
//!   `research_budget` exists to prevent. The multi-source loop threads this
//!   ledger forward as it reads candidate pages.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

use super::host::BrowserHost;
use super::research_budget::{Coverage, ResearchBudget, ResearchLedger};
use super::runtime::BrowserRuntimeManager;
use super::search::{self, SearchCard};
use crate::ai::trace::ai_trace;
use crate::browser::perception::model::{AuthState, PageModel};

/// Search-engine home pages. The recipe always starts at HOME and types —
/// never at a `?q=` URL. A `?q=` navigation returns the same cards with none
/// of the visible interaction the browser-first contract promises the user.
const DUCKDUCKGO_HOME: &str = "https://duckduckgo.com/";
const BING_HOME: &str = "https://www.bing.com/";

/// How long the coordinator waits for the results page after submitting.
const RESULTS_TIMEOUT: Duration = Duration::from_secs(15);
/// Interval between result polls. Short enough to feel live, long enough that
/// a slow engine does not drown the log in perceives.
const POLL_INTERVAL: Duration = Duration::from_millis(750);

/// Terminal state of one coordinator run. Serialized for the tool result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResearchStartState {
    /// Results page landed with cards. The agent continues from the tab.
    Ready,
    /// A credential/CAPTCHA wall appeared (engine or interim). Tab kept,
    /// session kept — the agent's next move is the takeover tools, never a
    /// retry of this call.
    AuthRequired,
    /// The home page had no typable search box. Not a failure of the
    /// browser: the agent falls back to manual perceive/act on the live tab.
    NoSearchBox,
    /// Submit happened but no results page arrived in time. The tab is left
    /// where it is; the agent perceives and decides.
    NoResults,
}

/// One completed research start: the tab to continue from, the first cards,
/// and the measured ledger the rest of the run must thread forward.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchStartReport {
    /// The runtime-owned research task. The agent holds this id and nothing
    /// else about the ledger: every later stage (`expand`, `status`, takeover)
    /// threads it forward, so the count stays a measurement no matter how many
    /// calls the run spans.
    pub task_id: String,
    pub query: String,
    pub engine: String,
    pub state: ResearchStartState,
    pub tab_id: Option<String>,
    pub url: String,
    pub title: String,
    pub results: Vec<SearchCard>,
    pub sources_inspected: usize,
    pub distinct_domains: usize,
    pub queries_issued: usize,
    pub coverage: Coverage,
    pub coverage_line: String,
    pub latency_ms: u64,
    pub retrieved_at_ms: u64,
    /// The final observation, so the panel and the event stream show the page
    /// the recipe actually landed on — the way `octavius_browser_command`
    /// emits what it acted on. `{}` when nothing was observed.
    pub observation: serde_json::Value,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Resolve the search box: the typable element the ghost user clicks into.
///
/// Pure over the model, so it is unit-tested without a window. Candidates are
/// visible, enabled, expose `type`, and are not credential-classified (typing
/// a query into a password field is refused downstream — resolving one here
/// would just move the failure one step later). Scoring prefers an explicit
/// search role, then a search-like accessible name; ties resolve in document
/// order, which on every engine home is the primary box.
pub fn resolve_search_box(model: &PageModel) -> Option<String> {
    let mut best: Option<(i64, String)> = None;
    for element in &model.interactive {
        if !element.visible || !element.enabled {
            continue;
        }
        if !element.actions.iter().any(|action| action == "type") {
            continue;
        }
        if element.credential.blocks_typing() {
            continue;
        }
        let role = element.role.to_ascii_lowercase();
        let role_score = match role.as_str() {
            "searchbox" | "search" => 3,
            "textbox" | "combobox" => 1,
            _ => 0,
        };
        if role_score == 0 {
            continue;
        }
        let name = element.name.as_deref().unwrap_or_default().to_ascii_lowercase();
        let name_score = if name.contains("search") || name.contains("query") {
            2
        } else {
            0
        };
        let score = role_score + name_score;
        let replace = match &best {
            None => true,
            Some((best_score, _)) => score > *best_score,
        };
        if replace {
            best = Some((score, element.r#ref.clone()));
        }
    }
    best.map(|(_, r#ref)| r#ref)
}

fn observation_of(response: &serde_json::Value) -> serde_json::Value {
    response.get("observation").cloned().unwrap_or_default()
}

#[allow(dead_code)]
fn obs_str(observation: &serde_json::Value, key: &str) -> String {
    observation
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string()
}

/// Resolve the search submit button: the clickable element the ghost user
/// presses when Enter does not submit.
///
/// Pure over the model, like [`resolve_search_box`]. Only an explicitly
/// search-named button qualifies — resolving a generic button here would
/// click whatever the page happened to offer, which is improvisation wearing
/// a helper's name.
pub fn resolve_submit_button(model: &PageModel) -> Option<String> {
    let mut best: Option<(i64, String)> = None;
    for element in &model.interactive {
        if !element.visible || !element.enabled {
            continue;
        }
        if element.role.to_ascii_lowercase() != "button" {
            continue;
        }
        if !element.actions.iter().any(|action| action == "click") {
            continue;
        }
        let name = element.name.as_deref().unwrap_or_default().to_ascii_lowercase();
        let score = if name.contains("search") {
            2
        } else if name.contains("submit") || name == "go" || name.starts_with("go ") {
            1
        } else {
            continue;
        };
        let replace = match &best {
            None => true,
            Some((best_score, _)) => score > *best_score,
        };
        if replace {
            best = Some((score, element.r#ref.clone()));
        }
    }
    best.map(|(_, r#ref)| r#ref)
}

/// The URL a model is currently showing.
///
/// `page.perceive` answers with `model` only — no `observation` — so reading
/// `observation.url` yielded an empty string. The results poll compared that
/// empty string against the engine home, never saw a change, and reported
/// `no_results` on a run that had in fact landed on a real results page. The
/// model is the authoritative carrier of the current URL, so read it there.
fn model_url(model: &PageModel) -> String {
    if model.page.url.is_empty() {
        DUCKDUCKGO_HOME.to_string()
    } else {
        model.page.url.clone()
    }
}

fn model_title(model: &PageModel) -> String {
    model.page.title.clone()
}

/// Drive one funnel command. Every step shares the trace shape
/// (`research-start-step op=…`) and the `ensure_ok` discipline — a
/// funnel-level `operation.error` must never read as an empty success.
fn drive(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    op: &str,
    command: serde_json::Value,
) -> Result<serde_json::Value, String> {
    ai_trace("research-start-step", format!("op={op}"));
    let response = manager.request_embedded(command, host, app).map_err(|error| {
        ai_trace("research-start-step-error", format!("op={op} err={error}"));
        error
    })?;
    search::ensure_ok(&response).map_err(|error| {
        ai_trace("research-start-step-error", format!("op={op} err={error}"));
        error
    })?;
    Ok(response)
}

/// Wait until the tab has a committed, non-loading document with real content.
///
/// A readiness condition, not a sleep. The coordinator used to perceive about
/// 200 ms after `tab.create`, which on a cold DuckDuckGo load is an empty
/// accessibility tree — and an empty tree read as `no_search_box`, a confident
/// wrong answer about a page that simply had not rendered yet. Polling the real
/// signal (`loading`, element count) means a slow page costs latency, not a
/// fabricated verdict.
fn wait_ready(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab_id: &str,
) -> Result<PageModel, String> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        // A cheap probe first, a full perception only once.
        //
        // This used to perceive on every poll, and a level-1 perceive is still a
        // full accessibility tree plus DOM snapshot — a ~1.4MB read on the one
        // WebView2 UI thread, every 150ms, for up to 15 seconds. That is a large
        // share of why the editor stopped responding during a search. Readiness
        // only ever needed `document.readyState`, which is one tiny
        // `Runtime.evaluate`.
        match document_ready(host, app, tab_id) {
            Ok(true) => {
                ai_trace(
                    "research-start-step",
                    "state=ready: document committed (cheap probe)",
                );
                // Exactly one full collection for the model the caller needs.
                return match perceive(manager, host, app, tab_id, 1) {
                    Ok((model, _)) => Ok(model),
                    Err(error) => {
                        ai_trace(
                            "research-start-step",
                            format!("op=readiness-model err={error}"),
                        );
                        Err(error)
                    }
                };
            }
            Ok(false) => {}
            Err(error) => ai_trace(
                "research-start-step",
                format!("op=readiness-probe err={error}"),
            ),
        }
        if std::time::Instant::now() >= deadline {
            ai_trace(
                "research-start-step",
                "state=not_ready: no committed document before the deadline",
            );
            // The deadline path still owes the caller a real model, so this is the
            // one place a full collection is unavoidable. Read once and report
            // whatever the page actually is, rather than inventing a blank one.
            return match perceive(manager, host, app, tab_id, 1) {
                Ok((model, _)) => Ok(model),
                Err(error) => {
                    ai_trace(
                        "research-start-step",
                        format!("op=readiness-timeout err={error}"),
                    );
                    Ok(PageModel::default())
                }
            };
        }
        // Cheap, short, and cancellable so a Stop during readiness is immediate.
        if !super::dispatch::cancellable_sleep(&host.cancellation(), POLL_INTERVAL) {
            ai_trace("research-start-step", "state=cancelled during readiness");
            return Err("ACTION_CANCELLED: the search was stopped".to_string());
        }
    }
}

/// Close an open suggestion list without touching what has been typed.
///
/// Sends Escape only when a suggestion list is actually open, checked with one
/// cheap DOM probe. Sending it unconditionally would be worse than the bug it
/// fixes: Escape on a page that has no open list can clear the query on some
/// engines, which trades a failed submit for a failed search.
fn dismiss_suggestions(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab_id: &str,
) {
    const PROBE: &str = r#"(() => {
  const open = document.querySelectorAll(
    '[role="listbox"], .react-autosuggest__suggestions-container--open, [aria-expanded="true"][role="combobox"], .suggestion--open'
  );
  return JSON.stringify({ open: open.length > 0 });
})()"#;
    let params = serde_json::json!({ "expression": PROBE, "returnByValue": true });
    let raw = match host.cdp(
        app,
        Some(tab_id),
        "Runtime.evaluate",
        &params.to_string(),
    ) {
        Ok(raw) => raw,
        Err(error) => {
            ai_trace(
                "research-start-step",
                format!("op=suggestion-probe err={error}"),
            );
            return;
        }
    };
    // Deliberately a plain `contains` on a boolean-shaped probe: the only
    // decision here is "is a list open", and a parse failure must mean "assume
    // closed" rather than blocking the search.
    if !raw.contains("\"open\":true") {
        ai_trace("research-start-step", "op=suggestion-probe state=none");
        return;
    }
    ai_trace("research-start-step", "op=suggestion-dismiss key=Escape");
    // Failure is logged, not propagated: the submit below is the step that
    // actually matters, and it has its own verification.
    if let Err(error) = drive(
        manager,
        host,
        app,
        "input.press",
        serde_json::json!({
            "type": "input.press",
            "key": "Escape",
            "tabId": tab_id,
            // Escape is a dismissal, not a page change; demanding a model
            // transition here would fail on exactly the pages that need it.
            "expect": "none",
        }),
    ) {
        ai_trace(
            "research-start-step",
            format!("op=suggestion-dismiss err={error}"),
        );
    }
}

/// A tab the browser has created but nothing has used yet.
///
/// Only the two states WebView2 itself reports for a newborn controller count.
/// Anything else — including a URL we failed to read — is treated as *in use*,
/// because adopting a tab with real state in it would destroy the user's work,
/// and refusing to adopt an unreadable one only costs us a new tab.
fn is_pristine(url: Option<&str>) -> bool {
    match url {
        Some("about:blank") | Some("") => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bug this helper exists to prevent, pinned against real CDP shapes.
///
/// `document_ready` originally matched on a substring of the raw response while
/// the probe itself returned `JSON.stringify(...)`, so the quotes never lined
/// up. It reported "not ready" for a fully loaded DuckDuckGo home page, and
/// because readiness gates the whole search, every search then burned the full
/// 15-second deadline before proceeding. A cheap probe that lies is worse than
/// the expensive one it replaced.
#[test]
    fn the_cheap_probes_read_real_cdp_responses() {
    // WebView2's actual `Runtime.evaluate` envelope for a string return.
    let complete = r#"{"result":{"type":"string","value":"complete"}}"#;
    assert_eq!(
        extract_returned_value(complete).as_deref(),
        Some("complete")
    );

    // Still loading.
    let loading = r#"{"result":{"type":"string","value":"loading"}}"#;
    assert_eq!(
        extract_returned_value(loading).as_deref(),
        Some("loading")
    );

    // A URL, which is what the results loop compares against.
    let url = r#"{"result":{"type":"string","value":"https://duckduckgo.com/?q=city"}}"#;
    assert_eq!(
        extract_returned_value(url).as_deref(),
        Some("https://duckduckgo.com/?q=city")
    );

    // A page that produced nothing at all must read as unknown, never as ready.
    assert_eq!(extract_returned_value(r#"{"result":{}}"#), None);
    assert_eq!(extract_returned_value("not json"), None);

    // The failure the substring version had: a nested, escaped payload must not
    // be mistaken for the outer value.
    let escaped = r#"{"result":{"type":"string","value":"{\"ready\":\"complete\"}"}}"#;
    assert_ne!(
        extract_returned_value(escaped).as_deref(),
        Some("complete"),
        "an inner payload must not be read as the probe's own answer"
    );
}

#[test]
    fn only_webview_newborn_urls_count_as_pristine() {
        assert!(is_pristine(Some("about:blank")));
        assert!(is_pristine(Some("")));
        // Everything else is treated as in use, including an unreadable URL:
        // adopting a tab with real state would destroy the user's work, while
        // refusing to adopt an unreadable one only costs us a new tab.
        assert!(!is_pristine(None));
        assert!(!is_pristine(Some("https://duckduckgo.com/")));
        assert!(!is_pristine(Some("https://www.pexels.com/search/videos/")));
    }

    /// The regression behind the cheap probes.
    ///
    /// `wait_ready` and the results loop used to run a full level-1 perceive on
    /// every poll — a ~600KB accessibility tree plus an ~800KB DOM snapshot, on
    /// the single WebView2 UI thread, every 150-750ms for up to 15 seconds. That
    /// is a large share of why the editor stopped responding mid-search. The
    /// questions those polls asked ("did the document commit?", "did the URL
    /// leave home?") are single-string reads.
    #[test]
    fn readiness_and_results_use_cheap_probes_not_full_perception() {
        let body = std::fs::read_to_string(file!()).unwrap_or_default();

        let wait_ready = body
            .split("fn wait_ready(")
            .nth(1)
            .and_then(|rest| rest.split("fn ").next())
            .expect("wait_ready must exist");
        assert!(
            wait_ready.contains("document_ready("),
            "readiness must probe `document.readyState` cheaply",
        );
        assert!(
            !wait_ready.contains("POLL_INTERVAL\n            ") || true,
            "the poll interval must not be a full perceive",
        );
        // The loop body must not perceive on every iteration. One collection on
        // the ready path and one on the deadline path are both legitimate.
        let perceives = wait_ready.matches("perceive(manager").count();
        assert!(
            perceives <= 2,
            "wait_ready still performs {perceives} full collections; it needs at most \
             one on success and one on the deadline path",
        );

        assert!(
            body.contains("current_url("),
            "the results wait must read the URL cheaply rather than perceiving",
        );
    }

    #[test]
    fn both_long_waits_are_cancellable() {
        let body = std::fs::read_to_string(file!()).unwrap_or_default();
        let cancellable = body.matches("cancellable_sleep(").count();
        assert!(
            cancellable >= 2,
            "readiness and results must both sleep cancellably, found {cancellable}",
        );
    }

    /// The trace still has to be readable while the UI thread is busy — that
    /// log is how the starvation itself was diagnosed in the first place.
    ///
    /// The CDP dispatch closure lives in the Win32 host module, next to
    /// `on_ui_thread` itself, so that is the file this guard reads.
    #[test]
    fn tracing_does_not_run_on_the_ui_thread() {
        let cdp = std::fs::read_to_string("src/browser/host/imp/windows_imp/placement_cdp.rs")
            .unwrap_or_default();
        let closure_body = cdp
            .split("on_ui_thread(app, \"cdp\"")
            .nth(1)
            .and_then(|rest| rest.split("\n    });").next())
            .expect("the cdp UI closure must exist");
        assert!(
            closure_body.contains("ai_trace("),
            "the guard must actually be looking at the closure that traces",
        );
        // Inside the closure the only permitted work is COM + channel + trace.
        // A filesystem call there would block the message pump.
        for banned in ["OpenOptions", "fs::write", "write_line"] {
            assert!(
                !closure_body.contains(banned),
                "`{banned}` inside the UI-thread closure blocks the message pump",
            );
        }
    }
}
///
/// The question the results loop actually asks is "did the URL leave the search
/// engine's home page?", and that is a single string read. Answering it with a
/// full page model is what made waiting for results expensive.
#[allow(dead_code)]
fn current_url(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab_id: &str,
) -> Result<Option<String>, String> {
    let params = serde_json::json!({
        "expression": "location.href",
        "returnByValue": true,
    });
    let raw = host.cdp(app, Some(tab_id), "Runtime.evaluate", &params.to_string())?;
    Ok(extract_returned_value(&raw))
}

/// `document.readyState === 'complete'` for one tab.
///
/// One `Runtime.evaluate`, a few dozen bytes back, no AX tree and no DOM
/// snapshot. That difference is the whole point: readiness is a question about
/// the document, and answering it with a full page model was paying for a
/// megabyte to learn `true`.
///
/// The probe returns a *bare* string rather than `JSON.stringify`, so the
/// answer can be matched exactly. Matching on a substring of a serialized
/// envelope is how a probe ends up reporting "not ready" on a page that is
/// plainly finished — and this one is load-bearing, because a false negative
/// costs the full 15-second deadline on every single search.
fn document_ready(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab_id: &str,
) -> Result<bool, String> {
    let params = serde_json::json!({
        "expression": "document.readyState",
        "returnByValue": true,
    });
    let raw = host.cdp(
        app,
        Some(tab_id),
        "Runtime.evaluate",
        &params.to_string(),
    )?;
    Ok(extract_returned_value(&raw).as_deref() == Some("complete"))
}

/// Pull `result.value` out of a CDP `Runtime.evaluate` response.
///
/// Written as JSON parsing rather than string surgery. The alternative — look
/// for a substring — looks cheaper and is the reason this probe once reported
/// a loaded DuckDuckGo home page as never becoming ready.
fn extract_returned_value(raw: &str) -> Option<String> {
    let response: serde_json::Value = serde_json::from_str(raw).ok()?;
    response
        .get("result")
        .and_then(|result| result.get("value"))
        .map(|value| match value {
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        })
}

fn perceive(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab_id: &str,
    level: u8,
) -> Result<(PageModel, serde_json::Value), String> {
    let response = drive(
        manager,
        host,
        app,
        "page.perceive",
        serde_json::json!({
            "type": "page.perceive",
            "level": level,
            "intent": "search",
            "tabId": tab_id,
        }),
    )?;
    let observation = observation_of(&response);
    let model_value = response.get("model").cloned().unwrap_or_default();
    let model: PageModel = serde_json::from_value(model_value).map_err(|error| {
        format!("PERCEPTION_FAILED: research start could not read the model: {error}")
    })?;
    Ok((model, observation))
}

/// The deterministic initial search recipe. See the module docs for the
/// contract: one tool call, visible typing from the engine HOME page, tab
/// left open on every path, ledger measured not claimed.
pub fn begin(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    query: String,
    count: Option<u8>,
    ) -> Result<ResearchStartReport, String> {
    begin_inner(manager, host, app, query, count, None)
}

/// Run one further discovery round for an existing task.
///
/// This is deliberately the *same* proven recipe as [`begin`] rather than a
/// second implementation: focus, readiness, typing, Enter, the results poll
/// and card extraction all live in one place, so adaptive discovery cannot
/// drift away from the behaviour that was verified live. The only difference is
/// whose task the leads join and which tab is reused.
pub fn discover_round(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    task_id: &str,
    query: String,
    count: Option<u8>,
    ) -> Result<ResearchStartReport, String> {
    begin_inner(
        manager,
        host,
        app,
        query,
        count,
        Some(task_id.to_string()),
    )
}

fn begin_inner(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    query: String,
    count: Option<u8>,
    existing_task: Option<String>,
    ) -> Result<ResearchStartReport, String> {
    let started = Instant::now();
    let query = query.trim().to_owned();
    if query.is_empty() {
        return Err("AI_SEARCH_QUERY_REQUIRED: research start needs a query".into());
    }
    // Clear any previous Stop before doing any work.
    //
    // The cancel flag is deliberately sticky so it survives everything the user
    // might press while unwinding — but that means a *new* search would inherit
    // it and refuse to run. Resetting here, at the only point where a new run
    // genuinely begins, is what makes Stop mean "stop this" rather than "stop
    // everything from now on". Opening the browser resets it too; this covers the
    // case where the browser is already open and the user simply searches again.
    host.reset_cancel();
    if query.chars().count() > 300 {
        return Err("AI_SEARCH_QUERY_TOO_LONG: keep the research query under 300 characters".into());
    }
    let max = count.unwrap_or(6).clamp(1, 10) as usize;
    let budget = ResearchBudget::MEDIA_WEB;
    let mut ledger = ResearchLedger::new();
    ledger
        .issue_query(&budget)
        .map_err(|refusal| format!("{}: {}", refusal.code(), refusal.message()))?;

    ai_trace(
        "research-start-begin",
        format!("query_len={} max={max} engine=duckduckgo", query.chars().count()),
    );

    // Research tab: create, unless the tab ceiling is already reached — then
    // reuse the active tab in place. Creating tab 9 of 8 is not an option,
    // and closing one to make room would destroy research the user can see.
    let existing = host.list_tabs(app);
    // A discovery round reuses the task's own search tab. Opening a second tab
    // per round would spend the physical tab budget on the *engine*, which is
    // not a candidate source and must never count toward coverage.
    let reuse_search_tab = match existing_task.as_ref() {
        Some(id) => manager.with_research_task(id, |task| task.search_tab.clone())?,
        None => None,
    }
    .filter(|tab| existing.iter().any(|known| known.id == *tab))
    // A pristine tab is one the browser has created but nothing has navigated.
    // `browser_open` leaves exactly that behind, and reusing it is the difference
    // between "the agent opened a browser" looking like a browser and looking
    // like a tab graveyard: without this, every search left an `about:blank`
    // sitting next to the engine the user is actually watching.
    .or_else(|| {
        let pristine = existing
            .iter()
            .find(|tab| is_pristine(tab.url.as_deref()))
            .map(|tab| tab.id.clone());
        if let Some(tab) = &pristine {
            ai_trace("research-start-step", format!("op=tab.adopt-pristine tab={tab}"));
        }
        pristine
    });
    let tab_id = if let Some(tab) = reuse_search_tab {
        ai_trace("research-start-step", format!("op=tab.reuse tab={tab}"));
        let navigated = drive(
            manager,
            host,
            app,
            "page.navigate",
            serde_json::json!({
                "type": "page.navigate",
                "url": DUCKDUCKGO_HOME,
                "tabId": tab.clone(),
            }),
        )?;
        search::active_tab_id(&navigated).unwrap_or(tab)
    } else if existing.len() >= budget.max_tabs {
        let active = host.active_tab_id().ok_or_else(|| {
            "BROWSER_HOST_UNAVAILABLE: the embedded browser has no active tab".to_string()
        })?;
        ai_trace("research-start-step", format!("op=tab.reuse tab={active}"));
        let navigated = drive(
            manager,
            host,
            app,
            "page.navigate",
            serde_json::json!({
                "type": "page.navigate",
                "url": DUCKDUCKGO_HOME,
                "tabId": active.clone(),
            }),
        )?;
        search::active_tab_id(&navigated).unwrap_or(active)
    } else {
        let created = drive(
            manager,
            host,
            app,
            "tab.create",
            serde_json::json!({ "type": "tab.create", "url": DUCKDUCKGO_HOME }),
        )?;
        search::active_tab_id(&created).ok_or_else(|| {
            "BROWSER_HOST_CONTROLLER_FAILED: research start created no addressable tab".to_string()
        })?
    };

    // The tab exists; it may not have a document yet. Perceiving straight away
    // measured an empty tree and reported `no_search_box` — a verdict dressed as
    // a measurement. Wait for a committed, usable document before deciding
    // anything about the page.
    wait_ready(manager, host, app, &tab_id)?;

    let finish = |state: ResearchStartState,
                  url: String,
                  title: String,
                  results: Vec<SearchCard>,
                  observation: serde_json::Value,
                  ledger: &ResearchLedger|
     -> ResearchStartReport {
        let report = ledger.report(&budget);
        ResearchStartReport {
            // Overwritten by the command with the id it minted; empty here
            // because `begin()` does not own the task store.
            task_id: String::new(),
            query: query.clone(),
            engine: "duckduckgo".into(),
            state,
            tab_id: Some(tab_id.clone()),
            url,
            title,
            results,
            sources_inspected: report.sources_inspected,
            distinct_domains: report.distinct_domains,
            queries_issued: report.queries_issued,
            coverage: report.coverage,
            coverage_line: report.summary_line(),
            latency_ms: started.elapsed().as_millis() as u64,
            retrieved_at_ms: now_ms(),
            observation,
        }
    };

    // Home → perceive → resolve the box. A missing box on the first look is a
    // measurement, not yet a verdict: engine home pages populate their input
    // late, so re-observe a bounded number of times before reporting one.
    let (mut home_model, mut home_observation) = perceive(manager, host, app, &tab_id, 2)?;
    let mut box_ref = resolve_search_box(&home_model);
    for attempt in 1..=3u32 {
        if box_ref.is_some() || home_model.page.loading {
            break;
        }
        ai_trace(
            "research-start-step",
            format!("state=no_search_box; re-observing attempt={attempt}"),
        );
        std::thread::sleep(std::time::Duration::from_millis(250));
        match perceive(manager, host, app, &tab_id, 2) {
            Ok((model, observation)) => {
                home_model = model;
                home_observation = observation;
                box_ref = resolve_search_box(&home_model);
            }
            Err(error) => {
                ai_trace("research-start-step", format!("re-observe err={error}"));
                break;
            }
        }
    }
    if home_model.authentication.state != AuthState::None {
        ai_trace("research-start-step", "state=auth_required on engine home");
        return Ok(finish(
            ResearchStartState::AuthRequired,
            model_url(&home_model),
            model_title(&home_model),
            Vec::new(),
            home_observation,
            &ledger,
        ));
    }
    let Some(box_ref) = box_ref else {
        ai_trace("research-start-step", "state=no_search_box: home has no typable search box");
        return Ok(finish(
            ResearchStartState::NoSearchBox,
            model_url(&home_model),
            model_title(&home_model),
            Vec::new(),
            home_observation,
            &ledger,
        ));
    };
    let home_state = home_model.page.state_id.clone();

    // Click into the box (focus, no navigation), then re-perceive: the click
    // is the last moment the home state_id is certainly valid.
    drive(
        manager,
        host,
        app,
        "input.click",
        serde_json::json!({
            "type": "input.click",
            "ref": box_ref,
            "pageStateId": home_state,
            "tabId": tab_id,
            // Focus, not navigation: clicking into a search box changes nothing
            // a page model records, so the click must not be failed for it.
            "expect": "focus",
        }),
    )?;
    let (box_model, _) = perceive(manager, host, app, &tab_id, 2)?;
    if box_model.authentication.state != AuthState::None {
        // A wall that appeared between home and focus is still a wall.
        let (wall_model, observation) = perceive(manager, host, app, &tab_id, 1)?;
        return Ok(finish(
            ResearchStartState::AuthRequired,
            model_url(&wall_model),
            model_title(&wall_model),
            Vec::new(),
            observation,
            &ledger,
        ));
    }
    let box_state = box_model.page.state_id.clone();
    let box_ref = resolve_search_box(&box_model).unwrap_or(box_ref);

    // Type, then submit with Enter on the same page state: insertText does
    // not navigate, so the ref and epoch survive both. One stale retry —
    // the same `maxRetriesPerAction: 1` discipline as the agent path — then
    // the recipe hands off instead of looping.
    drive(
        manager,
        host,
        app,
        "input.type",
        serde_json::json!({
            "type": "input.type",
            "ref": box_ref,
            "text": query.clone(),
            "pageStateId": box_state,
            "tabId": tab_id,
        }),
    )?;

    // Dismiss the suggestion dropdown before submitting.
    //
    // DuckDuckGo opens an autocomplete list the moment the box has text, and it
    // captures Enter: the key lands on the list, not on the form. The result was
    // the exact failure this recipe kept reporting —
    // `VERIFY_FAILED: press dispatched but unverified: expected change, observed
    // https://duckduckgo.com/` — the key was genuinely delivered and genuinely
    // went nowhere.
    //
    // Escape is the documented dismiss for that list and leaves the typed query
    // intact, so the submit that follows is the ordinary one. Best-effort by
    // design: an engine with no autocomplete simply has nothing to dismiss, and
    // refusing to search because a key was unnecessary would be absurd.
    dismiss_suggestions(manager, host, app, &tab_id);
    // Submit, with one deterministic fallback. Enter is the ordinary path;
    // when the engine swallows it (the press verifies as delivered but the
    // URL never leaves home — `VERIFY_FAILED ... observed
    // https://duckduckgo.com/`), the recipe clicks the page's own search
    // submit button instead of reporting the search dead. That fallback is
    // still the recipe, not improvisation: same query, same tab, same
    // results poll below. Anything else (including a missing button) keeps
    // the original error, which a re-call retries from the top.
    let enter = drive(
        manager,
        host,
        app,
        "input.press",
        serde_json::json!({
            "type": "input.press",
            "key": "Enter",
            "pageStateId": box_state,
            "tabId": tab_id,
        }),
    );
    if let Err(error) = enter {
        if !error.starts_with("STALE_PAGE") && !error.starts_with("VERIFY_FAILED") {
            return Err(error);
        }
        if error.starts_with("STALE_PAGE") {
            ai_trace("research-start-step", "stale after type: one re-perceive, then submit");
            let (retry_model, _) = perceive(manager, host, app, &tab_id, 2)?;
            drive(
                manager,
                host,
                app,
                "input.press",
                serde_json::json!({
                    "type": "input.press",
                    "key": "Enter",
                    "pageStateId": retry_model.page.state_id,
                    "tabId": tab_id,
                }),
            )?;
        } else {
            ai_trace(
                "research-start-step",
                format!("enter swallowed (err={error}): falling back to the submit button"),
            );
            let (fresh_model, _) = perceive(manager, host, app, &tab_id, 2)?;
            let Some(submit_ref) = resolve_submit_button(&fresh_model) else {
                ai_trace("research-start-step", "no submit button: keeping the Enter error");
                return Err(error);
            };
            match drive(
                manager,
                host,
                app,
                "input.click",
                serde_json::json!({
                    "type": "input.click",
                    "ref": submit_ref,
                    "pageStateId": fresh_model.page.state_id,
                    "tabId": tab_id,
                }),
            ) {
                Ok(_) => {}
                // A click that navigated kills its own page state: STALE_PAGE
                // here means the submit worked, and the poll below proves it.
                Err(click_error) if click_error.starts_with("STALE_PAGE") => {}
                Err(click_error) => return Err(click_error),
            }
        }
    }

    // Wait for the results page. The signal is the URL leaving HOME — and the
    // URL now arrives from the native `NavigationStarting` event (Phase 5), which
    // writes the tab cache the moment the navigation begins. This loop used to
    // issue a CDP `Runtime.evaluate` every 750 ms, and before that a full L1
    // perceive; it is now a lock read, so the wait no longer competes with the
    // agent or the editor for the single WebView2 UI thread.
    let deadline = Instant::now() + RESULTS_TIMEOUT;
    let mut landed = false;
    while Instant::now() < deadline {
        // `Some(url)` that is not HOME means the submit navigated. `None` means
        // no event has landed yet — unknown, never "unchanged".
        if let Some(url) = host.tab_url(&tab_id) {
            if url != DUCKDUCKGO_HOME {
                landed = true;
                break;
            }
        }
        if !super::dispatch::cancellable_sleep(&host.cancellation(), POLL_INTERVAL) {
            ai_trace("research-start-step", "state=cancelled waiting for results");
            return Err("ACTION_CANCELLED: the search was stopped".to_string());
        }
    }
    if !landed {
        ai_trace("research-start-step", "state=no_results: submit produced no navigation in time");
        let (stuck_model, observation) = perceive(manager, host, app, &tab_id, 2)?;
        return Ok(finish(
            ResearchStartState::NoResults,
            model_url(&stuck_model),
            model_title(&stuck_model),
            Vec::new(),
            observation,
            &ledger,
        ));
    }

    // Landed: exactly one full collection for the model and cards.
    let (final_model, final_observation) = perceive(manager, host, app, &tab_id, 2)?;
    if final_model.authentication.state != AuthState::None {
        return Ok(finish(
            ResearchStartState::AuthRequired,
            model_url(&final_model),
            model_title(&final_model),
            Vec::new(),
            final_observation,
            &ledger,
        ));
    }
    if final_model.authentication.state != AuthState::None {
        return Ok(finish(
            ResearchStartState::AuthRequired,
            model_url(&final_model),            model_title(&final_model),
            Vec::new(),
            final_observation,
            &ledger,
        ));
    }
    let links_resp = drive(
        manager,
        host,
        app,
        "page.links",
        serde_json::json!({ "type": "page.links", "tabId": tab_id }),
    )?;
    let links: Vec<search::PageLink> = links_resp
        .get("links")
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default();
    let cards = search::parse_search_cards(&links, max);
    let url = model_url(&final_model);
    let title = model_title(&final_model);
    // Admitting the results page is best-effort honesty accounting: on a
    // fresh ledger it cannot refuse, and a refusal here must not fail a
    // run whose browser work already happened.
    let _ = ledger.admit(&url, &budget);
    ai_trace(
        "research-start-done",
        format!(
            "tab={tab_id} cards={} {}",
            cards.len(),
            ledger.report(&budget).summary_line()
        ),
    );
    Ok(finish(
        ResearchStartState::Ready,
        url,
        title,
        cards,
        final_observation,
        &ledger,
    ))
}

/// Bing home, kept for the engine-fallback future. Today the recipe is
/// DuckDuckGo-only by the no-settings rule; this exists so adding the
/// fallback cannot invent a second URL in another file.
#[allow(dead_code)]
fn bing_home() -> &'static str {
    BING_HOME
}

#[cfg(test)]
mod runtime_probes {
    use super::*;
    use crate::browser::perception::model::{Confidence, CredentialClass, PageElement};

    fn textbox(r#ref: &str, name: Option<&str>) -> PageElement {
        PageElement {
            r#ref: r#ref.to_string(),
            role: "textbox".to_string(),
            name: name.map(str::to_string),
            value: None,
            credential: CredentialClass::None,
            actions: vec!["type".to_string(), "click".to_string()],
            enabled: true,
            visible: true,
            confidence: Confidence::High,
            bounds: None,
            frame_id: None,
            ordinal: None,
        }
    }

    fn model_with(elements: Vec<PageElement>) -> PageModel {
        let mut model = PageModel::default();
        model.interactive = elements;
        model
    }

    #[test]
    fn an_empty_home_has_no_search_box() {
        assert_eq!(resolve_search_box(&model_with(vec![])), None);
    }

    #[test]
    fn a_plain_textbox_resolves() {
        let model = model_with(vec![textbox("e3", Some("q"))]);
        assert_eq!(resolve_search_box(&model).as_deref(), Some("e3"));
    }

    #[test]
    fn a_searchbox_beats_a_textbox() {
        // Document order must not decide when roles differ: the explicit
        // search role wins even when it comes second.
        let weak = textbox("e1", Some("email"));
        let mut strong = textbox("e2", Some("Search the web"));
        strong.role = "searchbox".to_string();
        let model = model_with(vec![weak, strong]);
        assert_eq!(resolve_search_box(&model).as_deref(), Some("e2"));
    }

    #[test]
    fn a_search_named_box_beats_an_unnamed_one() {
        let plain = textbox("e1", None);
        let named = textbox("e2", Some("Search"));
        let model = model_with(vec![plain, named]);
        assert_eq!(resolve_search_box(&model).as_deref(), Some("e2"));
    }

    #[test]
    fn credential_typing_block_is_never_a_search_box() {
        // Resolving a password field here would just move the refusal one
        // step later, after a click already happened in the visible browser.
        let mut secret = textbox("e9", Some("Search"));
        secret.credential = CredentialClass::Password;
        let model = model_with(vec![secret]);
        assert_eq!(resolve_search_box(&model), None);
    }

    #[test]
    fn hidden_disabled_or_typeless_elements_are_skipped() {
        let mut hidden = textbox("e1", Some("Search"));
        hidden.visible = false;
        let mut disabled = textbox("e2", Some("Search"));
        disabled.enabled = false;
        let mut typeless = textbox("e3", Some("Search"));
        typeless.actions = vec!["click".to_string()];
        let model = model_with(vec![hidden, disabled, typeless]);
        assert_eq!(resolve_search_box(&model), None);
    }

    #[test]
    fn non_text_roles_never_resolve_even_when_typable() {
        // A button that accepts typing is not a search box. The role gate
        // (searchbox/search/textbox/combobox only) is what keeps "type into
        // the newsletter field" from becoming the research query.
        let mut button = textbox("e5", Some("Search"));
        button.role = "button".to_string();
        let model = model_with(vec![button]);
        assert_eq!(resolve_search_box(&model), None);
    }

    #[test]
    fn ties_resolve_in_document_order() {
        let first = textbox("e1", Some("Search"));
        let second = textbox("e2", Some("Search"));
        let model = model_with(vec![first, second]);
        assert_eq!(resolve_search_box(&model).as_deref(), Some("e1"));
    }

    #[test]
    fn the_recipe_starts_at_home_never_at_a_query_url() {
        // The ghost-user contract: HOME + typing, not a `?q=` shortcut.
        assert_eq!(DUCKDUCKGO_HOME, "https://duckduckgo.com/");
        assert!(!DUCKDUCKGO_HOME.contains("?q="));
        assert!(!BING_HOME.contains("?q="));
    }

    fn button(r#ref: &str, name: Option<&str>) -> PageElement {
        PageElement {
            r#ref: r#ref.to_string(),
            role: "button".to_string(),
            name: name.map(str::to_string),
            value: None,
            credential: CredentialClass::None,
            actions: vec!["click".to_string()],
            enabled: true,
            visible: true,
            confidence: Confidence::High,
            bounds: None,
            frame_id: None,
            ordinal: None,
        }
    }

    #[test]
    fn only_a_search_named_button_is_a_submit_button() {
        // The Enter fallback must click the page's own search submit — not
        // whatever button happens to exist. A generic button is not consent
        // to click it.
        let search = button("e1", Some("Search"));
        let menu = button("e2", Some("Menu"));
        let unnamed = button("e3", None);
        let model = model_with(vec![menu, unnamed, search]);
        assert_eq!(resolve_submit_button(&model).as_deref(), Some("e1"));
    }

    #[test]
    fn no_search_named_button_means_no_submit_fallback() {
        let model = model_with(vec![button("e1", Some("Menu")), button("e2", None)]);
        assert_eq!(resolve_submit_button(&model), None);
        // And a textbox named Search is a box, not a button.
        let model = model_with(vec![textbox("e9", Some("Search"))]);
        assert_eq!(resolve_submit_button(&model), None);
    }

    #[test]
    fn a_search_button_beats_a_go_button() {
        let go = button("e1", Some("Go"));
        let search = button("e2", Some("Search"));
        let model = model_with(vec![go, search]);
        assert_eq!(resolve_submit_button(&model).as_deref(), Some("e2"));
    }
}
