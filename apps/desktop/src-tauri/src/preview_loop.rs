//! Preview render loop, worker threads, and dynamic governor.

use super::*;

/// is three independent units:
///
/// ```text
///  PlaybackClock ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Å“Ãƒâ€šÃ‚Âº FrameScheduler (atomic desired_frame_index)
///                          ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â€šÂ¬Ã…Â¡
///                          ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Å“Ãƒâ€šÃ‚Â¼
///                     RenderWorker ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Å“Ãƒâ€šÃ‚Âº PreviewRing (bounded newest-wins) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Å“Ãƒâ€šÃ‚Âº DeliveryWorker
/// ```
///
/// * The render worker reads the project's cached snapshot (no per-frame
///   clone), renders the newest frame the scheduler asks for, and publishes
///   every completed render to the preview ring ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the ring's newest-wins
///   policy coalesces superseded frames, so a slow render degrades to a lower
///   frame rate instead of starving delivery (see the H1 note at the publish
///   site).
/// * The delivery worker takes the newest ready frame, encodes PNG + base64,
///   builds the wire `PreviewFrame`, and emits `octavius://preview-frame`.
///   It runs on its own thread so IPC latency cannot backpressure the
///   renderer.
pub(crate) fn spawn_render_loop(app: tauri::AppHandle) {
    spawn_render_worker(app.clone());
    spawn_snapshot_rebuilder(app.clone());
    spawn_decode_warmer(app.clone());
    spawn_delivery_worker(app);
}

/// The transport/render line, printed at most once a second.
///
/// WHY THIS EXISTS
/// ---------------
/// "Is the preview frozen because frames are not produced, or because
/// produced frames are not presented?" is answerable only if ONE line says
/// what the transport asked for, what the render did, and what happened to
/// the result — with the same frame index the decoder's lines carry.
///
/// The line is THROTTLED to one per second on purpose: the N14 finding was
/// that a per-frame `console.log` flood saturated the WebView2 UI thread,
/// which is the same thread that must acknowledge the shared-buffer
/// presentation post. The trace became the stutter it was meant to diagnose.
/// A diagnostic that changes the behaviour it measures is worse than none.
struct TickLineState {
    last_printed: Option<std::time::Instant>,
    last_tick: Option<std::time::Instant>,
}

impl TickLineState {
    fn new() -> Self {
        Self {
            last_printed: None,
            last_tick: None,
        }
    }
}

/// Print the transport/render line for one iteration, at most once a second.
#[allow(clippy::too_many_arguments)]
fn report_tick_line(
    state: &mut TickLineState,
    transport_sequence: u64,
    frame_index: u64,
    time_ms: f64,
    playing: bool,
    tick_start: std::time::Instant,
    render_us: u64,
    outcome: &'static str,
) {
    let now = std::time::Instant::now();
    let interval_ms = state
        .last_tick
        .replace(now)
        .map(|last| now.duration_since(last).as_millis() as u64)
        .unwrap_or(0);
    let due = state
        .last_printed
        .map(|last| now.duration_since(last).as_millis() >= 1000)
        .unwrap_or(true);
    if !due {
        return;
    }
    state.last_printed = Some(now);
    tracing::info!(
        target: "native_preview",
        transport_seq = transport_sequence,
        frame = frame_index,
        playhead_ms = time_ms,
        playing = playing,
        tick_interval_ms = interval_ms,
        render_us = render_us,
        outcome = outcome,
        "[NATIVE-PREVIEW][TICK] transport -> render -> publish",
    );
    let _ = tick_start;
}

/// Background decode warmer.
///
/// The live render path never waits on FFmpeg (see
/// `PreviewRenderContext::set_live_nonblocking`), so the frames it will need
/// NEXT — and the dead-tail frames the outgoing side of a transition spends
/// its multi-rung recovery ladder on — must be decoded by somebody else. This
/// thread is that somebody: it drains the [`WarmRequestQueue`] the render
/// worker publishes into and primes them here, where a 600 ms ladder costs
/// nothing.
///
/// Priming is strictly NON-CONSUMING (`FrameProvider::prime_for`): the old
/// code called the blocking `get_frame` here, which (a) held the provider's
/// state lock across multi-second wait episodes that the live peek needed —
/// the 1,122.5 ms "non-blocking" overrun — and (b) drop-lated the shared
/// stream buffer ahead of the live tick, discarding the exact frames the
/// tick was about to display. The warmer starved the path it warmed.
///
/// Deliberately NOT a render-loop inline call and NOT a timeout increase: the
/// work happens off the time-critical path entirely.
fn spawn_decode_warmer(app: tauri::AppHandle) {
    preview_diag::diag().event("worker", "warmer-spawned", preview_diag::Correlation::default(), 0, Some("preview-decode-warmer".into()));
    std::thread::Builder::new()
        .name("preview-decode-warmer".into())
        .spawn(move || {
            // Diagnostic guard: records an unwinding panic, then re-raises.
            preview_diag::run_guarded(move || {
            let mut requests: Vec<(String, f64)> = Vec::new();
            loop {
                let state = app.state::<AppState>();
                requests.clear();
                state.warm_requests.drain_into(&mut requests);
                if !requests.is_empty() {
                    // Providers come from the CURRENT snapshot: warming a
                    // source the project no longer references is pure waste.
                    let providers = state
                        .preview_snapshot
                        .current()
                        .map(|snapshot| Arc::clone(&snapshot.providers));
                    for (provider_key, time_ms) in requests.iter() {
                        let Some(providers) = providers.as_ref() else {
                            break;
                        };
                        // The request names the CLIP-SPECIFIC provider key, so
                        // the warm-up lands on the decoder CURSOR that clip
                        // actually reads from — not on the source's primary
                        // cursor, which is a different cursor when the clip
                        // conflicts with another clip of the same file.
                        let Some(provider) = providers.get(provider_key.as_str()) else {
                            continue;
                        };
                        // Non-consuming prime (see above): safe to run
                        // concurrently with the live tick on the same
                        // provider. A failure is not an error: the render
                        // loop will simply hold its last frame and try again.
                        //
                        // The consumer-aware prime matters: the provider may
                        // hold source windows for more than one clip of the
                        // same file, and this request belongs to ONE of them.
                        // Priming "the provider" (rather than "this clip's
                        // window") could move the cursor another clip is
                        // reading — or, worse, leave the pool full and defer
                        // the request forever.
                        provider.prime_for_consumer(provider_key.as_str(), *time_ms);
                    }
                }
                // Park until the render worker pushes more. The 25 ms poll
                // (not 200 ms) bounds post-seek recovery: after a seek the
                // live tick misses until this thread respawns the stream, so
                // every 100 ms of park is ~3 held frames. The drain itself is
                // a lock + empty-vec check — negligible at 40 Hz.
                state.preview_waker.wait_for_change_timeout(
                    state.preview_generation.load(Ordering::Acquire),
                    std::time::Duration::from_millis(25),
                );
            }
            Ok(())
            });
        })
        .expect("decode warmer thread spawn must succeed");
}

/// Snapshot rebuilder ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â owns `ensure_snapshot` off the render hot path.
///
/// The render worker used to rebuild inline whenever the project revision
/// moved: a synchronous `ensure_snapshot` on the render thread can block for
/// `SNAPSHOT_BUDGET` (a full scene rebuild) while the transport keeps
/// playing ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the visible freeze on every edit. This thread takes the
/// rebuild instead; the worker serves the last good snapshot immediately
/// (stale-while-revalidate) and this thread publishes the fresh one when it
/// is ready.
fn spawn_snapshot_rebuilder(app: tauri::AppHandle) {
    preview_diag::diag().event("worker", "rebuilder-spawned", preview_diag::Correlation::default(), 0, Some("preview-snapshot-rebuilder".into()));
    std::thread::Builder::new()
        .name("preview-snapshot-rebuilder".into())
        .spawn(move || {
            // Diagnostic guard: records an unwinding panic, then re-raises.
            preview_diag::run_guarded(move || {
                snapshot_rebuilder_main(app);
                Ok(())
            })
        })
        .expect("snapshot rebuilder thread spawn must succeed");
}

fn snapshot_rebuilder_main(app: tauri::AppHandle) {
    // Coalesce edit bursts: a drag bumps the revision on every step, and one
    // build covering the settled end state beats one build per keystroke.
    // An edit that lands during the settle sleep is picked up by the next
    // loop pass (its notify already moved the generation).
    const SETTLE: std::time::Duration = std::time::Duration::from_millis(40);
    // `rebuild_due` also gates the incomplete-snapshot retry on
    // `SNAPSHOT_RETRY_INTERVAL`, which never notifies; the wait must be
    // able to time out. The buffer keeps the wake from landing just before
    // the interval elapses (the next pass re-checks and re-parks if not).
    let retry_wait = preview_pipeline::SNAPSHOT_RETRY_INTERVAL + std::time::Duration::from_secs(1);
    loop {
        let state = app.state::<AppState>();
        // Generation first: a notify landing between `rebuild_due` and the
        // wait would otherwise be lost (the check saw the old revision, the
        // wait would only ever see the new generation).
        let generation = state.preview_waker.generation();
        if state.preview_snapshot.rebuild_due() {
            std::thread::sleep(SETTLE);
            // Sync rebuild is correct here: this thread's only job. Failure
            // keeps the previous snapshot (stale-while-revalidate inside
            // `ensure_snapshot`) and the next pass retries via the interval.
            let _ = ensure_snapshot(&state);
            continue;
        }
        state
            .preview_waker
            .wait_for_change_timeout(generation, retry_wait);
    }
}

/// Floor for the governed internal raster scale. Below this the preview
/// stops being a preview: an illegible blur costs the same smoothness as a
/// dropped frame while hiding what it is trying to show.
pub(crate) const MIN_RASTER_SCALE: f64 = 0.4;
/// Floor for gesture-intermediate (`reason="drag"`) still rasters. Lower
/// than the streaming governor floor on purpose: the drag raster follows the
/// display need down to this, so a small monitor never pays for pixels it
/// downscales away on every slider tick. The trailing revision refresh
/// restores Full sharpness after release.
pub(crate) const DRAG_MIN_RASTER_SCALE: f64 = 0.25;
/// Scheduling/ring slack on top of measured render + sink latency before
/// pixels can paint, in microseconds (~half a frame at 30 fps).
const PRESENT_SLACK_US: f64 = 16_000.0;
/// Latency-lead cap, in frames: at most ~133 ms ahead at 30 fps ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â beyond
/// that the monitor shows the future for no A/V sync gain (and the
/// timeline tail clamp above still wins near the end).
const MAX_LEAD_FRAMES: u64 = 4;
/// Consecutive over-budget renders before the governor steps raster down.
pub(crate) const GOVERNOR_DOWN_STEPS: u32 = 3;
/// Consecutive renders with < 70% budget utilization before it steps up.
/// Long on purpose: the hysteresis that prevents oscillation.
pub(crate) const GOVERNOR_UP_STEPS: u32 = 45;
/// Quality ladder, sharpest first. One rung per step.
const GOVERNOR_LADDER: [f64; 4] = [1.0, 0.75, 0.55, 0.4];

/// Monotonic timestamp of the last `[RENDER] live overrun` info line.
///
/// The overrun line carries a full stage breakdown, and the worker was
/// overrunning on essentially EVERY frame. A per-frame line buried the
/// terminal and spent worker time the frame did not have. One line per second
/// keeps the signal without the flood; the per-frame `tracing::debug!` above
/// it still carries every occurrence for a debug build.
static LAST_OVERRUN_LINE_MS: AtomicU64 = AtomicU64::new(0);

/// The quality governor's decision for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GovernorDecision {
    /// The pixel work is the bottleneck: step the raster down one rung.
    StepDown,
    /// The pixel work is comfortably inside budget: step the raster back up.
    StepUp,
    /// Inconclusive, or the hysteresis streak has not been met: hold.
    Hold,
}

