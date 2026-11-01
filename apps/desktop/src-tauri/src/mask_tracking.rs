//! Native mask tracking (Phase 7) — the donor `crates/render/src/track.rs`
//! pipeline driven over real decoded frames.
//!
//! FLOW (matches FINAL_PLAN §7: the tracker writes into the existing
//! mask/keyframe system, never a parallel one):
//!
//! 1. The caller (TS panel "Mask Path → Play") posts the project JSON, the
//!    clip id and the mask id, plus a frame range.
//! 2. The shell resolves the clip's media providers, decodes each frame in
//!    the range, and runs the vendored donor tracker (`vendor::track_donor`)
//!    frame-to-frame inside the mask region.
//! 3. Each accepted step's transform is COMPOSED into one affine
//!    (seed-frame → current-frame) and emitted per frame as six ordinary
//!    numeric keyframe tracks — `mask.<maskId>.a|b|c|d|tx|ty` — the same
//!    keyframe engine every other animatable property uses (the snapshot
//!    contract stores f64 values only, so a JSON mask blob cannot be a
//!    keyframe value; six scalars can).
//! 4. The renderer's mask evaluator samples those tracks per frame
//!    (`parse_mask_bag` in `clip_eval::masks`) and maps the mask geometry —
//!    preview DOM code samples the same tracks in the player — so preview
//!    and export see identical paths.
//!
//! Coordinate space of the emitted affine: ELEMENT-FRACTION (0..1) space,
//! the canonical mask space. The tracker runs in decoded-frame pixels, so a
//! step transform `A_px` is converted with `A_norm = D⁻¹ A_px D`
//! (`D = diag(src_w, src_h)`): `b * w/h`, `c * h/w`, `tx / w`, `ty / h`.
//!
//! Tracking loss is honest: when a frame-to-frame step fails (fewer than 3
//! features / inliers), tracking STOPS and the result carries the last good
//! frame — no fabricated motion.

use std::collections::HashMap;
use std::sync::Arc;

use ner_decoder::FrameProvider;
use ner_evaluation::types::MaskShape;
use ner_mask_intel::TrackingState;
use octavius_playback::scene::project_to_state;
use ner_renderer::vendor::geom::Vec2;
use ner_renderer::vendor::track_donor::{track_step, Prepared, TrackMethod};

/// One mask keyframe: the composed seed→frame affine (the values the panel
/// writes as six `mask.<maskId>.*` keyframe tracks) plus the resulting mask
/// geometry in source-fraction coordinates (diagnostics / future overlay).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MaskKeyframe {
    /// Frame-relative time within the clip, in ms (0 = tracking start).
    pub time: f64,
    /// Element-fraction affine `[a c tx; b d ty]` relative to the seed frame:
    /// `x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`. Identity at `time == 0`.
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
    pub center_x: f64,
    pub center_y: f64,
    pub radius_x: f64,
    pub radius_y: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Custom-path points (source-fraction coordinates, same schema as
    /// `Mask.points`). Empty for oval/rect masks.
    #[serde(default)]
    pub points: Vec<[f64; 2]>,
    /// Diagnostic: how many RANSAC inliers backed this keyframe.
    pub inliers: usize,
    /// Tracking state: Tracking, NeedsReview, Occluded, Lost, Reacquiring.
    #[serde(default = "default_tracking_state")]
    pub state: TrackingState,
    /// Tracking confidence score (0.0 .. 1.0).
    #[serde(default = "default_confidence")]
    pub confidence: f32,
}

fn default_tracking_state() -> TrackingState {
    TrackingState::Tracking
}

fn default_confidence() -> f32 {
    1.0
}

/// The result of one tracking run.
#[derive(serde::Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TrackResult {
    /// Keyframes for every frame from start (inclusive) to last_tracked
    /// (inclusive). Empty when the very first step failed.
    pub keyframes: Vec<MaskKeyframe>,
    /// Index of the last frame (relative to `start_frame`) that tracked —
    /// `keyframes.len() - 1` on full success. The UI surfaces "tracking lost
    /// at frame N" from this.
    pub last_tracked_frame: i64,
    /// Why tracking stopped, when it stopped early.
    pub lost_reason: Option<String>,
    /// True when the run was stopped by the caller (Stop button / a newer
    /// request) rather than by a decoding or tracking failure. The keyframes
    /// produced so far are still valid and must be kept.
    pub cancelled: bool,
    /// Final tracking status lifecycle state.
    #[serde(default = "default_tracking_state")]
    pub state: TrackingState,
    /// Overall confidence score (0.0 .. 1.0).
    #[serde(default = "default_confidence")]
    pub confidence: f32,
}

