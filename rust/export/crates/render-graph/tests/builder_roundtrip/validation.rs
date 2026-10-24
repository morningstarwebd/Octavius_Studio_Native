use ner_render_graph::*;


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
