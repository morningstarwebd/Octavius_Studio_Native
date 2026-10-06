//! NEXT 8.3 — the acquisition-aware fulfillment objective.
//!
//! Two different goals used to share one finish line:
//!
//! - the RESEARCH objective: inspect enough domains (coverage),
//! - the USER objective: bring home N usable assets (yield).
//!
//! A run could meet the first while failing the second and still report
//! success. This module separates the three metrics — coverage,
//! candidate floor, asset yield — and gives asset-requesting runs their
//! own terminal condition:
//!
//! ```text
//! fulfilled:  imported >= requested
//! exhausted:  not fulfilled, no viable candidate left, discovery spent
//! in progress: everything else, with directions on what to do next
//! ```
//!
//! Nothing here changes how research discovers, scores, budgets tabs, or
//! handles walls, nor how acquisition validates or gates. It only READS
//! that state (reusing `discovery_decision` and `select_next_lead`
//! verbatim, so the existing bounds — rounds, no-progress, ceilings —
//! are the bounds) and answers: are we done, are we out, or what next?

use serde::{Deserialize, Serialize};

use super::research_budget::ResearchBudget;
use super::research_candidates::{select_observed, ObservedMediaKind};
use super::research_scoring::{rank_candidates, RankedCandidate, ScorePreferences};
use super::research_session::{DiscoveryDecision, ResearchObjective, ResearchSession};

/// One registered asset: the proof that a request was (partly) fulfilled.
/// Identity is the content hash, so a deduplicated reuse counts — the user
/// got the bytes, which is what they asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImportedAssetRef {
    pub asset_id: String,
    pub sha256: String,
    pub source_url: String,
    pub rank: usize,
    pub score: i32,
}

/// The asset goal on a research task, plus the attempt ledger. Attempted
/// URLs are recorded for EVERY acquisition terminal (success or failure):
/// retrying a refused candidate is how an agent loop spins forever, and
/// the verdict below is what tells it to move on instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AssetGoal {
    pub requested: usize,
    #[serde(default)]
    pub imported: Vec<ImportedAssetRef>,
    /// Every source URL acquisition already ran to a terminal state.
    #[serde(default)]
    pub attempted: Vec<String>,
}

impl AssetGoal {
    pub fn new(requested: usize) -> Self {
        Self {
            requested,
            imported: Vec::new(),
            attempted: Vec::new(),
        }
    }

    pub fn record_attempt(&mut self, source_url: &str) {
        if !self.attempted.iter().any(|url| url == source_url) {
            self.attempted.push(source_url.to_string());
        }
    }

    pub fn record_import(&mut self, asset: ImportedAssetRef) {
        self.record_attempt(&asset.source_url.clone());
        if !self.imported.iter().any(|each| each.sha256 == asset.sha256) {
            self.imported.push(asset);
        }
    }
}

/// The fulfillment verdict. Three states, no ambiguity:
///
/// - `Fulfilled`: the user asked for N assets and N are registered.
/// - `Exhausted`: fewer than N, and there is genuinely nothing left to
///   try — no unattempted evidenced candidate, no unopened lead, no
///   discovery query within budget. The message states the honest
///   partial ("2 of 3"), never inflated by domain coverage.
/// - `InProgress`: work remains, and `next_step` says exactly what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FulfillmentState {
    Fulfilled,
    Exhausted,
    InProgress,
}

/// What the agent should do next. Not prose — a direction the tool
/// contract can act on without re-deriving it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FulfillmentNext {
    /// Unattempted evidenced candidates exist: acquire the next one.
    AcquireNext,
    /// No viable candidate, but discovery can continue: expand/discover.
    DiscoverMore,
    /// Nothing left: report the honest partial and stop.
    ReportPartial,
    /// Done: present the assets.
    Present,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FulfillmentVerdict {
    pub requested: usize,
    pub imported: usize,
    pub state: FulfillmentState,
    pub next: FulfillmentNext,
    /// Unattempted, ranked, evidenced candidates.
    pub remaining_viable: usize,
    /// Whether any discovery path remains within the existing budget.
    pub discovery_remaining: bool,
    /// The honest one-liner. Never mentions domain coverage as success.
    pub message: String,
}

