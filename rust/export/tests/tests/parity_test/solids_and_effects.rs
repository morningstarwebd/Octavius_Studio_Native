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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
