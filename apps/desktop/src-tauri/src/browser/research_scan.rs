//! Deterministic per-source scanning: one opened lead, bounded scroll +
//! fresh-probe batches, evidence folded into the same task.
//!
//! ## The gap this closes
//!
//! `research_expand` used to read exactly one viewport per lead: open →
//! perceive → probe → normalize → admit. On a ten-result listing page that is
//! one page read and at most one candidate, and the agent filled the gap by
//! hand-driving extract/scroll loops — the improvisation the browser-first
//! contract forbids. The scanner owns that loop natively: after expansion
//! opens the tab and rules out walls, it scrolls a bounded number of
//! viewports, re-probes after each, and folds every new presentable candidate
//! into the SAME task.
//!
//! ## What it deliberately does NOT touch
//!
//! The ledger. The URL was already admitted once by `record_source`, and the
//! ledger measures *inspection* — re-admitting one URL per batch would either
//! double-count coverage or refuse as `ALREADY_INSPECTED`. Scan batches only
//! grow the candidate pool (via [`ResearchSession::record_scan_candidates`]),
//! never the coverage counters. Scoring, budgets, acquisition, validation and
//! fulfillment are untouched: this changes how much evidence one page yields,
//! not what any of it means.
//!
//! [`ResearchSession::record_scan_candidates`]: super::research_session::ResearchSession::record_scan_candidates

use serde::{Deserialize, Serialize};

use super::host::BrowserHost;
use super::research_candidates::MediaCandidate;
use super::research_expand::probe_media;
use super::runtime::BrowserRuntimeManager;
use crate::ai::trace::ai_trace;
use crate::browser::research_candidates;

/// How many scroll batches one scan may run. Each batch is two full page
/// collections (the scroll's own fresh read plus its settling read) plus one
/// cheap media probe — bounded, because an unbounded scroll is a hang wearing
/// a loop's name.
pub const SCAN_MAX_BATCHES: usize = 4;
/// The per-batch yield goal: one batch answers "what NEW footage appeared in
/// this viewport", one card per exposed `<video src>`, up to this many. Four
/// batches at target is the 15–20 depth the product requires — not five
/// cards total, which would mistake one viewport for a source inspection.
pub const SCAN_BATCH_TARGET: usize = 5;
/// The total cap: batches stop here even on a page that keeps yielding.
pub const SCAN_MAX_NEW: usize = SCAN_BATCH_TARGET * SCAN_MAX_BATCHES;
/// One scroll step in CSS pixels. Inside the funnel's clamp, large enough to
/// move a result listing, small enough not to leap over it.
pub const SCAN_SCROLL_DY: f64 = 1200.0;

/// Why a scan stopped. Reported, never asserted by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanStop {
    /// Enough new presentable candidates were collected.
    TargetMet,
    /// A scroll changed nothing: the page has no more content below.
    EndOfPage,
    /// Two consecutive batches produced nothing new: further scrolling reads
    /// the same cards again.
    NoNewEvidence,
    /// The batch budget ran out with evidence still arriving.
    BatchCeiling,
    /// Cancellation was observed between batches: what was found so far is
    /// kept, and the scan ends here rather than after one more viewport.
    Stopped,
}

/// The scan block on the expansion report: depth measured, not claimed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub batches: usize,
    pub new_candidates: usize,
    pub stopped_because: ScanStop,
}

/// What one scan found.
pub struct ScanOutcome {
    pub candidates: Vec<MediaCandidate>,
    pub summary: ScanSummary,
}

/// The identity of one card across batches: same provenance page, same direct
/// URL, same title reads as the same card seen twice. Pure, so the dedup rule
/// is unit-tested without a window.
pub fn candidate_key(candidate: &MediaCandidate) -> String {
    format!(
        "{}|{}|{}",
        candidate.provenance_url,
        candidate.direct_media_url.as_deref().unwrap_or(""),
        candidate.title.as_deref().unwrap_or(""),
    )
}

