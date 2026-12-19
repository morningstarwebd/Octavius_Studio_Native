use std::collections::HashMap;
use std::sync::Arc;

use super::helpers::*;
use ner_decoder::{FrameProvider, VideoFrame};
use ner_evaluation::types::{
    BlendMode, Bounds4, ClipType, EffectParams, EvaluatedClip, EvaluatedCompositing,
    EvaluatedEffect, EvaluatedFrame, EvaluatedTransform, EvaluatedTypography, LayoutResult,
    MediaRef, PipelineStage, Point2D, TechnologyFamily, WordLayout, LAYOUT_VERSION,
};
use ner_gpu::{GpuDevice, RenderGraphExecutor};
use ner_render_graph::types::{
    AlphaMode, ColorSpace, CompositeLayer, MaskParams, MaskShape, Port, RenderGraph, RenderNode,
};
use ner_renderer::RenderedFrame;

fn test_transition_gpu_parity(
    kind: &str,
    progress: f64,
    from_color: [f32; 4],
    to_color: [f32; 4],
    expected_rgba: &[u8; 4],
    params: HashMap<String, f64>,
    label: &str,
) {
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = ner_gpu::RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "a".into(),
                    color: from_color,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::SolidColor {
                    node_id: "b".into(),
                    color: to_color,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::Transition {
                    node_id: "t".into(),
                    input_a: Port::new("a"),
                    input_b: Port::new("b"),
                    progress,
                    kind: kind.into(),
                    params,
                
                    dest_rect_a: None,
                    dest_rect_b: None,
                },
                RenderNode::Output {
                    node_id: "out".into(),
                    input: Port::new("t"),
                },
            ],
            output_node: "out".into(),
            frame_width: w,
            frame_height: h,
            background_color: [0.0, 0.0, 0.0, 1.0],
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });
    for chunk in gpu.chunks(4) {
        let max_d = (chunk[0] as i32 - expected_rgba[0] as i32)
            .unsigned_abs()
            .max(
                (chunk[1] as i32 - expected_rgba[1] as i32)
                    .unsigned_abs()
                    .max((chunk[2] as i32 - expected_rgba[2] as i32).unsigned_abs()),
            );
        assert!(
            max_d <= 2,
            "[{}] GPU transition produced ({},{},{}) expected ({},{},{})",
            label,
            chunk[0],
            chunk[1],
            chunk[2],
            expected_rgba[0],
            expected_rgba[1],
            expected_rgba[2]
        );
        assert_eq!(chunk[3], 255, "[{}] Alpha should be opaque", label);
    }
}

#[test]
fn parity_transition_dissolve() {
    // Red â†’ blue at progress=0.5.
    // GPU: mix in linear space â†’ (0.5, 0, 0.5) â†’ wgpu converts to sRGB: linear_to_srgb(0.5) â‰ˆ 0.735 â†’ byte 188
    test_transition_gpu_parity(
        "ocx-cross-dissolve",
        0.5,
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        &[188, 0, 188, 255],
        HashMap::new(),
        "dissolve",
    );
}

#[test]
fn parity_transition_additive_dissolve() {
    // Additive dissolve: A + B*progress
    // textureSample returns linear values from Rgba8UnormSrgb texture
    // (1.0, 0.0, 0.0) + (0.0, 0.0, 1.0)*0.5 = (1.0, 0.0, 0.5) in linear
    // wgpu converts to sRGB: B=linear_to_srgb(0.5)â‰ˆ0.735â†’188
    test_transition_gpu_parity(
        "ocx-additive-dissolve",
        0.5,
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        &[255, 0, 188, 255],
        HashMap::new(),
        "ocx-tr-additive-dissolve",
    );
}

#[test]
fn parity_transition_push() {
    // Push left at 0.5 on 4px: boundary at col 2, left half red, right half blue
    // At col 0 (uv=0.125): boundary < uv.x? No, boundary=0.5, uv=0.125 < 0.5 â†’ A (red)
    // At col 2 (uv=0.625): boundary=0.5 < 0.625 â†’ B (blue)
    // col 0-1: red, col 2-3: blue
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = ner_gpu::RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "a".into(),
                    color: [1.0, 0.0, 0.0, 1.0],
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::SolidColor {
                    node_id: "b".into(),
                    color: [0.0, 0.0, 1.0, 1.0],
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::Transition {
                    node_id: "t".into(),
                    input_a: Port::new("a"),
                    input_b: Port::new("b"),
                    progress: 0.5,
                    kind: "ocx-push".into(),
                    params: HashMap::from([("direction".into(), 0.0)]),
                
                    dest_rect_a: None,
                    dest_rect_b: None,
                },
                RenderNode::Output {
                    node_id: "out".into(),
                    input: Port::new("t"),
                },
            ],
            output_node: "out".into(),
            frame_width: w,
            frame_height: h,
            background_color: [0.0, 0.0, 0.0, 1.0],
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });
    for (i, chunk) in gpu.chunks(4).enumerate() {
        let col = i % 4;
        let expected_r = if col < 2 { 255u8 } else { 0u8 };
        let expected_b = if col < 2 { 0u8 } else { 255u8 };
        let max_d = (chunk[0] as i32 - expected_r as i32)
            .unsigned_abs()
            .max((chunk[2] as i32 - expected_b as i32).unsigned_abs());
        assert!(
            max_d <= 2,
            "push: col={} expected ({},{},0) got ({},{},{})",
            col,
            expected_r,
            expected_b,
            chunk[0],
            chunk[1],
            chunk[2]
        );
        assert_eq!(chunk[3], 255, "push: alpha opaque at col={}", col);
    }
}

/// Render a mask on GPU and verify inner/outer pixel behavior.
fn test_mask_gpu_parity(masks: Vec<MaskParams>, inside_color: u8, outside_alpha: u8, label: &str) {
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = ner_gpu::RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "s".into(),
                    color: [1.0, 1.0, 1.0, 1.0],
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::MaskNode {
                    node_id: "m".into(),
                    input: Port::new("s"),
                    masks,
                },
                RenderNode::Output {
                    node_id: "out".into(),
                    input: Port::new("m"),
                },
            ],
            output_node: "out".into(),
            frame_width: w,
            frame_height: h,
            background_color: [0.0, 0.0, 0.0, 1.0],
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });
    let mut inside_count = 0u32;
    let mut outside_count = 0u32;
    for chunk in gpu.chunks(4) {
        if chunk[3] > 128 {
            assert_eq!(
                chunk[0], inside_color,
                "{}: inside pixel should be white",
                label
            );
            inside_count += 1;
        } else {
            assert_eq!(
                chunk[3], outside_alpha,
                "{}: outside pixel alpha should be 0",
                label
            );
            outside_count += 1;
        }
    }
    assert!(inside_count > 0, "{}: should have inside pixels", label);
    assert!(outside_count > 0, "{}: should have outside pixels", label);
}

#[test]
fn parity_mask_rectangle() {
    test_mask_gpu_parity(
        vec![MaskParams {
            shape: MaskShape::Rectangle,
            x: 0.25,
            y: 0.5,
            width: 0.5,
            height: 1.0,
            rotation: 0.0,
            inverted: false,
            ..Default::default()
        }],
        255,
        0,
        "rect_mask",
    );
}

#[test]
fn parity_mask_oval() {
    test_mask_gpu_parity(
        vec![MaskParams {
            shape: MaskShape::Oval,
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
            rotation: 0.0,
            inverted: false,
            ..Default::default()
        }],
        255,
        0,
        "oval_mask",
    );
}
