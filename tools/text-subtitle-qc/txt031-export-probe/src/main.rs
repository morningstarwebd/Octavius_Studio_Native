//! TXT-031 export fidelity probe (harness only, no pipeline/renderer edits).
//!
//! Runs the canonical export boundary (`ner_runtime::run_export_job`) for
//! TXT-029/TXT-030-identical fixtures (F1 migrated canonical caption,
//! F1+softFocus, typography grid) at 640x360 @30fps / 5000 ms, plus an
//! F1+audio variant with a generated 440 Hz sine WAV. Writes MP4s, per-fixture
//! snapshot JSON and a manifest (job summaries / errors) to argv[1].
//! ffprobe/decode/pixel assertions happen in Python on preserved artifacts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use ner_protocol::messages::ExportSettings;
use ner_protocol::snapshot::{
    Background, ExportClip, ExportSnapshot, ExportTrack, GlobalGrading, TimeRange, Transform,
    SNAPSHOT_VERSION,
};
use ner_runtime::{run_export_job, PipelineInput, RecordingSink};
use ner_snapshot::ProjectState;
use serde_json::{json, Value};

const W: u32 = 640;
const H: u32 = 360;
const FPS: f64 = 30.0;
const DURATION_MS: f64 = 5000.0;
const FRAMES: u32 = 150;

fn transform() -> Transform {
    Transform {
        x: 0.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, rotate: 0.0, opacity: 1.0,
        flip_x: false, flip_y: false, anchor_x: 0.5, anchor_y: 0.5,
    }
}

fn range() -> TimeRange {
    TimeRange { from: 0.0, to: DURATION_MS }
}

fn clip(id: &str, kind: &str, track: &str, name: &str, details: HashMap<String, Value>) -> ExportClip {
    ExportClip {
        id: id.into(),
        clip_type: kind.into(),
        track_id: track.into(),
        name: name.into(),
        display: range(),
        trim: range(),
        transform: transform(),
        details,
        applied_effects: vec![],
        keyframe_ids: vec![],
        source_fps: None,
        source_duration: None,
        is_merged: Some(false),
        merged_clip_data: None,
    }
}

fn details(pairs: Vec<(&str, Value)>) -> HashMap<String, Value> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

fn f1_details(soft: bool) -> HashMap<String, Value> {
    let mut d = details(vec![
        ("text", json!("I")),
        ("words", json!([{ "word": "I", "start": 0.0, "end": 5000.0 }])),
        ("color", json!("#FFFFFF")),
        ("fontFamily", json!("Inter-Bold")),
        ("fontSize", json!(32.0)),
        ("fontWeight", json!(700)),
        ("fontStyle", json!("normal")),
        ("wordBehavior", json!({ "mode": "currentWord", "activeWordColor": "#A0D83E",
            "highlightBackground": "#A0D83E", "inactiveWordOpacity": 0.4 })),
        ("appearedColor", json!("#FFFFFF")),
        ("activeColor", json!("#A0D83E")),
        ("activeFillColor", json!("transparent")),
        ("effects", json!({
            "glow": { "enabled": true, "layers": [{ "color": "#A0D83E", "blur": 18,
                "intensity": 1, "spread": 0, "opacity": 1 }] },
            "stroke": { "enabled": true, "layers": [{ "color": "#000000",
                "width": 1.92, "opacity": 1 }] }
        })),
        ("blur", json!(2.0)),
        ("borderWidth", json!(0.0)),
        ("borderColor", json!("transparent")),
    ]);
    if soft {
        d.insert("animations".into(),
            json!({ "in": { "name": "softFocus" }, "out": null, "loop": null }));
        d.insert("animDurationMs".into(), json!(400.0));
    }
    d
}

fn grid_details() -> HashMap<String, Value> {
    details(vec![
        ("text", json!("I")),
        ("color", json!("#FF0000")),
        ("fontFamily", json!("Inter")),
        ("fontSize", json!(80.0)),
        ("fontWeight", json!(700)),
        ("fontStyle", json!("italic")),
        ("letterSpacing", json!("2px")),
        ("wordBehavior", json!({ "mode": "plain" })),
        ("effects", json!({
            "shadow": { "enabled": true, "layers": [{ "x": 2, "y": 3, "blur": 4,
                "color": "#000000", "opacity": 0.5 }] },
            "glow": { "enabled": true, "layers": [{ "color": "#00FF00", "blur": 10,
                "intensity": 1, "spread": 2, "opacity": 0.8 }] },
            "stroke": { "enabled": true, "layers": [
                { "color": "#0000FF", "width": 3, "opacity": 1 },
                { "color": "#FFFF00", "width": 6, "opacity": 1 }] }
        })),
        ("borderWidth", json!(0.0)),
        ("borderColor", json!("transparent")),
    ])
}

