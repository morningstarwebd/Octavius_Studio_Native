//! Build-error contract for the render graph.
//!
//! Two things the builder used to do were both wrong:
//!
//!   * a BETWEEN transition whose partner clip was missing PANICKED, which
//!     killed the live render worker outright;
//!   * an unknown transition kind silently degraded to a cross-dissolve, so
//!     the preview published a transition the user never chose.
//!
//! Both are typed errors now, and these tests pin them.

use ner_evaluation::types::{
    BlendMode, ClipType, EffectParams, EvaluatedClip, EvaluatedCompositing, EvaluatedEffect,
    EvaluatedFrame, EvaluatedTransform, MediaRef, PipelineStage, TechnologyFamily,
};
use ner_render_graph::types::{ColorSpace, RenderGraphBuildError};
use ner_render_graph::RenderGraphBuilder;
use std::collections::HashMap;

fn clip_with_transition(
    clip_id: &str,
    kind: Option<&str>,
    pair_clip_id: Option<&str>,
) -> EvaluatedClip {
    EvaluatedClip {
        clip_id: clip_id.to_string(),
        clip_type: ClipType::Video,
        visible: true,
        z_index: 1000,
        transform: EvaluatedTransform {
            x: 960.0,
            y: 540.0,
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
            blend_mode: BlendMode::Normal,
            blend_mode_param: None,
        },
        effects: vec![EvaluatedEffect {
            effect_id: "fx_1".to_string(),
            kind: "brightness".to_string(),
            params: EffectParams::default(),
            text: String::new(),
            order: 0,
            technology_family: TechnologyFamily::CssFilter,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
        }],
        crop: None,
        typography: None,
        shape: None,
        media: Some(MediaRef {
            src: "test://clip.mp4".to_string(),
            provider_key: "test://clip.mp4".to_string(),
            local_time_ms: 0.0,
            width: 1920.0,
            height: 1080.0,
            frame_blend: 0.0,
            time_interpolation: Default::default(),
            speed_changed: false,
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
        transition_kind: kind.map(|k| k.to_string()),
        transition_params: HashMap::new(),
        transition_pair_clip_id: pair_clip_id.map(|k| k.to_string()),
        transition_progress: 0.5,
        transition_is_incoming: false,
        recordly: None,
    }
}

fn frame_with(clips: Vec<EvaluatedClip>) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips,
        background_color: Some([0, 0, 0, 255]),
    }
}

fn build(frame: &EvaluatedFrame) -> Result<ner_render_graph::RenderGraph, RenderGraphBuildError> {
    RenderGraphBuilder::build(frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
}

#[test]
fn a_between_transition_without_its_partner_is_a_typed_error_not_a_panic() {
    // The clip claims to be part of a BETWEEN transition, but the partner
    // clip is not in the frame. The builder used to `panic!` here, which
    // killed the live render worker: the playback clock kept advancing while
    // nothing ever reached the preview ring.
    let frame = frame_with(vec![clip_with_transition(
        "clip_1",
        Some("cross-dissolve"),
        Some("clip_missing"),
    )]);

    let err = build(&frame).expect_err("a missing partner must not build a graph");
    match err {
        RenderGraphBuildError::MissingTransitionPair {
            expected_pair,
            missing_clip_id,
            frame_index,
            ..
        } => {
            assert_eq!(expected_pair, "clip_missing");
            assert_eq!(missing_clip_id, "clip_1");
            assert_eq!(frame_index, 30, "the error must carry the frame identity");
        }
        other => panic!("expected MissingTransitionPair, got {other:?}"),
    }
}

#[test]
fn an_unknown_transition_kind_is_a_typed_error_not_a_cross_dissolve() {
    // A kind the renderer does not know must NOT be silently rendered as a
    // cross-dissolve: the user would see a transition they never chose.
    let frame = frame_with(vec![clip_with_transition(
        "clip_1",
        Some("not-a-real-transition-kind"),
        None,
    )]);

    let err = build(&frame).expect_err("an unknown kind must not build a graph");
    match err {
        RenderGraphBuildError::UnsupportedTransitionKind { kind, .. } => {
            assert_eq!(kind, "not-a-real-transition-kind");
        }
        other => panic!("expected UnsupportedTransitionKind, got {other:?}"),
    }
}

#[test]
fn a_known_transition_kind_still_builds() {
    // The error paths must not break the normal ones.
    let frame = frame_with(vec![clip_with_transition(
        "clip_1",
        Some("cross-dissolve"),
        None,
    )]);
    let graph = build(&frame).expect("a known kind must build");
    assert!(!graph.nodes.is_empty());
}
