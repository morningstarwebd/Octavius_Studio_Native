#![allow(non_snake_case)]

use super::super::*;
use super::helpers::*;
use crate::commands::*;
use crate::model::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

#[test]
fn keyframe_segment_cache_and_guides_mutate_state_like_ts() {
    let mut p = create_empty_project("t");
    reduce(
        &mut p,
        EditorCommand::AddTrack {
            track: track("t1", 0),
        },
    );
    reduce(
        &mut p,
        EditorCommand::AddClip {
            clip: clip("a", 0.0, 1000.0),
            trackId: Some("t1".into()),
        },
    );

    assert!(reduce(
        &mut p,
        EditorCommand::SetKeyframeTrack {
            clipId: "a".into(),
            property: "opacity".into(),
            track: serde_json::json!({"keyframes":[{"time":100,"value":0.5}]}),
        }
    ));
    assert_eq!(
        p.keyframes_by_clip["a"]["opacity"]["keyframes"][0]["time"],
        100.0
    );
    assert!(reduce(
        &mut p,
        EditorCommand::RemoveKeyframeTrack {
            clipId: "a".into(),
            property: "opacity".into()
        }
    ));
    assert_eq!(p.keyframes_by_clip["a"], serde_json::json!({}));

    assert!(reduce(
        &mut p,
        EditorCommand::ApplySegmentCache {
            clipIds: vec!["a".into()],
            cacheId: "seg1".into(),
            compositionHash: "h1".into(),
        }
    ));
    assert_eq!(p.clips["a"].details["previewCacheId"], "seg1");
    assert!(reduce(
        &mut p,
        EditorCommand::InvalidateSegmentCache {
            clipIds: vec!["a".into()]
        }
    ));
    assert_eq!(p.clips["a"].details["previewCacheId"], Value::Null);

    p.ui.guides = serde_json::json!({
        "visible": false,
        "composition": {"thirds": false, "golden": false},
        "safeZone": {"enabled": false, "visibleKinds": {"action": true, "title": false}},
    });
    assert!(reduce(
        &mut p,
        EditorCommand::SetGuides {
            visible: Some(true),
            composition: Some(serde_json::json!({"thirds": true})),
            aspectRatio: None,
            safeZone: Some(serde_json::json!({
                "enabled": true,
                "visibleKinds": {"title": true, "centerCut": false},
            })),
            customOverlay: None,
        }
    ));
    assert_eq!(p.ui.guides["visible"], true);
    assert_eq!(p.ui.guides["composition"]["thirds"], true);
    assert_eq!(p.ui.guides["composition"]["golden"], false);
    assert_eq!(p.ui.guides["safeZone"]["visibleKinds"]["title"], true);
    assert_eq!(p.ui.guides["safeZone"]["visibleKinds"]["action"], true);
}

#[test]
fn keyframe_add_replaces_same_time_and_sorts() {
    let mut p = seeded();
    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 500.0,
            value: serde_json::json!(40.0),
            interpolation: None,
            keyframeId: Some("k2".into()),
        }
    ));
    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 100.0,
            value: serde_json::json!(10.0),
            interpolation: None,
            keyframeId: Some("k1".into()),
        }
    ));
    let times: Vec<f64> = p.keyframes_by_clip["a"]["opacity"]["keyframes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["time"].as_f64().unwrap())
        .collect();
    assert_eq!(times, vec![100.0, 500.0], "track stays time-sorted");

    // Same-time add REPLACES (TS add semantics), it does not append.
    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 500.0,
            value: serde_json::json!(90.0),
            interpolation: None,
            keyframeId: Some("k2b".into()),
        }
    ));
    let arr = p.keyframes_by_clip["a"]["opacity"]["keyframes"]
        .as_array()
        .unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[1]["value"].as_f64().unwrap(), 90.0);
}

