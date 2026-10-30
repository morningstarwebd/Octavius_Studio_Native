//! Camera evaluation: zoom regions, cursor-follow and spring smoothing.
//!
//! Mirror of `recordly/camera.ts` (the cursor-follow half lives in
//! [`super::cursor_follow`]).
//!
//! Determinism strategy: the camera track is built once for a clip by stepping
//! the same spring / cursor-follow state the source exporter advances per frame,
//! at a fixed 1/60 s of SOURCE time. Preview and export then *sample* the
//! track, so a seek and a continuous playback to the same timestamp agree, no
//! matter the render cadence.

use super::cursor_follow::{step_cursor_follow_focus, CursorFollowState};
use super::spring::{get_zoom_spring_config, step_spring_value, SpringConfig, SpringState};
use super::zoom_regions::{find_dominant_region, get_zoom_scale};
use super::{
    default_camera_geometry, idle_camera, CameraGeometry, CameraSettings, CameraTransform,
    CursorSettings, RecordlyCameraFrame, ZoomFocus, ZoomMode, ZoomRegion, CAMERA_TRACK_STEP_MS,
};

/// `computeZoomTransform` — screen-space transform for a zoom camera.
pub fn compute_zoom_transform(
    geometry: &CameraGeometry,
    zoom_scale: f64,
    zoom_progress: f64,
    focus: ZoomFocus,
) -> CameraTransform {
    if geometry.stage_width <= 0.0
        || geometry.stage_height <= 0.0
        || geometry.mask_width <= 0.0
        || geometry.mask_height <= 0.0
    {
        return CameraTransform {
            scale: 1.0,
            x: 0.0,
            y: 0.0,
        };
    }

    let progress = zoom_progress.clamp(0.0, 1.0);
    let focus_px_x = geometry.mask_x + focus.cx * geometry.mask_width;
    let focus_px_y = geometry.mask_y + focus.cy * geometry.mask_height;
    let center_x = geometry.stage_width / 2.0;
    let center_y = geometry.stage_height / 2.0;
    let scale = 1.0 + (zoom_scale - 1.0) * progress;
    let final_x = center_x - focus_px_x * zoom_scale;
    let final_y = center_y - focus_px_y * zoom_scale;

    CameraTransform {
        scale,
        x: final_x * progress,
        y: final_y * progress,
    }
}

/// `computeFocusFromTransform` — the inverse of [`compute_zoom_transform`].
pub fn compute_focus_from_transform(
    geometry: &CameraGeometry,
    zoom_scale: f64,
    x: f64,
    y: f64,
) -> ZoomFocus {
    if geometry.stage_width <= 0.0
        || geometry.stage_height <= 0.0
        || geometry.mask_width <= 0.0
        || geometry.mask_height <= 0.0
        || zoom_scale <= 0.0
    {
        return ZoomFocus::center();
    }
    let focus_px_x = (geometry.stage_width / 2.0 - x) / zoom_scale;
    let focus_px_y = (geometry.stage_height / 2.0 - y) / zoom_scale;
    ZoomFocus {
        cx: (focus_px_x - geometry.mask_x) / geometry.mask_width,
        cy: (focus_px_y - geometry.mask_y) / geometry.mask_height,
    }
}

/// `SceneZoomTarget` — what the camera wants to be showing at one instant.
struct SceneZoomTarget {
    region: Option<ZoomRegion>,
    scale: f64,
    focus: ZoomFocus,
    progress: f64,
}

/// `resolveSceneZoomTarget`.
fn resolve_scene_zoom_target(
    camera: &CameraSettings,
    cursor: &CursorSettings,
    time_ms: f64,
    follow_state: &mut CursorFollowState,
) -> SceneZoomTarget {
    let dominant = find_dominant_region(&camera.regions, time_ms, camera);
    let region = match &dominant.region {
        Some(region) if dominant.strength > 0.0 => region.clone(),
        _ => {
            return SceneZoomTarget {
                region: None,
                scale: 1.0,
                focus: ZoomFocus::center(),
                progress: 0.0,
            }
        }
    };

    let scale = get_zoom_scale(region.depth);
    let follow_active = camera.cursor_follow
        && !camera.classic_mode
        && !matches!(region.mode, Some(ZoomMode::Manual))
        && !cursor.telemetry.is_empty();

    let focus = if follow_active {
        step_cursor_follow_focus(
            follow_state,
            &cursor.telemetry,
            time_ms,
            scale,
            dominant.strength,
            region.focus,
            cursor.loop_,
        )
    } else {
        region.focus
    };

    SceneZoomTarget {
        region: Some(region),
        scale,
        focus,
        progress: dominant.strength,
    }
}

/// `CameraTrack` — one sample per 1/60 s of source time.
///
/// `f32` storage is deliberate: the TypeScript keeps the track in
/// `Float32Array` / `Int32Array`, and storing the same precision keeps the two
/// engines bit-comparable after the sample lerp.
#[derive(Clone, Debug)]
pub struct CameraTrack {
    pub step_ms: f64,
    /// Number of samples, inclusive of `t = 0`.
    pub count: usize,
    pub scale: Vec<f32>,
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    pub focus_x: Vec<f32>,
    pub focus_y: Vec<f32>,
    pub strength: Vec<f32>,
    pub zoom: Vec<f32>,
    pub region_index: Vec<i32>,
    pub region_ids: Vec<String>,
    pub motion_blur: f64,
    pub geometry: CameraGeometry,
}

