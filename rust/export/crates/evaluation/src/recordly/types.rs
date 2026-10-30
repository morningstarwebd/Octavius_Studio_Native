//! Domain vocabulary for the screen-recording overlay (`clip.details.recordly`).
//!
//! Behaviour-compatible Rust mirror of the TypeScript module's `types.ts` +
//! `defaults.ts` scalar tables. Clean room: no upstream (AGPL) source, comment
//! or asset is copied; the numeric values are the documented behaviour contract
//! and MUST stay in sync with `apps/editor-ui/src/features/editor/recordly/`
//! (the TS side is pinned by `apps/editor-ui/tests/recordly-*.test.ts`, the
//! mirror by `recordly/tests/` in this crate).

/// Camera track sampling step (ms) — 1/60 s of source time.
pub const CAMERA_TRACK_STEP_MS: f64 = 1000.0 / 60.0;

/// Depth → zoom scale map. Index is the depth (1..6); index 0 is a guard value
/// and mirrors the TypeScript fallback `ZOOM_DEPTH_SCALES[1]`.
pub const ZOOM_DEPTH_SCALES: [f64; 7] = [1.25, 1.25, 1.5, 1.8, 2.2, 3.5, 5.0];
pub const DEFAULT_ZOOM_DEPTH: ZoomDepth = ZoomDepth::Three;

/// Reference viewport the cursor artwork is authored against.
pub const CURSOR_REFERENCE_VIEWPORT_WIDTH: f64 = 1920.0;
/// Base cursor height in px at the reference viewport.
pub const CURSOR_BASE_HEIGHT: f64 = 28.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomDepth {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
}

impl ZoomDepth {
    /// `1..6`, the ordinal the schema persists.
    pub fn ordinal(self) -> i64 {
        match self {
            ZoomDepth::One => 1,
            ZoomDepth::Two => 2,
            ZoomDepth::Three => 3,
            ZoomDepth::Four => 4,
            ZoomDepth::Five => 5,
            ZoomDepth::Six => 6,
        }
    }

    /// The scale this depth resolves to.
    pub fn scale(self) -> f64 {
        ZOOM_DEPTH_SCALES[self.ordinal() as usize]
    }

    /// Schema rule: only `1..=6` survive; anything else becomes the default
    /// depth (the zod `union(...).catch(DEFAULT_ZOOM_DEPTH)`).
    pub fn from_ordinal(value: i64) -> ZoomDepth {
        match value {
            1 => ZoomDepth::One,
            2 => ZoomDepth::Two,
            3 => ZoomDepth::Three,
            4 => ZoomDepth::Four,
            5 => ZoomDepth::Five,
            6 => ZoomDepth::Six,
            _ => DEFAULT_ZOOM_DEPTH,
        }
    }
}

