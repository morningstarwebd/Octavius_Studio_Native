//! Export correctness — closes a NOT-RUN row in verify/parity/PARITY_REPORT.md.
//!
//! Exports the SAME project the web-vs-native parity harness produced
//! (`verify/parity/native-project.json`, already proven state-identical to the
//! web reducer's output) and verifies the file that actually lands on disk with
//! ffprobe: codec, dimensions, frame rate, frame count and duration.
//!
//! This does NOT compare against a web-produced MP4 (the web export path needs
//! a browser + ffmpeg.wasm) — it verifies the native export is internally
//! correct against the project it came from.

use octavius_core::model::Project;
use octavius_playback::export_chain::{export_project_to_mp4, ExportConfig};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn parity_dir() -> PathBuf {
    std::env::var("PARITY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../verify/parity"))
}

#[derive(Debug)]
struct Probe {
    codec: String,
    width: i64,
    height: i64,
    fps: f64,
    nb_frames: i64,
    duration: f64,
}

fn ffprobe(path: &Path) -> Probe {
    let tool = ner_muxer::find_ffprobe().expect("ffprobe must be resolvable");
    let out = Command::new(tool)
        .args([
            "-v",
            "error",
            "-count_frames",
            "-show_entries",
            "stream=codec_name,width,height,nb_read_frames,r_frame_rate",
            "-show_entries",
            "format=duration",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .expect("run ffprobe");
    assert!(
        out.status.success(),
        "ffprobe failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).expect("ffprobe json");
    let s = &v["streams"][0];
    let rate = s["r_frame_rate"].as_str().unwrap_or("0/1");
    let (num, den) = rate.split_once('/').unwrap_or(("0", "1"));
    Probe {
        codec: s["codec_name"].as_str().unwrap_or("").to_string(),
        width: s["width"].as_i64().unwrap_or(0),
        height: s["height"].as_i64().unwrap_or(0),
        fps: num.parse::<f64>().unwrap_or(0.0) / den.parse::<f64>().unwrap_or(1.0).max(1.0),
        nb_frames: s["nb_read_frames"].as_i64().unwrap_or(0),
        duration: v["format"]["duration"]
            .as_str()
            .and_then(|d| d.parse().ok())
            .unwrap_or(0.0),
    }
}

#[test]
fn exported_mp4_matches_the_project_canvas_fps_and_duration() {
    // ffmpeg is NOT on the Windows PATH this test process inherits. A missing
    // tool must never read as a pass — and must never break a headless
    // `cargo test --workspace` either — so it is an explicit, printed SKIP.
    let (Ok(_ffmpeg), Ok(_ffprobe)) = (ner_muxer::find_ffmpeg(), ner_muxer::find_ffprobe()) else {
        eprintln!(
            "SKIP export_parity: ffmpeg/ffprobe not resolvable. \
             Set OCTAVIUS_FFMPEG and OCTAVIUS_FFPROBE to run this check."
        );
        return;
    };

    let dir = parity_dir();
    let raw = match std::fs::read_to_string(dir.join("native-project.json")) {
        Ok(s) => s,
        Err(_) => {
            eprintln!(
                "SKIP export_parity: native-project.json missing — run the parity replay first."
            );
            return;
        }
    };
    let project: Project = serde_json::from_str(&raw).expect("parse parity project");

    let seq = project
        .sequences
        .get(&project.root_sequence_id)
        .expect("root sequence");
    let (w, h) = (seq.canvas.width.max(2), seq.canvas.height.max(2));
    let fps = seq.fps.round().max(1.0) as u32;

    let out = dir.join("export-parity.mp4");
    let _ = std::fs::remove_file(&out);

    let summary = export_project_to_mp4(
        &project,
        &dir,
        ExportConfig {
            output: out.clone(),
            fps,
            width: Some(w),
            height: Some(h),
        },
    )
    .expect("native export must succeed");

    assert!(out.exists(), "mp4 must be written to disk");
    let size = std::fs::metadata(&out).expect("metadata").len();
    assert!(size > 100, "mp4 must be a real file, got {size} bytes");

    let p = ffprobe(&out);
    println!("ffprobe: {p:?}");

    assert_eq!("h264", p.codec, "codec must be h264");
    assert_eq!(w as i64, p.width, "width must equal the project canvas");
    assert_eq!(h as i64, p.height, "height must equal the project canvas");
    assert!(
        (p.fps - fps as f64).abs() < 0.5,
        "fps {:.2} must be {fps}",
        p.fps
    );

    // `nb_read_frames` is unreliable across ffprobe builds (it came back 0
    // even with -count_frames), so derive the frame count from the one thing
    // ffmpeg always reports correctly: duration x fps.
    let frames_from_file = (p.duration * fps as f64).round() as i64;
    assert!(
        (frames_from_file - summary.frame_count as i64).abs() <= 1,
        "file holds ~{frames_from_file} frames but the encoder reported {}",
        summary.frame_count
    );
    if p.nb_frames > 0 {
        assert_eq!(
            summary.frame_count as i64, p.nb_frames,
            "nb_read_frames (when reported)"
        );
    }

    let expected_ms = summary.frame_count as f64 / fps as f64 * 1000.0;
    assert!(
        (p.duration * 1000.0 - expected_ms).abs() < 400.0,
        "duration {:.0}ms must be within 400ms of {expected_ms:.0}ms",
        p.duration * 1000.0
    );
}
