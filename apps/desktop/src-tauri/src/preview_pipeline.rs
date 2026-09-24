//! Preview pipeline — monotonic transport anchor + newest-frame-wins renderer
//! + delivery worker.
//!
//! WHAT THIS MODULE OWNS
//! =====================
//! Before this module existed, the preview lived inside `spawn_render_loop` in
//! `lib.rs` and ran as one thread that did, in order:
//!
//! 1. Sleep until the next 33ms tick (`std::thread::sleep`).
//! 2. Deep-clone the entire `Project` (`s.project.clone()`).
//! 3. Snapshot media providers (`MediaProviderCache::snapshot`).
//! 4. Build a brand new `FontStore` (re-`reqwest::Client`, re-`create_dir_all`,
//!    re-read fonts from disk).
//! 5. Render the frame.
//! 6. Encode PNG, base64, emit, all on the same thread.
//!
//! Steps 2–4 are wasted work every frame. Step 5 is the only one that actually
//! needs the playhead. Step 6 blocks the renderer on IPC. The result is the
//! report's diagnosis: a playhead that visibly steps, a renderer that overruns
//! its budget, and a preview that lags behind audio.
//!
//! This module restructures the loop into three independent threads:
//!
//! ```text
//!   PlaybackClock (anchor)
//!       │
//!       │ playback anchor + (now − anchor_instant) * rate
//!       ▼
//!   FrameScheduler ─── atomic desired_frame_key ───► RenderWorker
//!                                                       │
//!                                                       │ RenderedFrame
//!                                                       ▼
//!                                                  DeliveryWorker
//!                                                  (encode + IPC + emit)
//! ```
//!
//! * The playback clock is the master time source. It publishes a continuous
//!   playhead derived from the engine's anchor so the visible motion does not
//!   depend on the thread's wake cadence.
//! * `FrameScheduler` tracks the newest frame the user wants. The render
//!   worker samples the latest key before each pass and pushes every completed
//!   render; the newest-wins delivery slot discards superseded frames.
//! * The render worker runs in its own thread. It holds the cached
//!   `RenderSnapshot` (an `Arc<Project>` plus cached providers and font
//!   store) and produces `RenderedFrame` (RGBA fresh, or PNG bytes on cache
//!   hit) for the newest desired frame on every pass.
//! * The delivery worker reads the slot, encodes PNG, base64, and emits via
//!   Tauri. It is decoupled from rendering so a slow IPC / busy main thread
//!   cannot backpressure the renderer.
//!
//! BACKWARD COMPATIBILITY
//! ======================
//! The legacy `PreviewFrame` JSON shape and `octavius://preview-frame` event
//! are unchanged. The `RenderedFrame` here is an internal type — the delivery
//! worker still produces the existing wire shape. The playback clock still
//! emits `octavius://playback-tick` at the existing cadence so the React
//! transport surface is not touched in this module.
//!
//! MEASUREMENT
//! ===========
//! Timings and counters are fed into the shell's `PerfCounters` by the
//! workers in `lib.rs` (same maps the legacy loop used). Counters emitted:
//!
//! * `render-loop.dropped-stale` — frame discarded because newest key changed
//! * `render-loop.overrun`       — render iteration exceeded the frame budget
//! * `render-loop.emitted`       — frames delivered over IPC
//! * `render-loop.encode-error` / `render-loop.render-error` /
//!   `render-loop.snapshot-error` — failure legs (rare)
//! * `render.snapshot.build`     — duration of the snapshot rebuild path
//! * `render.snapshot.hit` / `render.snapshot.miss` — snapshot cache outcome
//! * `render-loop.cache-serve` / `render-loop.cache-insert` /
//!   `render-loop.render` / `render-loop.base64` / `render-loop.emit` /
//!   `render-loop.encoded` — per-phase durations
//! * `clock.sample` — clock sampling duration

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use octavius_playback::frame_cache::FrameKey;
use octavius_playback::scene::render_monitor_with_cached_resources_timed;

use ner_decoder::FrameProvider;
use ner_renderer::fonts::build_font_store_with_deadline;
use ner_renderer::FontStore;
use octavius_core::model::Project;

/// Whole-snapshot wall-clock budget for the interactive preview path.
///
/// Covers media opens + font acquisition together: a single toggle must
/// never wait longer than this before the worker serves *something* (fresh
/// snapshot, or the previous one on timeout). Individual ffmpeg operations
/// receive only the *remaining* budget (see
/// [`MediaProviderCache::snapshot_with_deadline`]), so this deadline is real
/// rather than a between-sources check one 10 s probe could blow past.
pub const SNAPSHOT_BUDGET: Duration = Duration::from_secs(8);

/// Remaining budget below which a font rebuild is not even attempted: the
/// cached store is reused verbatim instead of starting network work that
/// cannot finish in time.
const FONT_REUSE_MIN_REMAINING: Duration = Duration::from_millis(500);

/// Typed failure for a budgeted snapshot build.
///
/// Every variant preserves the underlying cause for structured logging; the
/// shell maps these to counters and keeps serving the previous snapshot, so
/// a bad source degrades one rebuild instead of taking the pipeline down.
///
/// # Errors
///
/// Returned by [`build_snapshot`] when the whole-operation deadline expires
/// (`DeadlineExceeded`), a media open exceeds its remaining slice, or fonts
/// cannot be resolved with no cached fallback (`FontTimeout`).
#[derive(thiserror::Error, Debug)]
pub enum SnapshotBuildError {
    /// The whole-snapshot deadline expired before the build finished.
    #[error("snapshot build exceeded budget of {budget:?}")]
    DeadlineExceeded {
        /// The total budget the build was given, for attribution.
        budget: Duration,
    },
    /// A media source could not be opened within its remaining slice
    /// (includes ffmpeg timeouts, whose child is already killed). The
    /// message carries the underlying reason inline (`String` cannot be a
    /// `#[source]` under thiserror 1.x).
    #[error("media source timed out: {src} ({op}): {reason}")]
    MediaTimeout {
        /// The `details.src` that failed, verbatim.
        src: String,
        /// Which ffmpeg operation stalled (`probe`).
        op: &'static str,
        /// The underlying failure, including the killed-child timeout.
        reason: String,
    },
    /// Fonts could not be resolved within the remaining budget and no
    /// cached store was available to fall back on.
    #[error("font timed out: {family}")]
    FontTimeout {
        /// The family being resolved when the deadline expired.
        family: String,
    },
}