impl Default for ZoomDepth {
    fn default() -> Self {
        DEFAULT_ZOOM_DEPTH
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomMode {
    Auto,
    Manual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoomEasing {
    /// `DEFAULT_CAMERA.zoomInEasing` — the zod `.catch(...)` value too.
    #[default]
    Recordly,
    Glide,
    Smooth,
    Snappy,
    Linear,
}

impl ZoomEasing {
    pub fn as_str(self) -> &'static str {
        match self {
            ZoomEasing::Recordly => "recordly",
            ZoomEasing::Glide => "glide",
            ZoomEasing::Smooth => "smooth",
            ZoomEasing::Snappy => "snappy",
            ZoomEasing::Linear => "linear",
        }
    }

    /// Unknown / non-string values resolve to `fallback` (the zod `.catch`).
    pub fn parse(value: &str, fallback: ZoomEasing) -> ZoomEasing {
        match value {
            "recordly" => ZoomEasing::Recordly,
            "glide" => ZoomEasing::Glide,
            "smooth" => ZoomEasing::Smooth,
            "snappy" => ZoomEasing::Snappy,
            "linear" => ZoomEasing::Linear,
            _ => fallback,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorInteraction {
    Move,
    Click,
    DoubleClick,
    RightClick,
    MiddleClick,
    MouseUp,
}

impl CursorInteraction {
    /// The zod enum has no `.catch()`: an unknown string is a hard error, which
    /// (inside the telemetry array) discards the whole array.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "move" => Some(CursorInteraction::Move),
            "click" => Some(CursorInteraction::Click),
            "double-click" => Some(CursorInteraction::DoubleClick),
            "right-click" => Some(CursorInteraction::RightClick),
            "middle-click" => Some(CursorInteraction::MiddleClick),
            "mouseup" => Some(CursorInteraction::MouseUp),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorType {
    Arrow,
    Text,
    Pointer,
    Crosshair,
    OpenHand,
    ClosedHand,
    ResizeEw,
    ResizeNs,
    NotAllowed,
}

impl CursorType {
    /// Hard-error enum: see [`CursorInteraction::parse`].
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "arrow" => Some(CursorType::Arrow),
            "text" => Some(CursorType::Text),
            "pointer" => Some(CursorType::Pointer),
            "crosshair" => Some(CursorType::Crosshair),
            "open-hand" => Some(CursorType::OpenHand),
            "closed-hand" => Some(CursorType::ClosedHand),
            "resize-ew" => Some(CursorType::ResizeEw),
            "resize-ns" => Some(CursorType::ResizeNs),
            "not-allowed" => Some(CursorType::NotAllowed),
            _ => None,
        }
    }

    /// Stable index used by the per-style hotspot tables (declaration order).
    pub fn index(self) -> usize {
        match self {
            CursorType::Arrow => 0,
            CursorType::Text => 1,
            CursorType::Pointer => 2,
            CursorType::Crosshair => 3,
            CursorType::OpenHand => 4,
            CursorType::ClosedHand => 5,
            CursorType::ResizeEw => 6,
            CursorType::ResizeNs => 7,
            CursorType::NotAllowed => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClickEffectStyle {
    /// `DEFAULT_CURSOR.clickEffect` — the zod `.catch("none")` value too.
    #[default]
    None,
    Spotlight,
    Ripple,
    Echo,
}

impl ClickEffectStyle {
    /// `z.enum([...]).catch("none")`.
    pub fn parse(value: &str) -> Self {
        match value {
            "spotlight" => ClickEffectStyle::Spotlight,
            "ripple" => ClickEffectStyle::Ripple,
            "echo" => ClickEffectStyle::Echo,
            _ => ClickEffectStyle::None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ClickEffectStyle::None => "none",
            ClickEffectStyle::Spotlight => "spotlight",
            ClickEffectStyle::Ripple => "ripple",
            ClickEffectStyle::Echo => "echo",
        }
    }
}

/// Normalised focus point, 0..1 of the mask rect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ZoomFocus {
    pub cx: f64,
    pub cy: f64,
}

impl ZoomFocus {
    pub fn center() -> Self {
        Self { cx: 0.5, cy: 0.5 }
    }
}

/// One manual/auto zoom region on the clip timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoomRegion {
    pub id: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub depth: ZoomDepth,
    pub focus: ZoomFocus,
    pub mode: Option<ZoomMode>,
}

/// Spring multipliers (`stiffnessMultiplier` / `dampingMultiplier` / `massMultiplier`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringTuning {
    pub stiffness_multiplier: f64,
    pub damping_multiplier: f64,
    pub mass_multiplier: f64,
}

impl Default for SpringTuning {
    fn default() -> Self {
        Self {
            stiffness_multiplier: 1.0,
            damping_multiplier: 1.0,
            mass_multiplier: 1.0,
        }
    }
}

/// `DEFAULT_CAMERA_SPRING` — damping/mass above 1 is part of the contract.
pub fn default_camera_spring() -> SpringTuning {
    SpringTuning {
        stiffness_multiplier: 1.0,
        damping_multiplier: 1.13,
        mass_multiplier: 1.12,
    }
}

/// `DEFAULT_ZOOM_MOTION_BLUR_TUNING`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomMotionBlurTuning {
    pub pan_velocity_threshold: f64,
    pub zoom_velocity_threshold: f64,
    pub max_directional_blur_px: f64,
    pub max_radial_blur_strength: f64,
    pub pan_response_per_second: f64,
    pub zoom_response_per_second: f64,
    pub zoom_safe_zone_radius_px: f64,
}

impl Default for ZoomMotionBlurTuning {
    fn default() -> Self {
        Self {
            pan_velocity_threshold: 0.0,
            zoom_velocity_threshold: 0.0,
            max_directional_blur_px: 41.8,
            max_radial_blur_strength: 1.0,
            pan_response_per_second: 11.0,
            zoom_response_per_second: 9.0,
            zoom_safe_zone_radius_px: 6.0,
        }
    }
}

/// One sparse telemetry sample; `cx`/`cy` are normalised recording coords.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TelemetryPoint {
    pub time_ms: f64,
    pub cx: f64,
    pub cy: f64,
    pub pressure: Option<f64>,
    pub interaction: Option<CursorInteraction>,
    pub cursor_type: Option<CursorType>,
}

/// Validated, normalised per-clip screen-recording data (in-scope subset).
///
/// `annotations` / `captions` / `webcam` / `audioRegions` / `speedRegions` /
/// `clipRegions` live in the same JSON bag but belong to the other migration
/// track and are deliberately not modelled here.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordlyClipData {
    pub version: u32,
    pub enabled: bool,
    pub camera: crate::recordly::settings::CameraSettings,
    pub cursor: crate::recordly::settings::CursorSettings,
    pub appearance: crate::recordly::settings::AppearanceSettings,
}

/// `recordlySchema.parse({})` — the state every clip starts in, and the
/// fallback `parseRecordlyData` returns when the root fails. The root schema
/// catches both scalars (`z.literal(1).catch(1)`, `z.boolean().catch(true)`), so
/// the default document is version 1 and ENABLED; deriving `Default` would give
/// `0` / `false` and silently turn a fresh recording off.
impl Default for RecordlyClipData {
    fn default() -> Self {
        Self {
            version: 1,
            enabled: true,
            camera: Default::default(),
            cursor: Default::default(),
            appearance: Default::default(),
        }
    }
}
