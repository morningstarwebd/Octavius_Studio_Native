//! Composition seams: how the camera folds into the clip transform, how the
//! scene entry point caches its track, and how recording coordinates become
//! stage coordinates.

use std::collections::HashMap;

use serde_json::{json, Value};

use crate::recordly::appearance::{project_cursor_through_crop, resolve_camera_geometry};
use crate::recordly::camera::{build_camera_track, sample_camera_track};
use crate::recordly::frame::idle_camera;
use crate::recordly::screen_recording::{
    compose_camera_into_transform, details_requests_recording, evaluate_screen_recording,
    resolve_recording_video_size, ScreenRecordingSceneInput,
};
use crate::recordly::settings::{AppearanceSettings, CropRegion, CursorSettings, Padding};
use crate::recordly::types::{RecordlyClipData, ZoomDepth};

use super::{camera_frame, camera_with, region, sample, transform};

#[test]
fn compose_folds_the_camera_around_the_box_pivot() {
    // Identity camera → byte-identical transform (protects existing output).
    let mut identity = transform(10.0, 20.0, 400.0, 300.0);
    let before = (identity.x, identity.y, identity.scale_x, identity.scale_y);
    compose_camera_into_transform(&mut identity, &camera_frame(1.0, 123.0, 456.0));
    assert_eq!(
        (identity.x, identity.y, identity.scale_x, identity.scale_y),
        before,
        "scale 1 must not translate"
    );

    let mut zoomed = transform(10.0, 20.0, 400.0, 300.0);
    compose_camera_into_transform(&mut zoomed, &camera_frame(2.0, -100.0, -50.0));
    // pivot (200, 150): x' = 2*(10+200) - 100 - 200, y' = 2*(20+150) - 50 - 150.
    assert_eq!((zoomed.x, zoomed.y), (120.0, 140.0));
    assert_eq!((zoomed.scale_x, zoomed.scale_y), (2.0, 2.0));
    assert_eq!(zoomed.rotate, 0.0);

    // Non-finite or non-positive camera scales are rejected, not propagated.
    for bad in [
        camera_frame(f64::NAN, 0.0, 0.0),
        camera_frame(0.0, 1.0, 1.0),
    ] {
        let mut guarded = transform(10.0, 20.0, 400.0, 300.0);
        compose_camera_into_transform(&mut guarded, &bad);
        assert_eq!((guarded.x, guarded.y, guarded.scale_x), (10.0, 20.0, 1.0));
    }
}

#[test]
fn video_size_prefers_capture_metadata() {
    let mut details: HashMap<String, Value> = HashMap::new();
    assert_eq!(resolve_recording_video_size(&details), (1920.0, 1080.0));

    details.insert("width".into(), json!(2560));
    details.insert("height".into(), json!(1440));
    assert_eq!(resolve_recording_video_size(&details), (2560.0, 1440.0));

    details.insert(
        "recordly".into(),
        json!({ "capture": { "captureWidth": 3000, "captureHeight": 2000 } }),
    );
    assert_eq!(resolve_recording_video_size(&details), (3000.0, 2000.0));

    details.insert(
        "recordly".into(),
        json!({ "capture": { "captureWidth": 0, "captureHeight": 70000 } }),
    );
    assert_eq!(resolve_recording_video_size(&details), (2560.0, 1440.0));
}

#[test]
fn only_a_disabled_recording_clears_the_playback_fast_path() {
    // `details_requests_recording` is the fast path's refusal test: it renders no
    // evaluation and no compositor, so any bag the recording pass may touch has to
    // keep the generic path. Only `enabled: false` — where the pass attaches
    // nothing — and the absence of a bag clear a clip.
    let mut details: HashMap<String, Value> = HashMap::new();
    assert!(!details_requests_recording(&details), "no bag, no overlay");

    details.insert("recordly".into(), json!({ "enabled": false }));
    assert!(
        !details_requests_recording(&details),
        "an explicitly disabled recording paints nothing"
    );

    details.insert("recordly".into(), json!({ "enabled": true }));
    assert!(details_requests_recording(&details));

    // Conservative by design: a bag the schema cannot read still reaches the
    // generic path, which decides what to paint from it.
    details.insert("recordly".into(), json!("nope"));
    assert!(
        details_requests_recording(&details),
        "unparsable must not claim the fast path"
    );
    details.insert("recordly".into(), json!({ "camera": {} }));
    assert!(
        details_requests_recording(&details),
        "a bag with no `enabled` field is the enabled default"
    );
}

#[test]
fn scene_evaluation_is_cadence_independent_and_clip_local() {
    let data = RecordlyClipData {
        camera: camera_with(vec![region("r1", 500.0, 3000.0, ZoomDepth::Three)]),
        cursor: CursorSettings {
            telemetry: vec![sample(0.0, 0.3, 0.3), sample(2000.0, 0.7, 0.6)],
            ..Default::default()
        },
        ..Default::default()
    };
    let details: HashMap<String, Value> = HashMap::new();
    let input = ScreenRecordingSceneInput {
        data: &data,
        details: &details,
        clip_local_ms: 2500.0,
        duration_ms: 6000.0,
        stage_width: 1920.0,
        stage_height: 1080.0,
        video_width: 1920.0,
        video_height: 1080.0,
    };
    let first = evaluate_screen_recording(&input);
    // The same time twice (cache hit) and a fresh build must agree exactly.
    assert_eq!(first, evaluate_screen_recording(&input));
    let direct = sample_camera_track(
        &build_camera_track(&data.camera, &data.cursor, 6000.0, first.geometry),
        2500.0,
    );
    assert_eq!(first.camera, direct);
    assert_eq!(first.camera.strength, 1.0);
    assert_eq!(first.geometry.stage_width, 1920.0);
    assert!(first.geometry.is_usable());
    assert!(first.cursor.is_some());

    // Different data under the same key shape must not reuse a stale track.
    let mut other = data.clone();
    other.camera.regions[0].depth = ZoomDepth::Six;
    let other_input = ScreenRecordingSceneInput {
        data: &other,
        ..input
    };
    assert!(
        (evaluate_screen_recording(&other_input).camera.scale - 5.0).abs() < 1e-6,
        "depth 6 → 5.0"
    );

    // Disabled recordings are the identity camera and no overlay.
    let mut off = data.clone();
    off.enabled = false;
    let off = evaluate_screen_recording(&ScreenRecordingSceneInput {
        data: &off,
        ..input
    });
    assert_eq!(off.camera, idle_camera());
    assert!(off.cursor.is_none());
}

#[test]
fn crop_projection_maps_recording_coords_into_the_visible_rect() {
    let full = CropRegion::full();
    assert_eq!(
        project_cursor_through_crop(0.4, 0.6, &full),
        Some((0.4, 0.6))
    );
    let half = CropRegion {
        x: 0.0,
        y: 0.0,
        width: 0.5,
        height: 0.5,
    };
    assert_eq!(
        project_cursor_through_crop(0.25, 0.25, &half),
        Some((0.5, 0.5))
    );
    assert!(project_cursor_through_crop(0.9, 0.5, &half).is_none());

    // Padding shrinks the mask inside the stage; the camera works in stage px.
    let appearance = AppearanceSettings {
        padding: Padding {
            top: 0.0,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
            linked: Some(true),
        },
        ..Default::default()
    };
    let g = resolve_camera_geometry(&appearance, 1920.0, 1080.0, 1920.0, 1080.0);
    assert!((g.mask_width - 1920.0).abs() < 1e-9);
    assert!((g.mask_x - 0.0).abs() < 1e-9);
}
