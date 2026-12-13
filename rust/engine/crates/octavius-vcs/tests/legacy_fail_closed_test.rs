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

/// Batch 5 (D4): fps+timebase merge as ONE atomic rate. Ours edits only
/// fps, theirs edits only timebase — scalar merging would Frankenstein an
/// inconsistent pair cleanly; pair merging must conflict instead.
#[test]
fn sequence_rate_cross_aspect_edits_conflict_atomically_d4() {
    let base = create_test_project("d4_rate_cross");
    let seq_id = base.root_sequence_id.clone();
    let mut ours = base.clone();
    ours.sequences.get_mut(&seq_id).unwrap().fps = 60.0; // fps-only edit
    let mut theirs = base.clone();
    theirs.sequences.get_mut(&seq_id).unwrap().timebase =
        Some(octavius_core::model::SequenceTimebase { num: 24, den: 1 }); // tb-only edit
    match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { partial_project, conflicts } => {
            assert!(conflicts.iter().any(|c| c.path == "sequence.fps"),
                "expected fps conflict, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
            assert!(conflicts.iter().any(|c| c.path == "sequence.timebase"),
                "expected timebase conflict, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>());
            // Candidate defaults to ours as a WHOLE pair — never a mix.
            let merged_seq = &partial_project.sequences[&seq_id];
            assert_eq!(merged_seq.fps, ours.sequences[&seq_id].fps);
            assert_eq!(merged_seq.timebase, ours.sequences[&seq_id].timebase);
        }
        MergeResult::Clean { .. } => panic!("cross-aspect rate edits must conflict, not Frankenstein"),
    }
}

/// Batch 5 (D4): a one-sided whole-pair rate edit merges cleanly and the
/// pair arrives wholesale from the editing side.
#[test]
fn sequence_rate_one_sided_pair_edit_merges_clean_d4() {
    let base = create_test_project("d4_rate_onesided");
    let seq_id = base.root_sequence_id.clone();
    let mut theirs = base.clone();
    {
        let s = theirs.sequences.get_mut(&seq_id).unwrap();
        s.fps = 24000.0 / 1001.0;
        s.timebase = Some(octavius_core::model::SequenceTimebase { num: 24000, den: 1001 });
    }
    match three_way_merge(&base, &base, &theirs) {
        MergeResult::Clean { merged_project } => {
            let merged_seq = &merged_project.sequences[&seq_id];
            assert_eq!(merged_seq.fps, 24000.0 / 1001.0);
            assert_eq!(merged_seq.timebase, Some(octavius_core::model::SequenceTimebase { num: 24000, den: 1001 }));
        }
        MergeResult::Conflicted { conflicts, .. } => {
            panic!("one-sided pair edit must merge cleanly, got: {:?}", conflicts.iter().map(|c| &c.path).collect::<Vec<_>>())
        }
    }
}

/// Batch 5 (D4): resolving fps/timebase conflicts — even with MIXED side
/// choices — yields one side's whole consistent pair, never a mix.
#[test]
fn sequence_rate_resolution_is_atomic_d4() {
    use octavius_vcs::merge::{resolve_merge_conflicts, ConflictResolutionMap, ResolutionChoice};
    let base = create_test_project("d4_rate_resolve");
    let seq_id = base.root_sequence_id.clone();
    let mut ours = base.clone();
    {
        let s = ours.sequences.get_mut(&seq_id).unwrap();
        s.fps = 60.0;
        s.timebase = Some(octavius_core::model::SequenceTimebase { num: 60, den: 1 });
    }
    let mut theirs = base.clone();
    {
        let s = theirs.sequences.get_mut(&seq_id).unwrap();
        s.fps = 24.0;
        s.timebase = Some(octavius_core::model::SequenceTimebase { num: 24, den: 1 });
    }
    let conflicts = match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => conflicts,
        MergeResult::Clean { .. } => panic!("divergent rate edits must conflict"),
    };

    // Mixed choices: fps -> Theirs, timebase -> Ours.
    let mut mixed = ConflictResolutionMap::default();
    for c in &conflicts {
        let choice = if c.path == "sequence.fps" {
            ResolutionChoice::Theirs
        } else {
            ResolutionChoice::Ours
        };
        mixed.choices.insert(c.id.clone(), choice);
    }
    let resolved = resolve_merge_conflicts(&base, &ours, &theirs, &mixed)
        .expect("atomic rate resolution must apply");
    let seq = &resolved.sequences[&seq_id];
    let pair = (seq.fps, seq.timebase);
    let ours_pair = (60.0, Some(octavius_core::model::SequenceTimebase { num: 60, den: 1 }));
    let theirs_pair = (24.0, Some(octavius_core::model::SequenceTimebase { num: 24, den: 1 }));
    assert!(
        pair == ours_pair || pair == theirs_pair,
        "resolved rate must be one side's whole pair, got fps={} tb={:?}",
        seq.fps, seq.timebase
    );

    // Uniform Theirs yields exactly theirs' pair.
    let mut all_theirs = ConflictResolutionMap::default();
    for c in &conflicts {
        all_theirs.choices.insert(c.id.clone(), ResolutionChoice::Theirs);
    }
    let resolved = resolve_merge_conflicts(&base, &ours, &theirs, &all_theirs)
        .expect("uniform resolution must apply");
    let seq = &resolved.sequences[&seq_id];
    assert_eq!((seq.fps, seq.timebase), theirs_pair);
}

/// Batch 5 (D4): canvas conflicts resolve (previously Unsupported scope).
#[test]
fn sequence_canvas_conflict_resolves_d4() {
    use octavius_vcs::merge::{resolve_merge_conflicts, ConflictResolutionMap, ResolutionChoice};
    let base = create_test_project("d4_canvas_resolve");
    let mut ours = base.clone();
    ours.sequences.values_mut().for_each(|s| s.canvas = CanvasSize { width: 1000, height: 500 });
    let mut theirs = base.clone();
    theirs.sequences.values_mut().for_each(|s| s.canvas = CanvasSize { width: 720, height: 1280 });
    let conflicts = match three_way_merge(&base, &ours, &theirs) {
        MergeResult::Conflicted { conflicts, .. } => conflicts,
        MergeResult::Clean { .. } => panic!("divergent canvas must conflict"),
    };
    let mut map = ConflictResolutionMap::default();
    for c in &conflicts {
        map.choices.insert(c.id.clone(), ResolutionChoice::Theirs);
    }
    let resolved = resolve_merge_conflicts(&base, &ours, &theirs, &map)
        .expect("canvas resolution must apply (whole pair from chosen side)");
    assert_eq!(
        resolved.sequences.values().next().unwrap().canvas,
        CanvasSize { width: 720, height: 1280 }
    );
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
