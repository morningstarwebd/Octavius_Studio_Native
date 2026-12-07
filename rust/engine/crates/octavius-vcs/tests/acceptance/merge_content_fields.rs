//! RS-5: content-bearing fields that used to silently take "ours" in a clean
//! three-way merge (project.master_volume, project.view_timeline,
//! sequence.pixel_aspect, track.format/solo/applied_effects).

use octavius_core::fixtures::create_test_project;
use octavius_core::model::{AppliedEffect, AudioTrackFormat, PixelAspect};
use octavius_vcs::merge::conflict::ConflictKind;
use octavius_vcs::merge::three_way_merge_accumulate;
use serde_json::json;

#[test]
fn project_and_sequence_scalars_merge_from_theirs() {
    let base = create_test_project("rs5-scalars");
    let mut theirs = base.clone();
    theirs.master_volume = 0.25;
    theirs.view_timeline = !base.view_timeline;
    let seq_id = theirs.sequences.keys().next().expect("fixture sequence").clone();
    theirs.sequences.get_mut(&seq_id).unwrap().pixel_aspect = Some(PixelAspect { num: 4, den: 3 });

    let res = three_way_merge_accumulate(&base, &base, &theirs);
    assert!(res.conflicts.is_empty(), "one-sided edits must merge cleanly: {:?}", res.conflicts);
    assert_eq!(res.merged.master_volume, 0.25);
    assert_eq!(res.merged.view_timeline, theirs.view_timeline);
    assert_eq!(
        res.merged.sequences[&seq_id].pixel_aspect,
        Some(PixelAspect { num: 4, den: 3 })
    );
}

#[test]
fn track_format_solo_and_effect_rack_merge_from_theirs() {
    let base = create_test_project("rs5-track");
    let mut theirs = base.clone();
    let tr_id = theirs.tracks.keys().next().expect("fixture track").clone();
    {
        let t = theirs.tracks.get_mut(&tr_id).unwrap();
        t.solo = !t.solo;
        t.format = Some(AudioTrackFormat::Mono);
        t.applied_effects.push(AppliedEffect {
            id: "fx-rs5".into(),
            kind: "gain".into(),
            params: json!({ "gainDb": -3.0 }),
            enabled: true,
        });
    }

    let res = three_way_merge_accumulate(&base, &base, &theirs);
    assert!(res.conflicts.is_empty(), "one-sided track edits must merge cleanly: {:?}", res.conflicts);
    let merged = &res.merged.tracks[&tr_id];
    let expected = &theirs.tracks[&tr_id];
    assert_eq!(merged.solo, expected.solo);
    assert_eq!(merged.format, Some(AudioTrackFormat::Mono));
    assert!(merged.applied_effects.iter().any(|e| e.id == "fx-rs5"));
}

#[test]
fn simultaneous_divergent_edits_conflict() {
    let base = create_test_project("rs5-conflict");
    let tr_id = base.tracks.keys().next().expect("fixture track").clone();

    let mut ours = base.clone();
    ours.master_volume = 0.5;
    ours.tracks.get_mut(&tr_id).unwrap().format = Some(AudioTrackFormat::Mono);

    let mut theirs = base.clone();
    theirs.master_volume = 0.25;
    theirs.tracks.get_mut(&tr_id).unwrap().format = Some(AudioTrackFormat::Adaptive);

    let res = three_way_merge_accumulate(&base, &ours, &theirs);
    assert!(
        res.conflicts.iter().any(|c| c.path == "project.master_volume"
            && c.kind == ConflictKind::ScalarDivergence),
        "divergent master volume must conflict: {:?}",
        res.conflicts
    );
    assert!(
        res.conflicts.iter().any(|c| c.path == "track.format"
            && c.kind == ConflictKind::ScalarDivergence),
        "divergent track format must conflict: {:?}",
        res.conflicts
    );
}
