use ner_evaluation::types::{
    AnimationKind, BlendMode, Bounds4, BoxShadow, ClipType, EffectParams, EvaluatedClip,
    EvaluatedCompositing, EvaluatedEffect, EvaluatedFrame, EvaluatedTransform, EvaluatedTypography,
    Glow, LayoutResult, LineMetric, MediaRef, PipelineStage, Point2D, Stroke, TechnologyFamily,
    TextGradient, WordAnimation, WordBox, WordLayout, LAYOUT_VERSION,
};
use ner_render_graph::*;
use std::collections::HashMap;

/// Helper: create a minimal EvaluatedFrame with a single video clip.
fn simple_video_frame() -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "clip_1".to_string(),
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
                params: EffectParams {
                    brightness: 0.2,
                    ..Default::default()
                },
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
                src: "runtime://sha256:abcdef".to_string(),
                provider_key: "runtime://sha256:abcdef".to_string(),
                local_time_ms: 500.0,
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
        }],
        background_color: Some([0, 0, 0, 255]),
    }
}

#[test]
fn test_builder_produces_valid_graph() {
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    // Should have: Media + Transform + EffectStack + Composite + Output = 5 nodes
    assert_eq!(
        graph.nodes.len(),
        5,
        "Expected 5 nodes for simple video clip"
    );
    assert_eq!(graph.frame_width, 1920);
    assert_eq!(graph.frame_height, 1080);
    assert_eq!(graph.output_node, "__node_5");

    // Validate the graph
    validate::validate(&graph).expect("Graph should be valid");
}

#[test]
fn test_builder_media_node_fields() {
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    // Find Media node
    let media_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Media { .. }))
        .expect("Should have a Media node");

    match media_node {
        RenderNode::Media {
            src,
            local_time_ms,
            width,
            height,
            ..
        } => {
            assert_eq!(src, "runtime://sha256:abcdef");
            assert!((*local_time_ms - 500.0).abs() < 0.001);
            assert!((*width - 1920.0).abs() < 0.001);
            assert!((*height - 1080.0).abs() < 0.001);
        }
        _ => panic!("Expected Media node"),
    }
}

#[test]
fn test_builder_transform_node_fields() {
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    let transform_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Transform { .. }))
        .expect("Should have a Transform node");

    match transform_node {
        RenderNode::Transform {
            x,
            y,
            scale_x,
            scale_y,
            rotate,
            anchor_x,
            anchor_y,
            flip_x,
            flip_y,
            ..
        } => {
            assert!((*x - 960.0).abs() < 0.001);
            assert!((*y - 540.0).abs() < 0.001);
            assert!((*scale_x - 1.0).abs() < 0.001);
            assert!((*scale_y - 1.0).abs() < 0.001);
            assert!((*rotate - 0.0).abs() < 0.001);
            assert!((*anchor_x - 0.5).abs() < 0.001);
            assert!((*anchor_y - 0.5).abs() < 0.001);
            assert!(!flip_x);
            assert!(!flip_y);
        }
        _ => panic!("Expected Transform node"),
    }
}

#[test]
fn test_builder_effect_stack_fields() {
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    let effect_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::EffectStack { .. }))
        .expect("Should have an EffectStack node");

    match effect_node {
        RenderNode::EffectStack { effects, .. } => {
            assert_eq!(effects.len(), 1);
            assert_eq!(effects[0].kind, "brightness");
            assert!((effects[0].params.brightness - 0.2).abs() < 0.001);
            assert_eq!(effects[0].pipeline_stage, PipelineStage::PreCrop);
        }
        _ => panic!("Expected EffectStack node"),
    }
}

#[test]
fn test_builder_composite_has_layers() {
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    let composite_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Composite { .. }))
        .expect("Should have a Composite node");

    match composite_node {
        RenderNode::Composite { layers, .. } => {
            assert_eq!(layers.len(), 1, "Should have 1 layer for single clip");
            assert_eq!(layers[0].blend_mode, BlendMode::Normal);
            assert!((layers[0].opacity - 1.0).abs() < 0.001);
            assert_eq!(layers[0].z_index, 1000);
        }
        _ => panic!("Expected Composite node"),
    }
}

#[test]
fn test_builder_output_node() {
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    let output_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Output { .. }))
        .expect("Should have an Output node");

    match output_node {
        RenderNode::Output { input, .. } => {
            // Input should point to the composite node
            assert_eq!(input.node_id, "__node_4");
        }
        _ => panic!("Expected Output node"),
    }
}

