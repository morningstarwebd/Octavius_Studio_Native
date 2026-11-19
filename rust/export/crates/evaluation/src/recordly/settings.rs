//! Per-clip setting groups for the screen-recording overlay.
//!
//! Defaults are the documented behaviour contract from
//! `recordly/defaults.ts` (`DEFAULT_CAMERA`, `DEFAULT_CURSOR`,
//! `DEFAULT_APPEARANCE`); changing one changes the rendered result.

use super::types::{
    default_camera_spring, ClickEffectStyle, SpringTuning, TelemetryPoint, ZoomEasing,
    ZoomMotionBlurTuning, ZoomRegion,
};

/// `DEFAULT_CAMERA`.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraSettings {
    pub connect_zooms: bool,
    pub zoom_in_duration_ms: f64,
    pub zoom_in_overlap_ms: f64,
    pub zoom_out_duration_ms: f64,
    pub connected_zoom_gap_ms: f64,
    pub connected_zoom_duration_ms: f64,
    pub zoom_in_easing: ZoomEasing,
    pub zoom_out_easing: ZoomEasing,
    pub connected_zoom_easing: ZoomEasing,
    pub zoom_smoothness: f64,
    pub zoom_motion_blur: f64,
    pub zoom_motion_blur_tuning: ZoomMotionBlurTuning,
    pub classic_mode: bool,
    pub cursor_follow: bool,
    /// True when a finished recording generated transform keyframes: the
    /// camera track must then stay idle so the two do not double-apply zoom.
    pub keyframes_driven: bool,
    pub spring: SpringTuning,
    pub regions: Vec<ZoomRegion>,
}

impl Default for CameraSettings {
    fn default() -> Self {
        Self {
            connect_zooms: true,
            zoom_in_duration_ms: 1522.575,
            zoom_in_overlap_ms: 500.0,
            zoom_out_duration_ms: 1015.05,
            connected_zoom_gap_ms: 1500.0,
            connected_zoom_duration_ms: 1000.0,
            zoom_in_easing: ZoomEasing::Recordly,
            zoom_out_easing: ZoomEasing::Recordly,
            connected_zoom_easing: ZoomEasing::Glide,
            zoom_smoothness: 0.5,
            zoom_motion_blur: 0.35,
            zoom_motion_blur_tuning: ZoomMotionBlurTuning::default(),
            classic_mode: false,
            cursor_follow: true,
            keyframes_driven: false,
            spring: default_camera_spring(),
            regions: Vec::new(),
        }
    }
}

/// `DEFAULT_CURSOR`.
#[derive(Clone, Debug, PartialEq)]
pub struct CursorSettings {
    pub enabled: bool,
    /// `DEFAULT_CURSOR.loop` — wrap telemetry time back into the recording.
    /// `loop` is a Rust keyword, so the field carries the trailing underscore;
    /// the JSON key stays `loop`.
    pub loop_: bool,
    pub style: String,
    pub size: f64,
    pub smoothing: f64,
    pub motion_blur: f64,
    pub click_bounce: f64,
    pub click_bounce_duration: f64,
    pub click_effect: ClickEffectStyle,
    pub click_effect_color: String,
    pub click_effect_scale: f64,
    pub click_effect_opacity: f64,
    pub click_effect_duration_ms: f64,
    pub sway: f64,
    pub spring: SpringTuning,
    /// Asset reference for a user-supplied cursor image. Never a bundled asset.
    pub custom_asset_ref: Option<String>,
    pub telemetry: Vec<TelemetryPoint>,
}

impl Default for CursorSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            loop_: false,
            style: default_cursor_style(),
            size: 3.0,
            smoothing: 0.67,
            motion_blur: 0.6,
            click_bounce: 2.0,
            click_bounce_duration: 350.0,
            click_effect: ClickEffectStyle::None,
            click_effect_color: "#2563EB".to_string(),
            click_effect_scale: 1.0,
            click_effect_opacity: 1.0,
            click_effect_duration_ms: 600.0,
            sway: 0.4,
            spring: SpringTuning::default(),
            custom_asset_ref: None,
            telemetry: Vec::new(),
        }
    }
}

/// `DEFAULT_CURSOR_STYLE`.
pub fn default_cursor_style() -> String {
    "tahoe".to_string()
}

/// `DEFAULT_PADDING`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Padding {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
    pub linked: Option<bool>,
}

impl Default for Padding {
    fn default() -> Self {
        Self {
            top: 20.0,
            bottom: 20.0,
            left: 20.0,
            right: 20.0,
            linked: Some(true),
        }
    }
}

/// `DEFAULT_CROP_REGION` — a normalised source rect.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CropRegion {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl CropRegion {
    /// Full-frame (identity) crop: the whole source is visible.
    pub fn full() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        }
    }
}

impl Default for CropRegion {
    fn default() -> Self {
        Self::full()
    }
}

/// `DEFAULT_APPEARANCE`.
#[derive(Clone, Debug, PartialEq)]
pub struct AppearanceSettings {
    pub wallpaper: String,
    pub shadow_intensity: f64,
    pub background_blur: f64,
    pub border_radius: f64,
    pub padding: Padding,
    pub crop_region: CropRegion,
    pub aspect_ratio: String,
    pub remove_background: bool,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            wallpaper: "color:#0B0B0F".to_string(),
            shadow_intensity: 0.67,
            background_blur: 0.0,
            border_radius: 12.0,
            padding: Padding::default(),
            crop_region: CropRegion::full(),
            aspect_ratio: "native".to_string(),
            remove_background: false,
        }
    }
}
