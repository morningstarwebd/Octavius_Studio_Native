//! Phase 3 - Item 8 (Audio): adapter contract, validation, gate, merge.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::schema::audio_schema::AUDIO_SCHEMA;
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::{create_core_subsystem_registry, AudioAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState};
use serde_json::json;
use tempfile::tempdir;

const CLIP: &str = "clip-video-interview-1";
const CLIP2: &str = "clip-video-broll-2";

fn audio_id() -> SubsystemId { SubsystemId::new("audio") }
fn registry_state(p: &Project) -> SubsystemState { AudioAdapter::new().read(p).unwrap() }
fn test_fixture() -> Project { create_test_project("audio_fixture") }

fn with_fade(p: &mut Project, clip_id: &str, key: &str, value: serde_json::Value) {
    p.clips.get_mut(clip_id).unwrap().details[key] = value;
}

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_audio_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&audio_id()), "audio adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&audio_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec!["clip.details.fadeInMs", "clip.details.fadeOutMs"]);
    assert_eq!(AUDIO_SCHEMA.len(), 2);
}

#[test]
fn test_audio_owns_no_volume_muted_or_transition_paths() {
    // AudioAdapter must NOT own ClipTransformAdapter paths (volume/muted) nor transition paths.
    let adapter = AudioAdapter::new();
    let owned: Vec<&str> = adapter.schema().iter().map(|s| s.path).collect();
    for shared in ["clip.details.volume", "clip.details.muted", "clip.details.transition", "project.transitions"] {
        assert!(!owned.contains(&shared), "AudioAdapter must not own {}", shared);
    }
}

// -- 2. Read --

#[test]
fn test_read_surfaces_fixture_fades_and_ignores_other_details() {
    let adapter = AudioAdapter::new();
    let mut p = test_fixture();
    with_fade(&mut p, CLIP, "fadeInMs", json!(250.0));
    with_fade(&mut p, CLIP, "fadeOutMs", json!(400.0));
    let state = adapter.read(&p).unwrap();
    assert_eq!(state.payload["clips"][CLIP]["fadeInMs"], 250.0);
    assert_eq!(state.payload["clips"][CLIP]["fadeOutMs"], 400.0);
    assert!(state.payload["clips"][CLIP].get("volume").is_none(), "volume must not leak into the audio owned view");
    // Fixture without fades reads empty.
    let p = test_fixture();
    assert!(adapter.read(&p).unwrap().payload["clips"].as_object().unwrap().is_empty());
}

// -- 3. Validation --

