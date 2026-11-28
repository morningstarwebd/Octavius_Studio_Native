//! Phase 3 Slice 5: verify MMR under the corrected duration semantics.
//! No weight, threshold or selection rule is changed by this slice.

use octavius_clipping::config::{
    MMR_DIVERSITY, MMR_QUALITY, SEMANTIC_SIMILARITY_THRESHOLD,
};
use octavius_clipping::embed::{cosine, embed_corpus};
use octavius_clipping::source_range::{filter_accepted_candidates, SourceRangeGate};
use octavius_clipping::timebase::SourceMapping;
use octavius_clipping::{
    rank, ClipCandidate, EliminationEvidence, EliminationStage, RankEvidence, RankingResult,
};
use octavius_core::model::TimeRange;

fn candidate(id: &str, start: f64, duration: f64, hook: &str, body: &str, ending: &str) -> ClipCandidate {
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
        transcript_snippet: hook.to_string(),
        hook_text: hook.to_string(),
        body_text: body.to_string(),
        ending_text: ending.to_string(),
        segment_ids: Vec::new(),
        story_name: None,
    }
}

fn pool(n: usize) -> Vec<ClipCandidate> {
    (0..n)
        .map(|i| {
            candidate(
                &format!("c{i}"),
                i as f64 * 100.0,
                30.0,
                &format!("What is the unique topic number {i}?"),
                &format!("A distinct explanation for subject {i} follows here."),
                &format!("Therefore conclusion {i} is the takeaway."),
            )
        })
        .collect()
}

fn mmr_result(input: Vec<ClipCandidate>, top_k: usize) -> RankingResult {
    let result = rank(input, top_k);
    assert_eq!(result.ranked.len(), top_k.min(result.total_candidates));
    result
}

#[test]
fn t801_similarity_uses_concatenated_hook_body_ending_text() {
    let text_of = |c: &ClipCandidate| format!("{} {} {}", c.hook_text, c.body_text, c.ending_text);
    let a = candidate("a", 0.0, 30.0, "What is this?", "A detailed body explains it.", "Therefore done.");
    let duplicate = a.clone();
    let near = candidate(
        "near",
        100.0,
        30.0,
        "What is this?",
        "A detailed body explains it today.",
        "Therefore done.",
    );
    let unrelated = candidate(
        "other",
        200.0,
        30.0,
        "How do batteries work?",
        "A screwdriver opens the casing carefully.",
        "So that is the whole story.",
    );
    let vectors = embed_corpus(&[
        text_of(&a),
        text_of(&duplicate),
        text_of(&near),
        text_of(&unrelated),
    ]);
    let identical = cosine(&vectors[0], &vectors[1]);
    let near_sim = cosine(&vectors[0], &vectors[2]);
    let unrelated_sim = cosine(&vectors[0], &vectors[3]);
    assert!((identical - 1.0).abs() < 1e-9);
    assert!(near_sim > unrelated_sim, "near-duplicate must be closer than unrelated text");
    assert!(near_sim <= 1.0 + 1e-9);
    assert!(unrelated_sim < SEMANTIC_SIMILARITY_THRESHOLD);
}

#[test]
fn t802_mmr_only_activates_when_pool_exceeds_top_k() {
    let equal = rank(pool(20), 20);
    assert_eq!(equal.ranked.len(), 20);
    assert!(equal.elimination_evidence.is_empty());
    assert!(equal.ranking_evidence.iter().all(|e| e.rank >= 1 && e.rank <= 20));

    let over = mmr_result(pool(25), 20);
    let capped: Vec<_> = over
        .elimination_evidence
        .iter()
        .filter(|e| e.stage == EliminationStage::GlobalOptimization)
        .collect();
    assert_eq!(capped.len(), 5);
    assert!(capped.iter().all(|e| e.reason.legacy_key() == "top_k_cap"));
    assert_eq!(MMR_QUALITY, 0.7);
    assert_eq!(MMR_DIVERSITY, 0.3);
}

#[test]
fn t803_diversity_suppresses_an_identical_duplicate() {
    let a = candidate("a", 0.0, 30.0, "What is this?", "A detailed body explains it.", "Therefore done.");
    let duplicate = candidate("dup", 100.0, 30.0, "What is this?", "A detailed body explains it.", "Therefore done.");
    let distinct = candidate(
        "distinct",
        200.0,
        30.0,
        "How does that work?",
        "A separate and unrelated explanation follows.",
        "So that is the takeaway.",
    );
    let result = mmr_result(vec![a, duplicate, distinct], 2);
    let ids: Vec<_> = result.ranked.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&"distinct"), "diverse candidate must beat an identical duplicate");
    assert!(ids.contains(&"a") || ids.contains(&"dup"));
    assert!(!(ids.contains(&"a") && ids.contains(&"dup")));
}

#[test]
fn t804_large_gaps_change_rendered_duration_not_source_span() {
    let mut gappy = candidate("gappy", 0.0, 46.0, "What is this?", "A detailed body explains it.", "Therefore done.");
    gappy.hook_end = 2.0;
    gappy.body_start = 22.0;
    gappy.body_end = 24.0;
    gappy.ending_start = 44.0;
    assert_eq!(gappy.source_span_s(), 46.0);
    assert_eq!(gappy.rendered_duration_s(), 6.0);

    let mut pool = pool(25);
    pool[0] = gappy;
    let result = mmr_result(pool, 20);
    // The gappy candidate fails the rendered-duration gate before MMR.
    assert!(result.ranked.iter().all(|c| c.id != "gappy"));
    assert!(result.elimination_evidence.iter().any(|e| {
        e.candidate_id == "gappy" && e.reason.legacy_key() == "duration_too_short"
    }));
    assert!(result.ranking_evidence.iter().all(|e| {
        e.rendered_duration_s >= 15.0 && e.rendered_duration_s <= 90.0
    }));
}

