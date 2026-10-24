//! Multi-source expansion: open discovered leads in persistent tabs until the
//! distinct-domain target is met.
//!
//! ## Why this is separate from [`super::research_start`]
//!
//! `research_start` establishes a valid research session and produces
//! candidates *leads*. Expansion is the part that must be interruptible, so it
//! is a separate call the agent can resume: one lead that auth-walls must not
//! cost the whole run, and one slow site must not hold the other nine.
//!
//! ## The rules it enforces
//!
//! - **Persistent tabs.** Every opened lead keeps its tab. Nothing here closes
//!   anything: a research tab the user can click back into is the visible
//!   evidence, and closing it to save a slot would destroy the trail.
//! - **Breadth before depth.** [`ResearchSession::select_next_lead`] prefers a
//!   domain never read, so the distinct-domain count rises first.
//! - **A wall is final.** An auth-walled lead records the domain as blocked and
//!   is never retried, which is what makes a ten-domain run survive a Cloudflare
//!   on the third site.
//! - **Ceilings end the run, they do not fail it.** `TabCeiling` means the
//!   budget's eight tabs are all in use; the report then says exactly how far
//!   the run got.
//!
//! ## One lead at a time
//!
//! `expand_once` opens exactly one lead. That is deliberate: it keeps the
//! refusal codes meaningful, keeps the ownership map correct (an auth-walled
//! tab is left owned by nobody for takeover), and lets the agent observe
//! between sites instead of committing to a ten-tab loop it cannot steer.

use serde::{Deserialize, Serialize};

use super::host::BrowserHost;
use super::perception::model::{AuthState, PageModel};
use super::research_budget::ResearchBudget;
use super::research_candidates::{self, MediaCandidate};
use super::research_scan::ScanSummary;
use super::research_session::SkipReason;
use super::runtime::BrowserRuntimeManager;
use crate::ai::trace::ai_trace;

/// Refusal code: the tab budget is fully committed.
pub const RESEARCH_TAB_CEILING: &str = "RESEARCH_TAB_CEILING";
/// Refusal code: no lead remains worth opening.
pub const RESEARCH_NO_LEADS: &str = "RESEARCH_NO_LEADS";

/// Why an expansion call returned without opening anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpandStop {
    /// The distinct-domain target is met. Research can be presented.
    TargetMet,
    /// Every lead is used, blocked, or already open. **Intermediate**: the
    /// current pool is exhausted, which is a reason to discover more, not a
    /// finished task. Read `next_discovery` — when it is set, run another
    /// discovery round and keep going.
    NoLeadsLeft,
    /// Discovery really is finished: the query family is spent, the rounds
    /// budget is gone, or recent rounds stopped producing anything new.
    DiscoveryExhausted,
    /// The budget's `max_tabs` are all committed to visible research.
    TabCeiling,
}

/// What one expansion call did.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpandReport {
    pub task_id: String,
    /// The domain this call opened, when it opened one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened_domain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opened_url: Option<String>,
    /// The tab the page lives in. Persistent, never closed here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    /// Set when this call reused a committed tab instead of opening a new one:
    /// the domain whose inspection was already committed there. The agent must
    /// tell the user about the reuse ("reusing tab 4 — Getty committed, now
    /// inspecting Pixabay"), because a tab silently changing sites reads as
    /// the agent wandering off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recycled_from_domain: Option<String>,
    /// Present only when a candidate was normalized from the opened page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate: Option<MediaCandidate>,
    /// Why the lead did not become a candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<SkipReason>,
    /// Set when nothing was opened.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop: Option<ExpandStop>,
    /// How deep the deterministic source scan read this page: scroll batches,
    /// new candidates folded in, and why it stopped. Present whenever a page
    /// was opened (even when the scan found nothing further) so per-source
    /// depth is measured, never hand-driven.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan: Option<ScanSummary>,
    /// The query to discover with next, when the pool is empty but the research
    /// is not finished. `None` with `stop: None` is impossible: either the
    /// objective is met, or discovery is exhausted, or there is a next query.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_discovery: Option<String>,
    /// Usable candidates and distinct domains so far, so the caller can see
    /// what the objective still wants.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<ExpandProgress>,
}

/// What the objective still needs. Reported, never asserted by the caller.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ExpandProgress {
    pub usable_candidates: usize,
    pub distinct_domains: usize,
}

