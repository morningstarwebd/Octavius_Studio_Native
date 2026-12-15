use ner_evaluation::types::*;
use ner_render_graph::*;
use std::collections::HashMap;

/// Minimal plain-video clip for the dissolve/composite-contract tests.
fn dissolve_clip(
    clip_id: &str,
    src: &str,
    z_index: i32,
    track_order: u32,
    transition_opacity: f64,
    additive_blend: bool,
) -> EvaluatedClip {
    EvaluatedClip {
        clip_id: clip_id.to_string(),
        clip_type: ClipType::Video,
        visible: true,
        z_index,
        transform: EvaluatedTransform {
            x: 960.0,
            y: 540.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotate: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            width: 1920.0,
            height: 1080.0,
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
        media: Some(MediaRef {
            src: src.to_string(),
            provider_key: src.to_string(),
            local_time_ms: 100.0,
            width: 1920.0,
            height: 1080.0,
            frame_blend: 0.0,
            time_interpolation: Default::default(),
            speed_changed: false,
            source_reversed: false,
            trim_from_ms: 0.0,
            trim_to_ms: 0.0,
        }),
        transition_opacity,
        additive_blend,
        is_adjustment: false,
        is_colormatte: false,
        colormatte_color: None,
        merged_clip_data: None,
        track_type: "video".to_string(),
        track_order,
        masks: vec![],
        transition_kind: None,
        transition_params: HashMap::new(),
        transition_pair_clip_id: None,
        transition_progress: 0.0,
        transition_is_incoming: false,
    }
}

fn dissolve_frame(clips: Vec<EvaluatedClip>) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 9500.0,
        frame_index: 285,
        clips,
        background_color: Some([0, 0, 0, 255]),
    }
}

fn composite_layers(graph: &RenderGraph) -> &[CompositeLayer] {
    match graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Composite { .. }))
    {
        Some(RenderNode::Composite { layers, .. }) => layers,
        _ => panic!("expected a Composite node"),
    }
}

#[test]
fn additive_dissolve_seed_is_outgoing_even_when_incoming_is_listed_first() {
    // Same track => identical z_index (track_order * 1000). The incoming
    // additive layer is listed FIRST here — the adversarial insertion order
    // the old stability-preserving sort would have captured as the opaque
    // seed. The composite contract demands the OUTGOING clip be the seed.
    let incoming = dissolve_clip("in", "runtime://sha256:same", 1000, 0, 0.5, true);
    let outgoing = dissolve_clip("out", "runtime://sha256:same", 1000, 0, 1.0, false);
    let frame = dissolve_frame(vec![incoming, outgoing]);

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    validate::validate(&graph).expect("graph must remain valid");

    let layers = composite_layers(&graph);
    assert!(layers.len() >= 2, "both dissolve sides must be present");
    assert!(
        matches!(layers[0].blend_mode, BlendMode::Normal),
        "the SEED (index 0) must be the outgoing clip, never the additive incoming"
    );
    let incoming_layer = layers
        .iter()
        .find(|l| matches!(l.blend_mode, BlendMode::LinearDodge))
        .expect("incoming additive side must composite with LinearDodge");
    assert!(
        (incoming_layer.opacity - 0.5).abs() < 1e-9,
        "incoming opacity must carry the transition progress, got {}",
        incoming_layer.opacity
    );
}

