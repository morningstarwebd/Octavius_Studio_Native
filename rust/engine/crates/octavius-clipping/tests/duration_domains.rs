//! Phase 3 Slice 4: every duration calculation must name and use the correct
//! time domain. Source span and rendered clip length are NOT interchangeable.

use octavius_clipping::candidates::{apply_duration_penalty, generate_candidates_with_source_range};
use octavius_clipping::config::{SCORE_BODY, SCORE_ENDING, SCORE_FLOW, SCORE_HOOK};
use octavius_clipping::segment::{build_atomic_segments, sentence_to_chunk};
use octavius_clipping::source_range::SourceRangeGate;
use octavius_clipping::timebase::SourceMapping;
use octavius_clipping::{
    rank, AtomicSegment, ClipCandidate, ClipSet, EliminationReason, RankEvidence, SegmentFeature,
    SegmentKind, TimedSentence, TimedWord,
};
use octavius_core::model::TimeRange;

fn candidate(id: &str, start: f64, duration: f64) -> ClipCandidate {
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
        total_score: 0.8,
        status: "preview".to_string(),
        transcript_snippet: "hook".to_string(),
        hook_text: "What is this?".to_string(),
        body_text: "A detailed body that explains the process clearly.".to_string(),
        ending_text: "Therefore this is the takeaway.".to_string(),
        segment_ids: Vec::new(),
        story_name: None,
    }
}

