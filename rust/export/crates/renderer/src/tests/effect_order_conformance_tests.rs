//! R0-B1 effect-order conformance (CPU renderer).
//!
//! Approved semantics (independent of either legacy backend): clip effects
//! run in SOURCE space on the decoded/rasterized frame, then crop/transform
//! sampling, then the layer-space clip mask, then compositing (transitions
//! and sequential adjustments in evaluated order), then global grading.
//! Each fixture states its expected result from that contract, not from the
//! current implementation.

use super::*;

/// Deterministic provider returning one fixed RGBA frame for every request.
struct SolidProvider {
    frame: ner_decoder::VideoFrame,
}
impl FrameProvider for SolidProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.frame.width, self.frame.height)
    }
    fn duration_ms(&self) -> f64 {
        1000.0
    }
    fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
        Ok(self.frame.clone())
    }
}

fn solid_provider(width: u32, height: u32, px: impl Fn(u32, u32) -> [u8; 4]) -> Arc<dyn FrameProvider> {
    let mut data = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            data[i..i + 4].copy_from_slice(&px(x, y));
        }
    }
    Arc::new(SolidProvider {
        frame: ner_decoder::VideoFrame { width, height, data, pts_ms: 0.0, synthetic: false },
    })
}

fn effect(kind: &str, params: EffectParams) -> EvaluatedEffect {
    EvaluatedEffect {
        effect_id: format!("fx_{kind}"),
        kind: kind.to_string(),
        params,
        text: String::new(),
        order: 0,
        technology_family: TechnologyFamily::Native,
        pipeline_stage: PipelineStage::PreCrop,
        masks: vec![],
    }
}

fn media_clip(
    id: &str,
    src: &str,
    w: f64,
    h: f64,
    scale: f64,
    effects: Vec<EvaluatedEffect>,
) -> EvaluatedClip {
    EvaluatedClip {
        clip_id: id.to_string(),
        clip_type: ClipType::Video,
        visible: true,
        z_index: 0,
        transform: EvaluatedTransform {
            x: 0.0,
            y: 0.0,
            scale_x: scale,
            scale_y: scale,
            rotate: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            width: w,
            height: h,
            flip_x: false,
            flip_y: false,
        },
        compositing: EvaluatedCompositing {
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            blend_mode_param: None,
        },
        effects,
        crop: None,
        typography: None,
        media: Some(MediaRef {
            src: src.to_string(),
            provider_key: src.to_string(),
            local_time_ms: 0.0,
            width: w,
            height: h,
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
        shape: None,
        merged_clip_data: None,
        track_type: "video".to_string(),
        track_order: 0,
        masks: vec![],
        transition_kind: None,
        transition_params: HashMap::new(),
        transition_pair_clip_id: None,
        transition_progress: 0.0,
        transition_is_incoming: false,
    }
}

fn adjustment_clip(id: &str, z: i32, effects: Vec<EvaluatedEffect>, masks: Vec<Mask>) -> EvaluatedClip {
    let mut clip = media_clip(id, "", 0.0, 0.0, 1.0, effects);
    clip.clip_type = ClipType::Adjustment;
    clip.is_adjustment = true;
    clip.z_index = z;
    clip.media = None;
    clip.masks = masks;
    clip
}

fn frame_with(clips: Vec<EvaluatedClip>, bg: [u8; 4], w: u32, h: u32) -> EvaluatedFrame {
    let _ = (w, h);
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 0.0,
        frame_index: 0,
        clips,
        background_color: Some(bg),
    }
}

fn on_row(rgba: &[u8], width: u32, y: u32, x: u32) -> [u8; 4] {
    pixel_at(rgba, width, x, y).into()
}

/// Media effects vs transform: blur radius is authored in SOURCE pixels, so
/// a 2x upscale must widen the blurred edge in output pixels. (If effects ran
/// after the transform, the band would stay at source-blur width.)
#[test]
fn release_0_3_cpu_media_blur_runs_in_source_space_before_scale() {
    // 16x16 source: left half red, right half blue. Rendered at 2x (32x32)
    // with blur radius 2 (CPU sigma = radius*0.5 = 1 source px).
    let provider = solid_provider(16, 16, |x, _| {
        if x < 8 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }
    });
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert("test://split.mp4".to_string(), provider);

    let render_band = |canvas: u32, scale: f64, effects: Vec<EvaluatedEffect>| -> usize {
        let renderer = TimelineRenderer::new(canvas, canvas);
        let mut clip = media_clip("blur_clip", "test://split.mp4", 16.0, 16.0, scale, effects);
        // Top-left placement: the scaled box must cover the whole canvas.
        clip.transform.anchor_x = 0.0;
        clip.transform.anchor_y = 0.0;
        let frame = frame_with(vec![clip], [0, 0, 0, 255], canvas, canvas);
        let out = renderer.render_frame(&frame, &providers).unwrap();
        let y = canvas / 2;
        // Pure far-field stays pure at both scales.
        assert_eq!(on_row(&out.rgba, canvas, y, 1), [255, 0, 0, 255], "left far field must stay red");
        assert_eq!(
            on_row(&out.rgba, canvas, y, canvas - 2),
            [0, 0, 255, 255],
            "right far field must stay blue"
        );
        // Mixed pixels at the boundary: both red and blue substantially present.
        (0..canvas)
            .filter(|&x| {
                let p = on_row(&out.rgba, canvas, y, x);
                p[0] > 30 && p[0] < 225 && p[2] > 30 && p[2] < 225
            })
            .count()
    };

    let blur = || {
        vec![effect(
            "blur",
            EffectParams { blur_radius: 2.0, ..Default::default() },
        )]
    };
    let control_2x = render_band(32, 2.0, vec![]);
    let band_1x = render_band(16, 1.0, blur());
    let band_2x = render_band(32, 2.0, blur());
    eprintln!("cpu blur band: control_2x={control_2x} band_1x={band_1x} band_2x={band_2x}");
    assert!(band_2x >= 3, "source-space blur must widen the edge: band_2x={band_2x}");
    assert!(
        band_2x > band_1x,
        "ordering proof: the same source-space blur must occupy more OUTPUT pixels at 2x ({band_2x}) than at 1x ({band_1x}); effects-after-transform would keep the band scale-invariant"
    );
    assert!(
        band_2x > control_2x + 2,
        "blurred band ({band_2x}) must exceed the unblurred sampling edge ({control_2x}) by >2px"
    );
}

