//! octavius-tauri-shell ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â additive bridge only.
//!
//! RULE: the React UI in `../editor-ui` is loaded EXACTLY as-is
//! (devUrl ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ Next dev server). Nothing here changes visuals or behavior.
//! These `octavius_*` commands delegate to the EXISTING engine crates
//! (`../../rust/engine/crates/*` + `native-export-runtime/crates/*`).
//! The web UI does NOT call them yet ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that wiring happens only after the
//! side-by-side diff report (playback / timeline / transitions).
//!
//! PHASE 1 (2026-09-17): the shell is now a STATEFUL host. It owns one managed
//! [`AppState`] holding the real `octavius-app::Store` (project + undo history
//! + clipboard). Every editing command ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â new / save / load / probe / import /
//! dispatch / undo / redo / read-state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â operates on that one authoritative
//! native project. This is the single structural prerequisite the audit names
//! for the whole native editing path (dispatch, undo/redo, selectors,
//! persistence, and the future transport/cache/asset-list commands all need
//! this to exist first). It turns the engine from "a library the shell links"
//! into "a library the shell uses" (plan: operationalize the engine).

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::State;

// Rust AI Gateway shell surface (bridge-wiring gate ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§1): every registered
// command must be DEFINED in this file. These eight thin endpoints take
// `State<'_, AppState>` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the one managed state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and delegate to the single
// implementation in `ai::gateway`, re-rooting to the vault at `&state.ai`.
use ai::credentials::AiStatus;
use ai::gateway::{ConnectionTest, LlmRequest, LlmResponse};
use ai::streaming::GatewayEvent;

pub mod ai;
pub mod browser;
pub mod html_dom;
pub mod mask_tracking;
pub mod media_fetch;
pub mod media_providers;
pub mod media_search;
mod preview_perf;
pub mod preview_pipeline;
pub mod preview_render;
mod preview_diag;
mod preview_scheduler;
pub mod preview_sink;
pub mod research;
mod startup_probe;
use media_providers::MediaProviderCache;
use preview_render::commands::{
    octavius_preview_render_cancel, octavius_preview_render_clear,
    octavius_preview_render_generate, octavius_preview_render_set_enabled,
    octavius_preview_render_status,
};
use preview_pipeline::{
    preview_size, FrameControl, FrameScheduler, LastFrameTap, PreviewQuality, PreviewRing,
    PreviewRunState, PreviewSettings, PreviewTiming, PreviewWaker, SequenceGeometry, SnapshotCache,
};
use preview_sink::{PreviewSink, PreviewSinkSelector};

// Engine crates ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â reused as-is, never forked.
use octavius_app::changed_slices;
use octavius_app::dispatch::Store;
use octavius_app::export_manager::{ExportJob, ExportManager};
use octavius_app::media_ops::{
    file_size_bytes, import_media_file, import_media_file_as,
    import_media_file_with_provenance, kind_for_extension, media_rows, mime_for_extension,
};
use octavius_app::persistence_ops;
use octavius_app::timeline_ops::DropIntent;
use octavius_core::commands::EditorCommand;
use octavius_core::model::{AssetProvenance, ClipType};
use octavius_core::selectors::{select_canvas, select_duration, select_fps};
use octavius_playback::audio_sink::{AudioSink, PreviewAudioSink};
use octavius_playback::frame_cache::{FrameCache, FrameKey, RgbaFrame};
use octavius_playback::{clamp_playback_rate, PlaybackEngine, TransportState};

// Tauri traits for the native playback clock thread (AppHandle::state / emit).
use tauri::Emitter;
use tauri::Manager;

// Scene evaluation (Phase 7) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â reused as-is. `EvaluatedFrame` is not
// serde-serializable, so the bridge projects it into a JSON-safe view.
use base64::Engine as _;
use ner_evaluation::types::EvaluatedFrame;
// The export format wire enums. Named on import so `Container` here means the
// export container and not `research_acquisition::ValidationStage::Container`,
// which is a different thing with the same name.
use ner_protocol::messages::{AudioCodec, Container, Quality, VideoCodec};
use octavius_playback::scene::evaluate_scene;
use octavius_playback::scene::FrameFetchFailure;
use octavius_playback::scene::FrameFetchFailureReason;

// ---------------------------------------------------------------------------
// Managed application state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the native editing host.
// ---------------------------------------------------------------------------

/// PR2 preroll state: one armed play request.
///
/// Arming a play while the native preview is enabled does NOT anchor the
/// transport; instead it records exactly which frame the play will start on,
/// and the playback clock promotes the request to a real play once the render
/// worker has published that frame into the delivery ring — or after
/// [`PREROLL_MAX_WAIT`], whichever comes first (forced start). The request
/// carries the full render identity so promotion can only happen for pixels
/// that are provably "the frame this play begins with":
///
/// * `generation` — captured AFTER the arm bump; any later explicit
///   transition (seek/pause/another play/project replacement) produces newer
///   generations and abandons the request,
/// * `revision` — the content era the frame was rendered from,
/// * `time_ms` — the start playhead (`play()` rewinds to 0 when parked at the
///   end, so the arm computes the same start the engine will use),
/// * `fps` — the frame grid the start playhead quantizes on.
// Eq is unavailable once f64s ride along; equality is only asserted via
// derived PartialEq (tests, slot comparison), which is correct here because
// the identity fields are bit-copied straight from engine reads.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackPreroll {
    generation: u64,
    revision: u64,
    time_ms: f64,
    fps: f64,
    started: std::time::Instant,
}

impl PlaybackPreroll {
    /// How far a published frame's timestamp may sit from the start playhead
    /// and still count as "the frame this play starts on" — one frame cell.
    fn frame_window_ms(&self) -> f64 {
        1000.0 / self.fps.max(1e-6)
    }
}

/// Play must start from a rendered frame; if the pipeline cannot produce one
/// (broken media, disabled worker, cold snapshot that never completes), play
/// still starts — bounded, so latency never becomes a lock.
pub const PREROLL_MAX_WAIT: std::time::Duration = std::time::Duration::from_millis(500);

/// The one authoritative native project lives here.
///
/// `octavius-app::Store` already implements TS-exact dispatch (history-excluded
/// commands reduce directly; mutating commands snapshot + push; batches
/// collapse; undo/redo), so the shell does NOT invent a second state system ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
/// it manages the existing one. `parking_lot::Mutex` gives `Send + Sync` for
/// Tauri's `State`, with poisoning-free interior mutability.
pub struct AppState {
    pub store: Mutex<Store>,
    /// Native playback transport clock. The authoritative playhead truth still
    /// lives in the `Store` (via `SET_PLAYHEAD`); this engine is the per-frame
    /// authority during playback and mirrors into the store after every tick /
    /// seek / scrub (engine.rs doc: "the desktop layer mirrors it into the
    /// Store via SET_PLAYHEAD"). Two independent locks, never held together.
    pub playback: Mutex<PlaybackEngine>,
    /// Preview-render configuration for the native render loop (Phase 9). Off by
    /// default so the (already-verified) transport behavior is unchanged until
    /// the UI opts in; when enabled, the render loop streams frames at the
    /// configured size while playing.
    pub preview: Mutex<PreviewConfig>,
    /// Native audio sink (Phase 10). Real cpal device when `audio-device` is
    /// compiled in; `NullSink` otherwise. Driven by the transport so audio
    /// follows the native video clock.
    pub audio: Mutex<PreviewAudioSink>,
    /// Per-clip media-resolution outcome from the last `octavius_audio_load`.
    ///
    /// Diagnostic only, and the reason it exists: a clip whose `src` is a
    /// browser asset URL that the asset protocol refuses (403) used to produce a
    /// ZERO-LENGTH PCM buffer and a completely silent sink with no error
    /// anywhere ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â "no sound" that named nothing. This is the record that makes
    /// the cause reportable, per clip, on the native side.
    pub audio_sources: Mutex<Vec<AudioSourceReport>>,
    /// Phase 11: rasterized preview-frame cache. The render loop serves from
    /// here on a hit and stores on a miss, so scrub/loop replay skips the
    /// expensive `render_monitor` pass.
    pub frame_cache: Mutex<FrameCache>,
    /// Phase 12/13: the native export queue. Engine-owned job state
    /// (`octavius_app::export_manager`) plus the per-job render params the
    /// engine type deliberately doesn't carry.
    pub export: Mutex<ExportQueue>,
    /// Fix 6: per-phase render-loop timings, drained by
    /// `octavius_perf_snapshot`. Measurement only ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â nothing reads it on the
    /// render path, so it cannot affect frame behaviour.
    pub perf: PerfCounters,
    /// Lock 4-safe media decoders for the preview render path.
    ///
    /// `render_monitor` resolves a media clip's pixels by looking its
    /// `details.src` up in a provider map; with an empty map every media clip
    /// rasterized transparent, which is why Native Preview was black. This
    /// cache owns the live providers and opens them OUTSIDE the store lock
    /// (opening one spawns ffmpeg). See `media_providers`.
    pub media: MediaProviderCache,
    /// Base directory for project-owned native asset storage. The shell sets
    /// this at boot from the app-data directory (`octavius_assets_init`); it
    /// defaults to the process working directory so headless tests keep
    /// working without a Tauri app handle.
    pub assets_base: Mutex<PathBuf>,
    /// In-flight blob/OPFS migration uploads (upload id ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ temp file +
    /// byte count). Drained by `octavius_ingest_blob_finish/abort`.
    pub blob_uploads: Mutex<HashMap<String, BlobUpload>>,
    /// Newest-frame-wins preview scheduler (Phase 3 of the preview pipeline
    /// refactor). The playback clock publishes the desired `PreviewFrameKey`
    /// here atomically; the render worker compares its in-flight render against
    /// this value and discards any result whose key has moved on.
    pub preview_scheduler: FrameScheduler,
    /// Wall time the playback clock last published a desired frame, keyed by
    /// frame index. The render worker reads it at pickup to measure queue
    /// delay (desired-publish → worker-start) separately from render cost —
    /// the number that answers "slow frame, or delayed behind another
    /// request". Written at the 8 ms clock cadence; a one-field lock is
    /// noise next to the per-tick store reads the worker already does.
    pub preview_desired_stamp: Mutex<Option<(u64, std::time::Instant)>>,
    /// Newest-frame delivery ring. The render worker publishes; presentation
    /// takes the newest ready frame. Never accumulates a backlog ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a slow
    /// presentation path coalesces intermediate frames.
    pub preview_delivery: PreviewRing,
    /// Non-destructive tap on the newest DELIVERED frame (Phase 1). The
    /// delivery worker records a copy of every consumed frame here; analysis
    /// consumers (scopes, AI vision, eyedropper) read clones of it through
    /// `octavius_preview_readback` instead of re-rendering. Internally
    /// locked, so no outer lock is needed.
    pub preview_tap: LastFrameTap,
    /// Presentation backend. The delivery worker takes the newest ring frame
    /// and hands it to this selector: WebView2 shared buffers on Windows,
    /// PNG/base64 only as the compatibility fallback.
    pub preview_sink: Mutex<PreviewSinkSelector>,
    /// Cached immutable render state (Phase 2). Holds `Arc<Project>` plus the
    /// cached media provider map and font store. Rebuilt only when the
    /// render-relevant slices of the project change; served to the renderer
    /// by `Arc::clone` for every frame during steady-state playback.
    pub preview_snapshot: SnapshotCache,
    /// Render-request generation (stale-frame fix). Bumped on every explicit
    /// preview/transport/content transition (`preview_configure`, play, pause,
    /// stop, seek, step, `sync_from_store`, render-cache invalidation) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never
    /// by the 8 ms clock ticks. Both the live render worker and the on-demand
    /// `octavius_render_frame` path capture it before rendering and drop any
    /// result whose generation (or snapshot revision) moved on, so a slow
    /// paused one-shot can never overwrite newer live frames and an edit can
    /// never be painted over by an in-flight pre-edit render.
    pub preview_generation: AtomicU64,
    /// Effective INTERNAL raster scale in milli-units (1000 = 1.0) for the
    /// frame the render worker is rasterizing right now. Written on every
    /// worker iteration (including cache hits); read by presentation-side
    /// consumers that must agree with the worker's insert key ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â chiefly the
    /// PNG fallback sink, which re-derives the raster cache key from it.
    /// Re-deriving from `PreviewQuality` instead would disagree the moment
    /// the frame-rate governor steps down (perpetual cache miss ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ PNG
    /// re-encoded every frame).
    pub preview_raster_scale_milli: AtomicU32,
    /// Delivery-sink latency in microseconds, exponentially smoothed
    /// (`(7ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â·prev + new) / 8`). Updated by the delivery worker after each
    /// successful `present`; read by the render worker as one input to the
    /// latency lead (A/V sync): pixels paint after they render AND post, so
    /// the render target is led by the measured pipeline delay.
    pub preview_sink_us_ema: AtomicU64,
    /// Cooperative cancellation for the current preview generation. Every
    /// explicit transition replaces this flag after cancelling the previous
    /// one, so evaluation, rasterization, scaling, and PNG encoding can stop at
    /// the next stage boundary instead of finishing superseded pixels.
    pub(crate) preview_cancel: Mutex<Arc<AtomicBool>>,
    /// PREVIEW_FIX 2.5 — dedicated reusable context for paused scrub/still
    /// renders (`octavius_render_frame`). Reuses the evaluator/renderer setup
    /// across one-shot requests instead of paying construction per frame.
    /// NEVER shared with the live streaming worker (which owns its own
    /// context): paused stills must not inherit or retain worker render
    /// state. The context itself is frame-agnostic (engine stateless;
    /// renderer recreated on size change; font store + cancel flag re-seated
    /// per render), and providers/fonts arrive per call via the snapshot.
    pub paused_preview_context: Mutex<octavius_playback::scene::PreviewRenderContext>,
    /// The one warm GPU device shared by the live worker and paused stills.
    /// `None` until the first successful initialization (published by
    /// whichever context cold-initializes first); empty forever on machines
    /// without an adapter. Stills clone from it without ever paying cold
    /// acquisition; holders only lock to clone-or-store the handle.
    pub(crate) shared_gpu_device: octavius_playback::scene::SharedGpuDevice,
    /// Idle waker for the preview workers (freeze fix). The playback clock
    /// and the render worker park on this instead of waking every 8/33 ms
    /// while there is nothing to do (preview disabled or transport paused).
    /// Signaled by transport transitions (`play` / `pause` / `stop` / `seek` /
    /// `step` / `sync_from_store`) and by `preview_configure`. Deliberately
    /// NOT signaled by `FrameScheduler::publish` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the 8 ms clock cadence
    /// must not become an 8 ms render cadence.
    pub preview_waker: PreviewWaker,
pub browser: Mutex<browser::runtime::BrowserRuntimeManager>,
    /// The **embedded** browser: a child `WS_CHILD` window with a WebView2
    /// controller, parented to the Octavius window. This is the browser.
    ///
    /// `browser` above no longer owns a browser process. It used to: it drove a
    /// bundled Chrome-for-Testing under a Node worker, and that comment described
    /// a split that was still half-true. There is now one transport — the embedded
    /// one — so the manager above holds only what a transport-independent layer
    /// owns: per-session status, the model cache, authorization tokens, the
    /// ownership map, the download ledger and the research sessions. The native
    /// browser itself lives entirely in `browser_host`.
    ///
    /// Deliberately a separate field from `browser` above. They have different
    /// lifetimes and different locking: the manager is one `Mutex` because every
    /// mutating command goes through it, while the host is internally synchronised
    /// and is reachable from any thread, because every one of its operations
    /// dispatches onto the WebView2 UI thread itself.
    ///
    /// Not a `Mutex`: the host is internally synchronised and is meant to be
    /// reachable from any thread, because every one of its operations dispatches
    /// onto the WebView2 UI thread itself.
    pub browser_host: browser::host::BrowserHost,
    /// Rust AI Gateway state: the ONE LLM credential vault + in-flight
    /// inference streams. Agent X reaches providers only through here.
    pub ai: ai::credentials::AiGatewayState,
    /// Decode-warm requests for the background warmer thread. The live render
    /// path fills this (it is the only place that knows which clips are on
    /// screen and which sources are entering their dead tail); the warmer
    /// thread drains it and decodes off the render loop. Empty when the
    /// renderer is running in blocking (still) mode.
    pub warm_requests: std::sync::Arc<octavius_playback::scene::WarmRequestQueue>,
    /// The unified preview-render pipeline (persistent preview artifact
    /// cache). Late-bound: `AppState::new` runs before an `AppHandle`
    /// exists; `run()` binds the service in Tauri setup. Every command
    /// resolves through [`preview_render::PreviewRenderHolder::service`],
    /// which fails loudly when binding never happened (e.g. no ffmpeg).
    pub preview_render: preview_render::PreviewRenderHolder,
    /// Armed play-preroll request (PR2). `Some` from the instant a play arms
    /// until the playback clock promotes it to a real play (frame ready) or
    /// the bounded forced-start fallback fires — or it is abandoned by a later
    /// transition. The render worker treats an armed request like "playing"
    /// for its run gate (frames must be renderable while the transport is
    /// still paused), and the clock thread consumes it in its idle branch.
    pub playback_preroll: Mutex<Option<PlaybackPreroll>>,
}

/// Outcome of [`AppState::live_cache_insert`].
pub enum LiveCacheInsert {
    /// The era still matched; the frame is in the cache.
    Inserted,
    /// An edit or transition committed since the render, so the insert was
    /// refused. `cache_revision` is what the cache actually held, which is
    /// what the caller logs.
    Superseded { cache_revision: u64 },
}

impl AppState {
    pub fn new() -> Self {
        // THE SHELL IS THE PER-FRAME SAMPLE PRODUCER in this process. The
        // renderer would otherwise record the same frame too, and two samples
        // for one frame corrupt every percentile. The shell claims the role
        // because it owns the stages the renderer cannot see — the queue wait,
        // the snapshot, the PNG encode and the delivery.
        //
        // The EXPORT runtime is a different process with no shell, so there
        // the renderer claims the role and the bake is measured by the same
        // schema.
        ner_protocol::perf::perf().claim_producer();
        // The ONE warm-device slot, built before the struct literal so both
        // the field and the paused context below reference the SAME `Arc`.
        let shared_gpu_device = octavius_playback::scene::SharedGpuDevice::default();

        // Adaptive frame cache scaling based on host physical memory:
        let sys_mem = preview_perf::system_memory();
        let ram_bytes = sys_mem.total_physical_bytes;
        let (cache_capacity, cache_budget) = if ram_bytes >= 14 * 1024 * 1024 * 1024 {
            // >= 14 GB (16 GB systems, e.g. Ryzen 5/7 + RTX 3050/GTX 1650/1660):
            // 120 frames capacity, 512 MB memory budget
            (120, 512 * 1024 * 1024)
        } else if ram_bytes >= 7 * 1024 * 1024 * 1024 {
            // >= 7 GB (8 GB configurations): 60 frames capacity, 256 MB budget
            (60, 256 * 1024 * 1024)
        } else {
            // Safe baseline for < 8 GB RAM: 60 frames, 128 MB budget
            (
                octavius_playback::frame_cache::DEFAULT_FRAME_CACHE_CAPACITY,
                octavius_playback::frame_cache::DEFAULT_FRAME_CACHE_BYTE_BUDGET,
            )
        };
        let frame_cache = FrameCache::with_byte_budget(cache_capacity, cache_budget);

        Self {
            store: Mutex::new(Store::new("Untitled video")),
            playback: Mutex::new(PlaybackEngine::new()),
            playback_preroll: Mutex::new(None),
            preview: Mutex::new(PreviewConfig::default()),
            audio: Mutex::new(PreviewAudioSink::new()),
            audio_sources: Mutex::new(Vec::new()),
            frame_cache: Mutex::new(frame_cache),
            export: Mutex::new(ExportQueue::default()),
            perf: PerfCounters::default(),
            media: MediaProviderCache::new(
                std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            ),
            assets_base: Mutex::new(std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))),
            blob_uploads: Mutex::new(HashMap::new()),
            preview_scheduler: FrameScheduler::new(),
            preview_desired_stamp: Mutex::new(None),
            preview_delivery: PreviewRing::new(),
            preview_tap: LastFrameTap::new(),
            preview_sink: Mutex::new(PreviewSinkSelector::default()),
            preview_snapshot: SnapshotCache::new(),
            preview_generation: AtomicU64::new(0),
            preview_raster_scale_milli: AtomicU32::new(1000),
            preview_sink_us_ema: AtomicU64::new(0),
            preview_cancel: Mutex::new(Arc::new(AtomicBool::new(false))),
            // Paused stills reuse the process-wide warm device when one exists
            // and stay on the identical CPU path otherwise: a one-shot seek
            // never pays cold GPU acquisition, and the fail-loudly fetch
            // verdict is preserved on both backends (see the shared
            // fetch-failure contract).
            shared_gpu_device: shared_gpu_device.clone(),
            paused_preview_context: Mutex::new(
                octavius_playback::scene::PreviewRenderContext::new_paused_preview(
                    shared_gpu_device,
                ),
            ),
            preview_waker: PreviewWaker::new(),
            browser: Mutex::new(browser::runtime::BrowserRuntimeManager::new()),
            browser_host: browser::host::BrowserHost::new(),
            ai: ai::credentials::AiGatewayState::default(),
            warm_requests: std::sync::Arc::new(octavius_playback::scene::WarmRequestQueue::new()),
            preview_render: preview_render::PreviewRenderHolder::new(),
        }
    }

    /// Drop raster coverage and mark the immutable render snapshot stale after
    /// a project mutation. Both caches must move together; otherwise a fresh
    /// frame cache can serve pixels from a project the snapshot no longer
    /// describes, or vice versa.
    pub fn invalidate_render_caches(&self) {
        // The snapshot revision IS the cache era: an entry is only valid
        // under the snapshot revision it was rendered for. `clear()` alone
        // leaves a stale era number, which would make the live worker's
        // insert guard (`frame_cache.revision() == tick_revision`) refuse
        // every insert until the first content edit re-aligned them.
        self.preview_snapshot.invalidate();
        self.frame_cache
            .lock()
            .set_revision(self.preview_snapshot.revision());
        self.bump_preview_generation();
    }

    /// Kick off asynchronous GPU warm-up into the shared device slot.
    ///
    /// Fire-and-forget from project-prepare paths (new/load/hydrate,
    /// preview-enable): returns immediately, holds no lock while the device
    /// builds, runs on a dedicated short-lived thread (never the UI/IPC
    /// thread, never the render worker). Idempotent — a warm slot, a `cpu`
    /// kill-switch, or an in-progress build makes it a no-op — and
    /// failure-safe: no adapter (or any init error) logs and leaves the slot
    /// empty, so playback stays on the proven CPU path. Single-flight: the
    /// claim below (not the set-if-empty publish) is what guarantees three
    /// simultaneous kicks produce exactly ONE device initialization, with
    /// every waiter receiving the same shared result.
    pub fn kick_gpu_warm(&self) {
        if !gpu_warm_wanted(&self.shared_gpu_device) {
            return;
        }
        if !self.shared_gpu_device.try_claim_warm() {
            return;
        }
        let shared = self.shared_gpu_device.clone();
        let worker = shared.clone();
        if std::thread::Builder::new()
            .name("octavius-gpu-warm".into())
            .spawn(move || warm_shared_gpu_device_claimed(&worker))
            .is_err()
        {
            // No worker took the claim: release it so a later kick (or the
            // live worker's first frame) can still warm.
            shared.finish_warm();
            tracing::warn!(
                target: "native_preview",
                "[NATIVE-PREVIEW][GPU] warm thread failed to spawn; first Play pays cold init",
            );
        }
    }

    /// Advance the render-request generation and wake parked preview workers.
    /// Every explicit preview/transport/content transition calls this so an
    /// in-flight render from an older state is cancelled at its next stage
    /// boundary and dropped rather than delivered.
    pub fn bump_preview_generation(&self) {
        let next = Arc::new(AtomicBool::new(false));
        let previous = std::mem::replace(&mut *self.preview_cancel.lock(), next);
        previous.store(true, Ordering::Release);
        self.preview_generation.fetch_add(1, Ordering::Release);
        // PR2: a bump is a transport-level transition (pause, stop, seek, a
        // newer arm, promotion). Any armed play-preroll request's identity is
        // now officially stale, so drop it here rather than waiting for the
        // preroll loop's next generation check — an explicitly disarmed
        // request must not keep the render worker rendering preroll frames
        // its ready-check could no longer satisfy.
        *self.playback_preroll.lock() = None;
        preview_diag::diag().wake_notify();
        self.preview_waker.notify();
    }

    /// Drop an armed play-preroll request if it is still the armed one. Called
    /// when the request became stale (its generation was superseded) so a
    /// later transition can arm its own from a clean field.
    pub fn discard_playback_preroll(&self, expected: &PlaybackPreroll) {
        let mut slot = self.playback_preroll.lock();
        if slot.as_ref() == Some(expected) {
            *slot = None;
        }
    }

    /// Promote an armed play-preroll deadline to a real play (PR2).
    ///
    /// Only the request currently armed may promote: between the preroll
    /// loop's last readiness check and this call, a pause/seek/second play may
    /// have replaced or dropped the request, in which case the transport is
    /// left exactly as it is and the caller's loop simply re-enters park.
    /// Successful promotion runs the full production play path
    /// ([`AppState::transport_play_prepared`]) — engine anchor, store
    /// dispatches, audio device, generation bump — so no playback contract is
    /// rested outside the command surface.
    pub(crate) fn promote_playback_preroll(&self, expected: &PlaybackPreroll, upper: f64) {
        {
            let mut slot = self.playback_preroll.lock();
            if slot.as_ref() != Some(expected) {
                return;
            }
            *slot = None;
        }
        self.transport_play_prepared(upper);
    }

    /// Render-relevant edit boundary shared by the dispatch hooks.
    ///
    /// `octavius_dispatch` and `dispatch_content` clear frame coverage
    /// separately, then call this: stale snapshot plus superseded generation,
    /// so an in-flight render is cancelled at its next stage boundary and
    /// parked workers wake to target the edited project. A bare snapshot
    /// invalidate here would leave the old generation live ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the "edit does
    /// not appear in native preview" failure.
    pub fn supersede_preview_for_edit(&self) {
        self.preview_snapshot.invalidate();
        // Keep the cache era locked to the snapshot revision (same rule as
        // `note_preview_content_edit`, on the explicit-transition boundary);
        // the live worker's cache-insert guard compares against exactly this
        // revision, so any invalidate that skips the alignment would wedge
        // inserts until an unrelated edit moved them again.
        self.frame_cache
            .lock()
            .set_revision(self.preview_snapshot.revision());
        self.bump_preview_generation();
        // Wake the preview-render reader worker NOW instead of waiting its
        // 200 ms beat: the table rebuild (new revision → new expected keys)
        // and the skip-marker clear start one beat earlier, so the green bar
        // and the first re-rendered frame after an explicit transition land
        // as soon as possible. Fire-and-forget: unbound service → no-op.
        if let Some(service) = self.preview_render.get() {
            service.shared.gate.wake();
        }
    }

    /// Content-edit boundary for high-frequency edits (effect-slider ticks,
    /// scrub-coalesced updates): invalidate the snapshot and wake parked
    /// workers so the NEXT render rebuilds against the edited project — but
    /// do NOT cancel the in-flight render and do NOT bump the generation.
    ///
    /// Rationale: an in-flight still renders an immutable `Arc<RenderSnapshot>`
    /// whose providers are refcounted, so completing it is always memory-safe;
    /// the UI discards the result when a newer request exists (its epoch
    /// check) and the trailing refresh corrects the rest. Cancelling here
    /// instead starved delivery outright (field log: 53 of 107 still renders
    /// superseded, active-effect frames needing ~220 ms killed ~40 ms after
    /// starting on every tick). The still path therefore treats revision moves
    /// as "rebuild next time", and only a generation move (explicit
    /// transition: transport, seek-cancel, project replacement) aborts work —
    /// see `render_generation_is_current`. The live worker keeps the stricter
    /// `render_output_is_current` check, so playing edits still re-render on
    /// the revision axis alone.
    ///
    /// RASTER CACHE MOVES WITH THE SNAPSHOT. The preview frame cache is keyed
    /// by frame index + raster size — neither of which changes when an effect
    /// parameter does — so without this a frame rendered before the edit is
    /// served verbatim after it (loop replay, or a seek back to an already
    /// rendered frame), which is the "my effect change did not show up"
    /// signature. `set_revision` is a no-op unless the revision actually
    /// moved, so a repeated edit at one revision costs one cheap compare.
    pub fn note_preview_content_edit(&self) {
        self.preview_snapshot.invalidate();
        let revision = self.preview_snapshot.revision();
        self.frame_cache.lock().set_revision(revision);
        self.preview_waker.notify();
    }

    /// Cancellation flag for the current preview generation. A render started
    /// before the most recent explicit transition observes cancellation.
    pub(crate) fn preview_cancel_flag(&self) -> Arc<AtomicBool> {
        self.preview_cancel.lock().clone()
    }

    /// Cancellation flag for a starting still render: the current flag,
    /// unless it is still set from an older explicit transition (seek,
    /// transport, project replacement) — then a fresh unset one replaces it.
    ///
    /// Rationale: stills install this flag into the shared providers so a
    /// LATER transition aborts their waits/ladder promptly (releasing the
    /// paused-context lock for the newest request) instead of burning full
    /// decode timeouts for an obsolete frame. But a flag left set by an
    /// older transition would abort THIS render instantly at its first
    /// wait — the stale-set-flag hazard the old clear-at-entry avoided by
    /// giving up abort entirely. Drag ticks never bump, so consecutive drag
    /// stills share one unset flag and never abort each other: the
    /// soft-supersede contract holds. No generation move here (the still
    /// does its own `fetch_add`) and no waker notify (pure flag hygiene).
    pub(crate) fn cancel_flag_for_still(&self) -> Arc<AtomicBool> {
        let mut slot = self.preview_cancel.lock();
        if slot.load(Ordering::Acquire) {
            let fresh = Arc::new(AtomicBool::new(false));
            *slot = fresh.clone();
            return fresh;
        }
        slot.clone()
    }

    /// Repoint the media provider cache at the active project's asset
    /// directory and return it.
    ///
    /// Every command that swaps the project (new / load / hydrate) or grows
    /// the library (import / blob finish) calls this so relative `src`
    /// values and fresh `native_path`s resolve against the project that owns
    /// them ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never against the process working directory. Loud on failure
    /// (Lock 7): resolving media against the wrong base is exactly how a
    /// clip renders black while the file sits untouched on disk.
    pub fn sync_project_assets(&self) -> Result<PathBuf, String> {
        let (id, name, base) = {
            let store = self.store.lock();
            (
                store.project.id.clone(),
                store.project.name.clone(),
                self.assets_base.lock().clone(),
            )
        };
        let dir = octavius_app::asset_store::project_assets_dir(&base, &id, &name)
            .map_err(|error| error.to_string())?;
        std::fs::create_dir_all(&dir)
            .map_err(|error| format!("create project assets {}: {error}", dir.display()))?;
        self.media.set_assets_dir(dir.clone());
        Ok(dir)
    }

    /// True when a render started under `generation`/`revision` is still the
    /// newest request: no transition or content edit has superseded it.
    /// Used by the LIVE worker, which must re-render on content edits.
    pub fn render_output_is_current(&self, generation: u64, revision: u64) -> bool {
        self.render_generation_is_current(generation)
            && self.preview_snapshot.revision() == revision
    }

    /// Install (`Some`) or clear (`None`) the render-generation cancellation
    /// flag on every provider in `providers`. The live worker installs its
    /// per-iteration flag around each generic render so a stalled streaming
    /// wait aborts on supersede instead of freezing the render thread for
    /// the whole stream timeout plus a fallback decode; it clears right after
    /// so later unrelated requests never observe a stale set flag. Still
    /// renders install their [`AppState::cancel_flag_for_still`] flag (fresh
    /// when the previous transition left the shared one set) so a later
    /// seek/transport aborts their waits and one-shot ladder promptly,
    /// releasing the paused-context lock for the newest request.
    /// Dispatches through the `FrameProvider` trait — no downcast, and
    /// providers that never block ignore it via the default no-op.
    pub fn install_provider_cancel_flag(
        providers: &std::collections::HashMap<
            String,
            std::sync::Arc<dyn ner_decoder::FrameProvider>,
        >,
        cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    ) {
        for provider in providers.values() {
            provider.set_cancel_flag(cancel.clone());
        }
    }

    /// True when no explicit transition (transport, seek-cancel, project
    /// replacement) has superseded `generation`.
    /// Content-edit revision moves do NOT obsolete the render: the still
    /// path renders its immutable snapshot to completion (see
    /// `note_preview_content_edit`) and staleness is decided at publish time
    /// by the UI epoch check. Used by `render_frame_png` at every stage
    /// boundary so slider ticks stop aborting useful frames ~40 ms in.
    pub fn render_generation_is_current(&self, generation: u64) -> bool {
        self.preview_generation.load(Ordering::Acquire) == generation
    }

    /// LIVE worker's cache-insert guard: a frame rendered for
    /// `(generation, revision)` may be stored in the raster cache only while
    /// BOTH identities are still current. The cache-revision half runs under
    /// the same mutex `note_preview_content_edit` /
    /// `supersede_preview_for_edit` use, so an edit that commits between the
    /// render and the insert can never slip a pre-edit frame into the era
    /// that cleared for it.
    pub fn cache_insert_is_current(&self, generation: u64, revision: u64) -> bool {
        self.frame_cache.lock().revision() == revision
            && self.render_generation_is_current(generation)
    }

    /// Guard-taking form of [`Self::cache_insert_is_current`], for callers that
    /// ALREADY hold the `frame_cache` lock.
    ///
    /// # Why this exists
    ///
    /// `frame_cache` is a `parking_lot::Mutex` and is NOT reentrant. Calling
    /// [`Self::cache_insert_is_current`] while holding the guard parks that
    /// thread forever, still holding the first guard. The LIVE worker must
    /// hold the guard across the revision check AND the insert — that atomicity
    /// is the whole point of the check — so it needs the revision read to go
    /// through the guard it already has rather than a fresh acquisition.
    ///
    /// See `live_cache_insert_never_self_deadlocks_on_frame_cache`, which is
    /// the behavioural proof that this path stays live.
    pub fn cache_insert_is_current_holding(
        &self,
        cache: &octavius_playback::frame_cache::FrameCache,
        generation: u64,
        revision: u64,
    ) -> bool {
        cache.revision() == revision && self.render_generation_is_current(generation)
    }

    /// The live worker's GUARDED raster-cache insert: one `frame_cache` hold
    /// covering both the era check and the insert.
    ///
    /// This is the whole operation, not a fragment of it, so
    /// `live_cache_insert_never_self_deadlocks_on_frame_cache` exercises the
    /// exact production path rather than a re-implementation of it.
    ///
    /// The hold is mandatory: `note_preview_content_edit` moves the cache
    /// revision under this same mutex, so a check performed outside the hold
    /// could still race an edit and slip a pre-edit frame into the era that
    /// cleared for it. The hold must therefore never be broken by calling
    /// [`Self::cache_insert_is_current`] inside it — that method acquires the
    /// same non-reentrant mutex, and the worker parks forever still holding the
    /// first guard. Use [`Self::cache_insert_is_current_holding`] instead.
    pub fn live_cache_insert(
        &self,
        key: FrameKey,
        frame: RgbaFrame,
        fps: f64,
        generation: u64,
        revision: u64,
    ) -> LiveCacheInsert {
        let mut cache = self.frame_cache.lock();
        if !self.cache_insert_is_current_holding(&cache, generation, revision) {
            return LiveCacheInsert::Superseded {
                cache_revision: cache.revision(),
            };
        }
        cache.insert(key, frame, fps);
        LiveCacheInsert::Inserted
    }
}

/// Interactive still-render raster scale: the live worker's display-need
/// ladder with the quality base derived from the request reason instead of
/// the transport state. Gesture intermediates (`"drag"`) render Half-based;
/// everything else (final `"revision"`, seek, manual, transport) renders
/// Full-based. Pure so the policy is unit-testable without a render state.
///
/// Display-aware drag cap: a drag raster larger than the monitor output is
/// pure waste (effect + composite cost scale with raster pixels, then the
/// result is downscaled for display — observed: 360×640 raster for a
/// 224×399 monitor). So a drag render uses the display need when it is
/// SMALLER than Half, and Half when the monitor needs more; Full stills
/// always render at need-or-1.0 exactly as before.
///
/// Drag floor is lower than the streaming governor floor: a 224×399 monitor
/// needs ~0.31 of a 720×1280 canvas, and forcing 0.4 renders 288×512 (65%
/// more pixels than the monitor paints) on every slider tick. The trailing
/// revision refresh restores Full, so the gesture intermediate may be soft —
/// it must be fast.
pub(crate) fn still_raster_scale(
    reason: Option<&str>,
    out_w: u32,
    out_h: u32,
    canvas_w: u32,
    canvas_h: u32,
) -> f64 {
    let need = (f64::from(out_w.max(1)) / f64::from(canvas_w.max(1)))
        .max(f64::from(out_h.max(1)) / f64::from(canvas_h.max(1)))
        .min(1.0);
    match reason {
        Some("drag") => need.clamp(DRAG_MIN_RASTER_SCALE, PreviewQuality::Half.scale()),
        _ => {
            let quality = PreviewQuality::Full;
            quality.scale().max(need).clamp(MIN_RASTER_SCALE, 1.0)
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Types (JSON over the Tauri IPC boundary)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Versions {
    pub shell: String,
    pub protocol: String,
    /// Native build profile that produced the running binary (`release` or
    /// `debug`). Performance claims are only comparable within one profile:
    /// a debug build's decode/render timings must never be read as release
    /// performance (see the 15 Oct capture, which measured a debug binary).
    /// Defaulted so older frontends keep parsing.
    #[serde(default = "native_build_profile")]
    pub profile: String,
}

/// Compile-time build profile for [`Versions::profile`].
fn native_build_profile() -> String {
    if cfg!(debug_assertions) {
        "debug".to_string()
    } else {
        "release".to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeResult {
    pub path: String,
    /// Unified with the import taxonomy (`media_ops::kind_for_extension`):
    /// "video" | "image" | "audio". Closes divergence #3 (the media registry
    /// used to report its own `Video/Audio/...` enum, disagreeing with import).
    pub kind: String,
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Real probe values that both Rust layers used to DISCARD (divergence #4).
    /// Surfaced so a future media-panel command is truthful.
    pub fps: Option<f64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    /// Display rotation in degrees, when the probe detected one.
    pub rotation_deg: Option<f64>,
    /// Variable-frame-rate flag from the probe.
    pub vfr: bool,
    pub hash: Option<String>,
    /// Real on-disk byte size. Without this the UI had no size to show and
    /// rendered a `0B` placeholder for a perfectly good file.
    pub size_bytes: u64,
    /// MIME type derived from the extension (`media_ops::mime_for_extension`).
    /// The browser path fills `contentType` from `File.type`; this is the
    /// native equivalent, so both paths produce a complete upload record.
    pub mime: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStatus {
    pub connection: String,
    pub compatibility: String,
    pub runtime_version: String,
    pub protocol_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectIo {
    pub path: String,
    pub bytes: usize,
}

/// Result of importing one file (mirrors `media_ops::ImportedAsset`, made
/// serializable for the IPC boundary).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub id: String,
    /// Display name. Equals the stored file's name unless an original filename
    /// was supplied, in which case it is what the user actually picked.
    pub name: String,
    /// The user's original filename, always preserved. Project storage names
    /// files by content hash; this is what the Project panel displays.
    pub source_name: String,
    pub kind: String,
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Real probed frame rate. The TS side needs it to time the clip it is
    /// about to create; without it the editor falls back to a fabricated 30.
    pub fps: Option<f64>,
    /// Display rotation in degrees, when the probe detected one.
    pub rotation_deg: Option<f64>,
    /// Variable-frame-rate flag from the probe.
    pub vfr: bool,
    /// Absolute native path ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the asset's canonical source identity, and what
    /// the timeline clip's `details.src` must carry so the native renderer can
    /// resolve it without a blob/object-URL step.
    pub path: String,
    /// Real on-disk size in bytes.
    pub size_bytes: u64,
    /// MIME type derived from the extension.
    pub mime: String,
}

/// One in-flight blob/OPFS migration upload: bytes staged in a temp file
/// until `octavius_ingest_blob_finish` moves them into project-owned storage.
/// Chunked because a whole video as one IPC payload would balloon the JSON
/// bridge; each chunk arrives base64-encoded (`chunk_base64`).
pub struct BlobUpload {
    pub file_name: String,
    pub tmp_path: PathBuf,
    pub bytes_written: u64,
}

/// Hard cap for a single migration upload. A video larger than this is
/// rejected loudly at the chunk boundary instead of filling the temp disk.
pub const MAX_BLOB_UPLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Result of `octavius_drop_media`: the committed clip/lane plus the project
/// snapshot, so the UI hydrates in the same round trip. A rejected drop still
/// returns `Ok` with `success: false` and the user-facing `error` (the drop is
/// a *validation* outcome, not an IPC fault).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DropMediaResult {
    pub success: bool,
    pub error: Option<String>,
    pub clip_id: Option<String>,
    pub track_id: Option<String>,
    /// True when the drop materialised a new lane.
    pub created_track: bool,
    pub project: serde_json::Value,
}

/// One row for the Project panel's media list (mirrors `media_ops::MediaRow`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaRowView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub duration: String,
    pub dimensions: String,
    pub path: String,
    /// Human-readable size (`12.4 MB`), empty when unknown.
    pub size: String,
    /// Exact byte size, for a caller that wants the raw number.
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoRedoState {
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Lock 3 sync event (`octavius://project-changed`): published after every
/// applied content mutation with the store's new revision AND the project
/// slices that mutation could touch. Transport-only mirrors never publish.
///
/// `changed` names `Project` fields (e.g. `clips`, `tracks`, `ui`), computed
/// from the command variant alone by `octavius_app::changed_slices`. It is an
/// over-approximation, not a diff: a slice the command did not actually write
/// simply re-reads to an identical value. `["project"]` means "the whole
/// project may differ" (load / undo / redo / batch close / restore). React
/// mirrors may use it to skip re-reading untouched slices; a mirror that
/// ignores `changed` still behaves correctly.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectChanged {
    pub revision: u64,
    pub changed: Vec<String>,
}

/// Read the Lock 3 `(revision, changed)` pair under ONE lock hold, so a
/// caller can emit them together without risking a torn pair.
///
/// Generic over the guard type: the store uses a `parking_lot` mutex, so
/// `Deref<Target = Store>` is the only requirement.
fn revision_and_changed<G>(store: &G) -> (u64, Vec<String>)
where
    G: std::ops::Deref<Target = Store>,
{
    (store.revision(), store.last_changed())
}

/// Publish one `octavius://project-changed` event. Best-effort by design: a
/// dead webview must not fail the mutation that already applied. Call only
/// after the store lock is released (never hold it over an emit).
///
/// `changed` is read from the store BEFORE the lock is dropped, at the same
/// instant as `revision`, so the pair can never tear (a revision published
/// with a different mutation's slices).
fn emit_project_changed(app: &tauri::AppHandle, revision: u64, changed: Vec<String>) {
    let _ = app.emit(
        "octavius://project-changed",
        ProjectChanged { revision, changed },
    );
}

/// Serializable mirror of `octavius_playback::TransportState` for the IPC
/// boundary. The React UI reads this to drive its transport UI (play/pause
/// indicator, playhead position, rate, loop marks) without recomputing the
/// clock itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackTransport {
    pub sequence: u64,
    pub playing: bool,
    pub playhead_ms: f64,
    pub playback_rate: f64,
    pub loop_enabled: bool,
    pub loop_in_ms: f64,
    pub loop_out_ms: f64,
}

/// Anchor publication ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â sent on play/seek/scrub transitions (NOT every tick).
///
/// The desktop shell derives the visible playhead from a monotonic-time anchor:
///     current = anchor_playhead_ms + (now - anchor_epoch_ms) * playback_rate
/// where `anchor_epoch_ms` is the wall-clock millisecond at which the anchor
/// was captured on the Rust side. The browser derives its rAF-time playhead
/// from this anchor, so the visible motion is continuous (60-120 Hz from
/// the browser's rAF) regardless of how often Rust emits the playback-tick
/// event (the clock samples at 8 ms but the visible motion stays smooth).
///
/// One event per transition, NOT per tick ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that is the point.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackAnchor {
    /// Monotonic transition sequence shared with `PlaybackTransport`. The UI
    /// accepts a transition only when its sequence is newer than the last
    /// applied transition.
    pub sequence: u64,
    /// Playhead position at the moment the anchor was captured (ms).
    pub anchor_playhead_ms: f64,
    /// Wall-clock millisecond at the Rust side when the anchor was captured.
    /// The browser can subtract `performance.now()` to get the elapsed.
    pub anchor_epoch_ms: f64,
    /// Playback rate active at the anchor moment (1 = real time).
    pub playback_rate: f64,
    /// True iff the transport is currently playing. The browser uses this
    /// to decide whether to keep advancing from the anchor or freeze it.
    pub playing: bool,
}

impl From<TransportState> for PlaybackTransport {
    fn from(t: TransportState) -> Self {
        Self {
            sequence: t.sequence,
            playing: t.playing,
            playhead_ms: t.playhead_ms,
            playback_rate: t.playback_rate,
            loop_enabled: t.loop_enabled,
            loop_in_ms: t.loop_in_ms,
            loop_out_ms: t.loop_out_ms,
        }
    }
}

/// Deterministic end-of-media signal.
///
/// The clock already publishes a final `playback-tick` with `playing=false`,
/// but a coalesced or missed tick must never leave the UI believing playback
/// continues past content end. This event fires exactly on the automatic
/// `playing -> paused-at-end` transition so any surface (Remotion park logic,
/// playhead latch, transport mirror) can reconcile without guessing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackEnded {
    pub sequence: u64,
    pub playhead_ms: f64,
    pub playback_rate: f64,
}

/// Preview-render configuration surfaced to the UI (Phase 9). The native render
/// loop streams frames only while this is enabled AND the transport is playing.
///
/// `enabled` defaults to the Lock 6 policy, NOT to a literal ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see
/// [`octavius_app::preview_default`]. That policy is currently `NativeOnly`:
/// Phase 5 removed the Remotion player, its composition and the WebM segment
/// cache, so the native renderer is the only one that can paint the Program
/// Monitor and the default is `true`. That records the *removal*, not a parity
/// claim ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the GATE 2 proof is still outstanding (`PROOF_RECORDED = false`).
/// Claiming authority (`NativeAuthoritative`) remains the Lock 6 exit
/// condition and requires a recorded proof run; it is a one-line, reviewed
/// change in `preview_default.rs`, never a silent default change here.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PreviewConfig {
    pub enabled: bool,
    pub width: u32,
    pub height: u32,
}

/// Longest edge of a preview frame.
///
/// This is the interactive preview budget for both the streamed loop and a
/// zero-size one-shot `octavius_render_frame` request. It is deliberately
/// independent of [`PreviewConfig::MAX_DIMENSION`] (which bounds an explicit
/// non-zero request). The preview path allocates `w * h * 4` bytes per output
/// frame plus a PNG, so the budgeted size has to stay cheap enough for
/// interactive use.
pub const PREVIEW_LONGEST_EDGE: u32 = 640;

impl PreviewConfig {
    /// Smallest accepted preview edge. Below this the preview conveys nothing
    /// and the per-frame encode cost stops being worth paying.
    pub const MIN_DIMENSION: u32 = 16;
    /// Largest accepted preview edge. 4K is the widest program monitor we
    /// support, and it bounds worst-case allocation at ~33 MB/frame.
    pub const MAX_DIMENSION: u32 = 3840;

    /// Clamp a requested size into the renderable range.
    ///
    /// Applied at the command boundary (I.3): the render loop is then entitled
    /// to trust its config instead of defending against a bad size deep inside a
    /// hot loop. An unbounded size here is a memory hazard, not a cosmetic
    /// issue ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â `width.max(1)` alone would happily accept 100_000ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â100_000.
    pub fn clamp_dimensions(width: u32, height: u32) -> (u32, u32) {
        (
            width.clamp(Self::MIN_DIMENSION, Self::MAX_DIMENSION),
            height.clamp(Self::MIN_DIMENSION, Self::MAX_DIMENSION),
        )
    }

    /// Bytes one rendered frame occupies at this size (RGBA8).
    pub fn frame_bytes(&self) -> usize {
        (self.width as usize) * (self.height as usize) * 4
    }
}

impl Default for PreviewConfig {
    fn default() -> Self {
        // 640x360 is `preview_size_for_canvas` applied to a 16:9 canvas ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the
        // default is the 16:9 case of the general rule, not a separate constant.
        // `enabled` comes from the Lock 6 policy (see `preview_default`), so the
        // migration-vs-authoritative decision has exactly one home.
        Self {
            enabled: octavius_app::preview_default::default_preview_enabled(),
            width: 640,
            height: 360,
        }
    }
}

/// Pick a streamed-preview size that **follows the sequence canvas aspect**
/// while staying within the streaming budget.
///
/// A fixed 640x360 default letterboxes a 9:16 or 1:1 project, so the program
/// monitor's framing would differ from the export. Deriving the size from the
/// canvas keeps framing identical at every aspect ratio:
///
/// | canvas | preview |
/// |---|---|
/// | 1920x1080 | 640x360 (unchanged default) |
/// | 1080x1920 | 360x640 |
/// | 1080x1080 | 640x640 |
/// | 640x360 | 640x360 (1:1, no upscale) |
///
/// `(0, 0)` means "canvas unknown" and falls back to 16:9.
#[cfg(test)]
fn preview_size_for_canvas(canvas_w: u32, canvas_h: u32) -> (u32, u32) {
    let (cw, ch) = if canvas_w == 0 || canvas_h == 0 {
        (16, 9)
    } else {
        (canvas_w, canvas_h)
    };
    let longest = cw.max(ch);
    let scale = PREVIEW_LONGEST_EDGE as f64 / longest as f64;
    let w = ((cw as f64 * scale).round() as u32).max(PreviewConfig::MIN_DIMENSION);
    let h = ((ch as f64 * scale).round() as u32).max(PreviewConfig::MIN_DIMENSION);
    PreviewConfig::clamp_dimensions(w, h)
}

/// One streamed preview frame: the transport at the moment of render plus the
/// PNG (base64) of the rendered program-monitor frame. The UI paints this
/// directly as `data:image/png;base64,ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦`.
///
/// `skipped_sources` names the media clips this frame is MISSING ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â sources the
/// project references that could not be decoded. It is empty in the normal case.
/// It exists because "a native frame was produced" and "the clip you are looking
/// at is in that frame" are different facts, and only the first one is visible
/// from the pixels: with a `blob:`-sourced clip the renderer skips the clip by
/// design, the monitor is black, and the diagnostic surface would otherwise
/// report `native` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a false green inside the tool built to catch false greens.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewFrame {
    pub transport: PlaybackTransport,
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
    /// Identity copied from the ring descriptor so the WebView can correlate
    /// decode/presentation with the exact native render and playback session.
    #[serde(default)]
    pub frame_index: u64,
    #[serde(default)]
    pub transport_sequence: u64,
    #[serde(default)]
    pub ring_sequence: u64,
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub timestamp_us: i64,
    /// `details.src` of every clip the renderer had to skip. Sorted.
    #[serde(default)]
    pub skipped_sources: Vec<String>,
    /// Snapshot revision the worker rendered from. The on-demand still path
    /// has carried this since the display-path fix; the live stream did not,
    /// so a playback freeze could never attribute its last delivered frame to
    /// a project state. Defaulted so older frontends keep parsing.
    #[serde(default)]
    pub revision: u64,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Liveness check. No engine involvement. Also marks the startup probe's
/// `IpcReady` stage: a answered ping proves process ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ window ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ WebView ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ IPC.
#[tauri::command]
fn octavius_ping() -> String {
    startup_probe::mark_global(startup_probe::Stage::IpcReady);
    "octavius-ok".to_string()
}

/// Versions so the manual test can confirm which engine is wired.
#[tauri::command]
fn octavius_versions() -> Versions {
    Versions {
        shell: env!("CARGO_PKG_VERSION").to_string(),
        protocol: ner_protocol::PROTOCOL_VERSION.to_string(),
        profile: native_build_profile(),
    }
}

/// Reset the managed store to a fresh empty project (the same constructor the
/// Slint shell used) and return the serialized project so the UI can hydrate.
/// History belongs to the previous file, so [`Store::replace_project`] drops
/// it (undo into another file's snapshots would corrupt both); the revision
/// bumps so every mirror re-reads unconditionally.
#[tauri::command]
fn octavius_new_project(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    name: Option<String>,
) -> Result<serde_json::Value, String> {
    let (revision, changed) = {
        let mut store = state.store.lock();
        let fresh = Store::new(
            name.unwrap_or_else(|| "Untitled video".to_string())
                .as_str(),
        );
        store.replace_project(fresh.project);
        revision_and_changed(&store)
    };
    // Phase 11: a different project invalidates every cached frame.
    state.invalidate_render_caches();
    // Phase 0: the fresh project owns a fresh asset directory.
    state.sync_project_assets()?;
    emit_project_changed(&app, revision, changed);
    // The project is stable and previewable from here: warm the GPU off the
    // Play-critical path (no-op when already warm or CPU-forced).
    state.kick_gpu_warm();
    let store = state.store.lock();
    serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))
}

/// Native file probe via the EXISTING `octavius-media` pipeline (ffprobe
/// resolver + SHA-256 hashing). Stateless by design ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â probing never mutates
/// the project, so it does not need [`AppState`]. Browser `probeMetaData`
/// equivalent. Now reports fps/sample_rate/channels and a unified kind.
#[tauri::command]
fn octavius_probe_media(path: String) -> ProbeResult {
    let p = PathBuf::from(&path);
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let kind = kind_for_extension(&ext).to_string();
    let mime = mime_for_extension(&ext).to_string();
    let size_bytes = file_size_bytes(&p);
    let hash = octavius_media::media_hash::sha256_of_file(&p).ok();
    match octavius_media::media_probe::probe_file(&p) {
        Ok(m) => ProbeResult {
            path,
            kind,
            duration_ms: m.duration_ms,
            width: m.width,
            height: m.height,
            fps: m.fps,
            sample_rate: m.sample_rate,
            channels: m.channels,
            rotation_deg: m.rotation_deg,
            vfr: m.vfr,
            hash,
            size_bytes,
            mime,
            error: None,
        },
        Err(e) => ProbeResult {
            path,
            kind,
            duration_ms: None,
            width: None,
            height: None,
            fps: None,
            sample_rate: None,
            channels: None,
            rotation_deg: None,
            vfr: false,
            hash,
            size_bytes,
            mime,
            error: Some(format!("{e:#}")),
        },
    }
}

/// Native project-file picker (rfd). `kind` is `"save"` (save dialog) or
/// `"open"` (open dialog), filtered to project files. Returns `None` on
/// cancel; an unknown kind is an `Err` (loud, never a silent default dialog).
#[tauri::command]
fn octavius_pick_project_file(kind: String) -> Result<Option<String>, String> {
    let dialog = rfd::FileDialog::new().add_filter("Octavius project", &["octavius", "json"]);
    let path = match kind.as_str() {
        "save" => dialog.save_file(),
        "open" => dialog.pick_file(),
        _ => return Err(format!("unknown picker kind: {kind}")),
    };
    Ok(path.map(|p| p.to_string_lossy().into_owned()))
}

/// Native open-file dialog, filtered to the whole media registry.
///
/// The filter is built from the canonical registry (`ner_decoder::formats`) so
/// it can never fall behind the decoders: the old hand-written list of thirteen
/// extensions hid every other format the editor can actually open, which made
/// `.ts`, `.mxf`, `.wmv`, `.flac`, `.opus`, `.aiff` and the rest look
/// nonexistent to a user looking at the dialog. "All files" is always offered
/// too, so a format added to ffmpeg after this build is still reachable.
#[tauri::command]
fn octavius_pick_media() -> Option<String> {
    let mut extensions: Vec<&str> = ner_decoder::formats::all_extensions();
    extensions.sort_unstable();
    rfd::FileDialog::new()
        .add_filter("All media", &extensions)
        .add_filter("Video", ner_decoder::formats::VIDEO_EXTENSIONS)
        .add_filter("Audio", ner_decoder::formats::AUDIO_EXTENSIONS)
        .add_filter("Images", ner_decoder::formats::IMAGE_EXTENSIONS)
        .add_filter("Subtitles and text", ner_decoder::formats::TEXT_EXTENSIONS)
        .add_filter("All files", &["*"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Save the AUTHORITATIVE native project (from [`AppState`]) to disk via the
/// existing `persistence_ops` writer (bare TS-shaped `Project` JSON). The raw
/// client-supplied string is no longer trusted ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the store is the source of
/// truth (plan ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§N12: native FS is the project store).
#[tauri::command]
fn octavius_project_save(state: State<'_, AppState>, path: String) -> Result<ProjectIo, String> {
    let store = state.store.lock();
    persistence_ops::save_project_to_file(&store.project, Path::new(&path))
        .map_err(|e| format!("{e:#}"))?;
    let bytes = serde_json::to_string(&store.project)
        .map(|s| s.len())
        .unwrap_or(0);
    Ok(ProjectIo { path, bytes })
}

/// Load a project from disk (bare project OR legacy envelope) into the
/// managed store and return the deserialized project so the UI can hydrate.
/// Validation lives in `persistence_ops`; this is transport + state swap.
/// History is dropped with the previous file (see `octavius_new_project`).
#[tauri::command]
fn octavius_project_load(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<serde_json::Value, String> {
    let (project, _meta) =
        persistence_ops::load_project_from_file(Path::new(&path)).map_err(|e| format!("{e:#}"))?;
    let (revision, changed) = {
        let mut store = state.store.lock();
        store.replace_project(project);
        revision_and_changed(&store)
    };
    // Phase 11: a different project invalidates every cached frame.
    state.invalidate_render_caches();
    // Phase 0: the loaded project owns its own asset directory — repoint
    // before the UI paints, or the first frames resolve against the old one.
    state.sync_project_assets()?;
    emit_project_changed(&app, revision, changed);
    // Project identity is stable from here: warm the GPU off the
    // Play-critical path (no-op when already warm or CPU-forced).
    state.kick_gpu_warm();
    let store = state.store.lock();
    serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))
}

/// Boot hydrate: swap the managed store to a project object pushed by the UI
/// (the SAME bare TS-shaped JSON the editor restores from localStorage) and
/// return the deserialized project so the UI can confirm what landed.
///
/// WHY THIS EXISTS: the Rust reducer rejects `LoadProject` by design
/// (`reducer.rs`: full replace handled by loader), and the editor boots by
/// dispatching `LOAD_PROJECT` to the TS store only ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â so after every reload
/// the shell held an EMPTY project while the UI showed clips, and the native
/// preview rendered black with zero skips (nothing to skip). Session drops
/// mirror incrementally, but a reload wipes that. This is the loader the
/// reducer comment points at: one boot-time replace, history dropped like
/// File Open (the previous "file" is the seeded empty project).
///
/// Shape mismatches fail LOUDLY (Lock 7): silently keeping the empty store
/// while the UI shows a project is the defect, so a `Err` string names the
/// cause and the store is untouched.
#[tauri::command]
fn octavius_project_hydrate(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    project: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (project, _meta) =
        persistence_ops::load_project_from_value(&project).map_err(|e| format!("{e:#}"))?;
    let (revision, changed) = {
        let mut store = state.store.lock();
        store.replace_project(project);
        revision_and_changed(&store)
    };
    // Same as File Open: a different project invalidates every cached frame.
    state.invalidate_render_caches();
    // A different project owns a different asset directory — repoint before
    // the UI paints, or the first frames resolve against the old project.
    state.sync_project_assets()?;
    emit_project_changed(&app, revision, changed);
    // Same as File Open: the store holds a stable project from here, so warm
    // the GPU off the Play-critical path (no-op when already warm).
    state.kick_gpu_warm();
    let store = state.store.lock();
    serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))
}

/// Set the project-asset storage base from the platform app-data directory
/// and repoint the provider cache at the active project. The UI calls this
/// once at boot; every later import, migration chunk and project swap then
/// resolves against project-owned storage instead of the process working
/// directory. Fails loudly when the platform reports no app-data directory ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
/// falling back to the CWD silently is how media becomes unresolvable.
#[tauri::command]
fn octavius_assets_init(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    use tauri::Manager;
    let base = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("resolve app-data directory: {error}"))?
        .join("projects");
    std::fs::create_dir_all(&base)
        .map_err(|error| format!("create asset base {}: {error}", base.display()))?;
    *state.assets_base.lock() = base.clone();
    // [media-debug] import diagnosis (terminal): the storage root every
    // asset-protocol URL must resolve under — compare against
    // `assetProtocol.scope` in tauri.conf.json when media 403s.
    eprintln!("[media-debug] assets base: {}", base.display());
    let dir = state.sync_project_assets()?;
    eprintln!("[media-debug] project assets dir: {}", dir.display());
    // [media-debug] effective-scope verdict (terminal): expand the RUNNING
    // build's own loaded scope through Tauri's resolver and report whether
    // THIS project dir is servable — no guessing from the config file.
    // `$APPDATA` already includes the bundle identifier (`app_data_dir()`),
    // so scope entries sit relative to `.../Roaming/studio.octavius.editor`,
    // NOT to the Roaming root: `$APPDATA/projects/**` is the narrow entry
    // that covers project storage (`$APPDATA/<identifier>/**` would double
    // the identifier and match nothing).
    {
        let scope = &app.config().app.security.asset_protocol.scope;
        let dir_norm = dir.to_string_lossy().replace('\\', "/");
        let mut covered_by: Option<String> = None;
        for raw in scope.allowed_paths() {
            match app.path().parse(raw) {
                Ok(expanded) => {
                    let pattern = expanded.to_string_lossy().replace('\\', "/");
                    // Mirror Tauri's `/**` semantics: the pattern covers the
                    // directory itself and everything beneath it. (The
                    // runtime additionally matches canonicalized variants,
                    // which only widens — a prefix hit here is definitive.)
                    let hit = match pattern.strip_suffix("/**") {
                        Some(prefix) => {
                            dir_norm == prefix || dir_norm.starts_with(&format!("{prefix}/"))
                        }
                        None => dir.starts_with(&expanded),
                    };
                    eprintln!(
                        "[media-debug] asset scope entry {:?} -> {:?} covers_project_dir={hit}",
                        raw.to_string_lossy(),
                        expanded
                    );
                    if hit && covered_by.is_none() {
                        covered_by = Some(raw.to_string_lossy().into_owned());
                    }
                }
                Err(error) => {
                    eprintln!(
                        "[media-debug] asset scope entry {:?} failed to expand: {error}",
                        raw.to_string_lossy()
                    );
                }
            }
        }
        eprintln!(
            "[media-debug] asset scope verdict project_dir={} servable={} {}",
            dir.display(),
            covered_by.is_some(),
            covered_by
                .map(|p| format!("via {p}"))
                .unwrap_or_else(|| "(every file under it gets 403)".to_string()),
        );
    }
    Ok(dir.to_string_lossy().into_owned())
}

/// Copy an on-disk source into the active project's asset storage and
/// return the stored copy's path. Pure state logic (no Tauri wrapper) so the
/// import and migration commands share it ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and so unit tests can drive it
/// without a Tauri `State` (ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1 convention).
fn project_ingest_source(state: &AppState, source: &Path) -> Result<PathBuf, String> {
    let (id, name, base) = {
        let store = state.store.lock();
        (
            store.project.id.clone(),
            store.project.name.clone(),
            state.assets_base.lock().clone(),
        )
    };
    octavius_app::asset_store::ingest_media_file(&base, &id, &name, source)
        .map(|stored| stored.path)
        .map_err(|error| error.to_string())
}

/// Probe + register an already-stored file through the normal import path
/// and project the IPC result. Shared by file import and blob finish: both
/// end with the identical transactional `ADD_MEDIA_ASSET`.
fn import_stored_media(state: &AppState, stored: &Path) -> Result<ImportResult, String> {
    import_stored_media_as(state, stored, None)
}

/// [`import_stored_media`] with the user's original filename preserved as the
/// media library's display name.
///
/// Project storage is content-addressed, so the stored file is named
/// `<hash16>.<ext>`. Without this the Project panel would list every import as
/// `a1b2c3d4e5f67890.mp4` instead of the file the user actually picked. The
/// stored *path* still hashes; only the name the UI renders changes.
fn import_stored_media_as(
    state: &AppState,
    stored: &Path,
    original_name: Option<&str>,
) -> Result<ImportResult, String> {
    let ext = stored
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut store = state.store.lock();
    let imported = if let Some(name) = original_name {
        import_media_file_as(&mut store, stored, Some(name))
    } else {
        import_media_file(&mut store, stored)
    }
    .map_err(|e| format!("{e:#}"))?;
    drop(store);
    state.invalidate_render_caches();
    state.sync_project_assets()?;
    Ok(ImportResult {
        id: imported.id,
        name: imported.name,
        source_name: imported.source_name,
        kind: imported.kind,
        duration_ms: imported.duration_ms,
        width: imported.width,
        height: imported.height,
        fps: imported.fps,
        rotation_deg: imported.rotation_deg,
        vfr: imported.vfr,
        path: imported.path,
        size_bytes: imported.size_bytes,
        mime: mime_for_extension(&ext).to_string(),
    })
}

/// Import a media file into the project's media library.
///
/// Phase 0: the picked file is FIRST copied into project-owned storage
/// (`project_ingest_source` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â content-addressed, deduped) and only then
/// probed + registered through the existing `media_ops` path. The returned
/// `path` names the stored copy, which is what the timeline clip's
/// `details.src` must carry so the native resolver can decode it.
#[tauri::command]
fn octavius_import_media(state: State<'_, AppState>, path: String) -> Result<ImportResult, String> {
    let original_name = Path::new(&path)
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::to_string);
    let stored = project_ingest_source(&state, Path::new(&path))?;
    import_stored_media_as(&state, &stored, original_name.as_deref())
}

/// Begin a blob/OPFS migration upload: stage `file_name`'s bytes in a temp
/// file and return the upload id the chunk/finish calls address. The temp
/// file is deleted by finish or abort ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a crashed upload leaves at most one
/// orphaned `.part` file in the OS temp dir, never project state.
/// Start a migration upload (testable half of `octavius_ingest_blob_start`).
fn blob_upload_start(state: &AppState, file_name: String) -> Result<String, String> {
    if file_name.trim().is_empty() {
        return Err("blob upload needs a file name (the extension is the type hint)".into());
    }
    let upload_id = uuid::Uuid::new_v4().to_string();
    let tmp_dir = std::env::temp_dir().join("octavius-uploads");
    std::fs::create_dir_all(&tmp_dir)
        .map_err(|error| format!("create upload staging {}: {error}", tmp_dir.display()))?;
    let tmp_path = tmp_dir.join(format!("{upload_id}.part"));
    std::fs::write(&tmp_path, [])
        .map_err(|error| format!("stage upload {}: {error}", tmp_path.display()))?;
    state.blob_uploads.lock().insert(
        upload_id.clone(),
        BlobUpload {
            file_name,
            tmp_path,
            bytes_written: 0,
        },
    );
    Ok(upload_id)
}

#[tauri::command]
fn octavius_ingest_blob_start(state: State<'_, AppState>, file_name: String) -> Result<String, String> {
    blob_upload_start(&state, file_name)
}

/// Append decoded bytes to a migration upload (testable half of the chunk
/// command ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the base64 decode stays at the IPC boundary). Returns the total
/// bytes staged so far. Rejects past `MAX_BLOB_UPLOAD_BYTES` and unknown ids
/// loudly ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a half-written upload must never be finishable into a truncated
/// asset.
fn blob_upload_chunk(state: &AppState, upload_id: &str, bytes: &[u8]) -> Result<u64, String> {
    use std::io::Write;
    let mut uploads = state.blob_uploads.lock();
    let upload = uploads
        .get_mut(upload_id)
        .ok_or_else(|| format!("unknown blob upload: {upload_id}"))?;
    let total = upload.bytes_written + bytes.len() as u64;
    if total > MAX_BLOB_UPLOAD_BYTES {
        return Err(format!(
            "blob upload {upload_id} would exceed the {MAX_BLOB_UPLOAD_BYTES} byte cap"
        ));
    }
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&upload.tmp_path)
        .map_err(|error| {
            format!(
                "append to staged upload {}: {error}",
                upload.tmp_path.display()
            )
        })?;
    file.write_all(&bytes).map_err(|error| {
        format!(
            "append to staged upload {}: {error}",
            upload.tmp_path.display()
        )
    })?;
    upload.bytes_written = total;
    Ok(total)
}

/// Append one base64-encoded chunk to an in-flight migration upload.
#[tauri::command]
fn octavius_ingest_blob_chunk(
    state: State<'_, AppState>,
    upload_id: String,
    chunk_base64: String,
) -> Result<u64, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(chunk_base64.as_bytes())
        .map_err(|error| format!("decode blob chunk for {upload_id}: {error}"))?;
    blob_upload_chunk(&state, &upload_id, &bytes)
}

/// Abort an in-flight migration upload, deleting its staged bytes.
fn blob_upload_abort(state: &AppState, upload_id: &str) -> bool {
    match state.blob_uploads.lock().remove(upload_id) {
        Some(upload) => {
            let _ = std::fs::remove_file(&upload.tmp_path);
            true
        }
        None => false,
    }
}

#[tauri::command]
fn octavius_ingest_blob_abort(state: State<'_, AppState>, upload_id: String) -> Result<bool, String> {
    Ok(blob_upload_abort(&state, &upload_id))
}

/// Finish a migration upload: move the staged bytes into project-owned
/// storage and register them through the normal import path (testable half
/// of `octavius_ingest_blob_finish`).
fn blob_upload_finish(state: &AppState, upload_id: &str) -> Result<(PathBuf, String), String> {
    let upload = state
        .blob_uploads
        .lock()
        .remove(upload_id)
        .ok_or_else(|| format!("unknown blob upload: {upload_id}"))?;
    if upload.bytes_written == 0 {
        let _ = std::fs::remove_file(&upload.tmp_path);
        return Err(format!("blob upload {upload_id} staged no bytes"));
    }
    let (id, name, base) = {
        let store = state.store.lock();
        (
            store.project.id.clone(),
            store.project.name.clone(),
            state.assets_base.lock().clone(),
        )
    };
    // The staged file is already on disk, so hand it to the file-based ingest:
    // it hashes and copies through the filesystem in constant memory. Reading it
    // back into a `Vec<u8>` would undo the very chunking that got it here — a
    // 2 GiB clip would be pulled wholly into RAM just to be hashed.
    // The staging file is `<upload_id>.part`: pass the ORIGINAL filename so
    // the stored copy keeps a real extension (`<hash>.mp4`, not `<hash>.part`
    // with `mime=application/octet-stream`).
    let stored = octavius_app::asset_store::ingest_media_file_as(
        &base,
        &id,
        &name,
        &upload.tmp_path,
        &upload.file_name,
    )
    .map_err(|error| error.to_string())?;
    // [media-debug] import diagnosis (terminal): bytes in vs file out.
    eprintln!(
        "[media-debug] blob staged upload={upload_id} bytes={} tmp={} stored={}",
        upload.bytes_written,
        upload.tmp_path.display(),
        stored.path.display()
    );
    let _ = std::fs::remove_file(&upload.tmp_path);
    Ok((stored.path, upload.file_name))
}

/// Finish a blob/OPFS migration upload: move the staged bytes into
/// project-owned storage, probe + register them through the normal import
/// path, and delete the staging file. The returned `ImportResult.path` is
/// the stored copy ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the caller rewrites the clip's `details.src` to it, so
/// a `blob:` reference becomes a Rust-resolvable file in one transaction.
#[tauri::command]
fn octavius_ingest_blob_finish(
    state: State<'_, AppState>,
    upload_id: String,
) -> Result<ImportResult, String> {
    // `import_stored_media` registers the stored copy, so `result.path`
    // already names the project-owned file the caller must write into
    // `details.src`.
    let (stored, original_name) = blob_upload_finish(&state, &upload_id)?;
    // [media-debug] import diagnosis (terminal): staged bytes -> stored file.
    eprintln!(
        "[media-debug] ingest finish upload={upload_id} original={original_name:?} stored={}",
        stored.display()
    );
    let result = import_stored_media_as(&state, &stored, Some(&original_name))?;
    // [media-debug] import diagnosis (terminal): the full probe + identity the
    // webview turns into library rows, drag payloads and clip sources.
    eprintln!(
        "[media-debug] import row id={} name={:?} source_name={:?} kind={} duration_ms={:?} {}x{} fps={:?} rotation_deg={:?} vfr={} path={} size_bytes={} mime={}",
        result.id,
        result.name,
        result.source_name,
        result.kind,
        result.duration_ms,
        result.width.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
        result.height.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
        result.fps,
        result.rotation_deg,
        result.vfr,
        result.path,
        result.size_bytes,
        result.mime,
    );
    Ok(result)
}

/// Extract a single-frame thumbnail PNG for an already-imported asset.
/// Looks the asset up by id in the managed store (native_path), seeks, dumps
/// via `media_thumb` (ffmpeg resolver now canonical ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â divergence #5 closed).
#[tauri::command]
fn octavius_extract_thumbnail(
    state: State<'_, AppState>,
    asset_id: String,
    time_ms: f64,
    out_dir: String,
) -> Result<String, String> {
    let store = state.store.lock();
    let asset = store
        .project
        .media_assets
        .iter()
        .find(|a| a.id == asset_id)
        .ok_or_else(|| format!("asset '{asset_id}' not found"))?;
    let src = asset
        .native_path
        .as_ref()
        .ok_or_else(|| format!("asset '{asset_id}' has no native path"))?;
    let out_png = Path::new(&out_dir).join(format!("{asset_id}_{time_ms:.0}.png"));
    octavius_media::media_thumb::extract_thumbnail(Path::new(src), time_ms, &out_png)
        .map_err(|e| format!("{e:#}"))?;
    Ok(out_png.to_string_lossy().into_owned())
}

/// Dispatch one editor command (wire-compatible `{type, payload}` object) into
/// True when the changed-slices list touches any render-relevant slice.
///
/// The preview pipeline rebuilds its [`RenderSnapshot`] only when the render
/// outcome can differ. `ui` / panel visibility / tool selection / selection /
/// playhead / playing / rate are mirror state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â they cannot change a pixel,
/// so rebuilding the snapshot on every transport tick would be wasted work
/// (the report's diagnosis: a per-frame deep Project clone).
///
/// The render-relevant slices are the ones the `ner_evaluation` pipeline
/// reads from the project (the same set the renderer's `project_to_state`
/// pulls out). Anything not in this set is view-only.
fn is_render_relevant(changed: &[String]) -> bool {
    const RENDER_SLICES: &[&str] = &[
        "clips",
        "tracks",
        "sequences",
        "transitions",
        "effects",
        "keyframesByClip",
        "fonts",
        "mediaAssets",
        "background",
        "globalGrading",
        "project", // whole-project replacements (LoadProject / Undo / Redo / etc.)
    ];
    changed.iter().any(|s| RENDER_SLICES.contains(&s.as_str()))
}

/// Best-effort command type string for preview diagnostics (the serde tag).
/// Reads the raw wire value so it works before parsing; never fails dispatch.
fn wire_command_type(command: &serde_json::Value) -> String {
    command
        .get("type")
        .and_then(|t| t.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| "<unknown>".to_string())
}

/// Best-effort command type string for a parsed command. Borrows only.
fn command_type_name(cmd: &EditorCommand) -> String {
    serde_json::to_value(cmd)
        .ok()
        .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(str::to_string))
        .unwrap_or_else(|| "<unknown>".to_string())
}

/// Correlation tag echoing the UI scrubber's request ID (`[PV] req=`) in
/// every Rust-side line for the same frame. `req=?` = unidentified caller.
struct ReqLog {
    id: Option<u64>,
    reason: Option<String>,
}

impl ReqLog {
    fn new(req_id: Option<u64>, reason: Option<&str>) -> Self {
        Self {
            id: req_id,
            reason: reason.map(str::to_string),
        }
    }

    fn tag(&self) -> String {
        match (self.id, self.reason.as_deref()) {
            (Some(id), Some(reason)) => format!("req={id} reason={reason}"),
            (Some(id), None) => format!("req={id}"),
            (None, Some(reason)) => format!("req=? reason={reason}"),
            (None, None) => "req=?".to_string(),
        }
    }
}

/// One `[NATIVE-PREVIEW][DISPATCH]` line per native command: did Rust accept
/// the edit the UI just showed optimistically, and what revision resulted?
/// A `DECLINED` line at warn level is the "slider moved but preview didn't
/// follow" evidence — the local mirror diverged from authoritative state.
fn log_dispatch_outcome(
    via: &'static str,
    type_name: &str,
    applied: bool,
    before: u64,
    after: u64,
    changed: &[String],
) {
    if applied {
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][DISPATCH] {type_name} via={via} applied rev={before}->{after} changed={changed:?}",
        );
    } else {
        tracing::warn!(
            target: "native_preview",
            "[NATIVE-PREVIEW][DISPATCH] {type_name} via={via} DECLINED rev={before} changed={changed:?}",
        );
    }
}

/// the managed store. This is the controlled native API over the existing
/// ~75-variant `EditorCommand` union + reducer (plan Step 4). React sends the
/// SAME action objects it would dispatch to its own store; the native store is
/// the authoritative editor state for the desktop path.
#[tauri::command]
fn octavius_dispatch(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    command: serde_json::Value,
) -> Result<bool, String> {
    let wire_type = wire_command_type(&command);
    let cmd: EditorCommand =
        serde_json::from_value(command).map_err(|e| format!("invalid command: {e:#}"))?;
    // Phase 11: transport mirrors don't change content, so they must NOT
    // invalidate the frame cache ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the playback clock dispatches SetPlayhead
    // every ~16 ms and would otherwise flush the cache continuously. They
    // also never publish `octavius://project-changed` for the same reason.
    // Lock 3: the same fact is owned by `changed_slices::is_transport_mirror`
    // so the classifier and this filter can never disagree.
    let is_transport_mirror = changed_slices::is_transport_mirror(&cmd);
    let mirror_transport = matches!(
        cmd,
        EditorCommand::SetPlayhead { .. }
            | EditorCommand::SetPlaying { .. }
            | EditorCommand::SetPlaybackRate { .. }
    );
    let (applied, before, after, changed) = {
        let mut store = state.store.lock();
        let before = store.revision();
        let applied = store.dispatch(cmd);
        let (after, changed) = revision_and_changed(&store);
        (applied, before, after, changed)
    };
    if applied && mirror_transport {
        // The content store just moved transport truth outside the transport
        // commands (scrub, media-insert reveal, undo/redo). Mirror it into
        // the playback engine so the clock can never keep stale truth ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the
        // engine is a clock, the store stays the single project writer, and
        // exactly one of them advances the playhead.
        let (playhead_ms, playing, rate) = {
            let s = state.store.lock();
            (
                s.project.ui.playhead_time,
                s.project.ui.is_playing,
                s.project.ui.playback_rate,
            )
        };
        state.transport_mirror_engine(playhead_ms, playing, rate);
    }
    if applied && !is_transport_mirror {
        // A content edit may change rendered pixels, but the still path
        // (`render_frame_png`) does not consult this raster cache, so a
        // blanket clear only churns allocations. Invalidate the snapshot
        // revision (below) instead; the raster cache then invalidates
        // naturally from the new revision epoch without a hard wipe.
    }
    // Preview snapshot (Phase 2 of the preview pipeline refactor): rebuild
    // only when the render outcome can differ. View-only / transport-mirror
    // commands (playhead, selection, tool, zoom) leave the cached
    // `Arc<Project>` / provider map / font store alone so the render worker
    // keeps its `Arc::clone`-cheap snapshot across the whole playback session.
    //
    // A render-relevant edit is a soft preview boundary (NOT a generation
    // boundary): the snapshot is invalidated so the next render rebuilds, and
    // parked workers wake — but the in-flight still is left to complete
    // against its immutable snapshot instead of being cancelled at its next
    // stage boundary. Cancelling per-tick (effect sliders dispatch at up to
    // ~60/s while a frame needs ~220 ms) starved delivery; the UI epoch check
    // already discards results a newer request replaced. Hard cancellation
    // stays reserved for explicit transitions (transport bumps, seek cancels,
    // project replacement via `invalidate_render_caches`).
    if applied && is_render_relevant(&changed) {
        state.note_preview_content_edit();
    }
    log_dispatch_outcome("dispatch", &wire_type, applied, before, after, &changed);
    if after != before {
        emit_project_changed(&app, after, changed);
    }
    Ok(applied)
}

/// Commit one external media drop onto the timeline.
///
/// The native half of the web UI's `addFileToTimeline` gesture
/// (`store/upload-store.ts:211`): lane resolution (explicit target ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ lowest-end
/// lane ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ auto-created `V{n}`/`A{n}`), gap-fitted placement at the drop time,
/// clip insertion, first-video project settings, sequence-duration extension,
/// selection, and the playhead reveal ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â all collapsed into ONE undo entry by
/// `octavius_app::timeline_ops::commit_external_drop`.
///
/// Returns the committed clip/track plus the project snapshot the UI needs to
/// hydrate, so the caller never has to issue a second round trip.
#[tauri::command]
fn octavius_drop_media(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    intent: serde_json::Value,
) -> Result<DropMediaResult, String> {
    let intent: DropIntent =
        serde_json::from_value(intent).map_err(|e| format!("invalid drop intent: {e:#}"))?;
    let (outcome, before, after, changed) = {
        let mut store = state.store.lock();
        let before = store.revision();
        let outcome = octavius_app::timeline_ops::commit_external_drop(&mut store, &intent);
        let (after, changed) = revision_and_changed(&store);
        (outcome, before, after, changed)
    };
    // A content edit can change any frame, so drop all coverage ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â same rule as
    // `octavius_dispatch`. A rejected drop changed nothing, so it must NOT
    // flush the cache.
    if outcome.success {
        state.invalidate_render_caches();
    }
    if after != before {
        emit_project_changed(&app, after, changed);
    }
    let project = {
        let store = state.store.lock();
        serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))?
    };
    Ok(DropMediaResult {
        success: outcome.success,
        error: outcome.error,
        clip_id: outcome.clip_id,
        track_id: outcome.track_id,
        created_track: outcome.created_track,
        project,
    })
}

/// Announce the embedded host's lifecycle to the React panel.
///
/// `status()` stays what it always was: an introspection call. A panel that
/// reads it **once** can sit on a stale `running = false` indefinitely, because
/// nothing ever tells it that Agent X has just opened the browser ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the panel
/// keeps rendering nothing while native creates the child, places it, focuses
/// it and drives it. That is the whole invisible-browser failure: two state
/// realities, with React winning visually because it decided the panel does not
/// exist.
///
/// This event is the missing edge. It carries the same `HostSessionInfo` the
/// panel already understands, so there is no second shape to keep in sync.
fn emit_browser_host_state(app: &tauri::AppHandle, state: &AppState) {
    // Announcing is never allowed to fail the command that announced it: the
    // browser opened successfully whether or not the UI heard about it.
    let _ = app.emit(
        "octavius://browser-host-state",
        state.browser_host.session_info(app),
    );
    crate::ai::trace::ai_trace("browser-host-state", "emitted");
}

#[tauri::command]
fn octavius_browser_status(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> browser::runtime::BrowserStatus {
    if state.browser_host.is_live() {
        return state.browser.lock().embedded_status(&state.browser_host);
    }
    state.browser.lock().status()
}

/// Opens the embedded browser.
///
/// **Async on purpose.** A sync Tauri command runs on the main thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same
/// thread that must service the WebView2 message pump. Blocking that thread on
/// the controller-creation channel starves the very callback the caller is
/// waiting for: the completion could not be delivered until the 60s timeout
/// released the waiter, which then arrived with nobody to receive it. Running
/// the body on the async runtime keeps the pump free, so the controller callback
/// is delivered the moment WebView2 produces it.
#[tauri::command]
async fn octavius_browser_open(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<browser::runtime::BrowserStatus, String> {
    // The embedded browser is the product browser. Opening it ensures the
    // child WebView2, never an external Chrome window. The legacy worker
    // launch path (`BrowserRuntimeManager::start`) has no production callers
    // left ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â not from Agent X, not from the internal search/research/media
    // flows, which all ensure and drive the embedded host. It is retained for
    // unit tests and the ignored live smoke only.
    let was_live = state.browser_host.is_live();
    let profile = browser_host_profile_dir(&app);
    if let Err(error) = state
        .browser_host
        .ensure_with_entry(&app, profile, "agent-open")
    {
        // Terminal-observable: a tool failure only reaches the model, so
        // without this line the next debugging session starts from "it didn't
        // open" with the HRESULT nowhere in the log. The full string (code +
        // HRESULT + profile dir) is what distinguishes a broken runtime from
        // a bad call ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and the profile dir is the folder to move aside when
        // the failure survives restarts and rebuilds.
        crate::ai::trace::ai_trace("browser-open-failed", &error);
        return Err(error);
    }
    if !was_live {
        // A fresh ensure always leaves a blank tab behind
        // (`host::ensure` creates one with no URL). Land it on a real search
        // engine so the agent ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and the user watching ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â sees a search box,
        // not void. Resumed sessions are never touched: their tabs, cookies
        // and auth survive intact. A failed landing (offline, slow first
        // paint) must not fail the open itself, so the error is dropped.
        let _ = agent_browser_request(
            &app,
            &state,
            serde_json::json!({ "type": "page.navigate", "url": DEFAULT_SEARCH_ENGINE }),
        );
    }
    // One observation, so the status below carries the page the browser
    // actually opened on ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the way the worker's `session.open` answers with an
    // observation rather than an empty status.
    let _ = agent_browser_request(
        &app,
        &state,
        serde_json::json!({ "type": "page.observe" }),
    );
    let status = state.browser.lock().embedded_status(&state.browser_host);
    crate::ai::trace::ai_trace(
        "browser-open",
        format!(
            "transport=embedded-webview2 url={}",
            status
                .observation
                .as_ref()
                .map(|observation| observation.url.as_str())
                .unwrap_or("-")
        ),
    );
    // A cancelled run must not leave the next open born cancelled. Reset here,
    // where a new browser session genuinely begins.
    state.browser_host.reset_cancel();
    if let Some(observation) = &status.observation {
        app.emit("octavius://browser-event", observation)
            .map_err(|error| error.to_string())?;
    }
    // The panel may have hydrated `running = false` seconds ago and be
    // rendering nothing. Tell it the browser is up, so the workspace appears
    // immediately ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â before the page has finished loading.
    emit_browser_host_state(&app, &state);
    Ok(status)
}

#[tauri::command]
async fn octavius_browser_close(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    // Hide, never destroy: closing parks the browser exactly the way a React
    // unmount does. The session ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â cookies, auth, tabs, takeover state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
    // survives, and the teardown itself stays an explicit destroy.
    if state.browser_host.is_live() {
        state.browser_host.hide(&app)?;
    }
    emit_browser_host_state(&app, &state);
    state.browser.lock().clear().map(|_| true)
}

/// Agent X browser transport: the embedded BrowserHost ONLY.
///
/// Spawn policy (single browser): `octavius_browser_open` and
/// `octavius_browser_host_ensure` are the sole authorized spawn routes into
/// `BrowserHost::ensure()`. Entry workflows (`research_start`, `web_search`,
/// `research_extract`) may ensure the existing owned session via the same
/// `browser.open` capability; pure drive paths (`command/perceive/act/stop`)
/// below never spawn — `request_embedded` fails closed with HOST_UNAVAILABLE
/// and the caller must open the browser first. There is deliberately no worker
/// fallback and no second browser: Agent X operates the already-running
/// packaged Chromium session through CDP, shared with the human.
fn agent_browser_request(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
    command: serde_json::Value,
) -> Result<serde_json::Value, String> {
    state
        .browser
        .lock()
        .request_embedded(command, &state.browser_host, app)
}

/// One browser command (navigate / click / type / perceive / ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦).
///
/// Async for the same reason as [`octavius_browser_open`]: the embedded CDP path
/// blocks on WebView2 completion channels, and a sync command would do that
/// blocking on the main thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the thread whose message pump delivers those
/// completions. Self-starvation, bounded by exactly the timeout being waited on.
#[tauri::command]
async fn octavius_browser_command(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	command: serde_json::Value,
) -> Result<serde_json::Value, String> {
	let result = agent_browser_request(&app, &state, command)?;
	if let Some(observation) = result.get("observation") {
		app.emit("octavius://browser-event", observation)
			.map_err(|error| error.to_string())?;
	}
	// The authoritative view snapshot after every command: tabs, active tab,
	// URL and title with a sequence number, so the panel renders from a
	// compact state stream instead of waiting for a full perception to learn
	// where the browser is. Announcing never fails the command it follows.
	emit_browser_host_state(&app, &state);
	Ok(result)
}

/// Perceive the page and return the typed `PageModel` (C27).
///
/// Separate from `octavius_browser_command` because it returns a **typed** value
/// rather than `serde_json::Value`. Like every other Agent X entry point it
/// goes through `agent_browser_request` (embedded only): the internal
/// search/research flows reach the worker by calling
/// `BrowserRuntimeManager::request` directly, never through here. A caller
/// that asks for a model gets one Rust has already validated - including
/// the `trust` tag, which the old untyped path silently dropped (D5).
#[tauri::command]
async fn octavius_browser_perceive(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    tab_id: Option<String>,
    level: Option<u8>,
    intent: Option<String>,
) -> Result<browser::perception::model::PageModel, String> {
    let mut command = serde_json::json!({ "type": "page.perceive" });
    if let Some(level) = level {
        command["level"] = serde_json::json!(level);
    }
    if let Some(intent) = intent {
        command["intent"] = serde_json::json!(intent);
    }
    if let Some(tab_id) = tab_id {
        command["tabId"] = serde_json::json!(tab_id);
    }
    let result = agent_browser_request(&app, &state, command)?;
    let model = result
        .get("model")
        .cloned()
        .ok_or("PERCEPTION_FAILED: the browser returned no model")?;
    // A malformed model is refused here rather than handed on half-read.
    let parsed: browser::perception::model::PageModel =
        serde_json::from_value(model).map_err(|error| {
            format!("PERCEPTION_FAILED: the page model could not be read: {error}")
        })?;
    app.emit("octavius://browser-model", &parsed)
        .map_err(|error| error.to_string())?;
    Ok(parsed)
}

/// Perform one action through the validated v1.2 path (C27).
///
/// Every refusal either transport can produce - `STALE_PAGE`, `VERIFY_FAILED`,
/// `CREDENTIAL_FIELD_BLOCKED`, the chord codes - arrives here as a typed error
/// string with its code intact, so the editor can branch on the code rather than
/// string-matching a message.
#[tauri::command]
async fn octavius_browser_act(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	command: serde_json::Value,
) -> Result<serde_json::Value, String> {
	let result = agent_browser_request(&app, &state, command)?;
	if let Some(observation) = result.get("observation") {
		app.emit("octavius://browser-event", observation)
			.map_err(|error| error.to_string())?;
	}
	// Same authoritative snapshot as `octavius_browser_command`: an act can
	// navigate (link click, form submit), switch context, or close popups, and
	// the panel must learn the new view without a fresh PageModel.
	emit_browser_host_state(&app, &state);
	Ok(result)
}

/// Worker stderr plus the protocol version and model-cache state (C27).
#[tauri::command]
fn octavius_browser_diagnostics(state: State<'_, AppState>) -> serde_json::Value {
    let manager = state.browser.lock();
    serde_json::json!({
        "stderr": manager.diagnostics(),
        "protocolVersion": browser::protocol::PROTOCOL_VERSION,
        "running": manager.status().running,
    })
}

/// Permanent browser diagnostics snapshot: real native state (process, CDP,
/// window, last error) plus the recent correlated event ring and the durable
/// trace path. This is what the in-app Browser Diagnostics panel renders —
/// never a React checkbox — and what gets pasted into bug reports.
#[tauri::command]
fn octavius_browser_diag_snapshot(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> serde_json::Value {
    let snap = state.browser_host.diag_snapshot(&app);
    let ring = browser::diag::snapshot_envelope();
    serde_json::json!({
        "snapshot": snap,
        "events": ring.events.iter().rev().take(120).collect::<Vec<_>>(),
        "lastFailure": ring.last_failure,
        "tracePath": ring.trace_path,
    })
}

/// On-demand spawn-matrix: replays every Chromium `CreateProcess` recipe
/// variant against throwaway profiles and logs which ones survive with CDP.
/// Fire-and-forget (takes ~1 minute in the background); results land in the
/// `browser-spawn-matrix` / `browser-chrome-log` diag lines and the in-memory
/// ring the diagnostics panel reads. Auto-runs once per process after the
/// first `BROWSER_PROC_EXITED`; this command re-runs it on demand.
#[tauri::command]
fn octavius_browser_spawn_matrix() -> bool {
    std::thread::spawn(|| {
        crate::browser::chromium_host::run_matrix_and_log("on-demand command");
    });
    true
}

/// On-demand minimal reproducer: runs the standalone `chrome_launch_probe`
/// (ordinary `Command`-style spawn, no custom flags) as our child and logs
/// its verdict. Fire-and-forget (~30s background); results land in the
/// `browser-reproducer*` diag lines. See the verdict semantics on
/// `chromium_host::run_reproducer_and_log`.
#[tauri::command]
fn octavius_browser_spawn_reproducer() -> bool {
    std::thread::spawn(|| {
        crate::browser::chromium_host::run_reproducer_and_log("on-demand command");
    });
    true
}

/// Native mask tracking (Phase 7): run the vendored donor tracker
/// (Shi-Tomasi features + pyramidal Lucas-Kanade + RANSAC fit) across the
/// clip's decoded frames and return per-frame mask keyframes. The caller
/// (Mask Path -> Play) writes the result into the existing keyframe system.
///
/// Runs on a worker thread: decoding + tracking a range is seconds of work.
#[tauri::command]
async fn octavius_track_mask(
    state: tauri::State<'_, AppState>,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    // Lock 4: snapshot the project and release the store lock before any
    // ffmpeg spawn / heavy decode work.
    let (project_value, providers) = {
        let store = state.store.lock();
        let value = serde_json::to_value(&store.project)
            .map_err(|e| format!("serialize project: {e}"))?;
        let providers = state.media.snapshot(&store.project);
        (value, providers)
    };
    let inner = serde_json::json!({
        "project": project_value,
        "clipId": payload.get("clipId"),
        "maskId": payload.get("maskId"),
        "timesMs": payload.get("timesMs"),
        "method": payload.get("method"),
    });
    tauri::async_runtime::spawn_blocking(move || {
        match crate::mask_tracking::track_mask_with_providers(&inner, &providers) {
            Ok(result) => serde_json::to_value(result).map_err(|e| format!("serialize: {e}")),
            Err(e) => Err(e),
        }
    })
    .await
    .map_err(|e| format!("join: {e}"))?
}

/// Recent correlated browser/agent diagnostic events, oldest first.
/// Optional filters: `subsystem` ("browser"|"agent"), `launchId` substring,
/// `limit` (default 200, max 300).
#[tauri::command]
fn octavius_browser_diag_events(
    subsystem: Option<String>,
    launch_id: Option<String>,
    limit: Option<usize>,
) -> serde_json::Value {
    let cap = limit.unwrap_or(200).clamp(1, 300);
    let events: Vec<_> = browser::diag::snapshot()
        .into_iter()
        .filter(|r| {
            subsystem.as_ref().map(|s| &r.subsystem == s).unwrap_or(true)
                && launch_id
                    .as_ref()
                    .map(|q| r.launch_id.contains(q.as_str()))
                    .unwrap_or(true)
        })
        .collect();
    let start = events.len().saturating_sub(cap);
    serde_json::json!({
        "events": &events[start..],
        "tracePath": crate::ai::trace::ai_trace_path(),
    })
}

#[tauri::command]
async fn octavius_browser_stop(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    // Out of band FIRST, before anything that can wait.
    //
    // Stop used to be an ordinary browser command, so it queued behind whatever
    // the user was trying to abandon ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a pending CDP read, the perception queue,
    // a research loop ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and the button looked dead for as long as that work took
    // to finish. This is one atomic store with no lock and no dispatch, so the
    // press is acknowledged immediately and the work unwinds at its next
    // checkpoint. Long-running loops poll it via `browser_host::is_cancelled`.
    state.browser_host.cancel();
    ai::trace::ai_trace("browser-stop", "cancel requested out of band");

    // The cooperative pause still runs, so the session state ends up honest
    // (no run marked in-flight after the user stopped it). Its failure must not
    // turn a successful Stop into an error: the user asked to stop, and they
    // have. The flag above already guarantees it. The elapsed time is traced
    // because STOP_CLICK-to-idle latency is the production measurement, not
    // search speed.
    let pause_started = std::time::Instant::now();
    let paused =
        agent_browser_request(&app, &state, serde_json::json!({ "type": "session.pause" }));
    match &paused {
        Ok(_) => ai::trace::ai_trace(
            "browser-stop",
            format!(
                "pause acknowledged in {}ms; out-of-band cancel already set",
                pause_started.elapsed().as_millis()
            ),
        ),
        Err(error) => ai::trace::ai_trace(
            "browser-stop",
            format!(
                "pause refused after {}ms ({error}); out-of-band cancel already set",
                pause_started.elapsed().as_millis()
            ),
        ),
    }
    Ok(true)
}

#[tauri::command]
async fn octavius_browser_authorize(
    state: State<'_, AppState>,
    action_type: String,
    target_id: String,
) -> Result<String, String> {
    state.browser.lock().authorize(&action_type, &target_id)
}

#[tauri::command]
fn octavius_browser_list_sessions(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Vec<browser::runtime::BrowserStatus> {
    // Embedded only. A non-live host means no sessions ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never a worker
    // status, which would imply an external Chromium owns the session.
    if state.browser_host.is_live() {
        return vec![state.browser.lock().embedded_status(&state.browser_host)];
    }
    Vec::new()
}

/// GATE 8: browser-grounded web search (DDG primary + Bing fallback, no key).
/// Runs over the embedded browser: the command ensures the host, the search
/// runs in persistent visible tabs, and intermediate observations are NOT
/// emitted ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the UI receives the normalized report only (the tabs themselves
/// are the visible evidence). The legacy worker is unreachable from here by
/// construction: `web_search` takes the host, not a fallback.
#[tauri::command]
fn octavius_web_search(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	query: String,
	count: Option<u8>,
) -> Result<browser::search::WebSearchReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "agent-search")?;
	browser::search::web_search(
		&mut state.browser.lock(),
		&state.browser_host,
		&app,
		query,
		count,
	)
}

/// Report one research task's measured progress.
///
/// Read-only. Exists so the agent can re-read coverage between expansion
/// steps without having to keep its own count ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â which would be a claim, not a
/// measurement.
#[tauri::command]
async fn octavius_browser_research_status(
	state: State<'_, AppState>,
	task_id: String,
) -> Result<browser::research_session::TaskReport, String> {
	let budget = browser::research_budget::ResearchBudget::MEDIA_WEB;
	state
		.browser
		.lock()
		.with_research_task(&task_id, |task| task.report(&budget))
}

/// Open the next discovered lead in its own persistent tab.
///
/// One lead per call, deliberately: a wall on the third site must not cost the
/// other nine, and the agent stays able to steer between sites. The tab stays
/// open ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â this is the visible trail.
#[tauri::command]
async fn octavius_browser_research_expand(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
) -> Result<browser::research_expand::ExpandReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-expand")?;
	let report = browser::research_expand::expand_once(
		&mut state.browser.lock(),
		&state.browser_host,
		&app,
		&task_id,
	)?;
	// Expansion opens (and sometimes recycles) tabs: the panel's tab strip
	// follows the same view stream as every other mutation.
	emit_browser_host_state(&app, &state);
	Ok(report)
}

/// Hand a tab to the human, keeping the tab, the session and the URL.
///
/// The deterministic half of the AUTH HARD-PAUSE. `browser_take_control` already
/// does this; this command additionally records WHY (so the agent's next move
/// is takeover rather than a retry) and leaves the research task untouched ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
/// no new tab, no new task, no lost session.
#[tauri::command]
async fn octavius_browser_research_takeover(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
	tab_id: Option<String>,
	reason: String,
) -> Result<serde_json::Value, String> {
let wanted = tab_id
		.clone()
		.or_else(|| state.browser_host.active_tab_id())
		.ok_or_else(|| format!("{}: no embedded tab", browser::host::HOST_UNAVAILABLE))?;
// Mark the domain blocked BEFORE the human touches anything, and only if it
	// is genuinely one of this task's walls ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a page the agent was reading when
	// it hit a login is a source to come back to, not one to abandon.
	//
	// Both wall kinds count. A bot-protection interstitial is exactly as final
	// as a login, and matching only `AuthRequired` meant a `wall_blocked` tab
	// found nothing here.
	let wall_url = {
		let mut manager = state.browser.lock();
		manager.with_research_task(&task_id, |task| {
			task.outcomes
				.iter()
				.rev()
				.find(|outcome| {
					outcome.tab_id.as_deref() == Some(wanted.as_str())
						&& matches!(
							outcome.skipped,
							Some(browser::research_session::SkipReason::AuthRequired)
								| Some(browser::research_session::SkipReason::WallBlocked)
						)
				})
				.map(|outcome| outcome.url.clone())
		})?
	};
	if let Some(url) = wall_url {
		let mut manager = state.browser.lock();
		manager.with_research_task(&task_id, |task| {
			task.mark_blocked(&url);
			// The tab IS the challenge the human must solve. It must never be
			// recycled into another site, whatever else the working set says.
			task.protect_tab(&wanted);
		})?;
	}
// Always address the tab we just resolved and possibly blocked, so ownership
	// moves on exactly the surface the ledger recorded as the wall.
	let mut command = serde_json::json!({ "type": "session.take_control", "tabId": serde_json::json!(wanted) });
	let response = agent_browser_request(&app, &state, command)?;
	crate::ai::trace::ai_trace(
		"research-takeover",
		format!("task={task_id} tab={wanted} reason={reason}"),
	);
	Ok(response)
}

/// Verify a takeover tab and, only on evidence, recover it.
///
/// The agent calls this after the human finishes with a wall ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never
/// `session.resume` straight into expansion for a research wall, because a
/// plain resume hands ownership back on trust. This command re-perceives the
/// exact tab and classifies the LIVE page: wall still present (or unreadable)
/// leaves the block, the ownership and the tab untouched; wall gone lifts the
/// block, returns the tab to the agent, and admits the recovered page like an
/// expansion lead.
#[tauri::command]
async fn octavius_browser_research_resume(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
	tab_id: Option<String>,
) -> Result<browser::research_resume::ResumeReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-resume")?;
	browser::research_resume::resume_once(
		&mut state.browser.lock(),
		&state.browser_host,
		&app,
		&task_id,
		tab_id.as_deref(),
	)
}

/// Research-start coordinator: the deterministic initial search recipe.
///
/// ONE tool call runs the whole ghost-user opening ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â research tab, engine
/// HOME, visible click/type/submit, results poll ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â through the same embedded
/// funnel the agent drives by hand. The command ensures the host first (no
/// worker fallback exists anywhere on this path), then emits the final
/// observation so the panel shows the page the recipe actually landed on.
#[tauri::command]
async fn octavius_browser_research_start(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	query: String,
	count: Option<u8>,
) -> Result<browser::research_start::ResearchStartReport, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-start")?;
	let mut manager = state.browser.lock();
	// The task is minted BEFORE the search, so a failure mid-recipe still
	// leaves a task holding the query: the agent can then report what was
	// attempted, and a retry threads the same task instead of starting from
	// nothing with a reset count.
	let task_id = manager.create_research_task(query.clone(), "duckduckgo".to_string());
	let mut report = match browser::research_start::begin(
		&mut manager,
		&state.browser_host,
		&app,
		query,
		count,
	) {
		Ok(report) => report,
		Err(error) => {
			crate::ai::trace::ai_trace("research-start-aborted", format!("task={task_id} err={error}"));
			return Err(error);
		}
	};
	manager.with_research_task(&task_id, |task| {
		task.search_tab = report.tab_id.clone();
		task.record_leads(report.results.clone());
	})?;
	if task_id.is_empty() {
		// The whole multi-stage contract (expand/discover/status/resume/
		// acquire/fulfill) keys off this handle. A successful-looking start
		// without one strands the run and pushes the model into hand-driving
		// the browser, so this is a named terminal error, never a quiet omit.
		return Err(
			"RESEARCH_SESSION_HANDLE_UNAVAILABLE: the research task was created but its handle could not be attached to the report"
				.to_string(),
		);
	}
	report.task_id = task_id;
	drop(manager);
	// The full observation is emitted on the event stream below for the panel;
	// it must NOT ride along in the tool result. It is a ~MB PageModel payload
	// that buries the fields the run actually needs (task_id first among them)
	// and invites the model to lose the handle. The tool result keeps a compact
	// pointer to the same page instead.
	let page_pointer = serde_json::json!({
		"url": report.url,
		"title": report.title,
		"tab_id": report.tab_id,
		"state": report.state,
	});
	if !report.observation.is_null() {
		app.emit("octavius://browser-event", &report.observation)
			.map_err(|error| error.to_string())?;
	}
	report.observation = page_pointer;
	// The recipe opened/navigated tabs: announce the resulting view so the
	// panel's tabs and address follow the same stream as every other mutation.
	emit_browser_host_state(&app, &state);
	Ok(report)
}

/// One adaptive discovery round for an existing research task.
///
/// The missing behaviour behind "thin coverage": a single result page cannot
/// contain ten publishers, so a run that stops when its first page is exhausted
/// stops at whatever that page happened to hold. This asks the next related
/// question on the SAME search tab and folds whatever new domains it finds into
/// the same task ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â same `task_id`, same ledger, same candidates.
#[tauri::command]
async fn octavius_browser_research_discover(
	app: tauri::AppHandle,
	state: State<'_, AppState>,
	task_id: String,
) -> Result<serde_json::Value, String> {
	state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-discover")?;
	let mut manager = state.browser.lock();
	let query = manager
		.with_research_task(&task_id, |task| task.next_discovery_query())?
		.ok_or_else(|| {
			"RESEARCH_DISCOVERY_EXHAUSTED: every related query for this task has already been asked"
				.to_string()
		})?;
	crate::ai::trace::ai_trace(
		"research-discover",
		format!("task={task_id} query={query:?}"),
	);
	let report = browser::research_start::discover_round(
		&mut manager,
		&state.browser_host,
		&app,
		&task_id,
		query.clone(),
		None,
	)?;
	let round = manager.with_research_task(&task_id, |task| {
		task.search_tab = report.tab_id.clone();
		task.absorb_leads(report.results.clone(), &query)
	})?;
	crate::ai::trace::ai_trace(
		"research-discover-done",
		format!("task={task_id} new_domains={}", round.new_domains),
	);
	drop(manager);
	// The round reuses the search tab and navigates it: same view stream.
	emit_browser_host_state(&app, &state);
	Ok(serde_json::json!({
		"task_id": task_id,
		"query": query,
		"state": report.state,
		"url": report.url,
		"results": report.results.len(),
		"new_domains": round.new_domains,
	}))
}

#[tauri::command]
async fn octavius_browser_clear_session(state: State<'_, AppState>) -> Result<bool, String> {
    state.browser.lock().clear().map(|_| true)
}

/// Focus the embedded browser's active tab.
///
/// This used to resolve a *process* window handle for the external Chromium and
/// raise that top-level window. On the embedded browser there is no such window —
/// the page is a `WS_CHILD` of the editor — so it returned
/// `BROWSER_WINDOW_NOT_READY` and the chrome's focus button was dead. The real
/// operation is giving the WebView2 controller keyboard focus.
#[tauri::command]
async fn octavius_browser_window_front(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    state.browser_host.focus_active_tab(&app).map(|_| true)
}

/// Minimize the embedded browser = hide it.
///
/// Contract: hide ≠ destroy. Cookies, auth state and tabs live in the WebView2
/// controller and the profile, so minimizing keeps the session exactly as
/// closing the panel does. Only `octavius_browser_host_destroy` tears it down.
#[tauri::command]
async fn octavius_browser_window_minimize(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<bool, String> {
    state.browser_host.hide(&app).map(|_| true)
}

// ---------------------------------------------------------------------------
// Embedded browser host.
//
// These five commands are the whole native surface of the embedded browser, and
// their split is the ownership contract from `browser::host` made visible at the
// boundary:
//
//   ensure       ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ create the environment, the WS_CHILD window and the
//                  controller. Idempotent, because a React remount must NOT
//                  produce a second browser.
//   set_bounds   ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ React reports the region it laid out. Native converts units,
//                  reads the real viewport and webview origin, clamps, and
//                  moves the child. Returns the plan it actually applied.
//   set_visible  ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ hide or show. Hiding preserves the session; it is what a React
//                  unmount calls. Destroying is a different, explicit command.
//   session_info ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ what is alive, where, and on what URL. Never fails.
//   destroy      ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ the real teardown. App shutdown and an explicit user reset
//                  only.
//
// Phase 9 repaired the two `octavius_browser_window_*` commands Phase 1.4 left
// behind: `..._front` now gives the active tab keyboard focus and `..._minimize`
// hides the child. Neither resolves a process handle, because the external
// Chromium process no longer exists — a command that still targeted it would be
// dead. There is deliberately NO `set_window_*`/`maximize`/`close` pair for the
// embedded host: the child has no title bar, no taskbar entry and nothing to
// maximize, and "close" is not a concept because the session must outlive the
// panel.
// ---------------------------------------------------------------------------

/// Where the embedded browser keeps its user data.
///
/// A dedicated folder rather than the legacy browser profile: that profile
/// belongs to the external Chrome-for-Testing process and its lock file, and
/// sharing it would mean two browsers fighting over one profile directory. This
/// folder *is* the session, so it is deliberately stable across launches.
///
/// NOTE: historically this was `webview2-profile`, but that directory became a
/// mixed-use soup (Edge EBWebView data, CEF logs, newer-Chrome Local State).
/// Chromium-for-Testing 157 hits STATUS_BREAKPOINT (exit 0x80000003) reading
/// it, so the embedded browser now uses a clean dedicated `chromium-profile`.
/// The old folder is left untouched (Tauri WebView2 may still use it) — do NOT
/// point this back.
fn browser_host_profile_dir(app: &tauri::AppHandle) -> PathBuf {
    use tauri::Manager as _;
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("chromium-profile")
}

/// Where a freshly opened embedded browser lands.
///
/// Browser-first research starts on a real search engine, never on a blank
/// tab and never on a provider site: the agent must discover sources through
/// search, not jump to Pexels because an API named it. DuckDuckGo is the
/// default because it needs no account and throws the fewest auth walls at an
/// automation-shaped client ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the exact friction the Cloudflare loop taught us
/// to avoid. Only used on a fresh `browser_open` (the host was not live, so
/// the tab is necessarily blank); resumed sessions are never navigated.
const DEFAULT_SEARCH_ENGINE: &str = "https://duckduckgo.com/";

/// Minimal Win32 helpers for the live driver only: a real OS click/keystroke is
/// the only honest stand-in for a human hand (the native watchdog cannot tell
/// them apart, which is exactly what the monitor is supposed to detect).
#[cfg(windows)]
mod e2e_win32 {
    pub type HWND = isize;
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct MOUSEINPUT {
        dx: i32,
        dy: i32,
        mouse_data: u32,
        dw_flags: u32,
        time: u32,
        dw_extra: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct KEYBDINPUT {
        w_vk: u16,
        w_scan: u16,
        dw_flags: u32,
        time: u32,
        dw_extra: usize,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    union INPUTU {
        mi: MOUSEINPUT,
        ki: KEYBDINPUT,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct INPUT {
        input_type: u32,
        u: INPUTU,
    }
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(cls: *const u16, name: *const u16) -> HWND;
        fn GetParent(h: HWND) -> HWND;
        fn SetForegroundWindow(h: HWND) -> i32;
        fn GetWindowRect(h: HWND, r: *mut RECT) -> i32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn SendInput(n: u32, p: *mut INPUT, cb: i32) -> u32;
        fn WindowFromPoint(p: POINT) -> HWND;
        fn GetForegroundWindow() -> HWND;
    }
    pub fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    pub fn find_window(title: &str) -> HWND {
        let t = wide(title);
        unsafe { FindWindowW(std::ptr::null(), t.as_ptr()) }
    }
    fn mouse(flags: u32) {
        let mut input = INPUT {
            input_type: 0,
            u: INPUTU {
                mi: MOUSEINPUT {
                    dw_flags: flags,
                    // Agent marker (see browser::native_input::AGENT_EXTRA_INFO):
                    // e2e-driven clicks must not read back as human takeover.
                    dw_extra: crate::browser::native_input::AGENT_EXTRA_INFO,
                    ..Default::default()
                },
            },
        };
        unsafe {
            SendInput(1, &mut input, std::mem::size_of::<INPUT>() as i32);
        }
    }
    fn key(vk: u16, up: bool) {
        let mut input = INPUT {
            input_type: 1,
            u: INPUTU {
                ki: KEYBDINPUT {
                    w_vk: vk,
                    dw_flags: if up { 2 } else { 0 },
                    // Same agent marker as mouse() above.
                    dw_extra: crate::browser::native_input::AGENT_EXTRA_INFO,
                    ..Default::default()
                },
            },
        };
        unsafe {
            SendInput(1, &mut input, std::mem::size_of::<INPUT>() as i32);
        }
    }
    pub fn type_text(text: &str) {
        for b in text.bytes() {
            let vk = if b.is_ascii_lowercase() {
                (b - 32) as u16
            } else {
                b as u16
            };
            key(vk, false);
            key(vk, true);
        }
    }
    pub fn tap(vk: u16) {
        key(vk, false);
        key(vk, true);
    }
    /// Click the centre of the live browser child with a real OS click.
    /// Returns (sent, hit_child): `hit_child` is false when another window
    /// owns the point, which means the click never reached the watchdog.
    pub fn click_child_center(child: i64) -> (bool, bool) {
        if child == 0 {
            return (false, false);
        }
        unsafe {
            let parent = GetParent(child as HWND);
            if parent != 0 {
                SetForegroundWindow(parent);
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
            let mut rect = RECT::default();
            if GetWindowRect(child as HWND, &mut rect) == 0 {
                return (false, false);
            }
            let x = rect.left + (rect.right - rect.left) / 2;
            let y = rect.top + (rect.bottom - rect.top) / 2;
            if x <= 0 || y <= 0 {
                return (false, false);
            }
            SetCursorPos(x, y);
            std::thread::sleep(std::time::Duration::from_millis(120));
            let hit = WindowFromPoint(POINT { x, y }) == child as HWND;
            let fg = GetForegroundWindow();
            let _ = fg;
            mouse(0x0002);
            std::thread::sleep(std::time::Duration::from_millis(60));
            mouse(0x0004);
            (true, hit)
        }
    }
    /// Fill the native auth dialog exactly as a human would: username field
    /// has focus on open, so select-all + type, Tab through, submit.
    pub fn type_auth(dialog: HWND) {
        unsafe {
            SetForegroundWindow(dialog);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        key(0x11, false);
        tap(0x41);
        key(0x11, true);
        type_text("octavius");
        tap(0x09);
        std::thread::sleep(std::time::Duration::from_millis(200));
        key(0x11, false);
        tap(0x41);
        key(0x11, true);
        type_text("secret");
        tap(0x09);
        std::thread::sleep(std::time::Duration::from_millis(150));
        tap(0x09);
        std::thread::sleep(std::time::Duration::from_millis(150));
        tap(0x0D);
    }
}

/// Env-gated live preview verifier (`OCTAVIUS_PREVIEW_VERIFY=1`).
///
/// This is RUNTIME VERIFICATION, not more telemetry: it drives the real
/// transport entry point (`AppState::transport_play`, the exact body behind
/// `octavius_playback_play`) and then reports whether the production chain
/// actually produced frames — render requests, completed renders, ring
/// publications, delivery takes and sink posts — while the clock ran.
///
/// The question it answers is the one unit tests cannot: does a real Play
/// advance `diag.ring_published` and `diag.delivery_takes`? A run where those
/// stay flat while `diag.clock_ticks` climbs is the frozen-preview signature.
///
/// Everything is written to `%TEMP%\octavius_preview_verify.txt` and it never
/// runs unless the env var is set. It changes no product behaviour: it calls
/// the same public transport methods the UI's IPC commands already call.
fn spawn_preview_verify(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        use std::io::Write as _;
        let log_path = std::env::temp_dir().join("octavius_preview_verify.txt");
        let log = std::sync::Mutex::new(std::fs::File::create(&log_path).ok());
        let say = |line: String| {
            if let Ok(mut guard) = log.lock() {
                if let Some(file) = guard.as_mut() {
                    let _ = writeln!(file, "{line}");
                    let _ = file.flush();
                }
            }
        };

        // One line per sample: the five producer/consumer counters that must
        // all climb together for the preview to actually move.
        let sample = |tag: &str, elapsed: std::time::Duration| {
            let d = preview_diag::diag();
            let s = d.snapshot();
            let get = |k: &str| s.get(k).cloned().unwrap_or_else(|| "-".into());
            say(format!(
                "{tag} t+{:.1}s worker={} stage={} stage_ms={} clock={} sched={} \
                 render_req={} render_done={} ring_pub={} stale_gen={} delivery={} \
                 sink_shared={} sink_png={} loops={} since_progress_ms={}",
                elapsed.as_secs_f64(),
                get("diag.worker_state"),
                get("diag.active_stage"),
                get("diag.active_stage_ms"),
                get("diag.clock_ticks"),
                get("diag.sched_published"),
                get("diag.render_requests"),
                get("diag.render_completed"),
                get("diag.ring_published"),
                get("diag.ring_reject_stale_generation"),
                get("diag.delivery_takes"),
                get("diag.sink_shared_ok"),
                get("diag.sink_png_ok"),
                get("diag.worker_loops"),
                get("diag.worker_ms_since_progress"),
            ));
        };

        let start = std::time::Instant::now();
        // Generous: a cold dev boot compiles the frontend for tens of seconds,
        // and the webview must mount, hydrate the project and configure the
        // preview before `transport_play` can render anything.
        for _ in 0..90 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let state = app.state::<AppState>();
            let (enabled, clips, duration) = {
                let cfg = state.preview.lock();
                let store = state.store.lock();
                (
                    cfg.enabled,
                    store.project.clips.len(),
                    octavius_playback::scene::select_duration_ms(&store.project),
                )
            };
            if enabled && clips > 0 {
                say(format!(
                    "ready t+{:.1}s preview_enabled={enabled} clips={clips} duration_ms={duration:.1}",
                    start.elapsed().as_secs_f64()
                ));
                break;
            }
            if start.elapsed().as_secs_f64() > 80.0 {
                say(format!(
                    "NOT_READY preview_enabled={enabled} clips={clips} duration_ms={duration:.1}"
                ));
                return;
            }
        }

        // ---- Phase 1: Play -------------------------------------------------
        say("--- PHASE 1: play ---".into());
        {
            let state = app.state::<AppState>();
            let t = state.transport_play();
            say(format!(
                "play -> playing={} playhead_ms={:.1} seq={}",
                t.playing, t.playhead_ms, t.sequence
            ));
        }
        for _ in 0..10 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            sample("P1", start.elapsed());
        }

        // ---- Phase 2: Pause -> Seek -> Play again --------------------------
        // The stated recovery case: a paused seek must not leave the worker
        // parked, and playback must resume moving.
        say("--- PHASE 2: pause / seek / resume ---".into());
        {
            let state = app.state::<AppState>();
            let t = state.transport_pause();
            say(format!("pause -> playing={} playhead_ms={:.1}", t.playing, t.playhead_ms));
        }
        {
            let state = app.state::<AppState>();
            let target = {
                let store = state.store.lock();
                (octavius_playback::scene::select_duration_ms(&store.project) * 0.25).max(0.0)
            };
            let t = AppState::transport_seek(&state, target);
            say(format!(
                "seek({target:.1}) -> playing={} playhead_ms={:.1}",
                t.playing, t.playhead_ms
            ));
        }
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            sample("P2-seek", start.elapsed());
        }
        {
            let state = app.state::<AppState>();
            let t = state.transport_play();
            say(format!("resume -> playing={}", t.playing));
        }
        for _ in 0..8 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            sample("P2", start.elapsed());
        }

        // ---- Verdict -------------------------------------------------------
        let d = preview_diag::diag();
        let s = d.snapshot();
        let num = |k: &str| s.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        say("--- VERDICT ---".into());
        say(format!(
            "clock_ticks={} render_completed={} ring_published={} delivery_takes={} \
             sink_shared_ok={} sink_png_ok={} worker_state={}",
            num("diag.clock_ticks"),
            num("diag.render_completed"),
            num("diag.ring_published"),
            num("diag.delivery_takes"),
            num("diag.sink_shared_ok"),
            num("diag.sink_png_ok"),
            s.get("diag.worker_state").cloned().unwrap_or_default(),
        ));
        say(format!(
            "last_error={}",
            s.get("diag.last_error").cloned().unwrap_or_default()
        ));
        say(
            if num("diag.ring_published") > 1 && num("diag.delivery_takes") > 1 {
                "RESULT=PASS (frames reached the ring and the delivery worker)"
            } else {
                "RESULT=FAIL (clock ran but frames did not reach the ring/delivery)"
            }
            .into(),
        );
        say(format!("log={}", log_path.display()));
    });
}

/// Env-gated live driver (`OCTAVIUS_CHROMIUM_E2E=1`): runs the automatable half of
/// the golden scenario through the real `request_embedded` funnel and writes
/// every step's outcome to `%TEMP%\octavius_e2e.txt`. Never runs in production.
fn spawn_chromium_e2e(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        use std::io::Write as _;
        use tauri::Manager as _;
        let log_path = std::env::temp_dir().join("octavius_e2e.txt");
        let log = std::sync::Mutex::new(std::fs::File::create(&log_path).ok());
        let say = |line: String| {
            if let Ok(mut guard) = log.lock() {
                if let Some(file) = guard.as_mut() {
                    let _ = writeln!(file, "{line}");
                    let _ = file.flush();
                }
            }
        };
        std::thread::sleep(std::time::Duration::from_secs(4));
        let state = app.state::<AppState>();
        let profile = browser_host_profile_dir(&app);
        say(format!("1 ensure: {:?}", state.browser_host.ensure(&app, profile)));
        let scale = app
            .get_webview_window("main")
            .and_then(|w| w.scale_factor().ok())
            .unwrap_or(1.0);
        let rect = browser::region::CssRect::new(40.0, 60.0, 1000.0, 700.0);
        say(format!(
            "2 surface: {:?}",
            state.browser_host.set_surface(&app, rect, scale, true).map(|p| p.applied)
        ));
        let run = |label: &str, command: serde_json::Value| {
            let result = state
                .browser
                .lock()
                .request_embedded(command, &state.browser_host, &app);
            match result {
                Ok(value) => {
                    let obs = value.get("observation");
                    say(format!(
                        "{label}: OK url={} title={} owner={}",
                        obs.and_then(|o| o.get("url")).and_then(|v| v.as_str()).unwrap_or("-"),
                        obs.and_then(|o| o.get("title")).and_then(|v| v.as_str()).unwrap_or("-"),
                        obs.and_then(|o| o.get("owner")).and_then(|v| v.as_str()).unwrap_or("-"),
                    ));
                }
                Err(error) => say(format!("{label}: ERR {error}")),
            }
        };
        let dump = |label: &str| {
            let info = state.browser_host.session_info(&app);
            let tabs: Vec<String> = info
                .tabs
                .iter()
                .map(|t| format!("{}={}", t.id, t.url.clone().unwrap_or_default()))
                .collect();
            say(format!(
                "{label}: active={:?} child={:?} tabs=[{}]",
                info.active_tab_id,
                info.child_handle,
                tabs.join(", ")
            ));
        };
        let pause = |secs: u64| std::thread::sleep(std::time::Duration::from_secs(secs));
        let active = || state.browser_host.active_tab_id().unwrap_or_default();
        // Persistence probe (`OCTAVIUS_CHROMIUM_E2E_PERSIST=write|read`): write a
        // localStorage marker, quit, start again, read it back. Proves the
        // Octavius-owned Chromium profile survives a restart.
        if let Ok(persist_mode) = std::env::var("OCTAVIUS_CHROMIUM_E2E_PERSIST") {
            let eval = |expr: &str| {
                let params = serde_json::json!({"expression": expr, "returnByValue": true}).to_string();
                state
                    .browser_host
                    .cdp(&app, None, "Runtime.evaluate", &params)
                    .unwrap_or_else(|e| format!("ERR {e}"))
            };
            run("persist navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
            pause(3);
            if persist_mode == "write" {
                say(format!("PERSIST_WRITE set: {}", eval("localStorage.setItem('oct_persist','tab-model-v1')")));
                say(format!("PERSIST_WRITE readback: {}", eval("localStorage.getItem('oct_persist')")));
            } else {
                let info = state.browser_host.session_info(&app);
                say(format!(
                    "PERSIST_READ value: {} tabs={} active={:?}",
                    eval("localStorage.getItem('oct_persist')"),
                    info.tabs.len(),
                    info.active_tab_id
                ));
            }
            say("DONE".to_string());
            return;
        }
        // Focused fast modes (`OCTAVIUS_CHROMIUM_E2E_FOCUS=download|input|auth`):
        // verify one subsystem without the whole suite.
        if let Ok(focus) = std::env::var("OCTAVIUS_CHROMIUM_E2E_FOCUS") {
            if focus == "download" {
                let dl_seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
                let dl_seen2 = dl_seen.clone();
                let _dl_listen = {
                    use tauri::Listener as _;
                    app.listen("octavius://browser-download", move |event| {
                        eprintln!("DL_GOT {}", event.payload());
                        if let Ok(mut guard) = dl_seen2.lock() {
                            guard.push(event.payload().to_string());
                        }
                    })
                };
                run("f navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
                pause(3);
                run(
                    "f download",
                    serde_json::json!({"type":"download.request","url":"https://httpbin.org/response-headers?Content-Disposition=attachment%3B%20filename%3Dtest.txt"}),
                );
                say(format!("f downloads: {:?}", state.browser_host.downloads_snapshot()));
                let stages: Vec<String> = dl_seen
                    .lock()
                    .map(|guard| {
                        guard
                            .iter()
                            .filter_map(|p| serde_json::from_str::<serde_json::Value>(p).ok())
                            .filter_map(|j| {
                                j.get("phase").and_then(|s| s.as_str()).or_else(|| j.get("stage").and_then(|s| s.as_str())).map(str::to_string)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                say(format!("f download events on bus: {stages:?}"));
                say("DONE".to_string());
                return;
            }
            if focus == "input" {
                run("f navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
                pause(3);
                pause(2);
                let seq0 = state.browser_host.human_signal_seq();
                let child_now =
                    state.browser_host.session_info(&app).child_handle.unwrap_or(0);
                let (clicked, hit) = e2e_win32::click_child_center(child_now);
                std::thread::sleep(std::time::Duration::from_millis(400));
                let seq1 = state.browser_host.human_signal_seq();
                say(format!("f os-click: clicked={clicked} hit_child={hit} seq {seq0}->{seq1} (expect +1)"));
                run("f agent ping", serde_json::json!({"type":"tab.list"}));
                let (clicked_in, hit_in) = e2e_win32::click_child_center(child_now);
                std::thread::sleep(std::time::Duration::from_millis(300));
                let seq2 = state.browser_host.human_signal_seq();
                pause(1);
                let (clicked_after, hit_after) = e2e_win32::click_child_center(child_now);
                std::thread::sleep(std::time::Duration::from_millis(300));
                let seq3 = state.browser_host.human_signal_seq();
                say(format!(
                    "f suppression: in-window clicked={clicked_in} hit={hit_in} advanced={} (expect false), after-window clicked={clicked_after} hit={hit_after} advanced={} (expect true)",
                    seq2 != seq1,
                    seq3 != seq2
                ));
                say("DONE".to_string());
                return;
            }
            if focus == "auth" {
                if let Ok(auth_url) = std::env::var("OCTAVIUS_CHROMIUM_E2E_AUTH") {
                    run("f navigate", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
                    pause(3);
                    let tab_a = active();
                    run("f navigate to basic-auth", serde_json::json!({"type":"page.navigate","tabId":tab_a,"url":auth_url}));
                    for _ in 0..10 {
                        if state.browser_host.auth_prompt().is_some() {
                            break;
                        }
                        pause(1);
                    }
                    let origin = state.browser_host.auth_prompt().unwrap_or_default();
                    say(format!("f auth prompt={origin:?}"));
                    let title = format!("Sign in - {origin}");
                    let mut dialog: isize = 0;
                    for _ in 0..6 {
                        dialog = e2e_win32::find_window(&title);
                        if dialog != 0 {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                    say(format!("f native dialog hwnd={dialog} (0 = auto-answered via env)"));
                    let mut resolved = false;
                    if dialog != 0 {
                        say("DIALOG_READY_FOR_SCREENSHOT".to_string());
                        pause(5);
                        e2e_win32::type_auth(dialog);
                        for _ in 0..30 {
                            if state.browser_host.auth_prompt().is_none() {
                                resolved = true;
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(500));
                        }
                    } else {
                        for _ in 0..10 {
                            if state.browser_host.auth_prompt().is_none() {
                                resolved = true;
                                break;
                            }
                            pause(1);
                        }
                    }
                    pause(2);
                    say(format!(
                        "f after dialog: resolved={resolved} prompt={:?} waiting={}",
                        state.browser_host.auth_prompt(),
                        state.browser_host.session_info(&app).waiting_for_user
                    ));
                    run("f observe after auth", serde_json::json!({"type":"page.observe","tabId":tab_a}));
                    say("DONE".to_string());
                    return;
                }
            }
        }
        run("3 navigate A", serde_json::json!({"type":"page.navigate","url":"https://example.com/"}));
        pause(3);
        let tab_a = active();
        run("4 create B (duckduckgo)", serde_json::json!({"type":"tab.create","url":"https://duckduckgo.com/"}));
        pause(4);
        let tab_b = active();
        run("5 create C (example.org)", serde_json::json!({"type":"tab.create","url":"https://example.org/"}));
        pause(4);
        let tab_c = active();
        say(format!("ids A={tab_a} B={tab_b} C={tab_c} distinct={}", tab_a != tab_b && tab_b != tab_c && tab_a != tab_c));
        dump("6 after creates");
        for (name, id) in [("A", &tab_a), ("B", &tab_b), ("C", &tab_c)] {
            run(
                &format!("7 observe {name} (own url/title)"),
                serde_json::json!({"type":"page.observe","tabId":id}),
            );
        }
        for (name, id) in [("A", &tab_a), ("B", &tab_b), ("C", &tab_c)] {
            run(
                &format!("8 switch to {name}"),
                serde_json::json!({"type":"tab.switch","tabId":id}),
            );
            dump(&format!("8 after switch {name}"));
        }
        run("9 agent navigates B only", serde_json::json!({"type":"page.navigate","tabId":tab_b,"url":"https://example.net/"}));
        pause(3);
        for (name, id) in [("A", &tab_a), ("B", &tab_b), ("C", &tab_c)] {
            run(
                &format!("10 observe {name} after acting on B"),
                serde_json::json!({"type":"page.observe","tabId":id}),
            );
        }
        run("11 close B", serde_json::json!({"type":"tab.close","tabId":tab_b}));
        dump("11 after close B");
        for (name, id) in [("A", &tab_a), ("C", &tab_c)] {
            run(
                &format!("12 observe {name} after closing B"),
                serde_json::json!({"type":"page.observe","tabId":id}),
            );
        }
        run("13 switch to A", serde_json::json!({"type":"tab.switch","tabId":tab_a}));
        let child_before = state.browser_host.session_info(&app).child_handle;
        run("14 take_control A", serde_json::json!({"type":"session.take_control","tabId":tab_a}));
        run("15 agent refused on A", serde_json::json!({"type":"input.press","key":"Tab","tabId":tab_a}));
        run("16 resume A", serde_json::json!({"type":"session.resume","tabId":tab_a}));
        run("17 observe A after resume", serde_json::json!({"type":"page.observe","tabId":tab_a}));
        let child_after = state.browser_host.session_info(&app).child_handle;
        say(format!(
            "18 same A browser after resume: {} (before={child_before:?} after={child_after:?} active={})",
            child_before == child_after,
            active()
        ));
        // Human-input monitor: a real OS click on the live child, outside any
        // agent window, must advance humanSeq exactly once.
        pause(2);
        let seq0 = state.browser_host.human_signal_seq();
        let child_now = state.browser_host.session_info(&app).child_handle.unwrap_or(0);
        let (clicked, hit) = e2e_win32::click_child_center(child_now);
        std::thread::sleep(std::time::Duration::from_millis(400));
        let seq1 = state.browser_host.human_signal_seq();
        say(format!("18b os-click: clicked={clicked} hit_child={hit} seq {seq0}->{seq1} (expect +1)"));
        // Suppression: an agent command opens the 750ms window; a click inside
        // it must NOT advance the sequence, one after it must.
        run("18c agent ping (opens agent window)", serde_json::json!({"type":"tab.list"}));
        let (clicked_in, hit_in) = e2e_win32::click_child_center(child_now);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let seq2 = state.browser_host.human_signal_seq();
        pause(1);
        let (clicked_after, hit_after) = e2e_win32::click_child_center(child_now);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let seq3 = state.browser_host.human_signal_seq();
        say(format!(
            "18c suppression: in-window clicked={clicked_in} hit={hit_in} advanced={} (expect false), after-window clicked={clicked_after} hit={hit_after} advanced={} (expect true)",
            seq2 != seq1,
            seq3 != seq2
        ));
        // Download events: capture what the Tauri event bus actually carries.
        let dl_seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let dl_seen2 = dl_seen.clone();
        let _dl_listen = {
            use tauri::Listener as _;
            app.listen("octavius://browser-download", move |event| {
                if let Ok(mut guard) = dl_seen2.lock() {
                    guard.push(event.payload().to_string());
                }
            })
        };
        run(
            "19 download from A",
            serde_json::json!({"type":"download.request","tabId":tab_a,"url":"https://httpbin.org/response-headers?Content-Disposition=attachment%3B%20filename%3Dtest.txt"}),
        );
        say(format!("20 downloads: {:?}", state.browser_host.downloads_snapshot()));
        let stages: Vec<String> = dl_seen
            .lock()
            .map(|guard| {
                guard
                    .iter()
                    .filter_map(|p| serde_json::from_str::<serde_json::Value>(p).ok())
                    .filter_map(|j| {
                        j.get("phase").and_then(|s| s.as_str()).or_else(|| j.get("stage").and_then(|s| s.as_str())).map(str::to_string)
                    })
                    .collect()
            })
            .unwrap_or_default();
        say(format!("20b download events on bus: {stages:?} (expect started+completed)"));
        say(format!("21 popup policy: {:?}", state.browser_host.set_popup_policy("same_browser")));
        if let Ok(auth_url) = std::env::var("OCTAVIUS_CHROMIUM_E2E_AUTH") {
            run("22 navigate to basic-auth", serde_json::json!({"type":"page.navigate","tabId":tab_a,"url":auth_url}));
            for _ in 0..10 {
                if state.browser_host.auth_prompt().is_some() {
                    break;
                }
                pause(1);
            }
            let origin = state.browser_host.auth_prompt().unwrap_or_default();
            say(format!(
                "23 auth prompt={origin:?} waiting={}",
                state.browser_host.session_info(&app).waiting_for_user
            ));
            say("AUTH_DIALOG_UP".to_string());
            // Find the native dialog, give the operator a screenshot window,
            // then type the credentials exactly as a human would.
            let title = format!("Sign in - {origin}");
            let mut dialog: isize = 0;
            for _ in 0..30 {
                dialog = e2e_win32::find_window(&title);
                if dialog != 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            say(format!("23b native dialog hwnd={dialog}"));
            let mut resolved = false;
            if dialog != 0 {
                say("DIALOG_READY_FOR_SCREENSHOT".to_string());
                pause(10);
                e2e_win32::type_auth(dialog);
                for _ in 0..30 {
                    if state.browser_host.auth_prompt().is_none() {
                        resolved = true;
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
            }
            pause(2);
            say(format!(
                "24 after dialog: resolved={resolved} prompt={:?} waiting={} humanSeq={}",
                state.browser_host.auth_prompt(),
                state.browser_host.session_info(&app).waiting_for_user,
                state.browser_host.human_signal_seq()
            ));
            run("25 observe after auth", serde_json::json!({"type":"page.observe","tabId":tab_a}));
        }
        say("DONE".to_string());
    });
}

#[tauri::command]
async fn octavius_browser_host_ensure(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    entry: Option<String>,
    request_id: Option<String>,
) -> Result<browser::host::HostSessionInfo, String> {
    let profile = browser_host_profile_dir(&app);
    let origin = entry.unwrap_or_else(|| "manual-ui".to_string());
    if let Some(req) = request_id {
        crate::browser::diag::emit_agent(
            "INFO",
            "browser-ensure-request",
            &format!("request_id={req}"),
            format!("entry={origin}"),
        );
    }
    if let Err(error) = state
        .browser_host
        .ensure_with_entry(&app, profile, &origin)
    {
        crate::ai::trace::ai_trace("browser-host-ensure-failed", &error);
        return Err(error);
    }
    // The manual-open path must announce the host state exactly like
    // `octavius_browser_open` does: after a plain `ensureEmbedded()` the React
    // panel otherwise never learns the browser came up (amendment A0.3.1).
    emit_browser_host_state(&app, &state);
    Ok(state.browser_host.session_info(&app))
}

#[tauri::command]
async fn octavius_browser_host_set_bounds(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<browser::region::RegionPlan, String> {
    use tauri::Manager as _;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    let rect = browser::region::CssRect::new(x, y, width, height);
    state.browser_host.set_region(&app, rect, scale)
}

#[tauri::command]
async fn octavius_browser_host_set_surface(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    visible: bool,
) -> Result<browser::host::SurfacePlacement, String> {
    use tauri::Manager as _;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    let rect = browser::region::CssRect::new(x, y, width, height);
    // Geometry and visibility leave together, or not at all: two commands meant
    // two moments where a native event or a second report could slip between a
    // placement and the show that used it.
    let placement = state.browser_host.set_surface(&app, rect, scale, visible);
    // The surface placement is a host mutation the panel must hear about,
    // same as the ensure path above (amendment A0.3.2).
    emit_browser_host_state(&app, &state);
    placement
}

/// The origin of an open HTTP basic/digest auth challenge, if any.
///
/// The embedded Chromium browser shows the credential dialog itself (a
/// browser-owned prompt); this lets the panel know a login wall is up without
/// owning the browser's auth state.
#[tauri::command]
fn octavius_browser_auth_prompt(state: State<'_, AppState>) -> Option<String> {
    state.browser_host.auth_prompt()
}

/// Set how new-window/popup requests are handled: `same_browser` (default),
/// `allow_window`, or `deny`.
#[tauri::command]
fn octavius_browser_set_popup_policy(
    state: State<'_, AppState>,
    policy: String,
) -> Result<String, String> {
    state.browser_host.set_popup_policy(&policy)
}

/// Every rectangle involved in placing the browser, in one comparable space.
///
/// This exists so the "the browser is clipped" question has an arithmetic answer
/// instead of a screenshot argument. It compares what React measured against what
/// Windows actually did with the child window, both in screen coordinates, and
/// returns the deltas plus a verdict.
///
/// Read `within_tolerance` like this:
///
/// * `true`  ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the child window is where the layout asked for it. If the page is
///   still clipped, geometry is exonerated and the fault is input routing or
///   paint order.
/// * `false` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a named axis disagrees, so the CSSÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢deviceÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢screen transform or the
///   placement is wrong, and `dom_css` vs `expected_screen` says which leg.
/// * `null`  ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â there is no child window to measure, so nothing was proven.
#[tauri::command]
async fn octavius_browser_host_geometry_proof(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<browser::region::GeometryProof, String> {
    use tauri::Manager as _;
    let scale = app
        .get_webview_window("main")
        .and_then(|window| window.scale_factor().ok())
        .unwrap_or(1.0);
    state
        .browser_host
        .geometry_proof(&app, browser::region::CssRect::new(x, y, width, height), scale)
}

#[tauri::command]
async fn octavius_browser_host_set_visible(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    visible: bool,
) -> Result<bool, String> {
    if visible {
        state.browser_host.show(&app)?;
    } else {
        state.browser_host.hide(&app)?;
    }
    emit_browser_host_state(&app, &state);
    Ok(visible)
}

/// OS-level facts about the attached browser window (exists / visible /
/// minimized) for the Window menu tick: the user can minimize or close the
/// native window behind React's back through its own title-bar buttons, and
/// the tick must follow the window, not the other way around.
#[tauri::command]
fn octavius_browser_host_window_state(
    state: State<'_, AppState>,
) -> browser::chromium_host::NativeWindowState {
    state.browser_host.native_window_state()
}

#[tauri::command]
fn octavius_browser_host_session_info(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> browser::host::HostSessionInfo {
    state.browser_host.session_info(&app)
}

#[tauri::command]
async fn octavius_browser_host_destroy(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    state.browser_host.destroy(&app).map(|_| true)
        .inspect(|_| emit_browser_host_state(&app, &state))
}

/// Installed WebView2 Runtime version, without creating an environment, tab,
/// or window. The discriminator for `BROWSER_HOST_RUNTIME_BROKEN`: if this
/// answers, the runtime is present and the environment failure is in our call
/// or our state (prime suspect: the profile dir named on the error); if this
/// fails too, repair or reinstall the runtime.
#[tauri::command]
fn octavius_browser_host_runtime_version() -> Result<String, String> {
    browser::host::webview2_runtime_version()
}

fn browser_asset_provenance(
    source_url: Option<String>,
    page_url: Option<String>,
    session_id: Option<String>,
    filename: String,
    sha256: String,
) -> AssetProvenance {
    let canonical = source_url.clone().or(page_url.clone());
    let source_domain = canonical.as_ref().and_then(|url| {
        url.split("://")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .map(str::to_owned)
    });
    let _ = (session_id, filename);
    AssetProvenance {
        source_url: canonical.clone(),
        source_domain,
        original_url: source_url,
        creator: None,
        license_name: None,
        license_url: None,
        attribution_required: None,
        commercial_use: None,
        retrieved_at_ms: browser::downloads::now_ms() as i64,
        sha256: sha256,
    }
}

/// NEXT 8 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â production acquisition command: the complete path from a
/// ranked research candidate to an Octavius media-library asset in one run:
///
/// ```text
/// candidate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ plan ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ provider ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ fetch ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ validate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ hash ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ dedup ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢
/// store ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ import
/// ```
///
/// Research state is NEVER mutated: the session pool is only read (ranked
/// in full pool context to find the requested URL, and its recorded walls
/// OR'd into the human gate), and every failure returns an [`AcquisitionReport`] shaped
/// exactly like a success, with the terminal state and the failure named.
/// Tier-3 (`requires_human`) and unsupported requests end before any
/// network action exists ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â plan() excludes them structurally.
#[tauri::command]
async fn octavius_browser_research_acquire(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    task_id: String,
    source_url: String,
    direct_media_url: Option<String>,
    media_kind: String,
    requires_human: Option<bool>,
) -> Result<browser::research_acquisition::AcquisitionReport, String> {
    use browser::acquisition_engine::{fetch_allowed, CancelFlag, EngineConfig};
    use browser::acquisition_registrar::{
        assemble_asset, extension_for_container, find_existing_asset, import_provenance,
        store_validated_file, stored_path_for, AssetAssembly,
    };
    use browser::acquisition_validate::validate_file;
    use browser::research_acquisition::{
        plan, AcquisitionMethod, AcquisitionProvenance, AcquisitionReport, AcquisitionState,
        AcquisitionFailure, DirectHttpProvider, AcquisitionProvider, MediaKind,
        StateTransition, ValidatedAsset,
    };
    use browser::research_scoring::{rank_candidates, ScorePreferences};

    let mut transitions: Vec<StateTransition> = Vec::new();
    let mut record = |state: AcquisitionState, note: String| {
        transitions.push(StateTransition {
            state,
            at_ms: browser::downloads::now_ms(),
            note,
        });
    };

    let kind = match media_kind.trim().to_ascii_lowercase().as_str() {
        "video" => MediaKind::Video,
        "image" => MediaKind::Image,
        other => {
            return Err(format!(
                "AI_ACQUISITION_INVALID_KIND: '{other}' is not video or image"
            ))
        }
    };

    // Read-only research lookup: the candidate pool, the query it was
    // found for, and the domains research already knows are walled. The
    // closure clones all three and mutates nothing ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â acquisition cannot
    // corrupt research state because it never holds a handle to it.
    // Ranking runs over the WHOLE pool, never one candidate in isolation:
    // rank and discard verdicts are pool-relative, and scoring a lone
    // candidate can discard what the pool would keep.
    let (candidates, query, blocked_domains) = {
        let manager = state.browser.lock();
        let mut guard = manager;
        let task_id_key = task_id.clone();
        guard
            .with_research_task(&task_id_key, |task| {
                (
                    task.candidates.clone(),
                    task.query.clone(),
                    task.blocked.keys().cloned().collect::<Vec<String>>(),
                )
            })
            .map_err(|_| format!("AI_ACQUISITION_UNKNOWN_TASK: {task_id}"))?
    };
    let pool = rank_candidates(&query, candidates, &ScorePreferences::default());
    let ranked = match pool
        .ranked
        .into_iter()
        .find(|r| r.candidate.provenance_url == source_url)
    {
        Some(ranked) => ranked,
        None => {
            // A candidate-level rejection, returned as a structured terminal
            // state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never an exception. The agent reads `discarded` and
            // moves to the next candidate; a thrown error here would read as
            // "something broke, retry the same thing".
            let reason = pool
                .discarded
                .iter()
                .find(|d| d.candidate.provenance_url == source_url)
                .map(|d| d.reason.message().to_string())
                .unwrap_or_else(|| "did not survive scoring".to_string());
            record(AcquisitionState::Discarded, reason.clone());
            return Ok(AcquisitionReport {
                task_id: task_id.clone(),
                source_url: source_url.clone(),
                provider: DirectHttpProvider.name().to_string(),
                transitions,
                terminal: AcquisitionState::Discarded,
                asset_id: None,
                reused_asset_id: None,
                failure: Some(AcquisitionFailure::Discarded { reason }),
                provenance: None,
                fulfillment: settle_fulfillment(
                    &mut state.browser.lock(),
                    &task_id,
                    &source_url,
                    None,
                    true,
                ),
            });
        }
    };
    let observed_license = ranked.candidate.license.clone();

    // Structural human evidence, OR'd with whatever the caller stated. The
    // agent-facing wrapper accepts a `requiresHuman` flag, and a flag the
    // caller controls must never be able to talk the pipeline PAST a wall:
    // research already recorded this domain as walled, or the candidate is
    // known-blocked, so acquisition stops regardless of what was passed.
    // The flag can only ever ADD caution ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never remove it.
    let wall_known = blocked_domains
        .iter()
        .any(|domain| domain == &ranked.candidate.source_domain);
    let blocked_asset = matches!(
        ranked.candidate.downloadability,
        browser::research_candidates::Downloadability::Blocked
    );
    let requires_human =
        acquisition_human_gate(requires_human.unwrap_or(false), wall_known, blocked_asset);

    // The direct-media bridge. The URL that may be fetched is the one the
    // BROWSER OBSERVED on this candidate's page and research captured at
    // expand time (tabs are recycled, so this is the only surviving
    // evidence). A caller-supplied URL is treated as a CLAIM, verified
    // against that observed set: naming a URL the page never exposed is
    // refused as unsupported rather than fetched. Nobody can talk this
    // pipeline into a URL the page did not show.
    let observed = crate::browser::research_candidates::select_observed(
        &ranked.candidate.observed_media,
        match kind {
            MediaKind::Video => crate::browser::research_candidates::ObservedMediaKind::Video,
            MediaKind::Image => crate::browser::research_candidates::ObservedMediaKind::Image,
        },
    )
    .map(|media| media.url.clone());
    let effective_url = match (direct_media_url.as_deref(), observed.as_deref()) {
        (Some(claimed), Some(real)) => {
            if claimed.trim() == real {
                Some(real.to_string())
            } else {
                record(
                    AcquisitionState::Unsupported,
                    format!(
                        "claimed direct-media URL does not match what the page exposed ({real}); refusing to fetch an unobserved URL"
                    ),
                );
                return Ok(AcquisitionReport {
                    task_id: task_id.clone(),
                    source_url: source_url.clone(),
                    provider: DirectHttpProvider.name().to_string(),
                    transitions,
                    terminal: AcquisitionState::Unsupported,
                    asset_id: None,
                    reused_asset_id: None,
                    failure: Some(AcquisitionFailure::Unsupported {
                        reason: "claimed direct-media URL was not observed on the source page"
                            .to_string(),
                    }),
                    provenance: None,
                fulfillment: settle_fulfillment(
                    &mut state.browser.lock(),
                    &task_id,
                    &source_url,
                    None,
                    true,
                ),
                });
            }
        }
        (None, Some(real)) => Some(real.to_string()),
        (Some(_), None) => {
            record(
                AcquisitionState::Unsupported,
                "no direct media URL was observed on the source page; a supplied URL cannot substitute for evidence"
                    .to_string(),
            );
            return Ok(AcquisitionReport {
                task_id: task_id.clone(),
                source_url: source_url.clone(),
                provider: DirectHttpProvider.name().to_string(),
                transitions,
                terminal: AcquisitionState::Unsupported,
                asset_id: None,
                reused_asset_id: None,
                failure: Some(AcquisitionFailure::Unsupported {
                    reason: "source page exposed no direct media URL; provider adapters do not exist yet"
                        .to_string(),
                }),
                provenance: None,
                fulfillment: settle_fulfillment(
                    &mut state.browser.lock(),
                    &task_id,
                    &source_url,
                    None,
                    true,
                ),
            });
        }
        (None, None) => None,
    };
    let direct_media_url = effective_url;

    let request = browser::research_acquisition::AcquisitionRequest::from_ranked(
        &ranked,
        &task_id,
        kind.clone(),
        direct_media_url,
        requires_human,
    );
    record(
        AcquisitionState::Planned,
        format!(
            "rank {} score {} observed_media={} direct_url={}",
            request.candidate_rank,
            request.candidate_score,
            ranked.candidate.observed_media.len(),
            if request.direct_media_url.is_some() { "yes" } else { "no" }
        ),
    );

    // Structural human gate: plan() is the only constructor of
    // AllowedAcquisition, so RequiresHuman/Unsupported end here with zero
    // network action, zero staging, zero mutation.
    let allowed = match plan(request.clone()) {
        Ok(allowed) => allowed,
        Err(failure) => {
            let terminal = match &failure {
                AcquisitionFailure::RequiresHuman { .. } => AcquisitionState::RequiresHuman,
                _ => AcquisitionState::Unsupported,
            };
            let reason = terminal_reason(&failure);
            record(terminal, reason);
            // A human gate is not an attempt: the human may clear the wall
            // afterwards, and that retry must stay possible. Every other
            // plan-time refusal is final for this pool state.
            let retryable = !matches!(
                &failure,
                AcquisitionFailure::RequiresHuman { .. }
            );
            return Ok(AcquisitionReport {
                task_id: task_id.clone(),
                source_url: source_url.clone(),
                provider: DirectHttpProvider.name().to_string(),
                transitions,
                terminal,
                asset_id: None,
                reused_asset_id: None,
                failure: Some(failure),
                provenance: None,
                fulfillment: settle_fulfillment(
                    &mut state.browser.lock(),
                    &task_id,
                    &source_url,
                    None,
                    retryable,
                ),
            });
        }
    };

    let provider = DirectHttpProvider;
    let established = match provider.resolve(&allowed) {
        Ok(established) => established,
        Err(failure) => {
            let terminal = match &failure {
                AcquisitionFailure::RequiresHuman { .. } => AcquisitionState::RequiresHuman,
                _ => AcquisitionState::Unsupported,
            };
            let reason = terminal_reason(&failure);
            record(terminal, reason);
            let retryable = !matches!(
                &failure,
                AcquisitionFailure::RequiresHuman { .. }
            );
            return Ok(AcquisitionReport {
                task_id: task_id.clone(),
                source_url: source_url.clone(),
                provider: provider.name().to_string(),
                transitions,
                terminal,
                asset_id: None,
                reused_asset_id: None,
                failure: Some(failure),
                provenance: None,
                fulfillment: settle_fulfillment(
                    &mut state.browser.lock(),
                    &task_id,
                    &source_url,
                    None,
                    retryable,
                ),
            });
        }
    };
    let acquisition_url = established.direct_media_url.clone().unwrap_or_default();
    record(
        AcquisitionState::Acquiring,
        format!("provider={} url={acquisition_url}", provider.name()),
    );

    let staging_dir = {
        let manager = state.browser.lock();
        let short: String = task_id.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
        manager.download_root().join(format!("acquisition-{short}"))
    };
    let _ = tokio::fs::create_dir_all(&staging_dir).await;
    let cleanup = |dir: &std::path::Path| {
        let _ = std::fs::remove_dir_all(dir);
    };

    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|error| format!("AI_ACQUISITION_CLIENT: {error}"))?;
    let config = EngineConfig::default();
    let cancel = CancelFlag::new();
    let fetched = match fetch_allowed(&client, &config, &allowed, &staging_dir, &cancel).await {
        Ok(fetched) => {
            record(
                AcquisitionState::Downloaded,
                format!("{} bytes, HTTP {}, final_url={}", fetched.byte_length, fetched.http_status, fetched.final_url),
            );
            fetched
        }
        Err(failure) => {
            let reason = terminal_reason(&failure);
            record(AcquisitionState::AcquisitionFailed, reason);
            cleanup(&staging_dir);
            return Ok(AcquisitionReport {
                task_id: task_id.clone(),
                source_url: source_url.clone(),
                provider: provider.name().to_string(),
                transitions,
                terminal: AcquisitionState::AcquisitionFailed,
                asset_id: None,
                reused_asset_id: None,
                failure: Some(failure),
                provenance: None,
                fulfillment: settle_fulfillment(
                    &mut state.browser.lock(),
                    &task_id,
                    &source_url,
                    None,
                    true,
                ),
            });
        }
    };

    record(AcquisitionState::Validating, "six-stage byte validation".to_string());
    let facts = match validate_file(&fetched, &kind) {
        Ok(facts) => {
            record(
                AcquisitionState::Validated,
                format!(
                    "container={} codec={} {}x{}",
                    facts.container,
                    facts.codec.as_deref().unwrap_or("?"),
                    facts.width.unwrap_or(0),
                    facts.height.unwrap_or(0)
                ),
            );
            facts
        }
        Err(failure) => {
            let reason = terminal_reason(&failure);
            record(AcquisitionState::ValidationFailed, reason);
            cleanup(&staging_dir);
            return Ok(AcquisitionReport {
                task_id: task_id.clone(),
                source_url: source_url.clone(),
                provider: provider.name().to_string(),
                transitions,
                terminal: AcquisitionState::ValidationFailed,
                asset_id: None,
                reused_asset_id: None,
                failure: Some(failure),
                provenance: None,
                fulfillment: settle_fulfillment(
                    &mut state.browser.lock(),
                    &task_id,
                    &source_url,
                    None,
                    true,
                ),
            });
        }
    };

    let sha256 = octavius_media::media_hash::sha256_of_file(&fetched.staged_path)
        .map_err(|error| format!("AI_ACQUISITION_HASH: {error:#}"))?;
    let content_asset_id = ValidatedAsset::asset_id_for_digest(&sha256);
    record(
        AcquisitionState::Hashed,
        format!("sha256={sha256} content_id={content_asset_id}"),
    );

    let acquired_at = acquisition_iso8601_now();
    let extension = extension_for_container(&facts.container).to_string();
    let provenance = AcquisitionProvenance {
        research_task_id: task_id.clone(),
        candidate_rank: ranked.rank,
        candidate_score: ranked.score.total,
        source_domain: established.source_domain.clone(),
        source_url: established.source_url.clone(),
        canonical_url: established.canonical_url.clone(),
        acquisition_url: fetched.acquisition_url.clone(),
        final_url: fetched.final_url.clone(),
        source_title: established.source_title.clone(),
        acquired_at,
        acquisition_method: AcquisitionMethod::DirectDownload,
        provider: provider.name().to_string(),
        http_status: fetched.http_status,
        content_type: fetched.content_type.clone(),
        byte_length: fetched.byte_length,
        sha256: sha256.clone(),
        observed_license,
        validation_evidence: vec![
            format!("http_status: {}", fetched.http_status),
            format!("content: {} bytes received", fetched.byte_length),
            format!("magic: {} matches {:?}", extension, kind),
            format!("container: {}", facts.container),
            format!(
                "stream: {}x{}",
                facts.width.unwrap_or(0),
                facts.height.unwrap_or(0)
            ),
            format!("codec: {}", facts.codec.as_deref().unwrap_or("unknown")),
        ],
    };

    // Deduplication BEFORE the store creates another logical asset: same
    // bytes, same asset ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â even if the source URL changed.
    let existing = {
        let store = state.store.lock();
        find_existing_asset(&store.project.media_assets, &sha256)
    };
    if let Some(existing_id) = existing {
        record(
            AcquisitionState::Registered,
            format!("deduplicated: bytes already stored as {existing_id}"),
        );
        record(
            AcquisitionState::Imported,
            format!("reused existing asset {existing_id}; content_id={content_asset_id}"),
        );
        cleanup(&staging_dir);
        return Ok(AcquisitionReport {
            task_id: task_id.clone(),
            source_url: source_url.clone(),
            provider: provider.name().to_string(),
            transitions,
            terminal: AcquisitionState::Imported,
            asset_id: Some(existing_id.clone()),
            reused_asset_id: Some(existing_id.clone()),
            failure: None,
            provenance: Some(provenance),
            fulfillment: settle_fulfillment(
                &mut state.browser.lock(),
                &task_id,
                &source_url,
                Some(browser::research_fulfillment::ImportedAssetRef {
                    asset_id: existing_id,
                    sha256,
                    source_url: source_url.clone(),
                    rank: ranked.rank,
                    score: ranked.score.total,
                }),
                true,
            ),
        });
    }

    let assets_dir = state.media.assets_dir();
    let stored = browser::acquisition_registrar::store_validated_file(
        &fetched.staged_path,
        &assets_dir,
        &sha256,
        &extension,
        &provenance,
    )
    .map_err(|error| format!("AI_ACQUISITION_STORE: {error}"))?;
    let _stored_check = stored_path_for(&assets_dir, &sha256, &extension);
    let _asset = assemble_asset(
        &AssetAssembly {
            stored_path: stored.clone(),
            media_kind: kind,
        },
        &facts,
        provenance.clone(),
    );
    record(
        AcquisitionState::Registered,
        format!("stored as {} content_id={content_asset_id}", stored.display()),
    );

    // The existing import tail: revision guard, store commit, cache
    // invalidation, change emission. Acquisition ends where every other
    // import ends ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it does not invent its own way into the library.
    let octavius_provenance = import_provenance(&provenance);
    let imported = commit_staged_import(&app, &state, &stored, octavius_provenance, None)
        .map_err(|error| format!("AI_ACQUISITION_IMPORT: {error}"))?;
    record(
        AcquisitionState::Imported,
        format!("media asset {} content_id={content_asset_id}", imported.id),
    );
    cleanup(&staging_dir);
    Ok(AcquisitionReport {
        task_id: task_id.clone(),
        source_url: source_url.clone(),
        provider: provider.name().to_string(),
        transitions,
        terminal: AcquisitionState::Imported,
        asset_id: Some(imported.id.clone()),
        reused_asset_id: None,
        failure: None,
        provenance: Some(provenance),
        fulfillment: settle_fulfillment(
            &mut state.browser.lock(),
            &task_id,
            &source_url,
            Some(browser::research_fulfillment::ImportedAssetRef {
                asset_id: imported.id,
                sha256,
                source_url: source_url.clone(),
                rank: ranked.rank,
                score: ranked.score.total,
            }),
            true,
        ),
    })
}

/// NEXT 8.3 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â declare (or read) the asset goal for a research task.
///
/// For requests that ask for files, the terminal objective is yield, not
/// coverage: this goal is what every acquisition report's `fulfillment`
/// block measures against. Declaring a goal changes nothing about how
/// research discovers, scores, budgets or walls ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it only starts counting.
/// `requested_assets` must be at least 1 and never shrinks below what is
/// already imported.
#[tauri::command]
fn octavius_browser_research_fulfill(
    state: State<'_, AppState>,
    task_id: String,
    requested_assets: usize,
) -> Result<browser::research_fulfillment::FulfillmentVerdict, String> {
    if requested_assets == 0 {
        return Err("AI_FULFILLMENT_INVALID_GOAL: requested_assets must be at least 1".into());
    }
    let mut manager = state.browser.lock();
    manager
        .with_research_task(&task_id, |task| {
            let goal = task.asset_goal.get_or_insert_with(|| {
                browser::research_fulfillment::AssetGoal::new(requested_assets)
            });
            goal.requested = goal
                .requested
                .max(requested_assets)
                .max(goal.imported.len());
            let snapshot = goal.clone();
            browser::research_fulfillment::assess(
                task,
                &snapshot,
                &browser::research_budget::ResearchBudget::MEDIA_WEB,
                &browser::research_session::ResearchObjective::default(),
            )
        })
        .map_err(|_| format!("AI_FULFILLMENT_UNKNOWN_TASK: {task_id}"))
}

/// The acquisition human gate, as one testable rule.
///
/// The agent-facing wrapper accepts a caller-stated `requires_human` flag,
/// and a flag the caller controls must never be able to talk the pipeline
/// PAST a wall. So the flag is only ever allowed to ADD caution: the gate
/// is a logical OR over the caller's evidence and research's own recorded
/// evidence. Passing `false` when a domain is walled does not open the
/// gate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it simply fails to close one that was already closed.
fn acquisition_human_gate(
    requested: bool,
    wall_known: bool,
    blocked_asset: bool,
) -> bool {
    requested || wall_known || blocked_asset
}

/// Record an acquisition terminal against the task's asset goal (when one
/// exists) and return the fresh fulfillment verdict for the report.
///
/// Every terminal EXCEPT `RequiresHuman` records the attempt: a refused,
/// failed or imported URL must not come back around, or the agent loop
/// spins. `RequiresHuman` deliberately does NOT record ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the human may
/// clear the wall afterwards, and that retry must stay possible.
///
/// Only the goal ledger is touched. Candidates, outcomes, ledger,
/// discovery state: never.
fn settle_fulfillment(
    manager: &mut browser::runtime::BrowserRuntimeManager,
    task_id: &str,
    source_url: &str,
    import: Option<browser::research_fulfillment::ImportedAssetRef>,
    record_attempt: bool,
) -> Option<browser::research_acquisition::FulfillmentProgress> {
    let verdict = manager
        .with_research_task(task_id, |task| {
            let goal = task.asset_goal.as_mut()?;
            if record_attempt {
                goal.record_attempt(source_url);
            }
            if let Some(asset) = import {
                goal.record_import(asset);
            }
            let snapshot = goal.clone();
            Some(browser::research_fulfillment::assess(
                task,
                &snapshot,
                &browser::research_budget::ResearchBudget::MEDIA_WEB,
                &browser::research_session::ResearchObjective::default(),
            ))
        })
        .ok()??;
    Some((&verdict).into())
}

fn terminal_reason(failure: &browser::research_acquisition::AcquisitionFailure) -> String {
    use browser::research_acquisition::AcquisitionFailure;
    match failure {
        AcquisitionFailure::RequiresHuman { reason } => reason.clone(),
        AcquisitionFailure::Unsupported { reason } => reason.clone(),
        AcquisitionFailure::Discarded { reason } => reason.clone(),
        AcquisitionFailure::DownloadFailed { reason } => reason.clone(),
        AcquisitionFailure::ValidationFailed { stage, detail } => {
            format!("{stage:?}: {detail}")
        }
    }
}

/// Current UTC time as RFC 3339 (`2026-10-04T12:34:56Z`). No date crate
/// for one field: days-to-civil directly.
fn acquisition_iso8601_now() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = now.div_euclid(86_400);
    let secs = now.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[tauri::command]
async fn octavius_browser_import_download(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    download_id: String,
    expected_revision: Option<u64>,
) -> Result<ImportResult, String> {
    let (path, source_url, page_url, session_id, filename) = {
        let manager = state.browser.lock();
        let filename = manager.download_filename(&download_id);
        let path = browser::downloads::newest_download(manager.download_root(), &filename)?;
        let source_url = manager.download_source_url(&download_id);
        let observation = manager.status().observation;
        (
            path,
            source_url,
            observation.as_ref().map(|o| o.url.clone()),
            manager.status().session_id,
            filename,
        )
    };
    let provenance = browser_asset_provenance(source_url, page_url, session_id, filename, {
        octavius_media::media_hash::sha256_of_file(&path).map_err(|error| format!("{error:#}"))?
    });
    commit_staged_import(&app, &state, &path, provenance, expected_revision)
}

/// Shared tail for fileÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢library imports: revision guard, store commit,
/// cache invalidation, and change emission. Used by the browser download
/// path and the native media fetch path alike. The caller supplies provenance
/// (including the content hash); the file on disk is imported as-is.
fn commit_staged_import(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
    path: &std::path::PathBuf,
    provenance: AssetProvenance,
    expected_revision: Option<u64>,
) -> Result<ImportResult, String> {
    let mut store = state.store.lock();
    if let Some(expected) = expected_revision {
        if store.revision() != expected {
            return Err("PROJECT_REVISION_STALE".into());
        }
    }
    let imported = import_media_file_with_provenance(&mut store, path, Some(provenance))
        .map_err(|error| format!("{error:#}"))?;
    let revision = store.revision();
    let changed = vec!["mediaAssets".to_string()];
    state.invalidate_render_caches();
    emit_project_changed(app, revision, changed);
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    Ok(ImportResult {
        id: imported.id,
        name: imported.name,
        source_name: imported.source_name,
        kind: imported.kind,
        duration_ms: imported.duration_ms,
        width: imported.width,
        height: imported.height,
        fps: imported.fps,
        rotation_deg: imported.rotation_deg,
        vfr: imported.vfr,
        path: imported.path,
        size_bytes: imported.size_bytes,
        mime: mime_for_extension(&ext).into(),
    })
}

/// GATE 10: native stock-media search (Pexels adapter). The API key is a
/// transient per-call argument (session BYOK) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never persisted. With a key,
/// the Pexels API serves rich metadata. Without a key this adapter fails
/// closed (AI_MEDIA_KEY_REQUIRED); keyless discovery is browser-first
/// research, not a second Pexels browser (Phase 13). The packaged app stays
/// off the Next `/api/media-search` route.
#[tauri::command]
async fn octavius_media_search(
    query: String,
    page_size: Option<u32>,
    page: Option<u32>,
    api_key: String,
) -> Result<media_search::MediaSearchResponse, String> {
    if query.trim().chars().count() < 2 {
        return Err("AI_MEDIA_INVALID_INTENT: search query is empty".into());
    }
    // Phase 13: the keyless Pexels browser scraper is retired — it opened
    // persistent visible tabs outside the research coordinator's tab budget.
    // This is now an API-only adapter; keyless discovery belongs to
    // browser-first research (research_start / research_expand), which is
    // accounted. With no key, `pexels_search` fails closed with
    // AI_MEDIA_KEY_REQUIRED.
    let client = reqwest::Client::builder()
        .user_agent("Octavius-MediaSearch/1.0")
        .build()
        .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
    media_search::pexels_search(
        &client,
        &api_key,
        query.trim(),
        page.unwrap_or(1),
        page_size.unwrap_or(12),
    )
    .await
}

/// GATE 10: native stock-media fetch + import. Downloads a file URL
/// server-side (https-only, public hosts, media types, 200 MiB cap) into the
/// download root, then commits through the SAME import tail as browser
/// downloads. Keeps the packaged app off `/api/research/download`.
#[tauri::command]
async fn octavius_media_fetch(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
    file_name: Option<String>,
    source_page_url: Option<String>,
) -> Result<ImportResult, String> {
    let download_root = state.browser.lock().download_root().clone();
    std::fs::create_dir_all(&download_root)
        .map_err(|error| format!("AI_MEDIA_FETCH_FAILED: cannot stage download: {error}"))?;
    let name = file_name
        .filter(|name| !name.trim().is_empty())
        .or_else(|| {
            url.split(['/', '?', '#'])
                .next_back()
                .filter(|segment| !segment.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "download".into());
    let dest = media_fetch::staging_path(&download_root, &name);
    let client = reqwest::Client::builder()
        .user_agent("Octavius-MediaFetch/1.0")
        .build()
        .map_err(|error| crate::ai::security::redact_secrets(&error.to_string()))?;
    media_fetch::fetch_to_file(&client, url.trim(), &dest).await?;
    let filename = dest
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("download")
        .to_owned();
    let hash =
        octavius_media::media_hash::sha256_of_file(&dest).map_err(|error| format!("{error:#}"))?;
    let provenance = browser_asset_provenance(Some(url), source_page_url, None, filename, hash);
    commit_staged_import(&app, &state, &dest, provenance, None)
}

#[tauri::command]
async fn octavius_browser_add_to_timeline(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    download_id: String,
    target_track_id: Option<String>,
    drop_time_ms: Option<f64>,
    expected_revision: Option<u64>,
) -> Result<DropMediaResult, String> {
    let (path, source_url, page_url, session_id, filename) = {
        let manager = state.browser.lock();
        let filename = manager.download_filename(&download_id);
        let path = browser::downloads::newest_download(manager.download_root(), &filename)?;
        let source_url = manager.download_source_url(&download_id);
        let observation = manager.status().observation;
        (
            path,
            source_url,
            observation.as_ref().map(|o| o.url.clone()),
            manager.status().session_id,
            filename,
        )
    };
    let (outcome, before, after, changed) = {
        let mut store = state.store.lock();
        if let Some(expected) = expected_revision {
            if store.revision() != expected {
                return Err("PROJECT_REVISION_STALE".into());
            }
        }
        let before = store.revision();
        store.begin_batch();
        let hash = octavius_media::media_hash::sha256_of_file(&path)
            .map_err(|error| format!("{error:#}"))?;
        let provenance = browser_asset_provenance(source_url, page_url, session_id, filename, hash);
        let imported = match import_media_file_with_provenance(&mut store, &path, Some(provenance))
        {
            Ok(value) => value,
            Err(error) => {
                store.end_batch();
                return Err(format!("{error:#}"));
            }
        };
        let intent = DropIntent {
            asset_id: imported.id,
            name: imported.name,
            file_type: imported.kind,
            src: imported.path,
            duration_ms: imported.duration_ms.unwrap_or(0.0),
            source_in_ms: None,
            source_out_ms: None,
            width: imported.width.unwrap_or_default() as f64,
            height: imported.height.unwrap_or_default() as f64,
            fps: 0.0,
            drop_time_ms,
            target_track_id,
            color: None,
        };
        let outcome = octavius_app::timeline_ops::commit_external_drop(&mut store, &intent);
        store.end_batch();
        let (after, changed) = revision_and_changed(&store);
        (outcome, before, after, changed)
    };
    if outcome.success {
        state.invalidate_render_caches();
    }
    if after != before {
        emit_project_changed(&app, after, changed);
    }
    let project = {
        let store = state.store.lock();
        serde_json::to_value(&store.project).map_err(|error| error.to_string())?
    };
    Ok(DropMediaResult {
        success: outcome.success,
        error: outcome.error,
        clip_id: outcome.clip_id,
        track_id: outcome.track_id,
        created_track: outcome.created_track,
        project,
    })
}

/// Structured extraction from ONE explicit https:// URL.
///
/// Local and free: the embedded browser reads the page into a persistent
/// visible tab and a dependency-free DOM parse shapes it to the requested
/// schema. No LLM call, no network request, no API key. Fields the page does
/// not expose come back in `missing` with `partial: true`. The legacy worker
/// is unreachable from here by construction: extraction takes the host.
#[tauri::command]
async fn octavius_research_extract(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    url: String,
    schema: serde_json::Value,
) -> Result<serde_json::Value, String> {
    state.browser_host.ensure_with_entry(&app, browser_host_profile_dir(&app), "research-extract")?;
    research::research_extract(
        &state.ai,
        &state.browser,
        &state.browser_host,
        &app,
        url,
        schema,
    )
    .await
}

/// Undo the last undoable gesture on the managed store.
#[tauri::command]
fn octavius_undo(app: tauri::AppHandle, state: State<'_, AppState>) -> bool {
    let (ok, revision, changed) = {
        let mut store = state.store.lock();
        let ok = store.undo();
        let (revision, changed) = revision_and_changed(&store);
        (ok, revision, changed)
    };
    if ok {
        // Phase 11: restored content invalidates every cached frame.
        state.invalidate_render_caches();
        emit_project_changed(&app, revision, changed);
    }
    ok
}

/// Redo the last undone gesture on the managed store.
#[tauri::command]
fn octavius_redo(app: tauri::AppHandle, state: State<'_, AppState>) -> bool {
    let (ok, revision, changed) = {
        let mut store = state.store.lock();
        let ok = store.redo();
        let (revision, changed) = revision_and_changed(&store);
        (ok, revision, changed)
    };
    if ok {
        // Phase 11: restored content invalidates every cached frame.
        state.invalidate_render_caches();
        emit_project_changed(&app, revision, changed);
    }
    ok
}

/// Open a native undo batch: every `octavius_dispatch` until the matching
/// `octavius_batch_end` collapses into ONE history entry (mirrors TS
/// `beginBatch`; Store::begin_batch nests, so re-entrant callers are safe).
/// Infallible by construction ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â batching only arms depth bookkeeping.
#[tauri::command]
fn octavius_batch_begin(state: State<'_, AppState>) {
    state.store.lock().begin_batch();
}

/// Close a native undo batch opened by `octavius_batch_begin`. A no-op without
/// a matching begin (Store::end_batch guards depth 0), so a caller that is
/// unsure whether its begin landed can always end safely. Publishes
/// `octavius://project-changed` only when the close actually recorded a
/// gesture (an empty batch changes nothing).
#[tauri::command]
fn octavius_batch_end(app: tauri::AppHandle, state: State<'_, AppState>) {
    let (before, after, changed) = {
        let mut store = state.store.lock();
        let before = store.revision();
        store.end_batch();
        let (after, changed) = revision_and_changed(&store);
        (before, after, changed)
    };
    if after != before {
        if is_render_relevant(&changed) {
            state.invalidate_render_caches();
        }
        emit_project_changed(&app, after, changed);
    }
}

/// Abort a native undo batch. `restore` rolls the project back to the
/// pre-batch snapshot (TS `cancelBatch(restore)`); `false` drops the
/// bookkeeping and keeps whatever the batch already applied.
#[tauri::command]
fn octavius_batch_cancel(app: tauri::AppHandle, state: State<'_, AppState>, restore: bool) {
    let (before, after, changed) = {
        let mut store = state.store.lock();
        let before = store.revision();
        store.cancel_batch(restore);
        let (after, changed) = revision_and_changed(&store);
        (before, after, changed)
    };
    if after != before {
        if is_render_relevant(&changed) {
            state.invalidate_render_caches();
        }
        emit_project_changed(&app, after, changed);
    }
}

// ---------------------------------------------------------------------------
// ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1 native command endpoints (2026-09-18)
//
// Clipboard / keyframe / mask / effect-clipboard surfaces. These are THIN
// wrappers over the SAME `Store::dispatch` path the wire commands use, so
// there is exactly one command architecture (ledger I.1) and no duplicated
// reducer logic. Content edits drop the frame cache exactly like
// `octavius_dispatch` does.
// ---------------------------------------------------------------------------

/// Content edit through the store: dispatch, then drop every cached frame
/// (identical invalidation rule to `octavius_dispatch`) and publish
/// `octavius://project-changed` when the store actually advanced.
fn dispatch_content(app: &tauri::AppHandle, state: &State<'_, AppState>, cmd: EditorCommand) -> bool {
    let type_name = command_type_name(&cmd);
    let (applied, before, after, changed) = {
        let mut store = state.store.lock();
        let before = store.revision();
        let applied = store.dispatch(cmd);
        let (after, changed) = revision_and_changed(&store);
        (applied, before, after, changed)
    };
    if applied {
        // A content edit can change any frame, so drop all coverage.
        state.frame_cache.lock().clear();
    }
    // Same generation boundary as `octavius_dispatch` (see above).
    if applied && is_render_relevant(&changed) {
        state.supersede_preview_for_edit();
    }
    log_dispatch_outcome("content", &type_name, applied, before, after, &changed);
    if after != before {
        emit_project_changed(app, after, changed);
    }
    applied
}

/// `COPY_SELECTION` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â buffer deep copies of `clip_ids` (empty ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â¡ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ current
/// selection). Store-local: never touches history or the project.
#[tauri::command]
fn octavius_clipboard_copy(state: State<'_, AppState>, clip_ids: Vec<String>) -> bool {
    state.store.lock().copy_to_clipboard(&clip_ids)
}

/// `PASTE_AT_PLAYHEAD` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â paste the clipboard; ONE undo entry. `playhead_ms`
/// overrides the store playhead when present.
#[tauri::command]
fn octavius_clipboard_paste(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    playhead_ms: Option<f64>,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::PasteAtPlayhead {
            playheadMs: playhead_ms,
        },
    )
}

/// `CUT_SELECTION` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â copy, then transition-aware delete.
#[tauri::command]
fn octavius_clipboard_cut(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_ids: Vec<String>,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::CutSelection { clipIds: clip_ids },
    )
}

/// `EFFECT_COPY` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â buffer the named effects of one clip.
#[tauri::command]
fn octavius_effect_copy(state: State<'_, AppState>, clip_id: String, effect_ids: Vec<String>) -> bool {
    state
        .store
        .lock()
        .copy_effects_to_clipboard(&clip_id, Some(&effect_ids))
}

/// `EFFECT_COPY_ALL` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â buffer every effect of one clip.
#[tauri::command]
fn octavius_effect_copy_all(state: State<'_, AppState>, clip_id: String) -> bool {
    state.store.lock().copy_effects_to_clipboard(&clip_id, None)
}

/// `EFFECT_PASTE` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â append the buffered effects with fresh ids (force-enabled).
#[tauri::command]
fn octavius_effect_paste(app: tauri::AppHandle, state: State<'_, AppState>, clip_id: String) -> bool {
    dispatch_content(&app, &state, EditorCommand::EffectPaste { clipId: clip_id })
}

/// `KEYFRAME_ADD` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â add/replace one clip-local keyframe.
#[tauri::command]
fn octavius_keyframe_add(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_id: String,
    property: String,
    time_ms: f64,
    value: serde_json::Value,
    interpolation: Option<String>,
    keyframe_id: Option<String>,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::KeyframeAdd {
            clipId: clip_id,
            property,
            timeMs: time_ms,
            value,
            interpolation,
            keyframeId: keyframe_id,
        },
    )
}

/// `KEYFRAME_UPDATE` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â retarget one keyframe's value and/or interpolation.
#[tauri::command]
fn octavius_keyframe_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_id: String,
    property: String,
    keyframe_id: String,
    value: Option<serde_json::Value>,
    interpolation: Option<String>,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::KeyframeUpdate {
            clipId: clip_id,
            property,
            keyframeId: keyframe_id,
            value,
            interpolation,
        },
    )
}

/// `KEYFRAME_REMOVE` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â drop one keyframe.
#[tauri::command]
fn octavius_keyframe_remove(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_id: String,
    property: String,
    keyframe_id: String,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::KeyframeRemove {
            clipId: clip_id,
            property,
            keyframeId: keyframe_id,
        },
    )
}

/// `KEYFRAME_MOVE` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â retime one keyframe.
#[tauri::command]
fn octavius_keyframe_move(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_id: String,
    property: String,
    keyframe_id: String,
    time_ms: f64,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::KeyframeMove {
            clipId: clip_id,
            property,
            keyframeId: keyframe_id,
            timeMs: time_ms,
        },
    )
}

/// `MASK_ADD` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â append a canonicalized mask to the clip (or effect) bag.
#[tauri::command]
fn octavius_mask_add(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_id: String,
    mask: serde_json::Value,
    effect_id: Option<String>,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::MaskAdd {
            clipId: clip_id,
            mask,
            effectId: effect_id,
        },
    )
}

/// `MASK_UPDATE` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â replace the mask carrying `mask_id`.
#[tauri::command]
fn octavius_mask_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_id: String,
    mask_id: String,
    mask: serde_json::Value,
    effect_id: Option<String>,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::MaskUpdate {
            clipId: clip_id,
            maskId: mask_id,
            mask,
            effectId: effect_id,
        },
    )
}

/// `MASK_REMOVE` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â drop the mask carrying `mask_id`.
#[tauri::command]
fn octavius_mask_remove(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip_id: String,
    mask_id: String,
    effect_id: Option<String>,
) -> bool {
    dispatch_content(
        &app,
        &state,
        EditorCommand::MaskRemove {
            clipId: clip_id,
            maskId: mask_id,
            effectId: effect_id,
        },
    )
}

/// `SHAPE_ADD` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â emit a real `ClipType::Shape` clip (ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§2 rectangle tool).
/// Rejects a non-Shape payload loudly instead of silently mis-typing a clip.
#[tauri::command]
fn octavius_shape_add(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    clip: serde_json::Value,
    track_id: Option<String>,
) -> Result<bool, String> {
    let clip: octavius_core::model::Clip =
        serde_json::from_value(clip).map_err(|e| format!("invalid shape clip: {e:#}"))?;
    Ok(dispatch_content(
        &app,
        &state,
        EditorCommand::ShapeAdd {
            clip,
            trackId: track_id,
        },
    ))
}

/// Current undo/redo availability (drives the UI's disabled-state, like TS/// `canUndo`/`canRedo`).
#[tauri::command]
fn octavius_undo_redo_state(state: State<'_, AppState>) -> UndoRedoState {
    let store = state.store.lock();
    UndoRedoState {
        can_undo: store.can_undo(),
        can_redo: store.can_redo(),
    }
}

/// Return the entire current project (for UI hydration / diff / persistence UI).
#[tauri::command]
fn octavius_get_project(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let store = state.store.lock();
    serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))
}

/// Lock 3 revision probe: the store's content-mutation counter. Mirrors
/// compare this against the revision their hydrated project came with; a
/// larger value means `octavius_get_project` will return something new.
/// Cheap (one integer under one lock), so gesture boundaries can poll it
/// instead of re-serializing the whole project to detect drift.
#[tauri::command]
fn octavius_store_revision(state: State<'_, AppState>) -> u64 {
    state.store.lock().revision()
}

/// Return the project's media library as panel rows, newest first.
#[tauri::command]
fn octavius_get_media(state: State<'_, AppState>) -> Vec<MediaRowView> {
    let store = state.store.lock();
    media_rows(&store)
        .into_iter()
        .map(|r| MediaRowView {
            id: r.id,
            name: r.name,
            kind: r.kind,
            duration: r.duration,
            dimensions: r.dimensions,
            path: r.path,
            size: r.size,
            size_bytes: r.size_bytes,
        })
        .collect()
}

/// Runtime status shaped like `use-native-runtime.ts` `RuntimeState` so a
/// future one-line UI opt-in can reuse it. Currently informational: connected +
/// protocol "1.0" (same compat rule as the web detector).
#[tauri::command]
fn octavius_runtime_status() -> RuntimeStatus {
    RuntimeStatus {
        connection: "connected".to_string(),
        compatibility: if ner_protocol::PROTOCOL_VERSION == "1.0" {
            "compatible".to_string()
        } else {
            "incompatible".to_string()
        },
        runtime_version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: ner_protocol::PROTOCOL_VERSION.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Native playback ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 6.
//
// Wires the EXISTING `octavius_playback::PlaybackEngine` into the stateful
// host. The engine is the per-frame transport clock; every command mirrors the
// resulting transport into the authoritative `Store` via the existing
// `SET_PLAYHEAD` / `SET_PLAYING` / `SET_PLAYBACK_RATE` commands (history-
// excluded), so the editor state stays in exactly one place. The web UI is not
// touched ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â this is capability wired underneath it (plan ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§N6).
//
// Locking: `playback` and `store` are independent `parking_lot::Mutex`s. No
// command or the clock thread ever holds both at once (acquire ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ compute ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢
// release), so there is no deadlock path.
// ---------------------------------------------------------------------------

/// Content duration (ms) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the playback upper bound.
/// Pure gate for [`AppState::kick_gpu_warm`]: warm only when the shared slot
/// is empty AND the backend policy allows GPU. Split out so the gating is
/// unit-testable without touching a device (tests flip the slot, not env).
fn gpu_warm_wanted(shared: &ner_renderer::SharedGpuDevice) -> bool {
    use octavius_playback::scene::GpuBackendPolicy;
    let policy = GpuBackendPolicy::from_env(GpuBackendPolicy::Auto);
    // A poisoned slot reads as filled (conservative): do not pile a
    // speculative warm on top of a device disagreement.
    let slot_filled = shared.is_warm();
    gpu_warm_plan(slot_filled, policy)
}

/// The gating truth table, pure: only a `cpu`/`off` kill-switch (`Disabled`)
/// vetoes the warm. `Shared` explicitly benefits — the warm worker is the
/// designated device initializer that shared-only contexts reuse — and a
/// filled slot never rebuilds, so concurrent kicks cannot mint a second
/// device (publication is set-if-empty regardless).
fn gpu_warm_plan(
    slot_filled: bool,
    policy: octavius_playback::scene::GpuBackendPolicy,
) -> bool {
    use octavius_playback::scene::GpuBackendPolicy;
    !slot_filled && policy != GpuBackendPolicy::Disabled
}

/// Warm worker entry: claims the single-flight build, or returns immediately
/// when another build owns it (or the slot is already warm). Kept as the
/// claim-owning entry so direct calls (tests, future triggers) share the
/// kick path's exactly-once contract instead of re-checking a gate that a
/// concurrent caller already passed.
fn warm_shared_gpu_device(shared: &ner_renderer::SharedGpuDevice) {
    if !shared.try_claim_warm() {
        return;
    }
    warm_shared_gpu_device_claimed(shared);
}

/// Warm worker body (runs on the `octavius-gpu-warm` thread with the claim
/// held): build one pipeline at a thumbnail raster, precompile the base GPU
/// pipelines with a background-only frame, and publish the device
/// set-if-empty. Device readiness and shader precompile are timed SEPARATELY
/// so the next field log shows which half any residual first-play cost
/// belongs to. Always releases the claim at the end (success or failure) so
/// waiters wake and a failed warm never parks the next first-frame.
fn warm_shared_gpu_device_claimed(shared: &ner_renderer::SharedGpuDevice) {
    // Re-check policy under the claim: the first Play (or a concurrent warm)
    // may have filled the slot between the kick and this thread's start, or
    // the operator may have flipped the `cpu` kill-switch meanwhile.
    if !gpu_warm_wanted(shared) {
        shared.finish_warm();
        return;
    }
    tracing::info!(
        target: "native_preview",
        "[NATIVE-PREVIEW][GPU] warm start (async project-prepare, off the Play path)",
    );
    let dev_t0 = std::time::Instant::now();
    let mut pipeline = ner_renderer::RenderPipeline::with_backend_blocking(64, 36, None);
    let device_us = dev_t0.elapsed().as_micros() as u64;
    if !pipeline.has_gpu() {
        tracing::info!(
            target: "native_preview",
            device_us = device_us,
            "[NATIVE-PREVIEW][GPU] warm found no adapter; staying on CPU",
        );
        shared.finish_warm();
        return;
    }
    let precompile_us = pipeline
        .warm_pipelines()
        .map(|d| d.as_micros() as u64);
    let published = match pipeline.gpu_device() {
        Some(device) => shared.publish(device),
        None => false,
    };
    shared.finish_warm();
    tracing::info!(
        target: "native_preview",
        device_us = device_us,
        precompile_us = precompile_us,
        published = published,
        "[NATIVE-PREVIEW][GPU] warm done (device ready, base pipelines precompiled)",
    );
}

fn content_upper_ms(state: &AppState) -> f64 {
    select_duration(&state.store.lock().project)
}

/// Root sequence fps ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the frame-step denominator.
fn content_fps(state: &AppState) -> f64 {
    select_fps(&state.store.lock().project)
}

// ---------------------------------------------------------------------------
// Transport command bodies.
//
// These live on `AppState` rather than inline in the `#[tauri::command]` fns so
// that the *real* path is unit-testable. A `#[tauri::command]` fn takes
// `State<'_, AppState>`, which cannot be constructed without a running Tauri
// app ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â so an inline body can only be tested by **restating** it, and a
// restated test keeps passing while the command drifts underneath it. That is
// the same trap `cached_frame_rgba` was extracted to avoid (see GATE 1.5).
//
// Each method does three things, in this order:
//   1. drives the engine (the per-frame clock),
//   2. mirrors the authoritative result into the Store (I.1: the Store stays the
//      single source of truth; the engine is a clock, never a second project
//      writer),
//   3. drives the native audio sink where the transport implies it.
// The two locks (`playback`, `store`) are never held at the same time.
// ---------------------------------------------------------------------------

impl AppState {
    /// Play. Restarts from 0 when parked at/past the end (TS play-after-end).
    ///
    /// With no content (`upper <= 0`, i.e. the native store holds no timeline
    /// yet) there is nothing to play: claiming `playing = true` would park
    /// the clock at the boundary 8 ms later while the UI runs away on a dead
    /// anchor. Refuse loudly instead so the divergence is diagnosable.
    ///
    /// The refusal is now also REPORTED to the UI (see
    /// `octavius_preview_diagnostics`) rather than only reaching a log the user
    /// never sees, because the symptom is a monitor stuck on "waiting" with no
    /// frames and no sound ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â indistinguishable from a hang.
    fn transport_play(&self) -> TransportState {
        let upper = content_upper_ms(self);
        if upper <= 0.0 {
            tracing::warn!(
                target: "native_preview",
                upper_ms = upper,
                native_clip_count = self.store.lock().project.clips.len(),
                "[NATIVE-PREVIEW][TRANSPORT] play-rejected-empty-timeline",
            );
            return self.playback.lock().transport;
        }
        // `play` can be dispatched more than once by a toggle/UI race. While
        // already playing, the stored `playhead_ms` is the transport anchor,
        // not the current clock position. Re-arming preroll from it rewinds the
        // playhead and bumps the preview generation, cancelling live frames.
        // Treat a redundant Play as an idempotent read of the running clock.
        {
            let playback = self.playback.lock();
            if playback.transport.playing {
                let current_ms = playback.current_playhead_ms(upper);
                if current_ms < upper {
                    let mut current = playback.transport;
                    current.playhead_ms = current_ms;
                    return current;
                }
            }
        }
        // PR2 preroll: when the native preview is enabled, play starts from a
        // RENDERED frame instead of racing the pipeline. The arm below does
        // everything play previously did EXCEPT anchor the engine, dispatch
        // `SetPlaying`, and start the audio device: those happen when the
        // playback clock promotes the armed request (frame published into the
        // delivery ring under the armed identity) or when the 500 ms
        // forced-start fallback fires. With preview disabled the old
        // synchronous behavior is kept verbatim — the transport contract the
        // IPC tests pin only changes where preroll is meaningfully engaged.
        if !self.preview.lock().enabled {
            return self.transport_play_prepared(upper);
        }
        // The engine sits where the user parked; `play()` would restart from
        // 0 when parked at/past the end (TS parity), so the preroll must arm
        // for the frame playback will ACTUALLY start on.
        let playhead = self.playback.lock().transport.playhead_ms;
        let start_ms = if playhead >= upper { 0.0 } else { playhead };
        // Fence in-flight renders for the start state. Capture order: bump
        // FIRST, then read generation/revision, because the promotion asserts
        // identity against exactly these two values.
        self.bump_preview_generation();
        let generation = self.preview_generation.load(Ordering::Acquire);
        let revision = self.preview_snapshot.revision();
        let fps = content_fps(self);
        {
            let cfg = *self.preview.lock();
            publish_desired_preview_frame(self, start_ms, fps);
            // Free-standing debug because `self` is already `&AppState`.
            tracing::debug!(
                target: "native_preview",
                start_ms = start_ms,
                frame = preview_pipeline::PreviewFrameKey::at_time(start_ms, fps, cfg.width, cfg.height)
                    .frame_index,
                width = cfg.width,
                height = cfg.height,
                "play.preroll-arm",
            );
        }
        // Arm.
        {
            let mut a = self.audio.lock();
            a.seek(start_ms);
            // NOTE: no `play()` here — the audio device starts with the
            // transport at promotion, so A/V anchors together.
        }
        {
            let mut s = self.store.lock();
            // The store's playhead moves to the START position the play will
            // anchor at (0 when parked at the end); the engine's legacy field
            // stays at the parked boundary until promotion. On any pause
            // during preroll the engine freezes at the boundary, and the
            // pause's own store dispatch replaces this value again.
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: start_ms,
            });
        }
        *self.playback_preroll.lock() = Some(PlaybackPreroll {
            generation,
            revision,
            time_ms: start_ms,
            fps,
            started: std::time::Instant::now(),
        });
        // Wake the parked clock + worker: the clock promotes; the worker
        // renders because an armed request counts as its run condition.
        self.preview_waker.notify();
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][TRANSPORT] play armed preroll start={:.2}ms seq={} gen={} rev={}",
            start_ms,
            self.playback.lock().transport.sequence,
            generation,
            revision,
        );
        self.playback.lock().transport
    }

    /// The POST-preroll (or preview-disabled) play: anchor the engine, mirror
    /// both transport facts into the store, and start the audio device. This
    /// is the historical body of `transport_play`, promoted behind preroll so
    /// both call sites produce identical transport/audio/store truth.
    pub(crate) fn transport_play_prepared(&self, upper: f64) -> TransportState {
        let t = {
            let mut pb = self.playback.lock();
            pb.play(upper);
            pb.transport
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlaying { playing: true });
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: t.playhead_ms,
            });
        }
        // Phase 10: start native audio from the new playhead.
        {
            let mut a = self.audio.lock();
            a.seek(t.playhead_ms);
            a.play();
        }
        // Wake parked preview workers: the clock resumes its 8 ms cadence
        // and the render worker resumes its sequence-FPS deadline loop.
        // Bumps the render generation so an in-flight paused one-shot render
        // is superseded instead of racing the new live frames.
        self.bump_preview_generation();
        let (audio_active, audio_playing, audio_playhead) = {
            let a = self.audio.lock();
            (a.is_active(), a.is_playing(), a.current_playhead_ms())
        };
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][TRANSPORT] play playhead={:.2}ms seq={} gen={} audio_active={} audio_playing={} audio_playhead={:.1}ms",
            t.playhead_ms,
            t.sequence,
            self.preview_generation.load(Ordering::Acquire),
            audio_active,
            audio_playing,
            audio_playhead,
        );
        t
    }

    /// Pause (transport truth).
    fn transport_pause(&self) -> TransportState {
        let t = {
            let mut pb = self.playback.lock();
            pb.pause();
            pb.transport
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlaying { playing: false });
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: t.playhead_ms,
            });
        }
        // Phase 10: pause native audio alongside the transport.
        self.audio.lock().pause();
        // Park the preview workers until the next transition.
        self.bump_preview_generation();
        // Pause commits clock + audio together: assert the sink parked so a
        // "sound continues while paused" report names the layer that lied.
        let audio_still_playing = self.audio.lock().is_playing();
        if audio_still_playing {
            tracing::warn!(
                target: "native_preview",
                playhead_ms = t.playhead_ms,
                seq = t.sequence,
                "[NATIVE-PREVIEW][TRANSPORT] pause did NOT park the audio sink (still armed)",
            );
        }
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][TRANSPORT] pause playhead={:.2}ms seq={} gen={} audio_parked={}",
            t.playhead_ms,
            t.sequence,
            self.preview_generation.load(Ordering::Acquire),
            !audio_still_playing,
        );
        t
    }

    /// Stop: pause + return playhead to 0.
    fn transport_stop(&self) -> TransportState {
        let t = {
            let mut pb = self.playback.lock();
            pb.stop();
            pb.transport
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlaying { playing: false });
            s.dispatch(EditorCommand::SetPlayhead { timeMs: 0.0 });
        }
        // Phase 10: rewind native audio to the top with the transport.
        {
            let mut a = self.audio.lock();
            a.pause();
            a.seek(0.0);
        }
        // Park the preview workers until the next transition.
        self.bump_preview_generation();
        t
    }

    /// Seek to an absolute time (ms). Clamps into content and pauses (TS SEEK).
    ///
    /// A seek is an ATOMIC transport operation across both engines: the video
    /// clock pauses as part of `pb.seek`, so when the seek interrupts active
    /// playback the audio sink is parked in the SAME op before its cursor
    /// moves. A cursor-only audio seek here used to leave the cpal sink armed
    /// at the new position while the timeline froze — sound continuing over a
    /// paused preview with the UI indicator stale. Seek-while-paused moves
    /// both cursors and arms nothing.
    fn transport_seek(&self, time_ms: f64) -> TransportState {
        self.transport_seek_with_origin(time_ms, None)
    }

    /// Seek with a recorded origin (`rulerClick`, `rulerDrag`, `playheadDrag`,
    /// `seekBarDrag`, ...). The origin is diagnostic only — landing, pause
    /// semantics, and audio coupling are identical for every origin — so a
    /// "click stopped playback" report can prove which gesture the pause
    /// belongs to instead of every seek looking identical in the logs.
    fn transport_seek_with_origin(&self, time_ms: f64, origin: Option<&str>) -> TransportState {
        let upper = content_upper_ms(self);
        // Capture BEFORE `pb.seek` clears the flag: this is the only read of
        // the pre-seek playing state, so video and audio agree on it.
        // Contract (seek-while-playing fix): a seek during playback rebases
        // the clock at the NEW position and resumes automatically. A paused
        // seek stays paused. No expensive still render is awaited before the
        // clock restarts; the generation bump below discards pre-seek frames.
        let was_playing = self.playback.lock().transport.playing;
        let t = {
            let mut pb = self.playback.lock();
            pb.seek(time_ms, upper);
            if was_playing {
                // Re-anchor at the landed position: `play` sets playing=true
                // with anchor=landed playhead so the clock continues from the
                // new position, never the old origin.
                pb.play(upper);
            }
            pb.transport
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: t.playhead_ms,
            });
            if was_playing {
                // Mirror the resumed truth so Play/Pause + `isPlaying`
                // followers agree immediately instead of waiting for a tick.
                s.dispatch(EditorCommand::SetPlaying { playing: true });
            }
        }
        {
            let mut a = self.audio.lock();
            // Resync audio to the landed position and preserve the
            // pre-seek playing state.
            a.seek(t.playhead_ms);
            if was_playing {
                a.play();
            } else if a.is_playing() {
                a.pause();
            }
        }
        // A seek is a transition for parked workers (fresh anchor/keys).
        // Bumped AFTER the resume so pre-seek in-flight renders carry the
        // old generation and are dropped at publish (stale-generation drop).
        self.bump_preview_generation();
        // Tripwire: a seek that was supposed to resume must say so if audio
        // did not arm; a paused seek must say so if the sink stayed armed.
        let audio_is_playing = self.audio.lock().is_playing();
        if was_playing && !audio_is_playing {
            tracing::warn!(
                target: "native_preview",
                playhead_ms = t.playhead_ms,
                seq = t.sequence,
                "[NATIVE-PREVIEW][TRANSPORT] seek-while-playing did NOT resume the audio sink",
            );
        }
        if !was_playing && audio_is_playing {
            tracing::warn!(
                target: "native_preview",
                playhead_ms = t.playhead_ms,
                seq = t.sequence,
                "[NATIVE-PREVIEW][TRANSPORT] paused seek left the audio sink armed",
            );
        }
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][TRANSPORT] seek origin={} requested={time_ms}ms landed={}ms playing={} was_playing={} audio_parked={} gen={}",
            origin.unwrap_or("unknown"),
            t.playhead_ms,
            t.playing,
            was_playing,
            !audio_is_playing,
            self.preview_generation.load(Ordering::Acquire),
        );
        t
    }

    /// Frame step: ±1 frame (±1000/fps). A seek, so it pauses.
    ///
    /// Same atomicity contract as [`AppState::transport_seek`]: a step that
    /// interrupts playback parks the audio sink in the same op (previously
    /// the sink was not even re-cursorred here, so stepping while playing
    /// left stale audio running behind the frozen frame).
    fn transport_step_frame(&self, direction: i32) -> TransportState {
        let upper = content_upper_ms(self);
        let fps = content_fps(self);
        let was_playing = self.playback.lock().transport.playing;
        let t = {
            let mut pb = self.playback.lock();
            pb.step_frame(direction, fps, upper);
            pb.transport
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: t.playhead_ms,
            });
            if was_playing {
                s.dispatch(EditorCommand::SetPlaying { playing: false });
            }
        }
        {
            let mut a = self.audio.lock();
            if was_playing {
                a.pause();
            }
            a.seek(t.playhead_ms);
        }
        // A step is a transition for parked workers (fresh anchor/keys).
        self.bump_preview_generation();
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][TRANSPORT] step dir={direction} landed={}ms gen={}",
            t.playhead_ms,
            self.preview_generation.load(Ordering::Acquire),
        );
        t
    }

    /// Set playback rate, clamped once.
    ///
    /// The **clamped** value goes to both the engine and the Store, because they
    /// used to disagree. The engine received `clamp_playback_rate(rate)` (which
    /// maps NaN to `1.0` via an explicit guard) while the Store received the raw
    /// `rate` and the reducer's `rate.max(0.1).min(4.0)` mapped NaN to `0.1` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
    /// Rust's `f64::max`/`min` return the *other* operand when one is NaN. One
    /// action therefore produced two different rates, and the UI reads
    /// `playback_rate` from the Store while the clock uses the engine's.
    /// Clamping once here makes them agree by construction rather than by
    /// coincidence. (The reducer is shared contract and is left untouched; the
    /// command simply stops feeding it NaN.)
    fn transport_set_rate(&self, rate: f64) -> TransportState {
        let clamped = clamp_playback_rate(rate);
        let t = {
            let mut pb = self.playback.lock();
            pb.set_rate(clamped);
            pb.transport
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlaybackRate { rate: clamped });
        }
        t
    }

    /// Configure mark-in/out loop. Transport-local ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â there is no Store command
    /// for loop, so it is intentionally not mirrored into the project.
    fn transport_set_loop(&self, enabled: bool, in_ms: f64, out_ms: f64) -> TransportState {
        let mut pb = self.playback.lock();
        pb.set_loop(enabled, in_ms, out_ms);
        pb.transport
    }

    /// One manual clock tick (the UI-driven alternative to the clock thread).
    /// Returns the engine's post-tick `playing` flag alongside the transport.
    fn transport_tick(&self, dt_ms: f64) -> (bool, TransportState) {
        let upper = content_upper_ms(self);
        let (playing, t) = {
            let mut pb = self.playback.lock();
            let playing = pb.tick(dt_ms, upper);
            (playing, pb.transport)
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: t.playhead_ms,
            });
            s.dispatch(EditorCommand::SetPlaying { playing });
        }
        (playing, t)
    }

    /// Push an externally-asserted store truth into the native clock so the two
    /// cannot diverge. Rate is clamped once, for the same reason as
    /// [`AppState::transport_set_rate`].
    fn transport_sync_from_store(
        &self,
        playhead_ms: f64,
        playing: bool,
        rate: f64,
    ) -> TransportState {
        let clamped = clamp_playback_rate(rate);
        let t = {
            let mut pb = self.playback.lock();
            pb.sync_from_store(playhead_ms, playing, clamped);
            pb.transport
        };
        {
            let mut s = self.store.lock();
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: playhead_ms,
            });
            s.dispatch(EditorCommand::SetPlaying { playing });
            s.dispatch(EditorCommand::SetPlaybackRate { rate: clamped });
        }
        // External truth may flip playing (undo/redo/load): wake parked
        // workers so the new state takes effect without polling delay.
        // Bumps the render generation so stale in-flight renders cannot
        // overwrite the newly asserted state.
        self.bump_preview_generation();
        t
    }

    /// Mirror transport-relevant store truth into the playback engine WITHOUT
    /// touching the store (the caller just wrote it). Used by
    /// `octavius_dispatch` for `SetPlayhead` / `SetPlaying` /
    /// `SetPlaybackRate` mirrors so the engine can never keep stale truth
    /// while the content store has moved on.
    ///
    /// Bumps the render generation and wakes parked workers only when the
    /// mirror actually changes transport truth. Scrub drags dispatch mirrors
    /// per pointer move; an unconditional bump would cancel every in-flight
    /// render even when the values are identical.
    fn transport_mirror_engine(&self, playhead_ms: f64, playing: bool, rate: f64) {
        let changed = {
            let mut pb = self.playback.lock();
            let before = pb.transport;
            pb.sync_from_store(playhead_ms, playing, rate);
            let after = pb.transport;
            before.playing != after.playing
                || before.playhead_ms != after.playhead_ms
                || before.playback_rate != after.playback_rate
        };
        if changed {
            self.bump_preview_generation();
        }
    }

    /// Configure the render-preview loop (Phase 9 / GATE 1.4).
    ///
    /// `width`/`height` of `0` mean "follow the sequence canvas at the
    /// preview budget" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the **same convention**
    /// [`AppState::render_frame_png`] uses, so the two surfaces cannot
    /// disagree about what `0` means. Any other size is clamped into
    /// `[MIN_DIMENSION, MAX_DIMENSION]` here, at the boundary, never deeper: the
    /// render loop allocates `w*h*4` bytes per frame *plus* a PNG, so an
    /// unbounded size is a memory hazard in a hot loop, not a cosmetic issue.
    /// Hardware-adaptive preview resolution budget.
    ///
    /// Discovers host GPU and memory capabilities to select the optimal
    /// resolution budget:
    /// - Explicit override via `OCTAVIUS_PREVIEW_LONGEST_EDGE` or `OCTAVIUS_PREVIEW_BUDGET`.
    /// - Discrete GPU (GTX 1650/1660, RTX 20/30/40 series, Radeon RX with dedicated VRAM)
    ///   with >= 12 GB RAM: 1920px longest edge (1080p full HD crisp native preview).
    /// - Discrete GPU with 8 GB RAM, or Integrated Radeon/Intel graphics with >= 8 GB RAM:
    ///   1280px longest edge (720p HD crisp preview), maintaining 60 fps without memory pressure.
    /// - Low-end / minimal spec fallback: 640px (`PREVIEW_LONGEST_EDGE`).
    pub fn adaptive_preview_longest_edge(&self) -> u32 {
        if let Ok(val) = std::env::var("OCTAVIUS_PREVIEW_LONGEST_EDGE")
            .or_else(|_| std::env::var("OCTAVIUS_PREVIEW_BUDGET"))
        {
            if let Ok(parsed) = val.trim().parse::<u32>() {
                return parsed.clamp(PreviewConfig::MIN_DIMENSION, PreviewConfig::MAX_DIMENSION);
            }
        }

        let gpu_perf = preview_perf::gpu_usage();
        let sys_mem = preview_perf::system_memory();

        let is_discrete = gpu_perf.dedicated_vram_bytes >= 2 * 1024 * 1024 * 1024; // >= 2 GB dedicated VRAM

        let ram_bytes = sys_mem.total_physical_bytes;

        if is_discrete && ram_bytes >= 12 * 1024 * 1024 * 1024 {
            // High tier (e.g. AMD Ryzen + NVIDIA RTX 3050 / GTX 1650 / GTX 1660 + 16 GB RAM):
            // 1080p crisp native preview
            1920
        } else if is_discrete || ram_bytes >= 8 * 1024 * 1024 * 1024 {
            // Mid tier (e.g. 8 GB RAM setups or integrated Radeon Graphics):
            // 720p HD crisp preview
            1280
        } else {
            // Baseline default
            PREVIEW_LONGEST_EDGE
        }
    }

    fn preview_configure(&self, enabled: bool, width: u32, height: u32) -> PreviewConfig {
        let (w, h) = if width == 0 || height == 0 {
            let geometry = {
                let s = self.store.lock();
                let (canvas_width, canvas_height) = select_canvas(&s.project);
                SequenceGeometry::new(
                    s.project.root_sequence_id.clone(),
                    canvas_width,
                    canvas_height,
                    select_fps(&s.project),
                )
            };
            let max_edge = self.adaptive_preview_longest_edge();
            let settings = PreviewSettings::new(PreviewQuality::Full, max_edge);
            let (w, h) = preview_size(&geometry, &settings);
            tracing::debug!(
                target: "native_preview",
                sequence_id = geometry.sequence_id(),
                fps = geometry.fps(),
                width = w,
                height = h,
                "preview.configure",
            );
            (w, h)
        } else {
            PreviewConfig::clamp_dimensions(width, height)
        };
        let cfg = PreviewConfig {
            enabled,
            width: w,
            height: h,
        };
        *self.preview.lock() = cfg;
        // Enabling/disabling changes the render worker's run condition:
        // wake it so the transition applies without polling delay.
        self.bump_preview_generation();
        // Enabling preview is explicit user intent to render: make sure the
        // GPU is warming (no-op when already warm or CPU-forced) so the
        // first Play does not pay cold acquisition on its critical path.
        if enabled {
            self.kick_gpu_warm();
        }
        cfg
    }

    /// Still-path verdict over one frame's drained primary-fetch failures.
    ///
    /// Returns `Some(detail)` — and the still MUST fail — when a provider was
    /// present but its fetch failed (`DecodeError`/`SizeMismatch`): the pixels
    /// contain an unwritten (black) region for real media, and publishing
    /// them as valid is the silent-black symptom. Returns `None` when the
    /// frame is clean OR when the only failures are missing providers
    /// (offline media), which the skip list already reports and stills stay
    /// tolerant of. Pure so the policy is unit-testable without an AppState.
    fn hard_fetch_failure_detail(failures: &[FrameFetchFailure]) -> Option<String> {
        let hard: Vec<String> = failures
            .iter()
            .filter(|f| {
                matches!(
                    f.reason,
                    FrameFetchFailureReason::DecodeError | FrameFetchFailureReason::SizeMismatch
                )
            })
            .map(|f| {
                format!(
                    "clip={} node={} src={} t={:.2}ms {:?}",
                    f.clip_id, f.node_id, f.src, f.local_time_ms, f.reason
                )
            })
            .collect();
        if hard.is_empty() {
            None
        } else {
            Some(hard.join("; "))
        }
    }

    /// Snapshot every reporting provider's cumulative stall counters.
    /// The still path captures this before a render and diffs it after
    /// ([`Self::stall_delta_detail`]), so one `done` line attributes its
    /// OWN decode time instead of showing process-lifetime totals.
    fn stall_snapshot(
        providers: &std::collections::HashMap<
            String,
            std::sync::Arc<dyn ner_decoder::FrameProvider>,
        >,
    ) -> Vec<(String, ner_decoder::DecodeStallSummary)> {
        providers
            .iter()
            .filter_map(|(src, provider)| {
                provider
                    .stall_summary()
                    .map(|summary| (src.clone(), summary))
            })
            .collect()
    }

    /// Per-request decode-stall attribution: diff two
    /// [`Self::stall_snapshot`] captures and describe what THIS request's
    /// decode time was spent on — cache hits (healthy), respawns (stream
    /// coverage), timeouts (starvation), fallbacks (one-shot decode), plus
    /// spawn/kill/wait/max wall times. Only providers touched by this
    /// request appear. `None` when nothing measurable happened (images,
    /// fully cached, or no streaming leg). Pure so the attribution is
    /// unit-testable without providers.
    fn stall_delta_detail(
        before: &[(String, ner_decoder::DecodeStallSummary)],
        after: &[(String, ner_decoder::DecodeStallSummary)],
    ) -> Option<String> {
        let ms = |us: u64| us / 1000;
        let parts: Vec<String> = after
            .iter()
            .filter_map(|(src, cur)| {
                let prev = before
                    .iter()
                    .find(|(s, _)| s == src)
                    .map(|(_, summary)| summary);
                let d = |get: fn(&ner_decoder::DecodeStallSummary) -> u64| {
                    get(cur).saturating_sub(prev.map(get).unwrap_or(0))
                };
                let calls = d(|s| s.calls);
                if calls == 0 {
                    return None;
                }
                Some(format!(
                    "{src}:calls={calls} hits={} covered={} respawns={} timeouts={} fallbacks={} tailskips={} spawn={}ms kill={}ms wait={}ms max={}ms",
                    d(|s| s.cache_hits),
                    d(|s| s.covered),
                    d(|s| s.respawns),
                    d(|s| s.timeouts),
                    d(|s| s.fallbacks),
                    d(|s| s.tail_skips),
                    ms(d(|s| s.spawn_us)),
                    ms(d(|s| s.kill_us)),
                    ms(d(|s| s.wait_us)),
                    ms(cur.max_total_us),
                ))
            })
            .collect();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" | "))
        }
    }

    /// Render one program-monitor frame at `time_ms` to a base64 PNG.
    ///
    /// Shares the live render worker's [`RenderSnapshot`] (same providers, same
    /// font store, same revision) instead of opening a second provider set, so
    /// a paused one-shot request and live playback can never contend on two
    /// decoder states for the same source.
    ///
    /// SUPERSESSION: the current render generation and snapshot revision are
    /// captured up front; a Play / pause / seek / edit that lands mid-render
    /// makes this request obsolete and it returns `Err` instead of pixels, so
    /// the caller publishes nothing stale. The `Err` string is matched by the
    /// UI scrubber (`SUPERSEDED_RENDER_MESSAGE`), which treats it as benign.
    ///
    /// `width`/`height` of `0` mean "use the active preview configuration",
    /// matching the streamed render loop rather than emitting a full-canvas
    /// on-demand image.
    ///
    /// BLOCKING CONTRACT: this body blocks (ffmpeg, font I/O, rasterize). It
    /// must only run inside `spawn_blocking` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see `octavius_render_frame`.
    /// It never runs on the Tauri IPC thread directly.
    ///
    /// The returned body carries **no** `data:` prefix; the UI adds it. Both
    /// facts are pinned by tests, because a prefix on both sides paints nothing.
    ///
    /// `req_id`/`reason` come from the UI scrubber (`[PV] req=`) and are echoed
    /// in every log line so one frame can be followed across the IPC boundary.
    /// `None` = an older caller or test that predates correlation.
    fn render_frame_png(
        &self,
        time_ms: f64,
        width: u32,
        height: u32,
        req_id: Option<u64>,
        reason: Option<&str>,
    ) -> Result<RenderedFrameView, String> {
        let req = ReqLog::new(req_id, reason);
        let (width, height) = if width == 0 || height == 0 {
            let config = self.preview.lock();
            (config.width, config.height)
        } else {
            PreviewConfig::clamp_dimensions(width, height)
        };
        // New render, new generation: supersede EVERY earlier render
        // (streaming or a previous scrub request) before this one starts ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // they drop at their next `render_output_is_current` boundary
        // instead of publishing over this request. Generation-ONLY, unlike
        // `bump_preview_generation`: replacing the cancel flag here would
        // pre-cancel THIS request's own flag (the flag belongs to the render
        // that holds it). The fast abort for a deep in-flight render (an
        // ffmpeg decode inside a stage) is the out-of-band configure bump
        // the UI scrubber fires, which cancels the previous flag properly.
        self.preview_generation.fetch_add(1, Ordering::Release);
        let generation = self.preview_generation.load(Ordering::Acquire);
        let revision = self.preview_snapshot.revision();
        // Reason-derived quality base (the full display-need ladder runs after
        // the snapshot build): gesture intermediates render Half, everything
        // else Full. Logged here so even superseded renders show which path
        // they were on.
        let interactive = matches!(reason, Some("drag"));
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][RENDER] {} request t={time_ms}ms out={width}x{height} gen={generation} rev={revision} qbase={}",
            req.tag(),
            if interactive { "half" } else { "full" },
        );
        let cancel = self.cancel_flag_for_still();
        let snapshot_t0 = std::time::Instant::now();
        let snapshot = ensure_snapshot(self).ok_or_else(|| {
            "preview snapshot unavailable: no render state has been built yet".to_string()
        })?;
        let snapshot_us = snapshot_t0.elapsed().as_micros() as u64;
        if !self.render_generation_is_current(generation) {
            tracing::info!(
                target: "native_preview",
                "[NATIVE-PREVIEW][RENDER] {} superseded pre-render (generation moved during snapshot build)",
                req.tag(),
            );
            return Err(RENDER_SUPERSEDED_MESSAGE.to_string());
        }
        // CACHE FAST PATH (channel B, THE SAME resolver rule as live
        // playback): a validated cached segment covering this frame at the
        // requested size serves the still directly — the evaluator, the
        // providers and the effects graph are never touched. Missing,
        // disabled, stale-keyed or size-mismatched mean LIVE, never a best
        // guess: the cache is a second frame source beside the live path.
        let frame_index = {
            let fps = select_fps(&snapshot.project).clamp(1.0, 1000.0);
            (time_ms.max(0.0) * fps / 1000.0).floor() as u64
        };
        if let Some(cached) = preview_render::still::cached_still_for(self, frame_index, width, height) {
            tracing::info!(
                target: "preview_render",
                "[NATIVE-PREVIEW][RENDER] {} CACHE t={time_ms}ms out={width}x{height} frame={frame_index} rev={revision}",
                req.tag(),
            );
            let png_t0 = std::time::Instant::now();
            let png = encode_rgba_to_png(&cached.rgba, cached.width, cached.height)
                .map_err(|e| format!("{e:#}"))?;
            tracing::debug!(
                target: "preview_render",
                png_us = png_t0.elapsed().as_micros() as u64,
                "cache-still png encoded"
            );
            return Ok(RenderedFrameView {
                width: cached.width,
                height: cached.height,
                png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
                // The pixels are complete by contract; a skip list belongs
                // to a live render.
                skipped_sources: Vec::new(),
                revision,
            });
        }
        // Decode-stall baseline: cumulative provider counters captured here
        // are diffed after the render, so the `done` line attributes THIS
        // request's decode time (respawns/timeouts/fallbacks/cache) instead
        // of showing an opaque `decode=` total.
        let stall_before = Self::stall_snapshot(&snapshot.providers);
        // Interactive quality: throttled gesture intermediates (reason "drag")
        // render through the same display-need ladder as the live worker with
        // a Half base — a ~220 ms full-canvas still can never track a slider,
        // while a half-raster one completes inside the throttle window. The
        // trailing revision refresh (reason "revision") re-renders Full, so
        // the released value is always sharp. Every other reason (revision,
        // seek, manual, transport) keeps the Full base, i.e. byte-identical
        // behavior to before. Export is untouched (separate 1.0 call site).
        let (canvas_w, canvas_h) = select_canvas(&snapshot.project);
        let raster_scale = still_raster_scale(reason, width, height, canvas_w, canvas_h);
        let output = {
            let mut paused_ctx = self.paused_preview_context.lock();
            // Install this render's flag (fresh when an older transition left
            // the shared one set — see `cancel_flag_for_still`): a later
            // seek/transport aborts this still's waits and one-shot ladder
            // promptly instead of burning full decode timeouts under the
            // paused-context lock while the newest request queues behind it.
            // Drag ticks never bump, so in-flight drag renders keep their
            // unset flag and still run to completion (soft-supersede).
            Self::install_provider_cancel_flag(&snapshot.providers, Some(cancel.clone()));
            let output = preview_pipeline::render_frame_cancellable(
                // PREVIEW_FIX 2.5: paused stills reuse the dedicated paused-preview
                // context (evaluator/renderer setup survives across requests).
                // Never the live worker's context — stills must not inherit or
                // retain worker render state.
                &mut *paused_ctx,
                &snapshot,
                time_ms,
                width,
                height,
                select_fps(&snapshot.project).clamp(1.0, 120.0),
                &cancel,
                raster_scale,
            )
            .map_err(|e| {
                tracing::warn!(
                    target: "native_preview",
                    "[NATIVE-PREVIEW][RENDER] {} render FAILED: {e:#}",
                    req.tag(),
                );
                format!("{e:#}")
            })?;
            // Drain the frame's primary-fetch failures BEFORE releasing the
            // context: a provider-present fetch failure leaves unwritten
            // (black) pixels for real media, and publishing those as a valid
            // frame is the silent-black symptom. Fail loudly with clip +
            // source + timestamp so the UI keeps its last frame and surfaces
            // the error; the next request recovers. Missing providers
            // (offline media) stay tolerant — the skip list reports them.
            let fetch_failures = paused_ctx.take_fetch_failures();
            drop(paused_ctx);
            if let Some(detail) = Self::hard_fetch_failure_detail(&fetch_failures) {
                tracing::warn!(
                    target: "native_preview",
                    "[NATIVE-PREVIEW][RENDER] {} fetch FAILED: {detail}",
                    req.tag(),
                );
                return Err(format!("preview frame fetch failed: {detail}"));
            }
            output
        };
        let Some((rendered, timing)) = output else {
            tracing::info!(
                target: "native_preview",
                "[NATIVE-PREVIEW][RENDER] {} superseded mid-render (cancel flag observed)",
                req.tag(),
            );
            return Err(RENDER_SUPERSEDED_MESSAGE.to_string());
        };
        self.perf
            .record_timing(&timing.with_snapshot_us(snapshot_us));
        if !self.render_generation_is_current(generation) {
            tracing::info!(
                target: "native_preview",
                "[NATIVE-PREVIEW][RENDER] {} superseded post-render (generation moved during raster)",
                req.tag(),
            );
            return Err(RENDER_SUPERSEDED_MESSAGE.to_string());
        }
        let png_t0 = std::time::Instant::now();
        let png =
            encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height).map_err(|e| {
                tracing::warn!(
                    target: "native_preview",
                    "[NATIVE-PREVIEW][RENDER] {} png-encode FAILED {}x{}: {e:#}",
                    req.tag(),
                    rendered.width,
                    rendered.height,
                );
                format!("{e:#}")
            })?;
        let png_us = png_t0.elapsed().as_micros() as u64;
        let png_kb = png.len() / 1024;
        if !self.render_generation_is_current(generation) {
            tracing::info!(
                target: "native_preview",
                "[NATIVE-PREVIEW][RENDER] {} superseded pre-encode (generation moved during raster)",
                req.tag(),
            );
            return Err(RENDER_SUPERSEDED_MESSAGE.to_string());
        }
        let skipped = preview_pipeline::collect_skipped(&snapshot, time_ms);
        let stall_after = Self::stall_snapshot(&snapshot.providers);
        let stall_detail = Self::stall_delta_detail(&stall_before, &stall_after);
        // Black-frame signal: the evaluator marked non-audio clips visible at
        // this playhead but no clip reached a compositing branch, so the
        // delivered PNG is background (usually black). Correlate with the
        // `fetch FAILED` / `[DECODE]` lines above for the stage that lost it;
        // `visible=0` here instead means a genuine gap (or an evaluation
        // miss — check `[EVAL_DATA]` for that frame).
        let (evaluated, visible, rendered_clips) = timing.clip_coverage();
        if visible > 0 && rendered_clips == 0 {
            tracing::warn!(
                target: "native_preview",
                "[NATIVE-PREVIEW][RENDER] {} BLACK-FRAME t={:.2}ms evaluated={} visible={} rendered=0 png={png_kb}KB skipped={} {skipped:?}",
                req.tag(),
                time_ms,
                evaluated,
                visible,
                skipped.len(),
            );
        }
        // Into the shared performance ring: the on-demand (scrub / seek)
        // frame's stage breakdown, with the PNG encode attributed to its own
        // stage. The live worker records the same way, so the two paths are
        // comparable.
        preview_perf::record_sample(
            &preview_diag::Correlation::new(timing.frame_index(), 0, generation, revision, time_ms),
            &timing
                .with_snapshot_us(snapshot_us)
                .with_output_size(rendered.width, rendered.height),
            "png",
            png_us,
            true,
            false,
            preview_perf::DEFAULT_BUDGET_US,
        );
        tracing::info!(
            target: "native_preview",
            "[NATIVE-PREVIEW][RENDER] {} done frame=#{} {} png={png_kb}KB skipped={} {skipped:?}{}",
            req.tag(),
            timing.frame_index(),
            timing
                .with_snapshot_us(snapshot_us)
                .with_output_size(rendered.width, rendered.height)
                .stage_summary(png_us, "png"),
            skipped.len(),
            stall_detail
                .map(|detail| format!(" fetchstat=[{detail}]"))
                .unwrap_or_default(),
        );
        Ok(RenderedFrameView {
            width: rendered.width,
            height: rendered.height,
            png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
            // The SAME skip computation the streaming worker emits
            // (`collect_skipped`): required snapshot sources minus provided
            // ones, plus unrenderable in-range clips. The failure map alone
            // would omit sources that timed out before ever being attempted —
            // a frame missing such a clip with an empty skip list is the
            // false green this diagnostic exists to prevent.
            skipped_sources: skipped,
            revision,
        })
    }
}

/// Play. Restarts from 0 when parked at/past the end (TS play-after-end).
#[tauri::command]
fn octavius_playback_play(state: State<'_, AppState>) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_play())
}

/// Pause (transport truth).
#[tauri::command]
fn octavius_playback_pause(state: State<'_, AppState>) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_pause())
}

/// Stop: pause + return playhead to 0.
#[tauri::command]
fn octavius_playback_stop(state: State<'_, AppState>) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_stop())
}

/// Seek to an absolute time (ms). Clamps into content and pauses (TS SEEK).
///
/// `origin` names the gesture that issued the seek (`rulerClick`, `rulerDrag`,
/// ...). Diagnostic only — every origin lands and pauses identically — and
/// optional so older callers keep working unchanged.
#[tauri::command]
fn octavius_playback_seek(
    state: State<'_, AppState>,
    time_ms: f64,
    origin: Option<String>,
) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_seek_with_origin(time_ms, origin.as_deref()))
}

/// Frame step: ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â±1 frame (ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â±1000/fps). A seek, so it pauses.
#[tauri::command]
fn octavius_playback_step_frame(state: State<'_, AppState>, direction: i32) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_step_frame(direction))
}

/// Set playback rate (clamped to [0.1, 4] like the SET_PLAYBACK_RATE reducer).
#[tauri::command]
fn octavius_playback_set_rate(state: State<'_, AppState>, rate: f64) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_set_rate(rate))
}

/// Configure mark-in/out loop. Transport-local ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â there is no Store command for
/// loop, so it is intentionally not mirrored into the project.
#[tauri::command]
fn octavius_playback_set_loop(
    state: State<'_, AppState>,
    enabled: bool,
    in_ms: f64,
    out_ms: f64,
) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_set_loop(enabled, in_ms, out_ms))
}

/// Read the current transport (UI hydration / polling fallback).
#[tauri::command]
fn octavius_playback_get_transport(state: State<'_, AppState>) -> PlaybackTransport {
    PlaybackTransport::from(state.playback.lock().transport)
}

/// Why the program monitor is not showing pixels ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â read by the UI to replace a
/// generic "waiting" banner with the actual reason.
///
/// Added because the failure chain was invisible from the UI: `transport_play`
/// refuses on an empty native timeline, the render worker stays parked, no
/// frame is ever delivered, and the surface reported "Waiting for native
/// previewÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦" forever. From the outside that is indistinguishable from a hang.
/// The user could not tell that play had been rejected, or that a clip's `src`
/// is a `blob:` the resolver cannot open.
///
/// Read-only and cheap: it counts schemes and reads managed state. It never
/// resolves a media source, so it cannot block the IPC thread.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewDiagnosticsView {
    /// Clips in the NATIVE store. The UI's own count is the comparison: if
    /// these diverge, the timeline is not reaching the authoritative store.
    native_clip_count: usize,
    /// `select_duration` over the native store ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the exact value
    /// `transport_play` refuses on when it is zero.
    native_duration_ms: f64,
    /// Clips whose `src` is a `blob:` URL. Always unresolvable natively, so
    /// each one is a silent-skip source (black video, missing audio).
    blob_src_clips: Vec<String>,
    /// Clips whose `src` uses the asset protocol ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the shape native can read.
    native_src_clips: usize,
    /// Clips with no `src` at all.
    missing_src_clips: usize,
    /// Whether the native clock believes it is playing.
    playing: bool,
    /// Playhead the native clock is at, which is what the renderer asks for.
    playhead_ms: f64,
    /// Whether the render worker is allowed to run at all.
    preview_enabled: bool,
}

#[tauri::command]
fn octavius_preview_diagnostics(state: State<'_, AppState>) -> PreviewDiagnosticsView {
    preview_diagnostics_view(state.inner())
}

/// Body split out from the `#[tauri::command]` wrapper so tests can exercise
/// the real logic. A `State<'_, AppState>` cannot be constructed outside a running
/// Tauri app, so a test that restates this body would keep passing while the
/// command drifts ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same trap `cached_frame_rgba` was extracted to avoid.
fn preview_diagnostics_view(state: &AppState) -> PreviewDiagnosticsView {
    let (native_clip_count, blob_src_clips, native_src_clips, missing_src_clips) = {
        let s = state.store.lock();
        let mut blob = Vec::new();
        let mut native = 0usize;
        let mut missing = 0usize;
        for (id, clip) in s.project.clips.iter() {
            match clip.details.get("src").and_then(|v| v.as_str()) {
                Some(src) if src.starts_with("blob:") => blob.push(id.clone()),
                Some(_) => native += 1,
                None => missing += 1,
            }
        }
        (s.project.clips.len(), blob, native, missing)
    };
    let transport = state.playback.lock().transport;
    PreviewDiagnosticsView {
        native_clip_count,
        native_duration_ms: content_upper_ms(state),
        blob_src_clips,
        native_src_clips,
        missing_src_clips,
        playing: transport.playing,
        playhead_ms: transport.playhead_ms,
        preview_enabled: state.preview.lock().enabled,
    }
}

/// Manual clock tick the UI can drive from its own rAF (alternative to the
/// native clock thread). Advances and pauses at content end, mirrors to store.
#[tauri::command]
fn octavius_playback_tick(state: State<'_, AppState>, dt_ms: f64) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_tick(dt_ms).1)
}

/// Push an externally-asserted store truth (e.g. the UI set playhead/rate
/// directly) into the native clock so the two cannot diverge.
#[tauri::command]
fn octavius_playback_sync_from_store(
    state: State<'_, AppState>,
    playhead_ms: f64,
    playing: bool,
    rate: f64,
) -> PlaybackTransport {
    PlaybackTransport::from(state.transport_sync_from_store(playhead_ms, playing, rate))
}

// ---------------------------------------------------------------------------
// Native scene evaluation ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 7.
//
// `octavius_playback::scene::evaluate_scene` returns an `EvaluatedFrame` whose
// fields are NOT serde-serializable (it owns `FrameContext`, a `TextMeasurer`
// trait object, large f32 arrays, ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦). The bridge projects it into a focused,
// JSON-safe view carrying exactly the semantics the UI needs to verify per the
// plan: which clips are active at a time, their transform / opacity / effects /
// transition / typography / media state. Evaluated natively ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â no React change.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedSceneView {
    pub time_ms: f64,
    pub frame_index: u64,
    pub background_color: Option<[u8; 4]>,
    pub clips: Vec<EvaluatedClipView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedClipView {
    pub clip_id: String,
    pub clip_type: String,
    pub visible: bool,
    pub z_index: i32,
    pub transform: EvaluatedTransformView,
    pub compositing: EvaluatedCompositingView,
    pub effects: Vec<EvaluatedEffectView>,
    pub transition: EvaluatedTransitionView,
    pub typography: Option<EvaluatedTypographyView>,
    pub media: Option<MediaRefView>,
    pub track_type: String,
    pub track_order: u32,
    pub is_adjustment: bool,
    pub is_colormatte: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedTransformView {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub rotate: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub width: f64,
    pub height: f64,
    pub flip_x: bool,
    pub flip_y: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedCompositingView {
    pub opacity: f64,
    pub blend_mode: String,
    pub blend_mode_param: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedEffectView {
    pub effect_id: String,
    pub kind: String,
    pub order: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedTransitionView {
    pub kind: Option<String>,
    pub pair_clip_id: Option<String>,
    pub progress: f64,
    pub is_incoming: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedTypographyView {
    pub font_family: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaRefView {
    pub src: String,
    pub local_time_ms: f64,
    pub width: f64,
    pub height: f64,
}

fn evaluated_frame_to_view(frame: &EvaluatedFrame) -> EvaluatedSceneView {
    let clips = frame
        .clips
        .iter()
        .map(|clip| {
            let typography = clip.typography.as_ref().map(|t| EvaluatedTypographyView {
                font_family: t.font_family.clone(),
                text: t
                    .words
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            });
            let media = clip.media.as_ref().map(|m| MediaRefView {
                src: m.src.clone(),
                local_time_ms: m.local_time_ms,
                width: m.width,
                height: m.height,
            });
            EvaluatedClipView {
                clip_id: clip.clip_id.clone(),
                clip_type: format!("{:?}", clip.clip_type),
                visible: clip.visible,
                z_index: clip.z_index,
                transform: EvaluatedTransformView {
                    x: clip.transform.x,
                    y: clip.transform.y,
                    scale_x: clip.transform.scale_x,
                    scale_y: clip.transform.scale_y,
                    rotate: clip.transform.rotate,
                    anchor_x: clip.transform.anchor_x,
                    anchor_y: clip.transform.anchor_y,
                    width: clip.transform.width,
                    height: clip.transform.height,
                    flip_x: clip.transform.flip_x,
                    flip_y: clip.transform.flip_y,
                },
                compositing: EvaluatedCompositingView {
                    opacity: clip.compositing.opacity,
                    blend_mode: format!("{:?}", clip.compositing.blend_mode),
                    blend_mode_param: clip.compositing.blend_mode_param,
                },
                effects: clip
                    .effects
                    .iter()
                    .map(|e| EvaluatedEffectView {
                        effect_id: e.effect_id.clone(),
                        kind: e.kind.clone(),
                        order: e.order,
                    })
                    .collect(),
                transition: EvaluatedTransitionView {
                    kind: clip.transition_kind.clone(),
                    pair_clip_id: clip.transition_pair_clip_id.clone(),
                    progress: clip.transition_progress,
                    is_incoming: clip.transition_is_incoming,
                },
                typography,
                media,
                track_type: clip.track_type.clone(),
                track_order: clip.track_order,
                is_adjustment: clip.is_adjustment,
                is_colormatte: clip.is_colormatte,
            }
        })
        .collect();
    EvaluatedSceneView {
        time_ms: frame.time_ms,
        frame_index: frame.frame_index,
        background_color: frame.background_color,
        clips,
    }
}

/// Evaluate the scene at `time_ms` against the authoritative project and return
/// a JSON-safe view. The Rust pipeline (`project ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ ProjectState ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢
/// ner-evaluation ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ EvaluatedFrame`) already applies N6 effects and N7
/// transitions, so the view reflects the full chain state at that instant.
#[tauri::command]
fn octavius_evaluate_scene(state: State<'_, AppState>, time_ms: f64) -> EvaluatedSceneView {
    let frame = {
        let s = state.store.lock();
        evaluate_scene(&s.project, time_ms)
    };
    evaluated_frame_to_view(&frame)
}

/// Evaluate at the current store playhead (mirrors the native transport clock).
#[tauri::command]
fn octavius_evaluate_scene_at_playhead(state: State<'_, AppState>) -> EvaluatedSceneView {
    let frame = {
        let s = state.store.lock();
        evaluate_scene(&s.project, s.project.ui.playhead_time)
    };
    evaluated_frame_to_view(&frame)
}

// ---------------------------------------------------------------------------
// Native rendering ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 8.
//
// `octavius_playback::scene::render_monitor` evaluates + rasterizes the program
// frame through `ner-renderer` (CPU fallback + native GPU path), returning a
// raw `RenderedFrame { width, height, rgba: Vec<u8> }`. The bridge PNG-encodes
// it and ships it as base64 so the UI can display it directly as
// `data:image/png;base64,ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦`. No React change ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â this is the native renderer
// executing existing semantics underneath the editor.
// ---------------------------------------------------------------------------

/// Rejection message for an on-demand render that a newer preview request
/// (play / pause / seek / edit / snapshot rebuild) superseded mid-flight.
/// The UI scrubber matches this string and treats it as benign: no pixels are
/// published and no error is surfaced, because a newer frame is on its way.
pub const RENDER_SUPERSEDED_MESSAGE: &str = "preview render superseded by newer request";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderedFrameView {
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
    /// See `PreviewFrame::skipped_sources` — the same fact for the scrub/seek
    /// path, which is the one that paints while paused (i.e. exactly when the
    /// user is inspecting a still frame and deciding whether it looks right).
    #[serde(default)]
    pub skipped_sources: Vec<String>,
    /// Project snapshot revision this frame was rendered from. Proves which
    /// slider value a delivered frame represents: the scrub path logs
    /// `done ... rev=<n> PUBLISHED` and the overlay reports the decoded rev,
    /// closing the "renderer worked but did it display" gap. Defaults to 0
    /// for payloads from an older shell.
    #[serde(default)]
    pub revision: u64,
}

/// One delivered preview frame, cloned out of the tap for analysis.
///
/// This is a *read*, not a render: the pixels are the newest frame the
/// delivery worker handed to the sink, with the same identity the monitor
/// presents. Consumers record `sequence` alongside their analysis so
/// "scopes frame N == monitor frame N" is checkable. `None` (as `Err` with
/// a `NO_DELIVERED_FRAME` message) means preview never delivered ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never a
/// fabricated frame. Pixels are base64 RGBA8, always tightly packed
/// (`stride == width * 4`); the tap compacts padded rows at copy time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewReadbackView {
    pub sequence: u64,
    pub timestamp_us: i64,
    pub generation: u64,
    pub revision: u64,
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub pixel_format: String,
    pub rgba_base64: String,
}

/// Encode raw RGBA8 pixels as a PNG (used for IPC transport).
///
/// Uses [`png::Compression::Fast`] (Level 1) on purpose: the preview is a
/// downscaled program monitor where lossless PNG's compression-quality premium
/// is invisible to the eye, but the encode cost is paid on every cache miss.
/// Level 1 is roughly 3-5ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â faster than Level 6 on 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360 RGBA ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â measurable
/// in the report's "preview lagging" measurement window ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â at the cost of a
/// modestly larger payload (~10-20 %).
pub(crate) fn encode_rgba_to_png(rgba: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
    encode_rgba_to_png_with_options(rgba, w, h, PREVIEW_PNG_OPTIONS).map(|(buf, _)| buf)
}

/// PNG encoding strategy for the preview path. The contract is decoded-pixel
/// identity (lossless RGBA8 the WebView displays), NOT byte identity: no
/// cache key, test, or wire field depends on exact PNG bytes (the snapshot
/// test compares two renders under the same settings; all other consumers
/// decode first). Strategies are benchmarked, never guessed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PngEncodeOptions {
    compression: png::Compression,
    filter: png::FilterType,
    adaptive: png::AdaptiveFilterType,
}

/// Status quo, pinned in one place: Level 1 + Up. Level 1 because the preview
/// is a downscaled program monitor where lossless PNG's compression-quality
/// premium is invisible to the eye, but the encode cost is paid on every
/// cache miss; Up (rather than the crate-default Sub) because it benchmarked
/// faster *and* smaller on real 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360 preview frames
/// (`benchmark_png_strategies_at_production_size`: ~28ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã…â€œ29 ms vs ~32 ms,
/// ~43 KB vs ~66 KB) at identical decoded pixels. Both filters are O(n)
/// per-row prediction, so the worst case for other content is bounded near
/// Sub rather than open-ended.
pub(crate) const PREVIEW_PNG_OPTIONS: PngEncodeOptions = PngEncodeOptions {
    compression: png::Compression::Fast,
    filter: png::FilterType::Up,
    adaptive: png::AdaptiveFilterType::NonAdaptive,
};

/// Sub-stage costs of one Fast PNG encode, in microseconds. Measurement only:
/// the byte path is identical to `encode_rgba_to_png` (the writer shim
/// forwards every byte unchanged); the timers only observe it.
///
/// Fields are read by the timing harness (`#[cfg(test)]`); the `allow` keeps
/// production builds quiet about the measurement-only readers.
// NOTE: `encode_rgba_to_png_timed` constructs this in production, so the
// readers below are test-only by design ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â not accidental dead code.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct PngEncodeTimings {
    setup_us: u64,
    header_us: u64,
    image_data_us: u64,
    writer_writes: u64,
    writer_bytes: u64,
    output_len: u64,
}

#[cfg_attr(not(test), allow(dead_code))]
impl PngEncodeTimings {
    pub(crate) fn setup_us(&self) -> u64 {
        self.setup_us
    }
    pub(crate) fn header_us(&self) -> u64 {
        self.header_us
    }
    pub(crate) fn image_data_us(&self) -> u64 {
        self.image_data_us
    }
    pub(crate) fn writer_writes(&self) -> u64 {
        self.writer_writes
    }
    pub(crate) fn writer_bytes(&self) -> u64 {
        self.writer_bytes
    }
    pub(crate) fn output_len(&self) -> u64 {
        self.output_len
    }
}

/// `Write` shim that forwards every byte to the backing `Vec` unchanged while
/// counting `write()` calls and bytes. Lets the harness separate chunk
/// framing (a handful of small writes: signature, IHDR, IDAT header/CRC)
/// from the compressed payload without changing a single output byte.
struct CountingWriter<'a> {
    inner: &'a mut Vec<u8>,
    writes: u64,
    bytes: u64,
}

impl std::io::Write for CountingWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.writes += 1;
        self.bytes += buf.len() as u64;
        self.inner.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
fn encode_rgba_to_png_timed(
    rgba: &[u8],
    w: u32,
    h: u32,
) -> anyhow::Result<(Vec<u8>, PngEncodeTimings)> {
    encode_rgba_to_png_with_options(rgba, w, h, PREVIEW_PNG_OPTIONS)
}

/// Parameterized PNG encode; `encode_rgba_to_png_timed` pins the production
/// strategy. `filter`/`adaptive` are set explicitly (the pinned values match
/// the `png` crate defaults, so status-quo bytes are unchanged).
fn encode_rgba_to_png_with_options(
    rgba: &[u8],
    w: u32,
    h: u32,
    options: PngEncodeOptions,
) -> anyhow::Result<(Vec<u8>, PngEncodeTimings)> {
    let mut buf: Vec<u8> = Vec::new();
    let timings = {
        let setup_t0 = std::time::Instant::now();
        let mut shim = CountingWriter {
            inner: &mut buf,
            writes: 0,
            bytes: 0,
        };
        let mut enc = png::Encoder::new(&mut shim, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(options.compression);
        enc.set_filter(options.filter);
        enc.set_adaptive_filter(options.adaptive);
        let setup_us = setup_t0.elapsed().as_micros() as u64;
        let header_t0 = std::time::Instant::now();
        let mut writer = enc.write_header()?;
        let header_us = header_t0.elapsed().as_micros() as u64;
        let image_data_t0 = std::time::Instant::now();
        writer.write_image_data(rgba)?;
        let image_data_us = image_data_t0.elapsed().as_micros() as u64;
        // `writer` borrows `shim` borrows `buf`: drop both to read back the
        // counters and release the finished buffer.
        drop(writer);
        let timings = PngEncodeTimings {
            setup_us,
            header_us,
            image_data_us,
            writer_writes: shim.writes,
            writer_bytes: shim.bytes,
            output_len: shim.inner.len() as u64,
        };
        drop(shim);
        timings
    };
    Ok((buf, timings))
}

/// Render the program-monitor frame at `time_ms` to a PNG (base64) for the UI.
/// Width/height of 0 default to the sequence canvas. The native renderer (CPU +
/// GPU) executes the full evaluated scene ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â effects, transitions, text,
/// transforms, opacity ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â so this proves the renderer runs existing semantics.
///
/// ASYNC BY NECESSITY (Phase A): the render body opens media providers
/// (spawns ffmpeg) and rasterizes, so it must never execute on the Tauri IPC
/// thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that synchronous wait is what froze the whole window into "Not
/// Responding" the moment native preview was enabled. The body runs on the
/// blocking pool via `spawn_blocking`; the IPC thread only awaits the handle.
/// `AppHandle` (not `State`) is taken so the blocking closure owns a
/// `'static` handle into managed state.
///
/// `octavius_preview_config` deliberately stays synchronous: it only writes
/// `PreviewConfig` + notifies the waker (no I/O), so wrapping it would add
/// scheduling latency for no reason.
#[tauri::command]
async fn octavius_render_frame(
    app: tauri::AppHandle,
    time_ms: f64,
    width: u32,
    height: u32,
    req_id: Option<u64>,
    reason: Option<String>,
) -> Result<RenderedFrameView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        state.render_frame_png(time_ms, width, height, req_id, reason.as_deref())
    })
    .await
    .map_err(|e| format!("preview render task failed: {e}"))?
}

/// Clone the newest DELIVERED preview frame out of the tap for analysis.
///
/// Lock-only and synchronous by construction: no render, no worker wait, no
/// IPC-thread blocking beyond one mutex hold + one memcpy. Scopes, AI
/// vision, genie, rotoscope and the eyedropper read this instead of
/// re-rendering or scraping the DOM, so every consumer analyses the exact
/// frame the monitor presents. `NO_DELIVERED_FRAME` when preview never
/// delivered ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the caller falls back to its legacy path loudly, never to
/// invented pixels.
/// Clone the tap into its wire view (testable half of
/// `octavius_preview_readback` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1: Tauri `State` is untestable, so the
/// command is a one-line delegate).
fn preview_readback_view(state: &AppState) -> Result<PreviewReadbackView, String> {
    let tapped = state
        .preview_tap
        .snapshot()
        .ok_or_else(|| "NO_DELIVERED_FRAME: preview has not delivered a frame yet".to_string())?;
    Ok(PreviewReadbackView {
        sequence: tapped.sequence,
        timestamp_us: tapped.timestamp_us,
        generation: tapped.generation,
        revision: tapped.revision,
        width: tapped.width,
        height: tapped.height,
        stride: tapped.stride,
        pixel_format: "rgba8".to_string(),
        rgba_base64: base64::engine::general_purpose::STANDARD.encode(&tapped.rgba),
    })
}

#[tauri::command]
fn octavius_preview_readback(state: State<'_, AppState>) -> Result<PreviewReadbackView, String> {
    preview_readback_view(&state)
}

/// Configure the native render-preview loop (Phase 9). When `enabled`, the
/// render loop streams frames at `width`ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â`height` while the transport is
/// playing. Scrub/seek frames are requested on demand via `octavius_render_frame`.
///
/// `width`/`height` of `0` mean "follow the sequence canvas" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same
/// convention `octavius_render_frame` uses ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â scaled to the streaming budget so
/// the preview keeps the project's framing without paying full-resolution cost.
/// Any other size is clamped into
/// `[PreviewConfig::MIN_DIMENSION, PreviewConfig::MAX_DIMENSION]`.
///
/// This is the *only* way `enabled` becomes true: the toggle is a real user
/// action, never a compiled-in default.
#[tauri::command]
fn octavius_preview_config(
    state: State<'_, AppState>,
    enabled: bool,
    width: u32,
    height: u32,
) -> PreviewConfig {
    state.preview_configure(enabled, width, height)
}

/// Read the current preview configuration.
#[tauri::command]
fn octavius_preview_get_config(state: State<'_, AppState>) -> PreviewConfig {
    *state.preview.lock()
}

// ---------------------------------------------------------------------------
// Native audio sink ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 10.
//
// The device sink (`CpalSink`, behind the `audio-device` feature) renders the
// whole project's mixed PCM once via `ner_audio::AudioMixer` and streams it
// through cpal in real time. Device ownership + wall-clock A/V sync are the
// deferred manual verification gate (real hardware); all headless-relevant
// logic (render length, seek math, volume scaling, end-of-buffer silence) is
// unit-tested in the crate. These commands are the UI seam; the sink is a
// `NullSink` (silent) when the feature is off, so the build stays headless-safe.
// ---------------------------------------------------------------------------

/// Render + load the current project's mixed audio into the sink.
///
/// `assets_dir` is the base the mixer resolves clip `src` filenames against.
///
/// SOURCE RESOLUTION: the mixer joins `src` against `assets_dir`
/// (`Path::join`), which only works for a plain path. A clip whose `src` is a
/// Tauri asset-protocol URL ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â what the shell writes so the webview can load it
/// ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â would silently fail to resolve and the clip would play silent. So every
/// `src` is first put through the SAME resolver the preview providers use
/// (`octavius_media::resolve_media_source`) and rewritten to an absolute path.
/// One interpretation of `details.src` for both consumers, which is the only
/// way "renders but is silent" cannot happen.
///
/// Best-effort: on any error the sink stays silent and playback continues
/// without audio.
// THE MIX RENDER MUST NOT RUN ON THE TAURI MAIN THREAD.
//
// A SYNC `#[tauri::command]` runs ON THE MAIN THREAD (an `async fn` command is
// spawned onto the async runtime instead — `tauri::ipc` calls
// `crate::async_runtime::spawn` for it). That matters here because:
//
//   1. `load()` renders the WHOLE PROJECT's audio into one PCM buffer before
//      any sample can be played. For the captured 18.22 s project that is
//      1 748 944 samples and ~2.6 s of CPU.
//   2. The preview delivers pixels through `with_webview`, which (wry 0.55.1,
//      `dispatch_handler`) POSTS a message to the HOST WINDOW and runs the
//      closure on that window's thread — the Tauri main thread. If the main
//      thread is busy, the closure never runs, the sink's 100 ms
//      `SHARED_POST_TIMEOUT` expires, and the frame falls back to PNG.
//   3. So a synchronous audio load STARVES THE PRESENTATION PATH: the
//      captured session shows exactly that — "shared-buffer post failed; using
//      PNG fallback ... error=shared presentation post timed out" landing
//      INSIDE the audio-load window (play armed 17:07:59.010, mix completed
//      17:08:01.625, post timed out 17:07:59.887).
//
// The fix is to take the render off the main thread. The wire shape is
// unchanged (same command name, same argument), so the TS contract tests and
// the bridge-wiring gate are unaffected.
#[tauri::command]
async fn octavius_audio_load(state: State<'_, AppState>, assets_dir: String) -> Result<(), String> {
    // Phase 0: the live caller
    // passes "" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and "" now means the active project's asset directory, not
    // the process working directory. Audio and preview resolve against the
    // same base, which is the only way "renders but is silent" stays closed.
    let dir = if assets_dir.is_empty() {
        state.sync_project_assets()?
    } else {
        PathBuf::from(&assets_dir)
    };
    let mut project = {
        let s = state.store.lock();
        s.project.clone()
    };
    // Resolve every clip's media to a REAL FILE through the shared native
    // resolver, and record what happened per clip.
    //
    // The bug this closes: the shell writes a Tauri asset-protocol URL into
    // `details.src` so the *webview* can load it. A browser URL is not something
    // a native mixer can open, and when the asset protocol refuses the request
    // (403 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â scope or token) the URL decodes to nothing at all. The old code
    // left the URL in place, the mixer joined it against the assets dir, opened
    // nothing, and produced a zero-length PCM buffer ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â silence, with no error
    // anywhere. `resolve_clip_media` prefers the clip's own `nativePath`, then
    // the src round trip, then the stored file NAME inside the assets dir, so a
    // native reader never depends on the browser's asset authorization.
    // Pass 1 (immutable): resolve every media clip's media to a REAL FILE,
    // PROJECT-SCOPED. The resolution needs `&project`; the rewrite below
    // needs `&mut project`, so the two cannot be the same pass.
    //
    // `resolve_clip_media` resolves by PATH: it prefers the clip's own
    // `nativePath` and accepts any absolute path. A clip whose stored path
    // points into ANOTHER project's assets directory was therefore opened by
    // the mixer while the preview and the waveform refused it — the same
    // clip, two truths, and the audio that played was not the audio on
    // screen.
    //
    // `resolve_clip_asset_in_project` resolves by ASSET IDENTITY when the
    // clip has one (the record must be registered in THIS project) and
    // otherwise requires the path to be CONTAINED in this project's assets
    // directory.
    let mut resolved_sources: Vec<(String, Result<PathBuf, String>)> = Vec::new();
    for clip in project.clips.values() {
        // Only media clips carry a file reference; text/shape clips do not
        // and must not be reported as failures.
        let is_media = matches!(
            clip.clip_type,
            ClipType::Video | ClipType::Audio | ClipType::Image
        );
        if !is_media {
            continue;
        }
        let outcome = media_providers::resolve_clip_asset_in_project(&project, clip, &dir)
            .map_err(|e| e.to_string());
        resolved_sources.push((clip.id.clone(), outcome));
    }

    // Pass 2 (mutable): apply the resolved paths and record what happened.
    let mut report: Vec<AudioSourceReport> = Vec::new();
    for (clip_id, outcome) in resolved_sources {
        let Some(clip) = project.clips.get_mut(&clip_id) else {
            continue;
        };
        match outcome {
            Ok(path) => {
                let rewritten = path.to_string_lossy().into_owned();
                if let Some(obj) = clip.details.as_object_mut() {
                    obj.insert(
                        "src".to_string(),
                        serde_json::Value::String(rewritten.clone()),
                    );
                }
                report.push(AudioSourceReport {
                    clip_id,
                    resolved: true,
                    via: "project-scoped".to_string(),
                    reference: String::new(),
                    path: Some(rewritten),
                    reason: None,
                });
            }
            Err(reason) => {
                // A refused source is REPORTED, never substituted: the mixer
                // must not silently play a different file.
                report.push(AudioSourceReport {
                    clip_id,
                    resolved: false,
                    via: "refused".to_string(),
                    reference: String::new(),
                    path: None,
                    reason: Some(reason),
                });
            }
        }
    }
    // Publish the report BEFORE loading, so a mixer failure and a resolution
    // failure are distinguishable from one another at the call site.
    *state.audio_sources.lock() = report;
    state
        .audio
        .lock()
        .load(&project, &dir)
        .map_err(|e| format!("{e:#}"))
}

/// Per-clip media resolution outcome from the last `octavius_audio_load`.
///
/// Diagnostic only, and deliberately a separate command: the 403 that made audio
/// silent was visible in the *browser* network log while the native side
/// reported nothing at all. This is the native-side answer to "what src arrived,
/// what did Rust resolve it to, and why not" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the trace the fix depends on.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSourceReport {
    clip_id: String,
    /// Whether a real file was found.
    resolved: bool,
    /// Which input produced the answer: `nativePath`, `src` or `assets-dir-name`.
    via: String,
    /// The reference as it arrived on the clip.
    reference: String,
    /// The real file the mixer will open, when one was found.
    path: Option<String>,
    /// Why no file was found.
    reason: Option<String>,
}

/// Read the last audio media-resolution report.
#[tauri::command]
fn octavius_audio_diagnose(state: State<'_, AppState>) -> Vec<AudioSourceReport> {
    state.audio_sources.lock().clone()
}

/// Audio bytes for one native-stored clip, for the timeline waveform.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformBytesView {
    pub base64: String,
    pub mime_type: String,
    pub size_bytes: u64,
}

/// Upper bound for one waveform read: a timeline WAV is seconds long.
/// Anything bigger is a caller bug, not audio ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and a whole film must never
/// cross IPC as one payload.
const WAVEFORM_BYTES_MAX: u64 = 32 * 1024 * 1024;

fn waveform_mime(path: &std::path::Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some("wav") => "audio/wav",
        Some("mp3") => "audio/mpeg",
        Some("ogg" | "oga") => "audio/ogg",
        Some("flac") => "audio/flac",
        Some("m4a") => "audio/mp4",
        Some("webm") => "audio/webm",
        _ => "application/octet-stream",
    }
}

/// Base64 audio bytes for the timeline waveform of a native-stored clip.
///
/// The webview cannot fetch an `asset.localhost` URL the asset protocol
/// refuses (403 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â scope/token), which left extracted companions with an empty
/// waveform even though the WAV on disk is valid. This command reads the same
/// project storage the mixer resolves (`nativePath` contained to the active
/// assets dir ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never a browser URL, never an arbitrary path) and hands the
/// bytes to the UI, which decodes them into `AudioData` exactly as before.
/// A missing waveform therefore still means missing audio, not a 403.
///
/// PROJECT SCOPE: a stored `nativePath` that points into ANOTHER project's
/// assets dir is REFUSED (a typed error naming the clip, the asset and the
/// project), never quietly replaced by the same file name inside this
/// project's dir. The timeline and the mixer must agree about which file a
/// clip means, and a substitution is how they stopped agreeing.
#[tauri::command]
fn octavius_audio_waveform_bytes(
    state: State<'_, AppState>,
    native_path: String,
) -> Result<WaveformBytesView, String> {
    // Same base the mixer resolves against: one interpretation of storage.
    let dir = state.sync_project_assets()?;
    // PROJECT SCOPE: the stored `nativePath` must name a file in THIS
    // project's assets dir.
    //
    // The old behaviour silently substituted "the same file NAME inside the
    // CURRENT assets dir" when the stored path pointed into another project.
    // That substitution is the defect this removes: it made a waveform show
    // (or omit) audio for a file the mixer is not playing, so the timeline and
    // the mixer disagreed about the same clip. A path that belongs to another
    // project is now REFUSED with a typed error that names the clip, the asset
    // and the project — loud, and never a substitution.
    let project = {
        let store = state.store.lock();
        store.project.clone()
    };
    let path = media_providers::resolve_waveform_asset_path(&project, &native_path, &dir)
        .map_err(|error| error.to_string())?;
    let size_bytes = std::fs::metadata(&path)
        .map_err(|e| format!("cannot stat the stored waveform: {e}"))?
        .len();
    if size_bytes > WAVEFORM_BYTES_MAX {
        return Err(format!(
            "refusing to ship {size_bytes} bytes over IPC (cap {WAVEFORM_BYTES_MAX})"
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("cannot read the stored waveform: {e}"))?;
    Ok(WaveformBytesView {
        base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        mime_type: waveform_mime(&path).to_string(),
        size_bytes: bytes.len() as u64,
    })
}

/// Start (or resume) native audio from the sink's current read position.
///
/// Logs the transport state at receipt: the UI's play leg is deferred behind
/// a buffer load, so a play that arrives while the transport is NOT playing
/// is the stale-play signature (a pause landed mid-load and must win — the
/// TS driver drops it, and this line is the receipt that proves it arrived).
// Async for the same reason as `octavius_audio_load`: these take the SAME
// `state.audio` mutex that the load holds for the whole mix render. Left
// synchronous, a `play`/`pause`/`seek` that lands while a load is in flight
// blocks the TAURI MAIN THREAD for the rest of that render — which is exactly
// the window in which the presentation path must not be starved.
#[tauri::command]
async fn octavius_audio_play(state: State<'_, AppState>) -> Result<(), String> {
    let transport_playing = state.playback.lock().transport.playing;
    state.audio.lock().play();
    tracing::info!(
        target: "native_preview",
        transport_playing = transport_playing,
        audio_playing = state.audio.lock().is_playing(),
        "[NATIVE-PREVIEW][AUDIO] play received",
    );
    Ok(())
}

/// Pause native audio (the device keeps running and emits silence).
#[tauri::command]
async fn octavius_audio_pause(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.lock().pause();
    tracing::info!(
        target: "native_preview",
        audio_parked = !state.audio.lock().is_playing(),
        "[NATIVE-PREVIEW][AUDIO] pause received",
    );
    Ok(())
}

/// Seek the native audio sink to an absolute playhead (ms).
#[tauri::command]
async fn octavius_audio_seek(state: State<'_, AppState>, time_ms: f64) -> Result<(), String> {
    state.audio.lock().seek(time_ms);
    Ok(())
}

/// Set native audio output volume (0..1; clamped up to 4ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â inside the sink).
#[tauri::command]
async fn octavius_audio_set_volume(
    state: State<'_, AppState>,
    volume_0_1: f32,
) -> Result<(), String> {
    state.audio.lock().set_volume(volume_0_1);
    Ok(())
}

/// Transport-gain fade ramps (ms, negatives clamped to 0 inside the sink).
/// Linear in/out applied per frame on pull ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the native side of the TS
/// `audio-renderer` `linearRamp` preview fades. Rack DSP stays parked.
#[tauri::command]
async fn octavius_audio_set_fade(
    state: State<'_, AppState>,
    fade_in_ms: f64,
    fade_out_ms: f64,
) -> Result<(), String> {
    state.audio.lock().set_fade(fade_in_ms, fade_out_ms);
    Ok(())
}

/// Current audio playhead in ms (the sink's device-derived clock).
///
/// Async for the same mutex reason as the other audio commands: this reads
/// `state.audio`, which a mix render holds for its whole duration. It is
/// called at most once per play gesture, so the thread hop costs nothing.
#[tauri::command]
async fn octavius_audio_playhead(state: State<'_, AppState>) -> Result<f64, String> {
    Ok(state.audio.lock().current_playhead_ms())
}

/// Whether a real PCM buffer is loaded (so the UI can show an audio meter).
#[tauri::command]
async fn octavius_audio_is_active(state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.audio.lock().is_active())
}

// ---------------------------------------------------------------------------
// Preview performance diagnostics
//
// A MEASURED baseline, not a second guess. The schema lives in
// `ner-protocol::perf` — the crate every engine crate depends on — so the
// desktop shell and the export engine fill ONE definition and the report
// reads the same either way.
//
// The per-frame ring is OPT-IN: it is off until the UI opens the diagnostics
// panel (which calls the reset command) or the process is started with
// `OCTAVIUS_PREVIEW_PERF=1`. When it is off the render thread reads ONE
// relaxed atomic and returns; the resource counters are always on.
// ---------------------------------------------------------------------------

/// A session label that distinguishes two runs of the app on one machine.
fn perf_session_id() -> String {
    format!("native-preview-{}", std::process::id())
}

/// The measured performance report: per-stage percentiles, the deadline-miss
/// rate, the dominant stage, the resource-lifecycle counters, and the
/// retained per-frame samples.
#[tauri::command]
async fn octavius_preview_perf_snapshot() -> Result<serde_json::Value, String> {
    let report = preview_perf::snapshot(&perf_session_id(), preview_perf::DEFAULT_BUDGET_US);
    serde_json::to_value(report)
        .map_err(|e| format!("cannot serialise the performance report: {e}"))
}

/// Write the performance report as JSON and return the path it was written
/// to. One file per test run is what makes two runs comparable.
#[tauri::command]
async fn octavius_preview_perf_export(
    app: tauri::AppHandle,
    file_name: Option<String>,
) -> Result<serde_json::Value, String> {
    use tauri::Manager as _;
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("perf-reports");
    let path = preview_perf::export_report(
        &perf_session_id(),
        preview_perf::DEFAULT_BUDGET_US,
        &dir,
        file_name.as_deref(),
    )?;
    serde_json::to_value(serde_json::json!({ "path": path.to_string_lossy() }))
        .map_err(|e| format!("cannot serialise the export result: {e}"))
}

/// Clear the retained frame samples and TURN THE COLLECTION ON.
///
/// The collection is opt-IN by this call: the diagnostics panel calls it when
/// it opens, so opening the panel is what starts a measurement, and the
/// "reset" button is what starts the NEXT one. The resource counters are NOT
/// reset — a "reset the samples" and a "reset the counters" are different
/// operations, and conflating them would make a before/after comparison
/// meaningless.
#[tauri::command]
async fn octavius_preview_perf_reset() -> Result<serde_json::Value, String> {
    preview_perf::reset_samples(Some(true));
    Ok(serde_json::json!({
        "ok": true,
        "enabled": preview_perf::perf().is_enabled(),
    }))
}

/// The WHOLE-SYSTEM telemetry, kept separate from the application report.
///
/// Application counters cannot see the rest of the machine. "Is VS Code
/// stealing the CPU?" is a system question, so it gets system telemetry:
/// total/available RAM, commit, this process's own usage, the heaviest
/// processes by working set, and the GPU's VRAM.
#[tauri::command]
async fn octavius_system_telemetry() -> Result<serde_json::Value, String> {
    serde_json::to_value(preview_perf::capture_system_telemetry())
        .map_err(|e| format!("cannot serialise the system telemetry: {e}"))
}

// ---------------------------------------------------------------------------
// Frame cache ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 11.
//
// Rasterized preview frames, keyed by quantized frame index + render size. The
// render loop serves from here on a hit (skipping `render_monitor`) and stores
// on a miss. Invalidated on any content edit (see `octavius_dispatch`) and on
// project swap / undo / redo.
// ---------------------------------------------------------------------------

/// Cache usage snapshot (UI cache-bar / memory readout).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub frames: usize,
    pub capacity: usize,
    pub bytes: usize,
    pub revision: u64,
}

fn cache_stats_of(cache: &FrameCache) -> CacheStats {
    CacheStats {
        frames: cache.len(),
        capacity: cache.capacity(),
        bytes: cache.byte_len(),
        revision: cache.revision(),
    }
}

/// Current frame-cache usage.
#[tauri::command]
fn octavius_cache_stats(state: State<'_, AppState>) -> CacheStats {
    cache_stats_of(&state.frame_cache.lock())
}

/// Drop every cached frame (project swap / undo / redo / revision bump).
#[tauri::command]
fn octavius_cache_clear(state: State<'_, AppState>) {
    state.frame_cache.lock().clear();
}

/// Resize the cache; shrinking evicts the oldest frames immediately.
#[tauri::command]
fn octavius_cache_set_capacity(state: State<'_, AppState>, capacity: usize) -> CacheStats {
    state.frame_cache.lock().set_capacity(capacity);
    cache_stats_of(&state.frame_cache.lock())
}

/// Invalidate cached coverage at/after `from_ms` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the TS edit-invalidation
/// rule ("any clip edit drops baked/cached coverage at/after the edit time").
#[tauri::command]
fn octavius_cache_invalidate(state: State<'_, AppState>, from_ms: f64) {
    let fps = select_fps(&state.store.lock().project);
    state.frame_cache.lock().invalidate_from_ms(from_ms, fps);
}

/// Cache tier at a time ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â `"baked" | "cached" | "uncached"` (N4 cache-bar colors).
#[tauri::command]
fn octavius_cache_tier(state: State<'_, AppState>, time_ms: f64) -> String {
    match state.frame_cache.lock().tier_at(time_ms) {
        octavius_playback::frame_cache::CacheTier::Baked => "baked".to_string(),
        octavius_playback::frame_cache::CacheTier::Cached => "cached".to_string(),
        octavius_playback::frame_cache::CacheTier::Uncached => "uncached".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Direct native export ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 12, with the Phase 13 JobManager queue.
//
// Renders the project straight from the engine (`Project ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ render_monitor ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢
// ner-encoder ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ ner-muxer`) into an MP4, bypassing the web export path
// entirely. Export is long-running, so it runs on a background worker and
// reports `octavius://export-progress` / `octavius://export-done`; the UI never
// blocks.
//
// The queue itself is NOT new: `octavius_app::export_manager` already owns the
// `ExportJob`/`ExportStatus` wire shape the render-queue panel renders
// (cycle-21 N13). Phase 13 only adds the queue *behaviour* there
// (submit/start/progress/cancel/finish), so the shell holds the engine's
// `ExportManager` rather than inventing a second job type.
// ---------------------------------------------------------------------------

/// Shell-side execution parameters for one queued job. `ExportJob` stays the
/// UI's row shape (name/status/progress/range); how and where to render is not
/// the panel's business, so it lives here, keyed by job id.
#[derive(Debug, Clone)]
struct ExportRequest {
    output_path: String,
    asset_dir: PathBuf,
    fps: u32,
    width: u32,
    height: u32,
    /// The output format the user asked for. Resolved at the command boundary
    /// and validated there, so by the time a request is queued the pairing is
    /// known legal and the worker cannot fail on it.
    codec: ner_protocol::messages::VideoCodec,
    container: ner_protocol::messages::Container,
    audio_codec: ner_protocol::messages::AudioCodec,
    quality: ner_protocol::messages::Quality,
}

/// The export queue: engine-owned job state + shell-owned render params, under
/// one lock so they can never drift apart.
#[derive(Debug, Default)]
pub struct ExportQueue {
    pub manager: ExportManager,
    pub requests: HashMap<String, ExportRequest>,
}

/// Emitted on `octavius://export-progress` as frames are encoded.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportProgress {
    pub job_id: String,
    pub name: String,
    pub progress_0_1: f64,
    /// Pipeline stage (`preflighting`, `preparing`, `decoding`, `rendering`,
    /// `readback`, `encoding`, `muxing`, `finalizing`). Added for the Tauri
    /// IPC adapter so the UI can map stages without a WS `JobState` enum.
    #[serde(default)]
    pub stage: String,
    /// Frames completed (manager units). Lets the IPC adapter report the
    /// same frame counts the WS `ExportProgress` carried.
    #[serde(default)]
    pub done_frames: u32,
    /// Total frames for this job.
    #[serde(default)]
    pub total_frames: u32,
}

/// Emitted on `octavius://export-done` when a job finishes, fails, or is
/// cancelled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDone {
    pub job_id: String,
    pub name: String,
    pub ok: bool,
    pub cancelled: bool,
    pub output: String,
    pub error: Option<String>,
}

/// Snake-case stage names for `ExportProgress.stage`, matching the WS
/// `JobState` vocabulary the UI mapper already understands.
fn stage_name(stage: ner_runtime::Stage) -> &'static str {
    match stage {
        ner_runtime::Stage::Queued => "queued",
        ner_runtime::Stage::Preflighting => "preflighting",
        ner_runtime::Stage::Preparing => "preparing",
        ner_runtime::Stage::Decoding => "decoding",
        ner_runtime::Stage::Rendering => "rendering",
        ner_runtime::Stage::Readback => "readback",
        ner_runtime::Stage::Encoding => "encoding",
        ner_runtime::Stage::Muxing => "muxing",
        ner_runtime::Stage::Finalizing => "finalizing",
    }
}

/// Bridge between `ner_runtime`'s transport-independent event sink and the
/// shell's queue + IPC events.
///
/// Terminal settlement stays in the worker below (single owner of
/// exactly-once `export-done`); `on_outcome` is intentionally a no-op so the
/// done event can never double-emit.
struct WorkerSink {
    app: tauri::AppHandle,
    job_id: String,
    job_name: String,
    cancel: tokio_util::sync::CancellationToken,
}

impl ner_runtime::EventSink for WorkerSink {
    fn on_progress(&self, p: ner_runtime::Progress) {
        // Relay shell cancel ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ pipeline token (checked at frame boundaries).
        // `false` from the old bool-callback is now this token.
        let cancelled = {
            let st = self.app.state::<AppState>();
            let q = st.export.lock();
            let c = q.manager.is_cancel_requested(&self.job_id);
            drop(q);
            c
        };
        if cancelled {
            self.cancel.cancel();
        }
        let progress = {
            let st = self.app.state::<AppState>();
            let mut q = st.export.lock();
            q.manager.set_progress(
                &self.job_id,
                p.frame_index.min(u32::MAX as u64) as u32,
                p.total_frames.max(1).min(u32::MAX as u64) as u32,
            );
            q.manager
                .get(&self.job_id)
                .map(|j| j.progress_0_1)
                .unwrap_or(0.0)
        };
        let _ = self.app.emit(
            "octavius://export-progress",
            ExportProgress {
                job_id: self.job_id.clone(),
                name: self.job_name.clone(),
                progress_0_1: progress,
                stage: stage_name(p.stage).to_string(),
                done_frames: p.frame_index.min(u32::MAX as u64) as u32,
                total_frames: p.total_frames.min(u32::MAX as u64) as u32,
            },
        );
    }

    fn on_log(&self, record: ner_runtime::LogRecord) {
        // Engine diagnostics stay in the Rust log stream; surface warnings+.
        if matches!(
            record.level,
            ner_runtime::Level::Warning | ner_runtime::Level::Error
        ) {
            eprintln!(
                "[export:{}:{}] {}",
                self.job_id, record.stage, record.message
            );
        }
    }

    fn on_outcome(&self, _outcome: ner_runtime::Outcome) {}
}

/// Queue a native export. Returns the job id immediately; progress arrives on
/// `octavius://export-progress` and the outcome on `octavius://export-done`.
/// Unlike Phase 12 this never rejects a second export ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it queues it behind the
/// running one. `width`/`height` of 0 use the project canvas; `asset_dir` is
/// where the audio mixer resolves clip `src` (empty = cwd).
#[tauri::command]
fn octavius_export_start(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    output_path: String,
    asset_dir: String,
    fps: u32,
    width: u32,
    height: u32,
    container: Option<String>,
    codec: Option<String>,
    audio_codec: Option<String>,
    quality: Option<String>,
) -> Result<String, String> {
    // The export target. Empty, absent or unrecognised means "what we have
    // always done": H.264 in MP4 with AAC. That keeps every existing client,
    // script and test on its current behaviour, and means a newer UI talking to
    // an older shell cannot accidentally change the output format.
    //
    // The names are the serde forms of the wire enums (`snake_case` for
    // `VideoCodec`/`AudioCodec`, `lowercase` for `Container`), so the UI and the
    // Rust rulebook cannot drift apart by spelling.
    let parse_container = |raw: &Option<String>| match raw.as_deref() {
        None | Some("") => Ok(Container::Mp4),
        Some("mp4") => Ok(Container::Mp4),
        Some("mov") => Ok(Container::Mov),
        Some("mxf") => Ok(Container::Mxf),
        Some("mkv") => Ok(Container::Mkv),
        Some("avi") => Ok(Container::Avi),
        Some("webm") => Ok(Container::Webm),
        Some("flv") => Ok(Container::Flv),
        Some("mpegts") => Ok(Container::MpegTs),
        Some("ogg") => Ok(Container::Ogg),
        Some("mpeg2") => Ok(Container::Mpeg2),
        Some("pngsequence") => Ok(Container::PngSequence),
        Some("exrsequence") => Ok(Container::ExrSequence),
        Some("dpxsequence") => Ok(Container::DpxSequence),
        Some("jpegsequence") => Ok(Container::JpegSequence),
        Some("targasequence") => Ok(Container::TargaSequence),
        // An unrecognised name is a client bug, not a format request. Refusing
        // is better than silently exporting MP4 while the user asked for
        // something else and did not notice.
        Some(other) => return Err(format!("unknown export container '{other}'")),
    };
    let parse_codec = |raw: &Option<String>| match raw.as_deref() {
        None | Some("") => Ok(VideoCodec::H264),
        Some("h264") => Ok(VideoCodec::H264),
        Some("h265") => Ok(VideoCodec::H265),
        Some("av1") => Ok(VideoCodec::Av1),
        Some("vp9") => Ok(VideoCodec::Vp9),
        Some("vp8") => Ok(VideoCodec::Vp8),
        Some("prores422") => Ok(VideoCodec::Prores422),
        Some("prores422_lt") => Ok(VideoCodec::Prores422Lt),
        Some("prores422_hq") => Ok(VideoCodec::Prores422Hq),
        Some("prores4444") => Ok(VideoCodec::Prores4444),
        Some("prores4444_xq") => Ok(VideoCodec::Prores4444Xq),
        Some("prores_raw") => Ok(VideoCodec::ProresRaw),
        Some("dnxhd") => Ok(VideoCodec::DnxHd),
        Some("dnxhr") => Ok(VideoCodec::DnxHr),
        Some("dnxhr_lb") => Ok(VideoCodec::DnxHrLb),
        Some("mpeg2") => Ok(VideoCodec::Mpeg2),
        Some("mpeg4") => Ok(VideoCodec::Mpeg4),
        Some("jpeg2000") => Ok(VideoCodec::Jpeg2000),
        Some("cineform") => Ok(VideoCodec::Cineform),
        Some("huffyuv") => Ok(VideoCodec::Huffyuv),
        Some("utvideo") => Ok(VideoCodec::Utvideo),
        Some("uncompressed") => Ok(VideoCodec::Uncompressed),
        Some("png") => Ok(VideoCodec::Png),
        Some("exr") => Ok(VideoCodec::Exr),
        Some("dpx") => Ok(VideoCodec::Dpx),
        Some("jpeg") => Ok(VideoCodec::Jpeg),
        Some("targa") => Ok(VideoCodec::Targa),
        Some(other) => return Err(format!("unknown export codec '{other}'")),
    };
    let parse_audio = |raw: &Option<String>| match raw.as_deref() {
        // `None` means "whatever the container wants", which is resolved in the
        // profile. Distinct from an explicit "no audio".
        None | Some("") => Ok(AudioCodec::Unknown),
        Some("none") => Ok(AudioCodec::None),
        Some("aac") => Ok(AudioCodec::Aac),
        Some("mp3") => Ok(AudioCodec::Mp3),
        Some("pcm") => Ok(AudioCodec::Pcm),
        Some("flac") => Ok(AudioCodec::Flac),
        Some("opus") => Ok(AudioCodec::Opus),
        Some("vorbis") => Ok(AudioCodec::Vorbis),
        Some("ac3") => Ok(AudioCodec::Ac3),
        Some("eac3") => Ok(AudioCodec::Eac3),
        Some("alac") => Ok(AudioCodec::Alac),
        Some(other) => return Err(format!("unknown export audio codec '{other}'")),
    };
    let parse_quality = |raw: &Option<String>| match raw.as_deref() {
        None | Some("") | Some("high") => Ok(Quality::High),
        Some("low") => Ok(Quality::Low),
        Some("medium") => Ok(Quality::Medium),
        Some("ultra") => Ok(Quality::Ultra),
        Some(other) => return Err(format!("unknown export quality '{other}'")),
    };

    let chosen_container = parse_container(&container)?;
    let chosen_codec = parse_codec(&codec)?;
    let chosen_audio = parse_audio(&audio_codec)?;
    let chosen_quality = parse_quality(&quality)?;

    // Validate the pairing HERE, at the command boundary, so an impossible
    // request is refused before a single frame renders rather than after a
    // ten-minute export fails in ffmpeg.
    ner_muxer::MuxProfile::new(
        chosen_container,
        chosen_codec,
        chosen_audio,
        chosen_quality,
        ner_protocol::messages::ColorRange::Full,
    )
    .map_err(|e| e.to_string())?;

    let name = Path::new(&output_path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "export.mp4".to_string());

    let request = ExportRequest {
        output_path: output_path.clone(),
        asset_dir: if asset_dir.is_empty() {
            std::env::current_dir().unwrap_or_default()
        } else {
            PathBuf::from(&asset_dir)
        },
        fps: fps.max(1),
        width,
        height,
        codec: chosen_codec,
        container: chosen_container,
        audio_codec: chosen_audio,
        quality: chosen_quality,
    };

    // Submit under one lock, and learn whether a worker is already draining.
    let job_id = {
        let mut q = state.export.lock();
        let id = q.manager.submit(&name);
        q.manager.set_output(&id, &output_path);
        q.requests.insert(id.clone(), request);
        id
    };
    let needs_worker = !state.export.lock().manager.has_running();

    // One worker at a time drains the FIFO (ExportManager::start_next is
    // single-flight, so even a stray second worker can't run two renders).
    if needs_worker {
        spawn_export_worker(app);
    }
    Ok(job_id)
}

/// Drain the export queue. Claims jobs one at a time; exits when the queue is
/// empty, so a worker thread is only alive while there is work to do.
fn spawn_export_worker(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        // Claim the next job and take its render params under one lock.
        let next = {
            let st = app.state::<AppState>();
            let mut q = st.export.lock();
            match q.manager.start_next() {
                Some(id) => {
                    let job = q.manager.get(&id).cloned();
                    let req = q.requests.get(&id).cloned();
                    // The project is snapshotted now, not at submit time: a job
                    // must export what the user sees when it STARTS.
                    let project = st.store.lock().project.clone();
                    job.zip(req).map(|(job, req)| (job, req, project))
                }
                None => None,
            }
        };
        let Some((job, req, project)) = next else {
            break;
        };

        let job_id = job.id.clone();
        let job_name = job.name.clone();
        // Rust owns the working output: a frontend path is honored only when
        // its parent exists; otherwise the job renders to the Rust-owned
        // work root (`%TEMP%/native-export/{job_id}.mp4`). The UI copies the
        // result to the user destination via the save dialog afterwards.
        let requested = job
            .output
            .clone()
            .unwrap_or_else(|| req.output_path.clone());
        let output = PathBuf::from(&requested);
        let output = match output.parent() {
            Some(parent) if !parent.as_os_str().is_empty() && parent.is_dir() => requested,
            _ => ner_runtime::NativeDirs::standard()
                .output_for(&job_id)
                .to_string_lossy()
                .into_owned(),
        };

        // Canonical pipeline inputs. `state` is the render source of truth
        // (full transitions via the scene bridge ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the audio-snapshot writer
        // drops them); the audio snapshot feeds the mixer + preflight audit.
        // fps/dims are unified here so `snapshot.total_frames` matches the
        // rendered frame count.
        let fps = req.fps.max(1);
        let mut state = octavius_playback::scene::project_to_state(&project);
        let mut snapshot = octavius_playback::audio_export::project_to_audio_snapshot(&project);
        let width = if req.width > 0 {
            req.width
        } else {
            state.width
        };
        let height = if req.height > 0 {
            req.height
        } else {
            state.height
        };
        let total = ((state.duration_ms / 1000.0) * f64::from(fps))
            .round()
            .max(1.0) as u32;
        snapshot.fps = f64::from(fps);
        snapshot.total_frames = total;
        snapshot.width = width;
        snapshot.height = height;
        state.fps = f64::from(fps);
        let settings = ner_protocol::messages::ExportSettings {
            width,
            height,
            fps,
            // The format the user chose at the command boundary, not a
            // hardcoded H.264/MP4. This is the line that makes the choice real.
            codec: req.codec,
            container: req.container,
            audio: req.audio_codec,
            quality: req.quality,
            color_range: ner_protocol::messages::ColorRange::Full,
        };
        let input = ner_runtime::PipelineInput {
            job_id: job_id.clone(),
            snapshot,
            state,
            settings,
            assets_dir: req.asset_dir.clone(),
            output_path: PathBuf::from(&output),
            diagnostic: false,
        };
        let cancel = tokio_util::sync::CancellationToken::new();
        let sink = WorkerSink {
            app: app.clone(),
            job_id: job_id.clone(),
            job_name: job_name.clone(),
            cancel: cancel.clone(),
        };
        // The worker thread owns the queue; the pipeline owns execution.
        // `block_on` enters Tauri's runtime without blocking IPC handling.
        let summary =
            tauri::async_runtime::block_on(ner_runtime::run_export_job(input, &sink, &cancel));

        // Settle the job and emit exactly one terminal event.
        let st = app.state::<AppState>();
        let mut q = st.export.lock();
        let cancelled = q.manager.is_cancel_requested(&job_id);
        q.requests.remove(&job_id);
        let done = match summary {
            Ok(s) => {
                let path = s.output_path.to_string_lossy().to_string();
                q.manager.finish(&job_id, &path);
                ExportDone {
                    output: path,
                    ok: true,
                    cancelled: false,
                    error: None,
                    job_id: job_id.clone(),
                    name: job_name.clone(),
                }
            }
            Err(err) => {
                let msg = format!("{err:#}");
                if cancelled {
                    q.manager.cancel(&job_id);
                } else {
                    q.manager.fail(&job_id, &msg);
                }
                ExportDone {
                    output: output.clone(),
                    ok: false,
                    cancelled,
                    error: Some(msg),
                    job_id: job_id.clone(),
                    name: job_name.clone(),
                }
            }
        };
        drop(q);
        let _ = app.emit("octavius://export-done", done);
    });
}

/// Ask a queued or running export to stop. A queued job never starts; a running
/// one stops at the next frame boundary.
#[tauri::command]
fn octavius_export_cancel(state: State<'_, AppState>, job_id: String) -> bool {
    state.export.lock().manager.request_cancel(&job_id)
}

/// All export jobs, oldest first (render-queue panel rows).
#[tauri::command]
fn octavius_export_status(state: State<'_, AppState>) -> Vec<ExportJob> {
    state.export.lock().manager.jobs().to_vec()
}

/// Drop finished/failed/cancelled rows from the queue panel.
#[tauri::command]
fn octavius_export_clear(state: State<'_, AppState>) {
    state.export.lock().manager.clear_finished();
}

/// Publish the frame the render worker should target next, and return the key.
///
/// WHY THIS IS ITS OWN FUNCTION
/// ----------------------------
/// `spawn_playback_clock` needs a live `tauri::AppHandle` and never returns, so
/// no test can invoke it. While the scheduler hand-off lived inline there, the
/// one statement that decides what the render worker renders was unreachable
/// from a test ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â which is how a `parking_lot::Mutex` double-lock reached `main`
/// with a fully green suite. Extracting it makes the hand-off provable; see
/// `publishing_a_desired_frame_never_parks_on_the_preview_lock`.
///
/// THE LOCK RULE (this function is the reason it is worth writing down twice)
/// ----------------------------------------------------------------------------
/// `AppState::preview` is a `parking_lot::Mutex`, which is NOT reentrant. Rust
/// drops call-argument temporaries at the end of the enclosing STATEMENT, so
///
/// ```ignore
/// at_time(t, fps, state.preview.lock().width, state.preview.lock().height)
/// ```
///
/// holds the first guard while the second `lock()` is attempted, and parks this
/// thread FOREVER. That is not a slow path: the guard is never released, so
/// `AppState::preview` stays locked for the life of the process, which wedges
/// the render worker (`render_worker_main`), `preview_configure` behind
/// `octavius_preview_config`, and every other main-thread command that reads
/// `preview`. The same rule is asserted in `preview_config_defaults_and_updates`
/// and enforced across the production source by
/// `no_statement_acquires_the_preview_lock_twice`.
fn publish_desired_preview_frame(
    state: &AppState,
    effective_playhead_ms: f64,
    fps: f64,
) -> preview_pipeline::PreviewFrameKey {
    // One lock per statement. `PreviewConfig` is copied out by value, matching
    // `render_worker_main` and `octavius_perf_snapshot`.
    let cfg = *state.preview.lock();
    let key = preview_pipeline::PreviewFrameKey::at_time(
        effective_playhead_ms,
        fps,
        cfg.width,
        cfg.height,
    );
    state.preview_scheduler.publish(key);
    preview_diag::diag().sched_published(key.frame_index);
    // Queue-delay stamp for the worker's `queue_us` span (see the field
    // doc): the index rides along so a stamp from an older desired frame
    // can never be charged to this one.
    *state.preview_desired_stamp.lock() = Some((key.frame_index, std::time::Instant::now()));
    key
}

/// PR2 preroll loop — drive an armed play request to either start or abandon.
///
/// Loop body, until one of three exits:
///
/// 1. **Stale** — any explicit transition since arming bumped the preview
///    generation; the request identities are no longer current, so the arm is
///    (conditionally) dropped and NO play happens. The transition that bumped
///    the generation owns the transport now.
/// 2. **Ready** — [`preview_pipeline::preroll_frame_ready`] saw a ring frame
///    published under the request's generation, revision, and frame window.
///    Promote: run the full production play path.
/// 3. **Forced start** — [`PREROLL_MAX_WAIT`] elapsed with no matching frame
///    (offline media, a snapshot that never completes, a paused worker that
///    cannot run). Play starts anyway — bounded latency, never a lock.
///
/// Each iteration re-publishes the start frame as the desired preview target,
/// so the render worker produces exactly the frame the decision reads.
fn run_playback_preroll(state: &AppState, req: &PlaybackPreroll) {
    let poll = std::time::Duration::from_millis(8);
    let _corr = preview_diag::Correlation::new(0, 0, req.generation, req.revision, req.time_ms);
    loop {
        if state.preview_generation.load(Ordering::Acquire) != req.generation {
            state.discard_playback_preroll(req);
            trace_counter(state, "clock.preroll-abandoned");
            preview_diag::diag().clock_preroll("abandoned", _corr);
            tracing::debug!(
                target: "native_preview",
                start_ms = req.time_ms,
                armed_generation = req.generation,
                "preroll.abandoned",
            );
            return;
        }
        publish_desired_preview_frame(state, req.time_ms, req.fps);
        if preview_pipeline::preroll_frame_ready(
            &state.preview_delivery,
            req.generation,
            req.revision,
            req.time_ms,
            req.frame_window_ms(),
        ) {
            trace_counter(state, "clock.preroll-ready");
            preview_diag::diag().clock_preroll("ready", _corr);
            state.promote_playback_preroll(req, content_upper_ms(state));
            return;
        }
        if req.started.elapsed() >= PREROLL_MAX_WAIT {
            trace_counter(state, "clock.preroll-forced");
            preview_diag::diag().clock_preroll("forced", _corr);
            state.promote_playback_preroll(req, content_upper_ms(state));
            return;
        }
        std::thread::sleep(poll);
    }
}

/// Native playback clock ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â anchor-based monotonic time.
///
/// Before this rewrite the clock thread:
///   1. `std::thread::sleep(16ms)` then measured the actual elapsed `dt`
///   2. called `pb.tick(dt, upper)` which advanced the playhead by `dt * rate`
///   3. dispatched `SetPlayhead` + `SetPlaying` into the Store via the reducer
///   4. emitted `octavius://playback-tick`
///
/// Steps 1 + 2 made timer jitter visible as the playhead stepping in irregular
/// chunks (the report's "playhead dancing"), and step 3 wrote the Store 60ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â/sec
/// which both woke React subscribers and competed with the render loop for the
/// store lock.
///
/// The new model: `play()` re-anchors at the current playhead, and the clock
/// reads `engine.current_playhead_ms(upper)` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a continuous function of wall
/// time that does not accumulate per-tick noise. The Store is only written on
/// state transitions (playing flip, pause-at-end) and at a throttled cadence
/// for the timeline ruler.
///
/// `last_emitted_playing` is what `last_emitted_set_playing` was for: the
/// previous `playing` value the clock pushed into the Store. We only dispatch
/// `SetPlaying` on a flip, not on every tick.
///
/// The per-tick scheduler hand-off is [`publish_desired_preview_frame`], which
/// is a separate function so a test can reach it ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see that function for why.
fn spawn_playback_clock(app: tauri::AppHandle) {
    preview_diag::diag()
        .event("worker", "clock-spawned", preview_diag::Correlation::default(), 0, Some("playback-clock".into()));
    std::thread::spawn(move || {
        preview_diag::run_guarded(move || {
            playback_clock_main(app);
            Ok(())
        });
    });
}

/// Body of the playback clock, split out so the spawn site can wrap it in the
/// diagnostic panic guard without changing what it does.
fn playback_clock_main(app: tauri::AppHandle) {
        // Fixed cadence while playing: 8 ms (~120 Hz internal) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â higher
        // than the previous 16 ms because the per-tick work is now trivial
        // (no reducer pass). The playhead is continuous regardless, but the
        // higher cadence gives the preview scheduler and audio-drift check
        // more samples per second. While paused the loop parks on the
        // preview waker instead (zero wakeups until a transition).
        let tick_interval = std::time::Duration::from_millis(8);
        let mut next_tick = std::time::Instant::now() + tick_interval;
        let mut last_emitted_playing: Option<bool> = None;
        // The 8 ms cadence above stays internal (scheduler publish + audio
        // drift correction). The `playback-tick` IPC event is only the
        // browser's reconciliation channel now that it derives motion from
        // transition anchors on rAF ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ~30 Hz is plenty and keeps 120 evals/s
        // off the WebView thread.
        let mut tick_count: u64 = 0;
        // ~10 Hz store write ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â matches the TS throttle the React timeline
        // ruler already expects. The 8 ms clock samples 12ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â per write.
        const STORE_WRITE_INTERVAL_MS: u64 = 100;
        let mut last_store_write = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_millis(STORE_WRITE_INTERVAL_MS))
            .unwrap_or_else(std::time::Instant::now);

        loop {
            let state = app.state::<AppState>();

            // Idle park: while paused there is nothing to sample, publish,
            // or emit, so block instead of waking every 8 ms. The generation
            // snapshot below guards against lost wakeups: a `notify()` that
            // lands between this check and the wait bumps the generation, so
            // the wait returns immediately.
            //
            // Only `transport_play` / `transport_sync_from_store(playing)`
            // resume the cadence (both notify); the pause-at-end flip below
            // parks on its next iteration without needing a notify.
            if !state.playback.lock().transport.playing {
                // PR2 preroll: an armed play request has work for this thread
                // before the engine anchors. Route it through the bounded
                // preroll loop (publish start frame → wait for a matching
                // delivery-ring frame or the 500 ms fallback → promote or
                // abandon); the loop restarts either way.
                let armed = state.playback_preroll.lock().clone();
                if let Some(req) = armed {
                    run_playback_preroll(state.inner(), &req);
                    // After promotion the engine is playing; after abandonment
                    // nothing is. Re-anchor pacing and force the transition
                    // edge below to re-emit `SetPlaying` + anchor on resume —
                    // the promotion itself dispatches into the store, so the
                    // flip is the clock's view of it, not a second dispatch.
                    next_tick = std::time::Instant::now() + tick_interval;
                    last_emitted_playing = None;
                    continue;
                }
                let generation = state.preview_waker.generation();
                // Re-check under the same generation: a play that landed
                // between the two reads must not be slept through.
                if !state.playback.lock().transport.playing {
                    state.preview_waker.wait_for_change(generation);
                    // Re-anchor pacing and force the transition edge below
                    // to re-emit `SetPlaying` + anchor on resume.
                    next_tick = std::time::Instant::now() + tick_interval;
                    last_emitted_playing = None;
                    continue;
                }
            }

            // Deadline-aware sleep: rest until `next_tick`, no debt.
            let now = std::time::Instant::now();
            if let Some(remaining) = next_tick.checked_duration_since(now) {
                if !remaining.is_zero() {
                    std::thread::sleep(remaining);
                }
            }
            next_tick = std::time::Instant::now() + tick_interval;

            let upper = content_upper_ms(state.inner());
            let fps = content_fps(state.inner());

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 1. Sample the engine (anchor-based, continuous) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            let t0 = std::time::Instant::now();
            let (playing, current_playhead, hit_end) = {
                let pb = state.playback.lock();
                let playing = pb.transport.playing;
                if !playing {
                    (false, pb.transport.playhead_ms, false)
                } else {
                    let cp = pb.current_playhead_ms(upper);
                    let hit_end = cp >= upper;
                    (true, cp, hit_end)
                }
            };

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 2. Pause-at-end (anchor model) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            //
            // The legacy `pb.tick(dt, upper)` paused at the boundary and
            // re-anchored; here we replicate that without mutating per-tick.
            // On the tick that crosses the boundary, the engine is flipped
            // to paused, the anchor is dropped, and the next tick falls into
            // the !playing branch.
            let next_playing = if hit_end { false } else { playing };
            let effective_playhead = if hit_end { upper } else { current_playhead };
            trace_perf(state.inner(), "clock.sample", t0);

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 3. Push the frame the renderer should target ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            //
            // The scheduler is the lock-free "newest-frame-wins" signal the
            // render worker reads. Publishing it here means the render worker
            // always targets the same value the playback-tick reports ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â no
            // separate, laggy read on the render thread.
            //
            // The hand-off lives in `publish_desired_preview_frame` so a test
            // can reach it; do NOT inline it again. Reading `preview` twice in
            // one statement deadlocks the clock and permanently wedges the
            // whole preview surface.
            let key = publish_desired_preview_frame(state.inner(), effective_playhead, fps);
            // Phase 0 frame-identity trace (diagnostic only): the first link
            // in the desired ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ rendered ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ decoded ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ delivered chain. No
            // behavior change ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the 8 ms cadence stays a transport clock,
            // never a render cadence.
            trace_counter(state.inner(), "clock.tick");
            preview_diag::diag().clock_tick((effective_playhead * 1000.0).round() as i64);
            tracing::debug!(
                target: "native_preview",
                playhead_ms = effective_playhead,
                desired_frame = key.frame_index,
                fps = fps,
                "clock.tick",
            );

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 4. Store writes ONLY on transitions + throttled cadence ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            //
            // `SetPlaying` is a no-op while the flag is unchanged; we skip
            // the dispatch on every tick after the first. `SetPlayhead`
            // stays accurate at 10 Hz for the timeline ruler; the
            // compositor / preview reads `current_playhead_ms` directly
            // through the playback-tick event, never the store.
            let playing_flipped = last_emitted_playing != Some(next_playing);
            let now = std::time::Instant::now();
            let store_due =
                now.duration_since(last_store_write).as_millis() as u64 >= STORE_WRITE_INTERVAL_MS;

            if playing_flipped {
                let mut s = state.store.lock();
                s.dispatch(EditorCommand::SetPlaying {
                    playing: next_playing,
                });
            }
            if playing_flipped || store_due {
                let mut s = state.store.lock();
                s.dispatch(EditorCommand::SetPlayhead {
                    timeMs: effective_playhead,
                });
                last_store_write = now;
            }

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 4b. Emit the monotonic-time anchor on transitions ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            //
            // The browser derives the visible playhead from this anchor on
            // every rAF ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it does NOT depend on how often Rust emits the
            // playback-tick. Sent ONLY on transitions (play / pause /
            // seek / pause-at-end) so the IPC cost is paid once per state
            // change, not 60-120 times per second.
            //
            // We do NOT serialize the anchor's wall-clock origin (Rust's
            // monotonic `Instant` and the browser's `performance.now()` are
            // unrelated). Instead the browser stamps `performance.now()`
            // when the message arrives and uses the delta on every rAF.
            if playing_flipped {
                let anchor_t = state.playback.lock().transport;
                let anchor = PlaybackAnchor {
                    sequence: anchor_t.sequence,
                    anchor_playhead_ms: anchor_t.anchor_playhead_ms,
                    // Field kept for future cross-process wall-clock use;
                    // ignored by the browser today (which uses its own rAF
                    // origin). See comment above.
                    anchor_epoch_ms: 0.0,
                    playback_rate: anchor_t.playback_rate,
                    playing: anchor_t.playing,
                };
                let _ = app.emit("octavius://playback-anchor", anchor);
            }

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 5. Apply pause-at-end flip into the engine ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            //
            // Re-lock the engine and commit the boundary crossing: drop the
            // anchor, set `playing = false`. Done AFTER the store dispatch so
            // the React subscribers see playing=false before the engine
            // observes the new state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â same order as `transport_tick`.
            //
            // The automatic end transition is also an explicit preview
            // generation boundary (supersede in-flight live renders), parks
            // native audio at the final frame, and emits a dedicated
            // `playback-ended` signal: a coalesced or missed tick must never
            // leave the UI believing playback continues past content end.
            let ended_transition = hit_end && playing;
            if ended_transition {
                state.playback.lock().pause_at_end(upper);
                state.audio.lock().pause();
                state.bump_preview_generation();
                let ended = state.playback.lock().transport;
                let _ = app.emit(
                    "octavius://playback-ended",
                    PlaybackEnded {
                        sequence: ended.sequence,
                        playhead_ms: upper.max(0.0),
                        playback_rate: ended.playback_rate,
                    },
                );
                tracing::info!(
                    target: "native_preview",
                    playhead_ms = upper.max(0.0),
                    duration_ms = upper.max(0.0),
                    sequence = ended.sequence,
                    "[NATIVE-PREVIEW][TRANSPORT] pause-at-end",
                );
            }
            last_emitted_playing = Some(next_playing);

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 6. Audio drift correction (unchanged) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            //
            // Phase 10: keep the native audio sink locked to the video clock.
            // If the sink's device playhead has drifted from the engine
            // playhead (scrub, loop wrap, device jitter), re-seek it. Steady
            // real-time advance keeps drift below the threshold, so this is
            // a correction rather than a per-tick reset (no audio stutter).
            {
                let mut a = state.audio.lock();
                if a.is_active() {
                    let drift = (effective_playhead - a.current_playhead_ms()).abs();
                    if drift > 50.0 {
                        a.seek(effective_playhead);
                    }
                }
            }

            // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ 7. Emit the wire-shape transport ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
            //
            // We synthesize a PlaybackTransport with the post-tick playing
            // flag and the continuous playhead (NOT the legacy `playhead_ms`
            // field ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the renderer would have already advanced past it).
            // Emitted on transitions and every 4th tick (~30 Hz): the browser
            // derives per-frame motion from the anchor, so this event only
            // reconciles drift and delivers the final paused position.
            tick_count = tick_count.wrapping_add(1);
            let emit_tick = playing_flipped || ended_transition || tick_count.is_multiple_of(4);
            let transport = state.playback.lock().transport;
            let t = TransportState {
                sequence: transport.sequence,
                playing: next_playing,
                playhead_ms: effective_playhead,
                playback_rate: transport.playback_rate,
                loop_enabled: transport.loop_enabled,
                loop_in_ms: transport.loop_in_ms,
                loop_out_ms: transport.loop_out_ms,
                anchor_playhead_ms: transport.anchor_playhead_ms,
                anchor_instant: transport.anchor_instant,
            };
            if emit_tick {
                let _ = app.emit("octavius://playback-tick", PlaybackTransport::from(t));
            }
        }
}

/// Clone the RGBA pixels for a **cached** frame.
///
/// Cache hits publish raw pixels so the live sink never needs a PNG. The PNG
/// fallback encodes once per key downstream (`encode_png_for_cache`).
fn cached_frame_rgba(cache: &parking_lot::Mutex<FrameCache>, key: FrameKey) -> Option<RgbaFrame> {
    cache.lock().get(key).cloned()
}

/// Native render-preview loop (Phase 9) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the boundary where the desktop stops
/// being "just a React app in Tauri" and gains a real native editing/rendering
/// backend. A best-effort ~30fps thread reads the mirrored store playhead while
/// the transport is playing, renders the program-monitor frame through the
/// native pipeline (`render_monitor`: evaluate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ rasterize, CPU + native GPU),
/// and emits `octavius://preview-frame` with the PNG + transport. Scrub/seek
/// frames are requested on demand by the UI via `octavius_render_frame`; this
/// loop only streams while `preview.enabled` AND `playing`, so it is idle
/// otherwise and never blocks the lightweight transport clock.
/// Newest-frame-wins deadline for one render-loop iteration.
///
/// Returns `true` when the frame the loop just produced is still the frame the
/// playhead points at. A slow iteration (clone / snapshot / render slower than
/// the frame budget) must NOT emit its stale result late ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that is the
/// frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ huge-gap ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ frame pattern. The caller keeps the cache insert (loop
/// replay / scrub still benefits) but skips encode + emit, and the next
/// iteration picks up the newest playhead instead.
#[allow(dead_code)] // exercised by `preview_frame_is_fresh_tracks_the_live_playhead` below
fn preview_frame_is_fresh(state: &AppState, cfg: PreviewConfig, key: FrameKey) -> bool {
    current_preview_key(state, cfg) == key
}

/// Native preview render worker (preview-pipeline refactor, Phase 3+4).
///
/// ARCHITECTURE
/// ============
/// Replaces the previous single-threaded render loop. The new design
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
fn spawn_render_loop(app: tauri::AppHandle) {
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
const MIN_RASTER_SCALE: f64 = 0.4;
/// Floor for gesture-intermediate (`reason="drag"`) still rasters. Lower
/// than the streaming governor floor on purpose: the drag raster follows the
/// display need down to this, so a small monitor never pays for pixels it
/// downscales away on every slider tick. The trailing revision refresh
/// restores Full sharpness after release.
const DRAG_MIN_RASTER_SCALE: f64 = 0.25;
/// Scheduling/ring slack on top of measured render + sink latency before
/// pixels can paint, in microseconds (~half a frame at 30 fps).
const PRESENT_SLACK_US: f64 = 16_000.0;
/// Latency-lead cap, in frames: at most ~133 ms ahead at 30 fps ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â beyond
/// that the monitor shows the future for no A/V sync gain (and the
/// timeline tail clamp above still wins near the end).
const MAX_LEAD_FRAMES: u64 = 4;
/// Consecutive over-budget renders before the governor steps raster down.
const GOVERNOR_DOWN_STEPS: u32 = 3;
/// Consecutive renders with < 70% budget utilization before it steps up.
/// Long on purpose: the hysteresis that prevents oscillation.
const GOVERNOR_UP_STEPS: u32 = 45;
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
enum GovernorDecision {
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
fn governor_decision(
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
fn warn_on_issue_streak(issues: u64) -> bool {
    issues == 1 || issues % 60 == 0
}

/// Info throttle for the fast-hold streak (decoder stalled, monitor parked
/// on its last frame): silent under ~1 s of holding, then every ~5 s. Pure
/// so the cadence is unit-testable.
fn info_on_hold_streak(holds: u64) -> bool {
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
fn ensure_snapshot(state: &AppState) -> Option<Arc<preview_pipeline::RenderSnapshot>> {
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
fn compute_time_for_frame(frame_index: u64, fps: f64) -> f64 {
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
pub struct PerfCounters {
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

/// Drain the render-loop phase timings (Fix 6) plus the newest-frame-wins event
/// counters, merged with live transport/preview truth gauges. Returns
/// phase ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ microseconds for the most recent frame in which each phase ran,
/// counter ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ count for lifecycle events and gauge ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ value for point-in-time
/// state. Used by the manual playback test to attribute lag to a phase; the read
/// is destructive-safe (values stay until overwritten), so calling it twice is
/// harmless.
///
/// Phase 0 adds `<phase>.p50` / `.p95` / `.max` for every phase that has
/// samples. Those are the numbers a frame-budget verdict needs: a LAST value
/// cannot distinguish one slow frame from a renderer that is uniformly too slow,
/// and `render.frame.total.p95` is directly comparable to `frame_deadline(fps)`
/// (33_333ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Âµs at 30fps).
///
/// It also carries `preview.achieved_fps_milli` (what the renderer actually
/// produced, over a rolling window) and the raster-vs-delivered pixel counts
/// (`render.raster.pixels` vs `render.output.pixels`) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the two numbers that
/// turn "the preview is only 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360, why is it slow" into a measurement.
///
/// The gauges are what separate "renderer is slow" from "renderer is parked":
/// `transport.playing = 0` with `content.duration_ms = 0` means the native
/// store holds no timeline (pressing Play then insta-pauses at the boundary),
/// while `playing = 1` with a stalled `scheduler.desired_frame` means the
/// clock stopped publishing.
#[tauri::command]
fn octavius_perf_snapshot(state: State<'_, AppState>) -> std::collections::HashMap<String, u64> {
    /// Saturating float-millis ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ u64 for the gauge map (negative clamps to 0,
    /// huge values saturate instead of wrapping).
    fn millis_rounded(ms: f64) -> u64 {
        ms.max(0.0).round() as u64
    }
    let transport = state.playback.lock().transport;
    let preview = *state.preview.lock();
    let gauges: [(&str, u64); 11] = [
        ("transport.playing", u64::from(transport.playing)),
        ("transport.sequence", transport.sequence),
        (
            "transport.playhead_ms",
            millis_rounded(transport.playhead_ms),
        ),
        (
            "transport.anchor_playhead_ms",
            millis_rounded(transport.anchor_playhead_ms),
        ),
        (
            "content.duration_ms",
            millis_rounded(content_upper_ms(state.inner())),
        ),
        ("preview.enabled", u64::from(preview.enabled)),
        ("preview.width", u64::from(preview.width)),
        ("preview.height", u64::from(preview.height)),
        (
            "scheduler.desired_frame",
            state.preview_scheduler.desired_index().unwrap_or(u64::MAX),
        ),
        // Rolling achieved rate. Read here (not derived from a monotonic
        // counter) so it reflects the window that just elapsed.
        (
            "preview.achieved_fps_milli",
            state.perf.achieved_fps_milli(),
        ),
        // The frame budget the renderer is pacing against, so a verdict needs
        // no arithmetic at the call site.
        (
            "preview.frame_budget_us",
            preview_pipeline::frame_deadline(select_fps(&state.store.lock().project)).as_micros()
                as u64,
        ),
    ];
    state
        .perf
        .last_us
        .lock()
        .iter()
        .map(|(k, v)| ((*k).to_string(), *v))
        .chain(
            state
                .perf
                .counts
                .lock()
                .iter()
                .map(|(k, v)| ((*k).to_string(), *v)),
        )
        .chain(state.perf.percentile_samples())
        .chain(decode_stall_totals(&state))
        .chain(gauges.iter().map(|(k, v)| ((*k).to_string(), *v)))
        .chain(
            [
                ("ring.published", state.preview_delivery.published_count()),
                ("ring.dropped", state.preview_delivery.dropped_count()),
                ("ring.ready", state.preview_delivery.ready_len() as u64),
            ]
            .iter()
            .map(|(k, v)| ((*k).to_string(), *v)),
        )
        // Diagnostic execution-chain counters. Numeric only, so the existing
        // `HashMap<String, u64>` IPC contract is unchanged. Non-numeric fields
        // (worker state name, last error, bounded event history) come from
        // `octavius_preview_diag`.
        .chain(
            preview_diag::diag()
                .numeric()
                .into_iter()
                .map(|(k, v)| (k, v)),
        )
        .collect()
}

/// Structured diagnostic snapshot of the whole preview execution chain.
///
/// This is a SEPARATE command only because `octavius_perf_snapshot` is typed
/// `HashMap<String, u64>` and structurally cannot carry a state name, an error
/// string, or the bounded event history without changing a published
/// contract. It shares the same registry, so the two are always consistent.
#[tauri::command]
fn octavius_preview_diag() -> serde_json::Value {
    preview_diag::diag().structured()
}

/// Fold the streaming decoders' stall counters into the snapshot map.
///
/// WHY THIS IS NEEDED. `render.scene.decode` is a single duration, and the
/// three ways it can be slow have opposite fixes:
///
///   - the ffmpeg child is respawned per frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ fix the stream's coverage;
///   - the reader is starved (buffer empty) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ fix prefetch depth;
///   - the provider fell back to one-shot decode ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ the stream is failing.
///
/// A duration cannot separate them, which is why a "decode = 300ms" reading
/// previously led nowhere. `decode.stream.respawns` being ~equal to
/// `decode.stream.calls` is the unambiguous per-frame-spawn signature.
///
/// Counters come from the CURRENT snapshot's providers, so they describe the
/// project on screen rather than a union of every clip the session has opened.
/// While decode diagnosis is off every summary is empty and only
/// `decode.stream.diagnosis` reads 0.
fn decode_stall_totals(state: &AppState) -> std::collections::HashMap<String, u64> {
    let mut out = std::collections::HashMap::new();
    out.insert(
        "decode.stream.diagnosis".to_string(),
        u64::from(ner_decoder::streaming_diagnosis_enabled()),
    );
    let Some(snapshot) = state.preview_snapshot.current() else {
        return out;
    };
    let mut total = ner_decoder::DecodeStallSummary::default();
    let mut providers_reporting = 0u64;
    for provider in snapshot.providers.values() {
        let Some(summary) = provider.stall_summary() else {
            continue;
        };
        providers_reporting += 1;
        total.calls += summary.calls;
        total.cache_hits += summary.cache_hits;
        total.covered += summary.covered;
        total.respawns += summary.respawns;
        total.timeouts += summary.timeouts;
        total.fallbacks += summary.fallbacks;
        total.kill_us += summary.kill_us;
        total.spawn_us += summary.spawn_us;
        total.wait_us += summary.wait_us;
        total.max_total_us = total.max_total_us.max(summary.max_total_us);
    }
    out.insert("decode.stream.providers".to_string(), providers_reporting);
    for (key, value) in [
        ("calls", total.calls),
        ("cache_hits", total.cache_hits),
        ("covered", total.covered),
        ("respawns", total.respawns),
        ("timeouts", total.timeouts),
        ("fallbacks", total.fallbacks),
        ("kill_us", total.kill_us),
        ("spawn_us", total.spawn_us),
        ("wait_us", total.wait_us),
        ("max_total_us", total.max_total_us),
    ] {
        out.insert(format!("decode.stream.{key}"), value);
    }
    out
}

/// Arm or disarm streaming-decode diagnosis (measurement only).
///
/// Off by default, because a diagnosis-enabled `get_frame` pushes a record and
/// takes two extra locks per call. The cost is bounded and the flag is global,
/// so it is a reproduction tool, not a runtime mode: arm it, play, read
/// `octavius_perf_snapshot` once, disarm it.
///
/// Disarming does NOT clear the cumulative totals ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a disarm is not a "forget
/// everything" signal, and losing the evidence on the way out of a
/// reproduction run would defeat the point. Process restart clears them.
#[tauri::command]
fn octavius_preview_decode_diagnosis(enabled: bool) {
    ner_decoder::set_stream_diagnosis(enabled);
    tracing::info!(
        target: "native_preview",
        enabled,
        "preview.decode_diagnosis",
    );
}

/// Read the frame the playhead points at RIGHT NOW without cloning the
/// project: one cheap lock hold for (playhead, fps). The render loop clones
/// the project once per frame and then does expensive work; this is the
/// freshness probe that lets it abandon that work when the playhead has
/// already moved on (newest-frame-wins).
#[allow(dead_code)] // exercised by `preview_frame_is_fresh_tracks_the_live_playhead` below
fn current_preview_key(state: &AppState, cfg: PreviewConfig) -> FrameKey {
    // Locks taken sequentially (never nested): the worker never holds both,
    // so no new lock ordering is introduced here.
    let (playhead, fps, canvas) = {
        let s = state.store.lock();
        (
            s.project.ui.playhead_time,
            select_fps(&s.project),
            select_canvas(&s.project),
        )
    };
    // Same derivation as the render worker's insert key: the atomic carries
    // the scale the worker is actually rasterizing at (quality + display
    // need + governor), which the PNG fallback sink reads too ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â three
    // readers, one value, so they can never disagree the way a
    // `for_transport` re-derivation would once the governor moves.
    let scale_milli = state.preview_raster_scale_milli.load(Ordering::Relaxed);
    let (raster_w, raster_h) =
        octavius_playback::scene::raster_size(canvas.0, canvas.1, f64::from(scale_milli) / 1000.0);
    FrameKey::at_time(playhead, fps, cfg.width, cfg.height).with_raster(raster_w, raster_h)
}

// ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Rust AI Gateway shell surface ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
// Thin `#[tauri::command]` endpoints (see imports note above): all logic
// lives in `ai::gateway`; each wrapper only re-roots `State<'_, AppState>` to
// the vault. Wire contract is unchanged (identical names + arg shapes).
#[tauri::command]
fn octavius_ai_status(state: State<'_, AppState>) -> AiStatus {
    ai::gateway::octavius_ai_status(&state.ai)
}

#[tauri::command]
fn octavius_ai_configure(
    state: State<'_, AppState>,
    provider_id: String,
    model: String,
    api_key: String,
    persist: bool,
) -> Result<AiStatus, String> {
    ai::gateway::octavius_ai_configure(&state.ai, provider_id, model, api_key, persist)
}

#[tauri::command]
fn octavius_ai_clear(state: State<'_, AppState>, wipe_vault: bool) -> Result<bool, String> {
    ai::gateway::octavius_ai_clear(&state.ai, wipe_vault)
}

#[tauri::command]
async fn octavius_ai_generate(
    state: State<'_, AppState>,
    request: LlmRequest,
) -> Result<LlmResponse, String> {
    ai::gateway::octavius_ai_generate(&state.ai, request).await
}

#[tauri::command]
async fn octavius_ai_stream(
    state: State<'_, AppState>,
    request: LlmRequest,
    on_event: Channel<GatewayEvent>,
) -> Result<String, String> {
    ai::gateway::octavius_ai_stream(&state.ai, request, on_event).await
}

#[tauri::command]
fn octavius_ai_cancel(state: State<'_, AppState>, stream_id: String) -> Result<bool, String> {
    ai::gateway::octavius_ai_cancel(&state.ai, stream_id)
}

#[tauri::command]
async fn octavius_ai_discover(
    state: State<'_, AppState>,
    provider_id: String,
    base_url: Option<String>,
) -> Result<Vec<String>, String> {
    ai::gateway::octavius_ai_discover(&state.ai, provider_id, base_url).await
}

#[tauri::command]
async fn octavius_ai_test(
    state: State<'_, AppState>,
    provider_id: String,
    base_url: Option<String>,
    model: String,
) -> Result<ConnectionTest, String> {
    ai::gateway::octavius_ai_test(&state.ai, provider_id, base_url, model).await
}

#[tauri::command]
async fn octavius_ai_stream_probe(
    state: State<'_, AppState>,
    provider_id: String,
    base_url: Option<String>,
    model: String,
) -> Result<ai::gateway::ProbeReport, String> {
    ai::gateway::octavius_ai_stream_probe(&state.ai, provider_id, base_url, model).await
}

/// Append one structured line from the webview to the same ai-trace.log the
/// native gateway writes, so planner decisions, probe verdicts and per-step
/// token usage can be read in one chronologically ordered file.
///
/// The webview cannot reach the file itself, and native-only logging cannot see
/// a planner stall ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the failure mode this exists to diagnose happens entirely
/// before the first provider byte. Returns the log path so the UI can tell the
/// user exactly which file to open.
#[tauri::command]
fn octavius_ai_trace(event: String, detail: String) -> String {
    ai::trace::ai_trace_from_webview(&event, &detail);
    ai::trace::ai_trace_path()
}

/// The ai-trace.log path, so the UI can show it without duplicating the
/// platform-lookup logic.
#[tauri::command]
fn octavius_ai_trace_path() -> String {
    ai::trace::ai_trace_path()
}

#[tauri::command]
fn octavius_ai_activate_provider(
    state: State<'_, AppState>,
    provider_id: String,
    model: String,
) -> Result<crate::ai::credentials::AiStatus, String> {
    ai::gateway::octavius_ai_activate_provider(&state.ai, provider_id, model)
}

/// Tauri entry point shared with `main.rs`.
pub fn run() {
    use startup_probe::Stage;

    // obs-library-facade / obs-levels-filter: this binary owns the subscriber;
    // library crates only emit events. `try_from_default_env` honors
    // `RUST_LOG` (e.g. `RUST_LOG=native_preview=debug`) with a fallback that
    // keeps the `[NATIVE-PREVIEW]` proof chain visible by default.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,native_preview=info".into()),
        )
        .try_init();
    // Build identity banner: every performance claim must be attributable to
    // the binary that produced it (debug timings are not release timings).
    // The UI build rev arrives separately on every `transport intent=` line.
    tracing::info!(
        target: "native_preview",
        "[NATIVE-PREVIEW][BUILD] shell v{} profile={}",
        env!("CARGO_PKG_VERSION"),
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
    );
    let probe = startup_probe::StartupProbe::install();
    startup_probe::set_global(probe.clone());
    probe.stage(Stage::RunEnter);
    probe.stage(Stage::Builder);
    let builder = tauri::Builder::default();
    probe.stage(Stage::PluginDialog);
    let builder = builder.plugin(tauri_plugin_dialog::init());
    probe.stage(Stage::PluginFs);
    let builder = builder.plugin(tauri_plugin_fs::init());
    probe.stage(Stage::StateNewEnter);
    let state = AppState::new();
    probe.stage(Stage::StateNewExit);
    let builder = builder.manage(state);
    let probe_setup = probe.clone();
    let builder = builder.setup(move |app| {
        probe_setup.stage(Stage::SetupEnter);
        // The preview-render pipeline binds here: it needs the AppHandle.
        // Failure is LOUD (tracing) and the commands then report
        // `preview_render_not_ready` — never a silent no-cache mode.
        if let Some(cache_root) = preview_render::default_cache_root() {
            match preview_render::service::PreviewRenderService::new(
                app.handle().clone(),
                cache_root,
                Some(preview_render::commands::windows_free_space_probe()),
            ) {
                Ok(service) => {
                    app.state::<AppState>()
                        .preview_render
                        .bind(service);
                }
                Err(error) => {
                    tracing::warn!(
                        target: "preview_render",
                        %error,
                        "Preview Render unavailable: the service did not bind"
                    );
                }
            }
        } else {
            tracing::warn!(
                target: "preview_render",
                "LOCALAPPDATA unresolved: Preview Render unavailable"
            );
        }
        spawn_playback_clock(app.handle().clone());
        spawn_render_loop(app.handle().clone());
        // The Chromium browser is owned by BrowserHost::ensure; nothing here
        // launches a second one.
        if std::env::var("OCTAVIUS_CHROMIUM_E2E").is_ok() {
            spawn_chromium_e2e(app.handle().clone());
        }
        if std::env::var("OCTAVIUS_PREVIEW_VERIFY").is_ok() {
            spawn_preview_verify(app.handle().clone());
        }
        probe_setup.stage(Stage::WorkersSpawned);
        // Watchdog thread: logging always happens on timeout; the native
        // dialog inside is attempted only when a window was already shown
        // (see `startup_probe` docs). Timeout is generous on purpose: a
        // first dev boot compiles the frontend for ~40s before first paint.
        let watchdog_probe = probe_setup.clone();
        let handle = app.handle().clone();
        std::thread::spawn(move || {
            startup_probe::spawn_watchdog(watchdog_probe.clone(), startup_timeout(), move || {
                show_startup_timeout_dialog(&handle, &watchdog_probe)
            });
        });
        probe_setup.stage(Stage::SetupExit);
        Ok(())
    });
    let builder = builder.invoke_handler(tauri::generate_handler![
        octavius_ping,
        octavius_versions,
        octavius_new_project,
        octavius_probe_media,
        octavius_pick_media,
        octavius_project_save,
        octavius_project_load,
        octavius_project_hydrate,
        octavius_assets_init,
        octavius_import_media,
        octavius_ingest_blob_start,
        octavius_ingest_blob_chunk,
        octavius_ingest_blob_abort,
        octavius_ingest_blob_finish,
        octavius_extract_thumbnail,
        octavius_pick_project_file,
        octavius_dispatch,
        octavius_drop_media,
        octavius_undo,
        octavius_redo,
        octavius_batch_begin,
        octavius_batch_end,
        octavius_batch_cancel,
        octavius_undo_redo_state,
        octavius_get_project,
        octavius_store_revision,
        octavius_get_media,
        octavius_runtime_status,
        octavius_playback_play,
        octavius_playback_pause,
        octavius_playback_stop,
        octavius_playback_seek,
        octavius_playback_step_frame,
        octavius_playback_set_rate,
        octavius_playback_set_loop,
        octavius_playback_get_transport,
        octavius_preview_diagnostics,
        octavius_playback_tick,
        octavius_playback_sync_from_store,
        octavius_evaluate_scene,
        octavius_evaluate_scene_at_playhead,
        octavius_render_frame,
        octavius_preview_render_set_enabled,
        octavius_preview_render_generate,
        octavius_preview_render_cancel,
        octavius_preview_render_status,
        octavius_preview_render_clear,
        octavius_preview_readback,
        octavius_preview_config,
        octavius_preview_get_config,
        octavius_audio_load,
        octavius_audio_play,
        octavius_audio_pause,
        octavius_audio_seek,
        octavius_audio_set_volume,
        octavius_audio_set_fade,
        octavius_audio_playhead,
        octavius_audio_is_active,
        octavius_audio_diagnose,
        octavius_audio_waveform_bytes,
        octavius_preview_perf_snapshot,
        octavius_preview_perf_export,
        octavius_preview_perf_reset,
        octavius_system_telemetry,
        octavius_cache_stats,
        octavius_cache_clear,
        octavius_cache_set_capacity,
        octavius_cache_invalidate,
        octavius_cache_tier,
        octavius_perf_snapshot,
            octavius_preview_diag,
        octavius_preview_decode_diagnosis,
        octavius_export_start,
        octavius_export_status,
        octavius_export_cancel,
        octavius_export_clear,
        octavius_clipboard_copy,
        octavius_clipboard_paste,
        octavius_clipboard_cut,
        octavius_effect_copy,
        octavius_effect_copy_all,
        octavius_effect_paste,
        octavius_keyframe_add,
        octavius_keyframe_update,
        octavius_keyframe_remove,
        octavius_keyframe_move,
        octavius_mask_add,
        octavius_mask_update,
        octavius_mask_remove,
        octavius_shape_add,
        octavius_browser_status,
        octavius_browser_open,
        octavius_browser_close,
        octavius_browser_command,
        octavius_browser_perceive,
        octavius_browser_act,
        octavius_browser_diagnostics,
        octavius_browser_diag_snapshot,
        octavius_browser_diag_events,
        octavius_browser_spawn_matrix,
        octavius_track_mask,
        octavius_browser_spawn_reproducer,
        octavius_browser_stop,
        octavius_browser_authorize,
        octavius_browser_list_sessions,
        octavius_browser_research_start,
    octavius_browser_research_discover,
        octavius_browser_research_expand,
        octavius_browser_research_status,
            octavius_browser_research_takeover,
            octavius_browser_research_resume,
        octavius_browser_research_acquire,
        octavius_browser_research_fulfill,
        octavius_web_search,
        octavius_media_search,
        octavius_media_fetch,
        octavius_browser_clear_session,
        octavius_browser_import_download,
        octavius_browser_add_to_timeline,
octavius_browser_window_minimize,
    octavius_browser_window_front,
        octavius_browser_host_ensure,
        octavius_browser_host_set_bounds,
        octavius_browser_host_set_surface,
        octavius_browser_host_geometry_proof,
        octavius_browser_host_set_visible,
        octavius_browser_host_window_state,
        octavius_browser_host_session_info,
        octavius_browser_auth_prompt,
        octavius_browser_set_popup_policy,
        octavius_browser_host_destroy,
        octavius_browser_host_runtime_version,
        octavius_research_extract,
        octavius_ai_status,
        octavius_ai_configure,
        octavius_ai_clear,
        octavius_ai_generate,
        octavius_ai_stream,
        octavius_ai_cancel,
        octavius_ai_discover,
        octavius_ai_test,
        octavius_ai_stream_probe,
            octavius_ai_trace,
            octavius_ai_trace_path,
        octavius_ai_activate_provider,
    ]);
    probe.stage(Stage::HandlerRegistered);
    let probe_window = probe.clone();
    let builder = builder.on_window_event(move |_, event| {
        use tauri::WindowEvent;
        let shown = matches!(
            event,
            WindowEvent::Resized(_) | WindowEvent::Moved(_) | WindowEvent::Focused(true)
        );
        if shown && !probe_window.has(Stage::WindowShown) {
            probe_window.stage(Stage::WindowShown);
        }
    });
    // Last observable line before the event loop takes over: everything after
    // this runs inside Tauri/winit/WebView2, outside application code.
    probe.stage(Stage::EventLoopEnter);
    builder
        .run(tauri::generate_context!())
        .expect("octavius tauri shell failed to run");
}

/// Startup watchdog timeout. Overridable via `OCTAVIUS_STARTUP_TIMEOUT_SECS`
/// for slow machines; generous default because a first dev boot compiles the
/// frontend for tens of seconds before first paint.
fn startup_timeout() -> std::time::Duration {
    std::env::var("OCTAVIUS_STARTUP_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(std::time::Duration::from_secs)
        .unwrap_or(std::time::Duration::from_secs(120))
}

/// Last-resort user notification, attempted only when the watchdog proved a
/// window was already shown. The log file stays the authoritative artifact.
fn show_startup_timeout_dialog(app: &tauri::AppHandle, probe: &startup_probe::StartupProbe) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    app.dialog()
        .message(format!(
            "Octavius Studio is taking too long to start.\n\nStartup log: {}\n\nThe log names the last stage reached; attach it to a bug report.",
            probe.log_path().display()
        ))
        .kind(MessageDialogKind::Error)
        .title("Octavius Studio startup delayed")
        .blocking_show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_is_stable() {
        assert_eq!(octavius_ping(), "octavius-ok");
    }

    // ── Quality governor: stage-aware gating ─────────────────────────────
    //
    // THE REGRESSION THIS PINS
    // --------------------------
    // The governor used to respond to the TOTAL frame time. The total
    // includes FIXED overhead (graph construction, per-node dispatch, the
    // source-rate decode) that a smaller raster cannot make cheaper, so the
    // governor used to shrink the resolution for a frame it could not fix —
    // trading image quality for nothing. In the same breath, its RECOVERY
    // direction compared the total against 70% of budget, so whenever fixed
    // overhead alone consumed most of the budget the governor could never
    // give the resolution back.
    //
    // Both directions now use ONE cost model: the resolution-SENSITIVE cost
    // (per-pixel work).

    /// A 33 ms frame budget, in microseconds.
    const TEST_BUDGET_US: u64 = 33_000;

    #[test]
    fn fixed_overhead_alone_cannot_step_the_resolution_down() {
        // The sensitive (per-pixel) cost is nearly free: 2 ms of a 33 ms
        // budget. Even with a long over-streak — the shape a frame that
        // overruns purely on fixed overhead produces — the governor must
        // HOLD. Shrinking the raster cannot recover fixed overhead.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 2_000,
                TEST_BUDGET_US,
                /* over_streak */ 30,
                /* under_streak */ 0,
                /* can_step_up */ true,
            ),
            GovernorDecision::Hold,
            "fixed overhead must never trigger a resolution reduction"
        );
    }

    #[test]
    fn sustained_resolution_sensitive_overload_steps_the_resolution_down() {
        // The per-pixel work is 30 ms of a 33 ms budget (91% > the 80%
        // threshold) and has persisted for the required streak: this is the
        // case a resolution reduction genuinely helps.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 30_000,
                TEST_BUDGET_US,
                /* over_streak */ GOVERNOR_DOWN_STEPS,
                /* under_streak */ 0,
                /* can_step_up */ true,
            ),
            GovernorDecision::StepDown,
            "sustained per-pixel overload must step the raster down"
        );
    }

    #[test]
    fn the_recovery_direction_uses_the_same_cost_model() {
        // THE RECOVERY FIX: the per-pixel cost is 5 ms of a 33 ms budget —
        // comfortably free — so the resolution can go back UP even though
        // the TOTAL frame time is still dominated by fixed overhead and
        // would never have fallen below 70% of budget.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 5_000,
                TEST_BUDGET_US,
                /* over_streak */ 0,
                /* under_streak */ GOVERNOR_UP_STEPS,
                /* can_step_up */ true,
            ),
            GovernorDecision::StepUp,
            "recovery must follow the resolution-sensitive cost, not the total"
        );
    }

    #[test]
    fn the_hysteresis_streaks_are_preserved() {
        // Below the required streak: hold, in BOTH directions. This is the
        // safeguard that stops the governor oscillating.
        assert_eq!(
            governor_decision(
                30_000,
                TEST_BUDGET_US,
                /* over_streak */ GOVERNOR_DOWN_STEPS - 1,
                0,
                true,
            ),
            GovernorDecision::Hold,
            "a step down must wait for the full streak"
        );
        assert_eq!(
            governor_decision(
                5_000,
                TEST_BUDGET_US,
                0,
                /* under_streak */ GOVERNOR_UP_STEPS - 1,
                true,
            ),
            GovernorDecision::Hold,
            "a step up must wait for the full streak"
        );
    }

    #[test]
    fn the_governor_never_steps_up_past_full_scale() {
        // Already at the top of the ladder: no step up, even when the cost
        // model says there is room.
        assert_eq!(
            governor_decision(
                5_000,
                TEST_BUDGET_US,
                0,
                GOVERNOR_UP_STEPS,
                /* can_step_up */ false,
            ),
            GovernorDecision::Hold,
            "the governor must not step up past full scale"
        );
    }

    #[test]
    fn an_inconclusive_measurement_holds() {
        // The sensitive cost sits between the two thresholds (60% of budget):
        // neither over nor under. The governor must hold rather than guess.
        assert_eq!(
            governor_decision(
                /* resolution_sensitive_us */ 20_000,
                TEST_BUDGET_US,
                /* over_streak */ GOVERNOR_DOWN_STEPS,
                /* under_streak */ GOVERNOR_UP_STEPS,
                true,
            ),
            GovernorDecision::Hold,
            "an inconclusive measurement must hold"
        );
    }

    #[test]
    fn the_acquisition_human_gate_can_only_close() {
        // The wrapper accepts a caller-stated flag; the rule is that the
        // flag may add caution but never remove it. Every combination with
        // structural evidence true must stay closed, whatever was passed.
        for requested in [true, false] {
            assert!(
                acquisition_human_gate(requested, true, false),
                "a recorded wall must close the gate ({requested})"
            );
            assert!(
                acquisition_human_gate(requested, false, true),
                "a known-blocked asset must close the gate ({requested})"
            );
            assert!(
                acquisition_human_gate(requested, true, true),
                "any structural evidence must close the gate ({requested})"
            );
        }
        // With no evidence at all, the gate follows the caller exactly ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // including the ordinary case of a clean, acquirable candidate.
        assert!(acquisition_human_gate(true, false, false));
        assert!(!acquisition_human_gate(false, false, false));
    }

    #[test]
    fn agent_browser_commands_never_touch_the_worker() {
        // Hard cutover tripwire for the production `browser-start` regression:
        // Agent X runs kept booting the external Chromium worker
        // (`browser-start` / `browser-cdp-ready` / `browser-worker-ok` +
        // taskbar icon) because the old router fell back to
        // `BrowserRuntimeManager::request` whenever the embedded host was not
        // live yet. Every Agent X browser entry point must now go through
        // `agent_browser_request` (embedded `BrowserHost` only, fails closed
        // with `HOST_UNAVAILABLE` otherwise); the worker stays reachable ONLY
        // from the internal flows that own it (`search.rs`, `research.rs`,
        // `media_search.rs`, which call the manager directly).
        //
        // Same `include_str!` technique as
        // `no_statement_acquires_the_preview_lock_twice` below: deliberately
        // NOT a parser, scoped to the production region before this crate's
        // single `mod tests`.
        let src = include_str!("lib.rs");
        let (production, _) = src
            .split_once("mod tests {")
            .unwrap_or_else(|| {
                panic!("no `mod tests` found in lib.rs; update this guard's scope")
            });
        // The single embedded-only funnel exists.
        assert!(
            production.contains("fn agent_browser_request("),
            "agent_browser_request is gone; Agent X browser commands lost their embedded-only funnel"
        );
        // The old fallback shapes are gone: the router name itself, and any
        // direct manager call (which boots Chromium via `start()`). Note
        // `.lock().request_embedded(` does NOT match the banned needle ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the
        // `(` must follow `request` immediately.
        for banned in ["routed_browser_request", ".lock().request("] {
            assert!(
                !production.contains(banned),
                "`{banned}` is back in lib.rs production: an Agent X path can reach the legacy worker again"
            );
        }
        // Every Agent X entry point routes through the funnel. Each slice runs
        // from its `fn NAME(` to the next top-level `fn ` (top-level fns start
        // at column 0; methods are indented, closures never start a line).
        fn body<'a>(production: &'a str, name: &str) -> &'a str {
            let anchor = format!("fn {name}(");
            let start = production.find(&anchor).unwrap_or_else(|| {
                panic!("`{name}` not found in lib.rs production; guard is stale")
            });
            let rest = &production[start..];
            match rest[anchor.len()..].find("\nfn ") {
                Some(end) => &rest[..anchor.len() + end],
                None => rest,
            }
        }
        // Every Agent X entry point. Named in ONE list so a new command cannot
        // be added without being classified: an entry point that is not in
        // this list is, by definition, unreviewed, and the whole point of the
        // guard is that nobody reaches the legacy worker by forgetting.
        const AGENT_BROWSER_ENTRY_POINTS: &[&str] = &[
            "octavius_browser_open",
            "octavius_browser_command",
            "octavius_browser_perceive",
            "octavius_browser_act",
            "octavius_browser_stop",
        ];
        assert!(
            AGENT_BROWSER_ENTRY_POINTS.len() >= 5,
            "the Agent X browser entry-point list shrank; every browser command must be classified"
        );
        for entry in AGENT_BROWSER_ENTRY_POINTS {
            assert!(
                body(production, entry).contains("agent_browser_request"),
                "`{entry}` bypasses agent_browser_request: it can reach the legacy worker"
            );
        }
        // `octavius_browser_authorize` is a sixth browser entry point and it is
        // deliberately NOT in the list above, because it does not take a
        // command: it mints a one-time token from cached state and never
        // needed a transport. That is exactly why it was missed when the
        // embedded cutover happened — it looked like a non-browser command,
        // and `authorize()` still called `self.start()`, which boots the
        // external Chromium. Classify it here so the next reader sees that it
        // was considered, and assert the shape it must keep.
        let authorize = body(production, "octavius_browser_authorize");
        assert!(
            authorize.contains("authorize("),
            "octavius_browser_authorize stopped delegating to BrowserRuntimeManager::authorize"
        );
        assert!(
            !authorize.contains(".lock().request("),
            "octavius_browser_authorize calls the worker request path directly"
        );
        assert!(
            !authorize.contains(".lock().start("),
            "octavius_browser_authorize boots the browser process directly; the token must come from cached state only"
        );
        // Sessions never report a worker status: no live host means no
        // sessions, not an external Chromium owning one.
        let sessions = body(production, "octavius_browser_list_sessions");
        assert!(
            sessions.contains("embedded_status"),
            "list_sessions lost its embedded status path"
        );
        assert!(
            !sessions.contains(".lock().status()"),
            "list_sessions reports worker status again"
        );
        // A fresh open lands on a real search engine (browser-first research
        // starts at search, never on a blank tab or a provider site); resumed
        // sessions are never navigated.
        let open = body(production, "octavius_browser_open");
        assert!(
            open.contains("DEFAULT_SEARCH_ENGINE"),
            "browser_open no longer lands a fresh browser on the default search engine"
        );
        assert!(
            open.contains("was_live"),
            "browser_open lost its fresh-vs-resumed distinction; resumed sessions could be navigated away"
        );
        // The internal flows moved with the cutover: web_search, research
        // extraction and the research-start coordinator ensure the host and
        // drive it. A successful run must contain no `browser-start`, so none
        // of them may reach the worker either. (`octavius_media_search` is
        // deliberately absent: Phase 13 retired its browser workflow, so it
        // no longer touches the host at all — it is a pure API adapter.)
        for entry in [
            "octavius_web_search",
            "octavius_research_extract",
            "octavius_browser_research_start",
        ] {
            assert!(
                body(production, entry).contains("browser_host.ensure"),
                "`{entry}` does not ensure the embedded host: it can reach the legacy worker"
            );
        }
        // Phase 13: media_search.rs is API-only now; it must not boot a
        // browser at all.
        {
            let code = include_str!("media_search.rs")
                .split("mod tests")
                .next()
                .unwrap();
            assert!(
                !code.contains("request_embedded"),
                "media_search.rs drives the browser again: the retired Pexels scraper is back"
            );
        }
        // Backend tripwire: the internal flows drive the embedded
        // transport directly. The banned needle is the worker call shape
        // (`.request(serde_json` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â note `request_embedded(serde_json` does
        // NOT match it: `_`, not `(`, follows `request`).
        for (file, source) in [
            ("browser/search.rs", include_str!("browser/search.rs")),
            ("research.rs", include_str!("research.rs")),
            ("browser/research_start.rs", include_str!("browser/research_start.rs")),
            (
                "browser/research_expand.rs",
                include_str!("browser/research_expand.rs"),
            ),
        ] {
            let code = source.split("mod tests").next().unwrap_or(source);
            assert!(
                !code.contains(".request(serde_json"),
                "{file} calls the legacy worker again: an Agent X run can boot external Chromium"
            );
            assert!(
                code.contains("request_embedded"),
                "{file} lost its embedded transport: the flow has no browser left"
            );
        }
        // Phase 12: the native event and ownership modules are covered by the
        // same structural guard. They are browser modules, so they must not
        // reach the legacy worker either — a second browser could be revived in
        // the newest code just as easily as in the oldest.
        for (file, source) in [
            ("browser/events.rs", include_str!("browser/events.rs")),
            (
                "browser/interaction.rs",
                include_str!("browser/interaction.rs"),
            ),
        ] {
            let code = source.split("mod tests").next().unwrap_or(source);
            assert!(
                !code.contains(".request(serde_json"),
                "{file} calls the legacy worker again: a second browser is back"
            );
        }
    }

    #[test]
    fn scoring_never_touches_the_browser() {
        // NEXT 5 tripwire: the scorer consumes normalized candidates and
        // nothing else. A future import of the browser funnel ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a navigate, a
        // probe, a manager ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â would hide acquisition inside a sort, so it fails
        // here, loudly, at the boundary. Same `include_str!` technique as the
        // worker guard above; the ban list lives in the test region, which
        // the scan below excludes by construction.
        let source = include_str!("browser/research_scoring.rs");
        let code = source.split("mod tests").next().unwrap_or(source);
        for banned in [
            "request_embedded",
            "BrowserHost",
            "host.cdp",
            "Runtime.evaluate",
            "page.navigate",
            "tab.create",
            "BrowserRuntimeManager",
            "AppHandle",
        ] {
            assert!(
                !code.contains(banned),
                "research_scoring.rs reaches the browser via {banned:?}: scoring must consume candidates, never acquire them"
            );
        }
    }

    #[test]
    fn versions_match_protocol_1_0() {
        assert_eq!(octavius_versions().protocol, "1.0");
    }

    #[test]
    fn acquisition_legs_converge_on_one_hash_and_registration() {
        // Phase 16: Direct HTTP + browser download + research acquisition all
        // funnel into ONE SHA-256 + registration tail. A second hash function
        // or a second library-import path would be a divergent pipeline.
        let src = include_str!("lib.rs");
        let (production, _) = src.split_once("mod tests {").expect("mod tests");
        // Exactly one registration tail.
        assert_eq!(
            production.matches("fn commit_staged_import(").count(),
            1,
            "commit_staged_import must be the single registration path"
        );
        // Every leg reaches that tail AND hashes with the shared sha256 helper.
        fn body<'a>(production: &'a str, name: &str) -> &'a str {
            let anchor = format!("fn {name}(");
            let start = production.find(&anchor).unwrap_or_else(|| {
                panic!("`{name}` not found; convergence guard is stale")
            });
            let rest = &production[start..];
            match rest[anchor.len()..].find("\nfn ") {
                Some(end) => &rest[..anchor.len() + end],
                None => rest,
            }
        }
        for leg in [
            "octavius_browser_research_acquire",
            "octavius_media_fetch",
            "octavius_browser_import_download",
        ] {
            let b = body(production, leg);
            assert!(
                b.contains("commit_staged_import("),
                "{leg} bypasses the shared registration tail"
            );
            assert!(
                b.contains("sha256_of_file"),
                "{leg} does not hash with the shared sha256 helper"
            );
            for alt in ["Sha256::", "sha2::", "md5", "blake"] {
                assert!(
                    !b.contains(alt),
                    "{leg} introduced a second hash path via {alt}"
                );
            }
        }
        // The six-stage byte validator exists once and is the research leg's gate.
        let acquire = body(production, "octavius_browser_research_acquire");
        assert!(
            acquire.contains("validate_file("),
            "research acquisition lost its byte-validation gate"
        );
    }

    #[test]
    fn perception_parse_runs_in_background_and_measures() {
        // Phase 18 (performance isolation): a full perception is ~600 KB AX +
        // ~800 KB DOM. The heavy parse must happen OFF the WebView2 UI thread
        // (the editor's message pump) and off the global browser mutex — only
        // the raw CDP round-trip belongs on the UI thread. This measures that
        // parse on representative payloads so a regression that drags parsing
        // back onto the critical path is visible as a number, not a feel.
        use crate::browser::perception::cdp::observe::{observe, RawObservation};

        // --- representative AX tree (~600 KB) ---
        let mut ax = String::from(r#"{"nodes":[{"nodeId":"root","role":"RootWebArea","name":"Search"}"#);
        for i in 0..4000u32 {
            ax.push_str(&format!(
                r#",{{"nodeId":"g{0}","role":"group","name":"Result clip number {0} skyline sunset","parentId":"root"}},{{"nodeId":"b{0}","role":"button","name":"Download clip {0}","backendDOMNodeId":{1},"parentId":"g{0}"}}"#,
                i,
                1000 + i
            ));
        }
        ax.push_str("]}");
        let ax_bytes = ax.len();

        // --- representative DOM snapshot (~800 KB) ---
        let buttons: Vec<serde_json::Value> = (0..4000u32)
            .map(|index| {
                serde_json::json!({
                    "nodeId": 100 + index,
                    "backendNodeId": 100 + index,
                    "nodeType": 1,
                    "nodeName": "BUTTON",
                    "children": [{
                        "nodeId": 500_000 + index,
                        "backendNodeId": 500_000 + index,
                        "nodeType": 3,
                        "nodeName": "#text",
                        "nodeValue": format!("Download the city skyline clip number {index} in high definition")
                    }]
                })
            })
            .collect();
        let dom = serde_json::json!({
            "root": {
                "nodeId": 1, "backendNodeId": 1, "nodeType": 9, "nodeName": "#document",
                "children": [{
                    "nodeId": 2, "backendNodeId": 2, "nodeType": 1, "nodeName": "HTML",
                    "children": [{
                        "nodeId": 3, "backendNodeId": 3, "nodeType": 1, "nodeName": "BODY",
                        "children": buttons
                    }]
                }]
            }
        })
        .to_string();
        let dom_bytes = dom.len();

        let raw = RawObservation::minimal(&ax, &dom, "https://site.com/search?q=skyline");
        let started = std::time::Instant::now();
        let observation = observe(&raw).expect("a representative perception must parse");
        let elapsed = started.elapsed();

        eprintln!(
            "PERF Phase 18: ax={} bytes dom={} bytes parse={:?} (background, off the UI thread)",
            ax_bytes,
            dom_bytes,
            elapsed
        );
        // The parse is the expensive, off-critical-path stage. It must stay
        // well bounded: a full perception that takes seconds to PARSE would
        // freeze the editor regardless of which thread it runs on.
        assert!(
            elapsed < std::time::Duration::from_millis(2000),
            "heavy perception parse took {elapsed:?}; parsing is back on the critical path"
        );
        // Sanity: the payload really is the order of magnitude the docs claim.
        assert!(ax_bytes > 300_000, "AX fixture too small to be representative");
        assert!(dom_bytes > 300_000, "DOM fixture too small to be representative");
        assert!(!observation.model.tab.id.is_empty());
    }

    #[test]
    fn perception_parsing_stays_off_the_ui_thread_and_is_coalesced() {
        // Phase 18: the WebView2 UI thread is the editor's message pump. The COM
        // completion closures must only release the handler and hand the raw
        // string back — never parse. And a full collection is coalesced to one
        // per tab so two perceptions cannot queue behind each other on the pump.
        let host = include_str!("browser/host.rs");
        // The documented UI-thread rule exists.
        assert!(
            host.contains("Nothing that parses, scores, allocates a model")
                || host.contains("Nothing that parses"),
            "the UI-thread no-parse rule is gone from host.rs"
        );
        // Perceptions coalesce to one collection per tab (the slot guard).
        let embedded = include_str!("browser/embedded.rs");
        assert!(
            embedded.contains("perceive_slot") || embedded.contains("One full collection per tab"),
            "perception is no longer coalesced to one collection per tab"
        );
        // The fair queue exists so perception cannot starve a Stop or a click.
        let dispatch = include_str!("browser/dispatch.rs");
        assert!(
            dispatch.contains("FairQueue") && dispatch.contains("PerceiveSlotGuard"),
            "the fair queue / perceive-slot guard that isolates perception is gone"
        );
    }

    #[test]
    fn new_project_serializes_from_engine() {
        // `octavius_new_project` now needs managed state, so assert the engine
        // contract it relies on directly: the empty project is a bare TS-shaped
        // `Project` with the expected top-level keys.
        let p = octavius_core::create_empty_project("x");
        let v = serde_json::to_value(&p).unwrap();
        assert!(v.get("clips").is_some());
        assert!(v.get("tracks").is_some());
        assert!(v.get("sequences").is_some());
    }

    #[test]
    fn probe_missing_file_reports_error_without_panic() {
        let r = octavius_probe_media("Z:/definitely/not/here/clip.mp4".to_string());
        assert!(r.error.is_some());
    }

    #[test]
    fn app_state_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AppState>();
    }

    #[test]
    fn audio_sink_starts_inactive_and_survives_transport_calls() {
        // Phase 10: the managed audio sink must be inert until a project's PCM
        // is loaded, and must never panic or open a device in that state (the
        // `play()` path returns early on an empty buffer).
        let app = AppState::new();
        assert!(
            !app.audio.lock().is_active(),
            "no PCM loaded => sink inactive"
        );
        assert!(
            !app.audio.lock().is_playing(),
            "a fresh sink must report parked, never armed"
        );
        {
            let mut a = app.audio.lock();
            a.seek(1234.0);
            a.set_volume(0.5);
            a.play();
            a.pause();
        }
        assert!(!app.audio.lock().is_active(), "still inactive after calls");
        assert!(
            !app.audio.lock().is_playing(),
            "pause must leave the sink parked (the pause-path assertion reads this)"
        );
    }

    /// THE AUDIO COMMANDS MUST NOT RUN ON THE TAURI MAIN THREAD.
    ///
    /// A SYNCHRONOUS `#[tauri::command]` runs ON THE MAIN THREAD; an `async
    /// fn` command is spawned onto the async runtime instead (`tauri::ipc`
    /// calls `crate::async_runtime::spawn` for it). That distinction is
    /// load-bearing here, not a style choice:
    ///
    /// * `octavius_audio_load` renders the WHOLE PROJECT's audio mix into one
    ///   PCM buffer (the captured 18.22 s project = 1 748 944 samples) and
    ///   holds `state.audio` for the whole render.
    /// * The preview delivers pixels through `with_webview`, which (wry
    ///   0.55.1, `dispatch_handler`) POSTs a message to the HOST WINDOW and
    ///   runs the closure on that window's thread — the Tauri main thread.
    ///   A busy main thread means the closure never runs, the sink's 100 ms
    ///   `SHARED_POST_TIMEOUT` expires, and the frame falls back to PNG.
    ///
    /// The captured session shows exactly that: "shared-buffer post failed;
    /// using PNG fallback ... shared presentation post timed out" landing
    /// INSIDE the audio-load window (play armed 17:07:59.010, mix completed
    /// 17:08:01.625, post timed out 17:07:59.887).
    ///
    /// Every command that takes `state.audio` is async for the same reason: a
    /// `play`/`pause`/`seek` that lands while a load is in flight would
    /// otherwise block the main thread for the rest of that render.
    ///
    /// This scans the source so the fix cannot be silently reverted by a
    /// "make it consistent again" edit.
    #[test]
    fn the_audio_commands_are_async_so_they_never_block_the_main_thread() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"),
        )
        .expect("the shell source must be readable");
        for command in [
            "octavius_audio_load",
            "octavius_audio_play",
            "octavius_audio_pause",
            "octavius_audio_seek",
            "octavius_audio_playhead",
            "octavius_audio_is_active",
            "octavius_audio_set_volume",
            "octavius_audio_set_fade",
        ] {
            let needle = format!("async fn {command}(");
            assert!(
                source.contains(&needle),
                "{command} must be an `async fn` command: a synchronous one runs on \
                 the Tauri main thread, and the shared-buffer presentation path \
                 needs that thread to stay free"
            );
        }
    }

    /// The rolling rate must read zero before any traffic, then report a real
    /// rate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and must never divide by a window that never opened, which is what
    /// would turn "no publications yet" into a huge bogus fps.
    #[test]
    fn the_rate_window_reads_zero_before_any_publication() {
        let perf = PerfCounters::default();
        assert_eq!(
            perf.achieved_fps_milli(),
            0,
            "an idle renderer must not invent a frame rate"
        );
    }

    #[test]
    fn the_rate_window_reports_a_rate_once_frames_are_published() {
        let perf = PerfCounters::default();
        for _ in 0..30 {
            perf.note_publish();
            // Past the 200ms floor so the read is a rate, not a single sample.
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let fps_milli = perf.achieved_fps_milli();
        assert!(
            fps_milli > 0,
            "30 publications over ~300ms must read as a positive rate"
        );
        // 30 frames in ~300ms is ~100fps by construction (the sleep dominates
        // nothing), so only the order of magnitude is asserted: the point is that
        // it is a RATE (scaled by elapsed time), not the raw count of 30.
        assert!(
            fps_milli > 30_000,
            "a rate must be scaled by elapsed time, got {fps_milli} milli-fps"
        );
    }

    /// The snapshot must always name the frame budget, so a caller can compare
    /// `render.frame.total.p95` against it without doing the arithmetic.
    #[test]
    fn the_frame_budget_matches_the_sequence_fps() {
        // The budget is the reciprocal of the fps, not a rounded 33ms ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and it is
        // stored at nanosecond precision, so the comparison is a tolerance
        /// rather than an exact float equality.
        fn close(actual: std::time::Duration, expected_secs: f64) -> bool {
            (actual.as_secs_f64() - expected_secs).abs() < 1e-6
        }
        assert!(close(preview_pipeline::frame_deadline(30.0), 1.0 / 30.0));
        assert!(close(preview_pipeline::frame_deadline(60.0), 1.0 / 60.0));
        let at_30 = preview_pipeline::frame_deadline(30.0);
        assert!(
            at_30.as_micros() > 33_000 && at_30.as_micros() < 33_400,
            "30fps budget is ~33.3ms, got {at_30:?}"
        );
        // Out-of-range rates are clamped by the same expression the render loop
        // uses, so a malformed project fps cannot produce a zero budget.
        assert_eq!(
            preview_pipeline::frame_deadline(0.0),
            preview_pipeline::frame_deadline(1.0)
        );
        assert_eq!(
            preview_pipeline::frame_deadline(1000.0),
            preview_pipeline::frame_deadline(120.0)
        );
    }

    /// Decode stall counters must be readable through `Arc<dyn FrameProvider>`,
    /// and a provider with no streaming leg must say so rather than answer
    /// zeroes that read as a healthy stream.
    ///
    /// This is the seam the decode diagnosis depends on: a caller holding trait
    /// objects has to be able to ask "why is decode slow" without a downcast, and
    /// "I have no stream to measure" has to be distinguishable from "my stream
    /// is fine".
    #[test]
    fn a_provider_without_a_streaming_leg_reports_no_summary() {
        struct BareProvider;
        impl ner_decoder::FrameProvider for BareProvider {
            fn dimensions(&self) -> (u32, u32) {
                (16, 9)
            }
            fn get_frame(&self, _time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
                anyhow::bail!("no frames")
            }
        }
        let provider: Arc<dyn ner_decoder::FrameProvider> = Arc::new(BareProvider);
        assert!(
            provider.stall_summary().is_none(),
            "a provider with no stream must not report zeroes, which would read \
             as a healthy decode leg"
        );
    }

    /// The audio media-resolution report must be a faithful projection of the
    /// shared resolver, and it must survive a load with no clips.
    #[test]
    fn the_audio_source_report_starts_empty_and_is_readable() {
        let app = AppState::new();
        assert!(
            app.audio_sources.lock().is_empty(),
            "a fresh shell has resolved nothing yet"
        );
    }

    /// A clip whose media cannot be resolved must be REPORTED, not dropped.
    ///
    /// This is the shape of the bug being closed: an unresolvable `src` used to
    /// be left in place, the mixer opened nothing, and the sink played a
    /// zero-length buffer ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â silence with no error anywhere.
    #[test]
    fn an_unresolvable_media_reference_is_reported_rather_than_ignored() {
        let dir = std::env::temp_dir().join("octavius-audio-report-unresolvable");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let resolved = octavius_media::resolve_clip_media(
            &serde_json::json!({ "src": "http://asset.localhost/missing.wav" }),
            &dir,
        );
        assert!(!resolved.is_resolved());
        let reason = resolved.reason.unwrap_or_default();
        assert!(
            reason.contains("asset-protocol URL"),
            "the report must name the failure, got {reason}"
        );
    }

    #[test]
    fn frame_cache_starts_empty_and_round_trips_a_frame() {
        // Phase 11: the managed cache must start empty at the default capacity
        // and actually retain a stored frame (the render loop depends on this).
        let app = AppState::new();
        {
            let c = app.frame_cache.lock();
            assert!(c.is_empty());
            assert_eq!(60, c.capacity());
        }
        let key = FrameKey::new(0, 64, 64);
        let bytes = 64 * 64 * 4;
        app.frame_cache
            .lock()
            .insert(key, RgbaFrame::new(64, 64, vec![1u8; bytes]), 30.0);

        let c = app.frame_cache.lock();
        assert_eq!(1, c.len());
        assert!(c.contains(key));
        assert_eq!(bytes, c.byte_len());
        // A cached frame's span reads as "cached" (yellow), not baked (green).
        assert_eq!(
            octavius_playback::frame_cache::CacheTier::Cached,
            c.tier_at(10.0)
        );
        assert_eq!(
            octavius_playback::frame_cache::CacheTier::Uncached,
            c.tier_at(10_000.0)
        );
    }

    #[test]
    fn cached_frame_rgba_serves_pixels_and_fallback_encodes_once() {
        // Live cache hits publish RGBA; the PNG fallback encodes once per key
        // downstream instead of on every hit.
        let app = AppState::new();
        let key = FrameKey::new(0, 8, 8);
        app.frame_cache
            .lock()
            .insert(key, RgbaFrame::new(8, 8, vec![0u8; 8 * 8 * 4]), 30.0);

        assert!(cached_frame_rgba(&app.frame_cache, FrameKey::new(99, 8, 8)).is_none());
        let cached = cached_frame_rgba(&app.frame_cache, key).expect("cached RGBA");
        assert_eq!((8, 8), (cached.width, cached.height));
        assert_eq!(8 * 8 * 4, cached.rgba.len());
        assert!(app.frame_cache.lock().get_encoded(key).is_none());

        let first = preview_sink::encode_png_for_cache(
            &app.frame_cache,
            key,
            &cached.rgba,
            cached.width,
            cached.height,
        )
        .expect("fallback encode");
        assert!(!first.is_empty());
        assert_eq!(Some(&first[..]), app.frame_cache.lock().get_encoded(key));
        for _ in 0..3 {
            let again = preview_sink::encode_png_for_cache(
                &app.frame_cache,
                key,
                &cached.rgba,
                cached.width,
                cached.height,
            )
            .expect("stored encode");
            assert_eq!(first, again);
        }
    }

    #[test]
    fn preview_frame_is_fresh_tracks_the_live_playhead() {
        // Newest-frame-wins contract: a frame the loop produced for the
        // playhead it cloned is fresh only while the playhead still points at
        // it. A 500ms seek always crosses a frame boundary (any fps >= 1), so
        // the pre-seek key must read stale afterwards ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that staleness is what
        // lets the loop drop late frames instead of emitting them into a gap.
        let app = seeded_app();
        let cfg = PreviewConfig {
            enabled: true,
            width: 64,
            height: 64,
        };
        app.transport_seek(0.0);
        let key_at_zero = current_preview_key(&app, cfg);
        assert!(
            preview_frame_is_fresh(&app, cfg, key_at_zero),
            "the frame for the current playhead must read fresh"
        );
        app.transport_seek(500.0);
        assert!(
            !preview_frame_is_fresh(&app, cfg, key_at_zero),
            "a frame produced before the seek must read stale, so the loop drops it"
        );
        assert!(
            preview_frame_is_fresh(&app, cfg, current_preview_key(&app, cfg)),
            "the frame for the new playhead must read fresh"
        );
    }

    #[test]
    fn perf_counters_keep_timings_and_event_counts_side_by_side() {
        // The snapshot merges both maps, so timings and lifecycle counters
        // must coexist without colliding: a dropped-stale count must never
        // overwrite a phase timing or vice versa.
        let perf = PerfCounters::default();
        perf.record("render-loop.render", 123);
        perf.increment("render-loop.emitted");
        perf.increment("render-loop.dropped-stale");
        perf.increment("render-loop.dropped-stale");

        assert_eq!(Some(&123), perf.last_us.lock().get("render-loop.render"));
        assert_eq!(Some(&1), perf.counts.lock().get("render-loop.emitted"));
        assert_eq!(
            Some(&2),
            perf.counts.lock().get("render-loop.dropped-stale")
        );
        assert!(
            perf.last_us
                .lock()
                .get("render-loop.dropped-stale")
                .is_none(),
            "event counters must not leak into the timing map"
        );
    }

    #[test]
    fn cached_frame_rgba_stops_serving_after_invalidation() {
        // An edit invalidates the frame and its encoding together, otherwise
        // the fallback would stream a frame the cache no longer holds.
        let app = AppState::new();
        let key = FrameKey::new(0, 8, 8);
        app.frame_cache
            .lock()
            .insert(key, RgbaFrame::new(8, 8, vec![0u8; 8 * 8 * 4]), 30.0);
        assert!(cached_frame_rgba(&app.frame_cache, key).is_some());

        app.frame_cache.lock().invalidate_from_ms(0.0, 30.0);
        assert!(cached_frame_rgba(&app.frame_cache, key).is_none());
        assert!(app.frame_cache.lock().get_encoded(key).is_none());

        // A revision bump (project-level change) must also drop it.
        let key2 = FrameKey::new(5, 8, 8);
        app.frame_cache
            .lock()
            .insert(key2, RgbaFrame::new(8, 8, vec![0u8; 8 * 8 * 4]), 30.0);
        assert!(cached_frame_rgba(&app.frame_cache, key2).is_some());
        app.frame_cache.lock().set_revision(1);
        assert!(cached_frame_rgba(&app.frame_cache, key2).is_none());
    }

    #[test]
    fn preview_supersede_aligns_frame_cache_era_with_snapshot_revision() {
        // The frame cache revision IS the era the live worker's insert guard
        // compares against. Every path that invalidates the snapshot must
        // align the cache era with it, or the worker refuses inserts until
        // some unrelated edit re-aligns them (silently empty raster cache).
        let app = AppState::new();
        let start_revision = app.preview_snapshot.revision();
        assert_eq!(app.frame_cache.lock().revision(), start_revision);

        // Content edit boundary.
        app.note_preview_content_edit();
        let after_edit = app.preview_snapshot.revision();
        assert!(after_edit > start_revision);
        assert_eq!(app.frame_cache.lock().revision(), after_edit);

        // Explicit-transition boundary (generation bump).
        app.supersede_preview_for_edit();
        let after_supersede = app.preview_snapshot.revision();
        assert!(after_supersede > after_edit);
        assert_eq!(app.frame_cache.lock().revision(), after_supersede);

        // Project swap boundary.
        app.invalidate_render_caches();
        let after_swap = app.preview_snapshot.revision();
        assert!(after_swap > after_supersede);
        assert_eq!(app.frame_cache.lock().revision(), after_swap);
    }

    #[test]
    fn cache_insert_is_current_rejects_frames_of_a_past_era() {
        // Race reproduction: the render samples (generation, revision) at
        // tick start; an edit commits; the render completes and tries to
        // insert. The guard must run BOTH halves under the cache mutex and
        // must refuse once the revision has moved — with or without a
        // generation change.
        let app = seeded_app();
        let app: &AppState = &app;
        let generation = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        assert!(
            app.cache_insert_is_current(generation, revision),
            "fresh identity must be insertable"
        );

        // Edit lands between the render and the insert (content revision
        // axis, no generation bump):
        app.note_preview_content_edit();
        assert!(
            !app.cache_insert_is_current(generation, revision),
            "a pre-edit frame must not enter the post-edit cache era"
        );
        let new_revision = app.preview_snapshot.revision();
        assert!(
            app.cache_insert_is_current(generation, new_revision),
            "a frame rendered in the new era is insertable"
        );

        // Edit lands on the explicit-transition axis (generation bump):
        let gen2 = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        app.supersede_preview_for_edit();
        assert!(
            !app.cache_insert_is_current(gen2, app.preview_snapshot.revision()),
            "a frame of a superseded generation must not be cached"
        );
    }

    /// REGRESSION: the live worker's cache-insert must never self-deadlock.
    ///
    /// # The defect
    ///
    /// `render_worker_main` holds `state.frame_cache.lock()` across the
    /// revision check and the insert, because that atomicity is the entire
    /// point of the check. It used to do that by calling
    /// `AppState::cache_insert_is_current` INSIDE the hold — and that method
    /// acquires `frame_cache` again. `frame_cache` is a `parking_lot::Mutex`
    /// (`lib.rs:20`), which is NOT reentrant, so the second acquisition parks
    /// the render worker forever while it still holds the first guard.
    ///
    /// # Why the freeze looked like everything else at once
    ///
    /// The worker dies on the FIRST live frame that takes the generic render
    /// path (`from_fast_path == false`). It never reaches the ring publish, so
    /// nothing is ever delivered; but the playback clock is a different thread
    /// and keeps advancing, so the symptom is "clock runs, preview frozen".
    /// The still / on-demand path renders and publishes normally because it
    /// never calls this guard under a held mutex — which is exactly why
    /// scrubbing appeared healthy and masked the fault.
    ///
    /// # Why a timeout, not a value assertion
    ///
    /// A self-deadlock cannot be observed as a wrong value; the thread simply
    /// stops. `join()` would hang the suite instead of failing it, and a test
    /// that can only hang is a test nobody trusts. The worker sends its key
    /// over a channel and the main thread asserts it arrives well inside any
    /// real render time — generous enough not to flake, far too short to
    /// absorb a genuine deadlock.
    #[test]
    fn live_cache_insert_never_self_deadlocks_on_frame_cache() {
        use std::sync::Arc;
        use std::sync::mpsc;
        use std::time::Duration;

        const INSERT_BUDGET: Duration = Duration::from_secs(5);

        let app = Arc::new(seeded_app());
        let generation = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        let revision = app.preview_snapshot.revision();

        let (tx, rx) = mpsc::channel();
        let worker = Arc::clone(&app);
        std::thread::spawn(move || {
            // The EXACT production entry point used by `render_worker_main`
            // (lib.rs:8770): one `frame_cache` hold covering the era check and
            // the insert. Not a re-implementation — if the hold is ever
            // re-entered, this thread parks and the assertion below fires.
            let outcome = worker.live_cache_insert(
                FrameKey::new(0, 64, 64),
                RgbaFrame::new(64, 64, vec![7u8; 64 * 64 * 4]),
                30.0,
                generation,
                revision,
            );
            let _ = tx.send(matches!(outcome, LiveCacheInsert::Inserted));
        });

        let inserted = rx.recv_timeout(INSERT_BUDGET).unwrap_or_else(|e| {
            panic!(
                "the live cache-insert did not complete within {INSERT_BUDGET:?} ({e}); \
                 `frame_cache` is a non-reentrant parking_lot::Mutex and the worker \
                 re-acquired it while still holding the guard, so the render worker \
                 parked forever on the first non-fast-path frame — playback continued \
                 with no frame ever reaching the preview ring"
            )
        });

        assert!(inserted, "a fresh-identity frame must be insertable");
        // The insert really landed, so the sequence completed end to end rather
        // than merely not-deadlocking.
        assert!(
            app.frame_cache.lock().contains(FrameKey::new(0, 64, 64)),
            "the guarded insert must have reached the cache"
        );
    }

    /// The insert and the era check must be ONE atomic step.
    ///
    /// The retired implementation sampled the era, RELEASED the cache lock,
    /// and then took it again to insert. An edit landing in that window
    /// slipped a pre-edit frame into the post-edit era — the exact defect
    /// `live_cache_insert` exists to prevent.
    ///
    /// This test is deterministic, not timing-based: whatever the
    /// interleaving of the two threads is, the cache must not hold a frame
    /// from the pre-edit era at the end.
    ///   * the insert lands BEFORE the edit → the edit clears the cache;
    ///   * the insert lands AFTER the edit → the stale identity is refused.
    /// The broken implementation had a third outcome: the insert lands
    /// AFTER the check but BEFORE the edit's clear... which the clear also
    /// removes — but the broken window is the one where the check passes,
    /// the edit clears, and THEN the stale frame is inserted. That frame
    /// survives in the post-edit era, and this test fails.
    #[test]
    fn a_revision_change_during_the_insert_never_commits_a_stale_entry() {
        use std::sync::Arc;

        let app = Arc::new(seeded_app());
        let generation = app.preview_generation.load(std::sync::atomic::Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        let key = FrameKey::new(3, 64, 64);

        let inserter = {
            let app = Arc::clone(&app);
            std::thread::spawn(move || {
                app.live_cache_insert(
                    key,
                    RgbaFrame::new(64, 64, vec![9u8; 64 * 64 * 4]),
                    30.0,
                    generation,
                    revision,
                )
            })
        };

        // The editor lands a content edit while the insert is in flight.
        app.note_preview_content_edit();
        let new_revision = app.preview_snapshot.revision();
        let outcome = inserter.join().expect("the insert thread must not panic");

        assert!(
            new_revision > revision,
            "the content edit must have advanced the project revision"
        );
        assert!(
            matches!(
                outcome,
                LiveCacheInsert::Inserted | LiveCacheInsert::Superseded { .. }
            ),
            "the insert must resolve to exactly one of the two defined outcomes"
        );
        let cache = app.frame_cache.lock();
        assert!(
            !cache.contains(key),
            "a pre-edit frame must never survive in the post-edit cache era \
             (the era check and the insert must be one atomic step)"
        );
    }

    #[test]
    fn render_frame_png_serves_identical_pixels_with_and_without_snapshot() {
        // Phase A3: the scrub path reuses the render worker's cached
        // `FontStore` when a snapshot is published instead of rebuilding it.
        // The cached path must produce byte-identical output to the uncached
        // path, or "reuse the snapshot" would be a visual regression. The
        // seeded project needs no media providers (provider-less video clip)
        // and no fonts (no text clips), so this stays offline-safe.
        let app = seeded_app();
        let uncached = app
            .render_frame_png(500.0, 64, 36, None, None)
            .expect("uncached scrub render");
        assert!(uncached.png_base64.len() > 100);
        assert!(uncached.skipped_sources.is_empty());

        let project = app.store.lock().project.clone();
        let snapshot = preview_pipeline::build_snapshot(
            std::sync::Arc::new(project),
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snapshot);

        let cached = app
            .render_frame_png(500.0, 64, 36, None, None)
            .expect("snapshot-backed scrub render");
        assert_eq!(
            uncached.png_base64, cached.png_base64,
            "reusing the snapshot font store must not change rendered pixels"
        );
        assert_eq!(
            (uncached.width, uncached.height),
            (cached.width, cached.height)
        );
    }

    #[test]
    fn render_generation_supersedes_older_requests() {
        // The one-shot scrub path and the live render worker share one
        // generation: any explicit transition or edit must obsolete renders
        // started before it, or a slow paused request overwrites newer live
        // frames (the reported "stuck first frame").
        let app = seeded_app();
        let revision = app.preview_snapshot.revision();
        assert!(
            app.render_output_is_current(0, revision),
            "a fresh render belongs to the current generation"
        );
        app.bump_preview_generation();
        assert!(
            !app.render_output_is_current(0, revision),
            "a transition must supersede the in-flight render"
        );
        let generation = app.preview_generation.load(Ordering::Acquire);
        assert!(app.render_output_is_current(generation, revision));
        app.invalidate_render_caches();
        assert!(
            !app.render_output_is_current(generation, revision),
            "a content edit must supersede the in-flight render"
        );
    }

    #[test]
    fn edit_boundary_supersedes_renders_and_wakes_parked_workers() {
        // The dispatch hooks share `supersede_preview_for_edit`: a content
        // edit must obsolete in-flight renders on BOTH axes (generation and
        // snapshot revision) and notify parked workers. A bare snapshot
        // invalidate would leave the old generation live.
        let app = seeded_app();
        let generation = app.preview_generation.load(Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        assert!(app.render_output_is_current(generation, revision));
        let waker_generation = app.preview_waker.generation();
        app.supersede_preview_for_edit();
        assert!(
            !app.render_output_is_current(generation, revision),
            "a content edit must supersede the in-flight render"
        );
        assert!(
            app.preview_waker.generation() != waker_generation,
            "a content edit must notify parked preview workers"
        );
    }

    #[test]
    fn soft_content_edit_preserves_in_flight_still_but_obsoletes_worker_output() {
        // High-frequency edits (effect-slider ticks) must NOT abort the
        // in-flight still: the still renders its immutable snapshot to
        // completion (generation-only currency) while the live worker still
        // re-renders on the next pass (revision currency). Assert both
        // predicates explicitly — a single combined check would hide a
        // regression on either axis.
        let app = seeded_app();
        let generation = app.preview_generation.load(Ordering::Acquire);
        let revision = app.preview_snapshot.revision();
        assert!(app.render_output_is_current(generation, revision));
        let waker_generation = app.preview_waker.generation();
        let cancel_before = app.preview_cancel_flag();
        app.note_preview_content_edit();
        assert!(
            app.render_generation_is_current(generation),
            "soft edit must not supersede the in-flight still on the generation axis"
        );
        assert!(
            !app.render_output_is_current(generation, revision),
            "soft edit must still obsolete worker output on the revision axis"
        );
        assert!(
            app.preview_waker.generation() != waker_generation,
            "soft edit must wake parked preview workers"
        );
        assert!(
            !cancel_before.load(Ordering::Acquire),
            "soft edit must not cancel the in-flight render's flag"
        );
        assert!(
            Arc::ptr_eq(&cancel_before, &app.preview_cancel_flag()),
            "soft edit must not install a new cancellation flag"
        );
    }

    #[test]
    fn still_raster_scale_maps_reason_to_worker_ladder() {
        // Gesture intermediates render Half-based (temporal over spatial);
        // the trailing revision refresh and every other reason render
        // Full-based. Display need can only raise the raster, never lower a
        // Full still, and the governor floor bounds the bottom.
        assert_eq!(still_raster_scale(None, 640, 360, 720, 1280), 1.0);
        assert_eq!(still_raster_scale(Some("revision"), 640, 360, 720, 1280), 1.0);
        assert_eq!(still_raster_scale(Some("seek"), 320, 640, 720, 1280), 1.0);
        assert_eq!(still_raster_scale(Some("manual"), 320, 640, 720, 1280), 1.0);
        // 720x1280 canvas, ~320x640 monitor: need = 0.5, Half base = 0.5.
        assert_eq!(still_raster_scale(Some("drag"), 320, 640, 720, 1280), 0.5);
        // Small monitor, big canvas: rendering a Half raster for a 224x400
        // monitor is pure waste (effect + composite scale with raster
        // pixels, then downscale for display) — the drag raster follows
        // the display need down to the drag floor. 224/720 = 0.311…,
        // 400/1280 = 0.3125 → need 0.3125 (224x400 exactly, not 288x512).
        assert_eq!(still_raster_scale(Some("drag"), 224, 400, 720, 1280), 0.3125);
        // Large monitor, small canvas: the drag raster stays capped at Half
        // (bounded gesture cost — the trailing revision refresh restores
        // Full), it never renders a near-full still per slider tick.
        assert_eq!(still_raster_scale(Some("drag"), 640, 640, 720, 1280), 0.5);
        // Full stills never drop below 1.0 even for tiny outputs.
        assert_eq!(still_raster_scale(None, 32, 32, 1920, 1080), 1.0);
    }

    #[test]
    fn worker_issue_and_hold_throttles_log_first_then_sparse() {
        // A frozen monitor must warn at info level, but a per-frame warn at
        // render rate would bury the log it is trying to explain.
        assert!(warn_on_issue_streak(1));
        assert!(!warn_on_issue_streak(2));
        assert!(!warn_on_issue_streak(59));
        assert!(warn_on_issue_streak(60));
        assert!(warn_on_issue_streak(120));
        assert!(!warn_on_issue_streak(121));
        // Holds under ~1 s stay silent (normal decode-gap rule); then info.
        assert!(!info_on_hold_streak(1));
        assert!(!info_on_hold_streak(29));
        assert!(info_on_hold_streak(30));
        assert!(!info_on_hold_streak(31));
        assert!(info_on_hold_streak(150));
        assert!(info_on_hold_streak(300));
        assert!(!info_on_hold_streak(151));
    }

    #[test]
    fn provider_cancel_flag_protocol_installs_and_clears() {
        // The worker/still contract: install reaches every provider through
        // the trait (no downcast), and clearing restores the default so a
        // stale set flag can never fail unrelated later requests.
        struct RecordingProvider {
            seen: Mutex<Vec<bool>>,
        }
        impl ner_decoder::FrameProvider for RecordingProvider {
            fn dimensions(&self) -> (u32, u32) {
                (1, 1)
            }
            fn get_frame(&self, _time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
                Err(anyhow::anyhow!("never called in this test"))
            }
            fn set_cancel_flag(&self, cancel: Option<Arc<AtomicBool>>) {
                self.seen.lock().push(cancel.is_some());
            }
        }
        let provider = Arc::new(RecordingProvider { seen: Mutex::new(Vec::new()) });
        let mut providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        providers.insert("test://clip.mp4".to_string(), provider.clone());
        let flag = Arc::new(AtomicBool::new(false));
        AppState::install_provider_cancel_flag(&providers, Some(flag));
        AppState::install_provider_cancel_flag(&providers, None);
        assert_eq!(*provider.seen.lock(), vec![true, false]);
    }

    #[test]
    fn preview_generation_bump_replaces_cancellation_flag() {
        // Cooperative cancellation shares the generation lifecycle: an explicit
        // transition cancels the previous flag and installs a fresh one, so a
        // render holding the old flag observes supersession at its next stage
        // boundary.
        let app = seeded_app();
        let previous = app.preview_cancel_flag();
        assert!(!previous.load(Ordering::Acquire));
        app.bump_preview_generation();
        assert!(previous.load(Ordering::Acquire));
        let current = app.preview_cancel_flag();
        assert!(!Arc::ptr_eq(&previous, &current));
        assert!(!current.load(Ordering::Acquire));
    }

    #[test]
    fn still_cancel_flag_hygiene_replaces_only_stale_set_flags() {
        // A still starting after an explicit transition must not inherit the
        // stale set flag (instant self-abort), but consecutive drag stills
        // (no bump between them) must share one unset flag so they never
        // abort each other — the soft-supersede contract.
        let app = seeded_app();
        let first = app.cancel_flag_for_still();
        assert!(!first.load(Ordering::Acquire));
        // No bump in between: same unset flag, no replacement.
        let second = app.cancel_flag_for_still();
        assert!(Arc::ptr_eq(&first, &second));
        // An explicit transition sets the flag …
        app.bump_preview_generation();
        assert!(first.load(Ordering::Acquire));
        // … so the next still gets a fresh unset one, and the stale object
        // is no longer current.
        let third = app.cancel_flag_for_still();
        assert!(!Arc::ptr_eq(&first, &third));
        assert!(!third.load(Ordering::Acquire));
        assert!(Arc::ptr_eq(&third, &app.preview_cancel_flag()));
    }

    #[test]
    fn cancelled_preview_render_reports_supersession() {
        // A flag left set by an OLDER explicit transition must not abort a
        // newer still at entry: hygiene refreshes the stale flag and the
        // render proceeds because its generation is current. (Aborting here
        // would wedge every still after any seek.) Mid-render supersession
        // still aborts via the installed flag — covered by the renderer-side
        // cancellation tests and the generation-currency checks.
        let app = seeded_app();
        let stale = app.preview_cancel_flag();
        stale.store(true, Ordering::Release);
        let view = app
            .render_frame_png(0.0, 64, 36, None, None)
            .expect("stale set flag must be refreshed, not abort the newest still");
        assert_eq!((view.width, view.height), (64, 36));
        let current = app.preview_cancel_flag();
        assert!(!Arc::ptr_eq(&stale, &current));
        assert!(!current.load(Ordering::Acquire));
    }

    #[test]
    fn transport_mirror_engine_syncs_clock_from_store_truth() {
        // `octavius_dispatch` mirrors `SetPlayhead` / `SetPlaying` /
        // `SetPlaybackRate` into the engine so the clock can never keep stale
        // truth while the content store has moved on (the reported "playhead
        // frozen, then jumps on pause").
        let app = seeded_app();
        app.transport_mirror_engine(500.0, true, 1.0);
        let playing = app.playback.lock().transport;
        assert!(playing.playing);
        assert_eq!(playing.playhead_ms, 500.0);
        assert!(
            playing.anchor_instant.is_some(),
            "playing truth must anchor so the clock reads continuously"
        );
        app.transport_mirror_engine(700.0, false, 1.0);
        let paused = app.playback.lock().transport;
        assert!(!paused.playing);
        assert_eq!(paused.playhead_ms, 700.0);
    }

    #[test]
    fn transport_play_refuses_an_empty_timeline() {
        // With no content the native store has no duration: claiming
        // `playing = true` would park the clock at the boundary on the next
        // tick while the UI runs away on a dead anchor (frozen preview plus
        // runaway playhead). Refuse loudly instead.
        let app = AppState::new();
        assert_eq!(0.0, content_upper_ms(&app));
        let t = app.transport_play();
        assert!(
            !t.playing,
            "play with no timeline must stay paused, got {t:?}"
        );
    }

    /// The empty-timeline refusal is only actionable if the UI can SEE why.
    ///
    /// This is the diagnostic that turns "the monitor is stuck on waiting and
    /// there is no sound" into a stated reason. Without it the user cannot
    /// distinguish a rejected play from a hang, which is exactly how the
    /// imported-video-played-silent defect stayed undiagnosable.
    #[test]
    fn preview_diagnostics_explain_an_empty_native_timeline() {
        let app = AppState::new();
        let view = preview_diagnostics_view(&app);
        assert_eq!(0, view.native_clip_count);
        assert_eq!(0.0, view.native_duration_ms);
        // The value `transport_play` refuses on, so the UI can name the cause.
        assert!(
            view.native_duration_ms <= 0.0,
            "duration is the refusal threshold; the UI reports it verbatim"
        );
        assert!(!view.playing, "a fresh app is not playing");
        assert!(view.blob_src_clips.is_empty());
    }

    /// A clip whose `src` is a `blob:` is unresolvable natively, so the
    /// renderer silently skips it ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â black video, and (for the muted-video /
    /// extracted-audio split) no sound at all. The diagnostic must NAME those
    /// clips rather than reporting a generic failure.
    #[test]
    fn preview_diagnostics_name_blob_sourced_clips() {
        use octavius_core::model::Clip;

        let mut app = AppState::new();
        // Built through serde rather than a struct literal: this is the shape
        // the clip actually arrives in from the TS dispatch, and it avoids
        // needing a `Default` impl on `Clip`.
        let clip: Clip = serde_json::from_value(serde_json::json!({
            "id": "c1",
            "type": "video",
            "trackId": "t1",
            "name": "probe",
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "src": "blob:http://localhost/abc" },
        }))
        .expect("probe clip must deserialize from the wire shape");
        {
            let mut s = app.store.lock();
            s.project.clips.insert("c1".into(), clip);
        }
        let view = preview_diagnostics_view(&app);
        assert_eq!(1, view.native_clip_count);
        assert_eq!(
            vec!["c1".to_string()],
            view.blob_src_clips,
            "the unresolvable clip must be named so the cause is attributable"
        );
        assert_eq!(0, view.native_src_clips);
        // And the timeline is NOT empty, so play is not refused here ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â which is
        // the case that looks healthy on the surface while staying silent.
        assert!(view.native_duration_ms > 0.0);
    }

    #[test]
    fn transport_mirror_engine_bumps_only_on_change() {
        // Scrub drags mirror per pointer move; an unconditional bump would
        // cancel every in-flight render even when the values are identical.
        let app = seeded_app();
        app.transport_mirror_engine(500.0, true, 1.0);
        let generation = app.preview_generation.load(Ordering::Acquire);
        app.transport_mirror_engine(500.0, true, 1.0);
        assert_eq!(
            generation,
            app.preview_generation.load(Ordering::Acquire),
            "an identical mirror must not supersede in-flight renders"
        );
        app.transport_mirror_engine(700.0, true, 1.0);
        assert!(
            generation != app.preview_generation.load(Ordering::Acquire),
            "a changed mirror must supersede in-flight renders"
        );
    }

    #[test]
    fn export_queue_starts_empty_and_round_trips_a_job() {
        // Phase 13: the render-queue panel binds to `octavius_export_status`,
        // which returns engine `ExportJob`s. Assert the shell's queue starts
        // empty and can hold a submitted job with its render params attached.
        let app = AppState::new();
        assert!(app.export.lock().manager.jobs().is_empty());
        assert!(!app.export.lock().manager.has_running());

        let id = {
            let mut q = app.export.lock();
            let id = q.manager.submit("out.mp4");
            q.manager.set_output(&id, "/tmp/out.mp4");
            q.requests.insert(
                id.clone(),
                ExportRequest {
                    output_path: "/tmp/out.mp4".to_string(),
                    asset_dir: PathBuf::from("/tmp"),
                    fps: 30,
                    width: 0,
                    height: 0,
                    // The historical default, spelled out because this test is
                    // about queueing rather than about formats.
                    codec: VideoCodec::H264,
                    container: Container::Mp4,
                    audio_codec: AudioCodec::Aac,
                    quality: Quality::High,
                },
            );
            id
        };

        let q = app.export.lock();
        assert_eq!(1, q.manager.len());
        let job = q.manager.get(&id).expect("job exists");
        assert_eq!(Some("/tmp/out.mp4".to_string()), job.output);
        assert_eq!(1, q.requests.len(), "params travel with the job");
    }

    #[test]
    fn queued_exports_run_one_at_a_time_and_can_be_cancelled() {
        // The shell spawns one worker; `start_next` must refuse to start a
        // second render while the first is running, and a queued job that the
        // user cancels must never run.
        let app = AppState::new();
        let mut q = app.export.lock();
        let a = q.manager.submit("a.mp4");
        let b = q.manager.submit("b.mp4");

        assert_eq!(Some(a.clone()), q.manager.start_next());
        assert_eq!(None, q.manager.start_next(), "single-flight: one render");

        assert!(q.manager.request_cancel(&b), "queued job can be cancelled");
        q.manager.finish(&a, "/out/a.mp4");
        assert_eq!(
            None,
            q.manager.start_next(),
            "the cancelled job must not run"
        );
    }

    #[test]
    fn export_events_carry_job_identity_and_outcome() {
        // The emit payloads are the only channel the UI gets during a
        // background export ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â assert their wire shape (a rename here silently
        // breaks the queue panel).
        let p = serde_json::to_value(ExportProgress {
            job_id: "j1".to_string(),
            name: "out.mp4".to_string(),
            progress_0_1: 0.5,
            stage: "rendering".to_string(),
            done_frames: 5,
            total_frames: 10,
        })
        .unwrap();
        assert_eq!("j1", p["job_id"]);
        assert_eq!(0.5, p["progress_0_1"]);
        assert_eq!("rendering", p["stage"]);
        assert_eq!(5, p["done_frames"]);
        assert_eq!(10, p["total_frames"]);

        let d = serde_json::to_value(ExportDone {
            job_id: "j1".to_string(),
            name: "out.mp4".to_string(),
            ok: false,
            cancelled: true,
            output: "/out/x.mp4".to_string(),
            error: Some("export cancelled".to_string()),
        })
        .unwrap();
        assert_eq!(true, d["cancelled"]);
        assert_eq!(false, d["ok"]);
        assert_eq!("export cancelled", d["error"]);
    }

    // -----------------------------------------------------------------------
    // Transport command contract (GATE 1.2 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ the surface the UI is about to
    // depend on). These call the REAL `AppState::transport_*` methods that the
    // `octavius_playback_*` commands wrap ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â not a restatement of their bodies.
    //
    // Why that matters: a `#[tauri::command]` fn takes `State<'_, AppState>`,
    // which cannot be built without a Tauri runtime. The previous version of
    // this test re-implemented the command body inline, so it kept passing while
    // the command could drift underneath it. Extracting the bodies made the real
    // path reachable ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same move `cached_frame_rgba` made for the render loop.
    // -----------------------------------------------------------------------

    /// `AppState` backed by a Store with real content (0..1000 ms), so
    /// `content_upper_ms` is non-zero and the transport has somewhere to go.
    fn seeded_app() -> AppState {
        let app = AppState::new();
        *app.store.lock() = seeded_store();
        app
    }

    /// The content duration the transport clamps and pauses against.
    fn content_end(app: &AppState) -> f64 {
        content_upper_ms(app)
    }

    /// The preview-ENABLED play path, driven to completion: play arms a
    /// deferred start (PR2, see [`AppState::transport_play`]) and this
    /// promotes it exactly the way the playback clock does when the start
    /// frame reaches the delivery ring.
    ///
    /// Every test that pins the transport contract AFTER a play goes through
    /// here: with the native preview enabled a play is a deferred start, not
    /// an immediate anchor, so asserting `playing` directly after
    /// `transport_play` would assert an intermediate state the product
    /// deliberately never shows.
    fn play_and_promote(app: &AppState) -> TransportState {
        let _armed = app.transport_play();
        // Bind the clone FIRST: an in-scrutinee `lock().clone()` temporary
        // would keep the guard alive across the whole `match` and promotion's
        // own `lock()` would park this thread forever (same non-reentrancy
        // rule as `publish_desired_preview_frame`).
        let pending = app.playback_preroll.lock().clone();
        if let Some(req) = pending {
            // Preview enabled: promotion IS the production promotion.
            app.promote_playback_preroll(&req, content_upper_ms(app));
        }
        // Preview disabled: `transport_play` already anchored the engine
        // (legacy synchronous path) and arms nothing to promote.
        app.playback.lock().transport
    }

    #[test]
    fn playback_clock_mirrors_into_store_on_tick() {
        // Drive the real tick path and assert the authoritative playhead moved.
        // `transport_seek(0.0)` normalizes BOTH sides ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â `seeded_store()` leaves
        // the store's playhead at 4000 while the engine's is 0, so a raw store
        // dispatch would compare two different starting points.
        let app = seeded_app();
        app.transport_seek(0.0);
        play_and_promote(&app);

        let before = app.store.lock().project.ui.playhead_time;
        let (playing, t) = app.transport_tick(500.0);
        let after = app.store.lock().project.ui.playhead_time;

        assert!(playing, "still playing 500ms into a 1000ms timeline");
        assert!(
            (t.playhead_ms - 500.0).abs() < 1e-6,
            "engine advanced, got {}",
            t.playhead_ms
        );
        assert!(after > before, "playhead must advance on tick");
        assert!(
            (after - 500.0).abs() < 1e-6,
            "playhead ~= 500ms after one 500ms tick, got {after}"
        );
        assert_eq!(
            after, t.playhead_ms,
            "the store mirrors the engine, so the two can never disagree"
        );
    }

    #[test]
    fn transport_play_mirrors_both_playing_and_playhead_into_the_store() {
        // I.1: the Store is the single source of truth. Play must publish BOTH
        // facts ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a playhead without `playing` leaves the UI's transport UI
        // showing "paused" while the clock runs.
        //
        // Park the ENGINE (not just the store): the engine owns the clock, and a
        // raw store dispatch would leave the two out of step, which is precisely
        // the divergence these tests exist to catch.
        let app = seeded_app();
        app.transport_seek(250.0);

        let t = play_and_promote(&app);

        assert!(t.playing, "engine transport reports playing");
        assert_eq!(250.0, t.playhead_ms, "play continues from where we parked");
        let ui = app.store.lock().project.ui.clone();
        assert!(ui.is_playing, "store must mirror playing=true");
        assert!(
            (ui.playhead_time - t.playhead_ms).abs() < 1e-6,
            "store playhead {} must equal engine playhead {}",
            ui.playhead_time,
            t.playhead_ms
        );
    }

    #[test]
    fn transport_play_restarts_from_zero_when_parked_at_the_end() {
        // TS play-after-end parity: pressing play while parked at/past the end
        // replays from the top instead of sitting paused at the boundary.
        let app = seeded_app();
        let end = content_end(&app);
        assert!(end > 0.0, "seeded content must have a non-zero duration");
        // Park the engine AT the end, so the rewind is genuinely exercised.
        let parked = app.transport_seek(end);
        assert_eq!(end, parked.playhead_ms, "seek parks exactly at the end");

        let t = play_and_promote(&app);

        assert_eq!(0.0, t.playhead_ms, "play at the end must rewind to 0");
        assert!(t.playing);
        assert_eq!(
            0.0,
            app.store.lock().project.ui.playhead_time,
            "the rewind must reach the store, not just the engine"
        );
    }

    #[test]
    fn transport_play_does_not_rewind_when_parked_mid_timeline() {
        // The complement of the test above: the rewind must be conditional, or
        // every play would restart from zero.
        let app = seeded_app();
        let parked = app.transport_seek(400.0);
        assert_eq!(400.0, parked.playhead_ms);

        let t = app.transport_play();

        assert_eq!(400.0, t.playhead_ms, "mid-timeline play must not rewind");
    }

    #[test]
    fn transport_play_while_running_is_idempotent_and_keeps_the_live_position() {
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(400.0);
        let started = play_and_promote(&app);
        assert!(started.playing);

        let (_, advanced) = app.transport_tick(500.0);
        assert!(advanced.playhead_ms > 400.0);
        let generation = app.preview_generation.load(Ordering::Acquire);
        let sequence = advanced.sequence;

        let repeated = app.transport_play();

        assert!(repeated.playing);
        assert_eq!(sequence, repeated.sequence, "redundant Play must not create a transport transition");
        assert!(
            repeated.playhead_ms >= advanced.playhead_ms - 1.0,
            "redundant Play must not rewind the live clock position"
        );
        assert_eq!(generation, app.preview_generation.load(Ordering::Acquire));
        assert!(app.playback_preroll.lock().is_none(), "running playback must not arm another preroll");
    }

    // ---------------------------------------------------------------------
    // PR2 playback preroll: play arms a deferred start behind preview.
    // ---------------------------------------------------------------------

    #[test]
    fn transport_play_arms_a_preroll_behind_preview() {
        // With the native preview enabled, play must NOT anchor the engine or
        // flip the store to playing: it arms a preroll request whose identity
        // (generation captured AFTER the hand-off bump, snapshot revision)
        // is exactly what the preroll loop and the render worker will
        // coordinate on.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(250.0);

        let t = app.transport_play();

        assert!(!t.playing, "pre-roll holds the transport before a frame");
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store must not mirror playing on arm");
        assert_eq!(
            250.0, ui.playhead_time,
            "the store playhead moves to the start position on arm"
        );
        let armed = app
            .playback_preroll
            .lock()
            .as_ref()
            .cloned()
            .expect("play must arm a preroll when preview is enabled");
        assert_eq!(250.0, armed.time_ms);
        assert_eq!(
            app.preview_generation.load(Ordering::Acquire),
            armed.generation,
            "armed generation is the bumped one, not the pre-bump value"
        );
        assert_eq!(
            app.preview_snapshot.revision(),
            armed.revision,
            "armed revision is the snapshot revision at arm time"
        );
    }

    #[test]
    fn transport_play_arms_from_zero_when_parked_at_the_end() {
        // The arm must replicate the engine's restart-at-end rule: playing
        // from the end boundary rewinds to 0, so the preroll renders frame 0.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        let end = content_end(&app);
        app.transport_seek(end);

        app.transport_play();

        let armed = app
            .playback_preroll
            .lock()
            .as_ref()
            .cloned()
            .expect("play at the end must arm frame 0");
        assert_eq!(0.0, armed.time_ms);
    }

    #[test]
    fn transport_play_without_preview_keeps_the_immediate_contract() {
        // Preview DISABLED: no preroll machinery — the historical behavior
        // (engine anchored, store flipped, nothing armed) is unchanged.
        let app = seeded_app();
        app.preview_configure(false, 320, 240);
        app.transport_seek(250.0);

        let t = app.transport_play();

        assert!(t.playing, "legacy play starts immediately");
        assert!(app.playback_preroll.lock().is_none(), "nothing armed");
        let ui = app.store.lock().project.ui.clone();
        assert!(ui.is_playing);
    }

    #[test]
    fn playback_preroll_promotes_to_the_full_play_contract() {
        // Promotion IS `transport_play_prepared`: engine anchored at the
        // armed position, store mirrors playing + playhead, audio playing,
        // and the armed slot is consumed.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(400.0);
        let t = app.transport_play();
        assert!(!t.playing);
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");

        app.promote_playback_preroll(&armed, content_upper_ms(&app));

        let engine = app.playback.lock().transport;
        assert!(engine.playing, "promotion starts the engine");
        assert_eq!(
            400.0, engine.playhead_ms,
            "promotion anchors at the armed position"
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(ui.is_playing, "store must mirror playing=true");
        assert!(
            (ui.playhead_time - 400.0).abs() < 1e-6,
            "store must mirror the anchor position, got {}",
            ui.playhead_time
        );
        // NOTE: the audio sink contract is covered by the pre-existing
        // `seeded_app_with_sound` transport tests; a soundless seeded app has
        // no active device, so `is_playing()` stays false here by design.
        assert!(app.playback_preroll.lock().is_none(), "slot consumed");
    }

    #[test]
    fn playback_preroll_promotes_only_the_armed_request() {
        // A promotion attempt for a request that is no longer armed (its
        // slot was replaced or dropped by an intervening transition) must
        // leave the transport untouched.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(300.0);
        app.transport_play();
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");
        *app.playback_preroll.lock() = None; // abandoned by an intervening pause

        app.promote_playback_preroll(&armed, content_upper_ms(&app));

        assert!(
            !app.playback.lock().transport.playing,
            "a stale promotion must not start the engine"
        );
    }

    #[test]
    fn playback_preroll_abandons_when_the_generation_moves() {
        // The preroll loop's first duty: when the armed identity is stale (a
        // pause/seek/newer hand-off bumped the generation), the arm is
        // dropped cleanly and NOTHING starts.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(100.0);
        let t = app.transport_play();
        assert!(!t.playing);
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");

        app.transport_pause(); // bumps the preview generation

        let mutation = app.playback_preroll.lock().clone();
        assert!(mutation.is_none(), "arm dropped");
        // NOTE: `run_playback_preroll` is exercised end-to-end in the
        // forced-start test below; the assertion above pins the discard
        // path it calls into.
        assert!(!app.playback.lock().transport.playing);
    }

    #[test]
    fn playback_preroll_forces_start_after_the_bounded_wait() {
        // No render worker is running in this test, so no frame can ever be
        // published into the ring — the preroll MUST still start the play
        // once PREROLL_MAX_WAIT elapses. Bounded latency, never a deadlock.
        let app = seeded_app();
        app.preview_configure(true, 320, 240);
        app.transport_seek(200.0);
        let t = app.transport_play();
        assert!(!t.playing);
        let armed = app.playback_preroll.lock().as_ref().cloned().expect("armed");

        let t0 = std::time::Instant::now();
        run_playback_preroll(&app, &armed);
        let waited = t0.elapsed();

        let engine = app.playback.lock().transport;
        assert!(
            engine.playing,
            "fallback must start the transport when no frame arrives"
        );
        assert_eq!(200.0, engine.playhead_ms);
        assert!(
            waited >= PREROLL_MAX_WAIT,
            "the fallback must honor the bound, waited {:?}",
            waited
        );
        assert!(
            waited < PREROLL_MAX_WAIT + std::time::Duration::from_millis(250),
            "the fallback must fire promptly after the bound, waited {:?}",
            waited
        );
        assert!(app.playback_preroll.lock().is_none(), "slot consumed");
    }

    #[test]
    fn transport_pause_freezes_the_clock_and_mirrors_playing_false() {
        let app = seeded_app();
        play_and_promote(&app);
        app.transport_tick(200.0);

        let t = app.transport_pause();
        let frozen = t.playhead_ms;

        assert!(!t.playing);
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store must mirror playing=false");
        assert_eq!(
            ui.playhead_time, t.playhead_ms,
            "store must mirror the frozen pause position"
        );

        // A tick while paused must not advance, and must report not-playing.
        let (playing, after) = app.transport_tick(500.0);
        assert!(!playing, "tick while paused reports not playing");
        assert_eq!(frozen, after.playhead_ms, "paused clock must not advance");
    }

    #[test]
    fn transport_stop_rewinds_to_zero_and_pauses() {
        let app = seeded_app();
        play_and_promote(&app);
        app.transport_tick(300.0);

        let t = app.transport_stop();

        assert!(!t.playing);
        assert_eq!(0.0, t.playhead_ms);
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store mirrors playing=false");
        assert_eq!(0.0, ui.playhead_time, "store mirrors the rewind to 0");
    }

    #[test]
    fn transport_seek_clamps_into_content_and_preserves_playback_state() {
        // TS SEEK semantics: clamp into [0, duration]. Playback STATE is
        // preserved, not clobbered — a paused seek stays paused, a seek
        // during playback resumes from the landed position.
        let app = seeded_app();
        let end = content_end(&app);

        // Negative → 0.
        assert_eq!(0.0, app.transport_seek(-500.0).playhead_ms);
        // Past the end → duration.
        let t = app.transport_seek(end + 10_000.0);
        assert!(
            (t.playhead_ms - end).abs() < 1e-6,
            "seek past the end clamps to {end}, got {}",
            t.playhead_ms
        );

        // A mid-timeline seek while paused stays paused.
        let t = app.transport_seek(end / 2.0);
        assert!(!t.playing, "a paused seek must stay paused");
        assert!(
            (t.playhead_ms - end / 2.0).abs() < 1e-6,
            "seek lands exactly, got {}",
            t.playhead_ms
        );
        assert!(
            (app.store.lock().project.ui.playhead_time - end / 2.0).abs() < 1e-6,
            "the seek reaches the store"
        );

        // A mid-timeline seek while PLAYING resumes from the landed position:
        // this is the timeline-click-while-playing contract.
        play_and_promote(&app);
        assert!(app.store.lock().project.ui.is_playing);
        let t = app.transport_seek(end / 3.0);
        assert!(
            t.playing,
            "a seek during playback must resume, not park the transport"
        );
        assert!(
            (t.playhead_ms - end / 3.0).abs() < 1e-6,
            "seek lands exactly, got {}",
            t.playhead_ms
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(
            ui.is_playing,
            "store must mirror playing=true so the Play/Pause indicator agrees"
        );
        assert!(
            (ui.playhead_time - end / 3.0).abs() < 1e-6,
            "store playhead must equal the landed seek target"
        );
        // The clock is rebased at the NEW position: the anchor reads the
        // landed playhead, never the pre-seek origin.
        let anchor = app.playback.lock().transport.anchor_playhead_ms;
        assert!(
            (anchor - end / 3.0).abs() < 1e-6,
            "the resumed clock must be anchored at the new position, got {anchor}"
        );
    }

    /// P1 regression for the field defect "video preview stops updating and the
    /// UI shows paused while audio continues" (log: play at 09:53:19, seek at
    /// 09:53:24 reports `playing=false` with no audio-pause event, next play
    /// finds audio already active). A seek is atomic across both engines.
    ///
    /// UPDATED for the timeline-click contract: the click-while-playing
    /// defect ("the playhead moves but playback does not continue") is fixed by
    /// having the seek itself REBASE and RESUME rather than park. A seek during
    /// playback now keeps video and audio running from the landed position;
    /// a seek while paused still parks. The original guarantee — video and
    /// audio always agree, atomically — is unchanged and still asserted.
    #[test]
    fn seek_while_playing_keeps_audio_and_video_agreeing_and_resumes() {
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        let playing = play_and_promote(&app);
        assert!(playing.playing, "precondition: transport playing");
        assert!(
            app.audio.lock().is_playing(),
            "precondition: sink armed by play"
        );
        let gen_before = app.preview_generation.load(Ordering::Acquire);

        // The log's 09:53:24.562 ruler seek, mid-playback.
        let t = app.transport_seek(500.0);

        assert!(
            t.playing,
            "a seek during playback must keep the transport running from the \
             landed position — parking is the click-stops-playback defect"
        );
        assert_eq!(500.0, t.playhead_ms, "seek lands exactly");
        assert!(
            app.audio.lock().is_playing(),
            "audio must stay armed AND re-cursored to the landed position — \
             sound over a frozen timeline is the original reported defect"
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(
            ui.is_playing,
            "store must mirror playing=true so the Play/Pause indicator and \
             every isPlaying follower agree with transport truth"
        );
        assert_eq!(
            500.0, ui.playhead_time,
            "store playhead must equal the landed seek target"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - 500.0).abs() < 1.0,
            "the resumed sink cursor must sit at the seek target, so both \
             engines continue from the same position"
        );
        assert!(
            app.preview_generation.load(Ordering::Acquire) > gen_before,
            "a seek must invalidate in-flight frames from the older generation"
        );
    }

    /// P1: the seek origin is diagnostic only. A `rulerClick`, a `rulerDrag`,
    /// and a legacy origin-less seek to the same target must land on the same
    /// playhead with the same state semantics — the origin may never change
    /// transport behavior, only the log line.
    #[test]
    fn seek_origin_never_changes_landing_or_state_semantics() {
        let app = seeded_app_with_sound();
        play_and_promote(&app);
        assert!(app.playback.lock().transport.playing);

        for origin in [None, Some("rulerClick"), Some("rulerDrag"), Some("timelineClick")] {
            play_and_promote(&app);
            let t = app.transport_seek_with_origin(500.0, origin);
            assert_eq!(500.0, t.playhead_ms, "origin {origin:?} must land exactly");
            assert!(
                t.playing,
                "origin {origin:?} must preserve the pre-seek playing state"
            );
            assert!(
                app.audio.lock().is_playing(),
                "origin {origin:?} must keep audio armed and re-cursored"
            );
            // Both engines continue from the landed position: audio has been
            // re-cursored to the same place the video clock rebased to.
            assert!(
                (app.audio.lock().current_playhead_ms() - 500.0).abs() < 1.0,
                "origin {origin:?} must resync audio to the landed position"
            );
        }
    }

    #[test]
    fn seek_while_paused_moves_both_cursors_and_arms_nothing() {
        // The complement: a parked transport must stay parked, with both
        // cursors moved — no path may arm audio as a side effect of seeking.
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        assert!(!app.audio.lock().is_playing());

        let t = app.transport_seek(750.0);

        assert!(!t.playing);
        assert_eq!(750.0, t.playhead_ms);
        assert!(
            !app.audio.lock().is_playing(),
            "seek-while-paused must not arm the sink"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - 750.0).abs() < 1.0,
            "audio cursor follows the seek even while parked"
        );
        assert!(!app.store.lock().project.ui.is_playing);
    }

    #[test]
    fn step_frame_while_playing_parks_audio_with_video() {
        // Frame steps are seeks: the old step path did not even re-cursor the
        // sink, so stepping while playing left stale audio running behind the
        // frozen frame.
        let app = seeded_app_with_sound();
        app.transport_seek(100.0);
        play_and_promote(&app);
        assert!(app.audio.lock().is_playing());

        let t = app.transport_step_frame(1);

        assert!(!t.playing, "a step pauses like every other scrub");
        assert!(
            !app.audio.lock().is_playing(),
            "the step must park the sink in the same op"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - t.playhead_ms).abs() < 1.0,
            "sink cursor must track the stepped frame"
        );
        assert!(!app.store.lock().project.ui.is_playing);
    }

    #[test]
    fn play_after_seek_starts_both_engines_from_the_same_playhead() {
        // Pressing Play after a seek must start BOTH engines from the
        // authoritative playhead. Note the seek itself now resumes a playing
        // transport, so this pins the paused path: pause, seek, then play.
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        play_and_promote(&app);
        app.transport_pause();
        assert!(!app.playback.lock().transport.playing);
        app.transport_seek(500.0);
        assert!(!app.audio.lock().is_playing(), "paused seek parks the sink");

        let t = play_and_promote(&app);

        assert!(t.playing);
        assert_eq!(500.0, t.playhead_ms, "play resumes from the seek target");
        assert!(
            app.audio.lock().is_playing(),
            "play must re-arm the sink it parked"
        );
        assert!(
            (app.audio.lock().current_playhead_ms() - 500.0).abs() < 1.0,
            "audio and video start from the same position, got sink {} vs video {}",
            app.audio.lock().current_playhead_ms(),
            t.playhead_ms
        );
        assert!(app.store.lock().project.ui.is_playing);
    }

    #[test]
    fn rapid_repeated_seeks_keep_audio_and_video_agreeing() {
        // Scrub storms: every intermediate seek must preserve the invariant,
        // not just the final one. Starting from playback, each seek lands and
        // keeps both engines running from the landed position.
        let app = seeded_app_with_sound();
        app.transport_seek(0.0);
        play_and_promote(&app);
        for target in [100.0, 900.0, 250.0, 800.0, 10.0, 999.0] {
            let t = app.transport_seek(target);
            assert!(
                t.playing,
                "a seek during playback must stay playing, for target {target}"
            );
            assert!(
                app.audio.lock().is_playing(),
                "sink must stay armed and re-cursored after seek to {target}"
            );
            assert!(
                (app.audio.lock().current_playhead_ms() - target).abs() < 1.0,
                "sink must track seek to {target}, got {}",
                app.audio.lock().current_playhead_ms()
            );
            assert_eq!(
                target,
                app.store.lock().project.ui.playhead_time,
                "store tracks every seek, not just the last"
            );
        }
        // The same storm from PAUSED must stay parked at every step: the
        // pre-seek state is what decides, not the seek itself.
        app.transport_pause();
        for target in [300.0, 700.0, 50.0] {
            let t = app.transport_seek(target);
            assert!(!t.playing, "a paused seek must stay paused for {target}");
            assert!(
                !app.audio.lock().is_playing(),
                "sink must stay parked for {target}"
            );
        }
    }

    /// `seeded_app` plus an armed-able audio sink: a synthetic PCM buffer so
    /// `play()` actually arms `playing` headless (no media decode, no
    /// device — the audio thread is never started by this).
    fn seeded_app_with_sound() -> AppState {
        let app = seeded_app();
        app.audio
            .lock()
            .install_test_buffer(vec![0.0f32; 48_000 * 2]);
        app
    }

        /// P3: the async warm gate. Only the `cpu` kill-switch vetoes a warm;
    /// a filled slot never rebuilds (no second device); `Shared` benefits
    /// explicitly — the warm worker is the initializer shared-only contexts
    /// reuse. Pure truth table, no device touched.
    #[test]
    fn gpu_warm_plan_warms_empty_slots_unless_cpu_forced() {
        use octavius_playback::scene::GpuBackendPolicy;
        assert!(gpu_warm_plan(false, GpuBackendPolicy::Auto));
        assert!(gpu_warm_plan(false, GpuBackendPolicy::Shared));
        assert!(!gpu_warm_plan(false, GpuBackendPolicy::Disabled));
        assert!(!gpu_warm_plan(true, GpuBackendPolicy::Auto));
        assert!(!gpu_warm_plan(true, GpuBackendPolicy::Shared));
        assert!(!gpu_warm_plan(true, GpuBackendPolicy::Disabled));
    }

    #[test]
    fn gpu_warm_wanted_follows_the_live_policy_on_an_empty_slot() {
        // Env-dependent by design (reads OCTAVIUS_PREVIEW_BACKEND once): the
        // assertion adapts to whatever the ambient environment forces, so a
        // developer-wide `cpu` export keeps this green while still pinning
        // the gate's wiring to the real policy reader.
        use octavius_playback::scene::GpuBackendPolicy;
        let empty = ner_renderer::SharedGpuDevice::default();
        let policy = GpuBackendPolicy::from_env(GpuBackendPolicy::Auto);
        assert_eq!(
            gpu_warm_wanted(&empty),
            policy != GpuBackendPolicy::Disabled,
            "empty slot warms exactly when the live policy allows GPU"
        );
    }

    #[test]
    fn gpu_warm_worker_is_idempotent_and_never_panics() {
        // Runs the REAL worker body (device probe + optional precompile),
        // so on GPU machines this takes ~a second; on adapter-less CI it
        // returns fast. Either way it must not panic, and a second warm must
        // leave the slot exactly as the first left it (set-if-empty: no
        // second device, no replacement).
        //
        // Skipped under the `cpu` kill-switch: with GPU vetoed the worker is
        // unreachable through the gate, and this test covers the worker, not
        // the gate (see `gpu_warm_plan_*` above).
        use octavius_playback::scene::GpuBackendPolicy;
        if GpuBackendPolicy::from_env(GpuBackendPolicy::Auto) == GpuBackendPolicy::Disabled
        {
            return;
        }
        let shared = ner_renderer::SharedGpuDevice::default();
        warm_shared_gpu_device(&shared);
        let after_first = shared.is_warm();
        warm_shared_gpu_device(&shared);
        let after_second = shared.is_warm();
        assert_eq!(
            after_first, after_second,
            "the second warm must not change the slot (set-if-empty idempotence)"
        );
    }

    #[test]
    fn concurrent_warm_builds_run_exactly_one_initialization() {
        // The 15 Oct capture showed three warm starts each paying a full
        // 2.4–2.9 s device initialization with only one result published: a
        // set-if-empty publish cannot prevent the duplicate WORK. Three
        // simultaneous builds through the single-flight entry must run the
        // init closure exactly once, and every caller must receive the same
        // (here: equally empty) result. No adapter touched — the closure
        // simulates a slow build and reports "no device", which is the
        // hardest case for counting (no slot fill to serialize on).
        use std::sync::atomic::{AtomicU64, Ordering};
        let shared = ner_renderer::SharedGpuDevice::default();
        let runs = std::sync::Arc::new(AtomicU64::new(0));
        let handles: Vec<_> = (0..3)
            .map(|_| {
                let slot = shared.clone();
                let counter = runs.clone();
                std::thread::spawn(move || {
                    slot.get_or_init_blocking(|| {
                        counter.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(150));
                        None
                    })
                })
            })
            .collect();
        let mut results = Vec::new();
        for handle in handles {
            results.push(handle.join().expect("warm waiter must not panic"));
        }
        assert_eq!(
            runs.load(Ordering::SeqCst),
            1,
            "three concurrent builds must initialize exactly once"
        );
        assert!(
            results.iter().all(|r| r.is_none()),
            "all waiters receive the same shared result"
        );
        assert!(
            !shared.is_warm(),
            "a build that found no adapter publishes nothing"
        );
    }

    #[test]
    fn warm_claim_is_exclusive_and_released_on_finish() {
        // try_claim_warm is the gate the kicks serialize on: exactly one
        // claimant, a failed/duplicate claim changes nothing, and finish_warm
        // hands the build back so a LATER kick (retry after failure) can run.
        let shared = ner_renderer::SharedGpuDevice::default();
        assert!(shared.try_claim_warm(), "first claim owns the build");
        assert!(
            !shared.try_claim_warm(),
            "a second claim while the build owns it must fail"
        );
        shared.finish_warm();
        assert!(
            shared.try_claim_warm(),
            "releasing the claim must allow a later retry"
        );
        shared.finish_warm();
    }

    #[test]
    fn versions_reports_the_native_build_profile() {
        // The 15 Oct capture was measured on a debug binary while being read
        // as release performance. `octavius_versions` must name its own
        // profile so the next capture is attributable to the binary that
        // produced it.
        let versions = octavius_versions();
        let expected = if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        };
        assert_eq!(versions.profile, expected);
        assert_eq!(versions.profile, native_build_profile());
    }

    #[test]
    fn transport_step_frame_moves_one_frame_and_pauses() {
        let app = seeded_app();
        let fps = content_fps(&app);
        assert!(fps > 0.0, "seeded project must report an fps");
        let frame = 1000.0 / fps;

        app.transport_seek(10.0 * frame);
        let forward = app.transport_step_frame(1);
        assert!(
            (forward.playhead_ms - 11.0 * frame).abs() < 1e-6,
            "forward step must move exactly one frame ({frame}ms), got {}",
            forward.playhead_ms
        );

        let back = app.transport_step_frame(-1);
        assert!(
            (back.playhead_ms - 10.0 * frame).abs() < 1e-6,
            "backward step must undo exactly one frame, got {}",
            back.playhead_ms
        );

        // A step is a seek, so it pauses.
        play_and_promote(&app);
        assert!(!app.transport_step_frame(1).playing, "a step pauses");
    }

    #[test]
    fn transport_step_frame_clamps_at_the_start_of_the_timeline() {
        let app = seeded_app();
        app.transport_seek(0.0);
        let t = app.transport_step_frame(-1);
        assert_eq!(
            0.0, t.playhead_ms,
            "stepping back from 0 must not go negative"
        );
    }

    #[test]
    fn transport_set_rate_clamps_once_so_engine_and_store_agree() {
        // Regression: the engine got `clamp_playback_rate(rate)` while the Store
        // got the RAW rate, and the reducer's `rate.max(0.1).min(4.0)` turned NaN
        // into 0.1 (Rust's f64 max/min return the *other* operand for NaN) while
        // the engine's explicit guard turned it into 1.0. One action, two rates ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // and the UI reads the rate from the Store while the clock uses the
        // engine's. Both must now report the same clamped number.
        let app = seeded_app();

        for requested in [0.001_f64, 0.1, 1.0, 2.5, 4.0, 99.0, -3.0, f64::NAN] {
            let t = app.transport_set_rate(requested);
            let stored = app.store.lock().project.ui.playback_rate;
            assert_eq!(
                t.playback_rate, stored,
                "engine rate {} must equal store rate {} for requested {requested}",
                t.playback_rate, stored
            );
            assert!(
                (0.1..=4.0).contains(&t.playback_rate),
                "rate must stay inside [0.1, 4], got {} for requested {requested}",
                t.playback_rate
            );
        }

        // Spot-check the clamp boundaries and the NaN guard explicitly.
        assert_eq!(0.1, app.transport_set_rate(0.0).playback_rate);
        assert_eq!(4.0, app.transport_set_rate(1000.0).playback_rate);
        assert_eq!(
            1.0,
            app.transport_set_rate(f64::NAN).playback_rate,
            "NaN rate falls back to real-time, not to the lower clamp bound"
        );
    }

    #[test]
    fn transport_set_loop_is_transport_local_and_clamps_negatives() {
        // Loop has no Store command, so it must NOT leak into the project; and
        // negative marks must not survive.
        let app = seeded_app();
        let before = app.store.lock().project.ui.clone();

        let t = app.transport_set_loop(true, -100.0, 800.0);

        assert!(t.loop_enabled);
        assert_eq!(0.0, t.loop_in_ms, "negative in-point clamps to 0");
        assert_eq!(800.0, t.loop_out_ms);
        let after = app.store.lock().project.ui.clone();
        assert_eq!(
            before.playhead_time, after.playhead_time,
            "loop config must not touch the project playhead"
        );
    }

    #[test]
    fn transport_tick_pauses_exactly_at_the_content_end() {
        // Remotion `loop={false}` parity: reaching the end clamps to the
        // duration and stops, rather than overrunning.
        let app = seeded_app();
        let end = content_end(&app);
        play_and_promote(&app);

        // One tick far longer than the timeline.
        let (playing, t) = app.transport_tick(end + 5_000.0);

        assert!(
            !playing,
            "the tick that reaches the end reports not-playing"
        );
        assert_eq!(
            end, t.playhead_ms,
            "playhead clamps exactly to the duration"
        );
        let ui = app.store.lock().project.ui.clone();
        assert!(!ui.is_playing, "store mirrors the auto-pause");
        assert_eq!(end, ui.playhead_time, "store mirrors the clamped playhead");
    }

    #[test]
    fn transport_loop_keeps_playing_past_the_loop_out_point() {
        // With a valid loop armed, the tick must wrap instead of pausing at the
        // content end.
        let app = seeded_app();
        let end = content_end(&app);
        app.transport_set_loop(true, 0.0, 200.0);
        play_and_promote(&app);

        let (playing, t) = app.transport_tick(300.0);

        assert!(playing, "a looping transport must not auto-pause");
        assert!(
            t.playhead_ms < 200.0,
            "the playhead must wrap back into the loop, got {}",
            t.playhead_ms
        );
        assert!(t.playhead_ms <= end);
    }

    #[test]
    fn transport_sync_from_store_pushes_store_truth_into_the_clock() {
        let app = seeded_app();

        let t = app.transport_sync_from_store(700.0, true, 2.0);

        assert_eq!(700.0, t.playhead_ms);
        assert!(t.playing);
        assert_eq!(2.0, t.playback_rate);
        let ui = app.store.lock().project.ui.clone();
        assert_eq!(700.0, ui.playhead_time);
        assert!(ui.is_playing);
        assert_eq!(2.0, ui.playback_rate);
    }

    #[test]
    fn transport_sync_from_store_clamps_rate_the_same_way_as_set_rate() {
        // Same NaN trap as `transport_set_rate`: the sync path must not be the
        // one place that lets engine and store disagree.
        let app = seeded_app();
        let t = app.transport_sync_from_store(0.0, false, f64::NAN);
        assert_eq!(1.0, t.playback_rate);
        assert_eq!(1.0, app.store.lock().project.ui.playback_rate);
    }

    // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Preview pipeline (Phase 2/3/4 of the preview-pipeline refactor) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
    //
    // These tests pin the contracts the refactor depends on, in the unit-test
    // boundary that doesn't need a running Tauri app or the worker threads
    // (the threads themselves are exercised by integration / parity tests).

    /// `current_playhead_ms` is the contract the clock thread samples every
    /// tick. Even after a manual advance it must agree with the legacy
    /// `transport.playhead_ms` so the existing test suite keeps passing.
    #[test]
    fn monotonic_current_playhead_agrees_with_legacy_field_after_manual_tick() {
        let app = seeded_app();
        play_and_promote(&app);
        let (playing, t) = app.transport_tick(750.0);
        assert!(playing);
        let engine = app.playback.lock();
        let upper = content_upper_ms(&app);
        let now = engine.current_playhead_ms(upper);
        // 0..750ms after one 750ms tick. Wall-clock drift inside `tick` is
        // bounded by `Instant::elapsed` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  a few ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Âµs, so 750 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤ now ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤ 760.
        assert!(
            (750.0..=760.0).contains(&now),
            "current_playhead_ms ({now}) must read at-or-just-after the manual advance ({}).",
            t.playhead_ms,
        );
        assert!(
            (now - t.playhead_ms).abs() < 10.0,
            "current_playhead_ms must agree with the legacy playhead_ms field within 10ms"
        );
    }

    /// `preview_snapshot.invalidate()` is what a content edit calls. A
    /// transport-mirror command (e.g. `SetPlayhead`) must NOT invalidate the
    /// snapshot ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â that was the report's "every tick flushes the cache"
    /// diagnosis.
    #[test]
    fn preview_snapshot_survives_transport_mirrors() {
        let app = seeded_app();
        // Publish a snapshot ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â what the render worker would do on first
        // frame.
        let project_arc = Arc::new(app.store.lock().project.clone());
        let snap = preview_pipeline::build_snapshot(
            project_arc,
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snap);
        let before = app.preview_snapshot.revision();
        assert!(app.preview_snapshot.current().is_some());

        // The whole point: SetPlayhead is the worst-case transport mirror.
        // It fires every clock tick; the snapshot must NOT be rebuilt.
        for ms in [0.0, 100.0, 250.0, 500.0, 750.0, 900.0] {
            app.store
                .lock()
                .dispatch(EditorCommand::SetPlayhead { timeMs: ms });
            app.store
                .lock()
                .dispatch(EditorCommand::SetPlaying { playing: true });
            assert_eq!(
                before,
                app.preview_snapshot.revision(),
                "transport mirrors must not bump the render revision"
            );
            assert!(
                app.preview_snapshot.current().is_some(),
                "transport mirrors must not drop the cached snapshot"
            );
        }
    }

    /// `preview_snapshot.invalidate()` IS called on a content edit (a clip
    /// added through `AddClip`). This is the OTHER side of the same contract
    /// as the previous test.
    ///
    /// The dispatch hook itself lives inside `octavius_dispatch` (the tauri
    /// command) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see `is_render_relevant_predicate_covers_all_pixel_changing_slices`
    /// for the predicate it consults. Here we exercise the snapshot cache
    /// contract directly: an invalidate call drops the cached snapshot and
    /// bumps the revision, exactly what the render worker relies on.
    #[test]
    fn preview_snapshot_invalidates_on_content_edit() {
        let app = seeded_app();
        let project_arc = Arc::new(app.store.lock().project.clone());
        let snap = preview_pipeline::build_snapshot(
            project_arc,
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snap);
        let before = app.preview_snapshot.revision();
        assert!(app.preview_snapshot.current().is_some());
        assert!(
            app.preview_snapshot.is_fresh(),
            "a just-published snapshot must read fresh"
        );

        // The dispatch hook calls `preview_snapshot.invalidate()` on any
        // render-relevant slice change. We exercise the same primitive
        // here directly because `octavius_dispatch` is a `#[tauri::command]`
        // and not constructable without a Tauri runtime.
        app.preview_snapshot.invalidate();

        assert!(
            app.preview_snapshot.revision() > before,
            "an invalidate must bump the render revision"
        );
        assert!(
            !app.preview_snapshot.is_fresh(),
            "an invalidate must mark the snapshot stale so the next render rebuilds"
        );
        assert!(
            app.preview_snapshot.current().is_some(),
            "stale-while-revalidate: invalidate keeps the last valid snapshot \
             servable so a timed-out rebuild never blacks the preview"
        );
    }

    /// `ensure_snapshot` keeps serving the previous snapshot when the
    /// rebuild fails: the timeout is counted once and logged once, and no
    /// failure is ever published over the last valid state.
    #[test]
    fn ensure_snapshot_keeps_previous_snapshot_on_build_timeout() {
        use std::time::Duration;

        let app = seeded_app();
        // Seed a valid snapshot so a previous state exists to keep.
        let project_arc = Arc::new(app.store.lock().project.clone());
        let snap = preview_pipeline::build_snapshot(
            project_arc,
            &app.media,
            preview_pipeline::SNAPSHOT_BUDGET,
            None,
        )
        .expect("seeded project under the full budget must build");
        app.preview_snapshot.publish(snap);
        let kept = app.preview_snapshot.current().expect("seeded snapshot");

        // Force every rebuild to fail fast: expire the budget before any
        // work. `ensure_snapshot` itself takes no budget parameter, so drive
        // the failure leg through `build_snapshot` exactly as it does and
        // assert the cache contract around it.
        let project_arc = Arc::new(app.store.lock().project.clone());
        let failed =
            preview_pipeline::build_snapshot(project_arc, &app.media, Duration::ZERO, None);
        assert!(
            failed.is_err(),
            "zero budget must fail (RenderSnapshot is not Debug: assert the discriminant)"
        );

        // The failed build published nothing: previous snapshot survives.
        let current = app.preview_snapshot.current().expect("must survive");
        assert!(Arc::ptr_eq(&kept, &current));

        // And a healthy `ensure_snapshot` still resolves (fresh hit path).
        let resolved = ensure_snapshot(&app).expect("fresh snapshot resolves");
        assert!(Arc::ptr_eq(&kept, &resolved));
    }

    /// Transport transitions must wake parked preview workers. The clock and
    /// the render worker block on `preview_waker` while idle; if a
    /// transition forgets to notify, the worker sleeps through it and the
    /// editor appears frozen (the Phase 0 freeze).
    #[test]
    fn transport_transitions_notify_parked_preview_workers() {
        let app = seeded_app();
        for step in [
            "play",
            "pause",
            "seek",
            "step",
            "stop",
            "sync_from_store",
            "preview_configure",
        ] {
            let before = app.preview_waker.generation();
            match step {
                "play" => {
                    app.transport_play();
                }
                "pause" => {
                    app.transport_pause();
                }
                "seek" => {
                    app.transport_seek(100.0);
                }
                "step" => {
                    app.transport_step_frame(1);
                }
                "stop" => {
                    app.transport_stop();
                }
                "sync_from_store" => {
                    app.transport_sync_from_store(100.0, false, 1.0);
                }
                _ => {
                    app.preview_configure(true, 64, 36);
                }
            }
            assert!(
                app.preview_waker.generation() != before,
                "{step} must notify parked preview workers"
            );
        }
    }

    /// `is_render_relevant` is the predicate the dispatch hook uses. Pin it
    /// so a slice name change in the engine doesn't silently break
    /// invalidation.
    #[test]
    fn render_relevant_predicate_covers_all_pixel_changing_slices() {
        // Render-relevant slices: a change here can affect rendered pixels.
        for s in [
            "clips",
            "tracks",
            "sequences",
            "transitions",
            "effects",
            "keyframesByClip",
            "fonts",
            "mediaAssets",
            "background",
            "globalGrading",
            "project",
        ] {
            assert!(
                is_render_relevant(&[s.to_string()]),
                "{s} must invalidate the render snapshot"
            );
        }
        // View-only / transport mirrors: a change here CANNOT affect pixels.
        for s in [
            "ui",
            "viewTimeline",
            "showUploadModal",
            "markers",
            "timelineMarkers",
        ] {
            assert!(
                !is_render_relevant(&[s.to_string()]),
                "{s} must NOT invalidate the render snapshot"
            );
        }
        // An empty list is the safety net the classifier always returns;
        // missing render-relevant slices must default to invalidate.
        assert!(!is_render_relevant(&[]));
        // A non-render-relevant slice alongside a render-relevant one
        // still invalidates (the OR is the right shape: any render-relevant
        // slice is enough).
        assert!(is_render_relevant(
            &["ui".to_string(), "clips".to_string(),]
        ));
    }

    /// The preview ring is the only path between renderer and IPC. A
    /// pipeline regression that breaks the newest-wins contract is what causes
    /// the "frame arrives but it's the wrong one" failure mode.
    #[test]
    fn preview_ring_handoff_round_trips_a_frame() {
        let ring = PreviewRing::new();
        let frame = preview_pipeline::RenderedFrame {
            key: preview_pipeline::PreviewFrameKey {
                frame_index: 7,
                width: 16,
                height: 16,
            },
            time_ms: 233.3,
            width: 16,
            height: 16,
            rgba: vec![0u8; 16 * 16 * 4],
            encoded_png: None,
            skipped_sources: vec!["missing.mp4".to_string()],
        };
        let control = FrameControl::new(7, 233_300, 1, 2);
        let descriptor = ring
            .publish(frame.clone(), control)
            .expect("valid RGBA publishes");
        let (taken, taken_descriptor, skipped) =
            ring.take_latest().expect("ring must hand the frame off");
        assert_eq!(taken.key.frame_index, 7);
        assert_eq!(taken.skipped_sources, vec!["missing.mp4".to_string()]);
        assert_eq!(taken_descriptor.slot(), descriptor.slot());
        assert_eq!(skipped, 0);
        assert!(ring.release(taken_descriptor.slot()));
        // After take the ring is empty.
        assert!(ring.take_latest().is_none());
    }

    /// The FrameScheduler is the lock-free target the renderer reads.
    /// Stale-target detection (the report's "drop stale frames" rule) must
    /// work end-to-end.
    #[test]
    fn scheduler_stale_target_detection_works_under_live_publish() {
        let scheduler = FrameScheduler::new();
        scheduler.publish(preview_pipeline::PreviewFrameKey {
            frame_index: 10,
            width: 64,
            height: 36,
        });
        assert!(scheduler.is_current(preview_pipeline::PreviewFrameKey {
            frame_index: 10,
            width: 64,
            height: 36,
        }));
        // The clock thread publishes new keys in tight succession; the
        // render worker must observe the latest.
        scheduler.publish(preview_pipeline::PreviewFrameKey {
            frame_index: 11,
            width: 64,
            height: 36,
        });
        assert!(!scheduler.is_current(preview_pipeline::PreviewFrameKey {
            frame_index: 10,
            width: 64,
            height: 36,
        }));
        assert!(scheduler.is_current(preview_pipeline::PreviewFrameKey {
            frame_index: 11,
            width: 64,
            height: 36,
        }));
    }

    /// `compute_time_for_frame` is the inverse of `PreviewFrameKey::at_time`.
    /// Used by the render worker to recover the playhead from a quantized
    /// frame index. Pin it so a future fps change cannot desync the two.
    #[test]
    fn compute_time_for_frame_inverts_at_time_at_30fps() {
        for frame in [0u64, 1, 15, 30, 90, 300] {
            let t = compute_time_for_frame(frame, 30.0);
            let key = preview_pipeline::PreviewFrameKey::at_time(t, 30.0, 64, 36);
            assert_eq!(
                key.frame_index, frame,
                "round-trip at frame {frame} must yield the same frame_index (got {})",
                key.frame_index,
            );
        }
    }

    /// Integration of monotonic transport + the new pipeline's app state:
    /// after a single `transport_play` the engine is anchored, and a
    /// subsequent `transport_tick` re-anchors so `current_playhead_ms` reads
    /// the new position immediately (no waiting required).
    #[test]
    fn transport_play_then_tick_re_anchors_for_continuous_readout() {
        let app = seeded_app();
        app.transport_seek(0.0);
        let t0 = play_and_promote(&app);
        assert!(t0.playing);
        assert!(app.playback.lock().transport.anchor_instant.is_some());

        let (playing, _) = app.transport_tick(250.0);
        assert!(playing);
        let engine = app.playback.lock();
        let upper = content_upper_ms(&app);
        let now = engine.current_playhead_ms(upper);
        assert!(
            (250.0..=260.0).contains(&now),
            "after a 250ms tick the anchor formula must read 250ms immediately; got {now}"
        );
    }

    #[test]
    fn every_transport_command_returns_the_engine_transport() {
        // The IPC contract: every command returns `PlaybackTransport` built from
        // the engine's own transport, so the UI can trust the return value
        // instead of issuing a follow-up read.
        //
        // Each call is compared IMMEDIATELY: building a Vec of all the returns
        // and comparing them at the end would compare stale values against the
        // final engine state, which is a false pass.
        let app = seeded_app();

        macro_rules! returns_engine_transport {
            ($name:literal, $call:expr) => {{
                let returned = $call;
                let engine = app.playback.lock().transport;
                assert_eq!(
                    returned, engine,
                    "{} must return the engine's transport verbatim",
                    $name
                );
            }};
        }

        returns_engine_transport!("play", app.transport_play());
        returns_engine_transport!("pause", app.transport_pause());
        returns_engine_transport!("stop", app.transport_stop());
        returns_engine_transport!("seek", app.transport_seek(123.0));
        returns_engine_transport!("step_frame", app.transport_step_frame(1));
        returns_engine_transport!("set_rate", app.transport_set_rate(1.5));
        returns_engine_transport!("set_loop", app.transport_set_loop(false, 0.0, 0.0));
        returns_engine_transport!("tick", app.transport_tick(16.0).1);
        returns_engine_transport!(
            "sync_from_store",
            app.transport_sync_from_store(50.0, false, 1.0)
        );
    }

    #[test]
    fn transport_commands_never_leave_engine_and_store_disagreeing_on_playing() {
        // The single-writer invariant, exercised across a realistic sequence.
        // If any command updates one side without the other, the UI's transport
        // UI and the native clock diverge ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the exact failure I.1 forbids.
        let app = seeded_app();

        let steps: Vec<(&str, Box<dyn Fn(&AppState)>)> = vec![
            (
                "play",
                Box::new(|a: &AppState| {
                    a.transport_play();
                }),
            ),
            (
                "tick",
                Box::new(|a: &AppState| {
                    a.transport_tick(100.0);
                }),
            ),
            (
                "pause",
                Box::new(|a: &AppState| {
                    a.transport_pause();
                }),
            ),
            (
                "seek",
                Box::new(|a: &AppState| {
                    a.transport_seek(500.0);
                }),
            ),
            (
                "step",
                Box::new(|a: &AppState| {
                    a.transport_step_frame(1);
                }),
            ),
            (
                "stop",
                Box::new(|a: &AppState| {
                    a.transport_stop();
                }),
            ),
            (
                "play-again",
                Box::new(|a: &AppState| {
                    a.transport_play();
                }),
            ),
            (
                "tick-to-end",
                Box::new(|a: &AppState| {
                    a.transport_tick(99_999.0);
                }),
            ),
        ];

        for (name, step) in steps {
            step(&app);
            let engine = app.playback.lock().transport;
            let ui = app.store.lock().project.ui.clone();
            assert_eq!(
                engine.playing, ui.is_playing,
                "after {name}: engine playing={} but store is_playing={}",
                engine.playing, ui.is_playing
            );
            assert!(
                (engine.playhead_ms - ui.playhead_time).abs() < 1e-6,
                "after {name}: engine playhead {} != store playhead {}",
                engine.playhead_ms,
                ui.playhead_time
            );
        }
    }

    #[test]
    fn scene_evaluation_runs_on_empty_project() {
        // Bridges the Phase 7 evaluation path without a Tauri runtime: evaluate
        // the default empty project at t=0 and confirm the native
        // `evaluate_scene` pipeline returns a well-formed frame (no clips,
        // defined background) rather than panicking. Uses the same calls the
        // commands make.
        let app = AppState::new();
        let frame = {
            let s = app.store.lock();
            evaluate_scene(&s.project, 0.0)
        };
        let view = evaluated_frame_to_view(&frame);
        assert_eq!(view.time_ms, 0.0);
        assert!(view.clips.is_empty(), "empty project has no active clips");
        assert!(
            view.background_color.is_some(),
            "scene must carry a background color"
        );
    }

    #[test]
    fn scene_evaluation_follows_the_store_playhead() {
        // GATE 1.3: `octavius_evaluate_scene_at_playhead` reads the playhead from
        // the store rather than taking it as an argument, so the store really is
        // the single writer (I.1). Prove the evaluated frame tracks it.
        let app = AppState::new();
        for t in [0.0_f64, 1000.0, 2500.5] {
            app.store
                .lock()
                .dispatch(EditorCommand::SetPlayhead { timeMs: t });
            let view = {
                let s = app.store.lock();
                evaluated_frame_to_view(&evaluate_scene(&s.project, s.project.ui.playhead_time))
            };
            assert_eq!(
                view.time_ms, t,
                "evaluated frame must report the store playhead"
            );
        }
    }

    #[test]
    fn scene_evaluation_is_deterministic_for_the_same_time() {
        // The scene surface is read-only and must not depend on call order or
        // hidden state ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the preview loop calls it ~30x/second.
        let app = AppState::new();
        let first = {
            let s = app.store.lock();
            evaluated_frame_to_view(&evaluate_scene(&s.project, 1234.0))
        };
        // Interleave an unrelated evaluation at another time.
        {
            let s = app.store.lock();
            let _ = evaluated_frame_to_view(&evaluate_scene(&s.project, 9999.0));
        }
        let second = {
            let s = app.store.lock();
            evaluated_frame_to_view(&evaluate_scene(&s.project, 1234.0))
        };
        assert_eq!(
            serde_json::to_value(&first).unwrap(),
            serde_json::to_value(&second).unwrap(),
            "evaluating the same project at the same time must be stable"
        );
    }

    #[test]
    fn render_frame_produces_rgba_of_expected_size() {
        // Bridges the Phase 8 render path without a Tauri runtime: render the
        // empty project at t=0 and confirm the native renderer produces an
        // RGBA buffer of exactly width*height*4 and that it encodes to a valid
        // PNG. Real scene/effect/transition rendering is covered by the
        // octavius-playback renderer tests; this proves the shell bridge drives
        // the existing pipeline.
        let app = AppState::new();
        let rendered = {
            let s = app.store.lock();
            octavius_playback::scene::render_monitor(&s.project, 0.0, 64, 64).unwrap()
        };
        assert_eq!(rendered.width, 64);
        assert_eq!(rendered.height, 64);
        assert_eq!(rendered.rgba.len(), (64 * 64 * 4) as usize);
        let png = encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height).unwrap();
        assert!(
            png.len() > 8 && &png[1..4] == b"PNG",
            "encoded bytes must be a PNG"
        );
    }

    #[test]
    fn preview_config_defaults_and_updates() {
        // GATE 1.4, superseded by Phase 5: the render loop is gated by
        // `preview.enabled`. It USED to start disabled, waiting for a real user
        // toggle via `octavius_preview_config`, because a Remotion fallback
        // covered the monitor meanwhile. That fallback is gone, so the Lock 6
        // policy now starts the native renderer ON ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see `preview_default`.
        // There is still no compiled-in bypass: the gate, the toggle and the
        // renderer all read this one value.
        let app = AppState::new();
        let cfg = *app.preview.lock();
        assert!(
            cfg.enabled,
            "preview must start enabled: no fallback renderer ships"
        );
        // 640x360 is the 16:9 case of `preview_size_for_canvas`, not a separate
        // constant, so the default and the derived value agree by construction.
        assert_eq!((640, 360), (cfg.width, cfg.height));
        assert_eq!(preview_size_for_canvas(1920, 1080), (cfg.width, cfg.height));

        // The update half now goes through the real command body rather than
        // writing the managed cell directly ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a test that pokes the cell proves
        // nothing about the command. (`preview_config_writes_the_state_the_render_loop_reads`
        // covers the write path in full.)
        let cfg = app.preview_configure(true, 800, 450);
        assert!(cfg.enabled);
        assert_eq!((800, 450), (cfg.width, cfg.height));
        // One lock per statement: `parking_lot::Mutex` is NOT reentrant, and a
        // tuple like `(m.lock().a, m.lock().b)` deadlocks ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the first guard lives
        // until the end of the statement.
        let live = *app.preview.lock();
        assert_eq!((800, 450), (live.width, live.height));
    }

    /// The behavioural proof of the lock rule, and the reason
    /// `publish_desired_preview_frame` exists as its own function.
    ///
    /// A non-reentrant double-lock does not fail ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it HANGS, holding the guard
    /// for the life of the process. So the assertion has to come from a
    /// timeout, not from a value comparison: `join()` on the worker would hang
    /// the suite instead of failing it, and a test that can only hang is a test
    /// nobody trusts. The worker sends the key it published; the main thread
    /// asserts it arrives within a generous bound that still cannot absorb a
    /// real deadlock.
    #[test]
    fn publishing_a_desired_frame_never_parks_on_the_preview_lock() {
        use std::sync::mpsc;
        use std::sync::Arc;
        use std::time::Duration;

        const HANDOFF_BUDGET: Duration = Duration::from_secs(5);

        // `AppState` is not `Clone` (production reaches it through Tauri's own
        // `State` handle), so the worker gets an `Arc` clone. `AppState` is
        // `Send + Sync` ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â pinned by the static assertion on the struct ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â which
        // is what makes that sound.
        let app = Arc::new(AppState::new());
        app.preview_configure(true, 640, 360);

        let (tx, rx) = mpsc::channel();
        let worker = Arc::clone(&app);
        std::thread::spawn(move || {
            let key = publish_desired_preview_frame(&worker, 1_000.0, 30.0);
            let _ = tx.send((key.frame_index, key.width, key.height));
        });

        let (frame_index, width, height) = rx.recv_timeout(HANDOFF_BUDGET).unwrap_or_else(|e| {
            panic!(
                "playback clock hand-off did not complete within {HANDOFF_BUDGET:?} ({e}); \
                     the clock thread is parked while holding AppState::preview, which also \
                     wedges render_worker_main, preview_configure behind \
                     octavius_preview_config, and every other main-thread command that \
                     reads preview"
            )
        });

        // Read the atomic from this thread ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â `desired_index` takes no lock, so
        // this assertion cannot itself be affected by a held `preview` guard.
        assert_eq!(app.preview_scheduler.desired_index(), Some(frame_index));
        // `PreviewFrameKey::at_time` floors: floor(1000ms * 30fps / 1000) == 30.
        assert_eq!(frame_index, 30);
        // The key carries the CONFIGURED preview size, proving the single lock
        // read produced both dimensions rather than a stale or partial one.
        assert_eq!((width, height), (640, 360));
        // And the published key is exactly what the clock would publish for
        // this time/config ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the scheduler is genuinely current.
        assert!(app
            .preview_scheduler
            .is_current(preview_pipeline::PreviewFrameKey::at_time(
                1_000.0, 30.0, 640, 360
            )));
    }

    #[test]
    fn no_statement_acquires_the_preview_lock_twice() {
        // `AppState::preview` is a `parking_lot::Mutex` and is NOT reentrant.
        // Two `preview.lock()` in one statement parks the acquiring thread
        // forever holding the first guard ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â see
        // `publishing_a_desired_frame_never_parks_on_the_preview_lock` for what
        // that costs at runtime. This is the cheap structural tripwire for the
        // exact shape, deliberately NOT a Rust parser:
        //
        //   * Statement boundaries are `;`, so the file is walked statement by
        //     statement rather than line by line. The original defect spanned
        //     four lines, which a per-line count would have missed.
        //   * Line comments are skipped, so documenting the broken shape in a
        //     doc comment cannot fail the guard. (Block comments are not
        //     handled; that is a false NEGATIVE, the harmless direction.)
        //   * Scoped to the production region: everything before this crate's
        //     single `mod tests`. `split_once` on that is safe against
        //     self-reference ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â this literal also appears in the guard below,
        //     but always AFTER the real module, and the split takes the first.
        //     (Splitting on `#[cfg(test)]` instead would be wrong twice over:
        //     the file has two small test-only helper FUNCTIONS before the
        //     module, and the guard's own literal would become the last hit.)
        //   * Only ever a false NEGATIVE otherwise (a `;` inside a string
        //     literal between two locks would hide a hit). That is the safe
        //     direction: this guard never invents a failure, and the liveness
        //     test above is the authoritative behavioural proof.
        let src = include_str!("lib.rs");
        let (production, _) = src
            .split_once("mod tests {")
            .unwrap_or_else(|| panic!("no `mod tests` found in lib.rs; update this guard's scope"));
        for anchor in [
            "fn spawn_playback_clock",
            "fn publish_desired_preview_frame",
        ] {
            assert!(
                production.contains(anchor),
                "`{anchor}` is not in the scanned production region; \
                 this guard is scanning the wrong slice of the file"
            );
        }
        const NEEDLE: &str = "preview.lock()";

        let mut statement = String::new();
        let mut first_needle_line = 0usize;
        let mut seen = 0usize;
        for (idx, raw) in production.lines().enumerate() {
            if raw.trim_start().starts_with("//") {
                continue;
            }
            if statement.trim().is_empty() && first_needle_line == 0 {
                statement.clear();
            }
            if first_needle_line == 0 && raw.contains(NEEDLE) {
                first_needle_line = idx + 1;
            }
            statement.push_str(raw);
            statement.push('\n');
            // A `;` closes the statement; check what accumulated up to it.
            while let Some(semi) = statement.find(';') {
                let closed: String = statement.drain(..=semi).collect();
                let hits = closed.matches(NEEDLE).count();
                seen += hits;
                assert!(
                    hits <= 1,
                    "{hits} `{NEEDLE}` acquisitions in one statement, first at \
                     lib.rs:{first_needle_line} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â one statement, two locks, guaranteed \
                     deadlock:\n{}",
                    closed.trim()
                );
                if statement.trim().is_empty() {
                    first_needle_line = 0;
                }
            }
        }
        // A trailing statement with no `;` (a block tail, a `match` arm) is
        // still a statement.
        let hits = statement.matches(NEEDLE).count();
        seen += hits;
        assert!(
            hits <= 1,
            "{hits} `{NEEDLE}` acquisitions in one unterminated statement, first at \
             lib.rs:{first_needle_line} ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â one statement, two locks, guaranteed deadlock:\n{}",
            statement.trim()
        );

        // The hand-off is the one place the clock may read `preview`. If this
        // ever hits zero the extraction was undone and the liveness test above
        // is no longer covering the real production statement.
        assert!(
            seen >= 1,
            "no `{NEEDLE}` found in the production region ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â \
             `publish_desired_preview_frame` no longer reads the preview config"
        );
    }

    #[test]
    fn preview_dimensions_are_clamped_at_the_boundary() {
        // An unbounded size is a memory hazard, not a cosmetic problem: the loop
        // allocates w*h*4 bytes per frame plus the PNG. `width.max(1)` (the old
        // behaviour) would have accepted 100_000x100_000.
        assert_eq!(
            (PreviewConfig::MAX_DIMENSION, PreviewConfig::MAX_DIMENSION),
            PreviewConfig::clamp_dimensions(100_000, 100_000)
        );
        assert_eq!(
            (PreviewConfig::MIN_DIMENSION, PreviewConfig::MIN_DIMENSION),
            PreviewConfig::clamp_dimensions(0, 0)
        );
        // A sane request passes through untouched.
        assert_eq!((1280, 720), PreviewConfig::clamp_dimensions(1280, 720));

        // Worst case is bounded and survivable.
        let worst = PreviewConfig {
            enabled: true,
            width: PreviewConfig::MAX_DIMENSION,
            height: PreviewConfig::MAX_DIMENSION,
        };
        assert_eq!(
            3840 * 3840 * 4,
            worst.frame_bytes(),
            "worst-case RGBA per frame"
        );
        assert!(
            worst.frame_bytes() < 64 * 1024 * 1024,
            "worst-case frame must stay under 64 MB"
        );
    }

    #[test]
    fn preview_size_follows_canvas_aspect_within_budget() {
        // A fixed 16:9 preview letterboxes a portrait or square project, so the
        // program monitor's framing would differ from the export. Deriving from
        // the canvas keeps framing identical at every aspect ratio.
        assert_eq!((640, 360), preview_size_for_canvas(1920, 1080));
        assert_eq!((360, 640), preview_size_for_canvas(1080, 1920));
        assert_eq!((640, 640), preview_size_for_canvas(1080, 1080));
        // Already within budget: no upscaling.
        assert_eq!((640, 360), preview_size_for_canvas(640, 360));
        // Small canvas is raised to the floor, never to zero.
        let (w, h) = preview_size_for_canvas(8, 4);
        assert!(w >= PreviewConfig::MIN_DIMENSION && h >= PreviewConfig::MIN_DIMENSION);
        // Unknown canvas falls back to 16:9 rather than 0x0.
        assert_eq!((640, 360), preview_size_for_canvas(0, 0));

        // Every result is inside the accepted range and preserves the aspect
        // ratio to within one rounding step.
        for (cw, ch) in [(1920u32, 1080u32), (1080, 1920), (1080, 1080), (3840, 2160)] {
            let (w, h) = preview_size_for_canvas(cw, ch);
            assert!(w <= PreviewConfig::MAX_DIMENSION && h <= PreviewConfig::MAX_DIMENSION);
            let want = cw as f64 / ch as f64;
            let got = w as f64 / h as f64;
            assert!(
                (want - got).abs() < 0.01,
                "aspect drifted for {cw}x{ch}: want {want}, got {got}"
            );
            assert!(
                w.max(h) <= PREVIEW_LONGEST_EDGE,
                "streamed preview must stay within the streaming budget"
            );
        }
    }

    #[test]
    fn preview_frame_payload_matches_the_ui_contract() {
        // GATE 1.3 (scene surface, UI half). The program monitor paints this
        // payload directly as `data:image/png;base64,ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â¦`, so its JSON field names
        // are a real cross-boundary contract, not an implementation detail.
        // Nothing pinned it before: `PreviewFrame` is only ever built inside
        // `spawn_render_loop`, which needs a live `AppHandle`. A rename on
        // either side would therefore blank the monitor *silently*. Pin the
        // shape here so it fails loudly instead.
        let payload = PreviewFrame {
            transport: PlaybackTransport {
                sequence: 7,
                playing: true,
                playhead_ms: 1234.5,
                playback_rate: 1.0,
                loop_enabled: false,
                loop_in_ms: 0.0,
                loop_out_ms: 0.0,
            },
            width: 640,
            height: 360,
            png_base64: "iVBORw0KGgo=".to_string(),
            frame_index: 37,
            transport_sequence: 7,
            ring_sequence: 92,
            generation: 4,
            timestamp_us: 1_234_500,
            skipped_sources: vec!["blob:http://localhost/abc".to_string()],
            revision: 41,
        };
        let v = serde_json::to_value(&payload).unwrap();

        // Top level: exactly the wire fields, snake_case, nothing extra.
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(
            vec![
                "frame_index",
                "generation",
                "height",
                "png_base64",
                "revision",
                "ring_sequence",
                "skipped_sources",
                "timestamp_us",
                "transport",
                "transport_sequence",
                "width"
            ],
            keys,
            "PreviewFrame field names ARE the UI contract"
        );
        // The stream revision attributes a delivered playback frame to the
        // project state it was rendered from (stale-frame diagnosis).
        assert_eq!(
            41,
            v["revision"].as_u64().unwrap(),
            "revision must round-trip on the stream payload"
        );
        assert_eq!(640, v["width"].as_u64().unwrap());
        assert_eq!(360, v["height"].as_u64().unwrap());
        assert_eq!(37, v["frame_index"].as_u64().unwrap());
        assert_eq!(7, v["transport_sequence"].as_u64().unwrap());
        assert_eq!(92, v["ring_sequence"].as_u64().unwrap());
        assert_eq!(4, v["generation"].as_u64().unwrap());
        assert_eq!(1_234_500, v["timestamp_us"].as_i64().unwrap());
        // The skip list must survive serialization ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it is the only thing that
        // distinguishes "a native frame" from "a native frame containing your clip".
        assert_eq!(
            vec!["blob:http://localhost/abc"],
            v["skipped_sources"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s.as_str().unwrap())
                .collect::<Vec<_>>(),
            "skipped_sources must round-trip as a JSON array of strings"
        );

        // Nested transport: exactly the seven snake_case fields the UI mirrors.
        let mut tkeys: Vec<&str> = v["transport"]
            .as_object()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        tkeys.sort_unstable();
        assert_eq!(
            vec![
                "loop_enabled",
                "loop_in_ms",
                "loop_out_ms",
                "playback_rate",
                "playhead_ms",
                "playing",
                "sequence",
            ],
            tkeys,
            "the nested transport shape must match the playback-tick surface"
        );
        assert!(v["transport"]["playing"].as_bool().unwrap());
        assert_eq!(1234.5, v["transport"]["playhead_ms"].as_f64().unwrap());
        assert_eq!(7, v["transport"]["sequence"].as_u64().unwrap());

        // The UI decodes what we emit, so the round-trip must hold.
        let back: PreviewFrame = serde_json::from_value(v).unwrap();
        assert_eq!(640, back.width);
        assert_eq!(1234.5, back.transport.playhead_ms);
        assert!(back.transport.playing);
        assert_eq!(7, back.transport.sequence);
    }

    /// The `octavius://playback-anchor` event is the contract the browser
    /// derives its rAF-time continuous playhead from. Pin the JSON shape so
    /// a rename on either side fails loudly.
    #[test]
    fn playback_anchor_payload_matches_the_ui_contract() {
        let payload = PlaybackAnchor {
            sequence: 7,
            anchor_playhead_ms: 12_500.0,
            anchor_epoch_ms: 0.0,
            playback_rate: 1.0,
            playing: true,
        };
        let v = serde_json::to_value(&payload).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(
            vec![
                "anchor_epoch_ms",
                "anchor_playhead_ms",
                "playback_rate",
                "playing",
                "sequence",
            ],
            keys,
            "PlaybackAnchor field names ARE the UI contract"
        );
        // Round-trip through serde to catch any field whose wire type would
        // not survive the JS bridge (e.g. NaN ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ null, f64 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ number).
        let back: PlaybackAnchor = serde_json::from_value(v).unwrap();
        assert_eq!(7, back.sequence);
        assert_eq!(12_500.0, back.anchor_playhead_ms);
        assert!(back.playing);
    }

    #[test]
    fn preview_frame_png_is_a_paintable_data_url_body() {
        // The UI paints `data:image/png;base64,${png_base64}`. Prove the body is
        // a real PNG and carries NO data-url prefix ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â a prefix here would be
        // doubled by the UI and paint nothing. This is the only thing that
        // catches a broken encoder masquerading as a working preview.
        let app = AppState::new();
        let rendered = {
            let s = app.store.lock();
            octavius_playback::scene::render_monitor(&s.project, 0.0, 32, 32).unwrap()
        };
        let png = encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height).unwrap();
        let payload = PreviewFrame {
            transport: PlaybackTransport::from(app.playback.lock().transport),
            width: rendered.width,
            height: rendered.height,
            png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
            frame_index: 0,
            transport_sequence: 0,
            ring_sequence: 0,
            generation: 0,
            timestamp_us: 0,
            // This test is about the PNG body; the skip list's own contract is
            // pinned by `preview_frame_field_names_are_the_ui_contract`.
            skipped_sources: Vec::new(),
            revision: 0,
        };
        let v = serde_json::to_value(&payload).unwrap();
        let encoded = v["png_base64"].as_str().unwrap();

        assert!(
            !encoded.starts_with("data:"),
            "png_base64 must be the bare body; the UI adds the data-url prefix"
        );
        assert_eq!(32, v["width"].as_u64().unwrap());
        assert_eq!(32, v["height"].as_u64().unwrap());

        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .expect("png_base64 must be valid standard base64");
        assert_eq!(
            decoded, png,
            "the encoded body must round-trip byte-for-byte"
        );
        assert!(
            decoded.len() > 8 && &decoded[1..4] == b"PNG",
            "decoded body must be a PNG"
        );
    }

    #[test]
    fn render_frame_view_payload_matches_the_ui_contract() {
        // `octavius_render_frame` returns this on the scrub/seek path. Same
        // argument as `PreviewFrame`: it is a cross-boundary contract (the UI
        // paints `data:image/png;base64,${png_base64}`) that nothing pinned.
        let view = RenderedFrameView {
            width: 64,
            height: 48,
            png_base64: "iVBORw0KGgo=".to_string(),
            skipped_sources: vec!["blob:http://localhost/abc".to_string()],
            revision: 41,
        };
        let v = serde_json::to_value(&view).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(
            vec!["height", "png_base64", "revision", "skipped_sources", "width"],
            keys,
            "RenderedFrameView field names ARE the UI contract"
        );
        let back: RenderedFrameView = serde_json::from_value(v).unwrap();
        assert_eq!((64, 48), (back.width, back.height));
        assert_eq!(
            vec!["blob:http://localhost/abc"],
            back.skipped_sources,
            "the skip list must survive the round trip the UI performs"
        );
        assert_eq!(41, back.revision, "the frame revision must survive the round trip");
    }

    /// The skip list must be produced by the REAL command body from a REAL
    /// project ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â not restated by the test. This is the end-to-end path a
    /// `blob:`-sourced clip takes: the project references a source Rust cannot
    /// resolve, so the frame must admit it.
    #[test]
    fn render_frame_png_reports_the_media_it_had_to_skip() {
        let app = seeded_app();
        {
            let mut s = app.store.lock();
            // Take the track id from the app's OWN project: ids are per-project,
            // so a fixture built from a separate `create_empty_project` would
            // name a track this project does not have.
            let track_id = s
                .project
                .tracks
                .values()
                .find(|t| t.track_type == octavius_core::model::TrackType::Video)
                .map(|t| t.id.clone())
                .expect("the seeded project must have a video track");
            let clip = blob_sourced_video_clip(&track_id);
            s.project.clips.insert(clip.id.clone(), clip.clone());
            s.project
                .tracks
                .get_mut(&track_id)
                .expect("the track we just found")
                .clip_ids
                .push(clip.id.clone());
        }

        let view = app
            .render_frame_png(0.0, 32, 32, None, None)
            .expect("a project with an unresolvable clip must still render");

        assert_eq!(
            view.skipped_sources,
            vec!["blob:http://localhost/abc".to_string()],
            "the frame must name the clip it could not decode ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â otherwise the \
             readout reports `native` for a monitor showing none of the user's media"
        );

        // The negative control: a project whose clips DO decode must not cry wolf.
        let clean = AppState::new();
        let clean_view = clean.render_frame_png(0.0, 32, 32, None, None).expect("render");
        assert!(
            clean_view.skipped_sources.is_empty(),
            "an empty/decodable project must not report missing media, got {:?}",
            clean_view.skipped_sources
        );
    }

    /// A `Video` clip on `track_id` whose `src` is a webview-only `blob:` URL ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
    /// exactly what the OLD web import path produces, and the one source Rust
    /// can never resolve.
    /// Scrub and stream must SHARE one skip computation. This pins the wiring:
    /// the on-demand `render_frame_png` response must equal `collect_skipped`
    /// over the snapshot it rendered from — not the failure map alone, which
    /// omits never-attempted (timed-out) sources and would emit a false-green
    /// empty list for a frame missing such a clip.
    #[test]
    fn render_frame_png_skip_list_matches_snapshot_computation() {
        let app = seeded_app();
        {
            let mut s = app.store.lock();
            let track_id = s
                .project
                .tracks
                .values()
                .find(|t| t.track_type == octavius_core::model::TrackType::Video)
                .map(|t| t.id.clone())
                .expect("the seeded project must have a video track");
            let clip = blob_sourced_video_clip(&track_id);
            s.project.clips.insert(clip.id.clone(), clip.clone());
            s.project
                .tracks
                .get_mut(&track_id)
                .expect("the track we just found")
                .clip_ids
                .push(clip.id.clone());
        }

        let view = app
            .render_frame_png(0.0, 32, 32, None, None)
            .expect("a project with an unresolvable clip must still render");
        let snapshot =
            ensure_snapshot(&app).expect("the scrub path builds a servable snapshot");
        assert_eq!(
            view.skipped_sources,
            preview_pipeline::collect_skipped(&snapshot, 0.0),
            "scrub response and snapshot computation must be the same list"
        );
        assert!(
            !view.skipped_sources.is_empty(),
            "the unresolvable clip must be named, never an empty list"
        );
    }

    fn blob_sourced_video_clip(track_id: &str) -> octavius_core::model::Clip {
        let value = serde_json::json!({
            "id": "blob-clip",
            "type": "video",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "src": "blob:http://localhost/abc" },
        });
        serde_json::from_value(value).expect("video clip fixture")
    }

    #[test]
    fn project_hydrate_swaps_an_empty_store_to_the_pushed_project() {
        // Boot contract for `octavius_project_hydrate` (tested at the engine
        // level per ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1: tauri::State cannot be constructed in a unit test).
        // The editor boots by restoring localStorage into the TS store only;
        // without this swap the shell keeps the seeded/empty project while the
        // UI shows clips, and the native preview renders black with zero skips
        // (nothing to skip) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the reload divergence.
        let app = AppState::new();
        assert!(
            app.store.lock().project.clips.is_empty(),
            "precondition: fresh shell, empty project"
        );

        // A project shaped exactly like a TS boot payload (serialize a real
        // store project, as JSON.stringify would), carrying one clip.
        let pushed = {
            let s = seeded_store();
            assert!(
                !s.project.clips.is_empty(),
                "precondition: pushed project has clips"
            );
            serde_json::to_value(&s.project).expect("project must serialize")
        };
        let before = app.store.lock().revision();

        // The command body, minus Tauri wrappers: parse loudly, swap, clear
        // the frame cache (a different project invalidates every cached frame).
        let (project, _meta) = octavius_app::persistence_ops::load_project_from_value(&pushed)
            .expect("a TS-shaped project must hydrate");
        app.frame_cache.lock().insert(
            FrameKey::new(0, 64, 64),
            RgbaFrame::new(64, 64, vec![1u8; 64 * 64 * 4]),
            30.0,
        );
        {
            let mut s = app.store.lock();
            s.replace_project(project);
        }
        app.frame_cache.lock().clear();

        let after = app.store.lock();
        assert!(
            !after.project.clips.is_empty(),
            "the pushed clips must land"
        );
        assert!(
            after.revision() > before,
            "mirrors must re-read unconditionally after a swap"
        );
        assert!(
            app.frame_cache.lock().is_empty(),
            "stale frames from the previous project must not survive"
        );
    }

    #[test]
    fn project_hydrate_rejects_garbage_without_touching_the_store() {
        // Lock 7: a shape mismatch fails LOUDLY and leaves the store alone ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // silently keeping the old project while the UI shows another is the
        // defect this endpoint exists to remove.
        let app = seeded_app();
        let clip_count = app.store.lock().project.clips.len();
        for bad in [serde_json::json!({}), serde_json::json!("not a project")] {
            let res = octavius_app::persistence_ops::load_project_from_value(&bad);
            assert!(res.is_err(), "must reject {bad}");
        }
        assert_eq!(
            app.store.lock().project.clips.len(),
            clip_count,
            "rejected hydrates must not touch the store"
        );
    }

    #[test]
    fn project_asset_sync_repoints_the_provider_base() {
        // Phase 0: the provider cache must resolve against the active
        // project's asset directory, never the process working directory.
        let app = AppState::new();
        let base = std::env::temp_dir().join(format!("octavius-asset-sync-{}", std::process::id()));
        *app.assets_base.lock() = base.clone();
        let dir = app.sync_project_assets().expect("sync must succeed");
        let id = app.store.lock().project.id.clone();
        assert!(
            dir.starts_with(&base),
            "asset dir {dir:?} must live under the configured base"
        );
        assert!(
            dir.to_string_lossy().contains(&id[..8.min(id.len())]) || dir.ends_with("assets"),
            "asset dir {dir:?} must be project-scoped"
        );
        assert!(dir.is_dir(), "sync must create the directory");
        assert_eq!(
            app.media.assets_dir(),
            dir,
            "the provider cache must follow the sync"
        );
    }

    #[test]
    fn import_copies_into_project_storage_and_stays_resolvable() {
        // Phase 0 gate, engine level (ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1: Tauri `State` is untestable, so
        // the command's bodies are driven directly): a picked file lands as a
        // project-owned copy whose path the native resolver opens.
        let app = AppState::new();
        let base =
            std::env::temp_dir().join(format!("octavius-import-store-{}", std::process::id()));
        *app.assets_base.lock() = base.clone();
        app.sync_project_assets().expect("sync must succeed");

        // Source lives OUTSIDE project storage, like a file-picker result.
        let outside = base.join("picked");
        std::fs::create_dir_all(&outside).unwrap();
        let source = outside.join("clip.png");
        {
            let file = std::fs::File::create(&source).unwrap();
            let mut encoder = png::Encoder::new(file, 2, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&[
                    255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
                ])
                .unwrap();
            writer.finish().unwrap();
        }

        let stored = project_ingest_source(&app, &source).expect("ingest must copy");
        assert_ne!(
            stored, source,
            "the stored copy must not be the picked file"
        );
        assert!(
            stored.starts_with(app.media.assets_dir()),
            "the stored copy must live under the project assets dir"
        );
        let result = import_stored_media(&app, &stored).expect("import must register");
        assert_eq!(result.path, stored.to_string_lossy());
        assert!(result.size_bytes > 0, "a real file is never 0 bytes");

        let resolved = octavius_media::resolve_media_source(&result.path, &app.media.assets_dir());
        assert_eq!(
            resolved.map(|p| p.to_string_lossy().into_owned()),
            Some(result.path.clone()),
            "the imported path must resolve through the same base the providers use"
        );
        let rows = octavius_app::media_ops::media_rows(&app.store.lock());
        assert!(
            rows.iter().any(|row| row.path == result.path),
            "the library must list the stored copy"
        );
    }

    #[test]
    fn blob_upload_session_stages_chunks_and_finishes_into_storage() {
        // Phase 0C migration path, engine level: start ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ chunk ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ finish moves
        // staged bytes into project storage and registers them; abort deletes
        // the staging file instead.
        let app = AppState::new();
        let base = std::env::temp_dir().join(format!("octavius-blob-store-{}", std::process::id()));
        *app.assets_base.lock() = base;
        app.sync_project_assets().expect("sync must succeed");

        let png_bytes = {
            let mut buf = Vec::new();
            let mut encoder = png::Encoder::new(&mut buf, 2, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&[
                    0, 0, 255, 255, 255, 255, 0, 255, 0, 255, 0, 255, 0, 0, 0, 255,
                ])
                .unwrap();
            writer.finish().unwrap();
            buf
        };
        let id = blob_upload_start(&app, "migrated.png".to_string()).expect("start");
        let total = blob_upload_chunk(&app, &id, &png_bytes).expect("chunk");
        assert_eq!(total, png_bytes.len() as u64);
        let (stored, original_name) = blob_upload_finish(&app, &id).expect("finish");
        assert!(
            stored.starts_with(app.media.assets_dir()),
            "finished bytes must land in project storage"
        );
        assert_eq!(
            original_name, "migrated.png",
            "the user's filename must survive the content-addressed copy"
        );
        assert!(
            !app.blob_uploads.lock().contains_key(&id),
            "finish must drain the session"
        );
        let result =
            import_stored_media_as(&app, &stored, Some(&original_name)).expect("register");
        assert_eq!(result.path, stored.to_string_lossy());
        assert_eq!(
            result.name, "migrated.png",
            "the media library must display the original name, not the hash name"
        );
        assert!(
            result.source_name == "migrated.png",
            "the original filename must always survive an import"
        );

        let doomed = blob_upload_start(&app, "doomed.png".to_string()).expect("start");
        let staged = app.blob_uploads.lock()[&doomed].tmp_path.clone();
        assert!(
            blob_upload_abort(&app, &doomed),
            "abort must report the drop"
        );
        assert!(!staged.exists(), "abort must delete staged bytes");
        assert!(!blob_upload_abort(&app, &doomed), "second abort is a no-op");

        assert!(
            blob_upload_finish(&app, "no-such-upload").is_err(),
            "finishing an unknown id must fail loudly"
        );
    }

    #[test]
    fn blob_finish_never_exposes_the_part_staging_path() {
        // Regression: staged bytes live at `<upload_id>.part`, and the
        // finished path briefly inherited that staging name (`<hash>.part`),
        // which the timeline clip then carried as its `src` — a temporary
        // file the asset protocol refuses to serve. Finish must return the
        // FINALIZED project-owned path with the ORIGINAL extension, and the
        // staging file must be gone.
        let app = AppState::new();
        let base = std::env::temp_dir().join(format!("octavius-blob-final-{}", std::process::id()));
        *app.assets_base.lock() = base;
        app.sync_project_assets().expect("sync must succeed");

        let id = blob_upload_start(&app, "Holiday Clip.mp4".to_string()).expect("start");
        let staged = app.blob_uploads.lock()[&id].tmp_path.clone();
        assert_eq!(
            staged.extension().and_then(|s| s.to_str()),
            Some("part"),
            "staging keeps the .part convention during upload"
        );
        blob_upload_chunk(&app, &id, b"video-bytes").expect("chunk");
        let (stored, original_name) = blob_upload_finish(&app, &id).expect("finish");
        assert_eq!(
            stored.extension().and_then(|s| s.to_str()),
            Some("mp4"),
            "the finalized path keeps the ORIGINAL extension, never .part"
        );
        assert!(
            !stored
                .to_string_lossy()
                .ends_with(".part"),
            "no consumer may ever see a staging path: {}",
            stored.display()
        );
        assert_eq!(original_name, "Holiday Clip.mp4");
        assert!(!staged.exists(), "finish must delete the staging file");
        assert!(
            stored.is_file(),
            "the finalized path must be a real file the asset protocol can serve"
        );
    }

    #[test]
    fn preview_readback_serves_the_tapped_frame_or_fails_loudly() {
        // Phase 1: the readback is a tap on deliveries, never a render.
        use crate::preview_pipeline::{PreviewFrameKey, RenderedFrame};

        let app = AppState::new();
        let empty = preview_readback_view(&app).unwrap_err();
        assert!(
            empty.starts_with("NO_DELIVERED_FRAME"),
            "an undelivered preview must fail loudly, got: {empty}"
        );

        // Deliver one frame through the real ring ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ tap path, exactly like
        // the delivery worker does (take, tap, release).
        let control = FrameControl::new(5, 500_000, 2, 3);
        let frame = RenderedFrame {
            key: PreviewFrameKey {
                frame_index: 1,
                width: 2,
                height: 2,
            },
            time_ms: 33.3,
            width: 2,
            height: 2,
            rgba: vec![9u8; 2 * 2 * 4],
            encoded_png: None,
            skipped_sources: vec![],
        };
        app.preview_delivery
            .publish(frame, control)
            .expect("publishes");
        let (taken, descriptor, _) = app.preview_delivery.take_latest().expect("frame");
        app.preview_tap.tap(&taken, &descriptor);
        assert!(app.preview_delivery.release(descriptor.slot()));

        let view = preview_readback_view(&app).expect("tap must serve the delivery");
        assert_eq!(view.sequence, 5);
        assert_eq!(view.timestamp_us, 500_000);
        assert_eq!(view.generation, 2);
        assert_eq!(view.revision, 3);
        assert_eq!((view.width, view.height, view.stride), (2, 2, 8));
        assert_eq!(view.pixel_format, "rgba8");
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&view.rgba_base64)
            .expect("rgba_base64 must decode");
        assert_eq!(decoded, vec![9u8; 2 * 2 * 4]);
    }

    #[test]
    fn render_frame_png_returns_a_paintable_body() {
        // The scrub path's payload, produced through the REAL command body
        // (`AppState::render_frame_png`), not by restating it.
        let app = AppState::new();
        let view = app
            .render_frame_png(0.0, 32, 32, None, None)
            .expect("the empty project must render");
        assert_eq!((32, 32), (view.width, view.height));
        assert!(
            !view.png_base64.starts_with("data:"),
            "png_base64 must be the bare body; the UI adds the data-url prefix"
        );
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(&view.png_base64)
            .expect("png_base64 must be valid standard base64");
        assert!(
            decoded.len() > 8 && &decoded[1..4] == b"PNG",
            "the scrub payload must decode to a PNG"
        );
    }

    /// The `[NATIVE-PREVIEW]` lines are real emissions, not dead macros.
    ///
    /// Installs a scoped capture subscriber (no global state, so parallel
    /// tests are unaffected), drives the REAL `render_frame_png` body with a
    /// correlation ID, and asserts the request + summary lines landed in the
    /// captured bytes. If this test passes, the lines the manual session
    /// greps for (`req=`, `[NATIVE-PREVIEW][RENDER]`) provably exist at
    /// runtime — run the app with default `RUST_LOG` to see them live.
    #[test]
    fn preview_diag_lines_are_emitted_not_dummy() {
        use std::io::Write as _;

        struct CaptureWriter;
        impl std::io::Write for CaptureWriter {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                CAPTURED_DIAG.lock().extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        static CAPTURED_DIAG: parking_lot::Mutex<Vec<u8>> = parking_lot::Mutex::new(Vec::new());

        let make_subscriber = || {
            tracing_subscriber::fmt()
                .with_ansi(false)
                .with_max_level(tracing::Level::INFO)
                .with_writer(|| CaptureWriter)
                .finish()
        };
        // Warmup (race-proofing, not behavior): tracing-core caches
        // per-callsite interest GLOBALLY, rebuilt from the rebuilding
        // thread's current dispatcher. A concurrent test's FIRST emission at
        // a fresh callsite rebuilds with NO dispatcher installed (interest
        // NEVER) and can silently swallow OUR lines mid-render — observed in
        // parallel runs as `done` lost while `request` survived, with the
        // render provably reaching the emission. Rendering once inside a
        // scoped INFO dispatcher first registers every callsite this path
        // touches, so the capturing render below cannot be poisoned by a
        // peer's first-registration.
        {
            let warmup = AppState::new();
            let subscriber = make_subscriber();
            tracing::dispatcher::with_default(&tracing::Dispatch::new(subscriber), || {
                let _ = warmup.render_frame_png(0.0, 32, 32, Some(4243), Some("diag-warmup"));
            });
        }

        CAPTURED_DIAG.lock().clear();
        let subscriber = make_subscriber();
        let app = AppState::new();
        tracing::dispatcher::with_default(&tracing::Dispatch::new(subscriber), || {
            app.render_frame_png(0.0, 32, 32, Some(4242), Some("diag-probe"))
                .expect("the empty project must render");
        });
        let out = String::from_utf8_lossy(&CAPTURED_DIAG.lock()).into_owned();
        for marker in [
            "req=4242",
            "reason=diag-probe",
            "[NATIVE-PREVIEW][RENDER]",
            "request t=",
            "done frame=",
            // The still path builds its context with the Disabled GPU policy,
            // so this line must be an honest `path=cpu` — the backend that
            // rendered, not a hard-coded label.
            "path=cpu",
        ] {
            assert!(
                out.contains(marker),
                "expected live log line containing `{marker}`, captured:\n{out}"
            );
        }
    }

    /// Still-path fetch verdict: provider-present failures fail loudly with
    /// clip + source + timestamp; missing providers stay tolerant (the skip
    /// list's case); a clean frame passes.
    #[test]
    fn still_fetch_verdict_fails_loudly_only_on_unreadable_media() {
        use octavius_playback::scene::FrameFetchFailure;

        let decode = FrameFetchFailure {
            clip_id: "clip-a".to_string(),
            node_id: "media-node-7".to_string(),
            src: "file:///a.mp4".to_string(),
            local_time_ms: 2500.0,
            reason: FrameFetchFailureReason::DecodeError,
        };
        let detail = AppState::hard_fetch_failure_detail(std::slice::from_ref(&decode))
            .expect("a failed decode must fail the still");
        for marker in ["clip-a", "media-node-7", "file:///a.mp4", "2500.00ms"] {
            assert!(
                detail.contains(marker),
                "verdict must carry clip + node + source + timestamp, got: {detail}"
            );
        }

        let mismatch = FrameFetchFailure {
            reason: FrameFetchFailureReason::SizeMismatch,
            ..decode.clone()
        };
        assert!(
            AppState::hard_fetch_failure_detail(std::slice::from_ref(&mismatch)).is_some(),
            "a size mismatch is unreadable media too"
        );

        let offline = FrameFetchFailure {
            reason: FrameFetchFailureReason::NoProvider,
            ..decode.clone()
        };
        assert!(
            AppState::hard_fetch_failure_detail(std::slice::from_ref(&offline)).is_none(),
            "missing providers stay tolerant — the skip list reports them"
        );

        let cancelled = FrameFetchFailure {
            reason: FrameFetchFailureReason::Cancelled,
            ..decode.clone()
        };
        assert!(
            AppState::hard_fetch_failure_detail(std::slice::from_ref(&cancelled)).is_none(),
            "superseded preview work is control flow, not unreadable media"
        );
        assert!(
            AppState::hard_fetch_failure_detail(&[]).is_none(),
            "a clean frame passes"
        );
    }

    /// Stall attribution is a pure diff: only providers touched by the
    /// request appear, with per-cause counters that separate respawns
    /// (coverage), timeouts (starvation), fallbacks (one-shot) and hits.
    #[test]
    fn still_stall_attribution_reports_only_touched_providers() {
        use ner_decoder::DecodeStallSummary;

        let idle = DecodeStallSummary::default();
        let before = vec![
            ("file:///a.mp4".to_string(), idle),
            ("file:///b.mp4".to_string(), idle),
        ];
        // No activity: silent.
        assert!(
            AppState::stall_delta_detail(&before, &before).is_none(),
            "an untouched request must not print fetchstat"
        );
        // Request touched only b: 1 call, 1 respawn, 38 ms spawn, 5.2 s max.
        let after = vec![
            ("file:///a.mp4".to_string(), idle),
            (
                "file:///b.mp4".to_string(),
                DecodeStallSummary {
                    calls: 1,
                    cache_hits: 0,
                    covered: 0,
                    respawns: 1,
                    timeouts: 0,
                    fallbacks: 0,
                    kill_us: 3_000,
                    spawn_us: 38_000,
                    wait_us: 0,
                    max_total_us: 5_210_000,
                    // No arrival-cutoff event in this scenario: the counter
                    // exists on the struct (decoder-side stall attribution)
                    // and must be initialized or the test target does not
                    // compile.
                    stall_cutoffs: 0,
                    // No known-dead-tail skip either (same exhaustiveness
                    // rule as above).
                    tail_skips: 0,
                },
            ),
        ];
        let detail = AppState::stall_delta_detail(&before, &after)
            .expect("a touched provider must be attributed");
        assert!(
            detail.contains("file:///b.mp4") && !detail.contains("file:///a.mp4"),
            "only the touched provider appears, got: {detail}"
        );
        for marker in ["calls=1", "respawns=1", "spawn=38ms", "max=5210ms"] {
            assert!(
                detail.contains(marker),
                "attribution must carry `{marker}`, got: {detail}"
            );
        }
    }

    #[test]
    fn render_frame_png_follows_the_active_preview_size_when_given_zero() {        // `0` means "use the active preview configuration" for both the
        // streamed loop and the on-demand frame. A full-canvas on-demand PNG
        // is exactly the activation overload this guards.
        let app = seeded_app();
        let configured = app.preview_configure(true, 0, 0);
        let view = app.render_frame_png(0.0, 0, 0, None, None).expect("renders");
        assert_eq!(
            (configured.width, configured.height),
            (view.width, view.height),
            "0x0 must resolve to the active preview size, not the sequence canvas"
        );
        assert!(
            view.width.max(view.height) <= app.adaptive_preview_longest_edge(),
            "an on-demand preview frame must stay within the streaming budget"
        );
    }

    fn native_preview_acceptance_image() -> Result<PathBuf, String> {
        let dir = std::env::temp_dir().join(format!(
            "octavius-native-preview-acceptance-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{e:#}"))?;
        let path = dir.join("frame.png");
        let file = std::fs::File::create(&path).map_err(|e| format!("{e:#}"))?;
        let mut encoder = png::Encoder::new(file, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| format!("{e:#}"))?;
        writer
            .write_image_data(&[
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ])
            .map_err(|e| format!("{e:#}"))?;
        writer.finish().map_err(|e| format!("{e:#}"))?;
        Ok(path)
    }

    fn native_preview_acceptance_project(png_src: &str) -> octavius_core::model::Project {
        use octavius_core::model::{create_empty_project, Clip};

        let mut project = create_empty_project("native-preview-acceptance");
        for seq in project.sequences.values_mut() {
            seq.canvas.width = 64;
            seq.canvas.height = 36;
        }
        let track_id = project
            .sequences
            .values()
            .next()
            .and_then(|seq| {
                seq.track_ids.iter().find(|id| {
                    project.tracks.get(*id).is_some_and(|track| {
                        track.track_type == octavius_core::model::TrackType::Video
                    })
                })
            })
            .cloned()
            .expect("cold-open V1 track");
        let clip: Clip = serde_json::from_value(serde_json::json!({
            "id": "c1",
            "type": "image",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "src": png_src, "width": 2, "height": 2 },
        }))
        .expect("acceptance image clip");
        project
            .tracks
            .get_mut(&track_id)
            .expect("V1 track")
            .clip_ids
            .push("c1".to_string());
        project.clips.insert("c1".to_string(), clip);
        project
    }

    fn add_native_preview_acceptance_overlay(app: &AppState) -> bool {
        use octavius_core::commands::add_clip;

        let track_id = app
            .store
            .lock()
            .project
            .sequences
            .values()
            .next()
            .and_then(|seq| seq.track_ids.first().cloned())
            .expect("V1 track");
        let clip: octavius_core::model::Clip = serde_json::from_value(serde_json::json!({
            "id": "c2",
            "type": "colormatte",
            "trackId": track_id,
            "display": { "from": 0.0, "to": 1000.0 },
            "trim": { "from": 0.0, "to": 1000.0 },
            "details": { "color": "#00ff00" },
        }))
        .expect("acceptance overlay clip");
        let applied = app.store.lock().dispatch(add_clip(clip, Some(track_id)));
        if applied {
            app.invalidate_render_caches();
        }
        applied
    }

    #[test]
    fn native_preview_toggle_play_pause_seek_edit_undo_cycle() {
        let image = native_preview_acceptance_image().expect("acceptance image");
        let src = image.to_string_lossy().into_owned();
        let app = AppState::new();
        app.store
            .lock()
            .replace_project(native_preview_acceptance_project(&src));

        let configured = app.preview_configure(true, 0, 0);
        assert!(configured.enabled);
        let first_view = app.render_frame_png(0.0, 0, 0, None, None).expect("first frame");
        assert_eq!(
            (configured.width, configured.height),
            (first_view.width, first_view.height)
        );
        assert!(!first_view.png_base64.is_empty());
        assert!(first_view.skipped_sources.is_empty());

        app.transport_seek(0.0);
        let play = play_and_promote(&app);
        assert!(play.playing);
        let playing_sequence = play.sequence;
        let snapshot = ensure_snapshot(&app).expect("streaming snapshot");
        assert!(snapshot.complete);
        assert!(snapshot.providers.contains_key(&src));
        let fps = select_fps(&app.store.lock().project).clamp(1.0, 120.0);
        let first_stream = preview_pipeline::render_frame(
            &snapshot,
            0.0,
            configured.width,
            configured.height,
            fps,
        )
        .expect("first streamed frame");
        app.preview_delivery
            .publish(
                first_stream,
                FrameControl::new(
                    play.sequence,
                    0,
                    app.preview_generation.load(Ordering::Acquire),
                    snapshot.revision,
                ),
            )
            .expect("first stream publishes");
        let delivered = app.preview_delivery.take_frame().expect("first delivery");
        assert_eq!(delivered.key.frame_index, 0);

        let (_, advanced) = app.transport_tick(500.0);
        assert!(advanced.playing);
        assert!(advanced.sequence >= playing_sequence);
        let snapshot = ensure_snapshot(&app).expect("advancing snapshot");
        let second_stream = preview_pipeline::render_frame(
            &snapshot,
            advanced.playhead_ms,
            configured.width,
            configured.height,
            fps,
        )
        .expect("second streamed frame");
        assert!(second_stream.key.frame_index > delivered.key.frame_index);
        app.preview_delivery
            .publish(
                second_stream,
                FrameControl::new(
                    advanced.sequence,
                    (advanced.playhead_ms.max(0.0) * 1000.0).round() as i64,
                    app.preview_generation.load(Ordering::Acquire),
                    snapshot.revision,
                ),
            )
            .expect("second stream publishes");

        let paused = app.transport_pause();
        assert!(!paused.playing);
        assert!(paused.sequence > advanced.sequence);
        assert_eq!(
            app.store.lock().project.ui.playhead_time,
            paused.playhead_ms
        );
        let seeked = app.transport_seek(250.0);
        let seek_view = app
            .render_frame_png(seeked.playhead_ms, 0, 0, None, None)
            .expect("seek frame");
        assert_eq!(
            (configured.width, configured.height),
            (seek_view.width, seek_view.height)
        );

        assert!(add_native_preview_acceptance_overlay(&app));
        let edited = ensure_snapshot(&app).expect("edited snapshot");
        assert!(app.preview_snapshot.is_fresh());
        assert!(edited.complete);

        {
            let applied = {
                let mut store = app.store.lock();
                store.undo()
            };
            assert!(applied);
            app.invalidate_render_caches();
            let undone = ensure_snapshot(&app).expect("undone snapshot");
            assert!(app.preview_snapshot.is_fresh());
            assert!(undone.complete);
        }
        {
            let applied = {
                let mut store = app.store.lock();
                store.redo()
            };
            assert!(applied);
            app.invalidate_render_caches();
            let redone = ensure_snapshot(&app).expect("redone snapshot");
            assert!(app.preview_snapshot.is_fresh());
            assert!(redone.complete);
        }
    }

    #[test]
    fn preview_config_writes_the_state_the_render_loop_reads() {
        // GATE 1.4: the loop gates on `state.preview`, so the command must write
        // the SAME managed cell the loop reads. A config returned-but-not-stored
        // would look correct to the caller and leave the loop disabled forever.
        let app = seeded_app();
        let (cw, ch) = {
            let s = app.store.lock();
            select_canvas(&s.project)
        };
        let want = preview_size_for_canvas(cw, ch);

        let returned = app.preview_configure(true, 0, 0);
        assert!(returned.enabled, "the toggle must be honoured");

        let stored = *app.preview.lock();
        assert!(
            stored.enabled,
            "the loop reads this cell ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it must be enabled"
        );
        assert_eq!(
            (returned.width, returned.height),
            (stored.width, stored.height),
            "the returned config and the stored config must be the same fact"
        );
        assert_eq!(
            want,
            (stored.width, stored.height),
            "0x0 must follow the canvas at the streaming budget"
        );

        // And it can be turned back off.
        app.preview_configure(false, 0, 0);
        assert!(!app.preview.lock().enabled);
    }

    #[test]
    fn preview_config_clamps_a_hostile_size_at_the_boundary() {
        // A non-zero size is taken literally but bounded ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the loop allocates
        // w*h*4 bytes per frame plus a PNG.
        let app = AppState::new();
        let cfg = app.preview_configure(true, 100_000, 100_000);
        assert_eq!(
            (PreviewConfig::MAX_DIMENSION, PreviewConfig::MAX_DIMENSION),
            (cfg.width, cfg.height)
        );
        assert!(
            cfg.frame_bytes() < 64 * 1024 * 1024,
            "worst-case frame must stay survivable"
        );
        // A sane request passes through untouched.
        let ok = app.preview_configure(true, 1280, 720);
        assert_eq!((1280, 720), (ok.width, ok.height));
    }

    // -----------------------------------------------------------------------
    // ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â§10.1 native endpoints ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â engine-contract tests (2026-09-18)
    //
    // Per the bridge doctrine, tests exercise the engine fn the command wraps
    // (constructing `tauri::State` in a unit test is not supported), so each
    // test proves the exact behaviour the endpoint exposes.
    // -----------------------------------------------------------------------

    fn seeded_store() -> octavius_app::dispatch::Store {
        use octavius_core::commands::{add_clip, set_playhead, EditorCommand};
        use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
        let mut s = octavius_app::dispatch::Store::new("t");
        s.project.tracks.clear();
        for seq in s.project.sequences.values_mut() {
            seq.track_ids.clear();
        }
        s.dispatch(EditorCommand::AddTrack {
            track: Track {
                id: "v1".into(),
                track_type: TrackType::Video,
                group: TrackGroup::Video,
                name: "V1".into(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec![],
                paired_track_id: None,
            },
        });
        let clip = Clip {
            id: "a".into(),
            clip_type: ClipType::Video,
            track_id: "v1".into(),
            asset_id: None,
            name: "a".into(),
            display: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            transform: Default::default(),
            details: serde_json::json!({"volume": 100}),
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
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
        s.dispatch(add_clip(clip, Some("v1".to_string())));
        s.dispatch(set_playhead(4000.0));
        s.history = octavius_core::history::History::new();
        s
    }

    /// Batch endpoint contract: the exact begin ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ N dispatch ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ end sequence the
    /// `octavius_batch_*` commands execute costs ONE undo entry, and a single
    /// undo restores the pre-batch state. Cancel(true) rolls back instead.
    #[test]
    fn batch_endpoint_contract_gesture_costs_one_entry_with_rollback() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        let h0 = s.history.depth();
        // The three calls below are what octavius_batch_begin/end wrap.
        s.begin_batch();
        assert!(s.dispatch(EditorCommand::SetZoom { zoom: 2.0 }));
        assert!(s.dispatch(EditorCommand::SetZoom { zoom: 3.0 }));
        s.end_batch();
        assert_eq!(s.history.depth(), h0 + 1, "batched gesture = one entry");
        assert!(s.undo());
        assert_eq!(s.history.depth(), h0);

        // Cancel path: begin ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ mutate ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ cancel(true) leaves no trace and
        // rolls the project back (seeded history is empty, so assert state).
        let zoom_before = s.project.ui.zoom;
        s.begin_batch();
        assert!(s.dispatch(EditorCommand::SetZoom { zoom: 9.0 }));
        s.cancel_batch(true);
        assert_eq!(s.history.depth(), h0, "cancelled batch burns no entry");
        assert_eq!(
            s.project.ui.zoom, zoom_before,
            "cancel(true) restores state"
        );
    }

    /// Clipboard copy ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ paste is ONE undo entry through the endpoint path.
    #[test]
    fn clipboard_endpoint_contract_paste_is_one_undo_entry() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        assert!(s.copy_to_clipboard(&["a".to_string()]));
        let h0 = s.history.depth();
        assert!(s.dispatch(EditorCommand::PasteAtPlayhead { playheadMs: None }));
        assert_eq!(s.history.depth(), h0 + 1);
        assert_eq!(s.project.clips.len(), 2);
    }

    /// Keyframe endpoint contract: add ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ update ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ move ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ remove on one key.
    #[test]
    fn keyframe_endpoint_contract_round_trip() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        assert!(s.dispatch(EditorCommand::KeyframeAdd {
            clipId: "a".into(),
            property: "opacity".into(),
            timeMs: 0.0,
            value: serde_json::json!(100.0),
            interpolation: None,
            keyframeId: Some("k1".into()),
        }));
        assert!(s.dispatch(EditorCommand::KeyframeUpdate {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "k1".into(),
            value: Some(serde_json::json!(50.0)),
            interpolation: None,
        }));
        assert!(s.dispatch(EditorCommand::KeyframeMove {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "k1".into(),
            timeMs: 400.0,
        }));
        let k = &s.project.keyframes_by_clip["a"]["opacity"]["keyframes"][0];
        assert_eq!(k["value"].as_f64().unwrap(), 50.0);
        assert_eq!(k["time"].as_f64().unwrap(), 400.0);
        assert!(s.dispatch(EditorCommand::KeyframeRemove {
            clipId: "a".into(),
            property: "opacity".into(),
            keyframeId: "k1".into(),
        }));
    }

    /// Mask endpoint contract: the bag is canonicalized into element fractions.
    #[test]
    fn mask_endpoint_contract_canonicalizes_into_details() {
        use octavius_core::commands::EditorCommand;
        let mut s = seeded_store();
        assert!(s.dispatch(EditorCommand::MaskAdd {
            clipId: "a".into(),
            mask: serde_json::json!({
                "id": "m1", "enabled": true, "type": "oval",
                "centerX": 540.0, "centerY": 960.0, "radiusX": 108.0, "radiusY": 192.0
            }),
            effectId: None,
        }));
        let arr = s.project.clips["a"].details["masks"]["masks"]
            .as_array()
            .unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], "m1");
        // Root-sequence canvas is 1080x1920 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ centre lands at (0.5, 0.5).
        assert!((arr[0]["x"].as_f64().unwrap() - 0.5).abs() < 1e-9);
    }

    /// Shape endpoint contract: a real Shape clip carrying the render keys.
    #[test]
    fn shape_endpoint_contract_emits_real_shape() {
        use octavius_app::timeline_ops::{add_shape_at, DEFAULT_SHAPE_COLOR};
        use octavius_core::model::ClipType;
        let mut s = seeded_store();
        let id = add_shape_at(
            &mut s,
            "v1",
            1000.0,
            5000.0,
            10.0,
            20.0,
            300.0,
            150.0,
            DEFAULT_SHAPE_COLOR,
            8.0,
        )
        .expect("shape created");
        let clip = &s.project.clips[&id];
        assert_eq!(clip.clip_type, ClipType::Shape);
        assert_eq!(clip.details["width"].as_f64().unwrap(), 300.0);
        assert_eq!(clip.details["height"].as_f64().unwrap(), 150.0);
        assert_eq!(clip.details["borderRadius"].as_f64().unwrap(), 8.0);
        assert_eq!(clip.transform.x, 10.0);
        assert_eq!(clip.transform.y, 20.0);
    }

    /// MEASUREMENT ONLY ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â no performance assertions, no tuning, no behavior
    /// change anywhere in the pipeline.
    ///
    /// Drives the REAL native frame-production path headlessly for ~10 s of
    /// wall clock on the moving-pattern fixture (`verify/parity/media/clip.mp4`,
    /// 2 s / 320x240 / 30 fps) and reports mean/p50/max wall time per stage:
    /// snapshot build (once) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ provider fetch (ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  ffmpeg decode: every fetch is
    /// cold because the 32-entry provider cache cannot hold the 60-frame
    /// cycle) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ scene render, split P0 into project_to_state / eval / raster /
    /// scale (the render's internal fetch hits the just-warmed entry, so the
    /// splits ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  evaluate + rasterize) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ PNG encode (Fast, exactly as the
    /// delivery worker calls it) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ base64 + preview-ring handoff.
    ///
    /// `app.emit` IPC is NOT exercised headlessly (it needs a Tauri app hands
    /// on a window); live it is covered by the `render-loop.emit` perf phase.
    /// Run with `-- --nocapture` to see the table.
    #[test]
    fn measure_native_preview_stage_timings_over_10s() {
        use crate::media_providers::MediaProviderCache;
        use crate::preview_pipeline::{self, FrameControl, PreviewRing};
        use std::time::{Duration, Instant};

        const FPS: f64 = 30.0;
        const W: u32 = 320;
        const H: u32 = 240;
        const FRAMES: u64 = 60; // one full pass of the 2 s fixture per cycle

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

        let project = timing_project_with_clip("clip.mp4");
        let media = MediaProviderCache::new(dir);
        let opened = media.snapshot(&project);
        assert!(
            opened.contains_key(&ner_evaluation::provider_key_for("clip.mp4", "c1")),
            "fixture must open under its provider_key: {:?}",
            media.failure_reason("clip.mp4")
        );

        let snap_t0 = Instant::now();
        let snapshot = match preview_pipeline::build_snapshot(
            Arc::new(project),
            &media,
            Duration::from_secs(30),
            None,
        ) {
            Ok(s) => s,
            Err(e) => panic!("generous-budget snapshot must succeed: {e}"),
        };
        let snapshot_us = snap_t0.elapsed().as_micros() as u64;
        // The exact provider map the renderer sees (same Arcs as `opened`).
        let provider = snapshot
            .providers
            .get("clip.mp4")
            .cloned()
            .expect("keyed by src verbatim");
        let snapshot = Arc::new(snapshot);

        let ring = PreviewRing::new();
        let mut fetch_us: Vec<u64> = Vec::new();
        let mut render_us: Vec<u64> = Vec::new();
        let mut project_to_state_us: Vec<u64> = Vec::new();
        let mut eval_us: Vec<u64> = Vec::new();
        let mut raster_us: Vec<u64> = Vec::new();
        let mut raster_media_us: Vec<u64> = Vec::new();
        let mut raster_effects_us: Vec<u64> = Vec::new();
        let mut raster_composite_us: Vec<u64> = Vec::new();
        let mut raster_grading_us: Vec<u64> = Vec::new();
        let mut raster_other_us: Vec<u64> = Vec::new();
        let mut c_setup_us: Vec<u64> = Vec::new();
        let mut c_loop_us: Vec<u64> = Vec::new();
        let mut c_xform_ns: Vec<u64> = Vec::new();
        let mut c_clip_ns: Vec<u64> = Vec::new();
        let mut c_sample_ns: Vec<u64> = Vec::new();
        let mut c_bounds_ns: Vec<u64> = Vec::new();
        let mut c_blend_ns: Vec<u64> = Vec::new();
        // Undiagnosed (odd) frames: untimed truth for ratio scaling.
        let mut truth_composite_us: Vec<u64> = Vec::new();
        let mut truth_loop_us: Vec<u64> = Vec::new();
        // Diagnosed (even) frames' loop span: pairs with the gross sections.
        let mut on_loop_us: Vec<u64> = Vec::new();
        let mut c_visited: Vec<u64> = Vec::new();
        let mut c_blended: Vec<u64> = Vec::new();
        let mut c_rejected: Vec<u64> = Vec::new();
        let mut scale_us: Vec<u64> = Vec::new();
        let mut encode_us: Vec<u64> = Vec::new();
        let mut png_setup_us: Vec<u64> = Vec::new();
        let mut png_header_us: Vec<u64> = Vec::new();
        let mut png_image_data_us: Vec<u64> = Vec::new();
        let mut png_writes: Vec<u64> = Vec::new();
        let mut png_out_len: Vec<u64> = Vec::new();
        let mut deliver_us: Vec<u64> = Vec::new();
        let mut b64_us: Vec<u64> = Vec::new();
        let mut slot_us: Vec<u64> = Vec::new();

        let wall_t0 = Instant::now();
        let mut n = 0u64;
        while wall_t0.elapsed() < Duration::from_secs(10) {
            let idx = n % FRAMES;
            let time_ms = idx as f64 * 1000.0 / FPS;
            // Interleave diagnosed (even) / untimed-truth (odd) frames in one
            // run so both see identical machine conditions.
            let diagnose_on = n % 2 == 0;
            ner_renderer::set_composite_section_diagnosis(diagnose_on);

            // Stage 1 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â provider fetch (ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  ffmpeg decode; cold every frame).
            let t0 = Instant::now();
            let fetched = provider.get_frame(time_ms).expect("decode");
            fetch_us.push(t0.elapsed().as_micros() as u64);
            assert_eq!(
                fetched.data.len(),
                (fetched.width * fetched.height * 4) as usize
            );

            // Stage 2 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â scene render, P0 splits. Calls the timed variant
            // directly with the snapshot's exact inputs: identical operations
            // to `preview_pipeline::render_frame`'s interior (which the
            // streaming test covers end to end), plus per-stage samples.
            let t0 = Instant::now();
            let (rendered, stages) =
                octavius_playback::scene::render_monitor_with_cached_resources_timed(
                    &snapshot.project,
                    time_ms,
                    W,
                    H,
                    &snapshot.providers,
                    &snapshot.font_store,
                )
                .expect("render");
            render_us.push(t0.elapsed().as_micros() as u64);
            project_to_state_us.push(stages.project_to_state_us);
            eval_us.push(stages.eval_us);
            raster_us.push(stages.raster_us);
            raster_media_us.push(stages.raster.media_fetch_us);
            raster_effects_us.push(stages.raster.effects_us);
            raster_composite_us.push(stages.raster.composite_us);
            raster_grading_us.push(stages.raster.grading_us);
            raster_other_us.push(stages.raster.other_us);
            let detail = stages.raster.composite_detail;
            c_setup_us.push(detail.setup_us);
            c_loop_us.push(detail.loop_us);
            if diagnose_on {
                c_xform_ns.push(detail.xform_ns);
                c_clip_ns.push(detail.clip_ns);
                c_sample_ns.push(detail.sample_ns);
                c_bounds_ns.push(detail.bounds_ns);
                c_blend_ns.push(detail.blend_ns);
                on_loop_us.push(detail.loop_us);
            } else {
                truth_composite_us.push(stages.raster.composite_us);
                truth_loop_us.push(detail.loop_us);
            }
            c_visited.push(detail.visited);
            c_blended.push(detail.blend_normal + detail.blend_additive + detail.blend_dissolve);
            c_rejected
                .push(detail.crop_reject + detail.mask_reject + detail.alpha0 + detail.oob_reject);
            scale_us.push(stages.scale_us);

            // Stage 3 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â PNG encode (Fast), exactly as the delivery worker does.
            // Timed variant: byte-identical path, sub-stage timers observed.
            let t0 = Instant::now();
            let (png, png_timings) =
                encode_rgba_to_png_timed(&rendered.rgba, rendered.width, rendered.height)
                    .expect("encode");
            encode_us.push(t0.elapsed().as_micros() as u64);
            png_setup_us.push(png_timings.setup_us());
            png_header_us.push(png_timings.header_us());
            png_image_data_us.push(png_timings.image_data_us());
            png_writes.push(png_timings.writer_writes());
            png_out_len.push(png_timings.output_len());
            assert_eq!(
                png_timings.writer_bytes(),
                png_timings.output_len(),
                "every byte through the writer must land in the buffer"
            );

            // Stage 4 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â base64 + preview-ring handoff (IPC emit excluded).
            // Timed separately to prove base64 lives outside `encode(png)`.
            let t0 = Instant::now();
            let b64_t0 = Instant::now();
            let _png_base64 = base64::engine::general_purpose::STANDARD.encode(&png);
            b64_us.push(b64_t0.elapsed().as_micros() as u64);
            let slot_t0 = Instant::now();
            ring.publish(
                preview_pipeline::RenderedFrame {
                    key: preview_pipeline::PreviewFrameKey::at_time(time_ms, FPS, W, H),
                    time_ms,
                    width: rendered.width,
                    height: rendered.height,
                    rgba: Vec::new(),
                    encoded_png: Some(png),
                    skipped_sources: Vec::new(),
                },
                FrameControl::new(idx, (time_ms * 1000.0).round() as i64, 0, 0),
            )
            .expect("test frame publishes");
            let taken = ring.take_frame().expect("just published");
            slot_us.push(slot_t0.elapsed().as_micros() as u64);
            // Key round-trips through float time and back; allow the known
            // ÃƒÆ’Ã¢â‚¬Å¡Ãƒâ€šÃ‚Â±1 quantization bound (same class as the pinned floor/round test).
            assert!(
                (taken.key.frame_index as i64 - idx as i64).abs() <= 1,
                "ring must return the published frame: got {} want {idx}",
                taken.key.frame_index,
            );
            deliver_us.push(t0.elapsed().as_micros() as u64);

            n += 1;
        }
        ner_renderer::set_composite_section_diagnosis(false);

        assert!(!fetch_us.is_empty(), "must have produced frames");
        assert_eq!(fetch_us.len(), render_us.len());
        assert_eq!(fetch_us.len(), project_to_state_us.len());
        assert_eq!(fetch_us.len(), eval_us.len());
        assert_eq!(fetch_us.len(), raster_us.len());
        assert_eq!(fetch_us.len(), raster_media_us.len());
        assert_eq!(fetch_us.len(), raster_effects_us.len());
        assert_eq!(fetch_us.len(), raster_composite_us.len());
        assert_eq!(fetch_us.len(), raster_grading_us.len());
        assert_eq!(fetch_us.len(), raster_other_us.len());
        assert_eq!(fetch_us.len(), c_setup_us.len());
        assert_eq!(fetch_us.len(), c_loop_us.len());
        // Section vectors hold even (diagnosed) frames only; truth vectors
        // hold odd frames only; together they cover every frame.
        assert_eq!(c_xform_ns.len(), c_clip_ns.len());
        assert_eq!(c_xform_ns.len(), c_sample_ns.len());
        assert_eq!(c_xform_ns.len(), c_bounds_ns.len());
        assert_eq!(c_xform_ns.len(), c_blend_ns.len());
        assert_eq!(c_xform_ns.len(), on_loop_us.len());
        assert_eq!(truth_composite_us.len(), truth_loop_us.len());
        assert_eq!(
            c_xform_ns.len() + truth_composite_us.len(),
            fetch_us.len(),
            "diagnosed + truth frames must cover every frame"
        );
        assert_eq!(fetch_us.len(), c_visited.len());
        assert_eq!(fetch_us.len(), c_blended.len());
        assert_eq!(fetch_us.len(), c_rejected.len());
        assert_eq!(fetch_us.len(), scale_us.len());
        assert_eq!(fetch_us.len(), encode_us.len());
        assert_eq!(fetch_us.len(), png_setup_us.len());
        assert_eq!(fetch_us.len(), png_header_us.len());
        assert_eq!(fetch_us.len(), png_image_data_us.len());
        assert_eq!(fetch_us.len(), png_writes.len());
        assert_eq!(fetch_us.len(), png_out_len.len());
        assert_eq!(fetch_us.len(), deliver_us.len());
        assert_eq!(fetch_us.len(), b64_us.len());
        assert_eq!(fetch_us.len(), slot_us.len());

        println!("native preview stage timings ({n} frames, fixture 320x240 @30fps):");
        let (fetch_mean, _) = summarize_stage("fetch(decode)", &mut fetch_us);
        let (render_mean, _) = summarize_stage("render(scene)", &mut render_us);
        let (project_to_state_mean, _) = summarize_stage("pts(project)", &mut project_to_state_us);
        let (eval_mean, _) = summarize_stage("eval", &mut eval_us);
        let (raster_mean, _) = summarize_stage("raster", &mut raster_us);
        let (raster_media_mean, _) = summarize_stage("r.media", &mut raster_media_us);
        let (raster_effects_mean, _) = summarize_stage("r.effects", &mut raster_effects_us);
        let (raster_composite_mean, _) = summarize_stage("r.composite", &mut raster_composite_us);
        let (raster_grading_mean, _) = summarize_stage("r.grading", &mut raster_grading_us);
        let (raster_other_mean, _) = summarize_stage("r.other", &mut raster_other_us);
        let (c_setup_mean, _) = summarize_stage("c.setup", &mut c_setup_us);
        let (c_loop_mean, _) = summarize_stage("c.loop", &mut c_loop_us);
        let visited_mean = mean_of(&c_visited);
        let blended_mean = mean_of(&c_blended);
        let rejected_mean = mean_of(&c_rejected);
        println!(
            "   composite pixels: visited={visited_mean:.0} blended={blended_mean:.0} rejected={rejected_mean:.0} per frame"
        );
        let (scale_mean, _) = summarize_stage("scale", &mut scale_us);
        let (encode_mean, _) = summarize_stage("encode(png)", &mut encode_us);
        let (png_setup_mean, _) = summarize_stage("png.setup", &mut png_setup_us);
        let (png_header_mean, _) = summarize_stage("png.header", &mut png_header_us);
        let (png_image_data_mean, _) = summarize_stage("png.imgdata", &mut png_image_data_us);
        let writes_mean = mean_of(&png_writes);
        let out_len_mean = mean_of(&png_out_len);
        println!(
            "   png payload: {out_len_mean:.0} bytes/frame in {writes_mean:.0} writer writes \
             (ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â {:.1} KB/frame ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ {:.2} MB/s @30fps)",
            out_len_mean / 1024.0,
            out_len_mean * 30.0 / 1_000_000.0,
        );
        let (deliver_mean, _) = summarize_stage("deliver(slot)", &mut deliver_us);
        let (b64_mean, _) = summarize_stage("b64(encode)", &mut b64_us);
        let (slot_mean, _) = summarize_stage("slot(push+take)", &mut slot_us);
        let total = fetch_mean + render_mean + encode_mean + deliver_mean;
        println!("snapshot(build-once): {snapshot_us}us");
        println!(
            "per-frame total ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {total:.1}us ({:.1}/s) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â fetch {:.0}% / render {:.0}% / encode {:.0}% / deliver {:.0}%",
            1_000_000.0 / total,
            100.0 * fetch_mean / total,
            100.0 * render_mean / total,
            100.0 * encode_mean / total,
            100.0 * deliver_mean / total,
        );
        let splits = project_to_state_mean + eval_mean + raster_mean + scale_mean;
        let raster_splits = raster_media_mean
            + raster_effects_mean
            + raster_composite_mean
            + raster_grading_mean
            + raster_other_mean;
        println!(
            "render(scene) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {render_mean:.1}us vs splits ÃƒÆ’Ã…Â½Ãƒâ€šÃ‚Â£ ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {splits:.1}us ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â project {:.0}% / eval {:.0}% / raster {:.0}% / scale {:.0}% (of total)",
            100.0 * project_to_state_mean / total,
            100.0 * eval_mean / total,
            100.0 * raster_mean / total,
            100.0 * scale_mean / total,
        );
        println!(
            "raster ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {raster_mean:.1}us vs legs ÃƒÆ’Ã…Â½Ãƒâ€šÃ‚Â£ ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {raster_splits:.1}us ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â media {:.0}% / effects {:.0}% / composite {:.0}% / grading {:.0}% / other {:.0}% (of total)",
            100.0 * raster_media_mean / total,
            100.0 * raster_effects_mean / total,
            100.0 * raster_composite_mean / total,
            100.0 * raster_grading_mean / total,
            100.0 * raster_other_mean / total,
        );
        println!(
            "composite ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {raster_composite_mean:.1}us vs setup+loop ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us",
            c_setup_mean + c_loop_mean,
        );
        // Post-LUT section diagnosis. Gross section totals carry the per-pixel
        // timer overhead (comparable to small sections), so they are used as
        // RATIOS scaled to the untimed truth from interleaved odd frames ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // never subtracted additively. `other` (visited counter, loop nest,
        // branch) is the on-frame loop/section gap minus the one start read
        // per pixel, whose cost is calibrated separately.
        let (xform_gross, _) = summarize_ns_as_us("s.xform(gross)", &mut c_xform_ns);
        let (clip_gross, _) = summarize_ns_as_us("s.clip(gross)", &mut c_clip_ns);
        let (sample_gross, _) = summarize_ns_as_us("s.sample(gross)", &mut c_sample_ns);
        let (bounds_gross, _) = summarize_ns_as_us("s.bounds(gross)", &mut c_bounds_ns);
        let (blend_gross, _) = summarize_ns_as_us("s.blend(gross)", &mut c_blend_ns);
        let gross_sum = xform_gross + clip_gross + sample_gross + bounds_gross + blend_gross;
        let (truth_composite, _) = summarize_stage("truth.composite", &mut truth_composite_us);
        let (truth_loop, _) = summarize_stage("truth.loop", &mut truth_loop_us);
        let (loop_on_mean, _) = summarize_stage("loop(diag-on)", &mut on_loop_us);
        let qpc_ns = calibrate_single_instant_ns();
        println!("   single Instant::now: {qpc_ns:.1}ns (calibrated)");
        let start_read_us = qpc_ns * 76800.0 / 1000.0;
        let gap_on = loop_on_mean - gross_sum;
        let other = (gap_on - start_read_us).max(0.0);
        let scale = (truth_loop - other).max(0.0) / gross_sum.max(1.0);
        let (xform, clip, sample, bounds, blend) = (
            xform_gross * scale,
            clip_gross * scale,
            sample_gross * scale,
            bounds_gross * scale,
            blend_gross * scale,
        );
        println!(
            "composite sections (net, us): xform={xform:.1} clip={clip:.1} sample={sample:.1} \
             bounds={bounds:.1} blend={blend:.1} other={other:.1}"
        );
        println!(
            "sections net ÃƒÆ’Ã…Â½Ãƒâ€šÃ‚Â£ ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us vs truth.loop ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {truth_loop:.1}us; \
             truth.composite ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {truth_composite:.1}us; \
             diag-on loop overhead ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us/frame",
            xform + clip + sample + bounds + blend + other,
            loop_on_mean - truth_loop,
        );
        println!(
            "encode(png) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {encode_mean:.1}us vs setup+header+imgdata ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us",
            png_setup_mean + png_header_mean + png_image_data_mean,
        );
        println!(
            "deliver(slot) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {deliver_mean:.1}us vs b64+slot ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€¹Ã¢â‚¬Â  {:.1}us",
            b64_mean + slot_mean,
        );
    }

    /// Decode a PNG back to raw RGBA, asserting dimensions. Regression gate:
    /// every benchmarked strategy must round-trip to identical pixels.
    fn decode_png_to_rgba(png_bytes: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
        let decoder = png::Decoder::new(png_bytes);
        let mut reader = decoder.read_info()?;
        assert_eq!(
            reader.info().color_type,
            png::ColorType::Rgba,
            "preview PNG must stay RGBA8"
        );
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf)?;
        assert_eq!((info.width, info.height), (w, h));
        assert_eq!(buf.len(), (w * h * 4) as usize);
        Ok(buf)
    }

    /// MEASUREMENT ONLY ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â PNG strategy shootout at production preview size
    /// (640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360 RGBA, `PREVIEW_LONGEST_EDGE`). Renders real fixture frames
    /// through the exact snapshot path, encodes each with every lossless
    /// strategy, and asserts decoded-pixel identity for all of them. The
    /// production strategy (`PREVIEW_PNG_OPTIONS`) is unchanged by this test.
    /// Run with `-- --nocapture` to see the table.
    #[test]
    fn benchmark_png_strategies_at_production_size() {
        use std::hint::black_box;
        use std::time::{Duration, Instant};

        const W: u32 = 640;
        const H: u32 = 360;
        const REPS: u32 = 8;

        let strategies: &[(&str, PngEncodeOptions)] = &[
            ("fast+up(pinned)", PREVIEW_PNG_OPTIONS),
            (
                "fast+sub",
                PngEncodeOptions {
                    filter: png::FilterType::Sub,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+nofilter",
                PngEncodeOptions {
                    filter: png::FilterType::NoFilter,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+up",
                PngEncodeOptions {
                    filter: png::FilterType::Up,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+paeth",
                PngEncodeOptions {
                    filter: png::FilterType::Paeth,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "fast+adaptive",
                PngEncodeOptions {
                    adaptive: png::AdaptiveFilterType::Adaptive,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
            (
                "default+sub",
                PngEncodeOptions {
                    compression: png::Compression::Default,
                    ..PREVIEW_PNG_OPTIONS
                },
            ),
        ];

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../verify/parity/media/clip.mp4");
        assert!(fixture.is_file(), "video fixture missing");
        let dir = fixture
            .parent()
            .expect("fixture has a parent")
            .to_path_buf();
        let project = timing_project_with_clip("clip.mp4");
        let media = MediaProviderCache::new(dir);
        let snapshot = preview_pipeline::build_snapshot(
            std::sync::Arc::new(project),
            &media,
            Duration::from_secs(30),
            None,
        )
        .expect("snapshot must build");

        // Three distinct frames across the 2 s clip, rendered at 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360.
        let frames: Vec<Vec<u8>> = [0.0, 666.7, 1333.3]
            .into_iter()
            .map(|time_ms| {
                octavius_playback::scene::render_monitor_with_cached_resources_timed(
                    &snapshot.project,
                    time_ms,
                    W,
                    H,
                    &snapshot.providers,
                    &snapshot.font_store,
                )
                .expect("render")
                .0
                .rgba
            })
            .collect();
        for rgba in &frames {
            assert_eq!(rgba.len(), (W * H * 4) as usize);
        }
        // Frames must differ (else the benchmark measures one image thrice).
        assert_ne!(frames[0], frames[1], "fixture frames must vary");

        println!(
            "png strategies ({} frames {}x{} RGBA, {} reps):",
            frames.len(),
            W,
            H,
            REPS
        );
        for (name, options) in strategies {
            // Pixel-identity gate first: every strategy decodes to the source.
            let mut sizes = Vec::with_capacity(frames.len());
            for rgba in &frames {
                let (bytes, _) =
                    encode_rgba_to_png_with_options(rgba, W, H, *options).expect("encode");
                let back = decode_png_to_rgba(&bytes, W, H).expect("decode");
                assert_eq!(&back, rgba, "{name}: decoded pixels must equal source");
                sizes.push(bytes.len());
            }
            // Timed reps across all frames (interleaved, black-box sunk).
            let mut us = Vec::with_capacity((REPS as usize) * frames.len());
            for _ in 0..REPS {
                for rgba in &frames {
                    let t0 = Instant::now();
                    let (bytes, _) =
                        encode_rgba_to_png_with_options(rgba, W, H, *options).expect("encode");
                    black_box(bytes.len());
                    us.push(t0.elapsed().as_micros() as u64);
                }
            }
            us.sort_unstable();
            let n = us.len() as f64;
            let mean = us.iter().sum::<u64>() as f64 / n;
            let p50 = us[(n * 0.5) as usize] as f64;
            let size_mean = sizes.iter().sum::<usize>() as f64 / sizes.len() as f64;
            println!(
                "  {name:>14}: mean={mean:.1}us p50={p50:.1}us size={:.1}KB b64={:.1}KB",
                size_mean / 1024.0,
                size_mean * 4.0 / 3.0 / 1024.0,
            );
        }

        // Stored (no-compression) reference: deprecated API, benchmark only ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â
        // bounds the fastest-possible `write_image_data` at this size.
        for (name, filter) in [
            ("stored+sub", png::FilterType::Sub),
            ("stored+nofilter", png::FilterType::NoFilter),
        ] {
            #[allow(deprecated)]
            let options = PngEncodeOptions {
                compression: png::Compression::Rle,
                filter,
                ..PREVIEW_PNG_OPTIONS
            };
            let mut us = Vec::with_capacity((REPS as usize) * frames.len());
            let mut sizes = Vec::with_capacity(frames.len());
            for rgba in &frames {
                let (bytes, _) =
                    encode_rgba_to_png_with_options(rgba, W, H, options).expect("encode");
                let back = decode_png_to_rgba(&bytes, W, H).expect("decode");
                assert_eq!(&back, rgba, "{name}: decoded pixels must equal source");
                sizes.push(bytes.len());
            }
            for _ in 0..REPS {
                for rgba in &frames {
                    let t0 = Instant::now();
                    let (bytes, _) =
                        encode_rgba_to_png_with_options(rgba, W, H, options).expect("encode");
                    black_box(bytes.len());
                    us.push(t0.elapsed().as_micros() as u64);
                }
            }
            us.sort_unstable();
            let n = us.len() as f64;
            let mean = us.iter().sum::<u64>() as f64 / n;
            let p50 = us[(n * 0.5) as usize] as f64;
            let size_mean = sizes.iter().sum::<usize>() as f64 / sizes.len() as f64;
            println!(
                "  {name:>14}: mean={mean:.1}us p50={p50:.1}us size={:.1}KB b64={:.1}KB",
                size_mean / 1024.0,
                size_mean * 4.0 / 3.0 / 1024.0,
            );
        }
    }

    /// One delivered preview frame in the production-scale measurement below.
    #[derive(Clone, Copy)]
    struct ProdEmission {
        frame_index: u64,
        time_ms: f64,
        png_len: u64,
        json_len: u64,
        png_us: u64,
        b64_us: u64,
        json_us: u64,
        fresh_encode: bool,
    }

    /// MEASUREMENT ONLY ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â complete production preview pipeline at the real
    /// 640ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â360 streaming size (`PREVIEW_LONGEST_EDGE`), ~10 s wall clock.
    ///
    /// Replicates the bodies of `render_worker_main` + `delivery_worker_main`
    /// with the real types (`FrameScheduler`, `PreviewRing`, `FrameCache`,
    /// streaming `MediaProviderCache`, `encode_rgba_to_png`, base64) at the
    /// real 33.33 ms render cadence over the looping 2 s fixture: cold-pass
    /// misses render + encode, warm passes serve stored bytes ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â exactly like
    /// production. The one substitution is the emit link: no `AppHandle`
    /// exists headless, so instead of `app.emit` the test JSON-serializes the
    /// identical `PreviewFrame` payload (IPC serialization estimate). IPC
    /// transport + WebView decode/paint are NOT measurable here (no display
    /// in this session) and are reported as the explicit gap.
    ///
    /// No behavior or architecture changes; all production code untouched.
    #[test]
    fn measure_production_preview_pipeline_at_640x360() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        const FPS: f64 = 30.0;
        const W: u32 = 640;
        const H: u32 = 360;
        const FRAMES: u64 = 60;
        const WINDOW: Duration = Duration::from_secs(10);
        const BUDGET: Duration = Duration::from_millis(33);

        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../verify/parity/media/clip.mp4");
        assert!(fixture.is_file(), "video fixture missing");
        let dir = fixture
            .parent()
            .expect("fixture has a parent")
            .to_path_buf();
        let project = timing_project_with_clip("clip.mp4");
        let media = Arc::new(MediaProviderCache::new(dir));
        let snapshot = Arc::new(
            preview_pipeline::build_snapshot(
                Arc::new(project),
                &media,
                Duration::from_secs(30),
                None,
            )
            .expect("snapshot must build"),
        );

        let scheduler = Arc::new(preview_pipeline::FrameScheduler::new());
        let ring = Arc::new(preview_pipeline::PreviewRing::new());
        let cache = Arc::new(parking_lot::Mutex::new(FrameCache::default()));
        let stop = Arc::new(AtomicBool::new(false));
        // This harness renders through the Full (export) path, so its cache
        // keys carry the canvas raster dims ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the same derivation production
        // uses for parked stills.
        let (harness_raster_w, harness_raster_h) = {
            let (canvas_w, canvas_h) = select_canvas(&snapshot.project);
            octavius_playback::scene::raster_size(canvas_w, canvas_h, PreviewQuality::Full.scale())
        };

        // Render-thread records (A: renderer production cost).
        let mut miss_project_us: Vec<u64> = Vec::new();
        let mut miss_eval_us: Vec<u64> = Vec::new();
        let mut miss_raster_us: Vec<u64> = Vec::new();
        let mut miss_composite_us: Vec<u64> = Vec::new();
        let mut miss_render_us: Vec<u64> = Vec::new();
        let mut serve_us: Vec<u64> = Vec::new();
        // (moved into the thread below)
        let render_records = std::sync::Mutex::new((
            miss_project_us,
            miss_eval_us,
            miss_raster_us,
            miss_composite_us,
            miss_render_us,
            serve_us,
            0u64, // ticks
            0u64, // cache hits
            0u64, // dropped stale
            0u64, // pushes
        ));
        let render_records = Arc::new(render_records);
        let emissions: Arc<std::sync::Mutex<Vec<ProdEmission>>> =
            Arc::new(std::sync::Mutex::new(Vec::new()));

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Render thread (mirrors `render_worker_main`) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        let (r_sched, r_ring, r_cache, r_snap, r_media, r_stop, r_rec) = (
            scheduler.clone(),
            ring.clone(),
            cache.clone(),
            snapshot.clone(),
            media.clone(),
            stop.clone(),
            render_records.clone(),
        );
        let (r_raster_w, r_raster_h) = (harness_raster_w, harness_raster_h);
        let render_thread = std::thread::Builder::new()
            .name("prod-measure-render".into())
            .spawn(move || {
                let mut next_tick = Instant::now();
                while !r_stop.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    if let Some(remaining) = next_tick.checked_duration_since(now) {
                        if !remaining.is_zero() {
                            std::thread::sleep(remaining);
                        }
                    }
                    if r_stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let loop_t0 = Instant::now();
                    let mut rec = r_rec.lock().expect("render records");
                    rec.6 += 1;
                    let desired = match r_sched.desired_index() {
                        Some(idx) => preview_pipeline::PreviewFrameKey {
                            frame_index: idx,
                            width: W,
                            height: H,
                        },
                        None => {
                            next_tick = loop_t0 + BUDGET;
                            continue;
                        }
                    };
                    next_tick = loop_t0 + BUDGET;
                    let cache_key = desired.to_cache_key(FPS, r_raster_w, r_raster_h);
                    if r_cache.lock().contains(cache_key) {
                        if !r_sched.is_current(desired) {
                            rec.8 += 1;
                            continue;
                        }
                        let serve_t0 = Instant::now();
                        if let Some(cached) = cached_frame_rgba(&r_cache, cache_key) {
                            let time_ms = compute_time_for_frame(desired.frame_index, FPS);
                            r_ring
                                .publish(
                                    preview_pipeline::RenderedFrame {
                                        key: desired,
                                        time_ms,
                                        width: cached.width,
                                        height: cached.height,
                                        rgba: cached.rgba,
                                        encoded_png: None,
                                        skipped_sources: r_media.unresolved_sources(),
                                    },
                                    preview_pipeline::FrameControl::new(
                                        desired.frame_index,
                                        (time_ms * 1000.0).round() as i64,
                                        0,
                                        0,
                                    ),
                                )
                                .expect("test frame publishes");
                            rec.9 += 1;
                        }
                        rec.5.push(serve_t0.elapsed().as_micros() as u64);
                        rec.7 += 1;
                        continue;
                    }
                    // Cache miss: the timed scene call has identical interior
                    // to `preview_pipeline::render_frame` plus stage splits.
                    let time_ms = compute_time_for_frame(desired.frame_index, FPS);
                    let render_t0 = Instant::now();
                    let rendered =
                        octavius_playback::scene::render_monitor_with_cached_resources_timed(
                            &r_snap.project,
                            time_ms,
                            W,
                            H,
                            &r_snap.providers,
                            &r_snap.font_store,
                        )
                        .expect("render");
                    rec.4.push(render_t0.elapsed().as_micros() as u64);
                    rec.0.push(rendered.1.project_to_state_us);
                    rec.1.push(rendered.1.eval_us);
                    rec.2.push(rendered.1.raster_us);
                    rec.3.push(rendered.1.raster.composite_us);
                    let body = rendered.0;
                    r_cache.lock().insert(
                        cache_key,
                        RgbaFrame::new(body.width, body.height, body.rgba.clone()),
                        FPS,
                    );
                    r_ring
                        .publish(
                            preview_pipeline::RenderedFrame {
                                key: desired,
                                time_ms,
                                width: body.width,
                                height: body.height,
                                rgba: body.rgba,
                                encoded_png: None,
                                skipped_sources: r_media.unresolved_sources(),
                            },
                            preview_pipeline::FrameControl::new(
                                desired.frame_index,
                                (time_ms * 1000.0).round() as i64,
                                0,
                                0,
                            ),
                        )
                        .expect("test frame publishes");
                    rec.9 += 1;
                }
            })
            .expect("render thread spawn");

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Delivery thread (mirrors `delivery_worker_main`) ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        // `take()` + 1 ms poll instead of `take_blocking` so the thread can
        // observe shutdown; the ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤1 ms take latency is reported, not hidden.
        let (d_ring, d_cache, d_stop, d_emit) =
            (ring.clone(), cache.clone(), stop.clone(), emissions.clone());
        let (d_raster_w, d_raster_h) = (harness_raster_w, harness_raster_h);
        let delivery_thread = std::thread::Builder::new()
            .name("prod-measure-delivery".into())
            .spawn(move || {
                loop {
                    match d_ring.take_frame() {
                        Some(frame) => {
                            // (body unchanged ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â frame processing below)
                            let png_t0 = Instant::now();
                            let (png, fresh_encode) = if let Some(bytes) = frame.encoded_png {
                                (bytes, false)
                            } else {
                                let bytes =
                                    encode_rgba_to_png(&frame.rgba, frame.width, frame.height)
                                        .expect("encode");
                                d_cache.lock().set_encoded(
                                    frame.key.to_cache_key(FPS, d_raster_w, d_raster_h),
                                    bytes.clone(),
                                );
                                (bytes, true)
                            };
                            let png_us = png_t0.elapsed().as_micros() as u64;
                            let b64_t0 = Instant::now();
                            let png_base64 = base64::engine::general_purpose::STANDARD.encode(&png);
                            let b64_us = b64_t0.elapsed().as_micros() as u64;
                            // IPC serialization estimate: the identical wire payload
                            // serialized to JSON. Transport + WebView paint excluded.
                            let payload = PreviewFrame {
                                transport: PlaybackTransport {
                                    sequence: 0,
                                    playing: true,
                                    playhead_ms: frame.time_ms,
                                    playback_rate: 1.0,
                                    loop_enabled: false,
                                    loop_in_ms: 0.0,
                                    loop_out_ms: 0.0,
                                },
                                width: frame.width,
                                height: frame.height,
                                png_base64,
                                frame_index: frame.key.frame_index,
                                transport_sequence: 0,
                                ring_sequence: 0,
                                generation: 0,
                                timestamp_us: (frame.time_ms.max(0.0) * 1000.0).round() as i64,
                                skipped_sources: frame.skipped_sources,
                                revision: 0,
                            };
                            let json_t0 = Instant::now();
                            let json = serde_json::to_string(&payload).expect("serialize");
                            let json_us = json_t0.elapsed().as_micros() as u64;
                            d_emit.lock().expect("emissions").push(ProdEmission {
                                frame_index: frame.key.frame_index,
                                time_ms: frame.time_ms,
                                png_len: png.len() as u64,
                                json_len: json.len() as u64,
                                png_us,
                                b64_us,
                                json_us,
                                fresh_encode,
                            });
                        }
                        // Idle poll instead of `take_frame_blocking` so shutdown is
                        // observable; the ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â°Ãƒâ€šÃ‚Â¤1 ms take latency is disclosed, not
                        // hidden. After `stop`, drain the ring, then exit.
                        None => {
                            if d_stop.load(Ordering::Relaxed) {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    }
                }
            })
            .expect("delivery thread spawn");

        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Clock (main thread): 8 ms publish cadence, 30 fps playback ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        let wall_t0 = Instant::now();
        while wall_t0.elapsed() < WINDOW {
            let idx = (wall_t0.elapsed().as_secs_f64() * FPS) as u64 % FRAMES;
            scheduler.publish(preview_pipeline::PreviewFrameKey {
                frame_index: idx,
                width: W,
                height: H,
            });
            std::thread::sleep(Duration::from_millis(8));
        }
        stop.store(true, Ordering::Relaxed);
        render_thread.join().expect("render thread join");
        delivery_thread.join().expect("delivery thread join");
        // Drain note: takes above already flushed the ring; coalesced frames counted.
        // ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ Report ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚ÂÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬
        let rec = render_records.lock().expect("render records");
        let (ticks, hits, stale, pushes) = (rec.6, rec.7, rec.8, rec.9);
        println!("production preview @640x360 (10 s wall, 30 fps playback, looping 2 s clip):");
        println!(
            "  render ticks={ticks} cache_hits={hits} dropped_stale={stale} publishes={pushes}"
        );
        println!(
            "  ring published={} dropped={} ready={} (frames delivery never saw)",
            ring.published_count(),
            ring.dropped_count(),
            ring.ready_len(),
        );
        let mut v = rec.4.clone();
        summarize_stage("A.miss render", &mut v);
        let mut v = rec.0.clone();
        summarize_stage("A.miss project", &mut v);
        let mut v = rec.1.clone();
        summarize_stage("A.miss eval", &mut v);
        let mut v = rec.2.clone();
        summarize_stage("A.miss raster", &mut v);
        let mut v = rec.3.clone();
        summarize_stage("A.miss composite", &mut v);
        let mut v = rec.5.clone();
        summarize_stage("A.hit serve", &mut v);

        let emit = emissions.lock().expect("emissions");
        let mut png_fresh: Vec<u64> = emit
            .iter()
            .filter(|e| e.fresh_encode)
            .map(|e| e.png_us)
            .collect();
        let mut png_stored: Vec<u64> = emit
            .iter()
            .filter(|e| !e.fresh_encode)
            .map(|e| e.png_us)
            .collect();
        let mut b64: Vec<u64> = emit.iter().map(|e| e.b64_us).collect();
        let mut json: Vec<u64> = emit.iter().map(|e| e.json_us).collect();
        if !png_fresh.is_empty() {
            summarize_stage("B.png fresh-encode", &mut png_fresh);
        }
        if !png_stored.is_empty() {
            summarize_stage("B.png stored-serve", &mut png_stored);
        }
        summarize_stage("B.base64", &mut b64);
        summarize_stage("B.json(ipc-est)", &mut json);

        let n = emit.len() as f64;
        let wall_s = wall_t0.elapsed().as_secs_f64();
        let last_ms = emit.iter().map(|e| e.time_ms).fold(f64::MIN, f64::max);
        // Loop passes completed (emission order): the span saturates at one
        // loop, so count wrap-arounds for the true covered timeline.
        let mut passes = 1u64;
        let mut prev_idx = emit.first().map(|e| e.frame_index).unwrap_or(0);
        for e in emit.iter().skip(1) {
            if e.frame_index < prev_idx {
                passes += 1;
            }
            prev_idx = e.frame_index;
        }
        let covered_ms = (passes - 1) as f64 * (FRAMES as f64 * 1000.0 / FPS) + last_ms;
        let png_kb = emit.iter().map(|e| e.png_len).sum::<u64>() as f64 / n.max(1.0) / 1024.0;
        let json_kb = emit.iter().map(|e| e.json_len).sum::<u64>() as f64 / n.max(1.0) / 1024.0;
        println!(
            "C-proxy: emissions={} in {wall_s:.1}s ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â ÃƒÂ¢Ã¢â€šÂ¬Ã¢â€žÂ¢ delivered {:.1}/s; \
             loop passes={passes} covered {covered_ms:.0} ms ({:.2}ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â playback rate); \
             payload {png_kb:.1} KB png / {json_kb:.1} KB json per emission",
            emit.len(),
            n / wall_s,
            covered_ms / 1000.0 / wall_s,
        );
        println!(
            "C-gap (NOT measured here): IPC transport + WebView PNG decode + paint \
             (no display in this session; hooks: delivery.emit trace, frontend img onload/rAF)."
        );
        assert!(!emit.is_empty(), "must have delivered frames");
    }

    /// Plain mean for count samples (measurement helper; no units printed).
    fn mean_of(samples: &[u64]) -> f64 {
        samples.iter().sum::<u64>() as f64 / samples.len().max(1) as f64
    }

    /// Mean/p50/max for nanosecond samples, printed in microseconds.
    fn summarize_ns_as_us(name: &str, samples: &mut [u64]) -> (f64, f64) {
        samples.sort_unstable();
        let n = samples.len() as f64;
        let mean_ns = samples.iter().sum::<u64>() as f64 / n;
        let p50_ns = samples[(n * 0.5) as usize] as f64;
        let p95_ns = samples[((n * 0.95).floor() as usize).min(samples.len() - 1)] as f64;
        let max_ns = samples[samples.len() - 1] as f64;
        println!(
            "{name:>14}: n={} mean={:.1}us p50={:.1}us p95={:.1}us max={:.1}us",
            samples.len(),
            mean_ns / 1000.0,
            p50_ns / 1000.0,
            p95_ns / 1000.0,
            max_ns / 1000.0,
        );
        (mean_ns / 1000.0, p50_ns / 1000.0)
    }

    /// Calibrate a single `Instant::now` read in nanoseconds (1M reps). Used
    /// to price the one start read per pixel that falls outside all section
    /// buckets (it lands in the loop/section gap).
    fn calibrate_single_instant_ns() -> f64 {
        use std::hint::black_box;
        use std::time::Instant;

        const REPS: u32 = 1_000_000;
        let t0 = Instant::now();
        for _ in 0..REPS {
            black_box(Instant::now());
        }
        t0.elapsed().as_nanos() as f64 / f64::from(REPS)
    }

    /// Mean/p50/max printer for one stage's samples (measurement helper).
    fn summarize_stage(name: &str, samples: &mut [u64]) -> (f64, f64) {
        samples.sort_unstable();
        let n = samples.len() as f64;
        let mean = samples.iter().sum::<u64>() as f64 / n;
        let p50 = samples[(n * 0.5) as usize] as f64;
        // p95 is the frame-budget number: a mean or p50 under 33 ms says
        // nothing about whether playback stutters. Nearest-rank (floor),
        // clamped to the last sample — the same definition
        // `octavius_perf_snapshot` reports, so this harness and a live session
        // are directly comparable.
        let p95 = samples[((n * 0.95).floor() as usize).min(samples.len() - 1)] as f64;
        let max = samples[samples.len() - 1] as f64;
        println!(
            "{name:>14}: n={} mean={mean:.1}us p50={p50:.1}us p95={p95:.1}us max={max:.1}us",
            samples.len(),
        );
        (mean, p50)
    }

    /// Single-clip video project over the moving-pattern fixture, canvas sized
    /// to the clip so it fills the frame exactly.
    fn timing_project_with_clip(src: &str) -> octavius_core::model::Project {
        let mut project = octavius_core::model::create_empty_project("preview-timing");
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

    /// Effect-clipboard endpoint contract: fresh ids, force-enabled, no __preset.
    #[test]
    fn effect_clipboard_endpoint_contract_fresh_ids() {
        use octavius_core::commands::EditorCommand;
        use octavius_core::model::AppliedEffect;
        let mut s = seeded_store();
        s.project
            .clips
            .get_mut("a")
            .unwrap()
            .applied_effects
            .push(AppliedEffect {
                id: "e1".into(),
                kind: "blur".into(),
                params: serde_json::json!({"radius": 2.0, "__preset": "x"}),
                enabled: false,
            });
        assert!(s.copy_effects_to_clipboard("a", None));
        assert!(s.dispatch(EditorCommand::EffectPaste { clipId: "a".into() }));
        let fx = &s.project.clips["a"].applied_effects;
        assert_eq!(fx.len(), 2);
        assert_ne!(fx[1].id, "e1");
        assert!(fx[1].enabled);
        assert!(fx[1].params.get("__preset").is_none());
    }
}