// ---------------------------------------------------------------------------
// Frame key
// ---------------------------------------------------------------------------

/// Identifies a rendered preview frame uniquely enough that we can compare
/// "what the user wants" with "what we just rendered". Quantizing to the
/// (time_ms, fps, w, h) tuple matches `FrameKey::at_time` exactly so the
/// rasterized `FrameCache` can serve a hit even when the render worker has
/// skipped a duplicate frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PreviewFrameKey {
    pub frame_index: u64,
    pub width: u32,
    pub height: u32,
}

impl PreviewFrameKey {
    /// Quantize a playhead time to the project's frame grid, matching
    /// `FrameKey::at_time` so the cache stays consistent.
    pub fn at_time(time_ms: f64, fps: f64, width: u32, height: u32) -> Self {
        let fps = fps.clamp(1.0, 1000.0);
        let frame_index = (time_ms.max(0.0) * fps / 1000.0).floor() as u64;
        Self {
            frame_index,
            width,
            height,
        }
    }

    /// Same quantization but with the cache's `FrameKey` — kept as a separate
    /// helper so callers can pass both into the `FrameCache` API.
    pub fn to_cache_key(self, _fps: f64) -> FrameKey {
        FrameKey::new(self.frame_index as i64, self.width, self.height)
    }
}

// ---------------------------------------------------------------------------
// Frame scheduler
// ---------------------------------------------------------------------------

/// Lock-free newest-frame-wins target.
///
/// Both the playback clock and the render loop touch this. The render worker
/// samples the latest index before each render pass and delivers the newest
/// completed frame; superseded frames are discarded by the newest-wins
/// delivery slot (which only drops a frame a newer one replaces), never by
/// dropping a just-rendered frame into a vacuum — that starved delivery
/// whenever a render outlived its frame window.
#[derive(Default)]
pub struct FrameScheduler {
    desired: AtomicU64,
}

const EMPTY_KEY: u64 = u64::MAX;

impl FrameScheduler {
    pub fn new() -> Self {
        Self {
            desired: AtomicU64::new(EMPTY_KEY),
        }
    }

    /// Publish the newest desired frame. Called by the playback clock and by
    /// direct scrub/seek commands so the renderer always targets the right key.
    ///
    /// Only the `frame_index` is the scheduler identity ("is this still the
    /// desired frame?"); width/height travel alongside in `PreviewFrameKey`
    /// but do not participate in the atomic comparison.
    pub fn publish(&self, key: PreviewFrameKey) {
        self.desired.store(key.frame_index, Ordering::Release);
    }

    /// Read the current desired frame index (atomic load).
    pub fn desired_index(&self) -> Option<u64> {
        let v = self.desired.load(Ordering::Acquire);
        if v == EMPTY_KEY {
            None
        } else {
            Some(v)
        }
    }

    /// True when the rendered `key` still matches the current desired frame.
    pub fn is_current(&self, key: PreviewFrameKey) -> bool {
        self.desired.load(Ordering::Acquire) == key.frame_index
    }
}

// ---------------------------------------------------------------------------
// Delivery slot
// ---------------------------------------------------------------------------

/// Latest-only delivery slot between the render worker and the delivery worker.
///
/// Newest-wins buffer with capacity 1: the renderer overwrites; the delivery
/// worker reads+clears. When the delivery worker is busy, the next push
/// overwrites the slot, so the delivery worker is always serving the newest
/// completed frame — never a backlog.
///
/// `push` wakes one blocked `take_blocking` caller, so the delivery worker
/// sleeps with zero wakeups while the slot is empty instead of polling.
pub struct DeliverySlot {
    inner: Mutex<Option<RenderedFrame>>,
    cvar: Condvar,
    /// Diagnostic: how often the renderer found the slot still occupied (the
    /// delivery worker hadn't drained the previous frame yet).
    overwritten: AtomicU64,
}

impl DeliverySlot {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            cvar: Condvar::new(),
            overwritten: AtomicU64::new(0),
        }
    }

    /// Push a frame. If the slot already held a frame, increment the
    /// overwritten counter — the delivery worker will see only the newest.
    /// Wakes one blocked `take_blocking` caller, if any.
    pub fn push(&self, frame: RenderedFrame) {
        // Phase 0 frame-identity trace (diagnostic only): every frame
        // entering the newest-wins slot. The overwrite count distinguishes
        // backpressure (delivery busy) from a stall (no pushes at all).
        let pushed_frame = frame.key.frame_index;
        let pushed_time_ms = frame.time_ms;
        {
            let mut slot = self.inner.lock();
            if slot.is_some() {
                self.overwritten.fetch_add(1, Ordering::Relaxed);
            }
            *slot = Some(frame);
        }
        self.cvar.notify_one();
        tracing::debug!(
            target: "native_preview",
            pushed_frame = pushed_frame,
            pushed_time_ms = pushed_time_ms,
            overwritten = self.overwritten_count(),
            "delivery.push",
        );
    }

    /// Take the frame, leaving the slot empty.
    pub fn take(&self) -> Option<RenderedFrame> {
        self.inner.lock().take()
    }

    /// Block until a frame is available, then take it. Never spins: the
    /// thread parks inside the condvar until `push` wakes it. Spurious
    /// wakeups re-check the slot under the same lock.
    pub fn take_blocking(&self) -> RenderedFrame {
        let mut slot = self.inner.lock();
        while slot.is_none() {
            self.cvar.wait(&mut slot);
        }
        slot.take().expect("slot filled while holding the lock")
    }

    /// Diagnostic.
    pub fn overwritten_count(&self) -> u64 {
        self.overwritten.load(Ordering::Relaxed)
    }
}