/// GATE 3B.1 (audit N11, BLOCKER) — the clip-local domain of `KEYFRAME_ADD`.
///
/// The command's `timeMs` is **already clip-local**. The frozen UI converts
/// at its own boundary (`getClipLocalTimeMs` = `max(0, playhead - display.from)`,
/// `engine/clip-time.ts:39-44`), so the reducer must store the value
/// **verbatim**.
///
/// This is the half of the contract that catches a *double* conversion. If
/// anyone "fixes" the audit finding here by subtracting `display.from` again
/// (`keyframe_ops::add_builtin_keyframe_at_timeline` does exactly that, and
/// has no production caller), a playhead at 1500 on a clip starting at 1000
/// would arrive as 500 and be stored as `max(0, 500 - 1000) = 0` — every
/// keyframe on every offset clip collapsing to time 0, silently.
#[test]
fn keyframe_add_stores_the_clip_local_time_verbatim() {
    let mut p = seeded();
    // `seeded()` only has clip "a" at display.from = 0, which cannot expose an
    // offset bug: subtracting 0 is a no-op. Add a clip that starts at 1000.
    reduce(
        &mut p,
        EditorCommand::AddClip {
            clip: clip("off", 1000.0, 3000.0),
            trackId: Some("t1".into()),
        },
    );

    // Playhead 1500 on a clip starting at 1000 -> the UI sends 500.
    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "off".into(),
            property: "opacity".into(),
            timeMs: 500.0,
            value: serde_json::json!(40.0),
            interpolation: None,
            keyframeId: Some("kf".into()),
        }
    ));

    let times: Vec<f64> = p.keyframes_by_clip["off"]["opacity"]["keyframes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["time"].as_f64().unwrap())
        .collect();
    assert_eq!(
        times,
        vec![500.0],
        "the reducer must store the clip-local value verbatim — re-applying the \
         clip offset here would collapse offset-clip keyframes to 0"
    );
}

#[test]
fn keyframe_commands_guard_missing_clip_and_missing_key() {
    let mut p = seeded();
    assert!(!reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "nope".into(),
            property: "opacity".into(),
            timeMs: 0.0,
            value: serde_json::json!(1.0),
            interpolation: None,
            keyframeId: None,
        }
    ));
    assert!(!reduce(
        &mut p,
        EditorCommand::KeyframeRemove {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "missing".into(),
        }
    ));
    assert!(!reduce(
        &mut p,
        EditorCommand::KeyframeUpdate {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "missing".into(),
            value: Some(serde_json::json!(1.0)),
            interpolation: None,
        }
    ));
    assert!(!reduce(
        &mut p,
        EditorCommand::KeyframeMove {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "missing".into(),
            timeMs: 10.0,
        }
    ));
    // Nothing was created by the rejected edits.
    assert!(p.keyframes_by_clip.is_empty());
}

#[test]
fn keyframe_update_remove_move_round_trip() {
    let mut p = seeded();
    reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "scale".into(),
            timeMs: 0.0,
            value: serde_json::json!(100.0),
            interpolation: None,
            keyframeId: Some("k1".into()),
        },
    );
    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeUpdate {
            clipId: "a".into(),
            property: "scale".into(),
            keyframeId: "k1".into(),
            value: Some(serde_json::json!(250.0)),
            interpolation: Some("hold".into()),
        }
    ));
    let k = &p.keyframes_by_clip["a"]["scale"]["keyframes"][0];
    assert_eq!(k["value"].as_f64().unwrap(), 250.0);
    assert_eq!(k["interpolation"], "hold");

    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeMove {
            clipId: "a".into(),
            property: "scale".into(),
            keyframeId: "k1".into(),
            timeMs: 800.0,
        }
    ));
    assert_eq!(
        p.keyframes_by_clip["a"]["scale"]["keyframes"][0]["time"]
            .as_f64()
            .unwrap(),
        800.0
    );

    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeRemove {
            clipId: "a".into(),
            property: "scale".into(),
            keyframeId: "k1".into(),
        }
    ));
    assert!(p.keyframes_by_clip["a"]["scale"]["keyframes"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn mask_add_update_remove_on_clip_bag() {
    let mut p = seeded();
    let oval = serde_json::json!({
        "id": "m1", "enabled": true, "type": "oval",
        "centerX": 540.0, "centerY": 960.0, "radiusX": 108.0, "radiusY": 192.0
    });
    assert!(reduce(
        &mut p,
        EditorCommand::MaskAdd {
            clipId: "a".into(),
            mask: oval.clone(),
            effectId: None,
        }
    ));
    let arr = p.clips["a"].details["masks"]["masks"].as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], "m1");
    assert_eq!(arr[0]["type"], "oval");

    // Duplicate id is rejected (guards keep the bag addressable).
    assert!(!reduce(
        &mut p,
        EditorCommand::MaskAdd {
            clipId: "a".into(),
            mask: oval.clone(),
            effectId: None,
        }
    ));

    let mut moved = oval.clone();
    moved["centerX"] = serde_json::json!(270.0);
    assert!(reduce(
        &mut p,
        EditorCommand::MaskUpdate {
            clipId: "a".into(),
            maskId: "m1".into(),
            mask: moved,
            effectId: None,
        }
    ));
    let arr = p.clips["a"].details["masks"]["masks"].as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert!((arr[0]["x"].as_f64().unwrap() - 0.25).abs() < 1e-9);

    assert!(reduce(
        &mut p,
        EditorCommand::MaskRemove {
            clipId: "a".into(),
            maskId: "m1".into(),
            effectId: None,
        }
    ));
    assert!(p.clips["a"].details["masks"]["masks"]
        .as_array()
        .unwrap()
        .is_empty());
}

