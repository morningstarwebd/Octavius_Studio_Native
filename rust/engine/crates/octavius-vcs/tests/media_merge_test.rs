//! Phase 3, Item 12 (Media) — merge presence-matrix acceptance tests.
//!
//! These close the six uncovered presence-table cells identified by the
//! independent audit (F-5). They use the actual production merge path
//! (`three_way_merge`) and assert the merged asset fields directly —
//! not merely the conflict count.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::Project;
use octavius_vcs::merge::{three_way_merge, MergeResult};

fn asset<'a>(p: &'a Project, id: &str) -> &'a octavius_core::model::MediaAsset {
    p.media_assets.iter().find(|a| a.id == id).unwrap()
}

fn asset_mut<'a>(p: &'a mut Project, id: &str) -> &'a mut octavius_core::model::MediaAsset {
    p.media_assets.iter_mut().find(|a| a.id == id).unwrap()
}

fn with_new_asset(p: &Project, id: &str, name: &str) -> Project {
    let mut p = p.clone();
    p.media_assets.push(octavius_core::model::MediaAsset {
        id: id.to_string(),
        name: name.to_string(),
        kind: "video".to_string(),
        duration: Some(1000.0),
        width: Some(1280),
        height: Some(720),
        fps: Some(30.0),
        probe: None,
        persist_status: Some("persisted".to_string()),
        asset_ref: Some(format!("sha256-{}", id)),
        decode_strategy: Some("native".to_string()),
        native_path: Some(format!("/media/footage/{}", id)),
        source_url: None,
        provenance: None,
        storage_mode: None,
        content_hash: None,
        size_bytes: None,
        source_review: None,
        proxy: None,
    });
    p
}

// 1. Both branches add the same asset ID with identical content.
#[test]
fn test_both_branches_add_same_asset_identical_content_merges_once() {
    let base = create_test_project("merge_media_dup_add");
    let ours = with_new_asset(&base, "asset-c", "C_Source.mp4");
    let theirs = with_new_asset(&base, "asset-c", "C_Source.mp4");
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let matches: Vec<_> = merged_project.media_assets.iter().filter(|a| a.id == "asset-c").collect();
            assert_eq!(matches.len(), 1, "identical concurrent addition must serialize exactly once");
            assert_eq!(asset(&merged_project, "asset-c").name, "C_Source.mp4");
            assert_eq!(merged_project.media_assets.len(), 3);
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("identical concurrent additions must not conflict: {:?}", conflicts),
    }
}

// 2. Both branches add the same asset ID with divergent content.
#[test]
fn test_both_branches_add_same_asset_divergent_content_conflicts() {
    let base = create_test_project("merge_media_div_add");
    let ours = with_new_asset(&base, "asset-c", "C_Source_Ours.mp4");
    let theirs = with_new_asset(&base, "asset-c", "C_Source_Theirs.mp4");
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.path == "media_asset.name"),
                "divergent concurrent additions must conflict at media_asset.name: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
            assert_eq!(partial_project.media_assets.iter().filter(|a| a.id == "asset-c").count(), 1,
                "ours is kept as the resolved candidate pending resolution (publication blocked)");
            assert_eq!(asset(&partial_project, "asset-c").name, "C_Source_Ours.mp4");
        }
        MergeResult::Clean { .. } => panic!("divergent concurrent additions must not merge cleanly"),
    }
}

// 3. One branch deletes the asset; the other leaves it unchanged.
#[test]
fn test_delete_vs_unchanged_deletes_cleanly() {
    let base = create_test_project("merge_media_del_clean");
    let mut ours = base.clone();
    let pos = ours.media_assets.iter().position(|a| a.id == "asset-broll-city").unwrap();
    ours.media_assets.remove(pos);
    let theirs = base.clone(); // untouched
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert!(merged_project.media_assets.iter().all(|a| a.id != "asset-broll-city"),
                "one-sided deletion must be honored");
            assert!(asset(&merged_project, "asset-interview-raw").id == "asset-interview-raw");
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("delete-vs-unchanged must merge cleanly: {:?}", conflicts),
    }
}

// 4. One branch deletes while the other modifies the same asset.
#[test]
fn test_delete_vs_modify_conflict_fails_closed() {
    let base = create_test_project("merge_media_del_mod");
    let mut ours = base.clone();
    let pos = ours.media_assets.iter().position(|a| a.id == "asset-broll-city").unwrap();
    ours.media_assets.remove(pos);
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-broll-city").name = "Broll_City_Theirs.mp4".into();
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.entity_id == "asset-broll-city" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted),
                "delete-vs-modify must raise an explicit ModifiedDeleted conflict naming the deleted asset: {:?}", conflicts);
            assert!(partial_project.media_assets.iter().all(|a| a.id != "asset-broll-city"),
                "the contested asset is omitted from the merged candidate; publication is blocked (fail-closed)");
        }
        MergeResult::Clean { .. } => panic!("delete-vs-modify must not merge cleanly"),
    }
    // Mirror direction: ours modifies, theirs deletes — same rule.
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-broll-city").name = "Broll_City_Ours.mp4".into();
    let mut theirs = base.clone();
    let pos = theirs.media_assets.iter().position(|a| a.id == "asset-broll-city").unwrap();
    theirs.media_assets.remove(pos);
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.entity_id == "asset-broll-city" && c.kind == octavius_vcs::merge::ConflictKind::ModifiedDeleted));
            assert!(partial_project.media_assets.iter().all(|a| a.id != "asset-broll-city"),
                "the contested asset is likewise omitted on this direction; publication is blocked");
        }
        MergeResult::Clean { .. } => panic!("delete-vs-modify (reverse) must not merge cleanly"),
    }
}

// 5. Independent metadata edits on both branches merge without losing either change.
#[test]
fn test_independent_metadata_edits_both_survive() {
    let base = create_test_project("merge_media_independent");
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").name = "Interview_v2.mp4".into();
    asset_mut(&mut ours, "asset-interview-raw").width = Some(4096);
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").persist_status = Some("pending".into());
    asset_mut(&mut theirs, "asset-interview-raw").source_url = Some("https://source.example/v/9".into());
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            let a = asset(&merged_project, "asset-interview-raw");
            assert_eq!(a.name, "Interview_v2.mp4");
            assert_eq!(a.width, Some(4096));
            assert_eq!(a.persist_status.as_deref(), Some("pending"));
            assert_eq!(a.source_url.as_deref(), Some("https://source.example/v/9"));
        }
        MergeResult::Conflicted { conflicts, .. } => panic!("independent metadata edits must merge cleanly: {:?}", conflicts),
    }
}

// 6. Conflicting edits to the same metadata field produce a typed conflict.
#[test]
fn test_same_field_divergent_edits_typed_conflict_and_ours_kept() {
    let base = create_test_project("merge_media_conflict_field");
    let mut ours = base.clone();
    asset_mut(&mut ours, "asset-interview-raw").name = "Interview_Ours.mp4".into();
    let mut theirs = base.clone();
    asset_mut(&mut theirs, "asset-interview-raw").name = "Interview_Theirs.mp4".into();
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, partial_project } => {
            assert!(conflicts.iter().any(|c| c.path == "media_asset.name" && c.entity_id == "asset-interview-raw"),
                "divergent same-field edits must conflict at media_asset.name: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
            assert_eq!(asset(&partial_project, "asset-interview-raw").name, "Interview_Ours.mp4",
                "candidate resolution environment keeps ours; publication is blocked");
        }
        MergeResult::Clean { .. } => panic!("divergent same-field edits must not merge cleanly"),
    }
}
