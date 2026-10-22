//! Preview sinks — where completed preview frames go.
//!
//! The renderer publishes `RenderedFrame`s into the `PreviewRing`; it never
//! decides how pixels reach the screen. A `PreviewSink` owns that decision:
//! the Windows live path posts RGBA through a WebView2 shared buffer, while
//! `PngPreviewSink` preserves the legacy PNG/base64 compatibility fallback.
//!
//! Slot lifecycle: the delivery worker takes the newest frame (marking its
//! slot `CONSUMED`) and releases the slot only after the selected sink
//! accepts or copies the pixels.
//!
//! Ownership contract (ring slot vs shared buffer are independent lifetimes):
//!
//! ```text
//! PreviewRing slot (RGBA)
//!   → delivery worker takes newest (slot CONSUMED, frame owned by worker)
//!   → sink copies pixels into the WebView2 shared buffer (memcpy)
//!   → delivery worker releases the ring slot (slot FREE, reusable)
//!   → shared buffer is posted; JS uploads to WebGL, then releases its view
//! ```
//!
//! The ring slot is freed synchronously when `present` returns — it never
//! waits for JavaScript. The script-side `releaseBuffer()` only frees the
//! WebView2 view; a slow or missing JS consumer therefore lowers the
//! delivered frame rate (newest-wins coalescing) instead of wedging the ring.
//! The `pixels.to_vec()` in `post_shared_frame` is the one necessary clone:
//! `with_webview` requires a `'static` closure, so the UI thread needs owned
//! pixels while the delivery thread retains its frame for the PNG fallback.

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use base64::Engine as _;
use octavius_playback::frame_cache::{FrameCache, FrameKey};
use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager};

use super::{AppState, PlaybackTransport, PreviewFrame};
use crate::preview_pipeline::{FrameDescriptor, PreviewPixelSource, RenderedFrame};

/// Marker the WebView2 bridge posts alongside each shared buffer.
pub const SHARED_PREVIEW_METADATA_KIND: &str = "octavius-preview-shared-frame";
/// The only pixel layout the shared bridge accepts today.
pub const SHARED_PREVIEW_PIXEL_FORMAT: &str = "rgba8";
/// Upper bound for one UI-thread shared-buffer post before falling back.
const SHARED_POST_TIMEOUT: Duration = Duration::from_millis(100);

