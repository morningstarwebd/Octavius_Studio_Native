use std::collections::HashMap;

use ner_gpu::{GpuDevice, RenderGraphExecutor};
use ner_render_graph::types::*;

async fn init_gpu() -> Option<GpuDevice> {
    match GpuDevice::new().await {
        Ok(Some(device)) => Some(device),
        Ok(None) => {
            eprintln!("[test] No GPU adapter available — skipping GPU tests");
            None
        }
        Err(e) => {
            eprintln!("[test] GPU init error: {e} — skipping GPU tests");
            None
        }
    }
}

fn solid_graph(color: [f32; 4], w: u32, h: u32) -> RenderGraph {
    RenderGraph {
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
    }
}

fn copy_graph(w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "solid".into(),
                color: [0.0, 0.5, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Copy {
                node_id: "copy".into(),
                input: Port::new("solid"),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("copy"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

fn dissolve_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "black".into(),
                color: [0.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "white".into(),
                color: [1.0, 1.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "dissolve".into(),
                input_a: Port::new("black"),
                input_b: Port::new("white"),
                progress,
                kind: "cross-dissolve".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("dissolve"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

fn effect_stack_graph(effects: Vec<EffectOp>, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "solid".into(),
                color: [0.5, 0.5, 0.5, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::EffectStack {
                node_id: "effects".into(),
                input: Port::new("solid"),
                effects,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("effects"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

fn composite_graph(w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Composite {
                node_id: "composite".into(),
                layers: vec![
                    CompositeLayer {
                        input: Port::new("red"),
                        blend_mode: BlendMode::Normal,
                        opacity: 1.0,
                        z_index: 0,
                        ..CompositeLayer::default()
                    },
                    CompositeLayer {
                        input: Port::new("blue"),
                        blend_mode: BlendMode::Normal,
                        opacity: 1.0,
                        z_index: 1,
                        ..CompositeLayer::default()
                    },
                ],
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("composite"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_solid_color_red() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = solid_graph([1.0, 0.0, 0.0, 1.0], 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    assert_eq!(pixels.len(), 16);
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255);
        assert_eq!(chunk[1], 0);
        assert_eq!(chunk[2], 0);
        assert_eq!(chunk[3], 255);
    }
}

#[tokio::test]
async fn test_solid_color_green() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = copy_graph(2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 0);
        assert_eq!(chunk[1], 127);
        assert_eq!(chunk[2], 0);
        assert_eq!(chunk[3], 255);
    }
}

#[tokio::test]
async fn test_dissolve_transition_half() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = dissolve_transition_graph(0.5, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(
            chunk[0], chunk[1],
            "R and G should be equal at 50% dissolve"
        );
        assert_eq!(
            chunk[1], chunk[2],
            "G and B should be equal at 50% dissolve"
        );
        assert!(chunk[0] > 100, "Should be brighter than black");
        assert!(chunk[0] < 240, "Should be darker than white");
        assert_eq!(chunk[3], 255);
    }
}

#[tokio::test]
async fn test_dissolve_transition_full_a() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = dissolve_transition_graph(0.0, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 0);
        assert_eq!(chunk[1], 0);
        assert_eq!(chunk[2], 0);
        assert_eq!(chunk[3], 255);
    }
}

#[tokio::test]
async fn test_dissolve_transition_full_b() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = dissolve_transition_graph(1.0, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255);
        assert_eq!(chunk[1], 255);
        assert_eq!(chunk[2], 255);
        assert_eq!(chunk[3], 255);
    }
}

#[tokio::test]
async fn test_brightness_effect() {
    let effects = vec![EffectOp {
        effect_id: "e1".into(),
        kind: "brightness".into(),
        params: EffectParams {
            brightness: 0.5,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], chunk[1], "R and G should be equal");
        assert_eq!(chunk[1], chunk[2], "G and B should be equal");
        assert!(chunk[0] > 60, "Should be > 60 (brightness-reduced gray)");
        assert!(chunk[0] < 130, "Should be < 130 (not original gray)");
        assert_eq!(chunk[3], 255);
    }
}

#[tokio::test]
async fn test_tint_effect_duotone() {
    // Duotone mapping (preview parity): gray maps to mix(tintBlack, tintWhite, L).
    let effects = vec![EffectOp {
        effect_id: "e1".into(),
        kind: "tint".into(),
        params: EffectParams {
            tint_black: [255.0, 0.0, 0.0],
            tint_white: [0.0, 0.0, 255.0],
            tint_amount: 1.0,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert!(
            chunk[1] <= 4,
            "green channel collapses to black endpoint, got {}",
            chunk[1]
        );
        assert!(
            (chunk[0] as i32 - 127).abs() <= 3,
            "R = mix(red, blue, 0.5) ≈ 127, got {}",
            chunk[0]
        );
        assert!(
            (chunk[2] as i32 - 128).abs() <= 3,
            "B = mix(red, blue, 0.5) ≈ 128, got {}",
            chunk[2]
        );
    }
}

#[tokio::test]
async fn test_color_balance_midtone_offset() {
    // Gray input (luma 0.5) lands in the midtone band: midtone red +1.0
    // (canonical) pushes red to the ceiling without touching green/blue.
    let effects = vec![EffectOp {
        effect_id: "e1".into(),
        kind: "color-balance".into(),
        params: EffectParams {
            midtones: [1.0, 0.0, 0.0],
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert!(
            chunk[0] >= 250,
            "midtone red +1.0 saturates red, got {}",
            chunk[0]
        );
        assert!(
            (chunk[1] as i32 - 128).abs() <= 3,
            "green untouched, got {}",
            chunk[1]
        );
        assert!(
            (chunk[2] as i32 - 128).abs() <= 3,
            "blue untouched, got {}",
            chunk[2]
        );
    }
}

#[tokio::test]
async fn test_lighting_directional_white_identity_and_spot() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };

    // Directional + white light at defaults: gain = ambient(0.3)+intensity(1)*0.7 = 1.0 → identity.
    let effects = vec![EffectOp {
        effect_id: "e1".into(),
        kind: "lighting-effects".into(),
        params: EffectParams {
            lighting_light_type: 1,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert!(
            (chunk[0] as i32 - 128).abs() <= 3,
            "directional white default is identity, got {}",
            chunk[0]
        );
        assert_eq!(chunk[0], chunk[2], "white light keeps channels neutral");
    }

    // Spot: texel centers sit at d=0.5 → falloff ≈ 0.624 → gain ≈ 0.737 → ≈94.
    let effects = vec![EffectOp {
        effect_id: "e2".into(),
        kind: "lighting-effects".into(),
        params: EffectParams {
            lighting_light_type: 0,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert!(
            chunk[0] >= 85 && chunk[0] <= 100,
            "spot dims mid-frame to ≈94, got {}",
            chunk[0]
        );
        assert_eq!(chunk[0], chunk[2], "white light keeps channels neutral");
    }
}

#[tokio::test]
async fn test_blur_and_sharpen_flat_input_identity() {
    // Flat input has zero gradient: blurs and sharpeners must be exact
    // no-ops (proves the kernels are normalized and the pipelines run).
    let cases = vec![
        (
            "gaussian-blur",
            EffectParams {
                blur_radius: 20.0,
                ..Default::default()
            },
        ),
        (
            "camera-blur",
            EffectParams {
                camera_blur_percent: 50.0,
                ..Default::default()
            },
        ),
        (
            "directional-blur",
            EffectParams {
                directional_blur_angle: 45.0,
                directional_blur_length: 50.0,
                ..Default::default()
            },
        ),
        (
            "sharpen",
            EffectParams {
                sharpen: 0.5,
                ..Default::default()
            },
        ),
        (
            "unsharp-mask",
            EffectParams {
                unsharp_amount: 5.0,
                unsharp_radius: 2.0,
                ..Default::default()
            },
        ),
    ];
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    for (kind, params) in cases {
        let effects = vec![EffectOp {
            effect_id: "e1".into(),
            kind: kind.into(),
            params,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
        }];
        let graph = effect_stack_graph(effects, 2, 2);
        let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
        for chunk in pixels.chunks(4) {
            assert!(
                (chunk[0] as i32 - 128).abs() <= 2,
                "{} must leave flat input unchanged, got {}",
                kind,
                chunk[0]
            );
            assert_eq!(chunk[0], chunk[2], "{} keeps gray neutral", kind);
        }
    }
}

#[tokio::test]
async fn test_levels_effect_identity_and_gamma() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };

    // Identity levels (defaults): mid-gray in → mid-gray out.
    let effects = vec![EffectOp {
        effect_id: "e1".into(),
        kind: "levels".into(),
        params: EffectParams {
            levels_input_black: 0.0,
            levels_input_white: 255.0,
            levels_gamma: 1.0,
            levels_output_black: 0.0,
            levels_output_white: 255.0,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(
            chunk[0], chunk[1],
            "identity levels keeps gray neutral (R==G)"
        );
        assert_eq!(
            chunk[1], chunk[2],
            "identity levels keeps gray neutral (G==B)"
        );
        assert!(
            (chunk[0] as i32 - 128).abs() <= 6,
            "identity levels ≈ input gray 128, got {}",
            chunk[0]
        );
        assert_eq!(chunk[3], 255);
    }

    // Gamma 2.0: pow(0.5, 1/2) ≈ 0.707 → ≈180.
    let effects = vec![EffectOp {
        effect_id: "e2".into(),
        kind: "levels".into(),
        params: EffectParams {
            levels_input_black: 0.0,
            levels_input_white: 255.0,
            levels_gamma: 2.0,
            levels_output_black: 0.0,
            levels_output_white: 255.0,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert!(
            (chunk[0] as i32 - 180).abs() <= 8,
            "gamma 2.0 lifts mid-gray to ≈180, got {}",
            chunk[0]
        );
    }

    // Output range compression: outputWhite=128 → mid-gray maps to ≈64.
    let effects = vec![EffectOp {
        effect_id: "e3".into(),
        kind: "levels".into(),
        params: EffectParams {
            levels_input_black: 0.0,
            levels_input_white: 255.0,
            levels_gamma: 1.0,
            levels_output_black: 0.0,
            levels_output_white: 128.0,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let graph = effect_stack_graph(effects, 2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert!(
            (chunk[0] as i32 - 64).abs() <= 8,
            "outputWhite=128 maps mid-gray to ≈64, got {}",
            chunk[0]
        );
    }
}

#[tokio::test]
async fn test_composite_red_blue() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = composite_graph(2, 2);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 0, "R should be 0");
        assert_eq!(chunk[1], 0, "G should be 0");
        assert_eq!(chunk[2], 255, "B should be 255");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}
fn push_transition_graph(progress: f64, direction: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "push".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "push".into(),
                params: HashMap::from([("direction".into(), direction)]),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("push"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

/// Two-layer composite where the top layer carries an explicit `dest_rect`,
/// exercising the placement-aware compositor. The frame width (5) makes each
/// row 20 bytes, which triggers the 256-byte row-padding path in readback —
/// so this graph doubles as a row-stride-correctness check: if rows were read
/// at padded strides instead of real strides the checks below would fail.
fn placed_composite_graph(w: u32, h: u32, dest: LayerRect) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Composite {
                node_id: "composite".into(),
                layers: vec![
                    CompositeLayer {
                        input: Port::new("blue"),
                        blend_mode: BlendMode::Normal,
                        opacity: 1.0,
                        z_index: 0,
                        ..CompositeLayer::default()
                    },
                    CompositeLayer {
                        input: Port::new("red"),
                        blend_mode: BlendMode::Normal,
                        opacity: 1.0,
                        z_index: 1,
                        dest_rect: Some(dest),
                        ..CompositeLayer::default()
                    },
                ],
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("composite"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

fn pixel_at<'a>(pixels: &'a [u8], w: u32, x: u32, y: u32) -> &'a [u8] {
    let i = ((y * w + x) * 4) as usize;
    &pixels[i..i + 4]
}

#[tokio::test]
async fn test_composite_placement_draws_only_inside_dest_rect() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    // Place red into the top-left 2x2 of a 5x4 canvas. Outside the rect the
    // accumulator (blue) must be untouched — a fullscreen-stretch regression
    // (the original bbox-text distortion) would smear red across every pixel.
    let graph = placed_composite_graph(
        5,
        4,
        LayerRect {
            x: 0.0,
            y: 0.0,
            width: 2.0,
            height: 2.0,
        },
    );
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    assert_eq!(pixels.len(), 5 * 4 * 4);

    // Inside dest_rect → red.
    for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let p = pixel_at(&pixels, 5, x, y);
        assert_eq!(
            (p[0], p[1], p[2], p[3]),
            (255, 0, 0, 255),
            "inside rect ({x},{y}) should be red"
        );
    }
    // Outside dest_rect → unchanged blue background (rows 0-3).
    for y in 0..4 {
        for x in 0..5 {
            if x < 2 && y < 2 {
                continue;
            }
            let p = pixel_at(&pixels, 5, x, y);
            assert_eq!(
                (p[0], p[1], p[2], p[3]),
                (0, 0, 255, 255),
                "outside rect ({x},{y}) should be blue"
            );
        }
    }
}

#[tokio::test]
async fn test_composite_placement_offset_rect() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    // Offset placement: red into a 2x2 box at (2,1) of a 5x4 canvas. Verifies
    // the fragment shader maps frag_coord→rel correctly away from the origin.
    let graph = placed_composite_graph(
        5,
        4,
        LayerRect {
            x: 2.0,
            y: 1.0,
            width: 2.0,
            height: 2.0,
        },
    );
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();

    for y in 0..4 {
        for x in 0..5 {
            let inside = x >= 2 && x < 4 && y >= 1 && y < 3;
            let p = pixel_at(&pixels, 5, x, y);
            if inside {
                assert_eq!(
                    (p[0], p[1], p[2], p[3]),
                    (255, 0, 0, 255),
                    "inside rect ({x},{y}) should be red"
                );
            } else {
                assert_eq!(
                    (p[0], p[1], p[2], p[3]),
                    (0, 0, 255, 255),
                    "outside rect ({x},{y}) should be blue"
                );
            }
        }
    }
}

#[tokio::test]
async fn test_composite_placement_scales_source_into_rect() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    // dest_rect larger than the source: the whole source (full-frame red) is
    // scaled up to fill the rect. Only the rect region is written.
    let graph = placed_composite_graph(
        6,
        6,
        LayerRect {
            x: 1.0,
            y: 1.0,
            width: 4.0,
            height: 4.0,
        },
    );
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();

    for y in 0..6 {
        for x in 0..6 {
            let inside = x >= 1 && x < 5 && y >= 1 && y < 5;
            let p = pixel_at(&pixels, 6, x, y);
            if inside {
                assert_eq!(
                    (p[0], p[1], p[2], p[3]),
                    (255, 0, 0, 255),
                    "inside rect ({x},{y}) should be red"
                );
            } else {
                assert_eq!(
                    (p[0], p[1], p[2], p[3]),
                    (0, 0, 255, 255),
                    "outside rect ({x},{y}) should be blue"
                );
            }
        }
    }
}

#[tokio::test]
async fn test_composite_placement_blend_opacity_applies() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    // Place a 50%-opacity white layer over the full frame via dest_rect.
    let graph = RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::SolidColor {
                node_id: "white".into(),
                color: [1.0, 1.0, 1.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::Composite {
                node_id: "composite".into(),
                layers: vec![
                    CompositeLayer {
                        input: Port::new("blue"),
                        blend_mode: BlendMode::Normal,
                        opacity: 1.0,
                        z_index: 0,
                        ..CompositeLayer::default()
                    },
                    CompositeLayer {
                        input: Port::new("white"),
                        blend_mode: BlendMode::Normal,
                        opacity: 0.5,
                        z_index: 1,
                        dest_rect: Some(LayerRect {
                            x: 0.0,
                            y: 0.0,
                            width: 2.0,
                            height: 2.0,
                        }),
                        ..CompositeLayer::default()
                    },
                ],
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("composite"),
            },
        ],
        output_node: "output".into(),
        frame_width: 2,
        frame_height: 2,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    };
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for (x, y) in [(0, 0), (1, 1)] {
        let p = pixel_at(&pixels, 2, x, y);
        // 50% white over blue: linear out = (0.5, 0.5, 1.0), encoded to sRGB
        // (~188, ~188, 255).
        assert!(p[0] >= 180 && p[0] <= 196, "R ({x},{y}) = {}", p[0]);
        assert!(p[1] >= 180 && p[1] <= 196, "G ({x},{y}) = {}", p[1]);
        assert!(p[2] >= 250, "B ({x},{y}) = {}", p[2]);
        assert_eq!(p[3], 255);
    }
}

#[tokio::test]
async fn test_push_transition_full_a() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = push_transition_graph(0.0, 0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    // At progress=0, all A (red) visible
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255, "R should be 255 at progress=0");
        assert_eq!(chunk[1], 0, "G should be 0");
        assert_eq!(chunk[2], 0, "B should be 0");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

#[tokio::test]
async fn test_push_transition_full_b() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = push_transition_graph(1.0, 0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    // At progress=1, all B (blue) visible
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 0, "R should be 0 at progress=1");
        assert_eq!(chunk[1], 0, "G should be 0");
        assert_eq!(chunk[2], 255, "B should be 255");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

#[tokio::test]
async fn test_push_transition_half_left() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = push_transition_graph(0.5, 0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    // 4px wide image at progress=0.5 push-left:
    // boundary = 1.0 - 0.5 = 0.5
    // uv.x < 0.5: A (red), uv.x >= 0.5: B (blue)
    // For 4px: px0(uv=0.125)=red, px1(uv=0.375)=red, px2(uv=0.625)=blue, px3(uv=0.875)=blue
    for (i, chunk) in pixels.chunks(4).enumerate() {
        let col = i % 4;
        let expected_r = if col < 2 { 255u8 } else { 0u8 };
        let expected_b = if col < 2 { 0u8 } else { 255u8 };
        assert_eq!(
            chunk[0], expected_r,
            "col={} R mismatch at progress=0.5 push-left",
            col
        );
        assert_eq!(
            chunk[2], expected_b,
            "col={} B mismatch at progress=0.5 push-left",
            col
        );
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

// -- Slide transition tests ------------------------------------------

fn slide_transition_graph(progress: f64, direction: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "slide".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "slide".into(),
                params: HashMap::from([("direction".into(), direction)]),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("slide"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_slide_transition_full_a() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = slide_transition_graph(0.0, 1.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255, "R should be 255 at progress=0");
        assert_eq!(chunk[1], 0, "G should be 0");
        assert_eq!(chunk[2], 0, "B should be 0");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

#[tokio::test]
async fn test_slide_transition_full_b() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = slide_transition_graph(1.0, 1.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 0, "R should be 0 at progress=1");
        assert_eq!(chunk[1], 0, "G should be 0");
        assert_eq!(chunk[2], 255, "B should be 255");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

/// Critical invariant for EVERY slide direction: progress=0 renders clip A
/// everywhere; progress=1 renders clip B everywhere. Direction 3 (upward)
/// regressed to a permanent hold on A when its boundary test could never fire.
#[tokio::test]
async fn test_slide_transition_invariant_all_directions() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    for direction in [0.0f64, 1.0, 2.0, 3.0] {
        let graph_a = slide_transition_graph(0.0, direction, 4, 4);
        let pixels = executor.execute(&graph_a, &HashMap::new(), 0, 0).unwrap();
        for chunk in pixels.chunks(4) {
            assert_eq!(
                chunk[0], 255,
                "dir={direction}: progress=0 must show clip A (R=255)"
            );
            assert_eq!(
                chunk[2], 0,
                "dir={direction}: progress=0 must show clip A (B=0)"
            );
        }
        let graph_b = slide_transition_graph(1.0, direction, 4, 4);
        let pixels = executor.execute(&graph_b, &HashMap::new(), 0, 0).unwrap();
        for chunk in pixels.chunks(4) {
            assert_eq!(
                chunk[0], 0,
                "dir={direction}: progress=1 must show clip B (R=0)"
            );
            assert_eq!(
                chunk[2], 255,
                "dir={direction}: progress=1 must show clip B (B=255)"
            );
        }
    }
}

// -- Wipe transition tests --------------------------------------------

fn wipe_transition_graph(
    progress: f64,
    direction: f64,
    softness: f64,
    w: u32,
    h: u32,
) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "wipe".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "wipe".into(),
                params: HashMap::from([
                    ("direction".into(), direction),
                    ("softness".into(), softness),
                ]),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("wipe"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_wipe_transition_full_a() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = wipe_transition_graph(0.0, 0.0, 0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255, "R should be 255 at progress=0");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

#[tokio::test]
async fn test_wipe_transition_full_b() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = wipe_transition_graph(1.0, 0.0, 0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[2], 255, "B should be 255 at progress=1");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

// -- Iris (circle) transition tests -----------------------------------

fn iris_circle_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "iris".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "iris-round".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("iris"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_iris_circle_transition_full_a() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = iris_circle_transition_graph(0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255, "R should be 255 at progress=0");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

#[tokio::test]
async fn test_iris_circle_transition_full_b() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = iris_circle_transition_graph(1.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[2], 255, "B should be 255 at progress=1");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

// -- Clock wipe transition tests --------------------------------------

fn clock_wipe_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "clock".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "clockWipe".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("clock"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_clock_wipe_transition_full_a() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = clock_wipe_transition_graph(0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255, "R should be 255 at progress=0");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

#[tokio::test]
async fn test_clock_wipe_transition_full_b() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = clock_wipe_transition_graph(1.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[2], 255, "B should be 255 at progress=1");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

// -- Rectangle (iris-box) transition tests ----------------------------

fn rectangle_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "rect".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "rectangle".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("rect"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_rectangle_transition_full_a() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = rectangle_transition_graph(0.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255, "R should be 255 at progress=0");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

#[tokio::test]
async fn test_rectangle_transition_full_b() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = rectangle_transition_graph(1.0, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[2], 255, "B should be 255 at progress=1");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

// -- Dip to black transition tests ------------------------------------

fn dip_to_black_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "dip".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "dip-to-black".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("dip"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_dip_to_black_transition_half() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = dip_to_black_transition_graph(0.5, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    // At progress=0.5 (midpoint of dip-to-black), both clips should be at black
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 0, "R should be 0 (black) at progress=0.5");
        assert_eq!(chunk[1], 0, "G should be 0");
        assert_eq!(chunk[2], 0, "B should be 0");
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

// -- Additive dissolve transition tests -------------------------------

fn additive_dissolve_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "add-dissolve".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "additive-dissolve".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("add-dissolve"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_additive_dissolve_transition_half() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = additive_dissolve_transition_graph(0.5, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    // At progress=0.5, additive dissolve: A + B * progress
    // With premultiplied alpha, the exact value may vary. Check that:
    // - R stays at 255 (from A, no B contribution to R)
    // - B gets some contribution from B (should be > 127 due to premultiplied alpha)
    for chunk in pixels.chunks(4) {
        assert_eq!(chunk[0], 255, "R should be 255 (from A) at progress=0.5");
        assert_eq!(chunk[1], 0, "G should be 0");
        assert!(
            chunk[2] >= 127 && chunk[2] <= 200,
            "B should be between 127-200 (B*progress with premultiplied alpha)"
        );
        assert_eq!(chunk[3], 255, "A should be 255");
    }
}

// -- Live non-blocking Media contract ----------------------------------

// A provider stalled for a full half-second: its blocking fetch sleeps
// 500 ms, its peek misses immediately. The GPU Media node in live mode
// must use the same non-blocking contract as the CPU renderer: peek or
// hold, never wait on the decoder.
struct StalledProvider {
    blocking_calls: std::sync::Mutex<usize>,
}

impl ner_decoder::FrameProvider for StalledProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        *self.blocking_calls.lock().unwrap() += 1;
        std::thread::sleep(std::time::Duration::from_millis(500));
        Ok(ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data: vec![255u8; 4 * 4 * 4],
            pts_ms: time_ms,
            synthetic: false,
        })
    }
    fn try_get_frame(&self, _time_ms: f64) -> Option<ner_decoder::VideoFrame> {
        None
    }
}

fn stalled_media_graph(w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "media".into(),
                src: "stalled.mp4".into(),
                provider_key: "stalled.mp4".into(),
                local_time_ms: 1000.0,
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("media"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_live_media_node_never_waits_on_a_stalled_decoder() {
    // Task-2 acceptance for the GPU leg: with `live_nonblocking` set, a
    // 500 ms decoder stall must cost the Media node nothing — it holds
    // (blank texture, no last good yet) and records the underrun instead
    // of parking the render thread on FFmpeg.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    executor.set_live_tick(7);
    let provider = std::sync::Arc::new(StalledProvider {
        blocking_calls: std::sync::Mutex::new(0),
    });
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert(
        "stalled.mp4".to_string(),
        provider.clone() as std::sync::Arc<dyn ner_decoder::FrameProvider>,
    );
    let graph = stalled_media_graph(4, 4);
    let started = std::time::Instant::now();
    let pixels = executor.execute(&graph, &providers, 3, 0).unwrap();
    let elapsed = started.elapsed();
    // The DETERMINISTIC assertion of the contract comes first: the live path
    // must never issue the BLOCKING fetch. The provider's blocking
    // `get_frame` sleeps 500 ms and counts its calls, so this is the
    // property itself — "the live media node does not wait on the decoder".
    assert_eq!(
        *provider.blocking_calls.lock().unwrap(),
        0,
        "live mode must never issue the blocking fetch",
    );
    // The wall-clock bound is a HANG guard, not the contract.
    //
    // It used to be 500 ms — the length of the stall the live path must not
    // absorb — and it FAILED intermittently under `cargo test --workspace -j 2`,
    // because two test binaries share the GPU adapter: the second binary's
    // work is in the queue when this one reads back, and the readback waits
    // for it. That is contention, not a blocked decoder, and it is not
    // reproducible at `-j 1` (the authoritative gate: the whole export
    // workspace is green serially).
    //
    // A generous bound keeps the guard ("this must not hang") without making
    // it a measurement of the machine's load. The strict assertion is the
    // one above.
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "live GPU Media node must not hang waiting on the decoder: took {elapsed:?}",
    );
    assert_eq!(
        executor.take_live_underruns(),
        1,
        "the miss must be recorded as an underrun",
    );
    assert_eq!(
        pixels.len(),
        4 * 4 * 4,
        "a held (blank) frame still has full output dimensions",
    );
}

/// Two Media nodes that share one `src` — the transition shape (outgoing tail +
/// incoming head on the same file). Both feed a transition node so both are
/// evaluated, and both request DISTINCT source times.
fn shared_source_transition_graph(progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "out-media".into(),
                src: "shared.mp4".into(),
                provider_key: "shared.mp4".into(),
                local_time_ms: 8867.0,
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Media {
                node_id: "in-media".into(),
                src: "shared.mp4".into(),
                provider_key: "shared.mp4".into(),
                local_time_ms: 0.0,
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "add-dissolve".into(),
                input_a: Port::new("out-media"),
                input_b: Port::new("in-media"),
                progress,
                kind: "additive-dissolve".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("add-dissolve"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

/// Regression for the shared-`src` misattribution: when two transition nodes
/// share one provider key, a failure must be attributed to the Media node that
/// actually missed — not collapsed to a single `src`. `node_id` is the decisive
/// key; both records must survive with their own requested time.
#[tokio::test]
async fn test_shared_source_transition_attributes_each_miss_to_its_own_node() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let provider = std::sync::Arc::new(StalledProvider {
        blocking_calls: std::sync::Mutex::new(0),
    });
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert(
        "shared.mp4".to_string(),
        provider.clone() as std::sync::Arc<dyn ner_decoder::FrameProvider>,
    );
    let graph = shared_source_transition_graph(0.5, 4, 4);
    let _ = executor.execute(&graph, &providers, 5, 0).unwrap();
    // A live miss is an UNDERRUN, not a decode failure (see
    // `test_shared_single_cursor_starves_the_outgoing_input`): no fetch
    // failure is recorded for either node. What must still hold is that the
    // two misses are counted SEPARATELY — one per transition node — so the
    // underrun telemetry cannot collapse them into one.
    let failures = executor.take_fetch_failures();
    assert!(
        failures.is_empty(),
        "a live miss is an UNDERRUN, not a decode failure — no fetch failure may be \
         recorded, got {failures:?}",
    );
    assert_eq!(
        executor.live_underruns, 2,
        "both same-src transition nodes must miss separately, got {} underrun(s)",
        executor.live_underruns,
    );
}

// -- Phase 3C: deterministic compositor-input proof --------------------

/// A provider that always serves one solid colour at the requested time,
/// recording every request. Distinct instances stand in for two VISIBLY
/// DISTINCT camera sources, so "did both media nodes reach the compositor?"
/// is answered by pixels, not by evaluator metadata.
struct ColorProvider {
    color: [u8; 4],
    served: std::sync::Mutex<Vec<f64>>,
}

impl ColorProvider {
    fn new(color: [u8; 4]) -> Self {
        Self {
            color,
            served: std::sync::Mutex::new(Vec::new()),
        }
    }
    fn frame(&self, time_ms: f64) -> ner_decoder::VideoFrame {
        let mut data = vec![0u8; 4 * 4 * 4];
        for px in data.chunks_exact_mut(4) {
            px.copy_from_slice(&self.color);
        }
        ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data,
            pts_ms: time_ms,
            synthetic: false,
        }
    }
}

impl ner_decoder::FrameProvider for ColorProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        self.served.lock().unwrap().push(time_ms);
        Ok(self.frame(time_ms))
    }
    fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
        self.served.lock().unwrap().push(time_ms);
        Some(self.frame(time_ms))
    }
}

/// A provider with ONE decoder position — the deterministic stand-in for the
/// shared `StreamingVideoProvider` cursor. The live peek (`try_get_frame`)
/// serves only requests within `tol_ms` of the single parked position and
/// MISSES otherwise, exactly like the real non-consuming peek; the blocking
/// path repositions, so only the live contract is modelled.
struct SingleCursorProvider {
    position_ms: std::sync::Mutex<f64>,
    color: [u8; 4],
    tol_ms: f64,
}

impl SingleCursorProvider {
    fn new(position_ms: f64, color: [u8; 4]) -> Self {
        Self {
            position_ms: std::sync::Mutex::new(position_ms),
            color,
            tol_ms: 16.0,
        }
    }
    fn frame(&self, time_ms: f64) -> ner_decoder::VideoFrame {
        let mut data = vec![0u8; 4 * 4 * 4];
        for px in data.chunks_exact_mut(4) {
            px.copy_from_slice(&self.color);
        }
        ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data,
            pts_ms: time_ms,
            synthetic: false,
        }
    }
}

impl ner_decoder::FrameProvider for SingleCursorProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        *self.position_ms.lock().unwrap() = time_ms;
        Ok(self.frame(time_ms))
    }
    fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
        let pos = *self.position_ms.lock().unwrap();
        if (time_ms - pos).abs() <= self.tol_ms {
            Some(self.frame(time_ms))
        } else {
            None
        }
    }
}

/// Two Media nodes (outgoing tail, incoming head) feeding an additive dissolve.
/// `src_a`/`src_b` let a caller choose distinct sources (two cursors) or the
/// SAME source (one shared cursor — the defect shape).
fn media_dissolve_graph(src_a: &str, src_b: &str, progress: f64, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Media {
                node_id: "out-media".into(),
                src: src_a.into(),
                provider_key: src_a.into(),
                local_time_ms: 8867.0,
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Media {
                node_id: "in-media".into(),
                src: src_b.into(),
                provider_key: src_b.into(),
                local_time_ms: 0.0,
                width: w as f32,
                height: h as f32,
            },
            RenderNode::Transition {
                node_id: "add-dissolve".into(),
                input_a: Port::new("out-media"),
                input_b: Port::new("in-media"),
                progress,
                kind: "additive-dissolve".into(),
                params: HashMap::new(),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("add-dissolve"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

fn sample_rgba(pixels: &[u8]) -> [u8; 4] {
    [pixels[0], pixels[1], pixels[2], pixels[3]]
}

/// Compositor correctness with two DISTINCT media inputs: at 0/25/50/75/100%
/// the additive dissolve must put red (A) at full and ramp blue (B) with
/// progress. Proves the compositor consumes BOTH media textures AND applies the
/// intended blend — not merely that the graph executed.
#[tokio::test]
async fn test_additive_dissolve_media_inputs_blend_matches_formula_at_all_progresses() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let red = std::sync::Arc::new(ColorProvider::new([255, 0, 0, 255]));
    let blue = std::sync::Arc::new(ColorProvider::new([0, 0, 255, 255]));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("red.mp4".to_string(), red.clone() as _);
    providers.insert("blue.mp4".to_string(), blue.clone() as _);

    let mut blues = Vec::new();
    for p in [0.0_f64, 0.25, 0.5, 0.75, 1.0] {
        let graph = media_dissolve_graph("red.mp4", "blue.mp4", p, 4, 4);
        let pixels = executor.execute(&graph, &providers, 5, 0).unwrap();
        let px = sample_rgba(&pixels);
        assert_eq!(px[0], 255, "progress={p}: red (A) must stay full");
        assert_eq!(px[1], 0, "progress={p}: no green in either input");
        blues.push(px[2]);
    }
    // Both media nodes were actually fetched, at their own requested times.
    assert!(red.served.lock().unwrap().contains(&8867.0));
    assert!(blue.served.lock().unwrap().contains(&0.0));
    // Blue ramps with progress and is present at both extremes correctly.
    assert!(
        blues[0] <= 8,
        "progress=0: no blue contribution, got {}",
        blues[0]
    );
    assert!(
        blues[4] >= 200,
        "progress=1: blue fully in, got {}",
        blues[4]
    );
    for w in blues.windows(2) {
        assert!(
            w[0] <= w[1],
            "blue must be monotonic in progress, got {blues:?}",
        );
    }
    assert!(
        blues[4] > blues[0],
        "the output must CHANGE across the transition, got {blues:?}",
    );
}

/// The shared-cursor defect, proven at the compositor boundary. ONE provider is
/// parked at the incoming head; the outgoing tail then cannot be served by the
/// live peek, so the compositor receives only ONE valid input. The red channel
/// (outgoing) is absent from the output — the transition is not composited from
/// the intended pair, no matter what the evaluator reported.
///
/// THE MISS IS AN UNDERRUN, NOT A DECODE FAILURE.
///
/// The retired contract counted a live miss as a `DecodeFailed` fetch failure.
/// That was wrong: there is no evidence the source is broken — the decoder
/// simply has not produced that frame yet. A live miss is now counted as an
/// UNDERRUN (`live_underruns`), the held frame is replayed when there is one,
/// and NO hard decode failure is recorded. The worker's underrun gate holds
/// the last complete frame while the playback clock keeps moving.
///
/// So this test asserts the NEW contract: no fetch failure is recorded, the
/// underrun counter moves, and the starved side's channel is still absent
/// from the output.
#[tokio::test]
async fn test_shared_single_cursor_starves_the_outgoing_input() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let cursor = std::sync::Arc::new(SingleCursorProvider::new(0.0, [0, 0, 255, 255]));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("shared.mp4".to_string(), cursor.clone() as _);

    let graph = media_dissolve_graph("shared.mp4", "shared.mp4", 0.5, 4, 4);
    let pixels = executor.execute(&graph, &providers, 5, 0).unwrap();
    let px = sample_rgba(&pixels);

    let failures = executor.take_fetch_failures();
    assert!(
        failures.is_empty(),
        "a live miss is an UNDERRUN, not a decode failure — no fetch failure may be \
         recorded, got {failures:?}",
    );
    assert_eq!(
        executor.live_underruns, 1,
        "exactly the un-parked side must be counted as an underrun",
    );
    assert_eq!(
        px[0], 0,
        "outgoing red never reached the compositor — one input was starved",
    );
    assert!(
        px[2] > 0,
        "the parked incoming side still composites, got {px:?}",
    );
}

/// Mirror: park the single cursor at the OUTGOING tail instead. Now the
/// incoming head is the starved side; the underrun is counted and blue is
/// absent from the output.
#[tokio::test]
async fn test_shared_single_cursor_starves_the_incoming_input() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    executor.live_nonblocking = true;
    let cursor = std::sync::Arc::new(SingleCursorProvider::new(8867.0, [255, 0, 0, 255]));
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("shared.mp4".to_string(), cursor.clone() as _);

    let graph = media_dissolve_graph("shared.mp4", "shared.mp4", 0.5, 4, 4);
    let pixels = executor.execute(&graph, &providers, 5, 0).unwrap();
    let px = sample_rgba(&pixels);

    let failures = executor.take_fetch_failures();
    assert!(
        failures.is_empty(),
        "a live miss is an UNDERRUN, not a decode failure — no fetch failure may be \
         recorded, got {failures:?}",
    );
    assert_eq!(executor.live_underruns, 1, "exactly one side is starved");
    assert!(
        px[2] == 0,
        "incoming blue never reached the compositor, got {px:?}",
    );
    assert_eq!(px[0], 255, "the parked outgoing side still composites");
}

fn mask_graph(masks: Vec<MaskParams>, w: u32, h: u32) -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "solid".into(),
                color: [1.0, 1.0, 1.0, 1.0],
                width: w as f32,
                height: h as f32,
            },
            RenderNode::MaskNode {
                node_id: "mask".into(),
                input: Port::new("solid"),
                masks,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("mask"),
            },
        ],
        output_node: "output".into(),
        frame_width: w,
        frame_height: h,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    }
}

#[tokio::test]
async fn test_mask_rectangle_clips_alpha() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Rectangle,
        x: 0.25,
        y: 0.5,
        width: 0.5,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    }];
    let graph = mask_graph(masks, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for (i, chunk) in pixels.chunks(4).enumerate() {
        let col = i % 4;
        if col < 2 {
            assert_eq!(chunk[0], 255, "col={} should be white inside mask", col);
            assert_eq!(chunk[3], 255, "col={} alpha should be 255 inside mask", col);
        } else {
            assert_eq!(
                chunk[0], 0,
                "col={} should be transparent outside mask",
                col
            );
            assert_eq!(chunk[3], 0, "col={} alpha should be 0 outside mask", col);
        }
    }
}

#[tokio::test]
async fn test_mask_oval_clips_alpha() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Oval,
        x: 0.5,
        y: 0.5,
        width: 0.5,
        height: 0.5,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    }];
    let graph = mask_graph(masks, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    let mut white_count = 0u32;
    let mut transparent_count = 0u32;
    for chunk in pixels.chunks(4) {
        if chunk[3] > 128 {
            white_count += 1;
        } else {
            transparent_count += 1;
        }
    }
    assert!(white_count > 0, "Should have white pixels inside oval mask");
    assert!(
        transparent_count > 0,
        "Should have transparent pixels outside oval mask"
    );
}

#[tokio::test]
async fn test_mask_inverted() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Rectangle,
        x: 0.25,
        y: 0.5,
        width: 0.5,
        height: 1.0,
        rotation: 0.0,
        inverted: true,
        ..Default::default()
    }];
    let graph = mask_graph(masks, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for (i, chunk) in pixels.chunks(4).enumerate() {
        let col = i % 4;
        if col < 2 {
            assert_eq!(
                chunk[0], 0,
                "col={} should be transparent inside inverted mask",
                col
            );
            assert_eq!(
                chunk[3], 0,
                "col={} alpha should be 0 inside inverted mask",
                col
            );
        } else {
            assert_eq!(
                chunk[0], 255,
                "col={} should be white outside inverted mask",
                col
            );
            assert_eq!(
                chunk[3], 255,
                "col={} alpha should be 255 outside inverted mask",
                col
            );
        }
    }
}

#[tokio::test]
async fn test_mask_feather_gives_partial_alpha_at_edge() {
    // 16-wide frame. Rect covers x in [0.2, 0.7] UV (away from the frame edge
    // so the feather band is fully visible). feather_norm=0.05 -> soft edges.
    // The feather uses the exact Gaussian edge profile (same as the preview's
    // feGaussianBlur), so "interior" pixels 1.6σ inside are ~0.95, not exactly
    // 1 — assertions use tolerances consistent with that profile.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Rectangle,
        x: 0.45,
        y: 0.5,
        width: 0.5,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        feather_norm: 0.05,
        ..Default::default()
    }];
    let graph = mask_graph(masks, 16, 16);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for (i, chunk) in pixels.chunks(4).enumerate() {
        let col = i % 16;
        let row = i / 16;
        // Only middle rows: vertical feather taps also feather the top/bottom.
        if row < 6 || row > 9 {
            continue;
        }
        if (4..=9).contains(&col) {
            assert!(
                chunk[3] >= 235,
                "col={} interior -> near opaque, got {}",
                col,
                chunk[3]
            );
        } else if col == 3 || col == 10 {
            assert!(
                chunk[3] > 20 && chunk[3] < 250,
                "col={} feather band -> partial, got {}",
                col,
                chunk[3]
            );
        } else if col == 0 || col == 15 {
            assert!(
                chunk[3] <= 5,
                "col={} deep outside -> transparent, got {}",
                col,
                chunk[3]
            );
        }
    }
}

#[tokio::test]
async fn test_mask_no_feather_is_hard_edge() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Rectangle,
        x: 0.25,
        y: 0.5,
        width: 0.5,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        ..Default::default()
    }];
    let graph = mask_graph(masks, 8, 8);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for (i, chunk) in pixels.chunks(4).enumerate() {
        let col = i % 8;
        if col < 4 {
            assert_eq!(chunk[3], 255, "col={} inside -> opaque", col);
        } else {
            assert_eq!(chunk[3], 0, "col={} outside -> transparent", col);
        }
    }
}

