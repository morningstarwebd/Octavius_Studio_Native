use ner_evaluation::types::*;
use ner_render_graph::*;
use std::collections::HashMap;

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
fn release_0_3_text_effect_order_conformance() {
    // Approved R0-B1 semantics: text effects run in SOURCE space on the
    // rasterized block, then the block transform (mirrors the media arm).
    // Previously the transformed-text arm wired Text -> Transform ->
    // EffectStack while the identity arm wired Text -> EffectStack.
    let frame = EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 1000.0,
        frame_index: 30,
        clips: vec![EvaluatedClip {
            clip_id: "text_order".to_string(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 2000,
            transform: EvaluatedTransform {
                x: 960.0,
                y: 540.0,
                scale_x: 2.0,
                scale_y: 2.0,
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
            effects: vec![EvaluatedEffect {
                effect_id: "fx_text".to_string(),
                kind: "brightness".to_string(),
                params: EffectParams { brightness: 0.2, ..Default::default() },
                text: String::new(),
                order: 0,
                technology_family: TechnologyFamily::CssFilter,
                pipeline_stage: PipelineStage::PreCrop,
                masks: vec![],
            }],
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
                    content_bounds: Bounds4 { x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 },
                    pivot: Point2D { x: 0.0, y: 0.0 },
                    line_metrics: vec![],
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
    let text_id = graph.nodes.iter().find_map(|n| match n {
        RenderNode::Text { node_id, .. } => Some(node_id.clone()),
        _ => None,
    }).expect("text node");
    let (effect_id, effect_input) = graph.nodes.iter().find_map(|n| match n {
        RenderNode::EffectStack { node_id, input, .. } => Some((node_id.clone(), input.node_id.clone())),
        _ => None,
    }).expect("effect stack node");
    let transform_input = graph.nodes.iter().find_map(|n| match n {
        RenderNode::Transform { input, .. } => Some(input.node_id.clone()),
        _ => None,
    }).expect("transform node");
    assert_eq!(effect_input, text_id, "text effects must consume the rasterized text directly (source space)");
    assert_eq!(transform_input, effect_id, "the block transform must consume the effect stack");
    validate::validate(&graph).expect("Graph should be valid");
}