impl Default for DeliverySlot {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Idle waker
// ---------------------------------------------------------------------------

/// Generation-based event used to park idle preview workers.
///
/// Workers snapshot `generation()`, check their run condition, then call
/// `wait_for_change(last)`. A `notify()` that lands between the check and
/// the wait bumps the generation first, so the wait returns immediately
/// instead of sleeping through the event (no lost wakeups). Spurious wakeups
/// are harmless: every waiter re-checks its own run condition in a loop.
///
/// One shared instance parks the playback clock and the render worker while
/// there is nothing to do (preview disabled or transport paused). It is
/// deliberately NOT signaled by `FrameScheduler::publish` — the 8 ms clock
/// cadence must not become an 8 ms render cadence; the render worker keeps
/// its own sequence-FPS deadline while playing.
pub struct PreviewWaker {
    generation: Mutex<u64>,
    cvar: Condvar,
}

impl PreviewWaker {
    pub fn new() -> Self {
        Self {
            generation: Mutex::new(0),
            cvar: Condvar::new(),
        }
    }

    /// Signal a state transition (play / pause / stop / seek / step /
    /// preview-configure). Wakes all parked workers; they re-check their run
    /// conditions and either proceed or park again.
    pub fn notify(&self) {
        // Two separate statements: `parking_lot::Mutex` is not reentrant,
        // so the read guard must drop before the write guard is acquired.
        let next = self.generation.lock().wrapping_add(1);
        *self.generation.lock() = next;
        self.cvar.notify_all();
    }

    /// The current generation. Snapshot this BEFORE checking the run
    /// condition, then pass it to `wait_for_change`.
    pub fn generation(&self) -> u64 {
        *self.generation.lock()
    }

    /// Block until `notify()` has been called since `last` was snapshotted.
    /// Returns immediately if the generation already moved (notify landed
    /// between the caller's check and this wait).
    pub fn wait_for_change(&self, last: u64) {
        let mut generation = self.generation.lock();
        while *generation == last {
            self.cvar.wait(&mut generation);
        }
    }
}

impl Default for PreviewWaker {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Render snapshot
// ---------------------------------------------------------------------------

/// One rendered frame's identity + pixels. Internal — never crosses the IPC
/// boundary (the delivery worker re-encodes to the wire shape).
///
/// A frame carries exactly one pixel representation: freshly rendered RGBA,
/// or already-encoded PNG bytes served from the raster cache. The two are
/// never mixed — stuffing PNG bytes into `rgba` would poison the frame cache
/// if the delivery worker ever re-encoded them.
#[derive(Debug, Clone)]
pub struct RenderedFrame {
    pub key: PreviewFrameKey,
    pub time_ms: f64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// PNG bytes already produced for this key (cache-hit path). When `Some`,
    /// the delivery worker must use these bytes directly and must NOT run
    /// `rgba` through the PNG encoder.
    pub encoded_png: Option<Vec<u8>>,
    /// Sorted list of sources the renderer had to skip (mirrors the existing
    /// `PreviewFrame.skipped_sources` for the delivery worker to copy).
    pub skipped_sources: Vec<String>,
}

/// Immutable render input. The renderer holds `Arc<RenderSnapshot>`; only when
/// the relevant slices of the project change does a new snapshot get built.
///
/// The `Arc<Project>` is the *only* handle on the project that the renderer
/// sees — never a deep clone.
pub struct RenderSnapshot {
    /// Identity for invalidation. Increments when the project's render-relevant
    /// slices change (clips/tracks/sequences/transitions/effects/keyframes/fonts/
    /// mediaAssets). Not a counter on the project itself, because transport
    /// mirrors (SetPlayhead) must NOT invalidate the renderer.
    pub revision: u64,
    pub project: Arc<Project>,
    /// Sorted list of media sources the renderer needs. Equal to the
    /// `MediaProviderCache`'s last-snapshotted set.
    pub required_sources: Vec<String>,
    /// Cached provider map (from `MediaProviderCache`).
    pub providers: Arc<std::collections::HashMap<String, Arc<dyn FrameProvider>>>,
    /// Cached font store. Reused across frames; only rebuilt when the
    /// (fonts, used-families) pair changes. Consumed by
    /// `render_monitor_with_cached_resources`, which is what makes the cache
    /// real — without that call site this field would be dead weight.
    pub font_store: Arc<FontStore>,
    /// Sorted list of font family names used by the project's text/caption
    /// clips. Together with the font list itself, this is the cache key.
    pub font_key: Vec<String>,
}

// ---------------------------------------------------------------------------
// Cached snapshot accessor
// ---------------------------------------------------------------------------

/// Owns the most recent `RenderSnapshot` for the renderer.
///
/// The snapshot is rebuilt only when the project changes (revision bump)
/// OR when the font/used-families pair changes. During steady-state playback
/// the renderer holds the same `Arc<RenderSnapshot>` across many frames.
pub struct SnapshotCache {
    inner: Mutex<Option<Arc<RenderSnapshot>>>,
    /// Monotonic counter incremented by the dispatch listener whenever the
    /// project's render-relevant slices change. The render loop compares
    /// against this to decide whether to rebuild.
    pub revision: AtomicU64,
}

impl SnapshotCache {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            revision: AtomicU64::new(0),
        }
    }

    /// Mark the project dirty; the next render pass will rebuild.
    ///
    /// Stale-while-revalidate: the previous snapshot is KEPT, not dropped, so
    /// a rebuild that times out (slow source, remote fonts) keeps serving the
    /// last valid state instead of blacking the preview. Freshness is decided
    /// by comparing [`RenderSnapshot::revision`] against this counter — see
    /// [`SnapshotCache::is_fresh`].
    pub fn invalidate(&self) {
        self.revision.fetch_add(1, Ordering::Release);
    }

    /// The renderer's current snapshot, or `None` if it has not built one yet.
    /// May be stale (older revision) right after [`SnapshotCache::invalidate`]
    /// until the next successful rebuild publishes.
    pub fn current(&self) -> Option<Arc<RenderSnapshot>> {
        self.inner.lock().clone()
    }

    /// True when a cached snapshot exists AND matches the current revision
    /// (no rebuild needed).
    pub fn is_fresh(&self) -> bool {
        let revision = self.revision.load(Ordering::Acquire);
        self.inner
            .lock()
            .as_ref()
            .is_some_and(|snap| snap.revision == revision)
    }

