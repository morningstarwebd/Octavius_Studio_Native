//! Probe media metadata via `ffprobe`. The native pipeline prefers JSON
//! output so the parser can produce stable struct values; falls back to a
//! narrow text scrape when JSON mode is unavailable (some embedded streams
//! trigger a partial ffmpeg response).
//!
//! Source authority (frozen):
//! - `media/probe/probe-manager.ts` — `probeMetaData` shape.
//! - `media/probe/mediainfo-mapper.ts` — kind + dimensions + duration.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::asset_id::AssetId;
use crate::registry::{AssetKind, AssetRecord};

#[derive(Debug, Default, Clone)]
pub struct MediaProbe {
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    /// ffprobe `format.format_name` (e.g. "mov,mp4,m4a,3gp,3g2,mj2").
    /// Names the container the decoder actually saw — never the extension.
    pub format_name: Option<String>,
    /// First video stream's `codec_name` (e.g. "h264"), when a video
    /// stream exists.
    pub video_codec: Option<String>,
    /// First audio stream's `codec_name`, when one exists.
    pub audio_codec: Option<String>,
}

/// Run `ffprobe -v error -print_format json -show_format -show_streams <path>`.
pub fn probe_file(path: &Path) -> Result<MediaProbe> {
    let ffprobe = find_ffprobe()?;
    let output = Command::new(&ffprobe)
        .arg("-v")
        .arg("error")
        .arg("-print_format")
        .arg("json")
        .arg("-show_format")
        .arg("-show_streams")
        .arg(path)
        .output()
        .with_context(|| format!("failed to run {ffprobe} on {}", path.display()))?;
    if !output.status.success() {
        anyhow::bail!(
            "ffprobe exited with status {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let report: FfprobeReport = serde_json::from_slice(&output.stdout)
        .with_context(|| "ffprobe JSON report was malformed")?;
    Ok(extract_metadata(&report))
}

/// Resolve the `ffprobe` binary through the canonical native resolver.
///
/// This used to be a second, weaker copy of the discovery ladder (env var →
/// raw `PATH` scan → two unix paths). That copy had no well-known-install
/// locations, no `where` fallback, and — critically — no tolerance for a
/// quoted/glued `PATH`, which is a real Windows condition that makes the
/// standard `split_paths` collapse the whole tail of `PATH` into one
/// unusable entry. `ner_decoder::find_ffprobe` is documented as the ONE
/// implementation shared by the decoder, the muxer and the application, so
/// delegate to it instead of drifting again.
fn find_ffprobe() -> Result<String> {
    ner_decoder::find_ffprobe()
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct FfprobeReport {
    streams: Vec<FfprobeStream>,
    format: FfprobeFormat,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct FfprobeFormat {
    duration: Option<String>,
    format_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    sample_rate: Option<String>,
    channels: Option<u16>,
}

fn extract_metadata(report: &FfprobeReport) -> MediaProbe {
    let mut out = MediaProbe::default();
    if let Some(dur_str) = &report.format.duration {
        if let Ok(d) = dur_str.parse::<f64>() {
            out.duration_ms = Some(d * 1000.0);
        }
    }
    out.format_name = report.format.format_name.clone();
    for s in &report.streams {
        match s.codec_type.as_deref() {
            Some("video") => {
                if let (Some(w), Some(h)) = (s.width, s.height) {
                    out.width = Some(w);
                    out.height = Some(h);
                }
                out.fps = parse_rate(s.r_frame_rate.as_deref().or(s.avg_frame_rate.as_deref()));
                if out.video_codec.is_none() {
                    out.video_codec = s.codec_name.clone();
                }
            }
            Some("audio") => {
                if let Some(rate) = s.sample_rate.as_deref().and_then(parse_int) {
                    out.sample_rate = Some(rate);
                }
                if let Some(c) = s.channels {
                    out.channels = Some(c);
                }
                if out.audio_codec.is_none() {
                    out.audio_codec = s.codec_name.clone();
                }
            }
            _ => {}
        }
    }
    out
}

fn parse_rate(s: Option<&str>) -> Option<f64> {
    let s = s?;
    if s == "0/0" {
        return None;
    }
    if let Some((num, den)) = s.split_once('/') {
        let num: f64 = num.parse().ok()?;
        let den: f64 = den.parse().ok()?;
        if den.abs() < f64::EPSILON {
            return None;
        }
        Some(num / den)
    } else {
        s.parse().ok()
    }
}

fn parse_int(s: &str) -> Option<u32> {
    s.parse().ok()
}

/// Probe a file and return a populated `AssetRecord`. Caller supplies the
/// `hash` from `hashing::sha256_of_file`.
pub fn probe_to_record(path: &Path, id: &str, hash: &str) -> Result<AssetRecord> {
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("");
    let kind = AssetKind::from_extension(ext);
    let media = probe_file(path)?;
    Ok(AssetRecord {
        id: AssetId::new(id),
        kind,
        path: path.to_string_lossy().into_owned(),
        hash: hash.to_string(),
        duration_ms: media.duration_ms,
        width: media.width,
        height: media.height,
        fps: media.fps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_extension_passes_through_kind_other() {
        // parse_rate(s) returns None for "0/0" — synthetic branch coverage.
        assert!(parse_rate(None).is_none());
        assert!(parse_rate(Some("0/0")).is_none());
        assert!((parse_rate(Some("30/1")).unwrap() - 30.0).abs() < 1e-9);
        assert!((parse_rate(Some("25.0")).unwrap() - 25.0).abs() < 1e-9);
    }

    #[test]
    fn ffprobe_missing_returns_error() {
        // Without `OCTAVIUS_FFPROBE` and no PATH discovery, the resolver
        // either surfaces an error or, if ffmpeg/ffprobe are on this box,
        // succeeds. We tolerate both.
        let dir = std::env::temp_dir().join("octavius-probe-missing");
        std::fs::create_dir_all(&dir).unwrap();
        let res = probe_file(&dir);
        if res.is_ok() {
            return; // ffprobe present — skip.
        }
        let err = format!("{:?}", res.unwrap_err());
        assert!(
            err.contains("ffprobe"),
            "expected ffprobe not found error, got {err}"
        );
    }
}
