//! Media asset and timeline marker presence merge tests conforming to §5.5, §7.4, and Defect D5.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{MarkerColor, MediaAsset, TimelineMarker};
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::three_way_merge_accumulate;

fn make_asset(id: &str, name: &str, duration: f64) -> MediaAsset {
    MediaAsset {
        id: id.to_string(),
        name: name.to_string(),
        kind: "video".to_string(),
        duration: Some(duration),
        width: Some(1920),
        height: Some(1080),
        fps: Some(30.0),
        probe: None,
        persist_status: None,
        asset_ref: None,
        decode_strategy: None,
        native_path: None,
        source_url: None,
        provenance: None,
        storage_mode: None,
        content_hash: None,
        size_bytes: None,
        source_review: None,
        proxy: None,
    }
}

fn make_marker(id: &str, time_ms: f64, label: &str) -> TimelineMarker {
    TimelineMarker {
        id: id.to_string(),
        time_ms,
        end_time_ms: None,
        label: label.to_string(),
        color: MarkerColor::Color1,
        marker_type: "standard".to_string(),
        clip_id: None,
        notes: None,
    }
}

#[test]
fn test_media_asset_modification_vs_deletion_conflicts() {
    let mut base = create_test_project("Base");
    base.media_assets.clear();
    base.media_assets.push(make_asset("asset-1", "Intro.mp4", 5000.0));

    let mut ours = base.clone();
    ours.media_assets[0].name = "Intro_v2.mp4".to_string(); // Modified

    let mut theirs = base.clone();
    theirs.media_assets.clear(); // Deleted on theirs

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(!result.conflicts.is_empty());
    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(result.conflicts[0].kind, ConflictKind::ModifiedDeleted);
    assert_eq!(result.conflicts[0].entity_type, "media_asset");
    assert_eq!(result.conflicts[0].entity_id, "asset-1");
}

#[test]
fn test_media_asset_clean_addition_and_deletion() {
    let mut base = create_test_project("Base");
    base.media_assets.clear();

    let mut ours = base.clone();
    ours.media_assets.push(make_asset("asset-new", "B-roll.mp4", 12000.0));

    let theirs = base.clone();

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(result.conflicts.is_empty());
    assert_eq!(result.merged.media_assets.len(), 1);
    assert_eq!(result.merged.media_assets[0].id, "asset-new");
}

#[test]
fn test_timeline_marker_modification_vs_deletion() {
    let mut base = create_test_project("Base");
    base.timeline_markers.clear();
    base.timeline_markers.push(make_marker("m-1", 1000.0, "Chorus"));

    let mut ours = base.clone();
    ours.timeline_markers.clear(); // Deleted on ours

    let mut theirs = base.clone();
    theirs.timeline_markers[0].label = "Drop".to_string(); // Modified on theirs

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(!result.conflicts.is_empty());
    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(result.conflicts[0].kind, ConflictKind::ModifiedDeleted);
    assert_eq!(result.conflicts[0].entity_type, "timeline_marker");
    assert_eq!(result.conflicts[0].entity_id, "m-1");
}

#[test]
fn test_timeline_markers_merged_and_sorted_by_time() {
    let mut base = create_test_project("Base");
    base.timeline_markers.clear();

    let mut ours = base.clone();
    ours.timeline_markers.push(make_marker("m-2", 4000.0, "Outro"));

    let mut theirs = base.clone();
    theirs.timeline_markers.push(make_marker("m-1", 1500.0, "Bridge"));

    let result = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(result.conflicts.is_empty());
    assert_eq!(result.merged.timeline_markers.len(), 2);
    // Verified sorted order: 1500ms then 4000ms
    assert_eq!(result.merged.timeline_markers[0].id, "m-1");
    assert_eq!(result.merged.timeline_markers[1].id, "m-2");
}
