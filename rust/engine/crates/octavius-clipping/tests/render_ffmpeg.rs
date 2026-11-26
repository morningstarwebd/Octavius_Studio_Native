//! Real-ffmpeg integration test for the three-range concat renderer.
//!
//! Skips (does not fail) when ffmpeg/ffprobe are unavailable, so the crate
//! stays testable on machines without media tooling. When they are present,
//! this proves an actual MP4 is produced with the concatenated duration.

use std::path::PathBuf;
use std::process::Command;

use octavius_clipping::{render_one, ClipCandidate};

fn tool(name: &str) -> Option<String> {
    std::env::var(format!("OCTAVIUS_{}", name.to_uppercase()))
        .ok()
        .or_else(|| {
            let probe = Command::new("where").arg(name).output().ok()?;
            if !probe.status.success() {
                return None;
            }
            let text = String::from_utf8_lossy(&probe.stdout);
            text.lines().next().map(str::to_string)
        })
}

fn candidate() -> ClipCandidate {
    ClipCandidate {
        id: "clip_e2e".to_string(),
        title: "Hook / Body / Ending".to_string(),
        hook_start: 0.0,
        hook_end: 1.0,
        body_start: 1.0,
        body_end: 2.0,
        ending_start: 2.0,
        ending_end: 3.0,
        duration: 3.0,
        hook_score: 0.8,
        body_score: 0.8,
        ending_score: 0.8,
        flow_score: 0.9,
        total_score: 0.8,
        status: "preview".to_string(),
        transcript_snippet: "synthetic".to_string(),
        hook_text: "Hook".to_string(),
        body_text: "Body".to_string(),
        ending_text: "Ending".to_string(),
        segment_ids: vec![],
        story_name: None,
    }
}

#[test]
fn renders_three_concatenated_ranges_with_ffmpeg() {
    let (Some(ffmpeg), Some(ffprobe)) = (tool("ffmpeg"), tool("ffprobe")) else {
        eprintln!("skipping: ffmpeg/ffprobe not on PATH");
        return;
    };
    let dir = std::env::temp_dir().join(format!("octavius-clipping-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let source = dir.join("source.mp4");
    let output = dir.join("clip.mp4");

    // 5 s synthetic video with a silent audio track (concat needs both).
    let made = Command::new(&ffmpeg)
        .args([
            "-y", "-hide_banner", "-loglevel", "error",
            "-f", "lavfi", "-i", "color=c=blue:s=320x180:r=25:d=5",
            "-f", "lavfi", "-i", "anullsrc=r=44100:cl=stereo",
            "-shortest", "-c:v", "libx264", "-preset", "ultrafast",
            "-c:a", "aac", "-t", "5",
        ])
        .arg(&source)
        .status()
        .expect("spawn ffmpeg");
    assert!(made.success(), "synthetic source creation failed");

    render_one(PathBuf::from(&ffmpeg).as_path(), &source, &output, &candidate())
        .expect("render_clip failed");
    assert!(output.is_file() && std::fs::metadata(&output).expect("stat").len() > 0);

    let probe = Command::new(&ffprobe)
        .args([
            "-v", "error", "-show_entries", "format=duration",
            "-of", "default=nw=1:nk=1",
        ])
        .arg(&output)
        .output()
        .expect("spawn ffprobe");
    let duration: f64 = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse()
        .expect("parse duration");
    assert!((duration - 3.0).abs() < 0.4, "expected ~3s, got {duration}s");

    let _ = std::fs::remove_dir_all(&dir);
}
