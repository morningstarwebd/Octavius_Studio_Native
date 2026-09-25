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
    pub fn should_fallback(&self) -> bool {
        matches!(
            self,
            Self::UnsupportedPixelSource { .. }
                | Self::BridgeUnavailable { .. }
                | Self::BridgeTimeout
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
pub struct SharedBufferReceipt {
    frame_index: u64,
    sequence: u64,
    ring_sequence: u64,
    width: u32,
    height: u32,
    bytes: u64,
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
pub struct PngPreviewSink;

impl PngPreviewSink {
    pub fn new() -> Self {
        Self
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
        let _t0 = Instant::now();
        let delivered_frame_index = frame.key.frame_index;
        let png = match frame.encoded_png {
            Some(bytes) => bytes,
            None => {
                let fps = super::select_fps_for_frame(state, frame.key.frame_index);
                let key = frame.key.to_cache_key(fps);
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
            skipped_sources: frame.skipped_sources,
        };
        let _emit_t0 = Instant::now();
        let _ = app.emit("octavius://preview-frame", payload);
        super::trace_perf(state, "render-loop.emit", _emit_t0);
        super::trace_counter(state, "render-loop.emitted");
        super::trace_perf(state, "render-loop.encoded", _t0);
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
        let plan = match shared_frame_plan(&frame, &descriptor) {
            Ok(plan) => plan,
            Err(error) => {
                return Err(Box::new(FailedPresentation::fail(frame, descriptor, error)));
            }
        };
        match post_shared_frame(app, &plan, &frame.rgba) {
            Ok(receipt) => Ok(PreviewSinkOutcome::SharedBuffer(receipt)),
            Err(error) => Err(Box::new(FailedPresentation::fail(frame, descriptor, error))),
        }
    }
}

/// Dispatch one shared-buffer post to the WebView2 UI thread and wait for it.
#[cfg(windows)]
fn post_shared_frame(
    app: &AppHandle,
    plan: &SharedFramePlan,
    pixels: &[u8],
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
            let outcome = post_shared_frame_on_ui_thread(&platform, &plan, &pixels, deadline);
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
#[cfg(windows)]
fn post_shared_frame_on_ui_thread(
    platform: &tauri::webview::PlatformWebview,
    plan: &SharedFramePlan,
    pixels: &[u8],
    deadline: Instant,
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

/// Select the live sink first and the compatibility fallback second.
pub enum PreviewSinkSelector {
    Png(PngPreviewSink),
    #[cfg(windows)]
    Shared {
        shared: WebView2PreviewSink,
        fallback: PngPreviewSink,
    },
}

impl Default for PreviewSinkSelector {
    fn default() -> Self {
        #[cfg(windows)]
        return Self::Shared {
            shared: WebView2PreviewSink::new(),
            fallback: PngPreviewSink::new(),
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
            Self::Shared { .. } => "webview2-shared-buffer",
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
        if let Self::Shared { shared, fallback } = self {
            match shared.present(app, state, frame, descriptor) {
                Ok(outcome) => return Ok(outcome),
                Err(failed) => {
                    let (frame, descriptor, error) = (*failed).into_parts();
                    if !error.should_fallback() {
                        return Err(Box::new(FailedPresentation::fail(frame, descriptor, error)));
                    }
                    return fallback.present(app, state, frame, descriptor);
                }
            }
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
            PreviewSinkError::BridgeTimeout,
            PreviewSinkError::BridgePostFailed {
                reason: "post".to_string(),
            },
        ] {
            assert!(error.should_fallback(), "bridge failures must fall back");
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

    #[test]
    fn selector_names_the_live_path_first() {
        let selector = PreviewSinkSelector::default();
        #[cfg(windows)]
        assert_eq!("webview2-shared-buffer", selector.name());
        #[cfg(not(windows))]
        assert_eq!("png-fallback", selector.name());
    }
}
