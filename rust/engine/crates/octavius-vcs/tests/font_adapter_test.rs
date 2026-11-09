//! Phase 3 - Item 14 (Fonts): adapter contract, validation, gate, merge.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{FontData, Project};
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::schema::fonts_schema::FONTS_SCHEMA;
use octavius_vcs::{
    create_core_subsystem_registry, FontAdapter, MergeResult, SubsystemAdapter, SubsystemId,
    ViolationSeverity,
};
use serde_json::json;
use tempfile::tempdir;

fn fonts_id() -> SubsystemId { SubsystemId::new("fonts") }

fn fixture_with_font() -> Project {
    let mut p = create_test_project("font_fixture");
    p.fonts.push(FontData {
        name: "Bebas Neue".into(), post_script_name: "BebasNeue-Regular".into(),
        url: Some("https://fonts.example.test/bebasneue-regular.woff2".into()),
        category: Some("sans-serif".into()), preview: None,
    });
    p
}

// -- 1. Registry & ownership --

#[test]
fn test_canonical_registry_registers_font_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&fonts_id()), "fonts adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&fonts_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec![
        "project.fonts", "font.name", "font.post_script_name", "font.url", "font.category", "font.preview",
    ]);
    assert_eq!(FONTS_SCHEMA.len(), 6);
}

#[test]
fn test_fonts_owns_no_text_or_caption_paths() {
    let owned: Vec<&str> = FontAdapter::new().schema().iter().map(|s| s.path).collect();
    for forbidden in ["clip.details.fontFamily", "clip.details.fontUrl", "clip.details.text", "project.markers"] {
        assert!(!owned.contains(&forbidden), "FontAdapter must not own {}", forbidden);
    }
}

// -- 2. Read --

#[test]
fn test_read_surfaces_registry_sorted() {
    let adapter = FontAdapter::new();
    let mut p = fixture_with_font();
    p.fonts.push(FontData {
        name: "Archivo".into(), post_script_name: "Archivo-Regular".into(),
        url: None, category: Some("sans-serif".into()), preview: None,
    });
    let state = adapter.read(&p).unwrap();
    let arr = state.payload["fonts"].as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["postScriptName"], json!("Archivo-Regular"), "registry output must serialize sorted");
    assert_eq!(arr[1]["postScriptName"], json!("BebasNeue-Regular"));
}

// -- 3. Validation rules + gate --

#[test]
fn test_font_validation_and_gate() {
    let adapter = FontAdapter::new();
    let base = fixture_with_font();
    assert!(adapter.validate(&base).unwrap().is_empty());
    assert!(VcsOperations::validate_publication_gate(&base).is_ok());

    // DUPLICATE face
    let mut p = base.clone();
    let dup = p.fonts[0].clone();
    p.fonts.push(dup);
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "FONT_FACE_DUPLICATE" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());

    // FAMILY EMPTY
    let mut p = base.clone();
    p.fonts[0].name = "   ".into();
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "FONT_FAMILY_EMPTY"));

    // FACE EMPTY
    let mut p = base.clone();
    p.fonts[0].post_script_name = "".into();
    assert!(adapter.validate(&p).unwrap().iter().any(|v| v.code == "FONT_FACE_EMPTY"));

    // URL EMPTY
    let mut p = base.clone();
    p.fonts[0].url = Some("   ".into());
    let v = adapter.validate(&p).unwrap();
    assert!(v.iter().any(|v| v.code == "FONT_URL_INVALID" && v.severity == ViolationSeverity::Error));
    assert!(VcsOperations::validate_publication_gate(&p).is_err());
}

// -- 4. Merge semantics --

#[test]
fn test_merge_independent_font_edits_merge_cleanly() {
    let base = fixture_with_font();
    let mut ours = base.clone();
    ours.fonts[0].category = Some("display".into());
    let mut theirs = base.clone();
    theirs.fonts[0].preview = Some("preview.png".into());
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.fonts[0].category.as_deref(), Some("display"));
            assert_eq!(merged_project.fonts[0].preview.as_deref(), Some("preview.png"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent font edits must merge cleanly: {:?}", conflicts),
    }
}

