//! Screen Recording domain module — clean-room Rust mirror of the TypeScript
//! `apps/editor-ui/src/features/editor/recordly/` pure module.
//!
//! The TypeScript module is the semantic reference; every constant here is the
//! documented behaviour contract, and the parity tests under `recordly/tests.rs`
//! pin the numeric agreements. No upstream (AGPL) source, comment, test or
//! asset is copied — the port is written from the behaviour contract only.
//!
//! Layout:
//! - [`types`] / [`settings`] — domain vocabulary and documented defaults.
//! - [`schema`] / [`schema_cursor`] — defensive `clip.details.recordly` parsing.
//! - [`easing`] / [`spring`] — animation primitives.
//! - [`zoom_regions`] / [`cursor_follow`] / [`camera`] — the camera track.
//! - [`cursor`] / [`cursor_shapes`] / [`appearance`] — overlay sampling +
//!   presentation geometry.
//! - [`screen_recording`] — the evaluation post-pass wired by the crate root.

pub mod appearance;
pub mod camera;
pub mod cursor;
pub mod cursor_follow;
pub mod cursor_shapes;
pub mod easing;
pub mod frame;
pub mod motion;
pub mod schema;
pub mod schema_cursor;
pub mod screen_recording;
pub mod settings;
pub mod spring;
pub mod types;
pub mod zoom_regions;

#[cfg(test)]
mod tests;

pub use appearance::{
    compute_mask_rect, compute_padded_layout, is_default_crop, is_identity_crop, is_zero_padding,
    normalize_crop_region, parse_aspect_ratio, project_cursor_through_crop,
    resolve_camera_geometry, resolve_canvas_size, scale_preview_border_radius, PaddedLayout,
    ADVANCED_VERTICAL_PADDING_MAX, BASE_PREVIEW_HEIGHT, BASE_PREVIEW_WIDTH, PADDING_SCALE_FACTOR,
};
pub use camera::{
    build_camera_track, compute_focus_from_transform, compute_zoom_transform, evaluate_camera_at,
    sample_camera_track, CameraTrack,
};
pub use cursor::{
    click_effect_metrics, compute_cursor_sway_rotation, cursor_bounce_scale,
    cursor_style_size_multiplier, default_click_effect_color, evaluate_cursor,
    get_cursor_viewport_scale, get_cursor_visual_state, interpolate_cursor_position, latest_click,
    latest_cursor_type, normalize_click_effect_color, ClickEffectMetrics, CursorVisualState,
};
pub use cursor_follow::{
    recenter_focus_when_cursor_leaves_safe_zone, step_cursor_follow_focus, CursorFollowState,
    SNAP_TO_EDGES_RATIO,
};
pub use cursor_shapes::{
    circle_polygon, get_cursor_shape, CursorCircle, CursorPolygon, CursorShape, ShapePoint,
};
pub use easing::{
    apply_zoom_easing, clamp, clamp01, cubic_bezier, ease_in_out_cubic, ease_out_cubic,
    ease_out_expo, ease_out_zoom, smooth_step,
};
pub use frame::{
    default_camera_geometry, idle_camera, CameraGeometry, CameraTransform, ClickEffectState,
    EvaluatedScreenRecording, Hotspot, RecordlyCameraFrame, RecordlyCursorFrame, RecordlyFrame,
};
pub use motion::{
    generate_motion, MotionPresetId, MotionPresetInfo, GeneratedKeyframe, GeneratedKeyframeTrack,
    GeneratedKeyframes, MOTION_PRESETS,
};
pub use schema::{is_aspect_ratio, parse_recordly_data, read_recordly_data};
pub use schema_cursor::{parse_appearance, parse_crop, parse_cursor, parse_padding};
pub use screen_recording::{
    apply_screen_recording_pass, details_requests_recording, evaluate_screen_recording,
    screen_recording_for_clip,
};
pub use settings::{
    default_cursor_style, AppearanceSettings, CameraSettings, CropRegion, CursorSettings, Padding,
};
pub use spring::{
    clamp_delta_ms, get_cursor_spring_config, get_zoom_spring_config, step_spring_value,
    SpringConfig, SpringState,
};
pub use types::{
    default_camera_spring, ClickEffectStyle, CursorInteraction, CursorType, RecordlyClipData,
    SpringTuning, TelemetryPoint, ZoomDepth, ZoomEasing, ZoomFocus, ZoomMode, ZoomMotionBlurTuning,
    ZoomRegion, CAMERA_TRACK_STEP_MS, CURSOR_BASE_HEIGHT, CURSOR_REFERENCE_VIEWPORT_WIDTH,
    DEFAULT_ZOOM_DEPTH, ZOOM_DEPTH_SCALES,
};
pub use zoom_regions::{
    clamp_focus_to_scale, compute_region_strength, find_dominant_region,
    get_focus_bounds_for_scale, get_zoom_scale, DominantRegion, CHAINED_ZOOM_PAN_GAP_MS,
    CONNECTED_ZOOM_PAN_DURATION_MS, TRANSITION_WINDOW_MS, ZOOM_ANIMATION_DELAY_MS,
    ZOOM_IN_OVERLAP_MS, ZOOM_IN_TRANSITION_WINDOW_MS, ZOOM_OUT_EARLY_START_MS,
};
