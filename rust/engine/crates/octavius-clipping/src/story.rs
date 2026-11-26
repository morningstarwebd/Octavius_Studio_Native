//! and `blueprint_generator.py`. These stages produce metadata (story labels,
//! cut points) that are persisted with the clip set — the Python pipeline did
//! not feed them into the final MP4, and that relationship is preserved.

use std::collections::{HashMap, HashSet};

use crate::blueprint::build_blueprint;
use crate::config::*;
use crate::semantic::{SegmentAnnotation, StoryBoundary};
use crate::types::{round4, AtomicSegment, SegmentKind, StorySummary};

pub use crate::blueprint::Blueprint;

#[derive(Clone, Debug)]
struct StoryCandidate {
    id: String,
    name: String,
    summary: String,
    segment_ids: Vec<String>,
    issues: Vec<String>,
    verified: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Story {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) summary: String,
    pub(crate) segment_ids: Vec<String>,
    pub(crate) version: u32,
    pub(crate) quality: f64,
    pub(crate) validated: bool,
    pub(crate) rejection_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    pub total_segments: usize,
    pub covered_segments: usize,
    pub partially_covered: usize,
    pub unused: usize,
    pub coverage_score: f64,
    pub potential_additional_shorts: usize,
}

fn verify(segments: &[AtomicSegment], candidate: &mut StoryCandidate) {
    let map: HashMap<&str, &AtomicSegment> = segments.iter().map(|s| (s.id.as_str(), s)).collect();
    let ordered: Vec<&AtomicSegment> = candidate
        .segment_ids
        .iter()
        .filter_map(|id| map.get(id.as_str()).copied())
        .collect();
    let mut issues = Vec::new();
    for pair in ordered.windows(2) {
        if pair[1].start_s < pair[0].end_s - OVERLAP_TOLERANCE {
            issues.push("timestamp_overlap".to_string());
            break;
        }
    }
    for pair in ordered.windows(2) {
        let gap = pair[1].start_s - pair[0].end_s;
        if gap > MAX_SEGMENT_GAP {
            issues.push(format!("gap_at_{}", pair[0].id));
        }
    }
    let unique: HashSet<&String> = candidate.segment_ids.iter().collect();
    if unique.len() != candidate.segment_ids.len() {
        issues.push("duplicate_segments".to_string());
    }
    if candidate.segment_ids.len() < MIN_STORY_SEGMENTS {
        issues.push("too_few_segments".to_string());
    }
    candidate.issues = issues.clone();
    candidate.verified = issues.is_empty();
}

fn repair(candidate: &StoryCandidate, segments: &[AtomicSegment]) -> Option<(Vec<String>, u32)> {
    if candidate.segment_ids.len() < MIN_STORY_SEGMENTS {
        return None;
    }
    let map: HashMap<&str, &AtomicSegment> = segments.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut repaired: Vec<String> = candidate.segment_ids.clone();
    for issue in &candidate.issues {
        if let Some(gap_id) = issue.strip_prefix("gap_at_") {
            let Some(idx) = repaired.iter().position(|id| id == gap_id) else { continue };
            if idx + 1 >= repaired.len() {
                continue;
            }
            let Some(gap_seg) = map.get(gap_id) else { continue };
            let Some(next) = map.get(repaired[idx + 1].as_str()) else { continue };
            let filler = segments.iter().find(|s| {
                !repaired.contains(&s.id)
                    && gap_seg.end_s <= s.start_s
                    && s.start_s <= next.start_s
                    && s.end_s <= next.start_s
            });
            if let Some(filler) = filler {
                repaired.insert(idx + 1, filler.id.clone());
            }
        } else if issue == "duplicate_segments" {
            let mut seen = HashSet::new();
            repaired.retain(|id| seen.insert(id.clone()));
        } else if issue == "timestamp_overlap" {
            let mut result: Vec<String> = Vec::new();
            for id in &repaired {
                if let Some(current) = map.get(id.as_str()) {
                    if let Some(prev_id) = result.last() {
                        if let Some(prev) = map.get(prev_id.as_str()) {
                            if current.start_s < prev.end_s - OVERLAP_TOLERANCE {
                                continue;
                            }
                        }
                    }
                }
                result.push(id.clone());
            }
            repaired = result;
        }
    }
    if repaired.len() < MIN_STORY_SEGMENTS {
        None
    } else {
        Some((repaired, if candidate.verified { 1 } else { 2 }))
    }
}

