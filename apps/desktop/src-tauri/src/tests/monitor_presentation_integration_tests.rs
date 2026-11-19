//! Phase 5 integration: the wired AppState sidecar/state/counters contract.

use crate::monitor_presentation::*;
use crate::AppState;

fn composition() -> CompositionIdentity {
    CompositionIdentity {
        kind: 2, context_id: 7, generation: 1, revision: 1, frame_index: 42,
        timestamp_us: 20_000_000, sequence: 9,
        structure: vec![CompositionStructureEntry {
            clip_id: "c1".into(), provider_key: "clip-1".into(),
            trim_from_us: 0, trim_to_us: 43_800_000, source_mapping_id: "clip-1#0".into(),
        }],
        frame_position: EvaluatedFramePosition {
            per_dependency: vec![DependencyPosition { structure_index: 0, source_media_us: 20_000_000, frame_index: -1 }],
        },
    }
}

#[test]
fn appstate_sidecar_gate_updates_monitor_and_deadline_counters() {
    let state = AppState::new();
    let candidate = composition();
    // Atomic-with-sequence registration (production uses send_rgba_with_composition).
    state.presentation_sidecar.register(candidate.context_id, candidate.sequence, candidate.clone());

    let looked_up = state.presentation_sidecar.lookup(candidate.context_id, candidate.sequence)
        .expect("registered entry must be found");
    let expected = CompositionRequestIdentity {
        kind: looked_up.kind, context_id: looked_up.context_id,
        generation: looked_up.generation, revision: looked_up.revision,
        structure: looked_up.structure.clone(),
        requested_positions: looked_up.frame_position.clone(),
        requested_project_timeline_us: looked_up.timestamp_us,
        sequence_at_decision: looked_up.sequence,
    };
    let matches = composition_matches(&expected, &looked_up, source_position_tolerance_us(25.0, 0));
    assert!(matches, "wired identity must match");

    let decision = decide(&state.monitor_state.snapshot(), Some(&expected), &looked_up,
        0, 40_000, 200_000, false, 0, false, 0, matches);
    assert_eq!(decision, PresentationDecision::Present);
    let first = state.monitor_state.counters().first_frame_accepted == 0;
    state.note_composition_accepted(looked_up, matches);
    state.note_presentation_decision(decision, first);

    match state.monitor_state.snapshot() {
        MonitorPresentation::Displaying { image } => {
            assert!(image.valid_for_current_asset && image.valid_for_current_request);
        }
        other => panic!("expected Displaying, got {other:?}"),
    }
    assert_eq!(state.deadline_counters.lock().present_on_time, 1);
    assert_eq!(state.presentation_sidecar.counters().registered, 1);
}

#[test]
fn appstate_ack_after_upload_removes_only_exact_entry() {
    let state = AppState::new();
    let a = composition();
    let mut b = composition();
    b.sequence = 10;
    state.presentation_sidecar.register(7, 9, a);
    state.presentation_sidecar.register(7, 10, b);
    assert_eq!(state.presentation_sidecar.depth(), 2);
    // Ack for B must not remove A's entry.
    assert_eq!(state.presentation_sidecar.acknowledge(7, 10), AckOutcome::Removed);
    assert!(state.presentation_sidecar.lookup(7, 9).is_some());
    assert_eq!(state.presentation_sidecar.acknowledge(7, 10), AckOutcome::Duplicate);
    let c = state.presentation_sidecar.counters();
    assert_eq!((c.removed_acknowledged, c.ack_duplicate), (1, 1));
}
