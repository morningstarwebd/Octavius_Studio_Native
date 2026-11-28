//! Port of the complete `backend/ranking/` stage chain:
//! hard constraints → narrative → context → hook quality → density →
//! retention → novelty → confidence-weighted final rank → tie break → MMR.
//! No stage, penalty, confidence signal or threshold is omitted.

use crate::config::*;
use crate::elimination::{EliminationEvidence, EliminationReason, EliminationStage, GapSide};
use crate::embed::{cosine, embed_corpus};
use crate::types::{round4, ClipCandidate, RankEvidence};
use crate::ranking_stage::{context, density, hook_quality, narrative, novelty, retention};
use crate::PREVIEW_TOP_K;

/// Kept at its original path for callers; implementation lives in `confidence`.
pub use crate::confidence::compute_confidence;

/// Port of `ranking/models.py:Candidate` + `RankedClip` (flattened).
#[derive(Clone, Debug)]
pub(crate) struct Ranked {
    pub(crate) clip: ClipCandidate,
    /// RENDERED-CLIP duration = sum of the three ranges (gaps dropped).
    /// Slice 4 correction: the duration gates describe the output clip, so
    /// they must not consume the source span. See report 14.
    pub(crate) duration: f64,
    pub(crate) raw_score: f64,
    pub(crate) hook_quality_score: f64,
    pub(crate) hook_quality_confidence: f64,
    pub(crate) narrative_score: f64,
    pub(crate) narrative_confidence: f64,
    pub(crate) context_score: f64,
    pub(crate) context_confidence: f64,
    pub(crate) density_score: f64,
    pub(crate) density_confidence: f64,
    pub(crate) retention_score: f64,
    pub(crate) retention_confidence: f64,
    pub(crate) novelty_score: f64,
    pub(crate) novelty_confidence: f64,
    pub(crate) final_score: f64,
    pub(crate) overall_confidence: f64,
    pub(crate) rank: usize,
}

impl From<&Ranked> for RankEvidence {
    fn from(r: &Ranked) -> Self {
        Self {
            candidate_id: r.clip.id.clone(),
            rank: r.rank,
            duration_span_s: r.clip.source_span_s(),
            rendered_duration_s: r.duration,
            raw_score: r.raw_score,
            hook_quality_score: r.hook_quality_score,
            hook_quality_confidence: r.hook_quality_confidence,
            narrative_score: r.narrative_score,
            narrative_confidence: r.narrative_confidence,
            context_score: r.context_score,
            context_confidence: r.context_confidence,
            density_score: r.density_score,
            density_confidence: r.density_confidence,
            retention_score: r.retention_score,
            retention_confidence: r.retention_confidence,
            novelty_score: r.novelty_score,
            novelty_confidence: r.novelty_confidence,
            final_score: r.final_score,
            overall_confidence: r.overall_confidence,
        }
    }
}

/// Elimination record from `RankingResult.eliminated_clips`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EliminatedClip {
    pub candidate_id: String,
    pub eliminated_at: String,
    pub reasons: Vec<String>,
    pub raw_score: f64,
}

/// Final output of the ranking stage.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RankingResult {
    pub ranked: Vec<ClipCandidate>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranking_evidence: Vec<RankEvidence>,
    pub eliminated: Vec<EliminatedClip>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub elimination_evidence: Vec<EliminationEvidence>,
    pub total_candidates: usize,
    pub after_hard_constraints: usize,
    pub after_global_optimization: usize,
}


