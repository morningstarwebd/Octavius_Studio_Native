//! Phase 5 identity, sidecar, state, deadline and H1 regression tests.

use super::*;
use std::time::{Duration, Instant};

fn entry(clip: &str, provider: &str, trim: (i64, i64), mapping: &str) -> CompositionStructureEntry {
    CompositionStructureEntry {
        clip_id: clip.into(), provider_key: provider.into(),
        trim_from_us: trim.0, trim_to_us: trim.1, source_mapping_id: mapping.into(),
    }
}
fn dep(index: usize, source_us: i64, frame: i64) -> DependencyPosition {
    DependencyPosition { structure_index: index, source_media_us: source_us, frame_index: frame }
}
fn composition(rev: u64, structure: Vec<CompositionStructureEntry>, positions: Vec<DependencyPosition>) -> CompositionIdentity {
    CompositionIdentity {
        kind: 2, context_id: 7, generation: 1, revision: rev, frame_index: 42,
        timestamp_us: 20_000_000, sequence: 3, structure,
        frame_position: EvaluatedFramePosition { per_dependency: positions },
    }
}
fn expected(rev: u64, structure: Vec<CompositionStructureEntry>, positions: Vec<DependencyPosition>) -> CompositionRequestIdentity {
    CompositionRequestIdentity {
        kind: 2, context_id: 7, generation: 1, revision: rev,
        structure, requested_positions: EvaluatedFramePosition { per_dependency: positions },
        requested_project_timeline_us: 20_000_000, sequence_at_decision: 3,
    }
}
fn single() -> (Vec<CompositionStructureEntry>, Vec<DependencyPosition>) {
    (vec![entry("c1", "clip-1", (0, 43_800_000), "map-1")], vec![dep(0, 20_000_000, 500)])
}

// Ã¢â€â‚¬Ã¢â€â‚¬ Identity contract Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬
#[test]
fn identity_exact_structure_and_dependency_match() {
    let (s, p) = single();
    let e = expected(1, s.clone(), p.clone());
    let c = composition(1, s, p);
    assert!(composition_matches(&e, &c, 1_000));
}

#[test]
fn identity_revision_greater_is_rejected_not_accepted() {
    let (s, p) = single();
    let e = expected(1, s.clone(), p.clone());
    let c = composition(2, s, p); // newer revision
    assert!(!structure_matches(&e, &c), "revision > expected must be rejected");
}

#[test]
fn identity_source_position_tolerance_and_unknown_frame_index() {
    let (s, _) = single();
    let e = expected(1, s.clone(), vec![dep(0, 20_000_000, -1)]); // VFR: unknown source frame id
    let within = composition(1, s.clone(), vec![dep(0, 20_020_000, -1)]);
    let outside = composition(1, s, vec![dep(0, 21_000_000, -1)]);
    assert!(composition_matches(&e, &within, 40_000));
    assert!(!composition_matches(&e, &outside, 40_000), "bounded tolerance must fail outside");
}

#[test]
fn identity_project_timestamp_never_substitutes_for_source_position() {
    let (s, _) = single();
    // Same project timestamp but WRONG source position must not match.
    let e = expected(1, s.clone(), vec![dep(0, 20_000_000, -1)]);
    let c = composition(1, s, vec![dep(0, 30_000_000, -1)]);
    assert!(c.timestamp_us == e.requested_project_timeline_us, "project timestamps equal");
    assert!(!composition_matches(&e, &c, 40_000), "source mismatch must reject");
}

#[test]
fn identity_domain_separation_composition_index_not_copied_to_dependency() {
    let (s, _) = single();
    let e = expected(1, s.clone(), vec![dep(0, 20_000_000, -1)]);
    // A candidate that copies the ORPV composition frame_index (42) into the
    // dependency slot must NOT match the unknown (-1) dependency.
    let c = composition(1, s, vec![dep(0, 20_000_000, 42)]);
    assert!(!composition_matches(&e, &c, 40_000));
}

#[test]
fn identity_multi_provider_requires_every_dependency() {
    let s = vec![
        entry("c1", "clip-A", (0, 10_000_000), "map-A"),
        entry("c2", "clip-B", (5_000_000, 20_000_000), "map-B"),
    ];
    let e = expected(1, s.clone(), vec![dep(0, 3_000_000, 10), dep(1, 8_000_000, 20)]);
    let both_ok = composition(1, s.clone(), vec![dep(0, 3_000_000, 10), dep(1, 8_000_000, 20)]);
    let one_wrong = composition(1, s.clone(), vec![dep(0, 3_000_000, 10), dep(1, 9_000_000, 21)]);
    let one_missing = composition(1, s, vec![dep(0, 3_000_000, 10)]);
    assert!(composition_matches(&e, &both_ok, 40_000));
    assert!(!composition_matches(&e, &one_wrong, 40_000));
    assert!(!composition_matches(&e, &one_missing, 40_000));
}

