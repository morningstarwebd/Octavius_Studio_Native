//! Regression test suite verifying merge publication validation hardening (§B, §10.1, §10.8).
//!
//! Proves that `save_merge_commit` enforces `validate_publication_gate`, blocking publication
//! of projects that violate adapter validation even when relationship validation passes.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{Clip, ClipType, TimeRange, Transform};
use octavius_vcs::merge::{ConflictResolutionMap, ResolutionChoice};
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::repository::refs_manifest::RefsManifest;
use octavius_vcs::transaction::TransactionManager;
use octavius_vcs::{CombineResult, VcsEngine};
use serde_json::json;
use tempfile::tempdir;

#[test]
fn test_valid_clean_merge_publishes_successfully() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "test_clean_merge").unwrap();

    let mut p_base = create_test_project("clean_merge_proj");
    p_base.version = 2;
    let s_base = engine.save_version(&p_base, Some("Base version".into()), None, None).unwrap();

    // Branch A: edit track 1 name
    let feat_branch = engine.create_branch("feature/track-rename", Some(s_base.commit_id.clone()), None).unwrap();
    engine.switch_branch(&feat_branch.id).unwrap();
    let mut p_feat = p_base.clone();
    p_feat.tracks.get_mut("track-video-v1").unwrap().name = "Renamed Main Video".to_string();
    let s_feat = engine.save_version(&p_feat, Some("Rename Track".into()), None, None).unwrap();

    // Branch B (Main): add a new valid clip to track 2
    let main_branch = engine.repo.get_branch("main").unwrap();
    engine.switch_branch(&main_branch.id).unwrap();
    let mut p_main = p_base.clone();
    let new_clip = Clip {
        id: "clip-extra".to_string(),
        clip_type: ClipType::Video,
        track_id: "track-video-v2".to_string(),
        asset_id: Some("asset-1".to_string()),
        name: "Extra Clip".to_string(),
        display: TimeRange { from: 1000.0, to: 3000.0 },
        trim: TimeRange { from: 0.0, to: 2000.0 },
        transform: Transform::default(),
        details: json!({}),
        applied_effects: Vec::new(),
        effect_ids: Vec::new(),
        keyframe_ids: Vec::new(),
        metadata: None,
        link_group_id: None,
        is_rotoscope_subject: false,
        rotoscope_source_track_id: None,
        rotoscope_matte_set_id: None,
        rotoscope_matte_version: None,
        rotoscope_matte_quality: None,
        label: None,
        is_merged: false,
        merged_clip_data: None,
        source_fps: None,
        source_duration: None,
        insertion_in: None,
        insertion_out: None,
    };
    p_main.clips.insert("clip-extra".to_string(), new_clip);
    p_main.tracks.get_mut("track-video-v2").unwrap().clip_ids.push("clip-extra".to_string());
    // The Item 12 gate requires clip→asset references to resolve; register
    // the referenced asset (previously dangling).
    p_main.media_assets.push(octavius_core::model::MediaAsset {
        id: "asset-1".to_string(),
        name: "ExtraSource.mp4".to_string(),
        kind: "video".to_string(),
        duration: Some(2000.0),
        width: Some(1920),
        height: Some(1080),
        fps: Some(30000.0 / 1001.0),
        probe: None,
        persist_status: Some("persisted".to_string()),
        asset_ref: Some("sha256-2222222222222222222222222222222222222222222222222222222222222222".to_string()),
        decode_strategy: Some("native".to_string()),
        native_path: Some("/media/footage/extra.mp4".to_string()),
        source_url: None,
        provenance: None,
        storage_mode: None,
        content_hash: None,
        size_bytes: None,
        source_review: None,
        proxy: None,
    });
    let s_main = engine.save_version(&p_main, Some("Add Extra Clip".into()), None, None).unwrap();

    // Combine feature into main
    let combine_res = engine.combine_branches(&s_feat.commit_id, None, None).unwrap();
    match combine_res {
        CombineResult::Success { commit_id, merged_project } => {
            assert_eq!(merged_project.tracks["track-video-v1"].name, "Renamed Main Video");
            assert!(merged_project.clips.contains_key("clip-extra"));

            let commit = engine.repo.read_commit(&commit_id).unwrap();
            assert_eq!(commit.parents, vec![s_main.commit_id, s_feat.commit_id]);
            let head = engine.repo.get_head_branch().unwrap();
            assert_eq!(head.head_commit_id.as_deref(), Some(commit_id.as_str()));
        }
        CombineResult::Conflict { .. } => panic!("Expected clean merge success"),
    }
}