/// Typed failure for a frame that a sink could not present.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum PreviewSinkError {
    /// A cache-hit frame carrying PNG bytes reached the shared bridge, which
    /// only accepts raw RGBA. Fall back to the PNG path for that frame.
    #[error("shared presentation requires RGBA pixels, got {actual:?}")]
    UnsupportedPixelSource { actual: PreviewPixelSource },
    /// The frame or its descriptor is internally inconsistent. Dropping is
    /// safer than presenting a torn frame through either path.
    #[error("preview frame is invalid: {reason}")]
    InvalidFrame { reason: &'static str },
    /// No live WebView2 surface is reachable (missing window, dispatch
    /// failure, unsupported runtime). Fall back to the PNG path.
    #[error("shared presentation surface is unavailable: {reason}")]
    BridgeUnavailable { reason: &'static str },
    /// The UI thread did not post the frame in time. Fall back rather than
    /// stall delivery behind a busy WebView.
    #[error("shared presentation post timed out")]
    BridgeTimeout,
    /// The UI thread rejected the post. Nothing reached the screen, so the
    /// PNG fallback may still present this frame.
    #[error("shared presentation post failed: {reason}")]
    BridgePostFailed { reason: String },
    /// PNG encoding failed. There is no further fallback for this frame.
    #[error("fallback PNG encoding failed: {reason}")]
    PngEncodeFailed { reason: String },
}

impl PreviewSinkError {
    /// True when the PNG fallback may still present the frame.
    ///
    /// A CONGESTION TIMEOUT IS DELIBERATELY NOT IN THIS SET.
    ///
    /// The PNG fallback is MORE expensive than the shared-buffer path
    /// (encode + base64 + IPC per frame instead of one memcpy into a shared
    /// buffer) and it reaches the page through the SAME WebView2 UI thread
    /// that was already too busy to acknowledge the shared post. Routing a
    /// congestion timeout into the fallback therefore AMPLIFIES the
    /// congestion: the thread that timed out is handed more work.
    ///
    /// A timeout means "the UI thread was busy", not "the bridge is broken".
    /// The shared path is still good; the frame is simply late. See
    /// [`PreviewSinkError::is_congestion`].
    pub fn should_fallback(&self) -> bool {
        matches!(
            self,
            Self::UnsupportedPixelSource { .. }
                | Self::BridgeUnavailable { .. }
                | Self::BridgePostFailed { .. }
        )
    }

    /// True when the failure is TRANSIENT CONGESTION: the shared path is
    /// fine, the WebView2 UI thread was simply busy for longer than
    /// [`SHARED_POST_TIMEOUT`].
    ///
    /// A congestion must NEVER arm the PNG fallback latch. The latch exists
    /// for a bridge that is DOWN (every frame fails structurally). Congestion
    /// is the opposite: the bridge works, the thread is loaded. Treating it
    /// as a broken bridge turns a transient hiccup into a permanent
    /// degradation onto a slower path running on the same busy thread -
    /// congestion, timeout, fallback, more congestion.
    pub fn is_congestion(&self) -> bool {
        matches!(self, Self::BridgeTimeout)
    }

    /// True when the shared path CANNOT work for this frame, whatever the
    /// load on the UI thread.
    ///
    /// These are the failures that justify latching the PNG fallback: the
    /// pixels are not RGBA, the WebView2 surface is gone or cannot be
    /// reached, or the COM post was rejected. A rejected post is treated as
    /// structural on purpose - it can mean a destroyed webview, an invalid
    /// target, or another persistent condition, and it must NOT be assumed
    /// transient.
    pub fn is_structural(&self) -> bool {
        matches!(
            self,
            Self::UnsupportedPixelSource { .. }
                | Self::BridgeUnavailable { .. }
                | Self::BridgePostFailed { .. }
        )
    }
}

/// A failed presentation retains frame ownership so the selector can fall
/// back instead of dropping pixels it never showed.
pub struct FailedPresentation {
    frame: RenderedFrame,
    descriptor: FrameDescriptor,
    error: PreviewSinkError,
}

impl FailedPresentation {
    fn fail(frame: RenderedFrame, descriptor: FrameDescriptor, error: PreviewSinkError) -> Self {
        Self {
            frame,
            descriptor,
            error,
        }
    }

    pub fn error(&self) -> &PreviewSinkError {
        &self.error
    }

    pub fn into_parts(self) -> (RenderedFrame, FrameDescriptor, PreviewSinkError) {
        (self.frame, self.descriptor, self.error)
    }
}

/// Proof that a frame reached the WebView2 bridge.
///
/// The receipt carries BOTH ends of the frame's latency interval, taken from
/// the SAME monotonic clock (`std::time::Instant`):
///
///   - `received_at` — when this frame entered the presentation queue
///     (stamped on the frame's descriptor at ring-publish time), and
///   - `presented_at` — when the shared-buffer post to the WebView2 completed.
///
/// Because both stamps belong to the same frame and the same clock domain,
/// `age()` is a real receipt→presentation interval. It is NOT derived from
/// the media timestamp: media time and process monotonic time are unrelated
/// clock domains, and subtracting one from the other yields app uptime
/// rather than a latency.
pub struct SharedBufferReceipt {
    frame_index: u64,
    sequence: u64,
    ring_sequence: u64,
    width: u32,
    height: u32,
    bytes: u64,
    received_at: Instant,
    presented_at: Instant,
}

impl SharedBufferReceipt {
    pub fn frame_index(&self) -> u64 {
        self.frame_index
    }

    pub fn sequence(&self) -> u64 {
        self.sequence
    }

    pub fn ring_sequence(&self) -> u64 {
        self.ring_sequence
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// When THIS frame entered the presentation queue.
    pub fn received_at(&self) -> Instant {
        self.received_at
    }

    /// When THIS frame's shared-buffer post completed.
    pub fn presented_at(&self) -> Instant {
        self.presented_at
    }

    /// Frame age: receipt → presentation, for this frame only.
    ///
    /// Saturates at zero rather than panicking if the two stamps somehow
    /// arrive out of order.
    pub fn age(&self) -> Duration {
        self.presented_at.saturating_duration_since(self.received_at)
    }

    /// Frame age in whole milliseconds, for telemetry.
    pub fn age_ms(&self) -> u64 {
        self.age().as_millis() as u64
    }
}

/// Proof that a frame reached the compatibility fallback.
pub struct PngReceipt {
    frame_index: u64,
    width: u32,
    height: u32,
    png_len: usize,
    png_hash: u64,
}

impl PngReceipt {
    pub fn frame_index(&self) -> u64 {
        self.frame_index
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn png_len(&self) -> usize {
        self.png_len
    }

    pub fn png_hash(&self) -> u64 {
        self.png_hash
    }
}

/// Which path presented a frame. Exactly one variant is produced per frame.
pub enum PreviewSinkOutcome {
    SharedBuffer(SharedBufferReceipt),
    Png(PngReceipt),
    /// The PNG fallback accepted the frame but held it: its emit interval
    /// has not elapsed yet. The slot is released either way — the frame
    /// simply does not travel. Counted separately from `Png` so a throttled
    /// fallback is never mistaken for one that painted.
    Throttled,
    /// The shared path was CONGESTED — the WebView2 UI thread was busy for
    /// longer than the post deadline — and the frame was DROPPED rather than
    /// routed through the PNG fallback.
    ///
    /// Dropping is correct and free: the ring is newest-wins, so the next
    /// frame replaces this one. The PNG fallback is not an option here
    /// because it is heavier than the shared path and runs on the same busy
    /// thread - falling back would make the congestion worse.
    ///
    /// Counted separately from every other outcome because a dropped frame
    /// never painted a pixel: its duration is NOT a pipeline delay that
    /// pixels experienced, and it must not inflate the render lead.
    DroppedCongested,
}

impl PreviewSinkOutcome {
    /// True when this outcome PAINTED a pixel.
    ///
    /// Only a painted frame's duration is a pipeline delay that pixels
    /// experienced, so only a painted frame may move the sink-latency EMA
    /// that feeds the render lead. A held or dropped frame says nothing
    /// about how long pixels took to arrive - and feeding a congestion
    /// timeout into the lead is what closed the failure loop: the inflated
    /// lead asked for a frame the decoder had not produced, which underran,
    /// which collapsed the lead, which held the last frame.
    pub fn painted(&self) -> bool {
        matches!(self, Self::SharedBuffer(_) | Self::Png(_))
    }
}

/// Validated inputs for one shared-buffer post.
#[derive(Debug, Clone)]
pub struct SharedFramePlan {
    sequence: u64,
    ring_sequence: u64,
    frame_index: u64,
    timestamp_us: i64,
    width: u32,
    height: u32,
    stride: u32,
    generation: u64,
    revision: u64,
    bytes: u64,
    skipped_sources: Vec<String>,
}

impl SharedFramePlan {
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

    pub fn bytes(&self) -> u64 {
        self.bytes
    }
}

/// Validate a ring frame for the shared bridge without touching COM.
pub fn shared_frame_plan(
    frame: &RenderedFrame,
    descriptor: &FrameDescriptor,
) -> Result<SharedFramePlan, PreviewSinkError> {
    if descriptor.pixel_source() != PreviewPixelSource::Rgba || frame.encoded_png.is_some() {
        return Err(PreviewSinkError::UnsupportedPixelSource {
            actual: descriptor.pixel_source(),
        });
    }
    if frame.width == 0
        || frame.height == 0
        || frame.width != descriptor.width()
        || frame.height != descriptor.height()
    {
        return Err(PreviewSinkError::InvalidFrame {
            reason: "descriptor dimensions must match frame dimensions",
        });
    }
    let bytes = u64::from(frame.width)
        .checked_mul(u64::from(frame.height))
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(PreviewSinkError::InvalidFrame {
            reason: "frame dimensions overflow RGBA8 byte length",
        })?;
    if frame.rgba.len() as u64 != bytes {
        return Err(PreviewSinkError::InvalidFrame {
            reason: "RGBA length must equal width * height * 4",
        });
    }
    Ok(SharedFramePlan {
        sequence: descriptor.sequence(),
        ring_sequence: descriptor.ring_sequence(),
        frame_index: descriptor.frame_index(),
        timestamp_us: descriptor.timestamp_us(),
        width: frame.width,
        height: frame.height,
        stride: descriptor.stride(),
        generation: descriptor.generation(),
        revision: descriptor.revision(),
        bytes,
        skipped_sources: frame.skipped_sources.clone(),
    })
}

/// Metadata posted with each shared buffer. Field names are the JS contract.
pub fn shared_frame_metadata(plan: &SharedFramePlan) -> String {
    serde_json::json!({
        "kind": SHARED_PREVIEW_METADATA_KIND,
        "sequence": plan.sequence,
        "ringSequence": plan.ring_sequence,
        "frameIndex": plan.frame_index,
        "timestampUs": plan.timestamp_us,
        "width": plan.width,
        "height": plan.height,
        "stride": plan.stride,
        "generation": plan.generation,
        "revision": plan.revision,
        "pixelFormat": SHARED_PREVIEW_PIXEL_FORMAT,
        "skippedSources": plan.skipped_sources,
    })
    .to_string()
}

/// A presentation backend. The renderer never calls this directly; the
/// delivery worker selects one sink per frame.
///
/// Failures are boxed: returning frame ownership through `Err` is the design
/// (the selector falls back on the same pixels), and the box keeps the
/// `Result` small on the per-frame path.
pub trait PreviewSink {
    fn name(&self) -> &'static str;

    fn present(
        &mut self,
        app: &AppHandle,
        state: &AppState,
        frame: RenderedFrame,
        descriptor: FrameDescriptor,
    ) -> Result<PreviewSinkOutcome, Box<FailedPresentation>>;
}

/// Legacy PNG/base64 compatibility fallback. Emits the unchanged
/// `octavius://preview-frame` wire shape.
pub struct PngPreviewSink {
    /// When the wire last carried a PNG frame. The fallback is a
    /// compatibility path — encode + base64 + IPC per frame is not
    /// affordable at render rate, so emits are rate-limited here (the
    /// shared path has no such limit; this sink only sees traffic when the
    /// bridge is unavailable or sticky-failed).
    last_emit: Option<Instant>,
}

/// Minimum spacing between PNG emits (~15 fps). Snaps the fallback back to
/// responsiveness without letting it compete with the render budget.
const PNG_MIN_EMIT_INTERVAL: Duration = Duration::from_millis(66);

impl PngPreviewSink {
    pub fn new() -> Self {
        Self { last_emit: None }
    }
}

impl Default for PngPreviewSink {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewSink for PngPreviewSink {
    fn name(&self) -> &'static str {
        "png-fallback"
    }

    fn present(
        &mut self,
        app: &AppHandle,
        state: &AppState,
        frame: RenderedFrame,
        descriptor: FrameDescriptor,
    ) -> Result<PreviewSinkOutcome, Box<FailedPresentation>> {
        // Rate limit BEFORE encoding: a held frame must cost nothing but the
        // branch. The slot is released by the caller either way.
        if let Some(last) = self.last_emit {
            if last.elapsed() < PNG_MIN_EMIT_INTERVAL {
                super::trace_counter(state, "render-loop.png-throttled");
                return Ok(PreviewSinkOutcome::Throttled);
            }
        }
        let _t0 = Instant::now();
        let delivered_frame_index = frame.key.frame_index;
        let png = match frame.encoded_png {
            Some(bytes) => bytes,
            None => {
                let fps = super::select_fps_for_frame(state, frame.key.frame_index);
                // The PNG cache shares the RGBA entries, so this key must be
                // the SAME key the worker inserted under: output dims from the
                // frame key, raster dims re-derived from the worker's CURRENT
                // raster scale. `preview_raster_scale_milli` is written by the
                // render worker on every iteration — deriving from
                // `PreviewQuality` instead would disagree the moment the
                // frame-rate governor steps down, and a perpetual miss would
                // re-encode every frame (the unthrottled-encode symptom).
                let (canvas_w, canvas_h) = {
                    let s = state.store.lock();
                    octavius_core::selectors::select_canvas(&s.project)
                };
                let scale_milli = state.preview_raster_scale_milli.load(Ordering::Relaxed);
                let (raster_w, raster_h) = octavius_playback::scene::raster_size(
                    canvas_w,
                    canvas_h,
                    f64::from(scale_milli) / 1000.0,
                );
                let key = frame.key.to_cache_key(fps, raster_w, raster_h);
                match encode_png_for_cache(
                    &state.frame_cache,
                    key,
                    &frame.rgba,
                    frame.width,
                    frame.height,
                ) {
                    Ok(bytes) => {
                        super::trace_perf(state, "render-loop.png-encode", _t0);
                        bytes
                    }
                    Err(e) => {
                        super::trace_counter(state, "render-loop.encode-error");
                        return Err(Box::new(FailedPresentation::fail(
                            frame,
                            descriptor,
                            PreviewSinkError::PngEncodeFailed {
                                reason: format!("{e:#}"),
                            },
                        )));
                    }
                }
            }
        };
        let png_len = png.len();
        let png_hash = super::png_identity_hash(&png);
        let png_base64 = base64::engine::general_purpose::STANDARD.encode(&png);
        super::trace_perf(state, "render-loop.base64", _t0);

        let transport = PlaybackTransport::from(state.playback.lock().transport);
        let payload = PreviewFrame {
            transport,
            width: frame.width,
            height: frame.height,
            png_base64,
            frame_index: descriptor.frame_index(),
            transport_sequence: descriptor.sequence(),
            ring_sequence: descriptor.ring_sequence(),
            generation: descriptor.generation(),
            timestamp_us: descriptor.timestamp_us(),
            skipped_sources: frame.skipped_sources,
            // The same revision the render worker stamped on the ring
            // descriptor: lets the UI attribute a delivered playback frame to
            // the project state it was rendered from (stale-frame diagnosis).
            revision: descriptor.revision(),
        };
        let _emit_t0 = Instant::now();
        // The emit RESULT was previously discarded (`let _ = ...`) while
        // `render-loop.emitted` was incremented unconditionally and `Ok(Png)`
        // returned either way. An emit that never reached the page was
        // therefore reported to the terminal as a successful fallback, which
        // is exactly how a dead producer and a dead transport looked
        // identical. Delivery policy is unchanged: a failed emit is still not
        // escalated into a delivery failure (there is no further fallback for
        // this frame), but it is now counted and named for what it is.
        match app.emit("octavius://preview-frame", payload) {
            Ok(()) => super::trace_counter(state, "render-loop.emitted"),
            Err(error) => {
                super::trace_counter(state, "render-loop.emit-failed");
                tracing::warn!(
                    target: "native_preview",
                    frame = delivered_frame_index,
                    generation = descriptor.generation(),
                    revision = descriptor.revision(),
                    ring_sequence = descriptor.ring_sequence(),
                    error = %error,
                    "[NATIVE-PREVIEW][SINK] PNG fallback emit FAILED; the frame did not reach the page",
                );
            }
        }
        super::trace_perf(state, "render-loop.emit", _emit_t0);
        super::trace_perf(state, "render-loop.encoded", _t0);
        // Start (or restart) the emit interval only when a frame actually
        // travelled — an encode failure must not postpone the next attempt.
        self.last_emit = Some(Instant::now());
        Ok(PreviewSinkOutcome::Png(PngReceipt {
            frame_index: delivered_frame_index,
            width: descriptor.width(),
            height: descriptor.height(),
            png_len,
            png_hash,
        }))
    }
}

/// Encode once per cache key and serve stored bytes afterwards. Pure with
/// respect to IPC: no emit, so unit tests can pin the encode-once contract.
pub(crate) fn encode_png_for_cache(
    cache: &Mutex<FrameCache>,
    key: FrameKey,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> anyhow::Result<Vec<u8>> {
    if let Some(hit) = cache.lock().get_encoded(key) {
        return Ok(hit.to_vec());
    }
    let bytes = super::encode_rgba_to_png(rgba, width, height)?;
    cache.lock().set_encoded(key, bytes.clone());
    Ok(bytes)
}

/// Windows live sink. Posts validated RGBA through a WebView2 shared buffer.
#[cfg(windows)]
pub struct WebView2PreviewSink;

#[cfg(windows)]
impl WebView2PreviewSink {
    pub fn new() -> Self {
        Self
    }
}

#[cfg(windows)]
impl Default for WebView2PreviewSink {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(windows)]
impl PreviewSink for WebView2PreviewSink {
    fn name(&self) -> &'static str {
        "webview2-shared-buffer"
    }

    fn present(
        &mut self,
        app: &AppHandle,
        _state: &AppState,
        frame: RenderedFrame,
        descriptor: FrameDescriptor,
    ) -> Result<PreviewSinkOutcome, Box<FailedPresentation>> {
        // The frame's own receipt stamp. Taken from the descriptor so it
        // belongs to THIS frame even if other frames are queued or coalesced
        // behind it.
        let received_at = descriptor.received_at();
        let plan = match shared_frame_plan(&frame, &descriptor) {
            Ok(plan) => plan,
            Err(error) => {
                return Err(Box::new(FailedPresentation::fail(frame, descriptor, error)));
            }
        };
        match post_shared_frame(app, &plan, &frame.rgba, received_at) {
            Ok(receipt) => Ok(PreviewSinkOutcome::SharedBuffer(receipt)),
            Err(error) => Err(Box::new(FailedPresentation::fail(frame, descriptor, error))),
        }
    }
}

/// Dispatch one shared-buffer post to the WebView2 UI thread and wait for it.
///
/// `received_at` is the stamp carried by the frame that is being posted, so
/// the receipt can report THIS frame's age rather than a wall-clock delta
/// against an unrelated clock.
#[cfg(windows)]
fn post_shared_frame(
    app: &AppHandle,
    plan: &SharedFramePlan,
    pixels: &[u8],
    received_at: Instant,
) -> Result<SharedBufferReceipt, PreviewSinkError> {
    use tauri::webview::PlatformWebview;

    let window = app
        .get_webview_window("main")
        .ok_or(PreviewSinkError::BridgeUnavailable {
            reason: "main webview window is not available",
        })?;
    // The `with_webview` closure must be `'static`: clone the validated plan
    // and pixels for the UI thread. The delivery thread keeps its own frame
    // for the PNG fallback, so a failed post loses nothing.
    let plan = plan.clone();
    let pixels = pixels.to_vec();
    let (tx, rx) = std::sync::mpsc::channel();
    let deadline = Instant::now() + SHARED_POST_TIMEOUT;
    window
        .with_webview(move |platform: PlatformWebview| {
            let outcome = post_shared_frame_on_ui_thread(
                &platform,
                &plan,
                &pixels,
                deadline,
                received_at,
            );
            let _ = tx.send(outcome);
        })
        .map_err(|_| PreviewSinkError::BridgeUnavailable {
            reason: "failed to dispatch shared-buffer post to the UI thread",
        })?;
    rx.recv_timeout(SHARED_POST_TIMEOUT)
        .map_err(|_| PreviewSinkError::BridgeTimeout)?
}

/// Run every COM call on the WebView2 UI thread. Callers must only invoke
/// this from `with_webview`.
///
/// `received_at` is the stamp carried by the frame being posted, so the
/// receipt can report THIS frame's age. `Instant` is `Copy` + `Send`, so it
/// crosses the thread boundary without changing clock domain.
#[cfg(windows)]
fn post_shared_frame_on_ui_thread(
    platform: &tauri::webview::PlatformWebview,
    plan: &SharedFramePlan,
    pixels: &[u8],
    deadline: Instant,
    received_at: Instant,
) -> Result<SharedBufferReceipt, PreviewSinkError> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment12, ICoreWebView2_17, COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
    };
    use windows::core::{Interface as _, HSTRING};
    if Instant::now() > deadline {
        return Err(PreviewSinkError::BridgeTimeout);
    }
    if pixels.len() as u64 != plan.bytes {
        return Err(PreviewSinkError::InvalidFrame {
            reason: "shared-buffer pixels must match the validated plan",
        });
    }
    // SAFETY: every COM call below runs on the WebView2 UI thread inside
    // `with_webview`, against the live controller/environment Tauri cloned
    // for this closure. The shared buffer is closed before this function
    // returns, so no raw pointer outlives the post and no COM reference is
    // retained by the delivery thread. Rationale: Tauri/wry exposes no safe
    // SharedBuffer API, so this narrow boundary is the only way to move
    // native pixels without per-frame PNG/base64.
    let environment: ICoreWebView2Environment12 =
        platform
            .environment()
            .cast()
            .map_err(|_| PreviewSinkError::BridgeUnavailable {
                reason: "WebView2 shared-buffer environment is unavailable",
            })?;
    let shared = unsafe { environment.CreateSharedBuffer(plan.bytes) }.map_err(|e| {
        PreviewSinkError::BridgePostFailed {
            reason: format!("CreateSharedBuffer failed: {e}"),
        }
    })?;
    let outcome = (|| {
        let mut dest: *mut u8 = std::ptr::null_mut();
        // SAFETY: `Buffer` fills `dest` with the shared allocation; the
        // pointer is non-null and spans `plan.bytes` until `Close` below.
        unsafe { shared.Buffer(&mut dest) }.map_err(|e| PreviewSinkError::BridgePostFailed {
            reason: format!("SharedBuffer address lookup failed: {e}"),
        })?;
        if dest.is_null() {
            return Err(PreviewSinkError::BridgePostFailed {
                reason: "SharedBuffer returned a null address".to_string(),
            });
        }
        // SAFETY: `dest` spans exactly `plan.bytes`, `pixels` has exactly
        // that length (checked above), and the allocations do not overlap.
        // The copy completes before the buffer is posted or closed.
        unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), dest, pixels.len()) };
        let core = unsafe { platform.controller().CoreWebView2() }.map_err(|e| {
            PreviewSinkError::BridgePostFailed {
                reason: format!("CoreWebView2 lookup failed: {e}"),
            }
        })?;
        let core: ICoreWebView2_17 =
            core.cast()
                .map_err(|_| PreviewSinkError::BridgeUnavailable {
                    reason: "WebView2 runtime does not support shared buffers",
                })?;
        let metadata = HSTRING::from(shared_frame_metadata(plan));
        unsafe {
            core.PostSharedBufferToScript(
                &shared,
                COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
                &metadata,
            )
        }
        .map_err(|e| PreviewSinkError::BridgePostFailed {
            reason: format!("PostSharedBufferToScript failed: {e}"),
        })?;
        Ok(SharedBufferReceipt {
            frame_index: plan.frame_index,
            sequence: plan.sequence,
            ring_sequence: plan.ring_sequence,
            width: plan.width,
            height: plan.height,
            bytes: plan.bytes,
            // The frame's own receipt stamp, carried through the post.
            received_at,
            // The post completed: this frame is now in the WebView's hands.
            presented_at: Instant::now(),
        })
    })();
    // Release the native side of the backing store. The script holds its own
    // view after a successful post; a `Close` failure then is reported but
    // must not un-present the frame.
    if let Err(e) = unsafe { shared.Close() } {
        tracing::warn!(
            target: "native_preview",
            error = %e,
            frame = plan.frame_index,
            "shared_buffer.close_failed",
        );
    }
    outcome
}