/// Ranked candidates that could still become assets: they survived
/// scoring, the page exposed video evidence, and acquisition has not
/// run them to a terminal state yet.
pub fn viable_candidates(
    session: &ResearchSession,
    goal: &AssetGoal,
) -> Vec<RankedCandidate> {
    let pool = rank_candidates(
        &session.query,
        session.candidates.clone(),
        &ScorePreferences::default(),
    );
    pool
        .ranked
        .into_iter()
        .filter(|ranked| {
            !goal
                .attempted
                .iter()
                .any(|url| url == &ranked.candidate.provenance_url)
        })
        .filter(|ranked| {
            select_observed(
                &ranked.candidate.observed_media,
                ObservedMediaKind::Video,
            )
            .is_some()
        })
        .collect()
}

/// Whether any discovery path remains, reusing the existing machinery
/// verbatim: an unopened lead under the tab budget, or a next discovery
/// query the objective still allows. When this is false, no bounded
/// mechanism can produce another candidate — that is what makes an
/// `Exhausted` verdict honest rather than impatient.
pub fn discovery_remaining(
    session: &ResearchSession,
    budget: &ResearchBudget,
    objective: &ResearchObjective,
) -> bool {
    if session.select_next_lead(budget).is_some() {
        return true;
    }
    matches!(
        session.discovery_decision(objective),
        DiscoveryDecision::Discover(_)
    )
}

/// Assess fulfillment. Pure: reads session, goal, budget and objective,
/// mutates nothing. Coverage and candidate floors are deliberately NOT
/// inputs to success — a run with ten inspected domains and one asset
/// against a three-asset request is not fulfilled, full stop.
pub fn assess(
    session: &ResearchSession,
    goal: &AssetGoal,
    budget: &ResearchBudget,
    objective: &ResearchObjective,
) -> FulfillmentVerdict {
    let imported = goal.imported.len();
    if imported >= goal.requested {
        return FulfillmentVerdict {
            requested: goal.requested,
            imported,
            state: FulfillmentState::Fulfilled,
            next: FulfillmentNext::Present,
            remaining_viable: 0,
            discovery_remaining: false,
            message: format!("{imported} of {} assets imported", goal.requested),
        };
    }
    let viable = viable_candidates(session, goal).len();
    if viable > 0 {
        return FulfillmentVerdict {
            requested: goal.requested,
            imported,
            state: FulfillmentState::InProgress,
            next: FulfillmentNext::AcquireNext,
            remaining_viable: viable,
            discovery_remaining: true,
            message: format!(
                "{imported} of {} imported; {viable} viable candidate{} remain — acquire the next",
                goal.requested,
                if viable == 1 { "" } else { "s" }
            ),
        };
    }
    if discovery_remaining(session, budget, objective) {
        return FulfillmentVerdict {
            requested: goal.requested,
            imported,
            state: FulfillmentState::InProgress,
            next: FulfillmentNext::DiscoverMore,
            remaining_viable: 0,
            discovery_remaining: true,
            message: format!(
                "{imported} of {} imported; no viable candidate left — continue discovery (leads or queries remain within budget)",
                goal.requested
            ),
        };
    }
    FulfillmentVerdict {
        requested: goal.requested,
        imported,
        state: FulfillmentState::Exhausted,
        next: FulfillmentNext::ReportPartial,
        remaining_viable: 0,
        discovery_remaining: false,
        message: format!(
            "{imported} of {} acquired; no viable candidates and discovery budget spent",
            goal.requested
        ),
    }
}

#[cfg(test)]
mod research_fulfillment_tests {
    use super::super::research_candidates::{
        Downloadability, MediaCandidate, ObservedMedia, ObservedMediaEvidence, ObservedMediaKind,
    };
    use super::super::research_session::ResearchSession;
    use super::*;

