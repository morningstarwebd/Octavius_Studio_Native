//! Screen-recording appearance math — the renderer-side mirror of
//! `apps/editor-ui/src/features/editor/recordly/frame.ts` plus the blur scaling
//! from `recordly/scene-effects.ts`.
//!
//! These are the *numeric* authorities for how appearance places the footage
//! inside the frame, paints the wallpaper, blurs it and casts the frame shadow.
//! They are pure and dependency-free so the cross-engine parity tests can pin
//! them to the same numbers the preview asserts (see
//! `recordly_overlay_tests`). A `CameraGeometry` supplied by the evaluation
//! crate is the only geometry input — this never derives a second mask rect.
//!
//! NOTE ON PLUMBING (see the module report): the evaluated
//! `EvaluatedScreenRecording` that reaches the renderer carries only
//! `camera` / `cursor` / `geometry`; the crop, border-radius, wallpaper,
//! background-blur and shadow-intensity scalars are not attached to it and are
//! not re-parsed here (`EvaluatedClip` carries no `details` bag, and the
//! evaluation crate is scoped as read-only for this task). So these functions
//! are complete and tested, but the render hook currently drives only the parts
//! derivable from the available data.

use ner_evaluation::recordly::frame::CameraGeometry;
use ner_evaluation::recordly::settings::CropRegion;

/// Reference width the background blur is authored against (`scene-effects.ts`).
const EFFECT_REFERENCE_WIDTH: f64 = 640.0;
/// Short-side fraction for the frame-shadow blur (mirrors `resolveFrameShadow`).
const SHADOW_BLUR_FRACTION: f64 = 0.08;
/// Short-side fraction for the frame-shadow offset.
const SHADOW_OFFSET_FRACTION: f64 = 0.02;

/// The rect the footage is clipped to, in stage pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub radius_px: f64,
}

/// Maps the content box (whole source filling the stage) onto the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ContentMap {
    pub scale: f64,
    pub translate_x: f64,
    pub translate_y: f64,
}

/// The resolved frame layout — `RecordingFrameLayout`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RecordingFrameLayout {
    pub frame: FrameRect,
    pub content: ContentMap,
    pub is_identity: bool,
}

/// Non-finite authored values must never reach the raster, so they fall back.
fn finite(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        fallback
    }
}

/// `clampCrop` — width/height forced into `[1e-6, 1]`, origin into the box.
fn clamp_crop(crop: &CropRegion) -> CropRegion {
    let width = finite(crop.width, 1.0).clamp(1e-6, 1.0);
    let height = finite(crop.height, 1.0).clamp(1e-6, 1.0);
    let x = finite(crop.x, 0.0).clamp(0.0, (1.0 - width).max(0.0));
    let y = finite(crop.y, 0.0).clamp(0.0, (1.0 - height).max(0.0));
    CropRegion {
        x,
        y,
        width,
        height,
    }
}

/// `scalePreviewBorderRadius` — px radius for a display box.
fn scale_preview_border_radius(width: f64, height: f64, border_radius: f64) -> f64 {
    if width <= 0.0 || height <= 0.0 {
        return 0.0;
    }
    (width.min(height) * border_radius.clamp(0.0, 50.0)) / 100.0
}

/// `computeRecordingFrame` — resolve the frame rect and the content map.
///
/// `geometry` is the mask rect the camera already samples against; `stage_width`
/// / `stage_height` are the composition size; `crop` selects the source sub-rect;
/// `border_radius` is the authored 0..50 percentage.
pub(crate) fn compute_recording_frame(
    geometry: &CameraGeometry,
    crop: &CropRegion,
    stage_width: f64,
    stage_height: f64,
    border_radius: f64,
) -> RecordingFrameLayout {
    let mask_x = finite(geometry.mask_x, 0.0);
    let mask_y = finite(geometry.mask_y, 0.0);
    let frame_width = finite(geometry.mask_width, stage_width).clamp(0.0, stage_width);
    let frame_height = finite(geometry.mask_height, stage_height).clamp(0.0, stage_height);
    let crop_region = clamp_crop(crop);

    if frame_width <= 0.0 || frame_height <= 0.0 {
        return RecordingFrameLayout {
            frame: FrameRect {
                x: 0.0,
                y: 0.0,
                width: stage_width,
                height: stage_height,
                radius_px: 0.0,
            },
            content: ContentMap {
                scale: 1.0,
                translate_x: 0.0,
                translate_y: 0.0,
            },
            is_identity: true,
        };
    }

    let crop_box_width = (crop_region.width * stage_width).max(1.0);
    let crop_box_height = (crop_region.height * stage_height).max(1.0);
    let scale = (frame_width / crop_box_width).min(frame_height / crop_box_height);
    let translate_x =
        mask_x + (frame_width - crop_box_width * scale) / 2.0 - crop_region.x * stage_width * scale;
    let translate_y = mask_y + (frame_height - crop_box_height * scale) / 2.0
        - crop_region.y * stage_height * scale;

    let is_identity = (scale - 1.0).abs() < 1e-9
        && translate_x.abs() < 1e-9
        && translate_y.abs() < 1e-9
        && (frame_width - stage_width).abs() < 1e-9
        && (frame_height - stage_height).abs() < 1e-9;

    RecordingFrameLayout {
        frame: FrameRect {
            x: mask_x,
            y: mask_y,
            width: frame_width,
            height: frame_height,
            radius_px: scale_preview_border_radius(frame_width, frame_height, border_radius),
        },
        content: ContentMap {
            scale,
            translate_x,
            translate_y,
        },
        is_identity,
    }
}

