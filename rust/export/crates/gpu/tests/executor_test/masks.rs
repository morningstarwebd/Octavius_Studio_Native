use super::helpers::*;
use ner_gpu::RenderGraphExecutor;
use ner_render_graph::types::*;
use std::collections::HashMap;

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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
            // F-04 straight contract: RGB is preserved, alpha carries
            // coverage (the compositor multiplies by src_a downstream).
            assert_eq!(
                chunk[0], 255,
                "col={} straight rgb preserved outside mask (F-04)",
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
                chunk[0], 255,
                "col={} straight rgb preserved inside inverted mask (F-04)",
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
            // F-04: dimming lives in alpha only; straight RGB preserved.
            assert_eq!(
                chunk[0], 255,
                "col={} straight rgb preserved, alpha dimmed (F-04), got {}",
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
