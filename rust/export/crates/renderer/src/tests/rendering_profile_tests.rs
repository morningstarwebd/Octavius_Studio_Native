//! Wave 2A: production rendering-profile integration tests.
//!
//! These exercise the real production `RenderPipeline` (not just the executor
//! internals): profile selection, graph working-format propagation, FP16
//! `RenderedFrame` production, the explicit RGBA8 preview boundary and
//! explicit rejection of unsupported components.

use super::*;
use crate::pipeline::{Backend, RenderPipeline};
use crate::RenderingProfile;
use std::collections::HashMap;

fn solid_background_frame(rgba: [u8; 4]) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 0.0,
        frame_index: 0,
        clips: vec![],
        background_color: Some(rgba),
    }
}

#[test]
fn cpu_forced_quality_profile_fails_explicitly() {
    let result = RenderPipeline::with_backend_profile_blocking(
        4,
        4,
        Some(Backend::Cpu),
        RenderingProfile::Rgba16FloatQuality,
    );
    let error = result
        .err()
        .expect("quality profile must not run on CPU")
        .to_string();
    assert!(error.contains("rgba16_float_quality"), "{error}");
    assert!(error.contains("GPU"), "{error}");
}

#[test]
fn default_profile_stays_rgba8_fast_and_renders_rgba8() {
    let mut pipeline = RenderPipeline::with_backend_blocking(4, 4, None);
    assert_eq!(pipeline.profile(), RenderingProfile::Rgba8Fast);
    let frame = pipeline
        .render_frame(&solid_background_frame([200, 100, 50, 255]), &HashMap::new())
        .unwrap();
    assert_eq!(frame.profile, RenderingProfile::Rgba8Fast);
    assert_eq!(frame.pixel_format(), ner_color::frame::PixelFormat::Rgba8);
    assert_eq!(frame.alpha_mode(), ner_color::frame::AlphaMode::Straight);
    assert_eq!(frame.color_info(), ner_color::ColorInfo::SRGB_FULL);
    assert_eq!(frame.rgba.len(), 4 * 4 * 4);
    let canonical = crate::rendered_frame_to_canonical(&frame).unwrap();
    assert!(canonical.descriptor.is_renderer_rgba8());
}