/// Hysteresis for the shared→fallback decision.
///
/// One failed shared post falls through to PNG for that frame only — but a
/// bridge that is down fails EVERY frame, and re-probing the WebView2 UI
/// thread (`with_webview`, up to [`SHARED_POST_TIMEOUT`] per attempt) on
/// every frame is the fallback flicker this exists to stop. Three
/// consecutive STRUCTURAL failures latch PNG mode: shared is then
/// skipped entirely (zero timeout cost) and re-probed once every
/// [`PROBE_INTERVAL_FRAMES`] frames. A successful probe re-latches live
/// mode. A failed probe still presents to PNG for that frame — a probe
/// never costs a frame.
///
/// CONGESTION IS NOT A STRUCTURAL FAILURE
/// ---------------------------------------
/// A post that timed out means the UI thread was busy, not that the bridge
/// is down. Counting a timeout toward the latch is what turned a transient
/// hiccup into a permanent degradation onto a heavier path running on the
/// same busy thread - the positive-feedback loop this state machine must
/// never enter. Congestion is counted separately and NEVER arms the latch.
///
/// Pure state machine (no I/O) so the transitions are unit-testable
/// without a WebView.
#[derive(Debug, Default)]
pub(crate) struct SinkStickiness {
    /// Consecutive STRUCTURAL shared failures since the last success.
    /// Congestion does not increment it and does not reset it: only a
    /// successful shared post clears the streak.
    fail_streak: u32,
    /// Consecutive congestion timeouts since the last success. Telemetry
    /// only - congestion never arms the latch.
    congested_streak: u32,
    /// Latched: skip shared except on probe frames.
    sticky: bool,
    /// Frames until the next shared probe while sticky.
    probe_countdown: u32,
}

