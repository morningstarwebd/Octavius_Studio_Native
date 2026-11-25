use super::*;
use octavius_core::model::{ClipType, TimeRange, Transition, TransitionAlignment, TransitionEasing, TransitionHandles, TransitionPlacement};
use octavius_app::dispatch::Store;
use std::collections::HashMap;

const OUT: &str = "clip-video-interview-1";
const IN: &str = "clip-video-broll-2";

fn project_with_handles() -> Project {
    let mut project = octavius_core::fixtures::create_test_project("P06 Contract");
    project.transitions.clear();
    if let Some(clip) = project.clips.get_mut(OUT) {
        clip.trim = TimeRange { from: 1000.0, to: 6500.0 };
    }
    project.ui.selection = vec![OUT.to_string()];
    project.ui.playhead_time = 100.0;
    project
}

#[test]
fn apply_plan_uses_real_ids_and_a_caller_owned_id() {
    let project = project_with_handles();
    let plan = plan_apply(&project, "cross_dissolve", 500.0).unwrap();
    let wire = serde_json::to_value(&plan.command).unwrap();
    assert_eq!(wire["type"], json!("APPLY_TRANSITION"));
    assert_eq!(wire["payload"]["outgoingClipId"], json!(OUT));
    assert_eq!(wire["payload"]["incomingClipId"], json!(IN));
    assert_eq!(wire["payload"]["kind"], json!("cross_dissolve"));
    assert_eq!(wire["payload"]["durationMs"], json!(500.0));
    assert_eq!(wire["payload"]["placement"], json!("BETWEEN"));
    assert_eq!(wire["payload"]["params"], json!({}));
    assert_eq!(
        plan.transition_id,
        mint_id(OUT, Some(IN), "cross_dissolve", Placement::Between)
    );
    assert_eq!(wire["payload"]["transitionId"], json!(plan.transition_id));
}

#[test]
fn no_visual_target_is_declined_with_the_exact_react_toast() {
    let mut project = project_with_handles();
    project.ui.selection.clear();
    project.ui.playhead_time = 20_000.0;
    let notice = plan_apply(&project, "cross_dissolve", 500.0).unwrap_err();
    assert_eq!(notice.tone, Tone::Error);
    assert_eq!(notice.title, "Select a video clip");
    assert_eq!(
        notice.description,
        "Video transitions can only be applied to video or image clips."
    );
}

#[test]
fn duplicate_and_overlap_are_declined_with_distinct_toasts() {
    let mut project = octavius_core::fixtures::create_test_project("P06 Duplicate");
    project.ui.selection = vec![OUT.to_string()];
    let duplicate = plan_apply(&project, "cross-dissolve", 500.0).unwrap_err();
    assert_eq!(duplicate.tone, Tone::Info);
    assert_eq!(duplicate.title, "Transition already exists");
    assert_eq!(duplicate.description, "A transition is already applied here.");

    let mut project = project_with_handles();
    project.transitions.insert(
        "other".to_string(),
        Transition {
            id: "other".to_string(),
            kind: "flash".to_string(),
            outgoing_clip_id: OUT.to_string(),
            incoming_clip_id: None,
            placement: TransitionPlacement::Out,
            duration_ms: 1000.0,
            alignment: TransitionAlignment::Center,
            easing: TransitionEasing::Linear,
            params: HashMap::new(),
            reverse: false,
            handles: TransitionHandles::default(),
        },
    );
    let overlap = plan_apply(&project, "cross_dissolve", 500.0).unwrap_err();
    assert_eq!(overlap.tone, Tone::Error);
    assert_eq!(overlap.title, "Cannot apply transition");
    assert_eq!(
        overlap.description,
        "This overlaps with an existing transition on the same clips."
    );
}

#[test]
fn no_handles_is_declined() {
    let mut project = project_with_handles();
    // React falls back to the clip duration when a handle is 0; a zero-length
    // clip with no handles is the only way to reach the guard.
    if let Some(clip) = project.clips.get_mut(OUT) {
        clip.display = TimeRange { from: 5000.0, to: 5000.0 };
        clip.trim = TimeRange { from: 0.0, to: 0.0 };
    }
    let notice = plan_apply(&project, "cross_dissolve", 500.0).unwrap_err();
    assert_eq!(notice.description, "This clip has no available handles.");
}

#[test]
fn duration_remove_and_select_commands_are_typed() {
    let duration = duration_command("tr-1", 500.0, 100.0);
    let wire = serde_json::to_value(duration).unwrap();
    assert_eq!(wire["type"], json!("UPDATE_TRANSITION"));
    assert_eq!(wire["payload"]["transitionId"], json!("tr-1"));
    assert_eq!(wire["payload"]["changes"]["durationMs"], json!(600.0));
    let clamped = serde_json::to_value(duration_command("tr-1", 100.0, -100.0)).unwrap();
    assert_eq!(clamped["payload"]["changes"]["durationMs"], json!(100.0));
    let removal = serde_json::to_value(remove_command("tr-1")).unwrap();
    assert_eq!(removal["type"], json!("REMOVE_TRANSITION"));
    assert_eq!(removal["payload"]["transitionId"], json!("tr-1"));
    let selection = serde_json::to_value(select_command("tr-1")).unwrap();
    assert_eq!(selection["type"], json!("SET_SELECTION"));
    assert_eq!(selection["payload"]["clipIds"], json!(["tr-1"]));
}

