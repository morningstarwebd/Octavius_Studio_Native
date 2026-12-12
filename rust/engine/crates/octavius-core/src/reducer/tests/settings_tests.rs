use crate::commands::{set_fps, set_project_name, set_sequence_settings, EditorCommand};
use crate::model::create_empty_project;
use crate::reducer::reduce;
use crate::settings_validation::validate_sequence_settings;

#[test]
fn sequence_settings_command_updates_root_candidate() {
    let mut p = create_empty_project("Test");
    let seq_id = p.root_sequence_id.clone();
    assert!(reduce(
        &mut p,
        set_sequence_settings(1920, 1080, 24_000, 1_001, 1, 1)
    ));
    let seq = &p.sequences[&seq_id];
    assert_eq!(seq.canvas.width, 1920);
    assert_eq!(seq.canvas.height, 1080);
    assert_eq!(seq.timebase.unwrap().num, 24_000);
    assert_eq!(seq.timebase.unwrap().den, 1_001);
    assert_eq!(seq.pixel_aspect.unwrap().num, 1);
    assert!((seq.fps - 23.976).abs() < 0.001);
}

#[test]
fn project_name_command_does_not_touch_sequences() {
    let mut p = create_empty_project("Test");
    let before = p.sequences.clone();
    assert!(reduce(&mut p, set_project_name("Renamed")));
    assert_eq!(p.name, "Renamed");
    assert_eq!(p.sequences, before);
    assert!(!reduce(
        &mut p,
        EditorCommand::SetProjectName {
            name: "   ".to_string()
        }
    ));
    assert_eq!(p.name, "Renamed");
}

#[test]
fn validation_rejects_hostile_wire_values() {
    assert!(validate_sequence_settings(0, 1080, 24, 1, 1, 1).is_err());
    assert!(validate_sequence_settings(1920, 1080, 24, 0, 1, 1).is_err());
    assert!(validate_sequence_settings(1920, 1080, 24, 1, 0, 1).is_err());
    assert!(validate_sequence_settings(20_000, 100, 24, 1, 1, 1).is_err());
}

#[test]
fn legacy_project_json_without_new_fields_hydrates() {
    let mut p = create_empty_project("Legacy");
    let seq_id = p.root_sequence_id.clone();
    let mut value = serde_json::to_value(&p).unwrap();
    value["sequences"][seq_id.as_str()]
        .as_object_mut()
        .unwrap()
        .remove("timebase");
    value["sequences"][seq_id.as_str()]
        .as_object_mut()
        .unwrap()
        .remove("pixelAspect");
    let legacy: crate::model::Project = serde_json::from_value(value).unwrap();
    assert!(legacy.sequences[&seq_id].timebase.is_none());
    assert!(legacy.sequences[&seq_id].pixel_aspect.is_none());
    // The numeric fps fallback still gives the correct display rate.
    assert_eq!(legacy.sequences[&seq_id].fps, 30.0);
}

#[test]
fn set_fps_updates_timebase_atomically() {
    let mut p = create_empty_project("Test");
    let seq_id = p.root_sequence_id.clone();
    assert!(reduce(&mut p, set_fps(60.0)));
    let seq = &p.sequences[&seq_id];
    assert_eq!(seq.timebase.unwrap().num, 60);
    assert_eq!(seq.timebase.unwrap().den, 1);
    assert_eq!(seq.fps, 60.0);

    assert!(reduce(&mut p, set_fps(23.976)));
    let seq = &p.sequences[&seq_id];
    assert_eq!(seq.timebase.unwrap().num, 24_000);
    assert_eq!(seq.timebase.unwrap().den, 1_001);
    assert!((seq.fps - 23.976).abs() < 0.001);
}

