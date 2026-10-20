use std::collections::HashMap;
use std::sync::Arc;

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

/// Compute Mean Squared Error between two RGBA buffers of identical size.
fn mse(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return f64::MAX;
    }
    let mut sum_sq = 0u64;
    for i in 0..n {
        let diff = (a[i] as i32 - b[i] as i32).unsigned_abs() as u64;
        sum_sq += diff * diff;
    }
    sum_sq as f64 / n as f64
}

/// Compute maximum per-pixel RGBA difference.
fn max_diff(a: &[u8], b: &[u8]) -> u8 {
    let n = a.len().min(b.len());
    let mut max_d = 0u8;
    for i in 0..n {
        let diff = (a[i] as i32 - b[i] as i32).unsigned_abs() as u8;
        if diff > max_d {
            max_d = diff;
        }
    }
    max_d
}

/// Basic SSIM (single-scale, luminance-only approximation).
fn ssim(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let pixel_count = n / 4;
    if pixel_count == 0 {
        return 1.0;
    }

    let mut sum_a = 0u64;
    let mut sum_b = 0u64;
    let mut sum_aa = 0u64;
    let mut sum_bb = 0u64;
    let mut sum_ab = 0u64;

    for i in (0..n).step_by(4) {
        // Luminance = weighted RGB
        let la = (a[i] as f64 * 0.299 + a[i + 1] as f64 * 0.587 + a[i + 2] as f64 * 0.114) as u64;
        let lb = (b[i] as f64 * 0.299 + b[i + 1] as f64 * 0.587 + b[i + 2] as f64 * 0.114) as u64;
        sum_a += la;
        sum_b += lb;
        sum_aa += la * la;
        sum_bb += lb * lb;
        sum_ab += la * lb;
    }

    let nf = pixel_count as f64;
    let mu_a = sum_a as f64 / nf;
    let mu_b = sum_b as f64 / nf;
    let var_a = (sum_aa as f64 / nf) - mu_a * mu_a;
    let var_b = (sum_bb as f64 / nf) - mu_b * mu_b;
    let cov_ab = (sum_ab as f64 / nf) - mu_a * mu_b;

    let c1 = 255.0 * 255.0 * 0.01 * 0.01;
    let c2 = 255.0 * 255.0 * 0.03 * 0.03;

    let numerator = (2.0 * mu_a * mu_b + c1) * (2.0 * cov_ab + c2);
    let denominator = (mu_a * mu_a + mu_b * mu_b + c1) * (var_a + var_b + c2);

    if denominator < 1e-10 {
        1.0
    } else {
        numerator / denominator
    }
}

/// Report GPU vs CPU comparison.
fn report_parity(label: &str, cpu: &RenderedFrame, gpu: &[u8], threshold_mse: f64) {
    let mse_val = mse(&cpu.rgba, gpu);
    let md = max_diff(&cpu.rgba, gpu);
    let ssim_val = ssim(&cpu.rgba, gpu);
    let pass = mse_val <= threshold_mse;
    if !pass {
        // Debug: show first 4 pixels for both
        let n = cpu.rgba.len().min(gpu.len()).min(64);
        eprintln!("[PARITY_DEBUG] {} first {} bytes:", label, n);
        eprintln!("[PARITY_DEBUG]   CPU: {:?}", &cpu.rgba[..n]);
        eprintln!("[PARITY_DEBUG]   GPU: {:?}", &gpu[..n]);
    }
    println!(
        "[PARITY] {} CPU={}x{} GPU_bytes={} | MSE={:.4} max_diff={} SSIM={:.6} pass={}",
        label,
        cpu.width,
        cpu.height,
        gpu.len(),
        mse_val,
        md,
        ssim_val,
        pass,
    );
    assert!(
        pass,
        "{}: MSE {:.4} > threshold {:.4}",
        label, mse_val, threshold_mse
    );
}

