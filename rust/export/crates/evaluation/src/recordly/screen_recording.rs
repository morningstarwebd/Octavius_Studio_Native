//! The Screen Recording evaluation post-pass.
//!
//! Rust mirror of the TS parity seam
//! `render/shared/screen-recording-evaluation.ts::evaluateScreenRecordingForClip`
//! plus the `EvaluatedClip.recordly` field of
//! `render/shared/evaluated-scene.ts`. It is the ONLY place the native
//! evaluator touches screen-recording state, and it adds no new authority: it
//! reads `clip.details.recordly` from the snapshot, delegates every number to
//! the domain modules in this directory, and writes the result into the already
//! evaluated clip.
//!
//! Determinism: nothing here reads a wall clock or a frame index. The camera
//! comes from the 1/60 s source-time track (see [`super::camera`]), sampled at
//! CLIP-LOCAL time (`time_ms - clip.display.from`), so a seek and a continuous
//! play to the same timestamp agree. The track cache only ever returns a track
//! built from the key it is looked up with, so it cannot change a result.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use ner_snapshot::{Clip, ProjectState};
use serde_json::Value;

use super::appearance::{
    project_cursor_through_crop, resolve_camera_geometry, BASE_PREVIEW_HEIGHT, BASE_PREVIEW_WIDTH,
};
use super::camera::{build_camera_track, sample_camera_track, CameraTrack};
use super::cursor::evaluate_cursor;
use super::frame::{
    idle_camera, CameraGeometry, EvaluatedScreenRecording, RecordlyCameraFrame, RecordlyCursorFrame,
};
use super::schema::read_recordly_data;
use super::types::RecordlyClipData;
use crate::types::{EvaluatedClip, EvaluatedTransform, FrameContext};

/// Hard ceiling on distinct cached tracks, so a long session cannot grow the
/// cache without bound (the TS seam caps it at 24; native keeps fewer because
/// each track is a full `duration × 60 Hz` sample set).
const MAX_CACHED_TRACKS: usize = 8;

/// One clip's screen-recording inputs, mirroring the TS scene input object.
#[derive(Clone, Debug)]
pub struct ScreenRecordingSceneInput<'a> {
    pub data: &'a RecordlyClipData,
    pub details: &'a HashMap<String, Value>,
    pub clip_local_ms: f64,
    pub duration_ms: f64,
    pub stage_width: f64,
    pub stage_height: f64,
    pub video_width: f64,
    pub video_height: f64,
}

// ─── Track cache ────────────────────────────────────────────────────────────

struct CachedTrack {
    /// The data the track was built from; a lookup only hits when it is equal.
    data: RecordlyClipData,
    track: Arc<CameraTrack>,
}

#[derive(Default)]
struct TrackCache {
    /// Oldest insertion first (FIFO eviction).
    entries: Vec<(String, CachedTrack)>,
}

impl TrackCache {
    fn get_or_build(
        &mut self,
        key: &str,
        data: &RecordlyClipData,
        duration_ms: f64,
        geometry: CameraGeometry,
    ) -> Arc<CameraTrack> {
        if let Some((_, entry)) = self.entries.iter().find(|(cached, _)| cached == key) {
            if entry.data == *data {
                return Arc::clone(&entry.track);
            }
        }
        let track = Arc::new(build_camera_track(
            &data.camera,
            &data.cursor,
            duration_ms,
            geometry,
        ));
        self.entries.retain(|(cached, _)| cached != key);
        self.entries.push((
            key.to_string(),
            CachedTrack {
                data: data.clone(),
                track: Arc::clone(&track),
            },
        ));
        if self.entries.len() > MAX_CACHED_TRACKS {
            self.entries.remove(0);
        }
        track
    }
}

fn track_cache() -> &'static Mutex<TrackCache> {
    static CACHE: OnceLock<Mutex<TrackCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(TrackCache::default()))
}