#[test]
fn test_valid_conflict_resolved_merge_publishes_successfully() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "test_resolved_merge").unwrap();

    let mut p_base = create_test_project("resolved_merge_proj");
    p_base.version = 2;
    let s_base = engine.save_version(&p_base, Some("Base version".into()), None, None).unwrap();

    // Branch A: modify clip name to "Interview Cut A"
    let branch_a = engine.create_branch("feature/branch-a", Some(s_base.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch_a.id).unwrap();
    let mut p_a = p_base.clone();
    p_a.clips.get_mut("clip-video-interview-1").unwrap().name = "Interview Cut A".to_string();
    let s_a = engine.save_version(&p_a, Some("Edit on A".into()), None, None).unwrap();

    // Branch B (Main): modify same clip name to "Interview Cut B"
    let main_branch = engine.repo.get_branch("main").unwrap();
    engine.switch_branch(&main_branch.id).unwrap();
    let mut p_b = p_base.clone();
    p_b.clips.get_mut("clip-video-interview-1").unwrap().name = "Interview Cut B".to_string();
    let s_b = engine.save_version(&p_b, Some("Edit on B".into()), None, None).unwrap();

    // Combine without resolutions -> Conflict
    let conflict_res = engine.combine_branches(&s_a.commit_id, None, None).unwrap();
    let conflicts = match conflict_res {
        CombineResult::Conflict { conflicts, .. } => conflicts,
        CombineResult::Success { .. } => panic!("Expected conflict"),
    };
    assert!(!conflicts.is_empty());

    // Resolve choosing Theirs (Branch A)
    let mut res_map = ConflictResolutionMap::default();
    for c in &conflicts {
        res_map.choices.insert(c.id.clone(), ResolutionChoice::Theirs);
    }

    let resolved_res = engine.combine_branches(&s_a.commit_id, Some(&res_map), None).unwrap();
    match resolved_res {
        CombineResult::Success { commit_id, merged_project } => {
            assert_eq!(merged_project.clips["clip-video-interview-1"].name, "Interview Cut A");
            let commit = engine.repo.read_commit(&commit_id).unwrap();
            assert_eq!(commit.parents, vec![s_b.commit_id, s_a.commit_id]);
        }
        CombineResult::Conflict { .. } => panic!("Expected resolved merge success"),
    }
}