#[test]
fn test_builder_text_clip_preserves_words() {
    let frame = EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "text_1".to_string(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 2000,
            transform: EvaluatedTransform {
                x: 960.0,
                y: 540.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 0.0,
                height: 0.0,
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
                font_family: "Arial".to_string(),
                font_size: 48.0,
                font_weight: 700.0,
                color: "#ffffff".to_string(),
                text_align: "center".to_string(),
                background_color: Some("#000000".to_string()),
                background_opacity: 0.5,
                border_radius: 4.0,
                padding: 8.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".to_string(),
                text_transform: "none".to_string(),
                text_decoration: "none".to_string(),
                word_spacing: f64::NAN,
                word_break: "normal".to_string(),
                writing_mode: "horizontal-tb".to_string(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".to_string(),
                    x: 100.0,
                    y: 200.0,
                    width: 120.0,
                    height: 60.0,
                    is_active: true,
                    color: "#ffffff".to_string(),
                    opacity: 1.0,
                    font_size: 48.0,
                    font_weight: 700.0,
                    font_family: "Arial".to_string(),
                    background_color: Some("#000000".to_string()),
                    background_opacity: 0.5,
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
                    font_style: "normal".to_string(),
                    rotation: 0.0,
                    scale: 1.0,
                    offset_x: 0.0,
                    offset_y: 0.0,
                    skew_x_deg: 0.0,
                    skew_y_deg: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    blur: 0.0,
                    // Resolved box-model mirror of the background, exactly as
                    // a real evaluated word would carry (resolve_word_box
                    // forces a WordBox whenever a background is present).
                    word_box: Some(WordBox {
                        enabled: true,
                        color: [0, 0, 0, 255],
                        opacity: 0.5,
                        padding_x: 8.0,
                        padding_y: 8.0,
                        radius_tl: 4.0,
                        radius_tr: 4.0,
                        radius_bl: 4.0,
                        radius_br: 4.0,
                        blur: 0.0,
                        border: None,
                        shadow: None,
                        gradient: None,
                    }),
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
                    text_align: "center".to_string(),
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
                    line_metrics: vec![LineMetric {
                        line_index: 0,
                        height: 60.0,
                        width: 120.0,
                        start_x: 0.0,
                        start_y: 0.0,
                        word_count: 1,
                    }],
                    line_count: 1,
                    word_count: 1,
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
            track_type: "text".to_string(),
            track_order: 1,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
        background_color: Some([0, 0, 0, 255]),
    };

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    // Should have: Text + Composite + Output = 3 nodes
    assert_eq!(graph.nodes.len(), 3);

    let text_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Text { .. }))
        .expect("Should have a Text node");

    match text_node {
        RenderNode::Text { typography, .. } => {
            assert_eq!(typography.words.len(), 1);
            assert_eq!(typography.words[0].text, "Hello");
            assert_eq!(typography.font_size, 48.0);
            assert_eq!(typography.font_family, "Arial");
            assert_eq!(typography.background_color, Some("#000000".to_string()));
        }
        _ => panic!("Expected Text node"),
    }

    validate::validate(&graph).expect("Graph should be valid");
}

#[test]
fn test_builder_text_layer_dest_rect_matches_glyph_bounds() {
    // The render graph describes final scene geometry; raster scale is a
    // renderer concern (Round 5) and never touches `bounds`.
    // A text clip with a single word at (100, 200) 120x60, padding 20:
    // expected bbox = (80, 180)..(240, 280) and dest_rect must equal that.
    let frame = EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "text_dst".to_string(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 2000,
            transform: EvaluatedTransform {
                x: 960.0,
                y: 540.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 0.0,
                height: 0.0,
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
                font_family: "Arial".to_string(),
                font_size: 48.0,
                font_weight: 400.0,
                color: "#ffffff".to_string(),
                text_align: "left".to_string(),
                background_color: None,
                background_opacity: 1.0,
                border_radius: 0.0,
                padding: 0.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".to_string(),
                text_transform: "none".to_string(),
                text_decoration: "none".to_string(),
                word_spacing: f64::NAN,
                word_break: "normal".to_string(),
                writing_mode: "horizontal-tb".to_string(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".to_string(),
                    x: 100.0,
                    y: 200.0,
                    width: 120.0,
                    height: 60.0,
                    is_active: true,
                    color: "#ffffff".to_string(),
                    opacity: 1.0,
                    font_size: 48.0,
                    font_weight: 400.0,
                    font_family: "Arial".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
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
                    font_style: "normal".to_string(),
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
                    text_align: "left".to_string(),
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
                    line_metrics: vec![LineMetric {
                        line_index: 0,
                        height: 60.0,
                        width: 120.0,
                        start_x: 0.0,
                        start_y: 0.0,
                        word_count: 1,
                    }],
                    line_count: 1,
                    word_count: 1,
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
            track_type: "text".to_string(),
            track_order: 1,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
        background_color: Some([0, 0, 0, 255]),
    };

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    let text_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Text { .. }))
        .expect("text clip must produce a RenderNode::Text");
    let bounds = match text_node {
        RenderNode::Text { bounds, .. } => *bounds,
        _ => unreachable!(),
    };

    let composite = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::Composite { layers, .. } => Some(layers),
            _ => None,
        })
        .expect("graph must contain a Composite node");

    assert_eq!(composite.len(), 1, "single text clip â†’ single layer");
    let layer = &composite[0];
    let dest = layer.dest_rect.expect("text layer must carry a dest_rect");

    // dest_rect must equal the canonical bbox the executor rasterizes into
    // (bounds from the renderer's per-word block bounds, clamped to canvas).
    assert!(
        (dest.x - bounds.0).abs() < 1e-9,
        "dest.x {} != bounds.0 {}",
        dest.x,
        bounds.0
    );
    assert!(
        (dest.y - bounds.1).abs() < 1e-9,
        "dest.y {} != bounds.1 {}",
        dest.y,
        bounds.1
    );
    assert!(
        (dest.width - (bounds.2 - bounds.0)).abs() < 1e-9,
        "dest.width {} != bounds width {}",
        dest.width,
        bounds.2 - bounds.0
    );
    assert!(
        (dest.height - (bounds.3 - bounds.1)).abs() < 1e-9,
        "dest.height {} != bounds height {}",
        dest.height,
        bounds.3 - bounds.1
    );

    // Sanity: the word is CENTERED at (100,200) with size 120x60 and
    // font_size 48 (no box, no effects). The canonical block bounds expand
    // the top-left box (36,168,164,232) by font overhang + font_size/2 + 2
    // = 26px on every side → (10,142,190,258), so dest is (10,142,180,116).
    assert!((dest.x - 10.0).abs() < 1e-9);
    assert!((dest.y - 142.0).abs() < 1e-9);
    assert!((dest.width - 180.0).abs() < 1e-9);
    assert!((dest.height - 116.0).abs() < 1e-9);

    validate::validate(&graph).expect("Graph should be valid");
}

