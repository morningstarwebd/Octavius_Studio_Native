//! Thumbnail and waveform peak generation.

use std::path::Path;

#[derive(Debug, Clone)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WaveformPeaks {
    pub peaks: Vec<f32>,
    pub duration_ms: f64,
}

/// Generate a thumbnail via bundled `ffmpeg` or `image` crate fallback.
pub fn generate_thumbnail(_source: &Path, _max_size: u32) -> Option<Thumbnail> {
    // Full implementation uses ffmpeg ` -ss 0 -i input -frames:v 1 -vf scale=...`
    // and decodes the PNG output. Stub for M2 — returns None, caller falls back
    // to placeholder. Real impl ships in M2 final pass once ffmpeg-next feature lands.
    None
}

pub fn generate_waveform(_source: &Path) -> Option<WaveformPeaks> {
    None
}
