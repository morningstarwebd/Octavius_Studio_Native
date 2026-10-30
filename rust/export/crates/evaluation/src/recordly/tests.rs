//! Numeric parity tests for the screen-recording port.
//!
//! Each assertion pins one documented value of the TypeScript behaviour
//! contract (`apps/editor-ui/src/features/editor/recordly/`): the track cadence,
//! the depth table, the strength envelope, the focus→stage-centre mapping,
//! cursor telemetry decay and the zod junk rules. Nothing here asserts a claim
//! about parity that it does not compute.
//!
//! The suite is grouped by subject: this file carries the shared fixtures plus
//! the camera-track, envelope, focus and cursor-follow cases; `telemetry`,
//! `schema_cases`, `scene` and `engine` are sibling modules reusing the
//! fixtures below.

use super::camera::{
    build_camera_track, compute_focus_from_transform, compute_zoom_transform, sample_camera_track,
};
use super::cursor_follow::{
    recenter_focus_when_cursor_leaves_safe_zone, step_cursor_follow_focus, CursorFollowState,
    SNAP_TO_EDGES_RATIO,
};
use super::frame::{idle_camera, CameraGeometry, CameraTransform, RecordlyCameraFrame};
use super::settings::CursorSettings;
use super::types::{
    TelemetryPoint, ZoomDepth, ZoomFocus, ZoomRegion, CAMERA_TRACK_STEP_MS, ZOOM_DEPTH_SCALES,
};
use super::zoom_regions::{
    clamp_focus_to_scale, compute_region_strength, get_focus_bounds_for_scale, get_zoom_scale,
};
use crate::types::EvaluatedTransform;

mod engine;
mod scene;
mod schema_cases;
mod telemetry;

const STEP: f64 = CAMERA_TRACK_STEP_MS;

/// Full-frame stage geometry shared by the camera assertions.
pub(super) fn geometry() -> CameraGeometry {
    CameraGeometry {
        stage_width: 1920.0,
        stage_height: 1080.0,
        mask_x: 0.0,
        mask_y: 0.0,
        mask_width: 1920.0,
        mask_height: 1080.0,
    }
}

/// A zoom region focused on the lower-left quadrant of the recording.
pub(super) fn region(id: &str, start_ms: f64, end_ms: f64, depth: ZoomDepth) -> ZoomRegion {
    ZoomRegion {
        id: id.to_string(),
        start_ms,
        end_ms,
        depth,
        focus: ZoomFocus { cx: 0.25, cy: 0.75 },
        mode: None,
    }
}

/// Telemetry point with the neutral interaction fields; tests that care about
/// clicks or pointer shapes overwrite them explicitly.
pub(super) fn sample(time_ms: f64, cx: f64, cy: f64) -> TelemetryPoint {
    TelemetryPoint {
        time_ms,
        cx,
        cy,
        pressure: None,
        interaction: None,
        cursor_type: None,
    }
}

pub(super) fn camera_with(regions: Vec<ZoomRegion>) -> super::settings::CameraSettings {
    super::settings::CameraSettings {
        regions,
        ..Default::default()
    }
}

/// A centred-pivot clip box, matching the default anchor the engine writes.
pub(super) fn transform(x: f64, y: f64, width: f64, height: f64) -> EvaluatedTransform {
    EvaluatedTransform {
        x,
        y,
        scale_x: 1.0,
        scale_y: 1.0,
        rotate: 0.0,
        anchor_x: 0.5,
        anchor_y: 0.5,
        width,
        height,
        flip_x: false,
        flip_y: false,
    }
}

/// A stage-space camera with an explicit similarity and idle extras.
pub(super) fn camera_frame(scale: f64, x: f64, y: f64) -> RecordlyCameraFrame {
    RecordlyCameraFrame {
        transform: CameraTransform { scale, x, y },
        ..idle_camera()
    }
}

// ─── Camera track ───────────────────────────────────────────────────────────