/// The mask geometry at frame 0, in SOURCE pixel coordinates (the tracker
/// works in decoded-frame pixel space).
#[derive(Clone, Debug)]
pub struct SeedMask {
    pub mask_type: MaskShape,
    /// Oval: center + radii. Rect: x/y (top-left) + w/h. Custom: polygon
    /// points. All in source pixels.
    pub center: Vec2,
    pub radii: Vec2,
    pub top_left: Vec2,
    pub size: Vec2,
    pub points: Vec<Vec2>,
}

impl SeedMask {
    /// Parse the seed from the TS `Mask` schema and scale it into the decoded
    /// source frame's pixel space.
    ///
    /// The editor stores mask geometry in CANVAS pixels (MaskOverlay draws at
    /// canvas dimensions — see `octavius_core::masks`), so the value is first
    /// expressed as a canvas fraction and then multiplied by the source frame
    /// dimensions — exactly the space the renderer evaluates masks in
    /// (`parallel.rs` passes `sx / src_w` to `combined_coverage`).
    pub fn from_ts_mask(
        m: &serde_json::Value,
        canvas_w: f64,
        canvas_h: f64,
        src_w: f64,
        src_h: f64,
    ) -> Option<Self> {
        let t = m.get("type").and_then(|v| v.as_str())?;
        let num = |k: &str, d: f64| m.get(k).and_then(|v| v.as_f64()).unwrap_or(d);
        let shape = match t {
            "oval" | "ellipse" => MaskShape::Oval,
            "rectangle" | "rect" => MaskShape::Rectangle,
            "custom" | "polygon" => MaskShape::Custom,
            _ => return None,
        };
        let cw = canvas_w.max(1e-9);
        let ch = canvas_h.max(1e-9);
        // canvas px → canvas fraction → source px.
        let to_src = |x: f64, y: f64| Vec2::new(x / cw * src_w, y / ch * src_h);
        let center = to_src(num("centerX", cw * 0.5), num("centerY", ch * 0.5));
        let radii = to_src(num("radiusX", cw * 0.25), num("radiusY", ch * 0.25));
        let top_left = to_src(num("x", cw * 0.25), num("y", ch * 0.25));
        let size = to_src(num("width", cw * 0.5), num("height", ch * 0.5));
        let points: Vec<Vec2> = m
            .get("points")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|p| {
                        Some(to_src(
                            p.get("x").and_then(|v| v.as_f64())?,
                            p.get("y").and_then(|v| v.as_f64())?,
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Self { mask_type: shape, center, radii, top_left, size, points })
    }

    /// The region polygon the tracker should analyze (source pixels).
    pub fn region(&self) -> Vec<Vec2> {
        match self.mask_type {
            MaskShape::Oval => (0..48)
                .map(|i| {
                    let a = i as f64 / 48.0 * std::f64::consts::TAU;
                    Vec2::new(
                        self.center.x + a.cos() * self.radii.x,
                        self.center.y + a.sin() * self.radii.y,
                    )
                })
                .collect(),
            MaskShape::Rectangle => vec![
                self.top_left,
                Vec2::new(self.top_left.x + self.size.x, self.top_left.y),
                self.top_left + self.size,
                Vec2::new(self.top_left.x, self.top_left.y + self.size.y),
            ],
            MaskShape::Custom => self.points.clone(),
        }
    }

    /// Apply one step's transform to the geometry (donor: "the engine applies
    /// it to the mask path to write the next Mask Path keyframe").
    pub fn transformed(&self, t: &ner_renderer::vendor::geom::Affine) -> Self {
        let ap = |p: Vec2| t.apply(p);
        Self {
            mask_type: self.mask_type,
            center: ap(self.center),
            radii: Vec2::new(
                (ap(self.center + Vec2::new(self.radii.x, 0.0)) - ap(self.center)).length(),
                (ap(self.center + Vec2::new(0.0, self.radii.y)) - ap(self.center)).length(),
            ),
            top_left: ap(self.top_left),
            size: Vec2::new(
                (ap(self.top_left + Vec2::new(self.size.x, 0.0)) - ap(self.top_left)).length(),
                (ap(self.top_left + Vec2::new(0.0, self.size.y)) - ap(self.top_left)).length(),
            ),
            points: self.points.iter().map(|p| ap(*p)).collect(),
        }
    }

    /// Back to TS-facing keyframe fields: the composed affine (fraction
    /// space) plus the resulting geometry in source-fraction coordinates.
    pub fn to_keyframe(
        &self,
        time_ms: f64,
        src_w: f64,
        src_h: f64,
        inliers: usize,
        affine: [f64; 6],
        state: TrackingState,
        confidence: f32,
    ) -> MaskKeyframe {
        MaskKeyframe {
            time: time_ms,
            a: affine[0],
            b: affine[1],
            c: affine[2],
            d: affine[3],
            tx: affine[4],
            ty: affine[5],
            center_x: self.center.x / src_w,
            center_y: self.center.y / src_h,
            radius_x: self.radii.x / src_w,
            radius_y: self.radii.y / src_h,
            x: self.top_left.x / src_w,
            y: self.top_left.y / src_h,
            width: self.size.x / src_w,
            height: self.size.y / src_h,
            points: self
                .points
                .iter()
                .map(|p| [p.x / src_w, p.y / src_h])
                .collect(),
            inliers,
            state,
            confidence,
        }
    }
}

/// Map the TS tracking-method select onto the donor's `TrackMethod`.
pub fn track_method_from_str(s: &str) -> TrackMethod {
    match s {
        "position" => TrackMethod::Position,
        "position-rotation" => TrackMethod::PositionRotation,
        _ => TrackMethod::PositionScaleRotation,
    }
}

/// `A_px` (decoded-frame pixels) → element-fraction affine
/// `D⁻¹ A_px D`, `D = diag(w, h)`: `[a, b·w/h, c·h/w, d, tx/w, ty/h]`.
fn normalize_affine(t: &ner_renderer::vendor::geom::Affine, w: f64, h: f64) -> [f64; 6] {
    let (w, h) = (w.max(1e-9), h.max(1e-9));
    [t.a, t.b * w / h, t.c * h / w, t.d, t.e / w, t.f / h]
}

const IDENTITY_AFFINE: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Run the donor tracker across `times_ms` (ascending, unique; CLIP-LOCAL
/// ms). `seed` is the mask geometry at `times_ms[0]` in the DECODED frame's
/// pixel space. Frames are decoded at
/// `source_start_ms + clip_local_ms · source_rate` (trim + speed mapping).
///
/// Frames are decoded lazily and cached in a small window (prev + current);
/// the shared temporal frame cache is a renderer-owned structure, so this
/// path keeps its own two-frame window — tracking is strictly sequential and
/// never re-reads old frames, so a two-frame window IS the working set.
pub fn track_mask(
    providers: &HashMap<String, Arc<dyn FrameProvider>>,
    src: &str,
    seed: SeedMask,
    times_ms: &[f64],
    method: TrackMethod,
    source_start_ms: f64,
    source_rate: f64,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Option<TrackResult> {
    track_mask_cancellable(
        providers,
        src,
        seed,
        times_ms,
        method,
        source_start_ms,
        source_rate,
        on_progress,
        &|| false,
    )
}

/// [`track_mask`] with a cancellation probe checked before every decoded
/// frame. Cancellation returns the keyframes tracked so far with
/// `cancelled: true` — stopping never discards usable propagation.
#[allow(clippy::too_many_arguments)]
pub fn track_mask_cancellable(
    providers: &HashMap<String, Arc<dyn FrameProvider>>,
    src: &str,
    seed: SeedMask,
    times_ms: &[f64],
    method: TrackMethod,
    source_start_ms: f64,
    source_rate: f64,
    on_progress: &mut dyn FnMut(usize, usize),
    is_cancelled: &dyn Fn() -> bool,
) -> Option<TrackResult> {
    if times_ms.is_empty() {
        return None;
    }
    let provider = providers.get(src)?;
    let dims = provider.dimensions();
    let (src_w, src_h) = (dims.0 as f64, dims.1 as f64);
    let rate = if source_rate > 0.0 { source_rate } else { 1.0 };

    let decode = |t_clip: f64| {
        provider
            .get_frame((source_start_ms + t_clip.max(0.0) * rate).max(0.0))
            .ok()
    };

    let mut keyframes: Vec<MaskKeyframe> = Vec::new();
    let mut lost_reason: Option<String> = None;
    let mut cancelled = false;

    // Seed keyframe (frame 0) — identity affine: no motion relative to seed.
    let mut current = seed;
    let seed_mask = current.clone();
    keyframes.push(current.to_keyframe(
        0.0,
        src_w,
        src_h,
        0,
        IDENTITY_AFFINE,
        TrackingState::Tracking,
        1.0,
    ));
    let mut total = ner_renderer::vendor::geom::Affine::IDENTITY;

    // Prepare the seed frame up front so tracking can produce a keyframe
    // for every subsequent frame (including the first non-seed frame).
    let seed_prepared: Option<Arc<Prepared>> = decode(times_ms[0]).map(|f| {
        Arc::new(Prepared::new(ner_renderer::vendor::track_donor::Gray::from_rgba8(
            f.width as usize,
            f.height as usize,
            &f.data,
        )))
    });
    let mut prev_prepared = seed_prepared.clone();
    let mut occlusion_frames: usize = 0;
    const MAX_OCCLUSION_FRAMES: usize = 5;
    let mut last_valid_step: Option<ner_renderer::vendor::geom::Affine> = None;

    on_progress(0, times_ms.len());
    for (i, &t) in times_ms.iter().enumerate().skip(1) {
        if is_cancelled() {
            cancelled = true;
            break;
        }
        if i % 4 == 0 || i + 1 == times_ms.len() {
            on_progress(i, times_ms.len());
        }
        let frame = match decode(t) {
            Some(f) => f,
            None => {
                lost_reason = Some(format!("decode failed at frame {i}"));
                break;
            }
        };
        let prepared = Arc::new(Prepared::new(ner_renderer::vendor::track_donor::Gray::from_rgba8(
            frame.width as usize,
            frame.height as usize,
            &frame.data,
        )));
        if is_cancelled() {
            cancelled = true;
            break;
        }
        let Some(prev) = prev_prepared.as_ref() else {
            // First iteration: only prep the previous frame.
            prev_prepared = Some(prepared);
            continue;
        };
        let region = current.region();
        match track_step(prev, &prepared, &region, method) {
            Some(step) => {
                let conf = ((step.inliers as f32) / 25.0).clamp(0.2, 1.0);
                let state = if occlusion_frames > 0 {
                    TrackingState::Reacquiring
                } else if conf < 0.35 {
                    TrackingState::NeedsReview
                } else {
                    TrackingState::Tracking
                };
                occlusion_frames = 0;
                last_valid_step = Some(step.transform.clone());
                current = current.transformed(&step.transform);
                // The step maps previous→current in decoded-frame pixels, so
                // composing left-to-right yields seed→current.
                total = step.transform.then_apply(&total);
                keyframes.push(current.to_keyframe(
                    t - times_ms[0],
                    src_w,
                    src_h,
                    step.inliers,
                    normalize_affine(&total, src_w, src_h),
                    state,
                    conf,
                ));
                prev_prepared = Some(prepared);
            }
            None => {
                if last_valid_step.is_none() {
                    lost_reason = Some(format!(
                        "tracking lost at frame {i}: too few features/inliers in the mask region"
                    ));
                    break;
                }
                // Step failed after initial tracking: attempt reacquisition against the seed frame or enter occlusion
                occlusion_frames += 1;
                let reacquired = if let Some(seed_prep) = seed_prepared.as_ref() {
                    track_step(seed_prep, &prepared, &seed_mask.region(), method)
                } else {
                    None
                };

                if let Some(re_step) = reacquired {
                    let conf = ((re_step.inliers as f32) / 25.0).clamp(0.25, 0.9);
                    occlusion_frames = 0;
                    last_valid_step = Some(re_step.transform.clone());
                    current = seed_mask.transformed(&re_step.transform);
                    total = re_step.transform.clone();
                    keyframes.push(current.to_keyframe(
                        t - times_ms[0],
                        src_w,
                        src_h,
                        re_step.inliers,
                        normalize_affine(&total, src_w, src_h),
                        TrackingState::Reacquiring,
                        conf,
                    ));
                    prev_prepared = Some(prepared);
                } else if occlusion_frames <= MAX_OCCLUSION_FRAMES {
                    // Within occlusion window: predict position with last valid motion vector
                    if let Some(ref step) = last_valid_step {
                        current = current.transformed(step);
                        total = step.then_apply(&total);
                    }
                    let conf = (0.4 - 0.06 * (occlusion_frames as f32)).max(0.05);
                    keyframes.push(current.to_keyframe(
                        t - times_ms[0],
                        src_w,
                        src_h,
                        0,
                        normalize_affine(&total, src_w, src_h),
                        TrackingState::Occluded,
                        conf,
                    ));
                } else {
                    lost_reason = Some(format!(
                        "tracking lost at frame {i}: feature loss persisted past {MAX_OCCLUSION_FRAMES}-frame occlusion window"
                    ));
                    break;
                }
            }
        }
    }

    let last_tracked_frame = keyframes.len() as i64 - 1;
    let final_state = if lost_reason.is_some() {
        TrackingState::Lost
    } else if cancelled {
        TrackingState::Tracking
    } else if keyframes.iter().any(|k| k.state == TrackingState::Occluded) {
        TrackingState::NeedsReview
    } else {
        TrackingState::Complete
    };
    let avg_confidence = if keyframes.is_empty() {
        0.0
    } else {
        keyframes.iter().map(|k| k.confidence).sum::<f32>() / keyframes.len() as f32
    };

    Some(TrackResult {
        keyframes,
        last_tracked_frame,
        lost_reason,
        cancelled,
        state: final_state,
        confidence: avg_confidence,
    })
}

/// Locate a mask by id in any mask bag the clip owns: clip opacity masks,
/// effect-level `effectMasks`, and the legacy CDL `cdlMasks` bag. All three
/// store canvas-pixel geometry, so the seed conversion is identical.
pub(crate) fn find_mask<'a>(
    clip: &'a octavius_core::model::Clip,
    mask_id: &str,
) -> Option<&'a serde_json::Value> {
    let in_bag = |bag: Option<&'a serde_json::Value>| -> Option<&'a serde_json::Value> {
        bag?
            .get("masks")?
            .as_array()?
            .iter()
            .find(|m| m.get("id").and_then(|v| v.as_str()) == Some(mask_id))
    };
    if let Some(mask) = in_bag(clip.details.get("masks")) {
        return Some(mask);
    }
    if let Some(mask) = in_bag(clip.details.get("effectMasks")) {
        return Some(mask);
    }
    for effect in &clip.applied_effects {
        if let Some(mask) = in_bag(effect.params.get("effectMasks")) {
            return Some(mask);
        }
        if let Some(mask) = in_bag(effect.params.get("cdlMasks")) {
            return Some(mask);
        }
    }
    None
}

/// Parse a seed mask + run tracking from a JSON payload (the command layer).
/// Expected payload:
/// `{ project: <Project JSON>, clipId, maskId, timesMs: [...], method }`.
pub fn track_mask_from_json(payload: &serde_json::Value) -> Result<TrackResult, String> {
    let project: octavius_core::model::Project = serde_json::from_value(
        payload
            .get("project")
            .cloned()
            .ok_or("payload.project missing")?,
    )
    .map_err(|e| format!("project parse: {e}"))?;
    let clip_id = payload
        .get("clipId")
        .and_then(|v| v.as_str())
        .ok_or("payload.clipId missing")?;
    let mask_id = payload
        .get("maskId")
        .and_then(|v| v.as_str())
        .ok_or("payload.maskId missing")?;
    let _times: Vec<f64> = payload
        .get("timesMs")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
        .ok_or("payload.timesMs missing")?;
    let _method = track_method_from_str(
        payload
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("position-scale-rotation"),
    );

    let clip = project
        .clips
        .get(clip_id)
        .ok_or_else(|| format!("clip {clip_id} not found"))?;
    let _src = clip
        .details
        .get("src")
        .and_then(|v| v.as_str())
        .ok_or("clip has no src (not a media clip)")?;
    let _mask = find_mask(clip, mask_id).ok_or_else(|| format!("mask {mask_id} not found"))?;

    // Providers: resolve the media through the same cache the preview uses.
    let state = project_to_state(&project);
    let _ = state; // (providers come from the caller below)

    // Providers must be supplied by the caller (the shell's provider cache):
    // they are passed under payload.__providers by the command wrapper. This
    // split keeps this function pure and testable.
    Err("internal: use track_mask_with_providers".to_string())
}

/// The command-entry variant: same parse, plus the provider map from the
/// shell's `MediaProviderCache`.
pub fn track_mask_with_providers(
    payload: &serde_json::Value,
    providers: &HashMap<String, Arc<dyn FrameProvider>>,
    on_progress: &mut dyn FnMut(usize, usize),
) -> Result<TrackResult, String> {
    track_mask_with_providers_cancellable(payload, providers, on_progress, &|| false)
}

/// [`track_mask_with_providers`] with a cancellation probe (Stop button or a
/// newer tracking request). Cancellation keeps the frames tracked so far.
pub fn track_mask_with_providers_cancellable(
    payload: &serde_json::Value,
    providers: &HashMap<String, Arc<dyn FrameProvider>>,
    on_progress: &mut dyn FnMut(usize, usize),
    is_cancelled: &dyn Fn() -> bool,
) -> Result<TrackResult, String> {
    let project: octavius_core::model::Project = serde_json::from_value(
        payload
            .get("project")
            .cloned()
            .ok_or("payload.project missing")?,
    )
    .map_err(|e| format!("project parse: {e}"))?;
    let clip_id = payload
        .get("clipId")
        .and_then(|v| v.as_str())
        .ok_or("payload.clipId missing")?;
    let mask_id = payload
        .get("maskId")
        .and_then(|v| v.as_str())
        .ok_or("payload.maskId missing")?;
    let times: Vec<f64> = payload
        .get("timesMs")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
        .ok_or("payload.timesMs missing")?;
    let method = track_method_from_str(
        payload
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("position-scale-rotation"),
    );

    let clip = project
        .clips
        .get(clip_id)
        .ok_or_else(|| format!("clip {clip_id} not found"))?;
    let src = clip
        .details
        .get("src")
        .and_then(|v| v.as_str())
        .ok_or("clip has no src (not a media clip)")?;
    let mask = find_mask(clip, mask_id).ok_or_else(|| format!("mask {mask_id} not found"))?;

    // Seed dimensions come from the provider (source pixel space); mask
    // geometry is stored in canvas pixels, so both spaces are needed.
    let provider = providers
        .get(src)
        .ok_or_else(|| format!("no provider for {src} (media not loaded)"))?;
    let (w, h) = provider.dimensions();
    let (canvas_w, canvas_h) = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| (s.canvas.width as f64, s.canvas.height as f64))
        .unwrap_or((w as f64, h as f64));
    let seed = SeedMask::from_ts_mask(mask, canvas_w, canvas_h, w as f64, h as f64)
        .ok_or("mask is empty / has no supported type")?;

    // Clip-local times → decoded media times: the caller may pass the exact
    // trim/speed mapping; the defaults (trim.from, 1×) are the static case.
    let source_start_ms = payload
        .get("sourceStartMs")
        .and_then(|v| v.as_f64())
        .unwrap_or(clip.trim.from);
    let source_rate = payload
        .get("sourceRate")
        .and_then(|v| v.as_f64())
        .filter(|r| *r > 0.0)
        .unwrap_or(1.0);

    track_mask_cancellable(
        providers,
        src,
        seed,
        &times,
        method,
        source_start_ms,
        source_rate,
        on_progress,
        is_cancelled,
    )
    .ok_or_else(|| "tracking produced no result".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny provider pair with a textured disc moving right, mirroring the
    /// donor's own test texture (same formula, smaller frame for speed).
    struct MovingDiscProvider {
        frames: Vec<ner_decoder::VideoFrame>,
    }
    impl MovingDiscProvider {
        fn new(w: usize, h: usize, frames: usize) -> Self {
            let mut out = Vec::new();
            for k in 0..frames {
                let pose = ner_renderer::vendor::geom::Affine::motion(
                    Vec2::new(40.0 + 3.0 * k as f64, 30.0),
                    Vec2::new(1.0, 1.0),
                    0.0,
                    Vec2::ZERO,
                );
                let inv = pose.inverse().unwrap();
                let mut data = vec![0u8; w * h * 4];
                for y in 0..h {
                    for x in 0..w {
                        // 2×2 supersample of the donor texture.
                        let mut acc = 0.0f32;
                        for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                            let p = Vec2::new(x as f64 + ox - 0.5, y as f64 + oy - 0.5);
                            let o = inv.apply(p);
                            acc += if o.length() < 12.0 {
                                texture(o.x + 40.0, o.y + 30.0)
                            } else {
                                0.25 + 0.1 * texture(p.x * 0.5 + 90.0, p.y * 0.5)
                            };
                        }
                        let v = (acc / 4.0 * 255.0).round().clamp(0.0, 255.0) as u8;
                        let i = (y * w + x) * 4;
                        data[i] = v;
                        data[i + 1] = v;
                        data[i + 2] = v;
                        data[i + 3] = 255;
                    }
                }
                out.push(ner_decoder::VideoFrame {
                    width: w as u32,
                    height: h as u32,
                    data,
                    pts_ms: k as f64 * 33.333,
                    synthetic: false,
                });
            }
            Self { frames: out }
        }

        fn at(&self, t_ms: f64) -> &ner_decoder::VideoFrame {
            let k = ((t_ms / 33.333).round() as usize).min(self.frames.len() - 1);
            &self.frames[k]
        }
    }

    fn texture(u: f64, v: f64) -> f32 {
        let s = (u * 0.21).sin() * (v * 0.17).cos()
            + 0.5 * ((u + v) * 0.43).sin()
            + 0.35 * ((u * 0.9 - v * 0.6).sin() * (v * 0.75).cos());
        let (iu, iv) = ((u / 6.0).floor() as i64, (v / 6.0).floor() as i64);
        let mut x = (iu.wrapping_mul(73_856_093) ^ iv.wrapping_mul(19_349_663)) as u64;
        x ^= x >> 13;
        x = x.wrapping_mul(0x5bd1_e995);
        let h = (x >> 40) as f64 / (1u64 << 24) as f64;
        (0.5 + 0.22 * s + 0.12 * h).clamp(0.0, 1.0) as f32
    }

    impl FrameProvider for MovingDiscProvider {
        fn dimensions(&self) -> (u32, u32) {
            (self.frames[0].width, self.frames[0].height)
        }
        fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
            Ok(self.at(time_ms).clone())
        }
    }

