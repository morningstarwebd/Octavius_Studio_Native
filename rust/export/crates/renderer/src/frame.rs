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

use crate::types::RenderedFrame;

/// Colour metadata of the renderer output encoding.
pub const RENDERER_OUTPUT_COLOR: ColorInfo = ColorInfo::SRGB_FULL;

/// Alpha semantics of the renderer output encoding.
pub const RENDERER_OUTPUT_ALPHA: AlphaMode = AlphaMode::Straight;

/// Wrap a [`RenderedFrame`]'s CPU payload as a validated [`CanonicalFrame`].
pub fn rendered_frame_to_canonical(frame: &RenderedFrame) -> Result<CanonicalFrame, FrameError> {
    rendered_frame_into_canonical(RenderedFrame {
        width: frame.width,
        height: frame.height,
        rgba: frame.rgba.clone(),
        texture: None,
        before_texture: None,
        device_generation: None,
    })
}

/// Move a renderer CPU payload into the frame contract without copying its pixels.
/// GPU-only output still requires readback before this boundary can be crossed.
pub fn rendered_frame_into_canonical(frame: RenderedFrame) -> Result<CanonicalFrame, FrameError> {
    let mut descriptor = FrameDescriptor::tight(
        frame.width,
        frame.height,
        PixelFormat::Rgba8,
        RENDERER_OUTPUT_ALPHA,
        RENDERER_OUTPUT_COLOR,
    )?;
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
/// renderer encoding (`Rgba8` straight-alpha sRGB) when needed.
///
/// The returned frame carries no GPU texture (`texture: None`,
/// `device_generation: None`); the GPU presenter uploads the CPU payload.
pub fn rendered_frame_from_canonical(frame: &CanonicalFrame) -> Result<RenderedFrame, FrameError> {
    let compat = frame.to_rgba8_srgb_straight()?;
    Ok(RenderedFrame {
        width: compat.descriptor.width,
        height: compat.descriptor.height,
        rgba: compat.data,
        texture: None,
        before_texture: None,
        device_generation: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rendered(width: u32, height: u32, rgba: Vec<u8>) -> RenderedFrame {
        RenderedFrame {
            width,
            height,
            rgba,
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
