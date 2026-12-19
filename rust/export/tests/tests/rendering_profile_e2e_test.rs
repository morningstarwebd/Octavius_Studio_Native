//! Wave 2A end-to-end: real 10-bit media → production streaming decoder →
//! production `RenderPipeline` in `Rgba16FloatQuality` → FP16 `RenderedFrame`.
//!
//! Proves the high-bit-depth samples reach the renderer without crossing the
//! legacy RGBA8 transport and that the production FP16 profile runs on the
//! real GPU adapter (GTX 1650 in the verification environment).

use std::collections::HashMap;
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use ner_evaluation::types::{
    BlendMode, ClipType, EvaluatedClip, EvaluatedCompositing, EvaluatedFrame, EvaluatedTransform,
    MediaRef,
};
use ner_renderer::{RenderPipeline, RenderingProfile};

const W: u32 = 64;
const H: u32 = 64;

fn run_ffmpeg(args: &[String]) {
    let ffmpeg = ner_decoder::find_ffmpeg().expect("ffmpeg available");
    let output = Command::new(&ffmpeg)
        .args(args)
        .output()
        .expect("spawn ffmpeg");
    assert!(
        output.status.success(),
        "ffmpeg fixture generation failed: {}\nargs: {:?}",
        String::from_utf8_lossy(&output.stderr),
        args
    );
}

fn media_frame(src: &str) -> EvaluatedFrame {
    EvaluatedFrame {
        global_grading: Default::default(),
        time_ms: 0.0,
        frame_index: 0,
        clips: vec![EvaluatedClip {
            clip_id: "fp16-clip".to_string(),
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
                width: W as f64,
                height: H as f64,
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
                local_time_ms: 0.0,
                width: W as f64,
                height: H as f64,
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
fn ten_bit_media_reaches_production_fp16_renderer_without_rgba8_quantisation() {
    if ner_decoder::find_ffmpeg().is_err() {
        eprintln!("[fp16-e2e] ffmpeg unavailable; skipping");
        return;
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let raw = dir.path().join("gradient_10bit.yuv");
    let encoded = dir.path().join("gradient_10bit.mkv");

    // 10-bit luma 400 on the left half, 401 on the right half: adjacent
    // 10-bit codes that collapse to the same 8-bit value.
    let mut pixels = Vec::with_capacity((W * H * 3) as usize);
    for _y in 0..H {
        for x in 0..W {
            let luma = if x < W / 2 { 400u16 } else { 401u16 };
            pixels.extend_from_slice(&luma.to_le_bytes());
        }
    }
    for _ in 0..(W * H / 2) {
        pixels.extend_from_slice(&512u16.to_le_bytes());
    }
    std::fs::write(&raw, pixels).unwrap();
    run_ffmpeg(&[
        "-y".into(), "-hide_banner".into(), "-loglevel".into(), "error".into(),
        "-f".into(), "rawvideo".into(), "-pix_fmt".into(), "yuv420p10le".into(),
        "-s".into(), format!("{W}x{H}"), "-r".into(), "25".into(),
        "-i".into(), raw.to_string_lossy().into_owned(),
        "-frames:v".into(), "1".into(),
        "-c:v".into(), "ffv1".into(),
        encoded.to_string_lossy().into_owned(),
    ]);

    let provider = ner_decoder::StreamingVideoProvider::open_blocking_with_timeout(
        &encoded,
        Duration::from_secs(10),
    )
    .expect("open streaming provider");
    assert_eq!(
        ner_decoder::FrameProvider::canonical_source_bits(&provider),
        Some(10)
    );
    let mut providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
    providers.insert("fp16-e2e".to_string(), Arc::new(provider));

    let mut pipeline = match RenderPipeline::with_backend_profile_blocking(
        W,
        H,
        None,
        RenderingProfile::Rgba16FloatQuality,
    ) {
        Ok(pipeline) => pipeline,
        Err(error) => {
            eprintln!("[fp16-e2e] FP16 profile unavailable on this machine: {error:#}");
            return;
        }
    };
    let adapter = pipeline
        .gpu_device()
        .map(|device| format!("{} ({:?})", device.adapter_info.name, device.adapter_info.device_type))
        .unwrap_or_else(|| "<none>".to_string());
    eprintln!("[fp16-e2e] adapter: {adapter}");

    let frame = media_frame("fp16-e2e");
    let rendered = pipeline
        .render_frame(&frame, &providers)
        .expect("production FP16 render must succeed");
    assert_eq!(rendered.profile, RenderingProfile::Rgba16FloatQuality);
    assert_eq!(rendered.rgba.len(), (W * H * 8) as usize);
    assert_eq!(
        rendered.texture.as_ref().map(|t| format!("{:?}", t.format())),
        Some("Rgba16Float".to_string())
    );

    let canonical = ner_renderer::rendered_frame_to_canonical(&rendered).expect("canonical");
    assert!(canonical.descriptor.is_canonical_working());

    let red_at = |x: u32, y: u32| -> f32 {
        let off = ((y * W + x) * 8) as usize;
        ner_color::frame::f16_to_f32(u16::from_le_bytes(
            canonical.data[off..off + 2].try_into().unwrap(),
        ))
    };
    let left = red_at(8, 32);
    let right = red_at(W - 8, 32);
    eprintln!("[fp16-e2e] red left={left} right={right}");
    assert!(left > 0.0, "left half must not be black: {left}");
    assert!(
        right > left,
        "10-bit luma step was lost before the FP16 renderer: left={left}, right={right}"
    );

    // Explicit RGBA8 preview boundary still yields a valid preview frame.
    let preview = pipeline
        .preview_boundary_rgba8(&rendered)
        .expect("preview boundary");
    assert_eq!(preview.profile, RenderingProfile::Rgba8Fast);
    assert_eq!(preview.rgba.len(), (W * H * 4) as usize);
    assert_eq!(
        preview.texture.as_ref().map(|t| format!("{:?}", t.format())),
        Some("Rgba8UnormSrgb".to_string())
    );
}
