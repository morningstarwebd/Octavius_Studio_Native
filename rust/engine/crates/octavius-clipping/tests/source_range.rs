//! Phase 3 Slice 3: the source-range invariant at every boundary.
//! Valid inputs must keep their existing selection; invalid intervals are
//! rejected deterministically with typed evidence.

use octavius_clipping::candidates::generate_candidates_with_source_range;
use octavius_clipping::render::validate_ranges;
use octavius_clipping::source_range::{filter_accepted_candidates, SourceRangeGate};
use octavius_clipping::timebase::SourceMapping;
use octavius_clipping::{
    rank, run, run_with_mapping, AtomicSegment, ClipCandidate, ClipSet, EliminationEvidence,
    EliminationReason, EliminationStage, PipelineInput, RankingResult, SegmentFeature, SegmentKind,
    TimedSentence, TimedWord,
};
use octavius_core::model::TimeRange;

fn candidate(id: &str, start: f64, duration: f64, score: f64) -> ClipCandidate {
    ClipCandidate {
        id: id.to_string(),
        title: "Hook / Body / Ending".to_string(),
        hook_start: start,
        hook_end: start + 2.0,
        body_start: start + 2.0,
        body_end: start + duration - 2.0,
        ending_start: start + duration - 2.0,
        ending_end: start + duration,
        duration,
        hook_score: 0.8,
        body_score: 0.8,
        ending_score: 0.8,
        flow_score: 0.9,
        total_score: score,
        status: "preview".to_string(),
        transcript_snippet: "hook".to_string(),
        hook_text: "What is this?".to_string(),
        body_text: "A detailed body that explains the process clearly.".to_string(),
        ending_text: "Therefore this is the takeaway.".to_string(),
        segment_ids: Vec::new(),
        story_name: None,
    }
}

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

fn feature(id: &str) -> SegmentFeature {
    SegmentFeature {
        segment_id: id.to_string(),
        audio_intensity: 0.5,
        text_density: 0.5,
        structure_score: 0.5,
        pattern_score: 0.5,
        total_score: 0.8,
        transcription_confidence: 0.9,
    }
}

fn input() -> PipelineInput {
    let sentences = vec![
        ("What is the secret to better focus?", 0.0, 5.0),
        ("The process starts with a simple timer and a quiet room.", 6.0, 20.0),
        ("You can repeat the timer across a long work session.", 21.0, 35.0),
        ("Therefore the takeaway is that focus can be trained.", 36.0, 50.0),
    ]
    .into_iter()
    .map(|(text, start, end)| TimedSentence {
        text: text.to_string(),
        start_s: start,
        end_s: end,
        words: text
            .split_whitespace()
            .enumerate()
            .map(|(i, word)| TimedWord {
                word: word.to_string(),
                start_s: start + i as f64 * 0.4,
                end_s: start + i as f64 * 0.4 + 0.3,
                score: 0.9,
            })
            .collect(),
    })
    .collect();
    PipelineInput {
        clip_id: "clip_1".into(),
        asset_fingerprint: "fingerprint".into(),
        source_name: "long_video.mp4".into(),
        sentences,
        audio_duration_s: 50.0,
    }
}

#[test]
fn t501_valid_input_selection_is_unchanged_with_a_full_window_mapping() {
    let plain = run(input(), "job", |_| {}, &|| false).unwrap();
    let mapping = SourceMapping::new(
        50_000.0,
        TimeRange { from: 100.0, to: 200.0 },
        TimeRange { from: 0.0, to: 50_000.0 },
    )
    .unwrap();
    let mapped = run_with_mapping(input(), "job", Some(mapping), |_| {}, &|| false).unwrap();
    assert_eq!(plain.clip_set.candidates, mapped.clip_set.candidates);
    assert_eq!(plain.clip_set.ranking_evidence, mapped.clip_set.ranking_evidence);
    assert!(mapped.clip_set.eliminations.is_empty());
}

#[test]
fn t502_exact_edges_and_source_offsets_are_accepted() {
    let mapping = SourceMapping::new(
        60_000.0,
        TimeRange { from: 500.0, to: 600.0 },
        TimeRange { from: 10_000.0, to: 40_000.0 },
    )
    .unwrap();
    let gate = SourceRangeGate::from_mapping(mapping);
    assert_eq!(gate.visible_window_ms(), (10_000, 40_000));
    assert_eq!(gate.interval_fault(10.0, 40.0), None);
    assert_eq!(gate.interval_fault(10.0, 39.999), None);
    assert_eq!(gate.interval_fault(10.001, 40.0), None);
    // A chunk boundary inside the visible window is not a violation.
    assert_eq!(gate.interval_fault(25.0, 30.0), None);
}

