//! Video encoding primitives for the native export runtime.
//!
//! [`backend`] is the backend-neutral encoder seam; [`capability`] is the one
//! capability model shared by UI, preflight and selection; [`convert`] makes
//! the RGBA→YUV stage explicit and measurable. The legacy
//! [`VideoEncoder`](struct.VideoEncoder.html) below is deliberately unchanged.

pub mod backend;
pub mod capability;
pub mod convert;

use anyhow::Result;
use tracing::debug;

/// A raw RGBA frame stored in memory.
#[derive(Debug, Clone)]
pub struct EncodedChunk {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub pts: u64,
}

/// Software video encoder that stores frames in memory as RGBA.
///
/// Frames are written to disk as PNGs during the muxing phase,
/// then combined into MP4 via ffmpeg CLI.
pub struct VideoEncoder {
    width: u32,
    height: u32,
    /// Exact frame rate (EA-02), canonicalized num/den.
    fps_num: u32,
    fps_den: u32,
    frames: Vec<EncodedChunk>,
}

impl VideoEncoder {
    pub fn new(width: u32, height: u32, fps: u32) -> Self {
        Self::new_with_frame_rate(width, height, fps.max(1), 1)
    }

    /// Exact-rational frame rate constructor (EA-02).
    pub fn new_with_frame_rate(width: u32, height: u32, fps_num: u32, fps_den: u32) -> Self {
        let (fps_num, fps_den) = if fps_num == 0 || fps_den == 0 {
            (30, 1)
        } else {
            let g = gcd_u32(fps_num, fps_den);
            (fps_num / g, fps_den / g)
        };
        Self {
            width,
            height,
            fps_num,
            fps_den,
            frames: Vec::new(),
        }
    }

    /// Store a single RGBA frame for later muxing.
    pub fn encode_frame(&mut self, rgba: &[u8], pts: u64) -> Result<()> {
        let expected_size = (self.width * self.height * 4) as usize;
        if rgba.len() < expected_size {
            anyhow::bail!(
                "RGBA buffer too small: expected {} bytes, got {}",
                expected_size,
                rgba.len()
            );
        }

        // SUBSYSTEM PROBE: Encoder ENTER (first frame only, uses frame count not pts)
        if self.frames.is_empty() {
            tracing::info!("[DIAG] frame=0 ENCODER ENTER");
        }

        self.frames.push(EncodedChunk {
            rgba: rgba.to_vec(),
            width: self.width,
            height: self.height,
            pts,
        });

        // Stage 14: Encoder frame log (diag)
        if std::env::var("EXPORT_DIAG")
            .map(|v| v == "1")
            .unwrap_or(false)
        {
            tracing::info!(
                "[ENCODER] Frame {} stored\n  Resolution: {}x{}\n  PTS: {}ms\n  Status: OK",
                pts,
                self.width,
                self.height,
                pts,
            );
        }

        // SUBSYSTEM PROBE: Encoder EXIT (first frame only)
        if self.frames.len() == 1 {
            tracing::info!("[DIAG] frame=0 ENCODER EXIT success=true");
        }

        debug!("Stored frame pts={}", pts);
        Ok(())
    }

    /// Get all stored frames.
    pub fn frames(&self) -> &[EncodedChunk] {
        &self.frames
    }

    /// Take all stored frames (consumes them).
    pub fn take_frames(&mut self) -> Vec<EncodedChunk> {
        std::mem::take(&mut self.frames)
    }

    /// Get the number of stored frames.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Legacy integer frame rate (rounded). Prefer `fps_num`/`fps_den`.
    pub fn fps(&self) -> u32 {
        ((self.fps_num as f64 / self.fps_den.max(1) as f64).round().max(1.0)) as u32
    }

    /// Exact rational frame rate numerator (EA-02).
    pub fn fps_num(&self) -> u32 {
        self.fps_num
    }

    /// Exact rational frame rate denominator (EA-02).
    pub fn fps_den(&self) -> u32 {
        self.fps_den
    }
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    if a == 0 { 1 } else { a }
}
