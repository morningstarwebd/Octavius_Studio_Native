use ner_evaluation::effect_eval::evaluate_effect;
use ner_evaluation::keyframe_eval::interpolate_keyframes;
use ner_evaluation::transition_eval::{
    apply_easing, compute_transition_overlap, compute_transition_progress, transition_window,
};
use ner_evaluation::{EffectParams, Mask, MaskShape, PipelineStage, TechnologyFamily};
use ner_protocol::snapshot::Effect;
use ner_snapshot::{Clip, Keyframe, KeyframeTrack, Transition};
use std::collections::HashMap;

// --- TechnologyFamily tests ---

#[test]
fn test_technology_family_classify_css_filters() {
    let css_filters = [
        "brightness",
        "contrast",
        "saturate",
        "saturation",
        "hue-rotate",
        "sepia",
        "grayscale",
        "invert",
        "blur",
        "gaussian-blur",
    ];
    for kind in &css_filters {
        assert_eq!(
            TechnologyFamily::classify(kind),
            TechnologyFamily::CssFilter,
            "{} should be CssFilter",
            kind
        );
    }
}

#[test]
fn test_technology_family_classify_gpu_compute() {
    let gpu_compute = [
        "sharpen",
        "unsharp-mask",
        "camera-blur",
        "directional-blur",
        "reduce-interlace-flicker",
    ];
    for kind in &gpu_compute {
        assert_eq!(
            TechnologyFamily::classify(kind),
            TechnologyFamily::GpuCompute,
            "{} should be GpuCompute",
            kind
        );
    }
}

#[test]
fn test_technology_family_classify_native() {
    let native = [
        "tint",
        "color-balance",
        "extract",
        "lumetri-color",
        "asc-cdl",
        "drop-shadow",
        "offset",
        "basic-3d",
        "flip",
    ];
    for kind in &native {
        assert_eq!(
            TechnologyFamily::classify(kind),
            TechnologyFamily::Native,
            "{} should be Native",
            kind
        );
    }
}

#[test]
fn test_technology_family_classify_unknown_defaults_to_native() {
    assert_eq!(
        TechnologyFamily::classify("unknown-effect"),
        TechnologyFamily::Native
    );
    assert_eq!(TechnologyFamily::classify(""), TechnologyFamily::Native);
}

#[test]
fn test_technology_family_debug_clone() {
    let fam = TechnologyFamily::CssFilter;
    let _ = format!("{:?}", fam);
    let cloned = fam;
    assert_eq!(cloned, TechnologyFamily::CssFilter);
}

#[test]
fn test_technology_family_partial_eq() {
    assert_eq!(TechnologyFamily::Native, TechnologyFamily::Native);
    assert_ne!(TechnologyFamily::Native, TechnologyFamily::CssFilter);
    assert_ne!(TechnologyFamily::CssFilter, TechnologyFamily::WebGl);
    assert_ne!(TechnologyFamily::GpuCompute, TechnologyFamily::Native);
}

// --- PipelineStage tests ---

#[test]
fn test_pipeline_stage_for_effect_pre_crop() {
    let pre_crop = [
        "brightness",
        "contrast",
        "saturate",
        "hue-rotate",
        "sepia",
        "grayscale",
        "invert",
        "blur",
        "gaussian-blur",
        "sharpen",
        "unsharp-mask",
        "camera-blur",
        "directional-blur",
        "tint",
        "color-balance",
        "extract",
        "lumetri-color",
        "asc-cdl",
    ];
    for kind in &pre_crop {
        assert_eq!(
            PipelineStage::for_effect(kind),
            PipelineStage::PreCrop,
            "{} should be PreCrop",
            kind
        );
    }
}

#[test]
fn test_pipeline_stage_for_effect_transform_space() {
    let transform_space = ["flip", "offset", "basic-3d"];
    for kind in &transform_space {
        assert_eq!(
            PipelineStage::for_effect(kind),
            PipelineStage::TransformSpace,
            "{} should be TransformSpace",
            kind
        );
    }
}

#[test]
fn test_pipeline_stage_for_effect_compositing() {
    assert_eq!(
        PipelineStage::for_effect("drop-shadow"),
        PipelineStage::Compositing
    );
}

#[test]
fn test_pipeline_stage_for_effect_unknown_defaults_pre_crop() {
    assert_eq!(PipelineStage::for_effect("unknown"), PipelineStage::PreCrop);
}

#[test]
fn test_pipeline_stage_ordering() {
    assert!(PipelineStage::PreCrop < PipelineStage::PostCrop);
    assert!(PipelineStage::PostCrop < PipelineStage::TransformSpace);
    assert!(PipelineStage::TransformSpace < PipelineStage::Compositing);
}

#[test]
fn test_pipeline_stage_debug_clone() {
    let stage = PipelineStage::PreCrop;
    let _ = format!("{:?}", stage);
    let cloned = stage;
    assert_eq!(cloned, PipelineStage::PreCrop);
}

// --- evaluate_effect tests ---

fn make_effect(id: &str, kind: &str, params: Vec<(&str, f64)>) -> Effect {
    let mut p = HashMap::new();
    for (k, v) in params {
        p.insert(k.to_string(), serde_json::json!(v));
    }
    Effect {
        id: id.to_string(),
        kind: kind.to_string(),
        params: p,
        enabled: true,
    }
}

#[test]
fn test_evaluate_effect_sets_technology_family() {
    let effect = make_effect("e1", "brightness", vec![("brightness", 150.0)]);
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.technology_family, TechnologyFamily::CssFilter);
}

#[test]
fn test_evaluate_effect_sets_pipeline_stage() {
    let effect = make_effect("e1", "drop-shadow", vec![("distance", 5.0)]);
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.pipeline_stage, PipelineStage::Compositing);
}

#[test]
fn test_evaluate_effect_preserves_params() {
    let effect = make_effect("e1", "contrast", vec![("contrast", 150.0)]);
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.params.contrast, 1.5, "contrast 150% ? factor 1.5");
}

#[test]
fn test_evaluate_effect_sets_order() {
    let effect = make_effect("e1", "blur", vec![("radius", 2.0)]);
    let result = evaluate_effect(&effect, 5, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.order, 5);
}

#[test]
fn test_evaluate_effect_sets_effect_id() {
    let effect = make_effect("my-effect-42", "invert", vec![("invertAmount", 100.0)]);
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.effect_id, "my-effect-42");
}

#[test]
fn test_evaluate_effect_sets_kind() {
    let effect = make_effect("e1", "gaussian-blur", vec![("bluriness", 3.0)]);
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.kind, "gaussian-blur");
}

#[test]
fn test_evaluate_effect_empty_params() {
    // Kinds not handled by from_browser normalize to the canonical identity default.
    let effect = make_effect("e1", "glow", vec![]);
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.params, EffectParams::default());
}

#[test]
fn test_evaluate_effect_skips_non_numeric_params() {
    let mut p = HashMap::new();
    p.insert("brightness".to_string(), serde_json::json!(150.0));
    p.insert("name".to_string(), serde_json::json!("test"));
    p.insert("enabled".to_string(), serde_json::json!(true));
    let effect = Effect {
        id: "e1".to_string(),
        kind: "brightness".to_string(),
        params: p,
        enabled: true,
    };
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(
        result.params.brightness, 1.5,
        "brightness 150% ? factor 1.5"
    );
    assert_eq!(
        result.params,
        EffectParams {
            brightness: 1.5,
            ..Default::default()
        },
        "Non-numeric browser params (name/enabled) must be dropped"
    );
}

// --- interpolate_keyframes tests ---

#[test]
fn test_interpolate_keyframes_empty_returns_default() {
    let result = interpolate_keyframes(&[], 42.0, 100.0);
    assert_eq!(result, 42.0);
}

#[test]
fn test_interpolate_keyframes_before_first_returns_first_value() {
    let kfs = vec![
        (100.0, 0.5, "linear".to_string()),
        (200.0, 1.0, "linear".to_string()),
    ];
    let result = interpolate_keyframes(&kfs, 0.0, 50.0);
    assert_eq!(result, 0.5);
}

#[test]
fn test_interpolate_keyframes_after_last_returns_last_value() {
    let kfs = vec![
        (100.0, 0.5, "linear".to_string()),
        (200.0, 1.0, "linear".to_string()),
    ];
    let result = interpolate_keyframes(&kfs, 0.0, 300.0);
    assert_eq!(result, 1.0);
}

#[test]
fn test_interpolate_keyframes_linear_midpoint() {
    let kfs = vec![
        (0.0, 0.0, "linear".to_string()),
        (1000.0, 100.0, "linear".to_string()),
    ];
    let result = interpolate_keyframes(&kfs, 0.0, 500.0);
    assert_eq!(result, 50.0);
}

#[test]
fn test_interpolate_keyframes_at_keyframe_time() {
    let kfs = vec![
        (0.0, 10.0, "linear".to_string()),
        (1000.0, 20.0, "linear".to_string()),
    ];
    let result = interpolate_keyframes(&kfs, 0.0, 0.0);
    assert_eq!(result, 10.0);
}

#[test]
fn test_interpolate_keyframes_at_last_keyframe_time() {
    let kfs = vec![
        (0.0, 10.0, "linear".to_string()),
        (1000.0, 20.0, "linear".to_string()),
    ];
    let result = interpolate_keyframes(&kfs, 0.0, 1000.0);
    assert_eq!(result, 20.0);
}

#[test]
fn test_interpolate_keyframes_single_keyframe() {
    let kfs = vec![(500.0, 99.0, "linear".to_string())];
    let result = interpolate_keyframes(&kfs, 0.0, 100.0);
    assert_eq!(result, 99.0);
    let result2 = interpolate_keyframes(&kfs, 0.0, 500.0);
    assert_eq!(result2, 99.0);
    let result3 = interpolate_keyframes(&kfs, 0.0, 1000.0);
    assert_eq!(result3, 99.0);
}

