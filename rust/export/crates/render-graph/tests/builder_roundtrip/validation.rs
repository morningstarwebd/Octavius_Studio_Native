use ner_render_graph::*;

#[test]
fn builder_preserves_explicit_working_format_without_changing_default() {
    let frame = super::helpers::simple_video_frame();
    let fast = RenderGraphBuilder::build(&frame, 64, 64, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb).unwrap();
    let quality = RenderGraphBuilder::build_with_format(
        &frame, 64, 64, [0.0, 0.0, 0.0, 1.0], WorkingFormat::Rgba16FloatLinear,
    ).unwrap();
    assert_eq!(fast.working_format, WorkingFormat::Rgba8Srgb);
    assert_eq!(fast.alpha_mode, AlphaMode::Straight);
    assert_eq!(quality.working_format, WorkingFormat::Rgba16FloatLinear);
    assert_eq!(quality.alpha_mode, AlphaMode::Premultiplied);
    assert_eq!(quality.color_space, ColorSpace::Linear);
    assert_eq!(fast.nodes.len(), quality.nodes.len());
    validate::validate(&quality).unwrap();
}

#[test]
fn precision_contract_rejects_mismatched_alpha_and_colour() {
    let mut graph = RenderGraph {
        nodes: vec![RenderNode::SolidColor { node_id: "solid".into(), color: [0.0, 0.0, 0.0, 1.0], width: 16.0, height: 16.0 },
            RenderNode::Output { node_id: "out".into(), input: Port::new("solid") }],
        output_node: "out".into(), frame_width: 16, frame_height: 16,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb, alpha_mode: AlphaMode::Straight, color_space: ColorSpace::Srgb,
    };
    assert_eq!(graph.working_format, WorkingFormat::Rgba8Srgb);
    assert_eq!(graph.alpha_mode, AlphaMode::Straight);
    graph.working_format = WorkingFormat::Rgba16FloatLinear;
    assert!(matches!(validate::validate(&graph), Err(RenderGraphValidationError::FormatContractMismatch { .. })));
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

            temporal_blend: None,
        }],
        output_node: "nonexistent".to_string(),
        frame_width: 1920,
        frame_height: 1080,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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

                temporal_blend: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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

                temporal_blend: None,
            },
            RenderNode::Media {
                node_id: "same_id".to_string(),
                src: "b.mp4".to_string(),
                provider_key: "b.mp4".to_string(),
                local_time_ms: 0.0,
                width: 100.0,
                height: 100.0,

                temporal_blend: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    };

    let result = validate::validate(&graph);
    assert!(
        result.is_err(),
        "Should reject graph with duplicate node ID"
    );
}
