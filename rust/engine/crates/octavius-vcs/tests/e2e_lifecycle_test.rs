//! Phase 2 Task 5.3: End-to-End Lifecycle Validation (§B, §15.2, §20.2).
//!
//! Executes the complete 9-step lifecycle scenario:
//! Create -> Save -> Commit -> Branch -> Independent Edits -> Merge -> Restore -> Restart -> Verify.

use octavius_core::model::{
    create_empty_project, Background, CanvasSize, Clip, ClipType, Project, Sequence,
    SequenceTimebase, TimeRange, Track, TrackGroup, TrackType, Transform,
};
use octavius_vcs::adapter::*;
use octavius_vcs::maintenance::VcsMaintenance;
use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::{CombineResult, VcsEngine};
use serde_json::json;
use std::process::Command;
use tempfile::tempdir;

fn build_lifecycle_project(proj_id: &str) -> Project {
    let mut p = create_empty_project("Feature Film Cut");
    p.id = proj_id.to_string();
    p.version = 2;
    p.root_sequence_id = "seq-main".to_string();
    p.background = Background { bg_type: "color".to_string(), value: "#050505".to_string() };
    p.view_timeline = true;
    p.tracks.clear();
    p.clips.clear();
    p.sequences.clear();

    p.sequences.insert("seq-main".to_string(), Sequence {
        id: "seq-main".to_string(),
        name: "Main Timeline".to_string(),
        duration: 12000.0,
        fps: 23.976,
        canvas: CanvasSize { width: 1920, height: 1080 },
        track_ids: vec!["trk-v1".to_string(), "trk-v2".to_string(), "trk-a1".to_string()],
        background: Default::default(),
        timebase: Some(SequenceTimebase { num: 24000, den: 1001 }),
    });

    let trk_v1 = Track {
        id: "trk-v1".to_string(), track_type: TrackType::Video, group: TrackGroup::Video,
        name: "V1".to_string(), order: 0, locked: false, muted: false, hidden: false,
        clip_ids: vec!["clip-v1-hero".to_string()], paired_track_id: None,
    };
    let trk_v2 = Track {
        id: "trk-v2".to_string(), track_type: TrackType::Video, group: TrackGroup::Video,
        name: "V2".to_string(), order: 1, locked: false, muted: false, hidden: false,
        clip_ids: vec!["clip-v2-broll".to_string()], paired_track_id: None,
    };
    let trk_a1 = Track {
        id: "trk-a1".to_string(), track_type: TrackType::Audio, group: TrackGroup::Audio,
        name: "A1".to_string(), order: 2, locked: false, muted: false, hidden: false,
        clip_ids: vec!["clip-a1-voice".to_string()], paired_track_id: None,
    };
    p.tracks.insert("trk-v1".to_string(), trk_v1);
    p.tracks.insert("trk-v2".to_string(), trk_v2);
    p.tracks.insert("trk-a1".to_string(), trk_a1);

    let mk_clip = |id: &str, name: &str, trk: &str, asset: &str, from: f64, to: f64, ty: ClipType| Clip {
        id: id.to_string(), name: name.to_string(), track_id: trk.to_string(),
        asset_id: Some(asset.to_string()), clip_type: ty,
        display: TimeRange { from, to }, trim: TimeRange { from: 0.0, to: to - from },
        transform: Transform::default(), details: json!({}), applied_effects: Vec::new(),
        effect_ids: Vec::new(), keyframe_ids: Vec::new(), metadata: None, link_group_id: None,
        is_rotoscope_subject: false, rotoscope_source_track_id: None, rotoscope_matte_set_id: None,
        rotoscope_matte_version: None, rotoscope_matte_quality: None, label: None,
        is_merged: false, merged_clip_data: None, source_fps: None, source_duration: None,
        insertion_in: None, insertion_out: None,
    };
    p.clips.insert("clip-v1-hero".to_string(), mk_clip("clip-v1-hero", "Hero Master", "trk-v1", "asset-v1.mp4", 0.0, 5000.0, ClipType::Video));
    p.clips.insert("clip-v2-broll".to_string(), mk_clip("clip-v2-broll", "B-Roll Cut", "trk-v2", "asset-v2.mp4", 1000.0, 4000.0, ClipType::Video));
    p.clips.insert("clip-a1-voice".to_string(), mk_clip("clip-a1-voice", "Voiceover Track", "trk-a1", "asset-a1.wav", 0.0, 5000.0, ClipType::Audio));
    p
}

