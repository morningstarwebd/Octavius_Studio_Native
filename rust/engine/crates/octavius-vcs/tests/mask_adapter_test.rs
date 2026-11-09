//! Phase 3 - Item 6 (Masks): adapter contract, ownership, validation, gate.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::schema::mask_schema::MASK_SCHEMA;
use octavius_vcs::operations::VcsOperations;
use octavius_vcs::{create_core_subsystem_registry, MaskAdapter, SubsystemAdapter,
    SubsystemId, SubsystemState};
use serde_json::json;
use tempfile::tempdir;

const CLIP: &str = "clip-video-interview-1";

fn mask_id() -> SubsystemId { SubsystemId::new("mask") }

fn fixture_view(p: &Project) -> Project { p.clone() }

fn edited(base: &Project, edit: impl Fn(&mut Project)) -> Project {
    let mut p = base.clone();
    edit(&mut p);
    p
}

fn registry_state(p: &Project) -> SubsystemState {
    MaskAdapter::new().read(p).unwrap()
}

// -- 1. Canonical registry & ownership --

#[test]
fn test_canonical_registry_registers_mask_adapter() {
    let reg = create_core_subsystem_registry();
    assert!(reg.adapters().contains_key(&mask_id()), "mask adapter must be registered in the canonical factory");
    assert_eq!(reg.adapters().len(), 17, "project, sequence, track, clip, clip-transform, effect, keyframe, mask, transition, audio, caption, text, color-grading, media, markers, fonts, library");
    let mut seen = std::collections::HashSet::new();
    for adapter in reg.adapters().values() {
        for path in adapter.schema().iter().map(|s| s.path) {
            assert!(seen.insert(path), "duplicate schema ownership across registry: {}", path);
        }
    }
    let paths: Vec<&str> = reg.adapters()[&mask_id()].schema().iter().map(|p| p.path).collect();
    assert_eq!(paths, vec!["clip.details.masks.masks", "clip.details.maskAssets.assets", "clip.is_rotoscope_subject", "clip.rotoscope_source_track_id", "clip.rotoscope_matte_set_id", "clip.rotoscope_matte_version", "clip.rotoscope_matte_quality"]);
    assert_eq!(MASK_SCHEMA.len(), 7);
}

// -- 2. Read defaults & backward compatibility (legacy free-from-mask projects) --

#[test]
fn test_read_defaults_and_legacy_clip_without_masks() {
    let adapter = MaskAdapter::new();
    let state = adapter.read(&create_test_project("read_defaults")).unwrap();
    let clip = &state.payload["clips"][CLIP];
    assert_eq!(clip["masks"], json!({ "masks": [] }));
    assert_eq!(clip["maskAssets"], json!({ "assets": [] }));
    assert_eq!(clip["rotoscope"]["is_rotoscope_subject"], true); // fixture clips carry rotoscope
    let violations = adapter.validate(&create_test_project("legacy_empty")).unwrap();
    assert!(violations.is_empty(), "legacy clip without masks must validate clean: {:?}", violations.iter().map(|v| &v.code).collect::<Vec<_>>());
}

// -- 3. Diff --

#[test]
fn test_diff_reports_mask_changes() {
    let adapter = MaskAdapter::new();
    let p0 = create_test_project("diff_base");
    let p1 = edited(&p0, |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "centerX": 50.0, "centerY": 50.0, "radiusX": 40.0, "radiusY": 30.0, "feather": 10.0, "opacity": 0.8}]});
    });
    let changes = adapter.diff(&adapter.read(&p0).unwrap(), &adapter.read(&p1).unwrap()).unwrap();
    assert!(changes.iter().any(|c| c.path == "clip.details.masks.masks"),
        "mask bag edit must be reported: {:?}", changes.iter().map(|c| &c.path).collect::<Vec<_>>());
}

// -- 4. Validation --

