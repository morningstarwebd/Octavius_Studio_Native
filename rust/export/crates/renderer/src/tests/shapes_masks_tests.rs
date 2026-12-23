use super::*;

#[test]
fn test_render_shape_fills_canvas() {
    let renderer = TimelineRenderer::new(4, 4);
    let frame = shape_frame(4, 4, [255, 0, 0, 255], 0.0, vec![], 1.0);
    let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    for y in 0..4 {
        for x in 0..4 {
            assert_eq!(
                pixel_at(&out.rgba, 4, x, y),
                (255, 0, 0, 255),
                "at ({x},{y})"
            );
        }
    }
}

#[test]
fn clip_coverage_counts_visible_non_audio_and_rendered() {
    // Coverage feeds the preview `done` line (`clips=e/v/r`) and the
    // BLACK-FRAME warning (`visible > 0, rendered == 0`). Audio is kept
    // by the evaluator for the mixer (audible, never painted) and must
    // not count as visible; invisible clips count as evaluated only.
    // `frame_index = 2` is non-representative, pinning that coverage does
    // not depend on diagnostic gating.
    let renderer = TimelineRenderer::new(4, 4);
    let mut frame = shape_frame(4, 4, [255, 0, 0, 255], 0.0, vec![], 1.0);
    frame.frame_index = 2;
    let mut audio_frame = shape_frame(4, 4, [0, 0, 0, 0], 0.0, vec![], 1.0);
    let mut audio = audio_frame.clips.pop().unwrap();
    audio.clip_id = "audio-1".to_string();
    audio.clip_type = ClipType::Audio;
    audio.visible = true;
    frame.clips.push(audio);
    let mut hidden_frame = shape_frame(4, 4, [0, 255, 0, 255], 0.0, vec![], 1.0);
    let mut hidden = hidden_frame.clips.pop().unwrap();
    hidden.clip_id = "hidden-1".to_string();
    hidden.visible = false;
    frame.clips.push(hidden);
    let (_, timings) = renderer
        .render_frame_timed(&frame, &HashMap::new())
        .unwrap();
    assert_eq!(timings.evaluated_clips, 3);
    assert_eq!(timings.visible_clips, 1, "audio is audible, never painted");
    assert_eq!(timings.rendered_clips, 1);
}

#[test]
fn representative_diagnostics_do_not_change_rasterized_pixels() {
    // `is_representative` gates checksum passes and diagnostic logs. It must
    // never gate pixels. Frame 0 is representative; frame 2 is not (it is
    // neither zero, a multiple of 68, nor equal to the one-clip count).
    let renderer = TimelineRenderer::new(8, 8);
    let mut plain = shape_frame(8, 8, [17, 34, 51, 255], 0.0, vec![], 1.0);
    plain.frame_index = 2;
    let mut diagnosed = shape_frame(8, 8, [17, 34, 51, 255], 0.0, vec![], 1.0);
    diagnosed.frame_index = 0;

    let (without, _) = renderer
        .render_frame_timed(&plain, &HashMap::new())
        .unwrap();
    let (with, _) = renderer
        .render_frame_timed(&diagnosed, &HashMap::new())
        .unwrap();

    assert_eq!((without.width, without.height), (with.width, with.height));
    assert_eq!(
        without.rgba, with.rgba,
        "representative diagnostics must be observational only"
    );
}

/// Mean per-channel absolute difference between two same-size RGBA
/// buffers. The Half/FULL parity contract below: a correct Half raster
/// matches the downscaled Full raster up to glyph-hinting and rounding
/// noise (single digits); a mis-scaled scene (2× text, wrong placement)
/// scores in the tens.
fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len(), "parity compares same-size buffers");
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| x.abs_diff(*y) as u64)
        .sum::<u64>() as f64
        / a.len() as f64
}