/// Decide the quality governor's move from the cost model.
///
/// THE MODEL
/// ---------
/// `resolution_sensitive_us` is the part of the frame that a smaller raster
/// would actually make cheaper (per-pixel work — see
/// [`preview_pipeline::PreviewTiming::resolution_sensitive_us`]). FIXED
/// overhead is deliberately excluded: graph construction, per-node dispatch,
/// and the source-rate decode do not get cheaper when the preview shrinks.
///
/// A frame that overruns purely on fixed overhead therefore CANNOT be helped
/// by a resolution change, and must not trigger one.
///
/// THE SAME MODEL DRIVES BOTH DIRECTIONS
/// -------------------------------------
///   - step DOWN when the sensitive cost is persistently ABOVE its threshold
///     (the pixel work is what is overrunning);
///   - step UP   when the sensitive cost is persistently BELOW its threshold
///     (there is room to give back);
///   - hold      when the measurement is inconclusive.
///
/// Using total elapsed time for the recovery direction — as the previous
/// implementation did — made recovery unreachable whenever fixed overhead
/// alone consumed most of the budget: the governor could never give the
/// resolution back, because the total never fell below 70% of budget even
/// when every pixel-cost stage was nearly free.
pub(crate) fn governor_decision(
    resolution_sensitive_us: u64,
    budget_us: u64,
    over_streak: u32,
    under_streak: u32,
    can_step_up: bool,
) -> GovernorDecision {
    // Sensitive cost above 80% of budget: the pixel work is the problem.
    let over_threshold = budget_us.saturating_mul(8) / 10;
    // Sensitive cost below 50% of budget: there is room to give back.
    let under_threshold = budget_us.saturating_mul(5) / 10;
    if resolution_sensitive_us > over_threshold && over_streak >= GOVERNOR_DOWN_STEPS {
        GovernorDecision::StepDown
    } else if resolution_sensitive_us < under_threshold
        && under_streak >= GOVERNOR_UP_STEPS
        && can_step_up
    {
        GovernorDecision::StepUp
    } else {
        GovernorDecision::Hold
    }
}

/// Next rung DOWN from `current`, or `None` at [`MIN_RASTER_SCALE`].
fn governor_step_down(current: f64) -> Option<f64> {
    GOVERNOR_LADDER
        .iter()
        .copied()
        .find(|rung| *rung < current - f64::EPSILON)
}

/// Next rung UP from `current` (full scale when already at the top).
fn governor_step_up(current: f64) -> f64 {
    GOVERNOR_LADDER
        .iter()
        .rev()
        .copied()
        .find(|rung| *rung > current + f64::EPSILON)
        .unwrap_or(1.0)
}

/// Warn throttle for the render worker's consecutive-issue streak (render
/// errors, snapshot misses, hard fetch failures, black coverage): the 1st
/// and every 60th issue log, so a persistent stall is visible at info level
/// without spamming per frame. Pure so the cadence is unit-testable.
pub(crate) fn warn_on_issue_streak(issues: u64) -> bool {
    issues == 1 || issues % 60 == 0
}

/// Info throttle for the fast-hold streak (decoder stalled, monitor parked
/// on its last frame): silent under ~1 s of holding, then every ~5 s. Pure
/// so the cadence is unit-testable.
pub(crate) fn info_on_hold_streak(holds: u64) -> bool {
    holds == 30 || (holds > 30 && holds % 150 == 0)
}

/// Render worker ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â owns the actual cancellable preview render call.
///
/// Responsibilities:
///   1. Sample the LATEST `FrameScheduler` index and render exactly that
///      (newest-completed-wins), leading the target by the measured
///      pipeline latency while playing (A/V sync).
///   2. Serve the snapshot built by the snapshot-rebuilder thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
///      stale-while-revalidate; an inline rebuild here would freeze the
///      preview for the build's duration.
///   3. Cache-hit path serves from the rasterized `FrameCache` (guarded by a
///      cheap `is_current` check that cannot starve delivery).
///   4. Cache-miss path renders with the current generationÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢s cancellation
///      flag, inserts into the cache, and publishes EVERY completed render to
///      the preview ring ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â publishes are monotonic because each iteration
///      targets the latest (leaded) index.
///   5. Per-stage timings feed `PerfCounters` so a miss can be attributed to
///      snapshot, decode, effects, compositing, scaling, or presentation,
///      and the frame-rate governor adjusts the raster scale from them.
fn spawn_render_worker(app: tauri::AppHandle) {
    preview_diag::diag().worker_spawned("preview-render-worker");
    std::thread::Builder::new()
        .name("preview-render-worker".into())
        .spawn(move || {
            // Diagnostic boundary ONLY. `run_guarded` records an unwinding
            // panic as evidence and then re-raises it, so this never converts
            // a failure into a success or swallows a panic � it only makes a
            // worker that silently vanished observable. No behavior change.
            preview_diag::run_guarded(move || {
                render_worker_main(app);
                Ok(())
            });
        })
        .expect("render worker thread spawn must succeed");
}

