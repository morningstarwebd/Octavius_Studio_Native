use ner_evaluation::types::*;
use ner_render_graph::*;
use std::collections::HashMap;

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
            recordly: None,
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