/// `< 3` custom points and a missing effect both reject without mutating.
#[test]
fn mask_add_rejects_invalid_geometry_and_missing_effect() {
    let mut p = seeded();
    let bad = serde_json::json!({
        "id": "m1", "enabled": true, "type": "custom",
        "points": [{"x": 0.0, "y": 0.0}, {"x": 1.0, "y": 1.0}]
    });
    assert!(!reduce(
        &mut p,
        EditorCommand::MaskAdd {
            clipId: "a".into(),
            mask: bad,
            effectId: None,
        }
    ));
    assert!(p.clips["a"].details.get("masks").is_none());

    assert!(!reduce(
        &mut p,
        EditorCommand::MaskAdd {
            clipId: "a".into(),
            mask: serde_json::json!({
                "id": "m2", "enabled": true, "type": "oval",
                "centerX": 0.0, "centerY": 0.0, "radiusX": 1.0, "radiusY": 1.0
            }),
            effectId: Some("no-such-effect".into()),
        }
    ));
}

/// §2 rectangle: SHAPE_ADD only accepts a real Shape and fills the keys
/// `render_shape` reads.
#[test]
fn shape_add_requires_shape_type_and_fills_render_fields() {
    let mut p = seeded();
    let mut shape = clip("s1", 0.0, 5000.0);
    shape.clip_type = ClipType::Shape;
    shape.details = serde_json::json!({});
    assert!(reduce(
        &mut p,
        EditorCommand::ShapeAdd {
            clip: shape,
            trackId: Some("t1".into()),
        }
    ));
    let d = &p.clips["s1"].details;
    assert_eq!(d["backgroundColor"], "#808080");
    assert_eq!(d["borderRadius"].as_f64().unwrap(), 0.0);
    assert_eq!(d["width"].as_f64().unwrap(), 100.0);
    assert_eq!(d["height"].as_f64().unwrap(), 100.0);
    assert!(p.tracks["t1"].clip_ids.contains(&"s1".to_string()));

    // A non-shape payload must not slip through this path.
    let mut text = clip("s2", 0.0, 5000.0);
    text.clip_type = ClipType::Text;
    assert!(!reduce(
        &mut p,
        EditorCommand::ShapeAdd {
            clip: text,
            trackId: Some("t1".into()),
        }
    ));
    assert!(!p.clips.contains_key("s2"));
}

