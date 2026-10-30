//! Cursor-follow camera focus: safe-zone recentring and freeze-on-zoom-out.
//!
//! Split out of `recordly/camera.ts`'s cursor-follow half so every file stays
//! under the repository's line cap; the algorithm itself is unchanged.

use super::cursor::interpolate_cursor_position;
use super::types::{TelemetryPoint, ZoomFocus};
use super::zoom_regions::clamp_focus_to_scale;

/// Fraction of the visible span kept as a "don't pan" margin.
pub const SNAP_TO_EDGES_RATIO: f64 = 0.25;

/// `CursorFollowState` — carried across the track build, never across clips.
#[derive(Clone, Debug)]
pub struct CursorFollowState {
    pub initialized: bool,
    pub last_time_ms: f64,
    pub focus_x: f64,
    pub focus_y: f64,
    pub was_zoomed: bool,
    pub reached_full_zoom: bool,
    pub frozen_focus_x: f64,
    pub frozen_focus_y: f64,
}

impl CursorFollowState {
    /// `createCursorFollowState`.
    pub fn new() -> Self {
        Self {
            initialized: false,
            last_time_ms: 0.0,
            focus_x: 0.5,
            focus_y: 0.5,
            was_zoomed: false,
            reached_full_zoom: false,
            frozen_focus_x: 0.5,
            frozen_focus_y: 0.5,
        }
    }
}

impl Default for CursorFollowState {
    fn default() -> Self {
        Self::new()
    }
}

/// `clampSafeZoneRatio`.
fn clamp_safe_zone_ratio(ratio: f64) -> f64 {
    if !ratio.is_finite() {
        return SNAP_TO_EDGES_RATIO;
    }
    ratio.clamp(0.0, 0.49)
}

/// `recenterFocusWhenCursorLeavesSafeZone` — safe-zone recentring.
pub fn recenter_focus_when_cursor_leaves_safe_zone(
    current_focus: ZoomFocus,
    cursor_focus: ZoomFocus,
    zoom_scale: f64,
    safe_zone_ratio: f64,
) -> ZoomFocus {
    let half_span = 1.0 / (2.0 * zoom_scale.max(1.0));
    let visible_span = half_span * 2.0;
    let inset = visible_span * clamp_safe_zone_ratio(safe_zone_ratio);

    let safe_left = current_focus.cx - half_span + inset;
    let safe_right = current_focus.cx + half_span - inset;
    let safe_top = current_focus.cy - half_span + inset;
    let safe_bottom = current_focus.cy + half_span - inset;

    let next_x = if cursor_focus.cx < safe_left || cursor_focus.cx > safe_right {
        cursor_focus.cx
    } else {
        current_focus.cx
    };
    let next_y = if cursor_focus.cy < safe_top || cursor_focus.cy > safe_bottom {
        cursor_focus.cy
    } else {
        current_focus.cy
    };

    clamp_focus_to_scale(
        ZoomFocus {
            cx: next_x,
            cy: next_y,
        },
        zoom_scale,
    )
}

/// `stepCursorFollowFocus` — advance the cursor-follow camera one frame,
/// including freeze-on-zoom-out and re-seed when time goes backwards.
pub fn step_cursor_follow_focus(
    state: &mut CursorFollowState,
    cursor_samples: &[TelemetryPoint],
    time_ms: f64,
    zoom_scale: f64,
    zoom_strength: f64,
    region_focus: ZoomFocus,
    loop_: bool,
) -> ZoomFocus {
    let clamped_region_focus = clamp_focus_to_scale(region_focus, zoom_scale);

    if zoom_strength < 0.01 {
        if state.was_zoomed {
            state.was_zoomed = false;
            state.initialized = false;
            state.reached_full_zoom = false;
        }
        return clamped_region_focus;
    }

    let cursor = match interpolate_cursor_position(cursor_samples, time_ms, loop_) {
        Some(cursor) => cursor,
        None => {
            return if state.initialized {
                ZoomFocus {
                    cx: state.focus_x,
                    cy: state.focus_y,
                }
            } else {
                clamped_region_focus
            }
        }
    };

    if zoom_strength >= 0.99 {
        state.reached_full_zoom = true;
    }
    if state.reached_full_zoom && zoom_strength < 0.99 {
        return ZoomFocus {
            cx: state.frozen_focus_x,
            cy: state.frozen_focus_y,
        };
    }

    let time_went_backwards = state.initialized && time_ms + 0.5 < state.last_time_ms;
    if !state.initialized || !state.was_zoomed || time_went_backwards {
        state.last_time_ms = time_ms;
        state.initialized = true;
        state.was_zoomed = true;
        state.focus_x = clamped_region_focus.cx;
        state.focus_y = clamped_region_focus.cy;
        state.frozen_focus_x = clamped_region_focus.cx;
        state.frozen_focus_y = clamped_region_focus.cy;
        return clamped_region_focus;
    }

    state.last_time_ms = time_ms;
    let target = recenter_focus_when_cursor_leaves_safe_zone(
        ZoomFocus {
            cx: state.focus_x,
            cy: state.focus_y,
        },
        cursor,
        zoom_scale,
        SNAP_TO_EDGES_RATIO,
    );
    state.focus_x = target.cx;
    state.focus_y = target.cy;
    state.frozen_focus_x = target.cx;
    state.frozen_focus_y = target.cy;
    target
}