#[test]
fn test_builder_transformed_text_emits_transform_node() {
    // The transform contract is independent of raster scale (Round 5): scale_x
    // == clip.scale_x, pivot == anchor × base bbox.
    // A text clip with a non-identity clip-level block transform must emit a
    // Transform node consuming the Text node, parameterized exactly like the
    // media transform (v4 TRANSFORM_CONTRACT.md §2.1): output box = bbox ×
    // |scale|, pivot in output px = anchor × bbox (UNSCALED — the pivot is the
    // fixed point of scale/rotate), dest = bbox top-left + box.
    let frame = EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "text_xfrm".to_string(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 2000,
            transform: EvaluatedTransform {
                x: 960.0,
                y: 540.0,
                scale_x: 2.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 0.0,
                height: 0.0,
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
                font_family: "Arial".to_string(),
                font_size: 48.0,
                font_weight: 400.0,
                color: "#ffffff".to_string(),
                text_align: "left".to_string(),
                background_color: None,
                background_opacity: 1.0,
                border_radius: 0.0,
                padding: 0.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".to_string(),
                text_transform: "none".to_string(),
                text_decoration: "none".to_string(),
                word_spacing: f64::NAN,
                word_break: "normal".to_string(),
                writing_mode: "horizontal-tb".to_string(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".to_string(),
                    x: 100.0,
                    y: 200.0,
                    width: 120.0,
                    height: 60.0,
                    is_active: true,
                    color: "#ffffff".to_string(),
                    opacity: 1.0,
                    font_size: 48.0,
                    font_weight: 400.0,
                    font_family: "Arial".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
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
                    font_style: "normal".to_string(),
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
                    text_align: "left".to_string(),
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
                    line_metrics: vec![LineMetric {
                        line_index: 0,
                        height: 60.0,
                        width: 120.0,
                        start_x: 0.0,
                        start_y: 0.0,
                        word_count: 1,
                    }],
                    line_count: 1,
                    word_count: 1,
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
            track_type: "text".to_string(),
            track_order: 1,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
        background_color: Some([0, 0, 0, 255]),
    };

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    // Text + Transform + Composite + Output = 4 nodes.
    assert_eq!(
        graph.nodes.len(),
        4,
        "transformed text clip must add a Transform node"
    );

    let text_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Text { .. }))
        .expect("text clip must produce a RenderNode::Text");
    let (text_id, bounds) = match text_node {
        RenderNode::Text {
            node_id, bounds, ..
        } => (node_id.clone(), *bounds),
        _ => unreachable!(),
    };
    let bw = bounds.2 - bounds.0;
    let bh = bounds.3 - bounds.1;

    let transform_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Transform { .. }))
        .expect("transformed text clip must emit a RenderNode::Transform");
    match transform_node {
        RenderNode::Transform {
            node_id,
            input,
            x,
            y,
            scale_x,
            scale_y,
            rotate,
            anchor_x,
            anchor_y,
            flip_x,
            flip_y,
            source_width,
            source_height,
        } => {
            assert_eq!(
                input.node_id, text_id,
                "Transform must consume the Text node"
            );
            // Output-window = content-corner AABB (DOM parity, mirrors the CPU
            // composite_block_transform). scale_x=2 about the centered pivot:
            // min_x = (0 − bw/2)·2 = −bw, so the pivot inside the window =
            // −min_x = bw (= the window's center, out_w/2). The pivot stays
            // the fixed point `anchor × bbox` in CONTENT space; expressed in
            // output pixel space it sits at −min_x. scale_y=1 with centered
            // anchor: min_y = 0 → pivot y unchanged (0.5·bh).
            assert!(
                (*x - bw).abs() < 1e-6,
                "pivot x {} != bw (window center at scale_x=2, centered anchor), bw={}",
                x,
                bw
            );
            assert!(
                (*y - 0.5 * bh).abs() < 1e-6,
                "pivot y {} != 0.5×bh (min_y=0 at scale_y=1, centered anchor), bh={}",
                y,
                bh
            );
            assert!((*scale_x - 2.0).abs() < 1e-9);
            assert!((*scale_y - 1.0).abs() < 1e-9);
            assert!((*rotate - 0.0).abs() < 1e-9);
            assert!((*anchor_x - 0.5).abs() < 1e-9);
            assert!((*anchor_y - 0.5).abs() < 1e-9);
            assert!(!flip_x && !flip_y);
            assert!(
                (*source_width as f64 - bw).abs() < 1e-6,
                "source_width must be the raster bbox width"
            );
            assert!((*source_height as f64 - bh).abs() < 1e-6);
            let _ = node_id;
        }
        _ => panic!("Expected Transform node"),
    }

    // Composite layer dest = the transformed content's AABB on the canvas:
    // top-left = bounds.0 + min_x (scale expansion about the centered pivot
    // extends bw/2 to the left) and size = bbox × scale.
    let composite = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::Composite { layers, .. } => Some(layers),
            _ => None,
        })
        .expect("graph must contain a Composite node");
    let layer = &composite[0];
    let dest = layer.dest_rect.expect("text layer must carry a dest_rect");
    assert!(
        (dest.x - (bounds.0 - bw * 0.5)).abs() < 1e-9,
        "dest.x {} != bounds.0 - min_x offset",
        dest.x
    );
    assert!((dest.y - bounds.1).abs() < 1e-9);
    assert!(
        (dest.width - bw * 2.0).abs() < 1e-9,
        "dest.width must be bbox × scale"
    );
    assert!((dest.height - bh).abs() < 1e-9);

    validate::validate(&graph).expect("Graph should be valid");
}

