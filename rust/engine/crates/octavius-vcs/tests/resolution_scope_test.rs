//! Phase 3 remediation (audit F-1 / F-3): path-aware conflict resolution —
//! engine lifecycle coverage. In-memory arm-level and gate coverage lives in
//! `resolution_inner_test.rs`.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::merge::{ConflictResolutionMap, ResolutionChoice};
use octavius_vcs::VcsEngine;
use serde_json::json;
use tempfile::tempdir;

fn caption_fixture() -> Project {
    let mut p = create_test_project("resolution_caption_fixture");
    p.captions.insert(
        "cap-1".to_string(),
        json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"hello base","language":"en","script":"latin"}),
    );
    p.captions.insert(
        "cap-2".to_string(),
        json!({"id":"cap-2","startMs":3000.0,"endMs":5000.0,"text":"keep me","language":"en","script":"latin"}),
    );
    p
}

fn graded_fixture() -> Project {
    let mut p = create_test_project("resolution_grading_fixture");
    p.global_grading.enabled = true;
    p.global_grading.params = json!({
        "basicCorrection": { "exposure": 0.75, "contrast": 1.0 },
        "vignette": { "amount": 0.3 }
    });
    p
}

fn open_engine(dir: &std::path::Path) -> VcsEngine {
    VcsEngine::open_or_init(dir, "resolution_scope_gate").unwrap()
}

fn combine(engine: &VcsEngine, source: &str, resolutions: Option<&ConflictResolutionMap>) -> octavius_vcs::CombineResult {
    engine.combine_branches(source, resolutions, None).unwrap()
}

#[test]
fn failed_resolution_leaves_head_and_persisted_project_unchanged() {
    let dir = tempdir().unwrap();
    let base = create_test_project("resolution_refs_fixture");
    const CLIP: &str = "clip-video-interview-1";

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    // Branch edits keyframe track to 0.5.
    let branch = engine.create_branch("kf-theirs", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"][0]["value"] = json!(0.5);
    let theirs_commit = engine.save_version(&theirs, Some("their keyframe".into()), None, None).unwrap();

    // Main edits the same keyframe to 0.8.
    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.keyframes_by_clip.get_mut(CLIP).unwrap()["transform.opacity"]["keyframes"][0]["value"] = json!(0.8);
    engine.save_version(&ours, Some("main keyframe".into()), None, None).unwrap();
    let head_before = engine.repo.get_head_branch().unwrap().head_commit_id.clone();

    // Conflicts exist; the user resolves them to Theirs (keyframe_track
    // scope has no application arm) → combine must publish NOTHING and leave
    // the branch head and persisted state exactly where they were.
    let conflict_res = engine.combine_branches(&theirs_commit.commit_id, None, None).unwrap();
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("expected a keyframe_track conflict"),
    };
    assert!(conflicts.iter().any(|c| c.entity_type == "keyframe_track"),
        "expected keyframe_track conflicts, got: {:?}", conflicts.iter().map(|c| (&c.entity_type, &c.path)).collect::<Vec<_>>());

    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let err = engine.combine_branches(&theirs_commit.commit_id, Some(&map), None).unwrap_err();
    // Fail closed with specificity: unsupported scope; refs preserved unchanged
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    let msg = err.to_string();
    assert!(msg.contains("Resolution failed"), "expected specificity, got: {msg}");
    assert!(msg.contains("UnsupportedResolutionScope") || msg.contains("resolution arm"), "expected unsupported-scope detail, got: {msg}");
    let head_after = engine.repo.get_head_branch().unwrap().head_commit_id.clone();
    assert_eq!(head_before, head_after, "branch HEAD must not move when resolution fails");
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.keyframes_by_clip[CLIP]["transform.opacity"]["keyframes"][0]["value"], json!(0.8),
        "persisted state must remain the last good (main) save after a failed resolution");
}