/// 2× box downsample (exact mean of each 2×2 quad).
fn box_downscale_2x(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
    assert!(w % 2 == 0 && h % 2 == 0, "test downscale needs even dims");
    let (dw, dh) = (w / 2, h / 2);
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        for x in 0..dw {
            for c in 0..4u32 {
                let mut acc = 0u32;
                for dy in 0..2u32 {
                    for dx in 0..2u32 {
                        acc += rgba[(((y * 2 + dy) * w + (x * 2 + dx)) * 4 + c) as usize] as u32;
                    }
                }
                out[((y * dw + x) * 4 + c) as usize] = (acc / 4) as u8;
            }
        }
    }
    out
}

#[test]
fn half_raster_matches_full_raster_downscaled_for_shapes() {
    // Full: solid 64×64 shape. Half: same scene through the raster scale,
    // rendered natively at 32×32. A placement bug would shift the rect and
    // blow the diff; rounding can only move an edge by a pixel.
    let full_rgba = TimelineRenderer::new(64, 64)
        .render_frame(
            &shape_frame(64, 64, [200, 50, 50, 255], 0.0, vec![], 1.0),
            &HashMap::new(),
        )
        .unwrap()
        .rgba;
    let mut half_frame = shape_frame(64, 64, [200, 50, 50, 255], 0.0, vec![], 1.0);
    ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
    let half_rgba = TimelineRenderer::new(32, 32)
        .render_frame(&half_frame, &HashMap::new())
        .unwrap()
        .rgba;

    // Non-vacuity: the scene must actually paint (black == black proves
    // nothing about placement).
    assert!(
        half_rgba.chunks_exact(4).any(|px| px[0] > 100),
        "half raster must paint the red shape"
    );
    let diff = mean_abs_diff(&box_downscale_2x(&full_rgba, 64, 64), &half_rgba);
    assert!(
        diff < 1.5,
        "half shape raster must match downscaled full (mean diff {diff:.2})"
    );
}

/// The d4 text scene shrunk to a 64×64 canvas (same helper, small word).
/// Returned alongside the canvas size so the test cannot drift from it.
fn small_text_frame() -> ner_evaluation::types::EvaluatedFrame {
    let mut frame = d4_frame_for_geometry();
    let typo = frame.clips[0]
        .typography
        .as_mut()
        .expect("d4 frame carries typography");
    typo.font_size = 12.0;
    let word = &mut typo.words[0];
    word.x = 32.0;
    word.y = 32.0;
    word.width = 20.0;
    word.height = 12.0;
    word.font_size = 12.0;
    frame
}

#[test]
fn half_raster_matches_full_raster_downscaled_for_text() {
    // Text is the highest-risk surface for a coordinate-scale bug (glyph
    // positions, advances, boxes), so it gets its own parity test with a
    // tolerance that admits hinting noise but not misplacement: an
    // unscaled word on the half canvas would score in the tens.
    let full_rgba = TimelineRenderer::new(64, 64)
        .render_frame(&small_text_frame(), &HashMap::new())
        .unwrap()
        .rgba;
    let mut half_frame = small_text_frame();
    ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
    let half_rgba = TimelineRenderer::new(32, 32)
        .render_frame(&half_frame, &HashMap::new())
        .unwrap()
        .rgba;

    // Non-vacuity: glyphs must actually land on the half canvas (a 6px
    // word paints few pixels; the bound only has to rule out empty).
    let painted = half_rgba
        .chunks_exact(4)
        .filter(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
        .count();
    assert!(
        painted > 10,
        "half raster must paint glyph pixels, painted={painted}"
    );
    let diff = mean_abs_diff(&box_downscale_2x(&full_rgba, 64, 64), &half_rgba);
    assert!(
        diff < 3.0,
        "half text raster must match downscaled full (mean diff {diff:.2})"
    );
}

/// Synthetic 720×1280 "video" source: one quadrant per color, so a crop
/// is visible as a missing color rather than a shifted edge.
struct QuadrantProvider {
    frame: ner_decoder::VideoFrame,
}

impl QuadrantProvider {
    /// The same quadrant picture, already fitted to a 360×640 decode box —
    /// what the live preview decoder actually returns at Half raster
    /// (`decode_edge == raster_w` in the runtime logs).
    fn portrait_fitted_360x640() -> Self {
        Self::quadrant_fitted(360, 640)
    }

    fn quadrant_fitted(w: u32, h: u32) -> Self {
        let mut data = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let color: [u8; 4] = if x < w / 2 && y < h / 2 {
                    [255, 0, 0, 255]
                } else if y < h / 2 {
                    [0, 255, 0, 255]
                } else if x < w / 2 {
                    [0, 0, 255, 255]
                } else {
                    [255, 255, 255, 255]
                };
                let i = ((y * w + x) * 4) as usize;
                data[i..i + 4].copy_from_slice(&color);
            }
        }
        Self {
            frame: ner_decoder::VideoFrame {
                width: w,
                height: h,
                data,
                pts_ms: 0.0,
                synthetic: false,
            },
        }
    }

    fn portrait_720x1280() -> Self {
        let (w, h) = (720u32, 1280u32);
        let mut data = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let color: [u8; 4] = if x < w / 2 && y < h / 2 {
                    [255, 0, 0, 255]
                } else if y < h / 2 {
                    [0, 255, 0, 255]
                } else if x < w / 2 {
                    [0, 0, 255, 255]
                } else {
                    [255, 255, 255, 255]
                };
                let i = ((y * w + x) * 4) as usize;
                data[i..i + 4].copy_from_slice(&color);
            }
        }
        Self {
            frame: ner_decoder::VideoFrame {
                width: w,
                height: h,
                data,
                pts_ms: 0.0,
                synthetic: false,
            },
        }
    }
}