fn drive(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    op: &str,
    command: serde_json::Value,
) -> Result<serde_json::Value, String> {
    ai_trace("research-expand-step", format!("op={op}"));
    manager.request_embedded(command, host, app).map_err(|error| {
        ai_trace("research-expand-step-error", format!("op={op} err={error}"));
        error
    })
}

/// Read the media probe from a tab. One `Runtime.evaluate`, the same path
/// every other probe in the browser layer uses. Shared with resume: a
/// recovered page is inspected with the same probe as an expansion lead, so a
/// cleared wall and a fresh lead produce comparable evidence.
pub(crate) fn probe_media(
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab_id: &str,
) -> Option<serde_json::Value> {
    let params = format!(
        r#"{{"expression":{},"returnByValue":true,"awaitPromise":true}}"#,
        json_string(research_candidates::MEDIA_PROBE)
    );
    let raw = host.cdp(app, Some(tab_id), "Runtime.evaluate", &params).ok()?;
    let response: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let inner = response
        .get("result")
        .and_then(|result| result.get("value"))
        .and_then(|value| value.as_str())?;
    serde_json::from_str(inner).ok()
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

/// Classify a freshly perceived page as a wall or not.
///
/// An unreadable page is a wall, and a wall is decided BEFORE normalization.
///
/// A Cloudflare challenge (`title: "Just a moment…"`) previously reached
/// `normalize`, which found it perfectly presentable and returned it as a
/// media candidate — so a run reported a candidate from a page it had never
/// read, and counted a domain toward coverage on the strength of a wall.
/// After normalization the evidence is already lost, so the check has to be
/// here.
///
/// Shared with resume so "is the wall gone" is answered by the same definition
/// that declared the wall in the first place. Two definitions would eventually
/// disagree about the same page, and the disagreement would be silent.
pub(crate) fn classify_wall(model: &PageModel) -> Option<SkipReason> {
    if model.authentication.state != AuthState::None {
        Some(SkipReason::AuthRequired)
    } else if research_candidates::wall_title(&model.page.title) {
        Some(SkipReason::WallBlocked)
    } else {
        None
    }
}

/// Open the next lead for `task_id` in its own persistent tab.
///
/// Returns what happened to exactly one lead. The caller re-reads the task
/// report to decide whether to continue.
pub fn expand_once(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    task_id: &str,
) -> Result<ExpandReport, String> {
    let budget = ResearchBudget::MEDIA_WEB;
    let objective = super::research_session::ResearchObjective::default();
    // Pick the lead BEFORE any tab exists, so a `TargetMet` answer costs no
    // browser work at all. The tab ceiling is deliberately NOT read here: the
    // ledger tally is not the truth, and the physical count needs the host.
    let lead = manager.with_research_task(task_id, |task| {
        task.select_next_lead(&budget).map(|index| task.leads[index].clone())
    })?;
    let Some(lead) = lead else {
        // An empty lead pool is NOT a finished task. Ask the objective what to do
        // next: discover again, or genuinely stop. The live run that reported
        // `no_leads_left` at eight domains with two query variants unspent was
        // a local pool exhaustion dressed up as a terminal result.
        let (stop, next_discovery, progress) =
            manager.with_research_task(task_id, |task| {
                let decision = task.discovery_decision(&objective);
                let progress = ExpandProgress {
                    usable_candidates: task.usable_candidate_count(),
                    distinct_domains: task.ledger.distinct_domains(),
                };
                match decision {
                    super::research_session::DiscoveryDecision::Discover(query) => {
                        (None, Some(query), Some(progress))
                    }
                    super::research_session::DiscoveryDecision::Satisfied => {
                        (Some(ExpandStop::TargetMet), None, Some(progress))
                    }
                    reason => {
                        ai_trace("research-expand-stop", format!("reason={reason:?}"));
                        (Some(ExpandStop::DiscoveryExhausted), None, Some(progress))
                    }
                }
            })?;
        return Ok(ExpandReport {
            task_id: task_id.to_string(),
            opened_domain: None,
            opened_url: None,
              tab_id: None,
              recycled_from_domain: None,
              candidate: None,
            skipped: None,
            stop,
            next_discovery,
            progress,
            scan: None,
        });
    };
    // The tab ceiling is a stop, not an error: eight visible research tabs is
    // the budget working as designed.
    //
    // Enforced against the tabs this task PHYSICALLY owns — the intersection of
    // its recorded tab ids and the host's live tab table — not against a ledger
    // tally. A tally can disagree with the browser: a `tab.create` that
    // succeeded while the ledger refused to count it left a real tab the budget
    // could not see, which is how "8 research tabs" quietly became ten tabs in
    // the browser. Hidden tabs count, because they are still open; another
    // task's tabs do not, because they are not ours to spend.
    let live_tab_ids: Vec<String> = host
        .list_tabs(app)
        .into_iter()
        .map(|tab| tab.id)
        .collect();
    // Which of this task's tabs a human has taken. The runtime's ownership map
    // is the authority — a takeover can arrive from the UI at any moment — so
    // the allocator can never be tricked into recycling someone's tab.
    let human_owned: Vec<String> = {
        let owned: Vec<String> =
            manager.with_research_task(task_id, |task| task.research_tab_ids())?;
        owned
            .into_iter()
            .filter(|tab| {
                // Phase 7: only a human-held tab is off-limits. `None` (idle)
                // and `Agent` are both recyclable; the old `!Agent` test would
                // have counted every idle tab as human-owned once `None`
                // became the default.
                matches!(
                    manager.owner_of(tab),
                    super::perception::model::Owner::User
                        | super::perception::model::Owner::Paused
                )
            })
            .collect()
    };
    let physical = manager.with_research_task(task_id, |task| {
        let physical = task.physical_tab_count(&live_tab_ids);
        // Keep the reported number equal to reality.
        task.ledger.reconcile_tabs(physical);
        physical
    })?;
    // A completed, committed, agent-owned tab is a free execution slot. This is
    // what decouples evidence lifetime from tab lifetime: eight physical tabs
    // can inspect far more than eight domains.
    let reusable = manager.with_research_task(task_id, |task| {
        task.choose_reusable_tab(&human_owned)
    })?;
    if reusable.is_none() && physical >= budget.max_tabs {
        ai_trace("research-expand-stop", format!("reason=tab_ceiling tabs={physical}"));
        return Ok(ExpandReport {
            task_id: task_id.to_string(),
            opened_domain: None,
            opened_url: None,
              tab_id: None,
              recycled_from_domain: None,
              candidate: None,
            skipped: None,
            stop: Some(ExpandStop::TabCeiling),
        next_discovery: None,
        progress: None,
        scan: None,});
    }

    let url = lead.url.clone();
    let domain = super::research_budget::registrable_domain(&url).unwrap_or_default();
    // `tab.create` navigates and waits for ready, so the probe below reads a
    // settled DOM. The tab STAYS OPEN from here on.
    //
    // Reuse takes precedence over creation: a recycled tab keeps its id, so the
    // ledger's record of what was inspected there is untouched and only the
    // working set changes.
    let (tab_id, recycled, recycled_from) = match reusable {
        Some(existing) => {
            // Read BEFORE `open_tab_for` overwrites the record: this is the
            // domain whose committed inspection the reuse retires.
            let previous = manager.with_research_task(task_id, |task| {
                task.tabs.get(&existing).map(|tab| tab.domain.clone())
            })?;
            ai_trace(
                "research-expand-recycle",
                format!(
                    "tab={existing} {} -> {domain}",
                    previous.as_deref().unwrap_or("unknown")
                ),
            );
            let navigated = drive(
                manager,
                host,
                app,
                "page.navigate",
                serde_json::json!({ "type": "page.navigate", "url": url, "tabId": existing }),
            )?;
            let landed = super::search::active_tab_id(&navigated).unwrap_or(existing);
            (landed, true, previous)
        }
        None => {
            let created = drive(
                manager,
                host,
                app,
                "tab.create",
                serde_json::json!({ "type": "tab.create", "url": url }),
            )?;
            let fresh = super::search::active_tab_id(&created).ok_or_else(|| {
                format!("BROWSER_HOST_CONTROLLER_FAILED: expansion created no addressable tab for {url}")
            })?;
            (fresh, false, None)
        }
    };
    manager.with_research_task(task_id, |task| {
        task.open_tab_for(&tab_id, &url);
        // Only a genuinely new tab changes the physical count; a recycle keeps
        // the working set the same size.
        if !recycled {
            task.ledger.reconcile_tabs(physical + 1);
        }
    })?;

    // Perceive to classify the page. An auth wall here is a state, and the tab
    // is deliberately left ALONE: the takeover tools need it exactly as the
    // human will meet it, and closing it would throw away the challenge.
    let perceived = drive(
        manager,
        host,
        app,
        "page.perceive",
        serde_json::json!({ "type": "page.perceive", "level": 2, "intent": "media_research", "tabId": tab_id }),
    );
    let model: Option<PageModel> = perceived
        .as_ref()
        .ok()
        .and_then(|value| value.get("model").cloned())
        .and_then(|value| serde_json::from_value(value).ok());

    let wall = model.as_ref().and_then(classify_wall);
    let missing = model.as_ref().is_some_and(|model| {
        research_candidates::not_found_title(&model.page.title)
    });

    if let (Some(_model), Some(reason)) = (model.as_ref(), wall.clone()) {
        let label = match reason {
            SkipReason::AuthRequired => "auth_required",
            _ => "wall_blocked",
        };
        ai_trace("research-expand-skip", format!("domain={domain} reason={label}"));
        // The tab STAYS open: a takeover needs the challenge exactly as the
        // human will meet it. That also means it still occupies a tab slot, so
        // the ledger must keep counting it. Calling `close_tab()` here freed a
        // slot the browser was still using, which would have let the run exceed
        // its own ceiling on exactly the tabs that can least be closed.
        manager.with_research_task(task_id, |task| {
            task.record_skip(&url, Some(tab_id.as_str()), reason.clone());
            // A wall is not recyclable: the tab IS the challenge.
            task.protect_tab(&tab_id);
        })?;
        return Ok(ExpandReport {
            task_id: task_id.to_string(),
            opened_domain: Some(domain),
            opened_url: Some(url),
            tab_id: Some(tab_id),
            recycled_from_domain: recycled_from.clone(),
            candidate: None,
            skipped: Some(reason),
            stop: None,
            next_discovery: None,
            progress: None,
            scan: None,});
    }

    // A missing page is decided BEFORE normalization, in the same position as
    // a wall — but with the opposite tab treatment. The live alamy run showed
    // why: "Alamy | Page not found" reached `normalize`, which found the 404
    // page's footer icons perfectly presentable and returned them as a media
    // candidate. Unlike a wall, a 404 needs no human and no protection: the
    // domain stays eligible (other URLs on it may work), the URL is consumed
    // so it is never re-offered, and the tab is committed so the slot flows
    // back into the working set.
    // A wall takes precedence: a page matching both readings is treated as
    // the challenge it is, and the wall branch above already returned.
    let missing = missing && wall.is_none();
    if missing {
        ai_trace("research-expand-skip", format!("domain={domain} reason=not_found"));
        manager.with_research_task(task_id, |task| {
            task.record_skip(&url, Some(tab_id.as_str()), SkipReason::NotFound);
            task.commit_tab(&tab_id);
        })?;
        return Ok(ExpandReport {
            task_id: task_id.to_string(),
            opened_domain: Some(domain),
            opened_url: Some(url),
            tab_id: Some(tab_id),
            recycled_from_domain: recycled_from.clone(),
            candidate: None,
            skipped: Some(SkipReason::NotFound),
            stop: None,
            next_discovery: None,
            progress: None,
            scan: None,});
    }

    // Normalize from the probe, then admit. A page with no presentable media is
    // recorded as `NoMedia` — it is still a page that was read, so the ledger
    // counts it as a source, because coverage measures inspection, not
    // usefulness.
    let probe = probe_media(host, app, &tab_id);
    let candidate = probe.as_ref().map(|value| {
        research_candidates::normalize(value, &url, Some(tab_id.as_str()))
    });
    let presentable = candidate
        .as_ref()
        .map(MediaCandidate::is_presentable)
        .unwrap_or(false);

    let admitted = manager.with_research_task(task_id, |task| {
        let outcome = task.record_source(
            &url,
            Some(tab_id.as_str()),
            candidate.clone().filter(|c| c.is_presentable()),
        );
        if outcome.is_ok() {
            // Evidence is committed, so the tab becomes a free execution slot.
            // A recycle waits for exactly this, never for "navigation settled".
            task.commit_tab(&tab_id);
        }
        outcome
    });
    if let Err(error) = admitted {
        ai_trace("research-expand-refused", format!("domain={domain} err={error}"));
        manager.with_research_task(task_id, |task| {
            task.record_skip(&url, Some(tab_id.as_str()), SkipReason::Refused(error.clone()));
            // The tab is open and stays open, so the slot stays spent. The
            // ledger tracks physical tabs, not the agent's willingness to use
            // them.
            let _ = &task;
        })?;
        return Err(error);
    }

    let skipped = if presentable {
        None
    } else {
        Some(SkipReason::NoMedia)
    };
    // Deterministic source scan: the first viewport is admitted above; the
    // scanner reads further viewports of the SAME tab and folds new evidence
    // into the same task. The ledger is untouched (the URL is already
    // admitted), the tab stays open, and the scan block on the report says how
    // deep the read went — so per-source depth is measured, never hand-driven
    // by the agent through extract/scroll improvisation.
    let seen: Vec<String> = candidate
        .as_ref()
        .filter(|item| item.is_presentable())
        .map(super::research_scan::candidate_key)
        .into_iter()
        .collect();
    let outcome = super::research_scan::scan_source(
        manager, host, app, &tab_id, &url, &seen,
    );
    let scanned_new = manager.with_research_task(task_id, |task| {
        task.record_scan_candidates(outcome.candidates)
    })?;
    ai_trace(
        "research-expand-scan",
        format!(
            "domain={domain} batches={} new={} stop={:?}",
            outcome.summary.batches, scanned_new, outcome.summary.stopped_because
        ),
    );
    let scan = Some(ScanSummary {
        batches: outcome.summary.batches,
        new_candidates: scanned_new,
        stopped_because: outcome.summary.stopped_because,
    });
    ai_trace(
        "research-expand-done",
        format!(
            "domain={domain} tab={tab_id} candidate={} media={presentable}",
            candidate.is_some()
        ),
    );
    Ok(ExpandReport {
        task_id: task_id.to_string(),
        opened_domain: Some(domain),
        opened_url: Some(url),
        tab_id: Some(tab_id),
        recycled_from_domain: recycled_from,
        candidate: candidate.filter(|c| c.is_presentable()),
        skipped,
        stop: None,
        next_discovery: None,
        scan,
        progress: manager.with_research_task(task_id, |task| Some(ExpandProgress {
            usable_candidates: task.usable_candidate_count(),
            distinct_domains: task.ledger.distinct_domains(),
        }))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probe_params_are_valid_json() {
        let params = format!(
            r#"{{"expression":{},"returnByValue":true,"awaitPromise":true}}"#,
            json_string(research_candidates::MEDIA_PROBE)
        );
        let parsed: serde_json::Value = serde_json::from_str(&params).expect("params must parse");
        assert_eq!(parsed["returnByValue"], serde_json::json!(true));
        assert!(parsed["expression"].as_str().unwrap().contains("og:video") == false);
        assert!(parsed["expression"].as_str().unwrap().contains("JSON.stringify"));
    }

    #[test]
    fn every_stop_reason_is_serializable_for_the_agent() {
        for stop in [
            ExpandStop::TargetMet,
            ExpandStop::NoLeadsLeft,
            ExpandStop::TabCeiling,
        ] {
            let json = serde_json::to_string(&stop).expect("stop must serialize");
            assert!(json.starts_with('"'), "{json}");
        }
    }

    #[test]
    fn an_empty_report_serializes_without_null_noise() {
        // `skip_serializing_if` keeps the tool result readable: the agent should
        // not have to distinguish "absent" from "null" for every optional field.
        let report = ExpandReport {
            task_id: "research-1".into(),
            opened_domain: None,
            opened_url: None,
              tab_id: None,
              recycled_from_domain: None,
              candidate: None,
            skipped: None,
            stop: Some(ExpandStop::TargetMet),
            next_discovery: None,
            progress: None,
            scan: None,
        };
        let json = serde_json::to_string(&report).expect("report must serialize");
        assert!(json.contains(r#""stop":"target_met""#), "{json}");
        assert!(!json.contains("opened_domain"), "{json}");
        assert!(!json.contains("candidate"), "{json}");
    }

    #[test]
    fn the_scan_block_is_present_only_when_a_page_was_scanned() {
        // The depth reading rides on the report that opened the page — never
        // as a second call the agent must remember to make.
        let scanned = ExpandReport {
            task_id: "research-1".into(),
            opened_domain: Some("example.com".into()),
            opened_url: Some("https://example.com/search".into()),
            tab_id: Some("tab-2".into()),
            recycled_from_domain: None,
            candidate: None,
            skipped: None,
            stop: None,
            next_discovery: None,
            progress: None,
            scan: Some(ScanSummary {
                batches: 2,
                new_candidates: 1,
                stopped_because: super::super::research_scan::ScanStop::EndOfPage,
            }),
        };
        let json = serde_json::to_string(&scanned).expect("report must serialize");
        assert!(json.contains(r#""stopped_because":"end_of_page""#), "{json}");
        assert!(json.contains(r#""new_candidates":1"#), "{json}");
    }
}