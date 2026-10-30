//! The recording frame layout: where the footage sits inside the stage, what
//! cuts it, and how much of the backdrop is drawn.
//!
//! Rust mirror of the Octavius-side behaviour contract
//! `apps/editor-ui/src/features/editor/recordly/frame.ts`
//! (`computeRecordingFrame`, `resolveFrameShadow`, `resolveBackgroundBlur`).
//! The preview composites the DOM from those numbers, so the native renderer
//! derives the identical ones from the identical inputs
//! (`EvaluatedScreenRecording::geometry` plus the appearance settings the
//! evaluation carries) and never re-implements the padded layout: the geometry
//! stays the single authority it already is in `ner_evaluation::recordly`.
//!
//! All lengths here are in **stage (project) pixels** — the space the evaluated
//! geometry and the camera live in. `Prep` multiplies them by the clip's raster
//! factor to get canvas pixels (`apply_raster_scale` never touches
//! `clip.recordly`, so the recording's own numbers cannot already be scaled).

use super::geometry::edge_coverage;
use ner_evaluation::recordly::{scale_preview_border_radius, CameraGeometry, CropRegion};

/// `EFFECT_REFERENCE_WIDTH` — the authored unit of `backgroundBlur`.
const EFFECT_REFERENCE_WIDTH: f64 = 640.0;

/// `finite(value, fallback)`: non-finite authored values must never reach the
/// paint path, so they fall back exactly like the preview's helper.
fn finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

/// `nonNegative`: the scene-effect clamps of the same module.
fn non_negative(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// The rect the footage and the cursor are clipped to, in stage px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Corner radius in px (`radiusPx`).
    pub radius: f64,
}

/// `content` — the stage-space similarity that maps the content box (the whole
/// source rendered into the stage) onto the frame rect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ContentMap {
    pub scale: f64,
    pub translate_x: f64,
    pub translate_y: f64,
}

impl ContentMap {
    pub(crate) const IDENTITY: ContentMap = ContentMap {
        scale: 1.0,
        translate_x: 0.0,
        translate_y: 0.0,
    };
}

/// `RecordingFrameLayout`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameLayout {
    pub frame: FrameRect,
    pub content: ContentMap,
    /// `isIdentity` — nothing is padded or cropped, so ordinary clips never move.
    pub is_identity: bool,
}

/// `clampCrop` — the frame module's own clamp (width/height first, then the
/// origin inside what the size leaves), not the evaluator's `normalizeCropRegion`.
fn clamp_crop(crop: &CropRegion) -> CropRegion {
    const CROP_MIN: f64 = 1e-6;
    let width = finite(crop.width, 1.0).clamp(CROP_MIN, 1.0);
    let height = finite(crop.height, 1.0).clamp(CROP_MIN, 1.0);
    let x = finite(crop.x, 0.0).clamp(0.0, (1.0 - width).max(0.0));
    let y = finite(crop.y, 0.0).clamp(0.0, (1.0 - height).max(0.0));
    CropRegion {
        x,
        y,
        width,
        height,
    }
}

/// `computeRecordingFrame`.
pub(crate) fn compute_recording_frame(
    geometry: &CameraGeometry,
    crop: &CropRegion,
    stage_width: f64,
    stage_height: f64,
    border_radius: f64,
) -> FrameLayout {
    let mask_x = finite(geometry.mask_x, 0.0);
    let mask_y = finite(geometry.mask_y, 0.0);
    let frame_width = finite(geometry.mask_width, stage_width)
        .max(0.0)
        .min(stage_width);
    let frame_height = finite(geometry.mask_height, stage_height)
        .max(0.0)
        .min(stage_height);
    let crop = clamp_crop(crop);

    if frame_width <= 0.0 || frame_height <= 0.0 {
        // Degenerate frame: the whole stage, nothing moved (the preview's
        // early return, which keeps a plain clip pixel-for-pixel).
        return FrameLayout {
            frame: FrameRect {
                x: 0.0,
                y: 0.0,
                width: stage_width,
                height: stage_height,
                radius: 0.0,
            },
            content: ContentMap::IDENTITY,
            is_identity: true,
        };
    }

    // The stage box represents the full source, so the crop sub-rect is
    // `crop.width * stageWidth` wide; scale it up to the frame width.
    let crop_box_width = (crop.width * stage_width).max(1.0);
    let crop_box_height = (crop.height * stage_height).max(1.0);
    let scale = (frame_width / crop_box_width).min(frame_height / crop_box_height);
    // The scaled crop rect is centred inside the frame, and the crop origin of
    // the stage box must land on its left/top edge.
    let translate_x =
        mask_x + (frame_width - crop_box_width * scale) / 2.0 - crop.x * stage_width * scale;
    let translate_y =
        mask_y + (frame_height - crop_box_height * scale) / 2.0 - crop.y * stage_height * scale;

    let is_identity = (scale - 1.0).abs() < 1e-9
        && translate_x.abs() < 1e-9
        && translate_y.abs() < 1e-9
        && (frame_width - stage_width).abs() < 1e-9
        && (frame_height - stage_height).abs() < 1e-9;

    FrameLayout {
        frame: FrameRect {
            x: mask_x,
            y: mask_y,
            width: frame_width,
            height: frame_height,
            radius: scale_preview_border_radius(frame_width, frame_height, border_radius),
        },
        content: ContentMap {
            scale,
            translate_x,
            translate_y,
        },
        is_identity,
    }
}

