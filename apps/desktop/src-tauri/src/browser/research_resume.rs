//! Verified resume: the evidence-based half of the takeover contract.
//!
//! Takeover hands a walled tab to the human and records the domain blocked.
//! This module is what happens after the human finishes: it re-perceives the
//! EXACT tab, classifies the LIVE page with the same definition expansion
//! used, and only then decides.
//!
//! ## The rule it enforces
//!
//! Resume never trusts the takeover action itself. "The user clicked I'm human"
//! is an event, not evidence. Evidence is a fresh perception whose title and
//! auth state no longer classify as a wall:
//!
//! - Wall still present, or the tab unreadable → nothing is unblocked,
//!   ownership is untouched, and the report says so with the evidence
//!   attached. Calling resume early or twice is safe: it changes nothing.
//! - Wall gone → the block is lifted, ownership returns to the agent, and the
//!   live page is inspected and normalized exactly like an expansion lead, so
//!   the recovered source enters the candidate pool with honest provenance.
//!
//! A recovered page keeps its tab: the tab was protected, never closed, and a
//! cleared challenge resolves into a reusable working-set slot the same way a
//! committed expansion does.

use serde::{Deserialize, Serialize};

use super::host::BrowserHost;
use super::perception::model::PageModel;
use super::research_candidates::{self, MediaCandidate};
use super::research_expand::{classify_wall, probe_media, ExpandProgress};
use super::research_session::SkipReason;
use super::runtime::BrowserRuntimeManager;
use crate::ai::trace::ai_trace;

/// Refusal code: the task has no unrecovered wall to resume.
pub const RESEARCH_NO_WALL_TO_RESUME: &str = "RESEARCH_NO_WALL_TO_RESUME";

/// What one resume call decided, and on what evidence.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumeReport {
    pub task_id: String,
    pub tab_id: String,
    /// True only when a fresh perception proved the challenge gone AND the
    /// recovered page was admitted. Never true on trust.
    pub wall_cleared: bool,
    /// False when the tab could not be read at all. That is neither "still a
    /// wall" nor "cleared" — there is no evidence either way, so everything
    /// stays as it was.
    pub verified: bool,
    /// The live title, so the agent can quote what it decided on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_title: Option<String>,
    /// The live URL, which is also what the recovered candidate (if any) cites
    /// as provenance. A human may have navigated elsewhere while solving the
    /// challenge; the report describes what IS there, not what was expected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence_url: Option<String>,
    /// Present only when the recovered page normalized into a candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate: Option<MediaCandidate>,
    /// Why the recovered page did not become a candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<SkipReason>,
    /// Usable candidates and distinct domains after this call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<ExpandProgress>,
}

fn drive(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    op: &str,
    command: serde_json::Value,
) -> Result<serde_json::Value, String> {
    ai_trace("research-resume-step", format!("op={op}"));
    manager.request_embedded(command, host, app).map_err(|error| {
        ai_trace("research-resume-step-error", format!("op={op} err={error}"));
        error
    })
}

fn progress_of(
    manager: &mut BrowserRuntimeManager,
    task_id: &str,
) -> Result<ExpandProgress, String> {
    manager.with_research_task(task_id, |task| ExpandProgress {
        usable_candidates: task.usable_candidate_count(),
        distinct_domains: task.ledger.distinct_domains(),
    })
}

