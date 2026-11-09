//! Phase 3 - Item 5 (Keyframes): domain + adapter merge semantics for tracks/legacy maps.
//!
//! Proves: distinct property paths merge independently; whole-track divergent edits conflict;
//! delete-vs-modify keeps the modifier; legacy project.keyframes merges per key; keyframe_ids
//! verbatim preserved — no silent "ours" for owned content.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::merge::{three_way_merge, MergeResult};
use octavius_vcs::{create_core_subsystem_registry, KeyframeAdapter, SubsystemAdapter};
use serde_json::json;

const CLIP: &str = "clip-video-interview-1";

fn edited(base: &Project, edit: impl Fn(&mut Project)) -> Project {
    let mut p = base.clone();
    edit(&mut p);
    p
}

fn merged_stack(base: &Project, ours: &Project, theirs: &Project) -> Project {
    match three_way_merge(base, ours, theirs) {
        MergeResult::Clean { merged_project } => merged_project,
        MergeResult::Conflicted { conflicts, .. } => panic!("independent edits must not conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    }
}

// -- 1. Distinct property tracks merge independently --

#[test]
fn test_distinct_tracks_merge_independently() {
    let base = create_test_project("kf_distinct_base");
    let ours = edited(&base, |p| {
        p.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"]
            .as_array_mut().unwrap().push(json!({"time": 5000.0, "value": 0.2, "interpolation": "linear"}));
    });
    let theirs = edited(&base, |p| {
        p.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.scale"] = json!({
            "property": "transform.scale",
            "keyframes": [{"time": 10.0, "value": 1.5, "interpolation": "linear"}]
        });
    });

    let merged = merged_stack(&base, &ours, &theirs);
    let opacity = merged.keyframes_by_clip[CLIP]["transform.opacity"]["keyframes"].as_array().unwrap();
    assert_eq!(opacity.len(), 5, "ours' appended keyframe preserved");
    assert_eq!(merged.keyframes_by_clip[CLIP]["transform.scale"]["property"], "transform.scale", "theirs' new track preserved");
}

// -- 2. Same-track divergent edits conflict, no silent overwrite --

#[test]
fn test_same_track_divergent_edits_conflict() {
    let base = create_test_project("kf_same_base");
    let ours = edited(&base, |p| {
        p.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"][0]["value"] = json!(0.5);
    });
    let theirs = edited(&base, |p| {
        p.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"][0]["value"] = json!(0.8);
    });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path.starts_with("keyframes.")),
                "same-track divergence must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("same-track divergent edits must not merge cleanly"),
    }
}

// -- 3. Track deleted on one side vs modified on the other -> conflict, modifier kept --

#[test]
fn test_track_delete_vs_modify_conflicts_and_keeps_modifier() {
    let base = create_test_project("kf_delmod_base");
    let theirs = edited(&base, |p| {
        p.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"][0]["value"] = json!(0.75);
    });
    let ours = edited(&base, |p| {
        p.keyframes_by_clip.get_mut(CLIP).unwrap().as_object_mut().unwrap().remove("transform.opacity");
    });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must conflict: {:?}", conflicts.iter().map(|c| (&c.kind, &c.path)).collect::<Vec<_>>());
            assert!(partial_project.keyframes_by_clip[CLIP].get("transform.opacity").is_some(),
                "modifier's track must be retained");
        }
        MergeResult::Clean { merged_project } => {
            panic!("expected conflict, got opacity track {:?}", merged_project.keyframes_by_clip[CLIP].get("transform.opacity"))
        }
    }
}

// -- 4. Legacy project.keyframes merges per key; concurrent adds survive --

#[test]
fn test_legacy_project_keyframes_concurrent_adds_merge_cleanly() {
    let base = create_test_project("kf_legacy_base");
    let ours = edited(&base, |p| { p.keyframes.insert("legacy-ours".to_string(), json!({"clipId": "a", "property": "opacity"})); });
    let theirs = edited(&base, |p| { p.keyframes.insert("legacy-theirs".to_string(), json!({"clipId": "b", "property": "scale"})); });

    let merged = merged_stack(&base, &ours, &theirs);
    assert!(merged.keyframes.contains_key("legacy-ours"), "ours' legacy entry preserved");
    assert!(merged.keyframes.contains_key("legacy-theirs"), "theirs' legacy entry preserved");
}

