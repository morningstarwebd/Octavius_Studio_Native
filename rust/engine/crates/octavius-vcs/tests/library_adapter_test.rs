//! Phase 3 - Item 15 (Library folders/uploads): adapter contract, validation, gate, merge.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{Project, ProjectFolder, UploadType, UploadedFile};
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::schema::library_schema::LIBRARY_SCHEMA;
use octavius_vcs::{
    create_core_subsystem_registry, LibraryAdapter, MergeResult, SubsystemAdapter, SubsystemId,
    ViolationSeverity,
};
use serde_json::json;
use tempfile::tempdir;

fn library_id() -> SubsystemId { SubsystemId::new("library") }

fn fixture_with_library(tag: &str) -> Project {
    let mut p = create_test_project(tag);
    p.folders.push(ProjectFolder { id: "folder-custom".into(), name: "Custom".into(), created_at: 1_700_000_000_000 });
    p.uploads.push(UploadedFile {
        id: "upload-a".into(), file_name: "b-roll.mp4".into(), file_path: "/media/broll.mp4".into(),
        file_size: 1234, content_type: "video/mp4".into(), upload_type: UploadType::Video,
        object_url: "file:///media/broll.mp4".into(), status: "completed".into(), progress: 1.0,
        created_at: 1_700_000_000_500, duration: Some(12.0), width: Some(1920), height: Some(1080),
        fps: Some(30.0), color: None, folder_id: Some("folder-custom".into()),
        probe: None, persist_status: None, asset_ref: None, decode_strategy: None,
        native_path: Some("/media/broll.mp4".into()), source_url: None,
    });
    p
}

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_library_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&library_id()), "library adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&library_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec![
        "project.folders", "project.uploads", "folder.name", "folder.created_at",
        "upload.file_name", "upload.file_path", "upload.file_size", "upload.content_type",
        "upload.type", "upload.object_url", "upload.status", "upload.progress", "upload.created_at",
        "upload.duration", "upload.width", "upload.height", "upload.fps", "upload.color",
        "upload.folder_id", "upload.probe", "upload.persist_status", "upload.asset_ref",
        "upload.decode_strategy", "upload.native_path", "upload.source_url",
    ]);
    assert_eq!(LIBRARY_SCHEMA.len(), 25);
}

#[test]
fn test_library_owns_no_media_font_or_text_paths() {
    let owned: Vec<&str> = LibraryAdapter::new().schema().iter().map(|s| s.path).collect();
    for forbidden in ["project.media_assets", "media_asset.name", "project.fonts", "font.name", "clip.details.fontFamily", "project.assets"] {
        assert!(!owned.contains(&forbidden), "LibraryAdapter must not own {}", forbidden);
    }
}

// -- 2. Read --

#[test]
fn test_read_surfaces_folders_and_uploads_sorted() {
    let adapter = LibraryAdapter::new();
    let p = fixture_with_library("library_read");
    let state = adapter.read(&p).unwrap();
    assert_eq!(state.payload["folders"].as_array().unwrap().len(), 1);
    assert_eq!(state.payload["uploads"].as_array().unwrap().len(), 1);
    assert_eq!(state.payload["uploads"][0]["id"], json!("upload-a"));
}

// -- 3. Validation rules + gate --

#[test]
fn test_library_validation_and_gate() {
    let adapter = LibraryAdapter::new();
    let base = fixture_with_library("library_gate");
    assert!(adapter.validate(&base).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&base).is_ok());

    // DANGLING folder reference
    let mut p = base.clone();
    p.uploads[0].folder_id = Some("folder-missing".into());
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "LIBRARY_FOLDER_REFERENCE_DANGLING" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // DANGLING asset reference
    let mut p = base.clone();
    p.uploads[0].asset_ref = Some("asset-missing".into());
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "LIBRARY_ASSET_REFERENCE_DANGLING" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // DUPLICATE upload id
    let mut p = base.clone();
    let dup = p.uploads[0].clone();
    p.uploads.push(dup);
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "LIBRARY_UPLOAD_DUPLICATE"));

    // EMPTY folder name
    let mut p = base.clone();
    p.folders[0].name = "   ".into();
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "LIBRARY_FOLDER_NAME_EMPTY"));

    // PROGRESS NaN
    let mut p = base.clone();
    p.uploads[0].progress = f64::NAN;
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "LIBRARY_UPLOAD_PROGRESS_INVALID"));

    // DANGLING folder (its uploads) also trip the relationships arm at the gate —
    // deleting a folder with live uploads fails publication outright.
    let mut p = base.clone();
    p.folders.clear();
    assert!(VcsOperations::validate_publication_gate(&p).is_err());
}

// -- 4. Merge semantics --

