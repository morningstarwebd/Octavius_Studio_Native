use std::collections::HashMap;
use std::sync::Arc;

use ner_decoder::{FrameProvider, VideoFrame};
use ner_evaluation::types::*;
use ner_render_graph::types::*;

// â”€â”€ GPU error tests â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

fn blank_typography() -> EvaluatedTypography {
    EvaluatedTypography {
        font_family: "Arial".into(),
        font_size: 24.0,
        font_weight: 400.0,
        color: "#ffffff".into(),
        text_align: "left".into(),
        background_color: None,
        background_opacity: 0.0,
        border_radius: 0.0,
        padding: 0.0,
        box_shadow: None,
        stroke: None,
        text_gradient: None,
        glow: None,
        letter_spacing: f64::NAN,
        line_height: f64::NAN,
        font_style: "normal".into(),
        text_transform: "none".into(),
        text_decoration: "none".into(),
        word_spacing: f64::NAN,
        word_break: "normal".into(),
        writing_mode: "horizontal-tb".into(),
        max_width: 0.0,
        stroke_layers: vec![],
        glow_layers: vec![],
        shadow_layers: vec![],
        glyph_shadow_layers: vec![],
        outline_layers: vec![],
        background_gradient: None,
        words: vec![],
        canonical_words: None,
        dynamic: None,
        caption_group_box: None,
        layout: LayoutResult {
            version: LAYOUT_VERSION,
            box_width: 2.0,
            box_height: 2.0,
            baseline: 0.0,
            content_bounds: Bounds4 {
                x0: 0.0,
                y0: 0.0,
                x1: 2.0,
                y1: 2.0,
            },
            pivot: Point2D { x: 1.0, y: 1.0 },
            line_metrics: vec![],
            line_count: 0,
            word_count: 0,
            word_behavior: "plain".into(),
            layout_hash: String::new(),
        },
    }
}

fn text_graph() -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::Text {
                node_id: "text".into(),
                clip_id: "clip-text".into(),
                typography: blank_typography(),
                position_x: 0.0,
                position_y: 0.0,
                opacity: 1.0,
                bounds: (0.0, 0.0, 2.0, 2.0),
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("text"),
            },
        ],
        output_node: "output".into(),
        frame_width: 2,
        frame_height: 2,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

fn unknown_transition_graph() -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "a".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::SolidColor {
                node_id: "b".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::Transition {
                node_id: "t".into(),
                input_a: Port::new("a"),
                input_b: Port::new("b"),
                progress: 0.5,
                kind: "teleport".into(),
                params: HashMap::new(),
            
                dest_rect_a: None,
                dest_rect_b: None,
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("t"),
            },
        ],
        output_node: "output".into(),
        frame_width: 2,
        frame_height: 2,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

fn unknown_effect_graph() -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "solid".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::EffectStack {
                node_id: "efx".into(),
                input: Port::new("solid"),
                effects: vec![EffectOp {
                    effect_id: "e1".into(),
                    kind: "non-existent-effect".into(),
                    params: EffectParams::default(),
                    pipeline_stage: PipelineStage::PreCrop,
                    masks: Vec::new(),
                }],
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("efx"),
            },
        ],
        output_node: "output".into(),
        frame_width: 2,
        frame_height: 2,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