#[test]
fn test_validate_rejects_invalid_masks_and_assets() {
    let adapter = MaskAdapter::new();
    // Out-of-range feather.
    let p = edited(&create_test_project("bad_feather"), |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 150.0, "opacity": 1.0}]});
    });
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "MASK_FEATHER_OUT_OF_RANGE"),
        "feather out of [0,100] must be rejected: {:?}", violations.iter().map(|v| &v.code).collect::<Vec<_>>());

    // Dangling maskAssetId.
    let p = edited(&create_test_project("dangling"), |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 5.0, "opacity": 1.0, "maskAssetId": "nonexistent"}]});
    });
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "MASK_DANGLING_ASSET_REF"));

    // Duplicate mask ids.
    let p = edited(&create_test_project("dup_ids"), |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [
            {"id": "m1", "type": "oval", "feather": 5.0, "opacity": 1.0},
            {"id": "m1", "type": "rect", "feather": 5.0, "opacity": 1.0}
        ]});
    });
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "MASK_DUPLICATE_ID"));

    // Invalid type enum.
    let p = edited(&create_test_project("bad_type"), |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "star", "feather": 5.0, "opacity": 1.0}]});
    });
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().any(|v| v.code == "MASK_TYPE_INVALID"));

    // Valid mask passes.
    let p = edited(&create_test_project("valid"), |p| {
        p.clips.get_mut(CLIP).unwrap().details["maskAssets"] = json!({"assets": [{"id": "asset-1", "type": "bitmap", "path": "a.png"}]});
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 50.0, "opacity": 0.5, "maskAssetId": "asset-1", "enabled": true}]});
    });
    let violations = adapter.validate(&p).unwrap();
    assert!(violations.iter().all(|v| v.severity != octavius_vcs::ViolationSeverity::Error),
        "valid mask must produce no errors: {:?}", violations.iter().map(|v| &v.code).collect::<Vec<_>>());
    assert!(VcsOperations::validate_publication_gate(&p).is_ok());
}

// -- 5. Candidate rollback preserves active project --

#[test]
fn test_candidate_rollback_preserves_active_project() {
    let dir = tempdir().unwrap();
    let engine = octavius_vcs::VcsEngine::open_or_init(dir.path(), "mask_candidate_rollback").unwrap();
    let p = create_test_project("candidate_rollback");
    let prior_masks = p.clips[CLIP].details.get("masks").cloned();

    let mut bad_state = registry_state(&p);
    bad_state.payload["clips"][CLIP]["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 999.0, "opacity": 1.0}]});
    let res = engine.save_candidate_version(&p, &[(mask_id(), bad_state)], Some("should fail".into()), None, None);
    assert!(res.is_err(), "invalid mask candidate must not publish");
    assert_eq!(p.clips[CLIP].details.get("masks").cloned(), prior_masks, "active project must be untouched");
    assert_eq!(engine.repo.get_head_branch().unwrap().head_commit_id, None);
}

// -- 8. F-4: adapter-level mask merge must honor deletions and flag divergent
// both-adds (no silent ours-wins, no one-sided delete discarded).

#[test]
fn test_mask_merge_honors_one_sided_delete_and_conflicts_on_divergent_adds() {
    let adapter = MaskAdapter::new();
    // Base carries residue on CLIP; ours deletes it; theirs leaves it unchanged.
    let mut base = create_test_project("mask_merge_delete");
    base.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 10.0, "opacity": 1.0}]});
    let mut ours = base.clone();
    ours.clips.get_mut(CLIP).unwrap().details.as_object_mut().unwrap().remove("masks");
    let theirs = base.clone();
    let outcome = adapter.merge(&adapter.read(&base).unwrap(), &adapter.read(&ours).unwrap(), &adapter.read(&theirs).unwrap()).unwrap();
    let state = match outcome {
        octavius_vcs::MergeOutcome::Merged(s) => s,
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => panic!("one-sided mask-bag delete with unchanged theirs must merge cleanly; got conflicts: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>()),
    };
    let clip = state.payload["clips"].get(CLIP);
    let bag_empty = clip.map(|c| c["masks"]["masks"].as_array().map(|a| a.is_empty()).unwrap_or(true)).unwrap_or(true);
    assert!(bag_empty, "one-sided delete of the mask bag must be honoured (got: {})", state.payload);

    // Divergent same-id mask added on both branches -> typed conflict.
    let mut b2 = create_test_project("mask_merge_conflict");
    b2.clips.get_mut(CLIP).unwrap().details = json!({});
    let mut o2 = b2.clone();
    o2.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "mN", "type": "oval", "feather": 5.0, "opacity": 1.0}]});
    let mut t2 = b2.clone();
    t2.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "mN", "type": "rect", "feather": 90.0, "opacity": 0.5}]});
    let outcome = adapter.merge(&adapter.read(&b2).unwrap(), &adapter.read(&o2).unwrap(), &adapter.read(&t2).unwrap()).unwrap();
    match outcome {
        octavius_vcs::MergeOutcome::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path.contains("mN")), "divergent both-added mask must conflict at the mask id path: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        octavius_vcs::MergeOutcome::Merged(_) => panic!("divergent both-added mask must not merge cleanly"),
    }
}