#[test]
fn lifecycle_restart_worker() {
    let Ok(action) = std::env::var("OCTAVIUS_LIFECYCLE_ACTION") else { return; };
    if action == "reopen_and_verify" {
        let repo_dir = std::env::var("OCTAVIUS_LIFECYCLE_REPO").unwrap();
        let proj_id = std::env::var("OCTAVIUS_LIFECYCLE_PROJ_ID").unwrap();
        let expected_commit = std::env::var("OCTAVIUS_LIFECYCLE_COMMIT").unwrap();

        let engine = VcsEngine::open_or_init(std::path::Path::new(&repo_dir), &proj_id)
            .expect("Fresh process repo open failed");
        let active_proj = engine.load_active_project().expect("Fresh project hydration failed");

        assert_eq!(active_proj.id, proj_id);
        assert_eq!(active_proj.name, "Feature Film Cut");
        assert_eq!(active_proj.tracks["trk-v1"].name, "V1");
        assert_eq!(active_proj.tracks["trk-v1"].clip_ids, vec!["clip-v1-hero"]);
        assert_eq!(active_proj.clips["clip-v1-hero"].track_id, "trk-v1");
        assert_eq!(active_proj.clips.len(), 3);
        assert!(!active_proj.clips.contains_key("clip-v2-drone"));

        let tb = active_proj.sequences["seq-main"].timebase.as_ref().unwrap();
        assert_eq!(tb.num, 24000);
        assert_eq!(tb.den, 1001);

        let head = engine.repo.get_head_branch().unwrap();
        assert_eq!(head.head_commit_id.as_deref(), Some(expected_commit.as_str()));
        let integ = VcsMaintenance::verify_integrity(&engine.repo).unwrap();
        assert!(integ.is_healthy);
        std::process::exit(0);
    }
}