#[test]
fn test_merge_divergent_same_field_conflicts_typed() {
    let base = fixture_with_font();
    let mut ours = base.clone();
    ours.fonts[0].url = Some("https://ours.example.test/f.woff2".into());
    let mut theirs = base.clone();
    theirs.fonts[0].url = Some("https://theirs.example.test/f.woff2".into());
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.path == "font.url"),
                "divergent url edits must conflict at font.url: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
            assert_eq!(partial_project.fonts[0].url.as_deref(), Some("https://ours.example.test/f.woff2"));
        }
        MergeResult::Clean { .. } => panic!("divergent same-field edits must not merge cleanly"),
    }
}

#[test]
fn test_merge_delete_vs_modify_conflicts_fail_closed_both_directions() {
    let base = fixture_with_font();
    // ours deletes, theirs modifies
    let mut ours = base.clone();
    ours.fonts.clear();
    let mut theirs = base.clone();
    theirs.fonts[0].name = "Bebas Neue 2".into();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.entity_id == "BebasNeue-Regular" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must raise ModifiedDeleted: {:?}", conflicts);
        }
        MergeResult::Clean { .. } => panic!("delete-vs-modify must not merge cleanly"),
    }
    // reverse: ours modifies, theirs deletes
    let mut ours = base.clone();
    ours.fonts[0].name = "Ours".into();
    let mut theirs = base.clone();
    theirs.fonts.clear();
    match octavius_vcs::merge::three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.entity_id == "BebasNeue-Regular" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted));
        }
        MergeResult::Clean { .. } => panic!("modify-vs-delete must not merge cleanly"),
    }
}

// -- 5. Dependencies & rollback --

#[test]
fn test_dependencies_emit_font_kind_per_registry_entry() {
    let adapter = FontAdapter::new();
    let p = fixture_with_font();
    let deps = adapter.dependencies(&p).unwrap();
    assert_eq!(deps.len(), 1);
    assert_eq!(deps[0].kind, octavius_vcs::DependencyKind::Font);
    assert_eq!(deps[0].id, "BebasNeue-Regular");
    assert_eq!(deps[0].path_or_uri, "https://fonts.example.test/bebasneue-regular.woff2");
    assert!(deps[0].required);
}

#[test]
fn test_save_candidate_version_rejects_duplicate_face() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "font_dup_rollback").unwrap();
    let p = fixture_with_font();
    let state = FontAdapter::new().read(&p).unwrap();
    let mut bad = state.clone();
    let dup = bad.payload["fonts"].as_array().unwrap()[0].clone();
    bad.payload["fonts"].as_array_mut().unwrap().push(dup);
    let res = engine.save_candidate_version(&p, &[(fonts_id(), bad)], Some("must fail".into()), None, None);
    assert!(res.is_err(), "duplicate face must be rejected at the publication gate");
    let sub = res.err().unwrap().to_string();
    assert!(sub.contains("FONT_FACE_DUPLICATE"), "expected FONT_FACE_DUPLICATE evidence, got: {}", sub);
    assert_eq!(p.fonts.len(), 1, "rejected candidate must not touch the active project");
}

#[test]
fn test_candidate_rollback_rejects_invalid_font_and_preserves_state() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "font_rollback").unwrap();
    let p = fixture_with_font();
    let state = FontAdapter::new().read(&p).unwrap();
    let mut bad = state.clone();
    bad.payload["fonts"].as_array_mut().unwrap()[0]["postScriptName"] = json!("");
    let res = engine.save_candidate_version(&p, &[(fonts_id(), bad)], Some("must fail".into()), None, None);
    assert!(res.is_err());
    // Gate rejected: active project unchanged; HEAD unmoved.
    assert_eq!(p.fonts[0].post_script_name, "BebasNeue-Regular");
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

#[test]
fn test_plan_restore_reports_added_removed_changed() {
    let adapter = FontAdapter::new();
    let mut target = fixture_with_font();
    target.fonts.remove(0);
    let current = fixture_with_font();
    let plan = adapter.plan_restore(&current, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan.mutations.iter().any(|m| matches!(m, octavius_vcs::RestoreMutation::EntityRemoved { entity_id, .. } if entity_id == "BebasNeue-Regular")));
    let plan2 = adapter.plan_restore(&target, &adapter.read(&target).unwrap()).unwrap();
    assert!(plan2.mutations.is_empty());
}
