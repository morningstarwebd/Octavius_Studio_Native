use super::helpers::*;
use ner_gpu::RenderGraphExecutor;
use ner_render_graph::types::*;
use std::collections::HashMap;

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
                kind: "ocx-cross-dissolve".into(),
                params: HashMap::new(),
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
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
                node_id: "ocx-push".into(),
                input_a: Port::new("red"),
                input_b: Port::new("blue"),
                progress,
                kind: "ocx-push".into(),
                params: HashMap::from([("direction".into(), direction)]),
            
                dest_rect_a: None,
                dest_rect_b: None,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("ocx-push"),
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

/// Two-layer composite where the top layer carries an explicit `dest_rect`,
/// exercising the placement-aware compositor. The frame width (5) makes each
/// row 20 bytes, which triggers the 256-byte row-padding path in readback —
/// so this graph doubles as a row-stride-correctness check: if rows were read
/// at padded strides instead of real strides the checks below would fail.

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
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
                kind: "ocx-dip-to-black".into(),
                params: HashMap::new(),
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
                kind: "ocx-additive-dissolve".into(),
                params: HashMap::new(),
            
                dest_rect_a: None,
                dest_rect_b: None,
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
        working_format: WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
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
