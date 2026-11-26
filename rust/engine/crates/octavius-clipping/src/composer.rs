//! Port of `backend/services/deterministic_story_composer.py` (beam search,
//! quality gates, temporal penalty, diversity, dedup). The Python version
//! consumed Pass-1 LLM annotations; here those annotations are produced by
//! `crate::semantic::annotate`, so the same gates operate on local data.

use std::collections::HashSet;

use crate::config::*;
use crate::semantic::{block_synopsis, SegmentAnnotation, StoryBoundary};
use crate::types::{round4, AtomicSegment, SegmentKind};

#[derive(Clone, Debug)]
struct BeamState {
    selected: Vec<String>,
    score: f64,
    duration: f64,
    last_end: f64,
    entities: Vec<String>,
    emotions: Vec<String>,
}

fn dynamic_weights(progress: f64) -> (f64, f64, f64) {
    if progress < 0.3 {
        (0.55, 0.35, 0.10)
    } else if progress < 0.7 {
        (0.30, 0.50, 0.20)
    } else {
        (0.20, 0.25, 0.55)
    }
}

/// Temporal penalty from `deterministic_story_composer.py:543-584`.
fn temporal_penalty(gap: f64) -> f64 {
    if gap < 30.0 {
        0.4
    } else if gap < 60.0 {
        0.3
    } else if gap < 120.0 {
        0.2
    } else if gap < 300.0 {
        0.1
    } else {
        0.0
    }
}

/// `_check_story_quality` from `deterministic_story_composer.py:586-611`.
fn passes_quality(state: &BeamState) -> bool {
    let mut seen = HashSet::new();
    for entity in &state.entities {
        seen.insert(entity.clone());
        if seen.len() > COMPOSER_MAX_REPEATED_ENTITIES {
            return false;
        }
    }
    if state.emotions.len() >= COMPOSER_MONOTONE_EMOTION_COUNT {
        let first = &state.emotions[0];
        if state.emotions.iter().all(|e| e == first) && first != "neutral" {
            return false;
        }
    }
    true
}

fn jaccard(a: &[String], b: &[String]) -> f64 {
    let set_a: HashSet<&String> = a.iter().collect();
    let set_b: HashSet<&String> = b.iter().collect();
    let intersection = set_a.intersection(&set_b).count();
    let union = set_a.union(&set_b).count();
    if union == 0 {
        0.0
    } else {
        intersection as f64 / union as f64
    }
}

fn evaluate(
    candidate: &AtomicSegment,
    annotation: &SegmentAnnotation,
    state: &BeamState,
    hook_topic: &str,
    budget: f64,
) -> f64 {
    let progress = 1.0 - (budget / COMPOSER_MAX_DURATION).clamp(0.0, 1.0);
    let (w_narrative, w_value, w_resolution) = dynamic_weights(progress);
    let narrative = annotation.importance_score;
    let value = if annotation.keywords.is_empty() {
        0.5
    } else {
        (annotation.information_density + annotation.curiosity_score) / 2.0
    };
    let resolution = match candidate.kind {
        SegmentKind::Ending => annotation.ending_strength,
        SegmentKind::Hook => annotation.hook_strength,
        SegmentKind::Body => annotation.standalone_score,
    };
    let mut score = w_narrative * narrative + w_value * value + w_resolution * resolution;

    let gap = (candidate.start_s - state.last_end).max(0.0);
    score -= temporal_penalty(gap);
    if annotation.topic != hook_topic {
        score *= 0.8;
    }
    if narrative < COMPOSER_MIN_IMPORTANCE {
        score *= 0.7;
    }
    round4(score)
}