fn render_worker_main(app: tauri::AppHandle) {
    let mut next_tick = std::time::Instant::now();
    // Frame-rate governor: a raster-scale multiplier stepped down after
    // sustained over-budget render iterations and back up after sustained
    // headroom, so a scene that cannot hold the frame budget degrades to a
    // lower INTERNAL resolution (softer, same rate) instead of dropping
    // frames. Playing only ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the park branch resets it so every play starts
    // at full scale.
    let mut governor_m: f64 = 1.0;
    let mut governor_over: u32 = 0;
    let mut governor_under: u32 = 0;
    // Render wall-time EMA (ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Âµs): the render half of the latency lead.
    let mut render_ema_us: f64 = 0.0;
    // Persistent generic render resources (Fix 3): the engine and the sized
    // renderer live for the worker's lifetime instead of being rebuilt per
    // frame. Recreated only when the raster size changes; font store and
    // cancel flag re-seat every render.
    //
    // GPU integration: this is the one context that opts in — the long-lived
    // worker renders 30–60 frames/s, so it amortizes the one-time wgpu
    // init (`gpu_init_elapsed_us`). One-shot/still contexts use the shared
    // warm device when one exists and otherwise stay on the CPU path via
    // `PreviewRenderContext::new_paused_preview`. Backend selection is
    // `OCTAVIUS_PREVIEW_BACKEND` (`cpu` forces the CPU path; unset/auto tries
    // the GPU once and falls back). The backend that actually rendered each
    // frame is reported as `path=cpu|gpu` on the summary line.
    let mut render_ctx =
        octavius_playback::scene::PreviewRenderContext::new_live_preview_shared(
            app.state::<AppState>().shared_gpu_device.clone(),
        );
    // Live playback must never block the render loop on FFmpeg seek/decode or
    // end-of-stream recovery: the context peeks every provider fetch and
    // records an underrun instead of waiting. The paused one-shot still path
    // keeps its own context in blocking mode (see `paused_preview_context`).
    render_ctx.set_live_nonblocking(true);
    // Decode warming: the frames this loop will ask for NEXT (and the dead
    // tails behind transitions) are decoded by the warmer thread, off this
    // loop entirely.
    render_ctx.set_warm_sink(app.state::<AppState>().warm_requests.clone());
    // Native playback fast path (Fix 1): one compiled plan per (snapshot
    // revision, raster size) for simple single-video scenes. Anything the
    // plan refuses falls through to the generic path below with zero
    // behavior change.
    let mut fast_cache = preview_pipeline::FastPathCache::new();
    // Consecutive-issue accounting (diagnostic only): one failed render is
    // benign, but a STREAK with zero publications is the frozen-monitor
    // signature — and every one of these paths used to be silent at info
    // level. The first and every 60th issue warn; any publication resets.
    let mut consecutive_issues: u64 = 0;
    // Consecutive fast-hold iterations (peek-or-hold served nothing): brief
    // holds are the normal decode-gap rule, but a streak means the decoder
    // is stalled while the clock advances and the monitor sits on its last
    // frame. Info-logged from ~1 s of holding, then every ~5 s.
    let mut hold_streak: u64 = 0;
    // Live underrun accounting (non-blocking acquire misses). Cumulative
    // count + current streak, reported on the hold line above and in the
    // native perf snapshot so "frames dropped" is a measured number rather
    // than an inference from the stutter.
    let mut live_underrun_total: u64 = 0;
    let mut live_underrun_streak: u64 = 0;
    // Lead collapse: true = the A/V latency lead is zeroed because the
    // decoder could not serve the leaded target (see the lead block below).
    // Cleared by any successful publication so the lead re-arms as soon as
    // the stream is running ahead again.
    let mut lead_collapsed = false;
    // Correlated live tick (Task 1): per-render-tick id fanned out to the
    // render context and every provider before any fetch.
    let mut live_tick: u64 = 0;
    let mut tick_line_state = TickLineState::new();
    // Run-gate visibility (frozen-live-preview guard). The gate is the FIRST
    // stage of the live chain: if it is closed while the transport is playing,
    // no tick, render, or presentation can happen — the picture freezes while
    // the audio clock keeps advancing. That failure used to be silent (the
    // worker simply parked), so it is now a state-transition log with the two
    // inputs that decide it. `last_gate_open` is `None` until the first
    // evaluation, so app startup does not log a spurious park.
    let mut last_gate_open: Option<bool> = None;
    let mut warned_parked_while_playing = false;
    // Snapshot revision already variant-warmed (Task 3): `u64::MAX` forces
    // the first park to warm even when the opening revision is 0.
    let mut last_warmed_revision: u64 = u64::MAX;
    loop {
        let now = std::time::Instant::now();
        if let Some(remaining) = next_tick.checked_duration_since(now) {
            if !remaining.is_zero() {
                std::thread::sleep(remaining);
            }
        }
        let state = app.state::<AppState>();

        // Idle park: only render while preview is enabled AND (the transport
        // is playing OR a play preroll is armed). An armed preroll asks this
        // worker to produce the frame a play is about to start on while the
        // transport is still paused — without this extension the preroll wait
        // could never observe a frame the worker never rendered. Scrub/seek
        // goes through `octavius_render_frame` on demand. While idle the
        // worker blocks on the waker instead of waking every 33 ms to
        // re-check the same condition — the generation snapshot guards
        // against lost wakeups (see the clock's parked branch).
        //
        // The worker is NOT woken by `FrameScheduler::publish`: the 8 ms
        // clock cadence must not become an 8 ms render cadence. While
        // playing (or prerolling) it keeps its own sequence-FPS deadline
        // below.
        let generation = state.preview_waker.generation();
        let cfg = *state.preview.lock();
        let transport = state.playback.lock().transport;
        let preroll_render = state.playback_preroll.lock().is_some();
        if PreviewRunState::from_parts(cfg.enabled, transport.playing || preroll_render)
            != PreviewRunState::Playing
        {
            // A pause ends the governor's sample window: the next play must
            // start at full scale rather than inheriting a stepped-down one
            // (and stale EMA values from minutes-ago playback must not lead
            // the first frames of the new run).
            governor_m = 1.0;
            governor_over = 0;
            governor_under = 0;
            render_ema_us = 0.0;
            // Paused-variant warm (Task 3): while parked, dry-run the
            // representative frames of a CHANGED snapshot through this same
            // long-lived context, so the GPU pipeline variants the next Play
            // needs compile here — off the play path — instead of on the
            // first live frames. Bounded (a few discarded renders), skipped
            // while playing, and aborted the moment transport resumes.
            // Results are discarded (never published, never cached); only
            // the compiled pipelines survive, which is the entire point.
            if cfg.enabled {
                let revision = state.preview_snapshot.revision();
                if revision != last_warmed_revision {
                    // Shader/pipeline warming must never perform blocking media
                    // renders on the editing path. The base GPU warm (above) already
                    // precompiles the shared device/pipelines; effect/transition
                    // variants compile on first use without decoding source media.
                    last_warmed_revision = revision;
                }
            }
            // Run-gate diagnostic: the FIRST stage of the live chain. ONE line
            // per closed interval (never per wake), because a play command
            // bumps the waker — so a playing transport found here means the
            // gate itself is refusing the live path.
            if transport.playing && !cfg.enabled && !warned_parked_while_playing {
                warned_parked_while_playing = true;
                tracing::warn!(
                    target: "native_preview",
                    cfg_enabled = cfg.enabled,
                    transport_playing = transport.playing,
                    preroll_render = preroll_render,
                    width = cfg.width,
                    height = cfg.height,
                    "[NATIVE-PREVIEW][TICK] worker PARKED while transport is PLAYING but preview is DISABLED (cfg.enabled=false) — the live path cannot render. This is the moving-audio/frozen-picture signature. A config write replayed a stale enabled=false; the UI must send its requested state, not a superseded confirmed one."
                );
            }
            if last_gate_open == Some(true) {
                tracing::info!(
                    target: "native_preview",
                    cfg_enabled = cfg.enabled,
                    transport_playing = transport.playing,
                    preroll_render = preroll_render,
                    "[NATIVE-PREVIEW][TICK] worker parked (run gate closed)"
                );
            }
            last_gate_open = Some(false);
            // Diagnostic: park is a state TRANSITION, recorded once per park,
            // never per loop iteration. `diag.worker_ms_since_progress` going
            // unbounded while this counter is flat is the exact signature of
            // "the worker is parked and nothing woke it".
            preview_diag::diag().worker_wait_enter(generation);
            preview_diag::diag().active_stage("worker-wait", preview_diag::Correlation::default());
            let _wait_t0 = std::time::Instant::now();
            state.preview_waker.wait_for_change(generation);
            preview_diag::diag().worker_wait_exit(_wait_t0.elapsed().as_micros() as u64);
            // Re-anchor pacing so a wake doesn't create tick debt.
            next_tick = std::time::Instant::now();
            continue;
        }
        preview_diag::diag().worker_loop();
        if last_gate_open != Some(true) {
            last_gate_open = Some(true);
            warned_parked_while_playing = false;
            tracing::info!(
                target: "native_preview",
                cfg_enabled = cfg.enabled,
                transport_playing = transport.playing,
                preroll_render = preroll_render,
                desired = ?state.preview_scheduler.desired_index(),
                "[NATIVE-PREVIEW][TICK] worker RUNNING (live path open)"
            );
        }
        preview_diag::diag().active_stage("worker-loop", preview_diag::Correlation::default());
        let loop_t0 = std::time::Instant::now();
        // Correlated live tick (Task 1): one id per worker tick, assigned
        // before any sampling so every line of this tick names it.
        live_tick = live_tick.wrapping_add(1);
        render_ctx.set_live_tick(live_tick);
        // The render generation + snapshot revision this iteration belongs
        // to. A transition or edit that lands mid-render must supersede the
        // result (checked after the render below).
        let tick_generation = state.preview_generation.load(Ordering::Acquire);
        let tick_revision = state.preview_snapshot.revision();

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 1. Resolve the desired frame key (cheap, atomic) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        let desired = match state.preview_scheduler.desired_index() {
            Some(idx) => preview_pipeline::PreviewFrameKey {
                frame_index: idx,
                width: cfg.width,
                height: cfg.height,
            },
            None => {
                // Boundary 1: the worker is running but the scheduler holds no
                // desired frame. Counted so "clock ran, worker ran, no request"
                // is distinguishable from "worker never ran" — and reported on
                // the correlated tick line so a running-but-starving loop is
                // never silent again.
                preview_diag::diag().worker_desired_empty();
                report_tick_line(
                    &mut tick_line_state,
                    transport.sequence,
                    0,
                    transport.playhead_ms,
                    transport.playing,
                    loop_t0,
                    0,
                    "no-desired",
                );
                next_tick = loop_t0 + std::time::Duration::from_millis(33);
                continue;
            }
        };
        // Boundary 4: worker woke and consumed the scheduler request.
        preview_diag::diag().worker_desired(desired.frame_index);
        // CACHE SKIP (channel A optimization): when the reader worker
        // already published THIS exact frame from a validated cached
        // segment, a live render would be redundant work on the same
        // thread budget — skip it. The marker only survives a successful
        // ring publish (see `reader.rs`), so the skip can never blank the
        // monitor: no marker → live renders, exactly as before. Disabling
        // the pipeline clears the marker immediately.
        if state.preview_render.cached_frame_published(desired.frame_index) {
            report_tick_line(
                &mut tick_line_state,
                transport.sequence,
                0,
                transport.playhead_ms,
                transport.playing,
                loop_t0,
                0,
                "cache-hit",
            );
            next_tick = loop_t0 + std::time::Duration::from_millis(33);
            continue;
        }
        // The TRANSPORT frame index, handed to the render context so every
        // provider-side log line (a peek miss, a tail resolution, a prime)
        // names the same frame this render does. Without it the decoder's
        // lines carry a worker tick counter while the shell's carry the
        // transport's frame index, and the two logs cannot be joined — which
        // is exactly what made "the frame was never produced" and "the frame
        // was produced but never presented" indistinguishable.
        render_ctx.set_frame_index(desired.frame_index);
        // Queue-delay span (diagnostic only): desired-publish on the clock
        // thread → worker pickup here. A large queue with a small frame
        // total is scheduler contention (or a previous frame still holding
        // this thread), not render cost. The stamp carries its frame index
        // so a stamp from an older desired frame is never charged here —
        // unmatched stamps read 0 rather than a lie.
        let queue_us = match *state.preview_desired_stamp.lock() {
            Some((idx, at)) if idx == desired.frame_index => at.elapsed().as_micros() as u64,
            _ => 0,
        };
        let fps = {
            let s = state.store.lock();
            select_fps(&s.project).clamp(1.0, 120.0)
        };
        // Canvas geometry + timeline duration in ONE store hold (fps above is
        // a second hold ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â keep it to these two statements).
        let (canvas_w, canvas_h, duration_ms) = {
            let s = state.store.lock();
            let (cw, ch) = select_canvas(&s.project);
            (cw, ch, select_duration(&s.project))
        };
        // Quality policy (motion ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ Half, stills ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ Full) lives in exactly one
        // place: `PreviewQuality::for_transport`. This branch only runs while
        // the transport is Playing (park gate above), so it is Half by
        // construction, but it is still derived rather than hardcoded.
        let quality = PreviewQuality::for_transport(transport.playing);
        // Internal raster scale for THIS iteration. Two inputs on top of the
        // quality policy:
        //   - display need: when the monitor is larger than the canvas
        //     (zoomed-in display), rasterize at least up to the delivered
        //     size ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â capped at the canvas, because pixels beyond it are
        //     upscale anyway. This is what makes a displayed 1920-wide frame
        //     from a 1920 canvas sharp instead of a 640ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢1920 upscale;
        //   - the governor: multiplies the whole base so under load the
        //     preview trades sharpness for rate rather than dropping frames
        //     (a floor keeps it legible). Raster dims and the cache key come
        //     from the SAME value the renderer receives (via `raster_size`
        //     in both places, so the two can never disagree).
        let need = (f64::from(cfg.width.max(1)) / f64::from(canvas_w.max(1)))
            .max(f64::from(cfg.height.max(1)) / f64::from(canvas_h.max(1)))
            .min(1.0);
        // Display-driven floor like the still path: a small monitor must not
        // force ~360×640 of raster work (`Half` = 0.5 × need=0.31 ⇒ 0.5
        // always wins today). Below Half scale, use `need` clamped to the drag
        // minimum so the preview stays legible but no larger than the canvas.
        let base_live_scale = if need < PreviewQuality::Half.scale() {
            need.clamp(DRAG_MIN_RASTER_SCALE, PreviewQuality::Half.scale())
        } else {
            quality.scale().max(need)
        };
        let raster_scale = (base_live_scale * governor_m).clamp(DRAG_MIN_RASTER_SCALE, 1.0);
        let (raster_w, raster_h) =
            octavius_playback::scene::raster_size(canvas_w, canvas_h, raster_scale);
        // Publish the scale actually used: the PNG fallback sink derives its
        // raster cache key from this, so it must agree with the insert key
        // below even while the governor is moving.
        state
            .preview_raster_scale_milli
            .store((raster_scale * 1000.0).round() as u32, Ordering::Release);
        let budget = preview_pipeline::frame_deadline(fps);
        let cancel = state.preview_cancel_flag();
        next_tick = loop_t0 + budget;
        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Latency lead (A/V sync) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // Pixels paint AFTER they render, post and marshal, so a frame
        // rendered "now" lands slightly after its media time — the monitor
        // trails the audio by the measured pipeline delay. Lead the render
        // target by that delay (render EMA + sink EMA + scheduling slack),
        // quantized DOWN to whole frames so the target stays a frame
        // identity, capped at [`MAX_LEAD_FRAMES`], and dropped near the
        // timeline tail so nothing ever renders past the duration.
        //
        // LIVE-DECODE COLLAPSE: the lead asks for frames the decoder has not
        // produced yet. Under non-blocking acquire that is a guaranteed
        // underrun, and — because every iteration would then ask for a
        // position the stream never reaches — a permanent hold (frozen
        // picture), not a stutter. So the lead collapses to zero for the
        // frame after any underrun and only re-arms once a leaded target is
        // actually served. The monitor trails audio by a frame or two in
        // that mode, which is strictly better than a frozen frame.
        let sink_us = state.preview_sink_us_ema.load(Ordering::Relaxed);
        let lead_us = render_ema_us + sink_us as f64 + PRESENT_SLACK_US;
        // Pure scheduling decision (Stage B): `lead_frames_for` owns the
        // whole-frame quantization, the starvation collapse, and the cap;
        // `leaded_target_index` owns the tail rule. Both are unit-tested in
        // `preview_pipeline` so the worker's math is provable without a
        // render loop.
        let lead_frames =
            preview_pipeline::lead_frames_for(lead_us, fps, lead_collapsed, MAX_LEAD_FRAMES);
        let target_index = preview_pipeline::leaded_target_index(
            desired.frame_index,
            lead_frames,
            fps,
            duration_ms,
        );
        // The TARGET (not `desired`) is the frame identity every artifact
        // below derives from: cache key, ring key, wire timestamp. `desired`
        // stays the unshifted scheduler sample so `is_current` staleness and
        // supersession keep their original meaning.
        let target = preview_pipeline::PreviewFrameKey {
            frame_index: target_index,
            width: cfg.width,
            height: cfg.height,
        };
        let time_ms = compute_time_for_frame(target.frame_index, fps);
        // Correlated identity for this iteration, stamped BEFORE any cache,
        // fast-path, or generic branch so every outcome below carries the same
        // (frame, sequence, generation, revision) quadruple.
        let diag_corr = preview_diag::Correlation::new(
            target.frame_index,
            transport.sequence,
            tick_generation,
            tick_revision,
            time_ms,
        );
        preview_diag::diag().active_stage("frame-consumed", diag_corr);
        // Phase 0 frame-identity trace (diagnostic only): what the worker
        // sampled from the scheduler on this tick.
        trace_counter(state.inner(), "render-loop.desired-sample");
        tracing::debug!(
            target: "native_preview",
            live_tick = live_tick,
            desired_frame = desired.frame_index,
            width = desired.width,
            height = desired.height,
            fps = fps,
            "scheduler.sample",
        );

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 2. Cache hit fast path ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // Pull the rasterized frame from the legacy cache. We keep this
        // cache because scrub/loop replay otherwise re-renders every frame;
        // the new snapshot is the immutable renderer input, but the raster
        // cache is a separate concern (pixels per FrameKey). The key carries
        // the raster size: a Half live frame and a Full still at the same
        // output size are different pixels and must never collide. It is
        // derived from the LEADED target so a hit serves exactly the pixels
        // the lead path would have rendered.
        let cache_key = target.to_cache_key(fps, raster_w, raster_h);
        // Single `contains` probe whose result is reused below (diagnostic
        // trace only ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the lookup itself is unchanged).
        let cache_hit = state.frame_cache.lock().contains(cache_key);
        tracing::debug!(
            target: "native_preview",
            desired_frame = desired.frame_index,
            cache_hit = cache_hit,
            "render.cache.probe",
        );
        trace_counter(
            state.inner(),
            if cache_hit {
                "render-loop.cache-hit"
            } else {
                "render-loop.cache-miss"
            },
        );
        if cache_hit {
            if !state.preview_scheduler.is_current(desired) {
                trace_counter(state.inner(), "render-loop.dropped-stale");
                report_tick_line(
                    &mut tick_line_state,
                    transport.sequence,
                    desired.frame_index,
                    time_ms,
                    transport.playing,
                    loop_t0,
                    0,
                    "dropped-stale",
                );
                tracing::debug!(
                    target: "native_preview",
                    desired_frame = desired.frame_index,
                    stage = "cache-hit",
                    "render.dropped-stale",
                );
                continue;
            }
            let _serve_t0 = std::time::Instant::now();
            if let Some(cached) = cached_frame_rgba(&state.frame_cache, cache_key) {
                // `time_ms` is the outer LEADED target time: a hit publishes
                // the same identity the render path would have produced.
                let rendered = preview_pipeline::RenderedFrame {
                    key: target,
                    time_ms,
                    width: cached.width,
                    height: cached.height,
                    // Cache hits serve RGBA so the live sink never needs a
                    // PNG. The PNG fallback encodes (once per key) downstream.
                    rgba: cached.rgba,
                    encoded_png: None,
                    // Same shared computation as every other delivery path.
                    // A lock-free read of the current snapshot only — never a
                    // rebuild on this hot path; without one, the failure map.
                    skipped_sources: state
                        .preview_snapshot
                        .current()
                        .map(|s| preview_pipeline::collect_skipped(&s, time_ms))
                        .unwrap_or_else(|| state.media.unresolved_sources()),
                };
                let control = FrameControl::new(
                    transport.sequence,
                    (time_ms.max(0.0) * 1000.0).round() as i64,
                    tick_generation,
                    tick_revision,
                );
                match state.preview_delivery.publish(rendered, control) {
                    Ok(descriptor) => {
                        trace_counter(state.inner(), "render-loop.published");
                        preview_diag::diag().render_outcome("cache-hit", 0, diag_corr);
                        report_tick_line(
                            &mut tick_line_state,
                            transport.sequence,
                            descriptor.frame_index(),
                            time_ms,
                            transport.playing,
                            loop_t0,
                            0,
                            "published-cache",
                        );
                        preview_diag::diag().ring_outcome(
                            "published",
                            preview_diag::Correlation::new(
                                descriptor.frame_index(),
                                transport.sequence,
                                tick_generation,
                                tick_revision,
                                time_ms,
                            ),
                            state.preview_delivery.ready_len() as u64,
                        );
                        consecutive_issues = 0;
                        hold_streak = 0;
                        // A cache hit serves the exact target that was asked
                        // for, so it is evidence the decoder is keeping up and
                        // the latency lead can re-arm.
                        if lead_collapsed {
                            lead_collapsed = false;
                            trace_counter(state.inner(), "render-loop.lead-rearmed");
                        }
                        state.perf.note_publish();
                        tracing::debug!(
                            target: "native_preview",
                            frame = descriptor.frame_index(),
                            timestamp_us = descriptor.timestamp_us(),
                            slot = descriptor.slot(),
                            sequence = descriptor.sequence(),
                            ring_sequence = descriptor.ring_sequence(),
                            generation = descriptor.generation(),
                            revision = descriptor.revision(),
                            "[NATIVE-PREVIEW][PRODUCER] cache-hit published",
                        );
                    }
                    Err(preview_pipeline::PreviewRingError::StaleGeneration {
                        generation,
                        current,
                    }) => {
                        // Superseded between the currency check and publish
                        // (a seek landed mid-render): the ring dropped it so
                        // it cannot overwrite the newer frame. Expected during
                        // seeks — its own counter, never the render-error one.
                        trace_counter(state.inner(), "render-loop.stale-published-dropped");
                        report_tick_line(
                            &mut tick_line_state,
                            transport.sequence,
                            desired.frame_index,
                            time_ms,
                            transport.playing,
                            loop_t0,
                            0,
                            "stale-publish-dropped",
                        );
                        tracing::debug!(
                            target: "native_preview",
                            generation = generation,
                            current = current,
                            "[NATIVE-PREVIEW][PRODUCER] cache-hit dropped (stale generation)",
                        );
                    }
                    Err(_) => {
                        trace_counter(state.inner(), "render-loop.render-error");
                        report_tick_line(
                            &mut tick_line_state,
                            transport.sequence,
                            desired.frame_index,
                            time_ms,
                            transport.playing,
                            loop_t0,
                            0,
                            "render-error",
                        );
                    }
                }
            } else {
                // The key vanished between the `contains` probe and the lookup
                // (a concurrent eviction/supersede). It is not a miss that the
                // generic path will immediately retry, so say so instead of
                // ending the tick silently.
                trace_counter(state.inner(), "render-loop.cache-vanished");
                report_tick_line(
                    &mut tick_line_state,
                    transport.sequence,
                    desired.frame_index,
                    time_ms,
                    transport.playing,
                    loop_t0,
                    0,
                    "cache-vanished",
                );
            }
            trace_perf(state.inner(), "render-loop.cache-serve", _serve_t0);
            continue;
        }

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 3. Serve the snapshot (stale-while-revalidate) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // The rebuild itself runs on the snapshot-rebuilder thread: serving
        // the last good snapshot here keeps the render loop responsive
        // through an edit (an inline rebuild could block for
        // `SNAPSHOT_BUDGET`). The cold-start case ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â no snapshot has ever
        // succeeded ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â still builds inline so the very first frame does not
        // race the rebuilder's settle sleep.
        let snapshot_t0 = std::time::Instant::now();
        let snapshot_arc = match state.preview_snapshot.current() {
            Some(s) => {
                if s.revision != state.preview_snapshot.revision() || !s.complete {
                    trace_counter(state.inner(), "render-loop.snapshot-stale-serve");
                }
                s
            }
            None => match ensure_snapshot(&state) {
                Some(s) => s,
                None => {
                    trace_counter(state.inner(), "render-loop.snapshot-error");
                    preview_diag::diag().render_outcome("snapshot-missing", 0, diag_corr);
                    report_tick_line(
                        &mut tick_line_state,
                        transport.sequence,
                        desired.frame_index,
                        time_ms,
                        transport.playing,
                        loop_t0,
                        0,
                        "snapshot-missing",
                    );
                    consecutive_issues += 1;
                    if warn_on_issue_streak(consecutive_issues) {
                        tracing::warn!(
                            target: "native_preview",
                            issues = consecutive_issues,
                            "[NATIVE-PREVIEW][RENDER] no snapshot available (monitor keeps last frame)",
                        );
                    }
                    continue;
                }
            },
        };
        let snapshot_us = snapshot_t0.elapsed().as_micros() as u64;

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 4. Render the target frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // Correlated live tick cont'd (Task 1): fan the tick (assigned at
        // the top of this iteration) out to every provider for decoder-side
        // logs. Covers the fast path too, which bypasses the render context.
        for provider in snapshot_arc.providers.values() {
            provider.note_live_tick(live_tick);
        }
        // Fast path first: simple single-video scenes skip evaluation +
        // compositing AND never block on decode (peek-or-hold). A hold
        // publishes nothing ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the monitor keeps its last texture, which is
        // the hold-last-frame rule, not a miss. Anything else falls through
        // to the generic render with pixels identical to before.
        let _fast_t0 = std::time::Instant::now();
        let mut from_fast_path = false;
        let fast_outcome = preview_pipeline::render_frame_fast(
            &mut fast_cache,
            &snapshot_arc,
            time_ms,
            desired.width,
            desired.height,
            fps,
            raster_w,
            raster_h,
            &cancel,
            snapshot_us,
            Some(&state.warm_requests),
        );
        let fast_presented = match fast_outcome {
            preview_pipeline::FastTickOutcome::Presented(presented) => {
                trace_perf(state.inner(), "render-loop.render", _fast_t0);
                from_fast_path = true;
                Some((presented.frame, presented.timing))
            }
            preview_pipeline::FastTickOutcome::HoldLast => {
                trace_counter(state.inner(), "render-loop.fast-hold");
                preview_diag::diag().render_outcome(
                    "fast-hold",
                    0,
                    preview_diag::Correlation::new(
                        desired.frame_index,
                        transport.sequence,
                        tick_generation,
                        tick_revision,
                        time_ms,
                    ),
                );
                hold_streak += 1;
                report_tick_line(
                    &mut tick_line_state,
                    transport.sequence,
                    desired.frame_index,
                    time_ms,
                    transport.playing,
                    loop_t0,
                    0,
                    "held-fast",
                );
                if info_on_hold_streak(hold_streak) {
                    tracing::info!(
                        target: "native_preview",
                        hold_iters = hold_streak,
                        time_ms = time_ms,
                        frame = desired.frame_index,
                        "[NATIVE-PREVIEW][RENDER] live decode holding (monitor keeps last frame)",
                    );
                }
                continue;
            }
            preview_pipeline::FastTickOutcome::Fallback => None,
        };
        // Any iteration that reaches the generic path breaks a hold streak:
        // the stall signature is consecutive holds with nothing else.
        hold_streak = 0;
        let _render_t0 = std::time::Instant::now();
        // Phase 0 frame-identity trace (diagnostic only): the timeline time
        // the renderer is asked for on this tick (LEADED ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see the latency
        // lead above; `target_frame` is what lands in the cache key).
        trace_counter(state.inner(), "render-loop.render-request");
        preview_diag::diag().render_request(diag_corr);
        tracing::debug!(
            target: "native_preview",
            live_tick = live_tick,
            transport_sequence = transport.sequence,
            desired_frame = desired.frame_index,
            target_frame = target.frame_index,
            generation = tick_generation,
            revision = tick_revision,
            timestamp_us = (time_ms.max(0.0) * 1000.0).round() as i64,
            time_ms = time_ms,
            fps = fps,
            width = desired.width,
            height = desired.height,
            raster_scale = raster_scale,
            "render.request",
        );
        let (rendered, timing) = match fast_presented {
            Some(done) => done,
            None => {
                // Scope the generation flag into the providers: a stalled
                // streaming wait aborts on supersede instead of freezing this
                // thread for the whole timeout plus a fallback decode (the
                // mid-playback freeze). Cleared right after — see the helper.
                AppState::install_provider_cancel_flag(
                    &snapshot_arc.providers,
                    Some(cancel.clone()),
                );
                preview_diag::diag().active_stage("render-call", diag_corr);
                let outcome = preview_pipeline::render_frame_cancellable(
                    &mut render_ctx,
                    &snapshot_arc,
                    time_ms,
                    desired.width,
                    desired.height,
                    fps,
                    &cancel,
                    raster_scale,
                );
                preview_diag::diag().active_stage("render-returned", diag_corr);
                AppState::install_provider_cancel_flag(&snapshot_arc.providers, None);
                trace_perf(state.inner(), "render-loop.render", _render_t0);

                match outcome {
                    Ok(Some((rendered, timing))) => {
                        (rendered, timing.with_snapshot_us(snapshot_us))
                    }
                    Ok(None) => {
                        trace_counter(state.inner(), "render-loop.dropped-superseded");
                        report_tick_line(
                            &mut tick_line_state,
                            transport.sequence,
                            desired.frame_index,
                            time_ms,
                            transport.playing,
                            loop_t0,
                            0,
                            "superseded",
                        );
                        tracing::debug!(
                            target: "native_preview",
                            desired_frame = desired.frame_index,
                            stage = "render",
                            "render.cancelled-superseded",
                        );
                        continue;
                    }
                    Err(e) => {
                        trace_counter(state.inner(), "render-loop.render-error");
                        // Drain partial failure records: without this they
                        // would be attributed to the NEXT frame's guard below.
                        let fetch_failures = render_ctx.take_fetch_failures();
                        // A render that failed because the live decoder had
                        // not produced the frame YET is an UNDERRUN, not a
                        // renderer fault. The gate order below is the same
                        // one the successful-render path uses: a genuine hard
                        // fetch failure first, then the underrun.
                        let underruns = render_ctx.take_live_underruns();
                        if let Some(detail) =
                            AppState::hard_fetch_failure_detail(&fetch_failures)
                        {
                            preview_diag::diag()
                                .render_outcome("hard-fetch-failure", 0, diag_corr);
                            preview_diag::diag()
                                .set_last_error(format!("hard fetch failure: {detail}"));
                            report_tick_line(
                                &mut tick_line_state,
                                transport.sequence,
                                desired.frame_index,
                                time_ms,
                                transport.playing,
                                loop_t0,
                                0,
                                "hard-fetch-failure",
                            );
                            consecutive_issues += 1;
                            if warn_on_issue_streak(consecutive_issues) {
                                tracing::warn!(
                                    target: "native_preview",
                                    desired_frame = desired.frame_index,
                                    time_ms = time_ms,
                                    issues = consecutive_issues,
                                    "[NATIVE-PREVIEW][RENDER] live fetch FAILED: {detail} (keeping last frame)",
                                );
                            }
                            continue;
                        }
                        if underruns > 0 {
                            live_underrun_total += underruns;
                            live_underrun_streak += 1;
                            lead_collapsed = true;
                            state
                                .perf
                                .increment_by("render.live.underruns", underruns);
                            trace_counter(state.inner(), "render-loop.live-underrun");
                            preview_diag::diag().render_underruns(underruns);
                            preview_diag::diag().render_outcome("live-underrun", 0, diag_corr);
                            report_tick_line(
                                &mut tick_line_state,
                                transport.sequence,
                                desired.frame_index,
                                time_ms,
                                transport.playing,
                                loop_t0,
                                0,
                                "held-underrun",
                            );
                            hold_streak += 1;
                            if info_on_hold_streak(hold_streak) {
                                tracing::info!(
                                    target: "native_preview",
                                    hold_iters = hold_streak,
                                    underruns_this_frame = underruns,
                                    underruns_total = live_underrun_total,
                                    underrun_streak = live_underrun_streak,
                                    time_ms = time_ms,
                                    frame = desired.frame_index,
                                    "[NATIVE-PREVIEW][RENDER] live frame unavailable (holding last frame; clock continues)",
                                );
                            }
                            continue;
                        }
                        consecutive_issues += 1;
                        report_tick_line(
                            &mut tick_line_state,
                            transport.sequence,
                            desired.frame_index,
                            time_ms,
                            transport.playing,
                            loop_t0,
                            0,
                            "render-error",
                        );
                        if warn_on_issue_streak(consecutive_issues) {
                            tracing::warn!(
                                target: "native_preview",
                                desired_frame = desired.frame_index,
                                time_ms = time_ms,
                                issues = consecutive_issues,
                                "[NATIVE-PREVIEW][RENDER] live render FAILED: {e:#} (monitor keeps last frame)",
                            );
                        }
                        continue;
                    }
                }
            }
        };
        // Attach the queue-delay span measured at pickup above, so the
        // overrun line and the percentile counters can separate "the
        // renderer was slow" from "the frame waited behind another request".
        // (Fast-path presentations carry it too — the wait happened before
        // either render path ran.)
        let timing = timing.with_queue_us(queue_us);
        // Live-path fetch-failure guard: the on-demand still path fails loudly
        // on provider-present fetch failures (unwritten/black pixels for real
        // media); the worker MUST apply the same policy, or a stalled decode
        // publishes black over a good frame while the clock advances — the
        // black-preview signature. Missing providers (offline media) stay
        // tolerant via the skip list, exactly like stills.
        preview_diag::diag().active_stage("render-result-check", diag_corr);
        let fetch_failures = render_ctx.take_fetch_failures();
        if let Some(detail) = AppState::hard_fetch_failure_detail(&fetch_failures) {
            preview_diag::diag().render_outcome("hard-fetch-failure", 0, diag_corr);
            preview_diag::diag().set_last_error(format!("hard fetch failure: {detail}"));
            report_tick_line(
                &mut tick_line_state,
                transport.sequence,
                desired.frame_index,
                time_ms,
                transport.playing,
                loop_t0,
                0,
                "hard-fetch-failure",
            );
            consecutive_issues += 1;
            if warn_on_issue_streak(consecutive_issues) {
                tracing::warn!(
                    target: "native_preview",
                    desired_frame = desired.frame_index,
                    time_ms = time_ms,
                    issues = consecutive_issues,
                    "[NATIVE-PREVIEW][RENDER] live fetch FAILED: {detail} (keeping last frame)",
                );
            }
            continue;
        }
        // Live underrun guard: the non-blocking acquire could not serve a
        // required frame (stream still filling, or a proven dead tail).
        // Publishing would composite a HOLE over the good frame, so the
        // worker holds its last published frame instead — the playback
        // clock keeps moving, which is the whole point of the non-blocking
        // path. A streak of these is a hold, not a render failure.
        let live_underruns = render_ctx.take_live_underruns();
        if live_underruns > 0 {
            live_underrun_total += live_underruns;
            live_underrun_streak += 1;
            // Collapse the lead for the next iteration so the worker asks
            // for the position the decoder actually has, instead of
            // re-requesting a target it can never serve.
            lead_collapsed = true;
            state
                .perf
                .increment_by("render.live.underruns", live_underruns);
            trace_counter(state.inner(), "render-loop.live-underrun");
            preview_diag::diag().render_underruns(live_underruns);
            preview_diag::diag().render_outcome("live-underrun", 0, diag_corr);
            hold_streak += 1;
            // The frame was NOT produced. Say so in the same correlated line
            // the published path uses, so the two are directly comparable.
            report_tick_line(
                &mut tick_line_state,
                transport.sequence,
                desired.frame_index,
                time_ms,
                transport.playing,
                loop_t0,
                0,
                "held-underrun",
            );
            if info_on_hold_streak(hold_streak) {
                tracing::info!(
                    target: "native_preview",
                    hold_iters = hold_streak,
                    underruns_this_frame = live_underruns,
                    underruns_total = live_underrun_total,
                    underrun_streak = live_underrun_streak,
                    time_ms = time_ms,
                    frame = desired.frame_index,
                    "[NATIVE-PREVIEW][RENDER] live frame unavailable (holding last frame; clock continues)",
                );
            }
            continue;
        }
        live_underrun_streak = 0;
        // Black-frame signal (same condition the still path warns on): the
        // evaluator marked clips visible but none reached a compositing
        // branch. Warn only — publish policy is unchanged.
        let (evaluated, visible, rendered_clips) = timing.clip_coverage();
        if visible > 0 && rendered_clips == 0 {
            consecutive_issues += 1;
            if warn_on_issue_streak(consecutive_issues) {
                tracing::warn!(
                    target: "native_preview",
                    desired_frame = desired.frame_index,
                    time_ms = time_ms,
                    evaluated = evaluated,
                    visible = visible,
                    issues = consecutive_issues,
                    "[NATIVE-PREVIEW][RENDER] live BLACK-FRAME evaluated-visible but rendered=0 (published anyway; correlate fetch/[EVAL_DATA] lines)",
                );
            }
        }
        state.perf.record_timing(&timing);
        // Render half of the latency lead: smoothed so one slow frame (a
        // cold decode) lifts the lead for a few frames instead of one.
        // Seed on the first sample so an EMA of 0 never masquerades as
        // "instant".
        let frame_total_us = timing.frame_total_us();
        render_ema_us = if render_ema_us == 0.0 {
            frame_total_us as f64
        } else {
            render_ema_us * 0.875 + frame_total_us as f64 * 0.125
        };
        tracing::debug!(
            target: "native_preview",
            frame_index = timing.frame_index(),
            dropped = timing.dropped(),
            "render.timing",
        );

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 4b. Drop renders superseded by an explicit transition or edit ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // A render that outlived a play / pause / seek / edit targeted an
        // older state and must not overwrite newer pixels. This drops ONLY
        // on explicit generation/revision changes ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never because the
        // playhead merely advanced ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â so a slow renderer still delivers every
        // completed frame instead of starving into a vacuum.
        if !state.render_output_is_current(tick_generation, tick_revision) {
            trace_counter(state.inner(), "render-loop.dropped-superseded");
            preview_diag::diag().render_outcome("superseded", 0, diag_corr);
            report_tick_line(
                &mut tick_line_state,
                transport.sequence,
                desired.frame_index,
                time_ms,
                transport.playing,
                loop_t0,
                0,
                "superseded",
            );
            tracing::debug!(
                target: "native_preview",
                desired_frame = desired.frame_index,
                "render.dropped-superseded",
            );
            continue;
        }

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 5. Deliver the newest COMPLETED frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // A render that outlived its frame window (an ffmpeg spawn alone costs
        // more than 33 ms) must still be delivered: the worker always targets
        // the latest desired index, so each completed render is newer than the
        // previous publication and delivery moves monotonically forward (at
        // render rate, not 30 fps ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â smoothness is a later optimization).
        // Dropping a stale render into a vacuum starved delivery entirely
        // (measured H1: 22 renders, 21 drops, zero publications while the clock
        // advanced ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â audio over a frozen frame). Renders superseded by an
        // explicit transition or edit were already discarded in 4b above;
        // everything reaching here is published, and the ringÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢s newest-wins
        // policy only drops a frame a newer one replaces ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never into a
        // vacuum.
        //
        // The cheap cache-hit path above keeps its `is_current` guard: that
        // lookup is sub-millisecond, so the guard cannot starve delivery.

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 6. Insert rasterized frame into the legacy cache ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // Fast frames skip the insert: a peeked PTS is tolerance-matched, so
        // serving it later under an exact frame key would poison scrub/loop
        // replay with an approximate frame. The ring (newest-wins live
        // delivery) is the only place fast pixels land.
        let _insert_t0 = std::time::Instant::now();
        if !from_fast_path {
            // ONE hold covers the era check and the insert; see
            // `AppState::live_cache_insert`. It must not be re-entered with
            // `AppState::cache_insert_is_current`, which acquires the same
            // non-reentrant mutex and parks the render worker forever.
            match state.live_cache_insert(
                cache_key,
                RgbaFrame::new(rendered.width, rendered.height, rendered.rgba.clone()),
                fps,
                tick_generation,
                tick_revision,
            ) {
                LiveCacheInsert::Inserted => {}
                LiveCacheInsert::Superseded { cache_revision } => {
                    // A content edit (or an explicit transition) committed
                    // between the supersede check above and this insert.
                    // `note_preview_content_edit` moves the cache revision under
                    // this same mutex and clears the era; inserting this
                    // pre-edit frame now would serve stale pixels after the
                    // edit ("my effect change did not show up" signature). Drop
                    // the INSERT only — the publish below is already gated by
                    // the ring's stale-generation check.
                    trace_counter(state.inner(), "render-loop.cache-insert-superseded");
                    tracing::debug!(
                        target: "native_preview",
                        frame_index = cache_key.frame_index,
                        tick_revision,
                        cache_revision = cache_revision,
                        "render.cache-insert-superseded",
                    );
                }
            }
        }
        trace_perf(state.inner(), "render-loop.cache-insert", _insert_t0);

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 7. Publish to the preview ring ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // Publishing completes in O(1); the delivery worker runs on its own
        // thread. (Publication is traced inside `PreviewRing::publish`, so no
        // duplicate log here.) Every completed render is published: targets are
        // sampled fresh each iteration, so publications are monotonic and the
        // ringÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢s newest-wins policy handles supersession.
        preview_diag::diag().active_stage("ring-publish", diag_corr);
        let control = FrameControl::new(
            transport.sequence,
            (time_ms.max(0.0) * 1000.0).round() as i64,
            tick_generation,
            tick_revision,
        );
        // Delivered dims for the overrun line below (`rendered` moves into
        // the ring publish). The still path reports raster vs delivered for
        // the same reason: a small monitor can hide a canvas-sized raster.
        let (pub_w, pub_h) = (rendered.width, rendered.height);
        preview_diag::diag().render_outcome("completed", frame_total_us, diag_corr);
        match state.preview_delivery.publish(rendered, control) {
            Ok(descriptor) => {
                preview_diag::diag().ring_outcome(
                    "published",
                    preview_diag::Correlation::new(
                        descriptor.frame_index(),
                        transport.sequence,
                        tick_generation,
                        tick_revision,
                        time_ms,
                    ),
                    state.preview_delivery.ready_len() as u64,
                );
                preview_diag::diag().active_stage(
                    "ring-published",
                    preview_diag::Correlation::new(
                        descriptor.frame_index(),
                        transport.sequence,
                        tick_generation,
                        tick_revision,
                        time_ms,
                    ),
                );
                trace_counter(state.inner(), "render-loop.published");
                consecutive_issues = 0;
                hold_streak = 0;
                // ONE correlated line per second: the frame was PRODUCED and
                // PUBLISHED. The decoder's lines carry the same frame index,
                // so "produced" and "presented" can be read as one story.
                report_tick_line(
                    &mut tick_line_state,
                    transport.sequence,
                    desired.frame_index,
                    time_ms,
                    transport.playing,
                    loop_t0,
                    frame_total_us,
                    "published",
                );
                // A real publication proves the decoder served the target we
                // asked for: re-arm the A/V latency lead for the next frame.
                if lead_collapsed {
                    lead_collapsed = false;
                    trace_counter(state.inner(), "render-loop.lead-rearmed");
                }
                // Rolling rate window: the ONLY native-side measure of achieved
                // frame rate. `sharedArrivalsPerSec` on the JS side counts what
                // the WebView received; this counts what the renderer produced,
                // so the two together localise a shortfall to one side.
                state.perf.note_publish();
                // Into the shared performance ring: this frame's stage
                // breakdown, with the delivery size attached. The ring is
                // opt-in, so when it is off this is ONE relaxed atomic read
                // and a return — the render thread is never blocked by a
                // reader.
                preview_perf::record_sample(
                    &diag_corr,
                    &timing.with_output_size(pub_w, pub_h),
                    "png",
                    0,
                    true,
                    false,
                    budget.as_micros() as u64,
                );
                tracing::debug!(
                    target: "native_preview",
                    frame = descriptor.frame_index(),
                    timestamp_us = descriptor.timestamp_us(),
                    slot = descriptor.slot(),
                    sequence = descriptor.sequence(),
                    ring_sequence = descriptor.ring_sequence(),
                    generation = descriptor.generation(),
                    revision = descriptor.revision(),
                    "[NATIVE-PREVIEW][PRODUCER] render published",
                );
            }
            Err(preview_pipeline::PreviewRingError::StaleGeneration {
                generation,
                current,
            }) => {
                // Same supersede-at-publish case as the cache-serve path: a
                // seek bumped the generation mid-render. Dropped by the ring,
                // counted separately from genuine render errors.
                trace_counter(state.inner(), "render-loop.stale-published-dropped");
                report_tick_line(
                    &mut tick_line_state,
                    transport.sequence,
                    desired.frame_index,
                    time_ms,
                    transport.playing,
                    loop_t0,
                    0,
                    "stale-publish-dropped",
                );
                preview_diag::diag().ring_outcome(
                    "stale-generation",
                    diag_corr,
                    state.preview_delivery.ready_len() as u64,
                );
                preview_diag::diag().event(
                    "ring",
                    "stale-generation-detail",
                    diag_corr,
                    current as i64,
                    Some(format!("frame_gen={generation} ring_gen={current}")),
                );
                tracing::debug!(
                    target: "native_preview",
                    generation = generation,
                    current = current,
                    "[NATIVE-PREVIEW][PRODUCER] render dropped (stale generation)",
                );
                // The frame was rendered but never published: it is a
                // SUPERSEDED frame, not a delivered one, and the report must
                // say so rather than counting it as presented.
                preview_perf::record_sample(
                    &diag_corr,
                    &timing.with_output_size(pub_w, pub_h),
                    "png",
                    0,
                    false,
                    true,
                    budget.as_micros() as u64,
                );
                continue;
            }
            Err(_) => {
                trace_counter(state.inner(), "render-loop.render-error");
                report_tick_line(
                    &mut tick_line_state,
                    transport.sequence,
                    desired.frame_index,
                    time_ms,
                    transport.playing,
                    loop_t0,
                    0,
                    "render-error",
                );
                preview_diag::diag().ring_outcome(
                    "invalid",
                    diag_corr,
                    state.preview_delivery.ready_len() as u64,
                );
                preview_diag::diag().render_outcome("error", 0, diag_corr);
                continue;
            }
        }
        {
            let budget_us = budget.as_micros() as u64;
            // THE COST THE GOVERNOR IS ALLOWED TO ACT ON: the part of this
            // frame that a SMALLER RASTER would actually make cheaper
            // (per-pixel work).
            //
            // Fixed overhead — graph construction, per-node dispatch, the
            // source-rate decode — is EXCLUDED on purpose: shrinking the
            // preview cannot recover it, so a frame that overruns purely on
            // fixed overhead must NOT step the resolution down. The same
            // model drives the recovery direction, so the policy is
            // consistent in both directions.
            let sensitive_us = timing.resolution_sensitive_us();
            let sensitive_over_budget = sensitive_us > budget_us.saturating_mul(8) / 10;
            let sensitive_under_budget = sensitive_us < budget_us.saturating_mul(5) / 10;
            if preview_pipeline::deadline_exceeded(loop_t0, fps) {
                trace_counter(state.inner(), "render-loop.overrun");
                tracing::debug!(
                    target: "native_preview",
                    budget_ms = budget.as_millis() as u64,
                    elapsed_ms = loop_t0.elapsed().as_millis() as u64,
                    raster_scale = raster_scale,
                    governor_m = governor_m,
                    sensitive_ms = sensitive_us as f64 / 1000.0,
                    "render.overrun",
                );
                // ONE info line per second, not one per over-budget frame.
                // `sensitive=` is the governor's basis — the cost a smaller
                // raster would have reduced — so a reader can see WHY the
                // governor did or did not act, instead of having to infer it
                // from the stage breakdown.
                //
                // `queue_wait_def` names what `queue=` MEASURES, because a
                // line that says only "queue=27ms" invites the reader to add
                // it to `total` (or to blame the renderer for it). It is the
                // enqueue wait: desired-publish on the clock thread → this
                // worker's pickup, so it is reported NEXT TO the render time
                // and deliberately OUTSIDE it.
                let now_ms = preview_diag::now_ms();
                let last_line_ms = LAST_OVERRUN_LINE_MS.load(Ordering::Relaxed);
                if now_ms.saturating_sub(last_line_ms) >= 1000 {
                    LAST_OVERRUN_LINE_MS.store(now_ms, Ordering::Relaxed);
                    let loop_extra_us =
                        (loop_t0.elapsed().as_micros() as u64).saturating_sub(timing.frame_total_us());
                    tracing::info!(
                        target: "native_preview",
                        live_tick = live_tick,
                        "[NATIVE-PREVIEW][RENDER] live overrun frame=#{} budget={}ms gov={} sensitive={}ms {} queue_wait_def=desired_publish_to_worker_pickup_excluded_from_total",
                        timing.frame_index(),
                        budget.as_millis(),
                        governor_m,
                        sensitive_us as f64 / 1000.0,
                        timing
                            .with_output_size(pub_w, pub_h)
                            .stage_summary(loop_extra_us, "loop"),
                    );
                }
            }
            // ── Governor streaks: driven by the RESOLUTION-SENSITIVE cost ──
            //
            // Over:  the pixel work is the bottleneck.
            // Under: the pixel work has room, so the resolution can go back.
            // Neither: inconclusive — hold, and reset both streaks so the
            // hysteresis cannot accumulate across unrelated conditions.
            if sensitive_over_budget {
                governor_over = governor_over.saturating_add(1);
                governor_under = 0;
            } else if sensitive_under_budget {
                // Sustained headroom in the cost the governor can actually
                // change: step back up. The long streak (45 renders is about
                // 1.5 s at 30 fps) is the hysteresis that stops the governor
                // oscillating.
                governor_under = governor_under.saturating_add(1);
                governor_over = 0;
            } else {
                governor_over = 0;
                governor_under = 0;
            }
            // One decision, one cost model, both directions. Quality counters
            // make the trade visible in `octavius_perf_snapshot`.
            match governor_decision(
                sensitive_us,
                budget_us,
                governor_over,
                governor_under,
                governor_m < 1.0,
            ) {
                GovernorDecision::StepDown => {
                    governor_over = 0;
                    if let Some(next) = governor_step_down(governor_m) {
                        governor_m = next;
                        trace_counter(state.inner(), "render-loop.quality-down");
                    }
                }
                GovernorDecision::StepUp => {
                    governor_under = 0;
                    governor_m = governor_step_up(governor_m);
                    trace_counter(state.inner(), "render-loop.quality-up");
                }
                GovernorDecision::Hold => {}
            }
        }
        // ------------------------------------------------------------------
        // PR2 Stage C: bounded priority work for the REST of this iteration.
        //
        // The current frame is already published above, so anything done here
        // is strictly spare work. The decision is pure and lives in
        // `preview_scheduler`; this block only executes it, and only ever
        // CACHE-INSERTS the primed frame � it never publishes, never touches
        // the clock's desired frame, and is dropped wholesale if the era
        // moved (`cache_insert_is_current`). A primed frame becomes visible
        // only when a later iteration legitimately requests that exact frame.
        // ------------------------------------------------------------------
        if !lead_collapsed {
            let budget_us = budget.as_micros() as u64;
            let elapsed_us = loop_t0.elapsed().as_micros() as u64;
            let ahead_index = target.frame_index.saturating_add(1);
            let warm_index = next_transition_frame_index(&snapshot_arc.project, time_ms, fps);
            // Both cache probes share ONE `frame_cache` hold (this is the
            // function that `no_statement_acquires_the_preview_lock_twice`
            // guards against repeating elsewhere).
            let (ahead_cached, warm_cached) = {
                let cache = state.frame_cache.lock();
                let ahead_key = preview_pipeline::PreviewFrameKey {
                    frame_index: ahead_index,
                    width: cfg.width,
                    height: cfg.height,
                }
                .to_cache_key(fps, raster_w, raster_h);
                let ahead_cached = cache.contains(ahead_key);
                let warm_cached = warm_index
                    .map(|index| {
                        let key = preview_pipeline::PreviewFrameKey {
                            frame_index: index,
                            width: cfg.width,
                            height: cfg.height,
                        }
                        .to_cache_key(fps, raster_w, raster_h);
                        cache.contains(key)
                    })
                    .unwrap_or(true);
                (ahead_cached, warm_cached)
            };
            let plan = preview_scheduler::plan_preview_work(&preview_scheduler::WorkRequest {
                target_index: target.frame_index,
                fps,
                duration_ms,
                elapsed_us,
                budget_us,
                ahead_cached,
                warm_frame_index: warm_index,
                warm_cached,
                // A starved pipeline prefetches nothing: the primed frame is
                // by definition one the decoder has not produced yet.
                starved: live_underrun_streak > 0 || hold_streak > 0,
            });
            if let Some(prime_index) = plan.primed_frame() {
                let prime_t0 = std::time::Instant::now();
                let prime_time_ms = compute_time_for_frame(prime_index, fps);
                let prime_key = preview_pipeline::PreviewFrameKey {
                    frame_index: prime_index,
                    width: cfg.width,
                    height: cfg.height,
                }
                .to_cache_key(fps, raster_w, raster_h);
                trace_counter(state.inner(), "render-loop.prime-attempt");
                AppState::install_provider_cancel_flag(
                    &snapshot_arc.providers,
                    Some(cancel.clone()),
                );
                let primed = preview_pipeline::render_frame_cancellable(
                    &mut render_ctx,
                    &snapshot_arc,
                    prime_time_ms,
                    desired.width,
                    desired.height,
                    fps,
                    &cancel,
                    raster_scale,
                );
                AppState::install_provider_cancel_flag(&snapshot_arc.providers, None);
                // Drain the prime's own failure/underrun records so they can
                // never be charged to the NEXT live frame's guards (this is the
                // same rule the live path follows after its render). The prime
                // itself is best-effort: it does not raise `consecutive_issues`
                // and does not collapse the lead, because a speculative frame
                // that misses says nothing about the live frame.
                let _ = render_ctx.take_fetch_failures();
                let _ = render_ctx.take_live_underruns();
                match primed {
                    Ok(Some((frame, _prime_timing))) => {
                        // The currentness test and the insert must be ONE
                        // atomic step. `cache_insert_is_current` takes the
                        // cache lock, releases it, and the insert takes it
                        // again — an edit landing in that window would slip a
                        // pre-edit frame into the post-edit era, which is
                        // exactly the defect `live_cache_insert` exists to
                        // prevent. Use the atomic helper.
                        match state.live_cache_insert(
                            prime_key,
                            RgbaFrame::new(frame.width, frame.height, frame.rgba),
                            fps,
                            tick_generation,
                            tick_revision,
                        ) {
                            LiveCacheInsert::Inserted => {
                                trace_counter(state.inner(), "render-loop.primed");
                                tracing::debug!(
                                    target: "native_preview",
                                    primed_frame = prime_index,
                                    target_frame = target.frame_index,
                                    kind = ?plan,
                                    prime_ms = prime_t0.elapsed().as_micros() as u64,
                                    "render.primed",
                                );
                            }
                            LiveCacheInsert::Superseded { .. } => {
                                trace_counter(state.inner(), "render-loop.prime-superseded");
                            }
                        }
                    }
                    Ok(None) => {
                        trace_counter(state.inner(), "render-loop.prime-cancelled");
                    }
                    Err(_) => {
                        trace_counter(state.inner(), "render-loop.prime-failed");
                    }
                }
            }
        }
        // Wall time of the whole loop iteration, including everything the stage
        // timers do NOT cover: the scheduler sample, the frame-cache probe, the
        // cache insert, and the ring publish.
        //
        // `render-loop.render` measures the render call alone, so the pair
        // separates "the renderer is slow" from "the loop is slow somewhere
        // else" (lock contention on the store, cache insert, publish
        // backpressure). Without the wall figure a slow iteration is
        // unattributable, because the stages sum to less than the iteration.
        state.perf.record(
            "render.loop.iteration",
            loop_t0.elapsed().as_micros() as u64,
        );
    }
}

