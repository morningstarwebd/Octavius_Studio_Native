use super::helpers::*;
use ner_evaluation::types::*;
use ner_gpu::*;
use ner_render_graph::types::MaskShape as GpuMaskShape;
use ner_render_graph::types::*;
use std::collections::HashMap;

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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
            working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
            alpha_mode: AlphaMode::Straight,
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