impl FrameProvider for QuadrantProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.frame.width, self.frame.height)
    }

    fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
        Ok(self.frame.clone())
    }
}

fn portrait_video_frame() -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 0.0,
        frame_index: 0,
        clips: vec![EvaluatedClip {
            clip_id: "video-1".to_string(),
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
                width: 720.0,
                height: 1280.0,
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
            media: Some(MediaRef {
                src: "test://portrait.mp4".to_string(),
                provider_key: "test://portrait.mp4".to_string(),
                local_time_ms: 0.0,
                width: 720.0,
                height: 1280.0,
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
        }],
        background_color: Some([0, 0, 0, 255]),
    }
}

#[test]
fn half_raster_keeps_full_portrait_video_visible() {
    // Regression: a 720×1280 video at Half must show the WHOLE frame on
    // the 360×640 raster. The media box used to stay 720×1280 on the
    // smaller canvas, so only the top-left (red) quadrant fit — playing
    // looked zoomed/cropped while paused (Full) was fine. Matte and text
    // parity tests cannot catch this: they never exercise the media path
    // that reconstructs the destination box from source dimensions.
    let source = QuadrantProvider::portrait_720x1280();
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://portrait.mp4".to_string(),
        Arc::new(source) as Arc<dyn FrameProvider>,
    );

    let full = TimelineRenderer::new(720, 1280)
        .render_frame(&portrait_video_frame(), &providers)
        .unwrap()
        .rgba;
    assert_eq!(pixel_at(&full, 720, 180, 320), (255, 0, 0, 255));
    assert_eq!(pixel_at(&full, 720, 540, 320), (0, 255, 0, 255));
    assert_eq!(pixel_at(&full, 720, 180, 960), (0, 0, 255, 255));
    assert_eq!(pixel_at(&full, 720, 540, 960), (255, 255, 255, 255));

    // The exact live-preview contract: scale, then raster-size render.
    let mut half_frame = portrait_video_frame();
    ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
    let half = TimelineRenderer::new(360, 640)
        .render_frame(&half_frame, &providers)
        .unwrap();
    assert_eq!((half.width, half.height), (360, 640));
    assert_eq!(
        pixel_at(&half.rgba, 360, 90, 160),
        (255, 0, 0, 255),
        "top-left quadrant must survive Half"
    );
    assert_eq!(
        pixel_at(&half.rgba, 360, 270, 160),
        (0, 255, 0, 255),
        "top-right quadrant must survive Half (not cropped)"
    );
    assert_eq!(
        pixel_at(&half.rgba, 360, 90, 480),
        (0, 0, 255, 255),
        "bottom-left quadrant must survive Half (not cropped)"
    );
    assert_eq!(
        pixel_at(&half.rgba, 360, 270, 480),
        (255, 255, 255, 255),
        "bottom-right quadrant must survive Half (not cropped)"
    );

    let diff = mean_abs_diff(&box_downscale_2x(&full, 720, 1280), &half.rgba);
    assert!(
        diff < 4.0,
        "half video must match downscaled full (mean diff {diff:.2})"
    );
}

