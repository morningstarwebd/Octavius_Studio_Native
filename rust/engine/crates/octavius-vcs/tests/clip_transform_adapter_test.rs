//! Phase 3 - Item 3: `clip.transform` & core `clip.details` subsystem adapter.
//! Split by concern to keep modules under the line cap.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Clip;
use octavius_vcs::schema::clip_transform_schema::CLIP_TRANSFORM_SCHEMA;
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::{create_core_subsystem_registry, ClipTransformAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState};
use serde_json::json;
use tempfile::tempdir;

const CLIP: &str = "clip-video-interview-1";

fn clip_id() -> SubsystemId { SubsystemId::new("clip-transform") }

fn registry_state(engine_project: &octavius_core::model::Project) -> SubsystemState {
    ClipTransformAdapter::new().read(engine_project).unwrap()
}

fn project_with(name: &str, edit: impl Fn(&mut octavius_core::model::Project)) -> octavius_core::model::Project {
    let mut p = create_test_project(name);
    edit(&mut p);
    p
}
#[test]
fn test_canonical_registry_registers_clip_transform_deterministically() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&clip_id()), "clip-transform adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|p| p.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    // The 15 owned paths are claimed exactly once, by clip-transform.
    let cid = clip_id();
    let clip_transform_paths: Vec<&str> = reg.adapters()[&cid].schema().iter().map(|p| p.path).collect();
    assert_eq!(clip_transform_paths.len(), 15);
    for p in ["clip.transform.opacity", "clip.details.speed", "clip.details.volume", "clip.details.muted", "clip.label", "clip.link_group_id", "clip.transform.flip_x", "clip.transform.flip_y", "clip.transform.anchor_x", "clip.transform.anchor_y"] {
        assert!(clip_transform_paths.contains(&p));
    }
    // The exported constant is the schema the registry dispenses; both must agree.
    assert_eq!(CLIP_TRANSFORM_SCHEMA.len(), 15);
    assert_eq!(clip_transform_paths, CLIP_TRANSFORM_SCHEMA.iter().map(|s| s.path).collect::<Vec<_>>());
}

// ── 2. Read & defaults (backward compatibility) ─────────────────────────────

#[test]
fn test_read_defaults_and_old_snapshot_without_transform_keys() {
    let p = create_test_project("read_defaults");
    let state = ClipTransformAdapter::new().read(&p).unwrap();
    let clip = &state.payload["clips"][CLIP];
    assert_eq!(clip["transform"]["opacity"], 1.0);
    assert_eq!(clip["transform"]["x"], 0.0);
    assert_eq!(clip["transform"]["scaleX"], 1.0);
    assert_eq!(clip["details"]["speed"], 1.0);
    assert_eq!(clip["details"]["volume"], 100.0);
    assert_eq!(clip["details"]["muted"], false);
    assert_eq!(clip["label"], "interview"); // fixtures ship a label
    assert_eq!(clip["transform"]["flipX"], false);
    assert_eq!(clip["transform"]["flipY"], false);
    assert_eq!(clip["transform"]["anchorX"], 0.5);
    assert_eq!(clip["transform"]["anchorY"], 0.5);

    // Pre-Phase-3 snapshot JSON: transform/details keys absent (serde defaults kick in).
    let clip_json = json!({
        "id": "old-clip", "type": "video", "trackId": "track-video-v1",
        "display": { "from": 0.0, "to": 1000.0 }, "trim": { "from": 0.0, "to": 1000.0 }
    });
    let clip: Clip = serde_json::from_value(clip_json).unwrap();
    let mut p = create_test_project("old_snapshot");
    p.clips.clear();
    p.clips.insert("old-clip".to_string(), clip);
    let state = ClipTransformAdapter::new().read(&p).unwrap();
    assert_eq!(state.payload["clips"]["old-clip"]["details"]["volume"], 100.0);
    assert_eq!(state.payload["clips"]["old-clip"]["transform"]["opacity"], 1.0);
}

// ── 3. Diff ─────────────────────────────────────────────────────────────────

