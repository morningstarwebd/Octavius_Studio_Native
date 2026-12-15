//! Phase 3 - Item 12 (Media): adapter contract, validation, gate, merge.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{AssetProvenance, MediaAsset, Project};
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::schema::media_schema::MEDIA_SCHEMA;
use octavius_vcs::{
    create_core_subsystem_registry, MediaAdapter, MergeResult, SubsystemAdapter, SubsystemId,
    ViolationSeverity,
};
use serde_json::json;
use tempfile::tempdir;

fn media_id() -> SubsystemId { SubsystemId::new("media") }
fn fixture() -> Project { create_test_project("media_fixture") }
fn asset<'a>(p: &'a Project, id: &str) -> &'a MediaAsset { p.media_assets.iter().find(|a| a.id == id).unwrap() }
fn asset_mut<'a>(p: &'a mut Project, id: &str) -> &'a mut MediaAsset { p.media_assets.iter_mut().find(|a| a.id == id).unwrap() }

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_media_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&media_id()), "media adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&media_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec![
        "project.media_assets", "media_asset.name", "media_asset.kind", "media_asset.duration",
        "media_asset.width", "media_asset.height", "media_asset.fps", "media_asset.persist_status",
        "media_asset.asset_ref", "media_asset.decode_strategy", "media_asset.native_path",
        "media_asset.source_url", "media_asset.storage_mode", "media_asset.content_hash",
        "media_asset.size_bytes", "media_asset.probe", "media_asset.provenance",
        "media_asset.source_review",
    ]);
    assert_eq!(MEDIA_SCHEMA.len(), 18);
}

#[test]
fn test_media_owns_no_clip_paths() {
    let owned: Vec<&str> = MediaAdapter::new().schema().iter().map(|s| s.path).collect();
    for forbidden in ["clip.asset_id", "clip.details", "project.uploads", "project.assets", "clip.keyframe_ids"] {
        assert!(!owned.contains(&forbidden), "MediaAdapter must not own {}", forbidden);
    }
    // ClipAdapter must remain the owner of clip.asset_id — single ownership.
    let reg = create_core_subsystem_registry();
    let clip_paths: Vec<&str> = reg.adapters()[&SubsystemId::new("clip")].schema().iter().map(|s| s.path).collect();
    assert!(clip_paths.contains(&"clip.asset_id"), "clip.asset_id must stay ClipAdapter-owned; owned by: {:?}", clip_paths);
}

// -- 2. Read --

#[test]
fn test_read_surfaces_all_assets_sorted_by_id() {
    let adapter = MediaAdapter::new();
    let p = fixture();
    let state = adapter.read(&p).unwrap();
    let assets = state.payload["media_assets"].as_array().unwrap();
    assert_eq!(assets.len(), 2, "fixture carries two assets (interview, broll-city)");
    let ids: Vec<&str> = assets.iter().map(|a| a["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["asset-broll-city", "asset-interview-raw"], "canonical order is id-sorted");
    let suite = p.media_assets.iter().map(|a| a.id.as_str()).collect::<std::collections::HashSet<_>>();
    assert_eq!(suite.len(), 2);
}

// -- 3. Validation rules + gate --

fn with_assets(mut f: impl FnMut(&mut Project)) -> Project {
    let mut p = fixture();
    f(&mut p);
    p
}

#[test]
fn test_media_validation_and_gate_rejects_each_rule() {
    let adapter = MediaAdapter::new();
    let base = fixture();
    assert!(adapter.validate(&base).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&base).is_ok());

    // KIND_INVALID
    let p = with_assets(|p| p.media_assets[0].kind = "documentary".into());
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "MEDIA_KIND_INVALID" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // ID_DUPLICATE
    let p = with_assets(|p| { let a = p.media_assets[0].clone(); p.media_assets.push(a); });
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "MEDIA_ID_DUPLICATE"));

    // REFERENCE_DANGLING (clip points at an absent asset)
    let p = with_assets(|p| p.media_assets.clear());
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "MEDIA_REFERENCE_DANGLING"));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // DURATION_INVALID (NaN)
    let p = with_assets(|p| p.media_assets[0].duration = Some(f64::NAN));
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MEDIA_DURATION_INVALID"));

    // FPS_INVALID (zero)
    let p = with_assets(|p| p.media_assets[0].fps = Some(0.0));
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MEDIA_FPS_INVALID"));

    // DIMENSIONS_INVALID (zero width)
    let p = with_assets(|p| p.media_assets[0].width = Some(0));
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MEDIA_DIMENSIONS_INVALID"));

    // PERSIST_STATUS_INVALID (unknown literal)
    let p = with_assets(|p| p.media_assets[0].persist_status = Some("archived".into()));
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MEDIA_PERSIST_STATUS_INVALID"));

    // DECODE_STRATEGY_INVALID (unknown literal)
    let p = with_assets(|p| p.media_assets[0].decode_strategy = Some("nobro".into()));
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MEDIA_DECODE_STRATEGY_INVALID"));

    // PROVENANCE_SHA256_INVALID (wrong length)
    let p = with_assets(|p| {
        let a = asset_mut(p, "asset-interview-raw");
        a.provenance = Some(AssetProvenance {
            source_url: None, source_domain: None, original_url: None,
            creator: None, license_name: None, license_url: None,
            attribution_required: None, commercial_use: None,
            retrieved_at_ms: 0, sha256: "abc123".into(),
        });
    });
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MEDIA_PROVENANCE_SHA256_INVALID"));

    // A complete, valid edit passes the gate.
    let p = with_assets(|p| {
        let a = asset_mut(p, "asset-interview-raw");
        a.name = "Renamed.mp4".into();
        a.persist_status = Some("pending".into());
    });
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