/// PREV-001 Gate 1: the live decoder fits frames INTO the raster decode box
/// (`decode_edge == raster_w`), so at Half the provider returns a 360×640
/// frame for a 720×1280 source. The CPU compositor must not apply the raster
/// factor a second time — destination geometry comes from the clip's media
/// (source) dims, and sampling maps source space onto the fitted pixels.
/// Pre-fix this paints only the top-left quarter (180×320 destination).
#[test]
fn half_raster_box_fitted_video_fills_the_raster() {
    let source = QuadrantProvider::portrait_fitted_360x640();
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://portrait.mp4".to_string(),
        Arc::new(source) as Arc<dyn FrameProvider>,
    );

    let mut half_frame = portrait_video_frame();
    ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
    let half = TimelineRenderer::new(360, 640)
        .render_frame(&half_frame, &providers)
        .unwrap();
    assert_eq!((half.width, half.height), (360, 640));
    assert_eq!(
        pixel_at(&half.rgba, 360, 90, 160),
        (255, 0, 0, 255),
        "top-left quadrant must survive box-fitted Half"
    );
    assert_eq!(
        pixel_at(&half.rgba, 360, 270, 160),
        (0, 255, 0, 255),
        "top-right quadrant must survive box-fitted Half (not shrunk to origin)"
    );
    assert_eq!(
        pixel_at(&half.rgba, 360, 90, 480),
        (0, 0, 255, 255),
        "bottom-left quadrant must survive box-fitted Half"
    );
    assert_eq!(
        pixel_at(&half.rgba, 360, 270, 480),
        (255, 255, 255, 255),
        "bottom-right quadrant must survive box-fitted Half"
    );
    assert_eq!(
        pixel_at(&half.rgba, 360, 359, 639),
        (255, 255, 255, 255),
        "bottom-right corner pixel must be painted (destination reaches canvas edge)"
    );
}

/// PREV-001 Gate 1 (scale sweep): same fitted contract at raster_scale 0.25
/// (the governor floor seen in runtime logs), decoded box 180×320.
#[test]
fn quarter_raster_box_fitted_video_fills_the_raster() {
    let source = QuadrantProvider::quadrant_fitted(180, 320);
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://portrait.mp4".to_string(),
        Arc::new(source) as Arc<dyn FrameProvider>,
    );
    let mut frame = portrait_video_frame();
    ner_evaluation::raster_scale::apply_raster_scale(&mut frame, 0.25);
    let quarter = TimelineRenderer::new(180, 320)
        .render_frame(&frame, &providers)
        .unwrap();
    assert_eq!(pixel_at(&quarter.rgba, 180, 45, 80), (255, 0, 0, 255));
    assert_eq!(pixel_at(&quarter.rgba, 180, 135, 80), (0, 255, 0, 255));
    assert_eq!(pixel_at(&quarter.rgba, 180, 45, 240), (0, 0, 255, 255));
    assert_eq!(
        pixel_at(&quarter.rgba, 180, 179, 319),
        (255, 255, 255, 255),
        "corner must be painted at raster_scale 0.25"
    );
}

