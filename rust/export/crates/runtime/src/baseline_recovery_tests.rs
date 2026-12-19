//! Phase 0 baseline: a real timeline must become a real, inspectable media file.
//!
//! This is not a muxer-only test. It runs the canonical `run_export_job`
//! pipeline â€” preflight, provider map, audio mix, per-frame render, encode,
//! mux, ffprobe validation and atomic promotion â€” over a timeline that has
//! picture, sound and a caption. The assertion is on the FILE on disk, probed
//! independently with ffprobe, not on a returned `Ok`.
//!
//! The caption assertion is deliberately differential: the same timeline is
//! exported once with the caption and once without, and a decoded frame must
//! differ. A test that only checks "the export succeeded" would stay green
//! even if captions were silently dropped.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use ner_decoder::{FrameProvider, VideoProvider};
use ner_evaluation::{CancellationToken as EvalCancellation, EvaluationEngine, FrameContext};
use ner_renderer::{Backend, RenderPipeline};
use ner_protocol::export_config::ExportConfiguration;
use ner_protocol::messages::{
    AudioCodec, ColorRange, Container, ExportSettings, Quality, VideoCodec,
};
use ner_protocol::snapshot::{
    Effect, ExportClip, ExportSnapshot, ExportTrack, ExportTransition, TimeRange, Transform,
    SNAPSHOT_VERSION,
};
use ner_snapshot::ProjectState;
use tokio_util::sync::CancellationToken;

use crate::{run_export_job, EventSink, ExportError, PipelineInput, RecordingSink};

pub(crate) const W: u32 = 320;
pub(crate) const H: u32 = 180;
const FPS: u32 = 30;
const FRAMES: u32 = 30;

pub(crate) fn ffmpeg() -> PathBuf {
    ner_decoder::find_ffmpeg()
        .expect("ffmpeg is required for the baseline export gate")
        .into()
}

fn ffprobe() -> PathBuf {
    ner_decoder::find_ffprobe()
        .expect("ffprobe is required to verify the export gate")
        .into()
}

fn run(_dir: &Path, args: &[&str]) {
    let status = Command::new(ffmpeg())
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("spawn ffmpeg fixture generator");
    assert!(status.success(), "ffmpeg fixture generation failed: {args:?}");
}

pub(crate) fn fixtures(dir: &Path) -> (PathBuf, PathBuf) {
    let video = dir.join("baseline-video.mp4");
    let audio = dir.join("baseline-audio.wav");
    run(
        dir,
        &[
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x180:rate=30",
            "-t",
            "2",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            &video.to_string_lossy(),
        ],
    );
    run(
        dir,
        &[
            "-y",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000",
            "-t",
            "2",
            "-c:a",
            "pcm_s16le",
            &audio.to_string_lossy(),
        ],
    );
    (video, audio)
}

fn identity() -> Transform {
    Transform {
        x: 0.0,
        y: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        rotate: 0.0,
        opacity: 1.0,
        flip_x: false,
        flip_y: false,
        anchor_x: 0.5,
        anchor_y: 0.5,
    }
}

fn clip(id: &str, kind: &str, track: &str, details: HashMap<String, serde_json::Value>) -> ExportClip {
    ExportClip {
        id: id.into(),
        name: id.into(),
        clip_type: kind.into(),
        track_id: track.into(),
        display: TimeRange { from: 0.0, to: 1000.0 },
        trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: identity(),
        details,
        applied_effects: vec![],
        keyframe_ids: vec![],
        source_fps: None,
        source_duration: None,
        is_merged: Some(false),
        merged_clip_data: None,
    }
}

pub(crate) fn src_clip(id: &str, kind: &str, track: &str, src: &Path) -> ExportClip {
    let mut details = HashMap::new();
    details.insert(
        "src".into(),
        serde_json::Value::String(src.to_string_lossy().into_owned()),
    );
    clip(id, kind, track, details)
}

fn caption_clip(with_caption: bool) -> ExportClip {
    let mut details = HashMap::new();
    if with_caption {
        details.insert(
            "text".into(),
            serde_json::Value::String("CAPTION".into()),
        );
        details.insert(
            "fontFamily".into(),
            serde_json::Value::String("Arial".into()),
        );
        details.insert("fontSize".into(), serde_json::json!(72));
        details.insert("color".into(), serde_json::Value::String("#FFFFFF".into()));
    }
    clip("caption", "text", "v1", details)
}