fn compose_for_hook(
    hook: &AtomicSegment,
    hook_annotation: &SegmentAnnotation,
    segments: &[AtomicSegment],
    annotations: &[SegmentAnnotation],
    endings: &[&AtomicSegment],
) -> Option<StoryBoundary> {
    let annotation_map: std::collections::HashMap<&str, &SegmentAnnotation> = annotations
        .iter()
        .map(|a| (a.segment_id.as_str(), a))
        .collect();
    let mut beam = vec![BeamState {
        selected: vec![hook.id.clone()],
        score: 0.0,
        duration: hook.duration_s(),
        last_end: hook.end_s,
        entities: hook_annotation.key_entities.clone(),
        emotions: vec![hook_annotation.emotion.clone()],
    }];
    let mut budget = COMPOSER_TARGET_DURATION - hook.duration_s();

    while budget > 10.0 && beam.first().is_some_and(|s| s.selected.len() < COMPOSER_MAX_SEGMENTS) {
        let mut candidates: Vec<BeamState> = Vec::new();
        for state in &beam {
            for segment in segments {
                if state.selected.contains(&segment.id) || segment.start_s < state.last_end - OVERLAP_TOLERANCE {
                    continue;
                }
                let annotation = annotation_map.get(segment.id.as_str()).copied()?;
                if annotation.confidence_score < COMPOSER_MIN_CONFIDENCE
                    || annotation.importance_score < COMPOSER_MIN_IMPORTANCE
                {
                    continue;
                }
                let new_duration = state.duration + segment.duration_s();
                if new_duration > COMPOSER_MAX_DURATION {
                    continue;
                }
                let mut next = state.clone();
                let gain = evaluate(segment, annotation, state, &hook_annotation.topic, budget);
                if gain < COMPOSER_MIN_SCORE {
                    continue;
                }
                next.score += gain;
                next.duration = new_duration;
                next.last_end = segment.end_s;
                next.selected.push(segment.id.clone());
                for entity in &annotation.key_entities {
                    if !next.entities.contains(entity) {
                        next.entities.push(entity.clone());
                    }
                }
                next.emotions.push(annotation.emotion.clone());
                if !passes_quality(&next) {
                    continue;
                }
                let max_jaccard = beam
                    .iter()
                    .map(|other| jaccard(&next.selected, &other.selected))
                    .fold(0.0f64, f64::max);
                next.score -= max_jaccard * 0.3;
                if next.score - state.score < COMPOSER_MIN_IMPROVEMENT {
                    continue;
                }
                candidates.push(next);
            }
        }
        if candidates.is_empty() {
            break;
        }
        candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
        candidates.truncate(COMPOSER_BEAM_WIDTH);
        beam = candidates;
        budget -= 5.0;
    }

    let best = beam.first()?;
    let best_ending = endings
        .iter()
        .filter(|ending| !best.selected.contains(&ending.id))
        .filter(|ending| ending.start_s >= best.last_end - OVERLAP_TOLERANCE)
        .max_by(|a, b| {
            let aa = annotation_map.get(a.id.as_str()).map_or(0.0, |x| x.ending_strength);
            let bb = annotation_map.get(b.id.as_str()).map_or(0.0, |x| x.ending_strength);
            aa.total_cmp(&bb)
        })?;
    let mut ids = best.selected.clone();
    ids.push((*best_ending).id.clone());
    if ids.len() < MIN_STORY_SEGMENTS {
        return None;
    }

    let block_ids: Vec<String> = ids.iter().map(|id| format!("block_{}", id)).collect();
    let synopsis = block_synopsis(segments, &ids);
    let confidence = round4(
        ids.iter()
            .filter_map(|id| annotation_map.get(id.as_str()))
            .map(|a| a.confidence_score)
            .sum::<f64>()
            / ids.len() as f64,
    );
    Some(StoryBoundary {
        block_ids,
        boundary_segments: ids,
        story_summary: synopsis.clone(),
        suggested_name: synopsis.chars().take(48).collect(),
        start_confidence: round4(hook_annotation.confidence_score),
        end_confidence: confidence,
        boundary_confidence: confidence,
        structural_confidence: confidence,
        semantic_confidence: confidence,
        ambiguous_segments: Vec::new(),
    })
}

/// `DeterministicStoryComposer.compose` with `deduplicate_boundaries`.
#[must_use]
pub fn compose(
    segments: &[AtomicSegment],
    annotations: &[SegmentAnnotation],
) -> Vec<StoryBoundary> {
    let annotation_map: std::collections::HashMap<&str, &SegmentAnnotation> = annotations
        .iter()
        .map(|a| (a.segment_id.as_str(), a))
        .collect();
    let hooks: Vec<&AtomicSegment> = segments
        .iter()
        .filter(|s| s.kind == SegmentKind::Hook)
        .filter(|s| annotation_map.get(s.id.as_str()).is_some_and(|a| a.hook_strength > 0.7))
        .collect();
    let endings: Vec<&AtomicSegment> = segments
        .iter()
        .filter(|s| s.kind == SegmentKind::Ending)
        .filter(|s| annotation_map.get(s.id.as_str()).is_some_and(|a| a.ending_strength > 0.7))
        .collect();
    if hooks.is_empty() || endings.is_empty() {
        return Vec::new();
    }

    let mut boundaries: Vec<StoryBoundary> = hooks
        .iter()
        .filter_map(|hook| {
            let annotation = annotation_map.get(hook.id.as_str()).copied()?;
            compose_for_hook(hook, annotation, segments, annotations, &endings)
        })
        .collect();

    // `deduplicate_boundaries`: cluster at 0.40 Jaccard, keep the best of each
    // cluster, but DO NOT merge alternatives (`:790-793`).
    let mut clusters: Vec<Vec<StoryBoundary>> = Vec::new();
    for boundary in boundaries.drain(..) {
        if let Some(cluster) = clusters
            .iter_mut()
            .find(|c| jaccard(&c[0].boundary_segments, &boundary.boundary_segments) >= COMPOSER_DEDUP_JACCARD)
        {
            cluster.push(boundary);
        } else {
            clusters.push(vec![boundary]);
        }
    }
    let mut result: Vec<StoryBoundary> = clusters
        .into_iter()
        .map(|cluster| {
            cluster
                .into_iter()
                .max_by(|a, b| a.boundary_confidence.total_cmp(&b.boundary_confidence))
                .unwrap_or_else(|| unreachable!("clusters are never empty"))
        })
        .collect();
    result.sort_by(|a, b| b.boundary_confidence.total_cmp(&a.boundary_confidence));
    result
}