/// The pure stop rule: collected new candidates, consecutive empty batches,
/// batches run. Returns the stop when the scan is over.
///
/// Tested exhaustively below: a loop whose exit condition cannot be read off
/// the code is a loop that will one day not exit.
pub fn should_stop(collected: usize, empty_streak: usize, batches: usize) -> Option<ScanStop> {
    if collected >= SCAN_MAX_NEW {
        Some(ScanStop::TargetMet)
    } else if empty_streak >= 2 {
        Some(ScanStop::NoNewEvidence)
    } else if batches >= SCAN_MAX_BATCHES {
        Some(ScanStop::BatchCeiling)
    } else {
        None
    }
}

/// Scan one opened source tab: scroll, re-probe, collect what is new.
///
/// `seen` starts with the first viewport's candidate key (when expansion
/// produced one), so batch evidence is genuinely *new*. The tab stays open —
/// the scan never navigates, never closes, never changes ownership. A page
/// whose scroll refuses is finished (`EndOfPage`), not failed: refusing to
/// move is the page's honest answer about having no more content.
pub fn scan_source(
    manager: &mut BrowserRuntimeManager,
    host: &BrowserHost,
    app: &tauri::AppHandle,
    tab_id: &str,
    page_url: &str,
    seen: &[String],
) -> ScanOutcome {
    let mut known: Vec<String> = seen.to_vec();
    let mut fresh: Vec<MediaCandidate> = Vec::new();
    let mut batches = 0usize;
    let mut empty_streak = 0usize;
    let stopped_because = loop {
        if host.is_cancelled() {
            ai_trace("research-scan-stop", "reason=stopped");
            break ScanStop::Stopped;
        }
        if let Some(stop) = should_stop(fresh.len(), empty_streak, batches) {
            ai_trace(
                "research-scan-stop",
                format!("reason={stop:?} batches={batches} new={}", fresh.len()),
            );
            break stop;
        }
        let scrolled = manager.request_embedded(
            serde_json::json!({
                "type": "input.scroll",
                "deltaY": SCAN_SCROLL_DY,
                "tabId": tab_id,
            }),
            host,
            app,
        );
        batches += 1;
        if let Err(error) = scrolled {
            // The scroll's own settling read demands a model transition, so a
            // page with nothing below fails the scroll instead of returning
            // an identical viewport. That failure IS the end-of-page signal.
            ai_trace("research-scan-stop", format!("reason=end_of_page err={error}"));
            break ScanStop::EndOfPage;
        }
        let probe = probe_media(host, app, tab_id);
        // One card per exposed video: a batch yields up to SCAN_BATCH_TARGET
        // new cards, capped per batch so one crowded viewport cannot spend the
        // whole scan budget in a single read.
        let batch: Vec<MediaCandidate> = probe
            .as_ref()
            .map(|value| research_candidates::normalize_each(value, page_url, Some(tab_id)))
            .unwrap_or_default()
            .into_iter()
            .filter(|item| {
                item.is_presentable() && !known.iter().any(|key| *key == candidate_key(item))
            })
            .take(SCAN_BATCH_TARGET)
            .collect();
        if batch.is_empty() {
            empty_streak += 1;
            continue;
        }
        // Cap the batch at the scan total: the stop rule fires on the next
        // check, and nothing past the cap is admitted.
        let room = SCAN_MAX_NEW.saturating_sub(fresh.len());
        let take = batch.len().min(room);
        ai_trace(
            "research-scan-batch",
            format!(
                "batch={batches} new={take} skipped_dups={}",
                batch.len() - take
            ),
        );
        for item in batch.into_iter().take(take) {
            known.push(candidate_key(&item));
            fresh.push(item);
        }
        empty_streak = 0;
    };
    let summary = ScanSummary {
        batches,
        new_candidates: fresh.len(),
        stopped_because,
    };
    ScanOutcome {
        candidates: fresh,
        summary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::research_candidates::Downloadability;

    fn card(provenance: &str, direct: Option<&str>, title: Option<&str>) -> MediaCandidate {
        MediaCandidate {
            source_domain: "example.com".to_string(),
            title: title.map(str::to_string),
            preview_url: Some("https://example.com/poster.jpg".to_string()),
            direct_media_url: direct.map(str::to_string),
            observed_media: Vec::new(),
            duration_ms: None,
            width: None,
            height: None,
            aspect_ratio: None,
            license: None,
            downloadability: Downloadability::Unknown,
            provenance_url: provenance.to_string(),
            tab_id: Some("tab-1".to_string()),
            trust: "untrusted-web-content".to_string(),
            retrieval_method: crate::browser::research_candidates::RetrievalMethod::BrowserProbe,
            evidence: direct.map(|url| {
                crate::browser::research_candidates::evidence_statement(
                    &crate::browser::research_candidates::ObservedMedia {
                        url: url.to_string(),
                        kind: crate::browser::research_candidates::ObservedMediaKind::Video,
                        evidence: crate::browser::research_candidates::ObservedMediaEvidence::VideoElement,
                        width: None,
                        height: None,
                        duration_ms: None,
                    },
                )
            }),
        }
    }

    #[test]
    fn the_card_key_distinguishes_cards_and_matches_repeats() {
        let first = card("https://example.com/a", Some("https://cdn.example/a.mp4"), Some("Dunes"));
        let same = card("https://example.com/a", Some("https://cdn.example/a.mp4"), Some("Dunes"));
        let other_media = card(
            "https://example.com/a",
            Some("https://cdn.example/b.mp4"),
            Some("Dunes"),
        );
        let other_title = card(
            "https://example.com/a",
            Some("https://cdn.example/a.mp4"),
            Some("Ridge"),
        );
        assert_eq!(candidate_key(&first), candidate_key(&same));
        assert_ne!(candidate_key(&first), candidate_key(&other_media));
        assert_ne!(candidate_key(&first), candidate_key(&other_title));
    }

    #[test]
    fn the_stop_rule_is_total_and_ordered() {
        // Target first: a full pool ends the scan even at the ceiling.
        assert_eq!(
            should_stop(SCAN_MAX_NEW, 7, SCAN_MAX_BATCHES),
            Some(ScanStop::TargetMet)
        );
        // Then evidence drought, then the ceiling.
        assert_eq!(should_stop(0, 2, 0), Some(ScanStop::NoNewEvidence));
        assert_eq!(
            should_stop(0, 0, SCAN_MAX_BATCHES),
            Some(ScanStop::BatchCeiling)
        );
        // Anything else keeps scanning.
        assert_eq!(should_stop(0, 0, 0), None);
        assert_eq!(should_stop(1, 1, 1), None);
        // Zero target can never happen, but if it did the scan must not run.
        assert_eq!(
            should_stop(usize::MAX, usize::MAX, usize::MAX),
            Some(ScanStop::TargetMet)
        );
    }

    #[test]
    fn the_scan_block_serializes_for_the_agent() {
        let summary = ScanSummary {
            batches: 3,
            new_candidates: 2,
            stopped_because: ScanStop::NoNewEvidence,
        };
        let json = serde_json::to_string(&summary).expect("scan summary must serialize");
        assert!(json.contains(r#""stopped_because":"no_new_evidence""#), "{json}");
        assert!(json.contains(r#""new_candidates":2"#), "{json}");
    }

    #[test]
    fn the_scan_bounds_are_sane_for_a_live_run() {
        // Four batches of two collections each is the cost ceiling per source;
        // the scroll step fits the funnel clamp it travels through. The depth
        // contract is explicit: per-batch target × batches = total cap, the
        // 15–20 range the product requires — not a 5-total that mistakes one
        // viewport for a source inspection.
        assert!(SCAN_MAX_BATCHES <= 4, "each batch is ~2 full collections");
        assert!(SCAN_SCROLL_DY > 0.0 && SCAN_SCROLL_DY <= 2000.0);
        assert!(SCAN_BATCH_TARGET >= 1);
        assert_eq!(SCAN_MAX_NEW, SCAN_BATCH_TARGET * SCAN_MAX_BATCHES);
        assert!(SCAN_MAX_NEW >= 15, "the scan must reach product depth");
    }
}