    fn evidenced_candidate(url: &str, media_url: Option<&str>) -> MediaCandidate {
        let observed = media_url
            .map(|media| {
                vec![ObservedMedia {
                    url: media.to_string(),
                    kind: ObservedMediaKind::Video,
                    evidence: ObservedMediaEvidence::VideoElement,
                    width: Some(1280),
                    height: Some(720),
                    duration_ms: Some(10_000),
                }]
            })
            .unwrap_or_default();
        let evidence = observed
            .first()
            .map(crate::browser::research_candidates::evidence_statement);
        MediaCandidate {
            source_domain: "stock.example".to_string(),
            title: Some("City Skyline Clip".to_string()),
            preview_url: None,
            direct_media_url: media_url.map(str::to_string),
            observed_media: observed,
            duration_ms: Some(10_000),
            width: Some(1280),
            height: Some(720),
            aspect_ratio: Some("16:9".to_string()),
            license: None,
            downloadability: Downloadability::Unknown,
            provenance_url: url.to_string(),
            tab_id: None,
            trust: "untrusted-web-content".to_string(),
            retrieval_method: crate::browser::research_candidates::RetrievalMethod::BrowserProbe,
            evidence,
        }
    }

    fn session_with_candidates(urls: &[(&str, Option<&str>)]) -> ResearchSession {
        let mut session = ResearchSession::new(
            "research-test".to_string(),
            "city skyline footage".to_string(),
            "duckduckgo".to_string(),
        );
        for (url, media) in urls {
            session.candidates.push(evidenced_candidate(url, *media));
        }
        session
    }

    fn budget_and_objective() -> (ResearchBudget, ResearchObjective) {
        (
            ResearchBudget::MEDIA_WEB,
            ResearchObjective::default(),
        )
    }

    #[test]
    fn three_evidenced_candidates_fulfill_three() {
        // The 3/3 success path: three imports against a three-asset goal.
        let session = session_with_candidates(&[
            ("https://a.example/1", Some("https://cdn.example/a.mp4")),
            ("https://b.example/2", Some("https://cdn.example/b.mp4")),
            ("https://c.example/3", Some("https://cdn.example/c.mp4")),
        ]);
        let (budget, objective) = budget_and_objective();
        let mut goal = AssetGoal::new(3);
        for (i, url) in ["https://a.example/1", "https://b.example/2", "https://c.example/3"]
            .iter()
            .enumerate()
        {
            goal.record_import(ImportedAssetRef {
                asset_id: format!("asset-{i}"),
                sha256: format!("sha-{i}"),
                source_url: url.to_string(),
                rank: i + 1,
                score: 50,
            });
            let verdict = assess(&session, &goal, &budget, &objective);
            if i < 2 {
                assert_eq!(verdict.state, FulfillmentState::InProgress);
            }
        }
        let verdict = assess(&session, &goal, &budget, &objective);
        assert_eq!(verdict.state, FulfillmentState::Fulfilled);
        assert_eq!(verdict.next, FulfillmentNext::Present);
        assert_eq!(verdict.imported, 3);
        assert_eq!(verdict.message, "3 of 3 assets imported");
    }

