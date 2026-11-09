//! Phase 3 remediation (audit F-1 / F-3 / F-14): in-memory resolution gates.
//!
//! Engine-lifecycle coverage (repository reopen, publication persistence) of
//! the same invariants lives in `resolution_scope_test.rs`. This file covers
//! the resolver arms directly on synthetic (hand-built) projects, including
//! shapes that the engine gate intentionally cannot produce.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::merge::{
    resolve_merge_conflicts, three_way_merge, ConflictResolutionMap, MergeResult, ResolutionChoice,
    ResolutionError,
};
use octavius_vcs::{
    create_core_subsystem_registry, VcsOperations,
};
use octavius_vcs::ViolationSeverity;
use serde_json::json;

fn caption_fixture() -> Project {
    let mut p = create_test_project("resolution_inner_caption_fixture");
    p.captions.insert(
        "cap-1".to_string(),
        json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"hello base","language":"en","script":"latin"}),
    );
    p
}

fn graded_fixture() -> Project {
    let mut p = create_test_project("resolution_inner_grading_fixture");
    p.global_grading.enabled = true;
    p.global_grading.params = json!({
        "basicCorrection": { "exposure": 0.75, "contrast": 1.0 },
        "vignette": { "amount": 0.3 }
    });
    p
}

#[test]
fn grading_params_type_divergence_applies_whole_value_for_chosen_side() {
    // An object-vs-array params divergence can never enter committed history
    // through the engine (the gate rejects array params at save — see
    // color_grading_adapter_test::test_validation_rules_and_gate). This test
    // pins the resolver's whole-params arm directly: the conflict IS the
    // whole value, so KeepOurs/KeepTheirs must swap the entire value.
    let base = {
        let mut p = graded_fixture();
        p.global_grading.params = json!({"exposure": 1.0});
        p
    };
    let mut ours = base.clone();
    ours.global_grading.params = json!({"exposure": 1.25});
    let mut theirs = base.clone();
    theirs.global_grading.params = json!([1, 2, 3]);

    let conflicts = match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => conflicts,
        MergeResult::Clean { .. } => panic!("type-divergent params must conflict"),
    };
    assert!(conflicts.iter().any(|c| c.path == "project.global_grading.params" && c.entity_type == "project"),
        "expected whole-params conflict with project entity type; got {:?}",
        conflicts.iter().map(|c| (&c.entity_type, &c.path)).collect::<Vec<_>>());

    for (choice, expected) in [
        (ResolutionChoice::Theirs, json!([1, 2, 3])),
        (ResolutionChoice::Ours, json!({"exposure": 1.25})),
    ] {
        let mut map = ConflictResolutionMap::default();
        for c in &conflicts { map.choices.insert(c.id.clone(), choice.clone()); }
        let resolved = resolve_merge_conflicts(&base, &ours, &theirs, &map)
            .expect("whole-params arm must apply the chosen side");
        assert_eq!(resolved.global_grading.params, expected);
    }
}

#[test]
fn unsupported_resolution_scope_is_rejected_explicitly() {
    const CLIP: &str = "clip-video-interview-1";
    let base = create_test_project("resolution_unsupported_fixture");
    let mut ours = base.clone();
    ours.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"][0]["value"] = json!(0.5);
    let mut theirs = base.clone();
    theirs.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"][0]["value"] = json!(0.8);

    let conflicts = match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => conflicts,
        MergeResult::Clean { .. } => panic!("expected keyframe_track conflict"),
    };
    assert!(conflicts.iter().any(|c| c.entity_type == "keyframe_track"),
        "expected keyframe_track conflicts, got: {:?}", conflicts.iter().map(|c| (&c.entity_type, &c.path)).collect::<Vec<_>>());

    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let outcome = resolve_merge_conflicts(&base, &ours, &theirs, &map);
    match outcome {
        Err(ResolutionError::UnsupportedResolutionScope(conflict_id, path)) => {
            assert!(path.starts_with("keyframes."), "unsupported scope should name the keyframe path, got {} (conflict {})", path, conflict_id);
        }
        other => panic!("unsupported scope must be rejected explicitly, not applied or silently ignored; got {:?}", other.map(|p| p.global_grading.enabled)),
    }
}

#[test]
fn warning_only_caption_rule_does_not_block_publication_gate() {
    let mut p = caption_fixture();
    p.captions.insert(
        "cap-warn".into(),
        json!({
            "id": "cap-warn",
            "startMs": 0.0,
            "endMs": 1000.0,
            "text": "words outside the cue",
            "language": "en",
            "words": [
                { "text": "run", "startMs": 800.0, "endMs": 1500.0 }
            ]
        }),
    );
    let registry = create_core_subsystem_registry();
    let adapter = &registry.adapters()[&octavius_vcs::SubsystemId::new("caption")];
    let violations = adapter.validate(&p).unwrap();
    assert!(
        violations.iter().any(|v| v.code == "CAPTION_WORD_OUTSIDE_CUE" && v.severity == ViolationSeverity::Warning),
        "expected CAPTION_WORD_OUTSIDE_CUE (Warning), got: {:?}",
        violations.iter().map(|v| (&v.code, format!("{:?}", v.severity))).collect::<Vec<_>>()
    );
    assert!(
        VcsOperations::validate_publication_gate(&p).is_ok(),
        "Warning severity must not block publication"
    );
}
