//! GStreamer-backed preview video provider.
//!
//! Ports the Playback_EXP preview mechanism behind Octavius's existing
//! `FrameProvider` seam. GStreamer owns demux, decode, RGBA conversion and
//! scaling; Octavius's AudioSession remains the only playback clock.
//!
//! Design points that differ from the reference experiment, because Octavius
//! has two independent preview consumers and a WebView canvas:
//! - one pipeline per consumer window (max 2), never one shared seek position;
//! - `appsink` is bounded and non-dropping, with a dedicated reader that parks
//!   on backpressure so pause/resume still finds its frame;
//! - real `gst_segment_to_stream_time` is normalised into Octavius's source-ms
//!   domain (no separate origin subtraction, no constant-FPS quantisation);
//! - generation/revision identity stays at the shell's PreviewRing boundary;
//!   the internal envelope carries only consumer and epoch identity.

use anyhow::{anyhow, Result};
use gstreamer::prelude::*;
use gstreamer::{
    ClockTime, Element, ElementFactory, MessageType, Pipeline, SeekFlags, State,
};
use gstreamer_app::AppSink;
use gstreamer_video::VideoInfo;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::{
    preview_stream_dimensions_with, DecodeStallSummary, FrameProvider, PreviewDecodeConfig,
    StreamDiagnostics, VideoFrame,
};
use ner_protocol::resource_pressure::{
    request_memory_admission, AdmissionOutcome, AdmissionPriority,
};

const APPSINK_MAX_BUFFERS: u32 = 2;
const QUEUE_CAPACITY: usize = 8;
const PULL_TIMEOUT: Duration = Duration::from_millis(100);
const MAX_WINDOWS: usize = 2;
const STREAM_READ_TIMEOUT: Duration = Duration::from_secs(5);
const WINDOW_ADVANCE_MAX_FRAMES: f64 = 480.0;
const MEMO_BYTE_BUDGET: usize = 64 * 1024 * 1024;

static GST_INIT: OnceLock<Result<(), String>> = OnceLock::new();
/// Last stream snapshot, published by the provider itself so the shell can
/// report WHY a live preview is holding its last frame without downcasting the
/// `FrameProvider` trait object.
static LAST_DIAG: Mutex<Option<StreamDiagnostics>> = Mutex::new(None);

/// Read the last GStreamer stream snapshot, if a provider has run.
pub fn gstreamer_last_diagnostics() -> Option<StreamDiagnostics> {
    LAST_DIAG.lock().unwrap().clone()
}

impl GStreamerVideoProvider {
    fn publish_diagnostics(&self) {
        if let Some(diagnostics) = self.stream_diagnostics() {
            *LAST_DIAG.lock().unwrap() = Some(diagnostics);
        }
    }
}

/// Initialise GStreamer exactly once for the process. Called from the Tauri
/// shell before any provider can be opened.
pub fn gstreamer_init() -> Result<()> {
    let result = GST_INIT.get_or_init(|| gstreamer::init().map(|_| ()).map_err(|e| e.to_string()));
    result
        .as_ref()
        .map_err(|e| anyhow!("GStreamer init failed: {e}"))
        .copied()
}

/// Fail-closed plugin discovery check for the exclusive preview decoder.
///
/// `gstreamer::init()` succeeds even when the decode chain is missing, so the
/// editor must verify the elements its pipeline actually uses before serving
/// any frame. A missing element is a typed startup error, never a reason to
/// select FFmpeg.
pub fn gstreamer_plugins_ready() -> Result<()> {
    gstreamer_init()?;
    for element in [
        "filesrc",
        "decodebin",
        "queue",
        "videoconvert",
        "videoscale",
        "capsfilter",
        "appsink",
    ] {
        if gstreamer::ElementFactory::find(element).is_none() {
            return Err(anyhow!(
                "required GStreamer element '{element}' is not registered; \
                 check GST_PLUGIN_PATH and the staged plugin directory"
            ));
        }
    }
    Ok(())
}

/// One decoded frame plus the identity needed *inside* this provider.
///
/// `VideoFrame` deliberately has no generation field — the shell attaches
/// generation/revision when it publishes to `PreviewRing`. This envelope is
/// never exposed downstream.
#[derive(Clone)]
struct GstFrameEnvelope {
    frame: VideoFrame,
    consumer: String,
    window_epoch: u64,
    segment_epoch: u64,
    source_ms: f64,
}

/// D1: the observed gap between two decoded frames, in **milliseconds**.
///
/// Both inputs are already milliseconds. A non-positive delta (seek backwards)
/// or a pathologically large one (seek discontinuity) is ignored rather than
/// widening the selection tolerance. This is deliberately a free function so
/// the unit bug (`(delta) * 1000` microseconds in a `_ms` field) is pinned by
/// a test without a live pipeline.
fn observed_interval_ms(previous_ms: f64, current_ms: f64) -> Option<u64> {
    let delta = current_ms - previous_ms;
    (delta > 0.0 && delta <= 1000.0).then(|| delta.round() as u64)
}

/// Is `time_ms` inside the armed loop's SOURCE range `[start, end)`?
///
/// Half-open on purpose: the out-point is the first instant of the NEXT pass,
/// so retaining the frame at exactly `end` would spend budget on a frame the
/// loop never replays. An unarmed loop, an empty span, or an inverted range
/// retains nothing. Free function so the policy is pinned without a live
/// pipeline.
fn in_loop_range(range: Option<(f64, f64)>, time_ms: f64) -> bool {
    match range {
        Some((start, end)) => time_ms >= start && time_ms < end,
        None => false,
    }
}

struct WindowQueue {
    buf: Mutex<VecDeque<GstFrameEnvelope>>,
    free: Mutex<Vec<Vec<u8>>>,
    /// D6: the most recently served frame. A requester whose target is still
    /// inside this frame's display interval gets it again ("show the current
    /// frame again") instead of a false underrun.
    held: Mutex<Option<GstFrameEnvelope>>,
    cvar: Condvar,
    shutdown: AtomicBool,
    frame_bytes: usize,
    last_served_ms: Mutex<f64>,
    /// When the last frame was served (consumed). Produced PTS age already had
    /// a stamp; this is the consumer-side twin the supply record reports.
    last_served_at: Mutex<Option<Instant>>,
    next_synthetic_ms: Mutex<f64>,
    served_count: AtomicU64,
    dropped_stale: AtomicU64,
    high_watermark: AtomicUsize,
    produced: AtomicU64,
    observed_interval_ms: Arc<AtomicU64>,
    segment_epoch: Arc<AtomicU64>,
    last_produced_ms: Mutex<Option<i64>>,
    last_produced_at: Mutex<Option<Instant>>,
    /// Exact reason the most recent `take_for` could not serve a frame.
    last_miss_detail: Mutex<String>,
}

impl WindowQueue {
    fn new(frame_bytes: usize, first_ms: f64, epoch: u64) -> Self {
        Self {
            buf: Mutex::new(VecDeque::new()),
            free: Mutex::new(Vec::new()),
            held: Mutex::new(None),
            cvar: Condvar::new(),
            shutdown: AtomicBool::new(false),
            frame_bytes,
            last_served_ms: Mutex::new(first_ms),
            last_served_at: Mutex::new(None),
            next_synthetic_ms: Mutex::new(first_ms),
            served_count: AtomicU64::new(0),
            dropped_stale: AtomicU64::new(0),
            high_watermark: AtomicUsize::new(0),
            produced: AtomicU64::new(0),
            observed_interval_ms: Arc::new(AtomicU64::new(0)),
            segment_epoch: Arc::new(AtomicU64::new(epoch)),
            last_produced_ms: Mutex::new(None),
            last_produced_at: Mutex::new(None),
            last_miss_detail: Mutex::new(String::new()),
        }
    }

    /// Bounded, non-dropping backpressure: park until the reader has room or
    /// this window is shut down. The appsink fills its own two slots while we
    /// park, then blocks the streaming thread — no unbounded internal queue.
    fn push(&self, envelope: GstFrameEnvelope) -> bool {
        let mut buf = self.buf.lock().unwrap();
        while buf.len() >= QUEUE_CAPACITY && !self.shutdown.load(Ordering::Acquire) {
            let (next, _) = self
                .cvar
                .wait_timeout(buf, PULL_TIMEOUT)
                .expect("queue mutex poisoned");
            buf = next;
        }
        if self.shutdown.load(Ordering::Acquire) {
            return false;
        }
        self.high_watermark.fetch_max(buf.len() + 1, Ordering::Relaxed);
        self.produced.fetch_add(1, Ordering::Relaxed);
        *self.last_produced_ms.lock().unwrap() = Some((envelope.source_ms) as i64);
        *self.last_produced_at.lock().unwrap() = Some(Instant::now());
        buf.push_back(envelope);
        drop(buf);
        self.cvar.notify_one();
        true
    }

