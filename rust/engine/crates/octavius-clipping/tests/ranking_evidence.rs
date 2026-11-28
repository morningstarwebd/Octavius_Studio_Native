//! Phase 3 Slice 1: typed ranking evidence must survive ranking and serde.
//! The fixture is a deterministic baseline for later ranking changes, not a
//! claim about real-media clip quality.

use octavius_clipping::{rank, ClipCandidate, RankingResult};

const FIXTURE: &str = include_str!("fixtures/ranking_fixture.json");

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

fn candidate(value: &serde_json::Value) -> ClipCandidate {
    let f = |key: &str| value[key].as_f64().unwrap();
    let text = |key: &str| value[key].as_str().unwrap().to_string();
    ClipCandidate {
        id: text("id"),
        title: "Hook / Body / Ending".to_string(),
        hook_start: f("hook_start"),
        hook_end: f("hook_end"),
        body_start: f("body_start"),
        body_end: f("body_end"),
        ending_start: f("ending_start"),
        ending_end: f("ending_end"),
        duration: f("duration"),
        hook_score: 0.8,
        body_score: 0.7,
        ending_score: 0.6,
        flow_score: 0.9,
        total_score: f("total_score"),
        status: "preview".to_string(),
        transcript_snippet: text("hook_text"),
        hook_text: text("hook_text"),
        body_text: text("body_text"),
        ending_text: text("ending_text"),
        segment_ids: Vec::new(),
        story_name: None,
    }
}

fn fixture() -> serde_json::Value {
    serde_json::from_str(FIXTURE).unwrap()
}

#[test]
fn t301_fixture_rejections_match_expected_reasons() {
    let doc = fixture();
    let inputs: Vec<ClipCandidate> = doc["candidates"].as_array().unwrap().iter().map(candidate).collect();
    let result = rank(inputs, doc["top_k"].as_u64().unwrap() as usize);

    for case in doc["candidates"].as_array().unwrap() {
        let expected = case["expected_reason"].as_str();
        let id = case["id"].as_str().unwrap();
        if let Some(reason) = expected {
            let eliminated = result
                .eliminated
                .iter()
                .find(|e| e.candidate_id == id)
                .unwrap_or_else(|| panic!("candidate {id} should have been eliminated"));
            assert!(eliminated.reasons.iter().any(|r| r == reason));
        } else {
            assert!(
                result.ranked.iter().any(|c| c.id == id),
                "candidate {id} should have survived hard constraints"
            );
        }
    }
}

#[test]
fn t302_every_ranked_candidate_keeps_full_stage_evidence() {
    let doc = fixture();
    let inputs: Vec<ClipCandidate> = doc["candidates"].as_array().unwrap().iter().map(candidate).collect();
    let result = rank(inputs, 20);

    assert_eq!(result.ranking_evidence.len(), result.ranked.len());
    for (ranked, evidence) in result.ranked.iter().zip(&result.ranking_evidence) {
        assert_eq!(evidence.candidate_id, ranked.id);
        assert!(evidence.rank >= 1 && evidence.rank <= result.ranked.len());

        let stages = [
            (evidence.hook_quality_score, evidence.hook_quality_confidence, 0.25),
            (evidence.narrative_score, evidence.narrative_confidence, 0.20),
            (evidence.context_score, evidence.context_confidence, 0.15),
            (evidence.density_score, evidence.density_confidence, 0.15),
            (evidence.retention_score, evidence.retention_confidence, 0.15),
            (evidence.novelty_score, evidence.novelty_confidence, 0.10),
        ];
        let mut weighted = 0.0;
        let mut confidence = 0.0;
        for (score, conf, weight) in stages {
            assert!((0.0..=1.0).contains(&score), "stage score out of range");
            assert!((0.0..=1.0).contains(&conf), "stage confidence out of range");
            weighted += score * conf * weight;
            confidence += conf * weight;
        }
        let expected = round4((weighted / confidence.max(0.001)) * 0.7 + evidence.raw_score * 0.3);
        assert!(
            (evidence.final_score - expected).abs() < 1e-9,
            "final_score must be reproducible from preserved stage evidence"
        );
        assert!((0.0..=1.0).contains(&evidence.overall_confidence));
    }
}

#[test]
fn t303_ranking_evidence_is_deterministic_and_serializable() {
    let doc = fixture();
    let inputs: Vec<ClipCandidate> = doc["candidates"].as_array().unwrap().iter().map(candidate).collect();
    let first = rank(inputs.clone(), 20);
    let second = rank(inputs, 20);
    assert_eq!(first.ranking_evidence, second.ranking_evidence);

    let json = serde_json::to_string(&first).unwrap();
    let restored: RankingResult = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.ranking_evidence, first.ranking_evidence);
    assert_eq!(restored.ranked, first.ranked);
    assert_eq!(restored.eliminated, first.eliminated);
    assert_eq!(restored.total_candidates, first.total_candidates);
}

#[test]
fn t304_persisted_set_without_evidence_still_deserializes() {
    // Backward compatibility: an old ClipSet JSON has no ranking_evidence.
    let old = r#"{
      "schema_version": 1,
      "clip_id": "clip_1",
      "asset_fingerprint": "fp",
      "source_name": "source.mp4",
      "candidates": [],
      "render_outputs": [],
      "created_at": "2026-01-01T00:00:00Z",
      "updated_at": "2026-01-01T00:00:00Z"
    }"#;
    let set: octavius_clipping::ClipSet = serde_json::from_str(old).unwrap();
    assert!(set.ranking_evidence.is_empty());
}
