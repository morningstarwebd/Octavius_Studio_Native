//! Deterministic candidate scoring: order the pool, never judge it.
//!
//! ## Where this sits
//!
//! ```text
//! Browser -> Perception -> Normalization -> CandidateRecord -> Scoring
//! ```
//!
//! The scorer consumes [`MediaCandidate`] records and nothing else. It never
//! navigates, never perceives, never asks for missing metadata: if an
//! acquisition decision is needed, that is a separate step with its own
//! evidence, not hidden browser activity inside a sort.
//!
//! ## The rule: unknown is neutral, structurally
//!
//! Every dimension reports one of three standings — [`Standing::Positive`]
//! (evidence for), [`Standing::Negative`] (evidence against),
//! [`Standing::Unknown`] (no evidence) — and the points follow the standing:
//! positive adds, negative subtracts, unknown contributes exactly zero. An
//! unknown resolution therefore cannot reduce a score the way a missing field
//! would in a `unwrap_or(0)` scheme; the type makes "no evidence" and "bad
//! evidence" different values, so no caller can confuse them either.
//!
//! Concretely: `license: None` stays "terms not established" (never "free"),
//! `downloadability: Unknown` stays "not observed" (never "unavailable"),
//! `width: None` contributes nothing (never a low-resolution penalty).
//!
//! ## Two stages
//!
//! **Eligibility** discards what must never be presented — walls that slipped
//! the pool, blocked assets, unreadable pages, and pages with no connection
//! to the request — each with a reason. **Ranking** then orders the survivors.
//! A highly scored Cloudflare page is impossible by construction: it never
//! reaches the scorer.
//!
//! ## What the numbers mean
//!
//! Scores are comparative within one pool, not grades. A 62 does not mean
//! "62% good"; it means "ranks above the 48". Relevance dominates by weight,
//! provenance is a modifier (never a brand ranking), and diversity only
//! reorders near-ties — it cannot overpower a major relevance gap.

use serde::{Deserialize, Serialize};

use super::research_candidates::{wall_title, Downloadability, MediaCandidate};

/// Why a candidate was refused presentation, with the evidence attached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscardReason {
    /// The title classifies as an anti-bot interstitial. A wall is not a
    /// low-quality candidate; it is not a candidate at all.
    WallInterstitial,
    /// The asset is known-Blocked behind auth/CAPTCHA. Unknown
    /// downloadability is NOT this — only the explicit `Blocked` state.
    Unavailable,
    /// Neither title nor preview: the probe could not read the page.
    NotMedia,
    /// No query term appears in the title, domain, or provenance path. With
    /// only normalized evidence to go on, nothing connects this page to the
    /// request — and ranking it would be ranking on nothing.
    ClearlyIrrelevant,
}

impl DiscardReason {
    pub fn message(&self) -> &'static str {
        match self {
            DiscardReason::WallInterstitial => "page is an anti-bot interstitial",
            DiscardReason::Unavailable => "asset is known-blocked behind auth/CAPTCHA",
            DiscardReason::NotMedia => "page yielded no title or preview",
            DiscardReason::ClearlyIrrelevant => "no query term in title, domain, or provenance",
        }
    }
}

/// The three semantic states of evidence. The points follow the standing, so
/// "unknown" and "bad" can never be merged by accident downstream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Positive,
    Unknown,
    Negative,
}

/// One scored dimension, with the evidence it was scored on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreComponent {
    pub dimension: String,
    pub points: i32,
    pub standing: Standing,
    /// The fact, quoted or named, that produced the points. Never a judgment.
    pub basis: String,
}

/// How strongly the normalized evidence connects the candidate to the query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelevanceTier {
    Strong,
    Partial,
    Marginal,
}

/// The full score: a total plus every dimension that produced it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    pub total: i32,
    pub relevance: RelevanceTier,
    pub components: Vec<ScoreComponent>,
}

