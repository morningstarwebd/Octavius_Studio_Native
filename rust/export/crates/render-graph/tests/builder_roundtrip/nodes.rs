use super::helpers::*;
use ner_evaluation::types::*;
use ner_render_graph::*;
use std::collections::HashMap;

fn audio_clip() -> EvaluatedClip {
    EvaluatedClip {
        clip_id: "audio_1".to_string(),
        clip_type: ClipType::Audio,
        visible: true,
        z_index: 2000,
        transform: EvaluatedTransform {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            anchor_x: 0.0,
            anchor_y: 0.0,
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
            src: "runtime://audio".to_string(),
            provider_key: "runtime://audio".to_string(),
            local_time_ms: 500.0,
            width: 0.0,
            height: 0.0,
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
        track_type: "audio".to_string(),
        track_order: 1,
        masks: vec![],
        transition_kind: None,
        transition_params: HashMap::new(),
        transition_pair_clip_id: None,
        transition_progress: 0.0,
        transition_is_incoming: false,
    }
}

fn node_kinds(graph: &RenderGraph) -> Vec<&'static str> {
    graph
        .nodes
        .iter()
        .map(|node| match node {
            RenderNode::Media { .. } => "Media",
            RenderNode::Copy { .. } => "Copy",
            RenderNode::SolidColor { .. } => "SolidColor",
            RenderNode::Shape { .. } => "Shape",
            RenderNode::Transform { .. } => "Transform",
            RenderNode::Crop { .. } => "Crop",
            RenderNode::EffectStack { .. } => "EffectStack",
            RenderNode::Transition { .. } => "Transition",
            RenderNode::Composite { .. } => "Composite",
            RenderNode::Adjustment { .. } => "Adjustment",
            RenderNode::MaskNode { .. } => "MaskNode",
            RenderNode::GlobalGrading { .. } => "GlobalGrading",
            RenderNode::Output { .. } => "Output",
            RenderNode::Text { .. } => "Text",
        })
        .collect()
}

fn composite_layer_count(graph: &RenderGraph) -> usize {
    graph
        .nodes
        .iter()
        .find_map(|node| match node {
            RenderNode::Composite { layers, .. } => Some(layers.len()),
            _ => None,
        })
        .expect("graph must have a Composite node")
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
fn audio_clip_does_not_generate_a_visual_node_or_layer() {
    let video_only = simple_video_frame();
    let mut video_plus_audio = simple_video_frame();
    video_plus_audio.clips.push(audio_clip());

    let video_graph = RenderGraphBuilder::build(
        &video_only,
        1920,
        1080,
        [0.0, 0.0, 0.0, 1.0],
        ColorSpace::Srgb,
    )
    .unwrap();
    let graph = RenderGraphBuilder::build(
        &video_plus_audio,
        1920,
        1080,
        [0.0, 0.0, 0.0, 1.0],
        ColorSpace::Srgb,
    )
    .unwrap();

    assert_eq!(
        node_kinds(&graph),
        node_kinds(&video_graph),
        "adding an audio clip must not change visual node kinds"
    );
    assert_eq!(graph.nodes.len(), 5);
    assert!(!node_kinds(&graph).contains(&"SolidColor"));
    assert_eq!(composite_layer_count(&graph), 1);
    validate::validate(&graph).expect("graph should remain valid");
}

#[test]
fn audio_only_frame_builds_background_only_output() {
    let mut frame = EvaluatedFrame::default();
    frame.clips = vec![audio_clip()];
    frame.background_color = Some([0, 0, 0, 255]);

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    assert_eq!(
        node_kinds(&graph),
        vec!["SolidColor", "Composite", "Output"],
        "audio-only graph must render only the background"
    );
    let solid = graph
        .nodes
        .iter()
        .find_map(|node| match node {
            RenderNode::SolidColor {
                color, width, height, ..
            } => Some((*color, *width, *height)),
            _ => None,
        })
        .expect("background SolidColor node");
    assert_eq!(solid.0, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(solid.1, 1920.0);
    assert_eq!(solid.2, 1080.0);
    assert_eq!(composite_layer_count(&graph), 1);
    validate::validate(&graph).expect("audio-only graph should be valid");
}

#[test]
fn video_only_graph_shape_is_unchanged() {
    let frame = simple_video_frame();
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();

    assert_eq!(
        node_kinds(&graph),
        vec![
            "Media",
            "EffectStack",
            "Transform",
            "Composite",
            "Output"
        ],
        "R0-B1 approved semantics: clip effects run in source space before the geometric transform"
    );
    assert_eq!(
        graph
            .nodes
            .iter()
            .map(|node| node.node_id().to_string())
            .collect::<Vec<_>>(),
        vec!["__node_1", "__node_2", "__node_3", "__node_4", "__node_5"]
    );
}