#[test]
fn set_fps_rejects_invalid_rates_without_mutation() {
    let mut p = create_empty_project("Test");
    let seq_id = p.root_sequence_id.clone();
    let before = p.sequences[&seq_id].clone();
    for fps in [0.0, -5.0, f64::NAN, f64::INFINITY, 1001.0] {
        assert!(
            !reduce(&mut p, EditorCommand::SetFps { fps }),
            "fps={fps} must be rejected"
        );
        assert_eq!(p.sequences[&seq_id], before, "fps={fps} must not mutate");
    }
}

#[test]
fn set_fps_factory_does_not_clamp_unified_bound() {
    let mut p = create_empty_project("Test");
    let seq_id = p.root_sequence_id.clone();
    assert!(reduce(&mut p, set_fps(500.0)));
    let seq = &p.sequences[&seq_id];
    assert_eq!(seq.fps, 500.0);
    assert_eq!(seq.timebase.unwrap().num, 500);
    assert_eq!(seq.timebase.unwrap().den, 1);
}

#[test]
fn set_sequence_settings_rejects_hostile_without_mutation() {
    let mut p = create_empty_project("Test");
    let seq_id = p.root_sequence_id.clone();
    let before = p.sequences[&seq_id].clone();
    for (w, h, n, d, pn, pd) in [
        (1920, 1080, 24, 0, 1, 1),
        (1920, 1080, 0, 1, 1, 1),
        (0, 1080, 24, 1, 1, 1),
        (20_000, 100, 24, 1, 1, 1),
        (1920, 1080, 24, 1, 0, 1),
        (1920, 1080, 2000, 1, 1, 1),
    ] {
        assert!(
            !reduce(&mut p, set_sequence_settings(w, h, n, d, pn, pd)),
            "{w}x{h} {n}/{d} PAR {pn}/{pd} must be rejected"
        );
        assert_eq!(p.sequences[&seq_id], before);
    }
}

#[test]
fn set_sequence_settings_canonicalizes_rationals() {
    let mut p = create_empty_project("Test");
    let seq_id = p.root_sequence_id.clone();
    assert!(reduce(&mut p, set_sequence_settings(1920, 1080, 48, 2, 4, 2)));
    let seq = &p.sequences[&seq_id];
    assert_eq!(seq.timebase.unwrap().num, 24);
    assert_eq!(seq.timebase.unwrap().den, 1);
    assert_eq!(seq.pixel_aspect.unwrap().num, 2);
    assert_eq!(seq.pixel_aspect.unwrap().den, 1);
    assert_eq!(seq.fps, 24.0);
}

#[test]
fn delete_last_clip_does_not_shrink_stored_duration_d5() {
    let mut p = create_empty_project("Test");
    let seq_id = p.root_sequence_id.clone();
    p.sequences.get_mut(&seq_id).unwrap().track_ids = vec!["t".into()];
    p.tracks.insert(
        "t".into(),
        crate::model::Track {
            id: "t".into(),
            track_type: crate::model::TrackType::Video,
            group: crate::model::TrackGroup::Video,
            name: "V0".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec!["a".into()],
            paired_track_id: None,
            format: None,
            solo: false,
            applied_effects: vec![],
        },
    );
    let mut c = crate::reducer::tests::helpers::clip("a", 0.0, 5000.0);
    c.track_id = "t".into();
    p.clips.insert("a".into(), c);
    assert_eq!(p.sequences[&seq_id].duration, 10_000.0);
    assert!(reduce(
        &mut p,
        EditorCommand::DeleteClip {
            clipIds: vec!["a".into()]
        }
    ));
    assert_eq!(
        p.sequences[&seq_id].duration, 10_000.0,
        "delete must never shrink the persisted duration (Option A)"
    );
}

#[test]
fn project_json_with_unknown_fields_still_hydrates() {
    let p = create_empty_project("Forward");
    let mut value = serde_json::to_value(&p).unwrap();
    value["futureField"] = serde_json::json!({ "kept": true });
    let round: crate::model::Project = serde_json::from_value(value).unwrap();
    assert_eq!(round.name, "Forward");
    assert_eq!(round.sequences.len(), 1);
}
