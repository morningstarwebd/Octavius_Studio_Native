//! Phase 3 remediation (Item 14, audit F-1): engine-lifecycle coverage for the
//! `font` conflict-resolution arm (`resolve_scope.rs`). In-memory arm-level
//! coverage lives in `resolution_inner_test.rs`; caption/grading analogues in
//! `resolution_scope_test.rs`.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::merge::{ConflictResolutionMap, ResolutionChoice};
use octavius_vcs::VcsEngine;
use serde_json::json;
use tempfile::tempdir;

fn font_fixture() -> Project {
    let mut p = create_test_project("resolution_font_fixture");
    p.fonts.push(octavius_core::model::FontData {
        name: "Bebas Neue".into(), post_script_name: "BebasNeue-Regular".into(),
        url: Some("https://fonts.example.test/bebas.woff2".into()),
        category: Some("sans-serif".into()), preview: None,
    });
    p
}

fn open_engine(dir: &std::path::Path) -> VcsEngine {
    VcsEngine::open_or_init(dir, "resolution_font_gate").unwrap()
}

fn combine(engine: &VcsEngine, source: &str, resolutions: Option<&ConflictResolutionMap>) -> octavius_vcs::CombineResult {
    engine.combine_branches(source, resolutions, None).unwrap()
}

#[test]
fn font_delete_vs_modify_keep_theirs_resurrects_and_reopen_matches() {
    let dir = tempdir().unwrap();
    let base = font_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    // Branch modifies the face; main deletes it.
    let branch = engine.create_branch("font-modify", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.fonts[0].category = Some("display".into());
    let theirs_commit = engine.save_version(&theirs, Some("modify font".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.fonts.clear();
    engine.save_version(&ours, Some("delete font".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("font delete-vs-modify must conflict"),
    };
    assert!(conflicts.iter().any(|c| c.entity_type == "font" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
        "expected ModifiedDeleted on entity_type font, got: {:?}", conflicts.iter().map(|c| (&c.entity_type, &c.path)).collect::<Vec<_>>());

    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => panic!("keep-theirs on font delete-vs-modify must publish; conflicts: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    };
    assert_eq!(merged.fonts.len(), 1);
    assert_eq!(merged.fonts[0].category.as_deref(), Some("display"), "KeepTheirs resurrects their modified face");
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.fonts.len(), 1);
    assert_eq!(reopened.fonts[0].category.as_deref(), Some("display"));
}

#[test]
fn font_divergent_name_keep_theirs_applies_and_reopen_matches() {
    let dir = tempdir().unwrap();
    let base = font_fixture();

    let engine = open_engine(dir.path());
    let main = engine.repo.get_head_branch().unwrap().id;
    let base_commit = engine.save_version(&base, Some("base".into()), None, None).unwrap();

    let branch = engine.create_branch("font-name", Some(base_commit.commit_id.clone()), None).unwrap();
    engine.switch_branch(&branch.id).unwrap();
    let mut theirs = base.clone();
    theirs.fonts[0].name = "Bebas Neue THEIRS".into();
    let theirs_commit = engine.save_version(&theirs, Some("their name".into()), None, None).unwrap();

    engine.switch_branch(&main).unwrap();
    let mut ours = base.clone();
    ours.fonts[0].name = "Bebas Neue OURS".into();
    engine.save_version(&ours, Some("main name".into()), None, None).unwrap();

    let conflict_res = combine(&engine, &theirs_commit.commit_id, None);
    let conflicts = match conflict_res {
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => conflicts,
        octavius_vcs::CombineResult::Success { .. } => panic!("divergent font name must conflict"),
    };
    assert!(conflicts.iter().any(|c| c.path == "font.name"),
        "expected conflict at font.name, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());

    let mut map = ConflictResolutionMap::default();
    for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
    let resolved_res = combine(&engine, &theirs_commit.commit_id, Some(&map));
    let merged = match resolved_res {
        octavius_vcs::CombineResult::Success { merged_project, .. } => merged_project,
        octavius_vcs::CombineResult::Conflict { conflicts, .. } => panic!("keep-theirs must publish; conflicts: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    };
    assert_eq!(merged.fonts[0].name, "Bebas Neue THEIRS");
    drop(engine);

    let engine2 = open_engine(dir.path());
    let reopened = engine2.load_active_project().unwrap();
    assert_eq!(reopened.fonts[0].name, "Bebas Neue THEIRS");
}