fn tracks() -> Vec<ExportTrack> {
    vec![ExportTrack {
        id: "v1".into(),
        track_type: "video".into(),
        group: String::new(),
        name: "V1".into(),
        order: 0,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: vec!["video".into(), "caption".into(), "audio".into()],
        format: None,
        solo: false,
        effects: vec![],
    }]
}

pub(crate) fn snapshot(clips: Vec<ExportClip>) -> ExportSnapshot {
    ExportSnapshot {
        version: SNAPSHOT_VERSION,
        evaluator_version: 2,
        scene_revision: 1,
        id: "phase0-baseline".into(),
        name: "phase0-baseline".into(),
        fps: f64::from(FPS),
        width: W,
        height: H,
        duration_ms: 1000.0,
        start_frame: 0,
        end_frame: FRAMES,
        total_frames: FRAMES,
        background: Default::default(),
        tracks: tracks(),
        clips,
        transitions: vec![],
        keyframes_by_clip: Default::default(),
        fonts: vec![],
        global_grading: Default::default(),
        master_volume: 1.0,
        pixel_aspect: None,
    }
}

pub(crate) fn probe(path: &Path) -> String {
    let out = Command::new(ffprobe())
        .args([
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .expect("run ffprobe");
    assert!(out.status.success(), "ffprobe failed on {}", path.display());
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn frame_at(path: &Path, time_ms: f64) -> Vec<u8> {
    let provider = ner_decoder::VideoProvider::open_blocking(path)
        .expect("reopen the exported file for a pixel check");
    provider
        .get_frame(time_ms)
        .expect("decode a frame from the exported file")
        .data
}

async fn export(dir: &Path, clips: Vec<ExportClip>, name: &str) -> PathBuf {
    export_snapshot(dir, snapshot(clips), name).await
}

pub(crate) async fn export_snapshot(dir: &Path, snap: ExportSnapshot, name: &str) -> PathBuf {
    export_with_config(dir, snap, name, None).await
}

pub(crate) async fn export_with_config(
    dir: &Path,
    snap: ExportSnapshot,
    name: &str,
    config: Option<ner_protocol::export_config::ExportConfiguration>,
) -> PathBuf {
    let state = ProjectState::from_snapshot(snap.clone()).expect("snapshot is convertible");
    let out = dir.join(name);
    let _ = std::fs::remove_file(&out);
    let input = PipelineInput {
        job_id: name.to_string(),
        snapshot: snap,
        state,
        settings: ExportSettings {
            width: W,
            height: H,
            fps: FPS,
            fps_num: 0,
            fps_den: 0,
            codec: VideoCodec::H264,
            container: Container::Mp4,
            quality: Quality::High,
            color_range: ColorRange::Full,
            audio: AudioCodec::Aac,
            rendering_profile: Default::default(),
        },
        config,
        assets_dir: dir.to_path_buf(),
        output_path: out.clone(),
        diagnostic: false,
        matte_provider: None,
    };
    let sink: Arc<dyn EventSink> = Arc::new(RecordingSink::default());
    let started = std::time::Instant::now();
    let summary = run_export_job(input, sink.as_ref(), &CancellationToken::new())
        .await
        .expect("the baseline timeline must export, not fail or hang");
    eprintln!(
        "[PHASE0] {name}: {} frames in {:?} -> {} bytes",
        summary.frame_count,
        started.elapsed(),
        std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0)
    );
    out
}

/// A real timeline with video, audio and a caption must produce a file whose
/// streams are independently verified, and the caption must reach the pixels.
#[tokio::test]
async fn phase0_real_timeline_exports_a_valid_file_and_the_caption_reaches_pixels() {
    let dir = std::env::temp_dir().join("octavius-phase0-baseline");
    std::fs::create_dir_all(&dir).expect("create baseline work dir");
    let (video, audio) = fixtures(&dir);

    let with = export(
        &dir,
        vec![
            src_clip("video", "video", "v1", &video),
            src_clip("audio", "audio", "v1", &audio),
            caption_clip(true),
        ],
        "with-caption.mp4",
    )
    .await;
    let without = export(
        &dir,
        vec![
            src_clip("video", "video", "v1", &video),
            src_clip("audio", "audio", "v1", &audio),
            caption_clip(false),
        ],
        "without-caption.mp4",
    )
    .await;

    let json = probe(&with);
    assert!(json.contains("\"codec_name\": \"h264\"") || json.contains("\"codec_name\":\"h264\""), "video codec must be h264: {json}");
    assert!(json.contains("\"codec_name\": \"aac\"") || json.contains("\"codec_name\":\"aac\""), "audio codec must be aac: {json}");
    assert!(json.contains("\"width\": 320") || json.contains("\"width\":320"), "width must follow config: {json}");
    assert!(json.contains("\"height\": 180") || json.contains("\"height\":180"), "height must follow config: {json}");

    let a = frame_at(&with, 500.0);
    let b = frame_at(&without, 500.0);
    assert_eq!(a.len(), b.len(), "both exports must decode the same frame size");
    let changed = a
        .iter()
        .zip(b.iter())
        .filter(|(x, y)| x.abs_diff(**y) > 24)
        .count();
    assert!(
        changed > 200,
        "the caption must change visible pixels; changed={changed}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// The canonical config, not the legacy flat settings, must decide what is
/// encoded. Two exports of the SAME timeline with different configs must
/// produce files with different codecs and containers.
#[tokio::test]
async fn phase5_canonical_config_reaches_the_encoded_file() {
    let dir = std::env::temp_dir().join("octavius-phase5-config");
    std::fs::create_dir_all(&dir).expect("create config work dir");
    let (video, audio) = fixtures(&dir);
    let clips = vec![
        src_clip("video", "video", "v1", &video),
        src_clip("audio", "audio", "v1", &audio),
    ];

    let mut mp4 = ExportConfiguration::from_settings(&ExportSettings::default(), W, H);
    mp4.validate().expect("default config is valid");
    mp4.output.filename = "delivery.mp4".into();
    let mp4_out = export_with_config(&dir, snapshot(clips.clone()), "config-mp4.mp4", Some(mp4)).await;

    let mut webm = ExportConfiguration::from_settings(&ExportSettings::default(), W, H);
    webm.container = Container::Webm;
    webm.video.codec = VideoCodec::Vp9;
    webm.audio.codec = AudioCodec::Opus;
    webm.audio.sample_rate = 48_000;
    webm.output.filename = "delivery.webm".into();
    webm.validate().expect("webm config is valid");
    let webm_out =
        export_with_config(&dir, snapshot(clips), "config-webm.webm", Some(webm)).await;

    let a = probe(&mp4_out);
    let b = probe(&webm_out);
    assert!(a.contains("\"codec_name\": \"h264\"") || a.contains("\"codec_name\":\"h264\""), "MP4 config must encode h264: {a}");
    assert!(a.contains("\"codec_name\": \"aac\"") || a.contains("\"codec_name\":\"aac\""), "MP4 config must encode aac: {a}");
    assert!(b.contains("\"codec_name\": \"vp9\"") || b.contains("\"codec_name\":\"vp9\""), "WebM config must encode vp9: {b}");
    assert!(b.contains("\"codec_name\": \"opus\"") || b.contains("\"codec_name\":\"opus\""), "WebM config must encode opus: {b}");
    assert!(
        std::fs::metadata(&mp4_out).map(|m| m.len()).unwrap_or(0) > 1000
            && std::fs::metadata(&webm_out).map(|m| m.len()).unwrap_or(0) > 1000,
        "both configured exports must produce real files"
    );

    let _ = std::fs::remove_dir_all(&dir);
}


fn channel_mean(rgba: &[u8], channel: usize) -> f64 {
    rgba.iter().skip(channel).step_by(4).map(|v| u32::from(*v)).sum::<u32>() as f64
        / rgba.len().div_ceil(4) as f64
}

/// A transition between two real picture clips must survive the whole export
/// and be visible in the decoded file â€” not just in an unrendered snapshot.
#[tokio::test]
async fn phase0_transition_between_two_clips_reaches_the_exported_file() {
    let dir = std::env::temp_dir().join("octavius-phase0-transition");
    std::fs::create_dir_all(&dir).expect("create transition work dir");
    let red = dir.join("red.mp4");
    let blue = dir.join("blue.mp4");
    for (path, color) in [(&red, "red"), (&blue, "blue")] {
        run(
            &dir,
            &[
                "-y",
                "-f",
                "lavfi",
                "-i",
                &format!("color=c={color}:s=320x180:r=30"),
                "-t",
                "2",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                &path.to_string_lossy(),
            ],
        );
    }

    let mut outgoing = src_clip("outgoing", "video", "v1", &red);
    outgoing.display = TimeRange { from: 0.0, to: 1000.0 };
    outgoing.trim = TimeRange { from: 0.0, to: 1000.0 };
    let mut incoming = src_clip("incoming", "video", "v1", &blue);
    incoming.display = TimeRange {
        from: 1000.0,
        to: 2000.0,
    };
    incoming.trim = TimeRange { from: 0.0, to: 1000.0 };

    let mut snap = snapshot(vec![outgoing, incoming]);
    snap.id = "phase0-transition".into();
    snap.name = "phase0-transition".into();
    snap.duration_ms = 2000.0;
    snap.end_frame = 60;
    snap.total_frames = 60;
    snap.transitions = vec![ExportTransition {
        id: "dissolve".into(),
        kind: "ocx-cross-dissolve".into(),
        family: String::new(),
        shader: String::new(),
        outgoing_clip_id: "outgoing".into(),
        incoming_clip_id: Some("incoming".into()),
        duration_ms: 500.0,
        alignment: "center".into(),
        easing: "linear".into(),
        params: std::collections::HashMap::new(),
        resolved_controls: std::collections::HashMap::new(),
        reverse: false,
        placement: Some("BETWEEN".into()),
    }];

    let out = export_snapshot(&dir, snap, "transition.mp4").await;

    // At the boundary a cross-dissolve contains BOTH colours. Outside it,
    // each clip is its own solid colour. This distinguishes a real blend from
    // a hard cut or a dropped transition.
    let mid = frame_at(&out, 1000.0);
    let start = frame_at(&out, 200.0);
    let end = frame_at(&out, 1800.0);
    assert!(channel_mean(&start, 2) < 40.0, "start must be red, not blended");
    assert!(channel_mean(&end, 0) < 40.0, "end must be blue, not blended");
    assert!(
        channel_mean(&mid, 0) > 40.0 && channel_mean(&mid, 2) > 40.0,
        "the boundary frame must contain both red and blue (a real dissolve)"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// Application-level colour smoke test: a real snapshot with a recognized
/// Input LUT and a Lumetri RGB curve goes through the canonical export job,
/// and the decoded first frame is compared against the live preview frame.
#[tokio::test]
async fn color_lut_and_curve_export_matches_preview_and_forces_cpu() {
    let dir = tempfile::tempdir().unwrap();
    let (video, _audio) = fixtures(dir.path());
    let mut clip = src_clip("video", "video", "v1", &video);
    clip.applied_effects.push(Effect {
        id: "color-fx".into(),
        kind: "ocx-color-grade".into(),
        params: serde_json::from_value(serde_json::json!({
            "basicCorrection": { "inputLut": "sony-slog" },
            "curves": { "rgbCurves": {
                "master": { "points": [ { "x": 64, "y": 40 }, { "x": 192, "y": 220 } ] }
            } }
        })).unwrap(),
        enabled: true,
    });
    let snap = snapshot(vec![clip]);

    // Normal export workflow (preflight → render → encode → mux → promote).
    let out = export_snapshot(dir.path(), snap.clone(), "color-lut-export.mp4").await;
    let bytes = std::fs::metadata(&out).unwrap().len();
    eprintln!("[COLOR-E2E] exported {} bytes -> {}", bytes, out.display());
    assert!(bytes > 1024, "export must produce a real file");

    // Decode frame 0 from the exported file.
    let png = dir.path().join("exported-frame-0.png");
    let status = Command::new(ffmpeg())
        .args(["-y", "-i", out.to_string_lossy().as_ref(), "-frames:v", "1", png.to_string_lossy().as_ref()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "decoding the exported frame failed");

    // Render the same frame through the live preview entry point.
    let project = ProjectState::from_snapshot(snap.clone()).unwrap();
    let eval = EvaluationEngine::new();
    let ctx = FrameContext {
        frame_index: 0,
        time_ms: 0.0,
        fps: snap.fps,
        width: W,
        height: H,
        cancellation: EvalCancellation::new(),
        measurer: None,
    };
    let evaluated = eval.evaluate(&project, &ctx);
    let mut pipeline = RenderPipeline::with_backend_blocking(W, H, Some(Backend::Gpu));
    // Preview needs the same decoded source the export pipeline uses;
    // otherwise it correctly renders only the transparent background.
    let source = VideoProvider::open_blocking(&video).unwrap();
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(video.to_string_lossy().into_owned(), Arc::new(source));
    let preview = pipeline.render_frame(&evaluated, &providers).unwrap().rgba;
    // The active Input LUT must force the CPU compositor even when GPU was requested.
    assert_eq!(pipeline.last_backend(), Backend::Cpu, "Input LUT must route preview to CPU");

    let exported = image::open(&png).unwrap().to_rgba8();
    assert_eq!(preview.len(), exported.len());
    let mut sum = 0.0f64;
    for i in 0..preview.len() / 4 {
        for c in 0..3 {
            let d = (preview[i * 4 + c] as i32 - exported.as_raw()[i * 4 + c] as i32).abs();
            sum += d as f64;
        }
    }
    let mean = sum / ((preview.len() / 4) as f64 * 3.0);
    let samples: Vec<(u8, u8)> = (0..6)
        .map(|i| {
            let p = i * 3559 + 17;
            (preview[p * 4], exported.as_raw()[p * 4])
        })
        .collect();
    eprintln!("[COLOR-E2E] mean preview-vs-export byte difference: {:.3} samples={:?}", mean, samples);
    assert!(mean < 20.0, "export diverged from preview: mean {mean}");
}

/// EO08 5b: decoded media through the real GPU renderer versus the encoded
/// export frame. Compression is measured, never hidden by an average alone.
#[tokio::test]
async fn gpu_preview_and_export_media_meet_psnr_gate() {
    let dir = tempfile::tempdir().unwrap();
    let (video, _) = fixtures(dir.path());
    let snap = snapshot(vec![src_clip("video", "video", "v1", &video)]);
    let out = export_snapshot(dir.path(), snap.clone(), "eo08-gpu-parity.mp4").await;

    let project = ProjectState::from_snapshot(snap.clone()).unwrap();
    let evaluated = EvaluationEngine::new().evaluate(&project, &FrameContext {
        frame_index: 0,
        time_ms: 0.0,
        fps: snap.fps,
        width: W,
        height: H,
        cancellation: EvalCancellation::new(),
        measurer: None,
    });
    let source = VideoProvider::open_blocking(&video).unwrap();
    let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::from([(
        video.to_string_lossy().into_owned(),
        Arc::new(source) as Arc<dyn FrameProvider>,
    )]);
    let mut preview_pipeline = RenderPipeline::with_backend_blocking(W, H, Some(Backend::Gpu));
    let preview = preview_pipeline.render_frame(&evaluated, &providers).unwrap();
    assert_eq!(preview_pipeline.last_backend(), Backend::Gpu, "real GPU execution required");
    let mut export_renderer = RenderPipeline::with_backend_blocking(W, H, None);
    let raw_export = export_renderer.render_frame(&evaluated, &providers).unwrap();
    assert_eq!(export_renderer.last_backend(), Backend::Gpu);
    assert_eq!(preview.rgba, raw_export.rgba, "preview and export renderers differ before encoding");

    let png = dir.path().join("eo08-exported-frame-0.png");
    let status = Command::new(ffmpeg())
        .args(["-y", "-i", out.to_string_lossy().as_ref(), "-frames:v", "1", png.to_string_lossy().as_ref()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status().unwrap();
    assert!(status.success());
    let exported = image::open(&png).unwrap().to_rgba8();
    assert_eq!(preview.rgba.len(), exported.len());
    let mut squared = 0.0f64;
    let mut absolute = 0u64;
    let mut maximum = 0u8;
    let mut above_one = 0usize;
    let mut pixels_above_one = 0usize;
    let mut count = 0usize;
    for (a, b) in preview.rgba.chunks_exact(4).zip(exported.as_raw().chunks_exact(4)) {
        let mut pixel_above_one = false;
        for c in 0..3 {
            let diff = a[c].abs_diff(b[c]);
            squared += f64::from(diff) * f64::from(diff);
            absolute += u64::from(diff);
            maximum = maximum.max(diff);
            above_one += usize::from(diff > 1);
            pixel_above_one |= diff > 1;
            count += 1;
        }
        pixels_above_one += usize::from(pixel_above_one);
    }
    let mse = squared / count as f64;
    let psnr = if mse == 0.0 { f64::INFINITY } else { 10.0 * (255.0 * 255.0 / mse).log10() };
    eprintln!("[EO08_5B_PARITY] psnr={psnr:.3}dB max={maximum} mean={:.3} channels_gt_1={above_one}/{count} pixels_gt_1={pixels_above_one}/{}", absolute as f64 / count as f64, count / 3);
    assert!(psnr >= 40.0, "BQ-06 preview/export PSNR {psnr:.3} dB < 40 dB");
}

/// Native Creative Look integration: the semantic look must change pixels in
/// BOTH the live preview renderer and the normal export job, and the decoded
/// exported frame must match the preview. No CSS filter participates in either
/// path (see audit 11's consumer trace).
#[tokio::test]
async fn creative_look_export_matches_preview_and_changes_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let (video, _audio) = fixtures(dir.path());

    let look_clip = |look: &str, intensity: f32, enabled: bool| {
        let mut clip = src_clip("video", "video", "v1", &video);
        clip.applied_effects.push(Effect {
            id: "look-fx".into(),
            kind: "ocx-color-grade".into(),
            params: serde_json::from_value(serde_json::json!({
                "curves": { "rgbCurves": {
                    "master": { "points": [ { "x": 64, "y": 40 }, { "x": 192, "y": 220 } ] }
                } },
                "creative": { "look": look, "intensity": intensity, "enabled": enabled }
            })).unwrap(),
            enabled: true,
        });
        snapshot(vec![clip])
    };

    // Disabled look must be byte-identical to "none"; an active look must not be.
    let source = VideoProvider::open_blocking(&video).unwrap();
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    providers.insert(video.to_string_lossy().into_owned(), Arc::new(source));
    let render = |snap: &ner_protocol::snapshot::ExportSnapshot| {
        let project = ProjectState::from_snapshot(snap.clone()).unwrap();
        let eval = EvaluationEngine::new();
        let ctx = FrameContext {
            frame_index: 0, time_ms: 0.0, fps: snap.fps, width: W, height: H,
            cancellation: EvalCancellation::new(), measurer: None,
        };
        let evaluated = eval.evaluate(&project, &ctx);
        let mut pipeline = RenderPipeline::with_backend_blocking(W, H, Some(Backend::Gpu));
        let rgba = pipeline.render_frame(&evaluated, &providers).unwrap().rgba;
        (rgba, pipeline.last_backend())
    };
    let (disabled, _) = render(&look_clip("cinematic", 100.0, false));
    let (none, _) = render(&look_clip("none", 100.0, true));
    let (enabled, _) = render(&look_clip("cinematic", 100.0, true));
    assert_eq!(disabled, none, "disabled Creative Look must be identity");
    assert_ne!(enabled, none, "active Creative Look must change preview pixels");

    // Normal export workflow with the active look.
    let snap = look_clip("cinematic", 100.0, true);
    let out = export_snapshot(dir.path(), snap, "creative-look-export.mp4").await;
    let bytes = std::fs::metadata(&out).unwrap().len();
    assert!(bytes > 1024, "export must produce a real file");
    let png = dir.path().join("look-frame-0.png");
    let status = Command::new(ffmpeg())
        .args(["-y", "-i", out.to_string_lossy().as_ref(), "-frames:v", "1", png.to_string_lossy().as_ref()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "decoding the exported frame failed");
    let exported = image::open(&png).unwrap().to_rgba8();
    assert_eq!(enabled.len(), exported.len());
    let mut sum = 0.0f64;
    for i in 0..enabled.len() / 4 {
        for c in 0..3 {
            let d = (enabled[i * 4 + c] as i32 - exported.as_raw()[i * 4 + c] as i32).abs();
            sum += d as f64;
        }
    }
    let mean = sum / ((enabled.len() / 4) as f64 * 3.0);
    eprintln!("[LOOK-E2E] exported {bytes} bytes; mean preview-vs-export difference {mean:.3}");
    assert!(mean < 20.0, "creative look export diverged from preview: mean {mean}");

    // A second, mid-intensity look proves the 0..100 value itself survives
    // the project-to-export path, not just the look identity.
    let snap25 = look_clip("vintage", 25.0, true);
    let (preview25, _) = render(&snap25);
    let out25 = export_snapshot(dir.path(), snap25, "creative-look-25-export.mp4").await;
    let png25 = dir.path().join("look25-frame-0.png");
    let status = Command::new(ffmpeg())
        .args(["-y", "-i", out25.to_string_lossy().as_ref(), "-frames:v", "1", png25.to_string_lossy().as_ref()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "decoding the mid-intensity exported frame failed");
    let exported25 = image::open(&png25).unwrap().to_rgba8();
    assert_eq!(preview25.len(), exported25.len());
    let mut sum25 = 0.0f64;
    for i in 0..preview25.len() / 4 {
        for c in 0..3 {
            let d = (preview25[i * 4 + c] as i32 - exported25.as_raw()[i * 4 + c] as i32).abs();
            sum25 += d as f64;
        }
    }
    let mean25 = sum25 / ((preview25.len() / 4) as f64 * 3.0);
    eprintln!("[LOOK-E2E] vintage@25 mean preview-vs-export difference {mean25:.3}");
    assert!(mean25 < 20.0, "mid-intensity look export diverged: mean {mean25}");
}