#[test]
fn test_builder_colormatte_clip() {
    let frame = EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "matte_1".to_string(),
            clip_type: ClipType::ColorMatte,
            visible: true,
            z_index: 500,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 0.0,
                height: 0.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 0.8,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: None,
            shape: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: true,
            colormatte_color: Some([255, 0, 0, 255]),
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
        background_color: Some([0, 0, 0, 255]),
    };

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    let matte_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::SolidColor { .. }))
        .expect("Should have a SolidColor node");

    match matte_node {
        RenderNode::SolidColor { color, .. } => {
            assert!((color[0] - 1.0).abs() < 0.01);
            assert!((color[1] - 0.0).abs() < 0.01);
            assert!((color[2] - 0.0).abs() < 0.01);
            assert!((color[3] - 0.8).abs() < 0.01); // opacity scaled
        }
        _ => panic!("Expected SolidColor node"),
    }

    validate::validate(&graph).expect("Graph should be valid");
}

#[test]
fn test_builder_invisible_clip_skipped() {
    let frame = EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![
            // Visible clip
            EvaluatedClip {
                clip_id: "visible".to_string(),
                clip_type: ClipType::Video,
                visible: true,
                z_index: 1000,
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
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                shape: None,
                media: Some(MediaRef {
                    src: "vid.mp4".to_string(),
                    provider_key: "vid.mp4".to_string(),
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
            },
            // Invisible clip should be skipped
            EvaluatedClip {
                clip_id: "invisible".to_string(),
                clip_type: ClipType::Video,
                visible: false,
                z_index: 1000,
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
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                shape: None,
                media: Some(MediaRef {
                    src: "vid2.mp4".to_string(),
                    provider_key: "vid2.mp4".to_string(),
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
            },
        ],
        background_color: Some([0, 0, 0, 255]),
    };

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    // Should only have 1 clip's worth of nodes + Composite + Output
    let media_count = graph
        .nodes
        .iter()
        .filter(|n| matches!(n, RenderNode::Media { .. }))
        .count();
    assert_eq!(
        media_count, 1,
        "Only one visible clip should produce a Media node"
    );

    validate::validate(&graph).expect("Graph should be valid");
}

#[test]
fn test_validator_rejects_missing_output() {
    let graph = RenderGraph {
        nodes: vec![RenderNode::Media {
            node_id: "media_1".to_string(),
            src: "test.mp4".to_string(),
            provider_key: "test.mp4".to_string(),
            local_time_ms: 0.0,
            width: 1920.0,
            height: 1080.0,
        }],
        output_node: "nonexistent".to_string(),
        frame_width: 1920,
        frame_height: 1080,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    };

    let result = validate::validate(&graph);
    assert!(
        result.is_err(),
        "Should reject graph with missing output node"
    );
}

#[test]
fn test_validator_rejects_nan() {
    let graph = RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "media_1".to_string(),
                src: "test.mp4".to_string(),
                provider_key: "test.mp4".to_string(),
                local_time_ms: f64::NAN,
                width: 1920.0,
                height: 1080.0,
            },
            RenderNode::Output {
                node_id: "out".to_string(),
                input: Port::new("media_1"),
            },
        ],
        output_node: "out".to_string(),
        frame_width: 1920,
        frame_height: 1080,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    };

    let result = validate::validate(&graph);
    assert!(result.is_err(), "Should reject graph with NaN value");
}

#[test]
fn test_validator_rejects_duplicate_id() {
    let graph = RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "same_id".to_string(),
                src: "a.mp4".to_string(),
                provider_key: "a.mp4".to_string(),
                local_time_ms: 0.0,
                width: 100.0,
                height: 100.0,
            },
            RenderNode::Media {
                node_id: "same_id".to_string(),
                src: "b.mp4".to_string(),
                provider_key: "b.mp4".to_string(),
                local_time_ms: 0.0,
                width: 100.0,
                height: 100.0,
            },
            RenderNode::Output {
                node_id: "out".to_string(),
                input: Port::new("same_id"),
            },
        ],
        output_node: "out".to_string(),
        frame_width: 1920,
        frame_height: 1080,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    };

    let result = validate::validate(&graph);
    assert!(
        result.is_err(),
        "Should reject graph with duplicate node ID"
    );
}