impl Score {
    /// The agent-facing explanation, grouped by standing: what counts for the
    /// candidate, what is unknown, what counts against it. Generated from the
    /// components, so it cannot drift from the number.
    pub fn explanation(&self) -> ScoreExplanation {
        let mut positive = Vec::new();
        let mut unknown = Vec::new();
        let mut negative = Vec::new();
        for component in &self.components {
            match component.standing {
                Standing::Positive => positive.push(component.basis.clone()),
                Standing::Unknown => unknown.push(component.basis.clone()),
                Standing::Negative => negative.push(component.basis.clone()),
            }
        }
        ScoreExplanation {
            positive,
            unknown,
            negative,
        }
    }
}

/// Grouped explanation lines. The agent quotes these instead of inventing
/// reasons the score does not contain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoreExplanation {
    pub positive: Vec<String>,
    pub unknown: Vec<String>,
    pub negative: Vec<String>,
}

/// Optional task requirements. Anything unset is neutral by construction: an
/// unstated aspect ratio must not penalize a known one, and an unstated
/// duration need must not punish a short clip.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScorePreferences {
    /// Desired shape, e.g. "9:16". Compared against the measured ratio only.
    pub aspect: Option<String>,
    /// Minimum acceptable width in px, when the task states one.
    pub min_width: Option<u32>,
    /// Acceptable duration window in ms, when the task states one.
    pub min_duration_ms: Option<u64>,
    pub max_duration_ms: Option<u64>,
}

/// A surviving candidate with its score and 1-based rank in the pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedCandidate {
    pub rank: usize,
    pub candidate: MediaCandidate,
    pub score: Score,
}

/// A discarded candidate and why. Kept (not dropped silently) so the agent can
/// explain a thin result instead of inflating it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscardedCandidate {
    pub candidate: MediaCandidate,
    pub reason: DiscardReason,
}

/// The ordered pool plus everything eligibility refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedPool {
    pub query: String,
    pub ranked: Vec<RankedCandidate>,
    pub discarded: Vec<DiscardedCandidate>,
}

/// Words that match everything in a stock library and therefore prove
/// nothing about relevance. Stripped before term matching so "footage" in a
/// title cannot buy relevance points for a footage query.
const GENERIC_TERMS: &[&str] = &[
    "a", "an", "the", "of", "for", "and", "or", "in", "on", "to", "with",
    "from", "by", "at", "is", "are", "find", "me", "need", "get", "want",
    "video", "videos", "footage", "clip", "clips", "stock", "free", "hd",
    "4k", "download",
];

/// Query terms that carry relevance signal, folded and de-duplicated.
fn query_terms(query: &str) -> Vec<String> {
    let mut terms = Vec::new();
    for raw in query.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()) {
        let term = raw.trim();
        if term.len() < 2 || GENERIC_TERMS.contains(&term) {
            continue;
        }
        if !terms.contains(&term.to_string()) {
            terms.push(term.to_string());
        }
    }
    terms
}

/// Folded whole-word tokens of a title, for term matching that does not let
/// "sky" match "skyline".
fn title_words(title: &str) -> Vec<String> {
    title
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| word.len() >= 2)
        .map(str::to_string)
        .collect()
}

fn component(
    dimension: &'static str,
    points: i32,
    standing: Standing,
    basis: impl Into<String>,
) -> ScoreComponent {
    debug_assert!(
        (standing == Standing::Unknown) == (points == 0),
        "unknown must contribute zero and only zero may be unknown: {dimension}"
    );
    ScoreComponent {
        dimension: dimension.to_string(),
        points,
        standing,
        basis: basis.into(),
    }
}

