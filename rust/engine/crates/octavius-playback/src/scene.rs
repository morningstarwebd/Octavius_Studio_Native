//! N5 scene + player evaluation bridge.
//!
//! TS sources (frozen, behavioral spec):
//! - `player/player.tsx` — `DEFAULT_DURATION`, `computedDuration`,
//!   `safeFps`/`safeWidth`/`safeHeight` fallbacks, `isPlaying`/`playheadTime`
//!   subscription, background from root sequence.
//! - `player/live-playhead.ts` — live ref + ~10Hz store throttle; native keeps
//!   the same split: the transport clock is authoritative per-frame, the
//!   engine `SET_PLAYHEAD` write is the UI projection path.
//! - `player/media-playhead.ts` — media-authoritative playhead with scalar
//!   rate inversion (`chosenFrom + sourceMs / effectiveRate`, floored at
//!   `0.0625`); keyframed speed inversion belongs to N11.
//! - `player/filter-active-clips.ts` — active window
//!   `[display.from - eps, display.to + hold + eps)`, `BOUNDARY_EPSILON_MS =
//!   0.5`, IN/OUT edge windows, canonical BETWEEN overlap.
//! - `render/shared/evaluation-input.ts` (`LiveEvaluationInput`) — fps `??
//!   30`, canvas `?? 1920x1080`, background + globalGrading pass-through,
//!   active clips `from <= t < to` sorted by `display.from`, duration `seq
//!   ?? 0`, track order sorted by `order`, transitions + keyframesByClip +
//!   fonts pass-through.
//! - `engine/selectors.ts` — `selectDuration` (`seq?.duration ?? 10000`),
//!   `selectFps` (`?? 30`), `selectNaturalEndMs` (rounded max `display.to`,
//!   `0` when empty).
//! - `engine/engine-core.ts` — `clampPlayheadToContent` (reused from
//!   `octavius_core::reducer`, never duplicated here).
//! - `scene/preview-transport.tsx` + `engine/capability-map.ts` — STOP =
//!   `setPlaying(false) + setPlayhead(0) + seekPlayer(0)`; scrub/seek pauses.
//!
//! Frame evaluation itself stays in `ner-evaluation`; frame pixels stay in
//! `ner-renderer` (reused, never forked). This module owns the live-project
//! → `ProjectState` bridge, the evaluation context N6/N7 consume, transport
//! clock semantics, and the monitor render entry point.
//!
//! TTR: not applicable — modules above are React/Remotion components, cross-
//! module imports, or store-coupled logic (see cycle-13 checkpoint for the
//! recorded `tr.cmd` failures). Ports below are minimal semantic adaptations.
//!
//! Deliberate boundaries (owning nodes):
//! - keyframe tracks → N11 (bridge passes an empty map; scalar
//!   `playbackRate`/`timeRemap` inversion is live, mirroring media-playhead).
//! - fonts pass through as metadata only (glyph raster stays N8).
//! - `ClipType::Transition` clips are skipped: the TS export contract
//!   (`render/export/types.ts`) has no `"transition"` clip type and the TS
//!   composition renders no layer for them either.
//! - media decode/probe stays N12: clips whose provider is absent render as
//!   transparent (ner `NO_PROVIDER` skip), never as fake pixels.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use ner_evaluation::types::{CancellationToken, EvaluatedFrame, FrameContext};
use ner_evaluation::EvaluationEngine;
use ner_protocol::snapshot::{Background, Effect, Font, GlobalGrading, TimeRange, Transform};
use ner_renderer::{
    fonts::build_font_store, fonts::used_families_for, Backend as RenderBackend, FontStore,
    PreviewRenderCancelled, RasterStageTimings, RenderPipeline, RenderedFrame, TimelineRenderer,
};
use ner_snapshot::{
    Clip as SnapshotClip, ClipType as SnapshotClipType, KeyframeTrack, Track as SnapshotTrack,
    Transition as SnapshotTransition, TransitionPlacement as SnapshotPlacement,
};

/// Re-exported so the still path can name drained fetch failures without a
/// direct `ner-renderer` dependency.
pub use ner_renderer::{FrameFetchFailure, FrameFetchFailureReason, SharedGpuDevice};

/// How far ahead of the current position the live render path asks the warmer
/// thread to have frames ready. At 30 fps this is roughly three frames: enough
/// that a clip boundary or a stream respawn is absorbed without the render
/// loop noticing, small enough that the bounded queue stays meaningful.
const WARM_AHEAD_FRAMES: u32 = 3;

/// How close to the source end a clip must be before its tail is warmed.
///
/// The container duration routinely overshoots the last decodable frame
/// (observed: 9.11 s container vs 9.0757 s last packet), and the first
/// request into that zone pays a step-back decode ladder. Warming it ahead of
/// the transition moves that cost off the render loop, which is what the
/// hundreds-of-milliseconds transition frames were made of.
const WARM_TAIL_FRAMES: u32 = 3;

/// How far BEFORE a transition's presentation window the incoming clip's
/// first frame is warmed.
///
/// The incoming clip is invisible until the window opens, so nothing else
/// warms it: at the window's first tick the decoder had no frame for it and
/// the blend ran against an empty layer. A lead of a few frames is enough for
/// the decoder to open the clip's own cursor and decode its first frame
/// before the blend starts — and it costs nothing when the transition is far
/// away, because the request is only issued inside the lead window.
const WARM_TRANSITION_LEAD_FRAMES: u32 = 6;

/// One warm request is not re-issued for the same (source, ~time) inside this
/// window. Requests are produced every rendered frame; without the cooldown
/// the queue would be dominated by repeats of the frame being decoded now.
const WARM_COOLDOWN: std::time::Duration = std::time::Duration::from_millis(250);

/// Maximum pending warm requests. Bounded by construction: the warmer drains
/// it every pass, and an over-long queue drops its OLDEST entries — a warm
/// for a frame that has already been presented is worthless by definition.
const WARM_QUEUE_LIMIT: usize = 64;

/// Bounded, self-deduplicating queue of decode-warm requests.
///
/// Produced by the live render path (which is the only place that knows which
/// clips are on screen and how close each source is to its end) and consumed
/// by a background warmer thread. The render loop only ever pushes and drains
/// — it never decodes — so the discovery cost of a dead tail lands off the
/// time-critical path.
#[derive(Debug, Default)]
pub struct WarmRequestQueue {
    pending: std::sync::Mutex<std::collections::VecDeque<(String, f64)>>,
    recent: std::sync::Mutex<HashMap<(String, i64), Instant>>,
}

impl WarmRequestQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Note that the frames around `time_ms` of the source behind
    /// `provider_key` will be needed soon.
    ///
    /// The key is the CLIP-SPECIFIC provider key, not the bare `src`: the key
    /// names the decoder CURSOR the clip reads from, and the bare `src` names
    /// the source's PRIMARY cursor — a different cursor whenever the clip
    /// conflicts with another clip of the same file.
    ///
    /// Cheap enough to call per rendered clip: one lock, one hash probe.
    pub fn push(&self, provider_key: &str, time_ms: f64) {
        // 100 ms bucket: two requests inside one bucket are the same frame
        // for every practical purpose, and the bucket keeps `recent` bounded
        // by the number of distinct frames in flight.
        let key = (provider_key.to_string(), (time_ms / 100.0).round() as i64);
        {
            let mut recent = self
                .recent
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let now = Instant::now();
            if let Some(at) = recent.get(&key) {
                if now.saturating_duration_since(*at) < WARM_COOLDOWN {
                    return;
                }
            }
            recent.insert(key, now);
            if recent.len() > WARM_QUEUE_LIMIT * 4 {
                recent.retain(|_, at| now.saturating_duration_since(*at) < WARM_COOLDOWN);
            }
        }
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if pending.iter().any(|(s, t)| s == provider_key && (*t - time_ms).abs() < 1.0) {
            return;
        }
        pending.push_back((provider_key.to_string(), time_ms));
        while pending.len() > WARM_QUEUE_LIMIT {
            pending.pop_front();
        }
    }

    /// Move every pending request into `out` (clearing the queue).
    pub fn drain_into(&self, out: &mut Vec<(String, f64)>) {
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while let Some(request) = pending.pop_front() {
            out.push(request);
        }
    }

    /// Pending request count (diagnostic only).
    pub fn pending_len(&self) -> usize {
        self.pending
            .lock()
            .map(|pending| pending.len())
            .unwrap_or_default()
    }
}

/// Upper bound on dry-run variant-warm renders per snapshot revision (see
/// [`representative_warm_times`]): each render compiles the pipelines its
/// frame needs, so a handful covers a project without stalling the worker.
pub const MAX_VARIANT_WARM_RENDERS: usize = 6;

/// Every decode-warm target the CURRENT frame needs, as
/// `(provider_key, source_ms)`.
///
/// PURE, and therefore unit-testable without a GPU or a decoder: the warm
/// policy is exactly where "the transition never happens" was decided, and
/// a policy that cannot be asserted is a policy that will regress.
///
/// Three families of target:
///
/// 1. **The visible clips' CURRENT position.** The decoder child is opened
///    exactly where the frame is needed. Warming only AHEAD (the old
///    policy) opened the child one frame PAST the requested position — and a
///    child seeked forward can never produce the frame before its seek
///    point, so the frame the renderer asked for was never decoded. That is
///    precisely the transition's incoming side: the clip is pulled back to
///    the window start and the evaluator freezes its source time at the
///    in-point, so the request stayed at 0 ms while the child sat at 33 ms,
///    and the incoming layer stayed empty for the whole first half of the
///    blend. Step 0 is also what makes a BACKWARD seek work: the child is
///    repositioned at the requested position instead of playing forward and
///    never arriving.
/// 2. **A few frames ahead**, to cover a clip boundary or a stream respawn.
/// 3. **The INCOMING side of a transition whose window is about to open.**
///    The incoming clip is INVISIBLE until the presentation window starts,
///    so family 1 never reaches it. Its source position at the window's
///    first frame is fully determined NOW (the window and the compensated
///    trim are known), so the warmer can open that clip's own cursor in
///    advance — and the blend has a real incoming picture to work with.
pub fn decode_warm_targets(
    frame: &ner_evaluation::types::EvaluatedFrame,
    state: &ProjectState,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
    time_ms: f64,
    fps: f64,
) -> Vec<(String, f64)> {
    let frame_dur = 1000.0 / fps.max(1.0);
    let mut targets: Vec<(String, f64)> = Vec::new();
    for clip in frame.clips.iter().filter(|clip| clip.visible) {
        if !matches!(
            clip.clip_type,
            ner_evaluation::types::ClipType::Video | ner_evaluation::types::ClipType::Image
        ) {
            continue;
        }
        let Some(media) = clip.media.as_ref() else {
            continue;
        };
        // The CLIP-SPECIFIC provider key, not the bare `src`.
        //
        // The key names the decoder CURSOR this clip reads from. The bare
        // `src` names the source's PRIMARY cursor, which is a DIFFERENT
        // cursor whenever this clip conflicts with another clip of the same
        // file (an overlapping clip, or one joined to it by a transition).
        // Warming the bare `src` would therefore prime the WRONG decoder and
        // leave this clip's own cursor cold.
        let warm_key: &str = if media.provider_key.is_empty() {
            media.src.as_str()
        } else {
            media.provider_key.as_str()
        };
        if !providers.contains_key(warm_key) {
            continue;
        }
        for step in 0..=WARM_AHEAD_FRAMES {
            targets.push((
                warm_key.to_string(),
                media.local_time_ms + frame_dur * f64::from(step),
            ));
        }
        // Dead-tail warm: the outgoing side of a transition lives here, and
        // its first-ever discovery is a multi-rung blocking ladder. Doing it
        // here moves that cost off the render loop entirely.
        let duration = providers
            .get(warm_key)
            .map(|provider| provider.duration_ms())
            .unwrap_or(0.0);
        if duration > 0.0
            && media.local_time_ms >= duration - frame_dur * f64::from(WARM_TAIL_FRAMES)
        {
            for step in 0..=WARM_TAIL_FRAMES {
                targets.push((
                    warm_key.to_string(),
                    media.local_time_ms + frame_dur * f64::from(step),
                ));
            }
        }
    }
    // The INCOMING side of a transition, primed BEFORE the window opens.
    for transition in &state.transitions {
        let Some(incoming_id) = transition.incoming_clip_id.as_deref() else {
            continue;
        };
        let Some(incoming) = state.clips.iter().find(|c| c.id == incoming_id) else {
            continue;
        };
        let outgoing = state
            .clips
            .iter()
            .find(|c| c.id == transition.outgoing_clip_id);
        let overlap = ner_evaluation::transition_eval::compute_transition_overlap(
            transition,
            outgoing,
            Some(incoming),
        );
        let pw = &overlap.presentation_window;
        if pw.end <= pw.start {
            continue;
        }
        // The lead window: start priming before the window opens, and keep
        // the request alive until the window's own warm loop takes over.
        let lead = frame_dur * f64::from(WARM_TRANSITION_LEAD_FRAMES);
        if time_ms > pw.start + frame_dur || time_ms < pw.start - lead {
            continue;
        }
        let (effective_from, effective_trim) =
            ner_evaluation::transition_eval::adjusted_incoming(incoming, &overlap);
        // The source position the incoming clip asks for at the window's
        // first frame (a negative display-relative time is clamped to zero:
        // the clip holds its first frame).
        let local_ms = (pw.start - effective_from).max(0.0) + effective_trim;
        let Some(src) = incoming.details.get("src").and_then(|v| v.as_str()) else {
            continue;
        };
        let key = ner_evaluation::types::provider_key_for(src, &incoming.id);
        if !providers.contains_key(&key) {
            continue;
        }
        targets.push((key, local_ms));
    }
    targets
}