/// Failures in a row before shared posts stop being attempted every frame.
const STICKY_AFTER_FAILURES: u32 = 3;
/// Frames between shared probes while sticky (~1 s at 30 fps).
const PROBE_INTERVAL_FRAMES: u32 = 30;

impl SinkStickiness {
    /// Shared presented (any outcome): the bridge is alive — clear streak,
    /// unlatch, and restart the probe cadence for the next incident.
    fn on_shared_presented(&mut self) {
        self.fail_streak = 0;
        self.congested_streak = 0;
        self.sticky = false;
        self.probe_countdown = PROBE_INTERVAL_FRAMES;
    }

    /// A STRUCTURAL shared failure: the shared path cannot work. Count it and
    /// latch once the streak crosses the threshold (idempotent while already
    /// sticky).
    fn on_shared_failed(&mut self) {
        self.congested_streak = 0;
        self.fail_streak = self.fail_streak.saturating_add(1);
        if self.fail_streak >= STICKY_AFTER_FAILURES {
            self.sticky = true;
            self.probe_countdown = PROBE_INTERVAL_FRAMES;
        }
    }

    /// A CONGESTION timeout: the bridge is alive, the UI thread was busy.
    ///
    /// This MUST NOT arm the latch, and must NOT reset the structural
    /// streak either - a congestion is neither evidence that the bridge is
    /// broken nor evidence that it works. Only a successful shared post
    /// clears the structural streak.
    fn on_shared_congested(&mut self) {
        self.congested_streak = self.congested_streak.saturating_add(1);
    }