/// Score relevance from normalized evidence only: title words, then
/// domain/provenance substring matches. Returns `None` when nothing connects
/// the candidate to the request — the eligibility floor.
fn score_relevance(query_terms: &[String], candidate: &MediaCandidate) -> Option<(i32, RelevanceTier, Vec<ScoreComponent>)> {
    let mut points = 0;
    let mut notes = Vec::new();
    let folded_title = candidate
        .title
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();
    // The whole request phrasing, verbatim in the title, is the strongest
    // signal normalized evidence can carry. Only meaningful for multi-term
    // queries: with a single surviving term this would just duplicate the
    // term match below at nearly triple weight.
    if query_terms.len() > 1 {
        let phrase = query_terms.join(" ");
        if folded_title.contains(&phrase) {
            points += 20;
            notes.push(format!("title states the request verbatim ({phrase:?})"));
        }
    }
    let words = title_words(&folded_title);
    let mut title_hits = 0;
    for term in query_terms.iter().take(3) {
        if words.iter().any(|word| word == term) {
            title_hits += 1;
            points += 8;
            notes.push(format!("title contains {term:?}"));
        }
    }
    let haystack = format!(
        "{} {}",
        candidate.source_domain.to_ascii_lowercase(),
        candidate.provenance_url.to_ascii_lowercase()
    );
    let mut domain_hits = 0;
    for term in query_terms.iter().take(3) {
        if haystack.contains(term) {
            domain_hits += 1;
            points += 2;
        }
    }
    if domain_hits > 0 {
        notes.push(format!("{domain_hits} request term(s) in domain/provenance"));
    }
    if points == 0 {
        return None;
    }
    let tier = if points >= 16 {
        RelevanceTier::Strong
    } else if points >= 8 {
        RelevanceTier::Partial
    } else {
        RelevanceTier::Marginal
    };
    let tier_note = match tier {
        RelevanceTier::Strong => "strong",
        RelevanceTier::Partial => "partial",
        RelevanceTier::Marginal => "marginal",
    };
    let mut components = vec![component(
        "relevance",
        points,
        Standing::Positive,
        format!("{tier_note} query match ({title_hits} title term(s)): {}", notes.join("; ")),
    )];
    Some((points, tier, components))
}