#[test]
fn track_cadence_is_one_sixtieth_of_a_second_and_seek_stable() {
    assert!((STEP - 1000.0 / 60.0).abs() < 1e-12);
    let camera = camera_with(vec![region("r1", 500.0, 3000.0, ZoomDepth::Three)]);
    let cursor = CursorSettings::default();
    let track = build_camera_track(&camera, &cursor, 1000.0, geometry());
    // `floor(1000 / 16.666..) + 1`: the division lands a hair under 60 in IEEE
    // arithmetic, so 1000 ms yields 60 samples, exactly as the TS track does.
    assert_eq!(track.count, 60);
    assert_eq!(track.scale.len(), 60);
    assert_eq!(track.region_index.len(), 60);

    // Determinism: a second build with the same inputs is identical (no wall
    // clock, no frame index, no iteration-order dependence).
    let rebuilt = build_camera_track(&camera, &cursor, 1000.0, geometry());
    assert_eq!(track.scale, rebuilt.scale);
    assert_eq!(track.x, rebuilt.x);
    assert_eq!(track.focus_x, rebuilt.focus_x);
    assert_eq!(track.strength, rebuilt.strength);

    // Sampling on the grid returns the stored sample (t = 0 lerp is exact).
    let at_zero = sample_camera_track(&track, 0.0);
    assert_eq!(at_zero.transform.scale, f64::from(track.scale[0]));
    assert_eq!(at_zero.region_id, None);
    assert!(!at_zero.active);
}

#[test]
fn track_reaches_the_region_scale_and_identifies_the_region() {
    let camera = camera_with(vec![region("r1", 500.0, 3000.0, ZoomDepth::Three)]);
    let track = build_camera_track(&camera, &CursorSettings::default(), 6000.0, geometry());
    let held = sample_camera_track(&track, 3000.0);
    assert_eq!(held.strength, 1.0);
    assert!(
        (held.scale - 1.8).abs() < 1e-6,
        "depth 3 is the 1.8 contract value, got {}",
        held.scale
    );
    assert_eq!(held.region_id.as_deref(), Some("r1"));
    assert!(held.active);
    assert!(held.transform.scale > 1.5, "spring must chase toward 1.8");
    // Outside every window the camera is idle again.
    let after = sample_camera_track(&track, 5000.0);
    assert!(!after.active);
    assert_eq!(after.region_id, None);
    assert_eq!(after.motion_blur, 0.0);
}

#[test]
fn empty_region_list_never_moves_the_camera() {
    let track = build_camera_track(
        &camera_with(Vec::new()),
        &CursorSettings::default(),
        2000.0,
        geometry(),
    );
    for time_ms in [0.0, 500.0, 1000.5, 1999.0, 5000.0] {
        assert_eq!(sample_camera_track(&track, time_ms), idle_camera());
    }
}

// ─── Depth table and envelope ───────────────────────────────────────────────

#[test]
fn zoom_depth_table_matches_the_contract() {
    let expected = [1.25, 1.5, 1.8, 2.2, 3.5, 5.0];
    for (index, scale) in expected.iter().enumerate() {
        let depth = ZoomDepth::from_ordinal(index as i64 + 1);
        assert_eq!(depth.ordinal(), index as i64 + 1);
        assert_eq!(get_zoom_scale(depth), *scale);
    }
    // Index 0 is the guard value mirroring the TS `ZOOM_DEPTH_SCALES[1]` fallback.
    assert_eq!(ZOOM_DEPTH_SCALES[0], 1.25);
    assert_eq!(ZoomDepth::from_ordinal(0), ZoomDepth::Three);
    assert_eq!(ZoomDepth::from_ordinal(7), ZoomDepth::Three);
}

#[test]
fn strength_envelope_ramps_holds_then_fades() {
    let r = region("r1", 2000.0, 6000.0, ZoomDepth::Three);
    // lead_in_start 1477.425, zoom_in_end 3000, zoom_out_start 5500,
    // lead_out_end 6515.05 — all in REGION time (the -500 ms delay).
    assert_eq!(compute_region_strength(&r, 1900.0, None, None), 0.0);
    // The lead-in edge is a float boundary: assert the value, not its bits.
    assert!(compute_region_strength(&r, 1977.425, None, None).abs() < 1e-6);
    assert_eq!(compute_region_strength(&r, 4000.0, None, None), 1.0);
    assert_eq!(compute_region_strength(&r, 6000.0, None, None), 1.0);
    assert_eq!(compute_region_strength(&r, 7100.0, None, None), 0.0);

    let mut previous = -1.0;
    for index in 0..24 {
        let time_ms = 2000.0 + index as f64 * 60.0;
        let strength = compute_region_strength(&r, time_ms, None, None);
        assert!(strength >= previous, "envelope must not oscillate");
        assert!((0.0..=1.0).contains(&strength));
        previous = strength;
    }
    // Ease-out front-loads the ramp: half-way in is already above half out.
    assert!(compute_region_strength(&r, 2738.7125, None, None) > 0.5);
}