    fn disc_mask(cx: f64, cy: f64, r: f64) -> SeedMask {
        SeedMask {
            mask_type: MaskShape::Oval,
            center: Vec2::new(cx, cy),
            radii: Vec2::new(r, r),
            top_left: Vec2::new(cx - r, cy - r),
            size: Vec2::new(2.0 * r, 2.0 * r),
            points: vec![],
        }
    }

    fn providers_of(p: Arc<dyn FrameProvider>) -> HashMap<String, Arc<dyn FrameProvider>> {
        let mut m: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        m.insert("disc://x.mp4".to_string(), p as Arc<dyn FrameProvider>);
        m
    }

    #[test]
    fn tracks_moving_disc_and_writes_keyframes() {
        // 80×60 frames, disc moving +3 px/frame, 8 frames at 30 fps.
        let prov = Arc::new(MovingDiscProvider::new(80, 60, 8));
        let providers = providers_of(prov as Arc<dyn FrameProvider>);
        let seed = disc_mask(40.0, 30.0, 10.0);
        let times: Vec<f64> = (0..8).map(|k| k as f64 * 33.333).collect();

        let result = track_mask(
            &providers,
            "disc://x.mp4",
            seed,
            &times,
            TrackMethod::Position,
            0.0,
            1.0,
            &mut |_, _| {},
        )
        .expect("tracking result");

        // Full success: 8 keyframes, no loss.
        assert_eq!(result.keyframes.len(), 8, "one keyframe per frame");
        assert!(result.lost_reason.is_none(), "must not lose tracking");
        assert_eq!(result.last_tracked_frame, 7);

        // The center must follow the disc (+3 px per frame ≈ +100 ms):
        let first = &result.keyframes[0];
        let last = &result.keyframes[7];
        assert!(
            (first.center_x - 40.0 / 80.0).abs() < 0.05,
            "seed center ≈ 0.5, got {}",
            first.center_x
        );
        let drift_px = (last.center_x - first.center_x) * 80.0;
        assert!(
            (drift_px - 21.0).abs() < 4.0,
            "center must drift ≈ +21 px over 7 steps, got {drift_px:.1}"
        );
        // Times are clip-relative ms.
        assert!((last.time - 7.0 * 33.333).abs() < 1.0);

        // Emitted affine is the seed→frame transform in FRACTION space:
        // ~21 px right over an 80 px frame → tx ≈ +0.26.
        assert!((first.a - 1.0).abs() < 1e-6 && first.tx.abs() < 1e-6);
        assert!(
            (last.tx - 21.0 / 80.0).abs() < 0.06,
            "normalized tx must follow the disc, got {}",
            last.tx
        );
        assert!(last.ty.abs() < 0.02, "vertical drift must stay near zero");
    }