#[test]
fn test_validation_rules_gate_behavior() {
    let adapter = AudioAdapter::new();
    // Negative fade -> Error -> gate blocks
    let mut p = test_fixture();
    with_fade(&mut p, CLIP, "fadeInMs", json!(-1.0));
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|x| x.code == "AUDIO_FADE_IN_INVALID" && x.severity == octavius_vcs::ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // Non-number fade -> Error -> gate blocks
    let mut p = test_fixture();
    with_fade(&mut p, CLIP, "fadeOutMs", json!("soon"));
    assert!(adapter.validate(&p).unwrap().iter().any(|x| x.code == "AUDIO_FADE_OUT_INVALID"));

    // Absurdly long fade -> Warning only -> gate permits
    let mut p = test_fixture();
    with_fade(&mut p, CLIP, "fadeInMs", json!(1e18));
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|x| x.code == "AUDIO_FADE_IN_EXCEEDS_DURATION" && x.severity == octavius_vcs::ViolationSeverity::Warning));
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());

    // Overlapping curves -> Warning only -> gate permits
    let mut p = test_fixture();
    let dur = p.clips[CLIP].display.to - p.clips[CLIP].display.from;
    with_fade(&mut p, CLIP, "fadeInMs", json!(dur * 0.75));
    with_fade(&mut p, CLIP, "fadeOutMs", json!(dur * 0.75));
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|x| x.code == "AUDIO_FADES_OVERLAP" && x.severity == octavius_vcs::ViolationSeverity::Warning));
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());

    // Well formed fixture passes
    let p = test_fixture();
    assert!(adapter.validate(&p).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

// -- 4. Merge --

#[test]
fn test_production_merge_independent_fades_merge_cleanly() {
    let base = test_fixture();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    ours.clips.get_mut(CLIP).unwrap().details["fadeInMs"] = json!(250.0);
    theirs.clips.get_mut(CLIP).unwrap().details["fadeOutMs"] = json!(300.0);
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Clean { merged_project } => {
            let c = &merged_project.clips[CLIP];
            assert_eq!(c.details["fadeInMs"], 250.0);
            assert_eq!(c.details["fadeOutMs"], 300.0);
        }
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => panic!("independent fades must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_production_merge_same_key_divergent_fades_conflict() {
    let base = test_fixture();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    ours.clips.get_mut(CLIP).unwrap().details["fadeInMs"] = json!(250.0);
    theirs.clips.get_mut(CLIP).unwrap().details["fadeInMs"] = json!(750.0);
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.details.fadeInMs"),
                "divergent same-key fade edits must conflict at clip.details.fadeInMs: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        octavius_vcs::MergeResult::Clean { .. } => panic!("divergent same-key fade edits must not merge cleanly"),
    }
}

#[test]
fn test_adapter_merge_round_trip() {
    let base = registry_state(&test_fixture());
    let mut p_ours = test_fixture();
    with_fade(&mut p_ours, CLIP, "fadeInMs", json!(120.0));
    let ours = registry_state(&p_ours);
    let merged = AudioAdapter::new().merge(&base, &ours, &base).unwrap();
    match merged {
        octavius_vcs::MergeOutcome::Merged(state) => {
            assert_eq!(state.payload["clips"][CLIP]["fadeInMs"], 120.0);
        }
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => panic!("one-sided fade edit must merge cleanly: {:?}", conflicts),
    }
}

// -- 5. Candidate rollback preserves active project --

#[test]
fn test_candidate_rollback_validation_failure_preserves_active() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "audio_rollback").unwrap();
    let p = test_fixture();
    let before = p.clips.len();
    let mut bad = registry_state(&p);
    // Corrupt a fade so adapter validation rejects the candidate.
    bad.payload["clips"][CLIP] = json!({"fadeInMs": -1.0});
    let res = engine.save_candidate_version(&p, &[(audio_id(), bad)], Some("should fail".into()), None, None);
    assert!(res.is_err());
    assert_eq!(p.clips.len(), before);
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

// -- 6. plan_restore --

#[test]
fn test_plan_restore_reports_fade_changes() {
    let adapter = AudioAdapter::new();
    let mut target = test_fixture();
    with_fade(&mut target, CLIP, "fadeInMs", json!(100.0));
    with_fade(&mut target, CLIP2, "fadeOutMs", json!(200.0));
    let current = test_fixture();
    let mut plan = adapter.plan_restore(&current, &adapter.read(&target).unwrap()).unwrap();
    let fields: Vec<&str> = plan.mutations.iter().filter_map(|m| match m {
        octavius_vcs::RestoreMutation::FieldChanged { entity_id, .. } => Some(entity_id.as_str()),
        _ => None,
    }).collect();
    assert!(fields.contains(&CLIP));
    assert!(fields.contains(&CLIP2));
    assert!(!plan.mutations.is_empty());
    // No-op plan when current == target
    let _ = std::mem::take(&mut plan);
    let plan2 = adapter.plan_restore(&target, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan2.mutations.is_empty());
}

// -- 7. Write round trip --

#[test]
fn test_write_round_trip_and_missing_clip_fails_closed() {
    let adapter = AudioAdapter::new();
    let mut source = test_fixture();
    with_fade(&mut source, CLIP, "fadeInMs", json!(125.0));
    let state = registry_state(&source);
    // Round trip onto a clip that exists in the target.
    let mut target = create_test_project("audio_write_target");
    target.clips.get_mut(CLIP).unwrap().details = json!({});
    adapter.write(&mut target, &state).unwrap();
    assert_eq!(target.clips[CLIP].details["fadeInMs"], 125.0);
    // Fail closed when the referenced clip is absent.
    let mut empty = create_test_project("audio_write_empty");
    empty.clips.clear();
    let err = adapter.write(&mut empty, &state).unwrap_err();
    assert!(err.to_string().contains("missing"));
}
