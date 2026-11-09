//! Phase 4: revert and cherry-pick — production-path coverage through VcsOperations.
//! Semantics under test: single-parent append-only delta commits on the active
//! branch; typed conflicts with established resolution workflow; ancestry guards;
//! staleness guards; first-parent multi-parent handling; fresh-process persistence.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::merge::{ConflictResolutionMap, ResolutionChoice};
use octavius_vcs::{CombineResult, DeltaResult, VcsEngine};
use serde_json::json;
use tempfile::tempdir;

fn open_engine(dir: &std::path::Path) -> VcsEngine {
    VcsEngine::open_or_init(dir, "delta_apply").unwrap()
}

fn clip_from(p: &Project, id: &str) -> f64 { p.clips[id].display.from }
#[test]
fn revert_undoes_last_change_as_new_single_parent_commit() {
    let dir = tempdir().unwrap();
    let base = create_test_project("revert_basic");
    let engine = open_engine(dir.path());
    let _v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().display.from = 1200.0;
    let v2 = engine.save_version(&p2, Some("nudge".into()), None, None).unwrap();
    let base_from = base.clips["clip-video-interview-1"].display.from;

    let result = engine.revert_commit(&v2.commit_id, None, None).unwrap();
    let revert = match result {
        DeltaResult::Reverted { commit_id, revert_of, project } => {
            assert_eq!(revert_of, v2.commit_id);
            (commit_id, project)
        }
        other => panic!("expected Reverted, got {:?}", other),
    };
    assert_eq!(clip_from(&revert.1, "clip-video-interview-1"), base_from, "revert restores the v1 clip position");

    let revert_commit = engine.repo.read_commit(&revert.0).unwrap();
    assert_eq!(revert_commit.parents, vec![v2.commit_id.clone()], "revert appends exactly one parent (current HEAD)");
    assert_eq!(revert_commit.sequence_number, 3);
    let msg = revert_commit.message.as_deref().unwrap_or("");
    assert!(msg.starts_with("Revert"), "message records the revert: {}", msg);
    assert_ne!(revert.0, v2.commit_id, "revert is a NEW commit, never a rewrite");
}

#[test]
fn revert_after_subsequent_commits_preserves_unrelated_work() {
    let dir = tempdir().unwrap();
    let base = create_test_project("revert_unrelated");
    let engine = open_engine(dir.path());
    let _v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().display.from = 1500.0;
    let v2 = engine.save_version(&p2, Some("edit A".into()), None, None).unwrap();
    let mut p3 = p2.clone();
    p3.clips.get_mut("clip-video-interview-1").unwrap().name = "KeepMe".into();
    let _v3 = engine.save_version(&p3, Some("edit B".into()), None, None).unwrap();
    let base_from = base.clips["clip-video-interview-1"].display.from;

    let result = engine.revert_commit(&v2.commit_id, None, None).unwrap();
    let project = match result { DeltaResult::Reverted { project, .. } => project, other => panic!("{:?}", other) };
    assert_eq!(clip_from(&project, "clip-video-interview-1"), base_from, "the reverted change is undone");
    assert_eq!(project.clips["clip-video-interview-1"].name, "KeepMe", "later unrelated edits survive the revert");
}

#[test]
fn revert_destructive_marker_change_restores_it() {
    let dir = tempdir().unwrap();
    let base = create_test_project("revert_marker");
    assert_eq!(base.timeline_markers.len(), 1, "fixture must carry a marker");
    let engine = open_engine(dir.path());
    let _v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.timeline_markers.clear();
    let v2 = engine.save_version(&p2, Some("drop marker".into()), None, None).unwrap();

    let result = engine.revert_commit(&v2.commit_id, None, None).unwrap();
    let project = match result { DeltaResult::Reverted { project, .. } => project, other => panic!("{:?}", other) };
    assert_eq!(project.timeline_markers.len(), 1, "marker must be restored by the revert");
    assert_eq!(project.timeline_markers[0].id, "marker-intro");
}