/// Score one eligible candidate. Every branch produces a component, so the
/// explanation always accounts for the total.
fn score_candidate(
    query_terms: &[String],
    candidate: &MediaCandidate,
    prefs: &ScorePreferences,
) -> Option<Score> {
    let (relevance_points, tier, mut components) = score_relevance(query_terms, candidate)?;

    // Visual suitability: evidence the media can actually be looked at. A
    // poster and measured dimensions are weak signals given low weight — the
    // scorer has no pixels, and must not pretend otherwise.
    if let Some(preview) = candidate.preview_url.as_deref() {
        components.push(component(
            "visual",
            4,
            Standing::Positive,
            format!("poster exposed ({})", preview.chars().take(80).collect::<String>()),
        ));
    } else {
        components.push(component(
            "visual",
            0,
            Standing::Unknown,
            "no poster exposed".to_string(),
        ));
    }
    match (candidate.width, candidate.height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => {
            components.push(component(
                "visual",
                3,
                Standing::Positive,
                format!("measured dimensions {w}x{h}"),
            ));
        }
        _ => {
            components.push(component(
                "visual",
                0,
                Standing::Unknown,
                "dimensions not measured".to_string(),
            ));
        }
    }

    // Format suitability: scored only against a stated preference. An
    // unstated aspect leaves even a known ratio neutral.
    match (&prefs.aspect, &candidate.aspect_ratio) {
        (Some(want), Some(have)) if want == have => {
            components.push(component(
                "format",
                6,
                Standing::Positive,
                format!("aspect {have} matches the requested {want}"),
            ));
        }
        (Some(want), Some(have)) => {
            components.push(component(
                "format",
                -6,
                Standing::Negative,
                format!("aspect {have} is not the requested {want}"),
            ));
        }
        (Some(want), None) => {
            components.push(component(
                "format",
                0,
                Standing::Unknown,
                format!("aspect unknown; requested {want}"),
            ));
        }
        (None, _) => {
            components.push(component(
                "format",
                0,
                Standing::Unknown,
                "no aspect requested".to_string(),
            ));
        }
    }

    // Resolution suitability: known pixels score, known-low penalizes, unknown
    // is neutral. This is the structural unknown-is-not-bad case: `None` can
    // never take the `Some(w) if w < 1280` branch.
    match candidate.width {
        Some(w) if w >= 3840 => {
            components.push(component(
                "resolution",
                8,
                Standing::Positive,
                format!("4K evidence ({w}px wide)"),
            ));
        }
        Some(w) if w >= 1920 => {
            components.push(component(
                "resolution",
                5,
                Standing::Positive,
                format!("1080p+ evidence ({w}px wide)"),
            ));
        }
        Some(w) if w >= 1280 => {
            components.push(component(
                "resolution",
                2,
                Standing::Positive,
                format!("HD evidence ({w}px wide)"),
            ));
        }
        Some(w) if w > 0 => {
            components.push(component(
                "resolution",
                -6,
                Standing::Negative,
                format!("known-low resolution ({w}px wide)"),
            ));
        }
        _ => {
            components.push(component(
                "resolution",
                0,
                Standing::Unknown,
                "resolution not observed".to_string(),
            ));
        }
    }

    // Duration suitability: only against a stated window. Without one, a clip
    // is not "too short" or "nice and long" — it is a duration the task did
    // not constrain, reported and unscored.
    match (
        prefs.min_duration_ms,
        prefs.max_duration_ms,
        candidate.duration_ms,
    ) {
        (None, None, _) => {
            components.push(component(
                "duration",
                0,
                Standing::Unknown,
                match candidate.duration_ms {
                    Some(ms) => format!("duration {}s, no duration required", ms / 1000),
                    None => "duration not observed, none required".to_string(),
                },
            ));
        }
        (min, max, Some(ms)) => {
            let below = min.map(|lo| ms < lo).unwrap_or(false);
            let above = max.map(|hi| ms > hi).unwrap_or(false);
            if below || above {
                components.push(component(
                    "duration",
                    -4,
                    Standing::Negative,
                    format!("duration {}s outside the required window", ms / 1000),
                ));
            } else {
                components.push(component(
                    "duration",
                    4,
                    Standing::Positive,
                    format!("duration {}s inside the required window", ms / 1000),
                ));
            }
        }
        (_, _, None) => {
            components.push(component(
                "duration",
                0,
                Standing::Unknown,
                "duration not observed".to_string(),
            ));
        }
    }

    // Downloadability: known-good ranks, unknown stays unknown. There is no
    // branch in which `Unknown` subtracts — that is the point.
    match candidate.downloadability {
        Downloadability::Direct => {
            components.push(component(
                "downloadability",
                8,
                Standing::Positive,
                "direct media file exposed".to_string(),
            ));
        }
        Downloadability::Interactive => {
            components.push(component(
                "downloadability",
                3,
                Standing::Positive,
                "download affordance exists behind a click-through".to_string(),
            ));
        }
        Downloadability::Unknown => {
            components.push(component(
                "downloadability",
                0,
                Standing::Unknown,
                "acquisition not observed".to_string(),
            ));
        }
        Downloadability::Blocked => {
            // Unreachable: eligibility discards Blocked before scoring. Kept
            // as a backstop so a future caller that skips eligibility still
            // cannot rank a walled asset.
            components.push(component(
                "downloadability",
                -50,
                Standing::Negative,
                "asset is known-blocked".to_string(),
            ));
        }
    }

    // Provenance confidence: a modifier, never a brand ranking. Stated terms
    // are transparency evidence (+2); unstated terms are unknown, never "free"
    // and never a penalty. The trust tag is identical on every candidate, so
    // it carries no signal and is not scored.
    match candidate.license.as_deref() {
        Some(terms) => {
            components.push(component(
                "provenance",
                2,
                Standing::Positive,
                format!(
                    "terms stated at source ({})",
                    terms.chars().take(80).collect::<String>()
                ),
            ));
        }
        None => {
            components.push(component(
                "provenance",
                0,
                Standing::Unknown,
                "license terms not directly established".to_string(),
            ));
        }
    }

    let total = relevance_points + components.iter().skip(1).map(|c| c.points).sum::<i32>();
    Some(Score {
        total,
        relevance: tier,
        components,
    })
}

