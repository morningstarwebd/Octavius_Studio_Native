use ner_evaluation::types::*;
use ner_render_graph::*;
use std::collections::HashMap;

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
                recordly: None,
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