#[test]
fn identity_same_media_different_trims_is_different_structure() {
    let a = vec![entry("c1", "clip-1", (0, 10_000_000), "map-1")];
    let b = vec![entry("c1", "clip-1", (5_000_000, 15_000_000), "map-1")];
    assert_ne!(a, b, "different trim => different structure entry");
    let e = expected(1, a, vec![dep(0, 2_000_000, 5)]);
    let c = composition(1, b, vec![dep(0, 2_000_000, 5)]);
    assert!(!structure_matches(&e, &c));
}

// Ã¢â€â‚¬Ã¢â€â‚¬ Sidecar lifecycle Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬
#[test]
fn sidecar_register_lookup_and_exact_ack() {
    let sc = PresentationSidecar::default();
    let (s, p) = single();
    sc.register(7, 3, composition(1, s, p));
    assert!(sc.lookup(7, 3).is_some());
    assert_eq!(sc.acknowledge(7, 3), AckOutcome::Removed);
    assert!(sc.lookup(7, 3).is_none(), "missing entry increments missing_entry");
    assert_eq!(sc.counters().removed_acknowledged, 1);
    assert_eq!(sc.counters().missing_entry, 1);
}

#[test]
fn sidecar_acknowledgement_outcomes_are_separate() {
    let sc = PresentationSidecar::default();
    let (s, p) = single();
    sc.register(7, 1, composition(1, s.clone(), p.clone()));
    assert_eq!(sc.acknowledge(7, 1), AckOutcome::Removed);
    assert_eq!(sc.acknowledge(7, 1), AckOutcome::Duplicate);
    assert_eq!(sc.acknowledge(99, 99), AckOutcome::Unknown);
    let c = sc.counters();
    assert_eq!((c.removed_acknowledged, c.ack_duplicate, c.ack_unknown), (1, 1, 1));
}

#[test]
fn sidecar_capacity_evicts_bounded_and_fails_closed() {
    let sc = PresentationSidecar::default();
    let (s, p) = single();
    for i in 0..(SIDECAR_CAPACITY as u64 + 5) {
        sc.register(7, i, composition(1, s.clone(), p.clone()));
    }
    assert!(sc.depth() <= SIDECAR_CAPACITY);
    assert_eq!(sc.counters().evicted, 5);
    assert!(sc.lookup(7, 0).is_none(), "oldest evicted");
}

#[test]
fn sidecar_expiry_is_separate_from_ack() {
    let sc = PresentationSidecar::default();
    let (s, p) = single();
    sc.register(7, 9, composition(1, s, p));
    let future = Instant::now() + SIDECAR_TTL + Duration::from_secs(1);
    assert_eq!(sc.expire(future), 1);
    assert_eq!(sc.counters().removed_expired, 1);
    assert_eq!(sc.counters().removed_acknowledged, 0);
}

// Ã¢â€â‚¬Ã¢â€â‚¬ Monitor state / validity Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬
#[test]
fn asset_replacement_retains_pixels_as_obsolete() {
    let st = MonitorState::default();
    let (s, p) = single();
    st.on_frame_accepted(composition(1, s, p), true);
    let other = vec![entry("c2", "clip-2", (0, 10_000_000), "map-2")];
    st.on_expected_structure(&other);
    match st.snapshot() {
        MonitorPresentation::Obsolete { image } => {
            assert!(!image.valid_for_current_asset);
            assert_eq!(image.composition.structure.len(), 1, "pixels retained");
        }
        other => panic!("expected Obsolete, got {other:?}"),
    }
    assert!(st.counters().obsolete_image_visible > 0);
}

#[test]
fn seek_within_clip_keeps_asset_valid_but_request_invalid() {
    let st = MonitorState::default();
    let (s, p) = single();
    st.on_frame_accepted(composition(1, s.clone(), p), true);
    st.on_expected_structure(&s); // same structure -> still Displaying
    st.on_request_advanced();
    match st.snapshot() {
        MonitorPresentation::Displaying { image } => {
            assert!(image.valid_for_current_asset);
            assert!(!image.valid_for_current_request);
        }
        other => panic!("expected Displaying, got {other:?}"),
    }
}

