//! Port of the V10.1 artifact branch (`backend/strategies/`,
//! `backend/objectives/`, `backend/optimization/`,
//! `backend/evaluation/layer.py`).
//!
//! In Trimora this branch wrote snapshots/evaluations but did NOT feed the
//! preview manifest or the rendered MP4. That relationship is deliberately
//! preserved: its output is persisted as metadata only.

use std::collections::HashSet;

use crate::config::{MMR_DIVERSITY, MMR_QUALITY, PREVIEW_TOP_K};
use crate::embed::{embed_corpus, tokenize};
use crate::types::{round4, ClipCandidate};

pub const STRATEGIES: [&str; 5] = [
    "story", "hook", "reveal", "reaction", "opinion",
];
pub const OBJECTIVES: [&str; 10] = [
    "hook_strength", "narrative_completeness", "information_density", "novelty",
    "emotional_impact", "retention", "coherence", "ending_quality", "context_fit", "diversity",
];

const DEDUP_JACCARD: f64 = 0.5;

fn token_set(text: &str) -> HashSet<String> {
    tokenize(text).into_iter().collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let intersection = a.intersection(b).count();
    let union = a.union(b).count();
    if union == 0 { 0.0 } else { intersection as f64 / union as f64 }
}

/// `strategies/builtin.py` — story/hook strategies emit candidates; the other
/// three produce no candidates (`production_pipeline.py:697-711`).
#[must_use]
pub fn strategy_candidates(input: &[ClipCandidate]) -> Vec<ClipCandidate> {
    input
        .iter()
        .filter(|c| c.total_score > 0.0)
        .cloned()
        .collect()
}

/// `CandidateDeduplicationService.execute` (`optimization/deduplication.py:33-78`).
#[must_use]
pub fn deduplicate(input: Vec<ClipCandidate>) -> Vec<ClipCandidate> {
    let mut kept: Vec<ClipCandidate> = Vec::new();
    let mut kept_tokens: Vec<HashSet<String>> = Vec::new();
    for candidate in input {
        let tokens = token_set(&format!(
            "{} {} {}", candidate.hook_text, candidate.body_text, candidate.ending_text
        ));
        if kept_tokens.iter().any(|other| jaccard(&tokens, other) > DEDUP_JACCARD) {
            continue;
        }
        kept_tokens.push(tokens);
        kept.push(candidate);
    }
    kept
}

/// `ObjectiveRegistry.score_all` + `objective_results_to_scores`
/// (`objectives/registry.py:18-88`, `v101_bridge.py:101-120`).
#[must_use]
pub fn score_objectives(candidate: &ClipCandidate) -> Vec<(String, f64)> {
    let duration = candidate.rendered_duration_s();
    let hook_words = token_set(&candidate.hook_text).len() as f64;
    let all_words = token_set(&format!(
        "{} {} {}", candidate.hook_text, candidate.body_text, candidate.ending_text
    )).len() as f64;
    [
        ("hook_strength", candidate.hook_score),
        ("narrative_completeness", if duration >= 15.0 && duration <= 90.0 { 1.0 } else { 0.5 }),
        ("information_density", (all_words / duration.max(0.1) / 3.0).min(1.0)),
        ("novelty", candidate.total_score),
        ("emotional_impact", if candidate.hook_text.contains('?') { 0.8 } else { 0.5 }),
        ("retention", candidate.flow_score),
        ("coherence", candidate.total_score),
        ("ending_quality", candidate.ending_score),
        ("context_fit", candidate.body_score),
        ("diversity", (hook_words / 10.0).min(1.0)),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), round4(value.min(1.0))))
    .collect()
}

/// `overall_score` = mean of objective scores.
#[must_use]
pub fn overall_score(candidate: &ClipCandidate) -> f64 {
    let scores = score_objectives(candidate);
    round4(scores.iter().map(|(_, v)| v).sum::<f64>() / scores.len().max(1) as f64)
}

/// `NarrativeOptimizer.execute` (`optimization/narrative.py:13-38`) —
/// chronological sort by hook start.
#[must_use]
pub fn narrative_order(mut candidates: Vec<ClipCandidate>) -> Vec<ClipCandidate> {
    candidates.sort_by(|a, b| a.hook_start.total_cmp(&b.hook_start));
    candidates
}