/// Timeline times whose render compiles the GPU pipeline variants the
/// ACTIVE project needs (Task 3): one frame inside every effect-bearing
/// video clip (effect pipelines), every transition midpoint (transition
/// pipelines), plus the first video frame (media/composite base).
///
/// Bounded and project-driven — never "precompile everything": an empty
/// project yields one time (harmless no-op render), a project with no
/// effects/transitions yields clip starts only. Sorted, deduped to half a
/// frame, capped at [`MAX_VARIANT_WARM_RENDERS`]. Pure so the selection is
/// unit-testable without a GPU.
pub fn representative_warm_times(project: &Project, fps: f64) -> Vec<f64> {
    let fps = if fps > 0.0 { fps } else { DEFAULT_FPS };
    let frame_ms = 1000.0 / fps;
    let mut times: Vec<f64> = Vec::new();
    let mut video_clips: Vec<&octavius_core::model::Clip> = project
        .clips
        .values()
        .filter(|clip| matches!(clip.clip_type, ClipType::Video))
        .collect();
    video_clips.sort_by(|a, b| {
        a.display
            .from
            .partial_cmp(&b.display.from)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });
    if let Some(first) = video_clips.first() {
        times.push((first.display.from + frame_ms).max(0.0));
    }
    for clip in &video_clips {
        if clip.applied_effects.is_empty() && clip.effect_ids.is_empty() {
            continue;
        }
        times.push((clip.display.from + frame_ms).max(0.0));
    }
    let mut transitions: Vec<&octavius_core::model::Transition> =
        project.transitions.values().collect();
    transitions.sort_by(|a, b| a.id.cmp(&b.id));
    for transition in transitions {
        let Some(outgoing) = project.clips.get(&transition.outgoing_clip_id) else {
            continue;
        };
        let incoming = transition
            .incoming_clip_id
            .as_ref()
            .and_then(|id| project.clips.get(id));
        let (from, to) = octavius_core::model::transition_interval_ms(
            transition.placement,
            transition.alignment,
            transition.duration_ms,
            outgoing,
            incoming,
        );
        if to > from && transition.duration_ms > 0.0 {
            times.push((from + to) / 2.0);
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut deduped: Vec<f64> = Vec::new();
    for time in times {
        if time < 0.0 {
            continue;
        }
        if deduped
            .last()
            .is_none_or(|last: &f64| (time - *last).abs() >= frame_ms * 0.5)
        {
            deduped.push(time);
        }
        if deduped.len() >= MAX_VARIANT_WARM_RENDERS {
            break;
        }
    }
    deduped
}

/// Re-exported so the preview pipeline can name the type it caches in
/// `RenderSnapshot` without taking a direct `ner-snapshot` dependency. It is
/// the output of [`project_to_state`], which the snapshot build already runs.
pub use ner_snapshot::ProjectState;
use octavius_core::keyframes::canonical_keyframe_tracks;
use octavius_core::masks::{canonicalize_clip_masks, canonicalize_effect_masks};
use octavius_core::model::{
    ClipType, Project, Sequence, TrackType, TransitionAlignment, TransitionEasing,
    TransitionPlacement,
};

/// `player.tsx`: `const DEFAULT_DURATION = 10000`.
pub const DEFAULT_DURATION_MS: f64 = 10_000.0;
/// `selectFps` / `LiveEvaluationInput.fps` fallback.
pub const DEFAULT_FPS: f64 = 30.0;
/// `LiveEvaluationInput` canvas fallbacks.
pub const DEFAULT_CANVAS_W: u32 = 1920;
pub const DEFAULT_CANVAS_H: u32 = 1080;
/// `filter-active-clips.ts`: `BOUNDARY_EPSILON_MS = 0.5`.
pub const BOUNDARY_EPSILON_MS: f64 = 0.5;
/// Program-monitor raster size (16:9; cheap enough to re-render per
/// dispatch/tick, sharp enough to observe effect/transition changes).
pub const MONITOR_W: u32 = 480;
pub const MONITOR_H: u32 = 270;
/// `media-playhead.ts` / ripple rate floor.
pub const MIN_EFFECTIVE_RATE: f64 = 0.0625;

pub fn root_sequence(project: &Project) -> Option<&Sequence> {
    project.sequences.get(&project.root_sequence_id)
}

/// `selectFps`: `seq?.fps ?? 30`.
pub fn scene_fps(project: &Project) -> f64 {
    let fps = root_sequence(project).map(|s| s.fps).unwrap_or(DEFAULT_FPS);
    if fps > 0.0 {
        fps
    } else {
        DEFAULT_FPS
    }
}

pub fn scene_canvas(project: &Project) -> (u32, u32) {
    match root_sequence(project) {
        Some(s) if s.canvas.width > 0 && s.canvas.height > 0 => (s.canvas.width, s.canvas.height),
        _ => (DEFAULT_CANVAS_W, DEFAULT_CANVAS_H),
    }
}

/// `selectDuration`: `seq?.duration ?? 10000`.
pub fn select_duration_ms(project: &Project) -> f64 {
    root_sequence(project)
        .map(|s| s.duration)
        .unwrap_or(DEFAULT_DURATION_MS)
}

/// `selectNaturalEndMs`: rounded max `display.to`, `0` when empty.
pub fn natural_end_ms(project: &Project) -> f64 {
    let values: Vec<&octavius_core::model::Clip> = project.clips.values().collect();
    if values.is_empty() {
        return 0.0;
    }
    values
        .iter()
        .map(|c| c.display.to)
        .fold(0.0f64, f64::max)
        .round()
}

/// `player.tsx`: `naturalEndMs > 0 ? naturalEndMs : (duration > 0 ? duration :
/// DEFAULT_DURATION)`.
pub fn computed_duration_ms(project: &Project) -> f64 {
    let natural = natural_end_ms(project);
    if natural > 0.0 {
        return natural;
    }
    let duration = select_duration_ms(project);
    if duration > 0.0 {
        duration
    } else {
        DEFAULT_DURATION_MS
    }
}

/// Frame index for a timeline time, mirroring the preview's
/// `Math.floor((t / 1000) * fps)` seek mapping (`preview-transport.tsx`).
pub fn frame_index_at(time_ms: f64, fps: f64) -> u64 {
    ((time_ms.max(0.0) / 1000.0) * fps).floor().max(0.0) as u64
}

pub fn time_at_frame(frame: u64, fps: f64) -> f64 {
    (frame as f64 / fps.max(1e-6)) * 1000.0
}

/// The authoritative [`FrameContext`] for monitor rendering (still + live).
///
/// Layout parity with export (`ner_runtime::pipeline`): the measurer is
/// ALWAYS the font store's ab_glyph advance widths, never the heuristic
/// fallback (`clip_eval.rs` uses `HeuristicTextMeasurer` when `measurer` is
/// `None`, which re-wrapped text differently from export — the past
/// wrap-width divergence's sister bug). Text clips therefore wrap identically
/// in preview and export for the same shared project state.
pub fn monitor_frame_context(
    width: u32,
    height: u32,
    fps: f64,
    time_ms: f64,
    font_store: &Arc<FontStore>,
) -> FrameContext {
    FrameContext {
        frame_index: frame_index_at(time_ms, fps),
        time_ms,
        fps,
        width,
        height,
        cancellation: CancellationToken::new(),
        measurer: Some(Arc::clone(font_store) as _),
    }
}

// ---------------------------------------------------------------------------
// Live-project → ner ProjectState bridge
// (mirrors `LiveEvaluationInput` + the export snapshot writer's type contract)
// ---------------------------------------------------------------------------

fn snapshot_clip_type(t: &ClipType) -> Option<SnapshotClipType> {
    match t {
        ClipType::Video => Some(SnapshotClipType::Video),
        ClipType::Audio => Some(SnapshotClipType::Audio),
        ClipType::Image => Some(SnapshotClipType::Image),
        ClipType::Text => Some(SnapshotClipType::Text),
        ClipType::Caption => Some(SnapshotClipType::Caption),
        ClipType::Shape => Some(SnapshotClipType::Shape),
        ClipType::Overlay => Some(SnapshotClipType::Overlay),
        ClipType::ColorMatte => Some(SnapshotClipType::ColorMatte),
        ClipType::Adjustment => Some(SnapshotClipType::Adjustment),
        ClipType::MotionGraphic => Some(SnapshotClipType::MotionGraphic),
        // No TS export/preview rendering exists for transition-type clips.
        ClipType::Transition => None,
    }
}

fn track_type_str(t: &TrackType) -> &'static str {
    match t {
        TrackType::Video => "video",
        TrackType::Audio => "audio",
        TrackType::Text => "text",
        TrackType::Caption => "caption",
        TrackType::Overlay => "overlay",
        TrackType::MotionGraphic => "motion-graphic",
    }
}

// NOTE: `TrackGroup` is intentionally not bridged: `ner-evaluation`
// derives z-order from track `order` + clip type (`compute_z_index`); the
// TS export contract carries no group into evaluation either.

fn alignment_str(a: &TransitionAlignment) -> &'static str {
    match a {
        TransitionAlignment::Center => "center",
        TransitionAlignment::Start => "start",
        TransitionAlignment::End => "end",
    }
}

fn easing_str(e: &TransitionEasing) -> &'static str {
    match e {
        TransitionEasing::Linear => "linear",
        TransitionEasing::EaseIn => "ease-in",
        TransitionEasing::EaseOut => "ease-out",
        TransitionEasing::EaseInOut => "ease-in-out",
        TransitionEasing::EaseInOutCubic => "ease-in-out-cubic",
    }
}

pub fn details_map(clip: &octavius_core::model::Clip) -> HashMap<String, serde_json::Value> {
    clip.details
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}

/// Port of the one snapshot-boundary details canonicalization that live preview
/// and export must share (`render/export/snapshot-canonicalize.ts`): crop legacy
/// and percent editor units → native fractions, masks ported via
/// `octavius_core::masks::canonicalize_*` (canvas-pixel → element-local fractions
/// matching `parse_mask_bag` and `ner-evaluation`'s GPU SDF).
fn canonical_details(
    clip: &octavius_core::model::Clip,
    canvas_w: u32,
    canvas_h: u32,
) -> HashMap<String, serde_json::Value> {
    let mut d = details_map(clip);
    let src_w = d
        .get("width")
        .and_then(|v| v.as_f64())
        .filter(|v| *v > 0.0)
        .unwrap_or(canvas_w.max(1) as f64);
    let src_h = d
        .get("height")
        .and_then(|v| v.as_f64())
        .filter(|v| *v > 0.0)
        .unwrap_or(canvas_h.max(1) as f64);
    let has_new = ["cropTop", "cropRight", "cropBottom", "cropLeft"]
        .iter()
        .any(|k| d.get(*k).and_then(|v| v.as_f64()).is_some());
    if has_new {
        for k in ["cropTop", "cropRight", "cropBottom", "cropLeft"] {
            if let Some(v) = d.get(k).and_then(|v| v.as_f64()) {
                d.insert(k.to_string(), serde_json::json!(v / 100.0));
            }
        }
    } else if let Some(crop) = d.get("crop").cloned().filter(|v| v.is_object()) {
        let c = crop.as_object().unwrap();
        let x = c.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let y = c.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let w = c.get("width").and_then(|v| v.as_f64()).unwrap_or(src_w);
        let h = c.get("height").and_then(|v| v.as_f64()).unwrap_or(src_h);
        d.insert("cropTop".into(), serde_json::json!(y / src_h));
        d.insert(
            "cropRight".into(),
            serde_json::json!((src_w - (x + w)) / src_w),
        );
        d.insert(
            "cropBottom".into(),
            serde_json::json!((src_h - (y + h)) / src_h),
        );
        d.insert("cropLeft".into(), serde_json::json!(x / src_w));
        d.remove("crop");
    }
    // Masks: portrait of `render/export/mask-canonicalize.ts:canonicalizeClipMasks`.
    // Always pass `canvas_w/h` (NOT details.width/height) — mask geometry is
    // stored in canvas units regardless of source aspect (TS comment, lines
    // 19-22), so picking the wrong denominator re-scales mask/feather for
    // every non-canvas-sized source.
    let cw = canvas_w.max(1) as f64;
    let ch = canvas_h.max(1) as f64;
    let mut d_val = serde_json::Value::Object(d.clone().into_iter().collect());
    canonicalize_clip_masks(&mut d_val, cw, ch);
    let mut map: HashMap<String, serde_json::Value> = d_val
        .as_object()
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    for (k, v) in d {
        map.entry(k).or_insert(v);
    }
    map
}

/// Snapshot one clip's applied effects, canonicalizing effect-level masks
/// against the REAL scene canvas (masks are stored in canvas units).
/// `canonicalize_effect_masks` takes the whole params object: it rewrites
/// `effectMasks.masks[]` in place AND migrates legacy `cdlMasks` (then removes
/// the key), so no manual cdl handling is needed here.
fn snapshot_effects(
    clip: &octavius_core::model::Clip,
    canvas_w: f64,
    canvas_h: f64,
) -> Vec<Effect> {
    clip.applied_effects
        .iter()
        .map(|e| {
            let mut params_value = serde_json::Value::Object(
                e.params
                    .as_object()
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default(),
            );
            // Effect-level masks are stored inside `params.effectMasks` (and
            // legacy `cdlMasks`). Canonicalize at the snapshot boundary to
            // keep the runtime feed identical for preview + export.
            canonicalize_effect_masks(&mut params_value, canvas_w, canvas_h);
            let params = params_value
                .as_object()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            Effect {
                id: e.id.clone(),
                kind: e.kind.clone(),
                params,
                enabled: e.enabled,
            }
        })
        .collect()
}