#[test]
fn test_legacy_project_keyframes_same_key_divergence_conflicts() {
    let base = create_test_project("kf_legacy_div_base");
    let ours = edited(&base, |p| { p.keyframes.insert("legacy-x".to_string(), json!({"clipId": "a", "value": 1})); });
    let theirs = edited(&base, |p| { p.keyframes.insert("legacy-x".to_string(), json!({"clipId": "b", "value": 2})); });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "project.keyframes.legacy-x"),
                "same-key divergent legacy adds must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("identical key, divergent values must conflict"),
    }
}

// -- 5. keyframe_ids preserved verbatim (ours wins) at both layers --

#[test]
fn test_keyframe_ids_preserved_verbatim() {
    let base = create_test_project("kf_ids_base");
    let ours = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().keyframe_ids = vec!["ours-token".to_string()]);
    let theirs = base.clone();

    let merged = merged_stack(&base, &ours, &theirs);
    assert_eq!(merged.clips[CLIP].keyframe_ids, vec!["ours-token".to_string()], "verbatim preservation of ours");

    let adapter = KeyframeAdapter::new();
    let reg = create_core_subsystem_registry();
    let (b, o, t) = (adapter.read(&base).unwrap(), adapter.read(&ours).unwrap(), adapter.read(&theirs).unwrap());
    match reg.merge(&octavius_vcs::SubsystemId::new(octavius_vcs::SubsystemId::KEYFRAME), &b, &o, &t).unwrap() {
        octavius_vcs::MergeOutcome::Merged(state) => {
            assert_eq!(state.payload["clips"][CLIP]["keyframe_ids"], json!(["ours-token"]));
        }
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => panic!("ours-change-with-theirs-untouched must merge cleanly: {:?}", conflicts),
    }
}

// -- 6. Hand-crafted adapter merge path: identical adds merge, divergent conflict --

#[test]
fn test_adapter_level_track_add_semantics() {
    let adapter = KeyframeAdapter::new();
    let reg = create_core_subsystem_registry();
    let base = adapter.read(&create_test_project("kf_base")).unwrap();
    let mk = |opacity: serde_json::Value, new_track: Option<serde_json::Value>| {
        let mut s = base.clone();
        s.payload["keyframes_by_clip"][CLIP]["transform.opacity"]["keyframes"][0]["value"] = opacity;
        if let Some(nt) = new_track {
            s.payload["keyframes_by_clip"][CLIP]["transform.scale"] = nt;
        }
        s
    };
    // Identical same-property add on both sides -> clean.
    let ours = mk(json!(0.5), None);
    let theirs = mk(json!(0.5), None);
    match reg.merge(&octavius_vcs::SubsystemId::new(octavius_vcs::SubsystemId::KEYFRAME), &base, &ours, &theirs).unwrap() {
        octavius_vcs::MergeOutcome::Merged(_) => {}
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => panic!("identical edits must merge cleanly: {:?}", conflicts),
    }
    // Divergent same-property edits -> conflict.
    let ours = mk(json!(0.5), None);
    let theirs = mk(json!(0.8), None);
    match reg.merge(&octavius_vcs::SubsystemId::new(octavius_vcs::SubsystemId::KEYFRAME), &base, &ours, &theirs).unwrap() {
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path.contains("similar") || c.path.contains("transform.opacity")), "divergent same-track edits must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        octavius_vcs::MergeOutcome::Merged(_) => panic!("divergent same-track edits must not merge cleanly"),
    }
}

// -- 7. Untouched fixture merges trivially --

#[test]
fn test_legacy_passthrough_no_keyframe_changes_no_conflict() {
    let base = create_test_project("kf_passthrough");
    let ours = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().transform.opacity = 0.5);
    let theirs = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().transform.rotate = 30.0);

    let merged = merged_stack(&base, &ours, &theirs);
    let opacity = &merged.keyframes_by_clip[CLIP]["transform.opacity"];
    assert_eq!(opacity["keyframes"].as_array().unwrap().len(), 4, "untouched track survives surrounding edits");
}