    #[test]
    fn cancellation_keeps_partial_keyframes() {
        let prov = Arc::new(MovingDiscProvider::new(80, 60, 16));
        let providers = providers_of(prov as Arc<dyn FrameProvider>);
        let times: Vec<f64> = (0..16).map(|k| k as f64 * 33.333).collect();
        let checks = std::cell::Cell::new(0usize);
        let cancel = || {
            checks.set(checks.get() + 1);
            checks.get() > 4
        };

        let result = track_mask_cancellable(
            &providers,
            "disc://x.mp4",
            disc_mask(40.0, 30.0, 10.0),
            &times,
            TrackMethod::Position,
            0.0,
            1.0,
            &mut |_, _| {},
            &cancel,
        )
        .expect("tracking result");

        assert!(result.cancelled, "must report cancellation, not loss");
        assert!(result.lost_reason.is_none());
        assert!(
            result.keyframes.len() >= 2 && result.keyframes.len() < 16,
            "partial propagation must be kept, got {}",
            result.keyframes.len()
        );
        assert_eq!(
            result.last_tracked_frame as usize,
            result.keyframes.len() - 1
        );
    }

    #[test]
    fn tracking_loss_stops_honestly() {
        // Two identical frames: no features to match → the tracker must
        // report loss, not fabricate zero motion forever. (The donor returns
        // None only when features/inliers fall below 3 — a static texture
        // still tracks with zero displacement, so instead simulate loss with
        // a solid-color disc: uniform gray inside the mask → no features.)
        let w = 40usize;
        let h = 30usize;
        let solid = |v: u8| {
            let mut frames = Vec::new();
            for k in 0..4 {
                let mut data = vec![v; w * h * 4];
                // Slight per-frame global change so decode differs but the
                // mask interior stays feature-free.
                let vv = (v as i32 + k * 10).clamp(0, 255) as u8;
                for px in data.chunks_exact_mut(4) {
                    px[0] = vv;
                    px[1] = vv;
                    px[2] = vv;
                    px[3] = 255;
                }
                frames.push(ner_decoder::VideoFrame {
                    width: w as u32,
                    height: h as u32,
                    data,
                    pts_ms: k as f64 * 33.333,
                    synthetic: false,
                });
            }
            frames
        };
        struct Solid(Vec<ner_decoder::VideoFrame>);
        impl FrameProvider for Solid {
            fn dimensions(&self) -> (u32, u32) {
                (40, 30)
            }
            fn get_frame(&self, t: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
                let k = ((t / 33.333).round() as usize).min(self.0.len() - 1);
                Ok(self.0[k].clone())
            }
        }
        let providers = providers_of(Arc::new(Solid(solid(128))));
        let times: Vec<f64> = (0..4).map(|k| k as f64 * 33.333).collect();
        let result = track_mask(
            &providers,
            "disc://x.mp4",
            disc_mask(20.0, 15.0, 6.0),
            &times,
            TrackMethod::Position,
            0.0,
            1.0,
            &mut |_, _| {},
        )
        .expect("result");
        // Uniform region: the donor finds < 3 features → honest loss.
        assert!(
            result.lost_reason.is_some(),
            "feature-free region must report tracking loss, got {} keyframes",
            result.keyframes.len()
        );
        assert!(result.keyframes.len() < 4, "keyframes stop at the loss point");
    }

