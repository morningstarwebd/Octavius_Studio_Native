    use super::*;
    use std::collections::HashMap;
    use ner_protocol::snapshot::Effect;
    use ner_snapshot::KeyframeTrack;
    use serde_json::json;
    use crate::types::*;

    /// The property key convention `evaluate_effect` reads.
    fn prop(effect_id: &str, param: &str) -> String {
        format!("effect.{effect_id}.{param}")
    }

    fn kf(
        time: f64,
        value: f64,
        interpolation: &str,
        preset_id: Option<&str>,
    ) -> ner_snapshot::Keyframe {
        ner_snapshot::Keyframe {
            time,
            value,
            interpolation: interpolation.to_string(),
            out_handle: None,
            in_handle: None,
            preset_id: preset_id.map(|s| s.to_string()),
            preset_params: None,
        }
    }

    fn track(
        property: &str,
        default_value: f64,
        keyframes: Vec<ner_snapshot::Keyframe>,
    ) -> KeyframeTrack {
        KeyframeTrack {
            property: property.to_string(),
            default_value,
            keyframes,
        }
    }

    /// A 0 -> 100 ramp on `param`, eased with `preset_id` on the outgoing
    /// segment. Browser-space values, exactly as the panel would persist them.
    fn ramp_track(effect_id: &str, param: &str, preset_id: &str) -> (String, KeyframeTrack) {
        let key = prop(effect_id, param);
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "preset", Some(preset_id)),
                kf(1000.0, 100.0, "preset", None),
            ],
        );
        (key, t)
    }

    fn brightness_effect(effect_id: &str, brightness: f64) -> Effect {
        Effect {
            id: effect_id.to_string(),
            kind: "brightness".to_string(),
            params: [("brightness".to_string(), json!(brightness))]
                .into_iter()
                .collect(),
            enabled: true,
        }
    }

    fn named_effect(kind: &str, params: serde_json::Map<String, serde_json::Value>) -> Effect {
        Effect {
            id: "fx-bc".to_string(),
            kind: kind.to_string(),
            params: params.into_iter().collect(),
            enabled: true,
        }
    }

    fn eval_static(effect: &Effect) -> EvaluatedEffect {
        evaluate_effect(effect, 0, None, 250.0, "clip-1", 7, false)
    }

    #[test]
    fn format_timecode_counts_frames() {
        assert_eq!(format_timecode(0.0, 30.0), "00:00:00:00");
        assert_eq!(format_timecode(1000.0, 30.0), "00:00:01:00");
        assert_eq!(format_timecode(1500.0, 30.0), "00:00:01:15");
        assert_eq!(format_timecode(61_000.0, 25.0), "00:01:01:00");
        assert_eq!(format_timecode(-100.0, 30.0), "00:00:00:00");
    }

    #[test]
    fn timecode_text_comes_from_clip_time_and_fps() {
        set_sequence_fps(25.0);
        let out = evaluate_effect(
            &named_effect("timecode", serde_json::Map::new()),
            0,
            None,
            2000.0,
            "clip-1",
            7,
            false,
        );
        assert_eq!(out.text, "00:00:02:00", "got {}", out.text);
        set_sequence_fps(30.0);
    }

    #[test]
    fn simple_text_carries_the_authored_string() {
        let mut p = serde_json::Map::new();
        p.insert("text".to_string(), json!("Hello"));
        let out = eval_static(&named_effect("simple-text", p));
        assert_eq!(out.text, "Hello");
        assert_eq!(
            eval_static(&named_effect("simple-text", serde_json::Map::new())).text,
            ""
        );
    }

    #[test]
    fn clip_name_comes_from_the_owning_clip() {
        set_clip_name("My Clip");
        let out = eval_static(&named_effect("clip-name", serde_json::Map::new()));
        assert_eq!(out.text, "My Clip");
        set_clip_name("");
    }

    #[test]
    fn burnin_sources_format() {
        set_sequence_fps(30.0);
        set_clip_name("Scene 1");
        let mut p = serde_json::Map::new();
        p.insert("source".to_string(), json!("frame-number"));
        p.insert("prefix".to_string(), json!("F"));
        let out = evaluate_effect(
            &named_effect("metadata-burnin", p),
            0,
            None,
            1000.0,
            "clip-1",
            7,
            false,
        );
        assert_eq!(out.text, "F 30", "got {}", out.text);
        let mut q = serde_json::Map::new();
        q.insert("source".to_string(), json!("clip-name"));
        let out = evaluate_effect(
            &named_effect("metadata-burnin", q),
            0,
            None,
            1000.0,
            "clip-1",
            7,
            false,
        );
        assert_eq!(out.text, "Scene 1", "got {}", out.text);
        set_clip_name("");
    }

    #[test]
    fn batch_bc_string_select_and_bool_bridges_reach_canonical_params() {
        // Bokeh iris shape string -> numeric (donor default hexagon = 4).
        let mut p = serde_json::Map::new();
        p.insert("shape".to_string(), json!("square"));
        p.insert("amount".to_string(), json!(60.0));
        let out = eval_static(&named_effect("bokeh-blur", p));
        assert_eq!(out.params.bokeh_shape, 2.0);
        assert_eq!(out.params.bokeh_amount, 60.0);
        // Missing shape falls back to the donor default (hexagon).
        let out = eval_static(&named_effect("bokeh-blur", serde_json::Map::new()));
        assert_eq!(out.params.bokeh_shape, 4.0);
        // Channel dimensions string + repeat bool.
        let mut p = serde_json::Map::new();
        p.insert("dimensions".to_string(), json!("vertical"));
        p.insert("repeatEdgePixels".to_string(), json!(true));
        p.insert("red".to_string(), json!(50.0));
        let out = eval_static(&named_effect("channel-blur", p));
        assert_eq!(out.params.channel_dimensions, 2.0);
        assert!(out.params.channel_repeat_edge);
        assert_eq!(out.params.channel_blur[0], 50.0);
        // Donor default repeat_edge is false (unlike gaussian-blur's true).
        let out = eval_static(&named_effect("channel-blur", serde_json::Map::new()));
        assert!(!out.params.channel_repeat_edge);
        // Compound invert bool; focus shape/show.
        let mut p = serde_json::Map::new();
        p.insert("invert".to_string(), json!(true));
        let out = eval_static(&named_effect("compound-blur", p));
        assert!(out.params.compound_invert);
        let mut p = serde_json::Map::new();
        p.insert("shape".to_string(), json!("linear"));
        p.insert("show".to_string(), json!(true));
        let out = eval_static(&named_effect("focus-blur", p));
        assert_eq!(out.params.focus_shape, 1.0);
        assert!(out.params.focus_show);
        // Ultra output select + hex key color decode.
        let mut p = serde_json::Map::new();
        p.insert("output".to_string(), json!("alpha"));
        p.insert("setting".to_string(), json!("aggressive"));
        p.insert("keyColor".to_string(), json!("#ff0000"));
        p.insert("highlight".to_string(), json!(20.0));
        p.insert("choke".to_string(), json!(10.0));
        let out = eval_static(&named_effect("ultra-key", p));
        assert_eq!(out.params.ultra_output, 1.0);
        assert_eq!(out.params.ultra_setting, 2.0);
        assert_eq!(out.params.ultra_key_color, [255.0, 0.0, 0.0]);
        assert_eq!(out.params.ultra_highlight, 20.0);
        assert_eq!(out.params.ultra_choke, 10.0);
        // Donor default setting is Default (0).
        let out = eval_static(&named_effect("ultra-key", serde_json::Map::new()));
        assert_eq!(out.params.ultra_setting, 0.0);
        // Color-key hex decode + numeric tolerance/feather passthrough.
        let mut p = serde_json::Map::new();
        p.insert("color".to_string(), json!("#0000ff"));
        p.insert("tolerance".to_string(), json!(100.0));
        let out = eval_static(&named_effect("color-key", p));
        assert_eq!(out.params.color_key_color, [0.0, 0.0, 255.0]);
        assert_eq!(out.params.color_tolerance, 100.0);
        // Wave 1: hex colors, bools and selects reach canonical params.
        let mut p = serde_json::Map::new();
        p.insert("color".to_string(), json!("#ff0000"));
        p.insert("reverse".to_string(), json!(true));
        let out = eval_static(&named_effect("color-pass", p));
        assert_eq!(out.params.pass_key_color, [255.0, 0.0, 0.0]);
        assert!(out.params.pass_reverse);
        let mut p = serde_json::Map::new();
        p.insert("monochrome".to_string(), json!(true));
        p.insert("rr".to_string(), json!(50.0));
        let out = eval_static(&named_effect("channel-mix", p));
        assert!(out.params.mix_mono);
        assert_eq!(out.params.mix_matrix[0], 50.0);
        let mut p = serde_json::Map::new();
        p.insert("target".to_string(), json!("#ff0000"));
        p.insert("replace".to_string(), json!("#0000ff"));
        p.insert("solid".to_string(), json!(true));
        let out = eval_static(&named_effect("color-replace", p));
        assert_eq!(out.params.replace_target, [255.0, 0.0, 0.0]);
        assert_eq!(out.params.replace_color, [0.0, 0.0, 255.0]);
        assert!(out.params.replace_solid);
        let mut p = serde_json::Map::new();
        p.insert("background".to_string(), json!("custom"));
        p.insert("color".to_string(), json!("#123456"));
        p.insert("unmultiply".to_string(), json!(false));
        let out = eval_static(&named_effect("logo-cutout", p));
        assert_eq!(out.params.logo_bg, 2.0);
        assert_eq!(out.params.logo_color, [18.0, 52.0, 86.0]);
        assert!(!out.params.logo_unmult);
        // Logo unmultiply defaults true like the donor def.
        let out = eval_static(&named_effect("logo-cutout", serde_json::Map::new()));
        assert!(out.params.logo_unmult);
    }

    #[test]
    fn wave3_stylize_bridges_reach_canonical_params() {
        // Brush surface select + numeric passthrough.
        let mut p = serde_json::Map::new();
        p.insert("surface".to_string(), json!("white"));
        p.insert("angle".to_string(), json!(90.0));
        let out = eval_static(&named_effect("brush-strokes", p));
        assert_eq!(out.params.brush_surface, 2.0);
        assert_eq!(out.params.brush_angle_deg, 90.0);
        let out = eval_static(&named_effect("brush-strokes", serde_json::Map::new()));
        assert_eq!(out.params.brush_surface, 0.0);
        // Roughen edge-type select + hex edge color.
        let mut p = serde_json::Map::new();
        p.insert("edgeType".to_string(), json!("photocopy"));
        p.insert("edgeColor".to_string(), json!("#cc8033"));
        p.insert("border".to_string(), json!(12.0));
        let out = eval_static(&named_effect("roughen-edges", p));
        assert_eq!(out.params.rough_edge_type, 6.0);
        assert_eq!(out.params.rough_edge_color, [204.0, 128.0, 51.0]);
        assert_eq!(out.params.rough_border_px, 12.0);
        // Find-edges invert bool; mosaic numerics.
        let mut p = serde_json::Map::new();
        p.insert("invert".to_string(), json!(true));
        let out = eval_static(&named_effect("find-edges", p));
        assert!(out.params.edge_invert);
        let mut p = serde_json::Map::new();
        p.insert("horizontal".to_string(), json!(7.0));
        p.insert("softness".to_string(), json!(50.0));
        let out = eval_static(&named_effect("mosaic", p));
        assert_eq!(out.params.mosaic_bx, 7.0);
        assert_eq!(out.params.mosaic_soft, 50.0);
        // Stroke position select + hex color + only bool.
        let mut p = serde_json::Map::new();
        p.insert("position".to_string(), json!("inside"));
        p.insert("color".to_string(), json!("#ff0000"));
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("stroke", p));
        assert_eq!(out.params.stroke_position, 2.0);
        assert_eq!(out.params.stroke_color, [255.0, 0.0, 0.0]);
        assert!(out.params.stroke_only);
        // Strobe hex color + gate at clip-local time: period 0.5 s,
        // duration 0.05 s → open at 10 ms, closed at 300 ms.
        let mut p = serde_json::Map::new();
        p.insert("color".to_string(), json!("#ffffff"));
        p.insert("period".to_string(), json!(0.5));
        p.insert("duration".to_string(), json!(0.05));
        let effect = named_effect("strobe", p);
        let open = evaluate_effect(&effect, 0, None, 10.0, "clip-1", 7, false);
        assert!(open.params.strobe_on);
        assert_eq!(open.params.strobe_color, [255.0, 255.0, 255.0]);
        let closed = evaluate_effect(&effect, 0, None, 300.0, "clip-1", 7, false);
        assert!(!closed.params.strobe_on);
    }

    #[test]
    fn wave3_lights_bridges_reach_canonical_params() {
        // Echo numeric + hex glow color.
        let mut p = serde_json::Map::new();
        p.insert("echoes".to_string(), json!(6.0));
        p.insert("color".to_string(), json!("#ffd999"));
        let out = eval_static(&named_effect("echo-glow", p));
        assert_eq!(out.params.echo_count, 6.0);
        assert_eq!(out.params.echo_color, [255.0, 217.0, 153.0]);
        // Edge only-bool.
        let mut p = serde_json::Map::new();
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("edge-glow", p));
        assert!(out.params.edge_only);
        // Glint rays select + colorize.
        let mut p = serde_json::Map::new();
        p.insert("rays".to_string(), json!("8"));
        p.insert("colorize".to_string(), json!(50.0));
        let out = eval_static(&named_effect("glint", p));
        assert_eq!(out.params.glint_rays, 3.0);
        assert_eq!(out.params.glint_colorize, 50.0);
        let out = eval_static(&named_effect("glint", serde_json::Map::new()));
        assert_eq!(out.params.glint_rays, 1.0);
        // Leaks colors + mode select + clock precompute (speed 2 at
        // 500 ms -> t = 1.0).
        let mut p = serde_json::Map::new();
        p.insert("c1".to_string(), json!("#ff731a"));
        p.insert("c2".to_string(), json!("#ff2659"));
        p.insert("mode".to_string(), json!("overlay"));
        p.insert("speed".to_string(), json!(2.0));
        let effect = named_effect("light-leaks", p);
        let out = evaluate_effect(&effect, 0, None, 500.0, "clip-1", 7, false);
        assert_eq!(out.params.leaks_c1, [255.0, 115.0, 26.0]);
        assert_eq!(out.params.leaks_c2, [255.0, 38.0, 89.0]);
        assert_eq!(out.params.leaks_mode, 2.0);
        assert!((out.params.leaks_t - 1.0).abs() < 1e-6);
        // RGB radial select.
        let mut p = serde_json::Map::new();
        p.insert("mode".to_string(), json!("radial"));
        p.insert("amount".to_string(), json!(20.0));
        let out = eval_static(&named_effect("rgb-split", p));
        assert!(out.params.rgb_radial);
        assert_eq!(out.params.rgb_amount_px, 20.0);
        // Volumetric center defaults to the donor auto point (50, 25).
        let out = eval_static(&named_effect("volumetric-rays", serde_json::Map::new()));
        assert_eq!(out.params.vol_cx_pct, 50.0);
        assert_eq!(out.params.vol_cy_pct, 25.0);
        let mut p = serde_json::Map::new();
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("volumetric-rays", p));
        assert!(out.params.vol_only);
        // Wonder mode select + use-color bool.
        let mut p = serde_json::Map::new();
        p.insert("mode".to_string(), json!("screen"));
        p.insert("useColor".to_string(), json!(true));
        let out = eval_static(&named_effect("wonder-glow", p));
        assert!(out.params.wonder_screen);
        assert!(out.params.wonder_use_color);
        // Flare lens select + ghosts + brightness clamp.
        let mut p = serde_json::Map::new();
        p.insert("lensType".to_string(), json!("anamorphic"));
        p.insert("ghosts".to_string(), json!(5.0));
        p.insert("brightness".to_string(), json!(400.0));
        let out = eval_static(&named_effect("lens-flare", p));
        assert_eq!(out.params.flare_lens_type, 3.0);
        assert_eq!(out.params.flare_ghosts, 5.0);
        assert_eq!(out.params.flare_brightness, 300.0);
    }

    #[test]
    fn wave3_batch3_bridges_reach_canonical_params() {
        // Gradient shape select + endpoint hex colors.
        let mut p = serde_json::Map::new();
        p.insert("shape".to_string(), json!("radial"));
        p.insert("startColor".to_string(), json!("#000000"));
        p.insert("endColor".to_string(), json!("#ffffff"));
        p.insert("midpoint".to_string(), json!(30.0));
        let out = eval_static(&named_effect("gradient", p));
        assert_eq!(out.params.grad_shape, 1.0);
        assert_eq!(out.params.grad_start_color, [0.0, 0.0, 0.0]);
        assert_eq!(out.params.grad_end_color, [255.0, 255.0, 255.0]);
        assert_eq!(out.params.grad_midpoint, 30.0);
        // Gradient start defaults to the donor auto point (50, 0).
        let out = eval_static(&named_effect("gradient", serde_json::Map::new()));
        assert_eq!(out.params.grad_start_x_pct, 50.0);
        assert_eq!(out.params.grad_start_y_pct, 0.0);
        assert_eq!(out.params.grad_end_y_pct, 100.0);
        // Four-color corners + blend/opacity.
        let mut p = serde_json::Map::new();
        p.insert("c1".to_string(), json!("#ffff00"));
        p.insert("c4".to_string(), json!("#0000ff"));
        p.insert("blend".to_string(), json!(200.0));
        let out = eval_static(&named_effect("four-color-gradient", p));
        assert_eq!(out.params.four_c1, [255.0, 255.0, 0.0]);
        assert_eq!(out.params.four_c4, [0.0, 0.0, 255.0]);
        assert_eq!(out.params.four_blend, 200.0);
        // Long shadow: fade defaults true like the donor def.
        let out = eval_static(&named_effect("long-shadow", serde_json::Map::new()));
        assert!(out.params.long_fade);
        assert!(!out.params.long_only);
        let mut p = serde_json::Map::new();
        p.insert("fade".to_string(), json!(false));
        p.insert("only".to_string(), json!(true));
        p.insert("length".to_string(), json!(200.0));
        let out = eval_static(&named_effect("long-shadow", p));
        assert!(!out.params.long_fade);
        assert!(out.params.long_only);
        assert_eq!(out.params.long_length_px, 200.0);
        // Drop shadow numerics + only bool.
        let mut p = serde_json::Map::new();
        p.insert("distance".to_string(), json!(12.0));
        p.insert("softness".to_string(), json!(8.0));
        p.insert("only".to_string(), json!(true));
        let out = eval_static(&named_effect("drop-shadow", p));
        assert_eq!(out.params.drop_distance_px, 12.0);
        assert_eq!(out.params.drop_softness, 8.0);
        assert!(out.params.drop_only);
        // Basic 3D numerics.
        let mut p = serde_json::Map::new();
        p.insert("swivel".to_string(), json!(30.0));
        p.insert("tilt".to_string(), json!(-15.0));
        let out = eval_static(&named_effect("basic-3d", p));
        assert_eq!(out.params.basic_swivel_deg, 30.0);
        assert_eq!(out.params.basic_tilt_deg, -15.0);
    }

    #[test]
    fn batch_bc_keyframed_amount_animates_through_evaluation() {
        // A blur amount ramp 0 -> 100 over 1 s must resolve mid-ramp at
        // 500 ms (linear), proving keyframe animation reaches the kernels.
        // The static param must be present: tracks only override params the
        // panel persisted (effect_eval samples tracks per existing param).
        let mut p = serde_json::Map::new();
        p.insert("amount".to_string(), json!(20.0));
        let effect = named_effect("bokeh-blur", p);
        let (key, t) = ramp_track("fx-bc", "amount", "linear");
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.bokeh_amount - 50.0).abs() < 1e-6,
            "keyframed amount must hit the ramp midpoint, got {}",
            out.params.bokeh_amount
        );
    }

    fn tracks_with(key: String, t: KeyframeTrack) -> HashMap<String, KeyframeTrack> {
        let mut m = HashMap::new();
        m.insert(key, t);
        m
    }

    #[test]
    fn an_effect_param_preset_renders_its_curve_not_a_line() {
        // The effect half of the B-regression. `brightness` animated 0 -> 100
        // with circOut must resolve at 500 ms to circOut(0.5) * 100 = 86.6025,
        // then be normalized by from_browser into a factor:
        //   86.6025 / 100 = 0.866025
        // The pre-fix behavior (the legacy tuple shim's "preset" => linear)
        // would have produced exactly 0.5. That difference IS the bug.
        let effect = brightness_effect("fx-1", 0.0);
        let (key, t) = ramp_track("fx-1", "brightness", "circOut");
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.brightness - 0.866_025_4).abs() < 1e-5,
            "brightness must follow circOut (0.866025), got {}",
            out.params.brightness
        );
        // Negative control in the same assertion: a straight line would be 0.5.
        assert!(
            (out.params.brightness - 0.5).abs() > 0.3,
            "brightness must not be the linear midpoint"
        );
    }

    #[test]
    fn an_effect_param_linear_preset_still_renders_the_line() {
        // Negative control for the preceding test: with `linear` the SAME ramp
        // must land exactly on the midpoint, so the previous assertion cannot
        // be passing for an unrelated reason.
        let effect = brightness_effect("fx-1", 0.0);
        let (key, t) = ramp_track("fx-1", "brightness", "linear");
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.brightness - 0.5).abs() < 1e-6,
            "linear must stay linear, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn an_effect_param_hold_segment_holds_then_releases() {
        // `hold`/`step` must resolve to the segment START for the whole
        // segment (progress 0.0), then jump at the next keyframe.
        let effect = brightness_effect("fx-1", 0.0);
        let key = prop("fx-1", "brightness");
        let t = track(
            &key,
            0.0,
            vec![kf(0.0, 0.0, "hold", None), kf(1000.0, 80.0, "hold", None)],
        );
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            999.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            out.params.brightness.abs() < 1e-6,
            "hold must hold the 0.0 start value, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn an_effect_param_keeps_its_static_value_when_unrelated_tracks_exist() {
        // A track for a DIFFERENT effect must not leak into this one: the
        // property key is namespaced by effect id, which is also what keeps
        // two same-kind effect instances independent (fix 5's data half).
        let effect = brightness_effect("fx-1", 140.0);
        let (other_key, other) = ramp_track("fx-2", "brightness", "circOut");
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(other_key, other)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.brightness - 1.4).abs() < 1e-6,
            "an unmatched effect id must leave the static param alone, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn an_effect_param_without_a_track_reads_the_static_value() {
        let effect = brightness_effect("fx-1", 55.0);
        let out = evaluate_effect(&effect, 0, None, 500.0, "clip-1", 15, false);
        assert!(
            (out.params.brightness - 0.55).abs() < 1e-6,
            "no tracks means the static param, got {}",
            out.params.brightness
        );
    }

    #[test]
    fn two_effect_instances_of_the_same_kind_resolve_independently() {
        // Fix 5's data guarantee, asserted at the evaluation layer: two
        // brightness instances on one clip, each with its OWN animated ramp,
        // must not collapse to a single shared value. If the property key were
        // ever kind-keyed instead of id-keyed, these two would be identical.
        let a = brightness_effect("fx-a", 0.0);
        let b = brightness_effect("fx-b", 0.0);
        let (ka, ta) = ramp_track("fx-a", "brightness", "circOut");
        let (kb, tb) = ramp_track("fx-b", "brightness", "circIn");

        let mut tracks = HashMap::new();
        tracks.insert(ka, ta);
        tracks.insert(kb, tb);

        let out_a = evaluate_effect(&a, 0, Some(&tracks), 500.0, "clip-1", 15, false);
        let out_b = evaluate_effect(&b, 1, Some(&tracks), 500.0, "clip-1", 15, false);

        let linear = 0.5_f32;
        assert!(
            (out_a.params.brightness - linear).abs() > 0.05,
            "circOut instance must leave the midpoint, got {}",
            out_a.params.brightness
        );
        assert!(
            (out_b.params.brightness - linear).abs() > 0.05,
            "circIn instance must leave the midpoint, got {}",
            out_b.params.brightness
        );
        // circIn(0.5) = 1 - sqrt(1 - 0.25) = 0.133975; circOut = 0.866025.
        // Their sum is 1.0 — a property of this particular pair, asserted so a
        // future swap of either instance's track would be caught.
        assert!(
            (out_a.params.brightness + out_b.params.brightness - 1.0).abs() < 1e-4,
            "the two instances must resolve to their own curves, got {} and {}",
            out_a.params.brightness,
            out_b.params.brightness
        );
        assert_ne!(
            out_a.params.brightness, out_b.params.brightness,
            "same-kind instances must not collapse to one value"
        );
    }

    #[test]
    fn the_evaluated_effect_carries_the_instance_id_and_kind() {
        // The render graph keys per-instance state off `effect_id`; this pins
        // that the id survives evaluation rather than being replaced by kind.
        let effect = brightness_effect("fx-42", 100.0);
        let out = evaluate_effect(&effect, 3, None, 0.0, "clip-1", 0, false);
        assert_eq!(out.effect_id, "fx-42");
        assert_eq!(out.kind, "brightness");
        assert_eq!(out.order, 3);
    }

    // ── Nested (dotted) Lumetri parameter paths ─────────────────────────────

    /// A Lumetri effect whose params are NESTED, exactly as the panel stores
    /// them (`basicCorrection.whiteBalance.temperature`).
    fn lumetri_effect(effect_id: &str, temperature: f64) -> Effect {
        let mut params = serde_json::Map::new();
        let mut white_balance = serde_json::Map::new();
        white_balance.insert("temperature".to_string(), json!(temperature));
        white_balance.insert("tint".to_string(), json!(0.0));
        let mut basic = serde_json::Map::new();
        basic.insert("whiteBalance".to_string(), json!(white_balance));
        params.insert("basicCorrection".to_string(), json!(basic));
        Effect {
            id: effect_id.to_string(),
            kind: "lumetri-color".to_string(),
            params: params.into_iter().collect(),
            enabled: true,
        }
    }

    #[test]
    fn a_nested_lumetri_path_resolves_against_the_nested_params() {
        // The canonical track name is `effect.{id}.{dotted.path}`. It must
        // resolve against the NESTED params — the flattened leaf lookup
        // ("effect.{id}.temperature") never matched it, so nested Lumetri
        // keyframes never animated natively.
        let effect = lumetri_effect("fx-lum", 10.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.lumetri_temperature - 50.0).abs() < 1e-6,
            "the nested temperature must follow its ramp, got {}",
            out.params.lumetri_temperature
        );
    }

    #[test]
    fn a_nested_path_is_evaluated_at_the_clip_local_time() {
        // The track times are CLIP-LOCAL milliseconds: the evaluator is
        // handed the clip-local time (the clip's `display.from` offset is
        // already subtracted by the caller), so a ramp authored at 500 ms
        // must be at its midpoint for a clip-local time of 500 ms.
        let effect = lumetri_effect("fx-lum", 0.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
        let tracks = tracks_with(key, t);
        let before = evaluate_effect(&effect, 0, Some(&tracks), 0.0, "clip-1", 15, false);
        let at = evaluate_effect(&effect, 0, Some(&tracks), 500.0, "clip-1", 15, false);
        let after = evaluate_effect(&effect, 0, Some(&tracks), 1000.0, "clip-1", 15, false);
        assert!(before.params.lumetri_temperature.abs() < 1e-6);
        assert!((at.params.lumetri_temperature - 50.0).abs() < 1e-6);
        assert!((after.params.lumetri_temperature - 100.0).abs() < 1e-6);
    }

    #[test]
    fn a_nested_path_does_not_collide_with_another_modules_leaf() {
        // `basicCorrection.whiteBalance.temperature` and
        // `hslSecondary.correction.temperature` are DIFFERENT parameters.
        // Resolving a path by its leaf name alone would animate both.
        let mut params = serde_json::Map::new();
        let mut white_balance = serde_json::Map::new();
        white_balance.insert("temperature".to_string(), json!(0.0));
        let mut basic = serde_json::Map::new();
        basic.insert("whiteBalance".to_string(), json!(white_balance));
        params.insert("basicCorrection".to_string(), json!(basic));
        let mut correction = serde_json::Map::new();
        correction.insert("temperature".to_string(), json!(0.0));
        let mut hsl = serde_json::Map::new();
        hsl.insert("correction".to_string(), json!(correction));
        params.insert("hslSecondary".to_string(), json!(hsl));
        let effect = Effect {
            id: "fx-lum".to_string(),
            kind: "lumetri-color".to_string(),
            params: params.into_iter().collect(),
            enabled: true,
        };

        let wb_key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let wb_track = track(
            &wb_key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
        let hsl_key = prop("fx-lum", "hslSecondary.correction.temperature");
        let hsl_track = track(
            &hsl_key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 40.0, "linear", None),
            ],
        );
        let mut tracks = HashMap::new();
        tracks.insert(wb_key, wb_track);
        tracks.insert(hsl_key, hsl_track);

        let out = evaluate_effect(&effect, 0, Some(&tracks), 500.0, "clip-1", 15, false);
        assert!(
            (out.params.lumetri_temperature - 50.0).abs() < 1e-6,
            "the white-balance temperature must follow its own track, got {}",
            out.params.lumetri_temperature
        );
        assert!(
            (out.params.lumetri_hsl_temperature - 20.0).abs() < 1e-6,
            "the HSL temperature must follow its own track, got {}",
            out.params.lumetri_hsl_temperature
        );
    }

    #[test]
    fn a_nested_path_that_addresses_no_parameter_is_ignored() {
        // A track for a path the effect does not have must not invent a
        // value (and must not disturb the static one).
        let effect = lumetri_effect("fx-lum", 12.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.noSuchParam");
        let t = track(
            &key,
            0.0,
            vec![
                kf(0.0, 0.0, "linear", None),
                kf(1000.0, 100.0, "linear", None),
            ],
        );
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.lumetri_temperature - 12.0).abs() < 1e-6,
            "an unknown nested path must leave the static value alone, got {}",
            out.params.lumetri_temperature
        );
    }

    #[test]
    fn an_empty_nested_track_leaves_the_static_value_alone() {
        // An empty track animates nothing — the browser preview skips it too.
        let effect = lumetri_effect("fx-lum", 12.0);
        let key = prop("fx-lum", "basicCorrection.whiteBalance.temperature");
        let t = track(&key, 0.0, vec![]);
        let out = evaluate_effect(
            &effect,
            0,
            Some(&tracks_with(key, t)),
            500.0,
            "clip-1",
            15,
            false,
        );
        assert!(
            (out.params.lumetri_temperature - 12.0).abs() < 1e-6,
            "an empty track must not reset the static value, got {}",
            out.params.lumetri_temperature
        );
    }

    #[test]
    fn an_unknown_effect_kind_is_unsupported_not_silently_rendered() {
        // The policy: an unimplemented kind produces an EXPLICIT unsupported
        // result — never a fallback render (wrong pixels are worse than a
        // reported gap).
        match effect_support("no-such-effect") {
            EffectSupport::Unsupported { reason } => assert!(!reason.is_empty()),
            other => panic!("an unknown kind must be unsupported, got {:?}", other),
        }
        assert!(effect_support("lumetri-color").is_supported());
        assert!(effect_support("compressor").is_supported());
    }

    #[test]
    fn the_nested_resolver_reads_the_nested_branch_only() {
        let effect = lumetri_effect("fx-lum", 7.0);
        assert_eq!(
            resolve_effect_param(&effect.params, "basicCorrection.whiteBalance.temperature"),
            Some(7.0)
        );
        assert_eq!(
            resolve_effect_param(&effect.params, "basicCorrection.whiteBalance.tint"),
            Some(0.0)
        );
        // A leaf name alone does NOT resolve against the nested branch.
        assert_eq!(resolve_effect_param(&effect.params, "temperature"), None);
        assert_eq!(
            resolve_effect_param(&effect.params, "basicCorrection.missing.temperature"),
            None
        );
    }