/// `stage_hard_constraints` (`ranking/hard_constraints.py:12-42`).
fn hard_constraints(
    input: Vec<ClipCandidate>,
) -> (Vec<Ranked>, Vec<EliminatedClip>, Vec<EliminationEvidence>) {
    let mut passed = Vec::new();
    let mut eliminated = Vec::new();
    let mut evidence = Vec::new();
    for clip in input {
        // Slice 4 domain correction: the 15..90 s gate describes the clip the
        // viewer sees, so it consumes the concatenated (gap-free) duration.
        // The source span remains on the persisted candidate and in evidence.
        let duration = clip.rendered_duration_s();
        let raw_score = clip_total_score(&clip);
        let mut reasons = Vec::new();
        let mut note = |reason: EliminationReason| {
            evidence.push(EliminationEvidence::new(
                clip.id.clone(),
                EliminationStage::HardConstraints,
                reason,
            ));
        };
        if duration < MIN_DURATION_SECONDS {
            reasons.push("duration_too_short".to_string());
            note(EliminationReason::duration_short(duration, MIN_DURATION_SECONDS));
        } else if duration > MAX_DURATION_SECONDS {
            reasons.push("duration_too_long".to_string());
            note(EliminationReason::duration_long(duration, MAX_DURATION_SECONDS));
        }
        if !(clip.hook_start <= clip.body_start && clip.body_start <= clip.ending_start) {
            reasons.push("non_chronological".to_string());
            note(EliminationReason::non_chronological(clip.hook_start, clip.body_start, clip.ending_start));
        }
        if clip.hook_end > clip.body_start || clip.body_end > clip.ending_start {
            reasons.push("segment_overlap".to_string());
            note(EliminationReason::overlap(clip.hook_end, clip.body_start, clip.body_end, clip.ending_start));
        }
        let gap1 = clip.body_start - clip.hook_end;
        let gap2 = clip.ending_start - clip.body_end;
        if gap1 > MAX_GAP_SECONDS || gap2 > MAX_GAP_SECONDS {
            reasons.push("excessive_gap".to_string());
            if gap1 > MAX_GAP_SECONDS {
                note(EliminationReason::gap(GapSide::HookBody, gap1, MAX_GAP_SECONDS));
            }
            if gap2 > MAX_GAP_SECONDS {
                note(EliminationReason::gap(GapSide::BodyEnding, gap2, MAX_GAP_SECONDS));
            }
        }
        if clip.total_score < MIN_RAW_SCORE {
            reasons.push("score_too_low".to_string());
            note(EliminationReason::raw_score(clip.total_score, MIN_RAW_SCORE));
        }
        if !reasons.is_empty() {
            eliminated.push(EliminatedClip {
                candidate_id: clip.id.clone(),
                eliminated_at: "hard_constraints".to_string(),
                reasons,
                raw_score: clip.total_score,
            });
        } else {
            passed.push(Ranked {
                clip,
                duration,
                raw_score,
                hook_quality_score: 0.0,
                hook_quality_confidence: 0.5,
                narrative_score: 0.0,
                narrative_confidence: 0.5,
                context_score: 0.0,
                context_confidence: 0.5,
                density_score: 0.0,
                density_confidence: 0.5,
                retention_score: 0.0,
                retention_confidence: 0.5,
                novelty_score: 0.0,
                novelty_confidence: 0.5,
                final_score: 0.0,
                overall_confidence: 0.0,
                rank: 0,
            });
        }
    }
    (passed, eliminated, evidence)
}

fn clip_total_score(clip: &ClipCandidate) -> f64 {
    clip.total_score
}

/// `_compute_final_ranking` (`ranking/pipeline.py:31-89`).
fn finish_ranking(candidates: &mut [Ranked]) {
    for c in candidates.iter_mut() {
        let stages = [
            (c.hook_quality_score, c.hook_quality_confidence, W_HOOK_QUALITY),
            (c.narrative_score, c.narrative_confidence, W_NARRATIVE),
            (c.context_score, c.context_confidence, W_CONTEXT),
            (c.density_score, c.density_confidence, W_DENSITY),
            (c.retention_score, c.retention_confidence, W_RETENTION),
            (c.novelty_score, c.novelty_confidence, W_NOVELTY),
        ];
        let mut weighted_sum = 0.0;
        let mut confidence_sum = 0.0;
        for (score, confidence, weight) in stages {
            weighted_sum += score * confidence * weight;
            confidence_sum += confidence * weight;
        }
        let final_score = weighted_sum / confidence_sum.max(0.001);
        c.overall_confidence = round4(confidence_sum / (W_HOOK_QUALITY + W_NARRATIVE + W_CONTEXT + W_DENSITY + W_RETENTION + W_NOVELTY));
        c.final_score = round4(final_score * FINAL_STAGE_WEIGHT + c.raw_score * FINAL_RAW_WEIGHT);
    }
    candidates.sort_by(|a, b| b.final_score.total_cmp(&a.final_score));
    break_ties(candidates);
}