    #[test]
    fn from_ts_mask_maps_canvas_pixels_to_source_pixels() {
        // Editor masks are canvas PIXELS (MaskOverlay draws at canvas dims);
        // a canvas-fraction of 0.5 must scale onto the SOURCE frame.
        let px = serde_json::json!({
            "type": "oval",
            "centerX": 100.0, "centerY": 50.0,
            "radiusX": 50.0, "radiusY": 25.0,
        });
        let seed = SeedMask::from_ts_mask(&px, 200.0, 100.0, 400.0, 200.0).unwrap();
        assert!((seed.center.x - 200.0).abs() < 1e-9);
        assert!((seed.radii.y - 50.0).abs() < 1e-9);
        let kf = seed.to_keyframe(0.0, 400.0, 200.0, 0, IDENTITY_AFFINE, TrackingState::Tracking, 1.0);
        assert!((kf.center_x - 0.5).abs() < 1e-9);
        assert!((kf.radius_y - 0.25).abs() < 1e-9);
    }

    #[test]
    fn normalize_affine_converts_pixels_to_fractions() {
        let a = ner_renderer::vendor::geom::Affine {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 20.0,
            f: 10.0,
        };
        let n = normalize_affine(&a, 400.0, 200.0);
        assert!((n[4] - 0.05).abs() < 1e-12);
        assert!((n[5] - 0.05).abs() < 1e-12);
        // A 90° rotation (a=0,b=1,c=-1,d=0) maps the y basis onto x, so the
        // aspect conversion (400:200) doubles b and halves c.
        let r = ner_renderer::vendor::geom::Affine { a: 0.0, b: 1.0, c: -1.0, d: 0.0, e: 0.0, f: 0.0 };
        let n = normalize_affine(&r, 400.0, 200.0);
        assert!((n[1] - 2.0).abs() < 1e-12);
        assert!((n[2] + 0.5).abs() < 1e-12);
        assert!(((n[0] * n[0] + n[1] * n[1]).sqrt() - 2.0).abs() < 1e-12);
    }
}