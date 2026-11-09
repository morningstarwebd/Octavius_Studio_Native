//! Phase 3, Item 16 (Legacy/reserved collections): remaining persistent fields
//! that used to merge as silent `ours` must now fail closed with typed
//! conflicts, and root `version` must merge as max().

use octavius_core::fixtures::create_test_project;
use octavius_core::model::CanvasSize;
use octavius_vcs::merge::{three_way_merge, ConflictKind, MergeResult};

#[test]
fn sequence_canvas_divergence_conflicts_not_silent_ours() {
    let base = create_test_project("item16_canvas");
    let mut ours = base.clone();
    ours.sequences.values_mut().for_each(|s| s.canvas = CanvasSize { width: 1000, height: 500 });
    let mut theirs = base.clone();
    theirs.sequences.values_mut().for_each(|s| s.canvas = CanvasSize { width: 720, height: 1280 });
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "sequence.canvas" && c.kind == ConflictKind::ScalarDivergence),
                "expected ScalarDivergence at sequence.canvas, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent canvas edits must not merge silently"),
    }
}

#[test]
fn sequence_timebase_divergence_conflicts() {
    let base = create_test_project("item16_timebase");
    let mut ours = base.clone();
    ours.sequences.values_mut().for_each(|s| s.timebase = Some(octavius_core::model::SequenceTimebase { num: 30000, den: 1001 }));
    let mut theirs = base.clone();
    theirs.sequences.values_mut().for_each(|s| s.timebase = Some(octavius_core::model::SequenceTimebase { num: 24, den: 1 }));
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "sequence.timebase"),
                "expected conflict at sequence.timebase, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent timebase edits must not merge silently"),
    }
}

#[test]
fn track_paired_track_divergence_conflicts() {
    let base = create_test_project("item16_paired");
    let mut ours = base.clone();
    let tr = ours.tracks.values_mut().next().unwrap();
    tr.paired_track_id = Some("track-a".into());
    let mut theirs = base.clone();
    let tr = theirs.tracks.values_mut().next().unwrap();
    tr.paired_track_id = Some("track-b".into());
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "track.paired_track_id"),
                "expected conflict at track.paired_track_id, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent paired_track_id must not merge silently"),
    }
}

#[test]
fn clip_type_divergence_conflicts() {
    let base = create_test_project("item16_cliptype");
    let mut ours = base.clone();
    let clip = ours.clips.values_mut().next().unwrap();
    clip.clip_type = octavius_core::model::ClipType::Text;
    let mut theirs = base.clone();
    let clip = theirs.clips.values_mut().next().unwrap();
    clip.clip_type = octavius_core::model::ClipType::Caption;
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.clip_type"),
                "expected conflict at clip.clip_type, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent clip types must not merge silently"),
    }
}

#[test]
fn clip_reserved_metadata_divergence_conflicts() {
    let base = create_test_project("item16_metadata");
    let mut ours = base.clone();
    let clip = ours.clips.values_mut().next().unwrap();
    clip.metadata = Some(serde_json::json!({"ours": true}));
    let mut theirs = base.clone();
    let clip = theirs.clips.values_mut().next().unwrap();
    clip.metadata = Some(serde_json::json!({"theirs": true}));
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            assert!(conflicts.iter().any(|c| c.path == "clip.metadata"),
                "expected conflict at clip.metadata, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
        }
        MergeResult::Clean { .. } => panic!("divergent metadata must not merge silently"),
    }
}

#[test]
fn project_version_merges_as_max_not_ours() {
    let mut base = create_test_project("item16_version");
    base.version = 1;
    let ours = base.clone(); // ours stays at 1
    let mut theirs = base.clone();
    theirs.version = 2;
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.version, 2, "version must merge as max(ours, theirs), never regress to ours");
        }
        MergeResult::Conflicted { .. } => panic!("version is a monotonic counter; a divergence must not produce a user-facing conflict"),
    }
}

#[test]
fn clip_metadata_theirs_resolution_refuses_to_publish() {
    use octavius_vcs::merge::{resolve_merge_conflicts, ConflictResolutionMap, ResolutionChoice, ResolutionError};
    let base = create_test_project("item16_resolve");
    let mut ours = base.clone();
    let key = ours.clips.keys().next().unwrap().clone();
    ours.clips.get_mut(&key).unwrap().metadata = Some(serde_json::json!({"ours": true}));
    let mut theirs = base.clone();
    theirs.clips.get_mut(&key).unwrap().metadata = Some(serde_json::json!({"theirs": true}));
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => {
            let mut map = ConflictResolutionMap::default();
            for c in &conflicts { map.choices.insert(c.id.clone(), ResolutionChoice::Theirs); }
            match resolve_merge_conflicts(&base, &ours, &theirs, &map) {
                Ok(_) => panic!("resolution at an Item 16 fail-closed path must refuse publication"),
                Err(ResolutionError::UnsupportedResolutionScope(_, _)) => {}
                Err(other) => panic!("expected UnsupportedResolutionScope, got {:?}", other),
            }
        }
        MergeResult::Clean { .. } => panic!("divergent metadata must conflict"),
    }
}

#[test]
fn identical_canvas_edits_merge_cleanly() {
    let base = create_test_project("item16_canvas_clean");
    let mut both = base.clone();
    both.sequences.values_mut().for_each(|s| s.canvas = CanvasSize { width: 1080, height: 1920 });
    match three_way_merge(&base, &both, &both) {
        MergeResult::Clean { merged_project } => {
            assert_eq!(merged_project.sequences.values().next().unwrap().canvas, CanvasSize { width: 1080, height: 1920 });
        }
        MergeResult::Conflicted { .. } => panic!("identical canvas edits must merge cleanly"),
    }
}