fn snapshot(id: &str, clips: Vec<ExportClip>) -> ExportSnapshot {
    let clip_ids: Vec<String> = clips.iter().map(|c| c.id.clone()).collect();
    ExportSnapshot {
        version: SNAPSHOT_VERSION,
        evaluator_version: 2,
        scene_revision: 1,
        id: id.into(),
        name: id.into(),
        fps: FPS,
        width: W,
        height: H,
        duration_ms: DURATION_MS,
        start_frame: 0,
        end_frame: FRAMES - 1,
        total_frames: FRAMES,
        background: Background { bg_type: "color".into(), value: "#000000".into() },
        tracks: vec![ExportTrack {
            id: "t1".into(),
            track_type: "video".into(),
            group: String::new(),
            name: "T1".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids,
            format: None,
            solo: false,
            effects: vec![],
        }],
        clips,
        transitions: vec![],
        keyframes_by_clip: HashMap::new(),
        fonts: vec![],
        global_grading: GlobalGrading { enabled: false, params: HashMap::new() },
        master_volume: 1.0,
    }
}

fn main() {
    let out = PathBuf::from(
        std::env::args().nth(1).unwrap_or_else(|| "txt031-export-out".into()),
    );
    std::fs::create_dir_all(&out).unwrap();

    // Audio fixture: 440 Hz sine, 48 kHz mono, 5 s (matches export window).
    let wav = out.join("sine440.wav");
    let ffmpeg_bin = std::env::var("FFMPEG_BIN").unwrap_or_else(|_| {
        let cand = r"C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe";
        if Path::new(cand).exists() { cand.to_string() } else { "ffmpeg".to_string() }
    });
    let st = Command::new(&ffmpeg_bin)
        .args(["-y", "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000",
               "-t", "5", "-c:a", "pcm_s16le"])
        .arg(&wav)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .expect("spawn ffmpeg for sine fixture");
    assert!(st.success(), "sine fixture generation failed");

    let fixtures: Vec<(String, ExportSnapshot)> = {
        let f1 = snapshot("txt031-f1", vec![clip("clip-f1", "caption", "t1", "F1", f1_details(false))]);
        let f1_soft = snapshot("txt031-f1-softfocus",
            vec![clip("clip-f1", "caption", "t1", "F1", f1_details(true))]);
        let grid = snapshot("txt031-grid",
            vec![clip("clip-grid", "text", "t1", "Grid", grid_details())]);
        let audio_clip = clip("clip-audio", "audio", "t1", "Audio",
            details(vec![("src", json!(wav.to_string_lossy().into_owned()))]));
        let f1_audio = snapshot("txt031-f1-audio", vec![
            clip("clip-f1", "caption", "t1", "F1", f1_details(false)),
            audio_clip,
        ]);
        // TXT-032B: descending authored order [yellow6, blue3] for ring visibility comparison.
        let mut grid_desc_details = grid_details();
        grid_desc_details.insert("effects".into(), json!({
            "shadow": { "enabled": true, "layers": [{ "x": 2, "y": 3, "blur": 4,
                "color": "#000000", "opacity": 0.5 }] },
            "glow": { "enabled": true, "layers": [{ "color": "#00FF00", "blur": 10,
                "intensity": 1, "spread": 2, "opacity": 0.8 }] },
            "stroke": { "enabled": true, "layers": [
                { "color": "#FFFF00", "width": 6, "opacity": 1 },
                { "color": "#0000FF", "width": 3, "opacity": 1 }] }
        }));
        let grid_desc = snapshot("txt031-grid-desc",
            vec![clip("clip-grid", "text", "t1", "GridDesc", grid_desc_details)]);
        // TXT-048: TXT-039 defect fixtures through canonical export.
        let longline_details = details(vec![
            ("text", json!("ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT")),
            ("words", json!([
                { "word": "ONE", "start": 0.0, "end": 500.0 },
                { "word": "TWO", "start": 600.0, "end": 1100.0 },
                { "word": "THREE", "start": 1200.0, "end": 1700.0 },
                { "word": "FOUR", "start": 1800.0, "end": 2300.0 },
                { "word": "FIVE", "start": 2400.0, "end": 2900.0 },
                { "word": "SIX", "start": 3000.0, "end": 3500.0 },
                { "word": "SEVEN", "start": 3600.0, "end": 4100.0 },
                { "word": "EIGHT", "start": 4200.0, "end": 4700.0 },
            ])),
            ("color", json!("#FFFFFF")),
            ("fontFamily", json!("Inter")),
            ("fontSize", json!(48.0)),
            ("fontWeight", json!(400)),
            ("fontStyle", json!("normal")),
            ("wordBehavior", json!({ "mode": "plain" })),
            ("effects", json!({ "stroke": { "enabled": true, "layers": [
                { "color": "#000000", "width": 2.0, "opacity": 1 }] } })),
            ("borderWidth", json!(0.0)),
            ("borderColor", json!("transparent")),
        ]);
        let longline = snapshot("txt048-longline",
            vec![clip("clip-longline", "caption", "t1", "Longline", longline_details)]);
        let emptywords_details = details(vec![
            ("text", json!("HELLO WORLD")),
            ("words", json!([])),
            ("color", json!("#FFFFFF")),
            ("fontFamily", json!("Inter")),
            ("fontSize", json!(48.0)),
            ("fontWeight", json!(400)),
            ("fontStyle", json!("normal")),
            ("wordBehavior", json!({ "mode": "plain" })),
            ("effects", json!({ "stroke": { "enabled": true, "layers": [
                { "color": "#000000", "width": 2.0, "opacity": 1 }] } })),
            ("borderWidth", json!(0.0)),
            ("borderColor", json!("transparent")),
        ]);
        let emptywords = snapshot("txt048-emptywords",
            vec![clip("clip-emptywords", "caption", "t1", "EmptyWords", emptywords_details)]);
        // Absent-style: NO fontFamily/fontWeight/fontStyle/textAlign/effects keys.
        let absentstyle_details = details(vec![
            ("text", json!("LK")),
            ("words", json!([{ "word": "LK", "start": 0.0, "end": 5000.0 }])),
            ("color", json!("#FFFFFF")),
            ("fontSize", json!(48.0)),
            ("wordBehavior", json!({ "mode": "plain" })),
            ("borderWidth", json!(0.0)),
            ("borderColor", json!("transparent")),
        ]);
        let absentstyle = snapshot("txt048-absentstyle",
            vec![clip("clip-absentstyle", "caption", "t1", "AbsentStyle", absentstyle_details)]);
        vec![
            ("f1-migrated".into(), f1),
            ("f1-softfocus".into(), f1_soft),
            ("typo-grid".into(), grid),
            ("typo-grid-desc".into(), grid_desc),
            ("f1-audio".into(), f1_audio),
            ("txt048-longline".into(), longline),
            ("txt048-emptywords".into(), emptywords),
            ("txt048-absentstyle".into(), absentstyle),
        ]
    };

    let rt = tokio::runtime::Runtime::new().unwrap();
    let mut results: Vec<Value> = Vec::new();
    for (name, snap) in &fixtures {
        std::fs::write(out.join(format!("{name}.snapshot.json")),
            serde_json::to_vec_pretty(&serde_json::to_value(snap).unwrap()).unwrap()).unwrap();
        let state = ProjectState::from_snapshot(snap.clone()).expect("snapshot converts");
        let output_path = out.join(format!("{name}.mp4"));
        let input = PipelineInput {
            job_id: format!("txt031-{name}"),
            snapshot: snap.clone(),
            state,
            settings: ExportSettings {
                width: W,
                height: H,
                fps: 30,
                fps_num: 30,
                fps_den: 1,
                codec: ner_protocol::messages::VideoCodec::H264,
                container: ner_protocol::messages::Container::Mp4,
                quality: ner_protocol::messages::Quality::High,
                color_range: ner_protocol::messages::ColorRange::Full,
                audio: ner_protocol::messages::AudioCodec::Aac,
            },
            config: None,
            assets_dir: out.clone(),
            output_path: output_path.clone(),
            diagnostic: false,
            matte_provider: None,
        };
        let sink = RecordingSink::default();
        let cancel = tokio_util::sync::CancellationToken::new();
        let res = rt.block_on(async move { run_export_job(input, &sink, &cancel).await });
        match res {
            Ok(sum) => {
                let bytes = std::fs::metadata(&output_path).map(|m| m.len()).unwrap_or(0);
                println!("{name}: OK frames={} duration_ms={} bytes={} warnings={:?}",
                    sum.frame_count, sum.duration_ms, bytes, sum.audio_warnings);
                results.push(json!({"fixture": name, "status": "ok",
                    "output": output_path.file_name().unwrap().to_string_lossy(),
                    "frameCount": sum.frame_count, "durationMs": sum.duration_ms,
                    "bytes": bytes, "audioWarnings": sum.audio_warnings}));
            }
            Err(e) => {
                println!("{name}: ERROR {e}");
                results.push(json!({"fixture": name, "status": "error", "error": e.to_string()}));
            }
        }
    }
    std::fs::write(out.join("manifest.json"),
        serde_json::to_string_pretty(&json!({"canvas": [W, H], "fps": FPS, "results": results})).unwrap())
        .unwrap();
    println!("manifest written to {}", out.display());
    let _ = Path::new("");
}
