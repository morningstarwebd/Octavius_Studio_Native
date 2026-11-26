//! Port of `backend/services/feature_service.py:40-117`.
//!
//! The production pipeline calls `compute_features` without an audio path
//! (`production_pipeline.py:460`), so audio intensity is always the text
//! heuristic and `audio_energy_source` is `text_heuristic`. That behavior is
//! preserved exactly; no ffprobe work is introduced here.

use std::collections::HashSet;

use crate::types::{round4, AtomicSegment, SegmentFeature};

/// `FeatureService.compute_features`.
#[must_use]
pub fn compute_features(segment: &AtomicSegment, transcription_confidence: f64) -> SegmentFeature {
    let text = segment.text.trim();
    let words: Vec<&str> = text.split_whitespace().collect();
    let duration = (segment.end_s - segment.start_s).max(0.1);

    let audio_intensity = round4((text.len() as f64 / 200.0).clamp(0.05, 1.0));
    let words_per_second = words.len() as f64 / duration;
    let text_density = round4((words_per_second / 3.0).clamp(0.05, 1.0));

    let seg_duration = segment.end_s - segment.start_s;
    let structure_score = match segment.kind {
        crate::types::SegmentKind::Hook => {
            if seg_duration <= 5.0 {
                0.9
            } else if seg_duration <= 10.0 {
                0.7
            } else {
                0.5
            }
        }
        crate::types::SegmentKind::Ending => {
            if seg_duration <= 8.0 {
                0.85
            } else if seg_duration <= 15.0 {
                0.7
            } else {
                0.5
            }
        }
        crate::types::SegmentKind::Body => {
            if (10.0..=45.0).contains(&seg_duration) {
                0.7
            } else if (5.0..=60.0).contains(&seg_duration) {
                0.5
            } else {
                0.3
            }
        }
    };

    let unique: HashSet<&str> = words.iter().copied().collect();
    let unique_ratio = unique.len() as f64 / words.len().max(1) as f64;
    let mut bonus = 0.0;
    if text.contains('?') {
        bonus += 0.1;
    }
    if text.chars().any(char::is_numeric) {
        bonus += 0.05;
    }
    if words.len() <= 10 {
        bonus += 0.05;
    }
    let pattern_score = round4((0.4 + unique_ratio * 0.5 + bonus).clamp(0.1, 1.0));

    let total_score = round4(
        (audio_intensity + text_density + structure_score + pattern_score) / 4.0,
    );

    SegmentFeature {
        segment_id: segment.id.clone(),
        audio_intensity,
        text_density,
        structure_score: round4(structure_score),
        pattern_score,
        total_score,
        transcription_confidence,
    }
}

/// Compute features for all segments, preserving order.
#[must_use]
pub fn compute_features_for_all(
    segments: &[AtomicSegment],
    confidences: &[f64],
) -> Vec<SegmentFeature> {
    segments
        .iter()
        .enumerate()
        .map(|(i, seg)| compute_features(seg, confidences.get(i).copied().unwrap_or(0.5)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::SegmentKind;

    fn segment(kind: SegmentKind, start: f64, end: f64, text: &str) -> AtomicSegment {
        AtomicSegment {
            id: "seg_000".to_string(),
            start_s: start,
            end_s: end,
            text: text.to_string(),
            kind,
            order: 0,
        }
    }

    #[test]
    fn short_hook_gets_structure_score_ninety() {
        let f = compute_features(&segment(SegmentKind::Hook, 0.0, 4.0, "What is this?"), 0.9);
        assert!((f.structure_score - 0.9).abs() < 1e-9);
        assert!((f.total_score - (f.audio_intensity + f.text_density + 0.9 + f.pattern_score) / 4.0).abs() < 1e-3);
    }

    #[test]
    fn text_heuristic_intensity_is_bounded() {
        let short = compute_features(&segment(SegmentKind::Body, 0.0, 20.0, "tiny"), 0.5);
        assert!((short.audio_intensity - 0.05).abs() < 1e-9);
        let long = compute_features(&segment(SegmentKind::Body, 0.0, 20.0, &"x".repeat(500)), 0.5);
        assert!((long.audio_intensity - 1.0).abs() < 1e-9);
    }

    #[test]
    fn features_are_deterministic() {
        let seg = segment(SegmentKind::Body, 0.0, 12.0, "Stable words in stable order.");
        assert_eq!(compute_features(&seg, 0.8), compute_features(&seg, 0.8));
    }
}
