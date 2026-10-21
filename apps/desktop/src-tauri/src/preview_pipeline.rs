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
//!   worker samples the latest key before each pass and publishes every
//!   completed render; the newest-wins preview ring coalesces superseded
//!   frames.
//! * The render worker runs in its own thread. It holds the cached
//!   `RenderSnapshot` (an `Arc<Project>` plus cached providers and font
//!   store) and produces `RenderedFrame` (RGBA, fresh or cache-served) for
//!   the newest desired frame on every pass.
//! * The delivery worker takes the newest ready frame and hands it to the
//!   configured `PreviewSink` (WebView2 shared buffers on Windows, PNG/base64
//!   only as the compatibility fallback). It is decoupled from rendering so
//!   a slow presentation path cannot backpressure the renderer.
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
//! * `render.snapshot.retry-wait` — a partial snapshot was served while its
//!   next retry was still paced
//! * `render.snapshot.published` / `render.snapshot.discarded-stale-build` —
//!   whether a completed build matched the generation it started from
//! * `render-loop.cache-serve` / `render-loop.cache-insert` /
//!   `render-loop.render` / `render-loop.base64` / `render-loop.emit` /
//!   `render-loop.encoded` — per-phase durations
//! * `clock.sample` — clock sampling duration

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

use octavius_playback::frame_cache::FrameKey;
use octavius_playback::scene::{PreviewBackend, PreviewRenderContext, SceneStageTimings};

use ner_decoder::FrameProvider;
use ner_renderer::fonts::build_font_store_with_deadline;
use ner_renderer::FontStore;
use octavius_core::model::{ClipType, Project};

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
// Preview geometry, quality, timing, and run state
// ---------------------------------------------------------------------------

/// Interactive preview quality, independent of the sequence resolution.
///
/// Quality scales the sequence canvas before the transport budget is applied:
/// `Full` performs no quality reduction, `Half` renders at 1/2 resolution and
/// `Quarter` at 1/4. The transport budget can still downsample further, so
/// `Full` means “no additional quality reduction”, not “full sequence pixels
/// over IPC”.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreviewQuality {
    #[default]
    Full,
    Half,
    Quarter,
}

impl PreviewQuality {
    pub(crate) fn scale(self) -> f64 {
        match self {
            Self::Full => 1.0,
            Self::Half => 0.5,
            Self::Quarter => 0.25,
        }
    }

    /// The NLE quality policy in one place: motion gets a Half internal
    /// raster (temporal fidelity over spatial — the only way a CPU renderer
    /// holds a frame budget), stills get Full (a paused frame must be
    /// inspectable). Derived from the transport state in Rust so no frontend
    /// state, IPC argument, or synchronization path is involved.
    pub(crate) fn for_transport(playing: bool) -> Self {
        if playing {
            Self::Half
        } else {
            Self::Full
        }
    }
}

/// Sequence geometry: the timeline’s resolution and frame rate.
///
/// This is intentionally separate from preview settings. Changing preview
/// quality must never mutate the sequence itself.
#[derive(Debug, Clone, PartialEq)]
pub struct SequenceGeometry {
    sequence_id: String,
    width: u32,
    height: u32,
    fps: f64,
}

impl SequenceGeometry {
    pub(crate) fn new(sequence_id: String, width: u32, height: u32, fps: f64) -> Self {
        Self {
            sequence_id,
            width,
            height,
            fps,
        }
    }

    pub(crate) fn sequence_id(&self) -> &str {
        &self.sequence_id
    }

    pub(crate) fn width(&self) -> u32 {
        self.width
    }

    pub(crate) fn height(&self) -> u32 {
        self.height
    }

    pub(crate) fn fps(&self) -> f64 {
        self.fps
    }
}

/// Interactive preview settings: quality reduction plus the longest transport
/// edge. The sequence stays authoritative; these settings only choose the
/// renderer target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewSettings {
    quality: PreviewQuality,
    max_edge: u32,
}

impl PreviewSettings {
    pub(crate) fn new(quality: PreviewQuality, max_edge: u32) -> Self {
        Self {
            quality,
            max_edge: max_edge.clamp(
                super::PreviewConfig::MIN_DIMENSION,
                super::PreviewConfig::MAX_DIMENSION,
            ),
        }
    }

    pub(crate) fn quality(&self) -> PreviewQuality {
        self.quality
    }

    pub(crate) fn max_edge(&self) -> u32 {
        self.max_edge
    }
}

/// Choose a renderer target from sequence geometry and preview settings.
///
/// The sequence aspect is preserved. Quality reduction happens first; the
/// transport budget is then applied to the longest edge. `(0, 0)` means
/// “canvas unknown” and falls back to 16:9, matching the legacy helper.
pub(crate) fn preview_size(geometry: &SequenceGeometry, settings: &PreviewSettings) -> (u32, u32) {
    let (sequence_width, sequence_height) = if geometry.width() == 0 || geometry.height() == 0 {
        (16, 9)
    } else {
        (geometry.width(), geometry.height())
    };
    let scale = settings.quality().scale();
    let mut width = ((sequence_width as f64 * scale).round() as u32).max(1);
    let mut height = ((sequence_height as f64 * scale).round() as u32).max(1);
    let longest = width.max(height);
    if longest > settings.max_edge() {
        let budget_scale = settings.max_edge() as f64 / longest as f64;
        width = ((width as f64 * budget_scale).round() as u32).max(1);
        height = ((height as f64 * budget_scale).round() as u32).max(1);
    }
    (width, height)
}

/// Viewport rectangle for presentation-layer fitting.
///
/// The renderer owns sequence/crop/scale/transform decisions. The monitor only
/// needs this final fit: scale the preview source uniformly and center it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContainedRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl ContainedRect {
    pub fn x(&self) -> f64 {
        self.x
    }

    pub fn y(&self) -> f64 {
        self.y
    }

    pub fn width(&self) -> f64 {
        self.width
    }

    pub fn height(&self) -> f64 {
        self.height
    }
}

/// Fit a preview source inside a monitor viewport while preserving aspect
/// ratio. Returns `None` for a degenerate source or viewport.
pub fn contain_size(
    source_width: u32,
    source_height: u32,
    viewport_width: u32,
    viewport_height: u32,
) -> Option<ContainedRect> {
    if source_width == 0 || source_height == 0 || viewport_width == 0 || viewport_height == 0 {
        return None;
    }
    let scale = (viewport_width as f64 / source_width as f64)
        .min(viewport_height as f64 / source_height as f64);
    let width = source_width as f64 * scale;
    let height = source_height as f64 * scale;
    Some(ContainedRect {
        x: (viewport_width as f64 - width) / 2.0,
        y: (viewport_height as f64 - height) / 2.0,
        width,
        height,
    })
}

/// Frame budget for a nominal playback rate: 33.3 ms at 30 fps, 16.7 ms at 60
/// fps. The renderer may finish slower, but this is the deadline playback uses
/// to decide whether it missed its presentation window.
pub(crate) fn frame_deadline(fps: f64) -> Duration {
    Duration::from_secs_f64(1.0 / fps.clamp(1.0, 120.0))
}

/// True when rendering started at `start` has already missed `fps`’s frame
/// budget.
pub(crate) fn deadline_exceeded(start: Instant, fps: f64) -> bool {
    start.elapsed() >= frame_deadline(fps)
}

/// How many frames the render target leads the scheduler's desired frame by
/// (PR2 Stage B).
///
/// `lead_us` is the measured pipeline delay: render EMA + sink EMA + the
/// present slack the monitor adds. Pixels paint AFTER they render, so the
/// monitor trails audio by exactly this much; leading the render target by it
/// is what puts the presented frame back on the playhead.
///
/// Two rules make the lead safe rather than optimistic:
///
/// * **Quantized DOWN to whole frames.** The lead target must remain a frame
///   identity — a fractional lead would ask for a position that is not a frame
///   boundary, which no cache key or source seek can name.
/// * **Collapsed while starved.** After an underrun, `collapsed` is true and
///   the lead is 0: the decoder has not produced the leaded positions yet, so
///   asking for them guarantees a permanent hold (frozen picture) instead of a
///   stutter. The lead re-arms only once a leaded target is actually served.
///   Trailing audio by a frame or two is strictly better than freezing.
pub(crate) fn lead_frames_for(lead_us: f64, fps: f64, collapsed: bool, max_frames: u64) -> u64 {
    if collapsed || lead_us <= 0.0 {
        return 0;
    }
    let frame_ms = 1000.0 / fps.max(1e-6);
    let whole = (lead_us / (frame_ms * 1000.0)).floor().max(0.0) as u64;
    // The cap belongs HERE, not in the worker: a leaded target more than
    // `max_frames` ahead is never right (it would be a different shot), and
    // the decision must be provable in one place.
    whole.min(max_frames)
}

/// Resolve the frame index the worker should actually render: the desired
/// frame led by `lead_frames`, except near the timeline tail where a leaded
/// target would run past the duration — there the lead is dropped so nothing
/// ever renders past the end.
pub(crate) fn leaded_target_index(
    desired_index: u64,
    lead_frames: u64,
    fps: f64,
    duration_ms: f64,
) -> u64 {
    let target = desired_index.saturating_add(lead_frames);
    if lead_frames == 0 {
        return desired_index;
    }
    let frame_ms = 1000.0 / fps.max(1e-6);
    if frame_ms > 0.0 && crate::compute_time_for_frame(target, fps) + frame_ms > duration_ms {
        desired_index
    } else {
        target
    }
}

/// One preview frame’s staged costs, independent of transport encoding.
///
/// Snapshot acquisition is measured by the worker; scene stages come from the
/// renderer. Keeping these separate identifies whether a miss is input
/// preparation, decoding, effects, compositing, scaling, or presentation.
#[derive(Debug, Clone, Copy, Default)]
pub struct PreviewTiming {
    frame_index: u64,
    snapshot_us: u64,
    project_to_state_us: u64,
    eval_us: u64,
    decode_us: u64,
    effects_us: u64,
    /// Clips the evaluator produced (visible or not). Zero with no content.
    evaluated_clips: u32,
    /// Clips the evaluator marked visible at this playhead.
    visible_clips: u32,
    /// Clips that reached a compositing branch.
    rendered_clips: u32,
    composite_us: u64,
    grading_us: u64,
    scale_us: u64,
    /// Transition-node span (GPU path). Split out because the transition
    /// overlap is where multi-hundred-ms frames concentrate: a single
    /// `comp=` number cannot tell "blend shader slow" from "one media leg
    /// starved the overlap".
    transition_us: u64,
    /// GPU→CPU readback span (GPU path; 0 on CPU). The one cost every GPU
    /// frame pays that no graph node owns.
    readback_us: u64,
    /// Desired-frame publish → worker pickup delay, measured by the worker.
    /// Answers "the frame was slow, or it was delayed behind another
    /// request": a large queue with a small total is scheduler contention,
    /// not render cost.
    queue_us: u64,
    /// End-to-end wall time of `render_frame_cancellable` (Phase 0).
    ///
    /// The stage counters above are the parts; this is the whole. Without it a
    /// frame-budget verdict has to be reconstructed by summing stages, which
    /// silently drops everything that is not a stage (frame construction,
    /// `collect_skipped`, the `RenderedFrame` move). The number to compare
    /// against `frame_deadline(fps)` is this one.
    frame_total_us: u64,
    /// Which renderer produced this frame's pixels: the CPU
    /// `TimelineRenderer` or the GPU `RenderPipeline`. Reported as
    /// `path=cpu|gpu` so GPU execution is checkable per frame rather than
    /// inferred from an adapter probe or an init log.
    backend: PreviewBackend,
    /// Width the scene was actually RASTERIZED at.
    ///
    /// NOT the delivered size. The renderer lays the scene out on the project's
    /// canvas (`state.width × state.height`) and only then downsamples to the
    /// preview edge, so a 640×360 monitor can be costing a 1920×1080 raster —
    /// nine times the pixels the delivered frame suggests. Reporting both is the
    /// only way a "the preview is tiny, why is it slow" question has an answer.
    internal_width: u32,
    /// Height the scene was actually rasterized at (see `internal_width`).
    internal_height: u32,
    /// Width actually delivered to the monitor.
    output_width: u32,
    /// Height actually delivered to the monitor.
    output_height: u32,
    dropped: bool,
}

impl PreviewTiming {
    pub(crate) fn for_render(
        frame_index: u64,
        snapshot_us: u64,
        stages: SceneStageTimings,
        dropped: bool,
    ) -> Self {
        Self {
            frame_index,
            snapshot_us,
            project_to_state_us: stages.project_to_state_us,
            eval_us: stages.eval_us,
            decode_us: stages.raster.media_fetch_us,
            effects_us: stages.raster.effects_us,
            evaluated_clips: stages.raster.evaluated_clips,
            visible_clips: stages.raster.visible_clips,
            rendered_clips: stages.raster.rendered_clips,
            composite_us: stages.raster.composite_us,
            grading_us: stages.raster.grading_us,
            scale_us: stages.scale_us,
            transition_us: stages.raster.transition_us,
            readback_us: stages.raster.readback_us,
            queue_us: 0,
            frame_total_us: 0,
            backend: stages.backend,
            internal_width: stages.internal_width,
            internal_height: stages.internal_height,
            output_width: 0,
            output_height: 0,
            dropped,
        }
    }

    pub(crate) fn frame_index(&self) -> u64 {
        self.frame_index
    }

    /// Backend that produced this frame's pixels (`path=cpu|gpu`).
    pub(crate) fn backend(&self) -> PreviewBackend {
        self.backend
    }

    /// End-to-end wall time of the render pass (µs). The render worker feeds
    /// it into the latency lead, so it needs a getter, not just the report row.
    pub(crate) fn frame_total_us(&self) -> u64 {
        self.frame_total_us
    }