#[test]
fn conflicted_revert_publishes_nothing_and_preserves_state() {
    let dir = tempdir().unwrap();
    let base = create_test_project("revert_conflict");
    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let _v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "VTwo".into();
    let v2 = engine.save_version(&p2, Some("rename theirs".into()), None, None).unwrap();
    let mut p3 = p2.clone();
    p3.clips.get_mut("clip-video-interview-1").unwrap().name = "VThree".into();
    let _v3 = engine.save_version(&p3, Some("rename again".into()), None, None).unwrap();
    let head_before = engine.repo.get_head_branch().unwrap().head_commit_id.clone();

    let result = engine.revert_commit(&v2.commit_id, None, None).unwrap();
    match result {
        DeltaResult::Conflict { conflicts, .. } => {
            assert!(!conflicts.is_empty());
            assert!(conflicts.iter().any(|c| c.path.starts_with("clip.")));
        }
        other => panic!("conflicting revert must return Conflict, got {:?}", other),
    }
    let head_after = engine.repo.get_head_branch().unwrap().head_commit_id.clone();
    assert_eq!(head_before, head_after, "a conflicted revert must not move the branch head");
    drop(engine);

    // Fresh reopen: persisted bytes must equal the pre-revert HEAD.
    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.clips["clip-video-interview-1"].name, "VThree");
    assert_eq!(engine2.repo.get_head_branch().unwrap().head_commit_id, head_after);
    let _ = main;
}

#[test]
fn conflicted_cherry_pick_can_be_resolved_to_theirs_and_persists() {
    let dir = tempdir().unwrap();
    let mut base = create_test_project("cherry_caption");
    base.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"base","language":"en","script":"latin"}));
    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();

    let branch = engine.create_branch("theirs-branch", Some(v1.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"THEIRS","language":"en","script":"latin"}));
    let theirs_commit = engine.save_version(&theirs, Some("their caption".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.captions.insert("cap-1".into(), json!({"id":"cap-1","startMs":100.0,"endMs":2000.0,"text":"OURS","language":"en","script":"latin"}));
    engine.save_version(&ours, Some("our caption".into()), None, None).unwrap();

    let result = engine.cherry_pick(&theirs_commit.commit_id, None, None).unwrap();
    match result {
        DeltaResult::Conflict { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "project.captions.cap-1"),
                "expected caption conflict, got {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        other => panic!("conflicting cherry-pick must return Conflict, got {:?}", other),
    }

    let mut map = ConflictResolutionMap::default();
    let conflicts = match engine.cherry_pick(&theirs_commit.commit_id, None, None).unwrap() {
        DeltaResult::Conflict { conflicts, .. } => conflicts,
        _ => unreachable!(),
    };
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let result = engine.cherry_pick(&theirs_commit.commit_id, Some(&map), None).unwrap();
    match result {
        DeltaResult::CherryPicked { project, .. } => {
            assert_eq!(project.captions["cap-1"]["text"], json!("THEIRS"));
        }
        other => panic!("resolved cherry-pick must publish, got {:?}", other),
    }
    drop(engine);
    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.captions["cap-1"]["text"], json!("THEIRS"));
}