#[test]
fn caption_divergent_edit_keep_theirs_applies_theirs_and_survives_reopen() {
    let dir = tempdir().unwrap();
    let base = caption_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    // Branch edit (theirs later when merged into main).
    let branch = engine.create_branch("caption-branch", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"hello THEIRS","language":"en","script":"latin"}));
    let theirs_commit = engine.save_version(&theirs, Some("their caption text".into()), None, None).unwrap();

    // Main line divergent edit.
    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"hello OURS","language":"en","script":"latin"}));
    engine.save_version(&ours, Some("main caption text".into()), None, None).unwrap();

    // Unresolved combine must conflict, publishing nothing.
    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("expected a caption conflict, combine unexpectedly clean"),
    };
    assert!(conflicts.iter().any(|c| c.path == "project.captions.cap-1"),
        "expected conflict at project.captions.cap-1, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());

    // Resolve everything to Theirs and publish.
    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => panic!("captcha+theirs resolution must not be silently ignored; conflicts: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    };
    assert_eq!(merged.captions["cap-1"]["text"], json!("hello THEIRS"), "KeepTheirs must apply theirs to the cue text");
    assert_eq!(merged.captions["cap-2"]["text"], json!("keep me"), "disjoint merged caption must remain untouched");
    drop(engine);

    // Fresh reopen from disk: persisted bytes must reflect KeepTheirs.
    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.captions["cap-1"]["text"], json!("hello THEIRS"), "persisted project must carry the chosen side after reopen");
    assert_eq!(reopened.captions["cap-2"]["text"], json!("keep me"));
}

#[test]
fn grading_nested_theirs_delete_ours_modifier_keep_theirs_removes_subkey() {
    // Base: exposure 0.75. Ours modifies it. Theirs deletes the whole nested key.
    let dir = tempdir().unwrap();
    let base = graded_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    let branch = engine.create_branch("grading-delete", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.global_grading.params["basicCorrection"].as_object_mut().unwrap().remove("contrast");
    let theirs_commit = engine.save_version(&theirs, Some("delete contrast".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.global_grading.params["basicCorrection"]["contrast"] = json!(1.4);
    engine.save_version(&ours, Some("modify contrast".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("delete-vs-modify nested params must conflict"),
    };
    assert!(conflicts.iter().any(|c| c.path == "project.global_grading.params.basicCorrection.contrast"),
        "expected ModifiedDeleted at nested path; got {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());

    // KeepTheirs (the deleter): sub-key must be removed entirely.
    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => panic!("keep-theirs-delete must publish; conflicts: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    };
    assert!(merged.global_grading.params["basicCorrection"].get("contrast").is_none(),
        "KeepTheirs (deletion side) must remove the sub-key entirely");
    assert_eq!(merged.global_grading.params["basicCorrection"]["exposure"], json!(0.75));
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert!(reopened.global_grading.params["basicCorrection"].get("contrast").is_none(), "deletion must persist after reopen");
}

#[test]
fn caption_divergent_edit_keep_ours_applies_ours_and_survives_reopen() {
    let dir = tempdir().unwrap();
    let base = caption_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    let branch = engine.create_branch("caption-theirs", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"THEIRS","language":"en","script":"latin"}));
    let theirs_commit = engine.save_version(&theirs, Some("their caption".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"OURS","language":"en","script":"latin"}));
    engine.save_version(&ours, Some("main caption".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("expected a caption conflict"),
    };
    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Ours); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { .. } => panic!("keep-ours resolution must publish"),
    };
    assert_eq!(merged.captions["cap-1"]["text"], json!("OURS"), "KeepOurs must apply ours");
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.captions["cap-1"]["text"], json!("OURS"), "persisted project must carry ours after reopen");
}

#[test]
fn caption_delete_vs_modify_keep_theirs_resurrects_and_reopen_matches() {
    let dir = tempdir().unwrap();
    let base = caption_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    // Theirs (branch) modifies the cue; ours (main) deletes it.
    let branch = engine.create_branch("caption-modify", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"modified THEIRS","language":"en","script":"latin"}));
    let theirs_commit = engine.save_version(&theirs, Some("modify cue".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.captions.remove("cap-1");
    engine.save_version(&ours, Some("delete cue".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("expected a delete-vs-modify conflict"),
    };
    assert!(conflicts.iter().any(|c| c.path == "project.captions.cap-1"));

    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => panic!("delete-vs-modify keep-theirs must publish; conflicts: {:?}", conflicts),
    };
    assert_eq!(merged.captions.get("cap-1").map(|c| c["text"].clone()), Some(json!("modified THEIRS")), "KeepTheirs resurrects their modified cue");
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.captions.get("cap-1").map(|c| c["text"].clone()), Some(json!("modified THEIRS")));
}

