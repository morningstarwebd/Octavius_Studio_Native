use std::collections::HashMap;
use std::sync::Arc;

use super::helpers::*;
use ner_decoder::{FrameProvider, VideoFrame};
use ner_evaluation::types::{
    BlendMode, Bounds4, ClipType, EffectParams, EvaluatedClip, EvaluatedCompositing,
    EvaluatedEffect, EvaluatedFrame, EvaluatedTransform, EvaluatedTypography, LayoutResult,
    MediaRef, PipelineStage, Point2D, TechnologyFamily, WordLayout, LAYOUT_VERSION,
};
use ner_gpu::{GpuDevice, RenderGraphExecutor};
use ner_render_graph::types::{
    AlphaMode, ColorSpace, CompositeLayer, MaskParams, MaskShape, Port, RenderGraph, RenderNode,
};
use ner_renderer::RenderedFrame;

#[test]
fn parity_cpu_text_renders_glyphs() {
    let w = 64u32;
    let h = 64u32;
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![EvaluatedClip {
            clip_id: "t".into(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.0,
                anchor_y: 0.0,
                width: w as f64,
                height: h as f64,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: Some(EvaluatedTypography {
                font_family: "Arial".into(),
                font_size: 24.0,
                font_weight: 400.0,
                color: "#ffffff".into(),
                text_align: "left".into(),
                background_color: None,
                background_opacity: 0.0,
                border_radius: 0.0,
                padding: 0.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".into(),
                text_transform: "none".into(),
                text_decoration: "none".into(),
                word_spacing: f64::NAN,
                word_break: "normal".into(),
                writing_mode: "horizontal-tb".into(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".into(),
                    x: 4.0,
                    y: 32.0,
                    width: 50.0,
                    height: 20.0,
                    is_active: true,
                    color: "#ffffff".into(),
                    opacity: 1.0,
                    font_size: 24.0,
                    font_weight: 400.0,
                    font_family: "Arial".into(),
                    background_color: None,
                    background_opacity: 0.0,
                    color_override: None,
                    opacity_override: None,
                    font_size_override: None,
                    font_weight_override: None,
                    font_family_override: None,
                    background_color_override: None,
                    background_opacity_override: None,
                    animation: None,
                    anim_opacity: 1.0,
                    anim_offset_x: 0.0,
                    anim_offset_y: 0.0,
                    anim_scale: 1.0,
                    anim_rotation: 0.0,
                    font_style: "normal".into(),
                    rotation: 0.0,
                    scale: 1.0,
                    offset_x: 0.0,
                    offset_y: 0.0,
                    skew_x_deg: 0.0,
                    skew_y_deg: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    blur: 0.0,
                    word_box: None,
                    underline: false,
                    strikethrough: false,
                    word_shadow: None,
                    word_glow: None,
                    word_stroke: None,
                    outline: None,
                    word_gradient: None,
                    decoration_override: None,
                    index: 0,
                    line_index: 0,
                    position_in_line: 0,
                    line_word_count: 1,
                    start_ms: 0.0,
                    end_ms: f64::MAX,
                    is_appeared: true,
                    is_keyword: false,
                    is_power: false,
                    text_align: "center".into(),
                    anim_blur: 0.0,
                }],
                canonical_words: None,
                dynamic: None,
                layout: LayoutResult {
                    version: LAYOUT_VERSION,
                    box_width: 0.0,
                    box_height: 0.0,
                    baseline: 0.0,
                    content_bounds: Bounds4 {
                        x0: 0.0,
                        y0: 0.0,
                        x1: 0.0,
                        y1: 0.0,
                    },
                    pivot: Point2D { x: 0.0, y: 0.0 },
                    line_metrics: Vec::new(),
                    line_count: 0,
                    word_count: 0,
                    word_behavior: "plain".to_string(),
                    layout_hash: String::new(),
                },

                caption_group_box: None,
            }),
            shape: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            merged_clip_data: None,
            track_type: String::new(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
            recordly: None,
        }],
    };
    let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    let result = renderer.render_frame(&frame, &providers).unwrap();
    // Verify output is non-zero â€” text was rendered (even without loaded font, fallback renders colored rectangles)
    let mut non_zero = 0u32;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            non_zero += 1;
        }
    }
    assert!(
        non_zero > 0,
        "CPU text should produce non-zero pixels (fallback rects or glyphs)"
    );
}
