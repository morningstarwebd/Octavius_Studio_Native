//! Domain module: research_session.rs

use crate::*;
use super::super::*;

/// Report one research task's measured progress.
///
/// Read-only. Exists so the agent can re-read coverage between expansion
/// steps without having to keep its own count ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â which would be a claim, not a
/// measurement.
#[tauri::command]
pub(crate) async fn octavius_browser_research_status(
	state: State<'_, AppState>,
	task_id: String,
) -> Result<browser::research_session::TaskReport, String> {
	let budget = browser::research_budget::ResearchBudget::MEDIA_WEB;
	state
		.browser
		.lock()
		.with_research_task(&task_id, |task| task.report(&budget))
}

/// Open the next discovered lead in its own persistent tab.
///
/// One lead per call, deliberately: a wall on the third site must not cost the
/// other nine, and the agent stays able to steer between sites. The tab stays
/// open ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â this is the visible trail.
#[tauri::command]
pub(crate) async fn octavius_browser_research_expand(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
) -> Result<browser::research_expand::ExpandReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-expand")?;
	let report = browser::research_expand::expand_once(
		&mut state.browser.lock(),
		&state.browser_host,
		&app,
		&task_id,
	)?;
	// Expansion opens (and sometimes recycles) tabs: the panel's tab strip
	// follows the same view stream as every other mutation.
	emit_browser_host_state(&app, &state);
	Ok(report)
}

/// Hand a tab to the human, keeping the tab, the session and the URL.
///
/// The deterministic half of the AUTH HARD-PAUSE. `browser_take_control` already
/// does this; this command additionally records WHY (so the agent's next move
/// is takeover rather than a retry) and leaves the research task untouched ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
/// no new tab, no new task, no lost session.
#[tauri::command]
pub(crate) async fn octavius_browser_research_takeover(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
	tab_id: Option<String>,
	reason: String,
) -> Result<serde_json::Value, String> {
let wanted = tab_id
		.clone()
		.or_else(|| state.browser_host.active_tab_id())
		.ok_or_else(|| format!("{}: no embedded tab", browser::host::HOST_UNAVAILABLE))?;
// Mark the domain blocked BEFORE the human touches anything, and only if it
	// is genuinely one of this task's walls ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a page the agent was reading when
	// it hit a login is a source to come back to, not one to abandon.
	//
	// Both wall kinds count. A bot-protection interstitial is exactly as final
	// as a login, and matching only `AuthRequired` meant a `wall_blocked` tab
	// found nothing here.
	let wall_url = {
		let mut manager = state.browser.lock();
		manager.with_research_task(&task_id, |task| {
			task.outcomes
				.iter()
				.rev()
				.find(|outcome| {
					outcome.tab_id.as_deref() == Some(wanted.as_str())
						&& matches!(
							outcome.skipped,
							Some(browser::research_session::SkipReason::AuthRequired)
								| Some(browser::research_session::SkipReason::WallBlocked)
						)
				})
				.map(|outcome| outcome.url.clone())
		})?
	};
	if let Some(url) = wall_url {
		let mut manager = state.browser.lock();
		manager.with_research_task(&task_id, |task| {
			task.mark_blocked(&url);
			// The tab IS the challenge the human must solve. It must never be
			// recycled into another site, whatever else the working set says.
			task.protect_tab(&wanted);
		})?;
	}
// Always address the tab we just resolved and possibly blocked, so ownership
	// moves on exactly the surface the ledger recorded as the wall.
	let mut command = serde_json::json!({ "type": "session.take_control", "tabId": serde_json::json!(wanted) });
	let response = agent_browser_request(&app, &state, command)?;
	crate::ai::trace::ai_trace(
		"research-takeover",
		format!("task={task_id} tab={wanted} reason={reason}"),
	);
	Ok(response)
}

/// Verify a takeover tab and, only on evidence, recover it.
///
/// The agent calls this after the human finishes with a wall ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never
/// `session.resume` straight into expansion for a research wall, because a
/// plain resume hands ownership back on trust. This command re-perceives the
/// exact tab and classifies the LIVE page: wall still present (or unreadable)
/// leaves the block, the ownership and the tab untouched; wall gone lifts the
/// block, returns the tab to the agent, and admits the recovered page like an
/// expansion lead.
#[tauri::command]
pub(crate) async fn octavius_browser_research_resume(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
	tab_id: Option<String>,
) -> Result<browser::research_resume::ResumeReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-resume")?;
	browser::research_resume::resume_once(
		&mut state.browser.lock(),
		&state.browser_host,
		&app,
		&task_id,
		tab_id.as_deref(),
	)
}

