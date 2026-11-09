//! Phase 3 - Item 7 (Transitions): adapter contract, validation, gate.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{Project, Transition, TransitionHandles, TransitionPlacement, TransitionAlignment, TransitionEasing};
use octavius_vcs::schema::transition_schema::TRANSITION_SCHEMA;
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::{create_core_subsystem_registry, TransitionAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState};
use serde_json::json;
use tempfile::tempdir;
const CLIP: &str = "clip-video-interview-1";

fn transition_id() -> SubsystemId { SubsystemId::new("transition") }

fn registry_state(p: &Project) -> SubsystemState {
    TransitionAdapter::new().read(p).unwrap()
}

fn test_fixture() -> Project {
    create_test_project("transition_fixture")
}

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_transition_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&transition_id()), "transition adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&transition_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec!["project.transitions", "clip.details.transition"]);
    assert_eq!(TRANSITION_SCHEMA.len(), 2);
}

// -- 2. Read & legacy compatibility --

#[test]
fn test_read_surfaces_fixture_transition_unchanged() {
    let adapter = TransitionAdapter::new();
    let p = test_fixture();
    let state = adapter.read(&p).unwrap();
    assert_eq!(state.payload["transitions"]["trans-cross-dissolve-1"]["id"], "trans-cross-dissolve-1");
    assert_eq!(state.payload["transitions"]["trans-cross-dissolve-1"]["durationMs"], 1000.0);
    assert_eq!(state.payload["transitions"]["trans-cross-dissolve-1"]["placement"], "BETWEEN");
}

// -- 3. Validation boundaries --

#[test]
fn test_validation_rules() {
    let adapter = TransitionAdapter::new();
    // Empty kind
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().kind = String::new();
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSITION_KIND_EMPTY"));

    // Invalid duration
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().duration_ms = 0.0;
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSITION_DURATION_INVALID"));

    // Negative handles
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().handles.left_available_ms = -1.0;
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSITION_HANDLES_NEGATIVE"));

    // Dangling outgoing reference
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().outgoing_clip_id = "missing".to_string();
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSITION_DANGLING_REF"));

    // Dangling incoming reference
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().incoming_clip_id = Some("missing".to_string());
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSITION_DANGLING_REF"));

    // Self-reference
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().incoming_clip_id = Some(CLIP.to_string());
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().outgoing_clip_id = CLIP.to_string();
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSITION_SELF_REF"));

    // BETWEEN with no incoming -> Error
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().incoming_clip_id = None;
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "TRANSITION_BETWEEN_NO_INCOMING"));

    // Fixture passes
    let p = test_fixture();
    assert!(adapter.validate(&p).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

// -- 4. Merge & co. --

#[test]
fn test_independent_transition_adds_merge_cleanly() {
    let base = test_fixture();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    ours.transitions.insert("tr-ours".to_string(), Transition {
        id: "tr-ours".to_string(), kind: "wipe".to_string(),
        outgoing_clip_id: CLIP.to_string(), incoming_clip_id: None,
        placement: TransitionPlacement::In, duration_ms: 250.0,
        alignment: TransitionAlignment::Start, easing: TransitionEasing::EaseInOut,
        params: Default::default(), reverse: false,
        handles: TransitionHandles { left_available_ms: 500.0, right_available_ms: 500.0, warning: false },
    });
    theirs.transitions.insert("tr-theirs".to_string(), Transition {
        id: "tr-theirs".to_string(), kind: "cross-dissolve".to_string(),
        outgoing_clip_id: CLIP.to_string(), incoming_clip_id: None,
        placement: TransitionPlacement::Out, duration_ms: 300.0,
        alignment: TransitionAlignment::End, easing: TransitionEasing::EaseOut,
        params: Default::default(), reverse: false,
        handles: TransitionHandles { left_available_ms: 500.0, right_available_ms: 500.0, warning: false },
    });

    let merged = octavius_vcs::merge::three_way_merge(&base, &ours, &theirs);
    match merged {
        octavius_vcs::MergeResult::Clean { merged_project } => {
            assert!(merged_project.transitions.contains_key("tr-ours"));
            assert!(merged_project.transitions.contains_key("tr-theirs"));
        }
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => panic!("independent transitions must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_same_key_divergent_transition_adds_conflict() {
    let base = test_fixture();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    let mk = |id: &str, dur: f64| Transition {
        id: id.to_string(), kind: "wipe".to_string(),
        outgoing_clip_id: CLIP.to_string(), incoming_clip_id: None,
        placement: TransitionPlacement::In, duration_ms: dur,
        alignment: TransitionAlignment::Start, easing: TransitionEasing::EaseInOut,
        params: Default::default(), reverse: false,
        handles: TransitionHandles { left_available_ms: 500.0, right_available_ms: 500.0, warning: false },
    };
    ours.transitions.insert("tr-same".to_string(), mk("tr-same", 250.0));
    theirs.transitions.insert("tr-same".to_string(), mk("tr-same", 750.0));

    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "project.transitions.tr-same"),
                "divergent same-key adds must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        octavius_vcs::MergeResult::Clean { .. } => panic!("divergent same-key adds must not merge cleanly"),
    }
}

// -- 5. Candidate rollback preserves active project --

#[test]
fn test_candidate_rollback_validation_failure_preserves_active() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "transition_rollback").unwrap();
    let p = test_fixture();
    let before = p.transitions.len();
    let mut bad = registry_state(&p);
    bad.payload["transitions"]["trans-cross-dissolve-1"]["durationMs"] = json!(0.0);
    let res = engine.save_candidate_version(&p, &[(transition_id(), bad)], Some("should fail".into()), None, None);
    assert!(res.is_err());
    assert_eq!(p.transitions.len(), before);
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

