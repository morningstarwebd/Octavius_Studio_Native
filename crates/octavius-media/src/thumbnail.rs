//! Real thumbnail + waveform-peak + proxy generation — via the bundled
//! FFmpeg (same resolution rules as playback/export). No browser decode
//! paths.

use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WaveformPeaks {
    /// Normalized abs-peak per bucket, 0..1.
    pub peaks: Vec<f32>,
    pub duration_ms: f64,
}

/// Locate the bundled ffmpeg — delegates to the canonical single resolver
/// in `ner-decoder` (env override → next-to-exe → PATH scan → unix → where).
pub fn find_ffmpeg() -> Option<PathBuf> {
    ner_decoder::find_ffmpeg().ok().map(PathBuf::from)
}

/// Extract one frame at `time_ms`, scaled to fit `max_size` (longest edge).
pub fn generate_thumbnail(source: &Path, time_ms: f64, max_size: u32) -> Option<Thumbnail> {
    let ffmpeg = find_ffmpeg()?;
    let out = std::process::Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &format!("{:.3}", time_ms / 1000.0),
            "-i",
            &source.display().to_string(),
            "-frames:v",
            "1",
            "-vf",
            &format!("scale={m}:{m}:force_original_aspect_ratio=decrease:force_divisible_by=2", m = max_size),
            "-f",
            "image2pipe",
            "-c:v",
            "png",
            "pipe:1",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    let img = image::load_from_memory(&out.stdout).ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(Thumbnail { width: w, height: h, rgba: rgba.into_raw() })
}

/// Compute per-bucket abs-peak data for waveform display. Decodes the audio
/// stream to f32 mono at ~200 buckets via `pcm_f32le` pipe + a cheap
/// downsample.
pub fn generate_waveform(source: &Path, buckets: usize, duration_ms_hint: Option<f64>) -> Option<WaveformPeaks> {
    let ffmpeg = find_ffmpeg()?;
    let mut child = std::process::Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &source.display().to_string(),
            "-vn",
            "-f",
            "f32le",
            "-ac",
            "1",
            "-ar",
            "8000",
            "pipe:1",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut buf: Vec<u8> = Vec::with_capacity(1 << 20);
    child.stdout.as_mut()?.read_to_end(&mut buf).ok()?;
    let _ = child.wait();
    let samples: Vec<f32> = buf
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if samples.is_empty() {
        return None;
    }
    let n = samples.len();
    let bucket = n.div_ceil(buckets.max(1));
    let mut peaks = Vec::with_capacity(n / bucket + 1);
    for chunk in samples.chunks(bucket) {
        let p = chunk.iter().fold(0f32, |m, s| m.max(s.abs()));
        peaks.push(p.min(1.0));
    }
    let duration_ms = duration_ms_hint.unwrap_or((n as f64 / 8000.0) * 1000.0);
    Some(WaveformPeaks { peaks, duration_ms })
}

/// Transcode a lower-resolution proxy for smooth scrubbing on heavy media.
/// Mirrors the preview-tier spec (`media-storage-analysis.md`): scale the
/// longest edge to `max_size`, faststart MP4, one-keyframe-per-second GOP.
pub fn generate_proxy(source: &Path, target: &Path, max_size: u32) -> anyhow::Result<()> {
    let ffmpeg = find_ffmpeg().ok_or_else(|| anyhow::anyhow!("ffmpeg not found for proxy encode"))?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let status = std::process::Command::new(ffmpeg)
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &source.display().to_string(),
            "-vf",
            &format!("scale={m}:{m}:force_original_aspect_ratio=decrease:force_divisible_by=2", m = max_size),
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "26",
            "-g",
            "60",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-movflags",
            "+faststart",
        ])
        .arg(target)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()?
        .wait_with_output()?;
    anyhow::ensure!(status.status.success(), "ffmpeg proxy encode failed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ffmpeg_available() -> bool {
        find_ffmpeg().is_some()
    }

    #[test]
    fn thumbnail_and_waveform_from_generated_media() {
        if !ffmpeg_available() {
            eprintln!("skipping: ffmpeg not available");
            return;
        }
        let dir = std::env::temp_dir().join("octavius-thumb-test");
        let _ = std::fs::create_dir_all(&dir);
        // Generate a 2-second test clip with audio using lavfi.
        let src = dir.join("src.mp4");
        let ffmpeg = find_ffmpeg().unwrap();
        let st = std::process::Command::new(&ffmpeg)
            .args([
                "-y", "-hide_banner", "-loglevel", "error",
                "-f", "lavfi", "-i", "testsrc2=size=320x240:rate=30:duration=2",
                "-f", "lavfi", "-i", "sine=frequency=440:duration=2",
                "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest",
            ])
            .arg(&src)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(st.success(), "lavfi source generation failed");

        let thumb = generate_thumbnail(&src, 500.0, 160).expect("thumbnail");
        assert!(thumb.width > 0 && thumb.height > 0);
        assert_eq!(thumb.rgba.len(), (thumb.width * thumb.height * 4) as usize);
        // testsrc2 at t=0.5s is colorful — not uniform black.
        let uniq = {
            let mut seen = std::collections::HashSet::new();
            for px in thumb.rgba.chunks(4).take(4096) {
                seen.insert([px[0], px[1], px[2]]);
                if seen.len() > 8 {
                    break;
                }
            }
            seen.len()
        };
        assert!(uniq > 8, "thumbnail should contain varied pixels, got {uniq} unique");

        let wf = generate_waveform(&src, 100, None).expect("waveform");
        assert!(!wf.peaks.is_empty());
        assert!(wf.peaks.iter().any(|p| *p > 0.05), "sine tone must produce peaks");

        // Proxy: half-res transcode, then probe it.
        let proxy = dir.join("proxy.mp4");
        generate_proxy(&src, &proxy, 160).expect("proxy");
        assert!(proxy.metadata().unwrap().len() > 1000);
    }
}