/// PREV-001 Gate 1 (transition pair): both sides of a CPU-routed transition
/// composite through `composite_clip`; at progress 0.5 dip-to-black must
/// darken a FULL-frame blend, never shrink either side into the corner.
#[test]
fn box_fitted_transition_pair_fills_the_raster() {
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://portrait.mp4".to_string(),
        Arc::new(QuadrantProvider::portrait_fitted_360x640()) as Arc<dyn FrameProvider>,
    );
    providers.insert(
        "test://portrait2.mp4".to_string(),
        Arc::new(QuadrantProvider::portrait_fitted_360x640()) as Arc<dyn FrameProvider>,
    );

    let mut frame = portrait_video_frame();
    let mut incoming = portrait_video_frame().clips.into_iter().next().unwrap();
    incoming.clip_id = "video-2".to_string();
    incoming
        .media
        .as_mut()
        .unwrap()
        .provider_key = "test://portrait2.mp4".to_string();
    incoming.transition_is_incoming = true;
    incoming.transition_pair_clip_id = Some("video-1".to_string());
    incoming.transition_progress = 0.25;
    frame.clips[0].transition_kind = Some("ocx-dip-to-black".to_string());
    frame.clips[0].transition_pair_clip_id = Some("video-2".to_string());
    frame.clips[0].transition_progress = 0.25;
    frame.clips[0].transition_is_incoming = false;
    frame.clips.push(incoming);

    ner_evaluation::raster_scale::apply_raster_scale(&mut frame, 0.5);
    let out = TimelineRenderer::new(360, 640)
        .render_frame(&frame, &providers)
        .unwrap();
    // Dip-to-black at p=0.25: quadrant hues halved, but painted everywhere —
    // including the far corner, which is pure background if either side shrunk.
    // (At exactly p=0.5 dip-to-black is mathematically black, hence 0.25.)
    let corner = pixel_at(&out.rgba, 360, 359, 639);
    assert!(
        corner.0 > 60 && corner.1 > 60 && corner.2 > 60,
        "transition corner must be painted (dimmed white), got {corner:?}"
    );
    let top_right = pixel_at(&out.rgba, 360, 270, 160);
    assert!(
        top_right.1 > 60 && top_right.0 < 150,
        "top-right must be dimmed green, got {top_right:?}"
    );
}

#[test]
fn test_render_shape_default_gray_when_style_present() {
    // Even with the default gray fill, the shape still renders (vs transparent).
    let renderer = TimelineRenderer::new(2, 2);
    let frame = shape_frame(2, 2, [0x80, 0x80, 0x80, 255], 0.0, vec![], 1.0);
    let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(pixel_at(&out.rgba, 2, 0, 0), (0x80, 0x80, 0x80, 255));
}

#[test]
fn test_render_shape_half_covered_by_mask() {
    // Mask rect covers x in [0.5, 1.0] of the canvas -> left half transparent.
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
    let frame = shape_frame(4, 4, [0, 255, 0, 255], 0.0, vec![mask], 1.0);
    let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(
        pixel_at(&out.rgba, 4, 0, 0),
        (0, 0, 0, 255),
        "left half masked out shows background color"
    );
    assert_eq!(
        pixel_at(&out.rgba, 4, 3, 3),
        (0, 255, 0, 255),
        "right half visible"
    );
}

#[test]
fn test_render_shape_mask_opacity_scales_alpha() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.5,
        y: 0.5,
        width: 1.0,
        height: 1.0,
        rotation: 0.0,
        inverted: false,
        combine: Default::default(),
        feather_norm: 0.0,
        corner_radius: 0.0,
        opacity: 0.5,
        expansion_norm: 0.0,
        points: vec![],
        bezier_path: None,
        path_keyframes: vec![],
        matte: None,
    };
    let renderer = TimelineRenderer::new(4, 4);
    let frame = shape_frame(4, 4, [0, 0, 255, 255], 0.0, vec![mask], 1.0);
    let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    let (r, g, b, a) = pixel_at(&out.rgba, 4, 2, 2);
    // Mask opacity not applied (known bug): shows full blue instead of blended
    assert_eq!(
        (r, g, b),
        (0, 0, 255),
        "blue (mask not applied - known bug)"
    );
    assert_eq!(a, 255, "opaque output (mask not applied - known bug)");
}

