//! Presentation geometry: padding, crop, border radius and canvas sizing.
//!
//! Mirror of `recordly/layout.ts` plus the crop projection from
//! `recordly/evaluate.ts`. Renderer-neutral by design: the camera consumes the
//! mask rect, the overlay consumes the crop projection.

use super::frame::CameraGeometry;
use super::settings::{AppearanceSettings, CropRegion, Padding};

pub const BASE_PREVIEW_WIDTH: f64 = 1920.0;
pub const BASE_PREVIEW_HEIGHT: f64 = 1080.0;
pub const ADVANCED_VERTICAL_PADDING_MAX: f64 = 250.0;
pub const PADDING_SCALE_FACTOR: f64 = 0.2;

/// `scalePreviewBorderRadius` — px radius for a given display box.
pub fn scale_preview_border_radius(width: f64, height: f64, border_radius_percent: f64) -> f64 {
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    (width.min(height) * border_radius_percent.clamp(0.0, 50.0)) / 100.0
}

/// `isZeroPadding` (the `Padding` struct form).
pub fn is_zero_padding(padding: &Padding) -> bool {
    padding.top == 0.0 && padding.bottom == 0.0 && padding.left == 0.0 && padding.right == 0.0
}

/// `PaddedLayout`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaddedLayout {
    pub scale: f64,
    pub center_offset_x: f64,
    pub center_offset_y: f64,
    pub sprite_x: f64,
    pub sprite_y: f64,
    pub full_frame_display_w: f64,
    pub full_frame_display_h: f64,
    pub full_video_display_width: f64,
    pub full_video_display_height: f64,
    pub cropped_display_width: f64,
    pub cropped_display_height: f64,
    pub crop_start_x: f64,
    pub crop_start_y: f64,
}

/// `computePaddedLayout` (no frame insets — the native editor has none).
pub fn compute_padded_layout(
    width: f64,
    height: f64,
    padding: &Padding,
    crop_region: &CropRegion,
    video_width: f64,
    video_height: f64,
) -> PaddedLayout {
    let is_advanced_padding = padding.linked == Some(false);
    let clamp_percent = |value: f64, max: f64| value.clamp(0.0, max);
    let left_percent = clamp_percent(padding.left, 100.0);
    let right_percent = clamp_percent(padding.right, 100.0);
    let vertical_max = if is_advanced_padding {
        ADVANCED_VERTICAL_PADDING_MAX
    } else {
        100.0
    };
    let top_percent = clamp_percent(padding.top, vertical_max);
    let bottom_percent = clamp_percent(padding.bottom, vertical_max);
    let left_pad_frac = (left_percent / 100.0) * PADDING_SCALE_FACTOR;
    let right_pad_frac = (right_percent / 100.0) * PADDING_SCALE_FACTOR;
    let top_pad_frac = (top_percent.min(100.0) / 100.0) * PADDING_SCALE_FACTOR;
    let bottom_pad_frac = (bottom_percent.min(100.0) / 100.0) * PADDING_SCALE_FACTOR;

    let available_frac_w = (1.0 - left_pad_frac - right_pad_frac).max(0.0);
    let available_frac_h = (1.0 - top_pad_frac - bottom_pad_frac).max(0.0);
    let max_display_width = width * available_frac_w;
    let max_display_height = height * available_frac_h;

    let cropped_video_width = video_width * crop_region.width;
    let cropped_video_height = video_height * crop_region.height;

    let full_frame_video_w = cropped_video_width;
    let full_frame_video_h = cropped_video_height;

    let scale = (if full_frame_video_w > 0.0 {
        max_display_width / full_frame_video_w
    } else {
        0.0
    })
    .min(if full_frame_video_h > 0.0 {
        max_display_height / full_frame_video_h
    } else {
        0.0
    });

    let full_video_display_width = video_width * scale;
    let full_video_display_height = video_height * scale;
    let cropped_display_width = cropped_video_width * scale;
    let cropped_display_height = cropped_video_height * scale;
    let full_frame_display_w = full_frame_video_w * scale;
    let full_frame_display_h = full_frame_video_h * scale;

    let available_center_x = left_pad_frac * width + max_display_width / 2.0;
    let available_center_y = if is_advanced_padding {
        let vertical_travel = (height - full_frame_display_h).max(0.0);
        let centered_offset_y = vertical_travel / 2.0;
        let directional_offset_y = centered_offset_y
            + ((top_percent - bottom_percent) / ADVANCED_VERTICAL_PADDING_MAX) * centered_offset_y;
        let frame_offset_y = directional_offset_y.max(0.0).min(vertical_travel);
        frame_offset_y + full_frame_display_h / 2.0
    } else {
        top_pad_frac * height + max_display_height / 2.0
    };

    let frame_center_x = available_center_x - full_frame_display_w / 2.0;
    let frame_center_y = available_center_y - full_frame_display_h / 2.0;

    PaddedLayout {
        scale,
        center_offset_x: frame_center_x,
        center_offset_y: frame_center_y,
        sprite_x: frame_center_x - crop_region.x * full_video_display_width,
        sprite_y: frame_center_y - crop_region.y * full_video_display_height,
        full_frame_display_w,
        full_frame_display_h,
        full_video_display_width,
        full_video_display_height,
        cropped_display_width,
        cropped_display_height,
        crop_start_x: crop_region.x * video_width,
        crop_start_y: crop_region.y * video_height,
    }
}