/// Live project → evaluation `ProjectState`.
///
/// One authoritative mapping (mirrors `LiveEvaluationInput` field-by-field);
/// N6/N7 consume this — they never rebuild timeline state themselves.
pub fn project_to_state(project: &Project) -> ProjectState {
    let fps = scene_fps(project);
    let (width, height) = scene_canvas(project);
    let duration_ms = computed_duration_ms(project);

    let mut tracks: Vec<SnapshotTrack> = project
        .tracks
        .values()
        .map(|t| SnapshotTrack {
            id: t.id.clone(),
            track_type: track_type_str(&t.track_type).to_string(),
            order: t.order.max(0) as u32,
            muted: t.muted,
            hidden: t.hidden,
            clip_ids: t.clip_ids.clone(),
        })
        .collect();
    tracks.sort_by_key(|t| t.order);

    let mut clips: Vec<SnapshotClip> = project
        .clips
        .values()
        .filter_map(|c| {
            let clip_type = snapshot_clip_type(&c.clip_type)?;
            let details = canonical_details(c, width, height);
            let colormatte_color = if clip_type == SnapshotClipType::ColorMatte {
                details
                    .get("color")
                    .and_then(|v| v.as_str())
                    .and_then(ner_evaluation::types::parse_hex_color)
            } else {
                None
            };
            Some(SnapshotClip {
                id: c.id.clone(),
                name: c.name.clone(),
                clip_type,
                track_id: c.track_id.clone(),
                display: TimeRange {
                    from: c.display.from,
                    to: c.display.to,
                },
                trim: TimeRange {
                    from: c.trim.from,
                    to: c.trim.to,
                },
                transform: Transform {
                    x: c.transform.x,
                    y: c.transform.y,
                    scale_x: c.transform.scale_x,
                    scale_y: c.transform.scale_y,
                    rotate: c.transform.rotate,
                    opacity: c.transform.opacity,
                    flip_x: c.transform.flip_x,
                    flip_y: c.transform.flip_y,
                    anchor_x: c.transform.anchor_x,
                    anchor_y: c.transform.anchor_y,
                },
                details,
                effects: snapshot_effects(c, width as f64, height as f64),
                keyframe_ids: c.keyframe_ids.clone(),
                source_fps: c.source_fps,
                source_duration: c.source_duration,
                is_merged: c.is_merged,
                merged_clip_data: Vec::new(),
                colormatte_color,
            })
        })
        .collect();
    // Deterministic paint order: TS `LiveEvaluationInput.getActiveClips`
    // sorts by `display.from`; HashMap iteration order would otherwise make
    // equal-z compositing (cross-dissolves!) flaky.
    clips.sort_by(|a, b| {
        a.display
            .from
            .partial_cmp(&b.display.from)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut transitions: Vec<SnapshotTransition> = project
        .transitions
        .values()
        .map(|t| {
            let placement = match t.placement {
                TransitionPlacement::In => SnapshotPlacement::In,
                TransitionPlacement::Out => SnapshotPlacement::Out,
                TransitionPlacement::Between => SnapshotPlacement::Between,
            };
            SnapshotTransition {
                id: t.id.clone(),
                kind: t.kind.clone(),
                outgoing_clip_id: t.outgoing_clip_id.clone(),
                incoming_clip_id: t.incoming_clip_id.clone(),
                duration_ms: t.duration_ms,
                easing: easing_str(&t.easing).to_string(),
                // The snapshot contract is numeric uniforms: encode here so a
                // colour/toggle control keeps working through evaluation and
                // both render backends (never a NaN uniform).
                params: octavius_core::transitions::encode_transition_params(&t.kind, &t.params),
                resolved_controls: octavius_core::transitions::encode_transition_params(
                    &t.kind, &t.params,
                ),
                alignment: alignment_str(&t.alignment).to_string(),
                placement,
            }
        })
        .collect();
    // Deterministic (the reducer keeps clips in ≤1 transition, but never
    // depend on HashMap order for evaluation input).
    transitions.sort_by(|a, b| a.id.cmp(&b.id));

    let params: HashMap<String, serde_json::Value> = project
        .global_grading
        .params
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();

    let mut keyframe_tracks: HashMap<String, HashMap<String, KeyframeTrack>> = HashMap::new();
    for (clip_id, value) in &project.keyframes_by_clip {
        let Some(track_map) = value.as_object() else {
            continue;
        };
        let applied = project
            .clips
            .get(clip_id)
            .map(|c| c.applied_effects.as_slice())
            .unwrap_or(&[]);
        let canonical = canonical_keyframe_tracks(track_map, applied)
            .into_iter()
            .collect::<HashMap<_, _>>();
        if !canonical.is_empty() {
            keyframe_tracks.insert(clip_id.clone(), canonical);
        }
    }

    let mut fonts = project
        .fonts
        .iter()
        .map(|f| Font {
            name: f.name.clone(),
            post_script_name: f.post_script_name.clone(),
            url: f.url.clone(),
        })
        .collect::<Vec<_>>();
    let mut seen = fonts
        .iter()
        .map(|f| (f.name.clone(), f.post_script_name.clone()))
        .collect::<std::collections::HashSet<_>>();
    for row in octavius_core::fonts::all_font_rows() {
        let d = octavius_core::fonts::font_data_from_row(row);
        let key = (d.name.clone(), d.post_script_name.clone());
        if seen.insert(key.clone()) {
            fonts.push(Font {
                name: key.0,
                post_script_name: key.1,
                url: d.url,
            });
        }
    }
    for clip in project.clips.values() {
        if !matches!(clip.clip_type, ClipType::Text | ClipType::Caption) {
            continue;
        }
        let d = details_map(clip);
        let family = d.get("fontFamily").and_then(|v| v.as_str()).unwrap_or("");
        let url = d.get("fontUrl").and_then(|v| v.as_str()).unwrap_or("");
        let ps = d
            .get("postScriptName")
            .and_then(|v| v.as_str())
            .unwrap_or(family);
        if !family.is_empty() && !url.is_empty() {
            let key = (family.to_string(), ps.to_string());
            if seen.insert(key.clone()) {
                fonts.push(Font {
                    name: key.0,
                    post_script_name: key.1,
                    url: Some(url.to_string()),
                });
            }
        }
    }

    // Root-sequence background (TS authority — see the `background:` field
    // below for the full citation).
    let root_background = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| s.background.clone());

    ProjectState {
        width,
        height,
        fps,
        duration_ms,
        // Background comes from the ROOT SEQUENCE, not the project.
        // TS `player.tsx:322`:
        //   const bgColor = useMemo(() => sequence?.background?.value || "#000000", ...)
        // and `bgColor` is what fills the program monitor
        // (`player.tsx:1407/1731/1807 backgroundColor: bgColor`).
        //
        // The project-level `background` field (`engine-core.ts:607`, default
        // "transparent") is read only by `useEngineBackground`, which has no
        // consumers anywhere in the frozen editor — so reading it here made a
        // cold-open project render an unset (transparent) background instead
        // of the sequence's black.
        //
        // The `||` is reproduced exactly: a missing root sequence or an EMPTY
        // value falls back to `#000000`. A literal "transparent" is a real
        // value TS keeps, so it is passed through rather than coerced to black.
        background: Background {
            bg_type: root_background
                .as_ref()
                .map(|b| b.bg_type.clone())
                .unwrap_or_else(|| "color".to_string()),
            value: root_background
                .map(|b| b.value.clone())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "#000000".to_string()),
        },
        tracks,
        clips,
        transitions,
        keyframe_tracks,
        fonts,
        global_grading: GlobalGrading {
            enabled: project.global_grading.enabled,
            params,
        },
        total_frames: ((duration_ms.max(0.0) / 1000.0) * fps).round().max(1.0) as u64,
    }
}

// ---------------------------------------------------------------------------
// Evaluation context (N5 → consumed by N6/N7)
// ---------------------------------------------------------------------------

/// A timeline clip resolved for one evaluation time: identity, ordering,
/// clip-local time and source time (`media-playhead.ts` scalar path).
#[derive(Debug, Clone)]
pub struct ActiveClipContext {
    pub clip_id: String,
    pub track_id: String,
    pub track_order: i32,
    /// `timeMs - display.from` (timeline-local).
    pub local_ms: f64,
    /// `trim.from + local * effectiveRate` (media-local, scalar rates only;
    /// keyframed speed ramps belong to N11).
    pub source_ms: f64,
    pub effective_rate: f64,
}

/// `media-playhead.ts` scalar path: `details.playbackRate` (default 1,
/// floored at 0.0625) times `details.timeRemap / 100` when present.
pub fn effective_playback_rate(clip: &octavius_core::model::Clip) -> f64 {
    let details = clip.details.as_object();
    let playback_rate = details
        .and_then(|m| m.get("playbackRate"))
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let mut rate = playback_rate;
    if let Some(pct) = details
        .and_then(|m| m.get("timeRemap"))
        .and_then(|v| v.as_f64())
    {
        rate *= pct / 100.0;
    }
    if rate == 0.0 || rate.is_nan() {
        rate = 1.0;
    }
    rate.max(MIN_EFFECTIVE_RATE)
}

/// Clip-local + source time at `time_ms` (caller guarantees containment).
pub fn clip_time_context(clip: &octavius_core::model::Clip, time_ms: f64) -> ActiveClipContext {
    let local_ms = (time_ms - clip.display.from).max(0.0);
    let rate = effective_playback_rate(clip);
    let order = 0;
    ActiveClipContext {
        clip_id: clip.id.clone(),
        track_id: clip.track_id.clone(),
        track_order: order,
        local_ms,
        source_ms: clip.trim.from + local_ms * rate,
        effective_rate: rate,
    }
}

/// `LiveEvaluationInput.getActiveClips` + source-time context:
/// `display.from <= t < display.to` (strict half-open — the 0.5ms boundary
/// epsilon lives in the filter/presentation path, owned by `ner-evaluation`),
/// sorted by `display.from`, with track order attached.
/// Transition-overlap extension is applied by `ner-evaluation` itself
/// (single overlap authority).
pub fn active_clips_at(project: &Project, time_ms: f64) -> Vec<ActiveClipContext> {
    let mut clips: Vec<&octavius_core::model::Clip> = project
        .clips
        .values()
        .filter(|c| c.display.from <= time_ms && time_ms < c.display.to)
        .collect();
    clips.sort_by(|a, b| {
        a.display
            .from
            .partial_cmp(&b.display.from)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    clips
        .into_iter()
        .map(|c| {
            let mut ctx = clip_time_context(c, time_ms);
            ctx.track_order = project
                .tracks
                .get(&c.track_id)
                .map(|t| t.order)
                .unwrap_or(0);
            ctx
        })
        .collect()
}

/// Evaluate the scene at `time_ms`: project → `ProjectState` →
/// `ner-evaluation` → `EvaluatedFrame`. N6 effects and N7 transitions are
/// applied inside `ner-evaluation` (effect stack → transition pass), so the
/// returned frame already carries the full chain state.
pub fn evaluate_scene(project: &Project, time_ms: f64) -> EvaluatedFrame {
    let state = project_to_state(project);
    let fps = scene_fps(project);
    let ctx = FrameContext {
        frame_index: frame_index_at(time_ms, fps),
        time_ms,
        fps,
        width: state.width,
        height: state.height,
        cancellation: CancellationToken::new(),
        measurer: None,
    };
    EvaluationEngine::new().evaluate(&state, &ctx)
}

/// Shared native font cache directory. Matches the plan: real downloaded font
/// bytes, never generated placeholders. Preview and export call the same
/// `ner_renderer::fonts::build_font_store` boundary.
pub fn font_cache_dir() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("OctaviusStudio").join("cache").join("fonts")
}

/// Render the program-monitor frame: evaluate then rasterize through
/// `ner-renderer` with an empty media-provider map (N12 owns providers;
/// provider-less media renders transparent, never fake). Fonts are loaded
/// through the canonical runtime store builder using the shared cache.
pub fn render_monitor(
    project: &Project,
    time_ms: f64,
    width: u32,
    height: u32,
) -> anyhow::Result<RenderedFrame> {
    let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
    render_monitor_with_providers(project, time_ms, width, height, &providers)
}

/// Monitor render with explicit native media providers. Tests and (from N12)
/// the media pipeline supply real frame providers here; provider-less media is
/// skipped by the runtime rather than replaced with synthetic pixels.
pub fn render_monitor_with_providers(
    project: &Project,
    time_ms: f64,
    width: u32,
    height: u32,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
) -> anyhow::Result<RenderedFrame> {
    let state = project_to_state(project);
    let full_w = state.width.max(1);
    let full_h = state.height.max(1);
    let used = used_families_for(&state.clips);
    let cache_dir = font_cache_dir();
    let font_store = std::sync::Arc::new(build_font_store(&state.fonts, &used, &cache_dir));
    let fps = scene_fps(project);
    let ctx = monitor_frame_context(full_w, full_h, fps, time_ms, &font_store);
    let frame = EvaluationEngine::new().evaluate(&state, &ctx);
    let rendered = TimelineRenderer::new(full_w, full_h)
        .with_font_store(font_store)
        .render_frame(&frame, providers)?;
    if (width, height) == (full_w, full_h) || width == 0 || height == 0 {
        return Ok(rendered);
    }
    Ok(scale_rgba(&rendered.rgba, full_w, full_h, width, height))
}

/// Per-stage wall times (microseconds) for one
/// [`render_monitor_with_cached_resources_timed`] call. Diagnostic only: lets
/// the preview pipeline attribute scene cost to project-state construction vs
/// evaluation vs rasterization vs scaling without changing any of them.
#[derive(Debug, Clone, Copy, Default)]
pub struct SceneStageTimings {
    /// Which renderer produced the raster: the CPU [`TimelineRenderer`] or the
    /// GPU [`RenderPipeline`]. Reported per frame as `path=cpu|gpu` so a claim
    /// of "the preview runs on the GPU" is checkable frame by frame — an
    /// adapter probe or an init log is not evidence that a given frame ran
    /// there.
    pub backend: PreviewBackend,
    /// Raster width actually allocated by the renderer. This can differ from
    /// the requested output width: the current renderer rasterizes the full
    /// sequence canvas and then downsamples to the preview size.
    pub internal_width: u32,
    /// Raster height actually allocated by the renderer.
    pub internal_height: u32,
    /// `project_to_state` (tracks/clips/effects/keyframes/fonts/background).
    pub project_to_state_us: u64,
    /// `EvaluationEngine::evaluate` (per-clip eval + transitions + z-sort).
    pub eval_us: u64,
    /// `TimelineRenderer::render_frame` (fetch + effects + compositing).
    pub raster_us: u64,
    /// `TimelineRenderer::render_frame` substage split (P2 instrumentation).
    pub raster: RasterStageTimings,
    /// `scale_rgba` monitor downscale (0 when sizes already match).
    pub scale_us: u64,
}

/// Monitor render that reuses a caller-owned font store.
///
/// Same pixels as [`render_monitor_with_providers`]; the only difference is
/// that the expensive `build_font_store` step is skipped. The preview
/// pipeline holds one `Arc<FontStore>` per render snapshot and calls this on
/// every frame, so per-frame font rebuilds (HTTP client construction, disk
/// cache reads, font parsing) do not recur during steady-state playback.
///
/// The caller must rebuild its font store when the project's font list or the
/// set of families referenced by text/caption clips changes; otherwise text
/// renders with stale typefaces.
pub fn render_monitor_with_cached_resources(
    project: &Project,
    time_ms: f64,
    width: u32,
    height: u32,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
    font_store: &Arc<FontStore>,
) -> anyhow::Result<RenderedFrame> {
    render_monitor_with_cached_resources_timed(
        project, time_ms, width, height, providers, font_store,
    )
    .map(|(rendered, _)| rendered)
}

/// Monitor render that reuses a caller-owned font store and honors cooperative
/// cancellation.
///
/// The stage order and pixels match
/// [`render_monitor_with_cached_resources_timed`]. Cancellation is checked
/// after project-state construction, after evaluation, between raster stages,
/// and while downsampling. `Ok(None)` means the request was superseded; the
/// caller must drop the partial work and serve the newer request.
pub fn render_preview_cancellable(
    project: &Project,
    time_ms: f64,
    width: u32,
    height: u32,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
    font_store: &Arc<FontStore>,
    cancel: &Arc<AtomicBool>,
) -> anyhow::Result<Option<(RenderedFrame, SceneStageTimings)>> {
    let t0 = Instant::now();
    let state = project_to_state(project);
    let project_to_state_us = t0.elapsed().as_micros() as u64;
    let fps = scene_fps(project);
    Ok(render_preview_cancellable_with_state(
        &state, fps, time_ms, width, height, providers, font_store, cancel,
        // Export always renders Full: quality scaling is a preview-only
        // concern and must never leak into exported pixels.
        1.0,
    )?
    .map(|(rendered, mut stages)| {
        // Report the cost on the path that actually pays it, so the
        // `render.scene.project-to-state` counter stays meaningful for the
        // callers that still convert per call (export, the test harnesses).
        stages.project_to_state_us = project_to_state_us;
        (rendered, stages)
    }))
}

/// Raster dimensions for a full-size canvas rendered at `scale`.
///
/// The live preview renders at Half (0.5) while transport is playing and Full
/// (1.0) when parked; export always uses 1.0. Shared here (rather than
/// computed separately in the shell) so the cache key, the renderer canvas
/// and the reported `internal_width/height` can never disagree about what
/// "Half" means.
pub fn raster_size(full_w: u32, full_h: u32, scale: f64) -> (u32, u32) {
    if !scale.is_finite() || scale <= 0.0 || (scale - 1.0).abs() < f64::EPSILON {
        return (full_w.max(1), full_h.max(1));
    }
    let raster_w = ((full_w.max(1) as f64 * scale).round() as u32).max(1);
    let raster_h = ((full_h.max(1) as f64 * scale).round() as u32).max(1);
    (raster_w, raster_h)
}

/// [`render_preview_cancellable`] with the project→state conversion hoisted out.
///
/// WHY THIS EXISTS
/// ---------------
/// `project_to_state` is a pure function of `Project`: it walks every track,
/// clip, effect, keyframe, mask and font and rebuilds the render contract. It
/// does not depend on `time_ms`, the size, or the providers. Calling it once
/// per rendered frame therefore redoes identical work 30-60 times a second for
/// a result that cannot have changed — the preview already holds the
/// `Arc<Project>` it would be derived from, in `RenderSnapshot`.
///
/// The preview path builds the state once per snapshot revision (see
/// `preview_pipeline::build_snapshot`, which already needed it to compute the
/// used font families) and calls this with the cached value. Callers that do
/// not hold a snapshot — export, the timing harnesses — keep using
/// [`render_preview_cancellable`] and still get a truthful
/// `project_to_state_us`.
///
/// `stages.project_to_state_us` is reported as `0` here on purpose: the work
/// moved to snapshot-build time and is accounted there. A non-zero reading on
/// this path would mean the hoist was undone.
///
/// `raster_scale` selects the INTERNAL raster resolution (1.0 = Full, 0.5 =
/// Half). The evaluator always emits project-space geometry; the frame is
/// remapped into raster space here, before the renderer sees it, so the
/// renderer needs no scale plumbing of its own. Export passes 1.0; the live
/// preview passes the run state's quality scale.
//
// Nine explicit params, unchanged: export, harnesses and tests call this
// directly, and bundling them into a struct would churn every caller for no
// pixel or performance gain.
#[allow(clippy::too_many_arguments)]
pub fn render_preview_cancellable_with_state(
    state: &ProjectState,
    fps: f64,
    time_ms: f64,
    width: u32,
    height: u32,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
    font_store: &Arc<FontStore>,
    cancel: &Arc<AtomicBool>,
    raster_scale: f64,
) -> anyhow::Result<Option<(RenderedFrame, SceneStageTimings)>> {
    // One-shot callers (export, timing harnesses, tests): identical pixels to
    // the reused path via a throwaway context. The live worker owns a
    // persistent `PreviewRenderContext` instead.
    PreviewRenderContext::new().render_preview_cancellable_with_state(
        state,
        fps,
        time_ms,
        width,
        height,
        providers,
        font_store,
        cancel,
        raster_scale,
    )
}
/// Which renderer produced a preview frame.
///
/// Carried out of the render as [`SceneStageTimings::backend`] and logged as
/// `path=cpu|gpu` on the preview `done` line. `Gpu` means the GPU executor
/// returned the pixels for THAT frame; an executor that failed per frame and
/// fell back to its own CPU renderer reports `Cpu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewBackend {
    /// The software [`TimelineRenderer`] (pre-integration behaviour).
    #[default]
    Cpu,
    /// The wgpu-backed [`RenderPipeline`] executor.
    Gpu,
}