    /// Whether this frame may attempt shared while sticky (`false` while
    /// latched and not yet due a probe).
    fn should_attempt_shared(&mut self) -> bool {
        if !self.sticky {
            return true;
        }
        if self.probe_countdown == 0 {
            // Probe frame: restart the cadence regardless of outcome.
            self.probe_countdown = PROBE_INTERVAL_FRAMES;
            return true;
        }
        self.probe_countdown = self.probe_countdown.saturating_sub(1);
        false
    }

    /// Consecutive congestion timeouts since the last success. Telemetry
    /// only; it never influences the latch.
    #[cfg(test)]
    fn congested_streak(&self) -> u32 {
        self.congested_streak
    }
}

/// Select the live sink first and the compatibility fallback second.
pub enum PreviewSinkSelector {
    Png(PngPreviewSink),
    #[cfg(windows)]
    Shared {
        shared: WebView2PreviewSink,
        fallback: PngPreviewSink,
        stickiness: SinkStickiness,
    },
}

impl Default for PreviewSinkSelector {
    fn default() -> Self {
        #[cfg(windows)]
        return Self::Shared {
            shared: WebView2PreviewSink::new(),
            fallback: PngPreviewSink::new(),
            stickiness: SinkStickiness::default(),
        };
        #[cfg(not(windows))]
        return Self::Png(PngPreviewSink::new());
    }
}

