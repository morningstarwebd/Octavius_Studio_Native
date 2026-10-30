//! Where the recording sits on the canvas: the media affine and the frame rect.
//!
//! Split out of `plan.rs` so no source file in this module exceeds the project's
//! 400-line limit; the two halves answer different questions. This one maps
//! footage and stage coordinates onto canvas pixels and never looks at the
//! cursor; `super::plan` turns those maps into a paint list.
//!
//! ```text
//! canvas = Media(clip.transform) ∘ footage
//! canvas = Media(clip.transform) ∘ (stage rect * src / stage)
//! ```
//!
//! `clip.transform` already carries the camera because the evaluation folded it in
//! (`compose_camera_into_transform`), which is why neither half can apply
//! `recording.camera` a second time.

use crate::*;
use ner_evaluation::recordly::EvaluatedScreenRecording;
use vendor::geom::{Affine, Vec2};

use super::frame::{compute_recording_frame, FrameClip, FrameRect};

/// The footage→canvas affine the media composite rasterises with.
///
/// `composite_clip` (`timeline/composite/media.rs`) walks the destination in
/// source space with the *inverse* map; this is the same similarity read
/// forward, transcribed from that loop line for line:
///
/// ```text
/// eff    = |scale| * raster_s
/// pivot  = anchor * src_box
/// canvas = (t.xy + pivot * raster_s) + Rot(t.rotate) * (eff * (footage - pivot))
/// ```
///
/// It already carries the camera, because the evaluation folded it in
/// (`compose_camera_into_transform`) — the one reason the overlay can never
/// apply `recording.camera` a second time.
pub(crate) fn media_affine(
    clip: &EvaluatedClip,
    src_w: u32,
    src_h: u32,
    raster_s: f64,
) -> Option<Affine> {
    let src_box_w = f64::from(src_w);
    let src_box_h = f64::from(src_h);
    if src_box_w <= 0.0 || src_box_h <= 0.0 || !raster_s.is_finite() || raster_s <= 0.0 {
        return None;
    }
    let t = &clip.transform;
    let abs_sx = t.scale_x.abs().max(0.0001);
    let abs_sy = t.scale_y.abs().max(0.0001);
    if !abs_sx.is_finite() || !abs_sy.is_finite() {
        return None;
    }
    let pivot = Vec2::new(t.anchor_x * src_box_w, t.anchor_y * src_box_h);
    Some(Affine::motion(
        Vec2::new(t.x + pivot.x * raster_s, t.y + pivot.y * raster_s),
        Vec2::new(abs_sx * raster_s, abs_sy * raster_s),
        t.rotate,
        pivot,
    ))
}

/// Where the frame rect lands on the canvas, plus the scale that put it there.
pub(crate) struct FramePlacement {
    pub(crate) frame: FrameClip,
    /// Canvas px per stage px — what the blur overscan and the shadow's offset
    /// and spread are multiplied by, since both are authored in stage units.
    pub(crate) per_stage: f64,
}

/// The frame rect of the recording in canvas pixels — the box the preview cuts
/// the backdrop against and rounds the footage with.
///
/// The geometry is authored in stage px, where the content box (the whole source
/// rendered into the stage) is the stage rect, so one stage px is
/// `src_w / stage_width` footage px carried through [`media_affine`]. `None` for
/// a rotated, mirrored or degenerate map: the corner field of a rounded rect
/// cannot be painted through one without resampling it.
pub(crate) fn canvas_frame(
    clip: &EvaluatedClip,
    recording: &EvaluatedScreenRecording,
    src_w: u32,
    src_h: u32,
    raster_s: f64,
) -> Option<FramePlacement> {
    let media = media_affine(clip, src_w, src_h, raster_s)?;
    if media.b != 0.0 || media.c != 0.0 || media.a <= 0.0 || media.d <= 0.0 {
        return None;
    }
    let geometry = &recording.geometry;
    if !geometry.is_usable() {
        return None;
    }
    let per_stage_x = media.a * f64::from(src_w) / geometry.stage_width;
    let per_stage_y = media.d * f64::from(src_h) / geometry.stage_height;
    if !per_stage_x.is_finite()
        || !per_stage_y.is_finite()
        || per_stage_x <= 0.0
        || per_stage_y <= 0.0
    {
        return None;
    }
    let layout = compute_recording_frame(
        geometry,
        &recording.appearance.crop_region,
        geometry.stage_width,
        geometry.stage_height,
        recording.appearance.border_radius,
    );
    let rect = layout.frame;
    Some(FramePlacement {
        frame: FrameClip::new(FrameRect {
            x: rect.x * per_stage_x + media.e,
            y: rect.y * per_stage_y + media.f,
            width: rect.width * per_stage_x,
            height: rect.height * per_stage_y,
            radius: rect.radius * per_stage_x.min(per_stage_y),
        }),
        per_stage: per_stage_x.min(per_stage_y),
    })
}

/// `frame.content` carried into footage pixels, ready to fold into the media
/// composite's own inverse map.
///
/// The preview nests a stage-sized content div between the camera and the
/// footage (`screen-recording-layer.tsx`), and `computeRecordingFrame().content`
/// re-places that stage box so a padded or cropped recording fills its frame.
/// The evaluation folds only the camera into `clip.transform`, so the
/// similarity is undone *inside* the media sampling loop instead of building a
/// second transform: with one stage px equal to `src / stage` footage px, the
/// stage translation converts per axis and the scale is shared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ContentFold {
    pub(crate) scale: f64,
    pub(crate) translate_x: f64,
    pub(crate) translate_y: f64,
}

/// `Some` only when the frame really moves the footage. An identity map — the
/// whole stage at full crop — returns `None`, so ordinary recordings keep the
/// byte-identical composite path.
pub(crate) fn content_fold(
    recording: &EvaluatedScreenRecording,
    src_w: u32,
    src_h: u32,
) -> Option<ContentFold> {
    let geometry = &recording.geometry;
    if !geometry.is_usable() || src_w == 0 || src_h == 0 {
        return None;
    }
    let layout = compute_recording_frame(
        geometry,
        &recording.appearance.crop_region,
        geometry.stage_width,
        geometry.stage_height,
        recording.appearance.border_radius,
    );
    if layout.is_identity {
        return None;
    }
    let scale = layout.content.scale;
    let translate_x = layout.content.translate_x * f64::from(src_w) / geometry.stage_width;
    let translate_y = layout.content.translate_y * f64::from(src_h) / geometry.stage_height;
    if !(scale.is_finite() && scale > 0.0 && translate_x.is_finite() && translate_y.is_finite()) {
        return None;
    }
    Some(ContentFold {
        scale,
        translate_x,
        translate_y,
    })
}

/// The clip's own crop as fractions of the source box — the kept rect the media
/// composite samples, and therefore the rect the overlay's coordinates are
/// normalised against.
pub(crate) fn crop_fractions(clip: &EvaluatedClip) -> (f64, f64, f64, f64) {
    match clip.crop.as_ref() {
        Some(crop) => (crop.left, crop.top, crop.right, crop.bottom),
        None => (0.0, 0.0, 0.0, 0.0),
    }
}