#[tokio::test]
async fn test_mask_opacity_scales_alpha() {
    // Visibility semantics (matches the preview mask luminance and the CPU
    // `coverage_at`): INSIDE the shape the clip is fully visible regardless of
    // opacity; OUTSIDE the shape the video is dimmed to (1 - opacity). A
    // left-half rect with opacity 0.5: inside -> 255, outside -> ~128.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Rectangle,
        x: 0.25,
        y: 0.5,
        width: 0.5,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        opacity: 0.5,
        ..Default::default()
    }];
    let graph = mask_graph(masks, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for (i, chunk) in pixels.chunks(4).enumerate() {
        let col = i % 4;
        if col < 2 {
            assert_eq!(chunk[3], 255, "col={} inside mask -> fully visible", col);
        } else {
            assert!(
                (115..=140).contains(&chunk[3]),
                "col={} outside mask -> dimmed to 1-opacity, got {}",
                col,
                chunk[3]
            );
            assert!(
                chunk[0] < 255,
                "col={} dimmed rgb is premultiplied, got {}",
                col,
                chunk[0]
            );
        }
    }
}

#[tokio::test]
async fn test_mask_corner_radius_removes_corner() {
    // Full-frame square mask with corner_radius=1.0 becomes a circle.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 1.0,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        corner_radius: 1.0,
        ..Default::default()
    }];
    let graph = mask_graph(masks, 8, 8);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    assert_eq!(pixels[3], 0, "corner pixel transparent");
    let center = ((3 * 8 + 3) * 4) as usize;
    assert_eq!(pixels[center + 3], 255, "center pixel opaque");
}