#[test]
fn cherry_pick_from_branch_applies_and_appends_single_parent_commit() {
    let dir = tempdir().unwrap();
    let base = create_test_project("cherry_ok");
    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();

    let branch = engine.create_branch("feature", Some(v1.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.clips.get_mut("clip-video-interview-1").unwrap().name = "PickedName".into();
    let theirs_commit = engine.save_version(&theirs, Some("rename".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let result = engine.cherry_pick(&theirs_commit.commit_id, None, None).unwrap();
    match result {
        DeltaResult::CherryPicked { commit_id, source_commit_id, project } => {
            assert_eq!(source_commit_id, theirs_commit.commit_id);
            assert_eq!(project.clips["clip-video-interview-1"].name, "PickedName");
            let commit = engine.repo.read_commit(&commit_id).unwrap();
            assert_eq!(commit.parents.len(), 1);
            assert_eq!(commit.sequence_number, 2);
        }
        other => panic!("expected CherryPicked, got {:?}", other),
    }
}

#[test]
fn cherry_pick_refuses_already_incorporated_source() {
    let dir = tempdir().unwrap();
    let base = create_test_project("cherry_guards");
    let engine = open_engine(dir.path());
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();

    // Already incorporated: pick HEAD itself (on this branch by definition).
    let err = engine.cherry_pick(&v1.commit_id, None, None).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);

    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "Pickable".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();
    // Now v2 is on the branch too — refused there as well.
    let err = engine.cherry_pick(&v2.commit_id, None, None).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
}

#[test]
fn multi_parent_merge_commit_cherry_picks_with_first_parent_base() {
    let dir = tempdir().unwrap();
    let base = create_test_project("cherry_merge");
    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();

    // Branch B: edit to real estate scene clip.
    let branch_b = engine.create_branch("b", Some(v1.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch_b.id).unwrap();
    let mut b_proj = base.clone();
    b_proj.clips.get_mut("clip-video-interview-1").unwrap().name = "FromBranchB".into();
    let b_commit = engine.save_version(&b_proj, Some("from b".into()), None, None).unwrap();

    // Back on Main: disjoint edit (other clip / marker).
    engine.switch_branch(&main).unwrap();
    let mut main_proj = base.clone();
    main_proj.timeline_markers.push(octavius_core::model::TimelineMarker {
        id: "marker-main-only".into(), time_ms: 5000.0, end_time_ms: None, label: "M".into(),
        color: octavius_core::model::MarkerColor::Color1, marker_type: "comment".into(), clip_id: None, notes: None,
    });
    engine.save_version(&main_proj, Some("from main".into()), None, None).unwrap();

    // Merge B into Main — multi-parent commit.
    let merge = engine.combine_branches(&b_commit.commit_id, None, None).unwrap();
    let merge_id = match merge {
        CombineResult::Success { commit_id, .. } => commit_id,
        other => panic!("expected clean merge, got {:?}", other),
    };

    // New branch from the merge's FIRST PARENT (pre-merge main).
    let pre_merge_head = engine.repo.read_commit(&merge_id).unwrap().parents[0].clone();
    let alt = engine.create_branch("alt", Some(pre_merge_head.clone()), None).unwrap();
    engine.switch_branch(&alt.id).unwrap();

    // Cherry-pick the multi-parent merge commit: applies both sides' delta.
    let result = engine.cherry_pick(&merge_id, None, None).unwrap();
    match result {
        DeltaResult::CherryPicked { commit_id, .. } => {
            let commit = engine.repo.read_commit(&commit_id).unwrap();
            assert_eq!(commit.parents, vec![pre_merge_head], "cherry-pick is append-only on the new line");
        }
        other => panic!("expected CherryPicked against first-parent base, got {:?}", other),
    }
    let final_project = engine.preview_version(&engine.repo.get_head_branch().unwrap().head_commit_id.unwrap()).unwrap();
    assert_eq!(final_project.clips["clip-video-interview-1"].name, "FromBranchB", "pick applies the branch-side delta");
    assert!(final_project.timeline_markers.iter().any(|m| m.id == "marker-main-only"), "pick applies the main-side delta");
}

#[test]
fn revert_and_cherry_pick_refuse_root_commit() {
    let dir = tempdir().unwrap();
    let base = create_test_project("root_refuse");
    let engine = open_engine(dir.path());
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();

    let err = engine.revert_commit(&v1.commit_id, None, None).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    let err = engine.cherry_pick(&v1.commit_id, None, None).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
}

#[test]
fn stale_expected_head_rejects_delta_application() {
    let dir = tempdir().unwrap();
    let base = create_test_project("stale_guard");
    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().display.from = 777.0;
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();

    let err = engine.revert_commit(&v1.commit_id, None, Some("not-the-current-head")).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock);
    let err = engine.cherry_pick(&v2.commit_id, None, Some("not-the-current-head")).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::WouldBlock);
    let _ = main;
}

#[test]
fn matching_expected_head_proceeds() {
    let dir = tempdir().unwrap();
    let base = create_test_project("stale_ok");
    let engine = open_engine(dir.path());
    let _v1 = engine.save_version(&base, Some("v1".into()), None, None).unwrap();
    let mut p2 = base.clone();
    p2.clips.get_mut("clip-video-interview-1").unwrap().name = "OKName".into();
    let v2 = engine.save_version(&p2, Some("v2".into()), None, None).unwrap();
    let head = engine.repo.get_head_branch().unwrap().head_commit_id.clone().unwrap();
    let result = engine.revert_commit(&v2.commit_id, None, Some(&head)).unwrap();
    match result {
        DeltaResult::Reverted { .. } => {}
        other => panic!("matching head must proceed, got {:?}", other),
    }
}