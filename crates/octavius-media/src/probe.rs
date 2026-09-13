//! Native media probing — uses `ffprobe` (bundled) or pure-Rust fallbacks.
//! Never uses MediaInfo.js WASM or browser APIs.

use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProbeError {
    #[error("file not found: {0}")]
    NotFound(String),
    #[error("probe failed: {0}")]
    ProbeFailed(String),
    #[error("ffprobe not available: {0}")]
    FfprobeMissing(String),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MediaProbe {
    pub path: String,
    pub container: String,
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub has_video: bool,
    pub has_audio: bool,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub audio_sample_rate: Option<u32>,
    pub audio_channels: Option<u8>,
}

/// Resolve ffprobe binary: bundled next to exe, else PATH, else fallback.
pub fn resolve_ffprobe() -> Option<std::path::PathBuf> {
    // 1. Next to current exe (bundled installer layout)
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["ffprobe.exe", "ffprobe"] {
                let p = dir.join(name);
                if p.exists() {
                    return Some(p);
                }
                let p2 = dir.join("ffmpeg").join(name);
                if p2.exists() {
                    return Some(p2);
                }
            }
        }
    }
    // 2. Common Windows install locations (do NOT hardcode C:\ffmpeg)
    // 3. PATH lookup via `where` / `which`
    if which_ffprobe_exists() {
        return Some(std::path::PathBuf::from("ffprobe"));
    }
    None
}

fn which_ffprobe_exists() -> bool {
    #[cfg(windows)]
    {
        std::process::Command::new("where")
            .arg("ffprobe")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("which")
            .arg("ffprobe")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
}

/// Probe a file. Tries ffprobe JSON first, falls back to pure-Rust sniffing.
pub fn probe_file(path: &Path) -> Result<MediaProbe, ProbeError> {
    if !path.exists() {
        return Err(ProbeError::NotFound(path.display().to_string()));
    }

    if let Some(ffprobe) = resolve_ffprobe() {
        if let Ok(probe) = probe_via_ffprobe(&ffprobe, path) {
            return Ok(probe);
        }
    }

    // Fallback: pure-Rust sniff (extension + image crate)
    Ok(probe_via_fallback(path))
}

fn probe_via_ffprobe(ffprobe: &Path, path: &Path) -> Result<MediaProbe, ProbeError> {
    let output = std::process::Command::new(ffprobe)
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            &path.display().to_string(),
        ])
        .output()
        .map_err(|e| ProbeError::FfprobeMissing(e.to_string()))?;

    if !output.status.success() {
        return Err(ProbeError::ProbeFailed(
            String::from_utf8_lossy(&output.stderr).to_string(),
        ));
    }

    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| ProbeError::ProbeFailed(e.to_string()))?;

    let streams = json
        .get("streams")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut has_video = false;
    let mut has_audio = false;
    let mut width = None;
    let mut height = None;
    let mut fps = None;
    let mut video_codec = None;
    let mut audio_codec = None;
    let mut audio_sample_rate = None;
    let mut audio_channels = None;

    for s in &streams {
        match s.get("codec_type").and_then(|v| v.as_str()) {
            Some("video") => {
                has_video = true;
                width = s.get("width").and_then(|v| v.as_u64()).map(|v| v as u32);
                height = s.get("height").and_then(|v| v.as_u64()).map(|v| v as u32);
                video_codec = s
                    .get("codec_name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if let Some(r) = s.get("avg_frame_rate").and_then(|v| v.as_str()) {
                    fps = parse_frame_rate(r);
                }
            }
            Some("audio") => {
                has_audio = true;
                audio_codec = s
                    .get("codec_name")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                audio_sample_rate = s
                    .get("sample_rate")
                    .and_then(|v| v.as_str())
                    .and_then(|v| v.parse().ok());
                audio_channels = s
                    .get("channels")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as u8);
            }
            _ => {}
        }
    }

    let duration_ms = json
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.parse::<f64>().ok())
        .map(|s| s * 1000.0);

    let container = json
        .get("format")
        .and_then(|f| f.get("format_name"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();

    Ok(MediaProbe {
        path: path.display().to_string(),
        container,
        duration_ms,
        width,
        height,
        fps,
        has_video,
        has_audio,
        video_codec,
        audio_codec,
        audio_sample_rate,
        audio_channels,
    })
}

fn probe_via_fallback(path: &Path) -> MediaProbe {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let is_image = matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg");
    let is_video = matches!(ext.as_str(), "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v");
    let is_audio = matches!(ext.as_str(), "mp3" | "wav" | "ogg" | "flac" | "aac" | "m4a");

    let (width, height) = if is_image {
        probe_image_dimensions(path)
    } else {
        (None, None)
    };

    MediaProbe {
        path: path.display().to_string(),
        container: ext.clone(),
        duration_ms: None,
        width,
        height,
        fps: if is_video { Some(30.0) } else { None },
        has_video: is_video || is_image,
        has_audio: is_audio || is_video,
        video_codec: None,
        audio_codec: None,
        audio_sample_rate: None,
        audio_channels: None,
    }
}

fn probe_image_dimensions(path: &Path) -> (Option<u32>, Option<u32>) {
    image::image_dimensions(path)
        .ok()
        .map(|(w, h)| (Some(w), Some(h)))
        .unwrap_or((None, None))
}

fn parse_frame_rate(s: &str) -> Option<f64> {
    if let Some((num, den)) = s.split_once('/') {
        let n: f64 = num.parse().ok()?;
        let d: f64 = den.parse().ok()?;
        if d == 0.0 {
            None
        } else {
            Some(n / d)
        }
    } else {
        s.parse().ok()
    }
}
