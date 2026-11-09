//! Phase 3 - Item 4: Effect stack & project.effects merge semantics (domain + adapter paths).
//!
//! Proves: identity-keyed three-way merge, independent edits preserved,
//! same-property conflicts detected, stack ordering deterministic, project-local
//! definition map merged per key (not whole-map), effect_ids reconstructed —
//! no silent "ours" anywhere in this subsystem.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{AppliedEffect, Project};
use octavius_vcs::merge::{three_way_merge, three_way_merge_accumulate, MergeResult};
use octavius_vcs::{create_core_subsystem_registry, EffectAdapter, SubsystemAdapter};
use serde_json::json;

const CLIP: &str = "clip-video-interview-1";

fn fx(id: &str, kind: &str, params: serde_json::Value, enabled: bool) -> AppliedEffect {
    AppliedEffect { id: id.into(), kind: kind.into(), params, enabled }
}

fn edited(base: &Project, edit: impl Fn(&mut Project)) -> Project {
    let mut p = base.clone();
    edit(&mut p);
    p
}

fn merged_clip_stack(base: &Project, ours: &Project, theirs: &Project) -> Vec<AppliedEffect> {
    match three_way_merge(base, ours, theirs) {
        MergeResult::Clean { merged_project } => merged_project.clips[CLIP].applied_effects.clone(),
        MergeResult::Conflicted { conflicts, .. } => panic!("independent edits must not conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    }
}

// -- 1. Concurrent independent effect additions survive a combine --

#[test]
fn test_concurrent_independent_effect_adds_merge_cleanly() {
    let base = create_test_project("add_base");
    let ours = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().applied_effects.push(fx("fx-luminance", "luminance", json!({"threshold": 0.8}), true));
        let c = p.clips.get_mut(CLIP).unwrap();
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    let theirs = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().applied_effects.push(fx("fx-vignette", "vignette", json!({"amount": 0.4}), true));
        let c = p.clips.get_mut(CLIP).unwrap();
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });

    let stack = merged_clip_stack(&base, &ours, &theirs);
    let ids: Vec<&str> = stack.iter().map(|e| e.id.as_str()).collect();
    // Both concurrent additions preserved; base entries intact; effect_ids reconstructed.
    for want in ["fx-color-grading", "fx-gaussian-blur", "fx-luminance", "fx-vignette"] {
        assert!(ids.contains(&want), "merged stack missing {}", want);
    }
    let theirs_reconstructed = stack.iter().map(|e| e.id.as_str()).collect::<Vec<_>>();
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(
                merged_project.clips[CLIP].effect_ids,
                theirs_reconstructed.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                "effect_ids must be reconstructed from the merged stack"
            );
        }
        MergeResult::Conflicted { .. } => unreachable!(),
    }
}

// -- 2. Same-property divergence on one effect instance fails closed --

#[test]
fn test_same_property_divergent_param_edits_conflict() {
    let base = create_test_project("div_base");
    let ours = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().applied_effects[0].params = json!({"exposure": 1.0, "contrast": 1.1, "saturation": 1.05}));
    let theirs = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().applied_effects[0].params = json!({"exposure": 2.0}));

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.applied_effects.fx-color-grading.params.exposure"),
                "param divergence must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent param edit must not merge cleanly"),
    }
}

// -- 3. Independent params on the same instance merge cleanly --

#[test]
fn test_independent_param_edits_on_same_effect_merge_cleanly() {
    let base = create_test_project("indep_base");
    let ours = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().applied_effects[0].params = json!({"exposure": 1.0, "contrast": 1.1, "saturation": 1.05}));
    let theirs = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects[0].params = json!({"exposure": 0.35, "contrast": 1.1, "saturation": 1.05, "radius": 4.5});
    });

    let stack = merged_clip_stack(&base, &ours, &theirs);
    let lumetri = stage_named(&stack, "fx-color-grading");
    assert_eq!(lumetri.params["exposure"], 1.0, "ours edit preserved");
    assert_eq!(lumetri.params["radius"], 4.5, "theirs edit preserved");
}