/// Multiple sequential adjustments: each reads the canvas produced by the
/// previous one. Two full inverts are the identity; a stale-accumulator
/// implementation would apply the second invert to the original and stay cyan.
#[test]
fn release_0_3_cpu_two_adjustments_compose_sequentially() {
    let renderer = TimelineRenderer::new(4, 4);
    let invert = || effect("invert", EffectParams { invert: 1.0, ..Default::default() });

    let single = frame_with(
        vec![adjustment_clip("adj1", 0, vec![invert()], vec![])],
        [255, 0, 0, 255],
        4,
        4,
    );
    let out1 = renderer.render_frame(&single, &HashMap::new()).unwrap();
    assert_eq!(on_row(&out1.rgba, 4, 0, 0), [0, 255, 255, 255], "one invert over red must be cyan");

    let double = frame_with(
        vec![
            adjustment_clip("adj1", 0, vec![invert()], vec![]),
            adjustment_clip("adj2", 1, vec![invert()], vec![]),
        ],
        [255, 0, 0, 255],
        4,
        4,
    );
    let out2 = renderer.render_frame(&double, &HashMap::new()).unwrap();
    assert_eq!(
        on_row(&out2.rgba, 4, 0, 0),
        [255, 0, 0, 255],
        "second adjustment must see the first adjustment's output (double invert = identity)"
    );
}

/// Adjustment clip mask gates the adjustment's contribution in layer space.
#[test]
fn release_0_3_cpu_adjustment_clip_mask_gates_effect() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.75,
        y: 0.5,
        width: 0.5,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        combine: Default::default(),
        feather_norm: 0.0,
        corner_radius: 0.0,
        opacity: 1.0,
        expansion_norm: 0.0,
        points: vec![],
        bezier_path: None,
        path_keyframes: vec![],
        matte: None,
    };
    let renderer = TimelineRenderer::new(4, 4);
    let frame = frame_with(
        vec![adjustment_clip(
            "adj",
            0,
            vec![effect("invert", EffectParams { invert: 1.0, ..Default::default() })],
            vec![mask],
        )],
        [255, 0, 0, 255],
        4,
        4,
    );
    let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(on_row(&out.rgba, 4, 0, 0), [255, 0, 0, 255], "unmasked half must stay red");
    assert_eq!(on_row(&out.rgba, 4, 0, 3), [0, 255, 255, 255], "masked half must be inverted");
}

