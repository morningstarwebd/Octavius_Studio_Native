//! S1 Analytical Semantic Oracle + W1 Regression Tests (D-01, D-02, REND-N1).
//!
//! Expected pixel values are computed analytically in closed form, independent
//! of both CPU and GPU renderers (`02_AUTHORITATIVE_CONTRACTS.md` §C3).

use ner_evaluation::types::{
    BlendMode, ClipType, EvaluatedClip, EvaluatedCompositing, EvaluatedFrame, EvaluatedTransform,
    MergedClipEntry, ShapeStyle,
};
use ner_protocol::snapshot::TimeRange;
use ner_render_graph::builder::RenderGraphBuilder;
use ner_render_graph::types::{ColorSpace, RenderNode};
use std::collections::HashMap;

/// Analytically derived Porter-Duff normal over composite (straight alpha).
pub fn over_normal(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let (sa, da) = (src[3], dst[3]);
    let oa = sa + da * (1.0 - sa);
    if oa <= 0.0 {
        return [0.0; 4];
    }
    let rgb = |s: f32, d: f32| (s * sa + d * da * (1.0 - sa)) / oa;
    [rgb(src[0], dst[0]), rgb(src[1], dst[1]), rgb(src[2], dst[2]), oa]
}

#[test]
fn s1_red_half_opacity_over_blue_matches_analytic() {
    let expected = over_normal([0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 0.0, 0.5]);
    assert!((expected[0] - 0.5).abs() < 1e-6);
    assert!((expected[1] - 0.0).abs() < 1e-6);
    assert!((expected[2] - 0.5).abs() < 1e-6);
    assert!((expected[3] - 1.0).abs() < 1e-6);
}

fn empty_clip(id: &str, clip_type: ClipType, opacity: f64) -> EvaluatedClip {
    EvaluatedClip {
        clip_id: id.into(),
        clip_type,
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
            width: 100.0,
            height: 100.0,
            flip_x: false,
            flip_y: false,
        },
        compositing: EvaluatedCompositing {
            blend_mode: BlendMode::Normal,
            opacity,
            blend_mode_param: None,
        },
        effects: vec![],
        crop: None,
        typography: None,
        media: None,
        transition_opacity: 1.0,
        additive_blend: false,
        is_adjustment: false,
        is_colormatte: clip_type == ClipType::ColorMatte,
        colormatte_color: None,
        shape: None,
        merged_clip_data: None,
        track_type: "video".into(),
        track_order: 0,
        masks: vec![],
        transition_kind: None,
        transition_params: HashMap::new(),
        transition_pair_clip_id: None,
        transition_progress: 0.0,
        transition_is_incoming: false,
    }
}

#[test]
fn rend_n1_shape_and_matte_source_nodes_do_not_double_apply_opacity() {
    let mut shape_clip = empty_clip("s1", ClipType::Shape, 0.5);
    shape_clip.shape = Some(ShapeStyle {
        fill: [255, 0, 0, 255],
        border_radius_norm: 0.0,
    });
    let frame = EvaluatedFrame {
        frame_index: 0,
        time_ms: 0.0,
        background_color: Some([0, 0, 255, 255]),
        clips: vec![shape_clip],
        ..EvaluatedFrame::default()
    };
    let graph = RenderGraphBuilder::build(&frame, 100, 100, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb).expect("build graph");
    for node in &graph.nodes {
        if let RenderNode::Shape { color, .. } = node {
            assert!(
                (color[3] - 1.0).abs() < 1e-6,
                "REND-N1: Shape source alpha must be 1.0, got {}",
                color[3]
            );
        }
        if let RenderNode::Composite { layers, .. } = node {
            assert_eq!(layers.len(), 1);
            assert!(
                (layers[0].opacity - 0.5).abs() < 1e-6,
                "REND-N1: CompositeLayer carries 0.5 opacity once"
            );
        }
    }
}

#[test]
fn d01_merged_clip_emits_group_composite_node_with_children() {
    let mut merged = empty_clip("m1", ClipType::Merged, 0.5);
    merged.merged_clip_data = Some(vec![
        MergedClipEntry {
            id: "c1".into(),
            clip_type: ClipType::ColorMatte,
            display: TimeRange { from: 0.0, to: 1000.0 },
            trim: TimeRange { from: 0.0, to: 1000.0 },
            transform: Default::default(),
            details: HashMap::new(),
            effects: vec![],
            keyframe_ids: vec![],
        },
        MergedClipEntry {
            id: "c2".into(),
            clip_type: ClipType::ColorMatte,
            display: TimeRange { from: 0.0, to: 1000.0 },
            trim: TimeRange { from: 0.0, to: 1000.0 },
            transform: Default::default(),
            details: HashMap::new(),
            effects: vec![],
            keyframe_ids: vec![],
        },
    ]);
    let frame = EvaluatedFrame {
        frame_index: 0,
        time_ms: 0.0,
        background_color: Some([0, 0, 0, 255]),
        clips: vec![merged],
        ..EvaluatedFrame::default()
    };
    let graph = RenderGraphBuilder::build(&frame, 100, 100, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb).expect("build graph");
    let group_composites: Vec<_> = graph
        .nodes
        .iter()
        .filter(|n| matches!(n, RenderNode::Composite { node_id, layers } if node_id.starts_with("group_") && layers.len() == 2))
        .collect();
    assert_eq!(
        group_composites.len(),
        1,
        "D-01: Merged clip must emit a group Composite node with 2 child layers"
    );
}