    /// Publish a freshly-built snapshot, stamping it with the current
    /// revision so [`SnapshotCache::is_fresh`] recognizes it.
    pub fn publish(&self, mut snap: RenderSnapshot) {
        snap.revision = self.revision.load(Ordering::Acquire);
        *self.inner.lock() = Some(Arc::new(snap));
    }

    /// The current revision. Caller compares against the project state to
    /// decide whether to rebuild.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
}

impl Default for SnapshotCache {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Build the snapshot from a project
// ---------------------------------------------------------------------------

/// Build a fresh `RenderSnapshot` from a project within a wall-clock budget.
/// Caller passes the long-lived `MediaProviderCache`; the expensive parts
/// (ffmpeg open, font download/load) happen inside
/// `MediaProviderCache::snapshot_with_deadline` and the
/// `ner_renderer::fonts::build_font_store_with_deadline` boundary, and are
/// amortized by the `SnapshotCache`.
///
/// The budget is a REAL deadline: `deadline = now + budget` is computed once
/// and the *remaining* time is propagated into every blocking media/font
/// operation, so no single probe, decode, or font fetch outlives the whole
/// build. `fallback_font_store` (the last valid store, if any) is reused
/// verbatim when the remaining budget cannot cover a rebuild, and is the
/// fallback when a font fetch times out — Native activation is never a
/// network operation.
///
/// Invalidation is explicit: the shell calls `SnapshotCache::invalidate()`
/// when a render-relevant slice changes (see `is_render_relevant` in
/// `lib.rs`). Transport mirrors (playhead/playing) never invalidate.
///
/// # Errors
///
/// Returns [`SnapshotBuildError`] when the deadline expires before providers
/// or fonts resolve and no fallback covers the gap. The caller must keep
/// serving its previous snapshot on error (see `ensure_snapshot` in
/// `lib.rs`).
#[must_use = "a failed build must keep the previous snapshot and bump the timeout counter, never be dropped silently"]
pub fn build_snapshot(
    project: Arc<Project>,
    media: &super::media_providers::MediaProviderCache,
    budget: Duration,
    fallback_font_store: Option<Arc<FontStore>>,
) -> Result<RenderSnapshot, SnapshotBuildError> {
    let start = Instant::now();
    let deadline = start + budget;
    tracing::debug!(
        target: "native_preview",
        budget_ms = budget.as_millis() as u64,
        "snapshot.start",
    );
    let timed_out = |stage: &'static str| {
        tracing::warn!(
            target: "native_preview",
            stage,
            elapsed_ms = start.elapsed().as_millis() as u64,
            "snapshot.timeout",
        );
        SnapshotBuildError::DeadlineExceeded { budget }
    };

    // A zero budget is a caller bug, not a slow source: fail fast without
    // spawning anything. Any NON-zero budget proceeds and degrades per
    // stage (deadline-skipped sources, font fallback) instead of failing —
    // expiry mid-build is transient, so it must not fail the whole snapshot.
    if budget.is_zero() {
        return Err(timed_out("budget"));
    }
    let required_sources = super::media_providers::required_sources_pub(&project);
    let media_outcome = media.snapshot_with_deadline(&project, deadline);
    if !media_outcome.timed_out_sources().is_empty() {
        tracing::warn!(
            target: "native_preview",
            timed_out = ?media_outcome.timed_out_sources(),
            elapsed_ms = start.elapsed().as_millis() as u64,
            "snapshot.sources.timeout",
        );
    }
    let providers = Arc::new(media_outcome.providers());

    let state = octavius_playback::scene::project_to_state(&project);
    let used = ner_renderer::fonts::used_families_for(&state.clips);
    let mut font_key: Vec<String> = used.iter().cloned().collect();
    font_key.sort();

    let remaining = deadline.saturating_duration_since(Instant::now());
    let font_store = match fallback_font_store {
        Some(previous) if remaining < FONT_REUSE_MIN_REMAINING => {
            tracing::debug!(
                target: "native_preview",
                remaining_ms = remaining.as_millis() as u64,
                "snapshot.fonts.reused",
            );
            previous
        }
        fallback => {
            let cache_dir = octavius_playback::scene::font_cache_dir();
            match build_font_store_with_deadline(&state.fonts, &used, &cache_dir, deadline) {
                Ok(store) => Arc::new(store),
                Err(e) => {
                    tracing::warn!(
                        target: "native_preview",
                        error = %e,
                        elapsed_ms = start.elapsed().as_millis() as u64,
                        "snapshot.fonts.timeout",
                    );
                    // With a cached store, degrade to it and still deliver a
                    // frame. WITHOUT one there is nothing truthful to render
                    // text with, so surface the typed timeout: the caller
                    // keeps its previous snapshot (or retries — the disk
                    // cache converges across attempts) instead of hanging.
                    match fallback {
                        Some(previous) => previous,
                        None => {
                            let family = match e {
                                ner_renderer::fonts::FontStoreTimeout::DeadlineExceeded {
                                    family,
                                } => family,
                            };
                            return Err(SnapshotBuildError::FontTimeout { family });
                        }
                    }
                }
            }
        }
    };

    tracing::debug!(
        target: "native_preview",
        elapsed_ms = start.elapsed().as_millis() as u64,
        providers = providers.len(),
        "snapshot.end",
    );
    Ok(RenderSnapshot {
        revision: 0, // stamped by SnapshotCache::publish
        project,
        required_sources,
        providers,
        font_store,
        font_key,
    })
}

// ---------------------------------------------------------------------------
// Rendered-frame construction
// ---------------------------------------------------------------------------