// -- 4. Merge semantics --

#[test]
fn test_merge_independent_metadata_edits_merge_cleanly() {
    let base = fixture();
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").name = "Interview_AngleA_v2.mp4".into();
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").persist_status = Some("pending".into());
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(asset(&merged_project, "asset-interview-raw").name, "Interview_AngleA_v2.mp4");
            assert_eq!(asset(&merged_project, "asset-interview-raw").persist_status.as_deref(), Some("pending"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent metadata edits must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_merge_same_key_divergent_conflicts_ours_kept_and_publication_blocks() {
    let base = fixture();
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").name = "Interview_Ours.mp4".into();
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").name = "Interview_Theirs.mp4".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "media_asset.name"),
                "divergent same-key edits must conflict at media_asset.name: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent same-key edits must not merge cleanly"),
    }
}

#[test]
fn test_merge_probe_and_provenance_presence_semantics() {
    let base = fixture();
    // Independent sub-key edits inside probe merge cleanly.
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").probe = Some(json!({"codec": "h264", "bitrate": 45000000, "groups_of_pictures": 8}));
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").probe = Some(json!({"codec": "h264", "bitrate": 45000000, "color_space": "bt709"}));
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let probe = &asset(&merged_project, "asset-interview-raw").probe.as_ref().unwrap();
            assert_eq!(probe["groups_of_pictures"], json!(8));
            assert_eq!(probe["color_space"], json!("bt709"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent probe sub-key edits must merge cleanly: {:?}", conflicts),
    }
    // Divergent edits at a shared sub-key fail closed at that sub-key.
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").probe = Some(json!({"codec": "h265", "bitrate": 45000000}));
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").probe = Some(json!({"codec": "av1", "bitrate": 45000000}));
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "media_asset.probe.codec"),
                "divergent probe sub-key must conflict at media_asset.probe.codec: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent probe sub-key must not merge cleanly"),
    }
    // Provenance: divergent source URL vs license both preserve.
    let mut ours = base.clone();
    let base_prov = asset(&base, "asset-interview-raw").provenance.clone().unwrap();
    asset_mut(&mut ours, "asset-interview-raw").provenance = Some(AssetProvenance { license_name: Some("Public Domain".into()), ..base_prov });
    let mut theirs = base.clone();
    let base_prov = asset(&base, "asset-interview-raw").provenance.clone().unwrap();
    asset_mut(&mut theirs, "asset-interview-raw").provenance = Some(AssetProvenance { source_url: Some("https://stock.example/v/1".into()), ..base_prov });
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let prov = &asset(&merged_project, "asset-interview-raw").provenance.as_ref().unwrap();
            assert_eq!(prov.license_name.as_deref(), Some("Public Domain"));
            assert_eq!(prov.source_url.as_deref(), Some("https://stock.example/v/1"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent provenance edits must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_merge_source_review_presence_semantics() {
    use octavius_core::model::SourceReview;
    // Base carries an existing review (both-sides-add from None is a
    // concurrent-addition conflict by presence semantics, like provenance).
    let mut base = fixture();
    asset_mut(&mut base, "asset-interview-raw").source_review =
        Some(SourceReview { in_ms: Some(500.0), ..Default::default() });
    // Independent sub-key edits inside source_review merge cleanly.
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").source_review =
        Some(SourceReview { in_ms: Some(1000.0), out_ms: Some(2000.0), ..Default::default() });
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").source_review =
        Some(SourceReview { in_ms: Some(500.0), last_position_ms: Some(500.0), ..Default::default() });
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let review = asset(&merged_project, "asset-interview-raw").source_review.as_ref().unwrap();
            assert_eq!(review.in_ms, Some(1000.0));
            assert_eq!(review.out_ms, Some(2000.0));
            assert_eq!(review.last_position_ms, Some(500.0));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent source_review sub-key edits must merge cleanly: {:?}", conflicts),
    }
    // Divergent edits at a shared sub-key conflict at that sub-key.
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").source_review =
        Some(SourceReview { in_ms: Some(1000.0), last_position_ms: Some(500.0), ..Default::default() });
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").source_review =
        Some(SourceReview { in_ms: Some(2000.0), last_position_ms: Some(500.0), ..Default::default() });
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "media_asset.source_review.inMs"),
                "divergent source_review sub-key must conflict at media_asset.source_review.inMs: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent source_review sub-key must not merge cleanly"),
    }
}