#[test]
fn test_builder_caption_clip_preserves_every_field() {
    // The render graph carries final scene geometry; raster scale is a renderer
    // concern (Round 5) and does not affect these assertions.
    // A caption clip carrying the FULL canonical typography surface:
    // style extras (shadow/stroke/gradient/glow), per-word overrides, and
    // per-word animation. Every value must survive EvaluatedTypography â†’
    // RenderNode::Text verbatim â€” the diagnostics (Phase 2) compare against
    // exactly this carrier, so a drop here would show up as a loss.
    let shadow = BoxShadow {
        x: 3.0,
        y: 4.0,
        blur: 8.0,
        color: [0, 0, 0, 128],
    };
    let stroke = Stroke {
        width: 2.5,
        color: [255, 0, 0, 255],
    };
    let gradient = TextGradient {
        kind: "linear".to_string(),
        angle: 45.0,
        stops: vec![(-1.0, [0, 255, 0, 255]), (1.0, [255, 0, 255, 255])],
    };
    let glow = Glow {
        amount: 0.8,
        radius: 12.0,
        color: [255, 255, 0, 255],
    };

    let frame = EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "caption_1".to_string(),
            clip_type: ClipType::Caption,
            visible: true,
            z_index: 3000,
            transform: EvaluatedTransform {
                x: 960.0,
                y: 900.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 0.0,
                height: 0.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 0.9,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: Some(EvaluatedTypography {
                font_family: "Kalam".to_string(),
                font_size: 56.0,
                font_weight: 700.0,
                color: "#ffee00".to_string(),
                text_align: "left".to_string(),
                background_color: Some("#101418".to_string()),
                background_opacity: 0.85,
                border_radius: 6.0,
                padding: 12.0,
                box_shadow: Some(shadow),
                stroke: Some(stroke),
                text_gradient: Some(gradient.clone()),
                glow: Some(glow),
                letter_spacing: 1.5,
                line_height: 72.0,
                font_style: "normal".to_string(),
                text_transform: "uppercase".to_string(),
                text_decoration: "none".to_string(),
                word_spacing: 2.0,
                word_break: "normal".to_string(),
                writing_mode: "horizontal-tb".to_string(),
                max_width: 1800.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".to_string(),
                    x: 100.0,
                    y: 880.0,
                    width: 140.0,
                    height: 64.0,
                    is_active: true,
                    color: "#ffee00".to_string(),
                    opacity: 1.0,
                    font_size: 56.0,
                    font_weight: 700.0,
                    font_family: "Kalam".to_string(),
                    background_color: Some("#101418".to_string()),
                    background_opacity: 0.85,
                    color_override: Some([255, 0, 255, 255]),
                    opacity_override: Some(0.5),
                    font_size_override: Some(72.0),
                    font_weight_override: Some(300.0),
                    font_family_override: Some("Inter".to_string()),
                    background_color_override: Some("#0000ff".to_string()),
                    background_opacity_override: Some(0.25),
                    animation: Some(WordAnimation {
                        kind: AnimationKind::Karaoke,
                        delay_ms: 100.0,
                        duration_ms: 500.0,
                        order: 2,
                    }),
                    anim_opacity: 0.6,
                    anim_offset_x: 10.0,
                    anim_offset_y: -5.0,
                    anim_scale: 1.1,
                    anim_rotation: 0.0,
                    font_style: "normal".to_string(),
                    rotation: 0.0,
                    scale: 1.0,
                    offset_x: 0.0,
                    offset_y: 0.0,
                    skew_x_deg: 0.0,
                    skew_y_deg: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    blur: 0.0,
                    // Resolved box-model mirror of the background (see the
                    // Text fixture above): evaluated words always carry a box.
                    word_box: Some(WordBox {
                        enabled: true,
                        color: [16, 20, 24, 255],
                        opacity: 0.85,
                        padding_x: 0.0,
                        padding_y: 0.0,
                        radius_tl: 0.0,
                        radius_tr: 0.0,
                        radius_bl: 0.0,
                        radius_br: 0.0,
                        blur: 0.0,
                        border: None,
                        shadow: None,
                        gradient: None,
                    }),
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
                    text_align: "center".to_string(),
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
                    line_metrics: vec![LineMetric {
                        line_index: 0,
                        height: 60.0,
                        width: 120.0,
                        start_x: 0.0,
                        start_y: 0.0,
                        word_count: 1,
                    }],
                    line_count: 1,
                    word_count: 1,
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
            track_type: "caption".to_string(),
            track_order: 1,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
        background_color: Some([0, 0, 0, 255]),
    };

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    let text_node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Text { .. }))
        .expect("caption clip must produce a RenderNode::Text");

    match text_node {
        RenderNode::Text {
            node_id,
            typography,
            position_x,
            position_y,
            opacity,
            bounds,
            ..
        } => {
            assert!(!node_id.is_empty(), "text node must have an id");

            // Style extras must survive verbatim (on the EvaluatedTypography).
            assert_eq!(typography.font_family, "Kalam");
            assert!((typography.font_size - 56.0).abs() < 1e-9);
            assert_eq!(typography.box_shadow, Some(shadow));
            assert_eq!(typography.stroke, Some(stroke));
            assert_eq!(typography.text_gradient, Some(gradient.clone()));
            assert_eq!(typography.glow, Some(glow));
            assert_eq!(typography.text_transform, "uppercase");
            assert!((typography.letter_spacing - 1.5).abs() < 1e-9);
            assert_eq!(typography.background_color, Some("#101418".to_string()));

            // Per-word carrier must survive verbatim, including overrides and
            // the animation struct (all 4 fields).
            assert_eq!(typography.words.len(), 1);
            let w = &typography.words[0];
            assert_eq!(w.text, "Hello");
            assert_eq!(w.color_override, Some([255, 0, 255, 255]));
            assert_eq!(w.opacity_override, Some(0.5));
            assert_eq!(w.font_size_override, Some(72.0));
            assert_eq!(w.font_weight_override, Some(300.0));
            assert_eq!(w.font_family_override, Some("Inter".to_string()));
            assert_eq!(w.background_color_override, Some("#0000ff".to_string()));
            assert_eq!(w.background_opacity_override, Some(0.25));
            assert_eq!(
                w.animation,
                Some(WordAnimation {
                    kind: AnimationKind::Karaoke,
                    delay_ms: 100.0,
                    duration_ms: 500.0,
                    order: 2
                })
            );
            assert!((w.anim_opacity - 0.6).abs() < 1e-9);
            assert!((w.anim_offset_x - 10.0).abs() < 1e-9);
            assert!((w.anim_offset_y - (-5.0)).abs() < 1e-9);
            assert!((w.anim_scale - 1.1).abs() < 1e-9);

            // Position/opacity wiring.
            assert!((*position_x - 960.0).abs() < 1e-9);
            assert!((*position_y - 900.0).abs() < 1e-9);
            assert!((*opacity - 0.9).abs() < 1e-9);

            // Bounds must be finite (unclamped content box: at a Top-style
            // position the box may extend beyond the canvas — the composite
            // clips, matching the DOM preview).
            let (x0, y0, x1, y1) = *bounds;
            assert!(x1 > x0 && y1 > y0);
            assert!(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite());
        }
        _ => panic!("Expected Text node"),
    }

    validate::validate(&graph).expect("Graph should be valid");
}

