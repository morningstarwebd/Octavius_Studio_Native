//! Phase 3 - Item 11 (Color Grading): adapter contract, validation, gate, merge.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::schema::color_grading_schema::COLOR_GRADING_SCHEMA;
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::{create_core_subsystem_registry, ColorGradingAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState, MergeOutcome};
use serde_json::json;
use tempfile::tempdir;

fn grading_id() -> SubsystemId { SubsystemId::new("color-grading") }
fn registry_state(p: &Project) -> SubsystemState { ColorGradingAdapter::new().read(p).unwrap() }
fn test_fixture() -> Project { create_test_project("color_grading_fixture") }

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_color_grading_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&grading_id()), "color-grading adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&grading_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec!["project.global_grading.enabled", "project.global_grading.params"]);
    assert_eq!(COLOR_GRADING_SCHEMA.len(), 2);
}

#[test]
fn test_owns_no_applied_effects_or_keyframe_paths() {
    // Color grading must NEVER own clip.applied_effects (EffectAdapter) or keyframes (KeyframeAdapter).
    let adapter = ColorGradingAdapter::new();
    let owned: Vec<&str> = adapter.schema().iter().map(|s| s.path).collect();
    for forbidden in ["clip.applied_effects", "clip.keyframe_ids", "project.keyframes_by_clip", "clip.details.text"] {
        assert!(!owned.contains(&forbidden), "ColorGradingAdapter must not own {}", forbidden);
    }
}

// -- 2. Read --

#[test]
fn test_read_surfaces_global_grading_state() {
    let adapter = ColorGradingAdapter::new();
    let fixture = test_fixture();
    assert_eq!(fixture.global_grading.enabled, false);
    assert_eq!(fixture.global_grading.params, json!({}));
    let state = adapter.read(&fixture).unwrap();
    assert_eq!(state.payload["global_grading"]["enabled"], false);
    assert_eq!(state.payload["global_grading"]["params"], json!({}));
}

// -- 3. Validation rules --

#[test]
fn test_validation_rules_and_gate() {
    let adapter = ColorGradingAdapter::new();
    // Fixture passes.
    let p = test_fixture();
    assert!(adapter.validate(&p).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());

    // Params must be an object → gate blocks.
    let mut bad = p.clone();
    bad.global_grading.params = json!("not-an-object");
    let violations = adapter.validate(&bad).unwrap();
    assert!(violations.iter().any(|v| v.code == "GLOBAL_GRADING_PARAMS_NOT_OBJECT" && v.severity == octavius_vcs::ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&bad).is_err());

    // Adversarial deep nesting passes without a panic (bounded walk).
    let mut deep = p.clone();
    deep.global_grading.params = json!({"a": {"b": {"c": {"d": {"e": {"f": {"g": {"h": {"i": {"j": {"k": 1}}}}}}}}}}});
    assert!(adapter.validate(&deep).is_ok());

    // Finite grade params pass the gate.
    let mut ok = p.clone();
    ok.global_grading.enabled = true;
    ok.global_grading.params = json!({"basicCorrection": {"exposure": 0.75, "contrast": 1.1}, "curves": {"rgbCurves": {"master": {"points": [{"x": 0, "y": 0}, {"x": 255, "y": 255}]}}}});
    assert!(adapter.validate(&ok).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&ok).is_ok());
}

// -- 4. Merge semantics (presence, not opaque whole-object) --

#[test]
fn test_production_merge_independent_param_subkeys_merge_cleanly() {
    let base = test_fixture();
    let mut ours = base.clone();
    ours.global_grading.params = json!({"basicCorrection": {"exposure": 0.75}});
    let mut theirs = base.clone();
    theirs.global_grading.params = json!({"vignette": {"amount": 0.3}});
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.global_grading.params["basicCorrection"]["exposure"], 0.75);
            assert_eq!(merged_project.global_grading.params["vignette"]["amount"], 0.3);
        }
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => panic!("independent grading param edits must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_production_merge_same_key_divergent_params_conflict() {
    let base = test_fixture();
    let mut ours = base.clone();
    ours.global_grading.params = json!({"saturation": 1.2});
    let mut theirs = base.clone();
    theirs.global_grading.params = json!({"saturation": 0.8});
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "project.global_grading.params.saturation"),
                "divergent same-key grading edits must conflict at project.global_grading.params.saturation: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        octavius_vcs::MergeResult::Clean { .. } => panic!("divergent same-key grading edits must not merge cleanly"),
    }
}

#[test]
fn test_production_merge_enabled_flag_presence() {
    let base = test_fixture();
    let mut ours = base.clone();
    ours.global_grading.enabled = true;
    let theirs = base.clone(); // theirs untouched
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.global_grading.enabled, true);
        }
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => panic!("one-sided enabled toggle must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_identical_concurrent_param_edits_merge_trivially() {
    let base = test_fixture();
    let mut ours = base.clone();
    ours.global_grading.params = json!({"exposure": 0.75});
    let mut theirs = base.clone();
    theirs.global_grading.params = json!({"exposure": 0.75});
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.global_grading.params["exposure"], 0.75);
        }
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => panic!("identical concurrent edits must merge trivially: {:?}", conflicts),
    }
}

// -- 5. plan_restore / candidate rollback --

#[test]
fn test_candidate_rollback_validation_failure_preserves_active() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "color_grading_rollback").unwrap();
    let p = test_fixture();
    let mut bad = registry_state(&p);
    bad.payload["global_grading"]["params"] = json!("not-an-object");
    let res = engine.save_candidate_version(&p, &[(grading_id(), bad)], Some("should fail".into()), None, None);
    assert!(res.is_err());
    assert_eq!(p.global_grading.enabled, false);
    assert_eq!(p.global_grading.params, json!({}));
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

#[test]
fn test_plan_restore_reports_enabled_and_params_changes() {
    let adapter = ColorGradingAdapter::new();
    let mut target = test_fixture();
    target.global_grading.enabled = true;
    target.global_grading.params = json!({"exposure": 0.75});
    let current = test_fixture();
    let plan = adapter.plan_restore(&current, &adapter.read(&target).unwrap()).unwrap();
    let fields: Vec<&str> = plan.mutations.iter().filter_map(|m| match m {
        octavius_vcs::RestoreMutation::FieldChanged { field, .. } => Some(field.as_str()),
        _ => None,
    }).collect();
    assert!(fields.contains(&"project.global_grading.enabled"));
    assert!(fields.contains(&"project.global_grading.params"));
    let plan2 = adapter.plan_restore(&target, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan2.mutations.is_empty());
}
