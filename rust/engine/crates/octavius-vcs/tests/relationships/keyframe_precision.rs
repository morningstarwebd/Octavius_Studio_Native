//! Comprehensive keyframe precision, equal-time stability, and lifecycle round-trip tests (§7.5, §7.6, §C4).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::merge::{three_way_merge, MergeResult};
use octavius_vcs::{CombineResult, VcsEngine};
use serde_json::json;
use tempfile::tempdir;

#[test]
fn test_subframe_precision_and_equal_time_stable_ordering() {
    let mut base = create_test_project("subframe_test");
    let clip_id = "clip-video-interview-1";

    // Equal-time keyframes at time 1000.5 with sub-frame precision
    let kf_sub1 = json!({
        "id": "kf_sub_1",
        "time": 1000.50025,
        "value": 42.1234567,
        "interpolation": "bezier",
        "handles": { "in": [-0.125, -2.5], "out": [0.125, 2.5] }
    });
    let kf_sub2_equal_time = json!({
        "id": "kf_sub_2_equal",
        "time": 1000.50025,
        "value": 99.999,
        "interpolation": "linear"
    });
    let kf_sub3 = json!({
        "id": "kf_sub_3",
        "time": 2500.75,
        "value": 0.00001,
        "interpolation": "hold"
    });

    base.keyframes_by_clip.insert(
        clip_id.to_string(),
        json!({
            "transform.positionX": {
                "property": "transform.positionX",
                "keyframes": [kf_sub1, kf_sub2_equal_time, kf_sub3]
            }
        }),
    );

    let ours = base.clone();
    let theirs = base.clone();

    // 1. Merge preserves equal-time order and sub-frame timestamps
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let kfs = merged_project.keyframes_by_clip[clip_id]["transform.positionX"]["keyframes"]
                .as_array()
                .unwrap();
            assert_eq!(kfs.len(), 3);
            assert_eq!(kfs[0]["id"], "kf_sub_1");
            assert_eq!(kfs[0]["time"], 1000.50025);
            assert_eq!(kfs[0]["value"], 42.1234567);
            assert_eq!(kfs[1]["id"], "kf_sub_2_equal");
            assert_eq!(kfs[1]["time"], 1000.50025);
            assert_eq!(kfs[2]["id"], "kf_sub_3");
            assert_eq!(kfs[2]["time"], 2500.75);
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("Expected clean merge, got: {:?}", conflicts),
    }
}

#[test]
fn test_keyframe_full_lifecycle_merge_restore_restart() {
    let dir = tempdir().unwrap();
    let proj_id = "test_keyframe_lifecycle";
    let engine = VcsEngine::open_or_init(dir.path(), proj_id).unwrap();
    let working_file = dir.path().join(format!("{proj_id}.octavius"));

    let mut base_proj = create_test_project("kf_lifecycle");
    base_proj.id = proj_id.to_string();
    std::fs::write(
        &working_file,
        octavius_format::encode_project_file(&base_proj).expect("encode"),
    )
    .expect("write working file");

    let clip_id = "clip-video-interview-1";
    let kf_custom = json!({
        "id": "kf_custom_anim",
        "time": 3333.333333,
        "value": 0.707106,
        "interpolation": "custom-cubic-bezier",
        "handles": {
            "in": [-0.333333, -12.5],
            "out": [0.666667, 25.0]
        }
    });

    base_proj.keyframes_by_clip.insert(
        clip_id.to_string(),
        json!({
            "effect.lumetri.exposure": {
                "property": "effect.lumetri.exposure",
                "keyframes": [kf_custom]
            }
        }),
    );

    // 1. Save v1 on Main
    let save_v1 = engine.save_version(&base_proj, Some("v1 with keyframes".into()), None, None).unwrap();

    // 2. Create feature branch
    let feat_branch = engine.create_branch("feature-kf", Some(save_v1.commit_id.clone()), None).unwrap();
    engine.switch_branch(&feat_branch.id).unwrap();

    // 3. Edit keyframes on feature branch (canonical property path)
    let mut feat_proj = base_proj.clone();
    let kf_extra = json!({
        "id": "kf_second_point",
        "time": 4444.444444,
        "value": 1.414213,
        "interpolation": "bezier",
        "handles": { "in": [0.0, 0.0], "out": [0.5, 5.0] }
    });
    feat_proj.keyframes_by_clip.get_mut(clip_id).unwrap()["effect.lumetri.exposure"]["keyframes"]
        .as_array_mut()
        .unwrap()
        .push(kf_extra);

    let save_feat = engine.save_version(&feat_proj, Some("feature keyframe edit".into()), None, None).unwrap();

    // 4. Switch back to Main, make non-conflicting edit (rename track)
    let main_branch = engine.repo.list_branches().unwrap().into_iter().find(|b| b.name == "Main").unwrap();
    engine.switch_branch(&main_branch.id).unwrap();
    let mut main_proj = base_proj.clone();
    main_proj.tracks.get_mut("track-video-v1").unwrap().name = "Renamed V1 Track".to_string();
    engine.save_version(&main_proj, Some("rename track on main".into()), None, None).unwrap();

    // 5. Combine feature-kf into Main
    let combine_res = engine.combine_branches(&save_feat.commit_id, None, None).unwrap();
    let merge_commit_id = match combine_res {
        CombineResult::Success { commit_id, .. } => commit_id,
        CombineResult::Conflict { conflicts, .. } => panic!("Unexpected conflict: {:?}", conflicts),
    };

    // 6. Restart engine completely and restore merged version
    let restarted = VcsEngine::open_or_init(dir.path(), proj_id).unwrap();
    let restored = restarted.restore_version(&merge_commit_id, false).unwrap();

    // 7. Assert exact IEEE-754 bit-for-bit precision, handles, and custom interpolation survived intact
    let kfs = restored.keyframes_by_clip[clip_id]["effect.lumetri.exposure"]["keyframes"]
        .as_array()
        .unwrap();
    assert_eq!(kfs.len(), 2);
    assert_eq!(kfs[0]["time"].as_f64().unwrap().to_bits(), 3333.333333f64.to_bits());
    assert_eq!(kfs[0]["value"].as_f64().unwrap().to_bits(), 0.707106f64.to_bits());
    assert_eq!(kfs[0]["interpolation"], "custom-cubic-bezier");
    assert_eq!(kfs[0]["handles"]["in"][0].as_f64().unwrap().to_bits(), (-0.333333f64).to_bits());
    assert_eq!(kfs[0]["handles"]["out"][1].as_f64().unwrap().to_bits(), 25.0f64.to_bits());

    assert_eq!(kfs[1]["time"].as_f64().unwrap().to_bits(), 4444.444444f64.to_bits());
    assert_eq!(kfs[1]["value"].as_f64().unwrap().to_bits(), 1.414213f64.to_bits());
    assert_eq!(kfs[1]["interpolation"], "bezier");
}