/// `ranking/tie_breaker.py:6-21` — pairwise swaps, exact algorithm.
fn break_ties(ranked: &mut [Ranked]) {
    for i in 0..ranked.len() {
        for j in (i + 1)..ranked.len() {
            if (ranked[i].final_score - ranked[j].final_score).abs() < 0.001 {
                if ranked[i].overall_confidence < ranked[j].overall_confidence {
                    ranked.swap(i, j);
                } else if (ranked[i].overall_confidence - ranked[j].overall_confidence).abs() < f64::EPSILON {
                    if ranked[i].hook_quality_score < ranked[j].hook_quality_score {
                        ranked.swap(i, j);
                    } else if (ranked[i].hook_quality_score - ranked[j].hook_quality_score).abs() < f64::EPSILON {
                        if ranked[i].duration > ranked[j].duration {
                            ranked.swap(i, j);
                        } else if (ranked[i].duration - ranked[j].duration).abs() < f64::EPSILON
                            && ranked[i].clip.hook_start > ranked[j].clip.hook_start
                        {
                            ranked.swap(i, j);
                        }
                    }
                }
            }
        }
    }
}

/// `stage_global_optimization` (`ranking/optimizer.py:15-73`).
fn global_optimization(
    candidates: &mut Vec<Ranked>,
    top_k: usize,
    evidence: &mut Vec<EliminationEvidence>,
) {
    if candidates.len() <= top_k {
        for (i, r) in candidates.iter_mut().enumerate() {
            r.rank = i + 1;
        }
        return;
    }
    let texts: Vec<String> = candidates
        .iter()
        .map(|c| format!("{} {} {}", c.clip.hook_text, c.clip.body_text, c.clip.ending_text))
        .collect();
    let embeddings = embed_corpus(&texts);
    let mut selected: Vec<usize> = Vec::new();
    let mut remaining: Vec<usize> = (0..candidates.len()).collect();
    for _ in 0..top_k {
        let mut best_idx: Option<usize> = None;
        let mut best_mmr = f64::NEG_INFINITY;
        for &i in &remaining {
            let max_sim = selected
                .iter()
                .map(|&j| cosine(&embeddings[i], &embeddings[j]))
                .fold(0.0f64, f64::max);
            let mmr = MMR_QUALITY * candidates[i].final_score - MMR_DIVERSITY * max_sim;
            if mmr > best_mmr {
                best_mmr = mmr;
                best_idx = Some(i);
            }
        }
        let Some(idx) = best_idx else { break };
        selected.push(idx);
        remaining.retain(|&i| i != idx);
    }
    // MMR drops are rejections too; record them without changing selection.
    for &idx in &remaining {
        evidence.push(EliminationEvidence::new(
            candidates[idx].clip.id.clone(),
            EliminationStage::GlobalOptimization,
            EliminationReason::top_k(idx + 1, top_k),
        ));
    }
    let mut result: Vec<Ranked> = selected.into_iter().map(|i| candidates[i].clone()).collect();
    result.sort_by(|a, b| b.final_score.total_cmp(&a.final_score));
    for (i, r) in result.iter_mut().enumerate() {
        r.rank = i + 1;
    }
    *candidates = result;
}

/// `RankingEngine.rank` (`ranking/pipeline.py:91-151`).
#[must_use]
pub fn rank(input: Vec<ClipCandidate>, top_k: usize) -> RankingResult {
    let total = input.len();
    let (mut candidates, eliminated, mut elimination_evidence) = hard_constraints(input);
    let after_hard = candidates.len();
    narrative(&mut candidates);
    context(&mut candidates);
    hook_quality(&mut candidates);
    density(&mut candidates);
    retention(&mut candidates);
    novelty(&mut candidates);
    finish_ranking(&mut candidates);
    global_optimization(&mut candidates, top_k, &mut elimination_evidence);
    let after_global_optimization = candidates.len();
    // Preserve every computed score before the candidate list is flattened.
    let ranking_evidence: Vec<RankEvidence> = candidates.iter().map(RankEvidence::from).collect();

    RankingResult {
        ranked: candidates.into_iter().map(|r| r.clip).collect(),
        ranking_evidence,
        eliminated,
        elimination_evidence,
        total_candidates: total,
        after_hard_constraints: after_hard,
        after_global_optimization,
    }
}

/// Convenience: rank with the production cap (`PREVIEW_TOP_K`).
#[must_use]
pub fn rank_default(input: Vec<ClipCandidate>) -> RankingResult {
    rank(input, PREVIEW_TOP_K)
}