#[test]
fn test_merge_independent_library_edits_merge_cleanly() {
    let base = fixture_with_library("library_merge");
    let mut ours = base.clone();
    ours.folders[0].name = "Custom Renamed".into();
    let mut theirs = base.clone();
    theirs.uploads[0].status = "failed".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.folders[0].name, "Custom Renamed");
            assert_eq!(merged_project.uploads[0].status, "failed");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent library edits must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_merge_divergent_same_field_conflicts_typed() {
    let base = fixture_with_library("library_conflict");
    let mut ours = base.clone();
    ours.uploads[0].file_name = "ours.mp4".into();
    let mut theirs = base.clone();
    theirs.uploads[0].file_name = "theirs.mp4".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.path == "upload.file_name"),
                "divergent upload.file_name must conflict at upload.file_name: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
            assert_eq!(partial_project.uploads[0].file_name, "ours.mp4");
        }
        MergeResult::Clean { .. } => panic!("divergent same-field edits must not merge cleanly"),
    }
}

#[test]
fn test_merge_delete_vs_modify_conflicts_fail_closed_both_directions() {
    let base = fixture_with_library("library_delete");
    // ours deletes the folder, theirs modifies it
    let mut ours = base.clone();
    ours.folders.clear();
    let mut theirs = base.clone();
    theirs.folders[0].name = "Modified".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.entity_type == "folder" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must raise ModifiedDeleted on folder: {:?}", conflicts);
        }
        MergeResult::Clean { .. } => panic!("delete-vs-modify must not merge cleanly"),
    }
    // reverse: ours modifies, theirs deletes the upload
    let mut ours = base.clone();
    ours.uploads[0].status = "uploading".into();
    let mut theirs = base.clone();
    theirs.uploads.clear();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.entity_type == "upload" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted));
        }
        MergeResult::Clean { .. } => panic!("modify-vs-delete must not merge cleanly"),
    }
}

// -- 5. Dependencies & rollback --

#[test]
fn test_dependencies_emit_upload_and_asset_ref_kinds() {
    let adapter = LibraryAdapter::new();
    let mut p = fixture_with_library("library_deps");
    p.uploads[0].asset_ref = Some("asset-broll-city".into());
    let deps = adapter.dependencies(&p).unwrap();
    assert!(deps.iter().any(|d| d.kind == octavius_vcs::DependencyKind::Custom("upload".to_string()) && d.id == "upload-a"));
    assert!(deps.iter().any(|d| d.kind == octavius_vcs::DependencyKind::MediaAsset && d.id == "asset-broll-city"));
}

#[test]
fn test_candidate_rollback_rejects_dangling_folder_and_preserves_state() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "library_rollback").unwrap();
    let p = fixture_with_library("library_rollback");
    let state = LibraryAdapter::new().read(&p).unwrap();
    let mut bad = state.clone();
    bad.payload["uploads"].as_array_mut().unwrap()[0]["folderId"] = json!("folder-missing");
    let res = engine.save_candidate_version(&p, &[(library_id(), bad)], Some("must fail".into()), None, None);
    assert!(res.is_err());
    let sub = res.err().unwrap().to_string();
    assert!(sub.contains("LIBRARY_FOLDER_REFERENCE_DANGLING"), "expected LIBRARY_FOLDER_REFERENCE_DANGLING evidence, got: {}", sub);
    assert_eq!(p.uploads[0].folder_id.as_deref(), Some("folder-custom"));
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

#[test]
fn test_save_candidate_version_rejects_dangling_asset_ref() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "library_asset_ref_rollback").unwrap();
    let p = fixture_with_library("library_asset_ref_rollback");
    let state = LibraryAdapter::new().read(&p).unwrap();
    let mut bad = state.clone();
    bad.payload["uploads"].as_array_mut().unwrap()[0]["assetRef"] = json!("asset-missing");
    let res = engine.save_candidate_version(&p, &[(library_id(), bad)], Some("must fail".into()), None, None);
    assert!(res.is_err());
    let sub = res.err().unwrap().to_string();
    assert!(sub.contains("LIBRARY_ASSET_REFERENCE_DANGLING"), "expected LIBRARY_ASSET_REFERENCE_DANGLING evidence, got: {}", sub);
    assert_eq!(p.uploads[0].asset_ref, None, "rejected candidate must not touch the active project");
}

#[test]
fn test_plan_restore_reports_added_removed_changed() {
    let adapter = LibraryAdapter::new();
    let mut target = fixture_with_library("library_restore");
    target.uploads.remove(0);
    let current = fixture_with_library("library_restore");
    let plan = adapter.plan_restore(&current, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityRemoved { entity_id, .. } if entity_id == "upload-a")));
    let plan2 = adapter.plan_restore(&target, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan2.mutations.is_empty());
}