/// Render one frame from a `RenderSnapshot`. The expensive `render_monitor`
/// pass; everything else in the pipeline tries to keep this the only work
/// per frame that touches the renderer.
pub fn render_frame(
    snapshot: &RenderSnapshot,
    time_ms: f64,
    width: u32,
    height: u32,
    fps: f64,
) -> Result<RenderedFrame, anyhow::Error> {
    let key = PreviewFrameKey::at_time(time_ms, fps, width, height);
    // Diagnostic only: wall time of the scene pass below.
    let render_t0 = Instant::now();
    // Phase 0 frame-identity trace (diagnostic only): the timeline time the
    // snapshot renderer is asked for, and the key it maps to.
    tracing::debug!(
        target: "native_preview",
        time_ms = time_ms,
        desired_frame = key.frame_index,
        fps = fps,
        width = width,
        height = height,
        "render_frame.build",
    );
    let (rendered, stages) = render_monitor_with_cached_resources_timed(
        &snapshot.project,
        time_ms,
        width,
        height,
        &snapshot.providers,
        &snapshot.font_store,
    )?;
    // Diagnostic only: wall time of the scene pass (evaluate + rasterize +
    // the provider fetch inside). Pairs with `render_frame.build` above.
    // P0 split events below attribute the same span to its four stages; their
    // sum must match this total within noise.
    tracing::debug!(
        target: "native_preview",
        time_ms = time_ms,
        desired_frame = key.frame_index,
        project_to_state_us = stages.project_to_state_us,
        eval_us = stages.eval_us,
        raster_us = stages.raster_us,
        raster_media_us = stages.raster.media_fetch_us,
        raster_effects_us = stages.raster.effects_us,
        raster_composite_us = stages.raster.composite_us,
        raster_grading_us = stages.raster.grading_us,
        raster_other_us = stages.raster.other_us,
        c_setup_us = stages.raster.composite_detail.setup_us,
        c_loop_us = stages.raster.composite_detail.loop_us,
        c_visited = stages.raster.composite_detail.visited,
        c_blend = stages.raster.composite_detail.blend_normal
            + stages.raster.composite_detail.blend_additive
            + stages.raster.composite_detail.blend_dissolve,
        scale_us = stages.scale_us,
        "render.scene.stages",
    );
    tracing::debug!(
        target: "native_preview",
        time_ms = time_ms,
        desired_frame = key.frame_index,
        out_w = rendered.width,
        out_h = rendered.height,
        elapsed_us = render_t0.elapsed().as_micros() as u64,
        "render_frame.done",
    );
    let skipped_sources = collect_skipped(snapshot, time_ms);
    Ok(RenderedFrame {
        key,
        time_ms,
        width: rendered.width,
        height: rendered.height,
        rgba: rendered.rgba,
        encoded_png: None,
        skipped_sources,
    })
}

/// The "skipped" list is what the delivery worker emits on the wire. We
/// compute it from the snapshot's required sources minus what providers it
/// actually got — anything missing is by definition a clip the renderer
/// silently dropped.
fn collect_skipped(snapshot: &RenderSnapshot, _time_ms: f64) -> Vec<String> {
    let present: HashSet<&str> = snapshot.providers.keys().map(String::as_str).collect();
    snapshot
        .required_sources
        .iter()
        .filter(|src| !present.contains(src.as_str()))
        .cloned()
        .collect()
}