#[test]
fn test_builder_inserts_grading_node_only_when_enabled() {
    // Disabled (default): no GlobalGrading node, graph shape stays 5 nodes.
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    assert!(
        !graph
            .nodes
            .iter()
            .any(|n| matches!(n, RenderNode::GlobalGrading { .. })),
        "disabled grading must not add a node to the graph"
    );
    assert_eq!(
        graph.nodes.len(),
        5,
        "disabled grading leaves the graph shape unchanged"
    );

    // Enabled: a GlobalGrading node is inserted between Composite and Output.
    let mut enabled_frame = simple_video_frame();
    enabled_frame.global_grading.enabled = true;
    enabled_frame.global_grading.exposure = 0.5;
    let graph = RenderGraphBuilder::build(
        &enabled_frame,
        1920,
        1080,
        [0.0, 0.0, 0.0, 1.0],
        ColorSpace::Srgb,
    )
    .unwrap();
    assert_eq!(
        graph.nodes.len(),
        6,
        "enabled grading adds exactly one node"
    );

    let output = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::Output { node_id, input } => Some((node_id.clone(), input.node_id.clone())),
            _ => None,
        })
        .expect("graph must contain an Output node");
    let (grading_id, grading_input) = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::GlobalGrading {
                node_id,
                input,
                params,
            } => {
                assert!(
                    params.enabled,
                    "inserted grading node must carry enabled params"
                );
                Some((node_id.clone(), input.node_id.clone()))
            }
            _ => None,
        })
        .expect("enabled grading must produce a GlobalGrading node");

    // Output feeds from the grading node, which feeds from the composite node.
    assert_eq!(output.1, grading_id, "Output must consume the grading node");
    let composite_id = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::Composite { node_id, .. } => Some(node_id.clone()),
            _ => None,
        })
        .expect("graph must contain a Composite node");
    assert_eq!(
        grading_input, composite_id,
        "GlobalGrading must consume the Composite node"
    );
}

#[test]
fn test_text_transform_params_base_scale() {
    // Transform-node math (Round 5): output box = base × |clip_scale|, and the
    // node scale equals the clip scale. SSAA is NOT in the graph, so there is no
    // `raster_scale` divider here.
    let base_w = 387.0;
    let base_h = 258.0;
    let (bw, bh, sx, sy) =
        ner_render_graph::builder::text_transform_params(base_w, base_h, 0.85, 0.85);
    assert!((bw - base_w * 0.85).abs() < 1e-9, "out_w {}", bw);
    assert!((bh - base_h * 0.85).abs() < 1e-9, "out_h {}", bh);
    assert!((sx - 0.85).abs() < 1e-9, "scale_x {}", sx);
    assert!((sy - 0.85).abs() < 1e-9, "scale_y {}", sy);
}