// -- 10. F-3: adapter-level legacy `details.transition` merge must match the
// production presence semantics (no silent ours-wins, deletes honored).

#[test]
fn test_legacy_merge_honors_one_sided_delete_and_delete_vs_modify() {
    let adapter = TransitionAdapter::new();
    let base_p = test_fixture();
    // Seed legacy residue on a clip in base.
    let mut base = base_p.clone();
    base.clips.get_mut(CLIP).unwrap().details["transition"] = json!({"id": "tr1"});
    // Ours deletes the residue (unset); theirs leaves it unchanged.
    let mut ours = base.clone();
    ours.clips.get_mut(CLIP).unwrap().details.as_object_mut().unwrap().remove("transition");
    let theirs = base.clone();
    let state_b = adapter.read(&base).unwrap();
    let state_o = adapter.read(&ours).unwrap();
    let state_t = adapter.read(&theirs).unwrap();
    let outcome = adapter.merge(&state_b, &state_o, &state_t).unwrap();
    let state = match outcome {
        octavius_vcs::MergeOutcome::Merged(s) => s,
        octavius_vcs::MergeOutcome::Conflicted { state, .. } => panic!("one-sided delete with unchanged theirs must merge cleanly"),
    };
    assert!(state.payload["legacy_clip_transitions"].get(CLIP).is_none(), "one-sided residue delete must be honored, got: {}", state.payload);

    // Ours deletes the residue; theirs MODIFIES it -> ModifiedDeleted, modifier kept.
    let mut theirs_mod = base.clone();
    theirs_mod.clips.get_mut(CLIP).unwrap().details["transition"] = json!({"id": "tr1", "kind": "wipe"});
    let state_tb = adapter.read(&theirs_mod).unwrap();
    let outcome2 = adapter.merge(&state_b, &state_o, &state_tb).unwrap();
    match outcome2 {
        octavius_vcs::MergeOutcome::Conflicted { conflicts, state } => {
            assert!(conflicts.iter().any(|c| c.kind == octavius_vcs::merge::conflict::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must raise ModifiedDeleted: {:?}", conflicts.iter().map(|c| c.kind).collect::<Vec<_>>());
            assert_eq!(state.payload["legacy_clip_transitions"][CLIP]["kind"], "wipe", "modifier's residue must be kept");
        }
        octavius_vcs::MergeOutcome::Merged(_) => panic!("delete-vs-modify must not merge cleanly"),
    }
}

// -- 11. F-5 note: the parse-failure arm in merge_transitions is a defensive
// fail-closed guard. It is unreachable from typed inputs (both maps hold
// serialized Transitions by construction) and conflicts are prose-checked in
// the production merge path; covered by code inspection, not a synthetic
// test that would only re-test serde_json.


#[test]
fn test_gate_blocks_invalid_transition() {
    let mut p = test_fixture();
    p.transitions.get_mut("trans-cross-dissolve-1").unwrap().duration_ms = 0.0;
    let err = VcsOperations::validate_publication_gate(&p).unwrap_err();
    assert!(err.to_string().contains("TRANSITION_DURATION_INVALID"));
}

// -- 7. plan_restore reports entity additions and removal --

#[test]
fn test_plan_restore_reports_adds_and_removals() {
    let adapter = TransitionAdapter::new();
    let target_project = test_fixture();
    let mut with_extra = target_project.clone();
    with_extra.transitions.insert("tr-extra".to_string(), Transition {
        id: "tr-extra".to_string(), kind: "wipe".to_string(),
        outgoing_clip_id: CLIP.to_string(), incoming_clip_id: None,
        placement: TransitionPlacement::In, duration_ms: 250.0,
        alignment: TransitionAlignment::Start, easing: TransitionEasing::EaseInOut,
        params: Default::default(), reverse: false,
        handles: TransitionHandles { left_available_ms: 500.0, right_available_ms: 500.0, warning: false },
    });
    let mut plan_current = adapter.plan_restore(&target_project, &adapter.read(&with_extra).unwrap()).unwrap();
    let plan = std::mem::take(&mut plan_current);
    let added = plan.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityAdded { entity_id, .. } if entity_id == "tr-extra"));
    assert!(added);

    let plan2 = adapter.plan_restore(&with_extra, &adapter.read(&target_project).unwrap()).unwrap();
    let removed = plan2.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityRemoved { entity_id, .. } if entity_id == "tr-extra"));
    assert!(removed);
}

// -- 8. Write round trip --

#[test]
fn test_write_round_trip() {
    let adapter = TransitionAdapter::new();
    let target_project = test_fixture();
    let state = adapter.read(&target_project).unwrap();
    let mut candidate = create_test_project("write_round_trip").clone();
    candidate.transitions.clear();
    adapter.write(&mut candidate, &state).unwrap();
    assert_eq!(candidate.transitions.len(), 1);
    assert!(candidate.transitions.contains_key("trans-cross-dissolve-1"));
}