/// `computeMaskRect` — `(x, y, width, height, radius)` in stage pixels.
pub fn compute_mask_rect(
    layout: &PaddedLayout,
    border_radius_percent: f64,
) -> (f64, f64, f64, f64, f64) {
    (
        layout.center_offset_x,
        layout.center_offset_y,
        layout.cropped_display_width,
        layout.cropped_display_height,
        scale_preview_border_radius(
            layout.cropped_display_width,
            layout.cropped_display_height,
            border_radius_percent,
        ),
    )
}

/// `parseAspectRatio` — `None` means "native" or unparseable.
pub fn parse_aspect_ratio(value: &str) -> Option<(f64, f64)> {
    if value == "native" {
        return None;
    }
    let mut parts = value.split(':');
    let (Some(w), Some(h), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    let width: f64 = w.parse().ok()?;
    let height: f64 = h.parse().ok()?;
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return None;
    }
    Some((width, height))
}

/// `even` — the smallest even integer ≥ 2 nearest `value`.
fn even(value: f64) -> f64 {
    let rounded = value.round().max(2.0);
    if rounded % 2.0 == 0.0 {
        rounded
    } else {
        rounded + 1.0
    }
}

/// `resolveCanvasSize` — keep the native short side so aspect changes never
/// silently upscale footage.
pub fn resolve_canvas_size(aspect: &str, native_width: f64, native_height: f64) -> (f64, f64) {
    let safe_width = {
        let rounded = native_width.round();
        if rounded == 0.0 || !rounded.is_finite() {
            BASE_PREVIEW_WIDTH
        } else {
            rounded.max(2.0)
        }
    };
    let safe_height = {
        let rounded = native_height.round();
        if rounded == 0.0 || !rounded.is_finite() {
            BASE_PREVIEW_HEIGHT
        } else {
            rounded.max(2.0)
        }
    };
    let Some((ratio_w, ratio_h)) = parse_aspect_ratio(aspect) else {
        return (even(safe_width), even(safe_height));
    };

    let target = ratio_w / ratio_h;
    let native = safe_width / safe_height;
    if (target - native).abs() < 1e-6 {
        return (even(safe_width), even(safe_height));
    }
    if target > native {
        (even(safe_width), even(safe_width / target))
    } else {
        (even(safe_height * target), even(safe_height))
    }
}

/// `clamp01(value, max, min)` — the layout module's three-argument form.
fn clamp_to_max(value: f64, max: f64, min: f64) -> f64 {
    if !value.is_finite() {
        return min;
    }
    value.min(max).max(min)
}

/// `normalizeCropRegion`.
pub fn normalize_crop_region(crop: &CropRegion) -> CropRegion {
    let x = clamp_to_max(crop.x, 0.99, 0.0);
    let y = clamp_to_max(crop.y, 0.99, 0.0);
    CropRegion {
        x,
        y,
        width: clamp_to_max(crop.width, 1.0 - x, 0.01),
        height: clamp_to_max(crop.height, 1.0 - y, 0.01),
    }
}

/// `isDefaultCrop`.
pub fn is_default_crop(crop: &CropRegion) -> bool {
    let normalized = normalize_crop_region(crop);
    normalized.x <= 0.0
        && normalized.y <= 0.0
        && normalized.width >= 1.0
        && normalized.height >= 1.0
}

/// `isIdentityCrop` (evaluate.ts) — the projection fast path.
pub fn is_identity_crop(crop: &CropRegion) -> bool {
    crop.x <= 0.0 && crop.y <= 0.0 && crop.width >= 1.0 && crop.height >= 1.0
}

/// `projectCursorThroughCrop` — recording coordinates → visible cropped rect.
/// `(cx, cy, Some(visible))`; `None` means the cursor is outside the crop.
pub fn project_cursor_through_crop(cx: f64, cy: f64, crop: &CropRegion) -> Option<(f64, f64)> {
    if is_identity_crop(crop) || crop.width <= 0.0 || crop.height <= 0.0 {
        return Some((cx, cy));
    }
    let projected_x = (cx - crop.x) / crop.width;
    let projected_y = (cy - crop.y) / crop.height;
    let epsilon = 1e-6;
    if projected_x >= -epsilon
        && projected_x <= 1.0 + epsilon
        && projected_y >= -epsilon
        && projected_y <= 1.0 + epsilon
    {
        Some((projected_x, projected_y))
    } else {
        None
    }
}

/// `resolveCameraGeometry` — the mask (cropped video rect) in stage pixels.
///
/// `PaddedLayout::center_offset_*` is the frame's TOP-LEFT corner (the layout
/// subtracts half the frame from the available centre), which is exactly the
/// mask origin: the camera and cursor overlays read `mask_x + cx * mask_width`,
/// and `compute_recording_frame` places the frame box at `mask_x`. Subtracting
/// half the mask width again here would move the whole frame off-canvas by
/// half its size and never show the padding.
pub fn resolve_camera_geometry(
    appearance: &AppearanceSettings,
    stage_width: f64,
    stage_height: f64,
    video_width: f64,
    video_height: f64,
) -> CameraGeometry {
    let layout = compute_padded_layout(
        stage_width,
        stage_height,
        &appearance.padding,
        &appearance.crop_region,
        video_width,
        video_height,
    );
    CameraGeometry {
        stage_width,
        stage_height,
        mask_x: layout.center_offset_x,
        mask_y: layout.center_offset_y,
        mask_width: layout.cropped_display_width,
        mask_height: layout.cropped_display_height,
    }
}
