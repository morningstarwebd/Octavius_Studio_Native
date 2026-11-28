//! Integration tests for the ported ranking stage chain.

use octavius_clipping::{rank, ClipCandidate, PREVIEW_TOP_K};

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
        segment_ids: vec![],
        story_name: None,
    }
}

#[test]
fn hard_constraints_eliminate_short_clips() {
    let result = rank(
        vec![candidate("short", 0.0, 10.0, 0.8, "What is this?")],
        PREVIEW_TOP_K,
    );
    assert!(result.ranked.is_empty());
    assert_eq!(
        result.eliminated[0].reasons,
        vec!["duration_too_short".to_string()]
    );
}

#[test]
fn ranking_uses_rendered_duration_not_source_span() {
    // Slice 4 domain correction (report 14): three 2 s segments with two 20 s
    // gaps have a 46 s SOURCE span but a 6 s RENDERED clip. The 15..90 s gate
    // describes the output clip, so this candidate is now rejected. The old
    // parity test asserted the opposite and was updated with this rationale.
    let mut gappy = candidate("gappy", 0.0, 46.0, 0.8, "What is this?");
    gappy.hook_end = 2.0;
    gappy.body_start = 22.0;
    gappy.body_end = 24.0;
    gappy.ending_start = 44.0;
    gappy.ending_end = 46.0;
    assert_eq!(gappy.source_span_s(), 46.0);
    assert_eq!(gappy.rendered_duration_s(), 6.0);
    let result = rank(vec![gappy], PREVIEW_TOP_K);
    assert!(result.ranked.is_empty());
    let evidence = &result.elimination_evidence[0];
    assert_eq!(evidence.reason.legacy_key(), "duration_too_short");
    assert!(matches!(
        evidence.reason,
        octavius_clipping::EliminationReason::DurationTooShort { observed_s, .. }
            if (observed_s - 6.0).abs() < 1e-9
    ));

    // A gap-free candidate with the same span is unaffected.
    let contiguous = candidate("contiguous", 0.0, 46.0, 0.8, "What is this?");
    assert_eq!(contiguous.source_span_s(), contiguous.rendered_duration_s());
    assert_eq!(rank(vec![contiguous], PREVIEW_TOP_K).ranked.len(), 1);
}

#[test]
fn deterministic_ranking() {
    let input = vec![
        candidate("a", 0.0, 35.0, 0.8, "What is this?"),
        candidate("b", 40.0, 35.0, 0.7, "How does that work?"),
    ];
    let a = rank(input.clone(), PREVIEW_TOP_K);
    let b = rank(input, PREVIEW_TOP_K);
    assert_eq!(a.ranked, b.ranked);
    assert_eq!(a.eliminated, b.eliminated);
}

#[test]
fn novelty_penalises_but_never_eliminates_reuse() {
    let result = rank(
        vec![
            candidate("a", 0.0, 35.0, 0.8, "What is this?"),
            candidate("b", 1.0, 35.0, 0.8, "What is this?"),
        ],
        PREVIEW_TOP_K,
    );
    assert_eq!(result.ranked.len(), 2);
}

#[test]
fn top_k_cap_is_applied() {
    let input: Vec<ClipCandidate> = (0..25)
        .map(|i| candidate(&format!("c{i}"), i as f64 * 100.0, 35.0, 0.8, "What is this?"))
        .collect();
    assert_eq!(rank(input, 20).ranked.len(), 20);
}
