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
        // EXACT length (Phase 6): accepting an oversized (e.g. row-padded)
        // buffer and prefix-truncating it silently skews every following
        // row. A pitched producer must strip to tight rows before this
        // boundary; anything else is a loud geometry error, never a guess.
        if rgba.len() != expected_size {
            anyhow::bail!(
                "RGBA buffer size mismatch: expected {} bytes, got {} (exact length required)",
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

    /// Store a canonical frame for later muxing (EO08).
    ///
    /// The encoder consumes the renderer compatibility encoding (`Rgba8`,
    /// sRGB-encoded, straight alpha, full range). Any other canonical frame is
    /// converted through the canonical working representation first — the
    /// conversion is explicit and never guesses a colour transform. Frame
    /// dimensions must match the encoder configuration.
    pub fn encode_canonical_frame(
        &mut self,
        frame: &ner_color::frame::CanonicalFrame,
        pts: u64,
    ) -> Result<()> {
        // The production renderer already emits the compatibility encoding.
        // Keep that path byte-exact and avoid an intermediate full-frame copy.
        if frame.descriptor.is_renderer_rgba8() {
            frame.descriptor.validate()?;
            if frame.data.len() != frame.descriptor.expected_len()? {
                anyhow::bail!("canonical frame buffer length does not match descriptor");
            }
            if frame.descriptor.stride as usize != frame.descriptor.row_bytes() {
                anyhow::bail!("canonical renderer input must be tightly packed");
            }
            if frame.width() != self.width || frame.height() != self.height {
                anyhow::bail!(
                    "canonical frame is {}x{}, encoder is {}x{}",
                    frame.width(), frame.height(), self.width, self.height
                );
            }
            return self.encode_frame(&frame.data, pts);
        }
        let compat = frame
            .to_rgba8_srgb_straight()
            .map_err(|e| anyhow::anyhow!("canonical frame rejected: {e}"))?;
        if compat.descriptor.width != self.width || compat.descriptor.height != self.height {
            anyhow::bail!(
                "canonical frame is {}x{}, encoder is {}x{}",
                compat.descriptor.width,
                compat.descriptor.height,
                self.width,
                self.height
            );
        }
        self.encode_frame(&compat.data, pts)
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

#[cfg(test)]
mod canonical_frame_tests {
    use super::*;
    use ner_color::frame::{AlphaMode, CanonicalFrame, FrameDescriptor, PixelFormat};
    use ner_color::ColorInfo;

    fn rgba8(width: u32, height: u32, data: Vec<u8>) -> CanonicalFrame {
        let d = FrameDescriptor::tight(width, height, PixelFormat::Rgba8, AlphaMode::Straight, ColorInfo::SRGB_FULL).unwrap();
        CanonicalFrame::new(d, data).unwrap()
    }

    #[test]
    fn canonical_renderer_encoding_is_stored_byte_for_byte() {
        let pixels = vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
        let mut enc = VideoEncoder::new(2, 2, 30);
        enc.encode_canonical_frame(&rgba8(2, 2, pixels.clone()), 0).unwrap();
        assert_eq!(enc.frame_count(), 1);
        assert_eq!(enc.frames()[0].rgba, pixels);
        assert_eq!(enc.frames()[0].pts, 0);
    }

    #[test]
    fn canonical_working_frame_is_converted_before_storing() {
        let source = rgba8(1, 1, vec![255, 128, 0, 255]);
        let working = source.to_working().unwrap();
        // Wave 2C-3: the renderer/canonical path preserves FP16 working data;
        // the encoder is the explicit RGBA8 delivery conversion boundary.
        assert_eq!(working.descriptor.format, PixelFormat::Rgba16Float);
        let mut enc = VideoEncoder::new(1, 1, 30);
        enc.encode_canonical_frame(&working, 40).unwrap();
        let stored = &enc.frames()[0];
        for k in 0..4 {
            assert!((i32::from(stored.rgba[k]) - i32::from(source.data[k])).abs() <= 1);
        }
        assert_eq!(stored.pts, 40);
    }

    #[test]
    fn canonical_dimension_mismatch_is_rejected() {
        let mut enc = VideoEncoder::new(2, 2, 30);
        let wrong = rgba8(1, 1, vec![0, 0, 0, 255]);
        let err = enc.encode_canonical_frame(&wrong, 0).unwrap_err().to_string();
        assert!(err.contains("1x1"), "{err}");
        assert_eq!(enc.frame_count(), 0);
    }

    #[test]
    fn padded_renderer_input_is_rejected_before_encoding() {
        let mut frame = rgba8(1, 1, vec![1, 2, 3, 4]);
        frame.descriptor.stride = 8;
        frame.data.extend_from_slice(&[0; 4]);
        let mut enc = VideoEncoder::new(1, 1, 30);
        let err = enc.encode_canonical_frame(&frame, 0).unwrap_err().to_string();
        assert!(err.contains("tightly packed"), "{err}");
        assert_eq!(enc.frame_count(), 0);
    }

    #[test]
    fn oversized_frame_is_rejected_not_prefix_truncated() {
        // A row-padded buffer at a pitch-aligned width is LONGER than the
        // tight frame. Prefix acceptance would skew the picture; exact
        // admission rejects it before anything is stored.
        let mut enc = VideoEncoder::new(2, 2, 30);
        let err = enc.encode_frame(&vec![7u8; 17], 0).unwrap_err().to_string();
        assert!(err.contains("expected 16 bytes, got 17"), "{err}");
        assert_eq!(enc.frame_count(), 0);
    }
}
