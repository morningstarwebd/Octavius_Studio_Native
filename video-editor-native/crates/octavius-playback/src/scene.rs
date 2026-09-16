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
use std::sync::Arc;

use ner_evaluation::types::{CancellationToken, EvaluatedFrame, FrameContext};
use ner_evaluation::EvaluationEngine;
use ner_protocol::snapshot::{Background, Effect, Font, GlobalGrading, TimeRange, Transform};
use ner_renderer::{RenderedFrame, TimelineRenderer};
use ner_snapshot::{
    Clip as SnapshotClip, ClipType as SnapshotClipType, ProjectState, Track as SnapshotTrack,
    Transition as SnapshotTransition, TransitionPlacement as SnapshotPlacement,
};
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

fn details_map(clip: &octavius_core::model::Clip) -> HashMap<String, serde_json::Value> {
    clip.details
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}

fn snapshot_effects(clip: &octavius_core::model::Clip) -> Vec<Effect> {
    clip.applied_effects
        .iter()
        .map(|e| Effect {
            id: e.id.clone(),
            kind: e.kind.clone(),
            params: e
                .params
                .as_object()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default(),
            enabled: e.enabled,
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
            let details = details_map(c);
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
                effects: snapshot_effects(c),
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
                params: t.params.clone(),
                resolved_controls: t.params.clone(),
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

    ProjectState {
        width,
        height,
        fps,
        duration_ms,
        background: Background {
            bg_type: project.background.bg_type.clone(),
            value: project.background.value.clone(),
        },
        tracks,
        clips,
        transitions,
        // Keyframe tracks belong to N11; scalar rate fields stay live (below).
        keyframe_tracks: HashMap::new(),
        fonts: project
            .fonts
            .iter()
            .map(|f| Font {
                name: f.name.clone(),
                post_script_name: f.post_script_name.clone(),
                url: f.url.clone(),
            })
            .collect(),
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
        cancel_token: CancellationToken::new(),
        measurer: None,
    };
    EvaluationEngine::new().evaluate(&state, &ctx)
}

/// Render the program-monitor frame: evaluate then rasterize through
/// `ner-renderer` with an empty media-provider map (N12 owns providers;
/// provider-less media renders transparent, never fake).
pub fn render_monitor(
    project: &Project,
    time_ms: f64,
    width: u32,
    height: u32,
) -> anyhow::Result<RenderedFrame> {
    let frame = evaluate_scene(project, time_ms);
    let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
    TimelineRenderer::new(width, height).render_frame(&frame, &providers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::model::{
        create_empty_project, Clip, TimeRange, Track, TrackGroup, TrackType,
    };

    fn project_with_clip() -> Project {
        let mut p = create_empty_project("n5");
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
        assert_eq!((s.width, s.height), (1920, 1080));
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
}
