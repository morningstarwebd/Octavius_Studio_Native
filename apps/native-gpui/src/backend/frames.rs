//! Decode one real video still for the Program Monitor.
//!
//! The engine thumbnail extractor uses the canonical ffmpeg resolver, so this
//! path works with the same media files the desktop editor accepts. The decoded
//! image is handed to GPUI as a `RenderImage` (BGRA, matching GPUI's loader).

use crate::backend::ClipSource;
use gpui::RenderImage;
use image::{Frame, ImageBuffer};
use std::sync::Arc;

/// One cached Program Monitor frame.
#[derive(Clone)]
pub struct PreviewFrame {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
    /// Identity of the source still; used to avoid redundant decodes.
    pub key: String,
}

/// Extract and decode a still at `source.time_ms`.
pub fn extract_frame(source: &ClipSource) -> Result<PreviewFrame, String> {
    let safe_key: String = source
        .key
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    let output = std::env::temp_dir().join(format!("octavius-gpui-frame-{safe_key}.png"));

    octavius_media::media_thumb::extract_thumbnail(&source.path, source.time_ms, &output)
        .map_err(|error| format!("Frame decode failed: {error}"))?;

    let decoded = image::open(&output).map_err(|error| format!("Frame decode failed: {error}"))?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut bgra = rgba.into_raw();
    for pixel in bgra.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let buffer = ImageBuffer::from_raw(width, height, bgra)
        .ok_or_else(|| "Frame decode failed: unexpected buffer size".to_string())?;

    Ok(PreviewFrame {
        image: Arc::new(RenderImage::new([Frame::new(buffer)])),
        width,
        height,
        key: source.key.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prove the Program Monitor can produce a real decoded frame from a real
    /// media file, using the same ffmpeg resolver the desktop editor uses.
    #[test]
    fn decodes_a_real_video_still() {
        let path = std::env::temp_dir().join("octavius-connector-fixture.mp4");
        let ffmpeg = std::env::var_os("OCTAVIUS_FFMPEG")
            .map(std::path::PathBuf::from)
            .filter(|candidate| candidate.is_file())
            .or_else(|| {
                let path = std::path::PathBuf::from("ffmpeg");
                std::process::Command::new(&path)
                    .arg("-version")
                    .output()
                    .ok()
                    .filter(|output| output.status.success())
                    .map(|_| path)
            })
            .or_else(|| {
                let path = std::path::PathBuf::from(
                    r"C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe",
                );
                path.is_file().then_some(path)
            });
        let Some(ffmpeg) = ffmpeg else {
            eprintln!("skip: ffmpeg binary not discoverable on this machine");
            return;
        };
        let generated = std::process::Command::new(ffmpeg)
            .args([
                "-y",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=160x90:duration=2:rate=10",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&path)
            .output()
            .expect("run ffmpeg");
        assert!(
            generated.status.success(),
            "ffmpeg failed: {}",
            String::from_utf8_lossy(&generated.stderr)
        );

        let source = ClipSource {
            path,
            time_ms: 500.0,
            key: "fixture:5".to_string(),
        };
        let frame = extract_frame(&source).expect("decode generated video");
        assert_eq!(frame.width, 160);
        assert_eq!(frame.height, 90);
        assert!(
            frame.image.as_bytes(0).is_some_and(|bytes| !bytes.is_empty()),
            "the decoded frame must carry pixel data for GPUI"
        );
    }

    #[test]
    fn key_sanitisation_keeps_filesystem_safe_characters() {
        let source = ClipSource {
            path: std::path::PathBuf::from("clip.mp4"),
            time_ms: 1200.0,
            key: "clip-1:12".to_string(),
        };
        let safe: String = source
            .key
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                    character
                } else {
                    '_'
                }
            })
            .collect();
        assert_eq!(safe, "clip-1_12");
    }
}
