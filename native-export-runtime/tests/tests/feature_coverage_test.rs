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
fn linear_to_srgb_byte(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        (c * 12.92 * 255.0 + 0.5) as u8
    } else {
        ((1.055 * c.powf(1.0 / 2.4) - 0.055) * 255.0 + 0.5) as u8
    }
}

/// Compute the sRGBâ†’linear conversion for a byte value.
fn srgb_byte_to_linear(b: u8) -> f32 {
    let c = b as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Get a GPU device if available, skip test otherwise.
fn maybe_gpu() -> Option<GpuDevice> {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(GpuDevice::new()).ok()?
}

/// Simulate Rgba8UnormSrgb round-trip: float â†’ byte â†’ sample â†’ linear.
fn srgb_roundtrip(c: f32) -> f32 {
    let byte = (c * 255.0) as u8;
    srgb_byte_to_linear(byte)
}

/// Simulate full GPU pipeline for an effect (byte-space model):
/// Effects operate on the stored display values (byte space, matching the CPU
/// renderer and browser preview), so input floats are used directly and the
/// result is quantized to bytes.
fn simulate_effect_bytes(input: [f32; 4], effect_fn: impl Fn([f32; 4]) -> [f32; 4]) -> [u8; 4] {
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
fn test_effect_gpu(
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
            alpha_mode: AlphaMode::Premultiplied,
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

#[test]
fn coverage_brightness() {
    // GPU: output = input * amount (after sRGB round-trip)
    test_effect_gpu(
        "brightness",
        EffectParams {
            brightness: 0.5,
            ..Default::default()
        },
        0.5,
        [0.5, 0.5, 0.5, 1.0],
        |input, amount| {
            let s = amount as f32;
            simulate_effect_bytes(input, |c| [c[0] * s, c[1] * s, c[2] * s, c[3]])
        },
        3,
        "brightness_0.5_on_gray",
    );
}

#[test]
fn coverage_contrast() {
    // Contrast 2.0 on mid-gray (0.5,0.5,0.5):
    // GPU: ((input - 0.5) * contrast + 0.5)
    // ((0.5 - 0.5) * 2.0 + 0.5) = 0.5 â†’ same as input for mid-gray
    // But contrast stretches around 0.5: for values != 0.5, they move away
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let input = [0.8, 0.2, 0.5, 1.0];
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: input,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: "eff".into(),
                        kind: "contrast".into(),
                        params: EffectParams {
                            contrast: 2.0,
                            ..Default::default()
                        },
                        pipeline_stage: PipelineStage::PreCrop,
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // GPU contrast: ((input - 0.5) * contrast + 0.5), byte-space
    let expected = simulate_effect_bytes(input, |c| {
        let mid = 0.5;
        [
            (mid + (c[0] - mid) * 2.0).clamp(0.0, 1.0),
            (mid + (c[1] - mid) * 2.0).clamp(0.0, 1.0),
            (mid + (c[2] - mid) * 2.0).clamp(0.0, 1.0),
            c[3],
        ]
    });
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= 2,
                "contrast ch{}: got {} expected {}",
                c,
                chunk[c],
                expected[c]
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] contrast_2.0 PASS");
}

#[test]
fn coverage_invert() {
    // Invert 1.0: output = 1.0 - input
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let input = [1.0, 0.0, 0.5, 1.0];
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: input,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: "eff".into(),
                        kind: "invert".into(),
                        params: EffectParams {
                            invert: 1.0,
                            ..Default::default()
                        },
                        pipeline_stage: PipelineStage::PreCrop,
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Invert: output = lerp(input, 1-input, amount) where amount=1.0
    // GPU: output = 1.0 - input, byte-space
    let expected = simulate_effect_bytes(input, |c| [1.0 - c[0], 1.0 - c[1], 1.0 - c[2], c[3]]);
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= 2,
                "invert ch{}: got {} expected {}",
                c,
                chunk[c],
                expected[c]
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] invert_1.0 PASS");
}

#[test]
fn coverage_grayscale() {
    // Grayscale 1.0: output = luminance for all channels
    // luminance = 0.2126*R + 0.7152*G + 0.0722*B (GPU uses these weights)
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let input = [1.0, 0.0, 0.0, 1.0]; // Red only
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: input,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: "eff".into(),
                        kind: "grayscale".into(),
                        params: EffectParams {
                            grayscale: 1.0,
                            ..Default::default()
                        },
                        pipeline_stage: PipelineStage::PreCrop,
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Grayscale of pure red: luminance = 0.2126*1.0 = 0.2126 (byte space)
    // All channels should be â‰ˆ 0.2126*255 â‰ˆ 54
    let lum_linear = 0.2126_f32;
    let expected_byte = (lum_linear * 255.0) as u8;
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected_byte as i32).unsigned_abs();
            assert!(
                diff <= 3,
                "grayscale ch{}: got {} expected {}",
                c,
                chunk[c],
                expected_byte
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] grayscale_1.0 PASS");
}