fn hsl_composite_graph() -> RenderGraph {
    RenderGraph {
        nodes: vec![
            RenderNode::SolidColor {
                node_id: "bg".into(),
                color: [0.0, 0.0, 1.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::SolidColor {
                node_id: "fg".into(),
                color: [1.0, 0.0, 0.0, 1.0],
                width: 2.0,
                height: 2.0,
            },
            RenderNode::Copy {
                node_id: "bg_copy".into(),
                input: Port::new("bg"),
            },
            RenderNode::Copy {
                node_id: "fg_copy".into(),
                input: Port::new("fg"),
            },
            RenderNode::Composite {
                node_id: "comp".into(),
                layers: vec![
                    CompositeLayer {
                        input: Port::new("bg_copy"),
                        blend_mode: BlendMode::Normal,
                        opacity: 1.0,
                        z_index: 0,
                        ..CompositeLayer::default()
                    },
                    CompositeLayer {
                        input: Port::new("fg_copy"),
                        blend_mode: BlendMode::Hue,
                        opacity: 1.0,
                        z_index: 1,
                        ..CompositeLayer::default()
                    },
                ],
            },
            RenderNode::Output {
                node_id: "output".into(),
                input: Port::new("comp"),
            },
        ],
        output_node: "output".into(),
        frame_width: 2,
        frame_height: 2,
        background_color: [0.0, 0.0, 0.0, 1.0],
        working_format: ner_render_graph::types::WorkingFormat::Rgba8Srgb,
        alpha_mode: AlphaMode::Straight,
        color_space: ColorSpace::Srgb,
    }
}

fn maybe_gpu_device() -> Option<ner_gpu::GpuDevice> {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(ner_gpu::GpuDevice::new()).ok()?
}

#[test]
fn gpu_text_node_succeeds_with_blank_output() {
    let device = match maybe_gpu_device() {
        Some(d) => d,
        None => return,
    };
    let graph = text_graph();
    let mut executor = ner_gpu::RenderGraphExecutor::new(device);
    // Text rendering is supported end-to-end (CPU rasterize â†’ aligned upload):
    // an empty-words text node must succeed with a blank 2x2 texture, not error.
    let result = executor.execute(&graph, &HashMap::new(), 0, 0);
    assert!(
        result.is_ok(),
        "GPU Text node should render, got: {:?}",
        result.err()
    );
    let rgba = result.unwrap();
    assert_eq!(rgba.len(), 2 * 2 * 4, "Output should be 2x2 RGBA");
}

#[test]
fn gpu_unknown_transition_is_an_error_not_a_cross_dissolve() {
    let device = match maybe_gpu_device() {
        Some(d) => d,
        None => return,
    };
    let graph = unknown_transition_graph();
    let mut executor = ner_gpu::RenderGraphExecutor::new(device);
    // An unknown transition kind must NOT be silently rendered as a
    // cross-dissolve: the user would see a transition they never chose, and
    // the frame would look like it worked.
    //
    // The retired contract was "degrade the visual instead of failing the
    // whole export", which is exactly the silent-wrong-fallback the
    // transition contract forbids. The frame now FAILS, and the caller holds
    // its last complete frame.
    let result = executor.execute(&graph, &HashMap::new(), 0, 0);
    let err =
        result.expect_err("an unknown transition kind must not be rendered as a cross-dissolve");
    let message = err.to_string();
    assert!(
        message.contains("unsupported transition kind"),
        "the error must name the problem, got: {message}"
    );
}

#[test]
fn gpu_unknown_effect_errors() {
    let device = match maybe_gpu_device() {
        Some(d) => d,
        None => return,
    };
    let graph = unknown_effect_graph();
    let mut executor = ner_gpu::RenderGraphExecutor::new(device);
    let result = executor.execute(&graph, &HashMap::new(), 0, 0);
    assert!(result.is_err(), "GPU unknown effect should produce error");
    let err = format!("{}", result.unwrap_err());
    assert!(
        err.contains("Unsupported effect"),
        "Error should mention effect: {}",
        err
    );
}

#[test]
fn gpu_hsl_blend_mode_succeeds() {
    let device = match maybe_gpu_device() {
        Some(d) => d,
        None => return,
    };
    let graph = hsl_composite_graph();
    let mut executor = ner_gpu::RenderGraphExecutor::new(device);
    let result = executor.execute(&graph, &HashMap::new(), 0, 0);
    assert!(
        result.is_ok(),
        "GPU HSL blend mode should succeed: {:?}",
        result.err()
    );
    let rgba = result.unwrap();
    assert_eq!(rgba.len(), 2 * 2 * 4, "Output should be 2x2 RGBA");
}

// â”€â”€ CPU error tests â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

struct DummyFrameProvider {
    width: u32,
    height: u32,
}

impl FrameProvider for DummyFrameProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn get_frame(&self, _time_ms: f64) -> anyhow::Result<VideoFrame> {
        let data = vec![128u8; (self.width * self.height * 4) as usize];
        Ok(VideoFrame {
            width: self.width,
            height: self.height,
            data,
            pts_ms: 0.0,
            synthetic: false,
        })
    }
}

fn make_clip_base(id: &str) -> EvaluatedClip {
    EvaluatedClip {
        clip_id: id.into(),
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
            width: 2.0,
            height: 2.0,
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
            src: "dummy".into(),
            provider_key: "dummy".into(),
            local_time_ms: 0.0,
            width: 2.0,
            height: 2.0,
            frame_blend: 0.0,
            time_interpolation: Default::default(),
            speed_changed: false,
            source_reversed: false,
            trim_from_ms: 0.0,
            trim_to_ms: 0.0,
        }),
        transition_opacity: 1.0,
        additive_blend: false,
        is_adjustment: false,
        is_colormatte: false,
        colormatte_color: None,
        merged_clip_data: None,
        track_type: String::new(),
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
fn cpu_unknown_effect_errors() {
    let renderer = ner_renderer::TimelineRenderer::new(2, 2);
    let mut clip = make_clip_base("c0");
    clip.is_adjustment = true;
    clip.effects = vec![EvaluatedEffect {
        effect_id: "e1".into(),
        kind: "non-existent-effect".into(),
        params: EffectParams::default(),
        text: String::new(),
        order: 0,
        technology_family: TechnologyFamily::WebGl,
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
    }];
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![clip],
    };
    let result = renderer.render_frame(&frame, &HashMap::new());
    assert!(result.is_err(), "CPU unknown effect should produce error");
    let err = format!("{}", result.unwrap_err());
    assert!(
        err.contains("Unsupported effect"),
        "Error should mention effect: {}",
        err
    );
}

#[test]
fn cpu_hsl_blend_mode_succeeds() {
    let renderer = ner_renderer::TimelineRenderer::new(2, 2);
    let mut clip = make_clip_base("c0");
    clip.compositing.blend_mode = BlendMode::Hue;
    clip.is_colormatte = false;
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "dummy".into(),
        Arc::new(DummyFrameProvider {
            width: 2,
            height: 2,
        }),
    );
    let frame = EvaluatedFrame {
        background_color: Some([0, 0, 0, 255]),
        global_grading: Default::default(),
        frame_index: 0,
        time_ms: 0.0,
        clips: vec![clip],
    };
    let result = renderer.render_frame(&frame, &providers);
    assert!(
        result.is_ok(),
        "CPU HSL blend mode should succeed: {:?}",
        result.err()
    );
    let rendered = result.unwrap();
    assert_eq!(rendered.rgba.len(), 2 * 2 * 4, "Output should be 2x2 RGBA");
}