impl PreviewBackend {
    /// Stable log spelling for `path=...`.
    pub fn as_str(&self) -> &'static str {
        match self {
            PreviewBackend::Cpu => "cpu",
            PreviewBackend::Gpu => "gpu",
        }
    }
}

/// Whether a preview context may build a GPU renderer.
///
/// This is the explicit backend selection the GPU integration hangs off:
/// nothing initializes wgpu unless a context was constructed for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GpuBackendPolicy {
    /// Never attempt GPU initialization — the CPU path, exactly as before the
    /// integration. One-shot and throwaway contexts use this: a wgpu device
    /// costs hundreds of milliseconds to create and no single frame justifies
    /// owning one (export builds its own [`RenderPipeline`] per job).
    #[default]
    Disabled,
    /// Attempt initialization once, lazily on the first rendered frame, and
    /// reuse the pipeline for the context's lifetime. No adapter or an init
    /// failure falls back to the CPU renderer for the whole session (no
    /// per-frame retry storm); a per-frame executor failure falls back for
    /// that frame only.
    Auto,
    /// Never initialize: use the [`SharedGpuDevice`] only when it already
    /// holds a warm device, otherwise render on CPU. This is the paused-still
    /// policy — a one-shot seek must never pay the hundreds-of-milliseconds
    /// cold acquisition, but once the live worker has warmed the shared
    /// device, stills reuse it for free.
    Shared,
}

impl GpuBackendPolicy {
    /// `OCTAVIUS_PREVIEW_BACKEND` override.
    ///
    /// `cpu` / `off` / `0` → [`GpuBackendPolicy::Disabled`],
    /// `gpu` / `auto` / `1` → [`GpuBackendPolicy::Auto`],
    /// `shared` / `warm` → [`GpuBackendPolicy::Shared`],
    /// unset or unrecognized → `fallback` (what the caller would have chosen
    /// without the variable). Read per construction, never cached, so tests
    /// and support engineers can flip it without rebuilding.
    pub fn from_env(fallback: GpuBackendPolicy) -> GpuBackendPolicy {
        match std::env::var("OCTAVIUS_PREVIEW_BACKEND") {
            Ok(value) => Self::parse(&value, fallback),
            Err(_) => fallback,
        }
    }

    /// Parse one `OCTAVIUS_PREVIEW_BACKEND` value. Split out from
    /// [`GpuBackendPolicy::from_env`] so the mapping is testable without
    /// touching process-global environment state (tests run in parallel).
    fn parse(value: &str, fallback: GpuBackendPolicy) -> GpuBackendPolicy {
        match value.trim().to_ascii_lowercase().as_str() {
            "cpu" | "off" | "0" => GpuBackendPolicy::Disabled,
            "gpu" | "auto" | "1" => GpuBackendPolicy::Auto,
            "shared" | "warm" => GpuBackendPolicy::Shared,
            _ => fallback,
        }
    }

    /// Stable log spelling.
    pub fn as_str(&self) -> &'static str {
        match self {
            GpuBackendPolicy::Disabled => "disabled",
            GpuBackendPolicy::Auto => "auto",
            GpuBackendPolicy::Shared => "shared",
        }
    }
}

/// Outcome of one GPU-route attempt — see
/// [`PreviewRenderContext::render_on_gpu`].
enum GpuRender {
    /// The GPU pipeline produced the frame (its reported backend may still be
    /// `Cpu` if the executor fell back for this frame).
    Frame(RenderedFrame),
    /// The request was superseded; the caller must serve the newer one.
    Cancelled,
    /// No GPU in play (policy, no adapter, or executor error): use the CPU
    /// renderer.
    Unavailable,
}

/// Persistent per-worker render resources for the live preview.
///
/// WHY THIS EXISTS
/// ---------------
/// The per-frame path used to construct an [`EvaluationEngine`] and a
/// [`TimelineRenderer`] on every frame. The engine is stateless and the
/// renderer is (size, font store, cancel flag) — rebuilding them 30-60×/s
/// redoes identical setup, including one throwaway `FontStore::new()` per
/// frame that the real snapshot store immediately replaces. The render worker
/// owns one of these for its lifetime; export and one-shot callers keep
/// using [`render_preview_cancellable_with_state`], which builds a throwaway
/// context per call with pixels identical to the reused path by construction.
///
/// A context is valid across frames unconditionally: the raster size
/// recreates the renderer only when it changes, and the font store / cancel
/// flag are re-seated on every render (snapshot fonts change; generations
/// bump the flag). Nothing frame-specific is retained.
#[derive(Default)]
pub struct PreviewRenderContext {
    engine: Option<EvaluationEngine>,
    renderer: Option<TimelineRenderer>,
    raster_w: u32,
    raster_h: u32,
    /// Backend selection for this context (see [`GpuBackendPolicy`]).
    gpu_policy: GpuBackendPolicy,
    /// The GPU pipeline, once initialization succeeded. `None` +
    /// `gpu_init_attempted == false` means "not tried yet"; `None` + `true`
    /// means "tried, no adapter" — never retried for this context.
    gpu: Option<GpuPreviewSlot>,
    gpu_init_attempted: bool,
    /// Handle to the process-wide warm device, when this context
    /// participates in sharing. Read (clone-or-nothing) on first frame;
    /// published into after a successful cold init. Never blocks on I/O.
    shared_device: Option<SharedGpuDevice>,
    /// Wall time of the one-time GPU initialization (diagnostic: proves init
    /// happened once, not per frame).
    gpu_init_us: Option<u64>,
    /// Last backend handed to [`PreviewRenderContext::backend_changed`].
    last_reported_backend: Option<PreviewBackend>,
    /// Live-playback non-blocking acquisition. Set by the live worker via
    /// [`PreviewRenderContext::set_live_nonblocking`]; stills leave it false
    /// for exact-frame behavior.
    live_nonblocking: bool,
    /// Correlated live-tick identifier: the render worker's per-tick counter
    /// (see `FrameProvider::note_live_tick`), forwarded to both renderers
    /// and every provider each render so fetch logs name the worker tick.
    live_tick: u64,
    /// The TRANSPORT frame index of the frame being rendered. Fanned out to
    /// every provider so a decoder-side log line names the same frame the
    /// shell's lines do.
    frame_index: u64,
    /// Decode-warm sink, installed only by the live worker. When present the
    /// render path notes which frames will be needed next (and which sources
    /// are entering their dead tail) so a background thread can decode them
    /// off the render loop. `None` = no warming (stills, tests, harnesses).
    warm_sink: Option<Arc<WarmRequestQueue>>,
}

/// A [`RenderPipeline`] sized to the current raster, plus the font store it
/// was last given (so a snapshot-font change is detected by pointer compare
/// instead of being re-seated — and re-cloned — every frame).
struct GpuPreviewSlot {
    pipeline: RenderPipeline,
    raster_w: u32,
    raster_h: u32,
    font_store: Arc<FontStore>,
}

impl PreviewRenderContext {
    /// Empty context: the engine and renderer materialize on first render.
    ///
    /// GPU policy is [`GpuBackendPolicy::Disabled`] — every existing caller
    /// (one-shot renders, harnesses, tests) keeps the exact CPU behaviour it
    /// had before the GPU integration. The live render worker opts in through
    /// [`PreviewRenderContext::new_live_preview`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Context with an explicit backend policy (see [`GpuBackendPolicy`]).
    pub fn new_with_gpu_policy(gpu_policy: GpuBackendPolicy) -> Self {
        Self {
            gpu_policy,
            ..Self::default()
        }
    }

    /// Context for the LIVE render worker: the one long-lived preview context
    /// that renders 30–60 frames/s and therefore the only one where GPU
    /// initialization pays for itself. Defaults to
    /// [`GpuBackendPolicy::Auto`] and honours `OCTAVIUS_PREVIEW_BACKEND`.
    /// Paused stills use [`PreviewRenderContext::new_paused_preview`]
    /// instead (warm-device reuse, never cold acquisition).
    pub fn new_live_preview() -> Self {
        Self::new_with_gpu_policy(GpuBackendPolicy::from_env(GpuBackendPolicy::Auto))
    }

    /// Live-worker context that publishes its cold-initialized device into
    /// `shared` (and reuses whatever is already there). Same policy as
    /// [`PreviewRenderContext::new_live_preview`]; the slot is only ever
    /// cloned-or-stored, so sharing adds no blocking and no new failure mode.
    pub fn new_live_preview_shared(shared: SharedGpuDevice) -> Self {
        let mut ctx = Self::new_live_preview();
        ctx.shared_device = Some(shared);
        ctx
    }

    /// Context for PAUSED stills (seek/scrub/effect-drag renders): policy
    /// [`GpuBackendPolicy::Shared`], so stills render on the GPU exactly when
    /// a warm device already exists and stay on the identical CPU path
    /// otherwise — a one-shot seek never pays cold acquisition. The
    /// `OCTAVIUS_PREVIEW_BACKEND=cpu` kill switch still forces `Disabled`.
    pub fn new_paused_preview(shared: SharedGpuDevice) -> Self {
        let policy = match GpuBackendPolicy::from_env(GpuBackendPolicy::Shared) {
            GpuBackendPolicy::Disabled => GpuBackendPolicy::Disabled,
            _ => GpuBackendPolicy::Shared,
        };
        Self {
            gpu_policy: policy,
            shared_device: Some(shared),
            ..Self::default()
        }
    }

    /// The backend policy this context was constructed with.
    pub fn gpu_policy(&self) -> GpuBackendPolicy {
        self.gpu_policy
    }

    /// Whether this context ever attempted GPU initialization (once per
    /// context, first rendered frame).
    pub fn gpu_initialization_attempted(&self) -> bool {
        self.gpu_init_attempted
    }

    /// Whether a GPU pipeline is live and can serve the next frame.
    pub fn gpu_pipeline_ready(&self) -> bool {
        self.gpu.is_some()
    }

    /// Wall time of the one-time GPU init, when one happened.
    pub fn gpu_init_elapsed_us(&self) -> Option<u64> {
        self.gpu_init_us
    }