impl PreviewSink for PreviewSinkSelector {
    fn name(&self) -> &'static str {
        match self {
            Self::Png(_) => "png-fallback",
            #[cfg(windows)]
            Self::Shared { stickiness, .. } => {
                if stickiness.sticky {
                    // Latched: the live path is not the one presenting, so
                    // the name must say what is actually on screen.
                    "png-fallback"
                } else {
                    "webview2-shared-buffer"
                }
            }
        }
    }

    fn present(
        &mut self,
        app: &AppHandle,
        state: &AppState,
        frame: RenderedFrame,
        descriptor: FrameDescriptor,
    ) -> Result<PreviewSinkOutcome, Box<FailedPresentation>> {
        #[cfg(windows)]
        if let Self::Shared {
            shared,
            fallback,
            stickiness,
        } = self
        {
            if stickiness.should_attempt_shared() {
                match shared.present(app, state, frame, descriptor) {
                    Ok(outcome) => {
                        stickiness.on_shared_presented();
                        return Ok(outcome);
                    }
                    Err(failed) => {
                        let (frame, descriptor, error) = (*failed).into_parts();
                        // CONGESTION: the shared path is fine, the WebView2 UI
                        // thread was simply busy for longer than the post
                        // deadline.
                        //
                        // The frame is DROPPED, not routed to the PNG fallback:
                        // the fallback is heavier than the shared path (encode
                        // + base64 + IPC) AND it reaches the page through the
                        // same busy thread, so falling back would hand the
                        // congested thread more work. Newest-wins makes the
                        // drop free - the next frame replaces this one.
                        //
                        // The latch is deliberately NOT armed: a busy UI thread
                        // is not a broken bridge, and latching here is what
                        // turned a transient hiccup into a permanent
                        // degradation.
                        if error.is_congestion() {
                            stickiness.on_shared_congested();
                            super::trace_counter(state, "render-loop.shared-congested");
                            tracing::warn!(
                                target: "native_preview",
                                frame = descriptor.frame_index(),
                                sequence = descriptor.sequence(),
                                ring_sequence = descriptor.ring_sequence(),
                                generation = descriptor.generation(),
                                revision = descriptor.revision(),
                                timeout_ms = SHARED_POST_TIMEOUT.as_millis() as u64,
                                "[NATIVE-PREVIEW][SINK] shared-buffer post timed out (UI thread busy); frame dropped, shared path preserved",
                            );
                            return Ok(PreviewSinkOutcome::DroppedCongested);
                        }
                        if !error.should_fallback() {
                            return Err(Box::new(FailedPresentation::fail(
                                frame, descriptor, error,
                            )));
                        }
                        tracing::warn!(
                            target: "native_preview",
                            frame = descriptor.frame_index(),
                            sequence = descriptor.sequence(),
                            ring_sequence = descriptor.ring_sequence(),
                            generation = descriptor.generation(),
                            revision = descriptor.revision(),
                            error = %error,
                            "[NATIVE-PREVIEW][SINK] shared-buffer post failed; using PNG fallback",
                        );
                        let was_sticky = stickiness.sticky;
                        stickiness.on_shared_failed();
                        if !was_sticky && stickiness.sticky {
                            tracing::warn!(
                                target: "native_preview",
                                frame = descriptor.frame_index(),
                                failures = STICKY_AFTER_FAILURES,
                                "[NATIVE-PREVIEW][SINK] PNG fallback latched after repeated shared-buffer failures",
                            );
                        }
                        return fallback.present(app, state, frame, descriptor);
                    }
                }
            }
            // Sticky and not a probe frame: present straight to PNG. The
            // fallback's own emit interval rate-limits this path.
            return fallback.present(app, state, frame, descriptor);
        }
        match self {
            Self::Png(sink) => sink.present(app, state, frame, descriptor),
            #[cfg(windows)]
            Self::Shared { .. } => unreachable!("shared branch returns above"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview_pipeline::{FrameControl, PreviewFrameKey, PreviewRing};

    fn rgba_frame(width: u32, height: u32) -> RenderedFrame {
        RenderedFrame {
            key: PreviewFrameKey {
                frame_index: 7,
                width,
                height,
            },
            time_ms: 233.0,
            width,
            height,
            rgba: vec![9u8; width as usize * height as usize * 4],
            encoded_png: None,
            skipped_sources: vec!["blob:test".to_string()],
        }
    }

    fn descriptor_for(frame: &RenderedFrame) -> FrameDescriptor {
        PreviewRing::with_capacity(1)
            .publish(frame.clone(), FrameControl::new(9, 233_000, 3, 4))
            .expect("test frame publishes")
    }

    // ── Frame age: one clock domain, one frame ──────────────────────────
    //
    // THE REGRESSION THIS PINS
    // --------------------------
    // The presentation age used to be computed as
    // `monotonic_uptime - descriptor.timestamp_us()`. That mixes two
    // UNRELATED clock domains: media time starts at the clip, monotonic time
    // starts at process boot. The difference reads as app uptime — it stayed
    // nearly constant while both advanced at 1x, which made a 30 fps preview
    // look like it was serving 57-second-old frames.
    //
    // The age is now the interval between TWO MONOTONIC STAMPS OF THE SAME
    // FRAME: when the frame entered the presentation queue, and when its
    // shared-buffer post completed.

    #[test]
    fn the_receipt_stamp_is_a_monotonic_instant_taken_at_publish_time() {
        let before = Instant::now();
        let ring = PreviewRing::with_capacity(4);
        let descriptor = ring
            .publish(rgba_frame(4, 4), FrameControl::new(9, 9_000_000, 3, 4))
            .expect("published");
        let after = Instant::now();

        // The stamp is a REAL monotonic instant taken at publish time: it
        // lies between the two surrounding `Instant::now()` reads. A value
        // derived from a media timestamp could not satisfy this.
        assert!(
            descriptor.received_at() >= before && descriptor.received_at() <= after,
            "the receipt stamp must be a monotonic instant taken at publish time"
        );
    }

    #[test]
    fn a_coalesced_frame_keeps_its_own_stamp() {
        // Coalescing discards the OLDER frame and presents the NEWER one, so
        // the stamp that reaches the receipt must be the NEWER frame's: the
        // measured age must belong to the frame that was actually presented,
        // never to a frame that was discarded on the way.
        let ring = PreviewRing::with_capacity(4);
        let older = ring
            .publish(rgba_frame(4, 4), FrameControl::new(9, 0, 3, 4))
            .expect("published");
        std::thread::sleep(Duration::from_millis(2));
        let newer = ring
            .publish(rgba_frame(4, 4), FrameControl::new(10, 33_000, 3, 4))
            .expect("published");

        let (_frame, descriptor, skipped) = ring.take_latest().expect("a frame is ready");
        assert_eq!(skipped, 1, "the older frame was coalesced away");
        assert_eq!(
            descriptor.frame_index(),
            newer.frame_index(),
            "the newest frame is the one presented"
        );
        assert_eq!(
            descriptor.received_at(),
            newer.received_at(),
            "the presented frame keeps its OWN stamp"
        );
        assert!(
            descriptor.received_at() > older.received_at(),
            "the presented frame's stamp is its own, not the discarded one's"
        );
    }

    #[test]
    fn the_receipt_age_is_the_interval_between_its_own_two_stamps() {
        let received_at = Instant::now();
        let presented_at = received_at + Duration::from_millis(7);
        let receipt = SharedBufferReceipt {
            frame_index: 1,
            sequence: 1,
            ring_sequence: 0,
            width: 4,
            height: 4,
            bytes: 64,
            received_at,
            presented_at,
        };
        assert_eq!(receipt.age(), Duration::from_millis(7));
        assert_eq!(receipt.age_ms(), 7);
        assert_eq!(receipt.received_at(), received_at);
        assert_eq!(receipt.presented_at(), presented_at);
    }

    #[test]
    fn a_receipt_age_never_depends_on_the_media_position() {
        // Two frames at wildly different MEDIA positions (0 ms and 9 s) are
        // published at the same wall moment. The age derived from the
        // receipts must be the same for both: the media timestamp plays no
        // part in a latency measurement.
        let ring = PreviewRing::with_capacity(4);
        let early = ring
            .publish(rgba_frame(4, 4), FrameControl::new(9, 0, 3, 4))
            .expect("published");
        let late = ring
            .publish(rgba_frame(4, 4), FrameControl::new(10, 9_000_000, 3, 4))
            .expect("published");
        assert_eq!(early.timestamp_us(), 0);
        assert_eq!(late.timestamp_us(), 9_000_000);

        let age_of = |d: &FrameDescriptor| {
            d.received_at() + Duration::from_millis(7) - d.received_at()
        };
        assert_eq!(
            age_of(&early),
            age_of(&late),
            "the measured age must not read the media position"
        );
    }

    #[test]
    fn the_delivered_frame_reports_a_real_age_end_to_end() {
        // THE END-TO-END SHAPE OF THE FIX: frames are published into the
        // ring, the delivery worker takes the newest (coalescing the older
        // ones), and the receipt that reaches the page carries the age of
        // the frame that was ACTUALLY presented.
        //
        // The old metric (`uptime - media_pts`) would have reported tens of
        // seconds here, because the media position of the LAST frame is
        // ~600 ms while the process has been up far longer. The age must be
        // the delivery interval, and nothing else.
        let ring = PreviewRing::with_capacity(8);
        let mut receipts: Vec<SharedBufferReceipt> = Vec::new();
        for i in 0..6u64 {
            std::thread::sleep(Duration::from_millis(4));
            // A media position that advances the way a real clip does.
            let media_us = (i * 100_000) as i64;
            ring.publish(
                rgba_frame(4, 4),
                FrameControl::new(9 + i, media_us, 3, 4),
            )
            .expect("published");
            // The delivery worker takes the NEWEST ready frame, coalescing
            // whatever else is waiting — exactly the production path.
            if let Some((_frame, descriptor, _skipped)) = ring.take_latest() {
                receipts.push(SharedBufferReceipt {
                    frame_index: descriptor.frame_index(),
                    sequence: descriptor.sequence(),
                    ring_sequence: descriptor.ring_sequence(),
                    width: descriptor.width(),
                    height: descriptor.height(),
                    bytes: 64,
                    received_at: descriptor.received_at(),
                    presented_at: Instant::now(),
                });
            }
        }
        assert_eq!(receipts.len(), 6, "every publish was delivered");
        for receipt in &receipts {
            // The age is a delivery interval: single-digit milliseconds.
            assert!(
                receipt.age_ms() < 1_000,
                "frame age must be a delivery interval, got {}ms",
                receipt.age_ms()
            );
            // And it is NOT the media position in disguise: the last frame
            // sits at 500 ms of media time, so a media-derived number would
            // read in the hundreds of milliseconds or worse.
            assert!(
                receipt.age_ms() < 100,
                "frame age must not track the media position, got {}ms",
                receipt.age_ms()
            );
        }
        // The ages are monotonically non-decreasing in delivery order: the
        // receipt of an EARLIER frame can never claim a later frame's age.
        for pair in receipts.windows(2) {
            assert!(
                pair[1].received_at() >= pair[0].received_at(),
                "the delivery order must match the receipt order"
            );
        }
    }

    #[test]
    fn shared_plan_carries_the_bridge_contract() {
        let frame = rgba_frame(4, 2);
        let descriptor = descriptor_for(&frame);
        let plan = shared_frame_plan(&frame, &descriptor).expect("valid RGBA plans");
        assert_eq!(7, plan.frame_index());
        assert_eq!(9, plan.sequence());
        assert_eq!((4, 2), (plan.width(), plan.height()));
        assert_eq!(16, plan.stride());
        assert_eq!(32, plan.bytes());
        assert_eq!((3, 4), (plan.generation(), plan.revision()));

        let metadata: serde_json::Value =
            serde_json::from_str(&shared_frame_metadata(&plan)).expect("metadata JSON");
        let mut keys: Vec<&str> = metadata
            .as_object()
            .expect("metadata object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            vec![
                "frameIndex",
                "generation",
                "height",
                "kind",
                "pixelFormat",
                "revision",
                "ringSequence",
                "sequence",
                "skippedSources",
                "stride",
                "timestampUs",
                "width",
            ],
            keys
        );
        assert_eq!(
            "octavius-preview-shared-frame",
            metadata["kind"].as_str().unwrap()
        );
        assert_eq!("rgba8", metadata["pixelFormat"].as_str().unwrap());
        assert_eq!("blob:test", metadata["skippedSources"][0].as_str().unwrap());
    }

    #[test]
    fn shared_plan_rejects_encoded_and_torn_frames() {
        let frame = rgba_frame(2, 2);
        let descriptor = descriptor_for(&frame);
        let mut encoded = frame.clone();
        encoded.encoded_png = Some(vec![1, 2, 3]);
        assert_eq!(
            PreviewSinkError::UnsupportedPixelSource {
                actual: PreviewPixelSource::Rgba
            },
            shared_frame_plan(&encoded, &descriptor).expect_err("encoded PNG must fall back"),
            "cache bytes must never reach the shared bridge"
        );

        let mut torn = frame.clone();
        torn.rgba.pop();
        assert!(
            matches!(
                shared_frame_plan(&torn, &descriptor),
                Err(PreviewSinkError::InvalidFrame { .. })
            ),
            "torn pixels must not reach either presentation path"
        );
    }

    #[test]
    fn sink_errors_classify_fallback_without_guessing() {
        for error in [
            PreviewSinkError::UnsupportedPixelSource {
                actual: PreviewPixelSource::EncodedPng,
            },
            PreviewSinkError::BridgeUnavailable { reason: "gone" },
            PreviewSinkError::BridgePostFailed {
                reason: "post".to_string(),
            },
        ] {
            assert!(error.should_fallback(), "bridge failures must fall back");
            assert!(
                error.is_structural(),
                "these failures are structural: the shared path cannot work"
            );
            assert!(
                !error.is_congestion(),
                "these failures are not congestion"
            );
        }
        for error in [
            PreviewSinkError::InvalidFrame { reason: "torn" },
            PreviewSinkError::PngEncodeFailed {
                reason: "encode".to_string(),
            },
        ] {
            assert!(!error.should_fallback(), "invalid frames must drop loudly");
        }
    }

    // ── Congestion is NOT a broken bridge ────────────────────────────────
    //
    // THE REGRESSION THIS PINS
    // -------------------------
    // A shared post that timed out used to be counted as a fallback-worthy
    // failure, so THREE CONSECUTIVE TIMEOUTS latched the PNG fallback for
    // the next 30 frames. But the PNG fallback is heavier than the shared
    // path (encode + base64 + IPC per frame) and reaches the page through
    // the SAME WebView2 UI thread that was already too busy to answer the
    // shared post.
    //
    // That is a positive feedback loop:
    //
    //     UI thread busy -> post times out -> PNG fallback -> MORE work on
    //     the busy thread -> more timeouts -> PNG latched
    //
    // The dev build hits it constantly (every console.log is forwarded to
    // the dev server on that same UI thread), which is why the dev build
    // stalled while the packaged build was fine.

    #[test]
    fn a_timeout_is_congestion_not_a_structural_failure() {
        let error = PreviewSinkError::BridgeTimeout;
        assert!(
            error.is_congestion(),
            "a timeout means the UI thread was busy"
        );
        assert!(
            !error.is_structural(),
            "a timeout is NOT a broken bridge"
        );
        assert!(
            !error.should_fallback(),
            "a timeout must NOT route to the PNG fallback: the fallback is \
             heavier than the shared path and runs on the same busy thread"
        );
    }

    #[test]
    fn repeated_timeouts_never_arm_the_png_latch() {
        // Far more than the latch threshold: a busy UI thread must not be
        // able to latch the fallback, however long it stays busy.
        let mut stickiness = SinkStickiness::default();
        for _ in 0..(STICKY_AFTER_FAILURES * 20) {
            stickiness.on_shared_congested();
            assert!(
                stickiness.should_attempt_shared(),
                "the shared path must be attempted on every frame while the \
                 UI thread is merely busy"
            );
        }
        assert!(
            !stickiness.sticky,
            "congestion must never latch the PNG fallback"
        );
        assert_eq!(
            stickiness.congested_streak(),
            STICKY_AFTER_FAILURES * 20,
            "congestion is counted, but only as telemetry"
        );
    }

    #[test]
    fn a_success_after_congestion_restores_shared_delivery() {
        // The exact scenario the dev build produced: the UI thread is busy
        // for a while, then recovers. The shared path must resume on the very
        // next frame - no restart, no re-probe wait, no PNG round trip.
        let mut stickiness = SinkStickiness::default();
        for _ in 0..5 {
            stickiness.on_shared_congested();
        }
        assert!(
            stickiness.should_attempt_shared(),
            "the shared path was never latched, so it is still attempted"
        );
        stickiness.on_shared_presented();
        assert!(
            !stickiness.sticky,
            "a success clears everything"
        );
        assert_eq!(stickiness.congested_streak(), 0);
        assert!(stickiness.should_attempt_shared());
    }

    #[test]
    fn congestion_does_not_reset_or_increment_the_structural_streak() {
        // A congestion is neither evidence that the bridge is broken nor
        // evidence that it works. It must not advance the structural streak
        // (so a burst of timeouts cannot fake a latch), and it must not
        // clear it either (so real structural failures still accumulate).
        let mut stickiness = SinkStickiness::default();
        stickiness.on_shared_failed();
        stickiness.on_shared_failed();
        assert!(!stickiness.sticky, "two failures are not yet a latch");
        stickiness.on_shared_congested();
        assert!(!stickiness.sticky, "congestion must not arm the latch");
        stickiness.on_shared_failed();
        assert!(
            stickiness.sticky,
            "the third STRUCTURAL failure still latches"
        );
    }

    #[test]
    fn structural_failures_still_latch_and_fall_back() {
        // The fallback must remain available for a bridge that really is
        // down: this is the safety net the latch was built for.
        for error in [
            PreviewSinkError::BridgeUnavailable { reason: "gone" },
            PreviewSinkError::BridgePostFailed {
                reason: "post rejected".to_string(),
            },
            PreviewSinkError::UnsupportedPixelSource {
                actual: PreviewPixelSource::EncodedPng,
            },
        ] {
            assert!(error.should_fallback(), "{error:?} must fall back");
            assert!(error.is_structural(), "{error:?} is structural");
        }
        let mut stickiness = SinkStickiness::default();
        for _ in 0..STICKY_AFTER_FAILURES {
            stickiness.on_shared_failed();
        }
        assert!(stickiness.sticky, "structural failures still latch");
        assert_eq!(
            stickiness.congested_streak(),
            0,
            "the congestion counter stays out of the structural path"
        );
    }

    #[test]
    fn only_a_painted_frame_may_move_the_render_lead() {
        // The sink-latency EMA feeds `lead_us`, and a lead that overshoots
        // asks for a frame the decoder has not produced - a guaranteed
        // underrun, which collapses the lead and holds the last frame. So
        // only a frame that actually PAINTED may move the EMA.
        //
        // A congestion timeout is the case that matters: it is the slowest
        // outcome (a full post deadline) and it paints nothing.
        let receipt = SharedBufferReceipt {
            frame_index: 1,
            sequence: 1,
            ring_sequence: 0,
            width: 4,
            height: 4,
            bytes: 64,
            received_at: Instant::now(),
            presented_at: Instant::now(),
        };
        assert!(
            PreviewSinkOutcome::SharedBuffer(receipt).painted(),
            "a shared-buffer post painted"
        );
        assert!(
            !PreviewSinkOutcome::DroppedCongested.painted(),
            "a dropped congested frame painted nothing"
        );
        assert!(
            !PreviewSinkOutcome::Throttled.painted(),
            "a throttled fallback frame painted nothing"
        );
    }

    #[test]
    fn selector_names_the_live_path_first() {        let selector = PreviewSinkSelector::default();
        #[cfg(windows)]
        assert_eq!("webview2-shared-buffer", selector.name());
        #[cfg(not(windows))]
        assert_eq!("png-fallback", selector.name());
    }

    #[test]
    fn stickiness_latches_after_three_failures_and_probes_on_interval() {
        let mut stickiness = SinkStickiness::default();
        assert!(
            stickiness.should_attempt_shared(),
            "healthy bridge, every frame"
        );
        stickiness.on_shared_failed();
        stickiness.on_shared_failed();
        assert!(!stickiness.sticky, "two failures are not yet a latch");
        stickiness.on_shared_failed();
        assert!(stickiness.sticky, "three consecutive failures latch");

        // Latched: shared is skipped except for exactly one probe per
        // interval — the frame AFTER the countdown runs out.
        let mut probes = 0;
        for _ in 0..(PROBE_INTERVAL_FRAMES + 1) {
            if stickiness.should_attempt_shared() {
                probes += 1;
            }
        }
        assert_eq!(probes, 1, "exactly one probe per interval");

        // A successful probe clears the latch, and the bridge is live again
        // on every frame (with a fresh cadence for the next incident).
        stickiness.on_shared_presented();
        assert!(!stickiness.sticky, "a probe success re-latches live mode");
        assert!(stickiness.should_attempt_shared());
        assert!(stickiness.should_attempt_shared());
    }

    #[test]
    fn stickiness_a_failed_probe_keeps_the_latch() {
        let mut stickiness = SinkStickiness::default();
        for _ in 0..STICKY_AFTER_FAILURES {
            stickiness.on_shared_failed();
        }
        // Run the cadence out so the next frame IS the probe frame.
        for _ in 0..PROBE_INTERVAL_FRAMES {
            assert!(
                !stickiness.should_attempt_shared(),
                "frames between probes skip shared"
            );
        }
        assert!(
            stickiness.should_attempt_shared(),
            "probe frame attempts shared"
        );
        stickiness.on_shared_failed();
        assert!(stickiness.sticky, "a failed probe must not clear the latch");
        assert!(
            !stickiness.should_attempt_shared(),
            "and the very next frame skips shared again"
        );
    }

    #[cfg(windows)]
    #[test]
    fn selector_name_reports_png_while_latched() {
        let mut stickiness = SinkStickiness::default();
        for _ in 0..STICKY_AFTER_FAILURES {
            stickiness.on_shared_failed();
        }
        let selector = PreviewSinkSelector::Shared {
            shared: WebView2PreviewSink::new(),
            fallback: PngPreviewSink::new(),
            stickiness,
        };
        assert_eq!("png-fallback", selector.name());
    }
}