#[test]
fn delete_removes_every_selected_transition_and_keeps_clip_ids_separate() {
    let mut project = octavius_core::fixtures::create_test_project("P06 Delete");
    let second = "trans-flash-2".to_string();
    project.transitions.insert(
        second.clone(),
        Transition {
            id: second.clone(),
            kind: "flash".to_string(),
            outgoing_clip_id: IN.to_string(),
            incoming_clip_id: None,
            placement: TransitionPlacement::Out,
            duration_ms: 500.0,
            alignment: TransitionAlignment::Center,
            easing: TransitionEasing::Linear,
            params: HashMap::new(),
            reverse: false,
            handles: TransitionHandles::default(),
        },
    );
    let selection = vec![OUT.to_string(), "trans-cross-dissolve-1".to_string(), second.clone()];
    let removals = delete_commands_for_selection(&project, &selection);
    assert_eq!(removals.len(), 2);
    let first = serde_json::to_value(&removals[0]).unwrap();
    let last = serde_json::to_value(&removals[1]).unwrap();
    assert_eq!(first["type"], json!("REMOVE_TRANSITION"));
    assert_eq!(first["payload"]["transitionId"], json!("trans-cross-dissolve-1"));
    assert_eq!(last["payload"]["transitionId"], json!(second));
    assert_eq!(selected_clip_ids(&selection, &project), vec![OUT.to_string()]);
}

#[test]
fn typed_default_params_follow_the_host_kind() {
    // `dip-to-white` declares a non-structural colour control; React's
    // defaultTransitionParams keeps it, a previous native path coerced it to 0.
    let plan = plan_apply(&project_with_handles(), "dip-to-white", 500.0).unwrap();
    let wire = serde_json::to_value(plan.command).unwrap();
    assert_eq!(wire["payload"]["kind"], json!("dip-to-white"));
    assert_eq!(wire["payload"]["params"]["dipColor"], json!("#ffffff"));
    assert_eq!(
        wire["payload"]["params"],
        serde_json::to_value(default_transition_params("dip-to-white")).unwrap()
    );
    assert!(default_transition_params("dip-to-white").get("duration").is_none());
}

#[test]
fn non_visual_neighbour_is_declined_before_dispatch() {
    let mut project = project_with_handles();
    if let Some(clip) = project.clips.get_mut(IN) {
        clip.clip_type = ClipType::Audio;
    }
    let notice = plan_apply(&project, "cross-dissolve", 500.0).unwrap_err();
    assert_eq!(notice.tone, Tone::Error);
    assert_eq!(notice.title, "Select a video clip");
    assert_eq!(
        notice.description,
        "Video transitions can only be applied to video or image clips."
    );
}

#[test]
fn chip_geometry_matches_react_alignment_rules() {
    let h = 36.0_f32;
    let (left, width, top, height) = chip_geometry(500.0, TransitionAlignment::Center, 5000.0, 100.0, h);
    assert_eq!((left, width, height), (475.0, 50.0, 21.6));
    assert!((top - 7.2).abs() < 0.001);
    let (start, _, _, _) = chip_geometry(500.0, TransitionAlignment::Start, 5000.0, 100.0, h);
    assert_eq!(start, 500.0);
    let (end, _, _, _) = chip_geometry(500.0, TransitionAlignment::End, 5000.0, 100.0, h);
    assert_eq!(end, 450.0);
    let (_, min_width, _, _) = chip_geometry(1.0, TransitionAlignment::Center, 0.0, 1.0, h);
    assert_eq!(min_width, 8.0);
}

#[test]
fn success_and_decline_notices_match_react_strings() {
    let plan = plan_apply(&project_with_handles(), "cross_dissolve", 500.0).unwrap();
    let success = success_notice("Cross Dissolve", plan.duration_ms, plan.placement);
    assert_eq!(success.tone, Tone::Success);
    assert_eq!(success.title, "Applied Cross Dissolve");
    assert_eq!(success.description, "0.5s between transition");
    let decline = decline_notice();
    assert_eq!(decline.tone, Tone::Error);
    assert_eq!(decline.title, "Cannot apply transition");
    assert_eq!(decline.description, "The reducer did not store this transition.");
}

#[test]
fn typed_patch_mutates_the_authoritative_store() {
    let mut store = Store::new("P06 Contract");
    store.project = project_with_handles();
    let before = store.revision();
    let plan = plan_apply(&store.project, "cross_dissolve", 500.0).unwrap();
    let applied = store.dispatch(plan.command.clone());
    assert!(applied, "reducer must accept a real-id, caller-owned transition");
    assert!(store.revision() > before);
    let stored = &store.project.transitions[&plan.transition_id];
    assert_eq!(stored.outgoing_clip_id, OUT);
    assert_eq!(stored.incoming_clip_id.as_deref(), Some(IN));
    assert_eq!(stored.placement, TransitionPlacement::Between);
    assert_eq!(stored.duration_ms, 500.0);
}