/// Build / refresh the snapshot if the project's render-relevant slices
/// changed since the last build. Returns `Some(Arc<RenderSnapshot>)` when
/// the snapshot is ready; `None` only when no snapshot has ever succeeded.
///
/// Stale-while-revalidate: the rebuild runs under
/// [`preview_pipeline::SNAPSHOT_BUDGET`] with the last valid snapshot as
/// font fallback. A timed-out rebuild keeps serving the previous snapshot
/// (bumping `render.snapshot.build.timeout` and logging once) instead of
/// blacking the preview ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a bad source degrades one rebuild, never the
/// pipeline. Nothing is published on failure.
pub(crate) fn ensure_snapshot(state: &AppState) -> Option<Arc<preview_pipeline::RenderSnapshot>> {
    let expected_revision = state.preview_snapshot.revision();
    if let Some(current) = state.preview_snapshot.current() {
        if current.revision == expected_revision && current.complete {
            trace_counter(state, "render.snapshot.hit");
            return Some(current);
        }
        if current.revision == expected_revision
            && !current.complete
            && !state.preview_snapshot.rebuild_due()
        {
            trace_counter(state, "render.snapshot.retry-wait");
            return Some(current);
        }
    }
    trace_counter(state, "render.snapshot.miss");
    state.preview_snapshot.mark_rebuild_attempt();
    // Build a fresh snapshot. The store lock is held only long enough to
    // clone the `Project` into the snapshot ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the expensive part
    // (provider open, font download) happens on this thread WITHOUT the
    // store lock.
    let _clone_t0 = std::time::Instant::now();
    let project_arc = {
        let s = state.store.lock();
        Arc::new(s.project.clone())
    };
    // Diagnostic only: the clone is the one part of a snapshot build that
    // holds the store lock, so it is the phase that can stall the UI thread.
    // Measured after the clone it times, and before the lock is released for
    // the rest of the build.
    trace_perf(state, "render-loop.project-clone", _clone_t0);
    // The last valid snapshot stays servable while the rebuild runs, and its
    // font store lets the rebuild skip network work it cannot afford.
    let fallback = state.preview_snapshot.current();
    let fallback_fonts = fallback.as_ref().map(|snap| Arc::clone(&snap.font_store));
    let t0 = std::time::Instant::now();
    match preview_pipeline::build_snapshot(
        project_arc,
        &state.media,
        preview_pipeline::SNAPSHOT_BUDGET,
        fallback_fonts,
    ) {
        Ok(snap) => {
            trace_perf(state, "render.snapshot.build", t0);
            if state
                .preview_snapshot
                .publish_if_current(snap, expected_revision)
            {
                trace_counter(state, "render.snapshot.published");
            } else {
                trace_counter(state, "render.snapshot.discarded-stale-build");
            }
            state.preview_snapshot.current()
        }
        Err(e) => {
            // Logged once with its typed chain; the dedicated counter keeps
            // timeouts distinguishable from the legacy snapshot-error leg.
            tracing::warn!(
                target: "native_preview",
                error = %e,
                elapsed_ms = t0.elapsed().as_millis() as u64,
                "snapshot.build.failed",
            );
            trace_counter(state, "render.snapshot.build.timeout");
            // Never publish a failure: keep serving the previous snapshot
            // (stale), or `None` when no build has ever succeeded.
            fallback
        }
    }
}

