//! Phase 3 - Item 4: Effects subsystem adapter (`EffectAdapter`, Phase 3, Item 4).
//!
//! Covers: canonical registry registration, single ownership, read/diff/merge/
//! plan_restore/write/validate/dependencies contract, candidate-project rule
//! with rollback, backward compatibility with pre-Phase-3 snapshots, and the
//! publication gate including the new validator.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{Clip, Project};
use octavius_vcs::schema::effect_schema::EFFECT_SCHEMA;
use octavius_vcs::{create_core_subsystem_registry, EffectAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState};
use octavius_vcs::operations::VcsOperations;
use serde_json::json;
use tempfile::tempdir;

const CLIP: &str = "clip-video-interview-1";

fn effect_id() -> SubsystemId { SubsystemId::new("effect") }

fn project_with(name: &str, edit: impl Fn(&mut Project)) -> Project {
    let mut p = create_test_project(name);
    edit(&mut p);
    p
}

fn registry_state(p: &Project, adapter: &EffectAdapter) -> SubsystemState {
    adapter.read(p).unwrap()
}

// -- 1. Canonical registry & ownership --

#[test]
fn test_canonical_registry_registers_effect_adapter_deterministically() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&effect_id()), "effect adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");

    // All owned paths claimed exactly once across the whole registry.
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let effect_paths: Vec<&str> = reg.adapters()[&effect_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(effect_paths, vec!["clip.applied_effects", "clip.effect_ids", "project.effects"]);
    assert_eq!(EFFECT_SCHEMA.len(), 3);
    // Fixture clips carry stack order: lumetri first, blur second.
    let adapter = EffectAdapter::new();
    let state = registry_state(&create_test_project("read_fx"), &adapter);
    let c = &state.payload["clips"][CLIP];
    assert_eq!(c["applied_effects"][0]["id"], "fx-color-grading");
    assert_eq!(c["applied_effects"][1]["id"], "fx-gaussian-blur");
    assert_eq!(c["effect_ids"], json!(["fx-color-grading", "fx-gaussian-blur"]));
}

// -- 2. Read & backward compatibility (pre-Phase-3 snapshots) --

#[test]
fn test_read_defaults_and_legacy_clip_without_effect_keys() {
    let p = create_test_project("read_defaults");
    let state = EffectAdapter::new().read(&p).unwrap();
    assert_eq!(state.payload["project_effects"], json!({}));

    // Legacy clip JSON without applied_effects/effect_ids loads and validates.
    let clip_json = json!({
        "id": "old-clip", "type": "video", "trackId": "track-video-v1",
        "display": { "from": 0.0, "to": 1000.0 }, "trim": { "from": 0.0, "to": 1000.0 }
    });
    let clip: Clip = serde_json::from_value(clip_json).unwrap();
    assert!(clip.applied_effects.is_empty());
    assert!(clip.effect_ids.is_empty());
    let mut p = create_empty("legacy_no_fx");
    p.clips.clear();
    p.clips.insert("old-clip".to_string(), clip);
    assert!(EffectAdapter::new().validate(&p).unwrap().is_empty());
}

fn create_empty(name: &str) -> Project {
    create_test_project(name)
}

// -- 3. Diff --