fn quality(story: &Story, annotations: &[SegmentAnnotation]) -> (f64, f64, f64, f64) {
    let map: HashMap<&str, &SegmentAnnotation> = annotations
        .iter()
        .map(|a| (a.segment_id.as_str(), a))
        .collect();
    let selected: Vec<&SegmentAnnotation> = story
        .segment_ids
        .iter()
        .filter_map(|id| map.get(id.as_str()).copied())
        .collect();
    let completeness = selected.len() as f64 / story.segment_ids.len().max(1) as f64;
    let topics: HashSet<&str> = selected.iter().filter(|a| !a.topic.is_empty()).map(|a| a.topic.as_str()).collect();
    let coherence = if topics.is_empty() {
        0.5
    } else {
        1.0 - topics.len() as f64 / topics.len().max(1) as f64
    };
    let hook_quality = selected
        .iter()
        .filter(|a| a.story_role == SegmentKind::Hook)
        .map(|a| a.hook_strength)
        .fold(0.5f64, f64::max);
    let ending_quality = selected
        .iter()
        .filter(|a| a.story_role == SegmentKind::Ending)
        .map(|a| a.ending_strength)
        .fold(0.5f64, f64::max);
    let deps = selected
        .iter()
        .filter(|a| a.context_dependency != "low")
        .count();
    let continuity = if selected.len() >= 2 {
        (0.3 + deps as f64 / selected.len() as f64).min(1.0)
    } else {
        0.5
    };
    let emotions: HashSet<&str> = selected
        .iter()
        .filter(|a| a.emotion != "neutral")
        .map(|a| a.emotion.as_str())
        .collect();
    let emotional_arc = if emotions.is_empty() {
        0.3
    } else {
        (emotions.len() as f64 / 4.0).min(1.0)
    };
    let composite = round4(
        STORY_QUALITY_COMPLETENESS * completeness
            + STORY_QUALITY_COHERENCE * coherence
            + STORY_QUALITY_HOOK * hook_quality
            + STORY_QUALITY_ENDING * ending_quality
            + STORY_QUALITY_CONTINUITY * continuity
            + STORY_QUALITY_EMOTIONAL_ARC * emotional_arc,
    );
    let _ = (deps, continuity, emotional_arc);
    (composite, completeness, hook_quality, ending_quality)
}

/// `StoryDetector` + `StoryValidator` + `BlueprintGenerator` combined.
#[must_use]
pub fn build_stories(
    boundaries: &[StoryBoundary],
    segments: &[AtomicSegment],
    annotations: &[SegmentAnnotation],
) -> (Vec<StorySummary>, Vec<Blueprint>, Coverage) {
    let mut candidates: Vec<StoryCandidate> = boundaries
        .iter()
        .enumerate()
        .map(|(i, boundary)| StoryCandidate {
            id: format!("cand_{:03}", i + 1),
            name: boundary.suggested_name.clone(),
            summary: boundary.story_summary.clone(),
            segment_ids: boundary.boundary_segments.clone(),
            issues: Vec::new(),
            verified: false,
        })
        .collect();
    for candidate in &mut candidates {
        verify(segments, candidate);
    }

    let mut stories: Vec<Story> = Vec::new();
    for candidate in &candidates {
        let (ids, version) = if candidate.verified {
            (candidate.segment_ids.clone(), 1)
        } else if let Some((repaired, version)) = repair(candidate, segments) {
            (repaired, version)
        } else {
            stories.push(Story {
                id: format!("story_{}", candidate.id.replace("cand_", "")),
                name: candidate.name.clone(),
                summary: candidate.summary.clone(),
                segment_ids: candidate.segment_ids.clone(),
                version: 1,
                quality: 0.0,
                validated: false,
                rejection_reason: candidate.issues.first().cloned(),
            });
            continue;
        };
        stories.push(Story {
            id: format!("story_{}", candidate.id.replace("cand_", "")),
            name: candidate.name.clone(),
            summary: candidate.summary.clone(),
            segment_ids: ids,
            version,
            quality: 0.0,
            validated: false,
            rejection_reason: None,
        });
    }

    let mut validated: Vec<Story> = Vec::new();
    let mut rejected: Vec<Story> = Vec::new();
    for mut story in stories {
        let (composite, completeness, hook_quality, ending_quality) = quality(&story, annotations);
        story.quality = composite;
        let reason = if composite < REJECT_QUALITY_TOO_LOW {
            Some("quality_too_low")
        } else if completeness < REJECT_INCOMPLETE_ARC {
            Some("incomplete_arc")
        } else if hook_quality < REJECT_WEAK_HOOK {
            Some("weak_hook")
        } else if ending_quality < REJECT_WEAK_ENDING {
            Some("weak_ending")
        } else {
            None
        };
        match reason {
            Some(reason) => {
                story.rejection_reason = Some(reason.to_string());
                rejected.push(story);
            }
            None => {
                story.validated = true;
                validated.push(story);
            }
        }
    }
    validated.sort_by(|a, b| b.quality.total_cmp(&a.quality));

    let segment_map: HashMap<&str, &AtomicSegment> = segments.iter().map(|s| (s.id.as_str(), s)).collect();
    let annotation_map: HashMap<&str, &SegmentAnnotation> = annotations
        .iter()
        .map(|a| (a.segment_id.as_str(), a))
        .collect();
    let mut blueprints = Vec::new();
    let mut usage: HashMap<String, usize> = HashMap::new();
    let mut seen_signatures: HashSet<String> = HashSet::new();
    for story in &validated {
        if let Some(bp) = build_blueprint(story, &segment_map, &annotation_map) {
            if !seen_signatures.insert(bp.signature.clone()) {
                continue;
            }
            for id in &bp.segment_ids {
                *usage.entry(id.clone()).or_insert(0) += 1;
            }
            blueprints.push(bp);
        }
    }

    let total = segments.len();
    let covered = usage.len();
    let partially_covered = usage.values().filter(|&&count| count > 1).count();
    let coverage_score = if total == 0 {
        0.0
    } else {
        round4(covered as f64 / total as f64)
    };
    let summary = validated
        .iter()
        .map(|story| StorySummary {
            story_id: story.id.clone(),
            name: story.name.clone(),
            summary: story.summary.clone(),
            segment_ids: story.segment_ids.clone(),
            quality_score: story.quality,
        })
        .collect();

    (
        summary,
        blueprints,
        Coverage {
            total_segments: total,
            covered_segments: covered,
            partially_covered,
            unused: total.saturating_sub(covered),
            coverage_score,
            potential_additional_shorts: rejected.len(),
        },
    )
}