#[test]
fn quality_profile_produces_fp16_frame_and_explicit_rgba8_preview_boundary() {
    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        4,
        4,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(error) => {
            // Without an FP16-capable GPU the profile must fail explicitly
            // rather than downgrade; this test then records that contract.
            let message = error.to_string();
            eprintln!("[rendering_profile_tests] quality profile unavailable: {message}");
            assert!(message.contains("rgba16_float_quality"), "{message}");
            return;
        }
    };
    assert_eq!(pipeline.profile(), RenderingProfile::Rgba16FloatQuality);
    assert!(pipeline.has_gpu());
    let adapter = pipeline
        .gpu_device()
        .map(|device| format!("{} ({:?})", device.adapter_info.name, device.adapter_info.device_type))
        .unwrap_or_else(|| "<none>".to_string());
    eprintln!("[rendering_profile_tests] FP16 pipeline adapter: {adapter}");

    let frame = pipeline
        .render_frame(&solid_background_frame([255, 0, 0, 255]), &HashMap::new())
        .unwrap();
    assert_eq!(frame.profile, RenderingProfile::Rgba16FloatQuality);
    assert_eq!(
        frame.pixel_format(),
        ner_color::frame::PixelFormat::Rgba16Float
    );
    assert_eq!(frame.alpha_mode(), ner_color::frame::AlphaMode::Premultiplied);
    assert_eq!(frame.color_info(), ner_color::ColorInfo::LINEAR_REC709_FULL);
    assert_eq!(frame.rgba.len(), 4 * 4 * 8);
    let texture = frame
        .texture
        .as_ref()
        .expect("quality frame carries its GPU texture");
    assert_eq!(texture.format(), wgpu::TextureFormat::Rgba16Float);

    let canonical = crate::rendered_frame_to_canonical(&frame).unwrap();
    assert!(canonical.descriptor.is_canonical_working());
    let red = ner_color::frame::f16_to_f32(u16::from_le_bytes(
        canonical.data[..2].try_into().unwrap(),
    ));
    let alpha = ner_color::frame::f16_to_f32(u16::from_le_bytes(
        canonical.data[6..8].try_into().unwrap(),
    ));
    assert!((red - 1.0).abs() < 0.01, "red={red}");
    assert!((alpha - 1.0).abs() < 0.01, "alpha={alpha}");

    // Explicit, documented RGBA8 boundary for preview presentation.
    let preview = pipeline.preview_boundary_rgba8(&frame).unwrap();
    assert_eq!(preview.profile, RenderingProfile::Rgba8Fast);
    assert_eq!(preview.rgba.len(), 4 * 4 * 4);
    assert_eq!(&preview.rgba[..4], &[255, 0, 0, 255]);
    let preview_texture = preview.texture.as_ref().expect("preview texture converted");
    assert_eq!(preview_texture.format(), wgpu::TextureFormat::Rgba8UnormSrgb);
    // The converted preview frame is accepted by the presenter's canonical
    // boundary (the presenter is RGBA8-qualified).
    ner_gpu::GpuCanonicalFrame::for_preview(
        Arc::clone(preview_texture),
        preview.device_generation,
        0.0,
        0,
    )
    .expect("converted preview texture must be presentable");

    // Streaming export keeps the working frame on the GPU and reads back
    // only after the explicit RGBA8 delivery conversion.
    pipeline.set_readback_enabled(false);
    let gpu_only = pipeline
        .render_frame(&solid_background_frame([255, 0, 0, 255]), &HashMap::new())
        .unwrap();
    assert!(gpu_only.rgba.is_empty());
    assert_eq!(gpu_only.profile, RenderingProfile::Rgba16FloatQuality);
    let delivery = pipeline.export_boundary_rgba8(&gpu_only).unwrap();
    assert_eq!(delivery.profile, RenderingProfile::Rgba8Fast);
    assert_eq!(delivery.rgba.len(), 4 * 4 * 4);
    assert_eq!(&delivery.rgba[..4], &[255, 0, 0, 255]);
    assert!(delivery.texture.is_none());
    assert!(pipeline.export_boundary_rgba8(&frame).is_err());
    pipeline.set_readback_enabled(true);
    let translucent_reference = pipeline
        .render_frame(&solid_background_frame([255, 0, 0, 128]), &HashMap::new())
        .unwrap();
    let expected_alpha = pipeline.preview_boundary_rgba8(&translucent_reference).unwrap();
    pipeline.set_readback_enabled(false);
    let translucent = pipeline
        .render_frame(&solid_background_frame([255, 0, 0, 128]), &HashMap::new())
        .unwrap();
    let alpha_delivery = pipeline.export_boundary_rgba8(&translucent).unwrap();
    assert!(alpha_delivery.rgba.iter().zip(&expected_alpha.rgba).all(|(actual, expected)|
        (*actual as i16 - *expected as i16).abs() <= 1
    ));

    // An RGBA8 frame passes through the boundary unchanged.
    let mut rgba_pipeline = RenderPipeline::with_backend_blocking(4, 4, None);
    let rgba_frame = rgba_pipeline
        .render_frame(&solid_background_frame([1, 2, 3, 255]), &HashMap::new())
        .unwrap();
    let same = rgba_pipeline.preview_boundary_rgba8(&rgba_frame).unwrap();
    assert_eq!(same.profile, RenderingProfile::Rgba8Fast);
    assert_eq!(same.rgba, rgba_frame.rgba);
}

#[test]
fn quality_profile_rejects_cpu_only_effect_before_execution() {
    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        4,
        4,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(_) => return,
    };
    // A CPU-only effect (temporal `echo`) has no FP16 shader; the production
    // pipeline must reject it explicitly before any graph is built, not fall
    // back to CPU/RGBA8.
    let mut frame = shape_frame(4, 4, [255, 255, 255, 255], 0.0, vec![], 1.0);
    frame.clips[0].effects.push(EvaluatedEffect {
        effect_id: "echo-1".to_string(),
        kind: "echo".to_string(),
        params: EffectParams::default(),
        order: 0,
        technology_family: TechnologyFamily::Native,
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
        text: String::new(),
    });
    let error = pipeline
        .render_frame(&frame, &HashMap::new())
        .expect_err("CPU-only effect must fail in the FP16 profile")
        .to_string();
    assert!(error.contains("rgba16_float_quality"), "{error}");
    assert!(error.contains("CPU-only effect"), "{error}");
}

