//! Multi-conflict accumulation and completeness tests conforming to §15.6, §7.4, and Invariant I2.

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{MarkerColor, MediaAsset, TimelineMarker};
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::resolution::{validate_resolution_completeness, Resolution};
use octavius_vcs::merge::three_way_merge_accumulate;
use std::collections::HashMap;

#[test]
fn test_multi_conflict_simultaneous_accumulation_no_early_return() {
    let mut base = create_test_project("Base Accumulation Project");

    // Configure track-video-v2 for order cycle test
    if let Some(seq) = base.sequences.values_mut().next() {
        seq.track_ids = vec!["track-video-v1".to_string(), "track-video-v2".to_string()];
    }

    // Set up Clip 1 volume in details
    if let Some(c1) = base.clips.get_mut("clip-video-interview-1") {
        c1.details = serde_json::json!({
            "volume": 80.0,
            "audio": { "fadeInMs": 200.0 }
        });
    }

    // Set up Media Asset 1
    base.media_assets.push(MediaAsset {
        id: "asset-1".to_string(),
        name: "Source.mp4".to_string(),
        kind: "video".to_string(),
        duration: Some(5000.0),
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
    });

    // Set up Timeline Marker 1
    base.timeline_markers.push(TimelineMarker {
        id: "m-1".to_string(),
        time_ms: 1000.0,
        end_time_ms: None,
        label: "Beat 1".to_string(),
        color: MarkerColor::Color1,
        marker_type: "standard".to_string(),
        clip_id: None,
        notes: None,
    });

    // Fork ours:
    let mut ours = base.clone();
    // 1. Divergent edit on clip details volume: 80 -> 90
    ours.clips.get_mut("clip-video-interview-1").unwrap().details = serde_json::json!({
        "volume": 90.0,
        "audio": { "fadeInMs": 200.0 }
    });
    // 2. Track order reversed: [track-video-v2, track-video-v1]
    if let Some(seq) = ours.sequences.values_mut().next() {
        seq.track_ids = vec!["track-video-v2".to_string(), "track-video-v1".to_string()];
    }
    // 3. Media asset modified on ours:
    ours.media_assets[0].name = "Source_Ours.mp4".to_string();
    // 4. Marker deleted on ours:
    ours.timeline_markers.clear();

    // Fork theirs:
    let mut theirs = base.clone();
    // 1. Divergent edit on clip details volume: 80 -> 50
    theirs.clips.get_mut("clip-video-interview-1").unwrap().details = serde_json::json!({
        "volume": 50.0,
        "audio": { "fadeInMs": 200.0 }
    });
    // 2. Track order kept as [track-video-v1, track-video-v2] (cycle with ours)
    if let Some(seq) = theirs.sequences.values_mut().next() {
        seq.track_ids = vec!["track-video-v1".to_string(), "track-video-v2".to_string()];
    }
    // 3. Media asset deleted on theirs (ModifiedDeleted):
    theirs.media_assets.clear();
    // 4. Marker modified on theirs (ModifiedDeleted against ours deletion):
    theirs.timeline_markers[0].label = "Drop Beat".to_string();

    // Perform three-way merge
    let outcome = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(!outcome.conflicts.is_empty(), "Merge must detect conflicts");

    // CRITICAL INVARIANT I2: All conflicts must be accumulated simultaneously!
    // No early return on first conflict!
    let conflict_kinds: Vec<ConflictKind> = outcome.conflicts.iter().map(|c| c.kind).collect();

    assert!(
        outcome.conflicts.len() >= 3,
        "Expected at least 3 accumulated conflicts across multiple domains, got {}: {:?}",
        outcome.conflicts.len(),
        conflict_kinds
    );

    // Verify clip detail volume conflict
    assert!(outcome.conflicts.iter().any(|c| c.path == "clip.details.volume" && c.kind == ConflictKind::ScalarDivergence));

    // Verify media asset ModifiedDeleted conflict
    assert!(outcome.conflicts.iter().any(|c| c.entity_type == "media_asset" && c.kind == ConflictKind::ModifiedDeleted));

    // Verify marker ModifiedDeleted conflict
    assert!(outcome.conflicts.iter().any(|c| c.entity_type == "timeline_marker" && c.kind == ConflictKind::ModifiedDeleted));

    // INVARIANT: Deterministic conflict ordering holds
    for i in 0..outcome.conflicts.len() - 1 {
        let a = &outcome.conflicts[i];
        let b = &outcome.conflicts[i + 1];
        assert!(
            (a.path.as_str(), &a.entity_type, &a.entity_id, a.occurrence)
                <= (b.path.as_str(), &b.entity_type, &b.entity_id, b.occurrence),
            "Conflicts must be deterministically sorted"
        );
    }

    // Resolving with an incomplete map must fail closed per §9.5
    let mut partial_resolutions = HashMap::new();
    partial_resolutions.insert(outcome.conflicts[0].id.clone(), Resolution::KeepOurs);
    let incomplete_res = validate_resolution_completeness(&outcome.conflicts, &partial_resolutions);
    assert!(incomplete_res.is_err(), "Partial conflict resolution must fail closed");
}