/// `buildCameraTrack` — the deterministic per-clip camera track.
pub fn build_camera_track(
    camera: &CameraSettings,
    cursor: &CursorSettings,
    duration_ms: f64,
    geometry: CameraGeometry,
) -> CameraTrack {
    let total_ms = duration_ms.max(0.0).round();
    let count = (total_ms / CAMERA_TRACK_STEP_MS).floor() as usize + 1;
    let mut track = CameraTrack {
        step_ms: CAMERA_TRACK_STEP_MS,
        count,
        scale: vec![0.0; count],
        x: vec![0.0; count],
        y: vec![0.0; count],
        focus_x: vec![0.0; count],
        focus_y: vec![0.0; count],
        strength: vec![0.0; count],
        zoom: vec![0.0; count],
        region_index: vec![-1; count],
        region_ids: camera.regions.iter().map(|r| r.id.clone()).collect(),
        motion_blur: camera.zoom_motion_blur,
        geometry,
    };

    let mut follow_state = CursorFollowState::new();
    let mut spring_scale = SpringState::new(1.0);
    let mut spring_x = SpringState::new(0.0);
    let mut spring_y = SpringState::new(0.0);
    let spring_config: SpringConfig =
        get_zoom_spring_config(camera.zoom_smoothness, &camera.spring);

    for index in 0..count {
        let time_ms = index as f64 * CAMERA_TRACK_STEP_MS;
        let target = resolve_scene_zoom_target(camera, cursor, time_ms, &mut follow_state);
        let projected =
            compute_zoom_transform(&geometry, target.scale, target.progress, target.focus);

        let applied = if camera.classic_mode {
            spring_scale.reset(projected.scale);
            spring_x.reset(projected.x);
            spring_y.reset(projected.y);
            projected
        } else {
            CameraTransform {
                scale: step_spring_value(
                    &mut spring_scale,
                    projected.scale,
                    CAMERA_TRACK_STEP_MS,
                    &spring_config,
                ),
                x: step_spring_value(
                    &mut spring_x,
                    projected.x,
                    CAMERA_TRACK_STEP_MS,
                    &spring_config,
                ),
                y: step_spring_value(
                    &mut spring_y,
                    projected.y,
                    CAMERA_TRACK_STEP_MS,
                    &spring_config,
                ),
            }
        };

        track.scale[index] = applied.scale as f32;
        track.x[index] = applied.x as f32;
        track.y[index] = applied.y as f32;
        track.focus_x[index] = target.focus.cx as f32;
        track.focus_y[index] = target.focus.cy as f32;
        track.strength[index] = target.progress as f32;
        track.zoom[index] = target.scale as f32;
        // `regionIds.indexOf(region.id)` over the same table `camera.regions`
        // was built from, so the position in that list is the sample's region.
        track.region_index[index] = match &target.region {
            Some(region) => camera
                .regions
                .iter()
                .position(|candidate| candidate.id == region.id)
                .map(|position| position as i32)
                .unwrap_or(-1),
            None => -1,
        };
    }

    track
}

fn lerp(a: f32, b: f32, t: f64) -> f64 {
    let (a, b) = (a as f64, b as f64);
    a + (b - a) * t
}

/// `sampleCameraTrack` — read the track at an arbitrary source time.
pub fn sample_camera_track(track: &CameraTrack, time_ms: f64) -> RecordlyCameraFrame {
    if track.count == 0 {
        return idle_camera();
    }
    let position = if time_ms.is_finite() {
        time_ms.max(0.0) / track.step_ms
    } else {
        0.0
    };
    let lower = position.floor().max(0.0) as usize;
    let lower = lower.min(track.count - 1);
    let upper = (lower + 1).min(track.count - 1);
    let t = (position - lower as f64).clamp(0.0, 1.0);

    let strength = lerp(track.strength[lower], track.strength[upper], t);
    let zoom = lerp(track.zoom[lower], track.zoom[upper], t);
    let region_index = if strength > 0.0 {
        track.region_index[lower]
    } else {
        -1
    };

    RecordlyCameraFrame {
        active: strength > 0.0,
        scale: zoom,
        strength,
        focus: ZoomFocus {
            cx: lerp(track.focus_x[lower], track.focus_x[upper], t),
            cy: lerp(track.focus_y[lower], track.focus_y[upper], t),
        },
        region_id: if region_index >= 0 {
            track.region_ids.get(region_index as usize).cloned()
        } else {
            None
        },
        motion_blur: if strength > 0.0 {
            track.motion_blur
        } else {
            0.0
        },
        transform: CameraTransform {
            scale: lerp(track.scale[lower], track.scale[upper], t),
            x: lerp(track.x[lower], track.x[upper], t),
            y: lerp(track.y[lower], track.y[upper], t),
        },
    }
}

/// `evaluateCameraAt` — convenience wrapper: build once, sample once.
pub fn evaluate_camera_at(
    camera: &CameraSettings,
    cursor: &CursorSettings,
    duration_ms: f64,
    time_ms: f64,
    geometry: Option<CameraGeometry>,
) -> RecordlyCameraFrame {
    let geometry = geometry.unwrap_or_else(default_camera_geometry);
    sample_camera_track(
        &build_camera_track(camera, cursor, duration_ms, geometry),
        time_ms,
    )
}