#[test]
fn quality_profile_rejects_unqualified_effect_in_fp16_executor() {
    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        4,
        4,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(_) => return,
    };
    // An effect kind with no qualified FP16 shader reaches the executor's
    // whole-graph capability check and fails explicitly before any pass runs.
    let mut frame = temporal_media_frame(
        "test://fx.mp4",
        0.0,
        TimeInterpolation::FrameSampling,
        false,
        0.0,
    );
    frame.clips[0].effects.push(EvaluatedEffect {
        effect_id: "unknown-1".to_string(),
        kind: "no-such-effect".to_string(),
        params: EffectParams::default(),
        order: 0,
        technology_family: TechnologyFamily::Native,
        pipeline_stage: PipelineStage::PreCrop,
        masks: Vec::new(),
        text: String::new(),
    });
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://fx.mp4".to_string(),
        Arc::new(TemporalCanonicalProvider {
            fps: 2.0,
            split_ms: 1000.0,
            fail_from_ms: None,
        }),
    );
    let error = pipeline
        .render_frame(&frame, &providers)
        .expect_err("unqualified effect must fail in the FP16 profile")
        .to_string();
    assert!(error.contains("rgba16_float_quality"), "{error}");
    assert!(error.contains("not qualified for the FP16 renderer"), "{error}");
}

/// Canonical provider for FP16 temporal tests: frames are blue before
/// `split_ms` and red from `split_ms` on, in 16-bit sRGB canonical samples.
struct TemporalCanonicalProvider {
    fps: f64,
    split_ms: f64,
    fail_from_ms: Option<f64>,
}

impl FrameProvider for TemporalCanonicalProvider {
    fn dimensions(&self) -> (u32, u32) {
        (4, 4)
    }
    fn fps(&self) -> f64 {
        self.fps
    }
    fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
        anyhow::bail!("legacy RGBA8 fetch must not run for FP16 temporal blending")
    }
    fn canonical_source_bits(&self) -> Option<u8> {
        Some(8)
    }
    fn get_canonical_frame(&self, time_ms: f64) -> Result<ner_color::frame::CanonicalFrame> {
        use ner_color::frame::{
            AlphaMode as FrameAlpha, CanonicalFrame, FrameDescriptor, PixelFormat,
        };
        if self.fail_from_ms.is_some_and(|limit| time_ms >= limit) {
            anyhow::bail!("neighbour source frame unavailable");
        }
        let descriptor = FrameDescriptor::tight(
            4,
            4,
            PixelFormat::Rgba16,
            FrameAlpha::Straight,
            ner_color::ColorInfo::SRGB_FULL,
        )?;
        let values: [u16; 4] = if time_ms < self.split_ms {
            [0, 0, 65535, 65535]
        } else {
            [65535, 0, 0, 65535]
        };
        let mut data = Vec::with_capacity(4 * 4 * 8);
        for _ in 0..16 {
            for value in values {
                data.extend_from_slice(&value.to_le_bytes());
            }
        }
        Ok(CanonicalFrame::new(descriptor, data)?)
    }
}

fn temporal_media_frame(
    src: &str,
    local_time_ms: f64,
    time_interpolation: TimeInterpolation,
    speed_changed: bool,
    frame_blend: f64,
) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: local_time_ms,
        frame_index: 0,
        clips: vec![EvaluatedClip {
            clip_id: "temporal-clip".to_string(),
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
                width: 4.0,
                height: 4.0,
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
                src: src.to_string(),
                provider_key: src.to_string(),
                local_time_ms,
                width: 4.0,
                height: 4.0,
                frame_blend,
                time_interpolation,
                speed_changed,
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

fn fp16_channel(rgba: &[u8], channel: usize) -> f32 {
    let offset = channel * 2;
    ner_color::frame::f16_to_f32(u16::from_le_bytes(rgba[offset..offset + 2].try_into().unwrap()))
}

#[test]
fn quality_profile_blends_time_interpolation_in_fp16() {
    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        4,
        4,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(_) => return,
    };
    // 2 fps: 750 ms sits halfway between the source frames at 500 ms (blue)
    // and 1000 ms (red); with speed_changed the blend weight is 0.5.
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://temporal.mp4".to_string(),
        Arc::new(TemporalCanonicalProvider {
            fps: 2.0,
            split_ms: 1000.0,
            fail_from_ms: None,
        }),
    );
    let frame = temporal_media_frame(
        "test://temporal.mp4",
        750.0,
        TimeInterpolation::FrameBlending,
        true,
        0.0,
    );
    let rendered = pipeline
        .render_frame(&frame, &providers)
        .expect("FP16 temporal blend must render");
    assert_eq!(rendered.profile, RenderingProfile::Rgba16FloatQuality);
    let red = fp16_channel(&rendered.rgba, 0);
    let blue = fp16_channel(&rendered.rgba, 2);
    let alpha = fp16_channel(&rendered.rgba, 3);
    assert!((red - 0.5).abs() < 0.01, "red={red}");
    assert!((blue - 0.5).abs() < 0.01, "blue={blue}");
    assert!((alpha - 1.0).abs() < 0.01, "alpha={alpha}");
}