#[test]
fn test_build_graph_bounds_independent_of_raster_scale() {
    // Architectural guard (Round 5): raster scale is a RENDERER concern. The
    // render graph's `bounds` must be byte-identical regardless of
    // `NER_RASTER_SCALE` — if anyone later reintroduces supersampling into graph
    // construction this test fails immediately.
    let build_bounds = || -> (f64, f64, f64, f64) {
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 1000.0,
            frame_index: 30,
            clips: vec![EvaluatedClip {
                clip_id: "text_rs".to_string(),
                clip_type: ClipType::Text,
                visible: true,
                z_index: 2000,
                transform: EvaluatedTransform {
                    x: 960.0,
                    y: 540.0,
                    scale_x: 0.8,
                    scale_y: 0.8,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    width: 0.0,
                    height: 0.0,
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
                    font_family: "Arial".to_string(),
                    font_size: 48.0,
                    font_weight: 400.0,
                    color: "#ffffff".to_string(),
                    text_align: "left".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
                    border_radius: 0.0,
                    padding: 0.0,
                    box_shadow: None,
                    stroke: None,
                    text_gradient: None,
                    glow: None,
                    letter_spacing: f64::NAN,
                    line_height: f64::NAN,
                    font_style: "normal".to_string(),
                    text_transform: "none".to_string(),
                    text_decoration: "none".to_string(),
                    word_spacing: f64::NAN,
                    word_break: "normal".to_string(),
                    writing_mode: "horizontal-tb".to_string(),
                    max_width: 0.0,
                    stroke_layers: vec![],
                    glow_layers: vec![],
                    shadow_layers: vec![],
                    glyph_shadow_layers: vec![],
                    outline_layers: vec![],
                    background_gradient: None,
                    words: vec![WordLayout {
                        text: "Hi".to_string(),
                        x: 100.0,
                        y: 200.0,
                        width: 120.0,
                        height: 60.0,
                        is_active: true,
                        color: "#ffffff".to_string(),
                        opacity: 1.0,
                        font_size: 48.0,
                        font_weight: 400.0,
                        font_family: "Arial".to_string(),
                        background_color: None,
                        background_opacity: 1.0,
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
                        font_style: "normal".to_string(),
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
                        text_align: "left".to_string(),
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
                        line_metrics: vec![LineMetric {
                            line_index: 0,
                            height: 60.0,
                            width: 120.0,
                            start_x: 0.0,
                            start_y: 0.0,
                            word_count: 1,
                        }],
                        line_count: 1,
                        word_count: 1,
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
                track_type: "text".to_string(),
                track_order: 1,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        };

        let graph =
            RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
                .unwrap();
        let node = graph
            .nodes
            .iter()
            .find(|n| matches!(n, RenderNode::Text { .. }))
            .expect("text node present");
        if let RenderNode::Text { bounds, .. } = node {
            *bounds
        } else {
            unreachable!()
        }
    };

    std::env::set_var("NER_RASTER_SCALE", "1");
    let b1 = build_bounds();
    std::env::set_var("NER_RASTER_SCALE", "2");
    let b2 = build_bounds();
    std::env::set_var("NER_RASTER_SCALE", "1");
    assert_eq!(b1, b2, "graph bounds must not depend on raster_scale");
}

// ── Phase D4: renderer-input invariant (no re-synthesis) ─────────────────────

/// Minimal evaluated text frame used by the D4 invariant tests.
fn d4_text_frame() -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "text_d4".to_string(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 2000,
            transform: EvaluatedTransform {
                x: 960.0,
                y: 540.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 0.0,
                height: 0.0,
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
                font_family: "Arial".to_string(),
                font_size: 48.0,
                font_weight: 400.0,
                color: "#ffffff".to_string(),
                text_align: "left".to_string(),
                background_color: None,
                background_opacity: 1.0,
                border_radius: 0.0,
                padding: 0.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".to_string(),
                text_transform: "none".to_string(),
                text_decoration: "none".to_string(),
                word_spacing: f64::NAN,
                word_break: "normal".to_string(),
                writing_mode: "horizontal-tb".to_string(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".to_string(),
                    x: 100.0,
                    y: 200.0,
                    width: 120.0,
                    height: 60.0,
                    is_active: true,
                    color: "#ffffff".to_string(),
                    opacity: 1.0,
                    font_size: 48.0,
                    font_weight: 400.0,
                    font_family: "Arial".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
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
                    font_style: "normal".to_string(),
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
                    text_align: "left".to_string(),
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
                    line_metrics: vec![],
                    line_count: 0,
                    word_count: 1,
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
            track_type: "text".to_string(),
            track_order: 1,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
        background_color: Some([0, 0, 0, 255]),
    }
}

fn d4_drift_node(
    mut nodes: Vec<RenderNode>,
    mutate: impl FnOnce(&mut RenderNode),
) -> Vec<RenderNode> {
    let idx = nodes
        .iter()
        .position(|n| matches!(n, RenderNode::Text { .. }))
        .expect("text node present");
    mutate(&mut nodes[idx]);
    nodes
}

#[test]
fn test_renderer_input_invariant_passes_for_verbatim_graph() {
    // The graph the builder produced (which already self-asserts in build())
    // must match the evaluated frame verbatim — the invariant's positive path.
    let frame = d4_text_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    validate::validate_renderer_input(&graph.nodes, &frame)
        .expect("verbatim graph must not drift from the evaluated IR");
    ner_render_graph::builder::assert_renderer_input_matches_ir(&graph.nodes, &frame);
}

#[test]
#[should_panic(expected = "[RENDERER_INPUT]")]
fn test_renderer_input_invariant_panics_on_field_drift() {
    // If anything edits/re-synthesises a typography field on the Text node,
    // the assert must fail with the [RENDERER_INPUT] diagnostic.
    let frame = d4_text_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let nodes = d4_drift_node(graph.nodes.clone(), |node| {
        if let RenderNode::Text { typography, .. } = node {
            typography.font_size = 999.0;
        }
    });
    ner_render_graph::builder::assert_renderer_input_matches_ir(&nodes, &frame);
}

#[test]
fn test_renderer_input_invariant_reports_drifted_field_and_node() {
    // The structured error must name the node, the clip and the diverging field
    // so drift points straight at the culprit (renderer=edited value).
    let frame = d4_text_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let nodes = d4_drift_node(graph.nodes.clone(), |node| {
        if let RenderNode::Text { typography, .. } = node {
            typography.color = "#112233".to_string();
        }
    });
    match validate::validate_renderer_input(&nodes, &frame) {
        Err(validate::RenderGraphValidationError::RendererInputDrift {
            node_id,
            clip_id,
            drifted_fields,
            missing_source_clip,
        }) => {
            assert!(!node_id.is_empty());
            assert_eq!(clip_id, "text_d4");
            assert!(!missing_source_clip);
            assert!(
                drifted_fields
                    .iter()
                    .any(|f| f.starts_with("color:") && f.contains("#112233")),
                "drift report must name the color field: {:?}",
                drifted_fields
            );
        }
        other => panic!("expected RendererInputDrift, got {:?}", other),
    }
}

#[test]
fn test_renderer_input_invariant_reports_orphaned_text_node() {
    // A Text node whose clip_id no longer matches any evaluated clip is an
    // orphaned renderer input — must be reported with missing_source_clip.
    let frame = d4_text_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let nodes = d4_drift_node(graph.nodes.clone(), |node| {
        if let RenderNode::Text { clip_id, .. } = node {
            *clip_id = "no_such_clip".to_string();
        }
    });
    match validate::validate_renderer_input(&nodes, &frame) {
        Err(validate::RenderGraphValidationError::RendererInputDrift {
            missing_source_clip,
            ..
        }) => {
            assert!(
                missing_source_clip,
                "orphaned node must be flagged as missing source clip"
            );
        }
        other => panic!(
            "expected RendererInputDrift (missing source), got {:?}",
            other
        ),
    }
}

/// Minimal plain-video clip for the dissolve/composite-contract tests.
fn dissolve_clip(
    clip_id: &str,
    src: &str,
    z_index: i32,
    track_order: u32,
    transition_opacity: f64,
    additive_blend: bool,
) -> EvaluatedClip {
    EvaluatedClip {
        clip_id: clip_id.to_string(),
        clip_type: ClipType::Video,
        visible: true,
        z_index,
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
        effects: vec![],
        crop: None,
        typography: None,
        shape: None,
        media: Some(MediaRef {
            src: src.to_string(),
            provider_key: src.to_string(),
            local_time_ms: 100.0,
            width: 1920.0,
            height: 1080.0,
            frame_blend: 0.0,
            source_reversed: false,
            trim_from_ms: 0.0,
            trim_to_ms: 0.0,
        }),
        transition_opacity,
        additive_blend,
        is_adjustment: false,
        is_colormatte: false,
        colormatte_color: None,
        merged_clip_data: None,
        track_type: "video".to_string(),
        track_order,
        masks: vec![],
        transition_kind: None,
        transition_params: HashMap::new(),
        transition_pair_clip_id: None,
        transition_progress: 0.0,
        transition_is_incoming: false,
    }
}

fn dissolve_frame(clips: Vec<EvaluatedClip>) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 9500.0,
        frame_index: 285,
        clips,
        background_color: Some([0, 0, 0, 255]),
    }
}

fn composite_layers(graph: &RenderGraph) -> &[CompositeLayer] {
    match graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Composite { .. }))
    {
        Some(RenderNode::Composite { layers, .. }) => layers,
        _ => panic!("expected a Composite node"),
    }
}

#[test]
fn additive_dissolve_seed_is_outgoing_even_when_incoming_is_listed_first() {
    // Same track => identical z_index (track_order * 1000). The incoming
    // additive layer is listed FIRST here — the adversarial insertion order
    // the old stability-preserving sort would have captured as the opaque
    // seed. The composite contract demands the OUTGOING clip be the seed.
    let incoming = dissolve_clip("in", "runtime://sha256:same", 1000, 0, 0.5, true);
    let outgoing = dissolve_clip("out", "runtime://sha256:same", 1000, 0, 1.0, false);
    let frame = dissolve_frame(vec![incoming, outgoing]);

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    validate::validate(&graph).expect("graph must remain valid");

    let layers = composite_layers(&graph);
    assert!(layers.len() >= 2, "both dissolve sides must be present");
    assert!(
        matches!(layers[0].blend_mode, BlendMode::Normal),
        "the SEED (index 0) must be the outgoing clip, never the additive incoming"
    );
    let incoming_layer = layers
        .iter()
        .find(|l| matches!(l.blend_mode, BlendMode::LinearDodge))
        .expect("incoming additive side must composite with LinearDodge");
    assert!(
        (incoming_layer.opacity - 0.5).abs() < 1e-9,
        "incoming opacity must carry the transition progress, got {}",
        incoming_layer.opacity
    );
}

#[test]
fn unrelated_same_band_layers_keep_insertion_order() {
    // Two plain (rank 0) clips on one track collide on z_index. The ordering
    // tiebreaker must NOT disturb their prior stable ordering.
    let mut a = dissolve_clip("a", "runtime://sha256:a", 1000, 0, 1.0, false);
    a.compositing.opacity = 1.0;
    let mut b = dissolve_clip("b", "runtime://sha256:b", 1000, 0, 1.0, false);
    b.compositing.opacity = 0.7;
    let frame = dissolve_frame(vec![a, b]);

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let layers = composite_layers(&graph);
    assert_eq!(layers.len(), 2);
    assert!(
        (layers[0].opacity - 1.0).abs() < 1e-9,
        "first-inserted same-band layer must stay at index 0"
    );
    assert!(
        (layers[1].opacity - 0.7).abs() < 1e-9,
        "second-inserted same-band layer must stay at index 1"
    );
}

#[test]
fn empty_scene_composites_background_instead_of_failing_validation() {
    // A zero-layer Composite used to fail graph validation and drop the whole
    // frame to the CPU fallback. An empty scene must instead seed one
    // full-canvas background SolidColor layer.
    let frame = dissolve_frame(vec![]);
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.1, 0.2, 0.3, 1.0], ColorSpace::Srgb)
            .unwrap();
    validate::validate(&graph).expect("an empty scene must still produce a valid graph");

    let layers = composite_layers(&graph);
    assert_eq!(
        layers.len(),
        1,
        "empty scene must seed exactly the background layer"
    );

    let (color, width, height) = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::SolidColor {
                color,
                width,
                height,
                ..
            } => Some((*color, *width, *height)),
            _ => None,
        })
        .expect("background SolidColor node must exist");
    assert!((color[0] - 0.1).abs() < 1e-6);
    assert_eq!(width, 1920.0);
    assert_eq!(height, 1080.0);
}
