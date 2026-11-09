//! Phase 3 - Item 3: `clip.transform` & core `clip.details` subsystem adapter.
//! Split by concern to keep modules under the line cap.

use octavius_core::fixtures::create_test_project;
use octavius_vcs::merge::{three_way_merge, MergeResult};
use octavius_vcs::{create_core_subsystem_registry, ClipTransformAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState};
use serde_json::json;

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
fn test_independent_transform_and_details_edits_merge_cleanly() {
    let base = create_test_project("merge_base");
    let mut ours = base.clone();
    {
        let c = ours.clips.get_mut(CLIP).unwrap();
        c.transform.x = 40.0;
        c.details = json!({ "volume": 30 });
    }
    let mut theirs = base.clone();
    {
        let c = theirs.clips.get_mut(CLIP).unwrap();
        c.transform.rotate = 15.0;
        let mut d = c.details.as_object().cloned().unwrap();
        d.insert("muted".into(), json!(true));
        c.details = serde_json::Value::Object(d);
    }

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let c = &merged_project.clips[CLIP];
            assert_eq!(c.transform.x, 40.0, "ours transform edit preserved");
            assert_eq!(c.transform.rotate, 15.0, "theirs transform edit preserved");
            assert_eq!(c.details["volume"], 30, "ours details edit preserved");
            assert_eq!(c.details["muted"], true, "theirs details edit preserved");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent edits must not conflict: {:?}", conflicts),
    }

    // Subsystem-level adapter merge: same expectation through the registry contract.
    let reg = create_core_subsystem_registry();
    let (b, o, t) = (registry_state(&base), registry_state(&ours), registry_state(&theirs));
    match reg.merge(&clip_id(), &b, &o, &t).unwrap() {
        octavius_vcs::MergeOutcome::Merged(state) => {
            assert_eq!(state.payload["clips"][CLIP]["transform"]["x"], 40.0);
            assert_eq!(state.payload["clips"][CLIP]["details"]["muted"], true);
        }
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => panic!("independent edits must not conflict: {:?}", conflicts),
    }
}

#[test]
fn test_flip_and_anchor_independent_edits_merge_cleanly() {
    let base = create_test_project("flip_anchor_base");
    let mut ours = base.clone();
    ours.clips.get_mut(CLIP).unwrap().transform.flip_x = true;
    ours.clips.get_mut(CLIP).unwrap().transform.anchor_x = 0.25;
    let mut theirs = base.clone();
    theirs.clips.get_mut(CLIP).unwrap().transform.flip_y = true;
    theirs.clips.get_mut(CLIP).unwrap().transform.rotate = 45.0;

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let t = &merged_project.clips[CLIP].transform;
            assert!(t.flip_x);
            assert!(t.flip_y);
            assert_eq!(t.anchor_x, 0.25);
            assert_eq!(t.anchor_y, 0.5);
            assert_eq!(t.rotate, 45.0);
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent flip/anchor edits must not conflict: {:?}", conflicts),
    }
}

#[test]
fn test_same_property_divergent_edit_conflicts() {
    let base = create_test_project("div_base");
    let ours = project_with("div_ours", |p| p.clips.get_mut(CLIP).unwrap().transform.rotate = 10.0);
    let theirs = project_with("div_theirs", |p| p.clips.get_mut(CLIP).unwrap().transform.rotate = 25.0);

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.transform.rotation"), "rotation divergence must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { merged_project } => panic!("expected conflict, got clean merge (rotation={})", merged_project.clips[CLIP].transform.rotate),
    }

    let reg = create_core_subsystem_registry();
    let (b, o, t) = (registry_state(&base), registry_state(&ours), registry_state(&theirs));
    match reg.merge(&clip_id(), &b, &o, &t).unwrap() {
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.transform.rotation"));
        }
        octavius_vcs::MergeOutcome::Merged(_) => panic!("expected adapter merge conflict"),
    }
}

#[test]
fn test_details_key_deleted_in_ours_vs_modified_in_theirs_conflicts() {
    // Base carries speed; ours deletes the key; theirs modifies it.
    let base = create_test_project("delmod_base");
    let mut base_details = base.clips[CLIP].details.as_object().cloned().unwrap_or_default();
    base_details.insert("speed".into(), json!(1.5));
    let mut b = base.clone();
    b.clips.get_mut(CLIP).unwrap().details = serde_json::Value::Object(base_details);

    let mut ours = b.clone();
    let mut o_details = ours.clips[CLIP].details.as_object().cloned().unwrap();
    o_details.remove("speed");
    ours.clips.get_mut(CLIP).unwrap().details = serde_json::Value::Object(o_details);

    let mut theirs = b.clone();
    let mut t_details = theirs.clips[CLIP].details.as_object().cloned().unwrap();
    t_details.insert("speed".into(), json!(0.5));
    theirs.clips.get_mut(CLIP).unwrap().details = serde_json::Value::Object(t_details);

    // Production domain path (combine_branches): ModifiedDeleted conflict.
    match three_way_merge(&b, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.details.speed"), "domain merge must conflict on speed delete-vs-modify: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { merged_project } => panic!("expected conflict, got speed={:?}", merged_project.clips[CLIP].details["speed"]),
    }

    // Subsystem adapter path: same outcome on hand-crafted payloads (the adapter's
    // normalized read cannot express "key deleted" because absent -> default).
    let reg = create_core_subsystem_registry();
    let b_state = SubsystemState::new(clip_id(), json!({ "clips": { CLIP: {
        "transform": { "x": 0.0, "y": 0.0, "scaleX": 1.0, "scaleY": 1.0, "rotate": 0.0, "opacity": 1.0, "flipX": false, "flipY": false, "anchorX": 0.5, "anchorY": 0.5 },
        "details": { "speed": 1.5, "volume": 100.0, "muted": false },
        "label": null, "link_group_id": null } } }), 2);
    let o_state = SubsystemState::new(clip_id(), json!({ "clips": { CLIP: {
        "transform": { "x": 0.0, "y": 0.0, "scaleX": 1.0, "scaleY": 1.0, "rotate": 0.0, "opacity": 1.0, "flipX": false, "flipY": false, "anchorX": 0.5, "anchorY": 0.5 },
        "details": { "volume": 100.0, "muted": false },
        "label": null, "link_group_id": null } } }), 2);
    let t_state = SubsystemState::new(clip_id(), json!({ "clips": { CLIP: {
        "transform": { "x": 0.0, "y": 0.0, "scaleX": 1.0, "scaleY": 1.0, "rotate": 0.0, "opacity": 1.0, "flipX": false, "flipY": false, "anchorX": 0.5, "anchorY": 0.5 },
        "details": { "speed": 0.5, "volume": 100.0, "muted": false },
        "label": null, "link_group_id": null } } }), 2);
    match reg.merge(&clip_id(), &b_state, &o_state, &t_state).unwrap() {
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.details.speed"));
        }
        octavius_vcs::MergeOutcome::Merged(_) => panic!("adapter merge must conflict on speed delete-vs-modify"),
    }
}

