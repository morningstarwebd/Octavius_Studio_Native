//! Phase 3 Slice 2: typed elimination evidence must be complete, typed,
//! deterministic and backward compatible. These tests never assert a different
//! winner — they assert that the decision points are now explainable.

use octavius_clipping::candidates::{generate_candidates, generate_candidates_with_evidence};
use octavius_clipping::config::MIN_CANDIDATE_SCORE;
use octavius_clipping::{
    rank, AtomicSegment, ClipCandidate, ClipSet, EliminationEvidence, EliminationReason,
    EliminationStage, GapSide, RankingResult, SegmentFeature, SegmentKind,
};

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

fn candidate(id: &str, start: f64, duration: f64, score: f64, hook: &str) -> ClipCandidate {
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
        transcript_snippet: hook.to_string(),
        hook_text: hook.to_string(),
        body_text: "A detailed body that explains the process clearly.".to_string(),
        ending_text: "Therefore this is the takeaway.".to_string(),
        segment_ids: Vec::new(),
        story_name: None,
    }
}

fn reasons_at(stage: EliminationStage, evidence: &[EliminationEvidence]) -> Vec<&'static str> {
    evidence
        .iter()
        .filter(|e| e.stage == stage)
        .map(|e| e.reason.legacy_key())
        .collect()
}

#[test]
fn t401_generation_records_every_gate() {
    // Chronology violation.
    let segments = vec![
        seg("h", SegmentKind::Hook, 10.0, 14.0, "What is this?"),
        seg("b", SegmentKind::Body, 5.0, 40.0, "A body here."),
        seg("e", SegmentKind::Ending, 41.0, 50.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id, 0.8)).collect::<Vec<_>>();
    let (_, evidence) = generate_candidates_with_evidence(&segments, &features, 20, 0.0);
    assert!(reasons_at(EliminationStage::CandidateGeneration, &evidence)
        .contains(&"non_chronological"));
    assert!(evidence.iter().any(|e| e.candidate_id == "clip_h_b_e"));

    // Segment overlap.
    let segments = vec![
        seg("h", SegmentKind::Hook, 0.0, 10.0, "What is this?"),
        seg("b", SegmentKind::Body, 5.0, 40.0, "A body here."),
        seg("e", SegmentKind::Ending, 41.0, 50.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id, 0.8)).collect::<Vec<_>>();
    let (_, evidence) = generate_candidates_with_evidence(&segments, &features, 20, 0.0);
    assert!(reasons_at(EliminationStage::CandidateGeneration, &evidence)
        .contains(&"segment_overlap"));

    // Excessive gap (both a hook/body and a body/ending gap).
    let segments = vec![
        seg("h", SegmentKind::Hook, 0.0, 4.0, "What is this?"),
        seg("b", SegmentKind::Body, 40.0, 45.0, "A body here."),
        seg("e", SegmentKind::Ending, 80.0, 90.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id, 0.8)).collect::<Vec<_>>();
    let (_, evidence) = generate_candidates_with_evidence(&segments, &features, 20, 0.0);
    let gaps: Vec<_> = evidence
        .iter()
        .filter(|e| e.reason.legacy_key() == "excessive_gap")
        .collect();
    assert_eq!(gaps.len(), 2, "both gaps are recorded independently");
    assert!(gaps.iter().any(|e| matches!(
        e.reason,
        EliminationReason::ExcessiveGap { side: GapSide::HookBody, .. }
    )));
    assert!(gaps.iter().any(|e| matches!(
        e.reason,
        EliminationReason::ExcessiveGap { side: GapSide::BodyEnding, .. }
    )));

    // Generator score gate. 0.25 clears the 0.2 prune threshold but not min_score.
    let segments = vec![
        seg("h", SegmentKind::Hook, 0.0, 4.0, "What is this?"),
        seg("b", SegmentKind::Body, 5.0, 40.0, "A body here."),
        seg("e", SegmentKind::Ending, 41.0, 50.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id, 0.25)).collect::<Vec<_>>();
    let (_, evidence) = generate_candidates_with_evidence(&segments, &features, 20, 0.9);
    assert!(reasons_at(EliminationStage::CandidateGeneration, &evidence)
        .contains(&"candidate_score_too_low"));
}