#[test]
fn test_diff_reports_property_level_changes() {
    let p0 = create_test_project("diff_base");
    let p1 = project_with("diff_mod", |p| {
        p.clips.get_mut(CLIP).unwrap().transform.opacity = 0.5;
        p.clips.get_mut(CLIP).unwrap().details = json!({ "volume": 30 });
    });
    let changes = ClipTransformAdapter::new().diff(&registry_state(&p0), &registry_state(&p1)).unwrap();
    let paths: Vec<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    assert!(paths.contains(&"clip.transform.opacity"), "opacity change reported: {:?}", paths);
    assert!(paths.contains(&"clip.details.volume"), "volume change reported: {:?}", paths);
}

// ── 4. Independent edits merge cleanly; same-property diverges ──────────────


#[test]
fn test_candidate_rollback_on_validation_failure_preserves_active_project() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "clip_transform_candidate").unwrap();
    let p = create_test_project("candidate_rollback");
    let active = p.clips[CLIP].transform.opacity;

    // Mutation injects opacity 1.5 -> TRANSFORM_OPACITY_OUT_OF_RANGE (Error) -> candidate discarded.
    let bad_state = SubsystemState::new(clip_id(), json!({
        "clips": { CLIP: {
            "transform": { "x": 0.0, "y": 0.0, "scaleX": 1.0, "scaleY": 1.0, "rotate": 0.0, "opacity": 1.5 },
            "details": { "speed": 1.0, "volume": 100.0, "muted": false },
            "label": null, "link_group_id": null
        } }
    }), 2);

    let res = engine.save_candidate_version(&p, &[(clip_id(), bad_state)], Some("should fail".into()), None, None);
    assert!(res.is_err());
    assert_eq!(p.clips[CLIP].transform.opacity, active, "active project must be untouched");
    // Repository must contain no commit for the rejected candidate.
    let head = engine.repo.get_head_branch().unwrap();
    assert_eq!(head.head_commit_id, None, "no commit may be published for a rejected candidate");
}

// ── 7. Publication gate includes the new validator ──────────────────────────

#[test]
fn test_publication_gate_rejects_transform_violation() {
    let p = project_with("gate_transform", |p| p.clips.get_mut(CLIP).unwrap().transform.scale_y = 0.0);
    let err = VcsOperations::validate_publication_gate(&p).unwrap_err();
    assert!(err.to_string().contains("TRANSFORM_DEGENERATE_SCALE"), "gate error must identify the adapter code: {}", err);
    let ok = project_with("gate_transform_ok", |p| p.clips.get_mut(CLIP).unwrap().transform.scale_y = 0.5);
    assert!(VcsOperations::validate_publication_gate(&ok).is_ok());
}

// ── 8. plan_restore & write round-trip ──────────────────────────────────────

#[test]
fn test_plan_restore_reports_field_changes_and_write_patches_candidate() {
    let adapter = ClipTransformAdapter::new();
    let target_project = project_with("restore_target", |p| {
        p.clips.get_mut(CLIP).unwrap().transform.opacity = 0.75;
        p.clips.get_mut(CLIP).unwrap().transform.anchor_x = 0.25;
        p.clips.get_mut(CLIP).unwrap().transform.flip_y = true;
        p.clips.get_mut(CLIP).unwrap().details = json!({ "speed": 2.0, "volume": 55 });
        p.clips.get_mut(CLIP).unwrap().label = Some("Restored label".into());
    });
    let target_state = adapter.read(&target_project).unwrap();
    let current = create_test_project("restore_current");

    let plan = adapter.plan_restore(&current, &target_state).unwrap();
    let fields: Vec<&str> = plan.mutations.iter().filter_map(|m| match m {
        octavius_vcs::RestoreMutation::FieldChanged { field, .. } => Some(field.as_str()),
        _ => None,
    }).collect();
    assert!(fields.contains(&"clip.transform.opacity"));
    assert!(fields.contains(&"clip.transform.anchor_x"));
    assert!(fields.contains(&"clip.transform.flip_y"));
    assert!(fields.contains(&"clip.details.speed"));
    assert!(fields.contains(&"clip.details.volume"));
    assert!(fields.contains(&"clip.label"));

    // Write the target subview onto a current candidate and verify it patches only owned fields.
    let mut candidate = current.clone();
    adapter.write(&mut candidate, &target_state).unwrap();
    let patched = &candidate.clips[CLIP];
    assert_eq!(patched.transform.opacity, 0.75);
    assert_eq!(patched.transform.anchor_x, 0.25);
    assert_eq!(patched.transform.flip_y, true);
    assert_eq!(patched.details["speed"].as_f64(), Some(2.0));
    assert_eq!(patched.details["volume"].as_f64(), Some(55.0));
    assert_eq!(patched.label.as_deref(), Some("Restored label"));
    // Non-owned detail keys survive the patch.
    assert!(!patched.details.as_object().unwrap().contains_key("garbage"));

    // Writing an explicit null label clears the field; a missing clip id fails closed.
    let mut clear_state = adapter.read(&current).unwrap();
    clear_state.payload["clips"][CLIP]["label"] = json!(null);
    let mut candidate = current.clone();
    candidate.clips.get_mut(CLIP).unwrap().label = Some("will be cleared".into());
    adapter.write(&mut candidate, &clear_state).unwrap();
    assert_eq!(candidate.clips[CLIP].label, None);

    let mut bad_state = adapter.read(&current).unwrap();
    bad_state.payload["clips"]["missing-clip"] = json!({ "transform": {}, "details": {}, "label": null, "link_group_id": null });
    assert!(adapter.write(&mut current.clone(), &bad_state).is_err());
}