/// `resolveFrameShadow` — the frame's `box-shadow`, as structured numbers.
///
/// The formula is the Octavius-side definition pinned by
/// `apps/editor-ui/tests/recordly-frame.test.ts` (the reference app documents
/// no numbers), so this is the port of *that*, not of an upstream shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameShadow {
    /// Downward offset in px (`0 0`).
    pub offset_y: f64,
    /// CSS blur radius in px; the Gaussian sigma is half of it.
    pub blur: f64,
    /// Opacity of the black shadow, already rounded to 1/100 like the CSS string.
    pub alpha: f64,
}

pub(crate) fn resolve_frame_shadow(
    intensity: f64,
    frame_width: f64,
    frame_height: f64,
) -> Option<FrameShadow> {
    let intensity = intensity.clamp(0.0, 1.0);
    if intensity <= 0.0 {
        return None;
    }
    let short_side = frame_width.min(frame_height);
    if !(short_side > 0.0) {
        return None;
    }
    Some(FrameShadow {
        offset_y: (short_side * 0.02).round(),
        blur: (short_side * 0.08).round(),
        alpha: (intensity * 100.0).round() / 100.0,
    })
}

/// `resolveBackgroundBlur` (via `getSceneEffectMetrics`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BackgroundBlur {
    pub blur_px: f64,
    pub overscan_px: f64,
}

pub(crate) fn resolve_background_blur(background_blur: f64, stage_width: f64) -> BackgroundBlur {
    let scale = stage_width.max(0.0).max(1.0) / EFFECT_REFERENCE_WIDTH;
    let blur_px = non_negative(background_blur) * scale;
    BackgroundBlur {
        blur_px,
        overscan_px: (blur_px * 2.0).ceil(),
    }
}

/// The frame rect in canvas pixels, plus the anti-aliased rounded-rect coverage
/// that is the native form of the preview's `overflow: hidden` + `borderRadius`
/// on the frame box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameClip {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radius: f64,
}

impl FrameClip {
    pub(crate) fn new(rect: FrameRect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width.max(0.0),
            height: rect.height.max(0.0),
            radius: rect.radius.max(0.0),
        }
    }

    pub(crate) fn rect(&self) -> FrameRect {
        FrameRect {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
            radius: self.radius,
        }
    }

    /// The signed distance to the rounded rect (negative inside). `radius` is
    /// clamped to half the short side, which is what CSS clamps a `borderRadius`
    /// to and what the SDF needs to stay exact.
    pub(crate) fn signed_distance(&self, px: f64, py: f64) -> f64 {
        let radius = self.radius.min(self.width / 2.0).min(self.height / 2.0);
        let half_w = self.width / 2.0;
        let half_h = self.height / 2.0;
        let centre_x = self.x + half_w;
        let centre_y = self.y + half_h;
        let qx = (px - centre_x).abs() - (half_w - radius);
        let qy = (py - centre_y).abs() - (half_h - radius);
        let outside = qx.max(0.0).hypot(qy.max(0.0));
        let inside = qx.max(qy).min(0.0);
        outside + inside - radius
    }

    /// Coverage of the pixel *centre* `(px, py)`: 1 inside, 0 outside, a 1 px
    /// linear ramp across the edge (the same falloff the overlay primitives use,
    /// so clip and paint agree).
    pub(crate) fn coverage(&self, px: f64, py: f64) -> f64 {
        edge_coverage(self.signed_distance(px, py))
    }

    /// Whether the clip already covers `canvas_width × canvas_height` with hard
    /// corners, i.e. whether clipping would be a no-op.
    pub(crate) fn covers(&self, canvas_width: f64, canvas_height: f64) -> bool {
        self.x <= 1e-9
            && self.y <= 1e-9
            && self.width >= canvas_width - 1e-9
            && self.height >= canvas_height - 1e-9
            && self.radius <= 1e-9
    }
}
