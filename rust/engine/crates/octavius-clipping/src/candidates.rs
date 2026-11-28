//! Port of `backend/services/scoring_service.py` — the hook × body × ending
//! candidate generator. This is the branch that actually produced the clips in
//! Trimora; every constraint, weight, penalty and cap is preserved.

use std::collections::HashMap;

use crate::config::*;
use crate::elimination::{EliminationEvidence, EliminationReason, EliminationStage, GapSide};
use crate::source_range::SourceRangeGate;
use crate::types::{
    clamp01, round3, round4, AtomicSegment, ClipCandidate, SegmentFeature, SegmentKind,
};

/// Stable descending sort by `f64::total_cmp` (no NaN drift).
fn descending_by<F: Fn(&AtomicSegment) -> f64>(items: &mut [AtomicSegment], score: F) {
    items.sort_by(|a, b| score(b).total_cmp(&score(a)));
}

/// `_prune_segments` from `scoring_service.py:22-75`.
#[must_use]
pub fn prune_segments(
    segments: &[AtomicSegment],
    features: &[SegmentFeature],
) -> (Vec<AtomicSegment>, Vec<AtomicSegment>, Vec<AtomicSegment>) {
    let feature_map: HashMap<&str, f64> = features
        .iter()
        .map(|f| (f.segment_id.as_str(), f.total_score))
        .collect();
    let score = |seg: &AtomicSegment| feature_map.get(seg.id.as_str()).copied().unwrap_or(0.0);

    let mut hooks: Vec<AtomicSegment> = segments
        .iter()
        .filter(|seg| seg.kind == SegmentKind::Hook && score(seg) >= MIN_PRUNE_SEGMENT_SCORE)
        .cloned()
        .collect();
    let mut bodies: Vec<AtomicSegment> = segments
        .iter()
        .filter(|seg| seg.kind == SegmentKind::Body && score(seg) >= MIN_PRUNE_SEGMENT_SCORE)
        .cloned()
        .collect();
    let mut endings: Vec<AtomicSegment> = segments
        .iter()
        .filter(|seg| seg.kind == SegmentKind::Ending && score(seg) >= MIN_PRUNE_SEGMENT_SCORE)
        .cloned()
        .collect();

    descending_by(&mut hooks, &score);
    descending_by(&mut bodies, &score);
    descending_by(&mut endings, &score);
    hooks.truncate(MAX_HOOKS);
    bodies.truncate(MAX_BODIES);
    endings.truncate(MAX_ENDINGS);
    (hooks, bodies, endings)
}

/// `transcript_snippet(parts, limit=24)` from `text_utils.py:21-28`.
#[must_use]
pub fn transcript_snippet(parts: &[&str], limit: usize) -> String {
    let mut tokens: Vec<&str> = Vec::with_capacity(limit.min(64));
    for part in parts {
        for token in part.split_whitespace() {
            tokens.push(token);
            if tokens.len() >= limit {
                return tokens.join(" ");
            }
        }
    }
    tokens.join(" ")
}

/// `_apply_duration_penalty` from `scoring_service.py:152-162`.
#[must_use]
pub fn apply_duration_penalty(score: f64, duration: f64) -> f64 {
    if duration < 15.0 {
        score * 0.5
    } else if duration < 30.0 {
        score * 0.8
    } else if duration <= 60.0 {
        score
    } else if duration <= 90.0 {
        score * 0.9
    } else {
        score * 0.7
    }
}

/// `_flow_score` from `scoring_service.py:164-168`.
#[must_use]
pub fn flow_score(hook: &AtomicSegment, body: &AtomicSegment, ending: &AtomicSegment) -> f64 {
    let gap1 = (body.start_s - hook.end_s).max(0.0);
    let gap2 = (ending.start_s - body.end_s).max(0.0);
    let penalty = ((gap1 + gap2) / 300.0).min(0.6);
    round4((0.95 - penalty).max(0.1))
}

/// `ScoringService.generate_candidates` from `scoring_service.py:77-150`.
#[must_use]
pub fn generate_candidates(
    segments: &[AtomicSegment],
    features: &[SegmentFeature],
    top_k: usize,
    min_score: f64,
) -> Vec<ClipCandidate> {
    generate_candidates_with_evidence(segments, features, top_k, min_score).0
}

/// Same generator, but also records every rejected triple and every candidate
/// dropped by the `top_k` cap. Selection is unchanged; only evidence is added.
#[must_use]
pub fn generate_candidates_with_evidence(
    segments: &[AtomicSegment],
    features: &[SegmentFeature],
    top_k: usize,
    min_score: f64,
) -> (Vec<ClipCandidate>, Vec<EliminationEvidence>) {
    generate_candidates_with_source_range(
        segments,
        features,
        top_k,
        min_score,
        &SourceRangeGate::unbounded(),
    )
}