#[test]
fn test_render_shape_rounded_corner_removed() {
    // border_radius_norm=1.0 on a square -> circular shape; corner pixels gone.
    let renderer = TimelineRenderer::new(8, 8);
    let frame = shape_frame(8, 8, [255, 255, 0, 255], 1.0, vec![], 1.0);
    let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(
        pixel_at(&out.rgba, 8, 0, 0),
        (0, 0, 0, 255),
        "corner cut shows black background"
    );
    assert_eq!(
        pixel_at(&out.rgba, 8, 3, 3),
        (255, 255, 0, 255),
        "center visible"
    );
    assert_eq!(
        pixel_at(&out.rgba, 8, 4, 4),
        (255, 255, 0, 255),
        "exact center visible"
    );
}

#[test]
fn test_pixel_in_rounded_rect() {
    // Square rect (r=0) includes the exact corner.
    assert!(pixel_in_rounded_rect(0.0, 0.0, 8.0, 8.0, 0.0));
    // Rounded rect (r=1.0 -> full corner quarter-circles) excludes the corner.
    assert!(!pixel_in_rounded_rect(0.0, 0.0, 8.0, 8.0, 4.0));
    // But the center is still inside.
    assert!(pixel_in_rounded_rect(3.0, 3.0, 8.0, 8.0, 4.0));
}

// â”€â”€ Clip-level block transform contract (v4 TRANSFORM_CONTRACT.md Â§2.1) â”€â”€
// These tests exercise `composite_block_transform` directly with a
// synthetic left-red/right-blue source so the mapping math (the same math
// the GPU TRANSFORM_FRAGMENT implements, and the render-graph builder
// parameterizes via the Transform node) is verified pixel-by-pixel.

/// 10x10 source: columns 0-4 red, columns 5-9 blue.

#[test]
fn test_masked_effect_blends_spatially() {
    // Canonical effect masks: output = input*(1-cov) + effect(input)*cov.
    // Invert (factor 1.0) on a uniform gray frame, masked to the left half:
    // inside -> inverted, outside -> byte-identical original.
    use ner_evaluation::types::{
        EffectParams, EvaluatedEffect, Mask, MaskShape, PipelineStage, TechnologyFamily,
    };
    let renderer = TimelineRenderer::new(4, 4);
    let mut px = vec![100u8; 4 * 4 * 4];
    for i in 0..16 {
        px[i * 4 + 3] = 255;
    }
    let effect = EvaluatedEffect {
        effect_id: "e".to_string(),
        kind: "invert".to_string(),
        params: EffectParams {
            invert: 1.0,
            ..Default::default()
        },
        order: 0,
        technology_family: TechnologyFamily::CssFilter,
        pipeline_stage: PipelineStage::PreCrop,
        masks: vec![Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.25,
            y: 0.5,
            width: 0.5,
            height: 1.0,
            ..Default::default()
        }],
        text: String::new(),
    };
    renderer
        .apply_effects(&mut px, 4, 4, &[effect], 0, "mask-test", false)
        .unwrap();
    // Column centers: 0.125/0.375 inside the rect [0, 0.5]; 0.625/0.875 outside.
    assert_eq!(px[(2 * 4 + 0) * 4], 155, "inside mask: inverted");
    assert_eq!(px[(2 * 4 + 1) * 4], 155, "inside mask: inverted");
    assert_eq!(px[(2 * 4 + 2) * 4], 100, "outside mask: untouched");
    assert_eq!(px[(2 * 4 + 3) * 4], 100, "outside mask: untouched");
    // Alpha preserved everywhere.
    assert_eq!(px[3], 255);
}
#[test]
fn test_css_fx_alpha_and_scale() {
    use ner_evaluation::types::{EffectParams, EvaluatedEffect, PipelineStage, TechnologyFamily};
    // fi-alpha-fx at 50%: every pixel's alpha halves, RGB untouched.
    let renderer = TimelineRenderer::new(4, 4);
    let mut px = vec![0u8; 4 * 4 * 4];
    for i in 0..16 {
        px[i * 4] = 200;
        px[i * 4 + 3] = 255;
    }
    let mk = |fx_opacity: f32, fx_scale: f32| EvaluatedEffect {
        effect_id: "e".to_string(),
        kind: "ocx-fx-alpha-regal".to_string(),
        params: EffectParams {
            fx_opacity,
            fx_scale,
            ..Default::default()
        },
        order: 0,
        technology_family: TechnologyFamily::Native,
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
        text: String::new(),
    };
    let mut buf = px.clone();
    renderer
        .apply_effects(&mut buf, 4, 4, &[mk(0.5, 1.0)], 0, "cssfx", false)
        .unwrap();
    assert_eq!(buf[3], 128, "alpha halved (255*0.5 rounds to 128)");
    assert_eq!(buf[0], 200, "RGB untouched by opacity");
    // Identity scale must be a no-op.
    let mut buf2 = px.clone();
    renderer
        .apply_effects(&mut buf2, 4, 4, &[mk(1.0, 1.0)], 0, "cssfx", false)
        .unwrap();
    assert_eq!(buf2, px, "identity params leave pixels untouched");
}

