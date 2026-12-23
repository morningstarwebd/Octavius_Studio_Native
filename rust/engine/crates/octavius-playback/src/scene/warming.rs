use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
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
/// Priority of one warming request. Lower value = more important, mirroring
/// `PreviewJobPriority` in the preview cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarmPriority {
    /// The frame(s) the playhead needs now.
    CurrentFrame = 0,
    /// An upcoming transition's incoming side.
    Transition = 1,
    /// Ordinary render-ahead preparation.
    RenderAhead = 2,
}

/// Resource-pressure admission for one warming request.
///
/// Normal admits the adaptive policy's full output; Elevated removes ordinary
/// render-ahead work; Critical admits nothing. Warming is optional in every
/// tier: a refused request never affects frame evaluation.
pub fn warm_priority_admitted(
    priority: WarmPriority,
    pressure: ner_protocol::resource_pressure::ResourcePressureTier,
) -> bool {
    use ner_protocol::resource_pressure::ResourcePressureTier;
    match pressure {
        ResourcePressureTier::Normal => true,
        ResourcePressureTier::Elevated => priority != WarmPriority::RenderAhead,
        ResourcePressureTier::Critical => false,
    }
}

/// The two EXISTING identities a warming request is derived from.
///
/// `playback_generation` is `AppState.preview_generation` (transport/seek/
/// content supersession); `snapshot_generation` is the `RenderSnapshot.revision`
/// of the exact immutable snapshot whose state and providers produced the
/// request. Neither is a new authority: both are read from the production
/// values and carried together so a request can never be validated against a
/// different snapshot merely because its provider key still exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct WarmIdentity {
    pub playback_generation: u64,
    pub snapshot_revision: u64,
}

impl WarmIdentity {
    pub fn new(playback_generation: u64, snapshot_revision: u64) -> Self {
        Self {
            playback_generation,
            snapshot_revision,
        }
    }

    /// True when this identity is not older than `floor` on either axis.
    /// Both axes are monotonic in the process, so this is the queue's
    /// stale-enqueue fence; the warmer revalidates the real values anyway.
    pub fn is_at_least(self, floor: WarmIdentity) -> bool {
        self.playback_generation >= floor.playback_generation
            && self.snapshot_revision >= floor.snapshot_revision
    }
}

/// Per-tick inputs the warming policy needs from the production render path.
///
/// Deliberately plain data: the shell owns the authoritative generation,
/// transport, pressure and queue readings and passes them in; the playback
/// library owns the policy. No field is a new generation authority.
#[derive(Debug, Clone, Copy)]
pub struct WarmRuntime {
    pub identity: WarmIdentity,
    pub direction: PlaybackDirection,
    pub playback_rate: f64,
    pub pressure: ner_protocol::resource_pressure::ResourcePressureTier,
    pub prep_latency_ms: f64,
    pub cache_readiness: f64,
}

impl Default for WarmRuntime {
    fn default() -> Self {
        Self {
            identity: WarmIdentity::default(),
            direction: PlaybackDirection::Forward,
            playback_rate: 1.0,
            pressure: ner_protocol::resource_pressure::ResourcePressureTier::Normal,
            prep_latency_ms: 0.0,
            cache_readiness: 0.0,
        }
    }
}

/// One warming request: what to prepare, for which source time, why, and from
/// which playback/snapshot identity it originated.
///
/// Deduplication and invalidation are scoped to the FULL identity, so
/// new-generation work is never merged with (and thus suppressed by) work from
/// a superseded one.
#[derive(Debug, Clone, PartialEq)]
pub struct WarmRequest {
    pub provider_key: String,
    pub source_ms: f64,
    pub priority: WarmPriority,
    pub identity: WarmIdentity,
    /// Stamped by [`WarmRequestQueue::push_request`] on admission, so the
    /// warmer can report queue wait without a second timestamp map.
    pub enqueued_at: Option<Instant>,
}

impl WarmRequest {
    /// Legacy constructor: playback generation only, snapshot revision 0.
    pub fn new(
        provider_key: impl Into<String>,
        source_ms: f64,
        priority: WarmPriority,
        generation: u64,
    ) -> Self {
        Self::identified(
            provider_key,
            source_ms,
            priority,
            WarmIdentity::new(generation, 0),
        )
    }

    /// Identity-carrying constructor used by production request producers.
    pub fn identified(
        provider_key: impl Into<String>,
        source_ms: f64,
        priority: WarmPriority,
        identity: WarmIdentity,
    ) -> Self {
        Self {
            provider_key: provider_key.into(),
            source_ms,
            priority,
            identity,
            enqueued_at: None,
        }
    }
}

/// Bounded, lock-free counters for the production warmer.
///
/// Every field is a single atomic; there are no vectors and no per-frame
/// allocations. `prepare_*` covers what the `prime_for_consumer` contract can
/// actually observe: calls, elapsed time and whether the identity moved while
/// the call was running. `prepare_returned` means the call returned - NOT that
/// a decode or cache preparation succeeded. The contract returns `()`, so a
/// provider-internal failure is not observable here; `prepare_stale_after`
/// means the identity had moved by the time the call returned.
#[derive(Debug, Default)]
pub struct WarmTelemetry {
    admitted: AtomicU64,
    deduped: AtomicU64,
    rejected_full: AtomicU64,
    rejected_stale_enqueue: AtomicU64,
    evicted: AtomicU64,
    invalidated: AtomicU64,
    queue_high_water: AtomicU64,
    priority_current: AtomicU64,
    priority_transition: AtomicU64,
    priority_render_ahead: AtomicU64,
    prepare_attempts: AtomicU64,
    prepare_returned: AtomicU64,
    prepare_stale_after: AtomicU64,
    prepare_us_total: AtomicU64,
    prepare_us_max: AtomicU64,
    prepare_us_ewma: AtomicU64,
    queue_wait_us_total: AtomicU64,
    queue_wait_us_max: AtomicU64,
    queue_wait_us_ewma: AtomicU64,
    pressure_suppressed: AtomicU64,
    rejected_playback: AtomicU64,
    rejected_snapshot: AtomicU64,
    missing_provider: AtomicU64,
}

/// Plain snapshot of [`WarmTelemetry`] for one bounded diagnostic line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WarmStats {
    pub admitted: u64,
    pub deduped: u64,
    pub rejected_full: u64,
    pub rejected_stale_enqueue: u64,
    pub evicted: u64,
    pub invalidated: u64,
    pub queue_high_water: u64,
    pub priority_current: u64,
    pub priority_transition: u64,
    pub priority_render_ahead: u64,
    pub prepare_attempts: u64,
    pub prepare_returned: u64,
    pub prepare_stale_after: u64,
    pub prepare_us_total: u64,
    pub prepare_us_max: u64,
    pub prepare_us_ewma: u64,
    pub queue_wait_us_total: u64,
    pub queue_wait_us_max: u64,
    pub queue_wait_us_ewma: u64,
    pub pressure_suppressed: u64,
    pub rejected_playback: u64,
    pub rejected_snapshot: u64,
    pub missing_provider: u64,
}

