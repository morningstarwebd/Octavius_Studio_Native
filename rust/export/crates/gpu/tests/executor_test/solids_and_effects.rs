use super::helpers::*;
use ner_gpu::RenderGraphExecutor;
use ner_render_graph::types::*;
use std::collections::HashMap;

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
async fn test_adjustment_layer_applies_full_frame_over_accumulator() {
    // Phase 2 (Issue #3) regression: the render-graph builder emits an
    // Adjustment node whose input is the "__composite_accumulator"
    // placeholder (builder.rs Adjustment arm). The GPU executor used to
    // resolve that port against its texture map verbatim, find nothing,
    // and fail the whole graph — preview then fell back to a CPU frame
    // that presented shrunk in the monitor. The adjustment must instead
    // execute over the composite of the layers below it, full-frame.
    let effects = vec![EffectOp {
        effect_id: "adj1".into(),
        kind: "brightness".into(),
        params: EffectParams {
            brightness: 0.5,
            ..Default::default()
        },
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let graph = RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "solid".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: 4.0,
                height: 4.0,
            },
            RenderNode::Adjustment {
                node_id: "adj".into(),
                input: Port::new("__composite_accumulator"),
                effects,
                opacity: 1.0,
            },
            RenderNode::Composite {
                node_id: "comp".into(),
                layers: vec![
                    CompositeLayer {
                        input: Port::new("solid"),
                        opacity: 1.0,
                        z_index: 0,
                        ..Default::default()
                    },
                    CompositeLayer {
                        input: Port::new("adj"),
                        opacity: 1.0,
                        z_index: 1500,
                        ..Default::default()
                    },
                ],
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("comp"),
            },
        ],
        output_node: "output".into(),
        frame_width: 4,
        frame_height: 4,
        background_color: [0.0, 0.0, 0.0, 1.0],
        alpha_mode: AlphaMode::Premultiplied,
        color_space: ColorSpace::Srgb,
    };
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let pixels = executor
        .execute(&graph, &HashMap::new(), 0, 0)
        .expect("adjustment graph must execute (accumulator resolved)");
    assert_eq!(pixels.len(), 4 * 4 * 4);
    for chunk in pixels.chunks(4) {
        assert!(
            (100..=160).contains(&chunk[0]),
            "every pixel must carry the brightness-effected red, got {}",
            chunk[0]
        );
        assert!(chunk[1] < 10 && chunk[2] < 10, "effected red stays red-dominant: {chunk:?}");
        assert_eq!(chunk[3], 255, "full-frame coverage — no shrink/transparent corners");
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