#[tokio::test]
async fn test_mask_custom_polygon_clips() {
    // Triangle covering the upper-left of the frame.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Custom,
        x: 0.5,
        y: 0.5,
        width: 1.0,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        points: vec![(0.25, 0.25), (0.75, 0.25), (0.5, 0.75)],
        ..Default::default()
    }];
    let graph = mask_graph(masks, 4, 4);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    let at = |col: usize, row: usize| pixels[(row * 4 + col) * 4 + 3];
    assert_eq!(at(1, 1), 255, "inside triangle opaque");
    assert_eq!(at(2, 2), 0, "below triangle edge transparent");
    assert_eq!(at(0, 3), 0, "bottom-left outside transparent");
}

#[tokio::test]
async fn test_mask_custom_polygon_expansion_dilates() {
    // 32x32 frame. Square polygon covering x in [8, 24), y in [8, 24) px
    // (normalized 0.25..0.75). expansion_norm 0.125 = +4px: a pixel 3px
    // outside the original edge (x=27, mid-row) flips to inside, while one
    // 5px outside (x=29) stays out.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Custom,
        x: 0.5,
        y: 0.5,
        width: 1.0,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        expansion_norm: 0.125,
        points: vec![(0.25, 0.25), (0.75, 0.25), (0.75, 0.75), (0.25, 0.75)],
        ..Default::default()
    }];
    let graph = mask_graph(masks, 32, 32);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    let at = |col: usize, row: usize| pixels[(row * 32 + col) * 4 + 3];
    // Pixel centers are at (x + 0.5) px. x=27 -> center 27.5, 3.5px outside
    // the original edge (24) -> inside the +4px dilation.
    assert_eq!(
        at(27, 15),
        255,
        "3.5px outside original edge -> inside after +4px dilation"
    );
    assert_eq!(
        at(29, 15),
        0,
        "5.5px outside original edge -> still outside"
    );
}