impl WarmTelemetry {
    fn snapshot(&self) -> WarmStats {
        WarmStats {
            admitted: self.admitted.load(Ordering::Relaxed),
            deduped: self.deduped.load(Ordering::Relaxed),
            rejected_full: self.rejected_full.load(Ordering::Relaxed),
            rejected_stale_enqueue: self.rejected_stale_enqueue.load(Ordering::Relaxed),
            evicted: self.evicted.load(Ordering::Relaxed),
            invalidated: self.invalidated.load(Ordering::Relaxed),
            queue_high_water: self.queue_high_water.load(Ordering::Relaxed),
            priority_current: self.priority_current.load(Ordering::Relaxed),
            priority_transition: self.priority_transition.load(Ordering::Relaxed),
            priority_render_ahead: self.priority_render_ahead.load(Ordering::Relaxed),
            prepare_attempts: self.prepare_attempts.load(Ordering::Relaxed),
            prepare_returned: self.prepare_returned.load(Ordering::Relaxed),
            prepare_stale_after: self.prepare_stale_after.load(Ordering::Relaxed),
            prepare_us_total: self.prepare_us_total.load(Ordering::Relaxed),
            prepare_us_max: self.prepare_us_max.load(Ordering::Relaxed),
            prepare_us_ewma: self.prepare_us_ewma.load(Ordering::Relaxed),
            queue_wait_us_total: self.queue_wait_us_total.load(Ordering::Relaxed),
            queue_wait_us_max: self.queue_wait_us_max.load(Ordering::Relaxed),
            queue_wait_us_ewma: self.queue_wait_us_ewma.load(Ordering::Relaxed),
            pressure_suppressed: self.pressure_suppressed.load(Ordering::Relaxed),
            rejected_playback: self.rejected_playback.load(Ordering::Relaxed),
            rejected_snapshot: self.rejected_snapshot.load(Ordering::Relaxed),
            missing_provider: self.missing_provider.load(Ordering::Relaxed),
        }
    }

    fn note_admitted(&self, priority: WarmPriority) {
        self.admitted.fetch_add(1, Ordering::Relaxed);
        match priority {
            WarmPriority::CurrentFrame => &self.priority_current,
            WarmPriority::Transition => &self.priority_transition,
            WarmPriority::RenderAhead => &self.priority_render_ahead,
        }
        .fetch_add(1, Ordering::Relaxed);
    }

    fn note_prepare(
        &self,
        duration: std::time::Duration,
        queue_wait: Option<std::time::Duration>,
        stale_after: bool,
    ) {
        let us = duration.as_micros().min(u128::from(u64::MAX)) as u64;
        self.prepare_returned.fetch_add(1, Ordering::Relaxed);
        if stale_after {
            self.prepare_stale_after.fetch_add(1, Ordering::Relaxed);
        }
        self.prepare_us_total.fetch_add(us, Ordering::Relaxed);
        self.prepare_us_max.fetch_max(us, Ordering::Relaxed);
        let previous = self.prepare_us_ewma.load(Ordering::Relaxed);
        // Same 1/4 weight as the policy EWMA, in integer arithmetic.
        let next = if previous == 0 {
            us
        } else {
            previous.saturating_mul(3).saturating_add(us) / 4
        };
        self.prepare_us_ewma.store(next, Ordering::Relaxed);
        if let Some(wait) = queue_wait {
            let wait_us = wait.as_micros().min(u128::from(u64::MAX)) as u64;
            self.queue_wait_us_total
                .fetch_add(wait_us, Ordering::Relaxed);
            self.queue_wait_us_max.fetch_max(wait_us, Ordering::Relaxed);
            let previous = self.queue_wait_us_ewma.load(Ordering::Relaxed);
            let next = if previous == 0 {
                wait_us
            } else {
                previous.saturating_mul(3).saturating_add(wait_us) / 4
            };
            self.queue_wait_us_ewma.store(next, Ordering::Relaxed);
        }
    }
}

pub struct WarmRequestQueue {
    pending: std::sync::Mutex<std::collections::VecDeque<WarmRequest>>,
    /// (provider, 100 ms bucket, full identity) -> last enqueue.
    recent: std::sync::Mutex<HashMap<(String, i64, WarmIdentity), Instant>>,
    /// Monotonic stale-enqueue fence. Best-effort early rejection only: the
    /// warmer revalidates the real production values before preparing.
    floor: std::sync::Mutex<WarmIdentity>,
    telemetry: WarmTelemetry,
}

impl std::fmt::Debug for WarmRequestQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WarmRequestQueue")
            .field("pending_len", &self.pending_len())
            .field("stats", &self.telemetry.snapshot())
            .finish()
    }
}

impl Default for WarmRequestQueue {
    fn default() -> Self {
        Self {
            pending: std::sync::Mutex::new(std::collections::VecDeque::new()),
            recent: std::sync::Mutex::new(HashMap::new()),
            floor: std::sync::Mutex::new(WarmIdentity::default()),
            telemetry: WarmTelemetry::default(),
        }
    }
}

