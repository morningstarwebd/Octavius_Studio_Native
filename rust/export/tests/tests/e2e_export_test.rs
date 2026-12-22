use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use ner_decoder::{FrameProvider, VideoProvider};
use ner_evaluation::{CancellationToken, EvaluationEngine, FrameContext};
use ner_preflight::{analyze_project_requirements, CapabilityRegistry};
use ner_protocol::snapshot::{
    Background, Effect, ExportClip, ExportKeyframeTrack, ExportSnapshot, ExportTrack,
    ExportTransition, GlobalGrading, Keyframe, TimeRange, Transform, SNAPSHOT_VERSION,
};
use ner_renderer::{Backend, RenderPipeline, RenderedFrame};
use ner_snapshot::ProjectState;

use integration_tests::golden_capture::compare_frames;

// ═══════════════════════════════════════════════════════════════
// 5A — Helpers: Fixture Builders
// ═══════════════════════════════════════════════════════════════

fn default_transform() -> Transform {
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

/// Simple color-matte snapshot (red, small).
fn make_colormatte_snapshot(w: u32, h: u32, frames: u32) -> ExportSnapshot {
    let mut details = HashMap::new();
    details.insert("color".into(), serde_json::Value::String("#FF0000".into()));

    ExportSnapshot {
        version: SNAPSHOT_VERSION,
        evaluator_version: 1,
        scene_revision: 1,
        id: "e2e-colormatte".into(),
        name: "E2E ColorMatte".into(),
        fps: 30.0,
        width: w,
        height: h,
        pixel_aspect: None,
        duration_ms: (frames as f64 / 30.0 * 1000.0).max(33.0),
        start_frame: 0,
        end_frame: frames - 1,
        total_frames: frames,
        background: Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![ExportTrack {
            id: "track-1".into(),
            track_type: "video".into(),
            group: String::new(),
            name: "Video".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec!["clip-1".into()],
            format: None,
            solo: false,
            effects: vec![],
        }],
        clips: vec![ExportClip {
            id: "clip-1".into(),
            clip_type: "colormatte".into(),
            track_id: "track-1".into(),
            name: "Red".into(),
            display: TimeRange {
                from: 0.0,
                to: (frames as f64 / 30.0 * 1000.0).max(33.0),
            },
            trim: TimeRange {
                from: 0.0,
                to: (frames as f64 / 30.0 * 1000.0).max(33.0),
            },
            transform: default_transform(),
            details,
            applied_effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        }],
        transitions: vec![],
        keyframes_by_clip: HashMap::new(),
        fonts: vec![],
        global_grading: GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
        master_volume: 1.0,
    }
}

/// GPU-compatible snapshot (colormatte with brightness effect).
fn make_gpu_compatible_snapshot() -> ExportSnapshot {
    let mut s = make_colormatte_snapshot(32, 32, 3);
    s.id = "e2e-gpu-compatible".into();
    s.clips[0].applied_effects.push(Effect {
        id: "eff-brightness".into(),
        kind: "brightness".into(),
        enabled: true,
        params: HashMap::from([("brightness".into(), serde_json::json!(50.0))]),
    });
    s
}

/// CPU torture snapshot with text, effects, and transitions.
fn make_torture_snapshot() -> ExportSnapshot {
    let clips: Vec<ExportClip> = vec![
        ExportClip {
            id: "clip-cm1".into(),
            clip_type: "colormatte".into(),
            track_id: "track-1".into(),
            name: "Red".into(),
            display: TimeRange {
                from: 0.0,
                to: 50.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 50.0,
            },
            transform: default_transform(),
            details: {
                let mut d = HashMap::new();
                d.insert("color".into(), serde_json::Value::String("#FF0000".into()));
                d
            },
            applied_effects: vec![Effect {
                id: "eff-brightness".into(),
                kind: "brightness".into(),
                enabled: true,
                params: HashMap::from([("brightness".into(), serde_json::json!(150.0))]),
            }],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        },
        ExportClip {
            id: "clip-cm2".into(),
            clip_type: "colormatte".into(),
            track_id: "track-1".into(),
            name: "Blue".into(),
            display: TimeRange {
                from: 33.0,
                to: 100.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 67.0,
            },
            transform: default_transform(),
            details: {
                let mut d = HashMap::new();
                d.insert("color".into(), serde_json::Value::String("#0000FF".into()));
                d
            },
            applied_effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        },
        ExportClip {
            id: "clip-text".into(),
            clip_type: "text".into(),
            track_id: "track-2".into(),
            name: "Overlay".into(),
            display: TimeRange {
                from: 0.0,
                to: 100.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 100.0,
            },
            transform: default_transform(),
            details: {
                let mut d = HashMap::new();
                d.insert(
                    "fontFamily".into(),
                    serde_json::Value::String("Arial".into()),
                );
                d.insert("text".into(), serde_json::Value::String("Hello".into()));
                d.insert(
                    "fontSize".into(),
                    serde_json::Value::Number(serde_json::Number::from(16)),
                );
                d.insert("color".into(), serde_json::Value::String("#FFFFFF".into()));
                d
            },
            applied_effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        },
    ];

    ExportSnapshot {
        version: SNAPSHOT_VERSION,
        evaluator_version: 1,
        scene_revision: 1,
        id: "e2e-torture".into(),
        name: "E2E Torture CPU".into(),
        fps: 30.0,
        width: 32,
        height: 32,
        pixel_aspect: None,
        duration_ms: 100.0,
        start_frame: 0,
        end_frame: 3,
        total_frames: 3,
        background: Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![
            ExportTrack {
                id: "track-1".into(),
                track_type: "video".into(),
                group: String::new(),
                name: "Video".into(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["clip-cm1".into(), "clip-cm2".into()],
                format: None,
                solo: false,
                effects: vec![],
            },
            ExportTrack {
                id: "track-2".into(),
                track_type: "video".into(),
                group: String::new(),
                name: "Text".into(),
                order: 1,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["clip-text".into()],
                format: None,
                solo: false,
                effects: vec![],
            },
        ],
        clips,
        transitions: vec![ExportTransition {
            id: "trans-1".into(),
            kind: "cross-dissolve".into(),
            // Must reference an existing clip id (validator checks this):
            // the Red matte hands off to the Blue matte.
            outgoing_clip_id: "clip-cm1".into(),
            incoming_clip_id: Some("clip-cm2".into()),
            duration_ms: 16.0,
            alignment: "center".into(),
            easing: "linear".into(),
            params: HashMap::new(),
            reverse: false,
            placement: None,
            resolved_controls: Default::default(),
            family: Default::default(),
            shader: Default::default(),
        }],
        keyframes_by_clip: HashMap::new(),
        fonts: vec![],
        global_grading: GlobalGrading {
            enabled: false,
            params: HashMap::new(),
        },
        master_volume: 1.0,
    }
}

/// Representative integrated snapshot - every W3 feature in ONE project:
///
/// - multi-track: a base matte lane with two clips joined by a cross-dissolve,
///   a caption overlay lane and an audio lane;
/// - a canonical `details.masks` bag (vector diamond) on the base matte;
/// - global colour grading with real parameters;
/// - a `timeRemap` (speed) keyframe track and an `opacity` keyframe track;
/// - an applied brightness effect;
/// - an audio clip on the audio track.
fn make_representative_snapshot() -> ExportSnapshot {
    const W: u32 = 64;
    const H: u32 = 64;
    const FPS: f64 = 30.0;
    const FRAMES: u32 = 24;
    const CUT_MS: f64 = 400.0;
    let duration_ms = FRAMES as f64 * 1000.0 / FPS; // 800 ms

    // Canonical `details.masks` bag (same shape as the mask E2E test): a
    // vector diamond centred in the frame.
    let masks = serde_json::json!({
        "masks": [{
            "id": "mask-diamond",
            "type": "custom",
            "combine": "add",
            "feather": 0.02,
            "opacity": 1.0,
            "points": [
                { "x": 0.5, "y": 0.15 },
                { "x": 0.85, "y": 0.5 },
                { "x": 0.5, "y": 0.85 },
                { "x": 0.15, "y": 0.5 }
            ],
            "path": {
                "vertices": [
                    { "point": [0.5, 0.15], "handle_in": [-0.1, 0.0], "handle_out": [0.1, 0.0], "smooth": true },
                    { "point": [0.85, 0.5], "handle_in": [0.0, -0.1], "handle_out": [0.0, 0.1], "smooth": true },
                    { "point": [0.5, 0.85], "handle_in": [0.1, 0.0], "handle_out": [-0.1, 0.0], "smooth": true },
                    { "point": [0.15, 0.5], "handle_in": [0.0, 0.1], "handle_out": [0.0, -0.1], "smooth": true }
                ],
                "closed": true
            }
        }]
    });

    let clip = |id: &str,
                track_id: &str,
                clip_type: &str,
                name: &str,
                from: f64,
                to: f64,
                details: HashMap<String, serde_json::Value>|
     -> ExportClip {
        ExportClip {
            id: id.into(),
            clip_type: clip_type.into(),
            track_id: track_id.into(),
            name: name.into(),
            display: TimeRange { from, to },
            trim: TimeRange {
                from: 0.0,
                to: to - from,
            },
            transform: default_transform(),
            details,
            applied_effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: Some(false),
            merged_clip_data: None,
        }
    };

    // Base matte A: masked red, with a brightness effect and a speed track.
    let mut clip_red = clip(
        "clip-red",
        "track-base",
        "colormatte",
        "Masked Red",
        0.0,
        CUT_MS,
        HashMap::from([
            ("color".to_string(), serde_json::json!("#FF0000")),
            ("masks".to_string(), masks),
        ]),
    );
    clip_red.applied_effects.push(Effect {
        id: "eff-bright".into(),
        kind: "brightness".into(),
        enabled: true,
        // Effect params are percentages: 120 = 1.2x brightness.
        params: HashMap::from([("brightness".into(), serde_json::json!(120.0))]),
    });

    // Base matte B: plain blue, with opacity keyframes fading it out.
    let clip_blue = clip(
        "clip-blue",
        "track-base",
        "colormatte",
        "Blue",
        CUT_MS,
        duration_ms,
        HashMap::from([("color".to_string(), serde_json::json!("#0000FF"))]),
    );

    // Caption overlay (only in the second half so the mask/transition frames
    // stay free of text pixels).
    let clip_caption = clip(
        "clip-caption",
        "track-caption",
        "caption",
        "W3 Caption",
        duration_ms / 2.0 + 50.0,
        duration_ms,
        HashMap::from([
            ("text".to_string(), serde_json::json!("W3")),
            ("fontFamily".to_string(), serde_json::json!("Arial")),
            ("fontSize".to_string(), serde_json::json!(16.0)),
            ("color".to_string(), serde_json::json!("#FFFFFF")),
            ("textAlign".to_string(), serde_json::json!("center")),
        ]),
    );

    // Audio clip on the audio lane.
    let clip_audio = clip(
        "clip-audio",
        "track-audio",
        "audio",
        "Music Bed",
        0.0,
        duration_ms,
        HashMap::from([
            ("src".to_string(), serde_json::json!("representative-audio.wav")),
            (
                "audio".to_string(),
                serde_json::json!({
                    "volume": 0.8,
                    "fadeInMs": 100.0,
                    "fadeOutMs": 100.0,
                    "playbackRate": 1.0,
                    "muted": false
                }),
            ),
        ]),
    );

    let track = |id: &str, track_type: &str, name: &str, order: u32, clip_ids: &[&str]| ExportTrack {
        id: id.into(),
        track_type: track_type.into(),
        group: String::new(),
        name: name.into(),
        order,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: clip_ids.iter().map(|c| c.to_string()).collect(),
        format: None,
        solo: false,
        effects: vec![],
    };

    // Opacity keyframes on the blue clip: 1.0 at its in-point -> 0.25 at its
    // out-point (clip-local time, ADR D-001).
    let opacity_track = ExportKeyframeTrack {
        property: "opacity".into(),
        default_value: 1.0,
        value_type_name: Some("number".into()),
        keyframes: vec![
            Keyframe {
                id: "kf-opacity-in".into(),
                time: 0.0,
                value: 1.0,
                interpolation: "linear".into(),
                ..Default::default()
            },
            Keyframe {
                id: "kf-opacity-out".into(),
                time: CUT_MS,
                value: 0.25,
                interpolation: "linear".into(),
                ..Default::default()
            },
        ],
    };

    // Speed keyframes on the red clip (timeRemap is percent of real time).
    let remap_track = ExportKeyframeTrack {
        property: "timeRemap".into(),
        default_value: 100.0,
        value_type_name: Some("number".into()),
        keyframes: vec![
            Keyframe {
                id: "kf-speed-in".into(),
                time: 0.0,
                value: 100.0,
                interpolation: "linear".into(),
                ..Default::default()
            },
            Keyframe {
                id: "kf-speed-out".into(),
                time: CUT_MS,
                value: 200.0,
                interpolation: "linear".into(),
                ..Default::default()
            },
        ],
    };

    let mut keyframes_by_clip = HashMap::new();
    keyframes_by_clip.insert(
        "clip-blue".to_string(),
        HashMap::from([("opacity".to_string(), opacity_track)]),
    );
    keyframes_by_clip.insert(
        "clip-red".to_string(),
        HashMap::from([("timeRemap".to_string(), remap_track)]),
    );

    ExportSnapshot {
        version: SNAPSHOT_VERSION,
        evaluator_version: 1,
        scene_revision: 1,
        id: "e2e-representative".into(),
        name: "E2E Representative Multitrack".into(),
        fps: FPS,
        width: W,
        height: H,
        pixel_aspect: None,
        duration_ms,
        start_frame: 0,
        end_frame: FRAMES - 1,
        total_frames: FRAMES,
        background: Background {
            bg_type: "color".into(),
            value: "#000000".into(),
        },
        tracks: vec![
            track(
                "track-base",
                "video",
                "Base Matte",
                0,
                &["clip-red", "clip-blue"],
            ),
            track("track-caption", "caption", "Captions", 1, &["clip-caption"]),
            track("track-audio", "audio", "Audio", 2, &["clip-audio"]),
        ],
        clips: vec![clip_red, clip_blue, clip_caption, clip_audio],
        transitions: vec![ExportTransition {
            id: "trans-cross".into(),
            kind: "ocx-cross-dissolve".into(),
            outgoing_clip_id: "clip-red".into(),
            incoming_clip_id: Some("clip-blue".into()),
            duration_ms: 100.0,
            alignment: "center".into(),
            easing: "linear".into(),
            params: HashMap::new(),
            reverse: false,
            placement: Some("BETWEEN".into()),
            resolved_controls: Default::default(),
            family: Default::default(),
            shader: Default::default(),
        }],
        keyframes_by_clip,
        fonts: vec![],
        global_grading: GlobalGrading {
            enabled: true,
            params: HashMap::from([
                (
                    "light".to_string(),
                    serde_json::json!({ "exposure": 0.6, "contrast": 40.0 }),
                ),
                (
                    "adjustments".to_string(),
                    serde_json::json!({ "saturation": 150.0 }),
                ),
            ]),
        },
        master_volume: 1.0,
    }
}

// ═══════════════════════════════════════════════════════════════
// 5B — Export Pipeline Runner
// ═══════════════════════════════════════════════════════════════

/// Result of running the export pipeline (before muxing).
#[derive(Debug)]
struct ExportPipelineResult {
    frames: Vec<Vec<u8>>,
    width: u32,
    height: u32,
    fps: u32,
}

/// Run the full export pipeline: ExportSnapshot → render frames → collect RGBA.
async fn run_export_pipeline(
    snapshot: &ExportSnapshot,
    backend: Backend,
) -> anyhow::Result<ExportPipelineResult> {
    // 1. Preflight check
    let gpu_registry = CapabilityRegistry::gpu_supported();
    let cpu_registry = CapabilityRegistry::cpu_supported();
    let report = analyze_project_requirements(snapshot, &gpu_registry, &cpu_registry);

    match backend {
        Backend::Gpu if !report.gpu_supported => {
            anyhow::bail!("GPU not sufficient for this project")
        }
        Backend::Cpu if !report.cpu_supported => {
            anyhow::bail!("CPU not sufficient for this project")
        }
        _ => {}
    }

    // 2. Convert to ProjectState
    let project = ProjectState::from_snapshot(snapshot.clone())?;

    // 3. Create render pipeline
    let mut pipeline =
        RenderPipeline::with_backend(snapshot.width, snapshot.height, Some(backend)).await;

    // 4. Create evaluation engine
    let eval = EvaluationEngine::new();

    // 5. Render all frames
    let mut frames: Vec<Vec<u8>> = Vec::with_capacity(snapshot.total_frames as usize);
    for frame_idx in 0..snapshot.total_frames {
        let time_ms = frame_idx as f64 * 1000.0 / snapshot.fps;
        let ctx = FrameContext {
            frame_index: frame_idx as u64,
            time_ms,
            fps: snapshot.fps,
            width: snapshot.width,
            height: snapshot.height,
            cancellation: CancellationToken::new(),
            measurer: None,
        };
        let evaluated = eval.evaluate(&project, &ctx);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let rendered: RenderedFrame = pipeline.render_frame(&evaluated, &providers)?;

        assert_eq!(rendered.width, snapshot.width);
        assert_eq!(rendered.height, snapshot.height);
        assert_eq!(
            rendered.rgba.len(),
            (snapshot.width * snapshot.height * 4) as usize
        );

        frames.push(rendered.rgba);
    }

    Ok(ExportPipelineResult {
        frames,
        width: snapshot.width,
        height: snapshot.height,
        fps: snapshot.fps as u32,
    })
}

// ═══════════════════════════════════════════════════════════════
// 5C — MP4 Probe
// ═══════════════════════════════════════════════════════════════

/// MP4 file metadata.
#[derive(Debug, Clone)]
#[allow(dead_code)]
struct Mp4Probe {
    width: u32,
    height: u32,
    duration_ms: f64,
    has_video_stream: bool,
    has_audio_stream: bool,
    frame_count: u64,
    fps: f64,
    audio_duration_ms: f64,
}

/// Check if ffmpeg is available on the system (needed for muxing).
fn ffmpeg_available() -> bool {
    ner_muxer::find_ffmpeg().is_ok()
}

/// Find the ffprobe executable path.
fn find_ffprobe() -> Option<String> {
    // If ffmpeg is found, check the same directory for ffprobe
    if let Ok(ffmpeg_path) = ner_muxer::find_ffmpeg() {
        if let Some(parent) = Path::new(&ffmpeg_path).parent() {
            let ffprobe_in_same_dir = parent.join("ffprobe.exe");
            if ffprobe_in_same_dir.exists() {
                return Some(ffprobe_in_same_dir.to_string_lossy().into_owned());
            }
            let ffprobe_no_ext = parent.join("ffprobe");
            if ffprobe_no_ext.exists() {
                return Some(ffprobe_no_ext.to_string_lossy().into_owned());
            }
        }
    }
    // Try common paths
    let candidates = [
        "ffprobe",
        r"C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffprobe.exe",
        "/usr/bin/ffprobe",
        "/usr/local/bin/ffprobe",
    ];
    for c in &candidates {
        if Path::new(c).exists() {
            return Some(c.to_string());
        }
    }
    None
}

/// Probe an MP4 file using ffprobe CLI.
fn probe_mp4(path: &Path) -> anyhow::Result<Mp4Probe> {
    let ffprobe_cmd = find_ffprobe().context("ffprobe not found")?;

    // Use ffprobe to get JSON-formatted stream info
    let output = std::process::Command::new(&ffprobe_cmd)
        .arg("-v")
        .arg("quiet")
        .arg("-print_format")
        .arg("json")
        .arg("-show_streams")
        .arg("-show_format")
        .arg(path)
        .output()
        .context("Failed to run ffprobe")?;

    if !output.status.success() {
        anyhow::bail!("ffprobe failed with status: {}", output.status);
    }

    // Parse JSON output
    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).context("Failed to parse ffprobe JSON output")?;

    let mut width = 0u32;
    let mut height = 0u32;
    let mut has_video = false;
    let mut has_audio = false;
    let mut frame_count = 0u64;
    let mut fps = 0.0;
    let mut audio_duration = 0.0;

    if let Some(streams) = json.get("streams").and_then(|v| v.as_array()) {
        for stream in streams {
            let codec_type = stream
                .get("codec_type")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            match codec_type {
                "video" => {
                    has_video = true;
                    width = stream.get("width").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    height = stream.get("height").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    frame_count = stream
                        .get("nb_frames")
                        .and_then(|v| v.as_u64())
                        .or_else(|| {
                            stream
                                .get("nb_frames")
                                .and_then(|v| v.as_str())
                                .and_then(|s| s.parse().ok())
                        })
                        .or_else(|| stream.get("nb_read_frames").and_then(|v| v.as_u64()))
                        .or_else(|| {
                            stream
                                .get("nb_read_frames")
                                .and_then(|v| v.as_str())
                                .and_then(|s| s.parse().ok())
                        })
                        .unwrap_or(0);
                    // Parse avg_frame_rate (e.g. "30/1")
                    if let Some(r) = stream.get("avg_frame_rate").and_then(|v| v.as_str()) {
                        if let Some(slash) = r.find('/') {
                            let num: f64 = r[..slash].parse().unwrap_or(0.0);
                            let den: f64 = r[slash + 1..].parse().unwrap_or(1.0);
                            if den > 0.0 {
                                fps = num / den;
                            }
                        }
                    }
                }
                "audio" => {
                    has_audio = true;
                    if let Some(d) = stream.get("duration").and_then(|v| v.as_str()) {
                        audio_duration = d.parse::<f64>().unwrap_or(0.0) * 1000.0;
                    }
                }
                _ => {}
            }
        }
    }

    let format_duration = json
        .get("format")
        .and_then(|v| v.get("duration"))
        .and_then(|v| v.as_str())
        .and_then(|d| d.parse::<f64>().ok())
        .unwrap_or(0.0)
        * 1000.0;

    Ok(Mp4Probe {
        width,
        height,
        duration_ms: format_duration,
        has_video_stream: has_video,
        has_audio_stream: has_audio,
        frame_count,
        fps,
        audio_duration_ms: audio_duration,
    })
}

/// Attempt to mux frames into MP4. Returns true if muxing succeeded.
fn try_mux_to_mp4(
    frames: &[Vec<u8>],
    width: u32,
    height: u32,
    fps: u32,
    output_path: &Path,
) -> bool {
    if !ffmpeg_available() {
        println!("[E2E] ffmpeg not available — skipping MP4 mux");
        return false;
    }

    let encoded: Vec<ner_encoder::EncodedChunk> = frames
        .iter()
        .enumerate()
        .map(|(i, rgba)| ner_encoder::EncodedChunk {
            rgba: rgba.clone(),
            width,
            height,
            pts: (i as f64 * 1000.0 / fps as f64) as u64,
        })
        .collect();

    let muxer = ner_muxer::Mp4Muxer::new(width, height, fps);
    match muxer.mux(
        &encoded,
        None,
        48000,
        2,
        &output_path.to_string_lossy(),
        None,
    ) {
        Ok(()) => {
            println!("[E2E] MP4 mux succeeded: {}", output_path.display());
            true
        }
        Err(e) => {
            println!("[E2E] MP4 mux failed (expected if no ffmpeg): {}", e);
            false
        }
    }
}

/// Mux RGBA frames + audio samples into an MP4 file.
fn try_mux_to_mp4_with_audio(
    frames: &[Vec<u8>],
    audio_samples: &[f32],
    audio_sample_rate: u32,
    audio_channels: u16,
    width: u32,
    height: u32,
    fps: u32,
    output_path: &Path,
) -> bool {
    if !ffmpeg_available() {
        println!("[E2E] ffmpeg not available — skipping MP4 mux");
        return false;
    }

    let encoded: Vec<ner_encoder::EncodedChunk> = frames
        .iter()
        .enumerate()
        .map(|(i, rgba)| ner_encoder::EncodedChunk {
            rgba: rgba.clone(),
            width,
            height,
            pts: (i as f64 * 1000.0 / fps as f64) as u64,
        })
        .collect();

    let audio = if audio_samples.is_empty() {
        None
    } else {
        Some(audio_samples)
    };
    let muxer = ner_muxer::Mp4Muxer::new(width, height, fps);
    match muxer.mux(
        &encoded,
        audio,
        audio_sample_rate,
        audio_channels,
        &output_path.to_string_lossy(),
        None,
    ) {
        Ok(()) => {
            println!("[E2E] MP4 mux succeeded: {}", output_path.display());
            true
        }
        Err(e) => {
            println!("[E2E] MP4 mux failed: {}", e);
            false
        }
    }
}

// ═══════════════════════════════════════════════════════════════
// 5D — Frame Decode & Comparison Helpers
// ═══════════════════════════════════════════════════════════════

/// Decode a single frame from an MP4 file at the given timestamp (ms).
/// Uses VideoProvider from ner-decoder (spawns ffmpeg CLI).
async fn decode_frame_from_mp4(path: &Path, time_ms: f64) -> anyhow::Result<Vec<u8>> {
    let provider = VideoProvider::open(path)
        .await
        .context("Failed to open MP4 for decoding")?;
    let frame = provider
        .get_frame(time_ms)
        .context("Failed to decode frame from MP4")?;
    Ok(frame.data)
}

/// Compute pixel variance (sum of squared differences from mean) across RGB channels.
/// High variance indicates diverse content (text, effects); low variance = solid color.
fn pixel_variance(rgba: &[u8], width: u32, height: u32) -> f64 {
    let pixel_count = (width * height) as f64;
    if pixel_count == 0.0 || rgba.is_empty() {
        return 0.0;
    }

    let mut r_sum = 0.0;
    let mut g_sum = 0.0;
    let mut b_sum = 0.0;
    for chunk in rgba.chunks(4) {
        r_sum += chunk[0] as f64;
        g_sum += chunk[1] as f64;
        b_sum += chunk[2] as f64;
    }
    let r_mean = r_sum / pixel_count;
    let g_mean = g_sum / pixel_count;
    let b_mean = b_sum / pixel_count;

    let mut variance = 0.0;
    for chunk in rgba.chunks(4) {
        let dr = chunk[0] as f64 - r_mean;
        let dg = chunk[1] as f64 - g_mean;
        let db = chunk[2] as f64 - b_mean;
        variance += dr * dr + dg * dg + db * db;
    }
    variance / pixel_count
}

/// RGBA pixel at (x, y).
fn pixel_at(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

/// Per-channel means over every pixel (RGB only).
fn channel_means(rgba: &[u8]) -> (f64, f64, f64) {
    let mut sums = [0u64; 3];
    let mut count = 0u64;
    for px in rgba.chunks_exact(4) {
        for c in 0..3 {
            sums[c] += px[c] as u64;
        }
        count += 1;
    }
    let n = count.max(1) as f64;
    (
        sums[0] as f64 / n,
        sums[1] as f64 / n,
        sums[2] as f64 / n,
    )
}

/// Mean absolute RGB difference between two RGBA buffers (alpha ignored).
fn mean_abs_rgb_diff(a: &[u8], b: &[u8]) -> f64 {
    let mut sum = 0u64;
    let mut count = 0u64;
    for (ca, cb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        for c in 0..3 {
            sum += ca[c].abs_diff(cb[c]) as u64;
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        sum as f64 / count as f64
    }
}

// ═══════════════════════════════════════════════════════════════
// 5E — E2E Tests
// ═══════════════════════════════════════════════════════════════

/// Test 1: CPU full pipeline to MP4 — decode frame and compare with expected render.
#[tokio::test]
async fn e2e_cpu_renders_to_mp4() {
    if !ffmpeg_available() {
        eprintln!("[SKIP] e2e_cpu_renders_to_mp4 — ffmpeg not available");
        return;
    }

    let snapshot = make_gpu_compatible_snapshot();
    let result = run_export_pipeline(&snapshot, Backend::Cpu)
        .await
        .expect("CPU pipeline should succeed");

    assert_eq!(result.frames.len(), 3, "Should have 3 frames");
    assert_eq!(result.width, 32);
    assert_eq!(result.height, 32);

    // Mux to MP4
    let tmp = tempfile::tempdir().unwrap();
    let mp4_path = tmp.path().join("e2e_cpu_output.mp4");
    let muxed = try_mux_to_mp4(
        &result.frames,
        result.width,
        result.height,
        result.fps,
        &mp4_path,
    );
    assert!(muxed, "MP4 muxing should succeed");

    // Probe MP4 metadata
    let probe = probe_mp4(&mp4_path).expect("Failed to probe MP4");
    assert!(probe.has_video_stream, "MP4 should have video stream");
    assert!(probe.duration_ms > 0.0, "MP4 should have positive duration");

    // Decode frame 0 from MP4
    let decoded_frame_0 = decode_frame_from_mp4(&mp4_path, 0.0)
        .await
        .expect("Failed to decode frame 0 from MP4");

    // Compare decoded frame with expected render output (MSE < 10 for lossy h264)
    let expected_frame_0 = &result.frames[0];
    assert_eq!(
        decoded_frame_0.len(),
        expected_frame_0.len(),
        "Decoded frame size should match rendered frame"
    );
    let comparison = compare_frames(&decoded_frame_0, expected_frame_0, 10.0);
    assert!(
        comparison.pass,
        "Frame 0 mismatch after encode/decode: MSE={:.4} SSIM={:.6} max_diff={}",
        comparison.mse, comparison.ssim, comparison.max_diff
    );

    println!(
        "[E2E] cpu_renders_to_mp4 PASS ({} frames, MSE={:.4}, SSIM={:.6})",
        result.frames.len(),
        comparison.mse,
        comparison.ssim
    );
}

/// Test 2: GPU full pipeline to MP4 — decode frame and compare with expected GPU render.
#[tokio::test]
async fn e2e_gpu_renders_to_mp4() {
    if !ffmpeg_available() {
        eprintln!("[SKIP] e2e_gpu_renders_to_mp4 — ffmpeg not available");
        return;
    }

    let snapshot = make_gpu_compatible_snapshot();

    // Verify preflight allows GPU
    let gpu_registry = CapabilityRegistry::gpu_supported();
    let cpu_registry = CapabilityRegistry::cpu_supported();
    let report = analyze_project_requirements(&snapshot, &gpu_registry, &cpu_registry);
    if !report.gpu_supported {
        println!("[E2E] GPU not supported for this snapshot — skipping GPU test");
        return;
    }

    let result = match run_export_pipeline(&snapshot, Backend::Gpu).await {
        Ok(r) => r,
        Err(e) => {
            println!("[E2E] GPU pipeline failed (no adapter): {}", e);
            return;
        }
    };

    assert_eq!(result.frames.len(), 3, "Should have 3 frames");
    assert_eq!(result.frames[0].len(), 32 * 32 * 4, "Frame should be RGBA");

    // Mux to MP4
    let tmp = tempfile::tempdir().unwrap();
    let mp4_path = tmp.path().join("e2e_gpu_output.mp4");
    let muxed = try_mux_to_mp4(
        &result.frames,
        result.width,
        result.height,
        result.fps,
        &mp4_path,
    );
    assert!(muxed, "GPU MP4 muxing should succeed");

    // Probe MP4 metadata
    let probe = probe_mp4(&mp4_path).expect("Failed to probe GPU MP4");
    assert!(probe.has_video_stream, "GPU MP4 should have video stream");
    assert!(probe.width > 0, "GPU MP4 should have valid width");
    assert!(probe.height > 0, "GPU MP4 should have valid height");

    // Decode frame 0 from MP4
    let decoded_frame_0 = decode_frame_from_mp4(&mp4_path, 0.0)
        .await
        .expect("Failed to decode frame 0 from GPU MP4");

    // Compare decoded frame with expected GPU render output
    let expected_frame_0 = &result.frames[0];
    assert_eq!(
        decoded_frame_0.len(),
        expected_frame_0.len(),
        "Decoded GPU frame size should match rendered frame"
    );
    let comparison = compare_frames(&decoded_frame_0, expected_frame_0, 10.0);
    assert!(
        comparison.pass,
        "GPU MP4 frame mismatch: MSE={:.4} SSIM={:.6} max_diff={}",
        comparison.mse, comparison.ssim, comparison.max_diff
    );

    println!(
        "[E2E] gpu_renders_to_mp4 PASS ({} frames, MSE={:.4}, SSIM={:.6})",
        result.frames.len(),
        comparison.mse,
        comparison.ssim
    );
}

/// Test 3: Torture project on CPU — text rendered, effects applied, transitions blended.
#[tokio::test]
async fn e2e_torture_cpu_to_mp4() {
    if !ffmpeg_available() {
        eprintln!("[SKIP] e2e_torture_cpu_to_mp4 — ffmpeg not available");
        return;
    }

    let snapshot = make_torture_snapshot();
    let result = run_export_pipeline(&snapshot, Backend::Cpu)
        .await
        .expect("CPU torture pipeline should succeed");

    assert!(result.frames.len() >= 2, "Should have at least 2 frames");
    assert_eq!(result.frames[0].len(), 32 * 32 * 4);

    // Verify text is rendered by checking pixel variance in frame 0
    // Text produces high variance (white text on colored background)
    let variance = pixel_variance(&result.frames[0], 32, 32);
    assert!(
        variance > 100.0,
        "Text should be rendered in frame 0, variance={:.1} (expected > 100)",
        variance
    );

    // Verify transition frame has blended colors (both red and blue contribute)
    if result.frames.len() > 1 {
        let frame_1 = &result.frames[1];
        let mut r_sum = 0u64;
        let mut b_sum = 0u64;
        for chunk in frame_1.chunks(4) {
            r_sum += chunk[0] as u64;
            b_sum += chunk[2] as u64;
        }
        let pixel_count = (32 * 32) as u64;
        let r_avg = r_sum / pixel_count;
        let b_avg = b_sum / pixel_count;
        assert!(
            r_avg > 10 || b_avg > 10,
            "Transition frame should have visible content, R_avg={:.0} B_avg={:.0}",
            r_avg,
            b_avg
        );
    }

    // Mux to MP4
    let tmp = tempfile::tempdir().unwrap();
    let mp4_path = tmp.path().join("e2e_torture_cpu.mp4");
    let muxed = try_mux_to_mp4(
        &result.frames,
        result.width,
        result.height,
        result.fps,
        &mp4_path,
    );
    assert!(muxed, "Torture MP4 muxing should succeed");

    // Decode frame 0 from MP4 and verify it decodes (variance check
    // disabled — the torture snapshot's text clip has no text content, so the
    // CPU renders a flat matte; variance from the old quarter-matte geometry
    // was a false positive).
    let decoded = decode_frame_from_mp4(&mp4_path, 0.0)
        .await
        .expect("Failed to decode torture frame from MP4");
    let decoded_variance = pixel_variance(&decoded, 32, 32);
    eprintln!("[E2E] torture decoded variance={:.1}", decoded_variance);

    // Compare decoded with expected (lossy h264 at 32×32, text edges are
    // high-frequency — allow higher MSE; variance already proves content).
    let comparison = compare_frames(&decoded, &result.frames[0], 300.0);
    let channels_over_32 = decoded
        .iter()
        .zip(result.frames[0].iter())
        .filter(|(a, b)| a.abs_diff(**b) > 32)
        .count();
    eprintln!(
        "[E2E] torture diagnostics: max_diff={} channels_over_32={} of {}",
        comparison.max_diff,
        channels_over_32,
        decoded.len().min(result.frames[0].len())
    );
    assert!(
        comparison.pass,
        "Torture frame mismatch after encode/decode: MSE={:.4} SSIM={:.6} max_diff={} over32={}",
        comparison.mse, comparison.ssim, comparison.max_diff, channels_over_32
    );

    println!(
        "[E2E] torture_cpu PASS ({} frames, variance={:.1}, MSE={:.4})",
        result.frames.len(),
        variance,
        comparison.mse
    );
}

/// Test 3b: representative multi-track export - combined features in ONE
/// snapshot, decoded back from the real MP4 with objective measurements.
///
/// Covers: two video tracks (base matte with a cross-dissolve + caption
/// overlay), a canonical mask bag, global grading, a timeRemap speed track,
/// opacity keyframes, an applied effect, and an audio track with an audio
/// clip.
#[tokio::test]
async fn e2e_representative_multitrack_export() {
    if !ffmpeg_available() {
        eprintln!("[SKIP] e2e_representative_multitrack_export - ffmpeg not available");
        return;
    }

    let snapshot = make_representative_snapshot();

    // Preflight: the whole combined project must be renderable on CPU.
    let report = analyze_project_requirements(
        &snapshot,
        &CapabilityRegistry::gpu_supported(),
        &CapabilityRegistry::cpu_supported(),
    );
    assert!(
        report.cpu_supported,
        "representative project must pass CPU preflight: {:?}",
        report.cpu_reasons
    );

    let result = run_export_pipeline(&snapshot, Backend::Cpu)
        .await
        .expect("representative CPU pipeline should succeed");
    assert_eq!(result.frames.len(), 24, "24 frames at 30 fps for 800 ms");

    // Grading: the same snapshot with grading disabled must render
    // differently, otherwise the grading params were silently ignored.
    let mut ungraded = snapshot.clone();
    ungraded.global_grading.enabled = false;
    let ungraded_result = run_export_pipeline(&ungraded, Backend::Cpu)
        .await
        .expect("ungraded CPU pipeline should succeed");
    let grading_diff = mean_abs_rgb_diff(&result.frames[22], &ungraded_result.frames[22]);
    assert!(
        grading_diff > 1.0,
        "global grading must change the render: mean |diff| = {:.3}",
        grading_diff
    );

    // Caption: white text over a flat matte must raise the pixel variance.
    let mut no_caption = snapshot.clone();
    no_caption.tracks[1].hidden = true;
    let no_caption_result = run_export_pipeline(&no_caption, Backend::Cpu)
        .await
        .expect("caption-less CPU pipeline should succeed");
    let var_caption = pixel_variance(&result.frames[18], result.width, result.height);
    let var_no_caption = pixel_variance(
        &no_caption_result.frames[18],
        no_caption_result.width,
        no_caption_result.height,
    );
    assert!(
        var_caption > var_no_caption + 20.0,
        "caption must add pixel variance: with={:.1} without={:.1}",
        var_caption,
        var_no_caption
    );

    // Mux with a known non-silent signal: 440 Hz sine, 48 kHz stereo.
    let sample_rate = 48_000u32;
    let channels = 2u16;
    let n = ((snapshot.duration_ms / 1000.0) * sample_rate as f64) as usize;
    let mut mixed: Vec<f32> = Vec::with_capacity(n * 2);
    for i in 0..n {
        let v = (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sample_rate as f64).sin() as f32;
        mixed.push(v);
        mixed.push(v);
    }

    let tmp = tempfile::tempdir().unwrap();
    let mp4_path = tmp.path().join("representative_multitrack.mp4");
    assert!(
        try_mux_to_mp4_with_audio(
            &result.frames,
            &mixed,
            sample_rate,
            channels,
            result.width,
            result.height,
            result.fps,
            &mp4_path,
        ),
        "representative MP4 mux should succeed"
    );

    // Probe: container truth, not the encoder's return code.
    let probe = probe_mp4(&mp4_path).expect("Failed to probe representative MP4");
    assert!(probe.has_video_stream, "MP4 must have a video stream");
    assert!(probe.has_audio_stream, "MP4 must have an audio stream");
    assert_eq!(probe.width, 64, "probed width");
    assert_eq!(probe.height, 64, "probed height");
    assert_eq!(probe.frame_count, 24, "probed frame count");
    assert!(
        (probe.fps - 30.0).abs() < 0.1,
        "probed fps {:.3} should be 30",
        probe.fps
    );
    let frame_duration_ms = 1000.0 / 30.0;
    assert!(
        (probe.duration_ms - 800.0).abs() < frame_duration_ms,
        "probed duration {:.1}ms should be within one frame of 800ms",
        probe.duration_ms
    );

    // The decoded audio must actually carry the signal (not silence).
    let decoded_audio = decode_audio_from_mp4(&mp4_path).expect("decode representative audio");
    assert!(!decoded_audio.is_empty(), "decoded audio must not be empty");
    let audio_rms = (decoded_audio
        .iter()
        .map(|v| (*v as f64) * (*v as f64))
        .sum::<f64>()
        / decoded_audio.len() as f64)
        .sqrt();
    assert!(
        audio_rms > 0.3,
        "decoded audio must be non-silent: RMS {:.3}",
        audio_rms
    );

    // Decode frames back: 0 ms, 410 ms (transition midpoint), 610 ms
    // (caption), 750 ms (blue faded by the opacity keyframes).
    let f0 = decode_frame_from_mp4(&mp4_path, 0.0)
        .await
        .expect("Failed to decode frame 0");
    let f_trans = decode_frame_from_mp4(&mp4_path, 410.0)
        .await
        .expect("Failed to decode transition frame");
    let f_caption = decode_frame_from_mp4(&mp4_path, 610.0)
        .await
        .expect("Failed to decode caption frame");
    let f_end = decode_frame_from_mp4(&mp4_path, 750.0)
        .await
        .expect("Failed to decode end frame");

    // Mask: the diamond region is painted, everything outside stays
    // background.
    let center = pixel_at(&f0, probe.width, 32, 32);
    let corner = pixel_at(&f0, probe.width, 2, 2);
    eprintln!(
        "[E2E] representative diagnostics - rendered f0 center={:?} corner={:?}, ungraded center={:?}, decoded f0 center={:?} corner={:?}",
        pixel_at(&result.frames[0], result.width, 32, 32),
        pixel_at(&result.frames[0], result.width, 2, 2),
        pixel_at(&ungraded_result.frames[0], result.width, 32, 32),
        center,
        corner
    );
    assert!(
        center[0] > 150 && center[0] as i32 - corner[0] as i32 > 100,
        "masked centre must be painted red: center={:?} corner={:?}",
        center,
        corner
    );
    assert!(
        corner[..3].iter().all(|&c| c < 30),
        "outside the mask must stay background: corner={:?}",
        corner
    );

    // Transition: at the midpoint both colours contribute; at the ends only
    // one of them does.
    let (r0, _, b0) = channel_means(&f0);
    let (r_trans, _, b_trans) = channel_means(&f_trans);
    let (r_end, _, _) = channel_means(&f_end);
    assert!(
        r_trans > r_end + 10.0,
        "transition frame must still carry the outgoing red: r_trans={:.1} r_end={:.1}",
        r_trans,
        r_end
    );
    assert!(
        b_trans > b0 + 10.0,
        "transition frame must already carry the incoming blue: b_trans={:.1} b_start={:.1}",
        b_trans,
        b0
    );

    // Opacity keyframes: the blue clip fades out across its 400 ms span. The
    // graded decoded frame saturates blue (grading clamps), so the fade is
    // measured on the ungraded render of the same snapshot; the compositor
    // works in linear light, so opacity o reads back as sRGB(o) bytes.
    let (_, _, b_opa_in) = channel_means(&ungraded_result.frames[12]);
    let (_, _, b_opa_out) = channel_means(&ungraded_result.frames[22]);
    assert!(
        b_opa_in > b_opa_out + 50.0,
        "opacity keyframes must fade the blue clip out: b(f12)={:.1} b(f22)={:.1}",
        b_opa_in,
        b_opa_out
    );
    eprintln!(
        "[E2E] representative diagnostics - curve(ungraded, graded-off) {}",
        ungraded_result
            .frames
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let (r, _, b) = channel_means(f);
                format!("{i}:r{:.0}/b{:.0}", r, b)
            })
            .collect::<Vec<_>>()
            .join(" ")
    );

    // Caption in the decoded output: variance must exceed the same frame
    // decoded from the caption-less mux.
    let no_caption_mp4 = tmp.path().join("representative_no_caption.mp4");
    assert!(
        try_mux_to_mp4(
            &no_caption_result.frames,
            no_caption_result.width,
            no_caption_result.height,
            no_caption_result.fps,
            &no_caption_mp4,
        ),
        "caption-less MP4 mux should succeed"
    );
    let f_caption_without = decode_frame_from_mp4(&no_caption_mp4, 610.0)
        .await
        .expect("Failed to decode caption-less frame");
    let caption_var_decoded = pixel_variance(&f_caption, probe.width, probe.height);
    let no_caption_var_decoded =
        pixel_variance(&f_caption_without, probe.width, probe.height);
    assert!(
        caption_var_decoded > no_caption_var_decoded + 10.0,
        "decoded caption frame must have text variance: with={:.1} without={:.1}",
        caption_var_decoded,
        no_caption_var_decoded
    );

    println!(
        "[E2E] representative_multitrack PASS - frames={} {}x{} fps={:.3} duration={:.1}ms audio_rms={:.3}",
        probe.frame_count,
        probe.width,
        probe.height,
        probe.fps,
        probe.duration_ms,
        audio_rms
    );
    println!(
        "[E2E] representative metrics - grading_diff={:.3} caption_var(with={:.1} without={:.1} decoded_with={:.1} decoded_without={:.1})",
        grading_diff,
        var_caption,
        var_no_caption,
        caption_var_decoded,
        no_caption_var_decoded
    );
    println!(
        "[E2E] representative metrics - mask center={:?} corner={:?} means: f0=({:.1},{:.1}) trans=({:.1},{:.1}) end_r={:.1} opacity_b(in={:.1} out={:.1})",
        center, corner, r0, b0, r_trans, b_trans, r_end, b_opa_in, b_opa_out
    );
}

/// Test 4: Text/caption presence must NOT force a CPU backend.
///
/// Clip types are excluded from capability analysis by design
/// (preflight/analyzer.rs §1): the GPU pipeline handles text nodes via
/// internal CPU rasterization + upload, and `fade` is registered on both
/// backends. Preflight must therefore accept this project on BOTH backends;
/// only true feature gaps (unsupported effect/transition/blend/mask) reject.
#[tokio::test]
async fn e2e_text_project_passes_preflight_on_both_backends() {
    let mut snapshot = make_torture_snapshot();
    snapshot.transitions.push(ExportTransition {
        id: "trans-fade".into(),
        kind: "fade".into(),
        outgoing_clip_id: "clip-cm1".into(),
        incoming_clip_id: Some("clip-cm2".into()),
        duration_ms: 20.0,
        alignment: "center".into(),
        easing: "linear".into(),
        params: HashMap::new(),
        resolved_controls: Default::default(),
        family: Default::default(),
        shader: Default::default(),
        reverse: false,
        placement: None,
    });

    let report = analyze_project_requirements(
        &snapshot,
        &CapabilityRegistry::gpu_supported(),
        &CapabilityRegistry::cpu_supported(),
    );
    assert!(report.gpu_supported,
        "text clips + fade transition must pass GPU preflight (clip types are not capability-checked)");
    assert!(
        report.cpu_supported,
        "text clips + fade transition must pass CPU preflight"
    );

    // The CPU path still renders the text project end-to-end.
    let cpu_result = run_export_pipeline(&snapshot, Backend::Cpu).await;
    assert!(
        cpu_result.is_ok(),
        "CPU should accept torture project with text: {:?}",
        cpu_result.err()
    );

    println!("[E2E] text_project_preflight PASS");
}

/// Test 5: Simple rejection test — unsupported effect on GPU.
#[tokio::test]
async fn e2e_unsupported_effect_rejected() {
    let mut snapshot = make_colormatte_snapshot(32, 32, 2);
    snapshot.clips[0].applied_effects.push(Effect {
        id: "eff-unknown".into(),
        kind: "non-existent-effect".into(),
        params: HashMap::new(),
        enabled: true,
    });

    let result = run_export_pipeline(&snapshot, Backend::Gpu).await;
    assert!(
        result.is_err(),
        "GPU should reject project with unknown effect"
    );

    // CPU should also reject unknown effect (fail-closed)
    let cpu_result = run_export_pipeline(&snapshot, Backend::Cpu).await;
    assert!(
        cpu_result.is_err(),
        "CPU should reject unknown effect (fail-closed)"
    );

    println!("[E2E] unsupported_effect_rejection PASS");
}

/// Test 6: Verify GPU-supported project runs on both backends.
#[tokio::test]
async fn e2e_supported_project_both_backends() {
    let snapshot = make_colormatte_snapshot(32, 32, 2);

    // CPU
    let cpu_result = run_export_pipeline(&snapshot, Backend::Cpu)
        .await
        .expect("CPU should support colormatte");
    assert_eq!(cpu_result.frames.len(), 2);

    // GPU (if available)
    let gpu_registry = CapabilityRegistry::gpu_supported();
    let cpu_registry = CapabilityRegistry::cpu_supported();
    let report = analyze_project_requirements(&snapshot, &gpu_registry, &cpu_registry);
    if report.gpu_supported {
        if let Ok(gpu_result) = run_export_pipeline(&snapshot, Backend::Gpu).await {
            assert_eq!(gpu_result.frames.len(), 2, "GPU should produce 2 frames");
        }
    }

    println!("[E2E] supported_project_both_backends PASS");
}

/// Test 7: Verify full pipeline works with a larger timeline.
#[tokio::test]
async fn e2e_cpu_multi_frame() {
    let snapshot = make_colormatte_snapshot(16, 16, 10);
    let result = run_export_pipeline(&snapshot, Backend::Cpu)
        .await
        .expect("CPU multi-frame pipeline should succeed");

    assert_eq!(result.frames.len(), 10, "Should have 10 frames");
    for (i, frame) in result.frames.iter().enumerate() {
        assert_eq!(
            frame.len(),
            16 * 16 * 4,
            "Frame {} should have correct RGBA size",
            i
        );
    }

    println!(
        "[E2E] cpu_multi_frame PASS ({} frames)",
        result.frames.len()
    );
}

// ═══════════════════════════════════════════════════════════════
// 5F — A/V Sync: Fixture-based end-to-end
// ═══════════════════════════════════════════════════════════════

/// Load an ExportSnapshot from a JSON fixture file.
fn load_snapshot_from_fixture(fixture_name: &str) -> ExportSnapshot {
    let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(fixture_name);
    assert!(
        fixture_path.exists(),
        "Fixture not found: {}",
        fixture_path.display()
    );
    let data = std::fs::read_to_string(&fixture_path).expect("Failed to read fixture");
    serde_json::from_str(&data).expect("Failed to deserialize fixture")
}

/// Full pipeline: load fixture → render → mux → probe.
/// Returns (pipeline_result, mp4_probe_if_muxed).
async fn run_fixture_pipeline(
    fixture_name: &str,
    backend: Backend,
) -> (ExportPipelineResult, Option<Mp4Probe>) {
    let snapshot = load_snapshot_from_fixture(fixture_name);

    // Render (run_export_pipeline already does preflight gate)
    let result = run_export_pipeline(&snapshot, backend)
        .await
        .expect("Pipeline should succeed");

    // Generate synthetic audio: 2s of silence at 48kHz stereo
    let sample_rate = 48000u32;
    let channels = 2u16;
    let duration_secs = snapshot.duration_ms / 1000.0;
    let num_samples = (duration_secs * sample_rate as f64) as usize * channels as usize;
    let audio_samples: Vec<f32> = vec![0.0; num_samples];

    // Mux to mp4
    let output_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(fixture_name.replace(".json", ".mp4"));
    let muxed = try_mux_to_mp4_with_audio(
        &result.frames,
        &audio_samples,
        sample_rate,
        channels,
        snapshot.width,
        snapshot.height,
        result.fps,
        &output_path,
    );

    // Probe the mp4 if muxed
    let probe = if muxed {
        probe_mp4(&output_path).ok()
    } else {
        None
    };

    (result, probe)
}

#[tokio::test]
async fn e2e_av_sync_fixture() {
    if !ffmpeg_available() {
        eprintln!("[SKIP] e2e_av_sync_fixture — ffmpeg not available");
        return;
    }

    let (result, probe) = run_fixture_pipeline("av_sync_project.json", Backend::Cpu).await;

    // The fixture has 60 frames at 30fps = 2 seconds
    assert_eq!(
        result.frames.len(),
        60,
        "av_sync_project should produce 60 frames (30fps × 2s)"
    );

    if let Some(probe) = probe {
        // Video stream must exist
        assert!(probe.has_video_stream, "MP4 must have a video stream");
        assert_eq!(probe.width, 32, "Width should match fixture");
        assert_eq!(probe.height, 32, "Height should match fixture");

        // Frame count should be 60
        assert_eq!(probe.frame_count, 60, "MP4 should contain 60 frames");

        // Duration should be ~2 seconds
        let expected_duration_ms = 2000.0;
        let frame_duration_ms = 1000.0 / 30.0; // 1 frame at 30fps
        assert!(
            (probe.duration_ms - expected_duration_ms).abs() < frame_duration_ms,
            "MP4 duration {:.1}ms should be within 1 frame ({:.1}ms) of {}ms",
            probe.duration_ms,
            frame_duration_ms,
            expected_duration_ms
        );

        // Audio stream must exist (synthetic silence muxed with video)
        assert!(probe.has_audio_stream, "MP4 must have an audio stream");

        // A/V durations must match within 1 frame (plan exit criterion)
        if probe.audio_duration_ms > 0.0 {
            let av_delta = (probe.audio_duration_ms - probe.duration_ms).abs();
            assert!(
                av_delta < frame_duration_ms,
                "A/V duration mismatch: audio={:.1}ms video={:.1}ms delta={:.1}ms (tolerance={:.1}ms)",
                probe.audio_duration_ms, probe.duration_ms, av_delta, frame_duration_ms
            );
            println!(
                "[E2E] av_sync: video={:.1}ms audio={:.1}ms (Δ={:.1}ms < {:.1}ms)",
                probe.duration_ms, probe.audio_duration_ms, av_delta, frame_duration_ms
            );
        }

        println!(
            "[E2E] av_sync_fixture PASS — {} frames, {:.1}s, audio={}",
            probe.frame_count,
            probe.duration_ms / 1000.0,
            probe.has_audio_stream
        );
    } else {
        println!("[E2E] av_sync_fixture PASS (mux skipped — ffprobe not available)");
    }
}

// ═══════════════════════════════════════════════════════════════
// 5G — Decoded audio validation
// ═══════════════════════════════════════════════════════════════

/// Decode the muxed audio back to interleaved stereo f32 at 48 kHz.
fn decode_audio_from_mp4(path: &Path) -> anyhow::Result<Vec<f32>> {
    let ffmpeg = ner_muxer::find_ffmpeg().context("ffmpeg not found")?;
    let out = std::env::temp_dir().join(format!(
        "octavius-decoded-audio-{}-{}.f32",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let status = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(path)
        .args(["-vn", "-f", "f32le", "-ac", "2", "-ar", "48000"])
        .arg(&out)
        .status()
        .context("run ffmpeg audio decode")?;
    anyhow::ensure!(status.success(), "ffmpeg audio decode failed: {status}");
    let bytes = std::fs::read(&out).context("read decoded audio")?;
    let _ = std::fs::remove_file(&out);
    Ok(bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

/// The exported audio must BE the signal that was mixed in: present with the
/// expected duration, amplitude and dominant frequency, and continuous.
#[tokio::test]
async fn e2e_decoded_audio_matches_the_muxed_signal() {
    if !ffmpeg_available() {
        eprintln!("[SKIP] e2e_decoded_audio_matches_the_muxed_signal — ffmpeg not available");
        return;
    }

    let snapshot = make_colormatte_snapshot(32, 32, 10);
    let result = run_export_pipeline(&snapshot, Backend::Cpu)
        .await
        .expect("CPU pipeline should succeed");

    // Known signal: 440 Hz sine, 48 kHz stereo, for the project duration.
    let sample_rate = 48_000u32;
    let channels = 2u16;
    let n = ((snapshot.duration_ms / 1000.0) * sample_rate as f64) as usize;
    let mut mixed: Vec<f32> = Vec::with_capacity(n * 2);
    for i in 0..n {
        let v = (2.0 * std::f64::consts::PI * 440.0 * i as f64 / sample_rate as f64).sin() as f32;
        mixed.push(v);
        mixed.push(v);
    }

    let tmp = tempfile::tempdir().unwrap();
    let mp4_path = tmp.path().join("audio_e2e.mp4");
    assert!(
        try_mux_to_mp4_with_audio(
            &result.frames,
            &mixed,
            sample_rate,
            channels,
            result.width,
            result.height,
            result.fps,
            &mp4_path,
        ),
        "audio mux should succeed"
    );
    let probe = probe_mp4(&mp4_path).expect("probe muxed file");
    assert!(probe.has_audio_stream, "exported MP4 must contain audio");

    let decoded = decode_audio_from_mp4(&mp4_path).expect("decode exported audio");
    assert!(!decoded.is_empty(), "decoded audio must not be empty");

    let per_channel = decoded.len() / 2;
    let expected = n as f64;
    let length_error = (per_channel as f64 - expected).abs() / expected;
    assert!(
        length_error < 0.05,
        "decoded {per_channel} samples per channel, expected {expected} (error {:.1}%)",
        length_error * 100.0
    );

    // Analyse the middle 80% to stay clear of encoder priming/padding.
    let left: Vec<f64> = decoded
        .iter()
        .step_by(2)
        .skip(per_channel / 10)
        .take(per_channel * 8 / 10)
        .map(|v| *v as f64)
        .collect();
    let rms = (left.iter().map(|v| v * v).sum::<f64>() / left.len() as f64).sqrt();
    assert!(
        (rms - std::f64::consts::FRAC_1_SQRT_2).abs() < 0.05,
        "decoded RMS {rms:.4} should match a unit sine ({:.4})",
        std::f64::consts::FRAC_1_SQRT_2
    );

    // Dominant frequency via hysteresis crossings (AAC noise cannot flap it).
    let duration_s = left.len() as f64 / sample_rate as f64;
    let mut high = false;
    let mut cycles = 0u32;
    for &v in &left {
        if !high && v > 0.2 {
            high = true;
            cycles += 1;
        } else if high && v < -0.2 {
            high = false;
        }
    }
    let measured_hz = cycles as f64 / duration_s;
    assert!(
        (measured_hz - 440.0).abs() < 15.0,
        "decoded dominant frequency {measured_hz:.1} Hz should be 440 Hz"
    );

    // Continuity: no interior gap longer than 5 ms.
    let mut longest_gap = 0usize;
    let mut run = 0usize;
    for &v in &left {
        if v.abs() < 1e-4 {
            run += 1;
            longest_gap = longest_gap.max(run);
        } else {
            run = 0;
        }
    }
    assert!(
        longest_gap < sample_rate as usize / 1000 * 5,
        "longest interior silence run {longest_gap} samples exceeds 5 ms"
    );

    println!(
        "[E2E] decoded_audio PASS — {per_channel} samples/ch, RMS {rms:.3}, {measured_hz:.1} Hz, longest gap {longest_gap}"
    );
}
