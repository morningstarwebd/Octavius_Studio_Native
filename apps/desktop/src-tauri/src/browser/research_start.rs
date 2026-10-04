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

fn obs_str(observation: &serde_json::Value, key: &str) -> String {
    observation
        .get(key)
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string()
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
    let mut last = None;
    loop {
        match perceive(manager, host, app, tab_id, 1) {
            Ok((model, _)) => {
                let ready = !model.page.loading && !model.interactive.is_empty();
                if ready {
                    ai_trace("research-start-step", "state=ready: document committed");
                    return Ok(model);
                }
                last = Some(model);
            }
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
            // Hand back whatever we last saw so the caller can still report an
            // honest state instead of inventing one.
            return Ok(last.unwrap_or_default());
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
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
    .filter(|tab| existing.iter().any(|known| known.id == *tab));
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
    if let Err(error) = drive(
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
    ) {
        if !error.starts_with("STALE_PAGE") {
            return Err(error);
        }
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
    }

    // Wait for the results page: the URL leaving HOME is the signal, not any
    // model content. An auth wall mid-flight is a state, not an error.
    let deadline = Instant::now() + RESULTS_TIMEOUT;
    let mut landed = false;
    while Instant::now() < deadline {
        std::thread::sleep(POLL_INTERVAL);
        let (model, observation) = perceive(manager, host, app, &tab_id, 1)?;
        if model.authentication.state != AuthState::None {
            ai_trace("research-start-step", "state=auth_required on results flight");
            return Ok(finish(
                ResearchStartState::AuthRequired,
                model_url(&model),
                model_title(&model),
                Vec::new(),
                observation,
                &ledger,
            ));
        }
        let url = model_url(&model);
        if url != DUCKDUCKGO_HOME {
            landed = true;
            break;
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

    // Results page: full perceive + structural links → cards. Only the
    // results PAGE is admitted — the links are leads until opened.
    let (final_model, final_observation) = perceive(manager, host, app, &tab_id, 2)?;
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
mod tests {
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
}
