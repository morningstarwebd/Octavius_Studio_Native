//! EO08 bridge: renderer output frame ↔ canonical frame contract.
//!
//! The renderer's production output is `RenderedFrame`: packed RGBA8, sRGB
//! encoded (the GPU writes through `Rgba8UnormSrgb`, the CPU path encodes
//! linear→sRGB), **straight** alpha (both the WGSL `fs_composite` and the CPU
//! `composite_blend` divide by `out_a`), full range, Rec.709 primaries. This
//! module states that explicitly and converts to/from the canonical contract
//! without changing the renderer's internal representation.
//!
//! A `RenderedFrame` whose `rgba` buffer is empty (GPU readback disabled, only
//! `texture` is present) cannot cross into a CPU canonical frame: read the
//! texture back first. The error is a `BufferSizeMismatch`, never a silent
//! empty frame.

use ner_color::frame::{AlphaMode, CanonicalFrame, FrameDescriptor, FrameError, FrameId, FrameTimestamp, PixelFormat, TimeBase};
use ner_color::{ColorInfo, HdrMetadata};
use ner_protocol::rendering_profile::RenderingProfile;

use crate::types::RenderedFrame;

/// Colour metadata of the RGBA8 renderer output encoding.
pub const RENDERER_OUTPUT_COLOR: ColorInfo = ColorInfo::SRGB_FULL;

/// Alpha semantics of the RGBA8 renderer output encoding.
pub const RENDERER_OUTPUT_ALPHA: AlphaMode = AlphaMode::Straight;

/// Colour metadata of the FP16 quality working encoding: linear light,
/// Rec.709 primaries, full range.
pub const RENDERER_FP16_COLOR: ColorInfo = ColorInfo::LINEAR_REC709_FULL;

/// Alpha semantics of the FP16 quality working encoding: premultiplied.
pub const RENDERER_FP16_ALPHA: AlphaMode = AlphaMode::Premultiplied;

/// Wrap a [`RenderedFrame`]'s CPU payload as a validated [`CanonicalFrame`].
pub fn rendered_frame_to_canonical(frame: &RenderedFrame) -> Result<CanonicalFrame, FrameError> {
    rendered_frame_into_canonical(RenderedFrame {
        width: frame.width,
        height: frame.height,
        rgba: frame.rgba.clone(),
        profile: frame.profile,
        texture: None,
        before_texture: None,
        device_generation: None,
    })
}

/// Move a renderer CPU payload into the frame contract without copying its pixels.
///
/// The frame's `profile` decides the canonical descriptor: `Rgba8Fast` maps
/// to RGBA8 sRGB straight, `Rgba16FloatQuality` maps to the canonical working
/// representation (RGBA16F linear premultiplied). GPU-only output still
/// requires readback before this boundary can be crossed.
pub fn rendered_frame_into_canonical(frame: RenderedFrame) -> Result<CanonicalFrame, FrameError> {
    let (format, alpha, color) = match frame.profile {
        RenderingProfile::Rgba8Fast => (
            PixelFormat::Rgba8,
            RENDERER_OUTPUT_ALPHA,
            RENDERER_OUTPUT_COLOR,
        ),
        RenderingProfile::Rgba16FloatQuality => (
            PixelFormat::Rgba16Float,
            RENDERER_FP16_ALPHA,
            RENDERER_FP16_COLOR,
        ),
    };
    let mut descriptor = FrameDescriptor::tight(frame.width, frame.height, format, alpha, color)?;
    descriptor.hdr = HdrMetadata::default();
    CanonicalFrame::new(descriptor, frame.rgba)
}

/// Export boundary with exact-rational timeline time and output-stream identity.
pub fn rendered_frame_into_canonical_at(
    frame: RenderedFrame,
    timeline_frame: u64,
    output_frame: u64,
    fps_num: u32,
    fps_den: u32,
) -> anyhow::Result<CanonicalFrame> {
    let mut canonical = rendered_frame_into_canonical(frame)?;
    canonical.descriptor.timestamp = Some(FrameTimestamp {
        time_base: TimeBase::new(fps_den, fps_num)?,
        pts: i64::try_from(timeline_frame)?,
    });
    canonical.descriptor.frame_id = Some(FrameId(output_frame));
    Ok(canonical)
}

