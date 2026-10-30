use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use octavius_core::model::{ClipType, Project};

use super::projection::{ProjectState, DEFAULT_FPS};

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
pub(crate) const WARM_QUEUE_LIMIT: usize = 64;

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
        if pending
            .iter()
            .any(|(s, t)| s == provider_key && (*t - time_ms).abs() < 1.0)
        {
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