#[test]
fn test_merge_fails_closed_when_adapter_validation_fails() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "test_merge_adapter_reject").unwrap();

    // Base: Clip has display from: 1000.0, to: 4000.0 (duration 3000ms)
    let mut p_base = create_test_project("merge_adapter_reject_proj");
    p_base.version = 2;
    p_base.clips.get_mut("clip-video-interview-1").unwrap().display = TimeRange { from: 1000.0, to: 4000.0 };
    let s_base = engine.save_version(&p_base, Some("Base version".into()), None, None).unwrap();

    // Branch A: Shorten 'to' to 2000.0 (from is 1000.0 -> valid duration 1000ms)
    let branch_a = engine.create_branch("feature/shorten-to", Some(s_base.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch_a.id).unwrap();
    let mut p_a = p_base.clone();
    p_a.clips.get_mut("clip-video-interview-1").unwrap().display.to = 2000.0;
    let s_a = engine.save_version(&p_a, Some("Shorten To".into()), None, None).unwrap();

    // Branch B (Main): Advance 'from' to 3000.0 (to is 4000.0 -> valid duration 1000ms)
    let main_branch = engine.repo.get_branch("main").unwrap();
    engine.switch_branch(&main_branch.id).unwrap();
    let mut p_b = p_base.clone();
    p_b.clips.get_mut("clip-video-interview-1").unwrap().display.from = 3000.0;
    let s_b = engine.save_version(&p_b, Some("Advance From".into()), None, None).unwrap();

    let head_before = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    let manifest_before = RefsManifest::load(&engine.repo.root).unwrap();

    // When merged:
    // Branch A modified 'to' -> 2000.0
    // Branch B modified 'from' -> 3000.0
    // 3-way merge merges both disjoint property changes cleanly into:
    // display = { from: 3000.0, to: 2000.0 }
    // This passes validate_project_relationships()!
    // BUT fails ClipAdapter::validate() (NEGATIVE_CLIP_DURATION: from > to).
    // The shared validate_publication_gate in save_merge_commit must reject it fail-closed!
    let merge_err = engine.combine_branches(&s_a.commit_id, None, None).unwrap_err();
    assert_eq!(merge_err.kind(), std::io::ErrorKind::InvalidData);
    let err_msg = merge_err.to_string();
    assert!(err_msg.contains("Adapter validation violation") || err_msg.contains("NEGATIVE_CLIP_DURATION"));

    // Verify ZERO transactions left active or pending
    assert!(TransactionManager::check_recovery_required(&engine.repo.root).is_ok());

    // Verify branch head is 100% UNCHANGED
    let head_after = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head_before, head_after);
    assert_eq!(head_after, s_b.commit_id);

    // Verify refs manifest generation is 100% UNCHANGED
    let manifest_after = RefsManifest::load(&engine.repo.root).unwrap();
    assert_eq!(manifest_before.generation, manifest_after.generation);
}

#[test]
fn test_publication_gate_policy_and_severity() {
    // (existing test — see below)
    let mut p = create_test_project("test_gate_policy");
    p.version = 2;

    // Normal project passes gate
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());

    let orig_root_seq = p.root_sequence_id.clone();

    // Relationship closure error blocks publication
    p.root_sequence_id = "non-existent-seq".to_string();
    let err_rel = VcsOperations::validate_publication_gate(&p).unwrap_err();
    assert_eq!(err_rel.kind(), std::io::ErrorKind::InvalidData);
    assert!(err_rel.to_string().contains("Relationship closure violation"));

    // Fix relationship, introduce adapter Fatal/Error violation (zero timebase)
    p.root_sequence_id = orig_root_seq.clone();
    p.sequences.get_mut(&orig_root_seq).unwrap().timebase = Some(octavius_core::model::SequenceTimebase { num: 0, den: 0 });
    let err_adapter = VcsOperations::validate_publication_gate(&p).unwrap_err();
    assert_eq!(err_adapter.kind(), std::io::ErrorKind::InvalidData);
    assert!(err_adapter.to_string().contains("Adapter validation violation"));
}

/// Captures every file byte under `root` as (relative_path, bytes), sorted.
fn tree_snapshot(root: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
    if !root.exists() {
        return out;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read_dir must succeed") {
            let path = entry.expect("dir entry must succeed").path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.insert(
                    path.strip_prefix(root).expect("path must be relative").to_path_buf(),
                    std::fs::read(&path).expect("read of captured file must succeed"),
                );
            }
        }
    }
    out
}