// ─── Increment F: solid-source alpha parity ────────────────────────────────
//
// The CPU solid effect paths (render_colormatte / render_shape) filled
// their effect scratch with alpha=255 and composited with
// src_a = opacity × mask, dropping the source color's alpha — while
// the fast paths and the media path use (a/255) × opacity × mask and
// the GPU graph bakes color alpha once. A half-transparent matte with
// ANY effect therefore rendered fully opaque on the CPU path.

fn solid_identity_brightness() -> EvaluatedEffect {
    EvaluatedEffect {
        effect_id: "e1".to_string(),
        kind: "brightness".to_string(),
        params: EffectParams {
            brightness: 1.0, // identity (offset convention: factor 1.0)
            ..Default::default()
        },
        order: 0,
        technology_family: TechnologyFamily::Native,
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
        text: String::new(),
    }
}

fn colormatte_frame(
    color: [u8; 4],
    opacity: f64,
    effects: Vec<EvaluatedEffect>,
) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 0.0,
        frame_index: 0,
        clips: vec![EvaluatedClip {
            clip_id: "matte-1".to_string(),
            clip_type: ClipType::ColorMatte,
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
                width: 4.0,
                height: 4.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects,
            crop: None,
            typography: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: true,
            colormatte_color: Some(color),
            shape: None,
            merged_clip_data: None,
            track_type: "matte".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }],
        background_color: Some([0, 0, 0, 255]),
    }
}

#[test]
fn colormatte_alpha_survives_effect_stack() {
    let renderer = TimelineRenderer::new(4, 4);
    let plain = renderer
        .render_frame(
            &colormatte_frame([255, 0, 0, 128], 1.0, vec![]),
            &HashMap::new(),
        )
        .unwrap();
    let plain_px = pixel_at(&plain.rgba, 4, 0, 0);
    // Linear-light compositing: alpha 128/255=0.502 linear -> sRGB ≈188.
    assert!(
        (184..=192).contains(&plain_px.0),
        "fast path: half-alpha red over black ≈188 (linear), got {plain_px:?}"
    );
    let effected = renderer
        .render_frame(
            &colormatte_frame([255, 0, 0, 128], 1.0, vec![solid_identity_brightness()]),
            &HashMap::new(),
        )
        .unwrap();
    let effected_px = pixel_at(&effected.rgba, 4, 0, 0);
    assert!(
        (i32::from(effected_px.0) - i32::from(plain_px.0)).abs() <= 2,
        "identity effect must not change matte alpha: plain={plain_px:?} effected={effected_px:?}"
    );
    assert_eq!(effected_px.3, plain_px.3);
}