#[test]
fn grading_divergent_nested_params_keep_theirs_applies_their_subkey_and_reopen_matches() {
    let dir = tempdir().unwrap();
    let base = graded_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    // Theirs (branch): exposure divergence + disjoint vignette edit.
    let branch = engine.create_branch("grading-branch", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.global_grading.params["basicCorrection"]["exposure"] = json!(0.95);
    theirs.global_grading.params["vignette"]["amount"] = json!(0.55);
    let theirs_commit = engine.save_version(&theirs, Some("branch exposure".into()), None, None).unwrap();

    // Main (ours): exposure divergence only.
    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.global_grading.params["basicCorrection"]["exposure"] = json!(0.85);
    engine.save_version(&ours, Some("main exposure".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("divergent same-key grading edits must conflict"),
    };
    assert!(conflicts.iter().any(|c| c.path == "project.global_grading.params.basicCorrection.exposure"),
        "expected nested grading conflict path, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());

    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => panic!("keep-theirs on grading params must publish; conflicts: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    };
    assert_eq!(merged.global_grading.params["basicCorrection"]["exposure"], json!(0.95), "KeepTheirs applies the chosen side at the conflicted sub-key");
    assert_eq!(merged.global_grading.params["basicCorrection"]["contrast"], json!(1.0), "untouched nested key survives unchanged");
    assert_eq!(merged.global_grading.params["vignette"]["amount"], json!(0.55), "theirs' disjoint sub-key edit merges cleanly");
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.global_grading.params["basicCorrection"]["exposure"], json!(0.95));
    assert_eq!(reopened.global_grading.params["vignette"]["amount"], json!(0.55));
}

#[test]
fn grading_divergent_nested_params_keep_ours_applies_ours_and_reopen_matches() {
    let dir = tempdir().unwrap();
    let base = graded_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    let branch = engine.create_branch("grading-theirs", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.global_grading.params["basicCorrection"]["exposure"] = json!(0.95);
    theirs.global_grading.params["vignette"]["amount"] = json!(0.55);
    let theirs_commit = engine.save_version(&theirs, Some("branch exposure".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.global_grading.params["basicCorrection"]["exposure"] = json!(0.85);
    engine.save_version(&ours, Some("main exposure".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("divergent same-key grading edits must conflict"),
    };
    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Ours); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { .. } => panic!("keep-ours must publish"),
    };
    assert_eq!(merged.global_grading.params["basicCorrection"]["exposure"], json!(0.85), "KeepOurs applies ours");
    assert_eq!(merged.global_grading.params["vignette"]["amount"], json!(0.55), "theirs' clean-merging disjoint sub-key survives the KeepOurs resolution");
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.global_grading.params["basicCorrection"]["exposure"], json!(0.85));
    assert_eq!(reopened.global_grading.params["vignette"]["amount"], json!(0.55));
}

#[test]
fn multi_scalar_conflicts_on_same_entity_resolve_independently_by_path() {
    use octavius_core::model::{Sequence, TimeRange};

    let dir = tempdir().unwrap();
    let mut base = create_test_project("multi_scalar_fixture");
    // Ensure a valid second sequence exists so root_sequence_id edits satisfy relationship invariants.
    let seq_id_base = base.root_sequence_id.clone();
    let mut seq_b = base.sequences[&seq_id_base].clone();
    seq_b.id = "seq-alt-ours".to_string();
    seq_b.name = "Alt Ours".to_string();
    let mut seq_c = seq_b.clone();
    seq_c.id = "seq-alt-theirs".to_string();
    seq_c.name = "Alt Theirs".to_string();
    base.sequences.insert(seq_b.id.clone(), seq_b);
    base.sequences.insert(seq_c.id.clone(), seq_c);

    let clip_id = "clip-video-interview-1".to_string();
    assert!(base.clips.contains_key(&clip_id));

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    let branch = engine.create_branch("theirs", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.name = "Project Name Theirs".to_string();
    theirs.root_sequence_id = "seq-alt-theirs".to_string();
    theirs.sequences.get_mut(&seq_id_base).unwrap().name = "Seq Theirs".to_string();
    theirs.sequences.get_mut(&seq_id_base).unwrap().fps = 60.0;
    theirs.clips.get_mut(&clip_id).unwrap().name = "Clip Theirs".to_string();
    theirs.clips.get_mut(&clip_id).unwrap().label = Some("green".to_string());
    theirs.clips.get_mut(&clip_id).unwrap().transform.opacity = 0.25;
    theirs.clips.get_mut(&clip_id).unwrap().display = TimeRange { from: 250.0, to: 4250.0 };
    let theirs_commit = engine.save_version(&theirs, Some("theirs edits".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.name = "Project Name Ours".to_string();
    ours.root_sequence_id = "seq-alt-ours".to_string();
    ours.sequences.get_mut(&seq_id_base).unwrap().name = "Seq Ours".to_string();
    ours.sequences.get_mut(&seq_id_base).unwrap().fps = 30.0;
    ours.clips.get_mut(&clip_id).unwrap().name = "Clip Ours".to_string();
    ours.clips.get_mut(&clip_id).unwrap().label = Some("blue".to_string());
    ours.clips.get_mut(&clip_id).unwrap().transform.opacity = 0.90;
    ours.clips.get_mut(&clip_id).unwrap().display = TimeRange { from: 100.0, to: 3100.0 };
    engine.save_version(&ours, Some("ours edits".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("multi-scalar divergence must conflict"),
    };

    // Every emitted conflict must have a unique id/conflict_id (no multi-scalar collision on same entity).
    let mut seen_ids = std::collections::HashSet::new();
    for c in &conflicts {
        assert_eq!(c.id, c.conflict_id);
        assert!(seen_ids.insert(c.id.clone()), "duplicate conflict id detected: {}", c.id);
    }

    // Choose Ours for one field and Theirs for the sibling field on EACH of project, sequence, and clip
    // (and even split clip.display.from vs clip.display.to and transform.opacity vs label/name).
    let mut map = ConflictResolutionMap::default();
    for c in &conflicts {
        let choice = match c.path.as_str() {
            "project.name" | "sequence.name" | "clip.name" | "clip.label" | "clip.display.to" => ResolutionChoice::Ours,
            "project.root_sequence_id" | "sequence.fps" | "clip.display.from" | "clip.transform.opacity" => ResolutionChoice::Theirs,
            other => panic!("unexpected conflict path: {other}"),
        };
        map.choices.insert(c.id.clone(), choice);
    }

    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { .. } => panic!("all multi-scalar conflicts were resolved"),
    };

    assert_eq!(merged.name, "Project Name Ours");
    assert_eq!(merged.root_sequence_id, "seq-alt-theirs");
    assert_eq!(merged.sequences[&seq_id_base].name, "Seq Ours");
    assert_eq!(merged.sequences[&seq_id_base].fps, 60.0);
    assert_eq!(merged.clips[&clip_id].name, "Clip Ours");
    assert_eq!(merged.clips[&clip_id].label.as_deref(), Some("blue"));
    assert_eq!(merged.clips[&clip_id].transform.opacity, 0.25);
    assert_eq!(merged.clips[&clip_id].display, TimeRange { from: 250.0, to: 3100.0 });
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.name, "Project Name Ours");
    assert_eq!(reopened.root_sequence_id, "seq-alt-theirs");
    assert_eq!(reopened.sequences[&seq_id_base].name, "Seq Ours");
    assert_eq!(reopened.sequences[&seq_id_base].fps, 60.0);
    assert_eq!(reopened.clips[&clip_id].name, "Clip Ours");
    assert_eq!(reopened.clips[&clip_id].label.as_deref(), Some("blue"));
    assert_eq!(reopened.clips[&clip_id].transform.opacity, 0.25);
    assert_eq!(reopened.clips[&clip_id].display, TimeRange { from: 250.0, to: 3100.0 });
    let _unused: Option<Sequence> = None;
}