/// A resolved wallpaper background the renderer knows how to paint.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Wallpaper {
    /// A solid `#RRGGBB` / `#RGB` / `rgb()` colour.
    Solid([f64; 3]),
    /// A gradient or `url()`/`http(s)` image — the CSS value is preserved but
    /// the renderer has no gradient/image decode path, so it paints nothing.
    Unsupported(String),
}

/// `resolveWallpaperBackground` — whether/how a wallpaper field paints.
///
/// The preview returns a CSS `background` string; a raster renderer cannot apply
/// CSS gradients or remote images, so those collapse to [`Wallpaper::Unsupported`]
/// (paints nothing, exactly as an unrasterisable CSS value falls back to no
/// visible layer). Only a hex/`rgb()` solid is drawable natively.
pub(crate) fn resolve_wallpaper_background(wallpaper: &str) -> Option<Wallpaper> {
    let value = wallpaper.trim();
    if value.is_empty() {
        return None;
    }
    if value.starts_with("linear-gradient(")
        || value.starts_with("radial-gradient(")
        || value.starts_with("conic-gradient(")
        || value.starts_with("url(")
    {
        return Some(Wallpaper::Unsupported(value.to_string()));
    }
    if value.starts_with("http://") || value.starts_with("https://") {
        return Some(Wallpaper::Unsupported(format!("url(\"{value}\")")));
    }
    if let Some(rgb) = crate::timeline::recordly::raster::parse_hex_color(value) {
        return Some(Wallpaper::Solid(rgb));
    }
    if value.starts_with("rgb(") || value.starts_with("rgba(") {
        return parse_rgb_functional(value);
    }
    if value.starts_with("hsl(") || value.starts_with("hsla(") {
        // HSL is expressible but rare as a wallpaper; treat as unsupported so we
        // never guess a wrong colour.
        return Some(Wallpaper::Unsupported(value.to_string()));
    }
    None
}

/// Parse `rgb(r, g, b)` / `rgba(r, g, b, a)` with 0..255 channel integers.
fn parse_rgb_functional(value: &str) -> Option<Wallpaper> {
    let open = value.find('(')?;
    let close = value.rfind(')')?;
    if close <= open {
        return None;
    }
    let parts: Vec<f64> = value[open + 1..close]
        .split(',')
        .filter_map(|part| part.trim().parse::<f64>().ok())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    Some(Wallpaper::Solid([parts[0], parts[1], parts[2]]))
}

/// A resolved frame shadow — `resolveFrameShadow` in structured form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameShadow {
    pub offset_y: f64,
    pub blur: f64,
    pub alpha: f64,
}

/// `resolveFrameShadow` — a drop shadow scaled from the frame short side.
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
        offset_y: (short_side * SHADOW_OFFSET_FRACTION).round(),
        blur: (short_side * SHADOW_BLUR_FRACTION).round(),
        alpha: (intensity * 100.0).round() / 100.0,
    })
}

/// `resolveBackgroundBlur` — the wallpaper blur radius in stage px and how far
/// the blurred layer must overscan to hide its fade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlurLayout {
    pub blur_px: f64,
    pub overscan_px: f64,
}

/// Background blur authored in 640px-reference pixels, scaled by `stage_width / 640`.
pub(crate) fn resolve_background_blur(background_blur: f64, stage_width: f64) -> BlurLayout {
    let scale = stage_width.max(0.0).max(1.0) / EFFECT_REFERENCE_WIDTH;
    let blur = if background_blur.is_finite() {
        background_blur.max(0.0)
    } else {
        0.0
    };
    let blur_px = blur * scale;
    BlurLayout {
        blur_px,
        overscan_px: (blur_px * 2.0).ceil(),
    }
}
