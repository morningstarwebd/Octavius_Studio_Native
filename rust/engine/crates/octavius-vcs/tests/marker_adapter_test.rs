//! Phase 3 - Item 13 (Markers): adapter contract, validation, gate, merge.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{MarkerColor, Project, SourceMarker, TimelineMarker};
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::schema::markers_schema::MARKER_SCHEMA;
use octavius_vcs::{
    create_core_subsystem_registry, MarkerAdapter, MergeResult, SubsystemAdapter, SubsystemId,
    ViolationSeverity,
};
use serde_json::json;
use tempfile::tempdir;

fn markers_id() -> SubsystemId { SubsystemId::new("markers") }
fn fixture() -> Project { create_test_project("marker_fixture") }

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_marker_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&markers_id()), "markers adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&markers_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec![
        "project.timeline_markers", "timeline_marker.label", "timeline_marker.time_ms", "timeline_marker.end_time_ms",
        "timeline_marker.color", "timeline_marker.type", "timeline_marker.clip_id", "timeline_marker.notes",
        "project.source_markers", "source_marker.asset_id", "source_marker.position_ms", "source_marker.end_ms",
        "source_marker.name", "source_marker.comment", "source_marker.color", "source_marker.created_at_ms",
    ]);
    assert_eq!(MARKER_SCHEMA.len(), 16);
}

#[test]
fn test_markers_owns_no_clip_or_scope_paths() {
    let owned: Vec<&str> = MarkerAdapter::new().schema().iter().map(|s| s.path).collect();
    // Owns no clip fields; does not claim `project.markers` (legacy dead map).
    for forbidden in ["clip.asset_id", "project.markers", "clip.details", "timeline_marker.id"] {
        assert!(!owned.contains(&forbidden), "MarkerAdapter must not own {}", forbidden);
    }
}

// -- 2. Read --

#[test]
fn test_read_surfaces_fixture_marker() {
    let adapter = MarkerAdapter::new();
    let p = fixture();
    assert_eq!(p.timeline_markers.len(), 1);
    let m = &p.timeline_markers[0];
    assert_eq!(m.id, "marker-intro");
    assert_eq!(m.label, "Intro start");
    let state = adapter.read(&p).unwrap();
    let arr = state.payload["timeline_markers"].as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], json!("marker-intro"));
}

// -- 3. Validation rules + gate --

#[test]
fn test_marker_validation_and_gate() {
    let adapter = MarkerAdapter::new();
    let base = fixture();
    assert!(adapter.validate(&base).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&base).is_ok());

    // DUPLICATE id
    let mut p = base.clone();
    let dup = p.timeline_markers[0].clone();
    p.timeline_markers.push(dup);
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "MARKER_ID_DUPLICATE" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // TIME_INVALID (negative)
    let mut p = base.clone();
    p.timeline_markers[0].time_ms = -1.0;
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MARKER_TIME_INVALID"));

    // TIME_INVALID (NaN)
    let mut p = base.clone();
    p.timeline_markers[0].time_ms = f64::NAN;
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MARKER_TIME_INVALID"));

    // end_time_ms < time_ms
    let mut p = base.clone();
    p.timeline_markers[0].end_time_ms = Some(100.0);
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MARKER_TIME_INVALID"));

    // CLIP_ID DANGLING
    let mut p = base.clone();
    p.timeline_markers[0].clip_id = Some("clip-does-not-exist".to_string());
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "MARKER_REFERENCE_DANGLING" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // A complete, valid edit passes the gate.
    let mut p = base.clone();
    p.timeline_markers[0].label = "Edited".into();
    p.timeline_markers[0].end_time_ms = Some(5000.0);
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

#[test]
fn test_source_marker_validation_and_gate() {
    let adapter = MarkerAdapter::new();
    let base = fixture();
    let asset_id = base
        .media_assets
        .first()
        .map(|a| a.id.clone())
        .expect("fixture must carry a media asset");
    let sm = |id: &str, asset: &str, pos: f64| SourceMarker {
        id: id.to_string(),
        asset_id: asset.to_string(),
        position_ms: pos,
        end_ms: None,
        name: None,
        comment: None,
        color: MarkerColor::Color2,
        created_at_ms: 1,
    };
    // Valid source marker passes the gate and round-trips through read.
    let mut p = base.clone();
    p.source_markers.push(sm("sm1", &asset_id, 100.0));
    assert!(adapter.validate(&p).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
    let state = adapter.read(&p).unwrap();
    assert_eq!(state.payload["source_markers"].as_array().unwrap().len(), 1);
    // Dangling asset -> Error + gate blocks.
    let mut p = base.clone();
    p.source_markers.push(sm("sm1", "asset-does-not-exist", 100.0));
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "SOURCE_MARKER_REFERENCE_DANGLING" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());
    // Duplicate id + negative position.
    let mut p = base.clone();
    p.source_markers.push(sm("sm1", &asset_id, 100.0));
    p.source_markers.push(sm("sm1", &asset_id, -1.0));
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "SOURCE_MARKER_ID_DUPLICATE"));
    assert!(v.iter().any(|v| v.code == "SOURCE_MARKER_TIME_INVALID"));
}