/// Build a CPU [`RenderedFrame`] from a canonical frame, converting to the
/// renderer RGBA8 encoding (`Rgba8` straight-alpha sRGB) when needed.
///
/// The returned frame carries the default [`RenderingProfile::Rgba8Fast`]
/// profile and no GPU texture (`texture: None`, `device_generation: None`);
/// the GPU presenter uploads the CPU payload.
pub fn rendered_frame_from_canonical(frame: &CanonicalFrame) -> Result<RenderedFrame, FrameError> {
    let compat = frame.to_rgba8_srgb_straight()?;
    Ok(RenderedFrame {
        width: compat.descriptor.width,
        height: compat.descriptor.height,
        rgba: compat.data,
        profile: RenderingProfile::Rgba8Fast,
        texture: None,
        before_texture: None,
        device_generation: None,
    })
}

/// Documented CPU boundary conversion to the preview/presenter RGBA8
/// representation (sRGB-encoded, full range, straight alpha).
///
/// A `Rgba8Fast` frame is returned unchanged (no copy). A
/// `Rgba16FloatQuality` frame is un-premultiplied in linear light, sRGB
/// encoded and quantised to 8 bits through [`CanonicalFrame::to_rgba8_srgb_straight`].
/// The returned frame carries [`RenderingProfile::Rgba8Fast`] and no GPU
/// texture; callers with a GPU texture should use the executor's
/// `convert_fp16_for_preview` instead.
pub fn rendered_frame_to_preview_rgba8(
    frame: RenderedFrame,
) -> Result<RenderedFrame, FrameError> {
    if !frame.profile.is_quality() {
        return Ok(frame);
    }
    let canonical = rendered_frame_into_canonical(frame)?;
    rendered_frame_from_canonical(&canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered(width: u32, height: u32, rgba: Vec<u8>) -> RenderedFrame {
        RenderedFrame {
            width,
            height,
            rgba,
            profile: RenderingProfile::Rgba8Fast,
            texture: None,
            before_texture: None,
            device_generation: None,
        }
    }

    #[test]
    fn rendered_frame_roundtrips_byte_for_byte() {
        let pixels = vec![255, 0, 0, 255, 10, 20, 30, 128, 0, 0, 0, 0, 200, 100, 50, 255];
        let source = rendered(2, 2, pixels.clone());
        let canonical = rendered_frame_to_canonical(&source).unwrap();
        assert_eq!(canonical.descriptor.color, ColorInfo::SRGB_FULL);
        assert_eq!(canonical.descriptor.alpha, AlphaMode::Straight);
        assert_eq!(canonical.data, pixels);

        let back = rendered_frame_from_canonical(&canonical).unwrap();
        assert_eq!(back.rgba, pixels);
        assert_eq!((back.width, back.height), (2, 2));
        assert!(back.texture.is_none());
        assert!(back.device_generation.is_none());
    }

    #[test]
    fn owned_renderer_frame_keeps_pixel_allocation() {
        let source = rendered(1, 1, vec![17, 34, 51, 68]);
        let pixels = source.rgba.as_ptr();
        let canonical = rendered_frame_into_canonical(source).unwrap();
        assert_eq!(canonical.data.as_ptr(), pixels);
        assert_eq!(canonical.data, [17, 34, 51, 68]);
    }

    #[test]
    fn export_boundary_keeps_exact_time_and_identity() {
        let frame = rendered(1, 1, vec![1, 2, 3, 255]);
        let canonical = rendered_frame_into_canonical_at(frame, 151, 1, 30_000, 1001).unwrap();
        let timestamp = canonical.descriptor.timestamp.unwrap();
        assert_eq!(timestamp.time_base, TimeBase::new(1001, 30_000).unwrap());
        assert_eq!(timestamp.pts, 151);
        assert_eq!(canonical.descriptor.frame_id, Some(FrameId(1)));
        assert_eq!(canonical.data, [1, 2, 3, 255]);
        assert!(rendered_frame_into_canonical_at(
            rendered(1, 1, vec![1, 2, 3, 255]), 0, 0, 0, 1
        ).is_err());
    }

    #[test]
    fn empty_readback_is_rejected_not_silently_accepted() {
        let source = rendered(4, 4, Vec::new());
        assert_eq!(
            rendered_frame_to_canonical(&source),
            Err(FrameError::BufferSizeMismatch { expected: 64, actual: 0 })
        );
        assert_eq!(
            rendered_frame_into_canonical(source),
            Err(FrameError::BufferSizeMismatch { expected: 64, actual: 0 })
        );
    }

    #[test]
    fn fp16_rendered_frame_crosses_canonical_boundary_as_working() {
        let mut bytes = Vec::new();
        for v in [0.25f32, 0.0, 0.0, 0.5] {
            bytes.extend_from_slice(&ner_color::frame::f32_to_f16(v).to_le_bytes());
        }
        let frame = RenderedFrame {
            width: 1,
            height: 1,
            rgba: bytes.clone(),
            profile: RenderingProfile::Rgba16FloatQuality,
            texture: None,
            before_texture: None,
            device_generation: None,
        };
        assert_eq!(frame.pixel_format(), PixelFormat::Rgba16Float);
        assert_eq!(frame.alpha_mode(), AlphaMode::Premultiplied);
        assert_eq!(frame.color_info(), ColorInfo::LINEAR_REC709_FULL);
        assert_eq!(frame.bytes_per_pixel(), 8);
        assert!(frame.is_fp16());

        let canonical = rendered_frame_into_canonical(frame).unwrap();
        assert_eq!(canonical.descriptor.format, PixelFormat::Rgba16Float);
        assert!(canonical.descriptor.is_canonical_working());
        assert_eq!(canonical.data, bytes);

        let preview = rendered_frame_from_canonical(&canonical).unwrap();
        assert_eq!(preview.profile, RenderingProfile::Rgba8Fast);
        assert_eq!(preview.rgba.len(), 4);
        assert_eq!(preview.pixel_format(), PixelFormat::Rgba8);
    }

    #[test]
    fn preview_boundary_converts_fp16_and_leaves_rgba8_untouched() {
        let rgba8 = rendered(1, 1, vec![1, 2, 3, 255]);
        let same = rendered_frame_to_preview_rgba8(rgba8).unwrap();
        assert_eq!(same.rgba, vec![1, 2, 3, 255]);
        assert_eq!(same.profile, RenderingProfile::Rgba8Fast);

        let mut bytes = Vec::new();
        for v in [0.5f32, 0.0, 0.0, 1.0] {
            bytes.extend_from_slice(&ner_color::frame::f32_to_f16(v).to_le_bytes());
        }
        let fp16 = RenderedFrame {
            width: 1,
            height: 1,
            rgba: bytes,
            profile: RenderingProfile::Rgba16FloatQuality,
            texture: None,
            before_texture: None,
            device_generation: None,
        };
        let preview = rendered_frame_to_preview_rgba8(fp16).unwrap();
        assert_eq!(preview.profile, RenderingProfile::Rgba8Fast);
        assert_eq!(preview.rgba.len(), 4);
        assert!((i32::from(preview.rgba[0]) - 188).abs() <= 2, "{:?}", preview.rgba);
        assert_eq!(preview.rgba[3], 255);
    }

    #[test]
    fn working_canonical_frame_converts_to_renderer_encoding() {
        let source = rendered(1, 1, vec![255, 128, 0, 255]);
        let working = rendered_frame_to_canonical(&source).unwrap().to_working().unwrap();
        let back = rendered_frame_from_canonical(&working).unwrap();
        for k in 0..4 {
            assert!(
                (i32::from(back.rgba[k]) - i32::from(source.rgba[k])).abs() <= 1,
                "channel {k}: got {:?}, expected {:?}",
                back.rgba,
                source.rgba
            );
        }
    }
}