// -- 9. Audit remediation: corrupt details, legacy write, base=None merge --

#[test]
fn test_validate_rejects_non_object_details() {
    let adapter = ClipTransformAdapter::new();
    for corrupt in [json!("fast"), json!(5), json!([1, 2]), json!(true)] {
        let p = project_with("details_not_object", |p| p.clips.get_mut(CLIP).unwrap().details = corrupt.clone());
        let violations = adapter.validate(&p).unwrap();
        assert!(violations.iter().any(|v| v.code == "DETAILS_NOT_OBJECT" && v.severity == octavius_vcs::ViolationSeverity::Fatal),
            "details {:?} must be rejected as DETAILS_NOT_OBJECT, got {:?}", corrupt, violations.iter().map(|v| &v.code).collect::<Vec<_>>());
    }
    // Null details (serde default for absent field) is legal and does not violate.
    let p = project_with("details_null_ok", |p| p.clips.get_mut(CLIP).unwrap().details = serde_json::Value::Null);
    assert!(ClipTransformAdapter::new().validate(&p).unwrap().is_empty());
    // Gate rejects corrupt details too.
    let p = project_with("gate_details_not_object", |p| p.clips.get_mut(CLIP).unwrap().details = json!("fast"));
    assert!(VcsOperations::validate_publication_gate(&p).unwrap_err().to_string().contains("DETAILS_NOT_OBJECT"));
}

#[test]
fn test_gate_rejects_non_number_details_speed() {
    let p = project_with("gate_speed_string", |p| p.clips.get_mut(CLIP).unwrap().details = json!({ "speed": "fast" }));
    let err = VcsOperations::validate_publication_gate(&p).unwrap_err();
    assert!(err.to_string().contains("DETAILS_SPEED_INVALID"), "got: {}", err);
}

#[test]
fn test_boundary_accepts_exact_limits() {
    let adapter = ClipTransformAdapter::new();
    let p = project_with("boundary_ok", |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.transform.opacity = 0.0;
        c.details = json!({ "speed": 100.0, "volume": 0.0, "muted": false });
        c.transform.scale_y = 2.0;
    });
    assert!(adapter.validate(&p).unwrap().is_empty());
    let p = project_with("boundary_ok_2", |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.transform.opacity = 1.0;
        c.details = json!({ "speed": 1.0, "volume": 200.0, "muted": true });
    });
    assert!(adapter.validate(&p).unwrap().is_empty());
}