#[test]
fn test_nine_step_lifecycle_validation() {
    let temp_dir = tempdir().unwrap();
    let proj_dir = temp_dir.path();
    let proj_id = "proj-e2e-lifecycle";

    // STEP 1: CREATE
    let engine = VcsEngine::open_or_init(proj_dir, proj_id).unwrap();
    let p_initial = build_lifecycle_project(proj_id);
    let reg = create_core_subsystem_registry();
    assert!(reg.validate_all(&p_initial).unwrap().is_empty());

    // STEP 2: SAVE
    let s1 = engine.save_version(&p_initial, Some("Initial Master".into()), Some("Lead Editor".into()), None).unwrap();
    let base_commit_id = s1.commit_id.clone();
    let c1 = engine.repo.read_commit(&base_commit_id).unwrap();
    let base_snapshot = engine.repo.read_snapshot(&c1.snapshot_id).unwrap();
    assert_eq!(base_snapshot.decode_project().unwrap().name, "Feature Film Cut");

    // STEP 3: COMMIT
    let head_branch = engine.repo.get_head_branch().unwrap();
    assert_eq!(head_branch.head_commit_id.as_deref(), Some(base_commit_id.as_str()));
    assert!(c1.parents.is_empty());

    // STEP 4: BRANCH
    let feature_branch = engine.create_branch("feature/track-rename", Some(base_commit_id.clone()), None).unwrap();
    assert_eq!(feature_branch.head_commit_id.as_deref(), Some(base_commit_id.as_str()));

    // STEP 5: INDEPENDENT EDITS
    // Branch A: Rename Track 1
    engine.switch_branch(&feature_branch.id).unwrap();
    let mut trk_state_a = reg.read(&SubsystemId::new("track"), &p_initial).unwrap();
    trk_state_a.payload["tracks"]["trk-v1"]["name"] = json!("Track 1 - Hero Master");
    let (s_feat, _) = engine.save_candidate_version(&p_initial, &[(SubsystemId::new("track"), trk_state_a)], Some("Rename Track 1".into()), None, None).unwrap();
    let feat_commit_id = s_feat.commit_id;

    // Branch B: Add Clip to Track 2
    engine.switch_branch(&head_branch.id).unwrap();
    let mut trk_state_b = reg.read(&SubsystemId::new("track"), &p_initial).unwrap();
    trk_state_b.payload["tracks"]["trk-v2"]["clip_ids"].as_array_mut().unwrap().push(json!("clip-v2-drone"));

    let mut clip_state_b = reg.read(&SubsystemId::new("clip"), &p_initial).unwrap();
    clip_state_b.payload["clips"]["clip-v2-drone"] = json!({
        "id": "clip-v2-drone", "name": "Drone Cut", "track_id": "trk-v2", "asset_id": "asset-drone.mp4",
        "type": "video", "display": { "from": 4000.0, "to": 7000.0 }, "source": { "from": 0.0, "to": 3000.0 }
    });
    let (s_main, _) = engine.save_candidate_version(&p_initial, &[
        (SubsystemId::new("track"), trk_state_b), (SubsystemId::new("clip"), clip_state_b),
    ], Some("Add Drone Clip to Track 2".into()), None, None).unwrap();
    let main_commit_id = s_main.commit_id;

    // STEP 6: MERGE
    let combine_res = engine.combine_branches(&feat_commit_id, None, None).unwrap();
    let (merge_commit_id, merged) = match combine_res {
        CombineResult::Success { commit_id, merged_project } => (commit_id, merged_project),
        CombineResult::Conflict { .. } => panic!("Expected clean merge"),
    };
    assert_eq!(merged.tracks["trk-v1"].name, "Track 1 - Hero Master");
    assert_eq!(merged.tracks["trk-v2"].clip_ids, vec!["clip-v2-broll", "clip-v2-drone"]);
    assert_eq!(merged.clips["clip-v2-drone"].track_id, "trk-v2");
    assert_eq!(merged.clips.len(), 4);
    assert_eq!(merged.sequences["seq-main"].timebase.as_ref().unwrap().num, 24000);
    assert!(reg.validate_all(&merged).unwrap().is_empty());

    let merge_commit = engine.repo.read_commit(&merge_commit_id).unwrap();
    assert_eq!(merge_commit.parents, vec![main_commit_id.clone(), feat_commit_id.clone()]);

    // STEP 7: RESTORE PRE-MERGE
    let restored = engine.restore_version(&base_commit_id, true).unwrap();
    assert_eq!(restored.name, "Feature Film Cut");
    assert_eq!(restored.tracks["trk-v1"].name, "V1");
    assert_eq!(restored.tracks["trk-v2"].clip_ids, vec!["clip-v2-broll"]);
    assert!(!restored.clips.contains_key("clip-v2-drone"));
    assert_eq!(restored.clips.len(), 3);
    let restore_commit_id = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_ne!(restore_commit_id, merge_commit_id);
    assert_eq!(engine.repo.read_commit(&base_commit_id).unwrap().snapshot_id, c1.snapshot_id);

    // STEP 8: RESTART (FRESH PROCESS)
    let exe = std::env::current_exe().unwrap();
    let status = Command::new(exe)
        .arg("--exact").arg("lifecycle_restart_worker").arg("--nocapture")
        .env("OCTAVIUS_LIFECYCLE_ACTION", "reopen_and_verify")
        .env("OCTAVIUS_LIFECYCLE_REPO", proj_dir.to_str().unwrap())
        .env("OCTAVIUS_LIFECYCLE_PROJ_ID", proj_id)
        .env("OCTAVIUS_LIFECYCLE_COMMIT", &restore_commit_id)
        .status().expect("Failed to spawn fresh process");
    assert_eq!(status.code(), Some(0));

    // STEP 9: FINAL VERIFICATION
    let reopened = VcsEngine::open_or_init(proj_dir, proj_id).unwrap();
    let integrity = VcsMaintenance::verify_integrity(&reopened.repo).unwrap();
    assert!(integrity.is_healthy);
    let manifest = RefsManifest::load(&reopened.repo.root).unwrap();
    assert!(manifest.generation >= 5);
    let active = reopened.load_active_project().unwrap();
    assert_eq!(active.clips.len(), 3);
    assert_eq!(active.tracks.len(), 3);
    assert_eq!(active.sequences["seq-main"].timebase.as_ref().unwrap().den, 1001);
}