    /// The part of this frame's cost that a SMALLER RASTER would actually
    /// make cheaper.
    ///
    /// INCLUDED (per-pixel work at the raster resolution):
    ///   - `effects_us`    — per-pixel effect work
    ///   - `composite_us`  — per-pixel compositing
    ///   - `grading_us`    — full-frame grading pass
    ///   - `transition_us` — per-pixel blend
    ///   - `readback_us`   — GPU→CPU copy of the composited frame (bytes scale
    ///                       with pixel count)
    ///   - `scale_us`      — the output scale
    ///
    /// EXCLUDED, and why:
    ///   - `decode_us` — the provider fetch plus the SOURCE decode. Its cost
    ///     is bound by the SOURCE resolution, not by the preview's raster
    ///     size, so shrinking the preview does not make the decoder faster.
    ///     (On the GPU path the Media node also contains the texture upload,
    ///     which IS resolution-sensitive — but that share is not separable
    ///     from the fetch with the timings available today, so the stage is
    ///     treated as NOT PROVABLY resolution-sensitive and must not drive a
    ///     resolution change. Treat it as UNKNOWN and gather attribution
    ///     rather than assuming resolution is the remedy.)
    ///   - `snapshot_us`, `eval_us`, `queue_us` — evaluation and scheduling,
    ///     not pixel work.
    ///   - the `other_us` remainder — graph construction, per-node dispatch
    ///     and loop overhead: fixed per frame.
    ///
    /// The quality governor uses this to decide whether reducing the raster
    /// can help at all. A frame that overruns purely on fixed overhead must
    /// NOT step the resolution down: there is nothing to recover.
    pub(crate) fn resolution_sensitive_us(&self) -> u64 {
        self.effects_us
            .saturating_add(self.composite_us)
            .saturating_add(self.grading_us)
            .saturating_add(self.transition_us)
            .saturating_add(self.readback_us)
            .saturating_add(self.scale_us)
    }

    pub(crate) fn dropped(&self) -> bool {
        self.dropped
    }

    /// Visibility accounting for black-frame diagnosis: how many clips the
    /// evaluator produced, marked visible, and composited.
    pub(crate) fn clip_coverage(&self) -> (u32, u32, u32) {
        (
            self.evaluated_clips,
            self.visible_clips,
            self.rendered_clips,
        )
    }

    /// One-line stage breakdown for the terminal (`[NATIVE-PREVIEW][RENDER]`
    /// summary). Milliseconds with one decimal; raster geometry included so a
    /// "tiny preview, why slow" question answers itself. `extra_us` covers
    /// stages the caller measured outside this struct (e.g. PNG encode).
    pub(crate) fn stage_summary(&self, extra_us: u64, extra_label: &'static str) -> String {
        let ms = |us: u64| format!("{:.1}", us as f64 / 1000.0);
        format!(
            "total={}ms queue={}ms snap={}ms eval={}ms decode={}ms fx={}ms trans={}ms comp={}ms grade={}ms readback={}ms scale={}ms {}={}ms raster={}x{} out={}x{} clips={}/{}/{} path={}",
            ms(self.frame_total_us),
            ms(self.queue_us),
            ms(self.snapshot_us),
            ms(self.eval_us),
            ms(self.decode_us),
            ms(self.effects_us),
            ms(self.transition_us),
            ms(self.composite_us),
            ms(self.grading_us),
            ms(self.readback_us),
            ms(self.scale_us),
            extra_label,
            ms(extra_us),
            self.internal_width,
            self.internal_height,
            self.output_width,
            self.output_height,
            self.evaluated_clips,
            self.visible_clips,
            self.rendered_clips,
            self.backend.as_str(),
        )
    }

    pub(crate) fn with_snapshot_us(mut self, snapshot_us: u64) -> Self {
        self.snapshot_us = snapshot_us;
        self
    }

    /// Attach the measured end-to-end wall time of the render pass.
    pub(crate) fn with_frame_total_us(mut self, frame_total_us: u64) -> Self {
        self.frame_total_us = frame_total_us;
        self
    }

    /// Attach the desired-publish → worker-pickup delay (queue contention,
    /// not render cost).
    pub(crate) fn with_queue_us(mut self, queue_us: u64) -> Self {
        self.queue_us = queue_us;
        self
    }

    /// Attach the delivered frame's dimensions, so a snapshot can show the
    /// rasterized size and the delivered size side by side.
    pub(crate) fn with_output_size(mut self, width: u32, height: u32) -> Self {
        self.output_width = width;
        self.output_height = height;
        self
    }

    // ── The performance-report view ───────────────────────────────────────
    //
    // ONE place names the stages, so the performance report and the terminal
    // line can never disagree about which number is "the decode time".

    /// The per-stage times, in the canonical `ner-protocol::perf` stage order.
    pub(crate) fn perf_stage_times(&self) -> [(&'static str, u64); 9] {
        [
            ("snapshot", self.snapshot_us),
            ("evaluation", self.eval_us),
            ("decode", self.decode_us),
            ("effect", self.effects_us),
            ("transition", self.transition_us),
            ("composite", self.composite_us),
            ("grade", self.grading_us),
            ("readback", self.readback_us),
            ("scale", self.scale_us),
        ]
    }

    /// Desired-publish → worker-pickup delay (scheduler contention, not render
    /// cost).
    pub(crate) fn queue_us(&self) -> u64 {
        self.queue_us
    }

    /// The raster the scene was actually rendered at.
    pub(crate) fn internal_width(&self) -> u32 {
        self.internal_width
    }

    /// The raster the scene was actually rendered at.
    pub(crate) fn internal_height(&self) -> u32 {
        self.internal_height
    }

    /// The size the frame was delivered at.
    pub(crate) fn output_width(&self) -> u32 {
        self.output_width
    }

    /// The size the frame was delivered at.
    pub(crate) fn output_height(&self) -> u32 {
        self.output_height
    }

    /// Perf-counter samples for this frame. The caller owns aggregation and
    /// presentation; this only names each render stage once.
    ///
    /// The geometry rows are gauges, not durations: they share the map because
    /// one snapshot should carry the whole frame story, and a caller comparing
    /// `render.frame.total.p95` against a budget needs the raster size that
    /// budget was spent on.
    pub(crate) fn counter_samples(&self) -> [(&'static str, u64); 17] {
        [
            ("render.scene.snapshot", self.snapshot_us),
            ("render.scene.project-to-state", self.project_to_state_us),
            ("render.scene.eval", self.eval_us),
            ("render.scene.decode", self.decode_us),
            ("render.scene.effects", self.effects_us),
            ("render.scene.transition", self.transition_us),
            ("render.scene.composite", self.composite_us),
            ("render.scene.grading", self.grading_us),
            ("render.scene.readback", self.readback_us),
            ("render.scene.scale", self.scale_us),
            ("render.frame.queue", self.queue_us),
            ("render.frame.total", self.frame_total_us),
            ("render.raster.width", self.internal_width as u64),
            ("render.raster.height", self.internal_height as u64),
            (
                "render.raster.pixels",
                self.internal_width as u64 * self.internal_height as u64,
            ),
            ("render.output.width", self.output_width as u64),
            (
                "render.output.pixels",
                self.output_width as u64 * self.output_height as u64,
            ),
        ]
    }
}

/// Whether the preview worker should render or park.
///
/// This makes the run condition explicit instead of spreading
/// `enabled && playing` checks through worker code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewRunState {
    Playing,
    Parked,
}

impl PreviewRunState {
    pub(crate) fn from_parts(enabled: bool, playing: bool) -> Self {
        if enabled && playing {
            Self::Playing
        } else {
            Self::Parked
        }
    }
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
    /// helper so callers can pass both into the `FrameCache` API. The raster
    /// size travels explicitly: a Half live frame and a Full still at the
    /// same output size are different pixels and must key different entries.
    pub fn to_cache_key(self, _fps: f64, raster_width: u32, raster_height: u32) -> FrameKey {
        FrameKey::new(self.frame_index as i64, self.width, self.height)
            .with_raster(raster_width, raster_height)
    }
}

// ---------------------------------------------------------------------------
// Frame scheduler
// ---------------------------------------------------------------------------

/// Lock-free newest-frame-wins target.
///
/// Both the playback clock and the render loop touch this. The render worker
/// samples the latest index before each render pass and delivers the newest
/// completed frame; superseded frames are coalesced by the newest-wins
/// preview ring (which only drops a frame a newer one replaces), never by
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
// Bounded preview ring
// ---------------------------------------------------------------------------

/// Default number of completed-frame slots.
///
/// Four slots cover the blueprint’s READY/RENDERING/FREE lifecycle with one
/// spare: the renderer can publish while presentation consumes the newest
/// frame and obsolete frames wait to be coalesced. The ring never grows.
const DEFAULT_PREVIEW_RING_CAPACITY: usize = 4;
/// Hard upper bound for the ring. Preview RGBA is `width × height × 4` bytes,
/// so even this small bound needs an explicit ceiling.
const MAX_PREVIEW_RING_CAPACITY: usize = 8;

/// Which pixel representation a ring slot carries.
///
/// Fresh renders carry RGBA for a future zero-copy/shared presentation plane.
/// Cache-hit frames may carry already-encoded PNG bytes for the compatibility
/// PNG fallback; those frames must never be mistaken for raw pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewPixelSource {
    Rgba,
    EncodedPng,
}

/// Control-plane identity for one completed frame.
///
/// The scheduler/transport owns these values; the ring only preserves them
/// alongside the pixels so presentation can synchronize without asking React
/// or re-reading the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameControl {
    sequence: u64,
    timestamp_us: i64,
    generation: u64,
    revision: u64,
}

impl FrameControl {
    pub fn new(sequence: u64, timestamp_us: i64, generation: u64, revision: u64) -> Self {
        Self {
            sequence,
            timestamp_us,
            generation,
            revision,
        }
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    pub fn timestamp_us(&self) -> i64 {
        self.timestamp_us
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
}

/// Pixel-plane descriptor for a published frame.
///
/// A future presentation bridge can transfer this small metadata record while
/// pixels stay in the ring/shared surface. `slot` identifies the ring slot the
/// frame occupies until the consumer releases it.
///
/// `received_at` is the MONOTONIC instant the frame entered the presentation
/// queue (the ring). It travels WITH the frame, so a coalesced or queued frame
/// can never be attributed another frame's timestamp: the value is a property
/// of this frame, not of "the frame currently being presented".
///
/// WHY A MONOTONIC INSTANT AND NOT THE MEDIA TIMESTAMP
/// ----------------------------------------------------
/// `timestamp_us` is the frame's position in the MEDIA timeline. Subtracting
/// it from a wall clock mixes two unrelated clock domains: media time starts
/// at the clip, monotonic time starts at process boot, so the difference
/// reads as app uptime and grows with neither latency nor age. `Instant` is
/// process-wide monotonic, so `presented_at - received_at` is a real
/// interval between two events on the same frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameDescriptor {
    sequence: u64,
    ring_sequence: u64,
    frame_index: u64,
    timestamp_us: i64,
    width: u32,
    height: u32,
    stride: u32,
    generation: u64,
    revision: u64,
    pixel_source: PreviewPixelSource,
    slot: u32,
    received_at: std::time::Instant,
}

impl FrameDescriptor {
    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    pub fn ring_sequence(&self) -> u64 {
        self.ring_sequence
    }

    pub fn frame_index(&self) -> u64 {
        self.frame_index
    }

