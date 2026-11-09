//! Phase 3 - Item 6 (Masks): domain merge semantics for masks and mask assets.
//!
//! Domain merge extends `merge_clip_fields` (applied to both save and merge) to:
//! - merge identical independent mask additions (no conflict),
//! - raise explicit conflicts for both-changed arrays (failing closed, ours kept),
//! - raise explicit conflicts for delete-vs-modify (modified side kept),
//! - merge rotoscope provenance scalars by base-relative presence.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::merge::{three_way_merge, MergeResult};
use serde_json::json;

const CLIP: &str = "clip-video-interview-1";

fn edited(base: &Project, edit: impl Fn(&mut Project)) -> Project {
    let mut p = base.clone();
    edit(&mut p);
    p
}

// -- 1. Independent mask additions merge cleanly --

#[test]
fn test_independent_mask_additions_merge_cleanly() {
    let base = create_test_project("ind_mask_base");
    let ours = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "ours-mask", "type": "oval", "feather": 5.0, "opacity": 1.0}]});
    });
    let theirs = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "theirs-mask", "type": "rect", "feather": 5.0, "opacity": 1.0}]});
    });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let list = &merged_project.clips[CLIP].details["masks"]["masks"];
            let ids: Vec<&str> = list.as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
            assert!(ids.contains(&"ours-mask"), "ours' mask preserved: {:?}", ids);
            assert!(ids.contains(&"theirs-mask"), "theirs' mask preserved: {:?}", ids);
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent mask additions must merge cleanly: {:?}", conflicts),
    }
}

// -- 2. Same-mask divergent edits produce explicit conflicts --

#[test]
fn test_same_mask_divergent_edits_conflict() {
    let base = create_test_project("same_mask_base");
    let ours = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 5.0, "opacity": 1.0}]});
    });
    let theirs = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 50.0, "opacity": 1.0}]});
    });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path.starts_with("clip.details.masks")),
                "divergent same-mask edit must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent same-mask edits must not merge cleanly"),
    }
}

// -- 3. Mask delete-vs-modify conflict keeps modifier --

#[test]
fn test_mask_delete_vs_modify_conflicts_and_keeps_modifier() {
    let base = create_test_project("delmod_base");
    let stamped = json!({"masks": [{"id": "m1", "type": "oval", "feather": 5.0, "opacity": 0.5}]});
    let base = edited(&base, |p| { p.clips.get_mut(CLIP).unwrap().details["masks"] = stamped.clone(); });
    let ours = edited(&base, |p| { p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": []}); });
    let theirs = edited(&base, |p| { p.clips.get_mut(CLIP).unwrap().details["masks"] = json!({"masks": [{"id": "m1", "type": "oval", "feather": 30.0, "opacity": 0.9}]}); });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must conflict: {:?}", conflicts.iter().map(|c| (&c.kind, &c.path)).collect::<Vec<_>>());
            let ids: Vec<&str> = partial_project.clips[CLIP].details["masks"]["masks"]
                .as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
            assert!(ids.contains(&"m1"), "modifier's mask must be retained");
        }
        MergeResult::Clean { .. } => panic!("delete-vs-modify must not merge cleanly"),
    }
}

// -- 4. Rotoscope provenance merges one-sided edits cleanly --

#[test]
fn test_rotoscope_provenance_independent_edits_merge_cleanly() {
    let base = create_test_project("rot_base");
    let ours = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().rotoscope_matte_version = Some(7);
    });
    let theirs = base.clone();

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.clips[CLIP].rotoscope_matte_version, Some(7));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent rotoscope edit must merge cleanly: {:?}", conflicts),
    }
}

// -- 5. Divergent rotoscope version edits conflict --

#[test]
fn test_rotoscope_version_divergent_edits_conflict() {
    let base = create_test_project("rot_div_base");
    let ours = edited(&base, |p| { p.clips.get_mut(CLIP).unwrap().rotoscope_matte_version = Some(7); });
    let theirs = edited(&base, |p| { p.clips.get_mut(CLIP).unwrap().rotoscope_matte_version = Some(9); });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path.contains("rotoscope")),
                "divergent rotoscope edit must conflict: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent rotoscope edits must not merge cleanly"),
    }
}

// -- 6. Clip mask assets merge per asset (independent assets survive) --

#[test]
fn test_independent_mask_assets_merge_cleanly() {
    let base = create_test_project("asset_base");
    let ours = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().details["maskAssets"] = json!({"assets": [{"id": "ours-asset", "type": "bitmap"}]});
    });
    let theirs = edited(&base, |p| {
        p.clips.get_mut(CLIP).unwrap().details["maskAssets"] = json!({"assets": [{"id": "theirs-asset", "type": "bitmap"}]});
    });

    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let assets = &merged_project.clips[CLIP].details["maskAssets"]["assets"].as_array().unwrap();
            let ids: Vec<&str> = assets.iter().map(|a| a["id"].as_str().unwrap()).collect();
            assert!(ids.contains(&"ours-asset"));
            assert!(ids.contains(&"theirs-asset"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent mask assets must merge cleanly: {:?}", conflicts),
    }
}
