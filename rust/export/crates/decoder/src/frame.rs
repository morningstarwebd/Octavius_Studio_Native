//! EO08 bridge: decoder transport frame → canonical frame contract.
//!
//! Every decoder backend (FFmpeg `-f rawvideo -pix_fmt rgba`, GStreamer
//! appsink RGBA, image/still providers, prefetch and the streaming process
//! parser) hands the renderer the same transport: packed RGBA8, full range,
//! opaque. This module states that transport explicitly as a
//! [`CanonicalFrame`] so the renderer never has to infer the format from a
//! byte count.
//!
//! Colour metadata (EO08 increment 2b): the FFmpeg and GStreamer backends
//! perform YUV→RGB with the source matrix and range inside the backend
//! process and emit full-range gamma-encoded RGB8, leaving the source
//! transfer function and primaries unapplied/unconverted. Each provider
//! captures the source tags at open and exposes the complete record through
//! [`crate::FrameProvider::decoded_color`]; pass that record to
//! [`video_frame_to_canonical_with_color`] so the descriptor carries the
//! source interpretation (with any assumed fallback flagged in
//! [`DecodedColorMetadata::assumptions`]). [`video_frame_to_canonical`] and
//! [`DECODER_TRANSPORT_COLOR`] remain the explicit fallback for a producer
//! with no captured metadata: sRGB full range, every non-range field flagged
//! as an assumption.

use ner_color::frame::{
    AlphaMode, CanonicalFrame, FrameDescriptor, FrameError, FrameTimestamp, PixelFormat, TimeBase,
};
use ner_color::source::DecodedColorMetadata;
use ner_color::{ColorInfo, HdrMetadata};

use crate::types::VideoFrame;

/// Fallback colour metadata of the RGBA8 decoder transport when a producer
/// has no captured source metadata. Providers with a probed source expose
/// their real metadata through [`crate::FrameProvider::decoded_color`].
pub const DECODER_TRANSPORT_COLOR: ColorInfo = ColorInfo::SRGB_FULL;

/// Alpha semantics of the RGBA8 decoder transport: decoded video and stills
/// are opaque; the stored alpha channel is not a matte.
pub const DECODER_TRANSPORT_ALPHA: AlphaMode = AlphaMode::Opaque;

/// Wrap a decoder [`VideoFrame`] as a validated [`CanonicalFrame`] using the
/// fallback transport colour metadata ([`DECODER_TRANSPORT_COLOR`]).
///
/// Callers must reject synthetic placeholders (the `synthetic` flag) before
/// calling this: a synthetic frame carries no decoded pixels and is not a
/// frame-contract input. Layout errors (zero dimensions, wrong byte count)
/// become [`FrameError`]s; the existing [`crate::types::frame_payload_problem`]
/// check stays authoritative for decoder diagnostics.
pub fn video_frame_to_canonical(frame: &VideoFrame) -> Result<CanonicalFrame, FrameError> {
    video_frame_to_canonical_with_color(frame, &DecodedColorMetadata::transport_default())
}

