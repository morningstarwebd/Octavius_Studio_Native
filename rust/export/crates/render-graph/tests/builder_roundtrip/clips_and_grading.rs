use super::helpers::*;
use ner_evaluation::types::*;
use ner_render_graph::*;
use std::collections::HashMap;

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
            colormatte_color: Some([59, 130, 246, 255]),
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
            recordly: None,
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
            assert!((color[0] - 59.0 / 255.0).abs() < 0.01);
            assert!((color[1] - 130.0 / 255.0).abs() < 0.01);
            assert!((color[2] - 246.0 / 255.0).abs() < 0.01);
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
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
                recordly: None,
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
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
                recordly: None,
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
            recordly: None,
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
