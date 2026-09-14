//! Inspector tests — gate 5 (inspectors/panels)

use octavius_app::inspectors::{controls_for_effect, effect_registry_map};
use octavius_core::commands::EditorCommand;
use octavius_core::model::*;
use std::collections::HashMap;

#[test]
fn effect_registry_dynamic_controls() {
    let map = effect_registry_map();
    assert!(map.contains_key("gaussian-blur"));
    assert!(map.contains_key("lumetri-color"));
    let blur = &map["gaussian-blur"];
    assert_eq!(blur.controls.len(), 2);
    assert!(blur.controls.iter().any(|c| c.key == "blurriness" && c.animatable));
}

#[test]
fn inspector_reflects_applied_effect() {
    let mut p = EditorProject::new("inspector");
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.clips.push(Clip {
        id: "c1".into(), clip_type: ClipType::Video, track_id: "v1".into(),
        display: TimeRange { from: 0.0, to: 1000.0 }, trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: Transform::default(), details: HashMap::new(),
        applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: None, label: None, source_fps: None, source_duration: None, is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });
    let store = octavius_core::EngineStore::new(p);
    let fx = AppliedEffect { id: "fx1".into(), kind: "gaussian-blur".into(), params: {
        let mut m = HashMap::new(); m.insert("blurriness".into(), serde_json::json!(15.0)); m
    }, enabled: true };
    store.dispatch(EditorCommand::ApplyEffect { clip_id: "c1".into(), effect: fx }).unwrap();
    let proj = store.get();
    let clip = proj.clips.iter().find(|c| c.id == "c1").unwrap();
    assert_eq!(clip.applied_effects.len(), 1);
    assert_eq!(clip.applied_effects[0].params["blurriness"], 15.0);

    // Update param
    let mut params = HashMap::new();
    params.insert("blurriness".into(), serde_json::json!(25.0));
    store.dispatch(EditorCommand::UpdateEffect { clip_id: "c1".into(), effect_id: "fx1".into(), params }).unwrap();
    assert_eq!(store.get().clips[0].applied_effects[0].params["blurriness"], 25.0);

    // Reorder, toggle, remove
    store.dispatch(EditorCommand::ToggleEffect { clip_id: "c1".into(), effect_id: "fx1".into(), enabled: false }).unwrap();
    assert!(!store.get().clips[0].applied_effects[0].enabled);
    store.dispatch(EditorCommand::RemoveEffect { clip_id: "c1".into(), effect_id: "fx1".into() }).unwrap();
    assert_eq!(store.get().clips[0].applied_effects.len(), 0);
}

#[test]
fn keyframe_inspector_controls() {
    let mut p = EditorProject::new("kf");
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.clips.push(Clip { id: "c1".into(), clip_type: ClipType::Video, track_id: "v1".into(), display: TimeRange { from: 0.0, to: 1000.0 }, trim: TimeRange { from: 0.0, to: 1000.0 }, transform: Transform::default(), details: HashMap::new(), applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(), link_group_id: None, label: None, source_fps: None, source_duration: None, is_merged: false, merged_clip_data: None, is_rotoscope_subject: false });
    let store = octavius_core::EngineStore::new(p);
    let track = KeyframeTrack {
        property: "opacity".into(),
        keyframes: vec![
            Keyframe { id: "k1".into(), time: 0.0, value: serde_json::json!(1.0), interpolation: "linear".into(), handles: None },
            Keyframe { id: "k2".into(), time: 500.0, value: serde_json::json!(0.0), interpolation: "linear".into(), handles: None },
        ],
        default_value: serde_json::json!(1.0),
    };
    store.dispatch(EditorCommand::SetKeyframeTrack { clip_id: "c1".into(), property: "opacity".into(), track }).unwrap();
    let proj = store.get();
    assert_eq!(proj.keyframes_by_clip["c1"]["opacity"].keyframes.len(), 2);
    store.dispatch(EditorCommand::RemoveKeyframeTrack { clip_id: "c1".into(), property: "opacity".into() }).unwrap();
    assert!(!store.get().keyframes_by_clip.contains_key("c1"));
}

#[test]
fn transform_inspector_updates_preview() {
    let mut p = EditorProject::new("xform");
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.clips.push(Clip {
        id: "c1".into(), clip_type: ClipType::Video, track_id: "v1".into(),
        display: TimeRange { from: 0.0, to: 1000.0 }, trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: Transform { x: 0.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, rotate: 0.0, opacity: 1.0, anchor_x: 0.5, anchor_y: 0.5, flip_x: false, flip_y: false },
        details: HashMap::new(), applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: None, label: None, source_fps: None, source_duration: None, is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });
    let store = octavius_core::EngineStore::new(p);
    // Update transform via UpdateClip patch
    let mut patch = octavius_core::commands::ClipPatch { display: None, trim: None, transform: Some(Transform { x: 100.0, y: 50.0, scale_x: 2.0, scale_y: 2.0, rotate: 45.0, opacity: 0.5, anchor_x: 0.5, anchor_y: 0.5, flip_x: false, flip_y: false }), details: None, track_id: None };
    store.dispatch(EditorCommand::UpdateClip { clip_id: "c1".into(), patch }).unwrap();
    let c = &store.get().clips[0];
    assert_eq!(c.transform.x, 100.0);
    assert_eq!(c.transform.opacity, 0.5);
    // Verify snapshot reflects transform
    let snap = octavius_core::model::to_snapshot(&store.get());
    assert_eq!(snap.clips[0].transform.x, 100.0);
}