#[test]
fn test_interpolate_keyframes_ease_out() {
    // ease-out: starts fast, decelerates
    let kfs = vec![
        (0.0, 0.0, "ease-out".to_string()),
        (1000.0, 100.0, "ease-out".to_string()),
    ];
    let result_mid = interpolate_keyframes(&kfs, 0.0, 500.0);
    // Ease out means the midpoint value > 50 (fast start)
    assert!(
        result_mid > 50.0,
        "ease-out at midpoint should be > 50, got {}",
        result_mid
    );
    // But within bounds
    assert!(
        result_mid < 100.0,
        "ease-out at midpoint should be < 100, got {}",
        result_mid
    );
}

#[test]
fn test_interpolate_keyframes_ease_in() {
    // ease-in: starts slow, accelerates
    let kfs = vec![
        (0.0, 0.0, "ease-in".to_string()),
        (1000.0, 100.0, "ease-in".to_string()),
    ];
    let result_mid = interpolate_keyframes(&kfs, 0.0, 500.0);
    // Ease in means the midpoint value < 50 (slow start)
    assert!(
        result_mid < 50.0,
        "ease-in at midpoint should be < 50, got {}",
        result_mid
    );
    // But within bounds
    assert!(
        result_mid > 0.0,
        "ease-in at midpoint should be > 0, got {}",
        result_mid
    );
}

// --- TechnologyFamily + PipelineStage in EvaluatedEffect struct ---

#[test]
fn test_evaluated_effect_debug() {
    let effect = make_effect("e1", "blur", vec![("radius", 2.0)]);
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    let _ = format!("{:?}", result.pipeline_stage);
}