/// Research-start coordinator: the deterministic initial search recipe.
///
/// ONE tool call runs the whole ghost-user opening ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â research tab, engine
/// HOME, visible click/type/submit, results poll ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â through the same embedded
/// funnel the agent drives by hand. The command ensures the host first (no
/// worker fallback exists anywhere on this path), then emits the final
/// observation so the panel shows the page the recipe actually landed on.
#[tauri::command]
pub(crate) async fn octavius_browser_research_start(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	query: String,
	count: Option<u8>,
) -> Result<browser::research_start::ResearchStartReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-start")?;
	let mut manager = state.browser.lock();
	// The task is minted BEFORE the search, so a failure mid-recipe still
	// leaves a task holding the query: the agent can then report what was
	// attempted, and a retry threads the same task instead of starting from
	// nothing with a reset count.
	let task_id = manager.create_research_task(query.clone(), "duckduckgo".to_string());
	let mut report = match browser::research_start::begin(
		&mut manager,
		&state.browser_host,
		&app,
		query,
		count,
	) {
		Ok(report) => report,
		Err(error) => {
			crate::ai::trace::ai_trace("research-start-aborted", format!("task={task_id} err={error}"));
			return Err(error);
		}
	};
	manager.with_research_task(&task_id, |task| {
		task.search_tab = report.tab_id.clone();
		task.record_leads(report.results.clone());
	})?;
	if task_id.is_empty() {
		// The whole multi-stage contract (expand/discover/status/resume/
		// acquire/fulfill) keys off this handle. A successful-looking start
		// without one strands the run and pushes the model into hand-driving
		// the browser, so this is a named terminal error, never a quiet omit.
		return Err(
			"RESEARCH_SESSION_HANDLE_UNAVAILABLE: the research task was created but its handle could not be attached to the report"
				.to_string(),
		);
	}
	report.task_id = task_id;
	drop(manager);
	// The full observation is emitted on the event stream below for the panel;
	// it must NOT ride along in the tool result. It is a ~MB PageModel payload
	// that buries the fields the run actually needs (task_id first among them)
	// and invites the model to lose the handle. The tool result keeps a compact
	// pointer to the same page instead.
	let page_pointer = serde_json::json!({
		"url": report.url,
		"title": report.title,
		"tab_id": report.tab_id,
		"state": report.state,
	});
	if !report.observation.is_null() {
		app.emit("octavius://browser-event", &report.observation)
			.map_err(|error| error.to_string())?;
	}
	report.observation = page_pointer;
	// The recipe opened/navigated tabs: announce the resulting view so the
	// panel's tabs and address follow the same stream as every other mutation.
	emit_browser_host_state(&app, &state);
	Ok(report)
}

/// One adaptive discovery round for an existing research task.
///
/// The missing behaviour behind "thin coverage": a single result page cannot
/// contain ten publishers, so a run that stops when its first page is exhausted
/// stops at whatever that page happened to hold. This asks the next related
/// question on the SAME search tab and folds whatever new domains it finds into
/// the same task ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â same `task_id`, same ledger, same candidates.
#[tauri::command]
pub(crate) async fn octavius_browser_research_discover(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
) -> Result<serde_json::Value, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-discover")?;
	let mut manager = state.browser.lock();
	let query = manager
		.with_research_task(&task_id, |task| task.next_discovery_query())?
		.ok_or_else(|| {
			"RESEARCH_DISCOVERY_EXHAUSTED: every related query for this task has already been asked"
				.to_string()
		})?;
	crate::ai::trace::ai_trace(
		"research-discover",
		format!("task={task_id} query={query:?}"),
	);
	let report = browser::research_start::discover_round(
		&mut manager,
		&state.browser_host,
		&app,
		&task_id,
		query.clone(),
		None,
	)?;
	let round = manager.with_research_task(&task_id, |task| {
		task.search_tab = report.tab_id.clone();
		task.absorb_leads(report.results.clone(), &query)
	})?;
	crate::ai::trace::ai_trace(
		"research-discover-done",
		format!("task={task_id} new_domains={}", round.new_domains),
	);
	drop(manager);
	// The round reuses the search tab and navigates it: same view stream.
	emit_browser_host_state(&app, &state);
	Ok(serde_json::json!({
		"task_id": task_id,
		"query": query,
		"state": report.state,
		"url": report.url,
		"results": report.results.len(),
		"new_domains": round.new_domains,
	}))
}