#[test]
fn t503_generation_rejects_negative_zero_length_and_out_of_duration_intervals() {
    // Negative start, with chronology/overlap/gaps otherwise valid.
    let segments = vec![
        seg("h", SegmentKind::Hook, -1.0, 0.0, "What is this?"),
        seg("b", SegmentKind::Body, 1.0, 5.0, "A body here."),
        seg("e", SegmentKind::Ending, 6.0, 10.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id)).collect::<Vec<_>>();
    let gate = SourceRangeGate::from_media(60.0).unwrap();
    let (_, evidence) = generate_candidates_with_source_range(
        &segments, &features, 20, 0.0, &gate,
    );
    let keys: Vec<_> = evidence.iter().map(|e| e.reason.legacy_key()).collect();
    assert!(keys.contains(&"source_range_negative"));

    // Zero-length hook interval.
    let segments = vec![
        seg("h", SegmentKind::Hook, 0.0, 0.0, "What is this?"),
        seg("b", SegmentKind::Body, 1.0, 5.0, "A body here."),
        seg("e", SegmentKind::Ending, 6.0, 10.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id)).collect::<Vec<_>>();
    let (_, evidence) = generate_candidates_with_source_range(
        &segments, &features, 20, 0.0, &gate,
    );
    let keys: Vec<_> = evidence.iter().map(|e| e.reason.legacy_key()).collect();
    assert!(keys.contains(&"source_range_empty"));

    // Ending past probed media duration.
    let segments = vec![
        seg("h", SegmentKind::Hook, 0.0, 4.0, "What is this?"),
        seg("b", SegmentKind::Body, 5.0, 40.0, "A body here."),
        seg("e", SegmentKind::Ending, 41.0, 65.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id)).collect::<Vec<_>>();
    let (_, evidence) = generate_candidates_with_source_range(
        &segments, &features, 20, 0.0, &gate,
    );
    let keys: Vec<_> = evidence.iter().map(|e| e.reason.legacy_key()).collect();
    assert!(keys.contains(&"source_range_exceeds_media"));
}

#[test]
fn t504_engine_boundary_filters_and_keeps_evidence_aligned() {
    let inside = candidate("inside", 12.0, 20.0, 0.9);
    // Only the hook range violates the window; body/ending remain legal.
    let mut outside = candidate("outside", 12.0, 20.0, 0.8);
    outside.hook_start = 0.0;
    let mapping = SourceMapping::new(
        60_000.0,
        TimeRange { from: 100.0, to: 200.0 },
        TimeRange { from: 10_000.0, to: 40_000.0 },
    )
    .unwrap();
    let gate = SourceRangeGate::from_mapping(mapping);
    let mut result: RankingResult = rank(vec![inside.clone(), outside.clone()], 20);
    let mut eliminations: Vec<EliminationEvidence> = Vec::new();
    filter_accepted_candidates(
        &gate,
        &mut result.ranked,
        &mut result.ranking_evidence,
        &mut eliminations,
    );
    assert_eq!(result.ranked, vec![inside]);
    assert_eq!(result.ranking_evidence.len(), 1);
    assert_eq!(result.ranking_evidence[0].candidate_id, "inside");
    assert_eq!(eliminations.len(), 1);
    assert_eq!(eliminations[0].candidate_id, "outside");
    assert_eq!(eliminations[0].stage, EliminationStage::SourceRangeValidation);
    assert_eq!(eliminations[0].reason, EliminationReason::SourceRangeNotVisible {
        hook_start_s: 0.0,
        ending_end_s: 14.0,
    });
}

#[test]
fn t505_invalid_render_ranges_fail_closed_with_typed_reason() {
    let mut broken = candidate("broken", 5.0, 20.0, 0.8);
    broken.hook_end = 1.0; // individual render range (5, 1) is reversed
    assert!(validate_ranges(&broken).is_err());
    let gate = SourceRangeGate::from_media(60.0).unwrap();
    assert!(!gate.candidate_is_valid(&broken));
    let reason = EliminationReason::RenderRangeInvalid {
        start_s: broken.hook_start,
        end_s: broken.hook_end,
    };
    let json = serde_json::to_value(&reason).unwrap();
    assert_eq!(json["reason"], "render_range_invalid");
}

#[test]
fn t506_import_revalidation_uses_current_window() {
    let gate = SourceRangeGate::for_window(10_000, 40_000).unwrap();
    let valid = candidate("valid", 10.0, 30.0, 0.9);
    let stale = candidate("stale", 0.0, 30.0, 0.9);
    assert!(valid.ranges().iter().all(|(s, e)| gate.interval_fault(*s, *e).is_none()));
    assert!(stale.ranges().iter().any(|(s, e)| gate.interval_fault(*s, *e).is_some()));
    let fault = gate.interval_fault(stale.hook_start, stale.hook_end).unwrap();
    assert_eq!(
        gate.reason_for(fault, stale.hook_start, stale.hook_end),
        EliminationReason::SourceRangeNotVisible {
            hook_start_s: 0.0,
            ending_end_s: 2.0,
        }
    );
    assert!(SourceRangeGate::for_window(40_000, 40_000).is_err());
}

#[test]
fn t507_legacy_serialized_candidates_still_validate() {
    let outcome = run(input(), "job", |_| {}, &|| false).unwrap();
    let mut value = serde_json::to_value(&outcome.clip_set).unwrap();
    value.as_object_mut().unwrap().remove("eliminations");
    let historical: ClipSet = serde_json::from_value(value).unwrap();
    assert!(historical.eliminations.is_empty());
    let gate = SourceRangeGate::from_media(50.0).unwrap();
    assert!(historical.candidates.iter().all(|c| gate.candidate_is_valid(c)));
}

#[test]
fn t508_malformed_duration_fails_closed() {
    assert!(SourceRangeGate::from_media(0.0).is_err());
    assert!(SourceRangeGate::from_media(f64::NAN).is_err());
    let mut bad = input();
    bad.audio_duration_s = f64::NAN;
    assert!(run(bad, "job", |_| {}, &|| false).is_err());
}