#[test]
fn coverage_sepia() {
    // Sepia 1.0: applies sepia matrix
    // R = 0.393*R + 0.769*G + 0.189*B
    // G = 0.349*R + 0.686*G + 0.168*B
    // B = 0.272*R + 0.534*G + 0.131*B
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let input = [1.0, 1.0, 1.0, 1.0]; // White
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: input,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: "eff".into(),
                        kind: "sepia".into(),
                        params: EffectParams {
                            sepia: 1.0,
                            ..Default::default()
                        },
                        pipeline_stage: PipelineStage::PreCrop,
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Sepia of white: compute in byte space
    let expected = simulate_effect_bytes(input, |c| {
        let r = (0.393 * c[0] + 0.769 * c[1] + 0.189 * c[2]).clamp(0.0, 1.0);
        let g = (0.349 * c[0] + 0.686 * c[1] + 0.168 * c[2]).clamp(0.0, 1.0);
        let b = (0.272 * c[0] + 0.534 * c[1] + 0.131 * c[2]).clamp(0.0, 1.0);
        [r, g, b, c[3]]
    });
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= 2,
                "sepia white ch{}: got {} expected {}",
                c,
                chunk[c],
                expected[c]
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] sepia_1.0 PASS");
}

#[test]
fn coverage_saturate() {
    // Saturate 0.0: full desaturation â†’ grayscale
    // GPU shader: mix(vec3(gray), c.rgb, amount)
    // With amount=0.0: output = gray (fully desaturated)
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let input = [1.0, 0.0, 0.0, 1.0]; // Pure red
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: input,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: "eff".into(),
                        kind: "saturate".into(),
                        params: EffectParams {
                            saturation: 0.0,
                            ..Default::default()
                        },
                        pipeline_stage: PipelineStage::PreCrop,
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Full desaturation of pure red â†’ luminance = 0.2126 (byte space)
    let lum_linear = 0.2126_f32;
    let expected_byte = (lum_linear * 255.0) as u8;
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected_byte as i32).unsigned_abs();
            assert!(
                diff <= 3,
                "saturate ch{}: got {} expected {}",
                c,
                chunk[c],
                expected_byte
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] saturate_0.0 PASS");
}