/// Compute the playhead time that corresponds to a given quantized frame
/// index at `fps`. Inverse of [`preview_pipeline::PreviewFrameKey::at_time`].
pub(crate) fn compute_time_for_frame(frame_index: u64, fps: f64) -> f64 {
    (frame_index as f64) * 1000.0 / fps
}

/// Find the first transition/clip boundary frame index strictly after
/// `from_time_ms`. Uses the same representative times the decode warmer uses.
/// Returns `None` if no boundary exists before the timeline end.
fn next_transition_frame_index(project: &octavius_core::model::Project, from_time_ms: f64, fps: f64) -> Option<u64> {
    let reps = octavius_playback::scene::representative_warm_times(project, fps);
    reps.iter()
        .find(|&&t| t > from_time_ms + 1e-6)
        .map(|&t| (t * fps / 1000.0).round() as u64)
}

/// FNV-1a 64-bit hash of PNG bytes for Phase 0 frame-identity tracing.
///
/// Diagnostic only: lets the `native_preview` trace distinguish successive
/// deliveries without logging image bytes. Never crosses the IPC boundary.
pub(crate) fn png_identity_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |hash, b| {
        (hash ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

/// Delivery worker ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â owns presentation selection.
///
/// Takes the newest ready frame from the preview ring and hands it to the
/// configured sink: WebView2 shared buffers on Windows, PNG/base64 only as
/// the compatibility fallback. Decoupling this from the renderer is what
/// stops a busy React main thread from backpressuring the render worker.
fn spawn_delivery_worker(app: tauri::AppHandle) {
    preview_diag::diag().event(
        "worker",
        "delivery-spawned",
        preview_diag::Correlation::default(),
        0,
        Some("preview-delivery-worker".into()),
    );
    std::thread::Builder::new()
        .name("preview-delivery-worker".into())
        .spawn(move || {
            // Same diagnostic-only guard as the render worker: records an
            // unwinding panic, then re-raises it.
            preview_diag::run_guarded(move || {
                delivery_worker_main(app);
                Ok(())
            });
        })
        .expect("delivery worker thread spawn must succeed");
}

fn delivery_worker_main(app: tauri::AppHandle) {
    // The throttle stamp for the PRESENTATION line (one per second).
    let last_present_line_ms = std::sync::Mutex::new(0u64);
    loop {
        let state = app.state::<AppState>();
        let _take_t0 = std::time::Instant::now();
        // Block until the render worker publishes. Zero wakeups while idle:
        // `PreviewRing::publish` wakes exactly one parked taker, and the
        // newest-wins ring means a burst of publications still delivers one
        // frame.
        let (frame, descriptor, coalesced) = state.preview_delivery.take_latest_blocking();
        state.perf.increment_by("render-loop.coalesced", coalesced);
        trace_counter(state.inner(), "render-loop.consumed");
        // Boundary 6/7 discriminator: a DELIVERY worker that stopped taking is a
        // different failure from a producer that stopped publishing. The wait
        // duration makes a wedged consumer visible (unbounded `last_wait_us`
        // alongside a flat `delivery_takes`).
        let _deliv_corr = preview_diag::Correlation {
            frame_index: descriptor.frame_index(),
            transport_sequence: descriptor.sequence(),
            generation: descriptor.generation(),
            revision: descriptor.revision(),
            time_us: descriptor.timestamp_us(),
            at_ms: preview_diag::now_ms(),
        };
        preview_diag::diag()
            .delivery_take(_take_t0.elapsed().as_micros() as u64, _deliv_corr, coalesced);
        let delivered_frame_index = frame.key.frame_index;
        let delivered_time_ms = frame.time_ms;
        tracing::debug!(
            target: "native_preview",
            frame = delivered_frame_index,
            slot = descriptor.slot(),
            ring_sequence = descriptor.ring_sequence(),
            coalesced = coalesced,
            "[NATIVE-PREVIEW][CONSUMER] ring slot taken",
        );
        tracing::debug!(
            target: "native_preview",
            delivered_frame = delivered_frame_index,
            delivered_time_ms = delivered_time_ms,
            control_sequence = descriptor.sequence(),
            ring_sequence = descriptor.ring_sequence(),
            descriptor_timestamp_us = descriptor.timestamp_us(),
            descriptor_width = descriptor.width(),
            descriptor_height = descriptor.height(),
            descriptor_stride = descriptor.stride(),
            descriptor_generation = descriptor.generation(),
            descriptor_revision = descriptor.revision(),
            descriptor_pixel_source = ?descriptor.pixel_source(),
            descriptor_slot = descriptor.slot(),
            has_encoded_png = frame.encoded_png.is_some(),
            "delivery.take",
        );

        // Phase 1: tap a copy for analysis consumers BEFORE the sink
        // consumes the frame. The tap is non-destructive (one memcpy) and
        // carries the same identity the monitor presents, so scopes/AI/vision
        // provably analyse the delivered frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never a re-render.
        state.preview_tap.tap(&frame, &descriptor);
        // The sink consumes the frame; the slot is released only after it
        // accepts or copies the pixels, so the renderer can never overwrite
        // a frame presentation is still reading.
        //
        // Phase 0: `delivery.sink` is the transport half of the frame budget.
        // `render.frame.total` says how long the CPU spent producing pixels;
        // without this number the gap between "Rust rendered in X ms" and "the
        // WebView received it" is invisible, and a slow shared-buffer post is
        // indistinguishable from a slow renderer.
        let _sink_t0 = std::time::Instant::now();
        let outcome = state
            .preview_sink
            .lock()
            .present(&app, &state, frame, descriptor);
        trace_perf(state.inner(), "delivery.sink", _sink_t0);
        // Sink half of the latency lead. Single writer (this thread), so a
        // plain read-modify-write EMA is race-free.
        //
        // MEASURED ON PAINTED FRAMES ONLY. A frame that never reached the
        // screen - dropped because the UI thread was congested, or held by
        // the PNG fallback's rate limit - paints no pixel, so its duration is
        // NOT a pipeline delay that pixels experienced.
        //
        // This matters more than it looks. The lead is computed from this
        // EMA (`lead_us = render_ema_us + sink_us + PRESENT_SLACK_US`), and a
        // lead that overshoots asks the renderer for a frame the decoder has
        // not produced yet - which is a GUARANTEED underrun, which collapses
        // the lead, which holds the last frame, which is the stutter this
        // whole chain is meant to avoid. Feeding congestion timeouts into the
        // EMA therefore closed the loop: congestion inflated the lead, the
        // inflated lead caused the underrun, and the underrun froze the
        // picture. Only painted frames may move the lead.
        let painted = matches!(&outcome, Ok(outcome) if outcome.painted());
        if painted {
            let sink_us = _sink_t0.elapsed().as_micros() as u64;
            let prev = state.preview_sink_us_ema.load(Ordering::Relaxed);
            let next = if prev == 0 {
                sink_us
            } else {
                (prev.saturating_mul(7).saturating_add(sink_us)) / 8
            };
            state.preview_sink_us_ema.store(next, Ordering::Relaxed);
        }
        // Release even on sink failure: a dropped frame is recoverable and
        // must never wedge its slot in CONSUMED.
        state.preview_delivery.release(descriptor.slot());
        // A native post is NOT proof of JavaScript receipt. Record both sides
        // separately: `diag.sink_shared_ok` here, `sharedReceived` in the page.
        match &outcome {
            Ok(preview_sink::PreviewSinkOutcome::SharedBuffer(_)) => {}
            Ok(preview_sink::PreviewSinkOutcome::Png(_)) => {
                preview_diag::diag().sink_outcome("png-ok", _deliv_corr, 0, None);
            }
            Ok(preview_sink::PreviewSinkOutcome::Throttled) => {
                preview_diag::diag().sink_outcome("png-throttled", _deliv_corr, 0, None);
            }
            Ok(preview_sink::PreviewSinkOutcome::DroppedCongested) => {
                // The UI thread was busy: the frame was dropped and the
                // shared path was preserved. This is NOT a bridge failure and
                // must never be counted as one.
                preview_diag::diag()
                    .sink_outcome("shared-congested", _deliv_corr, 0, None);
            }
            Err(failed) => {
                // The frame was NOT presented and nothing carried it: either
                // the shared failure could not fall back (a torn frame), or
                // the PNG fallback's own encoder failed. A fallback that
                // DID carry the frame returns `Ok(Png(..))` and is counted
                // there, not here.
                preview_diag::diag().sink_outcome(
                    "shared-err",
                    _deliv_corr,
                    0,
                    Some(format!("{}", failed.error())),
                );
                // The PNG path failed too ONLY when the failure came from the
                // PNG path. A shared failure that could not fall back (a
                // torn frame) never touched the encoder, and saying
                // "png-err" for it would point the reader at the wrong stage.
                if matches!(
                    failed.error(),
                    preview_sink::PreviewSinkError::PngEncodeFailed { .. }
                ) {
                    preview_diag::diag().sink_outcome("png-err", _deliv_corr, 0, None);
                }
            }
        }
        match outcome {
            Ok(preview_sink::PreviewSinkOutcome::SharedBuffer(receipt)) => {
                state.perf.increment("render-loop.shared-posted");
                preview_diag::diag()
                    .sink_outcome("shared-ok", _deliv_corr, receipt.bytes() as i64, None);
                // The PRESENTATION line: which frame reached the screen, and
                // how old it was when it got there. Throttled to one per second
                // for the N14 reason (a per-frame flood saturated the UI
                // thread that must acknowledge the post).
                //
                // THREE DISTINCT QUANTITIES, deliberately kept apart:
                //
                //   age_ms             — FRAME AGE: receipt → presentation for
                //                       THIS frame, measured in one monotonic
                //                       clock domain (both stamps ride on the
                //                       receipt). This is per-frame latency.
                //   present_interval_ms— PRESENTATION INTERVAL: time since the
                //                       previous presented frame. A low
                //                       presentation rate shows up HERE, and
                //                       must never be read as frame latency.
                //   coalesced          — frames superseded before presentation.
                {
                    let now_ms = preview_diag::now_ms();
                    // Frame age: THIS frame's receipt → presentation interval.
                    let age_ms = receipt.age_ms();
                    // Presentation interval: time since the last [PRESENT] line.
                    let present_interval_ms = now_ms.saturating_sub(
                        *last_present_line_ms
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner()),
                    );
                    let due = present_interval_ms >= 1000;
                    if due {
                        *last_present_line_ms
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner()) = now_ms;
                        tracing::info!(
                            target: "native_preview",
                            frame = receipt.frame_index(),
                            transport_seq = receipt.sequence(),
                            age_ms = age_ms,
                            present_interval_ms = present_interval_ms,
                            bytes = receipt.bytes(),
                            coalesced = coalesced,
                            "[NATIVE-PREVIEW][PRESENT] frame presented",
                        );
                    }
                }
                tracing::debug!(
                    target: "native_preview",
                    frame = receipt.frame_index(),
                    slot = descriptor.slot(),
                    ring_sequence = receipt.ring_sequence(),
                    bytes = receipt.bytes(),
                    "[NATIVE-PREVIEW][SINK] sharedbuffer-post",
                );
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = receipt.frame_index(),
                    control_sequence = receipt.sequence(),
                    ring_sequence = receipt.ring_sequence(),
                    width = receipt.width(),
                    height = receipt.height(),
                    bytes = receipt.bytes(),
                    "delivery.shared",
                );
            }
            Ok(preview_sink::PreviewSinkOutcome::Png(receipt)) => {
                state.perf.increment("render-loop.fallback");
                tracing::debug!(
                    target: "native_preview",
                    frame = receipt.frame_index(),
                    slot = descriptor.slot(),
                    png_len = receipt.png_len(),
                    "[NATIVE-PREVIEW][SINK] png-fallback",
                );
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = receipt.frame_index(),
                    png_len = receipt.png_len(),
                    png_hash = receipt.png_hash(),
                    "delivery.fallback",
                );
            }
            Ok(preview_sink::PreviewSinkOutcome::Throttled) => {
                // The PNG fallback is rate-limited (it is a compatibility
                // path, and encoding+base64+IPC per rendered frame is not
                // affordable at render rate). The frame was accepted and its
                // slot released; it simply did not travel.
                state.perf.increment("render-loop.png-throttled");
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    "[NATIVE-PREVIEW][SINK] png-throttled",
                );
            }
            Ok(preview_sink::PreviewSinkOutcome::DroppedCongested) => {
                // The WebView2 UI thread was busy and the shared post timed
                // out. The frame was dropped; the shared path was preserved
                // and the PNG fallback was deliberately NOT used.
                //
                // This is the outcome that proves the failure chain is
                // broken: before the fix this frame paid a PNG encode and,
                // three times over, armed the PNG latch that degraded
                // presentation for the next 30 frames.
                state.perf.increment("render-loop.shared-congested");
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    "[NATIVE-PREVIEW][SINK] shared-congested (frame dropped)",
                );
            }
            Err(failed) => {
                state.perf.increment("render-loop.sink-error");
                tracing::warn!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    slot = descriptor.slot(),
                    error = %failed.error(),
                    "[NATIVE-PREVIEW][SINK] sink_failed",
                );
                tracing::debug!(
                    target: "native_preview",
                    delivered_frame = delivered_frame_index,
                    error = %failed.error(),
                    "delivery.sink_failed",
                );
            }
        }
    }
}