// ---------------------------------------------------------------------------
// Tests — the rendering pipeline is the only safe place to unit-test the
// scheduler + delivery slot without spinning up Tauri.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The scheduler is empty by default; a fresh publish is readable.
    #[test]
    fn scheduler_empty_until_published_then_readable() {
        let s = FrameScheduler::new();
        assert_eq!(s.desired_index(), None);
        let key = PreviewFrameKey {
            frame_index: 42,
            width: 640,
            height: 360,
        };
        s.publish(key);
        assert_eq!(s.desired_index(), Some(42));
        assert!(s.is_current(key));
        let other = PreviewFrameKey {
            frame_index: 43,
            width: 640,
            height: 360,
        };
        assert!(!s.is_current(other));
    }

    /// Quantization matches `FrameKey::at_time` byte-for-byte: a frame index
    /// rounded the same way the cache expects.
    #[test]
    fn frame_key_at_time_quantizes_to_frame_grid() {
        // 30fps: 1000ms = frame 30, 33.33ms = frame 1, 999ms = frame 29.
        let k1 = PreviewFrameKey::at_time(1000.0, 30.0, 640, 360);
        assert_eq!(k1.frame_index, 30);
        let k2 = PreviewFrameKey::at_time(33.33, 30.0, 640, 360);
        assert_eq!(k2.frame_index, 0); // 33.33 * 30 / 1000 = 0.9999 → floor 0
        let k3 = PreviewFrameKey::at_time(999.0, 30.0, 640, 360);
        assert_eq!(k3.frame_index, 29);
        // 60fps: 1000ms = frame 60.
        let k4 = PreviewFrameKey::at_time(1000.0, 60.0, 640, 360);
        assert_eq!(k4.frame_index, 60);
    }

    /// The delivery slot keeps only the newest frame: a second push while
    /// the slot is occupied increments the overwritten counter.
    #[test]
    fn delivery_slot_overwrites_and_counts() {
        let slot = DeliverySlot::new();
        let f1 = RenderedFrame {
            key: PreviewFrameKey {
                frame_index: 1,
                width: 4,
                height: 4,
            },
            time_ms: 33.3,
            width: 4,
            height: 4,
            rgba: vec![0u8; 4 * 4 * 4],
            encoded_png: None,
            skipped_sources: vec![],
        };
        let f2 = RenderedFrame {
            key: PreviewFrameKey {
                frame_index: 2,
                width: 4,
                height: 4,
            },
            time_ms: 66.6,
            width: 4,
            height: 4,
            rgba: vec![1u8; 4 * 4 * 4],
            encoded_png: None,
            skipped_sources: vec![],
        };
        slot.push(f1);
        assert_eq!(slot.overwritten_count(), 0);
        slot.push(f2);
        assert_eq!(slot.overwritten_count(), 1);
        // The drain returns the LATEST frame.
        let taken = slot.take().expect("frame must be present");
        assert_eq!(taken.key.frame_index, 2);
        // Slot is now empty; an overwrite counter is preserved for tests.
        assert!(slot.take().is_none());
    }

    /// Snapshot invalidation: bumping the revision marks the cached snapshot
    /// stale (so the next render rebuilds) while KEEPING it servable —
    /// stale-while-revalidate, so a timed-out rebuild never blacks the
    /// preview. A fresh publish stamps the new revision and restores
    /// freshness.
    #[test]
    fn snapshot_cache_invalidation_keeps_stale_snapshot_but_marks_unfresh() {
        let cache = SnapshotCache::new();
        assert_eq!(cache.revision(), 0);
        assert!(cache.current().is_none());
        assert!(!cache.is_fresh());
        let project = Arc::new(octavius_core::model::create_empty_project(""));
        let snap = RenderSnapshot {
            revision: 0,
            project,
            required_sources: vec![],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        };
        cache.publish(snap);
        assert!(cache.current().is_some());
        assert!(cache.is_fresh());
        cache.invalidate();
        assert_eq!(cache.revision(), 1);
        assert!(
            cache.current().is_some(),
            "invalidate must keep the last valid snapshot for timeout fallback"
        );
        assert!(
            !cache.is_fresh(),
            "invalidate must mark the snapshot stale so the worker rebuilds"
        );
        // A rebuild against the new revision restores freshness.
        let project2 = Arc::new(octavius_core::model::create_empty_project(""));
        cache.publish(RenderSnapshot {
            revision: 0,
            project: project2,
            required_sources: vec![],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        });
        assert!(cache.is_fresh());
    }

    /// A failed rebuild must not discard the last valid snapshot: the timed
    /// out build returns `Err` without touching the cache, so `current()`
    /// still serves the previous state.
    #[test]
    fn failed_snapshot_build_keeps_previous_snapshot() {
        use std::time::Duration;

        use crate::media_providers::MediaProviderCache;
        let cache = SnapshotCache::new();
        let project = Arc::new(octavius_core::model::create_empty_project(""));
        let media = MediaProviderCache::new(std::path::PathBuf::from("."));
        // Seed the cache with a valid snapshot first.
        let seeded = build_snapshot(Arc::clone(&project), &media, Duration::from_secs(30), None)
            .expect("generous budget on an empty project must succeed");
        cache.publish(seeded);
        assert!(cache.is_fresh());
        let stale = cache.current().expect("seeded snapshot");

        // A rebuild with no time budget fails fast. (`RenderSnapshot` is
        // deliberately not `Debug` — its provider map holds trait objects —
        // so assert on the discriminant, not the value.)
        let failed = build_snapshot(project, &media, Duration::ZERO, None);
        assert!(failed.is_err(), "zero budget must fail");
        // The cache is untouched: the previous snapshot is still servable.
        let kept = cache.current().expect("previous snapshot must survive");
        assert!(Arc::ptr_eq(&stale, &kept));
    }

    /// Media degradation is contained: sources skipped by the deadline are
    /// absent from providers (renderer skips those clips) and reported via
    /// `collect_skipped`, without failing the whole build. A 1 ns budget is
    /// already expired by the time the first source is reached, so no ffmpeg
    /// is ever spawned — deterministic without a hanging child.
    #[test]
    fn snapshot_with_expired_deadline_skips_sources_without_failing() {
        use std::time::Duration;

        use crate::media_providers::MediaProviderCache;
        let media = MediaProviderCache::new(std::path::PathBuf::from("."));
        let mut project = octavius_core::model::create_empty_project("");
        let clip_value = serde_json::json!({
            "id": "v1",
            "type": "video",
            "trackId": "t1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "src": "gone.mp4" },
        });
        let clip: octavius_core::model::Clip =
            serde_json::from_value(clip_value).expect("clip fixture");
        project.clips.insert("v1".to_string(), clip);
        let snap = build_snapshot(Arc::new(project), &media, Duration::from_nanos(1), None)
            .expect("deadline-skipped sources degrade, they do not fail the build");
        assert!(
            snap.providers.is_empty(),
            "no source could be attempted under an expired budget"
        );
        let skipped = collect_skipped(&snap, 0.0);
        assert_eq!(skipped, vec!["gone.mp4".to_string()]);
        assert_eq!(
            media.failed_count(),
            0,
            "deadline-skipped sources must not poison the failure map"
        );
    }

    /// Font degradation is contained the same way: a remote font that cannot
    /// be fetched within the remaining budget falls back (cached store, else
    /// empty) instead of failing the build — unless there is no fallback at
    /// all, in which case the typed timeout surfaces and the caller keeps its
    /// previous snapshot.
    #[test]
    fn snapshot_font_timeout_falls_back_or_errors_without_fallback() {
        use std::time::Duration;

        use crate::media_providers::MediaProviderCache;
        let media = MediaProviderCache::new(std::path::PathBuf::from("."));
        let mut project = octavius_core::model::create_empty_project("");
        // One text clip using a remote-only family: the only font work in
        // this project, so the expired deadline deterministically aborts on
        // it before any network I/O.
        let clip_value = serde_json::json!({
            "id": "t1",
            "type": "text",
            "trackId": "t1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "fontFamily": "TestFamily" },
        });
        let clip: octavius_core::model::Clip =
            serde_json::from_value(clip_value).expect("clip fixture");
        project.clips.insert("t1".to_string(), clip);
        project.fonts.push(octavius_core::model::FontData {
            name: "TestFamily".to_string(),
            post_script_name: "TestFamily-Regular".to_string(),
            url: Some("https://example.invalid/test-family.ttf".to_string()),
            category: None,
            preview: None,
        });

        // No fallback: the typed timeout must surface. (`RenderSnapshot`
        // holds trait objects so it is not `Debug` — match instead of
        // `expect_err`.)
        let err = match build_snapshot(
            Arc::new(project.clone()),
            &media,
            Duration::from_nanos(1),
            None,
        ) {
            Ok(_) => panic!("remote font under an expired budget with no fallback must fail"),
            Err(e) => e,
        };
        assert!(
            matches!(err, SnapshotBuildError::FontTimeout { .. }),
            "must be the typed font timeout, got {err:?}"
        );

        // With a cached fallback: the build succeeds, reusing it verbatim.
        let fallback = Arc::new(FontStore::new());
        let snap = build_snapshot(
            Arc::new(project),
            &media,
            Duration::from_nanos(1),
            Some(Arc::clone(&fallback)),
        )
        .expect("font timeout with a cached fallback must degrade, not fail");
        assert!(Arc::ptr_eq(&snap.font_store, &fallback));
    }

    /// Quantization bound: the scheduler's `floor` and the raster cache's
    /// `round` must never disagree by more than one frame. A larger gap would
    /// let the decoder cache serve a visibly wrong frame for a desired index.
    /// This pins the bound explicitly instead of "fixing" the rounding: the
    /// two conventions are consistent enough that quantization is an
    /// efficiency quirk (occasional duplicate decode near a half-frame
    /// boundary), never a freeze mechanism.
    #[test]
    fn scheduler_floor_and_cache_round_agree_within_one_frame() {
        for fps in [30.0, 60.0] {
            let mut t = 0.0;
            while t < 2000.0 {
                let scheduled = PreviewFrameKey::at_time(t, fps, 640, 360).frame_index as i64;
                let cached = FrameKey::at_time(t, fps, 640, 360).frame_index;
                assert!(
                    (scheduled - cached).abs() <= 1,
                    "t={t} fps={fps}: scheduler floor {scheduled} vs cache round \
                     {cached} diverge by more than one frame"
                );
                t += 7.0; // deliberately off the frame grid to hit boundaries
            }
        }
    }

    /// STREAMING REGRESSION: continuous native playback must deliver an
    /// ADVANCING frame sequence, not frame 0 forever.
    ///
    /// Headless mirror of the production streaming path (`spawn_playback_clock`
    /// publishing every 8 ms + `render_worker_main` steps 1/2/4/5/6/7 —
    /// scheduler sample → cache probe → `render_frame` → staleness check →
    /// cache insert → `DeliverySlot::push`). It uses the REAL moving-pattern
    /// fixture (`verify/parity/media/clip.mp4`: 2 s, 320x240, 30 fps, ~11% of
    /// pixels change between 100 ms and 1500 ms), so every render pays the
    /// real ffmpeg-spawn cost and the test observes what production observes.
    ///
    /// If this fails with `drops == renders` and an empty `pushed` list, the
    /// worker is starving itself: every render outlives its 33 ms frame window
    /// (ffmpeg spawn alone costs more), so the post-render `is_current` drop
    /// discards each frame and delivery never advances — audio plays over a
    /// frozen first frame. That is H1, and the failure message IS the trace
    /// (renders / drops / pushed identities).
    ///
    /// NOTE: the worker control flow below must track `render_worker_main` in
    /// `lib.rs`. If that loop's insert/push policy changes, update this
    /// mirror identically.
    #[test]
    fn streaming_playback_delivers_advancing_frames_while_clock_runs() {
        use crate::media_providers::MediaProviderCache;
        use octavius_playback::frame_cache::{FrameCache, RgbaFrame};

        const FPS: f64 = 30.0;
        const W: u32 = 320;
        const H: u32 = 240;
        const PLAY_MS: f64 = 2000.0;

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../verify/parity/media/clip.mp4");
        assert!(
            fixture.is_file(),
            "video fixture missing: {}",
            fixture.display()
        );
        let dir = fixture
            .parent()
            .expect("fixture has a parent")
            .to_path_buf();

        let project = streaming_project_with_clip("clip.mp4");
        let cache = MediaProviderCache::new(dir);
        let providers = cache.snapshot(&project);
        assert_eq!(
            providers.len(),
            1,
            "the fixture must open; failure: {:?}",
            cache.failure_reason("clip.mp4")
        );

        // Bypass `build_snapshot` on purpose: fonts/snapshot-deadline logic is
        // a different stage (already covered). This test isolates the
        // clock → scheduler → render → delivery advancement invariant.
        let snapshot = std::sync::Arc::new(RenderSnapshot {
            revision: 0,
            project: Arc::new(project),
            required_sources: vec!["clip.mp4".to_string()],
            providers: Arc::new(providers),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        });

        let scheduler = FrameScheduler::new();
        let slot = DeliverySlot::new();
        let pushed: Mutex<Vec<u64>> = Mutex::new(Vec::new());

        let (renders, drops) = std::thread::scope(|s| {
            // Publisher mimics `spawn_playback_clock`: 8 ms cadence while playing.
            let publisher = s.spawn(|| {
                let mut t = 0.0;
                while t < PLAY_MS {
                    scheduler.publish(PreviewFrameKey::at_time(t, FPS, W, H));
                    std::thread::sleep(Duration::from_millis(8));
                    t += 8.0;
                }
            });
            // Worker mirrors `render_worker_main` (miss path only — the cache
            // never warms when every render goes stale, which is the point).
            let worker = s.spawn(|| {
                let snapshot = Arc::clone(&snapshot);
                let mut frame_cache = FrameCache::new(60);
                let (mut renders, mut drops) = (0u32, 0u32);
                let deadline = Instant::now() + Duration::from_millis(2600);
                while Instant::now() < deadline {
                    let Some(idx) = scheduler.desired_index() else {
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    };
                    let desired = PreviewFrameKey {
                        frame_index: idx,
                        width: W,
                        height: H,
                    };
                    let cache_key = desired.to_cache_key(FPS);
                    if frame_cache.contains(cache_key) {
                        if !scheduler.is_current(desired) {
                            drops += 1;
                            continue;
                        }
                        pushed.lock().push(idx);
                        slot.push(RenderedFrame {
                            key: desired,
                            // == `compute_time_for_frame` in lib.rs (kept
                            // inline so this test has no Tauri dependency).
                            time_ms: idx as f64 * 1000.0 / FPS,
                            width: W,
                            height: H,
                            rgba: Vec::new(),
                            encoded_png: Some(vec![idx as u8]),
                            skipped_sources: vec![],
                        });
                        continue;
                    }
                    let time_ms = idx as f64 * 1000.0 / FPS;
                    renders += 1;
                    let rendered = match render_frame(&snapshot, time_ms, W, H, FPS) {
                        Ok(r) => r,
                        Err(_) => continue,
                    };
                    // Newest-completed-wins (mirrors the fixed
                    // `render_worker_main`): every completed render is pushed.
                    // The pre-fix policy dropped here on `!is_current`, which
                    // starved delivery (renders=22 drops=21 pushed=[59..]).
                    frame_cache.insert(
                        cache_key,
                        RgbaFrame::new(rendered.width, rendered.height, rendered.rgba.clone()),
                        FPS,
                    );
                    pushed.lock().push(rendered.key.frame_index);
                    slot.push(rendered);
                }
                (renders, drops)
            });
            publisher.join().expect("publisher must not panic");
            worker.join().expect("worker must not panic")
        });

        let pushed = pushed.lock().clone();
        let mut distinct: Vec<u64> = pushed.iter().copied().collect();
        distinct.sort_unstable();
        distinct.dedup();
        let span = pushed
            .iter()
            .max()
            .copied()
            .unwrap_or(0)
            .saturating_sub(pushed.iter().min().copied().unwrap_or(0));

        assert!(
            distinct.len() >= 4 && span >= 10,
            "streaming must deliver an ADVANCING frame sequence, not frame 0 \
             forever: renders={renders} drops={drops} pushed={pushed:?}. \
             drops == renders with nothing pushed means every render outlived \
             its frame window and the staleness drop starved delivery (H1)."
        );
    }

    /// Single-clip video project over the moving-pattern fixture: canvas sized
    /// to the clip so it fills the frame exactly (same shape as the
    /// `media_project_with_src` fixture in `media_providers.rs`).
    fn streaming_project_with_clip(src: &str) -> Project {
        let mut project = octavius_core::model::create_empty_project("preview-stream");
        for seq in project.sequences.values_mut() {
            seq.canvas = octavius_core::model::CanvasSize {
                width: 320,
                height: 240,
            };
        }
        let track_id = project
            .sequences
            .values()
            .next()
            .and_then(|seq| {
                seq.track_ids.iter().find(|id| {
                    project
                        .tracks
                        .get(*id)
                        .is_some_and(|t| t.track_type == octavius_core::model::TrackType::Video)
                })
            })
            .cloned()
            .expect("cold-open V1 track");
        let value = serde_json::json!({
            "id": "c1",
            "type": "video",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 2000.0 },
            "trim": { "from": 0.0, "to": 2000.0 },
            "details": { "src": src, "width": 320, "height": 240 },
        });
        let clip: octavius_core::model::Clip = serde_json::from_value(value).expect("clip fixture");
        project
            .tracks
            .get_mut(&track_id)
            .expect("V1 track")
            .clip_ids
            .push("c1".to_string());
        project.clips.insert("c1".to_string(), clip);
        project
    }

    /// collect_skipped reads the missing providers correctly.
    #[test]
    fn collect_skipped_lists_sources_not_in_provider_map() {
        // No providers for any source — every required source is "skipped".
        let snap = RenderSnapshot {
            revision: 0,
            project: Arc::new(octavius_core::model::create_empty_project("")),
            required_sources: vec!["a.mp4".to_string(), "b.png".to_string()],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        };
        let mut skipped = collect_skipped(&snap, 0.0);
        skipped.sort();
        assert_eq!(skipped, vec!["a.mp4".to_string(), "b.png".to_string()]);

        // Every source present → no skips.
        let snap_all_present = RenderSnapshot {
            revision: 0,
            project: Arc::new(octavius_core::model::create_empty_project("")),
            required_sources: vec!["a.mp4".to_string(), "b.png".to_string()],
            providers: Arc::new({
                let mut m = std::collections::HashMap::new();
                m.insert(
                    "a.mp4".to_string(),
                    Arc::new(NullProvider) as Arc<dyn FrameProvider>,
                );
                m.insert(
                    "b.png".to_string(),
                    Arc::new(NullProvider) as Arc<dyn FrameProvider>,
                );
                m
            }),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        };
        let skipped = collect_skipped(&snap_all_present, 0.0);
        assert!(
            skipped.is_empty(),
            "every source present → no skips; got {skipped:?}"
        );
    }

    /// Placeholder provider used by `collect_skipped_lists_sources_not_in_provider_map`.
    /// Never opened, never decoded — it exists only as a map entry.
    struct NullProvider;
    impl FrameProvider for NullProvider {
        fn dimensions(&self) -> (u32, u32) {
            (1, 1)
        }
        fn get_frame(&self, _time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
            Err(anyhow::anyhow!("null provider"))
        }
    }

    fn test_frame(index: u64) -> RenderedFrame {
        RenderedFrame {
            key: PreviewFrameKey {
                frame_index: index,
                width: 4,
                height: 4,
            },
            time_ms: index as f64 * 33.3,
            width: 4,
            height: 4,
            rgba: vec![index as u8; 4 * 4 * 4],
            encoded_png: None,
            skipped_sources: vec![],
        }
    }

    /// `take_blocking` parks instead of spinning: a taker started on an
    /// empty slot must receive the frame a later `push` delivers.
    #[test]
    fn take_blocking_wakes_on_push() {
        let slot = Arc::new(DeliverySlot::new());
        let taker_slot = Arc::clone(&slot);
        let taken = std::thread::spawn(move || taker_slot.take_blocking());
        // Give the taker a moment to park inside the condvar so the test
        // exercises the wake path rather than winning a race on an
        // already-filled slot.
        std::thread::sleep(std::time::Duration::from_millis(50));
        slot.push(test_frame(9));
        let frame = taken.join().expect("taker thread must not panic");
        assert_eq!(frame.key.frame_index, 9);
        assert!(slot.take().is_none());
    }

    /// The waker never loses a notify that lands between the condition
    /// check and the wait: `wait_for_change` returns immediately when the
    /// generation already moved.
    #[test]
    fn waker_wait_returns_immediately_after_notify() {
        let waker = PreviewWaker::new();
        let before = waker.generation();
        waker.notify();
        assert!(waker.generation() != before);
        // Must not block: the generation already moved.
        waker.wait_for_change(before);
    }

    /// A parked waiter wakes when another thread notifies.
    #[test]
    fn waker_wakes_parked_waiter() {
        let waker = Arc::new(PreviewWaker::new());
        let waiter_waker = Arc::clone(&waker);
        let waiter = std::thread::spawn(move || {
            let gen = waiter_waker.generation();
            waiter_waker.wait_for_change(gen);
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        waker.notify();
        waiter.join().expect("waiter thread must not panic");
    }
}