/// Eligibility: refuse what must never be presented, with the reason.
/// `None` means the candidate survives to ranking.
fn eligibility(candidate: &MediaCandidate, query_terms: &[String]) -> Option<DiscardReason> {
    if let Some(title) = candidate.title.as_deref() {
        if wall_title(title) {
            return Some(DiscardReason::WallInterstitial);
        }
    }
    if candidate.downloadability == Downloadability::Blocked {
        return Some(DiscardReason::Unavailable);
    }
    if !candidate.is_presentable() {
        return Some(DiscardReason::NotMedia);
    }
    if score_relevance(query_terms, candidate).is_none() {
        return Some(DiscardReason::ClearlyIrrelevant);
    }
    None
}

/// Score thresholds for the diversity pass: only candidates within this many
/// points of each other may be reordered for publisher spread.
const DIVERSITY_EPSILON: i32 = 8;
/// Same-domain runs longer than this trigger a swap attempt.
const DIVERSITY_MAX_RUN: usize = 2;

/// Rank one pool. Pure: the same inputs always produce the same output, with
/// ties broken by provenance URL so even identical scores order stably.
pub fn rank_candidates(
    query: &str,
    candidates: Vec<MediaCandidate>,
    prefs: &ScorePreferences,
) -> RankedPool {
    let terms = query_terms(query);
    let mut scored: Vec<(MediaCandidate, Score)> = Vec::new();
    let mut discarded: Vec<DiscardedCandidate> = Vec::new();
    for candidate in candidates {
        if let Some(reason) = eligibility(&candidate, &terms) {
            discarded.push(DiscardedCandidate { candidate, reason });
            continue;
        }
        // Eligibility already proved relevance is scorable; the `expect` is a
        // bug detector, not a fallback path.
        let score = score_candidate(&terms, &candidate, prefs)
            .expect("an eligible candidate must score");
        scored.push((candidate, score));
    }
    // Highest total first, provenance URL as the deterministic tie-break.
    scored.sort_by(|a, b| {
        b.1.total
            .cmp(&a.1.total)
            .then_with(|| a.0.provenance_url.cmp(&b.0.provenance_url))
    });
    apply_diversity(&mut scored);
    let ranked = scored
        .into_iter()
        .enumerate()
        .map(|(index, (candidate, score))| RankedCandidate {
            rank: index + 1,
            candidate,
            score,
        })
        .collect();
    RankedPool {
        query: query.to_string(),
        ranked,
        discarded,
    }
}

