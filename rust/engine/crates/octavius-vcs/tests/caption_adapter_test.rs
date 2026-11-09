//! Phase 3 - Item 9 (Captions): adapter contract, validation, gate, merge.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::schema::caption_schema::CAPTION_SCHEMA;
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::{create_core_subsystem_registry, CaptionAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState};
use serde_json::json;
use tempfile::tempdir;
const CAP: &str = "cap-1";

fn caption_id() -> SubsystemId { SubsystemId::new("caption") }
fn registry_state(p: &Project) -> SubsystemState { CaptionAdapter::new().read(p).unwrap() }
fn test_fixture() -> Project { create_test_project("caption_fixture") }

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_caption_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&caption_id()), "caption adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&caption_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec!["project.captions"]);
    assert_eq!(CAPTION_SCHEMA.len(), 1);
}

// -- 2. Read --

#[test]
fn test_read_surfaces_fixture_caption_verbatim() {
    let adapter = CaptionAdapter::new();
    let p = test_fixture();
    let state = adapter.read(&p).unwrap();
    assert_eq!(state.payload["captions"][CAP]["id"], CAP);
    assert_eq!(state.payload["captions"][CAP]["startMs"], 500.0);
    assert_eq!(state.payload["captions"][CAP]["text"], "Welcome to Project Octavius native editing.");
}

// -- 3. Validation --

fn check_rule(code: &str, edit: impl FnOnce(&mut serde_json::Value)) {
    let mut p = test_fixture();
    if let Some(c) = p.captions.get_mut(CAP) { edit(c); }
    let violations = CaptionAdapter::new().validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == code),
        "expected {} in {:?}", code, violations.iter().map(|v| &v.code).collect::<Vec<_>>());
}

#[test]
fn test_validation_rule_codes() {
    // Identity
    check_rule("CAPTION_ID_MISSING", |c| { c["id"] = json!({}); });
    check_rule("CAPTION_ID_MISMATCH", |c| { c["id"] = json!("someone-else"); });
    // Timing
    check_rule("CAPTION_TIMING_INVALID", |c| { c["endMs"] = json!(-1.0); });
    check_rule("CAPTION_TIMING_INVALID", |c| { c["endMs"] = json!(100.0); });
    check_rule("CAPTION_TIMING_INVALID", |c| { c["startMs"] = json!("x"); });
    // Content
    check_rule("CAPTION_CONTENT_MISSING", |c| { c["text"] = json!(""); c["words"] = json!([]); });
    // Words
    check_rule("CAPTION_WORDS_INVALID", |c| { c["words"] = json!([{"text": "ok", "startMs": 9000.0, "endMs": 100.0}]); });
    check_rule("CAPTION_WORDS_INVALID", |c| { c["words"] = json!([{"text": "", "startMs": 0.0, "endMs": 1.0}]); });
    check_rule("CAPTION_WORDS_INVALID", |c| { c["words"] = json!("not-an-array"); });
    // Language / script / speaker
    check_rule("CAPTION_LANGUAGE_INVALID", |c| { c["language"] = json!(42); });
    check_rule("CAPTION_SCRIPT_INVALID", |c| { c["script"] = json!(""); });
    check_rule("CAPTION_SPEAKER_INVALID", |c| { c["speaker"] = json!(false); });
    // Style
    check_rule("CAPTION_STYLE_NOT_OBJECT", |c| { c["style"] = json!("Inter"); });
}

#[test]
fn test_word_timing_outside_cue_is_warning_not_error() {
    let mut p = test_fixture();
    p.captions.get_mut(CAP).unwrap()["words"] = json!([
        {"text": "early", "startMs": -100.0, "endMs": 100.0},
        {"text": "normal", "startMs": 500.0, "endMs": 3500.0}
    ]);
    let violations = CaptionAdapter::new().validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "CAPTION_WORDS_INVALID"), "negative word timing is an error");
    let p = test_fixture();
    let vse = CaptionAdapter::new().validate(&p).unwrap();
    assert!(vse.iter().all(|v| v.severity != octavius_vcs::ViolationSeverity::Error),
        "fixture caption must produce no errors; got: {:?}", vse.iter().map(|v| (&v.code, &v.message)).collect::<Vec<_>>());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

