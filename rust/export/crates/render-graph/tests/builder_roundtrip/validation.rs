use ner_render_graph::*;

#[test]
fn release_0_3_media_effect_order_conformance() {
    let frame = super::helpers::simple_video_frame();
    let graph = RenderGraphBuilder::build(&frame, 64, 64, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb).unwrap();
    let transform = graph.nodes.iter().find_map(|node| match node {
        RenderNode::Transform { node_id, input, .. } => Some((node_id, &input.node_id)),
        _ => None,
    }).expect("fixture has a transform");
    let effect = graph.nodes.iter().find_map(|node| match node {
        RenderNode::EffectStack { node_id, input, .. } => Some((node_id, &input.node_id)),
        _ => None,
    }).expect("fixture has a clip effect");
    // Approved R0-B1 semantics (independent of both legacy backends): clip
    // effects run in SOURCE space on the decoded frame, then the geometric
    // transform. The CPU media path has always done this; the GPU builder
    // previously emitted Media -> Transform -> EffectStack (proven by the
    // released diagnostic), which the blur fixture shows is observably
    // different. The conformance contract is Media -> EffectStack ->
    // Transform, so the effect consumes the media node directly and the
    // transform consumes the effect stack.
    assert_eq!(effect.1.as_str(), graph.nodes[0].node_id());
    assert_eq!(transform.1.as_str(), effect.0);
    assert_ne!(transform.1.as_str(), graph.nodes[0].node_id());
}

#[test]
fn release_0_3_colormatte_effect_order_conformance() {
    // A color matte is a solid source box: effects run on the solid in
    // source space before its transform (mirrors the CPU colormatte scratch
    // path), not after.
    let mut frame = super::helpers::simple_video_frame();
    let clip = &mut frame.clips[0];
    clip.clip_type = ner_evaluation::types::ClipType::ColorMatte;
    clip.is_colormatte = true;
    clip.colormatte_color = Some([255, 0, 0, 255]);
    clip.transform.scale_x = 2.0;
    clip.transform.scale_y = 2.0;
    let graph = RenderGraphBuilder::build(&frame, 64, 64, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb).unwrap();
    let effect = graph.nodes.iter().find_map(|node| match node {
        RenderNode::EffectStack { node_id, input, .. } => Some((node_id, &input.node_id)),
        _ => None,
    }).expect("fixture has a clip effect");
    let transform = graph.nodes.iter().find_map(|node| match node {
        RenderNode::Transform { node_id, input, .. } => Some((node_id, &input.node_id)),
        _ => None,
    }).expect("fixture has a transform");
    assert_eq!(effect.1.as_str(), graph.nodes[0].node_id(), "effect must consume the solid source directly");
    assert_eq!(transform.1.as_str(), effect.0, "transform must consume the effect stack");
}

#[test]
fn release_0_3_global_grading_runs_after_composite() {
    let mut frame = super::helpers::simple_video_frame();
    frame.global_grading.enabled = true;
    let graph = RenderGraphBuilder::build(&frame, 64, 64, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb).unwrap();
    let composite = graph.nodes.iter().position(|n| matches!(n, RenderNode::Composite { .. })).expect("composite node");
    let grading = graph.nodes.iter().position(|n| matches!(n, RenderNode::GlobalGrading { .. })).expect("global grading node");
    let output = graph.nodes.iter().position(|n| matches!(n, RenderNode::Output { .. })).expect("output node");
    assert!(composite < grading && grading < output,
        "global grading must run after compositing and before output: composite={composite} grading={grading} output={output}");
}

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