/// Verify one takeover tab and, only on evidence, recover it.
///
/// `tab_id` names the tab the human just held. When `None`, the task's most
/// recent unrecovered wall is used — "resume the wall" never needs a tab id
/// the agent might get wrong.
pub fn resume_once(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    task_id: &str,
    tab_id: Option<&str>,
) -> Result<ResumeReport, String> {
    // Resolve the tab before touching the browser, so a mistake costs nothing.
    let (tab_id, expected_url) = match tab_id {
        Some(tab) => {
            let expected = manager.with_research_task(task_id, |task| {
                task.outcomes
                    .iter()
                    .rev()
                    .find(|outcome| {
                        outcome.tab_id.as_deref() == Some(tab)
                            && matches!(
                                outcome.skipped,
                                Some(SkipReason::AuthRequired) | Some(SkipReason::WallBlocked)
                            )
                    })
                    .map(|outcome| outcome.url.clone())
            })?;
            let Some(expected) = expected else {
                return Err(format!(
                    "{RESEARCH_NO_WALL_TO_RESUME}: {tab} holds no recorded wall for {task_id}"
                ));
            };
            (tab.to_string(), expected)
        }
        None => manager
            .with_research_task(task_id, |task| task.wall_outcome_tab())?
            .ok_or_else(|| {
                format!("{RESEARCH_NO_WALL_TO_RESUME}: {task_id} has no unrecovered wall")
            })?,
    };

    // Fresh perception of the EXACT tab. This is the whole contract: nothing
    // below trusts the takeover, the human's word, or the pre-takeover model.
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
    let Some(model) = model else {
        ai_trace(
            "research-resume-unverified",
            format!("tab={tab_id} the tab could not be read"),
        );
        return Ok(ResumeReport {
            task_id: task_id.to_string(),
            tab_id,
            wall_cleared: false,
            verified: false,
            evidence_title: None,
            evidence_url: Some(expected_url),
            candidate: None,
            skipped: None,
            progress: Some(progress_of(manager, task_id)?),
        });
    };
    let evidence_title = Some(model.page.title.clone());
    let live_url = if model.page.url.is_empty() {
        expected_url.clone()
    } else {
        model.page.url.clone()
    };

    if let Some(reason) = classify_wall(&model) {
        let label = match reason {
            SkipReason::AuthRequired => "auth_required",
            _ => "wall_blocked",
        };
        ai_trace(
            "research-resume-wall-still-present",
            format!("tab={tab_id} reason={label}"),
        );
        // Deliberately no mutation: the block stays, ownership stays with the
        // human, the tab stays protected. Resuming early changes nothing, so
        // the agent can check without fear of spending the recovery.
        return Ok(ResumeReport {
            task_id: task_id.to_string(),
            tab_id,
            wall_cleared: false,
            verified: true,
            evidence_title,
            evidence_url: Some(live_url),
            candidate: None,
            skipped: None,
            progress: Some(progress_of(manager, task_id)?),
        });
    }

    // The challenge is gone from the live page — but the page itself may be a
    // different failure: a recovered tab can land on a 404 (moved content,
    // an expired challenge redirect). That is not a candidate and not a
    // re-block: the domain stays eligible, the URL is consumed, the tab is
    // committed back into the working set. wall_cleared is still true — the
    // challenge IS gone — with no candidate and the reason stated.
    if research_candidates::not_found_title(&model.page.title) {
        ai_trace(
            "research-resume-not-found",
            format!("tab={tab_id} url={live_url}"),
        );
        manager.with_research_task(task_id, |task| {
            task.clear_blocked(&expected_url);
            task.record_skip(&live_url, Some(tab_id.as_str()), SkipReason::NotFound);
            task.open_tab_for(&tab_id, &live_url);
            task.commit_tab(&tab_id);
        })?;
        // Ownership returns to the agent exactly as on the cleared path: the
        // wall is verified gone, so the human's exclusive hold is over. The
        // tab is Inspecting-turned-Reusable by now, so the wall guard passes.
        drive(
            manager,
            host,
            app,
            "session.resume",
            serde_json::json!({ "type": "session.resume", "tabId": tab_id }),
        )?;
        return Ok(ResumeReport {
            task_id: task_id.to_string(),
            tab_id,
            wall_cleared: true,
            verified: true,
            evidence_title,
            evidence_url: Some(live_url),
            candidate: None,
            skipped: Some(SkipReason::NotFound),
            progress: Some(progress_of(manager, task_id)?),
        });
    }

    // The challenge is gone from the live page. Lift the block for the domain
    // that was actually blocked — then inspect what IS there, which may not
    // be what the lead promised if the human navigated while solving.
    ai_trace(
        "research-resume-cleared",
        format!("tab={tab_id} url={live_url}"),
    );
    manager.with_research_task(task_id, |task| {
        task.clear_blocked(&expected_url);
        // The tab record moves off Protected BEFORE the ownership handoff
        // below: a plain resume refuses protected wall tabs (that is the
        // whole point of the guard), and this call has already earned the
        // transition with fresh-perception evidence above.
        task.open_tab_for(&tab_id, &live_url);
    })?;
    // Ownership back to the agent, cached pre-human models dropped, fresh
    // observation taken — the same transition a plain resume performs.
    drive(
        manager,
        host,
        app,
        "session.resume",
        serde_json::json!({ "type": "session.resume", "tabId": tab_id }),
    )?;
    // Inspect the recovered page exactly like an expansion lead: same probe,
    // same normalization, same admission. A cleared wall resolves into a
    // committed, reusable working-set slot.
    let probe = probe_media(host, app, &tab_id);
    let candidate = probe.as_ref().map(|value| {
        research_candidates::normalize(value, &live_url, Some(tab_id.as_str()))
    });
    let presentable = candidate
        .as_ref()
        .map(MediaCandidate::is_presentable)
        .unwrap_or(false);
    let admitted = manager.with_research_task(task_id, |task| {
        let outcome = task.record_source(
            &live_url,
            Some(tab_id.as_str()),
            candidate.clone().filter(|c| c.is_presentable()),
        );
        if outcome.is_ok() {
            task.commit_tab(&tab_id);
        }
        outcome
    });
    if let Err(error) = admitted {
        ai_trace(
            "research-resume-refused",
            format!("tab={tab_id} err={error}"),
        );
        manager.with_research_task(task_id, |task| {
            task.record_skip(&live_url, Some(tab_id.as_str()), SkipReason::Refused(error.clone()));
        })?;
        return Err(error);
    }

    Ok(ResumeReport {
        task_id: task_id.to_string(),
        tab_id,
        wall_cleared: true,
        verified: true,
        evidence_title,
        evidence_url: Some(live_url),
        candidate: candidate.filter(|c| c.is_presentable()),
        skipped: if presentable {
            None
        } else {
            Some(SkipReason::NoMedia)
        },
        progress: Some(progress_of(manager, task_id)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resume_report_serializes_its_verdict_plainly() {
        let cleared = ResumeReport {
            task_id: "research-1".into(),
            tab_id: "tab-3".into(),
            wall_cleared: true,
            verified: true,
            evidence_title: Some("City Skyline Stock Footage".into()),
            evidence_url: Some("https://example.com/clip".into()),
            candidate: None,
            skipped: None,
            progress: Some(ExpandProgress {
                usable_candidates: 1,
                distinct_domains: 1,
            }),
        };
        let json = serde_json::to_string(&cleared).expect("report must serialize");
        assert!(json.contains(r#""wall_cleared":true"#), "{json}");
        assert!(json.contains(r#""verified":true"#), "{json}");
        let blocked = ResumeReport {
            wall_cleared: false,
            verified: false,
            ..cleared
        };
        let json = serde_json::to_string(&blocked).expect("report must serialize");
        // An unverifiable tab must never read as cleared, and must not carry a
        // candidate field of its own (`usable_candidates` inside progress is
        // the ledger's count, not a candidate).
        assert!(json.contains(r#""wall_cleared":false"#), "{json}");
        assert!(!json.contains(r#""candidate":"#), "{json}");
    }
}