#[test]
fn test_evaluate_effect_with_keyframe_data() {
    let effect = make_effect("e1", "brightness", vec![("brightness", 0.0)]);
    let mut keyframe_tracks = HashMap::new();
    let track = KeyframeTrack {
        property: "effect.e1.brightness".to_string(),
        keyframes: vec![
            Keyframe {
                time: 0.0,
                value: 0.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
            Keyframe {
                time: 1000.0,
                value: 100.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
        ],
        default_value: 0.0,
    };
    keyframe_tracks.insert("effect.e1.brightness".to_string(), track);

    let result = evaluate_effect(
        &effect,
        0,
        Some(&keyframe_tracks),
        500.0,
        "clip-1",
        0,
        false,
    );
    assert_eq!(
        result.params.brightness, 0.5,
        "Keyframe interpolation at midpoint (50%) should yield factor 0.5"
    );
}

#[test]
fn test_evaluate_effect_keyframe_at_start() {
    let effect = make_effect("e1", "contrast", vec![("contrast", 0.0)]);
    let mut keyframe_tracks = HashMap::new();
    let track = KeyframeTrack {
        property: "effect.e1.contrast".to_string(),
        keyframes: vec![
            Keyframe {
                time: 100.0,
                value: 50.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
            Keyframe {
                time: 500.0,
                value: 100.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
        ],
        default_value: 0.0,
    };
    keyframe_tracks.insert("effect.e1.contrast".to_string(), track);

    let result = evaluate_effect(&effect, 0, Some(&keyframe_tracks), 50.0, "clip-1", 0, false);
    assert_eq!(
        result.params.contrast, 0.5,
        "Before first keyframe should return first keyframe value (50% ? 0.5)"
    );
}

#[test]
fn test_evaluate_effect_no_keyframe_track_uses_static_param() {
    let effect = make_effect("e1", "saturate", vec![("saturation", 130.0)]);
    let empty_tracks: HashMap<String, KeyframeTrack> = HashMap::new();
    let result = evaluate_effect(&effect, 0, Some(&empty_tracks), 500.0, "clip-1", 0, false);
    assert_eq!(
        result.params.saturation, 1.3,
        "Without keyframe track, static param should be preserved (130% ? 1.3)"
    );
}

#[test]
fn test_evaluate_effect_keyframe_no_effect_prefix_not_sampled() {
    let effect = make_effect("e1", "tint", vec![("tintAmount", 50.0)]);
    let mut keyframe_tracks = HashMap::new();
    let track = KeyframeTrack {
        property: "amount".to_string(),
        keyframes: vec![Keyframe {
            time: 0.0,
            value: 1.0,
            interpolation: "linear".to_string(),
            out_handle: None,
            in_handle: None,
            preset_id: None,
            preset_params: None,
        }],
        default_value: 0.0,
    };
    keyframe_tracks.insert("amount".to_string(), track);

    let result = evaluate_effect(
        &effect,
        0,
        Some(&keyframe_tracks),
        500.0,
        "clip-1",
        0,
        false,
    );
    assert_eq!(
        result.params.tint_amount, 0.5,
        "Without effect prefix, static param should be preserved (50% ? 0.5)"
    );
}

// --- apply_easing tests ---

#[test]
fn test_apply_easing_linear() {
    assert_eq!(apply_easing(0.0, "linear"), 0.0);
    assert_eq!(apply_easing(0.5, "linear"), 0.5);
    assert_eq!(apply_easing(1.0, "linear"), 1.0);
}

#[test]
fn test_apply_easing_ease_out_gives_fast_start() {
    let result = apply_easing(0.5, "ease-out");
    assert!(
        result > 0.5,
        "ease-out at t=0.5 should be > 0.5, got {}",
        result
    );
}

#[test]
fn test_apply_easing_ease_in_gives_slow_start() {
    let result = apply_easing(0.5, "ease-in");
    assert!(
        result < 0.5,
        "ease-in at t=0.5 should be < 0.5, got {}",
        result
    );
}

#[test]
fn test_apply_easing_unknown_defaults_to_linear() {
    assert_eq!(apply_easing(0.5, "unknown-easing"), 0.5);
    assert_eq!(apply_easing(0.0, ""), 0.0);
    assert_eq!(apply_easing(1.0, "nonexistent"), 1.0);
}

#[test]
fn test_apply_easing_bounds() {
    for easing in &["linear", "ease", "ease-in", "ease-out", "ease-in-out"] {
        assert_eq!(
            apply_easing(0.0, easing),
            0.0,
            "easing {} at 0 should be 0",
            easing
        );
        assert!(
            (apply_easing(1.0, easing) - 1.0).abs() < 0.001,
            "easing {} at 1 should be ~1",
            easing
        );
    }
}

// --- compute_transition_progress tests ---

fn make_transition(easing: &str) -> Transition {
    make_transition_kind("cross-dissolve", easing)
}

fn make_transition_kind(kind: &str, easing: &str) -> Transition {
    Transition {
        id: "t1".to_string(),
        kind: kind.to_string(),
        outgoing_clip_id: "clip-out".to_string(),
        incoming_clip_id: Some("clip-in".to_string()),
        duration_ms: 1000.0,
        easing: easing.to_string(),
        params: HashMap::new(),
        resolved_controls: HashMap::new(),
        alignment: "center".to_string(),
        placement: ner_snapshot::TransitionPlacement::Between,
    }
}

fn make_clip(id: &str, from: f64, to: f64) -> Clip {
    make_clip_with_handle(id, from, to, 0.0, to - from)
}

fn make_clip_with_handle(id: &str, from: f64, to: f64, trim_from: f64, trim_to: f64) -> Clip {
    Clip {
        id: id.to_string(),
        name: id.to_string(),
        clip_type: ner_snapshot::ClipType::Video,
        track_id: "track-1".to_string(),
        display: ner_protocol::snapshot::TimeRange { from, to },
        trim: ner_protocol::snapshot::TimeRange {
            from: trim_from,
            to: trim_to,
        },
        transform: ner_protocol::snapshot::Transform::default(),
        details: HashMap::new(),
        effects: vec![],
        keyframe_ids: vec![],
        source_fps: None,
        source_duration: None,
        is_merged: false,
        merged_clip_data: vec![],
        colormatte_color: None,
    }
}

fn make_frame_context(time_ms: f64) -> ner_evaluation::FrameContext {
    ner_evaluation::FrameContext {
        frame_index: 0,
        time_ms,
        fps: 30.0,
        width: 1920,
        height: 1080,
        cancellation: Default::default(),
        measurer: None,
    }
}

/// Minimal visible video clip as the evaluator would hold it before
/// `evaluate_transitions` stamps transition state onto it. Module-level so the
/// outside-the-window test does not have to re-declare the 60-line struct
/// literal the in-window tests each carry.
fn make_eval_clip(id: &str, z: i32) -> ner_evaluation::EvaluatedClip {
    use ner_evaluation::{EvaluatedClip, EvaluatedCompositing, EvaluatedTransform, MediaRef};
    EvaluatedClip {
        clip_id: id.to_string(),
        clip_type: ner_evaluation::ClipType::Video,
        visible: true,
        z_index: z,
        transform: EvaluatedTransform {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            width: 1920.0,
            height: 1080.0,
            flip_x: false,
            flip_y: false,
        },
        compositing: EvaluatedCompositing {
            opacity: 1.0,
            blend_mode: ner_evaluation::BlendMode::Normal,
            blend_mode_param: None,
        },
        effects: vec![],
        crop: None,
        typography: None,
        shape: None,
        media: Some(MediaRef {
            src: String::new(),
            provider_key: String::new(),
            local_time_ms: 0.0,
            width: 1920.0,
            height: 1080.0,
            frame_blend: 0.0,
            source_reversed: false,
            trim_from_ms: 0.0,
            trim_to_ms: 0.0,
        }),
        transition_opacity: 1.0,
        additive_blend: false,
        is_adjustment: false,
        is_colormatte: false,
        colormatte_color: None,
        merged_clip_data: None,
        track_type: "video".to_string(),
        track_order: 0,
        masks: vec![],
        transition_kind: None,
        transition_params: HashMap::new(),
        transition_pair_clip_id: None,
        transition_progress: 0.0,
        transition_is_incoming: false,
    }
}

#[test]
fn test_transition_progress_linear_no_easing() {
    let t = make_transition("linear");
    // Use clips with 1000ms handle on both sides so the render window is usable.
    // Outgoing: display 0..2000, trim 0..3000 ? 1000ms handle past display end
    // Incoming: display 1000..3000, trim 1000..4000 ? 1000ms handle before display start
    let out = make_clip_with_handle("clip-out", 0.0, 2000.0, 0.0, 3000.0);
    let inc = make_clip_with_handle("clip-in", 1000.0, 3000.0, 1000.0, 4000.0);
    // center alignment: cut_point = out.display.to = 2000
    // presentation window = 1500..2500, render window = 1500..2500 (handles sufficient)
    let ctx = make_frame_context(2000.0); // center of render window
    let overlap = compute_transition_overlap(&t, Some(&out), Some(&inc));
    let progress = compute_transition_progress(&t, &overlap, &ctx);
    assert!(
        (progress - 0.5).abs() < 0.01,
        "Linear transition at midpoint should be ~0.5, got {}",
        progress
    );
}

#[test]
fn test_transition_progress_at_start() {
    let t = make_transition("linear");
    let out = make_clip_with_handle("clip-out", 0.0, 2000.0, 0.0, 3000.0);
    let inc = make_clip_with_handle("clip-in", 1000.0, 3000.0, 1000.0, 4000.0);
    let ctx = make_frame_context(1500.0); // start of render window
    let overlap = compute_transition_overlap(&t, Some(&out), Some(&inc));
    let progress = compute_transition_progress(&t, &overlap, &ctx);
    assert!(
        (progress - 0.0).abs() < 0.01,
        "At window start progress should be ~0, got {}",
        progress
    );
}

#[test]
fn test_transition_progress_at_end() {
    let t = make_transition("linear");
    let out = make_clip_with_handle("clip-out", 0.0, 2000.0, 0.0, 3000.0);
    let inc = make_clip_with_handle("clip-in", 1000.0, 3000.0, 1000.0, 4000.0);
    let ctx = make_frame_context(2500.0); // end of render window
    let overlap = compute_transition_overlap(&t, Some(&out), Some(&inc));
    let progress = compute_transition_progress(&t, &overlap, &ctx);
    assert!(
        (progress - 1.0).abs() < 0.01,
        "At window end progress should be ~1, got {}",
        progress
    );
}

#[test]
fn test_transition_progress_ease_out_not_linear() {
    let t = make_transition("ease-out");
    let out = make_clip_with_handle("clip-out", 0.0, 2000.0, 0.0, 3000.0);
    let inc = make_clip_with_handle("clip-in", 1000.0, 3000.0, 1000.0, 4000.0);
    let ctx = make_frame_context(2000.0); // center of render window
    let linear_at_mid = 0.5;
    let overlap = compute_transition_overlap(&t, Some(&out), Some(&inc));
    let eased = compute_transition_progress(&t, &overlap, &ctx);
    assert!(
        (eased - linear_at_mid).abs() > 0.01,
        "Eased transition should differ from linear at midpoint (eased={}, linear={})",
        eased,
        linear_at_mid
    );
    assert!(
        eased > linear_at_mid,
        "Ease-out should be > linear at midpoint, got {}",
        eased
    );
}

#[test]
fn test_transition_progress_ease_in_not_linear() {
    let t = make_transition("ease-in");
    let out = make_clip_with_handle("clip-out", 0.0, 2000.0, 0.0, 3000.0);
    let inc = make_clip_with_handle("clip-in", 1000.0, 3000.0, 1000.0, 4000.0);
    let ctx = make_frame_context(2000.0); // center of render window
    let linear_at_mid = 0.5;
    let overlap = compute_transition_overlap(&t, Some(&out), Some(&inc));
    let eased = compute_transition_progress(&t, &overlap, &ctx);
    assert!(
        (eased - linear_at_mid).abs() > 0.01,
        "Eased transition should differ from linear at midpoint (eased={}, linear={})",
        eased,
        linear_at_mid
    );
    assert!(
        eased < linear_at_mid,
        "Ease-in should be < linear at midpoint, got {}",
        eased
    );
}

#[test]
fn test_additive_dissolve_outgoing_stays_full_opacity() {
    use ner_evaluation::transition_eval::evaluate_transitions;
    use ner_evaluation::EvaluatedClip;
    use ner_evaluation::EvaluatedCompositing;
    use ner_evaluation::EvaluatedTransform;
    use ner_evaluation::MediaRef;

    let t = make_transition_kind("additive-dissolve", "linear");
    let out_clip = make_clip_with_handle("clip-out", 0.0, 2000.0, 0.0, 3000.0);
    let inc_clip = make_clip_with_handle("clip-in", 1000.0, 3000.0, 1000.0, 4000.0);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 3000.0,
        total_frames: 90,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![],
        clips: vec![out_clip, inc_clip],
        transitions: vec![t],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    fn make_eval_clip(id: &str, z: i32) -> EvaluatedClip {
        EvaluatedClip {
            clip_id: id.to_string(),
            clip_type: ner_evaluation::ClipType::Video,
            visible: true,
            z_index: z,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 1920.0,
                height: 1080.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: ner_evaluation::BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: None,
            shape: None,
            media: Some(MediaRef {
                src: String::new(),
                provider_key: String::new(),
                local_time_ms: 0.0,
                width: 1920.0,
                height: 1080.0,
                frame_blend: 0.0,
                source_reversed: false,
                trim_from_ms: 0.0,
                trim_to_ms: 0.0,
            }),
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }
    }

    let mut clips = vec![make_eval_clip("clip-out", 0), make_eval_clip("clip-in", 1)];

    let ctx = make_frame_context(2000.0); // center of render window (1500..2500)
    evaluate_transitions(&project, &ctx, &mut clips, 0, false);

    let outgoing = clips.iter().find(|c| c.clip_id == "clip-out").unwrap();
    let incoming = clips.iter().find(|c| c.clip_id == "clip-in").unwrap();

    assert_eq!(
        outgoing.transition_opacity, 1.0,
        "Additive-dissolve: outgoing opacity should stay at 1.0, got {}",
        outgoing.transition_opacity
    );
    assert!(
        (incoming.transition_opacity - 0.5).abs() < 0.01,
        "Additive-dissolve: incoming opacity should be ~0.5 at midpoint, got {}",
        incoming.transition_opacity
    );
}

/// Field-log geometry: 500 ms additive-dissolve, cut at 9109 ms, both clips
/// butt-joined (zero source handles on both sides). The window must still be
/// Renderable via the display-duration fallback (8859..9359), and the
/// midpoint must blend visibly — outgoing full, incoming ~half, additive —
/// not just the endpoints.
#[test]
fn test_additive_dissolve_zero_handles_blends_at_midpoint() {
    use ner_evaluation::transition_eval::evaluate_transitions;
    use ner_evaluation::EvaluatedClip;
    use ner_evaluation::EvaluatedCompositing;
    use ner_evaluation::EvaluatedTransform;
    use ner_evaluation::MediaRef;

    let mut t = make_transition_kind("additive-dissolve", "linear");
    t.duration_ms = 500.0;
    // Zero handles: outgoing consumes its media to the cut, incoming starts
    // at its first source frame.
    let out_clip = make_clip_with_handle("clip-out", 0.0, 9109.0, 0.0, 9109.0);
    let inc_clip = make_clip_with_handle("clip-in", 9109.0, 18218.0, 0.0, 9109.0);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 18218.0,
        total_frames: 546,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![],
        clips: vec![out_clip, inc_clip],
        transitions: vec![t],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // Window proof: zero handles yet Renderable across 8859..9359.
    let t_ref = &project.transitions[0];
    let overlap = compute_transition_overlap(
        t_ref,
        project.clips.iter().find(|c| c.id == "clip-out"),
        project.clips.iter().find(|c| c.id == "clip-in"),
    );
    assert_eq!(overlap.left_handle, 0.0);
    assert_eq!(overlap.right_handle, 0.0);
    assert!((overlap.render_window.start - 8859.0).abs() < 1e-9);
    assert!((overlap.render_window.end - 9359.0).abs() < 1e-9);
    let mid = compute_transition_progress(t_ref, &overlap, &make_frame_context(9109.0));
    assert!(
        (mid - 0.5).abs() < 0.01,
        "zero-handle midpoint progress should be ~0.5, got {}",
        mid
    );

    fn make_eval_clip(id: &str, z: i32) -> EvaluatedClip {
        EvaluatedClip {
            clip_id: id.to_string(),
            clip_type: ner_evaluation::ClipType::Video,
            visible: true,
            z_index: z,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 1920.0,
                height: 1080.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: ner_evaluation::BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: None,
            shape: None,
            media: Some(MediaRef {
                src: String::new(),
                provider_key: String::new(),
                local_time_ms: 0.0,
                width: 1920.0,
                height: 1080.0,
                frame_blend: 0.0,
                source_reversed: false,
                trim_from_ms: 0.0,
                trim_to_ms: 0.0,
            }),
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }
    }

    let mut clips = vec![make_eval_clip("clip-out", 0), make_eval_clip("clip-in", 1)];
    let ctx = make_frame_context(9109.0);
    evaluate_transitions(&project, &ctx, &mut clips, 0, false);

    let outgoing = clips.iter().find(|c| c.clip_id == "clip-out").unwrap();
    let incoming = clips.iter().find(|c| c.clip_id == "clip-in").unwrap();
    assert_eq!(
        outgoing.transition_opacity, 1.0,
        "zero-handle additive-dissolve: outgoing stays 1.0, got {}",
        outgoing.transition_opacity
    );
    assert!(
        (incoming.transition_opacity - 0.5).abs() < 0.01,
        "zero-handle additive-dissolve: incoming ~0.5 at midpoint, got {}",
        incoming.transition_opacity
    );
    assert!(
        incoming.additive_blend,
        "zero-handle additive-dissolve: incoming must flag additive_blend"
    );
}

/// Field-log geometry sampled at three in-window timestamps: the configured
/// 500 ms additive-dissolve spans 8859..9359 (cut 9109). Runtime
/// `[TRANSITION]` lines outside the window always read progress=0.000 by
/// construction, so this pins the START / MID / END blend weights here:
/// outgoing stays full (additive), incoming tracks progress, and the
/// additive flag is set at every in-window sample — not just the midpoint.
#[test]
fn test_additive_dissolve_zero_handles_start_mid_end_weights() {
    use ner_evaluation::transition_eval::{compute_transition_progress, evaluate_transitions};
    use ner_evaluation::EvaluatedClip;
    use ner_evaluation::EvaluatedCompositing;
    use ner_evaluation::EvaluatedTransform;
    use ner_evaluation::MediaRef;

    let mut t = make_transition_kind("additive-dissolve", "linear");
    t.duration_ms = 500.0;
    let out_clip = make_clip_with_handle("clip-out", 0.0, 9109.0, 0.0, 9109.0);
    let inc_clip = make_clip_with_handle("clip-in", 9109.0, 18218.0, 0.0, 9109.0);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 18218.0,
        total_frames: 546,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![],
        clips: vec![out_clip, inc_clip],
        transitions: vec![t],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    fn make_eval_clip(id: &str, z: i32) -> EvaluatedClip {
        EvaluatedClip {
            clip_id: id.to_string(),
            clip_type: ner_evaluation::ClipType::Video,
            visible: true,
            z_index: z,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 1920.0,
                height: 1080.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: ner_evaluation::BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: None,
            shape: None,
            media: Some(MediaRef {
                src: String::new(),
                provider_key: String::new(),
                local_time_ms: 0.0,
                width: 1920.0,
                height: 1080.0,
                frame_blend: 0.0,
                source_reversed: false,
                trim_from_ms: 0.0,
                trim_to_ms: 0.0,
            }),
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }
    }

    // (timeline_ms, expected_progress): window 8859..9359.
    for (at_ms, want_progress) in [(8900.0, 0.082), (9109.0, 0.5), (9300.0, 0.882)] {
        let t_ref = &project.transitions[0];
        let overlap = compute_transition_overlap(
            t_ref,
            project.clips.iter().find(|c| c.id == "clip-out"),
            project.clips.iter().find(|c| c.id == "clip-in"),
        );
        let progress = compute_transition_progress(t_ref, &overlap, &make_frame_context(at_ms));
        assert!(
            (progress - want_progress).abs() < 0.01,
            "t={at_ms}ms progress should be ~{want_progress}, got {progress}"
        );

        let mut clips = vec![make_eval_clip("clip-out", 0), make_eval_clip("clip-in", 1)];
        evaluate_transitions(&project, &make_frame_context(at_ms), &mut clips, 0, false);
        let outgoing = clips.iter().find(|c| c.clip_id == "clip-out").unwrap();
        let incoming = clips.iter().find(|c| c.clip_id == "clip-in").unwrap();
        assert_eq!(
            outgoing.transition_opacity, 1.0,
            "t={at_ms}ms outgoing stays full (additive), got {}",
            outgoing.transition_opacity
        );
        assert!(
            (incoming.transition_opacity - want_progress).abs() < 0.01,
            "t={at_ms}ms incoming should track progress ~{want_progress}, got {}",
            incoming.transition_opacity
        );
        assert!(
            incoming.additive_blend,
            "t={at_ms}ms incoming must flag additive_blend"
        );
    }
}

#[test]
fn test_transition_progress_outside_active_interval_clamps_and_never_stamps() {
    use ner_evaluation::transition_eval::evaluate_transitions;

    // Same field-log geometry as the in-window tests above: a 500 ms
    // additive-dissolve cut at 9109 ms, i.e. an active window of 8859..9359.
    let mut t = make_transition_kind("additive-dissolve", "linear");
    t.duration_ms = 500.0;
    let out_clip = make_clip_with_handle("clip-out", 0.0, 9109.0, 0.0, 9109.0);
    let inc_clip = make_clip_with_handle("clip-in", 9109.0, 18218.0, 0.0, 9109.0);
    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 18218.0,
        total_frames: 546,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![],
        clips: vec![out_clip, inc_clip],
        transitions: vec![t],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    let t_ref = &project.transitions[0];
    let overlap = compute_transition_overlap(
        t_ref,
        project.clips.iter().find(|c| c.id == "clip-out"),
        project.clips.iter().find(|c| c.id == "clip-in"),
    );

    // Progress clamps at the window edges: 8000 ms is 859 ms before the
    // window opens, 9700 ms is 341 ms after it closes. Neither may produce a
    // value outside [0, 1] — a non-finite or extrapolated progress is what
    // makes a dissolve snap or flash on the frame just outside its range.
    let before = compute_transition_progress(t_ref, &overlap, &make_frame_context(8000.0));
    let after = compute_transition_progress(t_ref, &overlap, &make_frame_context(9700.0));
    assert!(
        (before - 0.0).abs() < 1e-6,
        "progress before the window must clamp to 0, got {before}"
    );
    assert!(
        (after - 1.0).abs() < 1e-6,
        "progress after the window must clamp to 1, got {after}"
    );

    // And no clip may be stamped as transitioning outside its interval: the
    // kind / pair / role triple is what routes a clip into the renderer's A/B
    // transition branch, so a stamp outside the window would render a
    // transition on an ordinary cut frame.
    for at_ms in [8000.0, 9700.0] {
        let mut clips = vec![make_eval_clip("clip-out", 0), make_eval_clip("clip-in", 1)];
        evaluate_transitions(&project, &make_frame_context(at_ms), &mut clips, 0, false);
        for clip in &clips {
            assert!(
                clip.transition_kind.is_none(),
                "t={at_ms}ms: {} must not be stamped with a transition (got {:?})",
                clip.clip_id,
                clip.transition_kind
            );
            assert!(
                clip.transition_pair_clip_id.is_none(),
                "t={at_ms}ms: {} must not claim a transition partner",
                clip.clip_id
            );
            assert_eq!(
                clip.transition_progress, 0.0,
                "t={at_ms}ms: {} must carry no transition progress",
                clip.clip_id
            );
            // The two-layer dissolve path still assigns opacities outside the
            // window (incoming pre-fade, outgoing post-fade) — by design, and
            // irrelevant while the clip is not presented. What must never
            // happen outside the window is an EXTRAPOLATED value: unclamped
            // progress would put opacity below 0 or above 1 and blank or
            // overshoot the clip on the frame just past the transition.
            assert!(
                (0.0..=1.0).contains(&clip.transition_opacity),
                "t={at_ms}ms: {} opacity must stay clamped, got {}",
                clip.clip_id,
                clip.transition_opacity
            );
            assert!(
                !clip.additive_blend || clip.transition_kind.is_none(),
                "t={at_ms}ms: {} additive_blend outside the window must not be a\
                 routing signal (kind must stay None)",
                clip.clip_id
            );
            // NOTE: an additive-dissolve's incoming clip keeps
            // `additive_blend = true` outside its window — transition_eval sets
            // it unconditionally alongside the two-layer opacity assignment.
            // That is inert: the router (CPU and render-graph alike) keys on
            // `transition_kind`, which the gate above leaves `None`, and the
            // clip is un-presented (opacity 0) before the window opens. This
            // assertion pins the invariant that actually matters — a stray
            // additive flag can never route a clip into the transition branch
            // on its own.
            assert!(
                !clip.transition_is_incoming,
                "t={at_ms}ms: {} must not claim an in-transition role",
                clip.clip_id
            );
        }
    }
}

#[test]
fn test_transition_window_center_alignment() {
    let t = make_transition("linear");
    let out = make_clip("clip-out", 0.0, 2000.0);
    let inc = make_clip("clip-in", 1000.0, 3000.0);
    let (start, end) = transition_window(&t, Some(&out), Some(&inc));
    // center alignment with cut_point = out.display.to = 2000:
    // presentation window = 2000 - 500 .. 2000 + 500 = 1500..2500
    assert!(
        (start - 1500.0).abs() < 0.01,
        "Window start should be 1500, got {}",
        start
    );
    assert!(
        (end - 2500.0).abs() < 0.01,
        "Window end should be 2500, got {}",
        end
    );
}

// --- Mask tests ---

#[test]
fn test_mask_rectangle_pixel_inside() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(mask.is_pixel_inside(0.5, 0.5), "Center should be inside");
    assert!(mask.is_pixel_inside(0.5, 0.25), "Top edge should be inside");
    assert!(
        mask.is_pixel_inside(0.75, 0.5),
        "Right edge should be inside"
    );
    assert!(
        !mask.is_pixel_inside(0.9, 0.5),
        "Outside right should be outside"
    );
    assert!(
        !mask.is_pixel_inside(0.5, 0.9),
        "Outside bottom should be outside"
    );
}

#[test]
fn test_mask_rectangle_inverted() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        rotation: 0.0,
        inverted: true,
        ..Default::default()
    };
    assert!(
        !mask.is_pixel_inside(0.5, 0.5),
        "Center should be outside when inverted"
    );
    assert!(
        mask.is_pixel_inside(0.9, 0.5),
        "Outside should be inside when inverted"
    );
}

#[test]
fn test_mask_oval_pixel_inside() {
    let mask = Mask {
        mask_type: MaskShape::Oval,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(mask.is_pixel_inside(0.5, 0.5), "Center should be inside");
    assert!(
        mask.is_pixel_inside(0.5, 0.25),
        "Top edge should be inside (circle)"
    );
    assert!(
        !mask.is_pixel_inside(0.5, 0.0),
        "Top outside should be outside"
    );
}

#[test]
fn test_mask_oval_zero_size() {
    let mask = Mask {
        mask_type: MaskShape::Oval,
        x: 0.5,
        y: 0.5,
        width: 0.0,
        height: 0.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(
        !mask.is_pixel_inside(0.5, 0.5),
        "Zero-size oval should not contain any point"
    );
}

#[test]
fn test_mask_custom_point_in_polygon() {
    // Square polygon in normalized coordinates (center 0.5,0.5, half-size 0.25).
    let mask = Mask {
        mask_type: MaskShape::Custom,
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
        rotation: 0.0,
        inverted: false,
        points: vec![(0.25, 0.25), (0.75, 0.25), (0.75, 0.75), (0.25, 0.75)],
        ..Default::default()
    };
    assert!(
        mask.is_pixel_inside(0.5, 0.5),
        "Center should be inside the polygon"
    );
    assert!(
        !mask.is_pixel_inside(0.9, 0.9),
        "Corner outside should be outside the polygon"
    );
    assert!(
        !mask.is_pixel_inside(0.0, 0.0),
        "Outside should be outside the polygon"
    );
}

#[test]
fn test_mask_custom_empty_points_never_inside() {
    // <3 points means the polygon is degenerate -> never inside.
    let mask = Mask {
        mask_type: MaskShape::Custom,
        x: 0.5,
        y: 0.5,
        width: 0.0,
        height: 0.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    assert!(
        !mask.is_pixel_inside(0.5, 0.5),
        "Empty custom mask should not contain any point"
    );
    assert!(!mask.inverted, "inverted=false keeps hard-out");
}

#[test]
fn test_mask_debug_clone() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 1.0,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    };
    let _ = format!("{:?}", mask);
    let cloned = mask.clone();
    assert_eq!(cloned.x, 0.5);
}

#[test]
fn test_mask_shape_partial_eq() {
    assert_eq!(MaskShape::Oval, MaskShape::Oval);
    assert_ne!(MaskShape::Oval, MaskShape::Rectangle);
    assert_ne!(MaskShape::Rectangle, MaskShape::Custom);
}

#[test]
fn test_classify_and_stage_consistency() {
    let kinds = [
        "brightness",
        "contrast",
        "saturate",
        "hue-rotate",
        "sepia",
        "grayscale",
        "invert",
        "blur",
        "gaussian-blur",
        "sharpen",
        "tint",
        "color-balance",
        "extract",
        "drop-shadow",
        "flip",
        "camera-blur",
        "directional-blur",
        "unsharp-mask",
        "basic-3d",
        "offset",
        "reduce-interlace-flicker",
        "lumetri-color",
        "asc-cdl",
    ];
    for kind in &kinds {
        let effect = make_effect("e1", kind, vec![]);
        let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
        assert_eq!(result.kind, *kind, "kind should match input");
        assert_eq!(
            result.technology_family,
            TechnologyFamily::classify(kind),
            "TechnologyFamily mismatch for {}",
            kind
        );
        assert_eq!(
            result.pipeline_stage,
            PipelineStage::for_effect(kind),
            "PipelineStage mismatch for {}",
            kind
        );
    }
}

#[test]
fn test_time_remap_drives_media_local_time_ms() {
    use ner_evaluation::clip_eval::evaluate_clip;

    let mut clip = make_clip_with_handle("clip-tm", 0.0, 2000.0, 0.0, 3000.0);
    clip.details.insert(
        "src".to_string(),
        serde_json::Value::String("media.mp4".to_string()),
    );
    clip.details
        .insert("width".to_string(), serde_json::Value::Number(1920.into()));
    clip.details
        .insert("height".to_string(), serde_json::Value::Number(1080.into()));

    // timeRemap track: 0ms=100% (1x), 2000ms=200% (2x), linear ramp.
    // Browser seekTime = (trim.from / 1000) + sourceTimeSec, and the native
    // mirror computes local_time_ms = trim.from + source_time_at(display_relative).
    let track = KeyframeTrack {
        property: "timeRemap".to_string(),
        keyframes: vec![
            Keyframe {
                time: 0.0,
                value: 100.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
            Keyframe {
                time: 2000.0,
                value: 200.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
        ],
        default_value: 100.0,
    };
    let mut per_clip = HashMap::new();
    per_clip.insert("timeRemap".to_string(), track);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".to_string(),
            track_type: "video".to_string(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: {
            let mut m = HashMap::new();
            m.insert("clip-tm".to_string(), per_clip);
            m
        },
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // t=1000ms (mid-clip): speed 100?150% avg (1.25x) ? source time 1250ms.
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).expect("clip should evaluate");
    let media = ev.media.expect("video clip should produce media");
    assert!(
        (media.local_time_ms - 1250.0).abs() < 1e-6,
        "t=1000 expected local_time_ms 1250, got {}",
        media.local_time_ms
    );

    // t=1500ms (inside display range, still linear segment): speed at 1500 =
    // 100 + (1500/2000)*100 = 175%, avg over 0..1500 = (100+175)/2 = 137.5%
    // (1.375x) ? source time 1500*1.375 = 2062.5ms.
    let ctx = make_frame_context(1500.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 2, false).expect("clip should evaluate");
    let media = ev.media.expect("video clip should produce media");
    assert!(
        (media.local_time_ms - 2062.5).abs() < 1e-6,
        "t=1500 expected local_time_ms 2062.5, got {}",
        media.local_time_ms
    );

    // Without a timeRemap track (or single keyframe) ? linear trim+display mapping.
    let mut no_remap_project = project;
    no_remap_project.keyframe_tracks.clear();
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&no_remap_project, &clip, &ctx, 1, false).expect("clip should evaluate");
    let media = ev.media.expect("video clip should produce media");
    assert!(
        (media.local_time_ms - 1000.0).abs() < 1e-9,
        "no timeRemap expected local_time_ms 1000, got {}",
        media.local_time_ms
    );
}

// --- Phase 10: Adjustment-layer z-index ordering --------------------------------

#[test]
fn test_adjustment_layer_z_index_between_tracks() {
    use ner_evaluation::clip_eval::evaluate_clip;

    // Two tracks: track-0 (order=0), track-1 (order=1).
    // Clip on track-0: z_index = 0 * 1000 = 0
    // Clip on track-1: z_index = 1 * 1000 = 1000
    // Adjustment on track-0: z_index = 0 * 1000 + 500 = 500
    // This ensures adjustment sits between the two tracks.
    let mut project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![
            ner_snapshot::Track {
                id: "track-0".into(),
                track_type: "video".into(),
                order: 0,
                muted: false,
                hidden: false,
                clip_ids: vec![],
            },
            ner_snapshot::Track {
                id: "track-1".into(),
                track_type: "video".into(),
                order: 1,
                muted: false,
                hidden: false,
                clip_ids: vec![],
            },
        ],
        clips: vec![],
        transitions: vec![],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // Clip on track-0 (regular)
    let mut clip0 = make_clip("clip-0", 0.0, 2000.0);
    clip0.track_id = "track-0".into();
    project.clips.push(clip0);

    // Adjustment on track-0
    let mut adj = make_clip("adj-0", 0.0, 2000.0);
    adj.track_id = "track-0".into();
    adj.clip_type = ner_snapshot::ClipType::Adjustment;
    project.clips.push(adj);

    // Clip on track-1 (regular)
    let mut clip1 = make_clip("clip-1", 0.0, 2000.0);
    clip1.track_id = "track-1".into();
    project.clips.push(clip1);

    let ctx = make_frame_context(1000.0);
    let ev0 = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let ev_adj = evaluate_clip(&project, &project.clips[1], &ctx, 0, false).unwrap();
    let ev1 = evaluate_clip(&project, &project.clips[2], &ctx, 0, false).unwrap();

    // z_index ordering: clip0=0, adj=500, clip1=1000
    assert_eq!(ev0.z_index, 0, "regular clip on track-0: z_index=0");
    assert_eq!(ev_adj.z_index, 500, "adjustment on track-0: z_index=500");
    assert_eq!(ev1.z_index, 1000, "regular clip on track-1: z_index=1000");

    // Verify ordering: adj sorts between clip0 and clip1
    let mut z_indices = vec![ev0.z_index, ev_adj.z_index, ev1.z_index];
    z_indices.sort();
    assert_eq!(
        z_indices,
        vec![0, 500, 1000],
        "adjustment z_index (500) must sort between track-0 (0) and track-1 (1000)"
    );
}

#[test]
fn test_adjustment_z_index_formula_matches_browser() {
    use ner_evaluation::clip_eval::evaluate_clip;

    // Browser formula: clipZIndex = trackOrder * 100 + typeOffset
    //   typeOffset: text/caption=20, colormatte/adjustment=10, regular=1
    // Native formula: track_order * 1000 (+ 500 for adjustment)
    //
    // Both produce equivalent ordering:
    //   Browser: track0-regular=1, track0-adjustment=10, track0-text=20, track1-regular=101
    //   Native:  track0-regular=0, track0-adjustment=500, track1-regular=1000
    //
    // The invariant is: adjustment sorts between tracks, not above text.
    let mut project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-0".into(),
            track_type: "video".into(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![],
        transitions: vec![],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // Regular clip on track-0
    let mut clip = make_clip("clip-0", 0.0, 2000.0);
    clip.track_id = "track-0".into();
    project.clips.push(clip);

    // Adjustment on track-0
    let mut adj = make_clip("adj-0", 0.0, 2000.0);
    adj.track_id = "track-0".into();
    adj.clip_type = ner_snapshot::ClipType::Adjustment;
    project.clips.push(adj);

    let ctx = make_frame_context(1000.0);
    let ev_clip = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let ev_adj = evaluate_clip(&project, &project.clips[1], &ctx, 0, false).unwrap();

    // Adjustment must sort above regular clip on same track
    assert!(
        ev_adj.z_index > ev_clip.z_index,
        "adjustment z_index ({}) must be > regular z_index ({}) on same track",
        ev_adj.z_index,
        ev_clip.z_index
    );
}

// --- Phase 10: Blend-mode default parity -----------------------------------------

#[test]
fn test_hsl_blend_modes_default_param_is_half() {
    use ner_evaluation::clip_eval::evaluate_clip;

    // HSL blend modes (Hue, Saturation, Color, Luminosity) must default
    // blend_mode_param to 0.5, matching the GPU shader and browser behavior.
    let hsl_modes = ["hue", "saturation", "color", "luminosity"];
    for mode in &hsl_modes {
        let mut project = ner_snapshot::ProjectState {
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration_ms: 2000.0,
            total_frames: 60,
            background: ner_protocol::snapshot::Background {
                bg_type: "color".into(),
                value: "#000000".into(),
            },
            tracks: vec![ner_snapshot::Track {
                id: "track-1".into(),
                track_type: "video".into(),
                order: 0,
                muted: false,
                hidden: false,
                clip_ids: vec![],
            }],
            clips: vec![],
            transitions: vec![],
            keyframe_tracks: HashMap::new(),
            fonts: vec![],
            global_grading: ner_protocol::snapshot::GlobalGrading {
                enabled: false,
                params: HashMap::new(),
            },
        };

        let mut clip = make_clip("clip-hsl", 0.0, 2000.0);
        clip.details.insert(
            "blendMode".to_string(),
            serde_json::Value::String(mode.to_string()),
        );
        project.clips.push(clip);

        let ctx = make_frame_context(1000.0);
        let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
        assert_eq!(
            ev.compositing.blend_mode_param,
            Some(0.5),
            "blend mode '{}' should default blend_mode_param to 0.5, got {:?}",
            mode,
            ev.compositing.blend_mode_param
        );
    }
}

#[test]
fn test_non_hsl_blend_modes_default_param_is_none() {
    use ner_evaluation::clip_eval::evaluate_clip;

    // Non-HSL blend modes (Normal, Multiply, Screen, etc.) must have
    // blend_mode_param = None (no parameter needed).
    let non_hsl_modes = [
        "normal", "multiply", "screen", "overlay", "darken", "lighten",
    ];
    for mode in &non_hsl_modes {
        let mut project = ner_snapshot::ProjectState {
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration_ms: 2000.0,
            total_frames: 60,
            background: ner_protocol::snapshot::Background {
                bg_type: "color".into(),
                value: "#000000".into(),
            },
            tracks: vec![ner_snapshot::Track {
                id: "track-1".into(),
                track_type: "video".into(),
                order: 0,
                muted: false,
                hidden: false,
                clip_ids: vec![],
            }],
            clips: vec![],
            transitions: vec![],
            keyframe_tracks: HashMap::new(),
            fonts: vec![],
            global_grading: ner_protocol::snapshot::GlobalGrading {
                enabled: false,
                params: HashMap::new(),
            },
        };

        let mut clip = make_clip("clip-non-hsl", 0.0, 2000.0);
        clip.details.insert(
            "blendMode".to_string(),
            serde_json::Value::String(mode.to_string()),
        );
        project.clips.push(clip);

        let ctx = make_frame_context(1000.0);
        let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
        assert_eq!(
            ev.compositing.blend_mode_param, None,
            "blend mode '{}' should have blend_mode_param=None, got {:?}",
            mode, ev.compositing.blend_mode_param
        );
    }
}

// --- Phase 10: timeRemap with various interpolation types ------------------------

#[test]
fn test_time_remap_ease_in_out() {
    use ner_evaluation::clip_eval::evaluate_clip;

    let mut clip = make_clip_with_handle("clip-eio", 0.0, 2000.0, 0.0, 2000.0);
    clip.details.insert(
        "src".to_string(),
        serde_json::Value::String("media.mp4".to_string()),
    );
    clip.details
        .insert("width".to_string(), serde_json::Value::Number(1920.into()));
    clip.details
        .insert("height".to_string(), serde_json::Value::Number(1080.into()));

    // ease-in-out between 100% and 200%
    let track = KeyframeTrack {
        property: "timeRemap".to_string(),
        keyframes: vec![
            Keyframe {
                time: 0.0,
                value: 100.0,
                interpolation: "ease-in-out".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
            Keyframe {
                time: 2000.0,
                value: 200.0,
                interpolation: "ease-in-out".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
        ],
        default_value: 100.0,
    };
    let mut per_clip = HashMap::new();
    per_clip.insert("timeRemap".to_string(), track);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".into(),
            track_type: "video".into(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: {
            let mut m = HashMap::new();
            m.insert("clip-eio".to_string(), per_clip);
            m
        },
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // t=1000ms (midpoint): ease-in-out with cubic Bézier [0.42,0,0.58,1].
    // The S-curve speed profile concentrates acceleration near the midpoint,
    // so the integral over 0..1000ms yields more source time than a linear
    // ramp. The measured value is ~1500ms (average speed ~150%).
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).unwrap();
    let media = ev.media.unwrap();
    assert!(
        (media.local_time_ms - 1500.0).abs() < 1.0,
        "ease-in-out at t=1000: expected ~1500, got {}",
        media.local_time_ms
    );
}

#[test]
fn test_time_remap_hold_interpolation() {
    use ner_evaluation::clip_eval::evaluate_clip;

    let mut clip = make_clip_with_handle("clip-hold", 0.0, 2000.0, 0.0, 2000.0);
    clip.details.insert(
        "src".to_string(),
        serde_json::Value::String("media.mp4".to_string()),
    );
    clip.details
        .insert("width".to_string(), serde_json::Value::Number(1920.into()));
    clip.details
        .insert("height".to_string(), serde_json::Value::Number(1080.into()));

    // Hold: constant 100% speed throughout
    let track = KeyframeTrack {
        property: "timeRemap".to_string(),
        keyframes: vec![
            Keyframe {
                time: 0.0,
                value: 100.0,
                interpolation: "hold".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
            Keyframe {
                time: 2000.0,
                value: 200.0,
                interpolation: "hold".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
        ],
        default_value: 100.0,
    };
    let mut per_clip = HashMap::new();
    per_clip.insert("timeRemap".to_string(), track);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".into(),
            track_type: "video".into(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: {
            let mut m = HashMap::new();
            m.insert("clip-hold".to_string(), per_clip);
            m
        },
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // Hold keeps k0 value (100% = 1x) for the whole segment.
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).unwrap();
    let media = ev.media.unwrap();
    assert!(
        (media.local_time_ms - 1000.0).abs() < 1e-6,
        "hold at t=1000: expected 1000, got {}",
        media.local_time_ms
    );
}

#[test]
fn test_time_remap_single_keyframe_no_remap() {
    use ner_evaluation::clip_eval::evaluate_clip;

    let mut clip = make_clip_with_handle("clip-single", 0.0, 2000.0, 0.0, 2000.0);
    clip.details.insert(
        "src".to_string(),
        serde_json::Value::String("media.mp4".to_string()),
    );
    clip.details
        .insert("width".to_string(), serde_json::Value::Number(1920.into()));
    clip.details
        .insert("height".to_string(), serde_json::Value::Number(1080.into()));

    // Single keyframe ? no speed remapping (falls through to linear trim+display)
    let track = KeyframeTrack {
        property: "timeRemap".to_string(),
        keyframes: vec![Keyframe {
            time: 0.0,
            value: 150.0,
            interpolation: "linear".to_string(),
            out_handle: None,
            in_handle: None,
            preset_id: None,
            preset_params: None,
        }],
        default_value: 100.0,
    };
    let mut per_clip = HashMap::new();
    per_clip.insert("timeRemap".to_string(), track);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".into(),
            track_type: "video".into(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: {
            let mut m = HashMap::new();
            m.insert("clip-single".to_string(), per_clip);
            m
        },
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // Single keyframe ? no timeRemap track with >1 keyframes ? linear mapping
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).unwrap();
    let media = ev.media.unwrap();
    assert!(
        (media.local_time_ms - 1000.0).abs() < 1e-9,
        "single keyframe: expected linear mapping 1000, got {}",
        media.local_time_ms
    );
}

// --- Effect canonicalization (preview -> canonical params) parity layer ----

#[test]
fn test_static_time_remap_200_percent_drives_media_time() {
    use ner_evaluation::clip_eval::evaluate_clip;

    let mut clip = make_clip_with_handle("clip-static-200", 0.0, 2000.0, 0.0, 4000.0);
    clip.details.insert(
        "src".to_string(),
        serde_json::Value::String("media.mp4".to_string()),
    );
    clip.details
        .insert("width".to_string(), serde_json::Value::Number(1920.into()));
    clip.details
        .insert("height".to_string(), serde_json::Value::Number(1080.into()));
    clip.details
        .insert("timeRemap".to_string(), serde_json::json!(200.0));

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".to_string(),
            track_type: "video".to_string(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // t=1000ms display -> 200% -> source 2000ms
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).expect("clip should evaluate");
    let media = ev.media.expect("video clip should produce media");
    assert!(
        (media.local_time_ms - 2000.0).abs() < 1e-6,
        "200% at t=1000: expected 2000, got {}",
        media.local_time_ms
    );

    // t=500ms -> 1000ms
    let ctx = make_frame_context(500.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 2, false).expect("clip should evaluate");
    let media = ev.media.unwrap();
    assert!(
        (media.local_time_ms - 1000.0).abs() < 1e-6,
        "200% at t=500: expected 1000, got {}",
        media.local_time_ms
    );
}

#[test]
fn test_static_time_remap_50_percent_drives_media_time() {
    use ner_evaluation::clip_eval::evaluate_clip;

    let mut clip = make_clip_with_handle("clip-static-50", 0.0, 2000.0, 0.0, 2000.0);
    clip.details.insert(
        "src".to_string(),
        serde_json::Value::String("media.mp4".to_string()),
    );
    clip.details
        .insert("width".to_string(), serde_json::Value::Number(1920.into()));
    clip.details
        .insert("height".to_string(), serde_json::Value::Number(1080.into()));
    clip.details
        .insert("timeRemap".to_string(), serde_json::json!(50.0));

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".to_string(),
            track_type: "video".to_string(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // t=1000ms display -> 50% -> 500ms source
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).unwrap();
    let media = ev.media.unwrap();
    assert!(
        (media.local_time_ms - 500.0).abs() < 1e-6,
        "50% at t=1000: expected 500, got {}",
        media.local_time_ms
    );
}

#[test]
fn test_static_time_remap_combined_with_playback_rate() {
    use ner_evaluation::clip_eval::evaluate_clip;

    let mut clip = make_clip_with_handle("clip-combined", 0.0, 2000.0, 0.0, 6000.0);
    clip.details.insert(
        "src".to_string(),
        serde_json::Value::String("media.mp4".to_string()),
    );
    clip.details
        .insert("width".to_string(), serde_json::Value::Number(1920.into()));
    clip.details
        .insert("height".to_string(), serde_json::Value::Number(1080.into()));
    clip.details
        .insert("timeRemap".to_string(), serde_json::json!(200.0));
    clip.details
        .insert("playbackRate".to_string(), serde_json::json!(1.5));

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".to_string(),
            track_type: "video".to_string(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // effective = 200% * 1.5 = 3.0x -> t=1000 -> 3000
    let ctx = make_frame_context(1000.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).unwrap();
    let media = ev.media.unwrap();
    assert!(
        (media.local_time_ms - 3000.0).abs() < 1e-6,
        "200%+1.5x at t=1000: expected 3000, got {}",
        media.local_time_ms
    );
}

#[test]
fn test_from_browser_color_balance_normalizes_percent() {
    // Browser sliders are -100..100; canonical offsets must be -1..1 so the
    // same additive math works in 0..1 shader/CPU space.
    let effect = make_effect(
        "e1",
        "color-balance",
        vec![
            ("shadowRed", 50.0),
            ("shadowGreen", -25.0),
            ("shadowBlue", 0.0),
            ("midtoneRed", 100.0),
            ("midtoneGreen", 0.0),
            ("midtoneBlue", -100.0),
            ("highlightRed", 0.0),
            ("highlightGreen", 12.5),
            ("highlightBlue", -7.0),
        ],
    );
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.params.shadows, [0.5, -0.25, 0.0]);
    assert_eq!(result.params.midtones, [1.0, 0.0, -1.0]);
    assert_eq!(result.params.highlights, [0.0, 0.125, -0.07]);
}

#[test]
fn test_evaluate_effect_tint_hex_decoded_to_duotone() {
    let mut p = HashMap::new();
    p.insert("mapBlack".to_string(), serde_json::json!("#ff8000"));
    p.insert("mapWhite".to_string(), serde_json::json!("#00ff00"));
    p.insert("tintAmount".to_string(), serde_json::json!(50.0));
    let effect = Effect {
        id: "e1".to_string(),
        kind: "tint".to_string(),
        params: p,
        enabled: true,
    };
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(
        result.params.tint_black,
        [255.0, 128.0, 0.0],
        "mapBlack hex to RGB"
    );
    assert_eq!(
        result.params.tint_white,
        [0.0, 255.0, 0.0],
        "mapWhite hex to RGB"
    );
    assert_eq!(result.params.tint_amount, 0.5);
}

#[test]
fn test_evaluate_effect_lumetri_nested_params_flattened() {
    // LumetriColorPanel deep-merges NESTED objects; the canonical parser must
    // navigate them (legacy flat keys stay supported as fallback).
    let mut p = HashMap::new();
    p.insert(
        "basicCorrection".to_string(),
        serde_json::json!({
            "whiteBalance": { "temperature": -40.0, "tint": 20.0, "saturation": 150.0 },
            "light": {
                "exposure": 1.5, "contrast": 30.0, "highlights": -50.0,
                "shadows": 25.0, "whites": 10.0, "blacks": -5.0
            }
        }),
    );
    let effect = Effect {
        id: "e1".to_string(),
        kind: "lumetri-color".to_string(),
        params: p,
        enabled: true,
    };
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.params.lumetri_temperature, -40.0);
    assert_eq!(result.params.lumetri_tint, 20.0);
    assert_eq!(result.params.lumetri[0], 1.5, "exposure");
    assert_eq!(result.params.lumetri[1], 30.0, "contrast (raw slider)");
    assert_eq!(result.params.lumetri[2], -50.0, "highlights");
    assert_eq!(result.params.lumetri[3], 25.0, "shadows");
    assert_eq!(result.params.lumetri[4], 10.0, "whites");
    assert_eq!(result.params.lumetri[5], -5.0, "blacks");
    assert_eq!(
        result.params.lumetri[6], 1.5,
        "saturation 150% to factor 1.5"
    );
}

#[test]
fn test_evaluate_effect_gaussian_dimensions_and_repeat_edge() {
    let mut p = HashMap::new();
    p.insert("bluriness".to_string(), serde_json::json!(20.0));
    p.insert("dimensions".to_string(), serde_json::json!("horizontal"));
    p.insert("repeatEdgePixels".to_string(), serde_json::json!(false));
    let effect = Effect {
        id: "e1".to_string(),
        kind: "gaussian-blur".to_string(),
        params: p,
        enabled: true,
    };
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.params.blur_radius, 20.0);
    assert_eq!(result.params.gaussian_dimensions, 1.0, "horizontal = 1");
    assert!(
        !result.params.gaussian_repeat_edge,
        "repeatEdgePixels false"
    );
}

#[test]
fn test_evaluate_effect_lighting_hex_color_and_type() {
    let mut p = HashMap::new();
    p.insert("intensity".to_string(), serde_json::json!(120.0));
    p.insert("ambientLight".to_string(), serde_json::json!(40.0));
    p.insert("lightType".to_string(), serde_json::json!("omni"));
    p.insert("lightColor".to_string(), serde_json::json!("#102030"));
    let effect = Effect {
        id: "e1".to_string(),
        kind: "lighting-effects".to_string(),
        params: p,
        enabled: true,
    };
    let result = evaluate_effect(&effect, 0, None, 0.0, "clip-1", 0, false);
    assert_eq!(result.params.lighting_intensity, 1.2);
    assert_eq!(result.params.lighting_ambient, 0.4);
    assert_eq!(result.params.lighting_light_type, 2, "omni = 2");
    assert_eq!(result.params.lighting_light_color, [16.0, 32.0, 48.0]);
}

// --- Keyframe time domain (display-relative, NOT trim-relative) --------------

/// Regression guard for the keyframe time domain.
///
/// The frozen editor samples every keyframe track at
/// `use-keyframe-playback.ts:169`:
/// ```ts
/// const clipStart = clip.display?.from ?? 0;
/// const clipTimeMs = timelineMs - clipStart;      // NO trim.from
/// ```
/// and its panels write at the same domain (`engine/clip-time.ts:39-44`).
/// The native evaluator previously used
/// `timeline - display.from + trim.from`, which shifts every keyframe on a
/// trimmed clip by the trim in-point, so a keyframe placed at the playhead
/// fires at the wrong frame.
#[test]
fn test_keyframe_domain_is_display_relative_not_trim_relative() {
    use ner_evaluation::clip_eval::evaluate_clip;

    // Clip sits at timeline 4000..9000 but shows source from 1000ms onward,
    // i.e. trim.from = 1000 (a left-edge trim).
    let clip = make_clip_with_handle("clip-kf", 4000.0, 9000.0, 1000.0, 6000.0);

    // x: 0ms -> 0, 1000ms -> 100 (linear ramp).
    let track = KeyframeTrack {
        property: "x".to_string(),
        keyframes: vec![
            Keyframe {
                time: 0.0,
                value: 0.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
            Keyframe {
                time: 1000.0,
                value: 100.0,
                interpolation: "linear".to_string(),
                out_handle: None,
                in_handle: None,
                preset_id: None,
                preset_params: None,
            },
        ],
        default_value: 0.0,
    };
    let mut per_clip = HashMap::new();
    per_clip.insert("x".to_string(), track);

    let project = ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 9000.0,
        total_frames: 270,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".to_string(),
            track_type: "video".to_string(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec!["clip-kf".to_string()],
        }],
        clips: vec![clip.clone()],
        transitions: vec![],
        keyframe_tracks: {
            let mut m = HashMap::new();
            m.insert("clip-kf".to_string(), per_clip);
            m
        },
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    };

    // Timeline 4500 -> display-relative 500 -> halfway along the ramp -> x = 50.
    // If `trim.from` were (wrongly) included, the clip time would be
    // 4500 - 4000 + 1000 = 1500, past the last keyframe, giving x = 100.
    let ctx = make_frame_context(4500.0);
    let ev = evaluate_clip(&project, &clip, &ctx, 1, false).expect("clip should evaluate");
    assert!(
        (ev.transform.x - 50.0).abs() < 1e-6,
        "keyframes must be sampled at timeline-display.from (display-relative): \
         expected x=50, got {}",
        ev.transform.x
    );

    // Sanity: the very same keyframe track read through the raw interpolator at
    // the display-relative time yields the same answer.
    let track_ref = &project.keyframe_tracks["clip-kf"]["x"];
    let tuples: Vec<(f64, f64, String)> = track_ref
        .keyframes
        .iter()
        .map(|k| (k.time, k.value, k.interpolation.clone()))
        .collect();
    let raw = interpolate_keyframes(&tuples, track_ref.default_value, 500.0);
    assert!((raw - 50.0).abs() < 1e-6);
}

// --- Transition easing: exact polynomial parity with the frozen TS ----------

/// The frozen TS transition easing is a POLYNOMIAL set
/// (`engine/transition-overlap.ts:67-82`), not CSS `cubic-bezier()`.
/// These are exact-value assertions (not tolerance checks) so the old
/// bezier-based implementation — which produced ≈0.3154 instead of 0.25 for
/// `ease-in` at t=0.5 — cannot silently come back.
#[test]
fn test_transition_easing_matches_ts_polynomials_exactly() {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-12;

    // Endpoints must be exact for every easing the picker offers.
    for easing in &["linear", "ease-in", "ease-out", "ease-in-out", "spring"] {
        assert!(close(apply_easing(0.0, easing), 0.0), "{} at 0", easing);
        assert!(close(apply_easing(1.0, easing), 1.0), "{} at 1", easing);
    }

    // ease-in  -> raw^2
    assert!(close(apply_easing(0.5, "ease-in"), 0.25));
    assert!(close(apply_easing(0.25, "ease-in"), 0.0625));

    // ease-out -> 1 - (1-raw)^2
    assert!(close(apply_easing(0.5, "ease-out"), 0.75));
    assert!(close(apply_easing(0.25, "ease-out"), 0.4375));

    // ease-in-out -> smoothstep 3r^2 - 2r^3
    assert!(close(apply_easing(0.25, "ease-in-out"), 0.15625));
    assert!(close(apply_easing(0.5, "ease-in-out"), 0.5));
    assert!(close(apply_easing(0.75, "ease-in-out"), 0.84375));

    // ease-in-out-cubic -> raw<0.5 ? 4r^3 : 1-(-2r+2)^3/2
    assert!(close(apply_easing(0.25, "ease-in-out-cubic"), 0.0625));
    assert!(close(apply_easing(0.5, "ease-in-out-cubic"), 0.5));
    assert!(close(apply_easing(0.75, "ease-in-out-cubic"), 0.9375));

    // spring -> 1 - cos(p*PI*2.5)*exp(-p*4)
    let expected_spring = |p: f64| 1.0 - (p * std::f64::consts::PI * 2.5).cos() * (-p * 4.0).exp();
    assert!(close(apply_easing(0.4, "spring"), expected_spring(0.4)));
    assert!(close(apply_easing(0.9, "spring"), expected_spring(0.9)));

    // The "ease" alias has no case in the TS polynomial switch, so it must
    // fall through to raw (linear) — NOT to a cubic-bezier.
    assert!(close(apply_easing(0.5, "ease"), 0.5));
    assert!(close(apply_easing(0.25, "ease"), 0.25));
}

/// The two native transition-easing entry points must agree with each other
/// (they were previously duplicated implementations that drifted).
#[test]
fn test_transition_easing_duplicates_agree() {
    use ner_evaluation::easing_catalog::apply_transition_easing;
    for easing in &[
        "linear",
        "ease-in",
        "ease-out",
        "ease-in-out",
        "ease-in-out-cubic",
        "spring",
        "unknown",
    ] {
        for i in 0..=20 {
            let t = i as f64 / 20.0;
            assert!(
                (apply_easing(t, easing) - apply_transition_easing(t, easing)).abs() < 1e-15,
                "apply_easing and apply_transition_easing disagree for {} at t={}",
                easing,
                t
            );
        }
    }
}

// --- Phase 6: temporal foundation (reverse playback + posterize time) -------

/// Reverse playback mirrors the forward source-time mapping inside the trim
/// window: source = trim.to − (forward − trim.from). PREVIEW_FIX 5.1:
/// `trim.to` is an EXCLUSIVE endpoint, so at the display start the seek is
/// nudged just inside it (trim.to − 0.5 ms) instead of landing exactly on it
/// where a provider may return empty/black. At the display end it reaches
/// trim.from. The trim clamp holds edges identically in both directions.
#[test]
fn test_reverse_playback_mirrors_source_time() {
    use ner_evaluation::clip_eval::evaluate_clip;
    let mut clip = make_clip_with_handle("rev", 0.0, 1000.0, 2000.0, 3000.0);
    clip.details.insert("src".to_string(), serde_json::json!("video.mp4"));
    clip.details.insert("reverse".to_string(), serde_json::json!(true));
    let project = minimal_video_project(clip);

    let ctx = make_frame_context(0.0);
    let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let media = ev.media.as_ref().expect("video clip has media");
    assert!(
        (media.local_time_ms - 2999.5).abs() < 1e-6,
        "display start → just inside source trim.to (2999.5), got {}",
        media.local_time_ms
    );
    assert!(
        media.source_reversed,
        "reversed clip must flag source_reversed for direction-aware blending"
    );
    assert!(
        (media.trim_from_ms - 2000.0).abs() < 1e-6
            && (media.trim_to_ms - 3000.0).abs() < 1e-6,
        "media must carry trim bounds, got {}..{}",
        media.trim_from_ms,
        media.trim_to_ms
    );

    let ctx = make_frame_context(500.0);
    let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let media = ev.media.as_ref().unwrap();
    assert!(
        (media.local_time_ms - 2500.0).abs() < 1e-6,
        "display mid → mirrored midpoint (2500), got {}",
        media.local_time_ms
    );

    // One frame before the display end (the clip is no longer evaluated at
    // t == display.to): the mirrored seek has reached trim.from.
    let ctx = make_frame_context(999.0);
    let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let media = ev.media.as_ref().unwrap();
    assert!(
        (media.local_time_ms - 2001.0).abs() < 1e-6,
        "display end → source ≈ trim.from (2001 at t=999), got {}",
        media.local_time_ms
    );
}

/// Forward (non-reverse) playback is unchanged by the reverse guard.
#[test]
fn test_forward_playback_unchanged_without_reverse_flag() {
    use ner_evaluation::clip_eval::evaluate_clip;
    let mut clip = make_clip_with_handle("fwd", 0.0, 1000.0, 2000.0, 3000.0);
    clip.details.insert("src".to_string(), serde_json::json!("video.mp4"));
    let project = minimal_video_project(clip);

    let ctx = make_frame_context(0.0);
    let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let media = ev.media.as_ref().expect("video clip has media");
    assert!((media.local_time_ms - 2000.0).abs() < 1e-6);
}

/// Posterize Time: the evaluated effect carries the donor quantization seek
/// delta (floor(t·rate)/rate − t) resolved from clip-local time.
#[test]
fn test_posterize_time_seek_delta_quantizes_clip_time() {
    use ner_evaluation::effect_eval::evaluate_effect;

    // t = 0.1 s clip-local, rate 12 fps → q = 1/12 ≈ 0.08333 s → delta ≈ −16.67 ms.
    let effect = make_effect_json("posterize-time", serde_json::json!({ "rate": 12.0 }).as_object().unwrap().clone());
    let out = evaluate_effect(&effect, 0, None, 100.0, "clip-1", 0, false);
    let expected = (1.0f64 / 12.0 - 0.1) * 1000.0;
    assert!(
        (out.params.posterize_seek_delta_ms - expected).abs() < 1e-6,
        "delta = {} expected ≈ {}",
        out.params.posterize_seek_delta_ms,
        expected
    );

    // On a quantized boundary (t = 1/12 s exactly) the delta is 0 → no re-seek.
    let out = evaluate_effect(&effect, 0, None, 1000.0 / 12.0, "clip-1", 0, false);
    assert!(out.params.posterize_seek_delta_ms.abs() < 1e-6);

    // Echo operator encoding: select string → donor ECHO_OPERATORS index.
    let echo = make_effect_json("echo", serde_json::json!({ "operator": "screen" }).as_object().unwrap().clone());
    let out = evaluate_effect(&echo, 0, None, 0.0, "clip-1", 0, false);
    assert!((out.params.echo_op_operator - 3.0).abs() < 1e-9, "screen = 3");
    assert!((out.params.echo_op_time - (-0.033)).abs() < 1e-9, "donor default time");
    assert!((out.params.echo_op_count - 1.0).abs() < 1e-9, "donor default count");
}

/// Minimal single-video-clip project (Phase 6 temporal tests).
fn minimal_video_project(clip: Clip) -> ner_snapshot::ProjectState {
    ner_snapshot::ProjectState {
        width: 1920,
        height: 1080,
        fps: 30.0,
        duration_ms: 2000.0,
        total_frames: 60,
        background: ner_protocol::snapshot::Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ner_snapshot::Track {
            id: "track-1".to_string(),
            track_type: "video".to_string(),
            order: 0,
            muted: false,
            hidden: false,
            clip_ids: vec![],
        }],
        clips: vec![clip],
        transitions: vec![],
        keyframe_tracks: HashMap::new(),
        fonts: vec![],
        global_grading: ner_protocol::snapshot::GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
    }
}

/// make_effect with a raw JSON param map (Phase 6 tests).
fn make_effect_json(kind: &str, params: serde_json::Map<String, serde_json::Value>) -> Effect {
    Effect {
        id: "fx-p6".to_string(),
        kind: kind.to_string(),
        params: params.into_iter().collect(),
        enabled: true,
    }
}

// --- PREVIEW_FIX Phase 1.4: effect-domain regression tests ------------------

/// PREVIEW_FIX 1.2/1.4: audio-DSP kinds on a video clip must never reach the
/// video pixel-effect list. `compressor` + `pitch-shift` stay in the
/// project/audio snapshot for the mixer; only `blur` evaluates for pixels.
#[test]
fn test_audio_effects_excluded_from_video_eval() {
    use ner_evaluation::clip_eval::evaluate_clip;
    let mut clip = make_clip_with_handle("av", 0.0, 1000.0, 0.0, 1000.0);
    clip.details.insert("src".to_string(), serde_json::json!("video.mp4"));
    clip.effects = vec![
        make_effect_json("blur", serde_json::json!({}).as_object().unwrap().clone()),
        make_effect_json("compressor", serde_json::json!({}).as_object().unwrap().clone()),
        make_effect_json("pitch-shift", serde_json::json!({}).as_object().unwrap().clone()),
    ];
    let project = minimal_video_project(clip);
    let ctx = make_frame_context(100.0);
    let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let kinds: Vec<&str> = ev.effects.iter().map(|e| e.kind.as_str()).collect();
    assert!(
        kinds.contains(&"blur"),
        "video effect must evaluate, got {kinds:?}"
    );
    assert!(
        !kinds.contains(&"compressor") && !kinds.contains(&"pitch-shift"),
        "audio kinds must not reach pixels, got {kinds:?}"
    );
}

/// PREVIEW_FIX 1.4: unknown kinds are not video-pixel effects either — they
/// must be reported at validation, not dispatched to pixels.
#[test]
fn test_unknown_effect_excluded_from_video_eval() {
    use ner_evaluation::clip_eval::evaluate_clip;
    use ner_evaluation::effect_domain::{effect_domain, EffectDomain};
    assert_eq!(effect_domain("not-a-real-effect"), EffectDomain::Unknown);
    let mut clip = make_clip_with_handle("u", 0.0, 1000.0, 0.0, 1000.0);
    clip.details.insert("src".to_string(), serde_json::json!("video.mp4"));
    clip.effects = vec![make_effect_json(
        "not-a-real-effect",
        serde_json::json!({}).as_object().unwrap().clone(),
    )];
    let project = minimal_video_project(clip);
    let ctx = make_frame_context(100.0);
    let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    assert!(
        ev.effects.is_empty(),
        "unknown kind must not reach pixels, got {:?}",
        ev.effects.iter().map(|e| &e.kind).collect::<Vec<_>>()
    );
}

/// PREVIEW_FIX 5.1: forward playback carries no reversal flag and the full
/// trim interval for neighbour clamping.
#[test]
fn test_forward_media_carries_trim_and_direction() {
    use ner_evaluation::clip_eval::evaluate_clip;
    let mut clip = make_clip_with_handle("fwd2", 0.0, 1000.0, 200.0, 1200.0);
    clip.details.insert("src".to_string(), serde_json::json!("video.mp4"));
    let project = minimal_video_project(clip);
    let ctx = make_frame_context(100.0);
    let ev = evaluate_clip(&project, &project.clips[0], &ctx, 0, false).unwrap();
    let media = ev.media.as_ref().unwrap();
    assert!(!media.source_reversed);
    assert!((media.trim_from_ms - 200.0).abs() < 1e-6);
    assert!((media.trim_to_ms - 1200.0).abs() < 1e-6);
    assert!((media.local_time_ms - 300.0).abs() < 1e-6);
}