/// Publisher spread as a bounded preference: break up runs of one domain by
/// swapping in a nearby-scoring alternative, never by overpowering a major
/// relevance gap. A swap only happens within [`DIVERSITY_EPSILON`] points.
fn apply_diversity(scored: &mut Vec<(MediaCandidate, Score)>) {
    let mut index = 0;
    while index + DIVERSITY_MAX_RUN < scored.len() {
        let run_domain = scored[index].0.source_domain.clone();
        let run_end = (index..scored.len())
            .take_while(|&i| scored[i].0.source_domain == run_domain)
            .count();
        if run_end <= DIVERSITY_MAX_RUN {
            index += 1;
            continue;
        }
        let swap_from = index + DIVERSITY_MAX_RUN;
        let anchor_total = scored[swap_from].1.total;
        let alternative = ((swap_from + 1)..scored.len()).find(|&j| {
            scored[j].0.source_domain != run_domain
                && (anchor_total - scored[j].1.total).abs() <= DIVERSITY_EPSILON
        });
        match alternative {
            Some(j) => {
                scored.swap(swap_from, j);
                index += 1;
            }
            None => {
                // No nearby alternative: the run stands. Diversity is a
                // preference, not a reason to bury a much better result.
                index += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(url: &str) -> MediaCandidate {
        MediaCandidate {
            source_domain: url.to_string(),
            title: None,
            preview_url: None,
            direct_media_url: None,
            observed_media: Vec::new(),
            duration_ms: None,
            width: None,
            height: None,
            aspect_ratio: None,
            license: None,
            downloadability: Downloadability::Unknown,
            provenance_url: format!("https://{url}/clip"),
            tab_id: None,
            trust: "untrusted-web-content".to_string(),
            retrieval_method: crate::browser::research_candidates::RetrievalMethod::BrowserProbe,
            evidence: None,
        }
    }

    fn titled(domain: &str, title: &str) -> MediaCandidate {
        MediaCandidate {
            title: Some(title.to_string()),
            ..candidate(domain)
        }
    }

    fn prefs() -> ScorePreferences {
        ScorePreferences::default()
    }

    /// Acceptance 8 + 10: the same pool scores identically, and every
    /// component carries an evidence basis consistent with its sign.
    #[test]
    fn scoring_is_deterministic_and_every_component_is_evidence_based() {
        let pool = vec![
            titled("a.example", "City skyline at dusk"),
            titled("b.example", "Urban street night"),
            titled("c.example", "City skyline footage 4K"),
        ];
        let first = rank_candidates("city skyline footage", pool.clone(), &prefs());
        let second = rank_candidates("city skyline footage", pool, &prefs());
        assert_eq!(first, second, "same inputs must produce the same pool");
        assert!(
            !first.ranked.is_empty(),
            "the pool must rank something: {first:?}"
        );
        for ranked in &first.ranked {
            assert!(
                !ranked.score.components.is_empty(),
                "a score with no components explains nothing"
            );
            let accounted: i32 = ranked.score.components.iter().map(|c| c.points).sum();
            assert_eq!(
                ranked.score.total, accounted,
                "the total must equal its components, or the explanation lies"
            );
            for component in &ranked.score.components {
                assert!(
                    !component.basis.is_empty(),
                    "every component needs an evidence basis"
                );
                match component.standing {
                    Standing::Positive => assert!(
                        component.points > 0,
                        "a positive standing must add: {component:?}"
                    ),
                    Standing::Negative => assert!(
                        component.points < 0,
                        "a negative standing must subtract: {component:?}"
                    ),
                    Standing::Unknown => assert_eq!(
                        component.points, 0,
                        "unknown must contribute exactly zero: {component:?}"
                    ),
                }
            }
        }
    }

    /// Acceptance 1: unknown resolution is neutral — and, crucially, an
    /// unknown-resolution candidate outranks its known-low twin.
    #[test]
    fn unknown_resolution_is_neutral_never_a_penalty() {
        let mut unknown = titled("a.example", "City skyline at dawn");
        unknown.width = None;
        let mut low = titled("a.example", "City skyline at dawn");
        low.width = Some(640);
        low.height = Some(360);
        let pool = rank_candidates(
            "city skyline footage",
            vec![unknown, low],
            &prefs(),
        );
        assert_eq!(pool.ranked.len(), 2);
        let [first, second] = [&pool.ranked[0], &pool.ranked[1]];
        assert!(
            first.candidate.width.is_none(),
            "unknown resolution must beat known-low, not trail it"
        );
        assert!(second.score.total < first.score.total);
        let resolution = first
            .score
            .components
            .iter()
            .find(|c| c.dimension == "resolution")
            .expect("resolution must always be accounted for");
        assert_eq!(resolution.points, 0);
        assert_eq!(resolution.standing, Standing::Unknown);
    }

    /// Acceptance 2: an unstated license stays unstated — never "free", never
    /// a penalty, and stated terms are transparency, not a freeness claim.
    #[test]
    fn an_unstated_license_is_never_free_and_never_a_penalty() {
        let bare = titled("a.example", "City skyline footage");
        let pool = rank_candidates("city skyline footage", vec![bare], &prefs());
        let ranked = &pool.ranked[0];
        let license = ranked
            .score
            .components
            .iter()
            .find(|c| c.dimension == "provenance")
            .expect("provenance must always be accounted for");
        assert_eq!(license.points, 0);
        assert_eq!(license.standing, Standing::Unknown);
        let explanation = ranked.score.explanation();
        assert!(
            explanation.unknown.iter().any(|line| line.contains("not directly established")),
            "the agent must be able to quote the unknown: {explanation:?}"
        );
        assert!(
            !explanation.positive.iter().any(|line| {
                line.to_ascii_lowercase().contains("free")
            }),
            "nothing may read as a freeness claim: {explanation:?}"
        );
    }

    /// Acceptance 3: unknown acquisition is unknown — and `Blocked` is a
    /// different value that never reaches ranking.
    #[test]
    fn unknown_downloadability_is_not_unavailable() {
        let mut unknown = titled("a.example", "City skyline footage");
        unknown.downloadability = Downloadability::Unknown;
        let mut blocked = titled("b.example", "City skyline footage");
        blocked.downloadability = Downloadability::Blocked;
        let pool = rank_candidates(
            "city skyline footage",
            vec![unknown, blocked],
            &prefs(),
        );
        assert_eq!(pool.ranked.len(), 1);
        assert_eq!(pool.discarded.len(), 1);
        assert_eq!(pool.discarded[0].reason, DiscardReason::Unavailable);
        let acquisition = pool.ranked[0]
            .score
            .components
            .iter()
            .find(|c| c.dimension == "downloadability")
            .expect("downloadability must always be accounted for");
        assert_eq!(acquisition.points, 0);
        assert_eq!(acquisition.standing, Standing::Unknown);
    }

    /// Acceptance 4 + 5: walls and unreadable pages never reach scoring, with
    /// reasons — even when they look presentable.
    #[test]
    fn walls_and_unreadable_pages_never_reach_scoring() {
        let mut wall = titled("evil.example", "Just a moment...");
        wall.preview_url = Some("https://evil.example/poster.jpg".to_string());
        let mut blank = candidate("blank.example");
        blank.downloadability = Downloadability::Direct;
        let pool = rank_candidates("city skyline footage", vec![wall, blank], &prefs());
        assert!(pool.ranked.is_empty(), "nothing scorable was offered: {pool:?}");
        assert_eq!(pool.discarded.len(), 2);
        assert!(pool.discarded.iter().any(|d| d.reason == DiscardReason::WallInterstitial));
        assert!(pool.discarded.iter().any(|d| d.reason == DiscardReason::NotMedia));
    }

    /// Acceptance 6: a relevant low-metadata candidate outranks an irrelevant
    /// high-metadata one. Evidence of relevance beats evidence of polish.
    #[test]
    fn relevance_beats_polish() {
        let mut bare = titled("a.example", "City skyline at dawn");
        bare.width = None;
        bare.preview_url = None;
        let mut polished = titled("b.example", "Aerial coastline views");
        polished.width = Some(3840);
        polished.height = Some(2160);
        polished.preview_url = Some("https://b.example/poster.jpg".to_string());
        polished.downloadability = Downloadability::Direct;
        let pool = rank_candidates(
            "city skyline footage",
            vec![polished, bare.clone()],
            &prefs(),
        );
        // "Aerial coastline" shares no request term: it is discarded, not
        // merely outranked. Soften it to one weak domain-level match and the
        // relevant-but-bare clip must still win.
        assert_eq!(pool.discarded.len(), 1);
        assert_eq!(pool.discarded[0].reason, DiscardReason::ClearlyIrrelevant);
        let mut weak = titled("skylineclips.example", "Aerial coastline views");
        weak.width = Some(3840);
        weak.height = Some(2160);
        weak.preview_url = Some("https://skylineclips.example/poster.jpg".to_string());
        weak.downloadability = Downloadability::Direct;
        let pool = rank_candidates("city skyline footage", vec![weak, bare.clone()], &prefs());
        assert_eq!(pool.ranked.len(), 2);
        assert_eq!(
            pool.ranked[0].candidate.title.as_deref(),
            Some("City skyline at dawn"),
            "a title match must beat 4K + poster + direct file: {pool:?}"
        );
    }

    /// Acceptance 7: diversity reorders near-ties but cannot overpower a major
    /// relevance gap.
    #[test]
    fn diversity_is_a_preference_not_an_override() {
        // Three same-domain near-ties plus one outsider within epsilon: the
        // outsider must break the run. The outsider matches on title (36) but
        // carries known-low resolution (-6), landing 6 points back — inside
        // the diversity epsilon, so spread wins without overpowering anything.
        let same = |n: u32| {
            let mut c = titled("same.example", &format!("City skyline view {n}"));
            c.provenance_url = format!("https://same.example/clip{n}");
            c
        };
        let mut outsider = titled("other.example", "City skyline view 9");
        outsider.width = Some(640);
        outsider.height = Some(360);
        let pool = rank_candidates(
            "city skyline footage",
            vec![same(1), same(2), same(3), outsider],
            &prefs(),
        );
        let domains: Vec<&str> = pool.ranked.iter().map(|r| r.candidate.source_domain.as_str()).collect();
        assert_eq!(
            domains,
            vec!["same.example", "same.example", "other.example", "same.example"],
            "a nearby outsider must break a same-domain run: {domains:?}"
        );
        // Now give the outsider a single-term match against strong
        // same-domain titles: the gap exceeds epsilon, so the run stands.
        let mut weak = titled("other.example", "Skyline");
        weak.preview_url = None;
        let pool = rank_candidates(
            "city skyline footage",
            vec![same(1), same(2), same(3), weak],
            &prefs(),
        );
        let domains: Vec<&str> = pool.ranked.iter().map(|r| r.candidate.source_domain.as_str()).collect();
        assert!(
            domains.iter().take(3).all(|d| *d == "same.example"),
            "a large relevance gap must survive diversity: {domains:?}"
        );
    }

    /// Acceptance: unstated format and duration requirements score nothing,
    /// while stated ones do.
    #[test]
    fn unstated_requirements_are_neutral_stated_ones_score() {
        let mut wide = titled("a.example", "City skyline footage");
        wide.width = Some(1920);
        wide.height = Some(1080);
        wide.aspect_ratio = Some("16:9".to_string());
        wide.duration_ms = Some(5_000);
        let neutral = rank_candidates("city skyline footage", vec![wide.clone()], &prefs());
        for dimension in ["format", "duration"] {
            let component = neutral.ranked[0]
                .score
                .components
                .iter()
                .find(|c| c.dimension == dimension)
                .expect("dimension must be accounted for");
            assert_eq!(component.points, 0, "{dimension} must be neutral unstated");
            assert_eq!(component.standing, Standing::Unknown);
        }
        let prefs = ScorePreferences {
            aspect: Some("9:16".to_string()),
            min_duration_ms: Some(10_000),
            max_duration_ms: Some(60_000),
            ..ScorePreferences::default()
        };
        let constrained = rank_candidates("city skyline footage", vec![wide], &prefs);
        let format = constrained.ranked[0]
            .score
            .components
            .iter()
            .find(|c| c.dimension == "format")
            .unwrap();
        assert!(format.points < 0, "a stated mismatch must subtract");
        let duration = constrained.ranked[0]
            .score
            .components
            .iter()
            .find(|c| c.dimension == "duration")
            .unwrap();
        assert!(duration.points < 0, "an out-of-window clip must subtract");
    }

    /// Acceptance 9: the scorer cannot reach the browser, by construction.
    /// Enforced by `scoring_never_touches_the_browser` in lib.rs tests, which
    /// scans this file with `include_str!` — the same technique as the
    /// embedded-only funnel guard. It lives there rather than here because a
    /// self-scanning test would trip over its own ban list.

    /// The explanation accounts for the whole verdict: positive, unknown and
    /// negative lines partition the components.
    #[test]
    fn the_explanation_partitions_the_score() {
        let mut rich = titled("a.example", "City skyline footage");
        rich.width = Some(640);
        rich.height = Some(360);
        let pool = rank_candidates("city skyline footage", vec![rich], &prefs());
        let ranked = &pool.ranked[0];
        let explanation = ranked.score.explanation();
        let total_lines = explanation.positive.len()
            + explanation.unknown.len()
            + explanation.negative.len();
        assert_eq!(
            total_lines,
            ranked.score.components.len(),
            "every component must appear in exactly one group"
        );
        assert!(
            !explanation.negative.is_empty(),
            "a known-low resolution must be quotable as a negative"
        );
        assert!(
            explanation.unknown.iter().any(|line| line.contains("license")),
            "the license unknown must be quotable: {explanation:?}"
        );
    }
}