    /// Feed the backend a frame rendered on; returns `true` the first time and
    /// after every flip, `false` when it is unchanged. Lets the desktop log
    /// one line per backend transition instead of one per frame.
    pub fn backend_changed(&mut self, backend: PreviewBackend) -> bool {
        if self.last_reported_backend == Some(backend) {
            return false;
        }
        self.last_reported_backend = Some(backend);
        true
    }

    /// The GPU route: initialize once, keep the pipeline sized to the current
    /// raster, render the SAME evaluated frame the CPU path would consume.
    ///
    /// Everything that can go wrong maps to [`GpuRender::Unavailable`] so the
    /// caller falls through to the CPU renderer — the integration adds a fast
    /// path, never a new way to fail a frame. The only error that propagates
    /// is one the CPU fallback also could not serve.
    #[allow(clippy::too_many_arguments)]
    fn render_on_gpu(
        &mut self,
        frame: &EvaluatedFrame,
        providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
        font_store: &Arc<FontStore>,
        cancel: &Arc<AtomicBool>,
        raster_w: u32,
        raster_h: u32,
        stages: &mut SceneStageTimings,
    ) -> anyhow::Result<GpuRender> {
        use std::sync::atomic::Ordering;

        // The GPU pipeline is created lazily below. The caller configures an
        // already-existing GPU slot before entering this function, but on the
        // first live frame there is no slot yet, so that configuration cannot
        // reach the newly constructed pipeline. Reapply the context's live
        // policy after lazy initialization and after any size reseat. Without
        // this, the first GPU render uses still-frame (blocking) decode and
        // reports live_tick=0, which can stall Play on the exact frame that
        // should preroll playback.
        let live_nonblocking = self.live_nonblocking;
        let live_tick = self.live_tick;

        if self.gpu_policy == GpuBackendPolicy::Disabled {
            return Ok(GpuRender::Unavailable);
        }
        if self.gpu.is_none() {
            // Warm-device reuse first: cloning a handle out of the shared
            // slot builds a pipeline synchronously — no acquisition, no
            // blocking, and `gpu_init_us` stays `None` so warm reuse is
            // distinguishable from a cold init in diagnostics.
            let warm = self
                .shared_device
                .clone()
                .and_then(|shared| shared.get());
            if let Some(device) = warm {
                let mut pipeline = RenderPipeline::with_device(raster_w, raster_h, device);
                pipeline.set_font_store(Arc::clone(font_store));
                self.gpu = Some(GpuPreviewSlot {
                    pipeline,
                    raster_w,
                    raster_h,
                    font_store: Arc::clone(font_store),
                });
            } else if self.gpu_policy == GpuBackendPolicy::Shared {
                // `Shared` stills never pay cold acquisition: without a warm
                // device this frame is a CPU frame, with the same fail-loudly
                // verdict the still path has always had.
                return Ok(GpuRender::Unavailable);
            } else if !self.gpu_init_attempted {
                // One-time, first-frame cold initialization. Deliberately
                // lazy: a context that renders once never owns a device, and
                // a context that never renders never pays the (hundreds of
                // ms) adapter/device acquisition.
                //
                // Single-flight through the shared slot when one exists: a
                // concurrent warm worker (or another context's first frame)
                // may already own the build, in which case this frame JOINS
                // it and receives the same shared device instead of paying a
                // second acquisition and racing to publish. Contexts without
                // a shared slot (tests, one-shot harnesses) initialize
                // directly, exactly as before.
                self.gpu_init_attempted = true;
                let t0 = Instant::now();
                let device = match self.shared_device.clone() {
                    Some(shared) => shared.get_or_init_blocking(|| {
                        RenderPipeline::with_backend_blocking(raster_w, raster_h, None)
                            .gpu_device()
                    }),
                    None => RenderPipeline::with_backend_blocking(raster_w, raster_h, None)
                        .gpu_device(),
                };
                self.gpu_init_us = Some(t0.elapsed().as_micros() as u64);
                if let Some(device) = device {
                    // The device is already published set-if-empty by
                    // `get_or_init_blocking` (or owned outright when there is
                    // no shared slot): build the sized pipeline around it.
                    // Seat the snapshot fonts at construction: the reseat
                    // check below compares by pointer, so without this the
                    // first snapshot's frames would render with default
                    // fonts on both the GPU text path and the CPU fallback.
                    let mut pipeline =
                        RenderPipeline::with_device(raster_w, raster_h, device);
                    pipeline.set_font_store(Arc::clone(font_store));
                    self.gpu = Some(GpuPreviewSlot {
                        pipeline,
                        raster_w,
                        raster_h,
                        font_store: Arc::clone(font_store),
                    });
                }
                // No adapter: `self.gpu` stays `None` with `gpu_init_attempted`
                // set, so the session stays on CPU without retrying every frame.
            }
        }
        let Some(slot) = self.gpu.as_mut() else {
            return Ok(GpuRender::Unavailable);
        };
        // Raster size and fonts move with the quality governor and the
        // snapshot; both are reseated in place. The device — the expensive
        // part — is initialized exactly once.
        if slot.raster_w != raster_w || slot.raster_h != raster_h {
            slot.pipeline.set_size(raster_w, raster_h);
            slot.raster_w = raster_w;
            slot.raster_h = raster_h;
        }
        if !Arc::ptr_eq(&slot.font_store, font_store) {
            slot.pipeline.set_font_store(Arc::clone(font_store));
            slot.font_store = Arc::clone(font_store);
        }
        slot.pipeline.set_live_nonblocking(live_nonblocking);
        slot.pipeline.set_live_tick(live_tick);
        if cancel.load(Ordering::Acquire) {
            return Ok(GpuRender::Cancelled);
        }
        // Sub-stage wall time of the raster pass only: the one-time init above
        // is reported separately (`gpu_init_elapsed_us`) so it cannot masquerade
        // as a steady-state frame cost in the percentile window.
        let t0 = Instant::now();
        let outcome = slot
            .pipeline
            .render_frame_cancellable(frame, providers, cancel);
        stages.raster_us = t0.elapsed().as_micros() as u64;
        match outcome? {
            None => Ok(GpuRender::Cancelled),
            Some((rendered, raster, backend)) => {
                stages.raster = raster;
                stages.backend = match backend {
                    RenderBackend::Gpu => PreviewBackend::Gpu,
                    RenderBackend::Cpu => PreviewBackend::Cpu,
                };
                Ok(GpuRender::Frame(rendered))
            }
        }
    }

    /// [`render_preview_cancellable_with_state`] with the engine and renderer
    /// reused across calls. Same stages, same pixels, same cancellation
    /// points — only the construction moves out of the per-frame path.
    #[allow(clippy::too_many_arguments)]
    pub fn render_preview_cancellable_with_state(
        &mut self,
        state: &ProjectState,
        fps: f64,
        time_ms: f64,
        width: u32,
        height: u32,
        providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
        font_store: &Arc<FontStore>,
        cancel: &Arc<AtomicBool>,
        raster_scale: f64,
    ) -> anyhow::Result<Option<(RenderedFrame, SceneStageTimings)>> {
        use std::sync::atomic::Ordering;

        if cancel.load(Ordering::Acquire) {
            return Ok(None);
        }
        let mut stages = SceneStageTimings::default();
        // Correlated live tick (Task 1): note the worker's per-tick counter
        // on every provider before any fetch, so worker, graph, Media node,
        // and decoder logs name the same tick. Atomic stores only —
        // negligible next to a frame render. Renderer-side forwarding happens
        // below next to the live-flag seating (both renderers may be created
        // lazily there). Stills (tick 0, never set) keep clean logs.
        if self.live_nonblocking {
            let tick = self.live_tick;
            for provider in providers.values() {
                provider.note_live_tick(tick);
            }
        }
        // The TRANSPORT frame index, fanned out to every provider (live AND
        // still). A provider-side log line then names the same frame the
        // shell's lines do — the join that makes "was the frame produced?"
        // and "was it presented?" answerable from ONE log.
        {
            let frame_index = self.frame_index;
            for provider in providers.values() {
                provider.note_frame_index(frame_index);
            }
        }
        // `project_to_state_us` stays 0 by construction: that work moved to
        // snapshot-build time (a non-zero reading here would mean the hoist
        // was undone).
        if cancel.load(Ordering::Acquire) {
            return Ok(None);
        }
        let full_w = state.width.max(1);
        let full_h = state.height.max(1);
        // The INTERNAL raster target. At scale 1.0 this is the project canvas
        // (the historical behaviour); at 0.5 the renderer does ~1/4 of the pixel
        // work and the transport downsample below is usually skipped entirely.
        let (raster_w, raster_h) = raster_size(full_w, full_h, raster_scale);
        stages.internal_width = raster_w;
        stages.internal_height = raster_h;
        let ctx = monitor_frame_context(full_w, full_h, fps, time_ms, font_store);
        let engine = self.engine.get_or_insert_with(EvaluationEngine::new);
        engine.set_cancel_flag(Arc::clone(cancel));
        let t0 = Instant::now();
        let Some(mut frame) = engine.evaluate_cancellable(state, &ctx) else {
            return Ok(None);
        };
        stages.eval_us = t0.elapsed().as_micros() as u64;
        if cancel.load(Ordering::Acquire) {
            return Ok(None);
        }
        // Project space → raster space, BEFORE the renderer allocates its canvas.
        // The renderer then works exactly as before, only smaller.
        ner_evaluation::raster_scale::apply_raster_scale(&mut frame, raster_scale);
        // Decode warming (live only): note the frames this scene will need
        // NEXT, and any source entering its dead tail, so the background
        // warmer thread can decode them while the render loop stays free.
        // Runs before the render so the requests are issued even for a frame
        // that ends up superseded — the work is useful regardless.
        if let Some(warm) = self.warm_sink.as_ref() {
            if !cancel.load(Ordering::Acquire) {
                for (key, time) in decode_warm_targets(&frame, state, providers, time_ms, fps) {
                    warm.push(&key, time);
                }
            }
        }
        // GPU route first (live-preview policy only): the SAME evaluated frame
        // the CPU renderer below would consume, handed to the existing
        // GPU-capable `RenderPipeline`. The pipeline is initialized once, on
        // this frame, and reseated — never rebuilt — when the raster size or
        // the snapshot fonts change. Policy disabled, no adapter, or an
        // executor error all fall through to the CPU renderer, which is
        // byte-for-byte the pre-integration path.
        let live = self.live_nonblocking;
        let live_tick = self.live_tick;
        if let Some(slot) = self.gpu.as_mut() {
            slot.pipeline.set_live_nonblocking(live);
            slot.pipeline.set_live_tick(live_tick);
        }
        let rendered = match self.render_on_gpu(
            &frame,
            providers,
            font_store,
            cancel,
            raster_w,
            raster_h,
            &mut stages,
        )? {
            GpuRender::Frame(rendered) => rendered,
            GpuRender::Cancelled => return Ok(None),
            GpuRender::Unavailable => {
                let renderer = match self.renderer.as_mut() {
                    Some(renderer) if self.raster_w == raster_w && self.raster_h == raster_h => {
                        renderer
                    }
                    _ => {
                        self.renderer = Some(TimelineRenderer::new(raster_w, raster_h));
                        self.raster_w = raster_w;
                        self.raster_h = raster_h;
                        self.renderer.as_mut().expect("renderer just created")
                    }
                };
                renderer.set_font_store(Arc::clone(font_store));
                renderer.set_cancel_flag(Arc::clone(cancel));
                renderer.set_live_nonblocking(live);
                renderer.set_live_tick(live_tick);
                let t0 = Instant::now();
                let (rendered, raster) = match renderer.render_frame_timed(&frame, providers) {
                    Ok(output) => output,
                    Err(error) => {
                        return if error.is::<PreviewRenderCancelled>() {
                            Ok(None)
                        } else {
                            Err(error)
                        };
                    }
                };
                stages.raster_us = t0.elapsed().as_micros() as u64;
                stages.raster = raster;
                stages.backend = PreviewBackend::Cpu;
                rendered
            }
        };
        if cancel.load(Ordering::Acquire) {
            return Ok(None);
        }
        if (width, height) == (raster_w, raster_h) || width == 0 || height == 0 {
            return Ok(Some((rendered, stages)));
        }
        let t0 = Instant::now();
        let Some(scaled) =
            scale_rgba_cancellable(&rendered.rgba, raster_w, raster_h, width, height, cancel)?
        else {
            return Ok(None);
        };
        stages.scale_us = t0.elapsed().as_micros() as u64;
        Ok(Some((scaled, stages)))
    }

    /// Drain the last render's primary-frame fetch failures (clears the
    /// record). Empty when no renderer has materialized yet or the last
    /// frame fetched cleanly. Drains BOTH the CPU renderer and the GPU
    /// slot's pipeline, so a still that rendered on the GPU fails loudly on
    /// missing media exactly like a CPU still does. The still path drains
    /// this after every successful render and fails loudly on
    /// provider-present failures; the worker never drains (its
    /// hold-last-frame policy is unchanged).
    pub fn take_fetch_failures(&mut self) -> Vec<FrameFetchFailure> {
        let mut failures = self
            .renderer
            .as_mut()
            .map(|renderer| renderer.take_fetch_failures())
            .unwrap_or_default();
        if let Some(slot) = self.gpu.as_mut() {
            failures.extend(slot.pipeline.take_fetch_failures());
        }
        failures
    }

    /// Enable/disable live non-blocking frame acquisition for this context.
    /// The live worker sets this true once; paused stills never set it, so
    /// exact-position renders keep blocking behavior.
    pub fn set_live_nonblocking(&mut self, live: bool) {
        self.live_nonblocking = live;
    }

    /// Store the render worker's per-tick counter for correlated fetch
    /// logging (Task 1). The worker sets this every tick; the value fans
    /// out to both renderers and every provider on the next render.
    pub fn set_live_tick(&mut self, tick: u64) {
        self.live_tick = tick;
    }

    /// Store the TRANSPORT frame index of the frame being rendered.
    ///
    /// The provider-side log lines (a peek miss, a tail resolution, a prime)
    /// carry it, so a decoder line and the shell's line for the same frame can
    /// be read as ONE story. The worker tick counter is a different number and
    /// cannot be joined with the shell's `frame=` lines — which is why the
    /// decoder's lines and the renderer's lines could never be correlated.
    pub fn set_frame_index(&mut self, frame_index: u64) {
        self.frame_index = frame_index;
    }

