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
fn ranking_uses_span_duration_like_trimora_production() {
    // Three 2 s segments separated by 20 s gaps: rendered sum = 6 s,
    // span = 46 s. Python production passes the span to ranking, so this
    // candidate survives the 15..90 s hard-constraint window.
    let mut span_clip = candidate("span", 0.0, 46.0, 0.8, "What is this?");
    span_clip.hook_end = 2.0;
    span_clip.body_start = 22.0;
    span_clip.body_end = 24.0;
    span_clip.ending_start = 44.0;
    span_clip.ending_end = 46.0;
    let result = rank(vec![span_clip], PREVIEW_TOP_K);
    assert_eq!(result.ranked.len(), 1, "span duration must be used, not segment sum");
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
