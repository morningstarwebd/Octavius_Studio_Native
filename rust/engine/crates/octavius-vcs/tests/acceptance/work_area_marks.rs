//! Persistent work-area marks (ui.markIn, ui.markOut) lifecycle tests (§5.1, §5.4, §15.2).

use octavius_core::fixtures::create_test_project;
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::three_way_merge_accumulate;
use octavius_vcs::VcsEngine;
use tempfile::tempdir;

#[test]
fn test_work_area_marks_survive_commit_restore_restart() {
    let temp_dir = tempdir().expect("Failed to create temporary directory");
    let proj_dir = temp_dir.path();
    let proj_id = "proj-work-area-marks";

    let engine = VcsEngine::open_or_init(proj_dir, proj_id).unwrap();

    let mut project = create_test_project("Work Area Marks Test");
    project.id = proj_id.to_string();
    project.ui.mark_in = Some(1250.0);
    project.ui.mark_out = Some(9750.0);

    // Save initial version
    let save_v1 = engine
        .save_version(&project, Some("Initial marks set".to_string()), None, None)
        .unwrap();

    // Reopen and preview
    let previewed = engine.preview_version(&save_v1.commit_id).unwrap();
    assert_eq!(previewed.ui.mark_in, Some(1250.0));
    assert_eq!(previewed.ui.mark_out, Some(9750.0));

    // Restart repository engine from disk
    drop(engine);
    let restarted_engine = VcsEngine::open_or_init(proj_dir, proj_id).unwrap();
    let restored = restarted_engine.preview_version(&save_v1.commit_id).unwrap();
    assert_eq!(restored.ui.mark_in, Some(1250.0));
    assert_eq!(restored.ui.mark_out, Some(9750.0));
}

#[test]
fn test_work_area_marks_three_way_merge_clean_and_conflict() {
    let mut base = create_test_project("Base Marks");
    base.ui.mark_in = Some(1000.0);
    base.ui.mark_out = Some(8000.0);

    // One-sided modification on ours
    let mut ours = base.clone();
    ours.ui.mark_in = Some(2000.0);

    let theirs = base.clone();

    let clean_res = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(clean_res.conflicts.is_empty(), "One-sided mark edit must merge cleanly");
    assert_eq!(clean_res.merged.ui.mark_in, Some(2000.0));
    assert_eq!(clean_res.merged.ui.mark_out, Some(8000.0));

    // Simultaneous divergent edit on both sides
    let mut theirs_divergent = base.clone();
    theirs_divergent.ui.mark_in = Some(3500.0);

    let conflict_res = three_way_merge_accumulate(&base, &ours, &theirs_divergent);
    assert!(!conflict_res.conflicts.is_empty());
    assert!(conflict_res.conflicts.iter().any(|c| c.path == "ui.markIn" && c.kind == ConflictKind::ScalarDivergence));
}