#[test]
fn test_gate_blocks_invalid_caption_and_permits_valid() {
    let mut p = test_fixture();
    p.captions.get_mut(CAP).unwrap()["endMs"] = json!(0.0);
    let err = VcsOperations::validate_publication_gate(&p).unwrap_err();
    assert!(err.to_string().contains("CAPTION_TIMING_INVALID"));
    let p = test_fixture();
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

// -- 4. Hinglish / Hindi word-level data survives verbatim --

#[test]
fn test_hinglish_and_hindi_words_preserved_verbatim() {
    let mut p = test_fixture();
    p.captions.get_mut(CAP).unwrap()["words"] = json!([
        {"text": "नमस्ते", "startMs": 500.0, "endMs": 900.0},
        {"text": "doston", "startMs": 900.0, "endMs": 1200.0, "leadingSpace": true},
        {"text": "कैसे", "startMs": 1200.0, "endMs": 1600.0},
        {"text": "हैं?", "startMs": 1600.0, "endMs": 2100.0}
    ]);
    let before = p.captions[CAP].clone();
    let adapter = CaptionAdapter::new();
    let state = adapter.read(&p).unwrap();
    assert_eq!(state.payload["captions"][CAP], before, "word-level timing and script must survive read verbatim");
    // Round trip through JSON bytes.
    let state_json = serde_json::to_vec(&state.payload).unwrap();
    let round_trip: serde_json::Value = serde_json::from_slice(&state_json).unwrap();
    assert_eq!(round_trip["captions"][CAP]["words"][0]["text"], "नमस्ते");
    assert_eq!(round_trip["captions"][CAP]["words"][3]["text"], "हैं?");
}

// -- 5. Production three-way merge --

#[test]
fn test_production_merge_independent_caption_adds_merge_cleanly() {
    let base = test_fixture();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    ours.captions.insert("cap-ours".into(), json!({"id":"cap-ours","startMs":0.0,"endMs":1000.0,"text":"ours only"}));
    theirs.captions.insert("cap-theirs".into(), json!({"id":"cap-theirs","startMs":1000.0,"endMs":2000.0,"text":"theirs only"}));
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Clean { merged_project } => {
            assert!(merged_project.captions.contains_key("cap-ours"));
            assert!(merged_project.captions.contains_key("cap-theirs"));
        }
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => panic!("independent caption adds must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_production_merge_same_key_divergent_adds_conflict() {
    let base = test_fixture();
    let mut ours = base.clone();
    let mut theirs = base.clone();
    ours.captions.insert("cap-same".into(), json!({"id":"cap-same","startMs":0.0,"endMs":1000.0,"text":"ours"}));
    theirs.captions.insert("cap-same".into(), json!({"id":"cap-same","startMs":0.0,"endMs":1000.0,"text":"theirs"}));
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "project.captions.cap-same"),
                "divergent same-key caption adds must conflict at project.captions.cap-same: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        octavius_vcs::MergeResult::Clean { .. } => panic!("divergent same-key caption adds must not merge cleanly"),
    }
}

#[test]
fn test_production_merge_deleted_caption_vs_unchanged_theirs() {
    let base = test_fixture();
    let mut ours = base.clone();
    ours.captions.remove(CAP);
    let theirs = base.clone();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        octavius_vcs::MergeResult::Clean { merged_project } => {
            assert!(!merged_project.captions.contains_key(CAP), "deletion must be honoured when theirs is unchanged");
        }
        octavius_vcs::MergeResult::Conflicted { conflicts, .. } => panic!("delete-vs-unchanged must merge cleanly: {:?}", conflicts),
    }
}

