//! Phase 5 integration: the wired AppState sidecar/state/counters contract.

use crate::monitor_presentation::*;
use crate::AppState;
use crate::commands::preview_stream::acknowledge_on_state;
use std::sync::atomic::Ordering;

fn attach(state: &AppState) -> u64 {
    let channel = tauri::ipc::Channel::new(|_| Ok(()));
    let _gate = state.publish_gate.lock();
    let context_id = state.frame_stream.attach_channel(channel);
    state.fence_presentation_domain_locked();
    context_id
}

fn current(state: &AppState, context_id: u64, sequence: u64) -> CompositionIdentity {
    let mut candidate = composition();
    candidate.context_id = context_id;
    candidate.generation = state.preview_generation.load(Ordering::Acquire);
    candidate.revision = state.preview_snapshot.revision();
    candidate.sequence = sequence;
    candidate
}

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
    let context_id = attach(&state);
    let candidate = current(&state, context_id, 9);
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
    let context_id = attach(&state);
    let a = current(&state, context_id, 9);
    let b = current(&state, context_id, 10);
    state.presentation_sidecar.register(context_id, 9, a);
    state.presentation_sidecar.register(context_id, 10, b);
    assert_eq!(state.presentation_sidecar.depth(), 2);
    // Ack for B must not remove A's entry.
    assert_eq!(acknowledge_on_state(&state, context_id, 10).0, AckOutcome::Removed);
    assert!(state.presentation_sidecar.lookup(context_id, 9).is_some());
    assert_eq!(acknowledge_on_state(&state, context_id, 10).0, AckOutcome::Duplicate);
    let c = state.presentation_sidecar.counters();
    assert_eq!((c.removed_acknowledged, c.ack_duplicate), (1, 1));
}

#[test]
fn release_0_3_generation_replacement_drains_before_new_frame_and_preserves_current_ack() {
    let state = AppState::new();
    let context_id = attach(&state);
    let old = current(&state, context_id, 9);
    state.presentation_sidecar.register(context_id, 9, old.clone());
    state.note_composition_accepted(old.clone(), true);
    assert!(matches!(state.monitor_state.snapshot(), MonitorPresentation::Displaying { .. }));
    state.bump_preview_generation();
    assert_eq!(state.presentation_sidecar.depth(), 0);
    assert!(matches!(state.monitor_state.snapshot(), MonitorPresentation::Obsolete { .. }));
    let (outcome, valid_asset, valid_request, _) = acknowledge_on_state(&state, context_id, 9);
    assert_eq!(outcome, AckOutcome::Stale);
    assert!(!valid_asset && !valid_request);
    state.note_composition_accepted(old, true);
    assert!(matches!(state.monitor_state.snapshot(), MonitorPresentation::Obsolete { .. }));
    let fresh = current(&state, context_id, 10);
    assert!(state.presentation_sidecar.register(context_id, 10, fresh.clone()));
    state.note_composition_accepted(fresh, true);
    let (outcome, valid_asset, valid_request, _) = acknowledge_on_state(&state, context_id, 10);
    assert_eq!(outcome, AckOutcome::Removed);
    assert!(valid_asset && valid_request);
}

#[test]
fn release_0_3_seek_revision_and_profile_transitions_reject_pending_ack() {
    let state = AppState::new();
    let context_id = attach(&state);
    let first = current(&state, context_id, 1);
    state.presentation_sidecar.register(context_id, 1, first);
    state.transport_seek(0.0);
    assert_eq!(acknowledge_on_state(&state, context_id, 1).0, AckOutcome::Stale);
    let second = current(&state, context_id, 2);
    state.presentation_sidecar.register(context_id, 2, second);
    state.note_preview_content_edit();
    assert_eq!(acknowledge_on_state(&state, context_id, 2).0, AckOutcome::Stale);
    let third = current(&state, context_id, 3);
    state.presentation_sidecar.register(context_id, 3, third);
    state.preview_configure_with_profile(false, 2, 2,
        ner_protocol::rendering_profile::RenderingProfile::Rgba16FloatQuality);
    assert_eq!(acknowledge_on_state(&state, context_id, 3).0, AckOutcome::Stale);
    assert_eq!(state.presentation_sidecar.depth(), 0);
}

#[test]
fn release_0_3_reattach_cancel_failure_and_out_of_order_ack() {
    let state = AppState::new();
    let first_context = attach(&state);
    let old = current(&state, first_context, 1);
    state.presentation_sidecar.register(first_context, 1, old);
    let second_context = attach(&state);
    assert_ne!(first_context, second_context);
    assert_eq!(acknowledge_on_state(&state, first_context, 1).0, AckOutcome::Stale);
    let a = current(&state, second_context, 2);
    let b = current(&state, second_context, 3);
    state.presentation_sidecar.register(second_context, 2, a);
    state.presentation_sidecar.register(second_context, 3, b);
    assert_eq!(acknowledge_on_state(&state, second_context, 3).0, AckOutcome::Removed);
    assert_eq!(acknowledge_on_state(&state, second_context, 2).0, AckOutcome::Stale);
    assert_eq!(acknowledge_on_state(&state, second_context, 3).0, AckOutcome::Duplicate);
    let pending = current(&state, second_context, 4);
    state.presentation_sidecar.register(second_context, 4, pending);
    state.bump_still_generation();
    state.cancel_still_render();
    assert_eq!(acknowledge_on_state(&state, second_context, 4).0, AckOutcome::Stale);
    let cancelled = current(&state, second_context, 6);
    state.presentation_sidecar.register(second_context, 6, cancelled);
    state.cancel_still_render();
    assert_eq!(acknowledge_on_state(&state, second_context, 6).0, AckOutcome::Stale);
    let failing = current(&state, second_context, 7);
    state.presentation_sidecar.register(second_context, 7, failing.clone());
    state.monitor_state.on_failure("present failed".into());
    assert_eq!(acknowledge_on_state(&state, second_context, 7).0, AckOutcome::Stale);
    // A later valid frame in the SAME domain proves the failure was transient:
    // it must recover the monitor and be ackable, not stay poisoned forever.
    state.note_composition_accepted(failing, true);
    assert!(matches!(state.monitor_state.snapshot(), MonitorPresentation::Displaying { .. }));
    assert_eq!(acknowledge_on_state(&state, second_context, 7).0, AckOutcome::Removed);
}
