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

pub(crate) fn mse(a: &[u8], b: &[u8]) -> f64 {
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
pub(crate) fn max_diff(a: &[u8], b: &[u8]) -> u8 {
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
pub(crate) fn ssim(a: &[u8], b: &[u8]) -> f64 {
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
pub(crate) fn report_parity(label: &str, cpu: &RenderedFrame, gpu: &[u8], threshold_mse: f64) {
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
pub(crate) fn render_cpu_solid(color: [f32; 4], w: u32, h: u32) -> RenderedFrame {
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
pub(crate) fn render_gpu_solid(color: [f32; 4], w: u32, h: u32) -> Vec<u8> {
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
            color_space: ColorSpace::Srgb,
        };
        executor.execute(&graph, &HashMap::new(), 0, 0).unwrap()
    })
}

/// Compare GPU output with CPU output for a solid color.
pub(crate) fn test_solid_parity(color: [f32; 4], label: &str) {
    let w = 4u32;
    let h = 4u32;
    let cpu = render_cpu_solid(color, w, h);
    let gpu = render_gpu_solid(color, w, h);
    report_parity(&format!("solid_{}", label), &cpu, &gpu, 5.0);
}

pub(crate) fn maybe_gpu() -> Option<ner_gpu::GpuDevice> {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(ner_gpu::GpuDevice::new()).ok()?
}

/// Render a transition on GPU and compare against analytically expected RGBA.

/// Compute sRGB byte from linear float (matching wgpu Rgba8UnormSrgb conversion).
pub(crate) fn linear_to_srgb_byte(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        (c * 12.92 * 255.0 + 0.5) as u8
    } else {
        ((1.055 * c.powf(1.0 / 2.4) - 0.055) * 255.0 + 0.5) as u8
    }
}

/// Compute the sRGBâ†’linear conversion for a byte value.
pub(crate) fn srgb_byte_to_linear(b: u8) -> f32 {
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
pub(crate) fn gpu_expected_normal_composite(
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
