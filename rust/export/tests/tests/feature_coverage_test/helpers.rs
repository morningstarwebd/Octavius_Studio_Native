use std::collections::HashMap;
use std::sync::Arc;

use ner_decoder::FrameProvider;
use ner_evaluation::types::{
    BlendMode, Bounds4, ClipType, EffectParams, EvaluatedClip, EvaluatedCompositing,
    EvaluatedFrame, EvaluatedTransform, EvaluatedTypography, LayoutResult, PipelineStage, Point2D,
    WordLayout, LAYOUT_VERSION,
};
use ner_gpu::{GpuDevice, RenderGraphExecutor};
use ner_render_graph::types::{
    AlphaMode, ColorSpace, CompositeLayer, MaskParams, MaskShape as GpuMaskShape, Port,
    RenderGraph, RenderNode,
};

/// Compute sRGB byte from linear float (matching wgpu Rgba8UnormSrgb conversion).
pub fn linear_to_srgb_byte(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        (c * 12.92 * 255.0 + 0.5) as u8
    } else {
        ((1.055 * c.powf(1.0 / 2.4) - 0.055) * 255.0 + 0.5) as u8
    }
}

/// Compute the sRGBâ†’linear conversion for a byte value.
pub fn srgb_byte_to_linear(b: u8) -> f32 {
    let c = b as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Get a GPU device if available, skip test otherwise.
pub fn maybe_gpu() -> Option<GpuDevice> {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(GpuDevice::new()).ok()?
}

/// Simulate Rgba8UnormSrgb round-trip: float â†’ byte â†’ sample â†’ linear.
pub fn srgb_roundtrip(c: f32) -> f32 {
    let byte = (c * 255.0) as u8;
    srgb_byte_to_linear(byte)
}

/// Simulate full GPU pipeline for an effect (byte-space model):
/// Effects operate on the stored display values (byte space, matching the CPU
/// renderer and browser preview), so input floats are used directly and the
/// result is quantized to bytes.
pub fn simulate_effect_bytes(input: [f32; 4], effect_fn: impl Fn([f32; 4]) -> [f32; 4]) -> [u8; 4] {
    let out = effect_fn(input);
    [
        (out[0].clamp(0.0, 1.0) * 255.0) as u8,
        (out[1].clamp(0.0, 1.0) * 255.0) as u8,
        (out[2].clamp(0.0, 1.0) * 255.0) as u8,
        (out[3] * 255.0) as u8,
    ]
}

// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•
// Feature Coverage Tests â€” Effects (GPU path with analytical values)
// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•

/// Helper to render a single effect on GPU and verify output.
pub fn test_effect_gpu(
    effect_kind: &str,
    params: EffectParams,
    param_val: f64,
    input_color: [f32; 4],
    expected_fn: impl Fn([f32; 4], f64) -> [u8; 4],
    tolerance: u8,
    label: &str,
) {
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: input_color,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: "eff_test".into(),
                        kind: effect_kind.to_string(),
                        params: params.clone(),
                        pipeline_stage: PipelineStage::for_effect(effect_kind),
                        masks: Vec::new(),
                    }],
                },
                RenderNode::Output {
                    node_id: "output".into(),
                    input: Port::new("effect"),
                },
            ],
            output_node: "output".into(),
            frame_width: w,
            frame_height: h,
            background_color: [0.0, 0.0, 0.0, 1.0],
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    let expected = expected_fn(input_color, param_val);

    for (i, chunk) in gpu.chunks(4).enumerate() {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= tolerance as u32,
                "[{}] pixel[{}] ch{}: got {} expected {} (diff {} > tol {})",
                label,
                i,
                c,
                chunk[c],
                expected[c],
                diff,
                tolerance
            );
        }
        assert_eq!(chunk[3], 255, "[{}] alpha should be opaque", label);
    }
    println!("[COVERAGE] {} PASS", label);
}

pub fn test_blend_gpu(
    blend_mode: BlendMode,
    bg_color: [f32; 4],
    fg_color: [f32; 4],
    fg_opacity: f64,
    expected_fn: impl Fn([f32; 4], [f32; 4], f64) -> [u8; 4],
    tolerance: u8,
    label: &str,
) {
    let Some(device) = maybe_gpu() else { return };
    let w = 2u32;
    let h = 2u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "bg".into(),
                    color: bg_color,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::SolidColor {
                    node_id: "fg".into(),
                    color: fg_color,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::Copy {
                    node_id: "bg_c".into(),
                    input: Port::new("bg"),
                },
                RenderNode::Copy {
                    node_id: "fg_c".into(),
                    input: Port::new("fg"),
                },
                RenderNode::Composite {
                    node_id: "comp".into(),
                    layers: vec![
                        CompositeLayer {
                            input: Port::new("bg_c"),
                            blend_mode: BlendMode::Normal,
                            opacity: 1.0,
                            z_index: 0,
                            ..CompositeLayer::default()
                        },
                        CompositeLayer {
                            input: Port::new("fg_c"),
                            blend_mode,
                            opacity: fg_opacity,
                            z_index: 1,
                            ..CompositeLayer::default()
                        },
                    ],
                },
                RenderNode::Output {
                    node_id: "out".into(),
                    input: Port::new("comp"),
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

    let expected = expected_fn(bg_color, fg_color, fg_opacity);
    for chunk in gpu.chunks(4) {
        for c in 0..4 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= tolerance as u32,
                "[{}] ch{}: got {} expected {} (diff {} > tol {})",
                label,
                c,
                chunk[c],
                expected[c],
                diff,
                tolerance
            );
        }
    }
    println!("[COVERAGE] {} PASS", label);
}

pub fn gpu_normal_composite(bg: [f32; 4], fg: [f32; 4], opacity: f64) -> [u8; 4] {
    // GPU samples sRGB textures (gets linear), blends in linear space,
    // writes to sRGB render target (wgpu auto-converts linearâ†’sRGB).
    let bg_r = srgb_byte_to_linear((bg[0] * 255.0) as u8);
    let bg_g = srgb_byte_to_linear((bg[1] * 255.0) as u8);
    let bg_b = srgb_byte_to_linear((bg[2] * 255.0) as u8);
    let fg_r = srgb_byte_to_linear((fg[0] * 255.0) as u8);
    let fg_g = srgb_byte_to_linear((fg[1] * 255.0) as u8);
    let fg_b = srgb_byte_to_linear((fg[2] * 255.0) as u8);
    let src_a = fg[3] * opacity as f32;
    let dst_a = bg[3];
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return [0, 0, 0, 0];
    }
    let out_r = (fg_r * src_a + bg_r * dst_a * (1.0 - src_a)) / out_a;
    let out_g = (fg_g * src_a + bg_g * dst_a * (1.0 - src_a)) / out_a;
    let out_b = (fg_b * src_a + bg_b * dst_a * (1.0 - src_a)) / out_a;
    [
        linear_to_srgb_byte(out_r),
        linear_to_srgb_byte(out_g),
        linear_to_srgb_byte(out_b),
        (out_a * 255.0) as u8,
    ]
}