/// Helper: read fps from the store without holding the lock across any
/// external call. The delivery worker needs fps only to compute the
/// `FrameKey` for the cache lookup; an approximate value (the project's
/// root fps) is fine because the cache key is derived from the same
/// quantized `PreviewFrameKey`.
pub(crate) fn select_fps_for_frame(state: &AppState, _frame_index: u64) -> f64 {
    let s = state.store.lock();
    select_fps(&s.project).clamp(1.0, 120.0)
}

/// Phase timings collected by the render loop (Fix 6 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â measurement only).
///
/// The render loop runs at frame rate, so per-frame timings must not be logged
/// per frame: that would either spam stderr or need throttling that distorts the
/// very numbers being collected. Instead each tap accumulates into a fixed-slot
/// ring, and `octavius_perf_snapshot` drains it on demand for the manual test.
///
/// Fixed slots (no allocation, no lock ordering concerns, safe to call from the
/// render thread): last sample plus an exponentially weighted mean, which is
/// what makes a per-frame jitter spike visible without storing every frame.
///
/// Phase 0: a LAST value cannot answer a frame-budget question. "40ms on the
/// last frame" is indistinguishable from "40ms every frame" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â one slow frame
/// versus a renderer that simply cannot keep up. Each phase therefore also keeps
/// a fixed-size ring of recent samples so the snapshot can report p50/p95/max
/// over real playback, which is the only form in which the number can be
/// compared against `frame_deadline(fps)`.
#[derive(Default)]
pub(crate) struct PerfCounters {
    /// Last observed duration per phase, in microseconds.
    pub last_us: parking_lot::Mutex<std::collections::HashMap<&'static str, u64>>,
    /// Monotonic event counters (emitted / dropped-stale / overrun). Kept next
    /// to the timings so one snapshot answers both "where is the time going"
    /// and "is the preview falling behind".
    pub counts: parking_lot::Mutex<std::collections::HashMap<&'static str, u64>>,
    /// Recent samples per phase, for percentiles. Bounded and allocation-free
    /// after first use: each phase allocates its ring once, then only overwrites
    /// slots.
    samples: parking_lot::Mutex<std::collections::HashMap<&'static str, PhaseSamples>>,
    /// Achieved frame rate over a rolling window.
    ///
    /// WHY THIS IS NOT A COUNTER DIVISION. `render-loop.published` is monotonic
    /// since process start, so dividing it by uptime averages over every paused
    /// period, every park, and every project the user has opened ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it cannot
    /// answer "how fast is it playing RIGHT NOW", which is the only question
    /// that matters when the symptom is a slideshow. Publications are counted
    /// into a window that is reset on read, and the rate is scaled by the
    /// window's real elapsed time.
    throughput: parking_lot::Mutex<ThroughputWindow>,
}

