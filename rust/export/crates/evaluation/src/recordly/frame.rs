//! Per-frame results of the screen-recording evaluation.
//!
//! These are renderer-neutral values (pixels for the camera transform of the
//! clip's own stage, normalised 0..1 coordinates for the cursor). The
//! [`RecordlyFrame`] they compose into is what the evaluation post-pass folds
//! into `EvaluatedClip` transforms and the synthesised overlay layers.

use super::settings::AppearanceSettings;
use super::types::{ClickEffectStyle, CursorType, ZoomFocus};

/// `CameraGeometry` — stage size and the mask (cropped video) rect in stage px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraGeometry {
    pub stage_width: f64,
    pub stage_height: f64,
    pub mask_x: f64,
    pub mask_y: f64,
    pub mask_width: f64,
    pub mask_height: f64,
}

/// `DEFAULT_CAMERA_GEOMETRY`.
pub fn default_camera_geometry() -> CameraGeometry {
    CameraGeometry {
        stage_width: 1920.0,
        stage_height: 1080.0,
        mask_x: 0.0,
        mask_y: 0.0,
        mask_width: 1920.0,
        mask_height: 1080.0,
    }
}

impl CameraGeometry {
    /// Whether the geometry can produce a usable transform at all.
    pub fn is_usable(&self) -> bool {
        self.stage_width > 0.0
            && self.stage_height > 0.0
            && self.mask_width > 0.0
            && self.mask_height > 0.0
    }
}

/// `CameraTransform` — screen scale plus translation, in stage pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraTransform {
    pub scale: f64,
    pub x: f64,
    pub y: f64,
}

/// `RecordlyCameraFrame`.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordlyCameraFrame {
    pub active: bool,
    /// Raw zoom scale of the active region (1 when idle).
    pub scale: f64,
    /// Eased strength 0..1.
    pub strength: f64,
    /// Focus in normalised mask coordinates.
    pub focus: ZoomFocus,
    pub region_id: Option<String>,
    pub motion_blur: f64,
    pub transform: CameraTransform,
}

impl Default for RecordlyCameraFrame {
    fn default() -> Self {
        idle_camera()
    }
}

/// `IDLE_CAMERA` — the identity camera frame.
pub fn idle_camera() -> RecordlyCameraFrame {
    RecordlyCameraFrame {
        active: false,
        scale: 1.0,
        strength: 0.0,
        focus: ZoomFocus::center(),
        region_id: None,
        motion_blur: 0.0,
        transform: CameraTransform {
            scale: 1.0,
            x: 0.0,
            y: 0.0,
        },
    }
}

/// One click-effect frame (`spotlight` / `ripple` / `echo`).
#[derive(Clone, Debug, PartialEq)]
pub struct ClickEffectState {
    pub kind: ClickEffectStyle,
    /// 1 → 0 across the effect window.
    pub progress: f64,
    /// Normalised `#RRGGBB`.
    pub color: String,
    pub scale: f64,
    pub opacity: f64,
}

/// Pointer hotspot normalised to the 0..1 cursor box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hotspot {
    pub x: f64,
    pub y: f64,
}

/// `RecordlyCursorFrame` — the cursor overlay at one timestamp.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordlyCursorFrame {
    pub visible: bool,
    /// Normalised recording coordinates (crop-projected).
    pub cx: f64,
    pub cy: f64,
    /// Rendered cursor height in canvas px.
    pub scale: f64,
    /// Radians (sway).
    pub rotation: f64,
    pub cursor_type: CursorType,
    pub hotspot: Hotspot,
    /// The artwork style key (`tahoe`, `macos`, `windows11`, `figma`, `dot`, …)
    /// the cursor was drawn from. The evaluation re-derives the shape (and its
    /// hotspot) with `get_cursor_shape(style, cursor_type)`, exactly like the
    /// preview's cursor overlay, which reads `data.cursor.style` at draw time;
    /// a renderer that only has this frame needs the same string to pick the
    /// same polygons, colours and stroke width. Unknown / empty falls back to
    /// the platform default inside `get_cursor_shape`, so this can never be a
    /// second source of truth.
    pub cursor_style: String,
    pub click_effect: Option<ClickEffectState>,
}

/// The whole screen-recording state of one clip at one timestamp.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordlyFrame {
    pub camera: RecordlyCameraFrame,
    pub cursor: Option<RecordlyCursorFrame>,
}

/// The canonical per-frame screen-recording result folded into an evaluated
/// clip — the Rust mirror of TS `EvaluatedScreenRecording`
/// (`render/shared/evaluated-scene.ts`). `None` on a clip with no
/// `details.recordly`, so such clips stay byte-identical to the pre-feature
/// output.
///
/// `camera.transform` is in stage pixels of the geometry carried here, which is
/// also the rect the cursor's normalised recording coordinates project into.
#[derive(Clone, Debug, PartialEq)]
pub struct EvaluatedScreenRecording {
    pub camera: RecordlyCameraFrame,
    pub cursor: Option<RecordlyCursorFrame>,
    pub geometry: CameraGeometry,
    /// `data.enabled` — the overlay master switch. A disabled recording must not
    /// change the canvas at all, so the renderer treats `false` exactly like
    /// `recordly: None`.
    pub enabled: bool,
    /// The appearance settings the frame layout, wallpaper, blur and shadow are
    /// drawn from. The renderer cannot reach `clip.details` (an `EvaluatedClip`
    /// carries no source bag), so the resolved values are handed over here
    /// instead of being re-parsed downstream — evaluation stays the single
    /// authority for them.
    pub appearance: AppearanceSettings,
}

impl Default for EvaluatedScreenRecording {
    fn default() -> Self {
        Self {
            camera: idle_camera(),
            cursor: None,
            geometry: default_camera_geometry(),
            enabled: false,
            appearance: AppearanceSettings::default(),
        }
    }
}