/// Text effects: white text on a white background is invisible until an
/// invert effect (source-space, on the raster) turns the glyphs black.
#[test]
fn release_0_3_cpu_text_effects_applied_identity_and_transformed() {
    let dark_count = |scale: f64, with_effect: bool| -> usize {
        let mut frame = d4_frame_for_geometry();
        frame.background_color = Some([255, 255, 255, 255]);
        let clip = &mut frame.clips[0];
        clip.transform.scale_x = scale;
        clip.transform.scale_y = scale;
        let typo = clip.typography.as_mut().expect("d4 typography");
        typo.font_size = 12.0;
        typo.words[0].x = 32.0;
        typo.words[0].y = 32.0;
        typo.words[0].width = 20.0;
        typo.words[0].height = 12.0;
        typo.words[0].font_size = 12.0;
        if with_effect {
            clip.effects = vec![effect("invert", EffectParams { invert: 1.0, ..Default::default() })];
        }
        let renderer = TimelineRenderer::new(64, 64);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        out.rgba
            .chunks_exact(4)
            .filter(|p| p[0] < 128 && p[1] < 128 && p[2] < 128)
            .count()
    };

    for scale in [1.0f64, 2.0] {
        let control = dark_count(scale, false);
        let effected = dark_count(scale, true);
        eprintln!("cpu text effect scale={scale}: control_dark={control} effected_dark={effected}");
        assert!(control <= 2, "scale={scale}: white-on-white control must have almost no dark pixels, got {control}");
        assert!(
            effected > 10,
            "scale={scale}: inverted glyphs must be visible, got {effected} dark pixels"
        );
    }
}

/// Transition + adjustment: the adjustment must observe the transition
/// output (both sides already blended), not either side alone.
#[test]
fn release_0_3_cpu_adjustment_sees_transition_output() {
    let red = solid_provider(16, 16, |_, _| [255, 0, 0, 255]);
    let blue = solid_provider(16, 16, |_, _| [0, 0, 255, 255]);
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert("test://red.mp4".to_string(), red);
    providers.insert("test://blue.mp4".to_string(), blue);

    let transition_clip = |id: &str, src: &str, pair: &str, incoming: bool, z: i32| {
        let mut clip = media_clip(id, src, 16.0, 16.0, 1.0, vec![]);
        clip.transition_kind = Some("wipe".to_string());
        clip.transition_pair_clip_id = Some(pair.to_string());
        clip.transition_progress = 0.5;
        clip.transition_is_incoming = incoming;
        clip.z_index = z;
        clip
    };
    let renderer = TimelineRenderer::new(16, 16);

    let base = frame_with(
        vec![
            transition_clip("a", "test://red.mp4", "b", false, 0),
            transition_clip("b", "test://blue.mp4", "a", true, 1),
        ],
        [0, 0, 0, 255],
        16,
        16,
    );
    let control = renderer.render_frame(&base, &providers).unwrap().rgba;
    // The wipe at 0.5 must actually mix both sides (sanity: not pure red everywhere).
    assert!(
        control.chunks_exact(4).any(|p| p[2] > 128),
        "transition control must contain the incoming side"
    );

    let mut with_adj = frame_with(
        vec![
            transition_clip("a", "test://red.mp4", "b", false, 0),
            transition_clip("b", "test://blue.mp4", "a", true, 1),
            adjustment_clip(
                "adj",
                2,
                vec![effect("invert", EffectParams { invert: 1.0, ..Default::default() })],
                vec![],
            ),
        ],
        [0, 0, 0, 255],
        16,
        16,
    );
    with_adj.clips[2].transition_kind = None;
    let adjusted = renderer.render_frame(&with_adj, &providers).unwrap().rgba;

    // Independent expectation: adjusted == invert(control) per channel (±1).
    for (adjusted_px, control_px) in adjusted.chunks_exact(4).zip(control.chunks_exact(4)) {
        for c in 0..3 {
            let expected = 255u8 - control_px[c];
            let diff = (adjusted_px[c] as i32 - expected as i32).abs();
            assert!(
                diff <= 1,
                "adjustment must observe the transition output: adjusted={adjusted_px:?} control={control_px:?}"
            );
        }
        assert_eq!(adjusted_px[3], 255);
    }
}

/// Global grading runs after all clips: grading an already-painted gray
/// shape to white proves grading is last (grading-first would leave 128).
#[test]
fn release_0_3_cpu_global_grading_after_clips() {
    let renderer = TimelineRenderer::new(4, 4);
    let mut frame = shape_frame(4, 4, [128, 128, 128, 255], 0.0, vec![], 1.0);
    frame.global_grading.enabled = true;
    frame.global_grading.exposure = 1.0;
    let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(
        on_row(&out.rgba, 4, 0, 0),
        [255, 255, 255, 255],
        "exposure +1 grading must apply to the painted shape (128*2 clamps to 255)"
    );
}