/// Rolling publication-rate window (measurement only).
#[derive(Debug, Default)]
struct ThroughputWindow {
    /// Publications counted in the current window.
    published: u64,
    /// When the current window opened. `None` until the first publication, so
    /// the window is measured from real traffic rather than from process start.
    started: Option<std::time::Instant>,
    /// Last reported rate, so a read between publications still answers.
    last_fps_milli: u64,
}

impl ThroughputWindow {
    /// Count one publication.
    fn note_publish(&mut self) {
        let now = std::time::Instant::now();
        let started = *self.started.get_or_insert(now);
        // A window that has been open far longer than any plausible playback
        // rate has gone stale (playback stopped); rebase it on new traffic so
        // the next read reports a real rate instead of a decaying average.
        if now.saturating_duration_since(started) > std::time::Duration::from_secs(10) {
            self.started = Some(now);
        }
        self.published += 1;
    }

    /// Achieved frames per second, scaled ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â1000 so a sub-1 fps reading is still
    /// visible in a `u64` snapshot map.
    fn read_fps_milli(&mut self) -> u64 {
        let now = std::time::Instant::now();
        let Some(started) = self.started else {
            return 0;
        };
        let elapsed_ms = now.saturating_duration_since(started).as_millis() as u64;
        // Below 200ms the window is too short to divide by: a 1-frame window
        // would report an enormous, meaningless rate.
        if elapsed_ms < 200 {
            return self.last_fps_milli;
        }
        let fps_milli = (self.published as u128 * 1_000_000 / elapsed_ms as u128) as u64;
        self.published = 0;
        self.started = Some(now);
        self.last_fps_milli = fps_milli;
        fps_milli
    }
}