    /// Install the decode-warm sink. Only the live worker installs one: the
    /// warmer thread decodes off the render loop, which is exactly what a
    /// paused one-shot still must not have (it wants the exact frame NOW).
    pub fn set_warm_sink(&mut self, sink: Arc<WarmRequestQueue>) {
        self.warm_sink = Some(sink);
    }

    /// Drain this frame's live-underrun count from both renderers (clears).
    pub fn take_live_underruns(&mut self) -> u64 {
        let cpu = self
            .renderer
            .as_mut()
            .map(|renderer| renderer.take_live_underruns())
            .unwrap_or(0);
        let gpu = self
            .gpu
            .as_mut()
            .map(|slot| slot.pipeline.take_live_underruns())
            .unwrap_or(0);
        cpu + gpu
    }
}

/// Monitor render that reuses a caller-owned font store, additionally
/// reporting per-stage wall times.
///
/// Same pixels as [`render_monitor_with_cached_resources`]; the only
/// difference is the returned [`SceneStageTimings`]. The preview pipeline
/// holds one `Arc<FontStore>` per render snapshot and calls this on every
/// frame, so per-frame font rebuilds (HTTP client construction, disk cache
/// reads, font parsing) do not recur during steady-state playback.
///
/// The caller must rebuild its font store when the project's font list or the
/// set of families referenced by text/caption clips changes; otherwise text
/// renders with stale typefaces.
pub fn render_monitor_with_cached_resources_timed(
    project: &Project,
    time_ms: f64,
    width: u32,
    height: u32,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
    font_store: &Arc<FontStore>,
) -> anyhow::Result<(RenderedFrame, SceneStageTimings)> {
    let cancel = Arc::new(AtomicBool::new(false));
    render_preview_cancellable(
        project, time_ms, width, height, providers, font_store, &cancel,
    )?
    .ok_or_else(|| anyhow::anyhow!("preview render unexpectedly observed cancellation"))
}