fn seg(id: &str, kind: SegmentKind, start: f64, end: f64) -> AtomicSegment {
    AtomicSegment {
        id: id.to_string(),
        start_s: start,
        end_s: end,
        text: "A deterministic sentence for duration tests.".to_string(),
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

fn sentence(start: f64, end: f64, text: &str) -> TimedSentence {
    TimedSentence {
        text: text.to_string(),
        start_s: start,
        end_s: end,
        words: text
            .split_whitespace()
            .enumerate()
            .map(|(i, word)| TimedWord {
                word: word.to_string(),
                start_s: start + i as f64 * 0.3,
                end_s: start + i as f64 * 0.3 + 0.2,
                score: 0.9,
            })
            .collect(),
    }
}

#[test]
fn t701_full_source_and_trimmed_window_are_distinct_domains() {
    let mapping = SourceMapping::new(
        60_000.0,
        TimeRange { from: 500.0, to: 600.0 },
        TimeRange { from: 10_000.0, to: 40_000.0 },
    )
    .unwrap();
    assert_eq!(mapping.audio_duration_seconds(), 60.0);
    assert_eq!(mapping.visible_duration_ms(), 30_000);
    assert_eq!(mapping.display_to_ms() - mapping.display_from_ms(), 100);
    // Candidate times stay media-relative even though the clip is trimmed.
    let gate = SourceRangeGate::from_mapping(mapping);
    assert_eq!(gate.interval_fault(10.0, 40.0), None);
    assert!(gate.interval_fault(40.0, 50.0).is_some());
}

#[test]
fn t702_chunk_times_are_media_relative_not_chunk_relative() {
    let first = sentence(10.0, 20.0, "What is the secret to better focus?");
    let later = sentence(40.0, 50.0, "Therefore the takeaway is clear.");
    let (chunk_a, _) = sentence_to_chunk(0, &first);
    let (chunk_b, _) = sentence_to_chunk(1, &later);
    assert_eq!(chunk_a.start, 10.0);
    assert_eq!(chunk_b.start, 40.0);
    let segments = build_atomic_segments(&[chunk_a, chunk_b]).unwrap();
    assert!(segments.iter().any(|s| s.start_s >= 10.0 && s.start_s < 20.0));
    assert!(segments.iter().any(|s| s.start_s >= 40.0 && s.start_s < 50.0));
    assert!(
        segments
            .iter()
            .all(|s| s.end_s - s.start_s > 0.0 && s.end_s <= 50.0 + 1e-9)
    );
}

#[test]
fn t703_source_span_and_rendered_duration_diverge_only_when_gaps_exist() {
    let mut gappy = candidate("gappy", 0.0, 46.0);
    gappy.hook_end = 2.0;
    gappy.body_start = 22.0;
    gappy.body_end = 24.0;
    gappy.ending_start = 44.0;
    assert_eq!(gappy.source_span_s(), 46.0);
    assert_eq!(gappy.rendered_duration_s(), 6.0);

    let contiguous = candidate("contiguous", 0.0, 46.0);
    assert_eq!(contiguous.source_span_s(), 46.0);
    assert_eq!(contiguous.rendered_duration_s(), 46.0);
}

#[test]
fn t704_duration_penalty_uses_rendered_duration() {
    let gate = SourceRangeGate::unbounded();
    let cases = vec![
        // span 70, rendered 14 (gaps 26 and 30)
        vec![
            seg("h", SegmentKind::Hook, 0.0, 4.0),
            seg("b", SegmentKind::Body, 30.0, 38.0),
            seg("e", SegmentKind::Ending, 68.0, 70.0),
        ],
        // span 70, rendered 68 (contiguous)
        vec![
            seg("h", SegmentKind::Hook, 0.0, 4.0),
            seg("b", SegmentKind::Body, 5.0, 65.0),
            seg("e", SegmentKind::Ending, 66.0, 70.0),
        ],
    ];
    let features: Vec<Vec<SegmentFeature>> = cases
        .iter()
        .map(|parts| parts.iter().map(|s| feature(&s.id)).collect())
        .collect();
    let (candidates, _) =
        generate_candidates_with_source_range(&cases[0], &features[0], 20, 0.0, &gate);
    assert_eq!(candidates.len(), 1);
    let gappy = &candidates[0];
    assert_eq!(gappy.source_span_s(), 70.0);
    assert_eq!(gappy.rendered_duration_s(), 14.0);

    let base = gappy.hook_score * SCORE_HOOK
        + gappy.body_score * SCORE_BODY
        + gappy.ending_score * SCORE_ENDING
        + gappy.flow_score * SCORE_FLOW;
    let expected = round4(apply_duration_penalty(base, 14.0));
    assert!(
        (gappy.total_score - expected).abs() < 1e-9,
        "penalty must use rendered duration 14 s, not source span 70 s"
    );

    // A gap-free candidate keeps the old behavior: both domains agree.
    let (contiguous, _) =
        generate_candidates_with_source_range(&cases[1], &features[1], 20, 0.0, &gate);
    let c = &contiguous[0];
    let cbase = c.hook_score * SCORE_HOOK
        + c.body_score * SCORE_BODY
        + c.ending_score * SCORE_ENDING
        + c.flow_score * SCORE_FLOW;
    assert_eq!(c.total_score, round4(apply_duration_penalty(cbase, c.rendered_duration_s())));
}

fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

#[test]
fn t705_ranking_duration_boundaries_use_rendered_domain() {
    for duration in [15.0, 90.0] {
        let c = candidate("edge", 0.0, duration);
        let result = rank(vec![c], 20);
        assert_eq!(result.ranked.len(), 1, "rendered {duration}s must be accepted");
    }
    for duration in [14.999, 90.001] {
        let c = candidate("edge", 0.0, duration);
        let result = rank(vec![c], 20);
        assert!(result.ranked.is_empty(), "rendered {duration}s must be rejected");
        let reason = &result.elimination_evidence[0].reason;
        assert!(matches!(
            reason,
            EliminationReason::DurationTooShort { .. } | EliminationReason::DurationTooLong { .. }
        ));
    }
}

#[test]
fn t706_zero_rendered_duration_fails_closed() {
    let mut zero = candidate("zero", 0.0, 20.0);
    zero.hook_start = 0.0;
    zero.hook_end = 0.0;
    zero.body_start = 5.0;
    zero.body_end = 5.0;
    zero.ending_start = 10.0;
    zero.ending_end = 10.0;
    assert_eq!(zero.rendered_duration_s(), 0.0);
    let gate = SourceRangeGate::from_media(60.0).unwrap();
    assert!(!gate.candidate_is_valid(&zero));
    let result = rank(vec![zero], 20);
    assert!(result.ranked.is_empty());
}

#[test]
fn t707_serialization_and_bridge_compatibility() {
    let c = candidate("c", 0.0, 30.0);
    let result = rank(vec![c], 20);
    let evidence = &result.ranking_evidence[0];
    assert_eq!(evidence.duration_span_s, 30.0);
    assert_eq!(evidence.rendered_duration_s, 30.0);
    let json = serde_json::to_value(evidence).unwrap();
    assert_eq!(json["rendered_duration_s"], 30.0);

    // Slice 1 evidence without the additive field still deserializes.
    let mut old = json;
    old.as_object_mut().unwrap().remove("rendered_duration_s");
    let restored: RankEvidence = serde_json::from_value(old).unwrap();
    assert_eq!(restored.duration_span_s, 30.0);
    assert_eq!(restored.rendered_duration_s, 0.0);

    // A persisted set with old evidence stays readable.
    let mut set_json = serde_json::to_value(&ClipSet {
        schema_version: ClipSet::SCHEMA_VERSION,
        clip_id: "clip".to_string(),
        asset_fingerprint: "fp".to_string(),
        source_name: "source.mp4".to_string(),
        candidates: Vec::new(),
        ranking_evidence: vec![restored],
        eliminations: Vec::new(),
        render_outputs: Vec::new(),
        summary: Default::default(),
        stories: Vec::new(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    })
    .unwrap();
    set_json.as_object_mut().unwrap().remove("eliminations");
    let historical: ClipSet = serde_json::from_value(set_json).unwrap();
    assert!(historical.eliminations.is_empty());
    assert_eq!(historical.ranking_evidence[0].duration_span_s, 30.0);
}

#[test]
fn t708_unaffected_inputs_keep_selection_and_order() {
    let inputs: Vec<ClipCandidate> = [0, 1, 2]
        .iter()
        .map(|i| candidate(&format!("c{i}"), *i as f64 * 100.0, 30.0))
        .collect();
    assert!(inputs.iter().all(|c| c.source_span_s() == c.rendered_duration_s()));
    let a = rank(inputs.clone(), 20);
    let b = rank(inputs, 20);
    assert_eq!(a.ranked.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), vec!["c0", "c1", "c2"]);
    assert_eq!(a.ranked, b.ranked);
    assert_eq!(a.ranking_evidence, b.ranking_evidence);
    assert!(a.elimination_evidence.is_empty());
}
