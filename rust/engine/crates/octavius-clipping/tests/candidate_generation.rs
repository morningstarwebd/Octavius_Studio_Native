//! Generator behaviour tests, extracted from `src/candidates.rs` so the module
//! stays within the 320-line limit. These exercise only the public API.

use octavius_clipping::candidates::generate_candidates;
use octavius_clipping::config::MIN_CANDIDATE_SCORE;
use octavius_clipping::{AtomicSegment, SegmentFeature, SegmentKind};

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