/// Sample (or build, once) the camera track for a clip.
///
/// A clip with no zoom regions cannot move the camera: every sample of its
/// track is the identity, so the track is skipped entirely and [`idle_camera`]
/// is returned. That is the common case and keeps non-zooming recordings at
/// zero extra cost per frame.
fn camera_for(
    data: &RecordlyClipData,
    key: String,
    duration_ms: f64,
    geometry: CameraGeometry,
    clip_local_ms: f64,
) -> RecordlyCameraFrame {
    if !data.enabled {
        return idle_camera();
    }
    // A recording that generated transform keyframes owns the camera motion.
    // The track must stay idle or the same zoom is applied twice.
    if data.camera.keyframes_driven || data.camera.regions.is_empty() {
        return idle_camera();
    }
    let lock_result = track_cache().lock();
    // A poisoned mutex only means another evaluator thread panicked while
    // holding it; the cache itself is still structurally sound.
    let mut cache = match lock_result {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let track = cache.get_or_build(&key, data, duration_ms, geometry);
    drop(cache);
    sample_camera_track(&track, clip_local_ms)
}

// ─── Video size ─────────────────────────────────────────────────────────────

fn positive_number(value: Option<&Value>, max: f64) -> Option<f64> {
    let parsed = value?.as_f64()?;
    if parsed.is_finite() && parsed > 0.0 && parsed <= max {
        Some(parsed)
    } else {
        None
    }
}

/// Native pixel size of the recording, preferring the capture metadata — the
/// TS `resolveRecordingVideoSize` contract. `capture` is not part of the parsed
/// domain model (it belongs to the other migration track), so it is read
/// straight from the JSON bag here.
pub fn resolve_recording_video_size(details: &HashMap<String, Value>) -> (f64, f64) {
    let recordly = details.get("recordly");
    let capture = recordly.and_then(|value| value.get("capture"));
    if let Some(capture) = capture {
        // `bounded(0, 65535, 0)` in the TS schema; only a positive pair counts.
        let width = positive_number(capture.get("captureWidth"), 65535.0).unwrap_or(0.0);
        let height = positive_number(capture.get("captureHeight"), 65535.0).unwrap_or(0.0);
        if width > 0.0 && height > 0.0 {
            return (width, height);
        }
    }
    let width = positive_number(details.get("width"), f64::MAX).unwrap_or(0.0);
    let height = positive_number(details.get("height"), f64::MAX).unwrap_or(0.0);
    if width > 0.0 && height > 0.0 {
        return (width, height);
    }
    // A zero-size video degenerates the padded layout (scale 0 → empty mask),
    // so the stage short sides stand in, as in the TS fallback.
    (BASE_PREVIEW_WIDTH, BASE_PREVIEW_HEIGHT)
}

// ─── Scene evaluation ───────────────────────────────────────────────────────

/// Cursor overlay for one timestamp, projected through the appearance crop
/// (TS `evaluateCursorFrame`).
fn cursor_frame(
    data: &RecordlyClipData,
    clip_local_ms: f64,
    stage_width: f64,
) -> Option<RecordlyCursorFrame> {
    if !data.enabled {
        return None;
    }
    let raw = evaluate_cursor(&data.cursor, clip_local_ms, stage_width, stage_width)?;
    let projected = project_cursor_through_crop(raw.cx, raw.cy, &data.appearance.crop_region);
    let (cx, cy) = projected?;
    Some(RecordlyCursorFrame { cx, cy, ..raw })
}

/// Evaluate camera + cursor for a clip at clip-local time. Mirrors TS
/// `evaluateScreenRecordingScene`.
pub fn evaluate_screen_recording(
    input: &ScreenRecordingSceneInput<'_>,
) -> EvaluatedScreenRecording {
    let geometry = resolve_camera_geometry(
        &input.data.appearance,
        input.stage_width,
        input.stage_height,
        input.video_width,
        input.video_height,
    );
    let key = format!(
        "{:.6}|{:.6}|{:.6}|{:.6}|{:.6}|{:.6}|{:.6}",
        input.duration_ms,
        geometry.stage_width,
        geometry.stage_height,
        geometry.mask_x,
        geometry.mask_y,
        geometry.mask_width,
        geometry.mask_height
    );
    let camera = camera_for(
        input.data,
        key,
        input.duration_ms,
        geometry,
        input.clip_local_ms,
    );
    EvaluatedScreenRecording {
        camera,
        cursor: cursor_frame(input.data, input.clip_local_ms, input.stage_width),
        geometry,
        enabled: input.data.enabled,
        appearance: input.data.appearance.clone(),
    }
}

/// The clip-local, display-relative time the whole per-frame consumer chain
/// uses: playhead relative to the clip's display start, clamped into the clip.
fn clip_local_ms(time_ms: f64, display_from: f64, duration_ms: f64) -> f64 {
    if !time_ms.is_finite() {
        return 0.0;
    }
    (time_ms - display_from).clamp(0.0, duration_ms)
}

/// Canonical screen-recording evaluation for one source clip — the TS
/// `evaluateScreenRecordingForClip` contract. `None` when the clip carries no
/// (or a non-object) `details.recordly`, so every other clip is untouched.
pub fn screen_recording_for_clip(
    clip: &Clip,
    time_ms: f64,
    stage_width: f64,
    stage_height: f64,
) -> Option<EvaluatedScreenRecording> {
    let data = read_recordly_data(&clip.details)?;
    let duration_ms = (clip.display.to - clip.display.from).max(0.0);
    let clip_local = clip_local_ms(time_ms, clip.display.from, duration_ms);
    let (video_width, video_height) = resolve_recording_video_size(&clip.details);
    Some(evaluate_screen_recording(&ScreenRecordingSceneInput {
        data: &data,
        details: &clip.details,
        clip_local_ms: clip_local,
        duration_ms,
        stage_width,
        stage_height,
        video_width,
        video_height,
    }))
}

// ─── Transform composition ──────────────────────────────────────────────────

/// Compose the screen-recording camera into an already evaluated clip
/// transform. The camera is a stage-space similarity
/// `p' = scale * p + (x, y)` (origin at the stage top-left — the same contract
/// the preview layer applies as `translate() scale()` with `transformOrigin:
/// 0 0`), and the clip transform places its box pivot at `x + anchor * box`.
/// Folding one into the other therefore keeps the pivot identity true by:
///
/// ```text
/// scale' = camera.scale * scale
/// x'     = camera.scale * (x + anchor_x * box_w) + camera.x - anchor_x * box_w
/// ```
///
/// A uniform scale commutes with the clip rotation, so `rotate` and the anchor
/// stay; `apply_raster_scale` runs later and multiplies every stage-space
/// length, which this form survives unchanged.
pub fn compose_camera_into_transform(
    transform: &mut EvaluatedTransform,
    camera: &RecordlyCameraFrame,
) {
    let scale = camera.transform.scale;
    let shift_x = camera.transform.x;
    let shift_y = camera.transform.y;
    if !scale.is_finite()
        || !shift_x.is_finite()
        || !shift_y.is_finite()
        || scale <= 0.0
        || (scale - 1.0).abs() < 1e-12
    {
        return;
    }
    let pivot_x = transform.anchor_x * transform.width;
    let pivot_y = transform.anchor_y * transform.height;
    transform.x = scale * (transform.x + pivot_x) + shift_x - pivot_x;
    transform.y = scale * (transform.y + pivot_y) + shift_y - pivot_y;
    transform.scale_x *= scale;
    transform.scale_y *= scale;
}

// ─── Post-pass ──────────────────────────────────────────────────────────────

/// Fold the screen-recording overlay into the evaluated clips of one frame.
///
/// Called by the crate root after `transition_eval` and before the z-order
/// sort, so the zoom composes with the transform the clip already carries.
/// Clips without `details.recordly` are left byte-identical.
pub fn apply_screen_recording_pass(
    project: &ProjectState,
    ctx: &FrameContext,
    clips: &mut [EvaluatedClip],
) {
    if clips.is_empty()
        || !project
            .clips
            .iter()
            .any(|clip| clip.details.contains_key("recordly"))
    {
        return;
    }
    let stage_width = f64::from(ctx.width);
    let stage_height = f64::from(ctx.height);
    let mut by_id: HashMap<&str, &Clip> = HashMap::with_capacity(project.clips.len());
    for clip in &project.clips {
        by_id.insert(clip.id.as_str(), clip);
    }

    for clip in clips {
        let Some(source) = by_id.get(clip.clip_id.as_str()).copied() else {
            continue;
        };
        if !source.details.contains_key("recordly") {
            continue;
        }
        let Some(evaluated) =
            screen_recording_for_clip(source, ctx.time_ms, stage_width, stage_height)
        else {
            continue;
        };
        compose_camera_into_transform(&mut clip.transform, &evaluated.camera);
        clip.recordly = Some(evaluated);
    }
}

/// Does this clip's `details` bag ask for a screen-recording overlay?
///
/// The playback fast path presents the decoded frame with no evaluation and no
/// compositor, so it cannot show the camera zoom, the cursor or the frame box,
/// and must refuse any clip the pass above may touch. The answer is
/// deliberately conservative: only `enabled: false` — the one state where the
/// pass attaches nothing at all — clears a clip, because an unparsable or
/// partially authored bag still reaches the generic path, which parses it there.
pub fn details_requests_recording(details: &HashMap<String, Value>) -> bool {
    match details.get("recordly") {
        None => false,
        Some(bag) => bag.get("enabled").and_then(Value::as_bool) != Some(false),
    }
}