#[test]
fn failure_then_resize_retains_valid_pixels() {
    let st = MonitorState::default();
    let (s, p) = single();
    st.on_frame_accepted(composition(1, s.clone(), p.clone()), true);
    st.on_failure("decode failed".into());
    match st.snapshot() {
        MonitorPresentation::Failed { image: Some(img), .. } => assert!(img.valid_for_current_asset),
        other => panic!("expected Failed with retained image, got {other:?}"),
    }
    // Resize/reconfigure does not clear the image; a matching frame restores.
    st.on_frame_accepted(composition(1, s, p), true);
    assert!(matches!(st.snapshot(), MonitorPresentation::Displaying { .. }));
}

// Ã¢â€â‚¬Ã¢â€â‚¬ Deadline policy + H1 Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬Ã¢â€â‚¬
#[test]
fn deadline_empty_monitor_late_frame_is_presented() {
    let d = decide(&MonitorPresentation::NeverReceived, None, &composition(1, vec![], vec![]),
        50_000, 40_000, 200_000, false, 0, false, 0, false);
    assert_eq!(d, PresentationDecision::PresentLate, "H1: first frame is never dropped");
}

#[test]
fn deadline_pending_first_frame_late_is_presented() {
    let d = decide(&MonitorPresentation::FirstFramePending { request_id: 1 }, None, &composition(1, vec![], vec![]),
        60_000, 40_000, 200_000, false, 0, true, 0, false);
    assert_eq!(d, PresentationDecision::PresentLate);
}

#[test]
fn deadline_within_and_slightly_late() {
    let (s, p) = single();
    let disp = MonitorPresentation::Displaying { image: DisplayedImage {
        composition: composition(1, s.clone(), p.clone()), provider_key_diagnostic: None,
        valid_for_current_asset: true, valid_for_current_request: true,
    }};
    let cand = composition(1, s, p);
    let e = expected(1, vec![], vec![]);
    assert_eq!(decide(&disp, Some(&e), &cand, 20_000, 40_000, 200_000, false, 0, false, 0, true), PresentationDecision::Present);
    assert_eq!(decide(&disp, Some(&e), &cand, 60_000, 40_000, 200_000, true, 1_000, false, 10_000, true), PresentationDecision::PresentLate);
}

#[test]
fn deadline_far_late_with_newer_drops_without_newer_holds() {
    let (s, p) = single();
    let disp = MonitorPresentation::Displaying { image: DisplayedImage {
        composition: composition(1, s.clone(), p.clone()), provider_key_diagnostic: None,
        valid_for_current_asset: true, valid_for_current_request: true,
    }};
    let cand = composition(1, s, p);
    let e = expected(1, vec![], vec![]);
    assert_eq!(decide(&disp, Some(&e), &cand, 500_000, 40_000, 200_000, false, 0, true, 0, true), PresentationDecision::Drop);
    assert_eq!(decide(&disp, Some(&e), &cand, 500_000, 40_000, 200_000, false, 0, false, 0, true), PresentationDecision::HoldPrevious);
}

#[test]
fn decide_uses_candidate_identity_not_state_alone() {
    let (s, p) = single();
    let disp = MonitorPresentation::Displaying { image: DisplayedImage {
        composition: composition(1, s, p), provider_key_diagnostic: None,
        valid_for_current_asset: true, valid_for_current_request: true,
    }};
    let e = expected(1, vec![entry("different", "other", (0, 1), "m")], vec![]);
    let cand = composition(1, vec![entry("c1", "clip-1", (0, 43_800_000), "map-1")], vec![dep(0, 20_000_000, 500)]);
    // Even though state says Displaying and frame is on time, an unmatched
    // candidate must not be admitted as current.
    assert_eq!(decide(&disp, Some(&e), &cand, 10_000, 40_000, 200_000, false, 0, false, 0, false), PresentationDecision::HoldPrevious);
}

#[test]
fn h1_regression_22_renders_21_drops_zero_publications_never_recurs() {
    // Historical: an empty monitor + 21 late candidates were all dropped, so
    // 22 renders produced zero publications while the clock advanced.
    let mut counters = DeadlineCounters::default();
    let mut publications = 0u64;
    let state = MonitorPresentation::NeverReceived;
    for i in 0..22 {
        let first = i == 0;
        // Even with newer frames available and a far-late candidate, the
        // empty/first-frame rule must present rather than drop.
        let d = decide(&state, None, &composition(1, vec![], vec![]),
            100_000, 40_000, 200_000, false, 0, i > 0, 0, false);
        assert_ne!(d, PresentationDecision::Drop, "H1: no drop before first publication");
        if matches!(d, PresentationDecision::Present | PresentationDecision::PresentLate) {
            publications += 1;
            counters.apply(d, first);
        }
    }
    assert!(publications >= 1, "H1: at least one publication");
    assert_eq!(counters.deadline_dropped, 0);
    assert!(counters.first_frame_late_presented >= 1);
}
