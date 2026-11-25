//! Constants and pure keyframe normalisation for the Keyframes panel.
//! Ground truth: `panels/keyframe-panel.tsx`, `curves/graph/curve-tab.tsx`,
//! `curves/use-curve-staging.ts`, `lib/numeric.ts` and `captures/react/S009_keyframes.png`.

use serde_json::{json, Value};

pub const ANIMATION_TRACKS: &str = "Animation tracks";
pub const ANIMATED_COUNT: &str = "0 animated";
pub const MOTION_HEADER: &str = "Motion";
pub const MOTION_PROPERTIES: [&str; 7] = [
    "Position X", "Position Y", "Scale", "Rotation", "Anchor X", "Anchor Y", "Opacity",
];
pub const VISIBLE_MOTION_ROWS: usize = 4;
pub const SELECTED_KEYFRAME: &str = "Selected keyframe";
pub const AUTO_BADGE: &str = "AUTO";
pub const EMPTY_HINT: &str = "Select a property track, then a keyframe, to edit it here.";
pub const NO_KEYFRAMES_HINT: &str =
    "No keyframes yet. Toggle a stopwatch in the Inspector, or pick a property above and press the plus button.";
pub const TIMELINE_HEADER: &str = "Timeline";

pub fn default_value(property: &str) -> f64 {
    match property {
        "scale" | "opacity" => 100.0,
        "anchorX" | "anchorY" => 50.0,
        _ => 0.0,
    }
}

/// Stable de-dup for atomic property batches: a mask run yields six affine
/// channels; duplicates must not become two undo entries. Routed through the
/// real `RemoveKeyframeTracks` command by `KeyframeControl::ClearClip`.
pub fn dedup_properties(props: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in props {
        if !out.contains(p) { out.push(p.clone()); }
    }
    out
}

