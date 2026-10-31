use super::helpers::*;
use ner_evaluation::types::*;
use ner_mask_intel::{MatteAlpha, MatteFormat, MatteInput, MediaTime, MissingMattePolicy};
use ner_render_graph::*;

fn matte_input() -> MatteInput {
    MatteInput {
        asset_id: "asset-1".to_string(),
        set_id: "set-1".to_string(),
        pts: MediaTime::new(500_000, 1, 1_000_000).unwrap(),
        time_domain: Default::default(),
        width: 640,
        height: 360,
        format: MatteFormat::R8Unorm,
        alpha: MatteAlpha::Inverted,
        missing: MissingMattePolicy::Transparent,
    }
}

fn matte_mask() -> Mask {
    Mask {
        matte: Some(matte_input()),
        opacity: 0.75,
        ..Default::default()
    }
}

#[test]
fn clip_mask_matte_survives_graph_build() {
    let mut frame = simple_video_frame();
    frame.clips[0].masks = vec![matte_mask()];
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let node = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::MaskNode { masks, .. } => Some(masks),
            _ => None,
        })
        .expect("mask node present");
    assert_eq!(node.len(), 1);
    assert_eq!(node[0].matte.as_ref(), Some(&matte_input()));
    assert_eq!(node[0].opacity, 0.75);
}

#[test]
fn effect_mask_matte_survives_graph_build() {
    let mut frame = simple_video_frame();
    frame.clips[0].effects[0].masks = vec![matte_mask()];
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let ops = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::EffectStack { effects, .. } => Some(effects),
            _ => None,
        })
        .expect("effect stack present");
    assert_eq!(ops[0].masks[0].matte.as_ref(), Some(&matte_input()));
}

#[test]
fn geometry_mask_params_keep_matte_absent() {
    let mut frame = simple_video_frame();
    frame.clips[0].masks = vec![Mask {
        mask_type: ner_evaluation::types::MaskShape::Rectangle,
        width: 1.0,
        height: 1.0,
        ..Default::default()
    }];
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let node = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::MaskNode { masks, .. } => Some(masks),
            _ => None,
        })
        .unwrap();
    assert!(node[0].matte.is_none());
}