#[test]
fn focus_maps_to_the_stage_centre_and_back() {
    let g = geometry();
    let focus = ZoomFocus { cx: 0.25, cy: 0.75 };
    let t = compute_zoom_transform(&g, 2.0, 1.0, focus);
    assert_eq!(t.scale, 2.0);
    let focus_px_x = g.mask_x + focus.cx * g.mask_width;
    let focus_px_y = g.mask_y + focus.cy * g.mask_height;
    assert!((t.scale * focus_px_x + t.x - g.stage_width / 2.0).abs() < 1e-9);
    assert!((t.scale * focus_px_y + t.y - g.stage_height / 2.0).abs() < 1e-9);

    let back = compute_focus_from_transform(&g, 2.0, t.x, t.y);
    assert!((back.cx - focus.cx).abs() < 1e-9);
    assert!((back.cy - focus.cy).abs() < 1e-9);

    // Zero progress is the identity camera, whatever the focus says.
    let idle = compute_zoom_transform(&g, 2.0, 0.0, focus);
    assert_eq!((idle.scale, idle.x, idle.y), (1.0, 0.0, 0.0));
    // A degenerate geometry cannot produce a transform.
    let broken = CameraGeometry {
        stage_width: 0.0,
        stage_height: 1080.0,
        mask_x: 0.0,
        mask_y: 0.0,
        mask_width: 1920.0,
        mask_height: 1080.0,
    };
    assert_eq!(compute_zoom_transform(&broken, 2.0, 1.0, focus).scale, 1.0);
}

#[test]
fn focus_clamps_to_the_visible_window() {
    let (min_x, max_x, min_y, max_y) = get_focus_bounds_for_scale(2.0);
    assert_eq!((min_x, max_x), (0.25, 0.75));
    assert_eq!((min_y, max_y), (0.25, 0.75));
    let clamped = clamp_focus_to_scale(ZoomFocus { cx: 0.95, cy: 0.05 }, 2.0);
    assert_eq!((clamped.cx, clamped.cy), (0.75, 0.25));
}

// ─── Cursor-follow ──────────────────────────────────────────────────────────

#[test]
fn safe_zone_recentring_only_fires_when_the_cursor_leaves() {
    let centre = ZoomFocus { cx: 0.5, cy: 0.5 };
    // scale 2 → half span 0.25, inset 0.25*0.5 → safe box 0.375..0.625.
    let inside = recenter_focus_when_cursor_leaves_safe_zone(
        centre,
        ZoomFocus { cx: 0.6, cy: 0.4 },
        2.0,
        SNAP_TO_EDGES_RATIO,
    );
    assert_eq!((inside.cx, inside.cy), (0.5, 0.5));
    let outside = recenter_focus_when_cursor_leaves_safe_zone(
        centre,
        ZoomFocus { cx: 0.9, cy: 0.1 },
        2.0,
        SNAP_TO_EDGES_RATIO,
    );
    assert_eq!(
        (outside.cx, outside.cy),
        (0.75, 0.25),
        "must pan, then clamp"
    );
}

#[test]
fn cursor_follow_freezes_on_zoom_out_and_reseeds_backwards() {
    let telemetry = vec![sample(0.0, 0.4, 0.4), sample(1000.0, 0.9, 0.4)];
    let region_focus = ZoomFocus { cx: 0.5, cy: 0.5 };
    let mut state = CursorFollowState::new();
    let scale = 2.0;
    // Ramp-in below the 0.01 gate returns the (clamped) region focus untouched.
    assert_eq!(
        step_cursor_follow_focus(
            &mut state,
            &telemetry,
            100.0,
            scale,
            0.0,
            region_focus,
            false
        )
        .cx,
        0.5
    );
    // Full zoom: the follow state seeds and then tracks the cursor.
    let first = step_cursor_follow_focus(
        &mut state,
        &telemetry,
        500.0,
        scale,
        1.0,
        region_focus,
        false,
    );
    assert_eq!(
        (first.cx, first.cy),
        (0.5, 0.5),
        "first full-zoom step re-seeds"
    );
    let second = step_cursor_follow_focus(
        &mut state,
        &telemetry,
        700.0,
        scale,
        1.0,
        region_focus,
        false,
    );
    assert!(second.cx >= 0.5, "cursor moved right, focus must follow");
    // Fade-out after a full zoom freezes the last focus.
    let frozen = step_cursor_follow_focus(
        &mut state,
        &telemetry,
        900.0,
        scale,
        0.5,
        region_focus,
        false,
    );
    assert_eq!((frozen.cx, frozen.cy), (second.cx, second.cy));
}
