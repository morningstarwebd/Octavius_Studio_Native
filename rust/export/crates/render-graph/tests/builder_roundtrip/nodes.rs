use ner_evaluation::types::*;
use ner_render_graph::*;
use super::helpers::*;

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