impl WarmRequestQueue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bounded capacity of the pending queue.
    pub fn capacity(&self) -> usize {
        WARM_QUEUE_LIMIT
    }

    /// Note that the frames around `time_ms` of the source behind
    /// `provider_key` will be needed soon.
    ///
    /// Legacy enqueue: render-ahead priority in generation 0. Production
    /// producers use [`Self::push_request`] with a full [`WarmIdentity`].
    pub fn push(&self, provider_key: &str, time_ms: f64) {
        let _ = self.push_request(WarmRequest::new(
            provider_key,
            time_ms,
            WarmPriority::RenderAhead,
            0,
        ));
    }

    /// Enqueue one request. Returns whether it was accepted.
    ///
    /// Requests older than the queue's invalidation floor are refused, so a
    /// rapid seek cannot re-admit pre-seek work. Queue-full policy evicts the
    /// oldest request among the lowest priority present when the incoming
    /// request is at least as important; otherwise the incoming request is
    /// dropped. This is bounded freshness, not round-robin fairness.
    pub fn push_request(&self, mut request: WarmRequest) -> bool {
        let floor = *self
            .floor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !request.identity.is_at_least(floor) {
            self.telemetry
                .rejected_stale_enqueue
                .fetch_add(1, Ordering::Relaxed);
            return false;
        }
        // 100 ms bucket scoped to the FULL identity: two requests inside one
        // bucket are the same frame for every practical purpose, and the
        // bucket keeps `recent` bounded by the number of distinct frames in
        // flight. A NEW generation is never suppressed by an old one.
        let key = (
            request.provider_key.clone(),
            (request.source_ms / 100.0).round() as i64,
            request.identity,
        );
        let now = Instant::now();
        {
            let recent = self
                .recent
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(at) = recent.get(&key) {
                if now.saturating_duration_since(*at) < WARM_COOLDOWN {
                    self.telemetry.deduped.fetch_add(1, Ordering::Relaxed);
                    return false;
                }
            }
        }
        let mut pending = self
            .pending
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        // Re-check the floor while holding the pending lock. Without this,
        // an invalidation landing between the first check and this lock could
        // let one pre-seek request slip back in. Lock order is pending→floor;
        // `invalidate_before` releases the floor before taking pending, so
        // the two cannot deadlock.
        let floor = *self
            .floor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !request.identity.is_at_least(floor) {
            self.telemetry
                .rejected_stale_enqueue
                .fetch_add(1, Ordering::Relaxed);
            return false;
        }
        if pending.iter().any(|r| {
            r.provider_key == request.provider_key
                && (r.source_ms - request.source_ms).abs() < 1.0
                && r.identity == request.identity
        }) {
            self.telemetry.deduped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        if pending.len() >= WARM_QUEUE_LIMIT {
            let worst = pending
                .iter()
                .enumerate()
                .max_by_key(|(index, r)| (r.priority, std::cmp::Reverse(*index)))
                .map(|(index, r)| (index, r.priority));
            match worst {
                Some((index, worst_priority)) if request.priority <= worst_priority => {
                    pending.remove(index);
                    self.telemetry.evicted.fetch_add(1, Ordering::Relaxed);
                }
                _ => {
                    self.telemetry.rejected_full.fetch_add(1, Ordering::Relaxed);
                    return false;
                }
            }
        }
        let admitted_priority = request.priority;
        request.enqueued_at = Some(now);
        pending.push_back(request);
        let depth = pending.len() as u64;
        drop(pending);
        self.telemetry
            .queue_high_water
            .fetch_max(depth, Ordering::Relaxed);
        self.telemetry.note_admitted(admitted_priority);
        {
            let mut recent = self
                .recent
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            recent.insert(key, now);
            if recent.len() > WARM_QUEUE_LIMIT * 4 {
                recent.retain(|_, at| now.saturating_duration_since(*at) < WARM_COOLDOWN);
                // Expiry alone does not bound a burst of unique fresh keys.
                // Drop the oldest entries until the hard cap is met: dedup is
                // best-effort, memory is not.
                while recent.len() > WARM_QUEUE_LIMIT * 4 {
                    let Some(victim) = recent
                        .iter()
                        .min_by_key(|(_, at)| **at)
                        .map(|(key, _)| key.clone())
                    else {
                        break;
                    };
                    recent.remove(&victim);
                }
            }
        }
        true
    }

    /// Drop queued requests (and dedup history) older than `identity` on
    /// either axis, and advance the enqueue floor. Called on seek, transport
    /// generation changes and snapshot publication. Returns how many queued
    /// requests were discarded.
    ///
    /// In-flight work is not reachable from here: the warmer revalidates
    /// identity immediately before and after preparation, but a provider call
    /// already running cannot be cancelled through the current contract.
    pub fn invalidate_before(&self, identity: WarmIdentity) -> usize {
        {
            let mut floor = self
                .floor
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            floor.playback_generation = floor.playback_generation.max(identity.playback_generation);
            floor.snapshot_revision = floor.snapshot_revision.max(identity.snapshot_revision);
        }
        let removed = {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let before = pending.len();
            pending.retain(|r| r.identity.is_at_least(identity));
            before - pending.len()
        };
        self.recent
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .retain(|(_, _, id), _| id.is_at_least(identity));
        if removed > 0 {
            self.telemetry
                .invalidated
                .fetch_add(removed as u64, Ordering::Relaxed);
        }
        removed
    }

    /// Legacy invalidation by playback generation only (snapshot axis 0).
    pub fn invalidate_generation_before(&self, generation: u64) -> usize {
        self.invalidate_before(WarmIdentity::new(generation, 0))
    }

    pub fn stats(&self) -> WarmStats {
        self.telemetry.snapshot()
    }

    /// Smoothed preparation latency for the adaptive policy, in ms.
    /// `0.0` until the first preparation completes.
    pub fn prep_latency_ms(&self) -> f64 {
        self.telemetry.prepare_us_ewma.load(Ordering::Relaxed) as f64 / 1000.0
    }

    pub fn note_prepare(
        &self,
        duration: std::time::Duration,
        queue_wait: Option<std::time::Duration>,
        stale_after: bool,
    ) {
        self.telemetry
            .note_prepare(duration, queue_wait, stale_after);
    }

    pub fn note_prepare_attempt(&self) {
        self.telemetry
            .prepare_attempts
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn note_rejected_playback(&self) {
        self.telemetry
            .rejected_playback
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn note_rejected_snapshot(&self) {
        self.telemetry
            .rejected_snapshot
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn note_missing_provider(&self) {
        self.telemetry
            .missing_provider
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn note_pressure_suppressed(&self) {
        self.telemetry
            .pressure_suppressed
            .fetch_add(1, Ordering::Relaxed);
    }

    /// Legacy drain: `(provider, source_ms)` in priority order (all legacy
    /// pushes are render-ahead, so this stays FIFO). Generation metadata is
    /// not carried here; new callers use [`Self::drain_requests_into`].
    pub fn drain_into(&self, out: &mut Vec<(String, f64)>) {
        let mut requests = Vec::new();
        self.drain_requests_into(&mut requests);
        out.extend(
            requests
                .into_iter()
                .map(|r| (r.provider_key, r.source_ms)),
        );
    }

    /// Move every pending request into `out` (clearing the queue), ordered by
    /// priority and FIFO within a priority (stable sort: same-priority
    /// ordering is unchanged from the legacy FIFO).
    pub fn drain_requests_into(&self, out: &mut Vec<WarmRequest>) {
        let mut drained: Vec<WarmRequest> = {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            pending.drain(..).collect()
        };
        drained.sort_by_key(|r| r.priority);
        out.extend(drained);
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
/// Timeline playback direction, as far as warming is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlaybackDirection {
    #[default]
    Forward,
    Reverse,
}

/// Legacy target computation: render-ahead priority, forward direction,
/// generation 0, fixed three-frame lookahead. Kept for callers that have no
/// policy inputs yet; behaviour is byte-identical to the previous version.
pub fn decode_warm_targets(
    frame: &ner_evaluation::types::EvaluatedFrame,
    state: &ProjectState,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
    time_ms: f64,
    fps: f64,
) -> Vec<(String, f64)> {
    decode_warm_targets_with(
        frame,
        state,
        providers,
        time_ms,
        fps,
        PlaybackDirection::Forward,
        WarmDecision::legacy(),
        WarmIdentity::default(),
    )
    .into_iter()
    .map(|request| (request.provider_key, request.source_ms))
    .collect()
}

/// Adaptive target computation.
///
/// Current-position requests use the evaluator's already-resolved
/// `media.local_time_ms` (transition-aware). Ahead-of-playhead requests ask
/// the evaluator's OWN mapping ([`ner_evaluation::clip_eval::source_time::resolve_source_time`])
/// for the source timestamp at `time_ms ± frame_duration·step`, so clip
/// speed, reversed clips, reverse timeline playback, trim and clamping all
/// follow the exact production math instead of an approximation.
pub fn decode_warm_targets_with(
    frame: &ner_evaluation::types::EvaluatedFrame,
    state: &ProjectState,
    providers: &HashMap<String, Arc<dyn ner_decoder::FrameProvider>>,
    time_ms: f64,
    fps: f64,
    direction: PlaybackDirection,
    decision: WarmDecision,
    identity: WarmIdentity,
) -> Vec<WarmRequest> {
    if !decision.admit {
        // Critical pressure: warming is optional and is dropped entirely,
        // including the current-frame and transition-lead requests. Frame
        // evaluation has already completed and does not consume this result.
        return Vec::new();
    }
    let frame_dur = 1000.0 / fps.max(1.0);
    let timeline_sign = match direction {
        PlaybackDirection::Forward => 1.0,
        PlaybackDirection::Reverse => -1.0,
    };
    let mut targets: Vec<WarmRequest> = Vec::new();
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
        // The current position is authoritative from the evaluator.
        targets.push(WarmRequest::identified(
            warm_key,
            media.local_time_ms,
            WarmPriority::CurrentFrame,
            identity,
        ));
        if decision.frames > 0 {
            let snapshot_clip = state.clips.iter().find(|c| c.id == clip.clip_id);
            if let Some(snapshot_clip) = snapshot_clip {
                let keyframes = state.keyframe_tracks.get(&snapshot_clip.id);
                let steps = decision.frames.min(decision.speculative_budget);
                for step in 1..=steps {
                    let t = (time_ms + timeline_sign * frame_dur * f64::from(step)).max(0.0);
                    let resolved = ner_evaluation::clip_eval::source_time::resolve_source_time(
                        snapshot_clip,
                        keyframes,
                        t,
                        false,
                        snapshot_clip.display.from,
                        snapshot_clip.trim.from,
                    );
                    targets.push(WarmRequest::identified(
                        warm_key,
                        resolved.local_ms,
                        WarmPriority::RenderAhead,
                        identity,
                    ));
                }
            }
        }
        // Dead-tail warm: the outgoing side of a transition lives here, and
        // its first-ever discovery is a multi-rung blocking ladder. Doing it
        // here moves that cost off the render loop entirely.
        let duration = providers
            .get(warm_key)
            .map(|provider| provider.duration_ms())
            .unwrap_or(0.0);
        if decision.frames > 0
            && duration > 0.0
            && media.local_time_ms >= duration - frame_dur * f64::from(WARM_TAIL_FRAMES)
        {
            for step in 0..=WARM_TAIL_FRAMES {
                targets.push(WarmRequest::identified(
                    warm_key,
                    media.local_time_ms + frame_dur * f64::from(step),
                    WarmPriority::RenderAhead,
                    identity,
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
        // Under Critical pressure the transition lead is speculative and
        // is dropped; the current position above is not.
        if decision.priority != WarmPriority::CurrentFrame {
            targets.push(WarmRequest::identified(
                key,
                local_ms,
                WarmPriority::Transition,
                identity,
            ));
        }
    }
    targets
}

/// How many transitions are inside the warming lead window right now.
///
/// Uses the SAME `compute_transition_overlap` and lead constant as
/// [`decode_warm_targets_with`], so the policy input and the requests it sizes
/// cannot disagree about what "upcoming" means.
pub fn transitions_due_soon(state: &ProjectState, time_ms: f64, fps: f64) -> usize {
    let frame_dur = 1000.0 / fps.max(1.0);
    let lead = frame_dur * f64::from(WARM_TRANSITION_LEAD_FRAMES);
    state
        .transitions
        .iter()
        .filter(|transition| {
            let Some(incoming_id) = transition.incoming_clip_id.as_deref() else {
                return false;
            };
            let Some(incoming) = state.clips.iter().find(|c| c.id == incoming_id) else {
                return false;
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
            pw.end > pw.start && time_ms >= pw.start - lead && time_ms <= pw.start + frame_dur
        })
        .count()
}

// ─── Adaptive warming policy (3C.1A) ────────────────────────────────────────
//
// Pure, deterministic policy: explicit inputs in, bounded decision out. No
// timers and no global state, so every rule below is unit-testable.

/// Assumed preparation latency before any measurement exists: one frame at
/// 30 fps. PROVISIONAL until 3C.1B measures real prime latency.
pub const DEFAULT_PREP_ESTIMATE_MS: f64 = 1000.0 / 30.0;
/// Lookahead is never shorter than one frame...
pub const MIN_LOOKAHEAD_FRAMES: f64 = 1.0;
/// ...and never longer than this. PROVISIONAL: conservative bound until
/// runtime measurements exist; MAX_WARM_FRAMES bounds actual requests.
pub const MAX_LOOKAHEAD_FRAMES: f64 = 12.0;
/// Maximum ahead-frames requested per clip.
pub const MAX_WARM_FRAMES: u32 = 12;
/// EWMA weight for preparation latency.
pub const POLICY_EWMA_ALPHA: f64 = 0.25;
/// Consecutive worse observations before the decision steps DOWN.
pub const POLICY_DOWN_STREAK: u32 = 2;
/// Consecutive better observations before it steps UP (conservative
/// recovery vs fast pressure response).
pub const POLICY_UP_STREAK: u32 = 8;

/// Everything the policy consumes. Fields are explicit so callers state what
/// they actually know; unavailable signals stay at their documented default.
#[derive(Debug, Clone, Copy)]
pub struct WarmPolicyInputs {
    pub direction: PlaybackDirection,
    /// Signed playback rate; only its magnitude drives the lookahead.
    pub playback_rate: f64,
    pub fps: f64,
    /// Visible clips on the current frame.
    pub active_clips: usize,
    /// Transitions whose window opens soon.
    pub upcoming_transitions: usize,
    /// Measured (or estimated) preparation latency, ms; 0 = unknown.
    pub prep_latency_ms: f64,
    /// 0..1 fraction of requested frames already cached/ready.
    pub cache_readiness: f64,
    pub pressure: ner_protocol::resource_pressure::ResourcePressureTier,
    pub queue_occupancy: usize,
    pub queue_capacity: usize,
}

/// The policy's output. The values are deliberately distinct:
/// `lookahead_ms` is a TIME distance, `frames` a COUNT of ahead frames,
/// `speculative_budget` the part of that count which may be spent on
/// speculation, `priority` the highest class still admitted, and `admit` the
/// overall switch (false at Critical pressure, where even the current-frame
/// warm is dropped).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarmDecision {
    pub lookahead_ms: f64,
    pub frames: u32,
    pub speculative_budget: u32,
    pub priority: WarmPriority,
    pub admit: bool,
}

impl WarmDecision {
    /// The fixed three-frame policy the legacy path used.
    pub fn legacy() -> Self {
        Self {
            lookahead_ms: 0.0,
            frames: WARM_AHEAD_FRAMES,
            speculative_budget: WARM_AHEAD_FRAMES,
            priority: WarmPriority::RenderAhead,
            admit: true,
        }
    }
}

/// Smoothing/hysteresis state for [`WarmPolicyInputs`] observations.
#[derive(Debug, Default)]
pub struct WarmPolicyState {
    smoothed_prep_ms: f64,
    last_frames: u32,
    down_streak: u32,
    up_streak: u32,
    last_pressure: Option<ner_protocol::resource_pressure::ResourcePressureTier>,
}

impl WarmPolicyState {
    pub fn new() -> Self {
        Self::default()
    }

    /// A seek / snapshot replacement is a new continuity domain: drop the
    /// hysteresis history so an old streak cannot promote lookahead into the
    /// new domain. The measured preparation latency is kept (it is a property
    /// of the decoder, not of the timeline position).
    pub fn note_discontinuity(&mut self) {
        self.last_frames = 0;
        self.down_streak = 0;
        self.up_streak = 0;
        self.last_pressure = None;
    }

    /// Feed one observation and get the bounded decision.
    ///
    /// lookahead = clamp(frame, max_frame,
    ///                   smoothed_prep · |rate| · readiness_factor
    ///                   + transition_lead)
    /// frames    = min(ceil(lookahead / frame), capacity_left)
    /// pressure:  Critical ⇒ 0 (no speculative work), Elevated ⇒ halves it.
    /// Hysteresis: down needs POLICY_DOWN_STREAK (instant on a pressure rise),
    /// up needs POLICY_UP_STREAK.
    pub fn observe(&mut self, inputs: &WarmPolicyInputs) -> WarmDecision {
        use ner_protocol::resource_pressure::ResourcePressureTier;

        let frame_ms = 1000.0 / inputs.fps.clamp(1.0, 240.0);
        let rate = if inputs.playback_rate.is_finite() {
            inputs.playback_rate.abs().clamp(0.25, 8.0)
        } else {
            1.0
        };
        let prep = if inputs.prep_latency_ms.is_finite() && inputs.prep_latency_ms > 0.0 {
            inputs.prep_latency_ms
        } else {
            DEFAULT_PREP_ESTIMATE_MS
        };
        self.smoothed_prep_ms = if self.smoothed_prep_ms <= 0.0 {
            prep
        } else {
            POLICY_EWMA_ALPHA * prep + (1.0 - POLICY_EWMA_ALPHA) * self.smoothed_prep_ms
        };
        let readiness = inputs.cache_readiness.clamp(0.0, 1.0);
        // A mostly-warm cache needs less lead time.
        let readiness_factor = 1.0 - 0.5 * readiness;
        let transition_ms = if inputs.upcoming_transitions > 0 {
            frame_ms * f64::from(WARM_TRANSITION_LEAD_FRAMES)
        } else {
            0.0
        };
        let raw_ms =
            (self.smoothed_prep_ms * rate * readiness_factor + transition_ms).max(frame_ms);
        let lookahead_ms = raw_ms.clamp(
            frame_ms * MIN_LOOKAHEAD_FRAMES,
            frame_ms * MAX_LOOKAHEAD_FRAMES,
        );

        let wanted = if inputs.active_clips == 0 {
            0
        } else {
            ((lookahead_ms / frame_ms).ceil() as u32)
                .clamp(1, MAX_WARM_FRAMES)
                .min(inputs.queue_capacity.saturating_sub(inputs.queue_occupancy) as u32 + 1)
        };
        let pressure_target = match inputs.pressure {
            ResourcePressureTier::Normal => wanted,
            ResourcePressureTier::Elevated => wanted / 2,
            ResourcePressureTier::Critical => 0,
        };

        let first_observation = self.last_pressure.is_none();
        let pressure_rose = matches!(
            (self.last_pressure, inputs.pressure),
            (Some(previous), current) if current > previous
        );
        self.last_pressure = Some(inputs.pressure);
        let decided = if first_observation {
            // A fresh policy (startup or a new continuity domain) adopts the
            // current target immediately; requiring eight upgrades before any
            // lookahead would leave the first frames of every play cold.
            pressure_target
        } else if pressure_rose || pressure_target < self.last_frames {
            self.down_streak = self.down_streak.saturating_add(1);
            self.up_streak = 0;
            if pressure_rose || self.down_streak >= POLICY_DOWN_STREAK {
                pressure_target
            } else {
                self.last_frames
            }
        } else if pressure_target > self.last_frames {
            self.up_streak = self.up_streak.saturating_add(1);
            self.down_streak = 0;
            if self.up_streak >= POLICY_UP_STREAK {
                pressure_target
            } else {
                self.last_frames
            }
        } else {
            self.down_streak = 0;
            self.up_streak = 0;
            pressure_target
        };
        self.last_frames = decided;

        let priority = match inputs.pressure {
            ResourcePressureTier::Critical => WarmPriority::CurrentFrame,
            ResourcePressureTier::Elevated => WarmPriority::Transition,
            ResourcePressureTier::Normal => WarmPriority::RenderAhead,
        };
        let _ = inputs.direction; // direction changes WHICH timestamps, not how many
        WarmDecision {
            lookahead_ms,
            frames: decided,
            speculative_budget: decided,
            priority,
            admit: inputs.pressure != ResourcePressureTier::Critical,
        }
    }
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

#[cfg(test)]
mod adaptive_tests {
    use super::*;
    use ner_protocol::resource_pressure::ResourcePressureTier;
    use ner_protocol::snapshot::{Background, GlobalGrading, TimeRange, Transform};
    use ner_snapshot::{ClipType, Transition, TransitionPlacement};

    fn clip(id: &str, from: f64, to: f64, reverse: bool, rate: f64) -> ner_snapshot::Clip {
        let mut details = HashMap::new();
        if reverse {
            details.insert("reverse".to_string(), serde_json::json!(true));
        }
        details.insert("playbackRate".to_string(), serde_json::json!(rate));
        ner_snapshot::Clip {
            id: id.to_string(),
            name: id.to_string(),
            clip_type: ClipType::Video,
            track_id: "track-1".to_string(),
            display: TimeRange { from, to },
            trim: TimeRange { from: 0.0, to: to - from },
            transform: Transform::default(),
            details,
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        }
    }

    fn project(clips: Vec<ner_snapshot::Clip>, transitions: Vec<Transition>) -> ProjectState {
        ProjectState {
            width: 1920,
            height: 1080,
            fps: 30.0,
            duration_ms: 10_000.0,
            total_frames: 300,
            background: Background {
                bg_type: "color".into(),
                value: "#000000".into(),
            },
            tracks: vec![ner_snapshot::Track {
                id: "track-1".to_string(),
                track_type: "video".to_string(),
                order: 0,
                muted: false,
                hidden: false,
                clip_ids: vec![],
                solo: false,
                effects: vec![],
            }],
            clips,
            transitions,
            keyframe_tracks: HashMap::new(),
            fonts: vec![],
            global_grading: GlobalGrading {
                enabled: false,
                params: HashMap::new(),
            },
        }
    }

    fn evaluated(clip_id: &str, local_ms: f64) -> ner_evaluation::types::EvaluatedFrame {
        use ner_evaluation::types::*;
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: clip_id.to_string(),
                clip_type: ClipType::Video,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    width: 1920.0,
                    height: 1080.0,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                media: Some(MediaRef {
                    src: "test://warm.mp4".to_string(),
                    provider_key: "test://warm.mp4".to_string(),
                    local_time_ms: local_ms,
                    width: 1920.0,
                    height: 1080.0,
                    frame_blend: 0.0,
                    time_interpolation: Default::default(),
                    speed_changed: false,
                    source_reversed: false,
                    trim_from_ms: 0.0,
                    trim_to_ms: 0.0,
                }),
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                shape: None,
                merged_clip_data: None,
                track_type: "video".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    struct StubProvider {
        duration_ms: f64,
    }

    impl ner_decoder::FrameProvider for StubProvider {
        fn dimensions(&self) -> (u32, u32) {
            (1920, 1080)
        }

        fn duration_ms(&self) -> f64 {
            self.duration_ms
        }

        fn get_frame(&self, _time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
            anyhow::bail!("warming never decodes")
        }
    }

    fn providers() -> HashMap<String, Arc<dyn ner_decoder::FrameProvider>> {
        let mut map: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        map.insert(
            "test://warm.mp4".to_string(),
            Arc::new(StubProvider {
                duration_ms: 10_000.0,
            }),
        );
        map
    }

    fn decision(frames: u32) -> WarmDecision {
        WarmDecision {
            lookahead_ms: 0.0,
            frames,
            speculative_budget: frames,
            priority: WarmPriority::RenderAhead,
            admit: true,
        }
    }

    fn ahead_targets(requests: &[WarmRequest]) -> Vec<f64> {
        requests
            .iter()
            .filter(|r| r.priority == WarmPriority::RenderAhead)
            .map(|r| r.source_ms)
            .collect()
    }

    /// All four combinations derive their direction from the evaluator's own
    /// mapping: timeline sign × clip reverse flag.
    #[test]
    fn direction_combinations_follow_the_evaluator_mapping() {
        for (direction, reverse_clip) in [
            (PlaybackDirection::Forward, false),
            (PlaybackDirection::Reverse, false),
            (PlaybackDirection::Forward, true),
            (PlaybackDirection::Reverse, true),
        ] {
            let state = project(vec![clip("v1", 0.0, 1000.0, reverse_clip, 1.0)], vec![]);
            let frame = evaluated("v1", 500.0);
            let identity = WarmIdentity::new(5, 9);
            let requests = decode_warm_targets_with(
                &frame,
                &state,
                &providers(),
                500.0,
                30.0,
                direction,
                decision(3),
                identity,
            );
            assert!(
                requests.iter().all(|request| request.identity == identity),
                "every produced request carries both identities"
            );
            let ahead = ahead_targets(&requests);
            assert_eq!(ahead.len(), 3);
            let expected_sign =
                if (direction == PlaybackDirection::Forward) ^ reverse_clip { 1.0 } else { -1.0 };
            for pair in ahead.windows(2) {
                let delta = pair[1] - pair[0];
                assert!(
                    delta * expected_sign > 0.0,
                    "direction={direction:?} reverse_clip={reverse_clip}: {ahead:?}"
                );
            }
        }
    }

    #[test]
    fn production_warm_targets_carry_both_identities() {
        let identity = WarmIdentity::new(5, 9);
        let requests = decode_warm_targets_with(
            &evaluated("v1", 500.0),
            &project(vec![clip("v1", 0.0, 1000.0, false, 1.0)], vec![]),
            &providers(),
            500.0,
            30.0,
            PlaybackDirection::Forward,
            decision(2),
            identity,
        );
        assert!(!requests.is_empty());
        assert!(requests.iter().all(|request| request.identity == identity));
        assert!(requests
            .iter()
            .any(|request| request.priority == WarmPriority::CurrentFrame));
    }

    #[test]
    fn speed_scales_the_step() {
        let mut previous = 0.0;
        for rate in [0.5, 1.0, 2.0, 4.0] {
            let state = project(vec![clip("v1", 0.0, 1000.0, false, rate)], vec![]);
            let requests = decode_warm_targets_with(
                &evaluated("v1", 100.0),
                &state,
                &providers(),
                100.0,
                30.0,
                PlaybackDirection::Forward,
                decision(1),
                WarmIdentity::new(1, 0),
            );
            // The current position is the evaluator's resolved value for
            // this rate (the fixture must be self-consistent).
            let step = ahead_targets(&requests)[0] - 100.0 * rate;
            assert!(step > previous, "rate {rate}: step {step} > {previous}");
            previous = step;
            assert!(
                (step - rate * 1000.0 / 30.0).abs() < 1e-6,
                "rate {rate} step {step}"
            );
        }
    }

    #[test]
    fn non_integer_frame_rate_uses_the_exact_frame_duration() {
        let fps = 24000.0 / 1001.0;
        let state = project(vec![clip("v1", 0.0, 1000.0, false, 1.0)], vec![]);
        let requests = decode_warm_targets_with(
            &evaluated("v1", 100.0),
            &state,
            &providers(),
            100.0,
            fps,
            PlaybackDirection::Forward,
            decision(2),
            WarmIdentity::new(1, 0),
        );
        let ahead = ahead_targets(&requests);
        let frame_dur = 1000.0 / fps;
        assert!((ahead[0] - (100.0 + frame_dur)).abs() < 1e-6);
        assert!((ahead[1] - (100.0 + 2.0 * frame_dur)).abs() < 1e-6);
    }

    #[test]
    fn trim_boundary_clamps_the_mapping() {
        let state = project(vec![clip("v1", 0.0, 1000.0, false, 1.0)], vec![]);
        let requests = decode_warm_targets_with(
            &evaluated("v1", 990.0),
            &state,
            &providers(),
            990.0,
            30.0,
            PlaybackDirection::Forward,
            decision(4),
            WarmIdentity::new(1, 0),
        );
        for target in ahead_targets(&requests) {
            assert!(target <= 1000.0, "clamped to trim end, got {target}");
        }
    }

    #[test]
    fn lookahead_is_clamped_between_bounds() {
        let mut state = WarmPolicyState::new();
        let base = WarmPolicyInputs {
            direction: PlaybackDirection::Forward,
            playback_rate: 1.0,
            fps: 30.0,
            active_clips: 1,
            upcoming_transitions: 0,
            prep_latency_ms: 1.0,
            cache_readiness: 0.0,
            pressure: ResourcePressureTier::Normal,
            queue_occupancy: 0,
            queue_capacity: WARM_QUEUE_LIMIT,
        };
        let low = state.observe(&base);
        let frame_ms = 1000.0 / 30.0;
        assert!(low.lookahead_ms >= frame_ms * MIN_LOOKAHEAD_FRAMES - 1e-9);
        let mut state = WarmPolicyState::new();
        let high = state.observe(&WarmPolicyInputs {
            prep_latency_ms: 100_000.0,
            playback_rate: 8.0,
            ..base
        });
        assert!(high.lookahead_ms <= frame_ms * MAX_LOOKAHEAD_FRAMES + 1e-9);
        assert!(high.frames <= MAX_WARM_FRAMES);
    }

    #[test]
    fn first_observation_and_new_continuity_domain_adopt_the_target() {
        let inputs = WarmPolicyInputs {
            direction: PlaybackDirection::Forward,
            playback_rate: 1.0,
            fps: 30.0,
            active_clips: 1,
            upcoming_transitions: 0,
            prep_latency_ms: 200.0,
            cache_readiness: 0.0,
            pressure: ResourcePressureTier::Normal,
            queue_occupancy: 0,
            queue_capacity: WARM_QUEUE_LIMIT,
        };
        let mut state = WarmPolicyState::new();
        let first = state.observe(&inputs);
        assert!(first.frames > 0, "startup must not require an upgrade streak");
        state.note_discontinuity();
        let after_seek = state.observe(&inputs);
        assert!(
            after_seek.frames > 0,
            "a new continuity domain adopts its target without inheriting an old streak"
        );
    }

    #[test]
    fn pressure_response_is_fast_and_recovery_needs_hysteresis() {
        let mut state = WarmPolicyState::new();
        let normal = WarmPolicyInputs {
            direction: PlaybackDirection::Forward,
            playback_rate: 1.0,
            fps: 30.0,
            active_clips: 2,
            upcoming_transitions: 0,
            prep_latency_ms: 200.0,
            cache_readiness: 0.0,
            pressure: ResourcePressureTier::Normal,
            queue_occupancy: 0,
            queue_capacity: WARM_QUEUE_LIMIT,
        };
        // Warm up to a non-zero decision.
        for _ in 0..POLICY_UP_STREAK + 1 {
            state.observe(&normal);
        }
        assert!(state.observe(&normal).frames > 0);
        // A pressure RISE takes effect immediately (no streak).
        let critical = state.observe(&WarmPolicyInputs {
            pressure: ResourcePressureTier::Critical,
            ..normal
        });
        assert_eq!(critical.frames, 0);
        assert_eq!(critical.priority, WarmPriority::CurrentFrame);
        // Recovery is conservative: one observation short of the streak
        // must NOT restore the lookahead.
        for _ in 0..POLICY_UP_STREAK - 1 {
            assert_eq!(state.observe(&normal).frames, 0);
        }
        assert!(state.observe(&normal).frames > 0, "streak satisfied");
    }

    #[test]
    fn pressure_round_trip_recovers_without_oscillation() {
        let base = WarmPolicyInputs {
            direction: PlaybackDirection::Forward,
            playback_rate: 1.0,
            fps: 30.0,
            active_clips: 2,
            upcoming_transitions: 1,
            prep_latency_ms: 150.0,
            cache_readiness: 0.0,
            pressure: ResourcePressureTier::Normal,
            queue_occupancy: 0,
            queue_capacity: WARM_QUEUE_LIMIT,
        };
        let mut state = WarmPolicyState::new();
        let mut normal_frames = 0;
        for _ in 0..POLICY_UP_STREAK + 2 {
            normal_frames = state.observe(&base).frames;
        }
        let elevated = state.observe(&WarmPolicyInputs {
            pressure: ResourcePressureTier::Elevated,
            ..base
        });
        assert!(elevated.frames <= normal_frames);
        let critical = state.observe(&WarmPolicyInputs {
            pressure: ResourcePressureTier::Critical,
            ..base
        });
        assert_eq!(critical.frames, 0);
        assert!(!critical.admit);
        for _ in 0..POLICY_UP_STREAK {
            state.observe(&base);
        }
        assert!(state.observe(&base).frames > 0, "hysteresis recovers");
        let mut tail = Vec::new();
        for _ in 0..10 {
            tail.push(state.observe(&base).frames);
        }
        assert!(
            tail.windows(2).all(|pair| pair[0] == pair[1]),
            "settled policy must not oscillate: {tail:?}"
        );
    }

    #[test]
    fn queue_occupancy_limits_the_decision() {
        let mut state = WarmPolicyState::new();
        let inputs = WarmPolicyInputs {
            direction: PlaybackDirection::Forward,
            playback_rate: 1.0,
            fps: 30.0,
            active_clips: 1,
            upcoming_transitions: 0,
            prep_latency_ms: 200.0,
            cache_readiness: 0.0,
            pressure: ResourcePressureTier::Normal,
            queue_occupancy: WARM_QUEUE_LIMIT,
            queue_capacity: WARM_QUEUE_LIMIT,
        };
        assert!(state.observe(&inputs).frames <= 1);
    }

    #[test]
    fn drain_is_priority_ordered_and_fifo_within_a_priority() {
        let queue = WarmRequestQueue::new();
        assert!(queue.push_request(WarmRequest::new("a", 1.0, WarmPriority::RenderAhead, 1)));
        assert!(queue.push_request(WarmRequest::new("b", 2.0, WarmPriority::RenderAhead, 1)));
        assert!(queue.push_request(WarmRequest::new("c", 3.0, WarmPriority::CurrentFrame, 1)));
        assert!(queue.push_request(WarmRequest::new("d", 4.0, WarmPriority::Transition, 1)));
        let mut out = Vec::new();
        queue.drain_requests_into(&mut out);
        let order: Vec<(&str, f64)> = out.iter().map(|r| (r.provider_key.as_str(), r.source_ms)).collect();
        assert_eq!(order, vec![("c", 3.0), ("d", 4.0), ("a", 1.0), ("b", 2.0)]);
    }

    #[test]
    fn dedupe_is_scoped_to_one_generation() {
        let queue = WarmRequestQueue::new();
        assert!(queue.push_request(WarmRequest::new("a", 100.0, WarmPriority::RenderAhead, 1)));
        assert!(!queue.push_request(WarmRequest::new("a", 100.0, WarmPriority::RenderAhead, 1)));
        // Same source position, NEW generation: real new work, never merged.
        assert!(queue.push_request(WarmRequest::new("a", 100.0, WarmPriority::RenderAhead, 2)));
        assert_eq!(queue.pending_len(), 2);
    }

    #[test]
    fn generation_invalidation_drops_old_requests() {
        let queue = WarmRequestQueue::new();
        assert!(queue.push_request(WarmRequest::new("a", 100.0, WarmPriority::RenderAhead, 1)));
        assert!(queue.push_request(WarmRequest::new("b", 200.0, WarmPriority::CurrentFrame, 2)));
        assert_eq!(queue.invalidate_generation_before(2), 1);
        let mut out = Vec::new();
        queue.drain_requests_into(&mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].provider_key, "b");
        assert_eq!(out[0].identity.playback_generation, 2);
    }

    #[test]
    fn queue_full_evicts_the_oldest_lowest_priority_and_rejects_less_important() {
        let queue = WarmRequestQueue::new();
        for i in 0..WARM_QUEUE_LIMIT {
            assert!(queue.push_request(WarmRequest::new(
                format!("p{i}"),
                i as f64 * 1000.0,
                WarmPriority::RenderAhead,
                1
            )));
        }
        assert_eq!(queue.pending_len(), WARM_QUEUE_LIMIT);
        // Same priority: bounded freshness evicts the OLDEST entry rather than
        // dropping the new one, so a full queue cannot pin pre-transition work.
        assert!(queue.push_request(WarmRequest::new("late", 1.0, WarmPriority::RenderAhead, 1)));
        assert_eq!(queue.pending_len(), WARM_QUEUE_LIMIT);
        // Higher priority: evicts the oldest low-priority entry.
        assert!(queue.push_request(WarmRequest::new(
            "urgent",
            2.0,
            WarmPriority::CurrentFrame,
            1
        )));
        let mut out = Vec::new();
        queue.drain_requests_into(&mut out);
        assert_eq!(out.len(), WARM_QUEUE_LIMIT);
        assert_eq!(out[0].provider_key, "urgent");
        assert!(
            !out.iter().any(|r| r.provider_key == "p0" || r.provider_key == "p1"),
            "oldest low-priority entries evicted"
        );

        // Lower priority than everything present is never admitted.
        let occupied = WarmRequestQueue::new();
        for i in 0..WARM_QUEUE_LIMIT {
            assert!(occupied.push_request(WarmRequest::new(
                format!("c{i}"),
                i as f64,
                WarmPriority::CurrentFrame,
                1
            )));
        }
        assert!(!occupied.push_request(WarmRequest::new(
            "unimportant",
            1.0,
            WarmPriority::RenderAhead,
            1
        )));
    }

    #[test]
    fn critical_pressure_emits_no_warming_requests() {
        let outgoing = clip("out", 0.0, 1000.0, false, 1.0);
        let mut incoming = clip("in", 1000.0, 2000.0, false, 1.0);
        incoming
            .details
            .insert("src".to_string(), serde_json::json!("test://warm.mp4"));
        let transition = Transition {
            id: "t1".to_string(),
            kind: "ocx-cross-dissolve".to_string(),
            outgoing_clip_id: "out".to_string(),
            incoming_clip_id: Some("in".to_string()),
            duration_ms: 600.0,
            easing: "linear".to_string(),
            params: HashMap::new(),
            resolved_controls: HashMap::new(),
            alignment: "center".to_string(),
            placement: TransitionPlacement::Between,
            reverse: false,
        };
        let state = project(vec![outgoing, incoming], vec![transition]);
        let frame = evaluated("out", 650.0);
        let critical = WarmDecision {
            lookahead_ms: 0.0,
            frames: 0,
            speculative_budget: 0,
            priority: WarmPriority::CurrentFrame,
            admit: false,
        };
        let requests = decode_warm_targets_with(
            &frame,
            &state,
            &providers(),
            650.0,
            30.0,
            PlaybackDirection::Forward,
            critical,
            WarmIdentity::new(1, 0),
        );
        assert!(
            requests.is_empty(),
            "Critical pressure admits no warming, including the current position"
        );

        let mut with_incoming = providers();
        with_incoming.insert(
            ner_evaluation::types::provider_key_for("test://warm.mp4", "in"),
            Arc::new(StubProvider {
                duration_ms: 10_000.0,
            }),
        );
        let normal = decode_warm_targets_with(
            &frame,
            &state,
            &with_incoming,
            650.0,
            30.0,
            PlaybackDirection::Forward,
            decision(3),
            WarmIdentity::new(1, 0),
        );
        assert!(
            normal
                .iter()
                .any(|r| r.priority == WarmPriority::Transition),
            "transition lead is warmed when pressure allows"
        );
    }

    #[test]
    fn legacy_targets_are_unchanged() {
        let state = project(vec![clip("v1", 0.0, 1000.0, false, 1.0)], vec![]);
        let frame = evaluated("v1", 500.0);
        let legacy = decode_warm_targets(&frame, &state, &providers(), 500.0, 30.0);
        // current + three ahead, all forward, exactly as before.
        assert_eq!(legacy.len(), 1 + WARM_AHEAD_FRAMES as usize);
        assert_eq!(legacy[0], ("test://warm.mp4".to_string(), 500.0));
        for pair in legacy.windows(2) {
            assert!((pair[1].1 - pair[0].1 - 1000.0 / 30.0).abs() < 1e-6);
        }
    }

    #[test]
    fn seek_generation_invalidates_queued_requests_without_a_project_edit() {
        let queue = WarmRequestQueue::new();
        let old = WarmIdentity::new(1, 7);
        let after_seek = WarmIdentity::new(2, 7);
        assert!(queue.push_request(WarmRequest::identified(
            "a",
            100.0,
            WarmPriority::RenderAhead,
            old
        )));
        assert_eq!(queue.invalidate_before(after_seek), 1);
        assert_eq!(queue.pending_len(), 0);
        assert!(queue.push_request(WarmRequest::identified(
            "a",
            100.0,
            WarmPriority::CurrentFrame,
            after_seek
        )));
    }

    #[test]
    fn snapshot_revision_invalidates_queued_requests() {
        let queue = WarmRequestQueue::new();
        let old = WarmIdentity::new(3, 11);
        assert!(queue.push_request(WarmRequest::identified(
            "a",
            100.0,
            WarmPriority::RenderAhead,
            old
        )));
        assert_eq!(queue.invalidate_before(WarmIdentity::new(3, 12)), 1);
        assert_eq!(queue.pending_len(), 0);
    }

    #[test]
    fn rapid_consecutive_seeks_cannot_revive_stale_requests() {
        let queue = WarmRequestQueue::new();
        assert!(queue.push_request(WarmRequest::identified(
            "a",
            100.0,
            WarmPriority::RenderAhead,
            WarmIdentity::new(1, 7)
        )));
        queue.invalidate_before(WarmIdentity::new(2, 7));
        queue.invalidate_before(WarmIdentity::new(3, 7));
        assert!(
            !queue.push_request(WarmRequest::identified(
                "a",
                100.0,
                WarmPriority::RenderAhead,
                WarmIdentity::new(1, 7)
            )),
            "pre-seek work cannot be re-admitted"
        );
        assert!(
            !queue.push_request(WarmRequest::identified(
                "a",
                100.0,
                WarmPriority::RenderAhead,
                WarmIdentity::new(2, 7)
            )),
            "intermediate seek generation cannot be re-admitted"
        );
        assert!(queue.push_request(WarmRequest::identified(
            "a",
            100.0,
            WarmPriority::RenderAhead,
            WarmIdentity::new(3, 7)
        )));
    }

    #[test]
    fn pressure_admission_matches_the_policy_tiers() {
        use ner_protocol::resource_pressure::ResourcePressureTier;
        for priority in [
            WarmPriority::CurrentFrame,
            WarmPriority::Transition,
            WarmPriority::RenderAhead,
        ] {
            assert!(warm_priority_admitted(
                priority,
                ResourcePressureTier::Normal
            ));
        }
        assert!(warm_priority_admitted(
            WarmPriority::CurrentFrame,
            ResourcePressureTier::Elevated
        ));
        assert!(warm_priority_admitted(
            WarmPriority::Transition,
            ResourcePressureTier::Elevated
        ));
        assert!(!warm_priority_admitted(
            WarmPriority::RenderAhead,
            ResourcePressureTier::Elevated
        ));
        for priority in [
            WarmPriority::CurrentFrame,
            WarmPriority::Transition,
            WarmPriority::RenderAhead,
        ] {
            assert!(
                !warm_priority_admitted(priority, ResourcePressureTier::Critical),
                "Critical must admit nothing, got {priority:?}"
            );
        }
    }

    #[test]
    fn critical_policy_disables_even_current_frame_warming() {
        use ner_protocol::resource_pressure::ResourcePressureTier;
        let mut policy = WarmPolicyState::new();
        let decision = policy.observe(&WarmPolicyInputs {
            direction: PlaybackDirection::Forward,
            playback_rate: 1.0,
            fps: 30.0,
            active_clips: 1,
            upcoming_transitions: 1,
            prep_latency_ms: 200.0,
            cache_readiness: 0.0,
            pressure: ResourcePressureTier::Critical,
            queue_occupancy: 0,
            queue_capacity: WARM_QUEUE_LIMIT,
        });
        assert!(!decision.admit);
        assert_eq!(decision.frames, 0);
        assert_eq!(decision.speculative_budget, 0);
    }

    #[test]
    fn dedup_metadata_stays_hard_bounded_under_a_unique_burst() {
        let queue = WarmRequestQueue::new();
        for i in 0..(WARM_QUEUE_LIMIT as u64 * 4 + 32) {
            assert!(queue.push_request(WarmRequest::identified(
                format!("provider-{i}"),
                i as f64 * 1000.0,
                WarmPriority::RenderAhead,
                WarmIdentity::new(1, 1),
            )));
        }
        let recent_len = queue
            .recent
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len();
        assert!(
            recent_len <= WARM_QUEUE_LIMIT * 4,
            "dedup metadata must be hard-bounded, got {recent_len}"
        );
    }

    #[test]
    fn prepare_telemetry_is_bounded_and_smoothed() {
        let queue = WarmRequestQueue::new();
        assert_eq!(queue.prep_latency_ms(), 0.0);
        queue.note_prepare(
            std::time::Duration::from_millis(20),
            Some(std::time::Duration::from_millis(5)),
            false,
        );
        queue.note_prepare(
            std::time::Duration::from_millis(40),
            Some(std::time::Duration::from_millis(15)),
            true,
        );
        let stats = queue.stats();
        assert_eq!(stats.prepare_returned, 2);
        assert_eq!(stats.prepare_stale_after, 1);
        assert_eq!(stats.prepare_us_max, 40_000);
        // (20_000 * 3 + 40_000) / 4
        assert_eq!(stats.prepare_us_ewma, 25_000);
        assert_eq!(stats.queue_wait_us_max, 15_000);
        assert_eq!(stats.queue_wait_us_ewma, 7_500);
        assert!((queue.prep_latency_ms() - 25.0).abs() < 1e-9);
        queue.note_rejected_playback();
        queue.note_rejected_snapshot();
        queue.note_missing_provider();
        queue.note_pressure_suppressed();
        let stats = queue.stats();
        assert_eq!(stats.rejected_playback, 1);
        assert_eq!(stats.rejected_snapshot, 1);
        assert_eq!(stats.missing_provider, 1);
        assert_eq!(stats.pressure_suppressed, 1);
    }
}