/// Sorted `(id, time)` from an engine-owned track value. Legacy tracks without
/// ids (the fixture) get deterministic positional ids.
pub fn track_keys(track: Option<&Value>) -> Vec<(String, f64)> {
    let Some(keys) = track.and_then(|v| v.get("keyframes")).and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out: Vec<(String, f64)> = keys
        .iter()
        .enumerate()
        .filter_map(|(i, k)| {
            let time = k.get("time")?.as_f64()?;
            let id = k.get("id").and_then(Value::as_str)
                .map(str::to_string).unwrap_or_else(|| format!("kf-{i}"));
            Some((id, time))
        })
        .collect();
    out.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Value sampled from the committed track at a local time. NOTE: this is a
/// linear numeric sampling approximation — React `keyframe-engine.ts::getValue`
/// honours bezier handles and easing presets. Eased sampling is Deferred.
pub fn value_at(track: Option<&Value>, time_ms: f64, property: &str) -> Value {
    let Some(keys) = track.and_then(|v| v.get("keyframes")).and_then(Value::as_array) else {
        return json!(default_value(property));
    };
    let mut sorted: Vec<&Value> = keys.iter().collect();
    sorted.sort_by(|a, b| {
        a.get("time").and_then(Value::as_f64).unwrap_or(0.0)
            .partial_cmp(&b.get("time").and_then(Value::as_f64).unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let time = |k: &&Value| k.get("time").and_then(Value::as_f64).unwrap_or(0.0);
    let value = |k: &&Value| k.get("value").cloned().unwrap_or_else(|| json!(default_value(property)));
    if let Some(k) = sorted.iter().find(|k| (time(k) - time_ms).abs() < 1e-6) {
        return value(k);
    }
    let left = sorted.iter().filter(|k| time(k) < time_ms).last();
    let right = sorted.iter().find(|k| time(k) > time_ms);
    match (left, right) {
        (Some(a), Some(b)) => match (value(a).as_f64(), value(b).as_f64()) {
            (Some(x), Some(y)) => {
                let span = time(b) - time(a);
                let t = if span > 0.0 { ((time_ms - time(a)) / span).clamp(0.0, 1.0) } else { 0.0 };
                json!(x + (y - x) * t)
            }
            _ => value(a),
        },
        (Some(a), _) => value(a),
        (_, Some(b)) => value(b),
        _ => json!(default_value(property)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::keyframes_panel::keyframes_actions::{
        build_command, kf_epsilon, normalize_time, normalize_value, prev_next_target,
        property_path, ControlKind, CurveDraft, KeyframeContext, KeyframeControl, CONTROL_MAP,
    };
    use octavius_app::dispatch::Store;
    use octavius_core::commands::EditorCommand;

    fn opacity_track() -> Value {
        json!({"property":"opacity","keyframes":[
            {"id":"k1","time":0.0,"value":0.0,"interpolation":"linear"},
            {"id":"k2","time":1000.0,"value":100.0,"interpolation":"linear"},
            {"id":"k3","time":3000.0,"value":50.0,"interpolation":"linear"}]})
    }

    fn ctx() -> KeyframeContext {
        KeyframeContext {
            clip_id: "c1".into(), property: "opacity".into(), has_selected_property: true,
            clip_from_ms: 100.0, local_time_ms: 1000.0, fps: 30.0,
            track: Some(opacity_track()),
            all_tracks: vec![("opacity".into(), opacity_track())],
            has_any_keyframes: true, selected_keyframe_id: Some("k1".into()), draft: None,
        }
    }

    #[test]
    fn keyframe_panel_strings_are_exact() {
        assert_eq!(ANIMATION_TRACKS, "Animation tracks");
        assert_eq!(ANIMATED_COUNT, "0 animated");
        assert_eq!(MOTION_HEADER, "Motion");
        assert_eq!(MOTION_PROPERTIES.len(), 7);
        assert_eq!(MOTION_PROPERTIES[0], "Position X");
        assert_eq!(MOTION_PROPERTIES[3], "Rotation");
        assert_eq!(MOTION_PROPERTIES[6], "Opacity");
        assert_eq!(VISIBLE_MOTION_ROWS, 4);
        assert_eq!(SELECTED_KEYFRAME, "Selected keyframe");
        assert_eq!(AUTO_BADGE, "AUTO");
        assert_eq!(EMPTY_HINT, "Select a property track, then a keyframe, to edit it here.");
        assert_eq!(NO_KEYFRAMES_HINT, "No keyframes yet. Toggle a stopwatch in the Inspector, or pick a property above and press the plus button.");
        assert_eq!(TIMELINE_HEADER, "Timeline");
    }

    #[test]
    fn normalisation_matches_react_ms_rounding_epsilon_and_dedup() {
        // React uses Math.round(localMs) verbatim: no frame quantisation, no upper clamp.
        assert_eq!(normalize_time(1016.6), 1017.0);
        assert_eq!(normalize_time(1016.4), 1016.0);
        assert_eq!(normalize_time(-5.0), 0.0);
        assert_eq!(normalize_time(9000.0), 9000.0);
        // React kfEpsilon(fps) = max(8, 1000/fps/2).
        assert!((kf_epsilon(30.0) - 16.666666666666668).abs() < 1e-9);
        assert_eq!(kf_epsilon(120.0), 8.0);
        assert_eq!(kf_epsilon(25.0), 20.0);
        assert!((kf_epsilon(0.0) - 16.666666666666668).abs() < 1e-9);
        assert_eq!(property_path(None), "positionX");
        assert_eq!(property_path(Some(6)), "opacity");
        assert_eq!(property_path(Some(99)), "positionX");
        assert_eq!(dedup_properties(&["scale".into(), "scale".into(), "opacity".into()]),
                   vec!["scale".to_string(), "opacity".to_string()]);
        assert_eq!(normalize_value("opacity", 140.0), 100.0);
        assert_eq!(normalize_value("scale", 0.5), 1.0);
        assert_eq!(normalize_value("rotation", -900.0), -360.0);
        assert_eq!(normalize_value("positionX", f64::NAN), 0.0);
        assert_eq!(track_keys(Some(&json!({"keyframes":[{"time":900.0},{"time":100.0,"id":"a"}]}))),
                   vec![("a".into(), 100.0), ("kf-0".into(), 900.0)]);
    }

    #[test]
    fn enabled_controls_map_to_real_commands_and_stubs_map_to_none() {
        let staged = KeyframeContext {
            draft: Some(CurveDraft {
                clip_id: "c1".into(), property: "opacity".into(),
                committed: json!({"keyframes":[]}),
                staged: json!({"keyframes":[{"id":"k9","time":1.0,"value":1.0}]}),
            }),
            ..ctx()
        };
        for (_, control, kind) in CONTROL_MAP {
            let c = if matches!(control, KeyframeControl::CurveReset | KeyframeControl::CurveRevert | KeyframeControl::CurveApply) {
                &staged
            } else { &ctx() };
            let built = build_command(c, control);
            if *kind == ControlKind::Command { assert!(built.is_some(), "{control:?} must build a command"); }
            else { assert!(built.is_none(), "{control:?} is UI-only/stub and must dispatch nothing"); }
        }
        let mut disabled = ctx();
        disabled.clip_id.clear();
        assert!(build_command(&disabled, &KeyframeControl::AddKeyframe).is_none());
    }

    #[test]
    fn stale_ids_wrong_properties_and_wrong_clips_are_declined() {
        let bad = KeyframeControl::UpdateKeyframe {
            keyframe_id: "not-a-key".into(), value: json!(1.0), interpolation: None,
        };
        assert!(build_command(&ctx(), &bad).is_none());
        let move_bad = KeyframeControl::MoveKeyframe { keyframe_id: "not-a-key".into(), time_ms: 500.0 };
        assert!(build_command(&ctx(), &move_bad).is_none());
        // A selected id that is not in the committed track must not be dispatched.
        let mut stale = ctx();
        stale.selected_keyframe_id = Some("k-from-another-clip".into());
        assert!(build_command(&stale, &KeyframeControl::DeleteKeyframe).is_none());
        // Drafts are bound to both property and clip.
        let mut c = ctx();
        c.draft = Some(CurveDraft { clip_id: "c1".into(), property: "rotation".into(),
                                    committed: json!({}), staged: json!({}) });
        assert!(build_command(&c, &KeyframeControl::CurveApply).is_none());
        c.draft = Some(CurveDraft { clip_id: "c2".into(), property: "opacity".into(),
                                    committed: json!({}), staged: json!({"keyframes":[]}) });
        assert!(build_command(&c, &KeyframeControl::CurveApply).is_none());
        assert!(build_command(&c, &KeyframeControl::CurveRevert).is_none());
        assert!(build_command(&c, &KeyframeControl::CurveReset).is_none());
    }

    #[test]
    fn delete_uses_kf_epsilon_and_navigation_scans_all_properties() {
        let mut c = ctx();
        c.selected_keyframe_id = None;
        c.local_time_ms = 1008.0; // within epsilon(30)=16.67 of k2 at 1000
        assert!(matches!(build_command(&c, &KeyframeControl::DeleteKeyframe),
                         Some(EditorCommand::KeyframeRemove { ref keyframeId, .. }) if keyframeId == "k2"));
        c.local_time_ms = 1030.0; // outside epsilon — no delete
        assert!(build_command(&c, &KeyframeControl::DeleteKeyframe).is_none());

        // No property selected ⇒ scan every property on the clip and report
        // the property of the target so the panel can select it.
        let mut all = ctx();
        all.has_selected_property = false;
        all.selected_keyframe_id = None;
        all.local_time_ms = 1000.0;
        all.track = None;
        all.all_tracks = vec![
            ("positionX".into(), json!({"keyframes":[{"id":"px","time":500.0,"value":0.0}]})),
            ("opacity".into(), json!({"keyframes":[{"id":"op","time":3000.0,"value":1.0}]})),
        ];
        assert_eq!(prev_next_target(&all, false), Some(("opacity".into(), 3000.0)));
        assert_eq!(prev_next_target(&all, true), Some(("positionX".into(), 500.0)));
        assert!(matches!(build_command(&all, &KeyframeControl::NextKeyframe),
                         Some(EditorCommand::SetPlayhead { timeMs }) if timeMs == 3100.0));
    }

    #[test]
    fn typed_keyframe_actions_mutate_the_authoritative_store() {
        let mut store = Store::new("P11 Contract");
        store.project = octavius_core::fixtures::create_test_project("P11 Contract");
        let clip = "clip-video-interview-1";
        store.project.ui.selection = vec![clip.to_string()];
        store.project.ui.playhead_time = store.project.clips[clip].display.from + 1000.0;
        let add = build_command(&KeyframeContext::from_project(&store.project, Some(6), None, None),
                                &KeyframeControl::AddKeyframe).expect("add must build");
        assert!(store.dispatch(add));
        let track = store.project.keyframes_by_clip[clip]["opacity"].clone();
        let id = track["keyframes"][0]["id"].as_str().unwrap().to_string();
        assert_eq!(track["keyframes"][0]["time"], json!(1000.0));
        assert_eq!(track["keyframes"][0]["value"], json!(100.0));

        let update = KeyframeControl::UpdateKeyframe {
            keyframe_id: id.clone(), value: json!(42.0), interpolation: Some("hold".into()),
        };
        let c = KeyframeContext::from_project(&store.project, Some(6), Some(id.clone()), None);
        assert!(store.dispatch(build_command(&c, &update).unwrap()));
        let track = store.project.keyframes_by_clip[clip]["opacity"].clone();
        assert_eq!(track["keyframes"][0]["value"], json!(42.0));
        assert_eq!(track["keyframes"][0]["interpolation"], json!("hold"));

        let move_cmd = KeyframeControl::MoveKeyframe { keyframe_id: id.clone(), time_ms: 1500.6 };
        let c = KeyframeContext::from_project(&store.project, Some(6), Some(id.clone()), None);
        assert!(store.dispatch(build_command(&c, &move_cmd).unwrap()));
        assert_eq!(store.project.keyframes_by_clip[clip]["opacity"]["keyframes"][0]["time"], json!(1501.0));

        let c = KeyframeContext::from_project(&store.project, Some(6), Some(id.clone()), None);
        assert!(store.dispatch(build_command(&c, &KeyframeControl::DeleteKeyframe).unwrap()));
        assert!(store.project.keyframes_by_clip[clip]["opacity"]["keyframes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn clear_clip_batches_deduped_properties_and_rejects_empty_bags() {
        let mut c = ctx();
        c.all_tracks = vec![
            ("opacity".into(), opacity_track()),
            ("opacity".into(), opacity_track()),
            ("scale".into(), opacity_track()),
        ];
        let cmd = build_command(&c, &KeyframeControl::ClearClip).unwrap();
        let EditorCommand::RemoveKeyframeTracks { properties, .. } = cmd else { panic!("expected REMOVE_KEYFRAME_TRACKS") };
        assert_eq!(properties, vec!["opacity".to_string(), "scale".to_string()]);
        assert!(matches!(build_command(&c, &KeyframeControl::ClearClipAll), Some(EditorCommand::ClearKeyframesForClip { .. })));

        let mut store = Store::new("P11 Empty Bag");
        store.project = octavius_core::fixtures::create_test_project("P11 Empty Bag");
        let clip = "clip-video-interview-1";
        store.project.keyframes_by_clip.clear();
        store.project.ui.selection = vec![clip.to_string()];
        store.project.keyframes_by_clip.insert(clip.into(), json!({"opacity":{"keyframes":[]}}));
        let empty = KeyframeContext::from_project(&store.project, Some(6), None, None);
        assert!(!empty.has_any_keyframes);
        assert!(build_command(&empty, &KeyframeControl::ClearClipAll).is_none());
        assert!(build_command(&empty, &KeyframeControl::ClearClip).is_none());
    }

    #[test]
    fn curve_actions_dispatch_atomic_wire_commands() {
        let mut c = ctx();
        c.draft = Some(CurveDraft {
            clip_id: "c1".into(), property: "opacity".into(),
            committed: json!({"keyframes":[]}),
            staged: json!({"keyframes":[{"id":"k9","time":1.0,"value":1.0}]}),
        });
        let apply = build_command(&c, &KeyframeControl::CurveApply).unwrap();
        let EditorCommand::SetKeyframeTracks { clipId, tracks } = apply else { panic!("expected SET_KEYFRAME_TRACKS") };
        assert_eq!(clipId, "c1");
        assert_eq!(tracks["opacity"]["keyframes"][0]["id"], json!("k9"));
        let reset = build_command(&c, &KeyframeControl::CurveReset).unwrap();
        assert!(matches!(reset, EditorCommand::SetKeyframeTrack { ref property, .. } if property == "opacity"));
    }
}