#[test]
fn test_diff_reports_instance_and_stack_changes() {
    let adapter = EffectAdapter::new();
    let p0 = create_test_project("diff_base");
    let p1 = project_with("diff_mod", |p| {
        p.clips.get_mut(CLIP).unwrap().applied_effects[0].params = json!({ "exposure": 0.8 });
    });
    let changes = adapter.diff(&adapter.read(&p0).unwrap(), &adapter.read(&p1).unwrap()).unwrap();
    assert!(changes.iter().any(|c| c.path.contains("clip.applied_effects.fx-color-grading.params")),
        "params change must be reported: {:?}", changes.iter().map(|c| &c.path).collect::<Vec<_>>());

    // Reordering the stack is reported as a stack-order change.
    let p2 = project_with("diff_reorder", |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.swap(0, 1);
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    let changes = adapter.diff(&adapter.read(&p0).unwrap(), &adapter.read(&p2).unwrap()).unwrap();
    assert!(changes.iter().any(|c| c.path == "clip.applied_effects" && c.kind == octavius_vcs::ChangeKind::Modified));
}

// -- 4. Validate & boundary behavior --

#[test]
fn test_validate_rejects_invalid_effect_state() {
    let adapter = EffectAdapter::new();
    let bad: [(&str, fn(&mut Project)); 3] = [
        ("EFFECT_KIND_EMPTY", |p: &mut Project| p.clips.get_mut(CLIP).unwrap().applied_effects[0].kind = String::new()),
        ("EFFECT_ID_EMPTY", |p| p.clips.get_mut(CLIP).unwrap().applied_effects[0].id = String::new()),
        ("EFFECT_PARAMS_NOT_OBJECT", |p| p.clips.get_mut(CLIP).unwrap().applied_effects[0].params = json!([1])),
    ];
    for (expected_code, edit) in bad {
        let p = project_with("validate_bad", edit);
        let violations = adapter.validate(&p).unwrap();
        assert!(violations.iter().any(|v| v.code == expected_code), "expected {} in {:?}", expected_code, violations.iter().map(|v| &v.code).collect::<Vec<_>>());
    }

    // Duplicate ids.
    let p = project_with("dup_id", |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        let dup = c.applied_effects[0].clone();
        c.applied_effects.push(dup);
    });
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "EFFECT_DUPLICATE_ID"));

    // Stale effect_ids mirror is a non-blocking Warning, NOT an Error.
    let p = project_with("stale_ids", |p| {
        p.clips.get_mut(CLIP).unwrap().effect_ids = vec!["totally-wrong".to_string()];
    });
    let violations = adapter.validate(&p).unwrap();
    let finding = violations.iter().find(|v| v.code == "EFFECT_IDS_OUT_OF_ORDER").expect("warning expected");
    assert_eq!(finding.severity, octavius_vcs::ViolationSeverity::Warning);
    assert!(VcsOperations::validate_publication_gate(&p).is_ok(), "Warning must not block publication");

    // Corrupt project-local definition.
    let p = project_with("bad_def", |p| { p.effects.insert("fx-preset-a".to_string(), json!("not-an-object")); });
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "EFFECT_DEFINITION_NOT_OBJECT"));
    assert!(VcsOperations::validate_publication_gate(&p).unwrap_err().to_string().contains("EFFECT_DEFINITION_NOT_OBJECT"));

    // "All good" case passes.
    let p = create_test_project("validate_ok");
    assert!(adapter.validate(&p).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

// -- 5. Publication gate rejects invalid candidates; rollback keeps active --

#[test]
fn test_candidate_rollback_on_gate_failure_preserves_active_project() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "effect_candidate_rollback").unwrap();
    let p = create_test_project("candidate_rollback");
    let active = p.clips[CLIP].applied_effects.clone();

    // Candidate state carries an invalid entry (kind emptied) -> write ok, gate Error -> discarded.
    let adapter = EffectAdapter::new();
    let mut state = registry_state(&p, &adapter);
    state.payload["clips"][CLIP]["applied_effects"][0]["kind"] = json!("");
    let res = engine.save_candidate_version(&p, &[(effect_id(), state)], Some("should fail".into()), None, None);
    assert!(res.is_err());
    assert_eq!(p.clips[CLIP].applied_effects, active, "active project must be untouched");
    let head = engine.repo.get_head_branch().unwrap();
    assert_eq!(head.head_commit_id, None, "no commit may be published for a rejected candidate");

    // Reversed caller order (effect before clip) is accepted after the write_order contract.
    let p = create_test_project("reversed_ok");
    let clip_state = octavius_vcs::ClipAdapter::new().read(&p).unwrap();
    let effect_state = adapter.read(&p).unwrap();
    let reg = create_core_subsystem_registry();
    let candidate = reg.write_candidate(
        &p,
        &[(effect_id(), effect_state), (SubsystemId::new("clip"), clip_state)],
    ).unwrap();
    assert_eq!(candidate.clips[CLIP].applied_effects, active);
}

// -- 6. plan_restore & write round-trip --

#[test]
fn test_plan_restore_and_write_patch_only_owned_fields() {
    let adapter = EffectAdapter::new();
    let target_project = project_with("restore_target", |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.retain(|e| e.id != "fx-gaussian-blur");
        c.effect_ids = vec!["fx-color-grading".to_string()];
        p.effects.insert("fx-preset-a".to_string(), json!({ "name": "Preset A" }));
    });
    let target_state = adapter.read(&target_project).unwrap();
    let current = create_test_project("restore_current");

    let plan = adapter.plan_restore(&current, &target_state).unwrap();
    let fields: Vec<String> = plan.mutations.iter().map(|m| match m {
        octavius_vcs::RestoreMutation::FieldChanged { field, .. } => field.clone(),
        octavius_vcs::RestoreMutation::EntityAdded { entity_type, .. } => format!("add:{entity_type}"),
        octavius_vcs::RestoreMutation::EntityRemoved { entity_type, .. } => format!("remove:{entity_type}"),
    }).collect();
    assert!(fields.contains(&"clip.applied_effects".to_string()));
    assert!(fields.contains(&"add:effect_definition".to_string()));

    // Write onto a candidate patches only owned subsystems.
    let mut candidate = current.clone();
    adapter.write(&mut candidate, &target_state).unwrap();
    let patched = &candidate.clips[CLIP];
    assert_eq!(patched.applied_effects.len(), 1);
    assert_eq!(patched.effect_ids, vec!["fx-color-grading".to_string()]);
    assert!(candidate.effects.contains_key("fx-preset-a"));
    // Non-owned clip properties untouched.
    assert_eq!(candidate.clips[CLIP].details["volume"], 100.0);
    assert_eq!(candidate.clips[CLIP].transform.opacity, 1.0);

    // Missing clip fails closed.
    let mut bad_state = adapter.read(&current).unwrap();
    bad_state.payload["clips"]["missing-clip"] = json!({ "applied_effects": [], "effect_ids": [] });
    assert!(adapter.write(&mut current.clone(), &bad_state).is_err());
    // Non-array applied_effects fails closed.
    let mut bad_state = adapter.read(&current).unwrap();
    bad_state.payload["clips"][CLIP]["applied_effects"] = json!(5);
    assert!(adapter.write(&mut current.clone(), &bad_state).is_err());
}