    fn take_buffer(&self) -> Vec<u8> {
        let mut pool = self.free.lock().unwrap();
        match pool.pop() {
            Some(buf) if buf.len() == self.frame_bytes => buf,
            _ => {
                let mut v = Vec::new();
                if v.try_reserve_exact(self.frame_bytes).is_err() {
                    // Fallible allocation: never abort the process under memory
                    // pressure. A zero-length buffer fails the payload contract
                    // downstream and the decoder is marked dead by the caller.
                    return Vec::new();
                }
                v.resize(self.frame_bytes, 0);
                v
            }
        }
    }

    #[allow(dead_code)]
    fn recycle(&self, data: Vec<u8>) {
        if data.len() != self.frame_bytes {
            return;
        }
        let mut pool = self.free.lock().unwrap();
        if pool.len() < QUEUE_CAPACITY {
            pool.push(data);
        }
    }

    /// How old (in ms) a queued frame may be before it is discarded as stale.
    ///
    /// This must be a FULL frame interval (nominal or the largest observed VFR
    /// gap): the frame that covers the requested time starts at most one
    /// interval before it. Using a half-interval bound here dropped the very
    /// frame the selection below would serve, so a target that fell between
    /// `target - half_frame` and the next frame boundary starved — the D1
    /// regression this bound exists to prevent.
    fn stale_age_bound(&self, frame_duration_ms: f64) -> f64 {
        let observed = self.observed_interval_ms.load(Ordering::Relaxed) as f64;
        frame_duration_ms.max(observed).max(0.0)
    }

    /// Consumer-scoped take. Stale epochs and frames older than one frame
    /// interval are discarded and their byte buffers recycled to this window's
    /// pool.
    fn take_for(
        &self,
        consumer: &str,
        window_epoch: u64,
        target_ms: f64,
        frame_duration_ms: f64,
        // Only non-blocking peeks may repeat the held frame; exact callers
        // (blocking still/decode) must wait for the frame that is due.
        allow_reuse: bool,
    ) -> Option<VideoFrame> {
        // Playback_EXP selection rule: present the NEWEST frame whose source
        // timestamp is at or before the requested time; if the newest buffered
        // frame is still in the future, hold (return None) and let the next tick
        // pick it up. Requiring an exact +/-half-frame match made real PTS land
        // outside the window and permanently hold the last picture (stutter).
        let age_bound = self.stale_age_bound(frame_duration_ms);
        let current_segment = self.segment_epoch.load(Ordering::Acquire);
        let mut buf = self.buf.lock().unwrap();

        // Drop frames that belong to another consumer or a superseded seek,
        // plus frames already older than the currently-due frame could be.
        //
        // The newest owned frame must survive that age cut for a non-blocking
        // peek. A window-based decoder normally starts a little behind the
        // playhead and decodes at realtime, so it may never close the gap; a
        // transient dip (measured 280 ms behind on a 4K source) then makes
        // EVERY queued frame older than `target - age_bound`. Dropping all of
        // them empties the window and the picture holds until a seek/restart
        // re-primes it — a small lag becomes a self-sustaining freeze. Keeping
        // the newest frame turns that case into a slightly late picture, while
        // the timing rule is untouched whenever a due frame exists. Future
        // frames are still never served (the selection below requires
        // `source_ms <= target`).
        let newest_owned_ms = buf
            .iter()
            .filter(|envelope| {
                envelope.consumer == consumer
                    && envelope.window_epoch == window_epoch
                    && envelope.segment_epoch == current_segment
            })
            .map(|envelope| envelope.frame.pts_ms)
            .fold(f64::NEG_INFINITY, f64::max);
        buf.retain(|envelope| {
            let owned = envelope.consumer == consumer
                && envelope.window_epoch == window_epoch
                && envelope.segment_epoch == current_segment;
            // Only non-blocking peeks tolerate a late frame. A blocking exact
            // request (still decode) must keep waiting for the frame that is
            // due rather than silently return an earlier picture.
            let late_fallback = allow_reuse && envelope.frame.pts_ms >= newest_owned_ms - 0.5;
            let keep =
                owned && (envelope.frame.pts_ms >= target_ms - age_bound || late_fallback);
            if !keep {
                self.dropped_stale.fetch_add(1, Ordering::Relaxed);
            }
            keep
        });
        // retain() cannot hand back removed buffers; the bounded queue keeps
        // this path from growing without limit.

        // Newest frame at or before target, with only a rounding margin. A
        // half-frame positive window would serve frames that are not due yet.
        let chosen = buf
            .iter()
            .rposition(|f| f.source_ms <= target_ms + 0.5)
            .map(|idx| (idx, buf[idx].source_ms));
        let Some((index, served_ms)) = chosen else {
            // D6: no newly-due frame. If the last frame we served still covers
            // this target (one display interval, including the 23.976-in-30
            // cadence case), repeating it is correct — not an underrun.
            if let Some(held) = self.held.lock().unwrap().clone() {
                let still_covers = allow_reuse
                    && held.consumer == consumer
                    && held.window_epoch == window_epoch
                    && held.segment_epoch == current_segment
                    && held.source_ms <= target_ms + 0.5
                    && target_ms - held.source_ms <= frame_duration_ms * 1.5;
                if still_covers {
                    *self.last_served_at.lock().unwrap() = Some(Instant::now());
                    return Some(held.frame);
                }
            }
            let newest = buf.back().map(|frame| frame.source_ms);
            let newest_epoch = buf.back().map(|frame| frame.window_epoch);
            *self.last_miss_detail.lock().unwrap() = format!(
                "no-frame target={target_ms:.1} newest={newest:?} epoch={newest_epoch:?} accepted_epoch={window_epoch} segment={current_segment}"
            );
            return None;
        };
        let mut envelope: Option<GstFrameEnvelope> = None;
        // Drain everything up to and including the chosen frame.
        for _ in 0..=index {
            envelope = Some(buf.pop_front().expect("front checked"));
        }
        if let Some(frame) = envelope.as_ref() {
            *self.held.lock().unwrap() = Some(frame.clone());
        }
        *self.last_served_ms.lock().unwrap() = served_ms;
        *self.last_served_at.lock().unwrap() = Some(Instant::now());
        self.served_count.fetch_add(1, Ordering::Relaxed);
        drop(buf);
        self.cvar.notify_all();
        envelope.map(|e| e.frame)
    }

    fn covers(&self, target_ms: f64, frame_duration_ms: f64, first_ms: f64) -> bool {
        let served = *self.last_served_ms.lock().unwrap();
        let diff = target_ms - served;
        if diff < -frame_duration_ms * 1.5
            || diff > frame_duration_ms * WINDOW_ADVANCE_MAX_FRAMES
        {
            return false;
        }
        target_ms >= first_ms - frame_duration_ms * 0.5
    }

    fn shutdown(&self) {
        self.shutdown.store(true, Ordering::Release);
        self.cvar.notify_all();
    }

    /// Drop frames and re-anchor the source-time window after an in-place seek.
    fn reset_for_seek(&self, target_ms: f64, epoch: u64) {
        let drained: Vec<Vec<u8>> = self
            .buf
            .lock()
            .unwrap()
            .drain(..)
            .map(|envelope| envelope.frame.data)
            .collect();
        for data in drained {
            self.recycle(data);
        }
        *self.last_served_ms.lock().unwrap() = target_ms;
        *self.next_synthetic_ms.lock().unwrap() = target_ms;
        // A held frame belongs to the pre-seek position; it must never be
        // repeated across a seek.
        *self.held.lock().unwrap() = None;
        self.segment_epoch.store(epoch, Ordering::Release);
        self.cvar.notify_all();
    }
}

/// True when a pipeline negotiated at `have` is at most half of `want`.
///
/// Split out from [`GstWindow`] so the threshold is a pure, testable function:
/// building a window needs a real pipeline, and the decision is the part that
/// has to be provable without one.
fn geometry_is_stale_at(have_w: u32, have_h: u32, want_w: u32, want_h: u32) -> bool {
    have_w.max(have_h).saturating_mul(2) <= want_w.max(want_h)
}