/// How many recent samples per phase the percentile window keeps.
///
/// 128 samples is a little over four seconds at 30fps ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â long enough to cover a
/// clip boundary, short enough that a phase which stopped running ages out of
/// the answer instead of reporting a stale p95 forever.
const PHASE_SAMPLE_RING: usize = 128;

/// Fixed-size sample ring for one phase.
#[derive(Debug, Clone)]
struct PhaseSamples {
    values: Vec<u64>,
    cursor: usize,
    len: usize,
}

impl PhaseSamples {
    fn new() -> Self {
        Self {
            values: vec![0; PHASE_SAMPLE_RING],
            cursor: 0,
            len: 0,
        }
    }

    fn push(&mut self, value: u64) {
        self.values[self.cursor] = value;
        self.cursor = (self.cursor + 1) % PHASE_SAMPLE_RING;
        if self.len < PHASE_SAMPLE_RING {
            self.len += 1;
        }
    }

    /// p50 / p95 / max over the recorded window. Percentiles use the
    /// nearest-rank method on a sorted copy: no interpolation, so a reported
    /// value is always a duration that actually occurred.
    fn percentiles(&self) -> Option<(u64, u64, u64)> {
        if self.len == 0 {
            return None;
        }
        let mut sorted: Vec<u64> = self.values[..self.len].to_vec();
        sorted.sort_unstable();
        let p50 = sorted[((self.len as f64) * 0.50).floor() as usize];
        let p95 = sorted[((self.len as f64) * 0.95).floor() as usize];
        let max = sorted[self.len - 1];
        Some((p50, p95, max))
    }
}

impl PerfCounters {
    pub(crate) fn record(&self, phase: &'static str, micros: u64) {
        {
            let mut last_us = self.last_us.lock();
            last_us.insert(phase, micros);
        }
        let mut samples = self.samples.lock();
        samples
            .entry(phase)
            .or_insert_with(PhaseSamples::new)
            .push(micros);
    }

    pub(crate) fn increment(&self, counter: &'static str) {
        self.increment_by(counter, 1);
    }

    pub(crate) fn increment_by(&self, counter: &'static str, count: u64) {
        *self.counts.lock().entry(counter).or_insert(0) += count;
    }

    /// Record one frameÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢s staged render costs. Measurement only: the worker
    /// already has the frame, so recording cannot change pixels or scheduling.
    pub(crate) fn record_timing(&self, timing: &PreviewTiming) {
        for (phase, micros) in timing.counter_samples() {
            self.record(phase, micros);
        }
        // Backend share. The `path=cpu|gpu` on a summary line proves ONE frame
        // rendered where; these counters prove the session — a GPU session that
        // silently degrades to CPU (per-frame executor failures falling back)
        // shows up in `octavius_perf_snapshot` even when nobody is reading the
        // logs. Keyed `render.frames.*` so they sort next to the render phases.
        self.increment(match timing.backend() {
            octavius_playback::scene::PreviewBackend::Gpu => "render.frames.gpu",
            octavius_playback::scene::PreviewBackend::Cpu => "render.frames.cpu",
        });
    }

    /// Percentile view of every phase that has samples.
    ///
    /// Keys are `"<phase>.p50"`, `"<phase>.p95"` and `"<phase>.max"`, in
    /// microseconds, so a caller can read a p95 without parsing a structure.
    pub(crate) fn percentile_samples(&self) -> std::collections::HashMap<String, u64> {
        let samples = self.samples.lock();
        let mut out = std::collections::HashMap::new();
        for (phase, ring) in samples.iter() {
            if let Some((p50, p95, max)) = ring.percentiles() {
                out.insert(format!("{phase}.p50"), p50);
                out.insert(format!("{phase}.p95"), p95);
                out.insert(format!("{phase}.max"), max);
            }
        }
        out
    }

    /// Count one published frame toward the rolling rate window.
    pub(crate) fn note_publish(&self) {
        self.throughput.lock().note_publish();
    }

    /// Achieved frames per second ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â1000 over the rolling window.
    pub(crate) fn achieved_fps_milli(&self) -> u64 {
        self.throughput.lock().read_fps_milli()
    }
}

/// Record a per-frame phase duration. Takes the start `Instant` so the tap site
/// stays a single call; the `Instant::now()` cost is the same as any timer.
pub(crate) fn trace_perf(state: &AppState, phase: &'static str, start: std::time::Instant) {
    state.perf.record(phase, start.elapsed().as_micros() as u64);
}

/// Bump a monotonic render-loop event counter (emitted / dropped-stale /
/// overrun). Single call at the site, like `trace_perf`.
pub(crate) fn trace_counter(state: &AppState, counter: &'static str) {
    state.perf.increment(counter);
}