// -- 9. F-14: write rejects malformed rotoscope provenance instead of silently
// truncating/coercing it.

#[test]
fn test_write_rejects_malformed_rotoscope_shapes() {
    let adapter = MaskAdapter::new();
    let fixture = create_test_project("mask_write_strict");
    // Non-integer rotoscope_matte_version (2.9 must NOT truncate to 2).
    let mut bad = registry_state(&fixture);
    bad.payload["clips"][CLIP] = json!({"rotoscope": {"rotoscope_matte_version": 2.9}});
    let mut candidate = create_test_project("mask_write_strict_target");
    let err = adapter.write(&mut candidate, &bad).unwrap_err();
    assert!(err.to_string().contains("rotoscope_matte_version"), "non-integer matte version must fail closed: {}", err);

    // Non-string rotoscope_source_track_id.
    let mut bad2 = registry_state(&fixture);
    bad2.payload["clips"][CLIP] = json!({"rotoscope": {"rotoscope_source_track_id": 42}});
    let mut candidate2 = create_test_project("mask_write_strict_target_2");
    let err2 = adapter.write(&mut candidate2, &bad2).unwrap_err();
    assert!(err2.to_string().contains("rotoscope_source_track_id"), "non-string track id must fail closed: {}", err2);

    // Non-boolean is_rotoscope_subject.
    let mut bad3 = registry_state(&fixture);
    bad3.payload["clips"][CLIP] = json!({"rotoscope": {"is_rotoscope_subject": "yes"}});
    let mut candidate3 = create_test_project("mask_write_strict_target_3");
    let err3 = adapter.write(&mut candidate3, &bad3).unwrap_err();
    assert!(err3.to_string().contains("is_rotoscope_subject"), "non-boolean subject flag must fail closed: {}", err3);
}

// -- 6. Publication gate blocks invalid masks --

#[test]
fn test_publication_gate_rejects_invalid_mask() {
    let p = edited(&create_test_project("gate_mask"), |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 150.0, "opacity": 1.0}]});
    });
    let err = VcsOperations::validate_publication_gate(&p).unwrap_err();
    assert!(err.to_string().contains("MASK_FEATHER_OUT_OF_RANGE"), "gate error must identify the mask code: {}", err);
}

// -- 7. plan_restore reports entity additions --

#[test]
fn test_plan_restore_reports_added_mask_entity() {
    let adapter = MaskAdapter::new();
    let target_project = edited(&create_test_project("restore_target"), |p| {
        p.clips.get_mut(CLIP).unwrap().details["maskAssets"] = json!({"assets": [{"id": "asset-1", "type": "bitmap"}]});
    });
    let target_state = adapter.read(&target_project).unwrap();
    let current = create_test_project("restore_current");
    let plan = adapter.plan_restore(&current, &target_state).unwrap();
    assert!(!plan.mutations.is_empty(), "plan_restore must report mutations for added assets");
}

// -- 8. Rotoscope provenance round-trips --

#[test]
fn test_rotoscope_provenance_round_trips_through_write() {
    let adapter = MaskAdapter::new();
    let target_project = edited(&create_test_project("rot_target"), |p| {
        p.clips.get_mut(CLIP).unwrap().rotoscope_matte_version = Some(3);
        p.clips.get_mut(CLIP).unwrap().is_rotoscope_subject = true;
    });
    let state = adapter.read(&target_project).unwrap();
    let mut candidate = create_test_project("rot_candidate").clone();
    adapter.write(&mut candidate, &state).unwrap();
    assert_eq!(candidate.clips[CLIP].rotoscope_matte_version, Some(3));
    assert_eq!(candidate.clips[CLIP].is_rotoscope_subject, true);
}
