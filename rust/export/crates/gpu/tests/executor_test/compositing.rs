use super::helpers::*;
use ner_gpu::RenderGraphExecutor;
use ner_render_graph::types::*;
use std::collections::HashMap;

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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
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

/// F-03 parity anchor (GPU side): 50%-opacity Normal red over opaque blue
/// must composite in LINEAR light: out_lin=(0.5,0,0.5) -> encoded
/// ~(188,0,188). The CPU twin is
/// `f03_composite_clip_semi_red_over_blue_pixel_is_linear` in ner-renderer
/// (same source, opacity, and expected pixel). Gamma-space compositing
/// would give (128,0,128) and fail both tests.
#[tokio::test]
async fn test_composite_semi_red_over_blue_is_linear() {
    let Some(mut executor) = init_gpu().await.map(RenderGraphExecutor::new) else {
        return;
    };
    let graph = RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "blue".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::SolidColor {
                node_id: "red".into(),
                color: [1.0, 0.0, 0.0, 1.0],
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
                        input: Port::new("red"),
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    };
    let pixels = executor.execute(&graph, &HashMap::new(), 0, 0).unwrap();
    for (x, y) in [(0, 0), (1, 1)] {
        let p = pixel_at(&pixels, 2, x, y);
        assert!(p[0] >= 180 && p[0] <= 196, "R ({x},{y}) = {} (linear ~188)", p[0]);
        assert!(p[1] <= 8, "G ({x},{y}) = {}", p[1]);
        assert!(p[2] >= 180 && p[2] <= 196, "B ({x},{y}) = {} (linear ~188)", p[2]);
        assert_eq!(p[3], 255);
    }
}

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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