#[tokio::test]
async fn test_mask_custom_polygon_expansion_erodes() {
    // Same 32x32 square, expansion_norm -0.125 = -4px: a pixel 2.5px inside
    // the original edge (x=21, center 21.5, edge at 24) falls outside the
    // eroded mask; deep interior (x=16) stays inside.
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let masks = vec![MaskParams {
        shape: MaskShape::Custom,
        x: 0.5,
        y: 0.5,
        width: 1.0,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        expansion_norm: -0.125,
        points: vec![(0.25, 0.25), (0.75, 0.25), (0.75, 0.75), (0.25, 0.75)],
        ..Default::default()
    }];
    let graph = mask_graph(masks, 32, 32);
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    let at = |col: usize, row: usize| pixels[(row * 32 + col) * 4 + 3];
    assert_eq!(
        at(21, 15),
        0,
        "2.5px inside original edge -> outside after -4px erosion"
    );
    assert_eq!(at(16, 15), 255, "deep interior stays inside");
}
/// The held "last good" media textures must be droppable on a session or
/// device change.
///
/// The hold replays the previous frame when a live fetch misses. That is only
/// correct WITHIN one session and one device: after a project change the
/// held frame is FOREIGN (replaying it would publish the previous project's
/// picture in the new one — the silent wrong picture the contract forbids),
/// and after a device change it is a texture of a dead device.
///
/// The export runtime creates a fresh pipeline (and therefore a fresh
/// executor) per job, so the hold never survives a session boundary there by
/// construction. This test makes the invalidation EXPLICIT rather than
/// incidental.
#[tokio::test]
async fn held_media_is_invalidated_on_a_session_or_device_change() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    assert_eq!(
        executor.held_media_count(),
        0,
        "a fresh executor must hold nothing"
    );
    assert_eq!(executor.held_media_bytes(), 0);

    // Drive a real media node so the executor HOLDS a texture.
    executor.live_nonblocking = true;
    let provider = std::sync::Arc::new(ColorProvider {
        color: [255, 0, 0, 255],
        served: std::sync::Mutex::new(Vec::new()),
    });
    let mut providers: HashMap<String, std::sync::Arc<dyn ner_decoder::FrameProvider>> =
        HashMap::new();
    providers.insert("held.mp4".to_string(), provider.clone() as _);
    let graph = media_dissolve_graph("held.mp4", "other.mp4", 0.5, 4, 4);
    let _ = executor.execute(&graph, &providers, 5, 0).unwrap();

    assert!(
        executor.held_media_count() > 0,
        "the executor must hold the decoded media texture, held {}",
        executor.held_media_count()
    );
    assert!(
        executor.held_media_bytes() > 0,
        "the held bytes must be accounted for"
    );

    // The invalidation drops EVERYTHING: the textures AND the byte total.
    executor.invalidate_held_media();
    assert_eq!(
        executor.held_media_count(),
        0,
        "a session/device change must drop every held texture"
    );
    assert_eq!(
        executor.held_media_bytes(),
        0,
        "the held byte total must return to zero"
    );
}