#[test]
fn transition_node_carries_both_sides_dest_rects() {
    // G1 (PREV-001): a BETWEEN pair with different placements must carry
    // BOTH dest rects on the Transition node (outgoing left half, incoming
    // right half), and the composite layer must cover the whole canvas
    // (the executor blends in canvas space) instead of forcing the blend
    // into the outgoing rect.
    let mut outgoing = dissolve_clip("out", "runtime://sha256:a", 1000, 0, 1.0, false);
    outgoing.transform.x = 0.0;
    outgoing.transform.y = 0.0;
    outgoing.transform.width = 960.0;
    outgoing.transform.height = 1080.0;
    outgoing.media.as_mut().unwrap().width = 960.0;
    outgoing.media.as_mut().unwrap().height = 1080.0;
    outgoing.transition_kind = Some("wipe".to_string());
    outgoing.transition_pair_clip_id = Some("in".to_string());
    outgoing.transition_progress = 0.5;

    let mut incoming = dissolve_clip("in", "runtime://sha256:b", 1000, 0, 0.5, false);
    incoming.transform.x = 960.0;
    incoming.transform.y = 0.0;
    incoming.transform.width = 960.0;
    incoming.transform.height = 1080.0;
    incoming.media.as_mut().unwrap().width = 960.0;
    incoming.media.as_mut().unwrap().height = 1080.0;
    incoming.transition_kind = Some("wipe".to_string());
    incoming.transition_pair_clip_id = Some("out".to_string());
    incoming.transition_progress = 0.5;
    incoming.transition_is_incoming = true;

    let frame = dissolve_frame(vec![outgoing, incoming]);
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    validate::validate(&graph).expect("graph must remain valid");

    let node = graph
        .nodes
        .iter()
        .find(|n| matches!(n, RenderNode::Transition { .. }))
        .expect("expected a Transition node");
    let RenderNode::Transition {
        dest_rect_a,
        dest_rect_b,
        ..
    } = node
    else {
        unreachable!()
    };
    let a = dest_rect_a.expect("outgoing rect carried");
    assert_eq!((a.x, a.y, a.width, a.height), (0.0, 0.0, 960.0, 1080.0));
    let b = dest_rect_b.expect("incoming rect carried");
    assert_eq!((b.x, b.y, b.width, b.height), (960.0, 0.0, 960.0, 1080.0));

    let layers = composite_layers(&graph);
    let layer = layers
        .iter()
        .find(|l| l.input.node_id == match node {
            RenderNode::Transition { node_id, .. } => node_id.clone(),
            _ => unreachable!(),
        })
        .expect("transition composite layer");
    assert_eq!(
        layer.dest_rect, None,
        "differing side rects blend in canvas space: layer must cover the canvas"
    );
}

#[test]
fn unrelated_same_band_layers_keep_insertion_order() {
    // Two plain (rank 0) clips on one track collide on z_index. The ordering
    // tiebreaker must NOT disturb their prior stable ordering.
    let mut a = dissolve_clip("a", "runtime://sha256:a", 1000, 0, 1.0, false);
    a.compositing.opacity = 1.0;
    let mut b = dissolve_clip("b", "runtime://sha256:b", 1000, 0, 1.0, false);
    b.compositing.opacity = 0.7;
    let frame = dissolve_frame(vec![a, b]);

    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.0, 0.0, 0.0, 1.0], ColorSpace::Srgb)
            .unwrap();
    let layers = composite_layers(&graph);
    assert_eq!(layers.len(), 2);
    assert!(
        (layers[0].opacity - 1.0).abs() < 1e-9,
        "first-inserted same-band layer must stay at index 0"
    );
    assert!(
        (layers[1].opacity - 0.7).abs() < 1e-9,
        "second-inserted same-band layer must stay at index 1"
    );
}

#[test]
fn empty_scene_composites_background_instead_of_failing_validation() {
    // A zero-layer Composite used to fail graph validation and drop the whole
    // frame to the CPU fallback. An empty scene must instead seed one
    // full-canvas background SolidColor layer.
    let frame = dissolve_frame(vec![]);
    let graph =
        RenderGraphBuilder::build(&frame, 1920, 1080, [0.1, 0.2, 0.3, 1.0], ColorSpace::Srgb)
            .unwrap();
    validate::validate(&graph).expect("an empty scene must still produce a valid graph");

    let layers = composite_layers(&graph);
    assert_eq!(
        layers.len(),
        1,
        "empty scene must seed exactly the background layer"
    );

    let (color, width, height) = graph
        .nodes
        .iter()
        .find_map(|n| match n {
            RenderNode::SolidColor {
                color,
                width,
                height,
                ..
            } => Some((*color, *width, *height)),
            _ => None,
        })
        .expect("background SolidColor node must exist");
    assert!((color[0] - 0.1).abs() < 1e-6);
    assert_eq!(width, 1920.0);
    assert_eq!(height, 1080.0);
}