struct GstWindow {    consumer: String,
    pipeline: Pipeline,
    decodebin: Element,
    pad_handler: Mutex<Option<gstreamer::glib::SignalHandlerId>>,
    queue: Arc<WindowQueue>,
    reader: Mutex<Option<JoinHandle<()>>>,
    shutdown: Arc<AtomicBool>,
    dead: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
    error: Arc<Mutex<String>>,
    epoch: Arc<AtomicU64>,
    first_ms: Mutex<f64>,
    /// The preview geometry this pipeline was NEGOTIATED at.
    ///
    /// The capsfilter fixes the size at spawn, and `set_decode_config` only
    /// writes a mutex — an open pipeline keeps its caps until the next spawn.
    /// Without this field the window cannot know it has gone stale, and the
    /// preview silently upscales a frame decoded at whatever size the first
    /// `configure` happened to carry. That is exactly how a 1920×1080 monitor
    /// ended up decoding 486×272 for the life of the session.
    width: u32,
    height: u32,
}

impl GstWindow {
    /// True when this pipeline decodes at less than half the requested edge.
    ///
    /// The asymmetry is deliberate. A window LARGER than the request is kept:
    /// decoding above the raster and scaling down costs a little more and
    /// looks better. A window below HALF the request is replaced. That
    /// threshold separates the two situations that used to be indistinguishable
    /// and must not be treated alike:
    ///
    ///   - the first `configure` carries a placeholder geometry (360×640, or a
    ///     486×272 pre-layout box) and the real size lands ~150 ms later — a
    ///     factor of ~4, so the stale pipeline is replaced ONCE;
    ///   - the governor steps the raster down under load — measured factors of
    ///     1.33 to 2.5 — which must never trigger a preroll mid-playback.
    ///
    /// `have * 2 <= want` is exactly "at most half", with no float in the
    /// comparison.
    fn geometry_is_stale(&self, requested: (u32, u32)) -> bool {
        geometry_is_stale_at(self.width, self.height, requested.0, requested.1)
    }

    /// Seek this window's existing pipeline in place instead of destroying and
    /// rebuilding it. This is what Playback_EXP does; recreating on every
    /// reposition caused multi-hundred-millisecond stalls during scrubbing.
    fn seek(&self, target_ms: f64, epoch: u64) -> Result<()> {
        self.pipeline.seek_simple(
            // D7: an accurate seek must not also request KEY_UNIT — the
            // keyframe-then-decode region delivered pre-target frames that the
            // old tolerance then treated as current. Scrubbing keeps one seek
            // in flight and replaces it with the newest, so the extra decode
            // is bounded.
            SeekFlags::FLUSH | SeekFlags::ACCURATE,
            ClockTime::from_mseconds(target_ms.max(0.0) as u64),
        )?;
        self.epoch.store(epoch, Ordering::Release);
        *self.first_ms.lock().unwrap() = target_ms;
        self.queue.reset_for_seek(target_ms, epoch);
        Ok(())
    }

    fn close(&self) {
        self.shutdown.store(true, Ordering::Release);
        self.queue.shutdown();
        // Join the reader BEFORE tearing the pipeline down: it may still be in
        // `try_pull_sample` and holds Appsink/Pad references. The pull is bounded,
        // so this cannot hang. Disconnect the pad-added handler before Null as
        // well, so it cannot fire while elements are being finalised.
        if let Some(handle) = self.reader.lock().unwrap().take() {
            let _ = handle.join();
        }
        if let Some(handler) = self.pad_handler.lock().unwrap().take() {
            self.decodebin.disconnect(handler);
        }
        let _ = self.pipeline.set_state(State::Null);
    }
}

struct ReaderCounters {
    observed_interval_ms: Arc<AtomicU64>,
}

