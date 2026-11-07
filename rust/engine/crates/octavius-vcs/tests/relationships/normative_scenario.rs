//! Normative acceptance scenario: branch rename vs add with persistence, restart, combine, and hydration (§15.2, §15.17).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::relationships::validation::validate_project_relationships;
use octavius_vcs::{CombineResult, VcsEngine};
use tempfile::tempdir;

#[test]
fn test_branch_rename_vs_add_with_restart_and_hydration() {
    let dir = tempdir().unwrap();
    let repo_path = dir.path();
    let proj_id = "proj-normative-lifecycle";

    // 1. Initialize repo and save v1
    let mut v1_proj = create_test_project("normative_lifecycle");
    v1_proj.id = proj_id.to_string();
    let v1_commit_id: String;
    {
        let engine = VcsEngine::open_or_init(repo_path, proj_id).unwrap();
        let save_v1 = engine.save_version(&v1_proj, Some("Initial v1".into()), None, None).unwrap();
        v1_commit_id = save_v1.commit_id;
    }

    // 2. Restart engine, create branch 'feature-add', switch to it, add a clip
    let feature_commit_id: String;
    {
        let engine = VcsEngine::open_or_init(repo_path, proj_id).unwrap();
        let branch_feat = engine.create_branch("feature-add", Some(v1_commit_id.clone()), None).unwrap();
        engine.switch_branch(&branch_feat.id).unwrap();

        let mut feat_proj = v1_proj.clone();
        let mut new_clip = feat_proj.clips["clip-video-interview-1"].clone();
        new_clip.id = "clip-feat-broll-999".to_string();
        new_clip.name = "Feature Added B-Roll".to_string();
        new_clip.display.from = 30000.0;
        new_clip.display.to = 35000.0;
        feat_proj.clips.insert(new_clip.id.clone(), new_clip.clone());
        feat_proj.tracks.get_mut("track-video-v1").unwrap().clip_ids.push(new_clip.id.clone());

        let save_feat = engine.save_version(&feat_proj, Some("Added B-Roll on feature branch".into()), None, None).unwrap();
        feature_commit_id = save_feat.commit_id;
    }

    // 3. Restart engine, switch back to 'Main', rename interview clip
    let main_commit_id: String;
    {
        let engine = VcsEngine::open_or_init(repo_path, proj_id).unwrap();
        let main_branch = engine.repo.list_branches().unwrap().into_iter().find(|b| b.name == "Main").unwrap();
        engine.switch_branch(&main_branch.id).unwrap();

        let mut main_proj = v1_proj.clone();
        main_proj.clips.get_mut("clip-video-interview-1").unwrap().name = "Interview (Renamed on Main)".to_string();

        let save_main = engine.save_version(&main_proj, Some("Renamed interview clip on main".into()), None, None).unwrap();
        main_commit_id = save_main.commit_id;
        assert_ne!(main_commit_id, feature_commit_id);
    }

    // 4. Restart engine, combine 'feature-add' into 'Main'
    let merge_commit_id: String;
    {
        let engine = VcsEngine::open_or_init(repo_path, proj_id).unwrap();
        let combine_res = engine.combine_branches(&feature_commit_id, None, None).unwrap();

        match combine_res {
            CombineResult::Success { commit_id, merged_project } => {
                merge_commit_id = commit_id;
                // Verify renamed clip on main preserved
                assert_eq!(
                    merged_project.clips["clip-video-interview-1"].name,
                    "Interview (Renamed on Main)"
                );
                // Verify newly added clip on feature branch preserved
                assert!(merged_project.clips.contains_key("clip-feat-broll-999"));
                assert!(
                    merged_project.tracks["track-video-v1"].clip_ids.contains(&"clip-feat-broll-999".to_string()),
                    "Authoritative track.clip_ids must contain added clip"
                );
                assert_eq!(
                    merged_project.clips["clip-feat-broll-999"].track_id,
                    "track-video-v1",
                    "Dual projection must align clip.track_id"
                );
                // Structural closure check
                assert!(validate_project_relationships(&merged_project).is_ok());
            }
            CombineResult::Conflict { conflicts, .. } => panic!("Expected clean combine, got conflicts: {:?}", conflicts),
        }
    }

    // 5. Final restart: reopen repository, read snapshot, hydrate and verify closure
    {
        let engine = VcsEngine::open_or_init(repo_path, proj_id).unwrap();
        let merge_commit = engine.repo.read_commit(&merge_commit_id).unwrap();
        assert_eq!(merge_commit.parents.len(), 2);
        assert_eq!(merge_commit.parents[0], main_commit_id);
        assert_eq!(merge_commit.parents[1], feature_commit_id);

        let snapshot = engine.repo.read_snapshot(&merge_commit.snapshot_id).unwrap();
        let hydrated = snapshot.decode_project().unwrap();
        assert!(validate_project_relationships(&hydrated).is_ok());
        assert_eq!(hydrated.clips["clip-video-interview-1"].name, "Interview (Renamed on Main)");
        assert_eq!(hydrated.clips["clip-feat-broll-999"].name, "Feature Added B-Roll");
    }
}
