//! Opaque and partially supported subsystem fail-closed merge tests conforming to §14.0 and §5.5.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{
    Background, FontData, ProjectFolder, Transition, TransitionAlignment, TransitionHandles,
    TransitionPlacement,
};
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::three_way_merge_accumulate;
use std::collections::HashMap;

#[test]
fn test_opaque_subsystems_one_sided_theirs_changes_preserved() {
    let base = create_test_project("Base Opaque");
    let ours = base.clone();
    let mut theirs = base.clone();

    // 1. One-sided edit to background
    theirs.background = Background {
        bg_type: "color".to_string(),
        value: "#123456".to_string(),
    };

    // 2. One-sided addition to folders
    theirs.folders.push(ProjectFolder {
        id: "folder-broll".to_string(),
        name: "B-Roll Footage".to_string(),
        created_at: 1700000000,
    });

    // 3. One-sided addition to fonts
    theirs.fonts.push(FontData {
        name: "Roboto-Bold".to_string(),
        post_script_name: "Roboto-Bold".to_string(),
        url: None,
        category: Some("sans-serif".to_string()),
        preview: None,
    });

    // 4. One-sided modification to opaque keyframes JSON
    theirs.keyframes.insert("clip-1-opacity".to_string(), serde_json::json!({ "values": [0.0, 1.0] }));

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(result.conflicts.is_empty(), "One-sided changes must merge cleanly with 0 conflicts");

    // Assert theirs changes were NOT silently replaced with ours!
    assert_eq!(result.merged.background.value, "#123456");
    assert_eq!(result.merged.folders.len(), base.folders.len() + 1);
    assert_eq!(result.merged.fonts.len(), base.fonts.len() + 1);
    assert!(result.merged.keyframes.contains_key("clip-1-opacity"));
}

#[test]
fn test_opaque_subsystems_identical_both_branches_merge_cleanly() {
    let base = create_test_project("Base Opaque");
    let mut ours = base.clone();
    let mut theirs = base.clone();

    // Identical changes to global grading params on both sides
    let grading_params = serde_json::json!({ "exposure": 0.75 });
    ours.global_grading.params = grading_params.clone();
    theirs.global_grading.params = grading_params;

    // Identical insertion into effects dictionary
    let effect_val = serde_json::json!({ "type": "blur", "radius": 5 });
    ours.effects.insert("fx-blur-1".to_string(), effect_val.clone());
    theirs.effects.insert("fx-blur-1".to_string(), effect_val);

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(result.conflicts.is_empty(), "Identical concurrent changes must merge cleanly");
    assert_eq!(result.merged.global_grading.params["exposure"], 0.75);
    assert!(result.merged.effects.contains_key("fx-blur-1"));
}

#[test]
fn test_opaque_subsystems_divergent_changes_fail_closed_with_typed_conflicts() {
    let base = create_test_project("Base Opaque");
    let mut ours = base.clone();
    let mut theirs = base.clone();

    // 1. Divergent edits to background
    ours.background.value = "#AAAAAA".to_string();
    theirs.background.value = "#BBBBBB".to_string();

    // 2. Divergent same-key adds to captions (keyed-map presence semantics)
    // Mirror trans-diverge below — divergent same-key adds must fail closed
    // with a typed ScalarDivergence at the caption key path.
    let cap_diverge: serde_json::Value = serde_json::json!({
        "id": "cap-diverge",
        "startMs": 0.0,
        "endMs": 1000.0,
        "text": "Hello world"
    });
    let mut cap_diverge_theirs = cap_diverge.clone();
    cap_diverge_theirs["text"] = serde_json::json!("Greetings universe");
    ours.captions.insert("cap-diverge".to_string(), cap_diverge);
    theirs.captions.insert("cap-diverge".to_string(), cap_diverge_theirs);

    // 3. Divergent edits to global_grading (presence-merge: divergent edits
    //    at the same sub-key fail closed at that sub-key)
    ours.global_grading.params = serde_json::json!({ "saturation": 1.2 });
    theirs.global_grading.params = serde_json::json!({ "saturation": 0.8 });

    // 4. Divergent edits to transitions
    let trans_ours = Transition {
        id: "tr-diverge".to_string(),
        kind: "fade".to_string(),
        outgoing_clip_id: "c1".to_string(),
        incoming_clip_id: None,
        placement: TransitionPlacement::In,
        duration_ms: 500.0,
        alignment: TransitionAlignment::Start,
        easing: octavius_core::model::TransitionEasing::Linear,
        params: HashMap::new(),
        reverse: false,
        handles: TransitionHandles { left_available_ms: 0.0, right_available_ms: 0.0, warning: false },
    };
    let mut trans_theirs = trans_ours.clone();
    trans_theirs.duration_ms = 1200.0;
    ours.transitions.insert("tr-diverge".to_string(), trans_ours);
    theirs.transitions.insert("tr-diverge".to_string(), trans_theirs);

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(!result.conflicts.is_empty(), "Divergent opaque edits must fail closed");

    // Verify the divergent edits generated typed conflicts with the new keyed-map presence merge
    assert!(result.conflicts.iter().any(|c| c.path == "project.background" && c.kind == ConflictKind::ScalarDivergence));
    assert!(result.conflicts.iter().any(|c| c.path == "project.captions.cap-diverge" && c.kind == ConflictKind::ScalarDivergence));
    assert!(result.conflicts.iter().any(|c| c.path == "project.global_grading.params.saturation" && c.kind == ConflictKind::ScalarDivergence));
    assert!(result.conflicts.iter().any(|c| c.path == "project.transitions.tr-diverge" && c.kind == ConflictKind::ScalarDivergence));
}