/// Wait, with a bounded deadline, for an asynchronous state change to settle.
/// `seek_simple` fails on a pipeline that has not prerolled yet.
fn wait_for_state(pipeline: &Pipeline, target: State, timeout: Duration) -> Result<()> {
    let deadline = Instant::now() + timeout;
    while pipeline.current_state() != target {
        if Instant::now() >= deadline {
            return Err(anyhow!("timeout waiting for GStreamer {target:?} state"));
        }
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

/// Build a video-only pipeline for one consumer window, seeked to `start_ms`.
///
/// Prefers the Direct3D11 convert path. If that pipeline cannot be built (no
/// plugin, or a format the D3D11 uploader cannot take), the portable software
/// path is used instead, so a source that needs it is never left without a
/// preview.
///
/// `OCTAVIUS_PREVIEW_CONVERT=software` forces the portable path. That lever
/// exists so the fallback can be measured under the real application pipeline
/// rather than only in an isolated gst-launch; unset or any other value keeps
/// the default GPU-first selection, so normal behaviour is unchanged.
fn build_window(
    path: &Path,
    width: u32,
    height: u32,
    start_ms: f64,
    consumer: &str,
    epoch: u64,
) -> Result<GstWindow> {
    let forced_software = std::env::var("OCTAVIUS_PREVIEW_CONVERT")
        .map(|value| value.eq_ignore_ascii_case("software"))
        .unwrap_or(false);
    let gpu_available = !forced_software
        && ElementFactory::find("d3d11upload").is_some()
        && ElementFactory::find("d3d11convert").is_some()
        && ElementFactory::find("d3d11download").is_some();
    if gpu_available {
        match build_window_path(path, width, height, start_ms, consumer, epoch, true) {
            Ok(window) => return Ok(window),
            Err(error) => {
                tracing::warn!(
                    target: "ner_decoder",
                    consumer,
                    error = %error,
                    "GPU preview conversion failed to build; falling back to software"
                );
            }
        }
    }
    build_window_path(path, width, height, start_ms, consumer, epoch, false)
}

#[allow(clippy::too_many_arguments)]
fn build_window_path(
    path: &Path,
    width: u32,
    height: u32,
    start_ms: f64,
    consumer: &str,
    epoch: u64,
    use_gpu: bool,
) -> Result<GstWindow> {
    let caps = gstreamer::Caps::builder("video/x-raw")
        .field("format", "RGBA")
        .field("width", width as i32)
        .field("height", height as i32)
        .build();

    // Octavius's AudioSession is the master A/V clock. GStreamer only supplies
    // decoded frames; appsink must NOT gate them on GStreamer's own clock or
    // the first frame after a seek is held for seconds. Bounded appsink
    // backpressure plus the newest-at-or-before selection rule preserve pacing.
    let appsink: AppSink = AppSink::builder()
        .caps(&caps)
        .sync(false)
        .async_(false)
        .max_buffers(APPSINK_MAX_BUFFERS)
        .build();

    let pipeline = Pipeline::new();
    let source = ElementFactory::make("filesrc")
        .property("location", path.to_string_lossy().as_ref())
        .build()?;
    let decodebin = ElementFactory::make("decodebin").build()?;
    let video_queue = ElementFactory::make("queue").build()?;
    // Final caps are system-memory RGBA at the preview size: that is the buffer
    // the reader copies into the window queue, whichever path produced it.
    let capsfilter = ElementFactory::make("capsfilter")
        .property("caps", &caps)
        .build()?;

    // ── Conversion path ─────────────────────────────────────────────────
    // A 4K source has to reach RGBA at the preview size faster than the
    // timeline advances, or the producer falls behind the playhead and every
    // frame is rejected as stale. Converting at the SOURCE resolution and
    // scaling afterwards measured 11.5 fps at 1920 on a 4-core laptop (the
    // timeline needs 25), so the element order matters. Direct3D11 scales and
    // colour-converts together on the GPU and downloads only the final frame:
    // measured 35 fps at 1920. The software path keeps the cheaper order,
    // scale first and convert after, for formats the uploader cannot take.
    let mut tail: Vec<Element> = Vec::new();
    if use_gpu {
        let gpu_caps: gstreamer::Caps = format!(
            "video/x-raw(memory:D3D11Memory),format=RGBA,width={width},height={height}"
        )
        .parse()?;
        let gpu_filter = ElementFactory::make("capsfilter")
            .property("caps", &gpu_caps)
            .build()?;
        tail.push(ElementFactory::make("d3d11upload").build()?);
        tail.push(ElementFactory::make("d3d11convert").build()?);
        tail.push(gpu_filter);
        tail.push(ElementFactory::make("d3d11download").build()?);
    } else {
        // Constrain the size between scale and convert, or negotiation may
        // leave the convert at the source resolution.
        let scaled_caps: gstreamer::Caps =
            format!("video/x-raw,width={width},height={height}").parse()?;
        let scaled_filter = ElementFactory::make("capsfilter")
            .property("caps", &scaled_caps)
            .build()?;
        tail.push(ElementFactory::make("videoscale").build()?);
        tail.push(scaled_filter);
        tail.push(ElementFactory::make("videoconvert").build()?);
    }
    tail.push(capsfilter);

    // Audio is deliberately routed to a silent sink: Octavius's AudioSession
    // owns sound and the clock. This also avoids an unlinked-pad error.
    let fakesink = ElementFactory::make("fakesink")
        .property("sync", false)
        .property("async", false)
        .build()?;

    pipeline.add_many(&[&source, &decodebin, &video_queue, appsink.upcast_ref(), &fakesink])?;
    for element in &tail {
        pipeline.add(element)?;
    }

    Element::link_many(&[&source, &decodebin])?;
    let mut chain: Vec<&Element> = vec![&video_queue];
    chain.extend(tail.iter());
    chain.push(appsink.upcast_ref());
    Element::link_many(chain)?;

    let video_sink_pad = video_queue
        .static_pad("sink")
        .ok_or_else(|| anyhow!("video queue has no sink pad"))?;
    let audio_sink_pad = fakesink
        .static_pad("sink")
        .ok_or_else(|| anyhow!("fakesink has no sink pad"))?;

    let pad_handler = decodebin.connect_pad_added(move |_, pad| {
        let caps_text = pad.query_caps(None).to_string().to_ascii_lowercase();
        if caps_text.contains("video/") {
            let _ = pad.link(&video_sink_pad);
        } else if caps_text.contains("audio/") {
            let _ = pad.link(&audio_sink_pad);
        }
    });

    let frame_bytes = (width as usize)
        .checked_mul(height as usize)
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| anyhow!("preview frame size overflow"))?;
    let queue = Arc::new(WindowQueue::new(frame_bytes, start_ms, epoch));
    let shutdown = Arc::new(AtomicBool::new(false));
    let dead = Arc::new(AtomicBool::new(false));
    let ended = Arc::new(AtomicBool::new(false));
    let error = Arc::new(Mutex::new(String::new()));

    pipeline.set_state(State::Paused)?;
    wait_for_state(&pipeline, State::Paused, Duration::from_secs(3))?;

    // Record which decoder decodebin actually selected. Hardware decode is
    // never assumed: `d3d11*` means hardware, `avdec_*` means software.
    let mut selected = Vec::new();
    for item in pipeline.iterate_recurse() {
        match item {
            Ok(element) => {
                if let Some(factory) = element.factory() {
                    let name = factory.name().to_string();
                    if name.contains("dec") {
                        selected.push(name);
                    }
                }
            }
            Err(_) => break,
        }
    }
    tracing::info!(
        target: "ner_decoder",
        consumer,
        "GStreamer decoder elements: {:?} (d3d11*=hardware, avdec_*=software)",
        selected
    );
    tracing::info!(
        target: "ner_decoder",
        consumer,
        path = if use_gpu { "d3d11" } else { "software" },
        width,
        height,
        "GStreamer preview convert path"
    );

    if start_ms > 0.0 {
        pipeline.seek_simple(
            SeekFlags::FLUSH | SeekFlags::KEY_UNIT | SeekFlags::ACCURATE,
            ClockTime::from_mseconds(start_ms.max(0.0) as u64),
        )?;
        wait_for_state(&pipeline, State::Paused, Duration::from_secs(3))?;
    }
    pipeline.set_state(State::Playing)?;

    let reader_queue = Arc::clone(&queue);
    let reader_shutdown = Arc::clone(&shutdown);
    let reader_dead = Arc::clone(&dead);
    let reader_ended = Arc::clone(&ended);
    let reader_error = Arc::clone(&error);
    let reader_pipeline = pipeline.clone();
    let reader_sink = appsink.clone();
    let epoch_shared = Arc::new(AtomicU64::new(epoch));
    let reader_epoch = Arc::clone(&epoch_shared);
    let reader_consumer = consumer.to_string();
    let reader_counters = ReaderCounters {
        observed_interval_ms: Arc::clone(&queue.observed_interval_ms),
    };

    let reader = thread::Builder::new()
        .name(format!("gst-reader-{consumer}"))
        .spawn(move || {
            preview_reader_loop(
                reader_pipeline,
                reader_sink,
                reader_queue,
                reader_shutdown,
                reader_dead,
                reader_ended,
                reader_error,
                reader_epoch,
                reader_consumer,
                reader_counters,
                (width, height),
            );
        })?;

    Ok(GstWindow {
        consumer: consumer.to_string(),
        pipeline,
        decodebin,
        pad_handler: Mutex::new(Some(pad_handler)),
        queue,
        reader: Mutex::new(Some(reader)),
        shutdown,
        dead,
        ended,
        error,
        epoch: epoch_shared,
        first_ms: Mutex::new(start_ms),
        width,
        height,
    })
}

#[allow(clippy::too_many_arguments)]
fn preview_reader_loop(
    pipeline: Pipeline,
    sink: AppSink,
    queue: Arc<WindowQueue>,
    shutdown: Arc<AtomicBool>,
    dead: Arc<AtomicBool>,
    ended: Arc<AtomicBool>,
    error: Arc<Mutex<String>>,
    window_epoch: Arc<AtomicU64>,
    consumer: String,
    counters: ReaderCounters,
    requested: (u32, u32),
) {
    let bus = pipeline.bus();
    let mut previous_source_ms: Option<f64> = None;
    // Negotiation is reported ONCE per window, not per frame. The capsfilter
    // asks for `requested`; this line states what GStreamer actually delivered,
    // which is the only number that can settle a size dispute. A per-frame log
    // here would cost more than the copy it describes.
    let mut reported_negotiation = false;

    loop {
        if shutdown.load(Ordering::Acquire) {
            break;
        }
        if let Some(bus) = &bus {
            while let Some(message) = bus.timed_pop(ClockTime::from_mseconds(0)) {
                match message.type_() {
                    MessageType::Error => {
                        *error.lock().unwrap() = format!("GStreamer bus error: {message:?}");
                        dead.store(true, Ordering::Release);
                        queue.shutdown();
                        return;
                    }
                    MessageType::Eos => {
                        ended.store(true, Ordering::Release);
                    }
                    _ => {}
                }
            }
        }

        // Bounded pull: no reader can block indefinitely. EOS and shutdown
        // are observed on every empty timeout.
        let epoch_before_pull = queue.segment_epoch.load(Ordering::Acquire);
        let sample = sink.try_pull_sample(Some(ClockTime::from_mseconds(
            PULL_TIMEOUT.as_millis() as u64,
        )));
        let Some(sample) = sample else {
            if shutdown.load(Ordering::Acquire) || dead.load(Ordering::Acquire) {
                break;
            }
            if sink.is_eos() {
                ended.store(true, Ordering::Release);
                break;
            }
            continue;
        };
        // A seek landed while this sample was in flight: it belongs to the
        // superseded position, so dropping it is correct. Without this the
        // frame would be stamped with the NEW epoch and accepted as current
        // despite showing pre-seek pixels.
        if queue.segment_epoch.load(Ordering::Acquire) != epoch_before_pull {
            continue;
        }
        {
                let buffer = match sample.buffer() {
                    Some(buffer) => buffer,
                    None => continue,
                };
                let caps = match sample.caps() {
                    Some(caps) => caps,
                    None => continue,
                };
                let info = match VideoInfo::from_caps(caps) {
                    Ok(info) => info,
                    Err(_) => continue,
                };
                if info.format() != gstreamer_video::VideoFormat::Rgba {
                    // The capsfilter requests RGBA; anything else is a
                    // negotiation failure, reported rather than mis-copied.
                    *error.lock().unwrap() = format!("unexpected format: {:?}", info.format());
                    dead.store(true, Ordering::Release);
                    queue.shutdown();
                    return;
                }

                // D2: stamp each frame with the window's current seek epoch.
                // `reset_for_seek` advances that counter and drains the queue,
                // so a seek to the SAME position still invalidates pre-seek
                // frames. Inferring the epoch from a changed `segment.start`
                // failed exactly there (the segment does not change), and the
                // reader kept tagging new frames with the stale epoch, so
                // `take_for` rejected all of them.
                let frame_segment_epoch = queue.segment_epoch.load(Ordering::Acquire);

                let source_ms = match (sample.segment(), buffer.pts()) {
                    (Some(segment), Some(pts))
                        if segment.format() == gstreamer::Format::Time =>
                    {
                        // Real gst_segment_to_stream_time: this handles segment
                        // start/time after a seek and the playback rate; no
                        // separate origin is subtracted (STREAM_START is only
                        // a stream id, not a timestamp).
                        let stream_time = segment.to_stream_time(pts);
                        (stream_time.value() as f64) / 1_000_000.0
                    }
                    _ => {
                        let mut next = queue.next_synthetic_ms.lock().unwrap();
                        let value = *next;
                        *next += 1000.0 / 30.0;
                        value
                    }
                };

                if let Some(previous) = previous_source_ms {
                    // D1: both sides are milliseconds, so the interval is
                    // milliseconds. The old `* 1000` stored microseconds in a
                    // field named `_ms`, which drove the selection tolerance
                    // straight to its two-frame cap and let a not-yet-due
                    // future frame be served as "current".
                    if let Some(interval) = observed_interval_ms(previous, source_ms) {
                        counters
                            .observed_interval_ms
                            .fetch_max(interval, Ordering::Relaxed);
                    }
                }
                previous_source_ms = Some(source_ms);

                let w = info.width() as usize;
                let h = info.height() as usize;
                let row_bytes = w * 4;
                let stride = info
                    .stride()
                    .first()
                    .copied()
                    .unwrap_or(row_bytes as i32)
                    .max(0) as usize;
                if !reported_negotiation {
                    reported_negotiation = true;
                    tracing::info!(
                        target: "ner_decoder",
                        consumer = consumer.as_str(),
                        requested_w = requested.0,
                        requested_h = requested.1,
                        negotiated_w = w,
                        negotiated_h = h,
                        stride,
                        format = ?info.format(),
                        "GStreamer preview output caps (negotiated)"
                    );
                }
                let expected = row_bytes
                    .checked_mul(h)
                    .unwrap_or(0);
                let map = match buffer.map_readable() {
                    Ok(map) => map,
                    Err(_) => continue,
                };
                let mut data = queue.take_buffer();
                if data.len() != expected {
                    // Allocation failure or a malformed buffer: mark the
                    // window dead instead of aborting the process.
                    dead.store(true, Ordering::Release);
                    queue.shutdown();
                    return;
                }
                let bytes = map.as_slice();
                for row in 0..h {
                    let src = row * stride;
                    let dst = row * row_bytes;
                    if src + row_bytes <= bytes.len() {
                        data[dst..dst + row_bytes]
                            .copy_from_slice(&bytes[src..src + row_bytes]);
                    } else {
                        data[dst..dst + row_bytes].fill(0);
                    }
                }
                drop(map);

                let frame = VideoFrame {
                    width: w as u32,
                    height: h as u32,
                    data,
                    pts_ms: source_ms,
                    synthetic: false,
                };
                let envelope = GstFrameEnvelope {
                    frame,
                    consumer: consumer.clone(),
                    window_epoch: window_epoch.load(Ordering::Acquire),
                    segment_epoch: frame_segment_epoch,
                    source_ms,
                };
            if !queue.push(envelope) {
                break;
            }
            // MEASUREMENT ONLY. This stamp marks the frame crossing the
            // decode → bounded-window-queue boundary after the stride-aware
            // RGBA copy. It is NOT a hardware decode-completion timestamp:
            // no appsink callback establishes that stronger guarantee.
            ner_protocol::perf::note_decode_complete();
        }
    }
}

/// GStreamer implementation of `FrameProvider`.
pub struct GStreamerVideoProvider {
    path: PathBuf,
    width: u32,
    height: u32,
    duration_ms: f64,
    fps: f64,
    last_pts_ms: f64,
    decode_config: Mutex<PreviewDecodeConfig>,
    /// Source-time loop range revealed by the shell. Frames inside it may be
    /// retained from the peek path so a wrap is served from memory instead of
    /// a backward seek. `None` = no loop armed.
    loop_range_ms: Mutex<Option<(f64, f64)>>,
    windows: Mutex<Vec<Arc<GstWindow>>>,
    pending_seek: Mutex<HashMap<String, f64>>,
    cancel_flag: Mutex<Option<Weak<AtomicBool>>>,
    memo: Mutex<HashMap<i64, VideoFrame>>,
    memo_bytes: AtomicUsize,
    memo_accounting: ner_protocol::resource_pressure::SubsystemAccounting,
    next_epoch: AtomicU64,
    capacity_deferrals: AtomicU64,
    recycled_windows: AtomicU64,
    try_hits: AtomicU64,
    try_misses: AtomicU64,
    last_miss_reason: Mutex<String>,
    frame_index: AtomicU64,
    live_tick: AtomicU64,
    restarts: AtomicU64,
}

impl GStreamerVideoProvider {
    pub fn open_blocking_with_timeout(path: &Path, timeout: Duration) -> Result<Self> {
        gstreamer_init()?;
        let info = crate::ffmpeg::probe_video_sync_with_timeout(path, timeout)?;
        Ok(Self {
            path: path.to_path_buf(),
            width: info.width,
            height: info.height,
            duration_ms: info.duration_ms,
            fps: info.fps,
            last_pts_ms: info.last_pts_ms.unwrap_or(0.0),
            decode_config: Mutex::new(crate::preview_decode_config()),
            loop_range_ms: Mutex::new(None),
            windows: Mutex::new(Vec::new()),
            pending_seek: Mutex::new(HashMap::new()),
            cancel_flag: Mutex::new(None),
            memo: Mutex::new(HashMap::new()),
            memo_bytes: AtomicUsize::new(0),
            memo_accounting: ner_protocol::resource_pressure::SubsystemAccounting::new(
                ner_protocol::resource_pressure::SubsystemMemory::DecoderMemo,
            ),
            next_epoch: AtomicU64::new(1),
            capacity_deferrals: AtomicU64::new(0),
            recycled_windows: AtomicU64::new(0),
            try_hits: AtomicU64::new(0),
            try_misses: AtomicU64::new(0),
            last_miss_reason: Mutex::new(String::new()),
            frame_index: AtomicU64::new(0),
            live_tick: AtomicU64::new(0),
            restarts: AtomicU64::new(0),
        })
    }

    fn frame_duration_ms(&self) -> f64 {
        if self.fps > 0.0 {
            1000.0 / self.fps
        } else {
            1000.0 / 30.0
        }
    }

    fn preview_dims(&self) -> (u32, u32) {
        preview_stream_dimensions_with(self.width, self.height, self.decode_config())
    }

    fn frame_index_ms(&self, time_ms: f64) -> i64 {
        if self.fps > 0.0 {
            (time_ms * self.fps / 1000.0).round() as i64
        } else {
            time_ms.round() as i64
        }
    }

    fn memo_get(&self, time_ms: f64) -> Option<VideoFrame> {
        self.memo.lock().unwrap().get(&self.frame_index_ms(time_ms)).cloned()
    }

    /// Drop retained frames. The memo never evicts on its own, so a changed
    /// loop range returns the budget it needs for the new span; a previous
    /// range must not crowd it out permanently.
    fn clear_memo(&self) {
        let mut map = self.memo.lock().unwrap();
        map.clear();
        self.memo_bytes.store(0, Ordering::Relaxed);
        self.memo_accounting.set(0);
    }

    /// True when a peek-served frame at `time_ms` belongs to the armed loop
    /// and is therefore guaranteed to be requested again after the wrap.
    fn peek_should_memoize(&self, time_ms: f64) -> bool {
        in_loop_range(*self.loop_range_ms.lock().unwrap(), time_ms)
    }

    fn memoize(&self, time_ms: f64, frame: VideoFrame) {
        let key = self.frame_index_ms(time_ms);
        let bytes = frame.data.len();
        let mut map = self.memo.lock().unwrap();
        if map.contains_key(&key) {
            return;
        }
        if self.memo_bytes.load(Ordering::Relaxed) + bytes > MEMO_BYTE_BUDGET {
            return;
        }
        if let AdmissionOutcome::RejectedHardCeiling { .. } = request_memory_admission(
            "ner_decoder::gstreamer_memo",
            bytes as u64,
            AdmissionPriority::NonEssential,
        ) {
            return;
        }
        map.insert(key, frame);
        let total = self.memo_bytes.fetch_add(bytes, Ordering::Relaxed) + bytes;
        self.memo_accounting.set(total as u64);
    }

    fn cancel_requested(&self) -> bool {
        self.cancel_flag
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|weak| weak.upgrade())
            .is_some_and(|flag| flag.load(Ordering::Acquire))
    }

    fn window_for(&self, consumer: &str) -> Option<Arc<GstWindow>> {
        let windows = self.windows.lock().unwrap();
        let owned_exists = !consumer.is_empty()
            && windows.iter().any(|window| window.consumer == consumer);
        windows
            .iter()
            .filter(|window| !owned_exists || window.consumer == consumer)
            .find(|window| !window.dead.load(Ordering::Acquire))
            .cloned()
    }

    fn reposition(&self, consumer: &str, target_ms: f64) -> Result<()> {
        let target_ms = target_ms.max(0.0);
        let (width, height) = self.preview_dims();

        let mut windows = self.windows.lock().unwrap();
        let owned = windows
            .iter()
            .position(|window| window.consumer == consumer);
        // Playback_EXP seeks the existing pipeline. Recreating it on every
        // reposition was the source of the multi-hundred-millisecond stalls.
        if let Some(index) = owned {
            let window = Arc::clone(&windows[index]);
            let stale = window.geometry_is_stale((width, height));
            let must_rebuild = window.ended.load(Ordering::Acquire)
                || window.dead.load(Ordering::Acquire)
                || stale;
            if !must_rebuild {
                drop(windows);
                let epoch = self.next_epoch.fetch_add(1, Ordering::Relaxed);
                window.seek(target_ms, epoch)?;
                self.restarts.fetch_add(1, Ordering::Relaxed);
                return Ok(());
            }
            // D5: EOS ends the reader thread, so an in-place seek cannot
            // resume frame delivery. Replace the session instead of seeking a
            // pipeline that will never produce another frame.
            if stale {
                tracing::info!(
                    target: "ner_decoder",
                    consumer = consumer,
                    from_w = window.width,
                    from_h = window.height,
                    to_w = width,
                    to_h = height,
                    "decoder window geometry stale (below half the requested edge); rebuilding"
                );
            }
            windows.remove(index);
            drop(windows);
            window.close();
            self.recycled_windows.fetch_add(1, Ordering::Relaxed);
            windows = self.windows.lock().unwrap();
        }
        let mut victim = None;
        if windows.len() < MAX_WINDOWS {
            // No victim needed; a new window will be appended.
        } else if let Some(index) = windows
            .iter()
            .position(|window| window.queue.served_count.load(Ordering::Relaxed) == 0)
        {
            victim = Some(index);
            self.recycled_windows.fetch_add(1, Ordering::Relaxed);
        } else {
            self.capacity_deferrals.fetch_add(1, Ordering::Relaxed);
            return Err(anyhow!(
                "decoder-cursor-capacity-exhausted: {MAX_WINDOWS} live source windows are open; request for {target_ms:.1} ms was DEFERRED"
            ));
        }
        if let Some(index) = victim {
            let window = windows.remove(index);
            drop(windows);
            window.close();
            windows = self.windows.lock().unwrap();
        }

        let epoch = self.next_epoch.fetch_add(1, Ordering::Relaxed);
        let window = Arc::new(build_window(
            &self.path,
            width,
            height,
            target_ms,
            consumer,
            epoch,
        )?);
        self.restarts.fetch_add(1, Ordering::Relaxed);
        windows.push(window);
        Ok(())
    }

    fn ensure_window(&self, consumer: &str, target_ms: f64) -> Result<()> {
        let fd = self.frame_duration_ms();
        let requested = self.preview_dims();
        if let Some(window) = self.window_for(consumer) {
            if !window.dead.load(Ordering::Acquire)
                // A window that covers the target but decodes far below the
                // requested geometry is NOT good enough: serving it would
                // upscale a stale frame for the rest of the session.
                && !window.geometry_is_stale(requested)
                && window
                    .queue
                    .covers(target_ms, fd, *window.first_ms.lock().unwrap())
            {
                return Ok(());
            }
        }
        // Coalescing: the newest target replaces any older pending seek.
        self.pending_seek
            .lock()
            .unwrap()
            .insert(consumer.to_string(), target_ms);
        let target = self
            .pending_seek
            .lock()
            .unwrap()
            .remove(consumer)
            .unwrap_or(target_ms);
        self.reposition(consumer, target)
    }
}