/// `PortfolioOptimizer.execute` (`optimization/portfolio.py:51-108`) —
/// MMR with λ=(0.7, 0.3), top_k=20, Jaccard similarity.
#[must_use]
pub fn portfolio(input: Vec<ClipCandidate>, top_k: usize) -> Vec<ClipCandidate> {
    if input.is_empty() {
        return Vec::new();
    }
    let texts: Vec<String> = input
        .iter()
        .map(|c| format!("{} {} {}", c.hook_text, c.body_text, c.ending_text))
        .collect();
    let embeddings = embed_corpus(&texts);
    let token_sets: Vec<HashSet<String>> = texts.iter().map(|t| token_set(t)).collect();
    let mut remaining: Vec<usize> = (0..input.len()).collect();
    let mut selected: Vec<usize> = Vec::new();
    for _ in 0..top_k.min(input.len()) {
        let mut best: Option<usize> = None;
        let mut best_value = f64::NEG_INFINITY;
        for &i in &remaining {
            let quality = overall_score(&input[i]);
            let max_sim = selected
                .iter()
                .map(|&j| {
                    let semantic = {
                        let len = embeddings[i].len().min(embeddings[j].len());
                        (0..len).map(|k| embeddings[i][k] * embeddings[j][k]).sum::<f64>().clamp(-1.0, 1.0)
                    };
                    semantic.max(jaccard(&token_sets[i], &token_sets[j]))
                })
                .fold(0.0f64, f64::max);
            let value = MMR_QUALITY * quality - MMR_DIVERSITY * max_sim;
            if value > best_value {
                best_value = value;
                best = Some(i);
            }
        }
        let Some(idx) = best else { break };
        selected.push(idx);
        remaining.retain(|&i| i != idx);
    }
    selected.into_iter().map(|i| input[i].clone()).collect()
}

/// `EvaluationLayer.execute` (`evaluation/layer.py:20-73`) — artifact record.
#[derive(Clone, Debug, PartialEq)]
pub struct EvaluationRecord {
    pub record_id: String,
    pub objective_scores: Vec<(String, f64)>,
    pub overall_score: f64,
}

#[must_use]
pub fn evaluate(candidates: &[ClipCandidate]) -> Vec<EvaluationRecord> {
    candidates
        .iter()
        .map(|candidate| EvaluationRecord {
            record_id: format!("eval_{}", candidate.id),
            objective_scores: score_objectives(candidate),
            overall_score: overall_score(candidate),
        })
        .collect()
}

/// Run all V10.1 stages in the production order.
#[must_use]
pub fn run_v101(input: &[ClipCandidate]) -> (Vec<ClipCandidate>, Vec<EvaluationRecord>) {
    let candidates = deduplicate(strategy_candidates(input));
    let scored = narrative_order(candidates);
    let portfolio = portfolio(scored, PREVIEW_TOP_K);
    let evaluations = evaluate(&portfolio);
    (portfolio, evaluations)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, hook: &str) -> ClipCandidate {
        ClipCandidate {
            id: id.to_string(), title: "t".into(), hook_start: 0.0, hook_end: 4.0,
            body_start: 5.0, body_end: 30.0, ending_start: 31.0, ending_end: 35.0,
            duration: 35.0, hook_score: 0.8, body_score: 0.7, ending_score: 0.8,
            flow_score: 0.9, total_score: 0.8, status: "candidate".into(),
            transcript_snippet: hook.to_string(), hook_text: hook.to_string(),
            body_text: "A body segment with content.".into(),
            ending_text: "Therefore the takeaway is clear.".into(),
            segment_ids: vec![], story_name: None,
        }
    }

    #[test]
    fn dedup_removes_identical_candidates() {
        let result = deduplicate(vec![candidate("a", "Same hook."), candidate("b", "Same hook.")]);
        assert_eq!(result.len(), 1);
    }

    #[test]
    fn portfolio_respects_top_k() {
        let input: Vec<ClipCandidate> = (0..25).map(|i| candidate(&format!("c{i}"), "What is this?")).collect();
        assert_eq!(portfolio(input, 20).len(), 20);
    }

    #[test]
    fn objective_scores_are_bounded() {
        let scores = score_objectives(&candidate("a", "What is this?"));
        assert_eq!(scores.len(), 10);
        assert!(scores.iter().all(|(_, v)| (0.0..=1.0).contains(v)));
    }
}