fn stage_named<'a>(stack: &'a [AppliedEffect], id: &str) -> &'a AppliedEffect {
    stack.iter().find(|e| e.id == id).expect("effect present")
}

// -- 4. Delete vs modify of the same instance conflicts, modifier kept --

#[test]
fn test_delete_vs_modify_same_instance_conflicts_and_keeps_modifier() {
    let base = create_test_project("delmod_base");
    let ours = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.retain(|e| e.id != "fx-gaussian-blur");
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    let theirs = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().applied_effects[1].params = json!({"radius": 9.0}));

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.applied_effects" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must conflict: {:?}", conflicts.iter().map(|c| (&c.path, &c.kind)).collect::<Vec<_>>());
            // The modifier's instance must be retained in the partial project —
            // this is the property that was silently violated before the audit fix.
            let blur = partial_project.clips[CLIP].applied_effects.iter().find(|e| e.id == "fx-gaussian-blur");
            assert_eq!(blur.map(|e| e.params["radius"].clone()), Some(json!(9.0)),
                "modifier's effect instance must be retained, got stack: {:?}", partial_project.clips[CLIP].applied_effects.iter().map(|e| &e.id).collect::<Vec<_>>());
        }
        MergeResult::Clean { merged_project } => {
            let blur = merged_project.clips[CLIP].applied_effects.iter().find(|e| e.id == "fx-gaussian-blur");
            panic!("expected conflict, blur merge outcome: {:?}", blur.map(|e| &e.params));
        }
    }
}

#[test]
fn test_delete_vs_modify_opposite_orientation_conflicts_and_keeps_modifier() {
    // theirs deletes the instance; ours modifies it — the modifier (ours) must be retained.
    let base = create_test_project("delmod2_base");
    let ours = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().applied_effects[1].params = json!({"radius": 7.5}));
    let theirs = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.retain(|e| e.id != "fx-gaussian-blur");
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted));
            let blur = partial_project.clips[CLIP].applied_effects.iter().find(|e| e.id == "fx-gaussian-blur");
            assert_eq!(blur.map(|e| e.params["radius"].clone()), Some(json!(7.5)));
        }
        MergeResult::Clean { .. } => panic!("expected conflict"),
    }
}

#[test]
fn test_concurrent_same_id_adds_at_different_stack_positions_no_panic() {
    // Audited defect: both branches add the same effect id at different positions.
    // Base: [lumetri, blur]. Ours inserts fx-shared-add at index 1; theirs appends it.
    let base = create_test_project("shared_add_base");
    let ours = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.insert(1, fx("fx-shared-add", "luminance", json!({}), true));
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    let theirs = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().applied_effects.push(fx("fx-shared-add", "luminance", json!({}), true));
    });

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    // Must not panic; entry present exactly once.
    let stack = &result.merged.clips[CLIP].applied_effects;
    assert_eq!(stack.iter().filter(|e| e.id == "fx-shared-add").count(), 1);
    assert_eq!(stack.len(), 3);
}

// -- 5. Clean delete of an effect (other side untouched) merges cleanly --

#[test]
fn test_clean_delete_merges_cleanly() {
    let base = create_test_project("clean_delete_base");
    let ours = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.retain(|e| e.id != "fx-gaussian-blur");
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    let theirs = base.clone(); // untouched

    let stack = merged_clip_stack(&base, &ours, &theirs);
    assert!(stack.iter().all(|e| e.id != "fx-gaussian-blur"), "deleted effect stays deleted");
}

// -- 6. One-sided reorder keeps reordered side; both-reorder conflicts --