impl FrameProvider for GStreamerVideoProvider {
    fn dimensions(&self) -> (u32, u32) {
        // Source/display geometry, never preview caps — export validation,
        // mask tracking and transform sampling all depend on this.
        (self.width, self.height)
    }

    fn set_decode_config(&self, config: PreviewDecodeConfig) {
        // Matches the existing FFmpeg contract: a mutex write only. Already
        // open pipelines keep their negotiated caps until the next spawn.
        *self.decode_config.lock().unwrap() = config;
    }

    fn decode_config(&self) -> PreviewDecodeConfig {
        *self.decode_config.lock().unwrap()
    }

    fn set_loop_range(&self, range: Option<(f64, f64)>) {
        let changed = {
            let mut slot = self.loop_range_ms.lock().unwrap();
            if *slot == range {
                false
            } else {
                *slot = range;
                true
            }
        };
        if changed {
            // A different loop (or none) reuses the same budget; drop the old
            // span so the new one can be admitted.
            self.clear_memo();
        }
    }

    fn duration_ms(&self) -> f64 {
        self.duration_ms
    }

    fn fps(&self) -> f64 {
        self.fps
    }

    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
        if self.cancel_requested() {
            return Err(crate::preview_cancel_error());
        }
        if let Some(frame) = self.memo_get(time_ms) {
            return Ok(frame);
        }
        self.ensure_window("", time_ms)?;
        let window = self
            .window_for("")
            .ok_or_else(|| anyhow!("no GStreamer window available"))?;
        let fd = self.frame_duration_ms();
        let deadline = Instant::now() + STREAM_READ_TIMEOUT;
        loop {
            if self.cancel_requested() {
                return Err(crate::preview_cancel_error());
            }
            if window.dead.load(Ordering::Acquire) {
                return Err(anyhow!(window.error.lock().unwrap().clone()));
            }
            if let Some(frame) = window
                .queue
                .take_for("", window.epoch.load(Ordering::Acquire), time_ms, fd, false)
            {
                self.memoize(time_ms, frame.clone());
                return Ok(frame);
            }
            if Instant::now() >= deadline {
                return Err(anyhow!("GStreamer stream read timed out"));
            }
            if window.ended.load(Ordering::Acquire) {
                // EOS: no more frames will arrive; hold-last belongs to the
                // shell, so report honestly instead of fabricating pixels.
                return Err(anyhow!("GStreamer stream ended before target frame"));
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn try_get_frame(&self, time_ms: f64) -> Option<VideoFrame> {
        self.try_get_frame_for("", time_ms)
    }

    fn try_get_frame_for(&self, consumer: &str, time_ms: f64) -> Option<VideoFrame> {
        if let Some(frame) = self.memo_get(time_ms) {
            self.try_hits.fetch_add(1, Ordering::Relaxed);
            return Some(frame);
        }
        let window = match self.window_for(consumer) {
            Some(window) => window,
            None => {
                *self.last_miss_reason.lock().unwrap() = "no-window".to_string();
                self.try_misses.fetch_add(1, Ordering::Relaxed);
                return None;
            }
        };
        let frame = window.queue.take_for(
            consumer,
            window.epoch.load(Ordering::Acquire),
            time_ms,
            self.frame_duration_ms(),
            true,
        );
        let detail = window.queue.last_miss_detail.lock().unwrap().clone();
        if frame.is_none() && !detail.is_empty() {
            *self.last_miss_reason.lock().unwrap() = detail;
        }
        if let Some(frame) = &frame {
            // Retain frames the armed loop will request again after the wrap.
            // `take_for` already chose the newest frame due at `time_ms` and
            // `get_frame` keys its memo the same way, so the post-wrap hit is
            // the same frame this tick shows — not an approximation.
            if self.peek_should_memoize(time_ms) {
                self.memoize(time_ms, frame.clone());
            }
            self.try_hits.fetch_add(1, Ordering::Relaxed);
        } else {
            if self.last_miss_reason.lock().unwrap().is_empty() {
                *self.last_miss_reason.lock().unwrap() = "buffer-empty".to_string();
            }
            self.try_misses.fetch_add(1, Ordering::Relaxed);
        }
        self.publish_diagnostics();
        frame
    }

    fn prime_for(&self, time_ms: f64) {
        let _ = self.ensure_window("", time_ms);
    }

    fn prime_for_consumer(&self, consumer: &str, time_ms: f64) {
        let key = self.frame_index_ms(time_ms);
        if self.memo.lock().unwrap().contains_key(&key) {
            return;
        }
        if time_ms >= (self.duration_ms - self.frame_duration_ms() * 3.0).max(0.0) {
            // Dead tail: the existing still/fallback path owns this region.
            return;
        }
        if let Err(error) = self.ensure_window(consumer, time_ms) {
            eprintln!("GStreamer prime failed for {consumer} @ {time_ms:.1} ms: {error:#}");
        }
    }

    fn frame_context(&self) -> Option<u64> {
        Some(self.frame_index.load(Ordering::Relaxed))
    }

    fn note_frame_index(&self, frame_index: u64) {
        self.frame_index.store(frame_index, Ordering::Relaxed);
    }

    fn note_live_tick(&self, tick: u64) {
        self.live_tick.store(tick, Ordering::Relaxed);
    }

    fn set_cancel_flag(&self, cancel: Option<Arc<AtomicBool>>) {
        *self.cancel_flag.lock().unwrap() = cancel.map(|flag| Arc::downgrade(&flag));
    }

    fn stall_summary(&self) -> Option<DecodeStallSummary> {
        Some(DecodeStallSummary {
            respawns: self.restarts.load(Ordering::Relaxed),
            ..Default::default()
        })
    }

    fn stream_diagnostics(&self) -> Option<StreamDiagnostics> {
        let windows = self.windows.lock().unwrap();
        let mut depth = 0usize;
        let mut capacity = 0usize;
        let mut high = 0usize;
        let mut pushed = 0u64;
        let mut consumed = 0u64;
        let mut last_produced = None;
        let mut last_produced_at = None;
        let mut last_consumed: Option<i64> = None;
        let mut last_consumed_at: Option<Instant> = None;
        for window in windows.iter() {
            depth += window.queue.buf.lock().unwrap().len();
            capacity += QUEUE_CAPACITY;
            high = high.max(window.queue.high_watermark.load(Ordering::Relaxed));
            pushed += window.queue.produced.load(Ordering::Relaxed);
            let served = window.queue.served_count.load(Ordering::Relaxed);
            consumed += served;
            if let Some(value) = *window.queue.last_produced_ms.lock().unwrap() {
                last_produced = Some(value);
            }
            if let Some(value) = *window.queue.last_produced_at.lock().unwrap() {
                last_produced_at = Some(value);
            }
            if served > 0 {
                last_consumed = Some(*window.queue.last_served_ms.lock().unwrap() as i64);
                if let Some(value) = *window.queue.last_served_at.lock().unwrap() {
                    last_consumed_at = Some(value);
                }
            }
        }
        let ms_since_last_produce = last_produced_at.map(|at| at.elapsed().as_millis() as u64);
        let ms_since_last_consume = last_consumed_at.map(|at| at.elapsed().as_millis() as u64);
        let dead_windows = windows.iter().filter(|w| w.dead.load(Ordering::Acquire)).count();
        let window_error = windows
            .iter()
            .find_map(|w| {
                let message = w.error.lock().unwrap().clone();
                (!message.is_empty()).then_some(message)
            })
            .unwrap_or_default();
        let diagnostics = StreamDiagnostics {
            live_windows: windows.len(),
            capacity_deferrals: self.capacity_deferrals.load(Ordering::Relaxed),
            recycled_windows: self.recycled_windows.load(Ordering::Relaxed),
            restarts: self.restarts.load(Ordering::Relaxed),
            try_hits: self.try_hits.load(Ordering::Relaxed),
            try_misses: self.try_misses.load(Ordering::Relaxed),
            last_miss_reason: self.last_miss_reason.lock().unwrap().clone(),
            frames_pushed: pushed,
            frames_consumed: consumed,
            buffer_depth: depth,
            buffer_capacity: capacity,
            buffer_high_watermark: high,
            last_produced_pts_ms: last_produced,
            ms_since_last_produce,
            last_consumed_pts_ms: last_consumed,
            ms_since_last_consume,
            dropped_stale: windows
                .iter()
                .map(|w| w.queue.dropped_stale.load(Ordering::Relaxed))
                .sum(),
            dead_windows,
            window_error,
            ..Default::default()
        };
        *LAST_DIAG.lock().unwrap() = Some(diagnostics.clone());
        Some(diagnostics)
    }

    fn decode_still_for(
        &self,
        consumer: &str,
        source_ms: f64,
        cancel: Arc<AtomicBool>,
        _timeline: Arc<crate::DecodeTimeline>,
        timeout: Duration,
    ) -> Result<VideoFrame> {
        // GStreamer-only stills: a private consumer window gives full-detail
        // RGBA without spawning FFmpeg. The shared playback windows and their
        // cursors are untouched.
        if self.cancel_requested() || cancel.load(Ordering::Acquire) {
            return Err(crate::preview_cancel_error());
        }
        if let Some(frame) = self.memo_get(source_ms) {
            return Ok(frame);
        }
        self.ensure_window(consumer, source_ms)?;
        let window = self
            .window_for(consumer)
            .ok_or_else(|| anyhow!("no GStreamer still window available"))?;
        let frame_duration = self.frame_duration_ms();
        let deadline = Instant::now() + timeout;
        loop {
            if self.cancel_requested() || cancel.load(Ordering::Acquire) {
                return Err(crate::preview_cancel_error());
            }
            if window.dead.load(Ordering::Acquire) {
                return Err(anyhow!(window.error.lock().unwrap().clone()));
            }
            if let Some(frame) = window.queue.take_for(
                consumer,
                window.epoch.load(Ordering::Acquire),
                source_ms,
                frame_duration,
                false,
            ) {
                self.memoize(source_ms, frame.clone());
                return Ok(frame);
            }
            if Instant::now() >= deadline {
                return Err(anyhow!("GStreamer still decode timed out"));
            }
            if window.ended.load(Ordering::Acquire) {
                return Err(anyhow!("GStreamer stream ended before still frame"));
            }
            thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Drop for GStreamerVideoProvider {
    fn drop(&mut self) {
        let windows: Vec<Arc<GstWindow>> = self.windows.lock().unwrap().drain(..).collect();
        for window in windows {
            window.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope(consumer: &str, window_epoch: u64, segment: u64, source_ms: f64) -> GstFrameEnvelope {
        GstFrameEnvelope {
            frame: VideoFrame {
                width: 1,
                height: 1,
                data: vec![0u8; 4],
                pts_ms: source_ms,
                synthetic: false,
            },
            consumer: consumer.to_string(),
            window_epoch,
            segment_epoch: segment,
            source_ms,
        }
    }

    // Preview geometry: a stale pipeline is replaced, a governor step is not.
    //
    // These tests encode the asymmetry that keeps the fix from becoming a
    // rebuild loop. The first is the defect this change exists for; the second
    // is the regression it must not introduce.

    #[test]
    fn a_placeholder_geometry_is_replaced_by_the_real_transport_size() {
        // The measured failure: the monitor asks for 1920x1080, but the first
        // `configure` carried the pre-layout box, so the pipeline negotiated
        // 486x272 and kept it for the life of the window.
        assert!(geometry_is_stale_at(486, 272, 1920, 1080));
        // The other placeholder actually observed: the 640x360 default,
        // arriving as a portrait 360x640.
        assert!(geometry_is_stale_at(360, 640, 1920, 1080));
    }

    #[test]
    fn a_governor_step_never_rebuilds_the_pipeline() {
        // Measured raster steps while playing: 1920 -> 1440 -> 1056 -> 768.
        // Every one is a quality trade, not a stale negotiation, and rebuilding
        // on them would cost a ~250 ms preroll mid-playback.
        for want in [(1440, 810), (1056, 594), (768, 432), (960, 540)] {
            assert!(
                !geometry_is_stale_at(1920, 1080, want.0, want.1),
                "1920x1080 must not be replaced for {want:?}"
            );
        }
    }

    #[test]
    fn an_exact_match_and_an_oversized_window_are_both_kept() {
        assert!(!geometry_is_stale_at(1920, 1080, 1920, 1080));
        // Larger than requested is retained: decode high, scale down.
        assert!(!geometry_is_stale_at(3840, 2160, 1920, 1080));
        // Exactly half IS stale: the window decodes a quarter of the pixels and
        // every one of them is upscaled. One pixel above half is kept.
        assert!(geometry_is_stale_at(960, 540, 1920, 1080));
        assert!(!geometry_is_stale_at(961, 540, 1920, 1080));
    }

    // ── D1: observed interval is milliseconds, not microseconds ───────────
    #[test]
    fn observed_interval_is_milliseconds_and_ignores_seek_gaps() {
        assert_eq!(observed_interval_ms(0.0, 40.0), Some(40));
        assert_eq!(observed_interval_ms(40.0, 73.0), Some(33));
        assert_eq!(observed_interval_ms(0.0, 0.0), None, "no forward delta");
        assert_eq!(observed_interval_ms(1_000.0, 0.0), None, "backwards seek");
        assert_eq!(observed_interval_ms(0.0, 5_000.0), None, "seek discontinuity");
    }

    // ── D1: the stale-age bound is a FULL frame interval, not half ────────
    #[test]
    fn stale_age_bound_is_a_full_frame_interval() {
        let queue = WindowQueue::new(4, 0.0, 1);
        // Nominal only: one full 40ms interval.
        assert!((queue.stale_age_bound(40.0) - 40.0).abs() < 1e-9);
        // A measured VFR gap widens it to the full observed gap.
        queue.observed_interval_ms.store(100, Ordering::Relaxed);
        assert!((queue.stale_age_bound(40.0) - 100.0).abs() < 1e-9);
    }

    // ── Loop-boundary retention: the armed SOURCE range is half-open ─────
    #[test]
    fn loop_range_retention_is_half_open_and_ignores_unarmed_ranges() {
        let range = Some((1_000.0, 1_400.0));
        assert!(in_loop_range(range, 1_000.0), "the loop head is retained");
        assert!(
            in_loop_range(range, 1_399.9),
            "the last frame before the out-point is retained"
        );
        assert!(
            !in_loop_range(range, 1_400.0),
            "the out-point is the next pass's first instant"
        );
        assert!(!in_loop_range(range, 999.9), "before the loop head");
        assert!(!in_loop_range(range, 1_500.0), "past the loop out");
        assert!(!in_loop_range(None, 1_000.0), "no loop armed retains nothing");
        assert!(
            !in_loop_range(Some((1_400.0, 1_000.0)), 1_100.0),
            "an inverted range is not a span"
        );
        assert!(
            !in_loop_range(Some((1_000.0, 1_000.0)), 1_000.0),
            "an empty span retains nothing"
        );
    }

    // ── D1 regression: the frame covering the target must not be retained-out
    //    before selection can serve it. A target just below a frame boundary
    //    (999ms with 30fps frames at 966.7 and 1000) must still be served. ──
    #[test]
    fn take_for_serves_the_covering_frame_just_before_a_boundary() {
        let queue = WindowQueue::new(4, 0.0, 1);
        assert!(queue.push(envelope("clip", 1, 1, 966.6667)));
        assert!(queue.push(envelope("clip", 1, 1, 1000.0)));
        // 999ms is covered by the 966.7ms frame; the 1000ms frame is not due.
        assert_eq!(
            queue.take_for("clip", 1, 999.0, 33.3333, true).map(|f| f.pts_ms),
            Some(966.6667)
        );
    }

    // ── D1/D2: newest DUE frame only; a future frame is not served ────────
    #[test]
    fn take_for_serves_the_newest_due_frame_and_never_a_future_one() {
        let queue = WindowQueue::new(4, 0.0, 1);
        assert!(queue.push(envelope("clip", 1, 1, 0.0)));
        assert!(queue.push(envelope("clip", 1, 1, 40.0)));

        // Target 10ms: the 40ms frame is in the future and must not be served
        // as if it were current (the old wide tolerance let it through).
        assert_eq!(
            queue.take_for("clip", 1, 10.0, 40.0, true).map(|f| f.pts_ms),
            Some(0.0)
        );
        // A target at the frame time serves it.
        assert_eq!(
            queue.take_for("clip", 1, 40.0, 40.0, true).map(|f| f.pts_ms),
            Some(40.0)
        );
    }

    // ── F4 regression: a late producer must not empty the window ──────────
    #[test]
    fn take_for_serves_the_newest_frame_when_the_producer_runs_late() {
        let queue = WindowQueue::new(4, 0.0, 1);
        assert!(queue.push(envelope("clip", 1, 1, 0.0)));
        assert!(queue.push(envelope("clip", 1, 1, 40.0)));
        // Target 400 ms with 40 ms frames: both frames are far behind the age
        // bound. An exact caller keeps waiting (it must not silently return an
        // earlier picture)...
        assert!(queue.take_for("clip", 1, 400.0, 40.0, false).is_none());
        // ...but a non-blocking preview peek must serve the newest frame late
        // instead of holding the picture until a restart.
        assert!(queue.push(envelope("clip", 1, 1, 80.0)));
        assert!(queue.push(envelope("clip", 1, 1, 120.0)));
        assert_eq!(
            queue.take_for("clip", 1, 400.0, 40.0, true).map(|f| f.pts_ms),
            Some(120.0)
        );
    }

    // A frame that is still in the future is never served early, even though
    // it survives the age cut as the newest owned frame.
    #[test]
    fn take_for_still_holds_when_only_future_frames_are_queued() {
        let queue = WindowQueue::new(4, 0.0, 1);
        assert!(queue.push(envelope("clip", 1, 1, 300.0)));
        assert!(queue.take_for("clip", 1, 100.0, 40.0, true).is_none());
    }

    // ── D6: repeat the held frame for peeks, never for exact callers ──────
    #[test]
    fn held_frame_is_reused_only_for_peeks_and_cleared_on_seek() {
        let queue = WindowQueue::new(4, 0.0, 1);
        assert!(queue.push(envelope("clip", 1, 1, 0.0)));
        assert_eq!(
            queue.take_for("clip", 1, 0.0, 40.0, false).map(|f| f.pts_ms),
            Some(0.0)
        );
        // No newly-due frame: a non-blocking peek may repeat the held one.
        assert_eq!(
            queue.take_for("clip", 1, 10.0, 40.0, true).map(|f| f.pts_ms),
            Some(0.0)
        );
        // An exact caller (still decode) must wait, not receive a repeat.
        assert!(queue.take_for("clip", 1, 10.0, 40.0, false).is_none());
        // A seek invalidates the held frame.
        queue.reset_for_seek(10.0, 2);
        assert!(queue.take_for("clip", 1, 10.0, 40.0, true).is_none());
    }

    // ── D2: frames from a superseded seek epoch are rejected ──────────────
    #[test]
    fn take_for_rejects_frames_from_a_stale_segment_epoch() {
        let queue = WindowQueue::new(4, 0.0, 1);
        queue.reset_for_seek(0.0, 2); // current epoch is now 2
        // A frame stamped under the pre-seek epoch must never be served.
        assert!(queue.push(envelope("clip", 1, 1, 0.0)));
        assert!(queue.take_for("clip", 1, 0.0, 40.0, true).is_none());
        // A frame under the current epoch is served.
        assert!(queue.push(envelope("clip", 1, 2, 0.0)));
        assert_eq!(
            queue.take_for("clip", 1, 0.0, 40.0, true).map(|f| f.pts_ms),
            Some(0.0)
        );
    }

    // ── D5: a large backward jump is not "covered" by the old window ──────
    #[test]
    fn covers_rejects_a_backwards_jump_beyond_one_frame() {
        let queue = WindowQueue::new(4, 0.0, 1);
        *queue.last_served_ms.lock().unwrap() = 100.0;
        assert!(queue.covers(90.0, 33.0, 0.0), "within one frame stays covered");
        assert!(!queue.covers(0.0, 33.0, 0.0), "a real seek must rebuild");
    }
}