/// Wrap a decoder [`VideoFrame`] as a validated [`CanonicalFrame`] carrying
/// the provider's captured colour metadata.
///
/// The descriptor's `ColorInfo` is `color.color` — the interpretation of the
/// decoded RGBA8 pixels established by the backend measurement record. The
/// record's `assumptions` stay on the caller's side (the canonical frame
/// contract itself is unchanged); HDR static metadata is not probed and stays
/// at its default.
pub fn video_frame_to_canonical_with_color(
    frame: &VideoFrame,
    color: &DecodedColorMetadata,
) -> Result<CanonicalFrame, FrameError> {
    let mut descriptor = FrameDescriptor::tight(
        frame.width,
        frame.height,
        PixelFormat::Rgba8,
        DECODER_TRANSPORT_ALPHA,
        color.color,
    )?;
    descriptor.hdr = HdrMetadata::default();
    if frame.pts_ms.is_finite() {
        let micros = (frame.pts_ms * 1000.0).round();
        if micros >= i64::MIN as f64 && micros <= i64::MAX as f64 {
            descriptor.timestamp = Some(FrameTimestamp {
                time_base: TimeBase::MICROSECONDS,
                pts: micros as i64,
            });
        }
    }
    CanonicalFrame::new(descriptor, frame.data.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video_frame(width: u32, height: u32, data: Vec<u8>, pts_ms: f64) -> VideoFrame {
        VideoFrame {
            width,
            height,
            data,
            pts_ms,
            synthetic: false,
        }
    }

    #[test]
    fn transport_frame_becomes_canonical_rgba8() {
        let vf = video_frame(2, 1, vec![255, 0, 0, 255, 0, 0, 0, 0], 33.333);
        let frame = video_frame_to_canonical(&vf).unwrap();
        assert_eq!(frame.descriptor.format, PixelFormat::Rgba8);
        assert_eq!(frame.descriptor.alpha, AlphaMode::Opaque);
        assert_eq!(frame.descriptor.color, ColorInfo::SRGB_FULL);
        assert_eq!(frame.descriptor.stride, 8);
        assert_eq!(frame.data, vf.data);
        let ts = frame.descriptor.timestamp.unwrap();
        assert_eq!(ts.time_base, TimeBase::MICROSECONDS);
        assert_eq!(ts.pts, 33_333);
    }

    #[test]
    fn transport_conversion_rejects_bad_payload() {
        let empty = video_frame(0, 2, vec![], 0.0);
        assert_eq!(video_frame_to_canonical(&empty), Err(FrameError::ZeroWidth));
        let short = video_frame(2, 2, vec![0u8; 12], 0.0);
        assert!(matches!(
            video_frame_to_canonical(&short),
            Err(FrameError::BufferSizeMismatch { expected: 16, actual: 12 })
        ));
    }

    #[test]
    fn transport_frame_converts_to_working_linear() {
        let vf = video_frame(1, 1, vec![255, 255, 255, 255], 0.0);
        let working = video_frame_to_canonical(&vf).unwrap().to_working().unwrap();
        assert!(working.descriptor.is_canonical_working());
        assert_eq!(working.data.len(), 8);
    }

    #[test]
    fn canonical_descriptor_carries_propagated_source_colour() {
        use ner_color::source::{ConversionBackend, ConversionChoice, SourceColorMetadata};
        use ner_color::{Matrix, Primaries, Range, Transfer};

        // BT.2020 / PQ limited-range source decoded by FFmpeg.
        let source = SourceColorMetadata::from_raw_tags(
            Some("tv"),
            Some("bt2020nc"),
            Some("smpte2084"),
            Some("bt2020"),
        );
        let color = DecodedColorMetadata::backend_converted(source, ConversionBackend::FfmpegSwscale);
        let vf = video_frame(2, 1, vec![10, 20, 30, 255, 40, 50, 60, 255], 0.0);
        let frame = video_frame_to_canonical_with_color(&vf, &color).unwrap();
        assert_eq!(frame.descriptor.format, PixelFormat::Rgba8);
        assert_eq!(frame.descriptor.alpha, AlphaMode::Opaque);
        assert_eq!(frame.descriptor.color.primaries, Primaries::Bt2020);
        assert_eq!(frame.descriptor.color.transfer, Transfer::Pq);
        assert_eq!(frame.descriptor.color.range, Range::Full);
        // The matrix applied by the backend is recorded on the conversion,
        // not on the RGB frame descriptor.
        assert_eq!(frame.descriptor.color.matrix, Matrix::Bt709);
        assert_eq!(
            color.conversion.matrix,
            ConversionChoice::SourceTag(Matrix::Bt2020Ncl)
        );
        assert_eq!(color.conversion.range, ConversionChoice::SourceTag(Range::Limited));
        assert!(color.assumptions.none());
        assert_eq!(frame.data, vf.data);
    }

    #[test]
    fn default_bridge_keeps_explicit_srgb_fallback() {
        let vf = video_frame(1, 1, vec![1, 2, 3, 255], 0.0);
        let frame = video_frame_to_canonical(&vf).unwrap();
        assert_eq!(frame.descriptor.color, ColorInfo::SRGB_FULL);
        let fallback = DecodedColorMetadata::transport_default();
        assert_eq!(fallback.color, DECODER_TRANSPORT_COLOR);
        assert!(fallback.assumptions.transfer_assumed_srgb);
        assert!(fallback.assumptions.primaries_assumed_rec709);
    }
}