#[test]
fn shared_mask_asset_commands_propagate_edit_and_unlink() {
    let mut p = create_empty_project("t");
    reduce(
        &mut p,
        EditorCommand::AddTrack {
            track: track("t1", 0),
        },
    );
    reduce(
        &mut p,
        EditorCommand::AddClip {
            clip: clip("a", 0.0, 1000.0),
            trackId: Some("t1".into()),
        },
    );
    p.clips.get_mut("a").unwrap().applied_effects.push(AppliedEffect {
        id: "fx1".into(),
        kind: "blur".into(),
        params: json!({}),
        enabled: true,
    });

    let asset = json!({
        "id": "a1",
        "mask": {
            "enabled": true, "type": "rectangle",
            "x": 100.0, "y": 50.0, "width": 200.0, "height": 100.0,
            "feather": 0.0, "opacity": 100.0, "inverted": false
        }
    });
    assert!(reduce(
        &mut p,
        EditorCommand::MaskAssetCreate {
            clipId: "a".into(),
            asset,
            effectId: None,
        }
    ));
    assert!(reduce(
        &mut p,
        EditorCommand::MaskAssetLink {
            clipId: "a".into(),
            assetId: "a1".into(),
            effectId: Some("fx1".into()),
        }
    ));
    assert_eq!(
        p.clips["a"].details["masks"]["masks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Editing the effect binding edits the shared asset (revision bump) and
    // rewrites the clip binding too.
    assert!(reduce(
        &mut p,
        EditorCommand::MaskUpdate {
            clipId: "a".into(),
            maskId: "a1".into(),
            mask: json!({
                "enabled": true, "type": "rectangle",
                "x": 400.0, "y": 100.0, "width": 300.0, "height": 150.0,
                "feather": 0.0, "opacity": 100.0, "inverted": false
            }),
            effectId: Some("fx1".into()),
        }
    ));
    let assets = &p.clips["a"].details["maskAssets"]["assets"];
    assert_eq!(assets[0]["revision"], 2);
    let clip_binding = &p.clips["a"].details["masks"]["masks"][0];
    let effect_binding = &p.clips["a"].applied_effects[0].params["effectMasks"]["masks"][0];
    assert_eq!(clip_binding["maskAssetRevision"], 2);
    assert_eq!(effect_binding["maskAssetRevision"], 2);
    assert_eq!(clip_binding["x"], effect_binding["x"]);

    // Deleting one binding unlinks only; the asset stays referenced once.
    assert!(reduce(
        &mut p,
        EditorCommand::MaskRemove {
            clipId: "a".into(),
            maskId: "a1".into(),
            effectId: Some("fx1".into()),
        }
    ));
    assert!(p.clips["a"].applied_effects[0].params["effectMasks"]["masks"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        p.clips["a"].details["masks"]["masks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Reference guard: plain delete refuses, forced delete removes both.
    assert!(!reduce(
        &mut p,
        EditorCommand::MaskAssetDelete {
            clipId: "a".into(),
            assetId: "a1".into(),
            force: false,
        }
    ));
    assert!(reduce(
        &mut p,
        EditorCommand::MaskAssetDelete {
            clipId: "a".into(),
            assetId: "a1".into(),
            force: true,
        }
    ));
    assert!(p.clips["a"].details.get("maskAssets").is_none());
    assert!(p.clips["a"].details["masks"]["masks"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn phase1_unknown_interpolation_writes_are_rejected() {
    let mut p = create_empty_project("t");
    reduce(
        &mut p,
        EditorCommand::AddTrack {
            track: track("t1", 0),
        },
    );
    reduce(
        &mut p,
        EditorCommand::AddClip {
            clip: clip("a", 0.0, 1000.0),
            trackId: Some("t1".into()),
        },
    );
    assert!(!reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 0.0,
            value: json!(0.0),
            interpolation: Some("mystery-mode".into()),
            keyframeId: None,
        }
    ));
    assert!(p.keyframes_by_clip.get("a").is_none());

    assert!(reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 0.0,
            value: json!(0.0),
            interpolation: Some("bezier".into()),
            keyframeId: None,
        }
    ));
    let id = p.keyframes_by_clip["a"]["opacity"]["keyframes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!reduce(
        &mut p,
        EditorCommand::KeyframeUpdate {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: id,
            value: None,
            interpolation: Some("mystery-mode".into()),
        }
    ));
}

#[test]
fn phase1_malformed_track_is_not_silently_replaced() {
    let mut p = create_empty_project("t");
    reduce(
        &mut p,
        EditorCommand::AddTrack {
            track: track("t1", 0),
        },
    );
    reduce(
        &mut p,
        EditorCommand::AddClip {
            clip: clip("a", 0.0, 1000.0),
            trackId: Some("t1".into()),
        },
    );
    p.keyframes_by_clip.insert(
        "a".into(),
        json!({"opacity": {"keyframes": "not-an-array"}}),
    );
    let before = p.keyframes_by_clip.clone();
    assert!(!reduce(
        &mut p,
        EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 0.0,
            value: json!(1.0),
            interpolation: None,
            keyframeId: None,
        }
    ));
    assert_eq!(p.keyframes_by_clip, before, "failed command must mutate nothing");
}