#[test]
fn t402_generation_top_k_cap_records_dropped_candidates() {
    let segments = vec![
        seg("h1", SegmentKind::Hook, 0.0, 4.0, "What is this?"),
        seg("h2", SegmentKind::Hook, 1.0, 5.0, "How does it work?"),
        seg("b1", SegmentKind::Body, 6.0, 40.0, "A long explanatory body segment."),
        seg("b2", SegmentKind::Body, 7.0, 45.0, "Another explanatory body segment."),
        seg("e1", SegmentKind::Ending, 46.0, 55.0, "Therefore the takeaway is clear."),
        seg("e2", SegmentKind::Ending, 47.0, 57.0, "So that is the whole story."),
    ];
    let features = segments.iter().map(|s| feature(&s.id, 0.8)).collect::<Vec<_>>();
    let (kept, evidence) = generate_candidates_with_evidence(&segments, &features, 2, 0.0);
    assert_eq!(kept.len(), 2);
    let capped: Vec<_> = evidence
        .iter()
        .filter(|e| matches!(e.reason, EliminationReason::TopKCap { .. }))
        .collect();
    assert!(!capped.is_empty());
    assert!(capped.iter().all(|e| e.stage == EliminationStage::CandidateGeneration));
    // Wrapper must produce byte-identical survivors.
    assert_eq!(kept, generate_candidates(&segments, &features, 2, 0.0));
}

#[test]
fn t403_hard_constraints_record_every_gate() {
    let mut short = candidate("short", 0.0, 10.0, 0.8, "What is this?");
    short.hook_end = 2.0;
    short.body_start = 2.0;
    short.body_end = 8.0;
    short.ending_start = 8.0;

    let mut long = candidate("long", 0.0, 100.0, 0.8, "What is this?");
    long.body_end = 98.0;
    long.ending_start = 98.0;

    let mut nonchron = candidate("nonchron", 0.0, 35.0, 0.8, "What is this?");
    nonchron.hook_start = 10.0;
    nonchron.hook_end = 11.0;
    nonchron.body_start = 2.0;

    let mut overlap = candidate("overlap", 0.0, 35.0, 0.8, "What is this?");
    overlap.hook_end = 5.0;
    overlap.body_start = 2.0;

    let mut gap = candidate("gap", 0.0, 70.0, 0.8, "What is this?");
    gap.hook_end = 2.0;
    gap.body_start = 40.0;
    gap.body_end = 45.0;
    gap.ending_start = 68.0;

    let low = candidate("low", 0.0, 35.0, 0.1, "What is this?");

    let result = rank(vec![short, long, nonchron, overlap, gap, low], 20);
    let keys = reasons_at(EliminationStage::HardConstraints, &result.elimination_evidence);
    for expected in [
        "duration_too_short",
        "duration_too_long",
        "non_chronological",
        "segment_overlap",
        "excessive_gap",
        "score_too_low",
    ] {
        assert!(keys.contains(&expected), "missing typed reason {expected}");
    }
    // The legacy string vocabulary is preserved alongside the typed reasons.
    let legacy: Vec<_> = result.eliminated.iter().flat_map(|e| e.reasons.clone()).collect();
    assert!(legacy.contains(&"duration_too_short".to_string()));
    assert!(legacy.contains(&"score_too_low".to_string()));
    assert!(result.ranked.is_empty());
}

#[test]
fn t404_mmr_cap_records_dropped_candidates() {
    let input: Vec<ClipCandidate> = (0..25)
        .map(|i| candidate(&format!("c{i}"), i as f64 * 100.0, 35.0, 0.8, "What is this?"))
        .collect();
    let result = rank(input, 20);
    assert_eq!(result.ranked.len(), 20);
    let capped: Vec<_> = result
        .elimination_evidence
        .iter()
        .filter(|e| matches!(e.reason, EliminationReason::TopKCap { .. }))
        .collect();
    assert_eq!(capped.len(), 5);
    assert!(capped
        .iter()
        .all(|e| e.stage == EliminationStage::GlobalOptimization));
}