#[test]
fn quality_profile_blends_legacy_frame_blend_in_fp16() {
    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        4,
        4,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(_) => return,
    };
    // Provider fps 0 falls back to 30 fps: the neighbour of 5000 ms is one
    // frame step back (4966.67 ms, blue) blended at frame_blend 50 % over the
    // primary at 5000 ms (red).
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://blend.mp4".to_string(),
        Arc::new(TemporalCanonicalProvider {
            fps: 0.0,
            split_ms: 5000.0,
            fail_from_ms: None,
        }),
    );
    let frame = temporal_media_frame(
        "test://blend.mp4",
        5000.0,
        TimeInterpolation::FrameSampling,
        false,
        50.0,
    );
    let rendered = pipeline
        .render_frame(&frame, &providers)
        .expect("FP16 frame blend must render");
    let red = fp16_channel(&rendered.rgba, 0);
    let blue = fp16_channel(&rendered.rgba, 2);
    assert!((red - 0.5).abs() < 0.01, "red={red}");
    assert!((blue - 0.5).abs() < 0.01, "blue={blue}");
}

#[test]
fn quality_profile_fails_explicitly_when_temporal_neighbour_is_unavailable() {
    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        4,
        4,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(_) => return,
    };
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(
        "test://flaky.mp4".to_string(),
        Arc::new(TemporalCanonicalProvider {
            fps: 2.0,
            split_ms: 1000.0,
            fail_from_ms: Some(1000.0),
        }),
    );
    let frame = temporal_media_frame(
        "test://flaky.mp4",
        750.0,
        TimeInterpolation::FrameBlending,
        true,
        0.0,
    );
    let error = pipeline
        .render_frame(&frame, &providers)
        .expect_err("missing temporal neighbour must fail explicitly")
        .to_string();
    assert!(error.contains("rgba16_float_quality"), "{error}");
    assert!(error.contains("temporal neighbour decode failed"), "{error}");
}

#[test]
fn quality_profile_rasterises_text_as_linear_premultiplied_fp16() {
    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        64,
        64,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(_) => return,
    };
    // Typography flows through the same production pipeline: a text clip is
    // rasterised by the FP16 text node and composited as linear premultiplied
    // working pixels (never an RGBA8 intermediate).
    let word = text_word("FP16", 32.0, 32.0, 16.0);
    let frame = text_frame(
        64, 64, 1.0, 1.0, 0.0, false, false, 0.5, 0.5, 16.0, word,
    );
    let rendered = pipeline
        .render_frame(&frame, &HashMap::new())
        .expect("FP16 text must render");
    assert_eq!(rendered.profile, RenderingProfile::Rgba16FloatQuality);
    let painted = rendered
        .rgba
        .chunks_exact(8)
        .enumerate()
        .any(|(pixel, bytes)| {
            let alpha = ner_color::frame::f16_to_f32(u16::from_le_bytes(
                bytes[6..8].try_into().unwrap(),
            ));
            let red = ner_color::frame::f16_to_f32(u16::from_le_bytes(
                bytes[0..2].try_into().unwrap(),
            ));
            let _ = pixel;
            alpha > 0.0 && red > 0.0
        });
    assert!(
        painted,
        "text glyphs must produce non-zero premultiplied linear FP16 pixels"
    );
}