#[test]
fn test_failed_merge_publication_leaves_repository_byte_identical() {
    let dir = tempdir().unwrap();
    let engine = VcsEngine::open_or_init(dir.path(), "test_merge_bytewise").unwrap();

    // Base: clip covers 1000.0..4000.0 ms.
    let mut p_base = create_test_project("merge_bytewise_proj");
    p_base.version = 2;
    p_base.clips.get_mut("clip-video-interview-1").unwrap().display = TimeRange { from: 1000.0, to: 4000.0 };
    let s_base = engine.save_version(&p_base, Some("Base version".into()), None, None).unwrap();

    // Branch A: shorten 'to' to 2000.0
    let branch_a = engine.create_branch("feature/shorten-to", Some(s_base.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch_a.id).unwrap();
    let mut p_a = p_base.clone();
    p_a.clips.get_mut("clip-video-interview-1").unwrap().display.to = 2000.0;
    let s_a = engine.save_version(&p_a, Some("Shorten To".into()), None, None).unwrap();

    // Main: advance 'from' to 3000.0
    let main_branch = engine.repo.get_branch("main").unwrap();
    engine.switch_branch(&main_branch.id).unwrap();
    let mut p_b = p_base.clone();
    p_b.clips.get_mut("clip-video-interview-1").unwrap().display.from = 3000.0;
    let _s_b = engine.save_version(&p_b, Some("Advance From".into()), None, None).unwrap();

    // Simulate the desktop app's user-facing working file (VCS updates it only when it exists).
    let active = engine.load_active_project().unwrap();
    let working_bytes = octavius_vcs::canonicalize_project(&active).unwrap().0;
    let working_file = engine.repo.project_dir.join(format!("{}.octavius", engine.repo.meta.project_id));
    std::fs::write(&working_file, &working_bytes).unwrap();

    let repo_root = engine.repo.root.clone();

    // Capture complete byte-level state before the failing merge.
    let tree_before = tree_snapshot(&repo_root);
    let working_before = std::fs::read(&working_file).unwrap();
    let manifest_before = RefsManifest::load(&repo_root).unwrap();
    let head_before = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();

    // The merge cleanly produces from=3000.0, to=2000.0 -> violates ClipAdapter (NEGATIVE_CLIP_DURATION).
    // The publication gate must refuse BEFORE any transaction or object is written.
    let merge_err = engine.combine_branches(&s_a.commit_id, None, None).unwrap_err();
    assert_eq!(merge_err.kind(), std::io::ErrorKind::InvalidData);

    let tree_after = tree_snapshot(&repo_root);
    let working_after = std::fs::read(&working_file).unwrap();

    // The OS lock file carries a nondeterministic diagnostic (pid + creation timestamp +
    // operation name) — it changes on EVERY lock acquisition by design. It is excluded
    // from the bytewise invariant. Instead we verify it is valid JSON with the expected
    // shape and records the failed operation name.
    let is_lock = |k: &std::path::PathBuf| k.as_path() == std::path::Path::new("lock");
    let tree_before: std::collections::BTreeMap<_, _> =
        tree_before.into_iter().filter(|(k, _)| !is_lock(k)).collect();
    let tree_after: std::collections::BTreeMap<_, _> =
        tree_after.into_iter().filter(|(k, _)| !is_lock(k)).collect();
    let lock_after: serde_json::Value =
        serde_json::from_slice(&std::fs::read(repo_root.join("lock")).unwrap()).expect("lock file must be valid JSON");
    assert_eq!(lock_after["operation"], "combine_branches");
    assert!(lock_after["pid"].as_u64().is_some());
    assert!(lock_after["started_at_ms"].as_i64().is_some() || lock_after["started_at_ms"].as_u64().is_some());
    assert!(tree_before == tree_after,
        "every byte under .octavius-vcs (objects, transactions, staging, refs, reflog) must be identical after a rejected merge");
    assert_eq!(
        working_before, working_after,
        "working .octavius file bytes must be identical after a rejected merge"
    );

    let manifest_after = RefsManifest::load(&repo_root).unwrap();
    assert_eq!(manifest_before.generation, manifest_after.generation);
    assert_eq!(manifest_before.head.branch, manifest_after.head.branch);
    let head_after = engine.repo.get_head_branch().unwrap().head_commit_id.unwrap();
    assert_eq!(head_before, head_after);

    // Branch references, including feature branch head, are untouched.
    let feature = engine.repo.get_branch(&branch_a.id).unwrap();
    assert_eq!(feature.head_commit_id.as_deref(), Some(s_a.commit_id.as_str()));

    // No recovery required; no in-flight state.
    assert!(TransactionManager::check_recovery_required(&repo_root).is_ok());
}