#[test]
fn t805_source_range_eliminations_never_enter_the_mmr_pool() {
    let mapping = SourceMapping::new(
        60_000.0,
        TimeRange { from: 100.0, to: 200.0 },
        TimeRange { from: 10_000.0, to: 40_000.0 },
    )
    .unwrap();
    let gate = SourceRangeGate::from_mapping(mapping);
    let mut result = rank(pool(25), 20);
    let mut rejections: Vec<EliminationEvidence> = Vec::new();
    filter_accepted_candidates(
        &gate,
        &mut result.ranked,
        &mut result.ranking_evidence,
        &mut rejections,
    );
    assert!(result.ranked.iter().all(|c| gate.candidate_is_valid(c)));
    assert_eq!(result.ranked.len(), result.ranking_evidence.len());
    assert!(!rejections.is_empty());
    assert!(rejections
        .iter()
        .all(|e| e.stage == EliminationStage::SourceRangeValidation));
}

#[test]
fn t806_empty_single_and_insufficient_pools() {
    let empty = rank(Vec::new(), 20);
    assert!(empty.ranked.is_empty());
    assert_eq!(empty.total_candidates, 0);
    assert!(empty.elimination_evidence.is_empty());

    let single = rank(pool(1), 20);
    assert_eq!(single.ranked.len(), 1);
    assert_eq!(single.ranking_evidence[0].rank, 1);
    assert!(single.elimination_evidence.is_empty());

    let zero_cap = rank(pool(1), 0);
    assert!(zero_cap.ranked.is_empty());
    assert_eq!(zero_cap.elimination_evidence.len(), 1);
    assert_eq!(zero_cap.elimination_evidence[0].reason.legacy_key(), "top_k_cap");
}

#[test]
fn t807_overlapping_source_ranges_are_penalised_not_eliminated() {
    let a = candidate("a", 0.0, 30.0, "What is this?", "A detailed body explains it.", "Therefore done.");
    let overlapping = candidate(
        "overlap",
        1.0,
        30.0,
        "What is this?",
        "A detailed body explains it.",
        "Therefore done.",
    );
    let result = rank(vec![a, overlapping], 20);
    assert_eq!(result.ranked.len(), 2, "cross-candidate overlap is not a hard gate");
    let novelty: Vec<_> = result.ranking_evidence.iter().map(|e| e.novelty_score).collect();
    assert!(novelty.iter().any(|&s| s < 0.9), "timestamp duplicate must be penalised");
}

#[test]
fn t808_repeated_runs_are_deterministic() {
    let a = mmr_result(pool(25), 20);
    let b = mmr_result(pool(25), 20);
    assert_eq!(a.ranked, b.ranked);
    assert_eq!(a.ranking_evidence, b.ranking_evidence);
    assert_eq!(a.elimination_evidence, b.elimination_evidence);
    assert_eq!(a.eliminated, b.eliminated);
    assert_eq!(a.after_global_optimization, b.after_global_optimization);
}

#[test]
fn t809_duration_boundaries_survive_mmr_pool() {
    let mut candidates = pool(25);
    candidates[0].hook_end = 5.0;
    candidates[0].body_start = 5.0;
    candidates[0].body_end = 10.0;
    candidates[0].ending_start = 10.0;
    candidates[0].ending_end = 15.0; // 5 + 5 + 5 = exactly 15 s rendered
    candidates[1].hook_end = 30.0;
    candidates[1].body_start = 30.0;
    candidates[1].body_end = 60.0;
    candidates[1].ending_start = 60.0;
    candidates[1].ending_end = 90.0; // 30 + 30 + 30 = exactly 90 s rendered
    let result = mmr_result(candidates, 20);
    let duration_rejections: Vec<_> = result
        .elimination_evidence
        .iter()
        .filter(|e| e.candidate_id == "c0" || e.candidate_id == "c1")
        .map(|e| e.reason.legacy_key())
        .collect();
    assert!(!duration_rejections.contains(&"duration_too_short"));
    assert!(!duration_rejections.contains(&"duration_too_long"));
    // MMR may still drop either candidate; that is selection, not a gate error.
    if let Some(evidence) = result.ranking_evidence.iter().find(|e| e.candidate_id == "c0") {
        assert_eq!(evidence.rendered_duration_s, 15.0);
    }
    if let Some(evidence) = result.ranking_evidence.iter().find(|e| e.candidate_id == "c1") {
        assert_eq!(evidence.rendered_duration_s, 90.0);
    }
    assert!(result.ranking_evidence.iter().any(|e| e.rendered_duration_s == 15.0));
}

#[test]
fn t810_historical_evidence_default_is_not_reinterpreted() {
    let current = &mmr_result(pool(1), 20).ranking_evidence[0];
    let mut historical = serde_json::to_value(current).unwrap();
    historical
        .as_object_mut()
        .unwrap()
        .remove("rendered_duration_s");
    let old: RankEvidence = serde_json::from_value(historical).unwrap();
    assert_eq!(old.duration_span_s, current.duration_span_s);
    assert_eq!(old.rendered_duration_s, 0.0);
    // The default is deliberately NOT copied from the span: historical records
    // are not silently reinterpreted as if they contained rendered duration.
    assert_ne!(old.rendered_duration_s, old.duration_span_s);
}