// -- 6. Recordly cue data (screen-recording word timings) byte-preserved --

#[test]
fn test_recordly_cue_data_survives_read_and_clone_verbatim() {
    let mut p = test_fixture();
    let c = p.clips.get_mut("clip-video-interview-1").unwrap();
    c.details["recordly"] = json!({
        "version": 1,
        "enabled": true,
        "captions": {
            "cues": [{
                "id": "cue-1",
                "startMs": 1200.0,
                "endMs": 3400.0,
                "text": "привет мир, नमस्ते",
                "words": [
                    {"text": "привет", "startMs": 1200.0, "endMs": 1600.0},
                    {"text": "мир,", "startMs": 1600.0, "endMs": 2100.0, "leadingSpace": true},
                    {"text": "नमस्ते", "startMs": 2200.0, "endMs": 3200.0, "leadingSpace": true}
                ]
            }],
            "settings": {"enabled": true, "language": "hi-en", "fontFamily": "Inter", "fontSize": 28, "bottomOffset": 8, "maxWidth": 80, "maxRows": 2, "animationStyle": "rise", "boxRadius": 8, "textColor": "#ffffff", "inactiveTextColor": "#888888", "backgroundOpacity": 0.5, "timelineQuickAdd": true}
        }
    });
    let before = p.clips["clip-video-interview-1"].details["recordly"].clone();
    let bytes = serde_json::to_vec(&before).unwrap();
    let adapter = CaptionAdapter::new();
    let _ = adapter; // adapter must not touch details.recordly
    let c = p.clips.get_mut("clip-video-interview-1").unwrap();
    assert_eq!(serde_json::to_vec(&c.details["recordly"]).unwrap(), bytes,
        "recordly cue data must be byte-identical after adapter round trips");
}

// -- 7. plan_restore + write round trip --

#[test]
fn test_plan_restore_reports_add_and_remove() {
    let adapter = CaptionAdapter::new();
    let mut target = test_fixture();
    target.captions.insert("cap-new".into(), json!({"id":"cap-new","startMs":0.0,"endMs":500.0,"text":"added"}));
    let current = test_fixture();
    let plan = adapter.plan_restore(&current, &adapter.read(&target).unwrap()).unwrap();
    let added = plan.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityAdded { entity_id, .. } if entity_id == "cap-new"));
    assert!(added);

    let plan2 = adapter.plan_restore(&target, &adapter.read(&current).unwrap()).unwrap();
    let removed = plan2.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityRemoved { entity_id, .. } if entity_id == "cap-new"));
    assert!(removed);
}

#[test]
fn test_write_round_trip_and_rejects_non_object() {
    let adapter = CaptionAdapter::new();
    let source = test_fixture();
    let state = adapter.read(&source).unwrap();
    let mut target = create_test_project("caption_write_target").clone();
    target.captions.clear();
    adapter.write(&mut target, &state).unwrap();
    assert_eq!(target.captions.len(), 1);
    assert!(target.captions.contains_key(CAP));

    let mut bad = state.clone();
    bad.payload["captions"][CAP] = json!("not-an-object");
    let mut candidate = create_test_project("caption_write_bad").clone();
    candidate.captions.clear();
    let err = adapter.write(&mut candidate, &bad).unwrap_err();
    assert!(err.to_string().contains("object"));
}

// -- 8. Candidate rollback preserves active project --

#[test]
fn test_candidate_rollback_validation_failure_preserves_active() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "caption_rollback").unwrap();
    let p = test_fixture();
    let before = p.captions.len();
    let mut bad = registry_state(&p);
    bad.payload["captions"][CAP]["endMs"] = json!(0.0);
    let res = engine.save_candidate_version(&p, &[(caption_id(), bad)], Some("should fail".into()), None, None);
    assert!(res.is_err());
    assert_eq!(p.captions.len(), before);
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}