#[test]
fn coverage_hue_rotate() {
    // Hue rotate 180Â°: Râ†’Cyan, Gâ†’Magenta, Bâ†’Yellow
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let input = [1.0, 0.0, 0.0, 1.0]; // Pure red
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: input,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: "eff".into(),
                        kind: "hue-rotate".into(),
                        params: EffectParams {
                            hue_rotate_deg: 180.0,
                            ..Default::default()
                        },
                        pipeline_stage: PipelineStage::PreCrop,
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Hue rotate 180Â° on red: apply GPU hue rotation matrix in byte space
    // Matrix at 180Â°: cos(Ï€)=-1, sin(Ï€)=0 â†’ hue_mat = M_base - M_cos
    // For input (1,0,0): result â‰ˆ (0, 0.426, 0.426)
    let expected = simulate_effect_bytes(input, |c| {
        let angle = 180.0 * std::f32::consts::PI / 180.0;
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let m00 = 0.213 + cos_a * 0.787 + sin_a * 0.213;
        let m01 = 0.715 + cos_a * (-0.715) + sin_a * (-0.715);
        let m02 = 0.072 + cos_a * (-0.072) + sin_a * 0.928;
        let m10 = 0.213 + cos_a * (-0.213) + sin_a * 0.787;
        let m11 = 0.715 + cos_a * 0.285 + sin_a * 0.285;
        let m12 = 0.072 + cos_a * (-0.072) + sin_a * (-0.072);
        let m20 = 0.213 + cos_a * (-0.213) + sin_a * (-0.213);
        let m21 = 0.715 + cos_a * (-0.715) + sin_a * 0.715;
        let m22 = 0.072 + cos_a * 0.928 + sin_a * (-0.072);
        let r = (c[0] * m00 + c[1] * m01 + c[2] * m02).clamp(0.0, 1.0);
        let g = (c[0] * m10 + c[1] * m11 + c[2] * m12).clamp(0.0, 1.0);
        let b = (c[0] * m20 + c[1] * m21 + c[2] * m22).clamp(0.0, 1.0);
        [r, g, b, c[3]]
    });
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= 2,
                "hue-rotate 180 ch{}: got {} expected {}",
                c,
                chunk[c],
                expected[c]
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] hue_rotate_180 PASS");
}

// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•
// Feature Coverage Tests â€” Transitions (GPU path)
// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•

#[test]
fn coverage_transition_dissolve() {
    // Dissolve at 0.5: mix(A, B, 0.5) in linear space
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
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
                    kind: "cross-dissolve".into(),
                    params: HashMap::new(),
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Dissolve at 0.5: linear mix â†’ (0.5, 0, 0.5) â†’ sRGB â‰ˆ 188, 0, 188
    let expected = [188, 0, 188, 255];
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= 2,
                "dissolve ch{}: got {} expected {}",
                c,
                chunk[c],
                expected[c]
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] transition_dissolve PASS");
}

#[test]
fn coverage_transition_additive_dissolve() {
    // Additive dissolve at 0.5: A + B*0.5
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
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
                    kind: "additive-dissolve".into(),
                    params: HashMap::new(),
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Additive dissolve at 0.5: (1,0,0) + (0,0,1)*0.5 = (1,0,0.5) â†’ sRGB: 255, 0, 188
    let expected = [255, 0, 188, 255];
    for chunk in gpu.chunks(4) {
        for c in 0..3 {
            let diff = (chunk[c] as i32 - expected[c] as i32).unsigned_abs();
            assert!(
                diff <= 2,
                "additive-dissolve ch{}: got {} expected {}",
                c,
                chunk[c],
                expected[c]
            );
        }
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] transition_additive_dissolve PASS");
}

#[test]
fn coverage_transition_push() {
    // Push left at 0.5: left half = A, right half = B
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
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
                    kind: "push".into(),
                    params: HashMap::from([("direction".into(), 0.0)]),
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Push at 0.5 on 4px: boundary at col 2, left half = A (red), right half = B (blue)
    for (i, chunk) in gpu.chunks(4).enumerate() {
        let col = i % 4;
        let expected_r = if col < 2 { 255u8 } else { 0u8 };
        let expected_b = if col < 2 { 0u8 } else { 255u8 };
        assert!(
            (chunk[0] as i32 - expected_r as i32).unsigned_abs() <= 2,
            "push col{} R: got {} expected {}",
            col,
            chunk[0],
            expected_r
        );
        assert!(
            (chunk[2] as i32 - expected_b as i32).unsigned_abs() <= 2,
            "push col{} B: got {} expected {}",
            col,
            chunk[2],
            expected_b
        );
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] transition_push PASS");
}

// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•
// Feature Coverage Tests â€” Blend Modes (GPU path)
// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•

fn test_blend_gpu(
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
            alpha_mode: AlphaMode::Premultiplied,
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

fn gpu_normal_composite(bg: [f32; 4], fg: [f32; 4], opacity: f64) -> [u8; 4] {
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

#[test]
fn coverage_blend_normal() {
    test_blend_gpu(
        BlendMode::Normal,
        [0.0, 0.0, 1.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
        0.5,
        gpu_normal_composite,
        3,
        "blend_normal",
    );
}

#[test]
fn coverage_blend_multiply() {
    // Multiply: A Ã— B (in linear space)
    // White Ã— blue = blue
    test_blend_gpu(
        BlendMode::Multiply,
        [1.0, 1.0, 1.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        1.0,
        |_bg, _fg, _op| {
            // Multiply white Ã— blue = blue â†’ [0, 0, 255, 255]
            [0, 0, 255, 255]
        },
        2,
        "blend_multiply",
    );
}

#[test]
fn coverage_blend_screen() {
    // Screen: 1 - (1-A) Ã— (1-B)
    // Red screen Blue = Magenta
    test_blend_gpu(
        BlendMode::Screen,
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        1.0,
        |_bg, _fg, _op| {
            // Screen red(1,0,0) screen blue(0,0,1) = (1,0,1) = Magenta
            [255, 0, 255, 255]
        },
        2,
        "blend_screen",
    );
}

#[test]
fn coverage_blend_overlay() {
    // Overlay: multiply if dst < 0.5, screen otherwise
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
                    color: [0.5, 0.5, 0.5, 1.0],
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::SolidColor {
                    node_id: "fg".into(),
                    color: [0.0, 1.0, 0.0, 1.0],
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
                            blend_mode: BlendMode::Overlay,
                            opacity: 1.0,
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Overlay with sRGB round-trip: bg=gray (0.5), fg=green (0,1,0)
    // dst < 0.5 â†’ blend = 2 * src * dst
    // For green: 2 * 1.0 * srgb_roundtrip(0.5) = 2 * 0.216 = 0.432 â†’ ~176
    let bg_lin = [srgb_roundtrip(0.5); 3];
    let fg_lin = [
        srgb_roundtrip(0.0),
        srgb_roundtrip(1.0),
        srgb_roundtrip(0.0),
    ];
    let blend_g = if bg_lin[1] < 0.5 {
        2.0 * fg_lin[1] * bg_lin[1]
    } else {
        1.0 - 2.0 * (1.0 - fg_lin[1]) * (1.0 - bg_lin[1])
    };
    let out_a = 1.0; // src_a=1, dst_a=1, opacity=1
    let out_g = (blend_g * 1.0 + fg_lin[1] * 0.0 + bg_lin[1] * 0.0) / out_a;
    let expected_g = linear_to_srgb_byte(out_g);
    let expected_r = 0u8;
    let expected_b = 0u8;

    for chunk in gpu.chunks(4) {
        assert!(
            (chunk[0] as i32 - expected_r as i32).unsigned_abs() <= 2,
            "overlay R: got {} expected {}",
            chunk[0],
            expected_r
        );
        assert!(
            (chunk[1] as i32 - expected_g as i32).unsigned_abs() <= 2,
            "overlay G: got {} expected {}",
            chunk[1],
            expected_g
        );
        assert!(
            (chunk[2] as i32 - expected_b as i32).unsigned_abs() <= 2,
            "overlay B: got {} expected {}",
            chunk[2],
            expected_b
        );
        assert_eq!(chunk[3], 255);
    }
    println!("[COVERAGE] blend_overlay PASS");
}

#[test]
fn coverage_blend_darken() {
    // Darken: min(A, B)
    // min(1, 0) = 0 for red channel
    test_blend_gpu(
        BlendMode::Darken,
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        1.0,
        |_bg, _fg, _op| {
            // Darken red(1,0,0) vs green(0,1,0) = (0,0,0) â†’ black
            [0, 0, 0, 255]
        },
        2,
        "blend_darken",
    );
}

#[test]
fn coverage_blend_lighten() {
    // Lighten: max(A, B)
    // max(1, 0) = 1 for red channel
    test_blend_gpu(
        BlendMode::Lighten,
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        1.0,
        |_bg, _fg, _op| {
            // Lighten red(1,0,0) vs green(0,1,0) = (1,1,0) â†’ yellow
            [255, 255, 0, 255]
        },
        2,
        "blend_lighten",
    );
}

// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•
// Feature Coverage Tests â€” Masks (GPU path)
// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•

#[test]
fn coverage_mask_rectangle() {
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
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
                    masks: vec![MaskParams {
                        shape: GpuMaskShape::Rectangle,
                        x: 0.5,
                        y: 0.5,
                        width: 0.5,
                        height: 1.0,
                        rotation: 0.0,
                        inverted: false,
                        ..Default::default()
                    }],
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Rectangle mask centered at 0.5, width=0.5, height=1.0
    // On 4px: center pixel (col 1.5, row 1.5) â†’ nx=0.375, ny=0.5 â†’ inside rect [0.25,0.75]
    // Col 0 (nx=0.125): outside â†’ transparent
    // Col 1 (nx=0.375): inside â†’ opaque
    // Col 2 (nx=0.625): inside â†’ opaque
    // Col 3 (nx=0.875): outside â†’ transparent
    let mut inside_count = 0u32;
    let mut outside_count = 0u32;
    for chunk in gpu.chunks(4) {
        if chunk[3] > 128 {
            assert_eq!(chunk[0], 255, "inside pixel should be white");
            inside_count += 1;
        } else {
            assert_eq!(chunk[3], 0, "outside pixel alpha should be 0");
            outside_count += 1;
        }
    }
    assert!(inside_count > 0, "should have inside pixels");
    assert!(outside_count > 0, "should have outside pixels");
    println!("[COVERAGE] mask_rectangle PASS");
}

#[test]
fn coverage_mask_oval() {
    let Some(device) = maybe_gpu() else { return };
    let w = 4u32;
    let h = 4u32;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let mut executor = RenderGraphExecutor::new(device);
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
                    masks: vec![MaskParams {
                        shape: GpuMaskShape::Oval,
                        x: 0.5,
                        y: 0.5,
                        width: 0.5,
                        height: 0.5,
                        rotation: 0.0,
                        inverted: false,
                        ..Default::default()
                    }],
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
            alpha_mode: AlphaMode::Premultiplied,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    });

    // Oval mask: check that center pixels are inside and corners are outside
    let mut inside_count = 0u32;
    let mut outside_count = 0u32;
    for chunk in gpu.chunks(4) {
        if chunk[3] > 128 {
            inside_count += 1;
        } else {
            outside_count += 1;
        }
    }
    assert!(inside_count > 0, "oval mask should have inside pixels");
    assert!(outside_count > 0, "oval mask should have outside pixels");
    println!("[COVERAGE] mask_oval PASS");
}

// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•
// CPU Text Coverage Tests
// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•

#[test]
fn coverage_cpu_text_renders_glyphs() {
    let w = 64u32;
    let h = 64u32;
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![EvaluatedClip {
            clip_id: "t".into(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.0,
                anchor_y: 0.0,
                width: w as f64,
                height: h as f64,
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
                font_family: "Arial".into(),
                font_size: 24.0,
                font_weight: 400.0,
                color: "#ffffff".into(),
                text_align: "left".into(),
                background_color: None,
                background_opacity: 0.0,
                border_radius: 0.0,
                padding: 0.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".into(),
                text_transform: "none".into(),
                text_decoration: "none".into(),
                word_spacing: f64::NAN,
                word_break: "normal".into(),
                writing_mode: "horizontal-tb".into(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".into(),
                    x: 4.0,
                    y: 32.0,
                    width: 50.0,
                    height: 20.0,
                    is_active: true,
                    color: "#ffffff".into(),
                    opacity: 1.0,
                    font_size: 24.0,
                    font_weight: 400.0,
                    font_family: "Arial".into(),
                    background_color: None,
                    background_opacity: 0.0,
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
                    font_style: "normal".into(),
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
                    text_align: "center".into(),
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
                    line_metrics: Vec::new(),
                    line_count: 0,
                    word_count: 0,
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
            track_type: String::new(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
    };
    let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    let result = renderer.render_frame(&frame, &providers).unwrap();

    // Verify text was rendered by checking pixel variance in the text region
    let mut non_zero = 0u32;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            non_zero += 1;
        }
    }
    assert!(non_zero > 0, "CPU text should produce non-zero pixels");
    println!("[COVERAGE] cpu_text_renders_glyphs PASS");
}

#[test]
fn coverage_cpu_text_with_background() {
    let w = 64u32;
    let h = 64u32;
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![EvaluatedClip {
            clip_id: "t".into(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.0,
                anchor_y: 0.0,
                width: w as f64,
                height: h as f64,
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
                font_family: "Arial".into(),
                font_size: 24.0,
                font_weight: 400.0,
                color: "#ffffff".into(),
                text_align: "left".into(),
                background_color: Some("#ff0000".into()),
                background_opacity: 0.8,
                border_radius: 0.0,
                padding: 4.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".into(),
                text_transform: "none".into(),
                text_decoration: "none".into(),
                word_spacing: f64::NAN,
                word_break: "normal".into(),
                writing_mode: "horizontal-tb".into(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hi".into(),
                    x: 4.0,
                    y: 32.0,
                    width: 30.0,
                    height: 20.0,
                    is_active: true,
                    color: "#ffffff".into(),
                    opacity: 1.0,
                    font_size: 24.0,
                    font_weight: 400.0,
                    font_family: "Arial".into(),
                    background_color: Some("#ff0000".into()),
                    background_opacity: 0.8,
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
                    font_style: "normal".into(),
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
                    text_align: "center".into(),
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
                    line_metrics: Vec::new(),
                    line_count: 0,
                    word_count: 0,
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
            track_type: String::new(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
    };
    let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    let result = renderer.render_frame(&frame, &providers).unwrap();

    // Verify background is rendered (red background behind text)
    let mut red_count = 0u32;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 200 && chunk[1] < 50 && chunk[2] < 50 {
            red_count += 1;
        }
    }
    assert!(
        red_count > 0,
        "CPU text with background should render red background pixels"
    );
    println!("[COVERAGE] cpu_text_with_background PASS");
}

#[test]
fn coverage_cpu_text_opacity() {
    let w = 64u32;
    let h = 64u32;
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![EvaluatedClip {
            clip_id: "t".into(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.0,
                anchor_y: 0.0,
                width: w as f64,
                height: h as f64,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 0.5,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: Some(EvaluatedTypography {
                font_family: "Arial".into(),
                font_size: 24.0,
                font_weight: 400.0,
                color: "#ffffff".into(),
                text_align: "left".into(),
                background_color: None,
                background_opacity: 0.0,
                border_radius: 0.0,
                padding: 0.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".into(),
                text_transform: "none".into(),
                text_decoration: "none".into(),
                word_spacing: f64::NAN,
                word_break: "normal".into(),
                writing_mode: "horizontal-tb".into(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![WordLayout {
                    text: "Hello".into(),
                    x: 4.0,
                    y: 32.0,
                    width: 50.0,
                    height: 20.0,
                    is_active: true,
                    color: "#ffffff".into(),
                    opacity: 1.0,
                    font_size: 24.0,
                    font_weight: 400.0,
                    font_family: "Arial".into(),
                    background_color: None,
                    background_opacity: 0.0,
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
                    font_style: "normal".into(),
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
                    text_align: "center".into(),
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
                    line_metrics: Vec::new(),
                    line_count: 0,
                    word_count: 0,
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
            track_type: String::new(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
    };
    let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    let result = renderer.render_frame(&frame, &providers).unwrap();

    // Verify text was rendered with reduced opacity
    let mut non_zero = 0u32;
    let mut max_luma = 0u8;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            non_zero += 1;
            max_luma = max_luma.max(chunk[0]);
        }
    }
    assert!(non_zero > 0, "CPU text with opacity should render pixels");
    // The frame canvas is opaque (alpha=255 by contract), so clip opacity
    // manifests as BLEND luminance, not buffer alpha: white text at opacity
    // 0.5 over the black background composites to RGB ~= 128.
    assert!(
        max_luma <= 130,
        "text luma should be ~128 at opacity 0.5, got {}",
        max_luma
    );
    println!("[COVERAGE] cpu_text_opacity PASS");
}

#[test]
fn coverage_cpu_text_multiple_words() {
    let w = 128u32;
    let h = 64u32;
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![EvaluatedClip {
            clip_id: "t".into(),
            clip_type: ClipType::Text,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.0,
                anchor_y: 0.0,
                width: w as f64,
                height: h as f64,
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
                font_family: "Arial".into(),
                font_size: 24.0,
                font_weight: 400.0,
                color: "#ffffff".into(),
                text_align: "left".into(),
                background_color: None,
                background_opacity: 0.0,
                border_radius: 0.0,
                padding: 0.0,
                box_shadow: None,
                stroke: None,
                text_gradient: None,
                glow: None,
                letter_spacing: f64::NAN,
                line_height: f64::NAN,
                font_style: "normal".into(),
                text_transform: "none".into(),
                text_decoration: "none".into(),
                word_spacing: f64::NAN,
                word_break: "normal".into(),
                writing_mode: "horizontal-tb".into(),
                max_width: 0.0,
                stroke_layers: vec![],
                glow_layers: vec![],
                shadow_layers: vec![],
                glyph_shadow_layers: vec![],
                outline_layers: vec![],
                background_gradient: None,
                words: vec![
                    WordLayout {
                        text: "Hello".into(),
                        x: 4.0,
                        y: 32.0,
                        width: 50.0,
                        height: 20.0,
                        is_active: true,
                        color: "#ffffff".into(),
                        opacity: 1.0,
                        font_size: 24.0,
                        font_weight: 400.0,
                        font_family: "Arial".into(),
                        background_color: None,
                        background_opacity: 0.0,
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
                        font_style: "normal".into(),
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
                        text_align: "center".into(),
                        anim_blur: 0.0,
                    },
                    WordLayout {
                        text: "World".into(),
                        x: 60.0,
                        y: 32.0,
                        width: 50.0,
                        height: 20.0,
                        is_active: true,
                        color: "#ffffff".into(),
                        opacity: 1.0,
                        font_size: 24.0,
                        font_weight: 400.0,
                        font_family: "Arial".into(),
                        background_color: None,
                        background_opacity: 0.0,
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
                        font_style: "normal".into(),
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
                        text_align: "center".into(),
                        anim_blur: 0.0,
                    },
                ],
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
                    line_metrics: Vec::new(),
                    line_count: 0,
                    word_count: 0,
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
            track_type: String::new(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
    };
    let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    let result = renderer.render_frame(&frame, &providers).unwrap();

    // Verify both words are rendered (check left and right regions)
    let mut left_nonzero = 0u32;
    let mut right_nonzero = 0u32;
    for (i, chunk) in result.rgba.chunks(4).enumerate() {
        let col = (i % w as usize) as u32;
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            if col < w / 2 {
                left_nonzero += 1;
            } else {
                right_nonzero += 1;
            }
        }
    }
    assert!(left_nonzero > 0, "left word 'Hello' should be rendered");
    assert!(right_nonzero > 0, "right word 'World' should be rendered");
    println!("[COVERAGE] cpu_text_multiple_words PASS");
}