fn scale_rgba(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> RenderedFrame {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    for y in 0..dh {
        let sy = ((y as u64 * sh as u64) / dh as u64).min(sh as u64 - 1) as usize;
        for x in 0..dw {
            let sx = ((x as u64 * sw as u64) / dw as u64).min(sw as u64 - 1) as usize;
            let si = (sy * sw as usize + sx) * 4;
            let di = ((y as usize * dw as usize) + x as usize) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    RenderedFrame {
        width: dw,
        height: dh,
        rgba: out,
    }
}

/// Downsample a rendered frame while honoring cooperative cancellation.
///
/// Rows are processed in bounded chunks and the flag is checked between
/// chunks, so a superseded request can abandon an expensive 4K downsample
/// instead of finishing pixels nobody will display. `Ok(None)` is normal
/// supersession, not a rendering failure.
fn scale_rgba_cancellable(
    src: &[u8],
    sw: u32,
    sh: u32,
    dw: u32,
    dh: u32,
    cancel: &Arc<AtomicBool>,
) -> anyhow::Result<Option<RenderedFrame>> {
    let Some(rgba) = scale_rgba_to(src, sw, sh, dw, dh, cancel) else {
        return Ok(None);
    };
    Ok(Some(RenderedFrame {
        width: dw,
        height: dh,
        rgba,
    }))
}

/// Nearest-neighbor scale shared by the generic path above and the live fast
/// path (`fast_path.rs`): the fast path scales a decoded source frame onto
/// the raster canvas instead of compositing, so both must sample identically.
/// Returns `None` on cancellation. Callers must guarantee non-empty dims and
/// a correctly-sized `src`; a zero dimension yields an empty (but valid)
/// buffer rather than a panic.
pub(crate) fn scale_rgba_to(
    src: &[u8],
    sw: u32,
    sh: u32,
    dw: u32,
    dh: u32,
    cancel: &Arc<AtomicBool>,
) -> Option<Vec<u8>> {
    use std::sync::atomic::Ordering;

    const ROWS_PER_CHECK: u32 = 16;
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return Some(out);
    }
    for y in 0..dh {
        if y % ROWS_PER_CHECK == 0 && cancel.load(Ordering::Acquire) {
            return None;
        }
        let sy = ((y as u64 * sh as u64) / dh as u64).min(sh as u64 - 1) as usize;
        for x in 0..dw {
            let sx = ((x as u64 * sw as u64) / dw as u64).min(sw as u64 - 1) as usize;
            let si = (sy * sw as usize + sx) * 4;
            let di = ((y as usize * dw as usize) + x as usize) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::model::{
        create_empty_project, AppliedEffect, Clip, TimeRange, Track, TrackGroup, TrackType,
    };

    /// The warm queue is produced once per rendered clip and drained by a
    /// background thread, so its contract is about not flooding: identical
    /// requests collapse, distinct ones queue, and an over-long queue drops
    /// its oldest (a warm for a frame already presented is worthless).
    #[test]
    fn warm_request_queue_dedupes_drains_and_stays_bounded() {
        let queue = WarmRequestQueue::new();
        // Same source + ~same time: one entry (the render loop issues these
        // every frame; without the dedup the queue would be all repeats of
        // the frame being decoded right now).
        queue.push("clip-a.mp4", 1000.0);
        queue.push("clip-a.mp4", 1000.0);
        assert_eq!(queue.pending_len(), 1);
        // A distinct frame of the same source queues.
        queue.push("clip-a.mp4", 1200.0);
        // A distinct source queues.
        queue.push("clip-b.mp4", 1000.0);
        assert_eq!(queue.pending_len(), 3);

        let mut drained: Vec<(String, f64)> = Vec::new();
        queue.drain_into(&mut drained);
        assert_eq!(drained.len(), 3, "drain moves every pending request");
        assert_eq!(queue.pending_len(), 0, "drain clears the queue");

        // Bounded: the oldest entries go first when the queue overflows.
        for i in 0..(WARM_QUEUE_LIMIT + 20) {
            queue.push("flood.mp4", 5000.0 + (i as f64) * 200.0);
        }
        assert!(
            queue.pending_len() <= WARM_QUEUE_LIMIT,
            "queue must stay bounded, got {}",
            queue.pending_len(),
        );
    }

    /// Monitor contexts (still + live) carry the export-parity font measurer
    /// (`monitor_frame_context`), never the heuristic fallback: the same
    /// shared project state must wrap and lay out text identically in preview
    /// and export (the wrap-width divergence's sister bug).
    #[test]
    fn monitor_frame_context_uses_font_store_measurer_not_heuristic() {
        use ner_evaluation::text_renderer::fallback_font_bytes;
        use ner_evaluation::types::HeuristicTextMeasurer;
        use ner_evaluation::types::TextMeasurer;

        let mut store = FontStore::new();
        store.load_font("inter", 400, "regular", fallback_font_bytes().to_vec());
        let store = Arc::new(store);
        let ctx = monitor_frame_context(64, 36, 30.0, 1000.0, &store);
        let measurer = ctx.measurer.expect("monitor ctx must carry a measurer");
        // The font-backed measurer resolves "inter": its advance widths for
        // "MMM" differ from the heuristic (chars * fontSize * 0.6 = 0.6 * 48
        // * 3 = 86.4).
        let measured = measurer.measure("MMM", 48.0, 400, "inter");
        let heuristic = HeuristicTextMeasurer.measure("MMM", 48.0, 400, "inter");
        assert_ne!(
            measured, heuristic,
            "measurer must be the font store, not the heuristic fallback"
        );
        // The store itself agrees (same ab_glyph advance widths).
        assert_eq!(measured, store.measure("MMM", 48.0, 400, "inter"));
    }

    fn project_with_clip() -> Project {
        let mut p = create_empty_project("n5");
        // Start from a clean lane stack. `create_empty_project` is the TS
        // `createEmptyProject` contract and therefore ships a cold-open V1/A1
        // pair; this fixture wants a single explicit lane, and the pair also
        // ties with the fixture's track on `order` (both 0), which would make
        // the `tracks.sort_by_key(order)` below depend on HashMap iteration
        // order. Clearing both the map and the sequence membership keeps the
        // fixture deterministic and TS-valid.
        p.tracks.clear();
        for seq in p.sequences.values_mut() {
            seq.track_ids.clear();
        }
        p.tracks.insert(
            "v1".to_string(),
            Track {
                id: "v1".to_string(),
                track_type: TrackType::Video,
                group: TrackGroup::Video,
                name: "V1".to_string(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["c1".to_string()],
                paired_track_id: None,
            },
        );
        p.clips.insert(
            "c1".to_string(),
            Clip {
                id: "c1".to_string(),
                clip_type: ClipType::ColorMatte,
                track_id: "v1".to_string(),
                asset_id: None,
                name: "matte".to_string(),
                display: TimeRange {
                    from: 1000.0,
                    to: 3000.0,
                },
                trim: TimeRange {
                    from: 0.0,
                    to: 2000.0,
                },
                transform: Default::default(),
                details: serde_json::json!({"color": "#ff0000"}),
                applied_effects: Vec::new(),
                effect_ids: Vec::new(),
                keyframe_ids: Vec::new(),
                metadata: None,
                link_group_id: None,
                is_rotoscope_subject: false,
                rotoscope_source_track_id: None,
                rotoscope_matte_set_id: None,
                rotoscope_matte_version: None,
                rotoscope_matte_quality: None,
                label: None,
                is_merged: false,
                merged_clip_data: None,
                source_fps: None,
                source_duration: None,
                insertion_in: None,
                insertion_out: None,
            },
        );
        p
    }

    /// `ProjectState::fps` IS `scene_fps(project)` — the invariant the native
    /// preview's project→state hoist depends on.
    ///
    /// The preview renders from a cached `ProjectState` instead of re-deriving
    /// it per frame, so the scene fps now arrives as `state.fps`. That is only
    /// behaviour-preserving while `project_to_state` assigns exactly what
    /// `scene_fps` returns. The cases that matter are the ones where the two
    /// plausible fps readers disagree: a root fps of `0` (or negative) falls back
    /// to `30.0` in `scene_fps`, and a root fps above `120` is passed through
    /// unchanged — whereas the transport's `select_fps(..).clamp(1.0, 120.0)`
    /// would report `1.0` and `120.0` for the same projects.
    #[test]
    fn project_state_fps_is_scene_fps_for_every_root_fps() {
        for (root_fps, expected) in [
            (30.0_f64, 30.0_f64),
            (24.0, 24.0),
            (60.0, 60.0),
            (0.0, DEFAULT_FPS),
            (-1.0, DEFAULT_FPS),
            (240.0, 240.0),
        ] {
            let mut p = project_with_clip();
            let root = p.root_sequence_id.clone();
            p.sequences
                .get_mut(&root)
                .expect("root sequence exists")
                .fps = root_fps;
            let expected_fps = scene_fps(&p);
            assert_eq!(
                expected_fps, expected,
                "scene_fps fallback for root fps {root_fps}"
            );
            assert_eq!(
                project_to_state(&p).fps,
                expected_fps,
                "ProjectState::fps must equal scene_fps for root fps {root_fps}"
            );
        }
    }

    /// A project with no root sequence resolves to the default through BOTH
    /// readers, so the "missing sequence" case is not a divergence.
    #[test]
    fn project_state_fps_falls_back_when_the_root_sequence_is_missing() {
        let mut p = project_with_clip();
        p.root_sequence_id = "does-not-exist".to_string();
        assert_eq!(scene_fps(&p), DEFAULT_FPS);
        assert_eq!(project_to_state(&p).fps, DEFAULT_FPS);
    }

    /// THE WARM POLICY MUST COVER THE CURRENT POSITION AND THE INCOMING
    /// SIDE OF A TRANSITION.
    ///
    /// This is the transition that "never happens", pinned as a policy:
    ///
    /// 1. The CURRENT source position is warmed (not only the frames ahead).
    ///    A child opened one frame AHEAD of the request can never produce the
    ///    requested frame, so the incoming layer of a blend stayed empty for
    ///    the whole first half of the window.
    /// 2. The INCOMING clip's own cursor is warmed BEFORE the window opens.
    ///    The incoming clip is invisible until the window starts, so nothing
    ///    else ever warmed it — and at the window's first tick the decoder
    ///    had no frame for it.
    #[test]
    fn the_warm_policy_covers_the_current_position_and_the_incoming_side() {
        use octavius_core::model::{
            Transition, TransitionAlignment, TransitionEasing, TransitionHandles,
            TransitionPlacement,
        };

        struct WarmProbe;
        impl ner_decoder::FrameProvider for WarmProbe {
            fn dimensions(&self) -> (u32, u32) {
                (64, 36)
            }
            fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
                Ok(ner_decoder::VideoFrame {
                    width: 64,
                    height: 36,
                    data: vec![0; 64 * 36 * 4],
                    pts_ms: time_ms,
                    synthetic: false,
                })
            }
        }

        let mut p = create_empty_project("warm-policy");
        p.tracks.clear();
        for seq in p.sequences.values_mut() {
            seq.track_ids.clear();
        }
        p.tracks.insert(
            "v1".to_string(),
            Track {
                id: "v1".to_string(),
                track_type: TrackType::Video,
                group: TrackGroup::Video,
                name: "V1".to_string(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["a".to_string(), "b".to_string()],
                paired_track_id: None,
            },
        );
        let video = |id: &str, from: f64, to: f64| Clip {
            id: id.to_string(),
            clip_type: ClipType::Video,
            track_id: "v1".to_string(),
            asset_id: None,
            name: id.to_string(),
            display: TimeRange { from, to },
            trim: TimeRange { from: 0.0, to: to - from },
            transform: Default::default(),
            details: serde_json::json!({"src": format!("{id}.mp4")}),
            applied_effects: Vec::new(),
            effect_ids: Vec::new(),
            keyframe_ids: Vec::new(),
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        };
        p.clips.insert("a".to_string(), video("a", 0.0, 1000.0));
        p.clips.insert("b".to_string(), video("b", 1000.0, 2000.0));
        p.transitions.insert(
            "t1".to_string(),
            Transition {
                id: "t1".to_string(),
                kind: "additive-dissolve".to_string(),
                outgoing_clip_id: "a".to_string(),
                incoming_clip_id: Some("b".to_string()),
                placement: TransitionPlacement::Between,
                duration_ms: 500.0,
                alignment: TransitionAlignment::Center,
                easing: TransitionEasing::Linear,
                params: Default::default(),
                reverse: false,
                handles: TransitionHandles {
                    left_available_ms: 500.0,
                    right_available_ms: 500.0,
                    warning: false,
                },
            },
        );

        let state = project_to_state(&p);
        let key_a = ner_evaluation::types::provider_key_for("a.mp4", "a");
        let key_b = ner_evaluation::types::provider_key_for("b.mp4", "b");
        let probe: Arc<dyn ner_decoder::FrameProvider> = Arc::new(WarmProbe);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> =
            HashMap::from([(key_a.clone(), probe.clone()), (key_b.clone(), probe)]);

        // One frame BEFORE the transition window opens (the window is
        // [750, 1250] for a centred 500 ms transition at the 1000 ms cut).
        let time_ms = 700.0;
        let frame = evaluate_scene(&p, time_ms);
        let targets = decode_warm_targets(&frame, &state, &providers, time_ms, 30.0);

        assert!(
            targets
                .iter()
                .any(|(key, at)| key == &key_a && (*at - time_ms).abs() < 0.001),
            "the CURRENT source position must be warmed, got {targets:?}"
        );
        assert!(
            targets
                .iter()
                .any(|(key, at)| key == &key_b && at.abs() < 0.001),
            "the INCOMING clip's first source frame must be warmed before the \
             window opens, got {targets:?}"
        );
    }

    /// The variant-warm selection (Task 3) is project-driven and bounded: an
    /// effect-bearing clip contributes its start, a transition contributes
    /// its midpoint, and the total never exceeds the cap.
    #[test]
    fn representative_warm_times_cover_effects_and_transition_midpoints() {
        use octavius_core::model::{
            Transition, TransitionAlignment, TransitionEasing, TransitionHandles,
            TransitionPlacement,
        };
        let mut p = create_empty_project("warm-times");
        let video = |id: &str, from: f64, to: f64, effects: Vec<AppliedEffect>| Clip {
            id: id.to_string(),
            clip_type: ClipType::Video,
            track_id: "v1".to_string(),
            asset_id: None,
            name: id.to_string(),
            display: TimeRange { from, to },
            trim: TimeRange { from: 0.0, to: to - from },
            transform: Default::default(),
            details: serde_json::json!({"src": format!("{id}.mp4")}),
            applied_effects: effects,
            effect_ids: Vec::new(),
            keyframe_ids: Vec::new(),
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        };
        let effect = AppliedEffect {
            id: "fx1".to_string(),
            kind: "brightness".to_string(),
            params: serde_json::json!({}),
            enabled: true,
        };
        p.clips.insert(
            "a".to_string(),
            video("a", 0.0, 2000.0, vec![effect]),
        );
        p.clips
            .insert("b".to_string(), video("b", 2000.0, 4000.0, Vec::new()));
        p.transitions.insert(
            "t1".to_string(),
            Transition {
                id: "t1".to_string(),
                kind: "additive-dissolve".to_string(),
                outgoing_clip_id: "a".to_string(),
                incoming_clip_id: Some("b".to_string()),
                placement: TransitionPlacement::Between,
                duration_ms: 500.0,
                alignment: TransitionAlignment::Center,
                easing: TransitionEasing::Linear,
                params: Default::default(),
                reverse: false,
                handles: TransitionHandles {
                    left_available_ms: 500.0,
                    right_available_ms: 500.0,
                    warning: false,
                },
            },
        );
        // 30 fps: clip-a start + one frame, clip-b has no effects (only the
        // first-frame base time), transition midpoint at 2000.
        let times = representative_warm_times(&p, 30.0);
        assert!(
            times.iter().any(|t| (*t - 33.333).abs() < 1.0),
            "effect clip start warms its effect pipelines, got {times:?}"
        );
        assert!(
            times.iter().any(|t| (*t - 2000.0).abs() < 1.0),
            "transition midpoint warms its transition pipeline, got {times:?}"
        );
        assert!(
            times.len() <= MAX_VARIANT_WARM_RENDERS,
            "warm selection stays bounded, got {times:?}"
        );
        let mut sorted = times.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(times, sorted, "warm times render in timeline order");
    }

    #[test]
    fn duration_matches_player_computed_duration() {
        let p = project_with_clip();
        // natural end 3000 > 0 → computed duration is the natural end.
        assert_eq!(computed_duration_ms(&p), 3000.0);
        assert_eq!(natural_end_ms(&p), 3000.0);
        let empty = create_empty_project("empty");
        assert_eq!(natural_end_ms(&empty), 0.0);
        assert_eq!(computed_duration_ms(&empty), DEFAULT_DURATION_MS);
    }

    #[test]
    fn bridge_maps_sequence_track_clip_like_live_input() {
        let p = project_with_clip();
        let s = project_to_state(&p);
        // TS `createEmptyProject` (engine-core.ts:499) is portrait 1080x1920.
        assert_eq!((s.width, s.height), (1080, 1920));
        assert_eq!(s.fps, 30.0);
        assert_eq!(s.duration_ms, 3000.0);
        assert_eq!(s.tracks.len(), 1);
        assert_eq!(s.tracks[0].track_type, "video");
        assert_eq!(s.clips.len(), 1);
        assert_eq!(s.clips[0].display.from, 1000.0);
        assert_eq!(s.clips[0].colormatte_color, Some([255, 0, 0, 255]));
    }

    #[test]
    fn active_clips_use_half_open_window_sorted_by_from() {
        let p = project_with_clip();
        assert!(active_clips_at(&p, 999.0).is_empty());
        let at = active_clips_at(&p, 1000.0);
        assert_eq!(at.len(), 1);
        assert_eq!(at[0].clip_id, "c1");
        assert_eq!(at[0].local_ms, 0.0);
        assert_eq!(at[0].source_ms, 0.0);
        assert!(active_clips_at(&p, 3000.0).is_empty());
        let mid = active_clips_at(&p, 2000.0);
        assert_eq!(mid[0].local_ms, 1000.0);
    }

    #[test]
    fn scalar_rate_inversion_mirrors_media_playhead() {
        let mut p = project_with_clip();
        let c = p.clips.get_mut("c1").unwrap();
        c.details = serde_json::json!({"playbackRate": 2.0});
        let at = active_clips_at(&p, 2000.0);
        assert_eq!(at[0].effective_rate, 2.0);
        assert_eq!(at[0].source_ms, 2000.0);
    }

    #[test]
    fn evaluate_scene_finds_clip_with_effects_and_background() {
        let p = project_with_clip();
        let frame = evaluate_scene(&p, 2000.0);
        assert_eq!(frame.clips.len(), 1);
        assert_eq!(frame.clips[0].clip_id, "c1");
        assert_eq!(frame.background_color, Some([0, 0, 0, 255]));
        let empty = evaluate_scene(&p, 500.0);
        assert!(empty.clips.iter().all(|c| !c.visible));
    }

    /// Per-effect mask canvas (plan V2 Phase 4): effect-level masks are stored
    /// in canvas units, so `snapshot_effects` must canonicalize against the
    /// REAL scene canvas — not the 1920x1080 DEFAULT fallback. The default
    /// project is portrait 1080x1920, where the two denominators visibly
    /// disagree (oval cx=270 → x=0.25 real vs ≈0.14 fallback).
    #[test]
    fn effect_masks_canonicalize_against_scene_canvas_not_default() {
        let mut p = project_with_clip();
        // Portrait default project canvas (asserted by bridge test above).
        let seq_id = p.root_sequence_id.clone();
        let canvas = p.sequences.get(&seq_id).map(|s| s.canvas).unwrap();
        assert_eq!((canvas.width, canvas.height), (1080, 1920));
        p.clips
            .get_mut("c1")
            .unwrap()
            .applied_effects
            .push(AppliedEffect {
                id: "e1".into(),
                kind: "brightness".into(),
                params: serde_json::json!({
                    "effectMasks": { "masks": [{
                        "id": "m1", "enabled": true, "type": "oval",
                        "centerX": 270.0, "centerY": 960.0,
                        "radiusX": 108.0, "radiusY": 192.0
                    }]},
                }),
                enabled: true,
            });
        let state = project_to_state(&p);
        let masks = state.clips[0].effects[0].params["effectMasks"]["masks"]
            .as_array()
            .expect("effect masks survive snapshotting");
        assert_eq!(masks.len(), 1);
        let (x, y) = (
            masks[0]["x"].as_f64().unwrap(),
            masks[0]["y"].as_f64().unwrap(),
        );
        assert!(
            (x - 0.25).abs() < 1e-9,
            "x must use scene width 1080 (270/1080), got {x}"
        );
        assert!(
            (y - 0.5).abs() < 1e-9,
            "y must use scene height 1920 (960/1920), got {y}"
        );
    }

    #[test]
    fn render_monitor_produces_colored_pixels() {
        let p = project_with_clip();
        let out = render_monitor(&p, 2000.0, 64, 36).unwrap();
        assert_eq!((out.width, out.height), (64, 36));
        assert_eq!(out.rgba.len(), 64 * 36 * 4);
        // Red matte over black background: red channel dominates.
        let n = 64 * 36;
        let (mut r, mut b) = (0u64, 0u64);
        for px in out.rgba.chunks_exact(4) {
            r += px[0] as u64;
            b += px[2] as u64;
        }
        assert!((r / n as u64) > 200, "red matte must dominate");
        assert!((b / n as u64) < 50, "blue must stay near background");
    }

    #[test]
    fn preview_output_reports_full_canvas_raster_workload() {
        // Formal Phase 2B checkpoint: a 640×360 request is only the output
        // contract. The stages must separately report the internally
        // rasterized canvas so a 4K preview request cannot be mistaken for a
        // 640×360 workload.
        let mut p = project_with_clip();
        for seq in p.sequences.values_mut() {
            seq.canvas.width = 3840;
            seq.canvas.height = 2160;
        }
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let (rendered, stages) = render_monitor_with_cached_resources_timed(
            &p,
            2000.0,
            640,
            360,
            &providers,
            &font_store,
        )
        .unwrap();
        assert_eq!((rendered.width, rendered.height), (640, 360));
        assert_eq!(
            (stages.internal_width, stages.internal_height),
            (3840, 2160),
            "the preview output is downsampled after full-canvas rasterization"
        );
    }

    /// The user's failing shape: a 720×1280 portrait project previewed at
    /// 360×640. Half raster must report half internals, return the output
    /// size, and SKIP the downsample entirely (`scale_us == 0` — the 4× pixel
    /// work simply never happens).
    #[test]
    fn half_raster_skips_downscale_and_reports_half_internals() {
        let mut p = project_with_clip();
        for seq in p.sequences.values_mut() {
            seq.canvas.width = 720;
            seq.canvas.height = 1280;
        }
        let state = project_to_state(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let Some((rendered, stages)) = render_preview_cancellable_with_state(
            &state,
            scene_fps(&p),
            2000.0,
            360,
            640,
            &providers,
            &font_store,
            &cancel,
            0.5,
        )
        .unwrap() else {
            panic!("half render must complete");
        };
        assert_eq!((rendered.width, rendered.height), (360, 640));
        assert_eq!(
            (stages.internal_width, stages.internal_height),
            (360, 640),
            "half raster must rasterize at the output size, not the canvas"
        );
        assert_eq!(
            stages.scale_us, 0,
            "raster == output must skip the downsample pass"
        );
        // Non-vacuity: the red matte must paint (placement survived scaling).
        let n = 360 * 640;
        let mut r = 0u64;
        for px in rendered.rgba.chunks_exact(4) {
            r += px[0] as u64;
        }
        assert!(
            (r / n as u64) > 200,
            "red matte must dominate the half frame"
        );
    }

    /// Full-vs-Half parity on the same portrait project: the old path
    /// (720×1280 raster → 360×640 downsample) and the new path (360×640
    /// raster, no downsample) must agree, and Half must be deterministic.
    #[test]
    fn half_output_matches_full_output_downscaled_for_matte() {
        let mut p = project_with_clip();
        for seq in p.sequences.values_mut() {
            seq.canvas.width = 720;
            seq.canvas.height = 1280;
        }
        let state = project_to_state(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let render = |scale: f64| {
            render_preview_cancellable_with_state(
                &state,
                scene_fps(&p),
                2000.0,
                360,
                640,
                &providers,
                &font_store,
                &cancel,
                scale,
            )
            .unwrap()
            .expect("render must complete")
            .0
        };
        let full = render(1.0);
        let half = render(0.5);
        let half_again = render(0.5);
        assert_eq!(
            half.rgba, half_again.rgba,
            "half raster must be deterministic"
        );
        let diff = full
            .rgba
            .iter()
            .zip(half.rgba.iter())
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum::<u64>() as f64
            / full.rgba.len() as f64;
        assert!(
            diff < 2.0,
            "half output must match downscaled full (mean diff {diff:.2})"
        );
    }

    #[test]
    fn render_monitor_with_cached_resources_matches_uncached_pixels() {
        // The preview pipeline caches the font store across frames; the
        // cached path must produce byte-identical pixels to the uncached
        // path, or "persistent fonts" would be a visual regression.
        let p = project_with_clip();
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let plain = render_monitor_with_providers(&p, 2000.0, 64, 36, &providers).unwrap();
        let state = project_to_state(&p);
        let used = used_families_for(&state.clips);
        let font_store = Arc::new(build_font_store(&state.fonts, &used, &font_cache_dir()));
        let cached =
            render_monitor_with_cached_resources(&p, 2000.0, 64, 36, &providers, &font_store)
                .unwrap();
        assert_eq!((cached.width, cached.height), (plain.width, plain.height));
        assert_eq!(
            cached.rgba, plain.rgba,
            "cached font store must not change rendered pixels"
        );
    }

    // --- GPU backend selection / cancellation (Phase 3 integration) ---

    /// `OCTAVIUS_PREVIEW_BACKEND` mapping: explicit CPU forces the CPU path,
    /// explicit GPU/auto opts in, anything unrecognized keeps the caller's
    /// default (so a typo can never silently disable a requested GPU).
    #[test]
    fn gpu_backend_env_values_map_to_policies() {
        for value in ["cpu", "CPU", " off ", "0"] {
            assert_eq!(
                GpuBackendPolicy::parse(value, GpuBackendPolicy::Auto),
                GpuBackendPolicy::Disabled,
                "{value} must force the CPU path"
            );
        }
        for value in ["gpu", "GPU", "auto", "1"] {
            assert_eq!(
                GpuBackendPolicy::parse(value, GpuBackendPolicy::Disabled),
                GpuBackendPolicy::Auto,
                "{value} must opt in to the GPU path"
            );
        }
        for value in ["shared", "SHARED", " warm "] {
            assert_eq!(
                GpuBackendPolicy::parse(value, GpuBackendPolicy::Auto),
                GpuBackendPolicy::Shared,
                "{value} must select warm-device reuse without cold init"
            );
        }
        assert_eq!(GpuBackendPolicy::Disabled.as_str(), "disabled");
        assert_eq!(GpuBackendPolicy::Auto.as_str(), "auto");
        assert_eq!(GpuBackendPolicy::Shared.as_str(), "shared");
        for value in ["", "nonsense", "yes"] {
            assert_eq!(
                GpuBackendPolicy::parse(value, GpuBackendPolicy::Disabled),
                GpuBackendPolicy::Disabled,
                "{value} must keep the caller's default"
            );
            assert_eq!(
                GpuBackendPolicy::parse(value, GpuBackendPolicy::Auto),
                GpuBackendPolicy::Auto
            );
        }
    }

    /// Backend selection: a `Disabled` context must never probe for an adapter.
    /// Every one-shot caller (export harnesses, stills, tests) builds its
    /// context per frame, so an implicit probe would add wgpu device
    /// acquisition to each of them.
    #[test]
    fn gpu_policy_disabled_never_attempts_gpu_initialization() {
        let p = project_with_clip();
        let state = project_to_state(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let mut ctx = PreviewRenderContext::new();
        assert_eq!(ctx.gpu_policy(), GpuBackendPolicy::Disabled);
        let Some((rendered, stages)) = ctx
            .render_preview_cancellable_with_state(
                &state,
                scene_fps(&p),
                2000.0,
                64,
                36,
                &providers,
                &font_store,
                &cancel,
                1.0,
            )
            .unwrap()
        else {
            panic!("unflagged render must complete");
        };
        assert_eq!((rendered.width, rendered.height), (64, 36));
        assert_eq!(stages.backend, PreviewBackend::Cpu);
        assert_eq!(
            (stages.internal_width, stages.internal_height),
            (state.width, state.height),
            "raster stays full-canvas; the preview downsamples after"
        );
        assert!(
            !ctx.gpu_initialization_attempted(),
            "Disabled policy must never probe for an adapter"
        );
        assert_eq!(ctx.gpu_init_elapsed_us(), None);
    }

    /// Render helper shared by the sharing tests: one unflagged frame through
    /// any context, returning its reported backend.
    fn render_one_frame(
        ctx: &mut PreviewRenderContext,
        state: &ProjectState,
        fps: f64,
        providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
        font_store: &Arc<FontStore>,
        cancel: &Arc<AtomicBool>,
        time_ms: f64,
    ) -> PreviewBackend {
        let (rendered, stages) = ctx
            .render_preview_cancellable_with_state(
                state, fps, time_ms, 64, 36, providers, font_store, cancel, 1.0,
            )
            .unwrap()
            .expect("unflagged render must complete");
        assert_eq!((rendered.width, rendered.height), (64, 36));
        stages.backend
    }

    /// Warm-device sharing: whichever context initializes first publishes the
    /// device; a `Shared` still then renders on the GPU WITHOUT a cold init
    /// (`gpu_init_us` stays `None`, no second acquisition). Without an
    /// adapter the still stays on CPU and never probes — same pixels policy,
    /// no new failure mode.
    #[test]
    fn shared_policy_reuses_a_warm_device_without_cold_init() {
        let p = project_with_clip();
        let state = project_to_state(&p);
        let fps = scene_fps(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let shared = SharedGpuDevice::default();

        let mut warmer = PreviewRenderContext::new_live_preview_shared(shared.clone());
        let warm_backend = render_one_frame(
            &mut warmer,
            &state,
            fps,
            &providers,
            &font_store,
            &cancel,
            2000.0,
        );

        let mut still = PreviewRenderContext::new_paused_preview(shared.clone());
        assert_eq!(still.gpu_policy(), GpuBackendPolicy::Shared);
        let still_backend = render_one_frame(
            &mut still,
            &state,
            fps,
            &providers,
            &font_store,
            &cancel,
            2000.0,
        );

        if warmer.gpu_pipeline_ready() {
            println!("sharing test: warm device published, still reuses it (no cold init)");
            assert_eq!(warm_backend, PreviewBackend::Gpu);
            assert!(
                shared.is_warm(),
                "the first successful init must publish the warm device"
            );
            assert!(
                still.gpu_pipeline_ready(),
                "a still must reuse the published device"
            );
            assert_eq!(
                still.gpu_init_elapsed_us(),
                None,
                "reuse must not pay cold acquisition"
            );
            assert!(
                !still.gpu_initialization_attempted(),
                "reuse must not probe for an adapter"
            );
            assert_eq!(
                still_backend,
                PreviewBackend::Gpu,
                "the still renders where the worker renders"
            );
        } else {
            println!("sharing test: no adapter, still stays CPU without probing");
            assert_eq!(warm_backend, PreviewBackend::Cpu);
            assert!(
                !shared.is_warm(),
                "a failed init must publish nothing"
            );
            assert_eq!(still_backend, PreviewBackend::Cpu);
            assert!(
                !still.gpu_initialization_attempted(),
                "Shared stills never probe, with or without an adapter"
            );
        }
    }

    /// A `Shared` still with no warm device anywhere renders CPU and probes
    /// nothing: cold-app seeks stay fast and identical to the old behaviour.
    #[test]
    fn shared_policy_without_a_warm_device_is_cpu_and_probes_nothing() {
        let p = project_with_clip();
        let state = project_to_state(&p);
        let fps = scene_fps(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let mut still = PreviewRenderContext::new_paused_preview(SharedGpuDevice::default());

        let backend = render_one_frame(
            &mut still,
            &state,
            fps,
            &providers,
            &font_store,
            &cancel,
            2000.0,
        );
        assert_eq!(backend, PreviewBackend::Cpu);
        assert!(!still.gpu_initialization_attempted());
        assert_eq!(still.gpu_init_elapsed_us(), None);
        assert!(!still.gpu_pipeline_ready());
    }

    /// Auto policy: initialize ONCE, on the first frame, then reuse — and
    /// report the backend that ACTUALLY rendered each frame. With an adapter
    /// present that must be `Gpu`; without one it must be an honest `Cpu`,
    /// never a `Gpu` claimed on the strength of a probe.
    #[test]
    fn auto_gpu_policy_initializes_once_and_reports_the_backend_that_rendered() {
        let p = project_with_clip();
        let state = project_to_state(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let mut ctx = PreviewRenderContext::new_with_gpu_policy(GpuBackendPolicy::Auto);

        let render_at = |ctx: &mut PreviewRenderContext, time_ms: f64| {
            ctx.render_preview_cancellable_with_state(
                &state,
                scene_fps(&p),
                time_ms,
                64,
                36,
                &providers,
                &font_store,
                &cancel,
                1.0,
            )
            .unwrap()
            .expect("unflagged render must complete")
        };

        let (first, stages) = render_at(&mut ctx, 2000.0);
        assert_eq!((first.width, first.height), (64, 36));
        assert!(
            ctx.gpu_initialization_attempted(),
            "the first frame pays the one-time initialization"
        );
        let init_us = ctx
            .gpu_init_elapsed_us()
            .expect("initialization must be timed");

        let (second, stages2) = render_at(&mut ctx, 2033.0);
        assert_eq!((second.width, second.height), (64, 36));
        assert_eq!(
            ctx.gpu_init_elapsed_us(),
            Some(init_us),
            "initialization must happen once per context, not per frame"
        );
        assert_eq!(
            stages2.backend, stages.backend,
            "the backend must not flap between frames"
        );
        // Visible with `-- --nocapture`: the machine's actual outcome, so a
        // green run says WHICH backend was exercised rather than implying one.
        eprintln!(
            "gpu policy=auto adapter={} init_us={:?} frame_path={}",
            ctx.gpu_pipeline_ready(),
            ctx.gpu_init_elapsed_us(),
            stages.backend.as_str(),
        );
        if ctx.gpu_pipeline_ready() {
            assert_eq!(
                stages.backend,
                PreviewBackend::Gpu,
                "an available GPU must be the one that renders"
            );
        } else {
            assert_eq!(
                stages.backend,
                PreviewBackend::Cpu,
                "no adapter must be reported as CPU, never as GPU"
            );
        }
        // Accounting stays meaningful on either backend: the raster geometry
        // (full canvas, then downsampled) and the clip coverage the
        // black-frame signal reads from.
        assert_eq!(
            (stages.internal_width, stages.internal_height),
            (state.width, state.height),
            "both backends rasterize the same canvas geometry"
        );
        assert!(
            stages.raster.evaluated_clips >= 1,
            "clip coverage must be reported on the active backend, got {stages:?}"
        );
        assert!(
            stages.raster.visible_clips >= 1,
            "the project's clip is visible at 2000ms"
        );
    }

    #[test]
    fn first_lazy_gpu_frame_uses_live_nonblocking_media_fetch() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct LiveProbe {
            blocking_fetches: AtomicUsize,
            live_fetches: AtomicUsize,
            live_tick: AtomicUsize,
        }

        impl ner_decoder::FrameProvider for LiveProbe {
            fn dimensions(&self) -> (u32, u32) {
                (64, 36)
            }

            fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
                self.blocking_fetches.fetch_add(1, Ordering::Relaxed);
                Ok(frame(time_ms))
            }

            fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
                self.live_fetches.fetch_add(1, Ordering::Relaxed);
                Some(frame(time_ms))
            }

            fn note_live_tick(&self, tick: u64) {
                self.live_tick.store(tick as usize, Ordering::Relaxed);
            }
        }

        fn frame(time_ms: f64) -> ner_decoder::VideoFrame {
            let mut data = vec![0; 64 * 36 * 4];
            for pixel in data.chunks_exact_mut(4) {
                pixel.copy_from_slice(&[180, 32, 16, 255]);
            }
            ner_decoder::VideoFrame {
                width: 64,
                height: 36,
                data,
                pts_ms: time_ms,
                synthetic: false,
            }
        }

        let mut project = project_with_clip();
        let clip = project.clips.get_mut("c1").expect("fixture clip");
        clip.clip_type = ClipType::Video;
        clip.details = serde_json::json!({"src": "live-probe.mp4", "width": 64, "height": 36});
        let state = project_to_state(&project);
        let probe = Arc::new(LiveProbe {
            blocking_fetches: AtomicUsize::new(0),
            live_fetches: AtomicUsize::new(0),
            live_tick: AtomicUsize::new(0),
        });
        let provider: Arc<dyn ner_decoder::FrameProvider> = probe.clone();
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> =
            HashMap::from([("live-probe.mp4".to_string(), provider)]);
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let mut context = PreviewRenderContext::new_with_gpu_policy(GpuBackendPolicy::Auto);
        context.set_live_nonblocking(true);
        context.set_live_tick(4242);

        context
            .render_preview_cancellable_with_state(
                &state,
                scene_fps(&project),
                2000.0,
                64,
                36,
                &providers,
                &font_store,
                &cancel,
                1.0,
            )
            .expect("live render must not fail")
            .expect("live frame must render");

        assert_eq!(
            probe.blocking_fetches.load(Ordering::Relaxed),
            0,
            "the first lazily-created GPU pipeline must not use still-mode decoding"
        );
        assert!(
            probe.live_fetches.load(Ordering::Relaxed) > 0,
            "the first live frame must use the non-blocking provider path"
        );
        assert_eq!(probe.live_tick.load(Ordering::Relaxed), 4242);
    }

    /// A request cancelled before it starts yields no frame AND does no work —
    /// in particular it never pays for GPU initialization, so a rapid scrub
    /// cannot stack device acquisitions behind cancelled renders.
    #[test]
    fn cancelled_request_returns_no_frame_without_touching_the_gpu() {
        let p = project_with_clip();
        let state = project_to_state(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(true));
        let mut ctx = PreviewRenderContext::new_with_gpu_policy(GpuBackendPolicy::Auto);
        let outcome = ctx
            .render_preview_cancellable_with_state(
                &state,
                scene_fps(&p),
                2000.0,
                64,
                36,
                &providers,
                &font_store,
                &cancel,
                1.0,
            )
            .expect("cancellation is not an error");
        assert!(outcome.is_none(), "a cancelled request must yield no frame");
        assert!(
            !ctx.gpu_initialization_attempted(),
            "a cancelled request must not pay for GPU initialization"
        );
    }

    /// Mid-session supersede on a GPU-enabled context: frame N renders, the
    /// generation flag flips (seek / transport abort), and frame N+1 with that
    /// flag must return `None` — the pixels an older generation produced can
    /// never be handed back after a newer request took over.
    #[test]
    fn superseded_render_is_dropped_after_a_successful_frame() {
        let p = project_with_clip();
        let state = project_to_state(&p);
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let font_store = Arc::new(FontStore::new());
        let cancel = Arc::new(AtomicBool::new(false));
        let mut ctx = PreviewRenderContext::new_with_gpu_policy(GpuBackendPolicy::Auto);

        let live = ctx
            .render_preview_cancellable_with_state(
                &state,
                scene_fps(&p),
                2000.0,
                64,
                36,
                &providers,
                &font_store,
                &cancel,
                1.0,
            )
            .unwrap()
            .expect("first, unflagged render must produce a frame");
        let backend_after_first = live.1.backend;
        assert!(
            ctx.backend_changed(backend_after_first),
            "the first report is always a change"
        );

        // The supersede: the same flag this render would have used is set.
        cancel.store(true, std::sync::atomic::Ordering::Release);
        let superseded = ctx
            .render_preview_cancellable_with_state(
                &state,
                scene_fps(&p),
                2066.0,
                64,
                36,
                &providers,
                &font_store,
                &cancel,
                1.0,
            )
            .expect("cancellation is not an error");
        assert!(
            superseded.is_none(),
            "a superseded render must drop its pixels, not return them"
        );
        assert!(
            ctx.gpu_init_elapsed_us().is_some(),
            "the first frame still ran and paid the one-time init"
        );
        assert!(
            !ctx.backend_changed(backend_after_first),
            "a dropped frame reports no backend transition"
        );
    }

    /// The transition log only speaks on flips: first report, then only when
    /// the backend actually changes (CPU→GPU after init, GPU→CPU after a
    /// fallback).
    #[test]
    fn backend_changed_reports_only_flips() {
        let mut ctx = PreviewRenderContext::new();
        assert!(
            ctx.backend_changed(PreviewBackend::Cpu),
            "the first report is always a change"
        );
        assert!(!ctx.backend_changed(PreviewBackend::Cpu));
        assert!(ctx.backend_changed(PreviewBackend::Gpu));
        assert!(!ctx.backend_changed(PreviewBackend::Gpu));
        assert!(ctx.backend_changed(PreviewBackend::Cpu));
    }
}