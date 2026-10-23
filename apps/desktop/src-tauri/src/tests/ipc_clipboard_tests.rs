use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::preview_loop::*;
use crate::preview_pipeline::*;
use crate::*;
use octavius_playback::scene::*;

use super::helpers::*;

/// Batch endpoint contract: the exact begin ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ N dispatch ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ end sequence the
/// `octavius_batch_*` commands execute costs ONE undo entry, and a single
/// undo restores the pre-batch state. Cancel(true) rolls back instead.
#[test]
fn batch_endpoint_contract_gesture_costs_one_entry_with_rollback() {
    use octavius_core::commands::EditorCommand;
    let mut s = seeded_store();
    let h0 = s.history.depth();
    // The three calls below are what octavius_batch_begin/end wrap.
    s.begin_batch();
    assert!(s.dispatch(EditorCommand::SetZoom { zoom: 2.0 }));
    assert!(s.dispatch(EditorCommand::SetZoom { zoom: 3.0 }));
    s.end_batch();
    assert_eq!(s.history.depth(), h0 + 1, "batched gesture = one entry");
    assert!(s.undo());
    assert_eq!(s.history.depth(), h0);

    // Cancel path: begin ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ mutate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ cancel(true) leaves no trace and
    // rolls the project back (seeded history is empty, so assert state).
    let zoom_before = s.project.ui.zoom;
    s.begin_batch();
    assert!(s.dispatch(EditorCommand::SetZoom { zoom: 9.0 }));
    s.cancel_batch(true);
    assert_eq!(s.history.depth(), h0, "cancelled batch burns no entry");
    assert_eq!(
        s.project.ui.zoom, zoom_before,
        "cancel(true) restores state"
    );
}


/// Clipboard copy ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ paste is ONE undo entry through the endpoint path.
#[test]
fn clipboard_endpoint_contract_paste_is_one_undo_entry() {
    use octavius_core::commands::EditorCommand;
    let mut s = seeded_store();
    assert!(s.copy_to_clipboard(&["a".to_string()]));
    let h0 = s.history.depth();
    assert!(s.dispatch(EditorCommand::PasteAtPlayhead { playheadMs: None }));
    assert_eq!(s.history.depth(), h0 + 1);
    assert_eq!(s.project.clips.len(), 2);
}


/// Keyframe endpoint contract: add ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ update ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ move ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ remove on one key.
#[test]
fn keyframe_endpoint_contract_round_trip() {
    use octavius_core::commands::EditorCommand;
    let mut s = seeded_store();
    assert!(s.dispatch(EditorCommand::KeyframeAdd {
        clipId: "a".into(),
        property: "opacity".into(),
        timeMs: 0.0,
        value: serde_json::json!(100.0),
        interpolation: None,
        keyframeId: Some("k1".into()),
    }));
    assert!(s.dispatch(EditorCommand::KeyframeUpdate {
        clipId: "a".into(),
        property: "opacity".into(),
        keyframeId: "k1".into(),
        value: Some(serde_json::json!(50.0)),
        interpolation: None,
    }));
    assert!(s.dispatch(EditorCommand::KeyframeMove {
        clipId: "a".into(),
        property: "opacity".into(),
        keyframeId: "k1".into(),
        timeMs: 400.0,
    }));
    let k = &s.project.keyframes_by_clip["a"]["opacity"]["keyframes"][0];
    assert_eq!(k["value"].as_f64().unwrap(), 50.0);
    assert_eq!(k["time"].as_f64().unwrap(), 400.0);
    assert!(s.dispatch(EditorCommand::KeyframeRemove {
        clipId: "a".into(),
        property: "opacity".into(),
        keyframeId: "k1".into(),
    }));
}


/// Mask endpoint contract: the bag is canonicalized into element fractions.
#[test]
fn mask_endpoint_contract_canonicalizes_into_details() {
    use octavius_core::commands::EditorCommand;
    let mut s = seeded_store();
    assert!(s.dispatch(EditorCommand::MaskAdd {
        clipId: "a".into(),
        mask: serde_json::json!({
            "id": "m1", "enabled": true, "type": "oval",
            "centerX": 540.0, "centerY": 960.0, "radiusX": 108.0, "radiusY": 192.0
        }),
        effectId: None,
    }));
    let arr = s.project.clips["a"].details["masks"]["masks"]
        .as_array()
        .unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], "m1");
    // Root-sequence canvas is 1080x1920 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ centre lands at (0.5, 0.5).
    assert!((arr[0]["x"].as_f64().unwrap() - 0.5).abs() < 1e-9);
}


/// Shape endpoint contract: a real Shape clip carrying the render keys.
#[test]
fn shape_endpoint_contract_emits_real_shape() {
    use octavius_app::timeline_ops::{add_shape_at, DEFAULT_SHAPE_COLOR};
    use octavius_core::model::ClipType;
    let mut s = seeded_store();
    let id = add_shape_at(
        &mut s,
        "v1",
        1000.0,
        5000.0,
        10.0,
        20.0,
        300.0,
        150.0,
        DEFAULT_SHAPE_COLOR,
        8.0,
    )
    .expect("shape created");
    let clip = &s.project.clips[&id];
    assert_eq!(clip.clip_type, ClipType::Shape);
    assert_eq!(clip.details["width"].as_f64().unwrap(), 300.0);
    assert_eq!(clip.details["height"].as_f64().unwrap(), 150.0);
    assert_eq!(clip.details["borderRadius"].as_f64().unwrap(), 8.0);
    assert_eq!(clip.transform.x, 10.0);
    assert_eq!(clip.transform.y, 20.0);
}


/// Effect-clipboard endpoint contract: fresh ids, force-enabled, no __preset.
#[test]
fn effect_clipboard_endpoint_contract_fresh_ids() {
    use octavius_core::commands::EditorCommand;
    use octavius_core::model::AppliedEffect;
    let mut s = seeded_store();
    s.project
        .clips
        .get_mut("a")
        .unwrap()
        .applied_effects
        .push(AppliedEffect {
            id: "e1".into(),
            kind: "blur".into(),
            params: serde_json::json!({"radius": 2.0, "__preset": "x"}),
            enabled: false,
        });
    assert!(s.copy_effects_to_clipboard("a", None));
    assert!(s.dispatch(EditorCommand::EffectPaste { clipId: "a".into() }));
    let fx = &s.project.clips["a"].applied_effects;
    assert_eq!(fx.len(), 2);
    assert_ne!(fx[1].id, "e1");
    assert!(fx[1].enabled);
    assert!(fx[1].params.get("__preset").is_none());
}