#[test]
fn test_stack_reorder_rules() {
    let base = create_test_project("reorder_base");
    // Give the shared base a third effect so divergent reorders are distinguishable.
    let base = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().applied_effects.push(fx("fx-lumetri-user", "lumetri-color", json!({}), true));
        let c = p.clips.get_mut(CLIP).unwrap();
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    // Base: [fx-color-grading, fx-gaussian-blur, fx-lumetri-user]

    // One-sided reorder (ours); theirs untouched -> ours honored cleanly.
    let ours = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.rotate_left(1); // [blur, lumetri-user, color-grading]
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    let stack = merged_clip_stack(&base, &ours, &base);
    assert_eq!(stack[0].id, "fx-gaussian-blur", "one-sided reorder is honored");

    // Both reorder incompatibly -> OrderConflict; every entry preserved.
    let ours = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        let order = ["fx-lumetri-user", "fx-color-grading", "fx-gaussian-blur"];
        c.applied_effects.sort_by(|a, b| order.iter().position(|i| i == &a.id).cmp(&order.iter().position(|i| i == &b.id)));
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });
    let theirs = edited(&base, |p| {
        let c = p.clips.get_mut(CLIP).unwrap();
        c.applied_effects.reverse(); // [user, blur, color]
        c.effect_ids = c.applied_effects.iter().map(|e| e.id.clone()).collect();
    });

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(result.conflicts.iter().any(|c| c.kind == octavius_vcs::merge::ConflictKind::OrderConflict),
        "incompatible dual reorders must raise OrderConflict; got {:?}", result.conflicts.iter().map(|c| &c.kind).collect::<Vec<_>>());
    assert_eq!(result.merged.clips[CLIP].applied_effects.len(), 3, "no entry may be lost");
}

// -- 7. Project-local definitions: per-key merge, concurrent adds both survive --

#[test]
fn test_project_effects_concurrent_adds_merge_cleanly() {
    let base = create_test_project("projfx_base");
    let ours = edited(&base, |p| { p.effects.insert("fx-preset-a".to_string(), json!({ "name": "Preset A" })); });
    let theirs = edited(&base, |p| { p.effects.insert("fx-preset-b".to_string(), json!({ "name": "Preset B" })); });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert!(merged_project.effects.contains_key("fx-preset-a"));
            assert!(merged_project.effects.contains_key("fx-preset-b"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("concurrent adds must not conflict: {:?}", conflicts),
    }
}

#[test]
fn test_project_effects_same_key_divergence_conflicts_and_none_lost() {
    let base = create_test_project("projfx_div_base");
    let ours = edited(&base, |p| { p.effects.insert("fx-preset-a".to_string(), json!({ "name": "Ours" })); });
    let theirs = edited(&base, |p| { p.effects.insert("fx-preset-a".to_string(), json!({ "name": "Theirs" })); });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "project.effects.fx-preset-a"));
        }
        MergeResult::Clean { .. } => panic!("identical key, divergent values must conflict"),
    }
}

// -- 8. Subsystem adapter path matches the domain path --

#[test]
fn test_adapter_merge_path_independently_merges_concurrent_adds() {
    let adapter = EffectAdapter::new();
    let base = create_test_project("adapter_base");
    let ours = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().applied_effects.push(fx("fx-luminance", "luminance", json!({"threshold": 0.8}), true));
    });
    let theirs = edited(&base, |p| {
        p.effects.insert("fx-preset-b".to_string(), json!({ "name": "B" }));
    });

    let reg = create_core_subsystem_registry();
    let (b, o, t) = (adapter.read(&base).unwrap(), adapter.read(&ours).unwrap(), adapter.read(&theirs).unwrap());
    match reg.merge(&octavius_vcs::SubsystemId::new(octavius_vcs::SubsystemId::EFFECT), &b, &o, &t).unwrap() {
        octavius_vcs::MergeOutcome::Merged(state) => {
            let ids: Vec<&str> = state.payload["clips"][CLIP]["applied_effects"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
            assert!(ids.contains(&"fx-luminance"));
            assert!(state.payload["project_effects"]["fx-preset-b"].is_object());
        }
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => panic!("independent edits must not conflict: {:?}", conflicts),
    }
    let _ = base;
}

// -- 9. Legacy passthrough: no effect state anywhere merges trivial --

#[test]
fn test_legacy_passthrough_no_effects_no_conflict() {
    let base = create_test_project("legacy");
    let ours = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().transform.opacity = 0.5);
    let theirs = edited(&base, |p| p.clips.get_mut(CLIP).unwrap().transform.rotate = 30.0);

    let stack = merged_clip_stack(&base, &ours, &theirs);
    assert_eq!(stack.len(), 2, "untouched effect stack survives surrounding edits");
}