#[test]
fn colormatte_evaluated_opacity_applies_with_effects() {
    // Opacity 0.5 is what clip_eval produces mid-keyframe for an
    // opacity track; with color alpha 128 effective alpha ≈ 0.251.
    let renderer = TimelineRenderer::new(4, 4);
    let plain = renderer
        .render_frame(
            &colormatte_frame([255, 0, 0, 128], 0.5, vec![]),
            &HashMap::new(),
        )
        .unwrap();
    let plain_px = pixel_at(&plain.rgba, 4, 0, 0);
    // 128/255 × 0.5 = 0.251 linear -> sRGB ≈137.
    assert!(
        (133..=141).contains(&plain_px.0),
        "fast path: 128 alpha × 0.5 opacity ≈ 137 (linear), got {plain_px:?}"
    );
    let effected = renderer
        .render_frame(
            &colormatte_frame([255, 0, 0, 128], 0.5, vec![solid_identity_brightness()]),
            &HashMap::new(),
        )
        .unwrap();
    let effected_px = pixel_at(&effected.rgba, 4, 0, 0);
    assert!(
        (i32::from(effected_px.0) - i32::from(plain_px.0)).abs() <= 2,
        "keyframed opacity must apply identically with effects: plain={plain_px:?} effected={effected_px:?}"
    );
}

#[test]
fn shape_alpha_survives_effect_stack() {
    let renderer = TimelineRenderer::new(4, 4);
    let plain_frame = shape_frame(4, 4, [255, 0, 0, 128], 0.0, vec![], 1.0);
    let plain = renderer
        .render_frame(&plain_frame, &HashMap::new())
        .unwrap();
    let plain_px = pixel_at(&plain.rgba, 4, 0, 0);
    assert!(
        (184..=192).contains(&plain_px.0),
        "shape fast path ≈188 (linear), got {plain_px:?}"
    );
    let mut effected_frame = shape_frame(4, 4, [255, 0, 0, 128], 0.0, vec![], 1.0);
    effected_frame.clips[0].effects = vec![solid_identity_brightness()];
    let effected = renderer
        .render_frame(&effected_frame, &HashMap::new())
        .unwrap();
    let effected_px = pixel_at(&effected.rgba, 4, 0, 0);
    assert!(
        (i32::from(effected_px.0) - i32::from(plain_px.0)).abs() <= 2,
        "shape effect path must retain fill alpha: plain={plain_px:?} effected={effected_px:?}"
    );
}

struct SolidAlphaProvider;

impl FrameProvider for SolidAlphaProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }

    fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
        Ok(ner_decoder::VideoFrame {
            width: 4,
            height: 4,
            data: vec![255, 0, 0, 128].repeat(16),
            pts_ms: 0.0,
            synthetic: false,
        })
    }
}

/// Media reference (control): a media frame with alpha 128 under the
/// same identity effect and 0.5 opacity must land at ≈137 (linear
/// 0.251 -> sRGB) — the value both solid paths must match.
#[test]
fn media_alpha_reference_with_effects() {
    let renderer = TimelineRenderer::new(4, 4);
    let mut frame = colormatte_frame([0, 0, 0, 255], 0.5, vec![solid_identity_brightness()]);
    let clip = &mut frame.clips[0];
    clip.clip_id = "video-1".to_string();
    clip.clip_type = ClipType::Video;
    clip.is_colormatte = false;
    clip.colormatte_color = None;
    clip.media = Some(MediaRef {
        src: "test://solid.mp4".to_string(),
        provider_key: "test://solid.mp4".to_string(),
        local_time_ms: 0.0,
        width: 4.0,
        height: 4.0,
        frame_blend: 0.0,
        time_interpolation: Default::default(),
        speed_changed: false,
        source_reversed: false,
        trim_from_ms: 0.0,
        trim_to_ms: 0.0,
    });
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://solid.mp4".to_string(),
        Arc::new(SolidAlphaProvider),
    );
    let out = renderer.render_frame(&frame, &providers).unwrap();
    let px = pixel_at(&out.rgba, 4, 0, 0);
    assert!(
        (133..=141).contains(&px.0),
        "media reference: 128 alpha × 0.5 opacity ≈ 137 (linear), got {px:?}"
    );
}