/// Generator with the Slice 3 source-range gate applied before a candidate is
/// accepted. For valid inputs this is identical to the legacy generator.
#[must_use]
pub fn generate_candidates_with_source_range(
    segments: &[AtomicSegment],
    features: &[SegmentFeature],
    top_k: usize,
    min_score: f64,
    gate: &SourceRangeGate,
) -> (Vec<ClipCandidate>, Vec<EliminationEvidence>) {
    let feature_map: HashMap<&str, &SegmentFeature> = features
        .iter()
        .map(|f| (f.segment_id.as_str(), f))
        .collect();
    let (hooks, bodies, endings) = prune_segments(segments, features);
    let mut eliminations = Vec::new();
    if hooks.is_empty() || bodies.is_empty() || endings.is_empty() {
        return (Vec::new(), eliminations);
    }

    let mut candidates: Vec<ClipCandidate> = Vec::new();
    for h in &hooks {
        for b in &bodies {
            for e in &endings {
                // Stable id: identical to the one a surviving triple receives.
                let id = format!("clip_{}_{}_{}", h.id, b.id, e.id);
                if !(h.start_s <= b.start_s && b.start_s <= e.start_s) {
                    note_generation(&mut eliminations, &id, EliminationReason::NonChronological {
                        hook_start_s: h.start_s,
                        body_start_s: b.start_s,
                        ending_start_s: e.start_s,
                    });
                    continue;
                }
                if h.end_s > b.start_s || b.end_s > e.start_s {
                    note_generation(&mut eliminations, &id, EliminationReason::SegmentOverlap {
                        hook_end_s: h.end_s,
                        body_start_s: b.start_s,
                        body_end_s: b.end_s,
                        ending_start_s: e.start_s,
                    });
                    continue;
                }
                let gap1 = b.start_s - h.end_s;
                let gap2 = e.start_s - b.end_s;
                if gap1 > MAX_GAP_SECONDS || gap2 > MAX_GAP_SECONDS {
                    if gap1 > MAX_GAP_SECONDS {
                        note_generation(&mut eliminations, &id, EliminationReason::ExcessiveGap {
                            side: GapSide::HookBody,
                            gap_s: gap1,
                            maximum_s: MAX_GAP_SECONDS,
                        });
                    }
                    if gap2 > MAX_GAP_SECONDS {
                        note_generation(&mut eliminations, &id, EliminationReason::ExcessiveGap {
                            side: GapSide::BodyEnding,
                            gap_s: gap2,
                            maximum_s: MAX_GAP_SECONDS,
                        });
                    }
                    continue;
                }

                // SOURCE-MEDIA span (persisted as `duration`) and RENDERED-CLIP
                // duration (sum of concatenated ranges) are different domains.
                // Slice 4: the length penalty describes the output clip.
                let duration = (e.end_s - h.start_s).max(1.0);
                let rendered_duration = ((h.end_s - h.start_s).max(0.0)
                    + (b.end_s - b.start_s).max(0.0)
                    + (e.end_s - e.start_s).max(0.0))
                .max(0.0);
                let hook_score = feature_map
                    .get(h.id.as_str())
                    .map_or(0.5, |f| f.total_score);
                let body_score = feature_map
                    .get(b.id.as_str())
                    .map_or(0.5, |f| f.total_score);
                let ending_score = feature_map
                    .get(e.id.as_str())
                    .map_or(0.5, |f| f.total_score);
                let flow = flow_score(h, b, e);

                let total = round4(apply_duration_penalty(
                    hook_score * SCORE_HOOK
                        + body_score * SCORE_BODY
                        + ending_score * SCORE_ENDING
                        + flow * SCORE_FLOW,
                    rendered_duration,
                ));
                if total < min_score {
                    note_generation(&mut eliminations, &id, EliminationReason::CandidateScoreTooLow {
                        observed: total,
                        minimum: min_score,
                    });
                    continue;
                }
                // Slice 3: no candidate enters the result set with an invalid
                // source interval. Check in hook/body/ending order so the
                // recorded reason is deterministic.
                let ranges = [
                    (h.start_s, h.end_s),
                    (b.start_s, b.end_s),
                    (e.start_s, e.end_s),
                ];
                let mut rejected = false;
                for (start, end) in ranges {
                    if let Some(fault) = gate.interval_fault(start, end) {
                        note_generation(
                            &mut eliminations,
                            &id,
                            gate.reason_for(fault, start, end),
                        );
                        rejected = true;
                        break;
                    }
                }
                if rejected {
                    continue;
                }

                let candidate = ClipCandidate {
                    id,
                    title: format!(
                        "{} / {} / {}",
                        title_case(h.kind),
                        title_case(b.kind),
                        title_case(e.kind)
                    ),
                    hook_start: h.start_s,
                    hook_end: h.end_s,
                    body_start: b.start_s,
                    body_end: b.end_s,
                    ending_start: e.start_s,
                    ending_end: e.end_s,
                    duration: round3(duration),
                    hook_score: round4(clamp01(hook_score)),
                    body_score: round4(clamp01(body_score)),
                    ending_score: round4(clamp01(ending_score)),
                    flow_score: flow,
                    total_score: total,
                    status: "preview".to_string(),
                    transcript_snippet: transcript_snippet(&[&h.text, &b.text, &e.text], SNIPPET_WORDS),
                    hook_text: h.text.clone(),
                    body_text: b.text.clone(),
                    ending_text: e.text.clone(),
                    segment_ids: vec![h.id.clone(), b.id.clone(), e.id.clone()],
                    story_name: None,
                };
                candidates.push(candidate);
            }
        }
    }
    candidates.sort_by(|a, b| b.total_score.total_cmp(&a.total_score));
    if candidates.len() > top_k {
        for (position, candidate) in candidates.iter().enumerate().skip(top_k) {
            eliminations.push(EliminationEvidence::new(
                candidate.id.clone(),
                EliminationStage::CandidateGeneration,
                EliminationReason::TopKCap {
                    position: position + 1,
                    limit: top_k,
                },
            ));
        }
        candidates.truncate(top_k);
    }
    (candidates, eliminations)
}

fn note_generation(
    eliminations: &mut Vec<EliminationEvidence>,
    id: &str,
    reason: EliminationReason,
) {
    eliminations.push(EliminationEvidence::new(
        id,
        EliminationStage::CandidateGeneration,
        reason,
    ));
}

fn title_case(kind: SegmentKind) -> &'static str {
    match kind {
        SegmentKind::Hook => "Hook",
        SegmentKind::Body => "Body",
        SegmentKind::Ending => "Ending",
    }
}