    #[test]
    fn two_of_three_with_nothing_left_is_honest_exhaustion() {
        // 2/3, every other candidate attempted or unevidenced, no leads, no
        // queries left: the verdict must say "2 of 3", never success.
        let session = session_with_candidates(&[
            ("https://a.example/1", Some("https://cdn.example/a.mp4")),
            ("https://b.example/2", Some("https://cdn.example/b.mp4")),
            ("https://c.example/3", None),
        ]);
        let (budget, objective) = budget_and_objective();
        let mut goal = AssetGoal::new(3);
        goal.record_import(ImportedAssetRef {
            asset_id: "asset-0".to_string(),
            sha256: "sha-0".to_string(),
            source_url: "https://a.example/1".to_string(),
            rank: 1,
            score: 50,
        });
        goal.record_import(ImportedAssetRef {
            asset_id: "asset-1".to_string(),
            sha256: "sha-1".to_string(),
            source_url: "https://b.example/2".to_string(),
            rank: 2,
            score: 49,
        });
        // The unevidenced candidate was tried and refused.
        goal.record_attempt("https://c.example/3");
        // Spend the whole discovery family so nothing remains.
        let mut spent = session;
        for query in super::super::research_session::query_variants("city skyline footage") {
            spent.absorb_leads(Vec::new(), &query);
        }
        spent.no_progress_streak = 99;
        let verdict = assess(&spent, &goal, &budget, &objective);
        assert_eq!(verdict.state, FulfillmentState::Exhausted);
        assert_eq!(verdict.next, FulfillmentNext::ReportPartial);
        assert_eq!(verdict.imported, 2);
        assert!(verdict.message.contains("2 of 3"), "got {}", verdict.message);
        assert!(
            !verdict.message.contains("10") && !verdict.message.contains("domain"),
            "coverage must not appear in a yield verdict: {}",
            verdict.message
        );
    }

    #[test]
    fn failures_then_success_keep_the_run_alive() {
        // Two refused candidates must not end the run while an evidenced,
        // unattempted one remains: it stays viable, and importing it later
        // fulfills a one-asset goal.
        let session = session_with_candidates(&[
            ("https://a.example/1", None),
            ("https://b.example/2", None),
            ("https://c.example/3", Some("https://cdn.example/c.mp4")),
        ]);
        let (budget, objective) = budget_and_objective();
        let mut goal = AssetGoal::new(1);
        goal.record_attempt("https://a.example/1");
        goal.record_attempt("https://b.example/2");
        let verdict = assess(&session, &goal, &budget, &objective);
        assert_eq!(verdict.state, FulfillmentState::InProgress);
        assert_eq!(verdict.next, FulfillmentNext::AcquireNext);
        assert_eq!(verdict.remaining_viable, 1);
        goal.record_import(ImportedAssetRef {
            asset_id: "asset-c".to_string(),
            sha256: "sha-c".to_string(),
            source_url: "https://c.example/3".to_string(),
            rank: 1,
            score: 51,
        });
        let verdict = assess(&session, &goal, &budget, &objective);
        assert_eq!(verdict.state, FulfillmentState::Fulfilled);
    }

    #[test]
    fn insufficient_yield_with_leads_left_means_more_discovery() {
        // No viable candidate, but unopened leads exist: the verdict must
        // direct discovery, not exhaustion.
        let mut session = session_with_candidates(&[("https://a.example/1", None)]);
        session.record_leads(vec![
            super::super::search::SearchCard {
                title: "Fresh clip".to_string(),
                url: "https://fresh.example/9".to_string(),
                snippet: None,
                domain: "fresh.example".to_string(),
                position: 1,
            },
        ]);
        let (budget, objective) = budget_and_objective();
        let mut goal = AssetGoal::new(2);
        goal.record_attempt("https://a.example/1");
        let verdict = assess(&session, &goal, &budget, &objective);
        assert_eq!(verdict.state, FulfillmentState::InProgress);
        assert_eq!(verdict.next, FulfillmentNext::DiscoverMore);
        assert!(verdict.discovery_remaining);
        assert_eq!(verdict.remaining_viable, 0);
    }

    #[test]
    fn a_deduplicated_reuse_still_counts_as_fulfillment() {
        // The user asked for bytes in the library. A reuse delivers exactly
        // that, so it counts toward the goal like any import.
        let session = session_with_candidates(&[(
            "https://a.example/1",
            Some("https://cdn.example/a.mp4"),
        )]);
        let (budget, objective) = budget_and_objective();
        let mut goal = AssetGoal::new(1);
        goal.record_import(ImportedAssetRef {
            asset_id: "asset-existing".to_string(),
            sha256: "sha-a".to_string(),
            source_url: "https://a.example/1".to_string(),
            rank: 1,
            score: 50,
        });
        let verdict = assess(&session, &goal, &budget, &objective);
        assert_eq!(verdict.state, FulfillmentState::Fulfilled);
    }
}