#[test]
fn test_label_and_link_group_id_field_merge() {
    let base = create_test_project("lbl_base");
    let mut ours = base.clone();
    ours.clips.get_mut(CLIP).unwrap().label = Some("Hero take".into());
    let mut theirs = base.clone();
    theirs.clips.get_mut(CLIP).unwrap().link_group_id = Some("group-42".into());

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let c = &merged_project.clips[CLIP];
            assert_eq!(c.label.as_deref(), Some("Hero take"));
            assert_eq!(c.link_group_id.as_deref(), Some("group-42"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent label/link merges must not conflict: {:?}", conflicts),
    }

    let mut ours2 = base.clone();
    ours2.clips.get_mut(CLIP).unwrap().label = Some("A".into());
    let mut theirs2 = base.clone();
    theirs2.clips.get_mut(CLIP).unwrap().label = Some("B".into());
    match three_way_merge(&base, &ours2, &theirs2) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.label"));
        }
        MergeResult::Clean { merged_project } => panic!("diverged label must conflict, got {:?}", merged_project.clips[CLIP].label),
    }
}

// ── 5. Validation & boundary behavior ───────────────────────────────────────

#[test]
fn test_validate_rejects_invalid_transform_and_details() {
    let adapter = ClipTransformAdapter::new();
    let bad: [(&str, fn(&mut octavius_core::model::Project)); 8] = [
        ("TRANSFORM_OPACITY_OUT_OF_RANGE", |p| p.clips.get_mut(CLIP).unwrap().transform.opacity = 1.5),
        ("TRANSFORM_DEGENERATE_SCALE", |p| p.clips.get_mut(CLIP).unwrap().transform.scale_x = 0.0),
        ("TRANSFORM_ANCHOR_OUT_OF_RANGE", |p| p.clips.get_mut(CLIP).unwrap().transform.anchor_y = 1.5),
        ("DETAILS_SPEED_INVALID", |p| p.clips.get_mut(CLIP).unwrap().details = json!({ "speed": 0.0 })),
        ("DETAILS_SPEED_OUT_OF_RANGE", |p| p.clips.get_mut(CLIP).unwrap().details = json!({ "speed": 500.0 })),
        ("DETAILS_VOLUME_OUT_OF_RANGE", |p| p.clips.get_mut(CLIP).unwrap().details = json!({ "volume": 250.0 })),
        ("DETAILS_MUTED_INVALID", |p| p.clips.get_mut(CLIP).unwrap().details = json!({ "muted": "yes" })),
        ("LINK_GROUP_ID_EMPTY", |p| p.clips.get_mut(CLIP).unwrap().link_group_id = Some(String::new())),
    ];
    for (expected_code, edit) in bad {
        let p = project_with("validate_bad", edit);
        let violations = adapter.validate(&p).unwrap();
        assert!(violations.iter().any(|v| v.code == expected_code), "expected {} in {:?}", expected_code, violations.iter().map(|v| &v.code).collect::<Vec<_>>());
    }

    // NaN in a *struct* transform field (cannot arrive over JSON, can from native code).
    let p = project_with("validate_nan", |p| p.clips.get_mut(CLIP).unwrap().transform.opacity = f64::NAN);
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSFORM_NON_FINITE" && v.severity == octavius_vcs::ViolationSeverity::Fatal));

    // Label length boundary
    let p = project_with("validate_label", |p| p.clips.get_mut(CLIP).unwrap().label = Some("x".repeat(600)));
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "LABEL_TOO_LONG"));

    // Missing details keys & missing label are *not* violations (backward compat).
    let p = project_with("validate_ok", |p| {
        p.clips.get_mut(CLIP).unwrap().details = json!({});
        p.clips.get_mut(CLIP).unwrap().label = None;
        p.clips.get_mut(CLIP).unwrap().link_group_id = None;
    });
    assert!(adapter.validate(&p).unwrap().is_empty());
}

// ── 6. Candidate-project rule & rollback ────────────────────────────────────