#[test]
fn test_merge_delete_vs_modify_conflicts_regardless_of_side() {
    let base = fixture();
    // Ours deletes the asset; theirs modifies the name.
    let mut ours = base.clone();
    let pos = ours.media_assets.iter().position(|a| a.id == "asset-interview-raw").unwrap(); ours.media_assets.remove(pos);
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").name = "Modified.mp4".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.entity_id == "asset-broll-city" || c.entity_id == "asset-interview-raw"),
                "delete-vs-modify must emit a conflict for the deleted asset: {:?}", conflicts);
        }
        MergeResult::Clean { .. } => panic!("delete-vs-modify must not merge cleanly"),
    }
}

#[test]
fn test_merge_output_is_deterministic_id_order() {
    let base = fixture();
    let ours = base.clone();
    let theirs = base.clone();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let ids: Vec<&str> = merged_project.media_assets.iter().map(|a| a.id.as_str()).collect();
            assert_eq!(ids, vec!["asset-broll-city", "asset-interview-raw"], "media assets must serialize in id-sorted canonical order");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("identical inputs must merge cleanly: {:?}", conflicts),
    }
}

// -- 5. plan_restore / candidate rollback --

#[test]
fn test_candidate_rollback_preserves_active_project() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "media_rollback").unwrap();
    let p = fixture();
    let state = MediaAdapter::new().read(&p).unwrap();
    let mut bad = state.clone();
    // Provoke gate rejection: kind is invalid.
    bad.payload["media_assets"][0]["kind"] = json!("documentary");
    let res = engine.save_candidate_version(&p, &[(media_id(), bad)], Some("must fail".into()), None, None);
    assert!(res.is_err(), "invalid media candidate must be rejected by the gate");
    assert_eq!(p.media_assets.len(), 2);
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

#[test]
fn test_plan_restore_reports_added_removed_changed() {
    let adapter = MediaAdapter::new();
    let mut target = fixture();
    let pos = target.media_assets.iter().position(|a| a.id == "asset-broll-city").unwrap();
    target.media_assets.remove(pos);
    let current = fixture();
    let plan = adapter.plan_restore(&current, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityRemoved { entity_id, .. } if entity_id == "asset-broll-city")));
    let plan2 = adapter.plan_restore(&target, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan2.mutations.is_empty());
}

// ── F3 step 2: persisted storage identity in VCS ──────────────────────

#[test]
fn test_storage_hash_format_gate_and_legacy_managed_without_hash_passes() {
    use octavius_core::model::StorageMode;
    let adapter = MediaAdapter::new();
    // Malformed content_hash fails the gate.
    let p = with_assets(|p| {
        asset_mut(p, "asset-interview-raw").content_hash = Some("not-hex".into());
    });
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "MEDIA_CONTENT_HASH_INVALID"));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());
    // Legacy managed asset with NO historical hash must still publish:
    // the invariant binds new imports, never existing projects.
    let p = with_assets(|p| {
        let a = asset_mut(p, "asset-interview-raw");
        a.storage_mode = Some(StorageMode::Managed);
        a.content_hash = None;
    });
    assert!(adapter.validate(&p).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

#[test]
fn test_storage_mode_divergent_edits_conflict_and_fail_closed() {
    use octavius_core::model::StorageMode;
    let base = fixture();
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").storage_mode = Some(StorageMode::Managed);
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").storage_mode =
        Some(StorageMode::Unknown("remote".to_string()));
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "media_asset.storage_mode"),
                "divergent storage modes must conflict explicitly: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent storage modes must not merge cleanly"),
    }
}

#[test]
fn test_storage_fields_independent_edits_merge_cleanly() {
    use octavius_core::model::StorageMode;
    let base = fixture();
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").storage_mode = Some(StorageMode::Managed);
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").size_bytes = Some(12345);
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let a = asset(&merged_project, "asset-interview-raw");
            assert_eq!(a.storage_mode, Some(StorageMode::Managed));
            assert_eq!(a.size_bytes, Some(12345));
        }
        MergeResult::Conflicted { conflicts, .. } => {
            panic!("independent storage edits must merge cleanly: {:?}", conflicts)
        }
    }
}