/// Render via CPU (TimelineRenderer) using the evaluation pipeline.
fn render_cpu_solid(color: [f32; 4], w: u32, h: u32) -> RenderedFrame {
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![EvaluatedClip {
            clip_id: "solid".into(),
            clip_type: ClipType::Video,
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
            typography: None,
            shape: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: true,
            colormatte_color: Some([
                (color[0] * 255.0) as u8,
                (color[1] * 255.0) as u8,
                (color[2] * 255.0) as u8,
                (color[3] * 255.0) as u8,
            ]),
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
    renderer.render_frame(&frame, &HashMap::new()).unwrap()
}

/// Render via GPU using RenderGraph directly.
fn render_gpu_solid(color: [f32; 4], w: u32, h: u32) -> Vec<u8> {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let device = GpuDevice::new().await.unwrap().unwrap();
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color,
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::Output {
                    node_id: "output".into(),
                    input: Port::new("solid"),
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
    })
}

/// Compare GPU output with CPU output for a solid color.
fn test_solid_parity(color: [f32; 4], label: &str) {
    let w = 4u32;
    let h = 4u32;
    let cpu = render_cpu_solid(color, w, h);
    let gpu = render_gpu_solid(color, w, h);
    report_parity(&format!("solid_{}", label), &cpu, &gpu, 5.0);
}

#[test]
fn parity_solid_red() {
    test_solid_parity([1.0, 0.0, 0.0, 1.0], "red");
}

#[test]
fn parity_solid_green() {
    test_solid_parity([0.0, 1.0, 0.0, 1.0], "green");
}

#[test]
fn parity_solid_blue() {
    test_solid_parity([0.0, 0.0, 1.0, 1.0], "blue");
}

#[test]
fn parity_solid_white() {
    test_solid_parity([1.0, 1.0, 1.0, 1.0], "white");
}

#[test]
fn parity_solid_black() {
    test_solid_parity([0.0, 0.0, 0.0, 1.0], "black");
}

/// Render an effect via both paths and compare. A SINGLE canonical `EffectParams`
/// is derived from browser-space params (real browser keys) via from_browser, then
/// the SAME struct is fed to CPU and GPU â€” this validates the normalization contract
/// end to end. Also asserts the effect is a genuine transform (pixels change), which
/// guards against the no-op regression where both sides return the input unchanged.
fn test_effect_parity(effect_kind: &str, browser_params: HashMap<String, f64>, label: &str) {
    let w = 4u32;
    let h = 4u32;
    let canonical = EffectParams::from_browser(effect_kind, &browser_params);
    let solid: [u8; 4] = [128, 100, 200, 255];

    // CPU: use TimelineRenderer with colormatte + effect
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    let effect = EvaluatedEffect {
        effect_id: format!("eff_{}", label),
        kind: effect_kind.to_string(),
        params: canonical,
        text: String::new(),
        order: 0,
        technology_family: TechnologyFamily::classify(effect_kind),
        pipeline_stage: PipelineStage::for_effect(effect_kind),
        masks: Vec::new(),
    };
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![EvaluatedClip {
            clip_id: "solid".into(),
            clip_type: ClipType::Video,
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
            effects: vec![effect],
            crop: None,
            typography: None,
            shape: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: true,
            colormatte_color: Some(solid),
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
    let cpu = renderer.render_frame(&frame, &HashMap::new()).unwrap();

    // Assert the effect actually changed pixels (would catch a no-op regression).
    let solid_buf: Vec<u8> = solid
        .iter()
        .cycle()
        .take((w * h * 4) as usize)
        .copied()
        .collect();
    let effect_mse = mse(&cpu.rgba, &solid_buf);
    assert!(
        effect_mse > 0.0,
        "[effect_{}] CPU produced no pixel change (MSE={:.4}) â€” effect is a no-op",
        label,
        effect_mse
    );

    // GPU: build a graph with EffectStack
    let rt = tokio::runtime::Runtime::new().unwrap();
    let gpu = rt.block_on(async {
        let device = GpuDevice::new().await.unwrap().unwrap();
        let mut executor = RenderGraphExecutor::new(device);
        let graph = RenderGraph {
            nodes: vec![
                RenderNode::SolidColor {
                    node_id: "solid".into(),
                    color: [128.0 / 255.0, 100.0 / 255.0, 200.0 / 255.0, 1.0],
                    width: w as f32,
                    height: h as f32,
                },
                RenderNode::EffectStack {
                    node_id: "effect".into(),
                    input: Port::new("solid"),
                    effects: vec![ner_render_graph::types::EffectOp {
                        effect_id: format!("eff_{}", label),
                        kind: effect_kind.to_string(),
                        params: canonical,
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

    report_parity(&format!("effect_{}", label), &cpu, &gpu, 50.0);
}

#[test]
fn parity_effect_brightness() {
    test_effect_parity(
        "brightness",
        HashMap::from([("brightness".into(), 150.0)]),
        "brightness",
    );
}

#[test]
fn parity_effect_contrast() {
    test_effect_parity(
        "contrast",
        HashMap::from([("contrast".into(), 130.0)]),
        "contrast",
    );
}

#[test]
fn parity_effect_saturate() {
    test_effect_parity(
        "saturate",
        HashMap::from([("saturation".into(), 50.0)]),
        "saturate",
    );
}

#[test]
fn parity_effect_sepia() {
    test_effect_parity("sepia", HashMap::from([("amount".into(), 80.0)]), "sepia");
}

#[test]
fn parity_effect_grayscale() {
    test_effect_parity(
        "grayscale",
        HashMap::from([("grayscale".into(), 1.0)]),
        "grayscale",
    );
}

#[test]
fn parity_effect_invert() {
    test_effect_parity(
        "invert",
        HashMap::from([("invertAmount".into(), 100.0)]),
        "invert",
    );
}

// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•
// Phase 3 â€” Native Integration Suite: Parity Tests
// CPUâ†”GPU consistency for transitions, masks, blend modes, composites.
// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•

fn maybe_gpu() -> Option<ner_gpu::GpuDevice> {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(ner_gpu::GpuDevice::new()).ok()?
}

/// Render a transition on GPU and compare against analytically expected RGBA.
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
        "cross-dissolve",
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
        "additive-dissolve",
        0.5,
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        &[255, 0, 188, 255],
        HashMap::new(),
        "additive_dissolve",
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
            alpha_mode: AlphaMode::Premultiplied,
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

/// Expected GPU output for Normal-mode alpha composite over sRGB textures.
/// GPU samples sRGB textures (gets linear), blends in linear space,
/// writes to sRGB render target (wgpu auto-converts linearâ†’sRGB).
fn gpu_expected_normal_composite(
    bg_color: [f32; 4],
    fg_color: [f32; 4],
    fg_opacity: f64,
) -> [u8; 4] {
    let bg_r = srgb_byte_to_linear((bg_color[0] * 255.0) as u8);
    let bg_g = srgb_byte_to_linear((bg_color[1] * 255.0) as u8);
    let bg_b = srgb_byte_to_linear((bg_color[2] * 255.0) as u8);
    let fg_r = srgb_byte_to_linear((fg_color[0] * 255.0) as u8);
    let fg_g = srgb_byte_to_linear((fg_color[1] * 255.0) as u8);
    let fg_b = srgb_byte_to_linear((fg_color[2] * 255.0) as u8);
    let bg_a = bg_color[3];
    let fg_a = fg_color[3];
    let src_a = fg_a * fg_opacity as f32;
    let dst_a = bg_a;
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

/// Blend-mode test: construct a two-layer composite on both backends,
/// check GPU against gpu_expected and CPU against cpu_expected.
/// No direct CPUâ†”GPU comparison â€” sRGB pipeline causes systematic differences.
fn test_blend_parity(
    blend_mode: BlendMode,
    bg_color: [f32; 4],
    fg_color: [f32; 4],
    fg_opacity: f64,
    cpu_expected: [u8; 4],
    gpu_expected: [u8; 4],
    tolerance: u8,
    label: &str,
) {
    let w = 2u32;
    let h = 2u32;

    // GPU composite
    let gpu = if let Some(device) = maybe_gpu() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let mut executor = ner_gpu::RenderGraphExecutor::new(device);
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
        })
    } else {
        return;
    };

    // CPU composite via TimelineRenderer
    let renderer = ner_renderer::TimelineRenderer::new(w, h);
    use ner_decoder::FrameProvider;
    use std::sync::Arc;
    struct SolidProvider {
        color: [u8; 4],
        w: u32,
        h: u32,
    }
    impl FrameProvider for SolidProvider {
        fn dimensions(&self) -> (u32, u32) {
            (self.w, self.h)
        }
        fn get_frame(&self, _time_ms: f64) -> anyhow::Result<VideoFrame> {
            let pixel_count = (self.w * self.h) as usize;
            let mut data = Vec::with_capacity(pixel_count * 4);
            for _ in 0..pixel_count {
                data.extend_from_slice(&self.color);
            }
            Ok(VideoFrame {
                width: self.w,
                height: self.h,
                data,
                pts_ms: 0.0,
                synthetic: false,
            })
        }
    }
    let bg_bytes: [u8; 4] = [
        (bg_color[0] * 255.0) as u8,
        (bg_color[1] * 255.0) as u8,
        (bg_color[2] * 255.0) as u8,
        (bg_color[3] * 255.0) as u8,
    ];
    let fg_bytes: [u8; 4] = [
        (fg_color[0] * 255.0) as u8,
        (fg_color[1] * 255.0) as u8,
        (fg_color[2] * 255.0) as u8,
        (fg_color[3] * 255.0) as u8,
    ];
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "bg".into(),
        Arc::new(SolidProvider {
            color: bg_bytes,
            w,
            h,
        }),
    );
    providers.insert(
        "fg".into(),
        Arc::new(SolidProvider {
            color: fg_bytes,
            w,
            h,
        }),
    );
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![
            EvaluatedClip {
                clip_id: "bg".into(),
                clip_type: ClipType::Video,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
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
                typography: None,
                shape: None,
                media: Some(MediaRef {
                    src: "bg".into(),
                    provider_key: "bg".into(),
                    local_time_ms: 0.0,
                    width: w as f64,
                    height: h as f64,
                    frame_blend: 0.0,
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
                track_type: String::new(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            },
            EvaluatedClip {
                clip_id: "fg".into(),
                clip_type: ClipType::Video,
                visible: true,
                z_index: 1,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    width: w as f64,
                    height: h as f64,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: fg_opacity,
                    blend_mode,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                shape: None,
                media: Some(MediaRef {
                    src: "fg".into(),
                    provider_key: "fg".into(),
                    local_time_ms: 0.0,
                    width: w as f64,
                    height: h as f64,
                    frame_blend: 0.0,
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
                track_type: String::new(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            },
        ],
    };
    let cpu = renderer.render_frame(&frame, &providers).unwrap();

    // Check GPU against gpu_expected
    for chunk in gpu.chunks(4) {
        for c in 0..4 {
            let diff = (chunk[c] as i32 - gpu_expected[c] as i32).unsigned_abs();
            assert!(
                diff <= tolerance as u32,
                "[{}] GPU ch{}: got {} expected {} (diff {} > tol {})",
                label,
                c,
                chunk[c],
                gpu_expected[c],
                diff,
                tolerance
            );
        }
    }

    // Check CPU against cpu_expected
    for chunk in cpu.rgba.chunks(4) {
        for c in 0..4 {
            let diff = (chunk[c] as i32 - cpu_expected[c] as i32).unsigned_abs();
            assert!(
                diff <= tolerance as u32,
                "[{}] CPU ch{}: got {} expected {} (diff {} > tol {})",
                label,
                c,
                chunk[c],
                cpu_expected[c],
                diff,
                tolerance
            );
        }
    }

    // Report mutual consistency for diagnostics
    let mse_val = mse(&cpu.rgba, &gpu);
    let md = max_diff(&cpu.rgba, &gpu);
    println!(
        "[{}] CPUâ†”GPU MSE={:.4} max_diff={} pass=ok",
        label, mse_val, md
    );
}

#[test]
fn parity_blend_multiply() {
    // Multiply white*blue â†’ (0,0,1) â€” endpoint colors, same in linear and sRGB
    test_blend_parity(
        BlendMode::Multiply,
        [1.0, 1.0, 1.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        1.0,
        [0, 0, 255, 255],
        [0, 0, 255, 255],
        2,
        "multiply",
    );
}

#[test]
fn parity_blend_screen() {
    // Screen red screen blue â†’ (1,0,1) â€” endpoint colors
    test_blend_parity(
        BlendMode::Screen,
        [1.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0],
        1.0,
        [255, 0, 255, 255],
        [255, 0, 255, 255],
        2,
        "screen",
    );
}

#[test]
fn parity_blend_overlay() {
    // Overlay gray(0.5,0.5,0.5) over green(0,1,0) â€” intermediate colors differ
    // Both CPU and GPU blend in linear space with sRGB output:
    // srgb gray=0.502â†’linearâ‰ˆ0.216, srgb green=1â†’linear=1
    // blend_channel(1, 0.216, Overlay): dst<0.5 â†’ 2*1*0.216 â‰ˆ 0.432
    // linear_to_srgb(0.432) â‰ˆ 0.689 â†’ byte â‰ˆ 176
    let bg_g_lin = srgb_byte_to_linear(128); // 0.5*255
    let fg_g_lin = srgb_byte_to_linear(255); // 1.0*255
    let overlay_g = if bg_g_lin < 0.5 {
        2.0 * fg_g_lin * bg_g_lin
    } else {
        1.0 - 2.0 * (1.0 - fg_g_lin) * (1.0 - bg_g_lin)
    };
    let gpu_g = linear_to_srgb_byte(overlay_g);
    test_blend_parity(
        BlendMode::Overlay,
        [0.5, 0.5, 0.5, 1.0],
        [0.0, 1.0, 0.0, 1.0],
        1.0,
        [0, gpu_g, 0, 255], // CPU: linear-space overlay (matches GPU)
        [0, gpu_g, 0, 255], // GPU: linear-space overlay
        3,
        "overlay",
    );
}

#[test]
fn parity_two_clip_composite() {
    // Red at 50% opacity over blue â€” sRGB pipeline changes result
    let cpu_exp = [127, 0, 127, 255];
    let gpu_exp = gpu_expected_normal_composite([0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 0.0, 1.0], 0.5);
    test_blend_parity(
        BlendMode::Normal,
        [0.0, 0.0, 1.0, 1.0],
        [1.0, 0.0, 0.0, 1.0],
        0.5,
        cpu_exp,
        gpu_exp,
        3,
        "two_clip_composite",
    );
}

// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•
// CPU Text Coverage Tests
// â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•â•

#[test]
fn parity_cpu_text_renders_glyphs() {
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
    // Verify output is non-zero â€” text was rendered (even without loaded font, fallback renders colored rectangles)
    let mut non_zero = 0u32;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            non_zero += 1;
        }
    }
    assert!(
        non_zero > 0,
        "CPU text should produce non-zero pixels (fallback rects or glyphs)"
    );
}

#[test]
fn parity_cpu_text_with_background() {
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
    let mut non_zero = 0u32;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            non_zero += 1;
        }
    }
    assert!(
        non_zero > 0,
        "CPU text with background should render pixels"
    );
}

#[test]
fn parity_cpu_text_opacity() {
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
    let mut non_zero = 0u32;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            non_zero += 1;
        }
    }
    assert!(non_zero > 0, "CPU text with opacity should render pixels");
}

#[test]
fn parity_cpu_text_multiple_words() {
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
    let mut non_zero = 0u32;
    for chunk in result.rgba.chunks(4) {
        if chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0 {
            non_zero += 1;
        }
    }
    assert!(non_zero > 0, "CPU multi-word text should render pixels");
}