// -- 4. Merge semantics --

#[test]
fn test_merge_independent_marker_edits_merge_cleanly() {
    let base = fixture();
    let mut ours = base.clone();
    ours.timeline_markers[0].label = "Intro v2".into();
    let mut theirs = base.clone();
    theirs.timeline_markers[0].notes = Some("their note".into());
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.timeline_markers[0].label, "Intro v2");
            assert_eq!(merged_project.timeline_markers[0].notes.as_deref(), Some("their note"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent marker edits must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_merge_divergent_same_field_conflicts_typed() {
    let base = fixture();
    let mut ours = base.clone();
    ours.timeline_markers[0].label = "Ours".into();
    let mut theirs = base.clone();
    theirs.timeline_markers[0].label = "Theirs".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.path == "timeline_marker.label"),
                "divergent label edits must conflict at timeline_marker.label: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
            assert_eq!(partial_project.timeline_markers[0].label, "Ours", "ours kept in pending candidate");
        }
        MergeResult::Clean { .. } => panic!("divergent same-field edits must not merge cleanly"),
    }
}

#[test]
fn test_merge_marker_type_divergence_conflicts_at_timeline_marker_type() {
    let base = fixture();
    let mut ours = base.clone();
    ours.timeline_markers[0].marker_type = "cue-a".into();
    let mut theirs = base.clone();
    theirs.timeline_markers[0].marker_type = "cue-b".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "timeline_marker.type"),
                "marker type divergence must conflict at timeline_marker.type (not .marker_type): {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent marker type must not merge cleanly"),
    }
}

#[test]
fn test_merge_ordering_is_deterministic_and_total() {
    let base = create_test_project("marker_ordering");
    let mut ours = base.clone();
    // Two markers with identical time_ms on both sides to exercise the id tiebreak.
    ours.timeline_markers.clear();
    ours.timeline_markers.push(TimelineMarker { id: "m-b".into(), time_ms: 1000.0, end_time_ms: None, label: "B".into(), color: MarkerColor::Color1, marker_type: "comment".into(), clip_id: None, notes: None });
    ours.timeline_markers.push(TimelineMarker { id: "m-a".into(), time_ms: 1000.0, end_time_ms: None, label: "A".into(), color: MarkerColor::Color1, marker_type: "comment".into(), clip_id: None, notes: None });
    let theirs = ours.clone();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let ids: Vec<&str> = merged_project.timeline_markers.iter().map(|m| m.id.as_str()).collect();
            assert_eq!(ids, vec!["m-a", "m-b"], "markers must serialize sorted by (time_ms, id)");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("identical merges must be clean: {:?}", conflicts),
    }
}

#[test]
fn test_merge_delete_vs_modify_conflicts_fail_closed() {
    let base = fixture();
    let mut ours = base.clone();
    ours.timeline_markers.clear(); // ours deletes the marker
    let mut theirs = base.clone();
    theirs.timeline_markers[0].label = "Modified".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.entity_id == "marker-intro" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must raise ModifiedDeleted: {:?}", conflicts);
        }
        MergeResult::Clean { .. } => panic!("delete-vs-modify must not merge cleanly"),
    }
    // Mirror direction: ours modifies, theirs deletes — same rule.
    let mut ours = base.clone();
    ours.timeline_markers[0].label = "Ours".into();
    let mut theirs = base.clone();
    theirs.timeline_markers.clear();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.entity_id == "marker-intro" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "modify-vs-delete (reverse) must raise ModifiedDeleted: {:?}", conflicts);
        }
        MergeResult::Clean { .. } => panic!("modify-vs-delete must not merge cleanly"),
    }
}

// -- 5. plan_restore / candidate rollback --

#[test]
fn test_candidate_rollback_rejects_invalid_marker_and_preserves_state() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "marker_rollback").unwrap();
    let p = fixture();
    let state = MarkerAdapter::new().read(&p).unwrap();
    let mut bad = state.clone();
    // Out-of-range time_ms via candidate: publication must refuse, active project unchanged.
    bad.payload["timeline_markers"].as_array_mut().unwrap()[0]["timeMs"] = json!(-500.0);
    let res = engine.save_candidate_version(&p, &[(markers_id(), bad)], Some("must fail".into()), None, None);
    assert!(res.is_err());
    // Gate rejected before any publication: active project unchanged; HEAD unmoved.
    let sub = res.err().unwrap().to_string();
    assert!(sub.contains("MARKER_TIME_INVALID"), "expected MARKER_TIME_INVALID evidence, got: {}", sub);
    assert_eq!(p.timeline_markers[0].time_ms, 1000.0);
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

#[test]
fn test_plan_restore_reports_added_removed_changed() {
    let adapter = MarkerAdapter::new();
    let mut target = fixture();
    target.timeline_markers.remove(0);
    let current = fixture();
    let plan = adapter.plan_restore(&current, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityRemoved { entity_id, .. } if entity_id == "marker-intro")));
    let plan2 = adapter.plan_restore(&target, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan2.mutations.is_empty());
}