#[test]
fn t405_reasons_are_typed_json_and_round_trip() {
    let evidence = EliminationEvidence::new(
        "clip_h_b_e",
        EliminationStage::HardConstraints,
        EliminationReason::DurationTooShort {
            observed_s: 12.0,
            minimum_s: 15.0,
        },
    );
    let json = serde_json::to_value(&evidence).unwrap();
    assert_eq!(json["candidate_id"], "clip_h_b_e");
    assert_eq!(json["stage"], "hard_constraints");
    assert_eq!(json["reason"]["reason"], "duration_too_short");
    assert_eq!(json["reason"]["minimum_s"], 15.0);
    let restored: EliminationEvidence = serde_json::from_value(json).unwrap();
    assert_eq!(restored, evidence);

    // All shell-emitted variants serialize too.
    for reason in [
        EliminationReason::SourceRangeNotVisible {
            hook_start_s: 1.0,
            ending_end_s: 2.0,
        },
        EliminationReason::RenderRangeInvalid {
            start_s: 1.0,
            end_s: 2.0,
        },
    ] {
        let value = serde_json::to_value(&reason).unwrap();
        let back: EliminationReason = serde_json::from_value(value).unwrap();
        assert_eq!(back, reason);
    }
    assert!(serde_json::from_value::<EliminationReason>(serde_json::json!({
        "reason": "unknown_future_reason"
    }))
    .is_err());
}

#[test]
fn t406_historical_records_without_elimination_fields() {
    let old_set = r#"{
      "schema_version": 1,
      "clip_id": "clip_1",
      "asset_fingerprint": "fp",
      "source_name": "source.mp4",
      "candidates": [],
      "ranking_evidence": [],
      "render_outputs": [],
      "created_at": "2026-01-01T00:00:00Z",
      "updated_at": "2026-01-01T00:00:00Z"
    }"#;
    let set: ClipSet = serde_json::from_str(old_set).unwrap();
    assert!(set.eliminations.is_empty());

    // A ranking result from Slice 1 has no `elimination_evidence` field.
    let result = rank(vec![candidate("a", 0.0, 35.0, 0.8, "What is this?")], 20);
    let mut value = serde_json::to_value(&result).unwrap();
    value
        .as_object_mut()
        .unwrap()
        .remove("elimination_evidence");
    let historical: RankingResult = serde_json::from_value(value).unwrap();
    assert!(historical.elimination_evidence.is_empty());
    // Legacy eliminated-clip string reasons still deserialize.
    let legacy = serde_json::json!({
        "candidate_id": "x",
        "eliminated_at": "hard_constraints",
        "reasons": ["duration_too_short"],
        "raw_score": 0.1
    });
    let legacy: octavius_clipping::EliminatedClip = serde_json::from_value(legacy).unwrap();
    assert_eq!(legacy.reasons, vec!["duration_too_short"]);
}

#[test]
fn t407_elimination_output_is_deterministic() {
    let segments = vec![
        seg("h", SegmentKind::Hook, 0.0, 4.0, "What is this?"),
        seg("b", SegmentKind::Body, 40.0, 45.0, "A body here."),
        seg("e", SegmentKind::Ending, 46.0, 50.0, "Therefore done."),
    ];
    let features = segments.iter().map(|s| feature(&s.id, 0.8)).collect::<Vec<_>>();
    let a = generate_candidates_with_evidence(&segments, &features, 20, MIN_CANDIDATE_SCORE);
    let b = generate_candidates_with_evidence(&segments, &features, 20, MIN_CANDIDATE_SCORE);
    assert_eq!(a, b);

    let mut clip = candidate("gap", 0.0, 70.0, 0.8, "What is this?");
    clip.hook_end = 2.0;
    clip.body_start = 40.0;
    clip.body_end = 45.0;
    clip.ending_start = 68.0;
    let x = rank(vec![clip.clone()], 20);
    let y = rank(vec![clip], 20);
    assert_eq!(x.elimination_evidence, y.elimination_evidence);
    assert_eq!(x.ranked, y.ranked);
    assert_eq!(x.eliminated, y.eliminated);
}
