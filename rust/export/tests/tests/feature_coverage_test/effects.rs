use super::helpers::*;
use ner_evaluation::types::*;
use ner_gpu::*;
use ner_render_graph::types::*;
use std::collections::HashMap;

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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
                    kind: "ocx-cross-dissolve".into(),
                    params: HashMap::new(),
                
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
                    kind: "ocx-additive-dissolve".into(),
                    params: HashMap::new(),
                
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