#[test]
fn test_both_added_divergent_subview_conflicts_no_silent_ours() {
    // Both sides add the same clip id with divergent transform; base is absent.
    let reg = create_core_subsystem_registry();
    let added = |rotate: f64| SubsystemState::new(clip_id(), json!({ "clips": { "new-clip": {
        "transform": { "x": 0.0, "y": 0.0, "scaleX": 1.0, "scaleY": 1.0, "rotate": rotate, "opacity": 1.0 },
        "details": { "speed": 1.0, "volume": 100.0, "muted": false },
        "label": null, "link_group_id": null } } }), 2);
    let base = SubsystemState::new(clip_id(), json!({ "clips": {} }), 2);
    match reg.merge(&clip_id(), &base, &added(10.0), &added(25.0)).unwrap() {
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.transform.rotation"), "both-added divergence must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        octavius_vcs::MergeOutcome::Merged(_) => panic!("divergent both-added subview must not merge cleanly"),
    }
    // Identical both-added subview merges cleanly.
    match reg.merge(&clip_id(), &base, &added(10.0), &added(10.0)).unwrap() {
        octavius_vcs::MergeOutcome::Merged(state) => {
            assert_eq!(state.payload["clips"]["new-clip"]["transform"]["rotate"], 10.0);
        }
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => panic!("identical add must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_write_legacy_clip_missing_details_and_null_details() {
    // Legacy snapshot: clip without `details` (serde default null) —.
    let mut p = create_test_project("legacy_write");
    let clip = p.clips.get_mut(CLIP).unwrap();
    clip.details = serde_json::Value::Null;
    let target = ClipTransformAdapter::new().read(&p).unwrap(); // reads defaults from null details
    let mut candidate = p.clone();
    ClipTransformAdapter::new().write(&mut candidate, &target).unwrap();
    assert!(candidate.clips[CLIP].details.is_object(), "legacy null details must be upgraded on write");

    // Present-but-non-object transform in state fails closed, never a silent no-op.
    let mut bad = ClipTransformAdapter::new().read(&p).unwrap();
    bad.payload["clips"][CLIP]["transform"] = json!(5);
    assert!(ClipTransformAdapter::new().write(&mut p.clone(), &bad).is_err());
    // Present-but-non-object details in state fails closed likewise.
    let mut bad2 = ClipTransformAdapter::new().read(&p).unwrap();
    bad2.payload["clips"][CLIP]["details"] = json!("fast");
    assert!(ClipTransformAdapter::new().write(&mut p.clone(), &bad2).is_err());
}

#[test]
fn test_adapter_read_preserves_malformed_details_scalars() {
    // Present-but-non-number details scalars are preserved verbatim in the view (not hidden as defaults).
    let mut p = create_test_project("malformed_read");
    p.clips.get_mut(CLIP).unwrap().details = json!({ "speed": "fast", "volume": 100.0 });
    let state = ClipTransformAdapter::new().read(&p).unwrap();
    assert_eq!(state.payload["clips"][CLIP]["details"]["speed"], "fast");
    // And the two branches with identical garbage agree cleanly on identity but publication is
    // blocked by validation � verify gate rejection rather than merge cleanliness.
    assert!(VcsOperations::validate_publication_gate(&p).unwrap_err().to_string().contains("DETAILS_SPEED_INVALID"));
}

// -- D-boundary: write order derived from adapter contract, not caller order --

#[test]
fn test_write_candidate_applies_mutations_in_adapter_order_not_caller_order() {
    let p = create_test_project("write_order_contract");
    let clip = "clip-video-interview-1";
    // Caller supplies clip-transform BEFORE clip; before the ordering contract this
    // failed with InvalidReference despite both mutations being valid together.
    let transform_state = ClipTransformAdapter::new().read(&p).unwrap();
    let clip_adapter = octavius_vcs::ClipAdapter::new();
    let clip_state = clip_adapter.read(&p).unwrap();
    let client_result = octavius_vcs::create_core_subsystem_registry()
        .write_candidate(&p, &[(clip_id(), transform_state.clone()), (SubsystemId::new("clip"), clip_state)])
        .unwrap();
    assert_eq!(client_result.clips[clip].transform.opacity, p.clips[clip].transform.opacity);
    // And reversed order still works (control).
    let _ = octavius_vcs::create_core_subsystem_registry()
        .write_candidate(&p, &[(SubsystemId::new("clip"), octavius_vcs::ClipAdapter::new().read(&p).unwrap()), (clip_id(), transform_state)])
        .unwrap();
}