    pub fn timestamp_us(&self) -> i64 {
        self.timestamp_us
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn stride(&self) -> u32 {
        self.stride
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn pixel_source(&self) -> PreviewPixelSource {
        self.pixel_source
    }

    pub fn slot(&self) -> u32 {
        self.slot
    }

    /// The monotonic instant this frame entered the presentation queue.
    ///
    /// Travels with the frame so the presentation path can measure THIS
    /// frame's age (receipt → presentation) without ever borrowing another
    /// frame's timestamp. See the struct docs for why the media timestamp
    /// cannot be used for this.
    pub fn received_at(&self) -> std::time::Instant {
        self.received_at
    }
}

/// Typed failure for a frame that cannot enter the ring.
///
/// The ring has fixed capacity and fixed pixel contracts; invalid input is
/// rejected instead of growing memory or poisoning presentation.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewRingError {
    #[error("preview frame has invalid dimensions {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
    #[error("preview RGBA length {actual} does not match {width}x{height}")]
    InvalidPixels {
        width: u32,
        height: u32,
        actual: usize,
    },
    #[error("no preview ring slot is available")]
    NoFreeSlot,
    /// The frame's transport generation is older than the newest generation
    /// already published: a superseded render reached the final publication
    /// step (e.g. it passed an earlier currency check, then a seek bumped
    /// the generation before it finished). Rejected so an obsolete frame can
    /// never overwrite a newer seek or transition frame at presentation.
    #[error("preview frame generation {generation} is stale (newest published is {current})")]
    StaleGeneration { generation: u64, current: u64 },
    /// The frame's content revision is older than the newest revision already
    /// published WITHIN THE SAME generation: an edit moved the snapshot
    /// revision without a generation change (the era named by
    /// `cache_insert_is_current_rejects_frames_of_a_past_era`), a pre-edit
    /// render finished after the post-edit frame published. Presentation
    /// takes the newest ready frame with no further identity gate, so this
    /// straggler must never become newest.
    #[error("preview frame revision {revision} is stale (newest published is {current})")]
    StaleRevision { revision: u64, current: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PreviewSlotState {
    Free,
    Ready,
    Consumed,
}

struct PreviewSlot {
    state: PreviewSlotState,
    frame: Option<RenderedFrame>,
    descriptor: Option<FrameDescriptor>,
}

struct RingInner {
    slots: Vec<PreviewSlot>,
    ready: VecDeque<usize>,
    /// Newest transport generation published so far. Frames from an older
    /// generation are rejected at publish (see `StaleGeneration`): the
    /// pre-publish currency check and the actual publish are two separate
    /// steps, and a seek between them must not let the older frame through.
    newest_generation: u64,
    /// Newest content revision published within `newest_generation`.
    /// Same-generation frames from an earlier revision are rejected at
    /// publish (see `StaleRevision`) so pre-edit pixels can never displace
    /// post-edit pixels at presentation.
    newest_revision: u64,
}

/// Bounded newest-wins ring between the render worker and presentation.
///
/// The renderer publishes completed frames; the consumer always takes the
/// newest ready frame. Older ready frames are coalesced rather than queued,
/// so a slow presentation path lowers the delivered frame rate instead of
/// accumulating latency. Capacity is fixed at construction.
///
/// Explicit slot lifecycle:
///
/// `publish` → `READY` → `take_latest*` → `CONSUMED` → `release` → `FREE`
pub struct PreviewRing {
    inner: Mutex<RingInner>,
    cvar: Condvar,
    capacity: usize,
    published: AtomicU64,
    dropped: AtomicU64,
}

impl PreviewRing {
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_PREVIEW_RING_CAPACITY)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        let capacity = capacity.clamp(1, MAX_PREVIEW_RING_CAPACITY);
        Self {
            inner: Mutex::new(RingInner {
                slots: (0..capacity)
                    .map(|_| PreviewSlot {
                        state: PreviewSlotState::Free,
                        frame: None,
                        descriptor: None,
                    })
                    .collect(),
                ready: VecDeque::with_capacity(capacity),
                newest_generation: 0,
                newest_revision: 0,
            }),
            cvar: Condvar::new(),
            capacity,
            published: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Frames currently waiting for consumption. Newest-wins consumption
    /// normally keeps this at zero or one; a larger value means presentation
    /// is behind rendering.
    pub fn ready_len(&self) -> usize {
        self.inner.lock().ready.len()
    }

    /// Completed frames ever published, including coalesced ones.
    pub fn published_count(&self) -> u64 {
        self.published.load(Ordering::Relaxed)
    }

    /// Published frames discarded before consumption, either by ring
    /// backpressure or by newest-wins consumption.
    pub fn dropped_count(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Publish a completed frame and return its pixel-plane descriptor.
    ///
    /// RGBA frames are validated against their dimensions. Cache-hit frames
    /// carrying `encoded_png` keep the PNG-fallback contract and carry no RGBA
    /// stride. When every slot is occupied, the oldest ready frame is evicted;
    /// the consumer therefore always sees the newest completed frame.
    pub fn publish(
        &self,
        frame: RenderedFrame,
        control: FrameControl,
    ) -> Result<FrameDescriptor, PreviewRingError> {
        let pixel_source = if frame.encoded_png.is_some() {
            PreviewPixelSource::EncodedPng
        } else {
            PreviewPixelSource::Rgba
        };
        let stride = match pixel_source {
            PreviewPixelSource::EncodedPng => 0,
            PreviewPixelSource::Rgba => {
                if frame.width == 0 || frame.height == 0 {
                    return Err(PreviewRingError::InvalidDimensions {
                        width: frame.width,
                        height: frame.height,
                    });
                }
                let expected = (frame.width as usize)
                    .checked_mul(frame.height as usize)
                    .and_then(|pixels| pixels.checked_mul(4))
                    .ok_or(PreviewRingError::InvalidDimensions {
                        width: frame.width,
                        height: frame.height,
                    })?;
                if frame.rgba.len() != expected {
                    return Err(PreviewRingError::InvalidPixels {
                        width: frame.width,
                        height: frame.height,
                        actual: frame.rgba.len(),
                    });
                }
                frame
                    .width
                    .checked_mul(4)
                    .ok_or(PreviewRingError::InvalidDimensions {
                        width: frame.width,
                        height: frame.height,
                    })?
            }
        };

        let descriptor = {
            let mut inner = self.inner.lock();
            // Final publication gate: generation AND request identity are
            // checked here, at the last step before a frame becomes
            // presentable — not just at the earlier pre-publish check. A
            // render that was current when it started but superseded while
            // in flight (seek/transition bumped the generation mid-render)
            // is dropped instead of overwriting the newer frame.
            // Same-generation frames always pass: steady playback holds the
            // generation constant, so this gate is a no-op outside seeks.
            let frame_generation = control.generation();
            if frame_generation < inner.newest_generation {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                tracing::debug!(
                    target: "native_preview",
                    stale_generation = frame_generation,
                    newest_generation = inner.newest_generation,
                    dropped = self.dropped_count(),
                    "preview_ring.publish-stale-generation-dropped",
                );
                return Err(PreviewRingError::StaleGeneration {
                    generation: frame_generation,
                    current: inner.newest_generation,
                });
            }
            let new_era = frame_generation > inner.newest_generation;
            if new_era {
                inner.newest_generation = frame_generation;
            }
            // Content fence WITHIN the era: a render of pre-edit pixels that
            // finished after a newer-revision frame already published (the
            // revision moved while the generation did not — the exact case
            // `cache_insert_is_current_rejects_frames_of_a_past_era` names)
            // must not become the newest ready frame. `take_latest` serves
            // whatever is newest with no further identity gate, so without
            // this the presentation path alone could show pre-edit pixels
            // while the caches and the preroll arm correctly refuse them.
            // A NEW generation (seek/play/pause boundary) supersedes
            // regardless of revision, so the fence applies within an era.
            let frame_revision = control.revision();
            if !new_era && frame_revision < inner.newest_revision {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                tracing::debug!(
                    target: "native_preview",
                    stale_revision = frame_revision,
                    newest_revision = inner.newest_revision,
                    dropped = self.dropped_count(),
                    "preview_ring.publish-stale-revision-dropped",
                );
                return Err(PreviewRingError::StaleRevision {
                    revision: frame_revision,
                    current: inner.newest_revision,
                });
            }
            if frame_revision > inner.newest_revision {
                inner.newest_revision = frame_revision;
            }
            let ring_sequence = self.published.fetch_add(1, Ordering::Relaxed);
            let slot = self.acquire_slot(&mut inner)?;
            let slot_id = u32::try_from(slot).map_err(|_| PreviewRingError::NoFreeSlot)?;
            let descriptor = FrameDescriptor {
                sequence: control.sequence(),
                ring_sequence,
                frame_index: frame.key.frame_index,
                timestamp_us: control.timestamp_us(),
                width: frame.width,
                height: frame.height,
                stride,
                generation: control.generation(),
                revision: control.revision(),
                pixel_source,
                slot: slot_id,
                // The frame ENTERS the presentation queue here. This stamp
                // travels with the frame so the sink can measure THIS frame's
                // age (receipt → presentation) in one monotonic clock domain.
                received_at: std::time::Instant::now(),
            };
            inner.slots[slot].state = PreviewSlotState::Ready;
            inner.slots[slot].frame = Some(frame);
            inner.slots[slot].descriptor = Some(descriptor);
            inner.ready.push_back(slot);
            tracing::debug!(
                target: "native_preview",
                published_frame = descriptor.frame_index,
                timestamp_us = descriptor.timestamp_us,
                slot = descriptor.slot,
                pixel_source = ?descriptor.pixel_source,
                ready = inner.ready.len(),
                dropped = self.dropped_count(),
                "preview_ring.publish",
            );
            descriptor
        };
        self.cvar.notify_one();
        Ok(descriptor)
    }

    /// Non-destructive peek at the NEWEST ready frame's descriptor.
    ///
    /// The preroll gate must answer "is there a renderable frame of the
    /// current identity in the ring?" without consuming it: the delivery
    /// worker is the only consumer by contract, and a preroll that took the
    /// frame would steal the very pixels it was waiting for. Slots are not
    /// touched; a later `take_latest` behaves exactly as if the peek had
    /// never happened.
    pub fn newest_ready_descriptor(&self) -> Option<FrameDescriptor> {
        let inner = self.inner.lock();
        let slot = *inner.ready.back()?;
        inner.slots[slot].descriptor.clone()
    }

    /// Take the newest ready frame, coalescing older ones. Returns the frame,
    /// its descriptor, and the number of older ready frames discarded.
    pub fn take_latest(&self) -> Option<(RenderedFrame, FrameDescriptor, u64)> {
        let mut inner = self.inner.lock();
        let newest = inner.ready.pop_back()?;
        let skipped = inner.ready.len() as u64;
        while let Some(obsolete) = inner.ready.pop_front() {
            inner.slots[obsolete].state = PreviewSlotState::Free;
            inner.slots[obsolete].frame = None;
            inner.slots[obsolete].descriptor = None;
        }
        if skipped > 0 {
            self.dropped.fetch_add(skipped, Ordering::Relaxed);
        }
        let slot = &mut inner.slots[newest];
        slot.state = PreviewSlotState::Consumed;
        let frame = slot.frame.take().expect("ready slot holds a frame");
        let descriptor = slot
            .descriptor
            .take()
            .expect("ready slot holds a descriptor");
        Some((frame, descriptor, skipped))
    }

    /// Block until a frame is available, then take the newest ready frame.
    /// Never spins: the thread parks inside the condvar until `publish` wakes
    /// it. Spurious wakeups re-check the queue under the same lock.
    pub fn take_latest_blocking(&self) -> (RenderedFrame, FrameDescriptor, u64) {
        let mut inner = self.inner.lock();
        while inner.ready.is_empty() {
            self.cvar.wait(&mut inner);
        }
        let newest = inner.ready.pop_back().expect("ready queue is nonempty");
        let skipped = inner.ready.len() as u64;
        while let Some(obsolete) = inner.ready.pop_front() {
            inner.slots[obsolete].state = PreviewSlotState::Free;
            inner.slots[obsolete].frame = None;
            inner.slots[obsolete].descriptor = None;
        }
        if skipped > 0 {
            self.dropped.fetch_add(skipped, Ordering::Relaxed);
        }
        let slot = &mut inner.slots[newest];
        slot.state = PreviewSlotState::Consumed;
        let frame = slot.frame.take().expect("ready slot holds a frame");
        let descriptor = slot
            .descriptor
            .take()
            .expect("ready slot holds a descriptor");
        (frame, descriptor, skipped)
    }

    /// Take the newest ready frame and immediately release its slot. This is
    /// the compatibility path for consumers that copy pixels out synchronously.
    pub fn take_frame(&self) -> Option<RenderedFrame> {
        let (frame, descriptor, _) = self.take_latest()?;
        self.release(descriptor.slot());
        Some(frame)
    }

    /// Block until a frame is available, take the newest, and release its slot.
    pub fn take_frame_blocking(&self) -> RenderedFrame {
        let (frame, descriptor, _) = self.take_latest_blocking();
        self.release(descriptor.slot());
        frame
    }

    /// Release a consumed slot. Returns `false` for an unknown slot or a slot
    /// that was not consumed, so a double release cannot silently corrupt the
    /// ring.
    pub fn release(&self, slot: u32) -> bool {
        let Ok(index) = usize::try_from(slot) else {
            return false;
        };
        let mut inner = self.inner.lock();
        let Some(entry) = inner.slots.get_mut(index) else {
            return false;
        };
        if entry.state != PreviewSlotState::Consumed {
            return false;
        }
        entry.state = PreviewSlotState::Free;
        true
    }

    fn acquire_slot(&self, inner: &mut RingInner) -> Result<usize, PreviewRingError> {
        if let Some(slot) = inner
            .slots
            .iter()
            .position(|entry| entry.state == PreviewSlotState::Free)
        {
            return Ok(slot);
        }
        let Some(oldest) = inner.ready.pop_front() else {
            return Err(PreviewRingError::NoFreeSlot);
        };
        inner.slots[oldest].state = PreviewSlotState::Free;
        inner.slots[oldest].frame = None;
        inner.slots[oldest].descriptor = None;
        self.dropped.fetch_add(1, Ordering::Relaxed);
        Ok(oldest)
    }
}

impl Default for PreviewRing {
    fn default() -> Self {
        Self::new()
    }
}

/// PREROLL READINESS DECISION.
///
/// True exactly when the delivery ring holds a published frame whose identity
/// is the one a play is about to start on:
///
/// * `generation` — the frame was rendered for the transport state the play
///   asserts (a seek/pause/project replacement since arming produces frames
///   under a newer generation, which these pixels are not),
/// * `revision` — the frame came from the project content the play starts on
///   (an edit during preroll moves it; the pixels do not),
/// * timestamp within `frame_window_ms` of the start playhead — a frame from a
///   neighboring frame position would show the user content the play does not
///   actually begin with.
///
/// The equality (not ≥) on generation is deliberate: the armed request is
/// fenced to the generation it was bumped to, so any later transition makes
/// the whole request stale and the caller abandons it. The decision is pure
/// over ring state so the preroll loop, the fallback deadline, and the tests
/// all evaluate the same predicate.
pub fn preroll_frame_ready(
    ring: &PreviewRing,
    generation: u64,
    revision: u64,
    time_ms: f64,
    frame_window_ms: f64,
) -> bool {
    let frame_window_us = (frame_window_ms.max(0.0) * 1000.0).round() as i64;
    let target_us = (time_ms.max(0.0) * 1000.0).round() as i64;
    ring.newest_ready_descriptor().is_some_and(|d| {
        d.generation() == generation
            && d.revision() == revision
            && (d.timestamp_us() - target_us).abs() <= frame_window_us
    })
}

// ---------------------------------------------------------------------------
// Delivered-frame tap (Phase 1: pixel readback for analysis consumers)
// ---------------------------------------------------------------------------

/// One delivered preview frame, copied out for analysis.
///
/// Always tightly packed (`stride == width * 4`): the copy that builds this
/// compacts padded rows, so every consumer (scopes, AI vision, eyedropper)
/// reads the identical layout without reimplementing stride math. The frame
/// identity (`sequence`, `timestamp_us`, `generation`, `revision`) is the
/// same identity the monitor presents, which is what makes "the scopes show
/// what the monitor shows" provable instead of plausible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TappedFrame {
    pub sequence: u64,
    pub timestamp_us: i64,
    pub generation: u64,
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub rgba: Vec<u8>,
}

/// Non-destructive tap on the newest DELIVERED preview frame.
///
/// The ring is single-consumer by contract (`publish → READY → take_latest* →
/// CONSUMED → release → FREE`): analysis consumers must never contend for a
/// slot. Instead the delivery worker records a copy here after `take_latest*`
/// and before `release`, and `octavius_preview_readback` serves clones of
/// that copy. Never renders, never blocks on the worker — a lock-only read.
///
/// A tap that was never written (preview never delivered) reads as `None`,
/// never as a fabricated frame.
#[derive(Debug, Default)]
pub struct LastFrameTap {
    inner: Mutex<Option<TappedFrame>>,
}

impl LastFrameTap {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    /// Record a copy of a frame the delivery worker just took. The copy is
    /// compacted to tight packing in the same pass, so this costs one memcpy
    /// per delivered frame — the same price the legacy raster cache already
    /// pays one step earlier in the worker.
    pub fn tap(&self, frame: &RenderedFrame, descriptor: &FrameDescriptor) {
        let width = descriptor.width();
        let height = descriptor.height();
        let stride = descriptor.stride();
        let tight_stride = width.saturating_mul(4);
        let rgba = if stride == tight_stride {
            frame.rgba.clone()
        } else {
            frame
                .rgba
                .chunks(stride.max(1) as usize)
                .take(height as usize)
                .flat_map(|row| row.iter().take(tight_stride as usize).copied())
                .collect()
        };
        *self.inner.lock() = Some(TappedFrame {
            sequence: descriptor.sequence(),
            timestamp_us: descriptor.timestamp_us(),
            generation: descriptor.generation(),
            revision: descriptor.revision(),
            width,
            height,
            stride: tight_stride,
            rgba,
        });
    }

    /// Cheapest consistent snapshot: one clone under one lock hold.
    pub fn snapshot(&self) -> Option<TappedFrame> {
        self.inner.lock().clone()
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
        // ONE lock acquisition for the whole read-modify-write.
        //
        // The previous form took TWO separate locks: a read that computed
        // `next`, then a write that stored it. Two concurrent notifies could
        // therefore read the SAME generation and write the SAME next value,
        // so the counter advanced by 1 instead of 2. A worker that had
        // snapshotted the intermediate generation and was parked on it
        // would never see the counter move again — a LOST WAKEUP, which is
        // the same failure shape as N38: a worker that parks and never
        // wakes, with no log to say why.
        //
        // A single guard is not reentrant, because it is only ever taken
        // once here: the increment happens under the lock and the guard is
        // dropped before `notify_all` (which must not be called while
        // holding it).
        let mut generation = self.generation.lock();
        *generation = (*generation).wrapping_add(1);
        drop(generation);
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

    /// Like [`PreviewWaker::wait_for_change`], but gives up after `timeout`
    /// and returns `false`. A notify that lands first still returns `true`
    /// immediately (the same no-lost-wakeup guarantee).
    ///
    /// The snapshot rebuilder needs a deadline, not just an edge: an
    /// incomplete snapshot is retried only when [`SNAPSHOT_RETRY_INTERVAL`]
    /// elapses, and no notify ever arrives for that deadline — a pure
    /// `wait_for_change` would park straight through it and the retry would
    /// never happen.
    pub fn wait_for_change_timeout(&self, last: u64, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut generation = self.generation.lock();
        while *generation == last {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            // `wait_for` re-acquires the same guard in place; it only
            // reports whether the deadline elapsed, so the loop re-checks
            // the generation itself (spurious/early wakes just recompute
            // the remaining time).
            self.cvar.wait_for(&mut generation, deadline - now);
        }
        true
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
/// boundary (the presentation sink decides the wire shape).
///
/// A frame carries exactly one pixel representation: RGBA, freshly rendered
/// or served from the raster cache. `encoded_png` may carry already-encoded
/// PNG bytes for the compatibility fallback; those frames must never be
/// mistaken for raw pixels. The two are never mixed — stuffing PNG bytes
/// into `rgba` would poison the frame cache if a sink ever re-encoded them.
#[derive(Debug, Clone)]
pub struct RenderedFrame {
    pub key: PreviewFrameKey,
    pub time_ms: f64,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// PNG bytes already produced for this key (fallback path only). When
    /// `Some`, the PNG sink must use these bytes directly and must NOT run
    /// `rgba` through the PNG encoder.
    pub encoded_png: Option<Vec<u8>>,
    /// Sorted list of sources the renderer had to skip (mirrors the existing
    /// `PreviewFrame.skipped_sources` for the presentation sink to copy).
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
    /// Whether every required media source was available when this snapshot
    /// was built. A partial snapshot remains servable, but it must not be
    /// mistaken for a complete picture of the current revision.
    pub complete: bool,
    pub project: Arc<Project>,
    /// The project→state conversion, built once here and reused for every frame
    /// this snapshot serves.
    ///
    /// It is a pure function of `project`, so it cannot change while this
    /// snapshot is current — recomputing it per frame redoes identical work
    /// 30-60×/s. [`render_preview_cancellable_with_state`] consumes this
    /// instead of re-deriving it; callers holding a `&Project` rather than a
    /// snapshot use [`octavius_playback::scene::render_preview_cancellable`],
    /// which converts and delegates here.
    ///
    /// Built in `build_snapshot` alongside the used-font-family set, which
    /// already needed it.
    pub state: Arc<octavius_playback::scene::ProjectState>,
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
/// Minimum interval between rebuild attempts for a snapshot whose media set
/// is incomplete. A partial result must be retried without turning every
/// render-loop pass into another full-budget rebuild.
pub const SNAPSHOT_RETRY_INTERVAL: Duration = Duration::from_secs(8);

pub struct SnapshotCache {
    inner: Mutex<Option<Arc<RenderSnapshot>>>,
    /// Monotonic counter incremented by the dispatch listener whenever the
    /// project's render-relevant slices change. The render loop compares
    /// against this to decide whether to rebuild.
    pub revision: AtomicU64,
    last_attempt: Mutex<Option<Instant>>,
}

impl SnapshotCache {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
            revision: AtomicU64::new(0),
            last_attempt: Mutex::new(None),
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
        // Hold the snapshot slot while bumping the revision so a concurrent
        // publish cannot stamp an in-flight build with the new generation.
        let _slot = self.inner.lock();
        self.revision.fetch_add(1, Ordering::Release);
    }

    /// The renderer's current snapshot, or `None` if it has not built one yet.
    /// May be stale (older revision) right after [`SnapshotCache::invalidate`]
    /// until the next successful rebuild publishes.
    pub fn current(&self) -> Option<Arc<RenderSnapshot>> {
        self.inner.lock().clone()
    }

    /// True when a cached snapshot exists, matches the current revision, and
    /// contains the complete media set (no rebuild needed).
    pub fn is_fresh(&self) -> bool {
        let slot = self.inner.lock();
        let revision = self.revision.load(Ordering::Acquire);
        slot.as_ref()
            .is_some_and(|snap| snap.revision == revision && snap.complete)
    }

    /// Whether a rebuild should be attempted now. A missing or stale snapshot
    /// always qualifies. An incomplete snapshot at the current revision
    /// qualifies only after the retry interval, so a persistently slow source
    /// does not consume a full rebuild budget on every render pass.
    pub fn rebuild_due(&self) -> bool {
        let current = self.current();
        let Some(snapshot) = current else {
            return true;
        };
        if snapshot.revision != self.revision.load(Ordering::Acquire) {
            return true;
        }
        if snapshot.complete {
            return false;
        }
        match *self.last_attempt.lock() {
            None => true,
            Some(attempt) => attempt.elapsed() >= SNAPSHOT_RETRY_INTERVAL,
        }
    }

    /// Record that a rebuild attempt has started. Partial snapshots use this
    /// timestamp to pace their next retry.
    pub fn mark_rebuild_attempt(&self) {
        *self.last_attempt.lock() = Some(Instant::now());
    }

    /// Publish a freshly-built snapshot, stamping it with the current
    /// revision so [`SnapshotCache::is_fresh`] recognizes it.
    pub fn publish(&self, snap: RenderSnapshot) {
        self.publish_if_current(snap, self.revision.load(Ordering::Acquire));
    }

    /// Publish only when `expected_revision` is still current. Returns whether
    /// the snapshot was stored. A build that overlapped an invalidation is
    /// discarded instead of being stamped as the newer generation.
    pub fn publish_if_current(&self, mut snap: RenderSnapshot, expected_revision: u64) -> bool {
        let mut slot = self.inner.lock();
        if self.revision.load(Ordering::Acquire) != expected_revision {
            return false;
        }
        snap.revision = expected_revision;
        *slot = Some(Arc::new(snap));
        true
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
    let complete = media_outcome.timed_out_sources().is_empty();
    if !complete {
        tracing::warn!(
            target: "native_preview",
            timed_out = ?media_outcome.timed_out_sources(),
            elapsed_ms = start.elapsed().as_millis() as u64,
            "snapshot.sources.timeout",
        );
    }
    let providers = Arc::new(media_outcome.providers());

    // The project→state conversion. Pure in `project`, so it belongs to the
    // snapshot, not to the frame: this build already needed it for the used
    // font families, and keeping it here is what lets the per-frame render
    // path skip it entirely.
    let state = Arc::new(octavius_playback::scene::project_to_state(&project));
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
        revision: 0, // stamped by SnapshotCache::publish_if_current
        complete,
        project,
        state,
        required_sources,
        providers,
        font_store,
        font_key,
    })
}

// ---------------------------------------------------------------------------
// Rendered-frame construction
// ---------------------------------------------------------------------------

/// The fps the scene pass is evaluated and rasterized at.
///
/// A named seam rather than an inline `snapshot.state.fps` so the rule is
/// testable and cannot be quietly replaced by the caller's transport fps.
/// `RenderSnapshot::state` is built by `project_to_state`, which assigns
/// `state.fps = scene_fps(&project)` — the value the pre-hoist code path
/// computed internally. The transport's fps is a *different* function
/// (`select_fps(&project).clamp(1.0, 120.0)`, see `select_fps_for_frame`) and
/// the two disagree for a root fps `<= 0` or `> 120`.
///
/// Pinned by `scene_fps_is_the_projects_scene_fps_not_the_transport_fps`.
pub(crate) fn scene_fps_for(snapshot: &RenderSnapshot) -> f64 {
    snapshot.state.fps
}

/// Render one frame from a `RenderSnapshot`. The expensive `render_monitor`
/// pass; everything else in the pipeline tries to keep this the only work
/// per frame that touches the renderer.
///
/// Always Full raster: this is the stills path (tests, one-off frames), never
/// the live loop.
pub fn render_frame(
    snapshot: &RenderSnapshot,
    time_ms: f64,
    width: u32,
    height: u32,
    fps: f64,
) -> Result<RenderedFrame, anyhow::Error> {
    let cancel = Arc::new(AtomicBool::new(false));
    // Stills path for tests/one-off frames: one-shot context. Production
    // paused stills (`AppState::render_frame_png`) reuse the dedicated
    // `paused_preview_context` instead; only the live worker holds a
    // persistent context besides that.
    let mut render_ctx = PreviewRenderContext::new();
    render_frame_cancellable(
        &mut render_ctx,
        snapshot,
        time_ms,
        width,
        height,
        fps,
        &cancel,
        PreviewQuality::Full.scale(),
    )?
    .map(|(rendered, _)| rendered)
    .ok_or_else(|| anyhow::anyhow!("preview render unexpectedly observed cancellation"))
}

/// Render one cancellable frame from a `RenderSnapshot`.
///
/// The stage order, pixels, and diagnostics match [`render_frame`]. `Ok(None)`
/// means cancellation was requested while rendering; the caller must drop the
/// partial work and serve the newer request. The returned timing lets the
/// worker attribute a miss to snapshot, decode, effects, compositing, scaling,
/// or presentation instead of reporting only a total.
///
/// `fps` is the TRANSPORT fps (the playback clock's own rate). It is used only
/// to quantize `time_ms` into [`PreviewFrameKey::at_time`], which must agree
/// with the clock's frame numbering for the `FrameCache` lookup to hit. The
/// fps the scene is *evaluated and rasterized* at comes from
/// `snapshot.state.fps` — see the note at the call site below.
///
/// `raster_scale` selects the INTERNAL raster resolution (the transport
/// output size `width`/`height` is unchanged): `1.0` rasterizes at full
/// canvas resolution, `0.5` at half. The worker derives it from the NLE
/// quality policy (`PreviewQuality::for_transport`) plus display need and
/// the frame-rate governor, so callers pass a plain scale rather than a
/// quality enum — export never reaches this function.
//
// Eight explicit params, unchanged in spirit: the worker-owned render context
// rides along so the engine and sized renderer survive across frames, and
// bundling the rest into a struct would churn scrub, stills and tests for no
// pixel or performance gain.
#[allow(clippy::too_many_arguments)]
pub fn render_frame_cancellable(
    render_ctx: &mut PreviewRenderContext,
    snapshot: &RenderSnapshot,
    time_ms: f64,
    width: u32,
    height: u32,
    fps: f64,
    cancel: &Arc<AtomicBool>,
    raster_scale: f64,
) -> Result<Option<(RenderedFrame, PreviewTiming)>, anyhow::Error> {
    // Defensive floor: a zero/negative scale would rasterize 0×0 pixels and
    // fail deep in the scene renderer; below ~0.1 the preview is illegible
    // anyway. The governor already clamps to its own floor above this.
    let raster_scale = raster_scale.clamp(0.1, 1.0);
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
        scene_fps = snapshot.state.fps,
        width = width,
        height = height,
        "render_frame.build",
    );
    // SCENE FPS — the equivalence that must not drift.
    //
    // `project_to_state` assigns `state.fps = scene_fps(&project)`
    // (`octavius_playback::scene::project_to_state`), i.e. the root sequence fps
    // when it is `> 0` and `30.0` otherwise. Before the project→state hoist,
    // this call path passed the PROJECT through to
    // `render_preview_cancellable`, which computed `scene_fps(project)`
    // internally, so the scene was always evaluated at the scene fps.
    //
    // Passing the caller's `fps` here instead would be a silent behaviour
    // change, because the two are NOT the same function: the transport supplies
    // `select_fps(&project).clamp(1.0, 120.0)` (see `select_fps_for_frame`),
    // which clamps where `scene_fps` does not. Root fps `0` or negative would
    // become `1.0` instead of `30.0`, and root fps above `120` would become
    // `120`. Both change `frame_index_at(time_ms, fps)` and therefore animation
    // sampling. Reading the scene fps from the snapshot keeps the hoist honest:
    // the pixels are identical to the pre-hoist path by construction.
    let scene_fps = scene_fps_for(snapshot);
    let Some((rendered, stages)) = render_ctx.render_preview_cancellable_with_state(
        &snapshot.state,
        scene_fps,
        time_ms,
        width,
        height,
        &snapshot.providers,
        &snapshot.font_store,
        cancel,
        raster_scale,
    )?
    else {
        return Ok(None);
    };
    // Backend transition line: emitted once whenever the render path flips
    // (CPU→GPU on the live worker's first frame, GPU→CPU after a fallback),
    // not once per frame. Together with `path=cpu|gpu` on the summary line
    // below this is the evidence a GPU claim rests on: the adapter probe alone
    // proves nothing about which frame rendered where.
    if render_ctx.backend_changed(stages.backend) {
        tracing::info!(
            target: "native_preview",
            path = stages.backend.as_str(),
            policy = render_ctx.gpu_policy().as_str(),
            gpu_init_attempted = render_ctx.gpu_initialization_attempted(),
            gpu_ready = render_ctx.gpu_pipeline_ready(),
            gpu_init_us = ?render_ctx.gpu_init_elapsed_us(),
            "[NATIVE-PREVIEW] render backend path={} policy={} gpu_init_us={:?} gpu_ready={}",
            stages.backend.as_str(),
            render_ctx.gpu_policy().as_str(),
            render_ctx.gpu_init_elapsed_us(),
            render_ctx.gpu_pipeline_ready(),
        );
    }
    // Diagnostic only: wall time of the scene pass (evaluate + rasterize +
    // the provider fetch inside). Pairs with `render_frame.build` above.
    // P0 split events below attribute the same span to its four stages; their
    // sum must match this total within noise.
    tracing::debug!(
        target: "native_preview",
        time_ms = time_ms,
        desired_frame = key.frame_index,
        internal_w = stages.internal_width,
        internal_h = stages.internal_height,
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
    let timing = PreviewTiming::for_render(key.frame_index, 0, stages, false)
        .with_frame_total_us(render_t0.elapsed().as_micros() as u64)
        .with_output_size(rendered.width, rendered.height);
    Ok(Some((
        RenderedFrame {
            key,
            time_ms,
            width: rendered.width,
            height: rendered.height,
            rgba: rendered.rgba,
            encoded_png: None,
            skipped_sources,
        },
        timing,
    )))
}

/// Worker-owned fast-path cache: a compiled plan is valid for exactly one
/// (snapshot revision, raster size). Anything else recompiles — compilation
/// itself never evaluates, it only inspects the snapshot state, so even a
/// recompile is microseconds.
pub struct FastPathCache {
    revision: u64,
    raster_w: u32,
    raster_h: u32,
    plan: Option<octavius_playback::fast_path::FastPathPlan>,
    consecutive_misses: u32,
}

fn queue_fast_path_warm_requests(
    plan: &octavius_playback::fast_path::FastPathPlan,
    target_ms: f64,
    fps: f64,
    duration_ms: f64,
    warm_requests: &octavius_playback::scene::WarmRequestQueue,
) {
    let raw = plan.trim_from + (target_ms - plan.display_from);
    let local_ms = if plan.trim_to > plan.trim_from {
        raw.clamp(plan.trim_from, plan.trim_to)
    } else {
        raw.max(plan.trim_from)
    };
    let frame_duration_ms = 1000.0 / fps.max(1.0);
    // The CLIP-SPECIFIC provider key, not the bare `src`: the key names the
    // decoder CURSOR this clip reads from. Warming the bare `src` would prime
    // the source's PRIMARY cursor — a different cursor when this clip
    // conflicts with another clip of the same file — and leave this clip's own
    // cursor cold.
    let warm_key = if plan.provider_key.is_empty() {
        plan.src.as_str()
    } else {
        plan.provider_key.as_str()
    };
    for step in 0..=3 {
        let source_ms = local_ms + frame_duration_ms * f64::from(step);
        if duration_ms <= 0.0 || source_ms < duration_ms {
            warm_requests.push(warm_key, source_ms);
        }
    }
}

impl FastPathCache {
    /// Empty cache: the plan compiles on the first live tick.
    pub fn new() -> Self {
        Self {
            revision: u64::MAX,
            raster_w: 0,
            raster_h: 0,
            plan: None,
            consecutive_misses: 0,
        }
    }
}

impl Default for FastPathCache {
    fn default() -> Self {
        Self::new()
    }
}

/// One live tick through the fast path. The caller (playing render worker)
/// maps the outcome: `Presented` publishes exactly like a generic render
/// (ring only — never the exact-frame raster cache, the PTS is
/// tolerance-matched), `HoldLast` publishes nothing (the monitor keeps its
/// last texture), `Fallback` runs the generic path.
pub struct FastPresented {
    pub frame: RenderedFrame,
    pub timing: PreviewTiming,
}

pub enum FastTickOutcome {
    Presented(Box<FastPresented>),
    HoldLast,
    Fallback,
}

/// Try one live tick without evaluation or compositing.
///
/// `width`/`height`/`fps` are the transport values the frame key is quantized
/// with (same as the generic path); `raster_w`/`raster_h` select and validate
/// the cached plan. Only the playing worker calls this — scrub, stills and
/// export demand exact frames and stay generic by construction.
#[allow(clippy::too_many_arguments)]
pub fn render_frame_fast(
    cache: &mut FastPathCache,
    snapshot: &RenderSnapshot,
    time_ms: f64,
    width: u32,
    height: u32,
    fps: f64,
    raster_w: u32,
    raster_h: u32,
    cancel: &Arc<AtomicBool>,
    snapshot_us: u64,
    warm_requests: Option<&octavius_playback::scene::WarmRequestQueue>,
) -> FastTickOutcome {
    use octavius_playback::fast_path::{
        compile_fast_plan, render_fast, FastOutcome, FAST_PATH_MAX_MISSES,
    };

    let tick_t0 = Instant::now();
    if cache.revision != snapshot.revision
        || cache.raster_w != raster_w
        || cache.raster_h != raster_h
    {
        cache.revision = snapshot.revision;
        cache.raster_w = raster_w;
        cache.raster_h = raster_h;
        cache.consecutive_misses = 0;
        cache.plan = compile_fast_plan(&snapshot.state, raster_w, raster_h);
        tracing::debug!(
            target: "native_preview",
            revision = snapshot.revision,
            raster_w = raster_w,
            raster_h = raster_h,
            eligible = cache.plan.is_some(),
            "fast_path.plan",
        );
    }
    let Some(plan) = cache.plan.clone() else {
        return FastTickOutcome::Fallback;
    };
    // This path bypasses EvaluationEngine, which normally discovers visible
    // media and feeds the decode warmer. Keep that same prefetch contract for
    // fast-path scenes, including misses: without it a seek/underflow can
    // leave the non-blocking decoder permanently behind while every tick only
    // returns HoldLast.
    if let Some(warm_requests) = warm_requests {
        // The CLIP-SPECIFIC provider first — the key names the decoder CURSOR
        // this clip reads from. The bare `src` is the source's PRIMARY cursor
        // and is a fallback only.
        let provider = snapshot
            .providers
            .get(&plan.provider_key)
            .or_else(|| snapshot.providers.get(&plan.src));
        if let Some(provider) = provider {
            queue_fast_path_warm_requests(
                &plan,
                time_ms,
                fps,
                provider.duration_ms(),
                warm_requests,
            );
        }
    }
    match render_fast(&plan, &snapshot.providers, time_ms, cancel) {
        FastOutcome::Presented {
            width: out_w,
            height: out_h,
            rgba,
        } => {
            cache.consecutive_misses = 0;
            let key = PreviewFrameKey::at_time(time_ms, fps, width, height);
            let stages = octavius_playback::scene::SceneStageTimings {
                internal_width: raster_w,
                internal_height: raster_h,
                ..octavius_playback::scene::SceneStageTimings::default()
            };
            let timing = PreviewTiming::for_render(key.frame_index, 0, stages, false)
                .with_frame_total_us(tick_t0.elapsed().as_micros() as u64)
                .with_output_size(out_w, out_h)
                .with_snapshot_us(snapshot_us);
            tracing::debug!(
                target: "native_preview",
                desired_frame = key.frame_index,
                out_w = out_w,
                out_h = out_h,
                elapsed_us = tick_t0.elapsed().as_micros() as u64,
                "fast_path.presented",
            );
            FastTickOutcome::Presented(Box::new(FastPresented {
                frame: RenderedFrame {
                    key,
                    time_ms,
                    width: out_w,
                    height: out_h,
                    rgba,
                    encoded_png: None,
                    skipped_sources: collect_skipped(snapshot, time_ms),
                },
                timing,
            }))
        }
        FastOutcome::HoldLast => {
            cache.consecutive_misses += 1;
            if cache.consecutive_misses > FAST_PATH_MAX_MISSES {
                // The source is broken, not slow: stop holding forever and
                // let the generic path do its loud failure accounting.
                cache.plan = None;
                tracing::debug!(
                    target: "native_preview",
                    misses = cache.consecutive_misses,
                    "fast_path.dissolved_on_misses",
                );
                return FastTickOutcome::Fallback;
            }
            tracing::debug!(
                target: "native_preview",
                time_ms = time_ms,
                misses = cache.consecutive_misses,
                "fast_path.hold",
            );
            FastTickOutcome::HoldLast
        }
        FastOutcome::Fallback => FastTickOutcome::Fallback,
        FastOutcome::Dissolve => {
            cache.plan = None;
            tracing::debug!(
                target: "native_preview",
                time_ms = time_ms,
                "fast_path.dissolved",
            );
            FastTickOutcome::Fallback
        }
    }
}

/// The "skipped" list is what the delivery worker emits on the wire. We
/// compute it from the snapshot's required sources minus what providers it
/// actually got — anything missing is by definition a clip the renderer
/// silently dropped.
///
/// This is ALSO what the on-demand scrub path (`render_frame_png` in lib.rs)
/// must report: the failure map alone omits sources that timed out before
/// ever being attempted, and a frame missing such a clip with an empty skip
/// list is the false green this diagnostic exists to prevent. Both delivery
/// paths share this one computation so they can never disagree.
pub(crate) fn collect_skipped(snapshot: &RenderSnapshot, time_ms: f64) -> Vec<String> {
    let present: HashSet<&str> = snapshot.providers.keys().map(String::as_str).collect();
    let missing: Vec<String> = snapshot
        .required_sources
        .iter()
        .filter(|src| !present.contains(src.as_str()))
        .cloned()
        .collect();
    // Clips the native renderer cannot paint are valid project content —
    // they load, undo and save — but their frames are transparent. Name them
    // (`unrenderable:<type>:<clip-id>`) instead of letting the monitor go
    // unexplained-black. Mirrors `ner_evaluation::clip_eval`'s refusal set
    // plus transition clips, which have no preview rendering either.
    let unrenderable: Vec<String> = snapshot
        .project
        .clips
        .values()
        .filter(|clip| {
            time_ms >= clip.display.from
                && time_ms < clip.display.to
                && unrenderable_clip_type(&clip.clip_type).is_some()
        })
        .map(|clip| {
            format!(
                "unrenderable:{}:{}",
                unrenderable_clip_type(&clip.clip_type).unwrap_or("unknown"),
                clip.id
            )
        })
        .collect();
    missing.into_iter().chain(unrenderable).collect()
}

/// The wire name of a clip type with no native preview rendering, or `None`
/// when the renderer paints it. Single interpretation shared by the skip
/// list; the refusal itself lives in `ner_evaluation::clip_eval`.
fn unrenderable_clip_type(clip_type: &ClipType) -> Option<&'static str> {
    match clip_type {
        ClipType::MotionGraphic => Some("motion-graphic"),
        ClipType::Overlay => Some("overlay"),
        ClipType::Transition => Some("transition"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Tests — the rendering pipeline is the only safe place to unit-test the
// scheduler + preview ring without spinning up Tauri.
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// ── The resolution-sensitive cost model ────────────────────────────
    ///
    /// The quality governor may only change the raster when a smaller raster
    /// would actually make the frame cheaper. This pins WHICH stages count
    /// as per-pixel work and which do not.
    #[test]
    fn the_resolution_sensitive_cost_is_the_per_pixel_work_only() {
        let mut timing = PreviewTiming {
            frame_index: 1,
            // Per-pixel work: a smaller raster reduces all of these.
            effects_us: 1_000,
            composite_us: 2_000,
            grading_us: 3_000,
            transition_us: 4_000,
            readback_us: 5_000,
            scale_us: 6_000,
            // NOT per-pixel: a smaller raster changes none of these.
            decode_us: 7_000,
            snapshot_us: 8_000,
            eval_us: 9_000,
            queue_us: 10_000,
            frame_total_us: 55_000,
            ..Default::default()
        };
        assert_eq!(
            timing.resolution_sensitive_us(),
            21_000,
            "only the per-pixel stages count as resolution-sensitive"
        );

        // A frame whose cost is ENTIRELY fixed (source decode plus fixed
        // overhead) has NO resolution-sensitive cost at all: shrinking the
        // raster cannot recover any of it.
        timing.effects_us = 0;
        timing.composite_us = 0;
        timing.grading_us = 0;
        timing.transition_us = 0;
        timing.readback_us = 0;
        timing.scale_us = 0;
        assert_eq!(
            timing.resolution_sensitive_us(),
            0,
            "a purely fixed-cost frame must report zero resolution-sensitive cost"
        );
    }

    #[test]
    fn the_source_decode_is_not_counted_as_resolution_sensitive() {
        // The decode's cost is bound by the SOURCE resolution. Lowering the
        // preview's raster does not make ffmpeg decode fewer source pixels,
        // so the decode must not drive a resolution change.
        let timing = PreviewTiming {
            decode_us: 25_000,
            composite_us: 1_000,
            ..Default::default()
        };
        assert_eq!(
            timing.resolution_sensitive_us(),
            1_000,
            "the source decode must not be treated as resolution-sensitive"
        );
    }

    #[test]
    fn fast_path_feeds_the_decode_warmer_for_the_next_visible_source_frames() {
        let plan = octavius_playback::fast_path::FastPathPlan {
            src: "asset://clip.mp4".to_string(),
            provider_key: ner_evaluation::provider_key_for("asset://clip.mp4", "clip-1"),
            display_from: 1_000.0,
            display_to: 2_000.0,
            trim_from: 5_000.0,
            trim_to: 6_000.0,
            raster_w: 320,
            raster_h: 180,
        };
        let warm = octavius_playback::scene::WarmRequestQueue::new();
        queue_fast_path_warm_requests(&plan, 1_100.0, 30.0, 5_150.0, &warm);
        let mut requests = Vec::new();
        warm.drain_into(&mut requests);

        // The CURRENT source position is what is requested: the decoder child
        // is opened exactly where the frame is needed. A child opened one
        // frame AHEAD of the request can never produce the requested frame —
        // it does not exist before the child's seek point — so warming only
        // ahead starved the very frame the renderer was about to ask for.
        //
        // (The queue buckets requests 100 ms wide, so the current position
        // and the next frame collapse into ONE request — at the current
        // position, which is the one that matters.)
        assert_eq!(requests.len(), 1);
        // The warm request names the CLIP'S cursor, not the bare `src`.
        assert_eq!(requests[0].0, plan.provider_key);
        assert!(
            (requests[0].1 - 5_100.0).abs() < 0.01,
            "the current source position must be the request, got {}",
            requests[0].1
        );
    }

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

    /// The preview ring keeps the newest frame and tracks coalescing: two
    /// publications followed by one take deliver the latest frame, free its
    /// slot on release, and count the obsolete frame as dropped.
    #[test]
    fn preview_ring_publishes_newest_and_tracks_lifecycle() {
        let ring = PreviewRing::new();
        let control = FrameControl::new(7, 66_600, 3, 5);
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
        let first = ring.publish(f1, control).expect("valid RGBA publishes");
        let second = ring.publish(f2, control).expect("valid RGBA publishes");
        assert_ne!(first.slot(), second.slot());
        assert_eq!(ring.published_count(), 2);
        assert_eq!(ring.ready_len(), 2);

        let (taken, descriptor, skipped) = ring.take_latest().expect("frame must be present");
        assert_eq!(taken.key.frame_index, 2);
        assert_eq!(descriptor.slot(), second.slot());
        assert_eq!(descriptor.sequence(), 7);
        assert_eq!(descriptor.timestamp_us(), 66_600);
        assert_eq!(descriptor.generation(), 3);
        assert_eq!(descriptor.revision(), 5);
        assert_eq!(descriptor.pixel_source(), PreviewPixelSource::Rgba);
        assert_eq!(descriptor.stride(), 16);
        assert_eq!(skipped, 1);
        assert!(ring.release(descriptor.slot()));
        assert!(!ring.release(descriptor.slot()));
        assert_eq!(ring.dropped_count(), 1);
        assert_eq!(ring.ready_len(), 0);
        assert!(ring.take_latest().is_none());
    }

    /// Final-publication identity gate: a render that was current when it
    /// started but superseded mid-flight (a seek bumped the generation
    /// before it finished) must be rejected AT publish — never delivered to
    /// presentation where it could overwrite the newer seek frame. Same- and
    /// newer-generation frames always pass, so steady playback is untouched.
    #[test]
    fn preview_ring_rejects_stale_generations_at_publish() {
        fn frame_at(index: u64) -> RenderedFrame {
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
        let ring = PreviewRing::new();
        // Generation 2 publishes first (newest so far).
        let newer = ring
            .publish(frame_at(20), FrameControl::new(20, 666_000, 2, 0))
            .expect("first publish sets the watermark");
        assert_eq!(newer.generation(), 2);
        // A straggler from generation 1 arrives late: rejected, counted as
        // dropped, and — critically — it must NOT displace the newer frame.
        let stale = ring.publish(frame_at(10), FrameControl::new(10, 333_000, 1, 0));
        assert!(
            matches!(
                stale,
                Err(PreviewRingError::StaleGeneration {
                    generation: 1,
                    current: 2
                })
            ),
            "stale generation must be named, got {stale:?}",
        );
        // Same generation (steady playback) still publishes.
        ring.publish(frame_at(21), FrameControl::new(21, 699_300, 2, 0))
            .expect("same generation always passes");
        // Newer generation advances the watermark.
        ring.publish(frame_at(30), FrameControl::new(30, 999_000, 5, 0))
            .expect("newer generation advances");
        let (taken, descriptor, _) = ring.take_latest().expect("frame present");
        assert_eq!(
            taken.key.frame_index, 30,
            "newest-wins must deliver the newest frame, never the straggler"
        );
        assert_eq!(descriptor.generation(), 5);
    }

    /// REVISION FENCE (the other half of supersession): same generation,
    /// past content. An edit can move `SnapshotCache`'s revision WITHOUT a
    /// generation change — the era `cache_insert_is_current_rejects_frames_of_
    /// a_past_era` names — so a pre-edit render finishing AFTER the post-edit
    /// frame already published is a straggler of the era, not a candidate for
    /// presentation. The caches and the preroll arm already refuse past eras;
    /// this pins that the RING does too, because `take_latest` serves whatever
    /// is newest with no further identity gate.
    #[test]
    fn preview_ring_rejects_stragglers_of_a_past_revision_same_generation() {
        fn frame_at(index: u64) -> RenderedFrame {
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
        let ring = PreviewRing::new();
        // The post-edit frame (revision 6) publishes first…
        let fresh = ring
            .publish(frame_at(20), FrameControl::new(20, 666_000, 2, 6))
            .expect("the post-edit frame publishes");
        assert_eq!(fresh.revision(), 6);
        // …then the pre-edit render (revision 5, same generation) straggles in.
        let stale = ring.publish(frame_at(21), FrameControl::new(21, 699_300, 2, 5));
        assert!(
            matches!(
                stale,
                Err(PreviewRingError::StaleRevision {
                    revision: 5,
                    current: 6
                })
            ),
            "a past-revision straggler must be named, got {stale:?}",
        );
        // Critically: it must not have displaced the newer frame.
        let newest = ring
            .newest_ready_descriptor()
            .expect("the first publish is still ready");
        assert_eq!(newest.revision(), 6, "newest stays the post-edit frame");
        // Steady playback inside one era (same revision) still publishes…
        ring.publish(frame_at(22), FrameControl::new(22, 732_600, 2, 6))
            .expect("the same era always passes");
        // …and a newer revision advances the watermark.
        ring.publish(frame_at(23), FrameControl::new(23, 766_000, 2, 7))
            .expect("a newer revision advances");
        let stale_again = ring.publish(frame_at(24), FrameControl::new(24, 799_300, 2, 6));
        assert!(
            matches!(
                stale_again,
                Err(PreviewRingError::StaleRevision {
                    revision: 6,
                    current: 7
                })
            ),
            "after the watermark moved, got {stale_again:?}",
        );
        // A NEW generation (a seek boundary) supersedes regardless — the
        // generation gate above owns that axis — and stamps the new era.
        ring.publish(frame_at(30), FrameControl::new(30, 999_000, 3, 7))
            .expect("a new generation advances");
        let (_, descriptor, _) = ring.take_latest().expect("a frame is ready");
        assert_eq!(descriptor.frame_index(), 30);
        assert_eq!(descriptor.generation(), 3);
    }

    /// The tap starts empty: no delivered frame means no readback, never a
    /// fabricated one.
    #[test]
    fn last_frame_tap_reads_empty_before_first_delivery() {
        assert!(LastFrameTap::new().snapshot().is_none());
    }

    /// The tap records the delivered frame's pixels AND its identity, so a
    /// consumer can prove it analysed the frame the monitor presented.
    #[test]
    fn last_frame_tap_copies_pixels_with_delivery_identity() {
        let ring = PreviewRing::new();
        let tap = LastFrameTap::new();
        let control = FrameControl::new(11, 1_000_000, 4, 9);
        let frame = RenderedFrame {
            key: PreviewFrameKey {
                frame_index: 3,
                width: 2,
                height: 1,
            },
            time_ms: 100.0,
            width: 2,
            height: 1,
            rgba: vec![10, 20, 30, 255, 40, 50, 60, 255],
            encoded_png: None,
            skipped_sources: vec![],
        };
        let descriptor = ring.publish(frame, control).expect("valid RGBA publishes");
        let (taken, taken_descriptor, _) = ring.take_latest().expect("frame");
        tap.tap(&taken, &taken_descriptor);
        assert!(ring.release(taken_descriptor.slot()));
        assert_eq!(taken_descriptor.slot(), descriptor.slot());

        let tapped = tap.snapshot().expect("tap must hold the delivery");
        assert_eq!(tapped.sequence, 11);
        assert_eq!(tapped.timestamp_us, 1_000_000);
        assert_eq!(tapped.generation, 4);
        assert_eq!(tapped.revision, 9);
        assert_eq!((tapped.width, tapped.height, tapped.stride), (2, 1, 8));
        assert_eq!(tapped.rgba, vec![10, 20, 30, 255, 40, 50, 60, 255]);
    }

    /// Newer deliveries overwrite the tap: readback always serves the latest
    /// delivered frame, never a stale one.
    #[test]
    fn last_frame_tap_only_keeps_the_newest_delivery() {
        let ring = PreviewRing::new();
        let tap = LastFrameTap::new();
        for (index, byte) in [7u8, 9u8].iter().enumerate() {
            let control = FrameControl::new(index as u64, 0, 0, 0);
            let frame = RenderedFrame {
                key: PreviewFrameKey {
                    frame_index: index as u64,
                    width: 1,
                    height: 1,
                },
                time_ms: 0.0,
                width: 1,
                height: 1,
                rgba: vec![*byte, 0, 0, 255],
                encoded_png: None,
                skipped_sources: vec![],
            };
            ring.publish(frame, control).expect("publishes");
            let (taken, descriptor, _) = ring.take_latest().expect("frame");
            tap.tap(&taken, &descriptor);
            ring.release(descriptor.slot());
        }
        assert_eq!(tap.snapshot().expect("tap").rgba, vec![9, 0, 0, 255]);
    }

    /// Padded rows are compacted at copy time: the tap always serves tight
    /// packing, so consumers never reimplement stride math. (The ring only
    /// accepts tight RGBA today; this guards the tap's contract if a padded
    /// producer ever arrives.)
    #[test]
    fn last_frame_tap_compacts_padded_rows() {
        let tap = LastFrameTap::new();
        let frame = RenderedFrame {
            key: PreviewFrameKey {
                frame_index: 0,
                width: 1,
                height: 2,
            },
            time_ms: 0.0,
            width: 1,
            height: 2,
            rgba: vec![1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0],
            encoded_png: None,
            skipped_sources: vec![],
        };
        let descriptor = FrameDescriptor {
            sequence: 1,
            ring_sequence: 0,
            frame_index: 0,
            timestamp_us: 0,
            width: 1,
            height: 2,
            stride: 8,
            generation: 0,
            revision: 0,
            pixel_source: PreviewPixelSource::Rgba,
            slot: 0,
            received_at: std::time::Instant::now(),
        };
        tap.tap(&frame, &descriptor);
        let tapped = tap.snapshot().expect("tap");
        assert_eq!(tapped.stride, 4);
        assert_eq!(tapped.rgba, vec![1, 2, 3, 4, 5, 6, 7, 8]);
    }

    /// Preview quality scales the sequence before the transport budget, while
    /// sequence identity never changes the renderer target.
    #[test]
    fn preview_size_separates_sequence_from_preview_quality() {
        let geometry = SequenceGeometry::new("sequence-1".to_string(), 1920, 1080, 30.0);
        assert_eq!(geometry.sequence_id(), "sequence-1");
        assert_eq!(geometry.width(), 1920);
        assert_eq!(geometry.height(), 1080);
        assert_eq!(geometry.fps(), 30.0);

        let full = PreviewSettings::new(PreviewQuality::Full, 640);
        assert_eq!(full.quality(), PreviewQuality::Full);
        assert_eq!(full.max_edge(), 640);
        assert_eq!(preview_size(&geometry, &full), (640, 360));

        let half = PreviewSettings::new(PreviewQuality::Half, 960);
        assert_eq!(preview_size(&geometry, &half), (960, 540));

        let quarter_geometry = SequenceGeometry::new("sequence-1".to_string(), 3840, 2160, 60.0);
        let quarter = PreviewSettings::new(PreviewQuality::Quarter, 640);
        assert_eq!(preview_size(&quarter_geometry, &quarter), (640, 360));

        // Same pixels, different timeline identity: preview size is a pure
        // function of geometry dimensions and preview settings.
        let renamed = SequenceGeometry::new("sequence-2".to_string(), 1920, 1080, 60.0);
        assert_eq!(
            preview_size(&renamed, &full),
            preview_size(&geometry, &full)
        );
    }

    /// Viewport fitting preserves aspect ratio and centers the source. It
    /// never decides sequence crop/scale/transform; it only fits pixels.
    #[test]
    fn contain_size_fits_and_centers_without_distortion() {
        let fitted = contain_size(640, 360, 1920, 1080).expect("valid sizes fit");
        assert_eq!(fitted.x(), 0.0);
        assert_eq!(fitted.y(), 0.0);
        assert_eq!(fitted.width(), 1920.0);
        assert_eq!(fitted.height(), 1080.0);

        let letterboxed = contain_size(1080, 1920, 1920, 1080).expect("portrait fits");
        assert_eq!(letterboxed.width(), 607.5);
        assert_eq!(letterboxed.height(), 1080.0);
        assert_eq!(letterboxed.x(), (1920.0 - 607.5) / 2.0);
        assert_eq!(letterboxed.y(), 0.0);

        assert!(contain_size(0, 360, 1920, 1080).is_none());
        assert!(contain_size(640, 360, 0, 1080).is_none());
    }

    /// Frame budgets are explicit: 30 fps allows ~33.3 ms and 60 fps allows
    /// ~16.7 ms. Playback misses must be measured against these deadlines.
    #[test]
    fn frame_deadlines_match_nominal_playback_rates() {
        assert_eq!(
            frame_deadline(30.0).as_micros(),
            Duration::from_secs_f64(1.0 / 30.0).as_micros()
        );
        assert_eq!(
            frame_deadline(60.0).as_micros(),
            Duration::from_secs_f64(1.0 / 60.0).as_micros()
        );
        assert!(!deadline_exceeded(Instant::now(), 30.0));
        let past = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .expect("one second ago is representable");
        assert!(deadline_exceeded(past, 30.0));
    }

    /// Staged timing separates input preparation from decode, effects,
    /// compositing, and scaling instead of reporting only a render total.
    #[test]
    fn preview_timing_names_each_render_stage_once() {
        let stages = SceneStageTimings {
            project_to_state_us: 11,
            eval_us: 22,
            raster_us: 33,
            raster: ner_renderer::RasterStageTimings {
                media_fetch_us: 44,
                effects_us: 55,
                composite_us: 66,
                grading_us: 77,
                ..Default::default()
            },
            scale_us: 88,
            ..Default::default()
        };
        let timing = PreviewTiming::for_render(9, 7, stages, true).with_snapshot_us(5);
        assert_eq!(timing.frame_index(), 9);
        assert!(timing.dropped());
        let samples = timing.counter_samples();
        assert!(samples.contains(&("render.scene.snapshot", 5)));
        assert!(samples.contains(&("render.scene.project-to-state", 11)));
        assert!(samples.contains(&("render.scene.eval", 22)));
        assert!(samples.contains(&("render.scene.decode", 44)));
        assert!(samples.contains(&("render.scene.effects", 55)));
        assert!(samples.contains(&("render.scene.composite", 66)));
        assert!(samples.contains(&("render.scene.grading", 77)));
        assert!(samples.contains(&("render.scene.scale", 88)));
    }

    /// The GPU-path spans must survive `for_render` and appear on the `done`
    /// line: a summary that cannot show the transition-node cost or the
    /// readback cost is exactly how `decode=0.0` hid a 234 ms media wait.
    #[test]
    fn preview_timing_carries_gpu_spans_to_the_done_line() {
        let stages = SceneStageTimings {
            raster: ner_renderer::RasterStageTimings {
                media_fetch_us: 234_000,
                transition_us: 12_000,
                readback_us: 3_000,
                ..Default::default()
            },
            ..Default::default()
        };
        let timing = PreviewTiming::for_render(3, 1, stages, false).with_queue_us(1_500);
        let samples = timing.counter_samples();
        assert!(samples.contains(&("render.scene.decode", 234_000)));
        assert!(samples.contains(&("render.scene.transition", 12_000)));
        assert!(samples.contains(&("render.scene.readback", 3_000)));
        assert!(samples.contains(&("render.frame.queue", 1_500)));
        let summary = timing.stage_summary(0, "png");
        for needle in ["decode=234.0", "trans=12.0", "readback=3.0", "queue=1.5"] {
            assert!(
                summary.contains(needle),
                "done-line summary must carry {needle}, got: {summary}"
            );
        }
    }

    /// The worker renders only while preview is enabled and transport is
    /// playing; every other combination parks.
    /// The scene fps is the PROJECT's fps, never the transport's clamped one.
    ///
    /// `render_frame_cancellable` used to hand the caller's `fps` to the scene
    /// pass. The caller supplies `select_fps(&project).clamp(1.0, 120.0)` (see
    /// `select_fps_for_frame`), which is not the same function as `scene_fps`:
    /// they disagree for a root fps `<= 0` and for a root fps above `120`. This
    /// test pins the resolution seam so the transport value cannot creep back
    /// into the scene pass — the pixels would silently change (`frame_index_at`
    /// feeds keyframe sampling) with no test failing anywhere else.
    ///
    /// Honest scope: this asserts the *value* the scene pass is handed. The
    /// matching invariant on the producing side (`ProjectState::fps` really is
    /// `scene_fps`) is pinned in `octavius_playback::scene` by
    /// `project_state_fps_is_scene_fps_for_every_root_fps`.
    #[test]
    fn scene_fps_is_the_projects_scene_fps_not_the_transport_fps() {
        use octavius_core::model::create_empty_project;
        for root_fps in [0.0_f64, -1.0, 240.0, 30.0] {
            let mut project = create_empty_project("scene-fps");
            let root = project.root_sequence_id.clone();
            project
                .sequences
                .get_mut(&root)
                .expect("root sequence exists")
                .fps = root_fps;
            let snapshot = RenderSnapshot {
                revision: 0,
                complete: true,
                project: Arc::new(project.clone()),
                state: Arc::new(octavius_playback::scene::project_to_state(&project)),
                required_sources: vec![],
                providers: Arc::new(std::collections::HashMap::new()),
                font_store: Arc::new(FontStore::new()),
                font_key: vec![],
            };
            let transport_fps = octavius_core::selectors::select_fps(&project).clamp(1.0, 120.0);
            let scene = scene_fps_for(&snapshot);
            assert_eq!(
                scene,
                octavius_playback::scene::scene_fps(&project),
                "the scene pass must use scene_fps for root fps {root_fps}"
            );
            // The two readers only coincide on the well-behaved values; stating
            // the divergence keeps the reason for this seam from being "tidied"
            // away by a future refactor that unifies them by accident.
            if root_fps <= 0.0 || root_fps > 120.0 {
                assert_ne!(
                    scene, transport_fps,
                    "root fps {root_fps} is exactly where the two readers diverge"
                );
            } else {
                assert_eq!(scene, transport_fps);
            }
        }
    }

    /// `render.frame.total` is the number a frame-budget verdict is made on, so
    /// it must be populated (not left at the `for_render` default of 0) by a
    /// real render, and it must be at least the sum of the stages it contains.
    #[test]
    fn preview_timing_reports_end_to_end_frame_cost() {
        let stages = SceneStageTimings {
            project_to_state_us: 0,
            eval_us: 22,
            raster_us: 33,
            raster: ner_renderer::RasterStageTimings {
                media_fetch_us: 44,
                effects_us: 55,
                composite_us: 66,
                grading_us: 77,
                ..Default::default()
            },
            scale_us: 88,
            ..Default::default()
        };
        let timing = PreviewTiming::for_render(3, 1, stages, false).with_frame_total_us(310);
        let samples = timing.counter_samples();
        let named = |needle: &str| {
            samples
                .iter()
                .find(|(name, _)| *name == needle)
                .map(|(_, value)| *value)
        };
        let total = named("render.frame.total").expect("the end-to-end phase is named");
        assert_eq!(total, 310);
        // The end-to-end figure must cover the parts it contains, or a p95 on it
        // is not comparable to a frame budget. Summed from the samples rather
        // than hardcoded, so editing a stage value keeps the check honest.
        let stage_sum: u64 = [
            "render.scene.decode",
            "render.scene.effects",
            "render.scene.composite",
            "render.scene.grading",
        ]
        .iter()
        .map(|phase| named(phase).unwrap_or(0))
        .sum();
        assert_eq!(stage_sum, 44 + 55 + 66 + 77);
        assert!(
            total > stage_sum,
            "frame total {total} must exceed the sum of its stages {stage_sum}"
        );
    }

    /// The one-line stage summary is the field-verification surface: every
    /// stage the capture review asked for (`trans=`, `readback=`,
    /// `queue=`, `path=`) must be emitted, and `queue=` must stay OUTSIDE
    /// `total=` (queue is desired-publish → worker-pickup contention measured
    /// from a matched stamp, never part of the render pass — a large queue
    /// beside a small total is a starved worker, not an inconsistent clock).
    #[test]
    fn stage_summary_emits_every_attribution_field_with_queue_outside_total() {
        let stages = SceneStageTimings {
            project_to_state_us: 1_000,
            eval_us: 2_000,
            raster_us: 0,
            raster: ner_renderer::RasterStageTimings {
                media_fetch_us: 609_300,
                effects_us: 100,
                transition_us: 200,
                composite_us: 7_700,
                grading_us: 300,
                readback_us: 2_600,
                ..Default::default()
            },
            scale_us: 400,
            ..Default::default()
        };
        let timing = PreviewTiming::for_render(275, 5_000, stages, false)
            .with_frame_total_us(647_900)
            .with_queue_us(12_000)
            .with_output_size(640, 360);
        let line = timing.stage_summary(50, "loop");
        for field in [
            "total=647.9ms",
            "queue=12.0ms",
            "snap=5.0ms",
            "eval=2.0ms",
            "decode=609.3ms",
            "fx=0.1ms",
            "trans=0.2ms",
            "comp=7.7ms",
            "grade=0.3ms",
            "readback=2.6ms",
            "scale=0.4ms",
            "loop=0.1ms",
            "path=",
        ] {
            assert!(
                line.contains(field),
                "summary must emit `{field}`, got: {line}"
            );
        }
        assert_eq!(
            timing.frame_total_us(),
            647_900,
            "attaching queue must not move the end-to-end total"
        );
    }

    /// Clip coverage (evaluated/visible/rendered) must survive `for_render`
    /// and appear on the `done` line: it is the first-order black-frame
    /// signal (`visible > 0, rendered == 0` fires the BLACK-FRAME warning).
    #[test]
    fn preview_timing_carries_clip_coverage_to_the_done_line() {
        let stages = SceneStageTimings {
            raster: ner_renderer::RasterStageTimings {
                evaluated_clips: 3,
                visible_clips: 2,
                rendered_clips: 1,
                ..Default::default()
            },
            ..Default::default()
        };
        let timing = PreviewTiming::for_render(3, 1, stages, false);
        assert_eq!(timing.clip_coverage(), (3, 2, 1));
        let summary = timing.stage_summary(0, "png");
        assert!(
            summary.contains("clips=3/2/1"),
            "done-line summary must carry coverage, got: {summary}"
        );
    }

    /// The summary line must carry the backend that ACTUALLY rendered the
    /// frame. This is what makes "the preview runs on the GPU" a per-frame,
    /// checkable claim (`path=gpu`) rather than an inference from an adapter
    /// probe or an init log.
    #[test]
    fn stage_summary_reports_the_backend_that_rendered() {
        let timing = PreviewTiming::for_render(
            3,
            1,
            SceneStageTimings {
                backend: PreviewBackend::Gpu,
                ..SceneStageTimings::default()
            },
            false,
        );
        assert_eq!(timing.backend(), PreviewBackend::Gpu);
        let summary = timing.stage_summary(0, "png");
        assert!(
            summary.ends_with("path=gpu"),
            "summary must report the GPU path, got: {summary}"
        );

        let cpu = PreviewTiming::for_render(3, 1, SceneStageTimings::default(), false);
        assert_eq!(cpu.backend(), PreviewBackend::Cpu);
        assert!(
            cpu.stage_summary(0, "png").ends_with("path=cpu"),
            "default (CPU) context must still say so"
        );
    }

    #[test]
    fn preview_run_state_distinguishes_playing_from_parked() {
        assert_eq!(
            PreviewRunState::from_parts(true, true),
            PreviewRunState::Playing
        );
        assert_eq!(
            PreviewRunState::from_parts(true, false),
            PreviewRunState::Parked
        );
        assert_eq!(
            PreviewRunState::from_parts(false, true),
            PreviewRunState::Parked
        );
    }

    /// Backpressure never grows the ring: the oldest ready frame is evicted
    /// and newest-wins consumption reports the coalesced frame.
    #[test]
    fn preview_ring_bounds_backpressure_and_coalesces() {
        let ring = PreviewRing::with_capacity(2);
        assert_eq!(ring.capacity(), 2);
        for index in 1..=3 {
            ring.publish(test_frame(index), FrameControl::new(index, 0, 0, 0))
                .expect("bounded frame publishes");
        }
        assert_eq!(ring.published_count(), 3);
        assert_eq!(ring.ready_len(), 2);

        let (taken, descriptor, skipped) = ring.take_latest().expect("newest frame");
        assert_eq!(taken.key.frame_index, 3);
        assert_eq!(descriptor.ring_sequence(), 2);
        assert_eq!(skipped, 1);
        assert!(ring.release(descriptor.slot()));
        assert_eq!(ring.dropped_count(), 2);
        assert_eq!(ring.ready_len(), 0);
    }

    /// Invalid pixels are rejected before they can enter the ring, while the
    /// PNG-fallback representation remains explicitly marked as encoded bytes.
    #[test]
    fn preview_ring_validates_pixels_and_marks_encoded_fallback() {
        let ring = PreviewRing::new();
        let control = FrameControl::new(1, 0, 0, 0);
        let mut short = test_frame(1);
        short.rgba.pop();
        assert!(matches!(
            ring.publish(short, control),
            Err(PreviewRingError::InvalidPixels { .. })
        ));

        let mut degenerate = test_frame(1);
        degenerate.width = 0;
        degenerate.height = 0;
        degenerate.rgba.clear();
        assert!(matches!(
            ring.publish(degenerate, control),
            Err(PreviewRingError::InvalidDimensions { .. })
        ));

        let mut encoded = test_frame(2);
        encoded.rgba.clear();
        encoded.encoded_png = Some(vec![9]);
        let descriptor = ring.publish(encoded, control).expect("fallback publishes");
        assert_eq!(descriptor.pixel_source(), PreviewPixelSource::EncodedPng);
        assert_eq!(descriptor.stride(), 0);
        assert!(!ring.release(descriptor.slot()));
        let (_, taken_descriptor, _) = ring.take_latest().expect("fallback frame");
        assert!(ring.release(taken_descriptor.slot()));
        assert!(!ring.release(u32::MAX));
    }

    /// A cancelled request returns no frame and performs no render work that
    /// the caller could mistake for a failure.
    #[test]
    fn cancelled_preview_render_returns_no_frame() {
        let snapshot = RenderSnapshot {
            revision: 0,
            complete: true,
            project: Arc::new(octavius_core::model::create_empty_project("")),
            state: Arc::new(octavius_playback::scene::project_to_state(&Arc::new(
                octavius_core::model::create_empty_project(""),
            ))),
            required_sources: vec![],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        };
        let cancel = Arc::new(AtomicBool::new(true));
        let mut render_ctx = PreviewRenderContext::new();
        let outcome = render_frame_cancellable(
            &mut render_ctx,
            &snapshot,
            0.0,
            16,
            16,
            30.0,
            &cancel,
            PreviewQuality::Full.scale(),
        )
        .expect("cancellation is not an error");
        assert!(outcome.is_none(), "a cancelled request must yield no frame");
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
            complete: true,
            // Derived before `project` is moved by the shorthand below.
            state: Arc::new(octavius_playback::scene::project_to_state(&project)),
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
            complete: true,
            state: Arc::new(octavius_playback::scene::project_to_state(&project2)),
            project: project2,
            required_sources: vec![],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        });
        assert!(cache.is_fresh());
    }

    /// A build that overlaps an invalidation must not be stamped as the newer
    /// generation. The stale result is discarded while the previous snapshot
    /// remains servable.
    #[test]
    fn snapshot_publish_rejects_a_build_completed_after_invalidation() {
        let cache = SnapshotCache::new();
        let project = Arc::new(octavius_core::model::create_empty_project(""));
        cache.publish(RenderSnapshot {
            revision: 0,
            complete: true,
            project: Arc::clone(&project),
            state: Arc::new(octavius_playback::scene::project_to_state(&Arc::clone(
                &project,
            ))),
            required_sources: vec![],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        });
        let expected_revision = cache.revision();
        cache.invalidate();
        assert!(!cache.publish_if_current(
            RenderSnapshot {
                revision: 0,
                complete: true,
                // Derived before `project` is moved by the shorthand below.
                state: Arc::new(octavius_playback::scene::project_to_state(&project)),
                project,
                required_sources: vec![],
                providers: Arc::new(Default::default()),
                font_store: Arc::new(FontStore::new()),
                font_key: vec![],
            },
            expected_revision
        ));
        let current = cache.current().expect("previous snapshot must survive");
        assert_eq!(current.revision, expected_revision);
        assert!(!cache.is_fresh());
    }

    /// A partial snapshot is servable but never fresh, and retries are paced
    /// so an unavailable source does not trigger a full rebuild every pass.
    #[test]
    fn incomplete_snapshot_is_served_but_never_fresh() {
        let cache = SnapshotCache::new();
        cache.publish(RenderSnapshot {
            revision: 0,
            complete: false,
            project: Arc::new(octavius_core::model::create_empty_project("")),
            state: Arc::new(octavius_playback::scene::project_to_state(&Arc::new(
                octavius_core::model::create_empty_project(""),
            ))),
            required_sources: vec![],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        });
        assert!(cache.current().is_some());
        assert!(!cache.is_fresh());
        assert!(cache.rebuild_due());
        cache.mark_rebuild_attempt();
        assert!(!cache.rebuild_due());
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
    /// cache insert → `PreviewRing::publish`). It uses the REAL moving-pattern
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
            cache.provider_count(),
            1,
            "the fixture must open; failure: {:?}",
            cache.failure_reason("clip.mp4")
        );

        // Bypass `build_snapshot` on purpose: fonts/snapshot-deadline logic is
        // a different stage (already covered). This test isolates the
        // clock → scheduler → render → delivery advancement invariant.
        let snapshot = std::sync::Arc::new(RenderSnapshot {
            revision: 0,
            complete: true,
            project: Arc::new(project.clone()),
            state: Arc::new(octavius_playback::scene::project_to_state(&project)),
            required_sources: vec!["clip.mp4".to_string()],
            providers: Arc::new(providers),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        });

        let scheduler = FrameScheduler::new();
        let ring = PreviewRing::new();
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
                    // This mirror renders Full (via `render_frame` below), so
                    // the key carries the canvas raster dims — same derivation
                    // production uses for parked stills.
                    let (raster_w, raster_h) =
                        octavius_playback::scene::raster_size(W, H, PreviewQuality::Full.scale());
                    let cache_key = desired.to_cache_key(FPS, raster_w, raster_h);
                    if frame_cache.contains(cache_key) {
                        if !scheduler.is_current(desired) {
                            drops += 1;
                            continue;
                        }
                        pushed.lock().push(idx);
                        let control = FrameControl::new(
                            idx,
                            (idx as f64 * 1_000_000.0 / FPS).round() as i64,
                            0,
                            0,
                        );
                        ring.publish(
                            RenderedFrame {
                                key: desired,
                                // == `compute_time_for_frame` in lib.rs (kept
                                // inline so this test has no Tauri dependency).
                                time_ms: idx as f64 * 1000.0 / FPS,
                                width: W,
                                height: H,
                                rgba: Vec::new(),
                                encoded_png: Some(vec![idx as u8]),
                                skipped_sources: vec![],
                            },
                            control,
                        )
                        .expect("test frame publishes");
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
                    let control = FrameControl::new(
                        rendered.key.frame_index,
                        (time_ms * 1000.0).round() as i64,
                        0,
                        0,
                    );
                    ring.publish(rendered, control)
                        .expect("test frame publishes");
                }
                (renders, drops)
            });
            publisher.join().expect("publisher must not panic");
            worker.join().expect("worker must not panic")
        });

        let pushed = pushed.lock().clone();
        let mut distinct: Vec<u64> = pushed.to_vec();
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
            complete: true,
            project: Arc::new(octavius_core::model::create_empty_project("")),
            state: Arc::new(octavius_playback::scene::project_to_state(&Arc::new(
                octavius_core::model::create_empty_project(""),
            ))),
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
            complete: true,
            project: Arc::new(octavius_core::model::create_empty_project("")),
            state: Arc::new(octavius_playback::scene::project_to_state(&Arc::new(
                octavius_core::model::create_empty_project(""),
            ))),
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

    /// The regression behind the scrub/stream skip parity fix: a source the
    /// snapshot never attempted (deadline timeout) has NO provider AND NO
    /// failure record — so the failure map alone reports a clean frame while
    /// the clip is transparent. `collect_skipped` must name it; both delivery
    /// paths (scrub `render_frame_png`, streaming worker) share this one
    /// computation precisely so they cannot disagree about it.
    #[test]
    fn collect_skipped_names_never_attempted_sources_the_failure_map_omits() {
        let snap = RenderSnapshot {
            revision: 0,
            complete: true,
            project: Arc::new(octavius_core::model::create_empty_project("")),
            state: Arc::new(octavius_playback::scene::project_to_state(&Arc::new(
                octavius_core::model::create_empty_project(""),
            ))),
            // "ghost.mp4" was never attempted: no provider, and — critically —
            // no failure record either (timeouts are transient, never poisoned).
            required_sources: vec!["ghost.mp4".to_string()],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        };
        let skipped = collect_skipped(&snap, 0.0);
        assert_eq!(skipped, vec!["ghost.mp4".to_string()]);

        // The contrast that motivated the fix: a fresh failure map is empty
        // here, so any path reporting `unresolved_sources()` alone would emit
        // an empty skip list for a frame missing ghost.mp4 — the false green.
        let cache = crate::media_providers::MediaProviderCache::new(std::path::PathBuf::from("."));
        assert!(
            cache.unresolved_sources().is_empty(),
            "a never-attempted source leaves no failure record by design"
        );
    }

    /// Unrenderable clip types are named, not silently dropped: a
    /// motion-graphic clip in range appears as
    /// `unrenderable:motion-graphic:<id>` so the monitor readout attributes
    /// the transparent frames; outside its range it is invisible to the skip
    /// list, like any other clip.
    #[test]
    fn collect_skipped_names_unrenderable_clips_in_range() {
        let mut project = octavius_core::model::create_empty_project("unrenderable");
        let clip: octavius_core::model::Clip = serde_json::from_value(serde_json::json!({
            "id": "mg1",
            "type": "motion-graphic",
            "trackId": "v1",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "presetSlug": "progress-bar" },
        }))
        .expect("motion-graphic clip fixture");
        project.clips.insert("mg1".to_string(), clip);
        let snap = RenderSnapshot {
            revision: 0,
            complete: true,
            project: Arc::new(project.clone()),
            state: Arc::new(octavius_playback::scene::project_to_state(&project)),
            required_sources: vec![],
            providers: Arc::new(Default::default()),
            font_store: Arc::new(FontStore::new()),
            font_key: vec![],
        };
        assert_eq!(
            collect_skipped(&snap, 500.0),
            vec!["unrenderable:motion-graphic:mg1".to_string()]
        );
        assert!(
            collect_skipped(&snap, 5000.0).is_empty(),
            "an out-of-range clip must not pollute the skip list"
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

    /// `take_latest_blocking` parks instead of spinning: a taker started on an
    /// empty ring must receive the frame a later `publish` delivers.
    #[test]
    fn take_latest_blocking_wakes_on_publish() {
        let ring = Arc::new(PreviewRing::new());
        let taker_ring = Arc::clone(&ring);
        let taken = std::thread::spawn(move || taker_ring.take_latest_blocking());
        // Give the taker a moment to park inside the condvar so the test
        // exercises the wake path rather than winning a race on an
        // already-filled ring.
        std::thread::sleep(std::time::Duration::from_millis(50));
        let descriptor = ring
            .publish(test_frame(9), FrameControl::new(9, 300_000, 0, 0))
            .expect("test frame publishes");
        let (frame, taken_descriptor, skipped) = taken.join().expect("taker thread must not panic");
        assert_eq!(frame.key.frame_index, 9);
        assert_eq!(taken_descriptor.slot(), descriptor.slot());
        assert_eq!(skipped, 0);
        assert!(ring.release(taken_descriptor.slot()));
        assert!(ring.take_latest().is_none());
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

    /// The latency lead is quantized DOWN to whole frames (the render target
    /// must stay a frame identity), collapses to zero while the decoder is
    /// starved, and honors the cap it is handed.
    #[test]
    fn lead_frames_quantize_down_and_collapse_when_starved() {
        // 30 fps → 33.33 ms cells.
        assert_eq!(2, lead_frames_for(70_000.0, 30.0, false, 4));
        // 67.0 ms / 33.33 = 2.01 → floors to 2, never 2.01; and 66.0 ms is
        // 1.98 cells, which must NOT round up to 2.
        assert_eq!(2, lead_frames_for(67_000.0, 30.0, false, 4));
        assert_eq!(1, lead_frames_for(66_000.0, 30.0, false, 4));
        // Just under one cell must not round UP to a frame the pipeline has
        // not paid for.
        assert_eq!(0, lead_frames_for(33_000.0, 30.0, false, 4));
        assert_eq!(1, lead_frames_for(33_400.0, 30.0, false, 4));
        // Starved: the lead is exactly 0 however large the measured delay.
        assert_eq!(0, lead_frames_for(500_000.0, 30.0, true, 4));
        // A negative/NaN-ish measurement can never produce a negative lead.
        assert_eq!(0, lead_frames_for(-1.0, 30.0, false, 4));
    }

    /// The cap is the caller's (`MAX_LEAD_FRAMES`): pure math must not
    /// exceed it, and the worker must not need to clamp afterwards.
    #[test]
    fn lead_frames_respect_the_caller_cap() {
        // 500 ms of measured delay at 30 fps would be 15 frames uncapped.
        assert_eq!(4, lead_frames_for(500_000.0, 30.0, false, 4));
        assert_eq!(1, lead_frames_for(500_000.0, 30.0, false, 1));
    }

    /// The tail rule: a leaded target that would render past the duration is
    /// dropped, so the lead never asks for a frame that does not exist. In
    /// the middle of the timeline the lead applies normally.
    #[test]
    fn leaded_target_drops_the_lead_at_the_timeline_tail() {
        // 1000 ms timeline at 30 fps → frame 29 starts at 966.67 ms; its
        // cell ends exactly at the duration, so leading by 1 is allowed.
        assert_eq!(29, leaded_target_index(28, 1, 30.0, 1000.0));
        // One frame from the very end: frame 30 would start at 1000 ms, past
        // the duration → the lead is dropped.
        assert_eq!(29, leaded_target_index(29, 1, 30.0, 1000.0));
        // A large lead near the end drops entirely rather than clamping to a
        // frame outside the timeline.
        assert_eq!(29, leaded_target_index(29, 8, 30.0, 1000.0));
        // No lead → the target IS the desired frame.
        assert_eq!(7, leaded_target_index(7, 0, 30.0, 1000.0));
    }

    /// The preroll decision peeks the delivery ring non-destructively: the
    /// promotion must be able to ask "is a start frame already on the wire?"
    /// without stealing it from the delivery worker's consumer queue.
    #[test]
    fn newest_ready_descriptor_peeks_without_consuming() {
        let ring = PreviewRing::new();
        ring.publish(test_frame(3), FrameControl::new(3, 100_000, 2, 5));
        ring.publish(test_frame(4), FrameControl::new(4, 133_300, 2, 5));
        let peeked = ring
            .newest_ready_descriptor()
            .expect("published frames are visible to the peek");
        // The peek lands on the NEWEST descriptor (sequence 4), not the oldest.
        assert_eq!(peeked.sequence(), 4);
        // And it consumed nothing: the delivery queue still hands the newest
        // frame to the real consumer (coalescing the older one exactly as it
        // would have without the peek).
        let (frame, descriptor, skipped) = ring
            .take_latest()
            .expect("the peek left the frame in the queue");
        assert_eq!(frame.key.frame_index, 4);
        assert_eq!(descriptor.sequence(), 4);
        assert_eq!(
            skipped, 1,
            "the older frame is coalesced, not consumed twice"
        );
        assert!(ring.release(descriptor.slot()));
        assert!(
            ring.take_latest().is_none(),
            "nothing is left after the coalescing take"
        );
    }

    /// `preroll_frame_ready` only promotes a frame that identifies as the
    /// armed play's start frame: same generation, same snapshot revision,
    /// and a timestamp inside one frame cell of the armed start time. A ring
    /// frame from another generation or revision (earlier hand-off that
    /// published under old identity) must not start the transport.
    #[test]
    fn preroll_frame_ready_requires_matching_identity_and_window() {
        let ring = PreviewRing::new();
        let start_ms = 333.33; // 30 fps timeline
        let window_ms = 1000.0 / 30.0;
        // Frame at exactly the start cell with matching identity.
        ring.publish(
            test_frame(10),
            FrameControl::new(10, (333.33 * 1000.0) as i64, 4, 11),
        );
        assert!(preroll_frame_ready(&ring, 4, 11, start_ms, window_ms));
        // Same frame, different generation → not ready (stale relative to a
        // newer hand-off that bumped the generation).
        assert!(!preroll_frame_ready(&ring, 5, 11, start_ms, window_ms));
        // Same frame, different revision → not ready (edit landed after the
        // play armed; the snapshot must be the armed one).
        assert!(!preroll_frame_ready(&ring, 4, 12, start_ms, window_ms));
        // Identity matches but the requested start sits many seconds away
        // from the only rendered frame — an old frame must not satisfy a
        // start position outside its own frame cell.
        assert!(!preroll_frame_ready(&ring, 4, 11, 5000.0, window_ms));
        // Start time inside the NEXT cell also satisfies the window (the
        // start may sit between rendered frames; the cell start is within
        // one frame width).
        let ring_b = PreviewRing::new();
        ring_b.publish(
            test_frame(11),
            FrameControl::new(11, (366.66 * 1000.0) as i64, 4, 11),
        );
        assert!(preroll_frame_ready(&ring_b, 4, 11, 350.0, window_ms));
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

    /// CONCURRENT NOTIFIES MUST NOT LOSE A WAKEUP.
    ///
    /// `notify()` used to read the generation and write the next value under
    /// TWO separate locks. Two concurrent notifies could therefore read the
    /// same value and write the same next value: the counter advanced by 1
    /// instead of 2. A worker that had snapshotted the intermediate
    /// generation and was parked on it would then never see the counter move
    /// again - a lost wakeup, the same failure shape as N38 (a worker that
    /// parks and never wakes, with no log to say why).
    ///
    /// The fix is one lock acquisition for the whole read-modify-write.
    #[test]
    fn concurrent_notifies_advance_the_generation_by_one_each() {
        const THREADS: u64 = 8;
        let waker = Arc::new(PreviewWaker::new());
        let start = waker.generation();
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                let waker = Arc::clone(&waker);
                s.spawn(move || {
                    for _ in 0..25 {
                        waker.notify();
                    }
                });
            }
        });
        assert_eq!(
            waker.generation().wrapping_sub(start),
            THREADS * 25,
            "every notify must advance the generation exactly once"
        );
    }

    /// A worker parked on a generation must wake for EVERY notify that lands
    /// after it parked - including one that races with another notify.
    #[test]
    fn a_parked_worker_wakes_for_every_concurrent_notify() {
        let waker = Arc::new(PreviewWaker::new());
        for round in 0..25u64 {
            let parked_on = waker.generation();
            let waiter_waker = Arc::clone(&waker);
            let waiter = std::thread::spawn(move || {
                waiter_waker.wait_for_change(parked_on);
            });
            // Two concurrent notifies, so the counter must advance by 2 and
            // the worker's single wakeup must not be the only thing that
            // moves it.
            let a = Arc::clone(&waker);
            let b = Arc::clone(&waker);
            let ta = std::thread::spawn(move || {
                a.notify();
                a.notify();
            });
            let tb = std::thread::spawn(move || {
                b.notify();
            });
            ta.join().expect("notifier A must not panic");
            tb.join().expect("notifier B must not panic");
            waiter.join().expect("the parked worker must wake");
            assert!(
                waker.generation() > parked_on,
                "round {round}: the generation must have moved"
            );
        }
    }

    /// The timed wait gives up on its deadline (`false`) so a rebuilder can
    /// re-check `rebuild_due` even though no notify ever lands for the
    /// retry interval - but a notify still wins the race and returns `true`.
    #[test]
    fn waker_timed_wait_times_out_and_still_honors_notify() {        let waker = PreviewWaker::new();
        let generation = waker.generation();
        let t0 = std::time::Instant::now();
        assert!(
            !waker.wait_for_change_timeout(generation, std::time::Duration::from_millis(20)),
            "no notify landed — the wait must return false at its deadline"
        );
        assert!(
            t0.elapsed() >= std::time::Duration::from_millis(15),
            "the wait must actually block until (near) the deadline"
        );
        // A notify after the timeout still returns true for a stale `last`.
        waker.notify();
        assert!(waker.wait_for_change_timeout(generation, std::time::Duration::from_millis(1)));
    }
}
