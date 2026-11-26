//! Port of `backend/services/scoring_service.py` — the hook × body × ending
//! candidate generator. This is the branch that actually produced the clips in
//! Trimora; every constraint, weight, penalty and cap is preserved.

use std::collections::HashMap;

use crate::config::*;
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
    let feature_map: HashMap<&str, &SegmentFeature> = features
        .iter()
        .map(|f| (f.segment_id.as_str(), f))
        .collect();
    let (hooks, bodies, endings) = prune_segments(segments, features);
    if hooks.is_empty() || bodies.is_empty() || endings.is_empty() {
        return Vec::new();
    }

    let mut candidates: Vec<ClipCandidate> = Vec::new();
    for h in &hooks {
        for b in &bodies {
            for e in &endings {
                if !(h.start_s <= b.start_s && b.start_s <= e.start_s) {
                    continue;
                }
                if h.end_s > b.start_s || b.end_s > e.start_s {
                    continue;
                }
                let gap1 = b.start_s - h.end_s;
                let gap2 = e.start_s - b.end_s;
                if gap1 > MAX_GAP_SECONDS || gap2 > MAX_GAP_SECONDS {
                    continue;
                }

                let duration = (e.end_s - h.start_s).max(1.0);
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
                    duration,
                ));
                if total < min_score {
                    continue;
                }

                let candidate = ClipCandidate {
                    id: format!("clip_{}_{}_{}", h.id, b.id, e.id),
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
    candidates.truncate(top_k);
    candidates
}

fn title_case(kind: SegmentKind) -> &'static str {
    match kind {
        SegmentKind::Hook => "Hook",
        SegmentKind::Body => "Body",
        SegmentKind::Ending => "Ending",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(id: &str, kind: SegmentKind, start: f64, end: f64, text: &str) -> AtomicSegment {
        AtomicSegment {
            id: id.to_string(),
            start_s: start,
            end_s: end,
            text: text.to_string(),
            kind,
            order: 0,
        }
    }

    fn feature(id: &str, score: f64) -> SegmentFeature {
        SegmentFeature {
            segment_id: id.to_string(),
            audio_intensity: 0.5,
            text_density: 0.5,
            structure_score: 0.5,
            pattern_score: 0.5,
            total_score: score,
            transcription_confidence: 0.9,
        }
    }

    fn corpus() -> (Vec<AtomicSegment>, Vec<SegmentFeature>) {
        (
            vec![
                seg("h1", SegmentKind::Hook, 0.0, 4.0, "What is this?"),
                seg("h2", SegmentKind::Hook, 0.5, 5.0, "How does it work?"),
                seg("b1", SegmentKind::Body, 5.0, 40.0, "A long explanatory body segment."),
                seg("b2", SegmentKind::Body, 6.0, 45.0, "Another explanatory body segment."),
                seg("e1", SegmentKind::Ending, 41.0, 50.0, "Therefore the takeaway is clear."),
                seg("e2", SegmentKind::Ending, 46.0, 55.0, "So that's the whole story."),
            ],
            vec![
                feature("h1", 0.8), feature("h2", 0.7),
                feature("b1", 0.8), feature("b2", 0.6),
                feature("e1", 0.9), feature("e2", 0.7),
            ],
        )
    }

    #[test]
    fn chronological_non_overlapping_triples_are_generated() {
        let (segments, features) = corpus();
        let candidates = generate_candidates(&segments, &features, 20, MIN_CANDIDATE_SCORE);
        assert!(!candidates.is_empty());
        for candidate in &candidates {
            assert!(candidate.hook_start <= candidate.body_start);
            assert!(candidate.body_start <= candidate.ending_start);
            assert!(candidate.hook_end <= candidate.body_start);
            assert!(candidate.body_end <= candidate.ending_start);
        }
    }

    #[test]
    fn same_source_line_is_reused_across_candidates() {
        let (segments, features) = corpus();
        let candidates = generate_candidates(&segments, &features, 20, MIN_CANDIDATE_SCORE);
        let h1_count = candidates
            .iter()
            .filter(|c| c.segment_ids.first().is_some_and(|id| id == "h1"))
            .count();
        assert!(h1_count > 1, "legitimate alternative cuts must be preserved");
    }

    #[test]
    fn top_k_cap_is_enforced() {
        let (segments, features) = corpus();
        assert!(generate_candidates(&segments, &features, 2, 0.0).len() <= 2);
    }

    #[test]
    fn gaps_above_thirty_seconds_are_rejected() {
        let segments = vec![
            seg("h1", SegmentKind::Hook, 0.0, 4.0, "What is this?"),
            seg("b1", SegmentKind::Body, 40.0, 45.0, "A body."),
            seg("e1", SegmentKind::Ending, 46.0, 50.0, "Therefore done."),
        ];
        let features = segments
            .iter()
            .map(|s| feature(&s.id, 0.9))
            .collect::<Vec<_>>();
        assert!(generate_candidates(&segments, &features, 20, 0.0).is_empty());
    }

    #[test]
    fn scoring_is_deterministic() {
        let (segments, features) = corpus();
        let a = generate_candidates(&segments, &features, 20, MIN_CANDIDATE_SCORE);
        let b = generate_candidates(&segments, &features, 20, MIN_CANDIDATE_SCORE);
        assert_eq!(a, b);
    }
}
