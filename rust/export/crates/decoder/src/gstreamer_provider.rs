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

struct WindowQueue {
    buf: Mutex<VecDeque<GstFrameEnvelope>>,
    free: Mutex<Vec<Vec<u8>>>,
    cvar: Condvar,
    shutdown: AtomicBool,
    frame_bytes: usize,
    last_served_ms: Mutex<f64>,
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
            cvar: Condvar::new(),
            shutdown: AtomicBool::new(false),
            frame_bytes,
            last_served_ms: Mutex::new(first_ms),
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

    fn tolerance(&self, frame_duration_ms: f64) -> f64 {
        // VFR tolerance is bounded: half a nominal frame, widened to half the
        // largest observed interval, capped at eight frames so it cannot grow
        // without limit on a pathological stream.
        let observed = self.observed_interval_ms.load(Ordering::Relaxed);
        let widened = (observed as f64 / 2.0).max(frame_duration_ms * 0.5);
        widened.min(frame_duration_ms * 2.0)
    }

    /// Consumer-scoped take. Stale epochs and frames older than the tolerance
    /// are discarded and their byte buffers recycled to this window's pool.
    fn take_for(
        &self,
        consumer: &str,
        window_epoch: u64,
        target_ms: f64,
        frame_duration_ms: f64,
    ) -> Option<VideoFrame> {
        // Playback_EXP selection rule: present the NEWEST frame whose source
        // timestamp is at or before the requested time; if the newest buffered
        // frame is still in the future, hold (return None) and let the next tick
        // pick it up. Requiring an exact +/-half-frame match made real PTS land
        // outside the window and permanently hold the last picture (stutter).
        let tol = self.tolerance(frame_duration_ms);
        let current_segment = self.segment_epoch.load(Ordering::Acquire);
        let mut buf = self.buf.lock().unwrap();

        // Drop frames that belong to another consumer or a superseded seek,
        // plus frames already older than the playback target.
        buf.retain(|envelope| {
            let keep = envelope.consumer == consumer
                && envelope.window_epoch == window_epoch
                && envelope.segment_epoch == current_segment
                && envelope.frame.pts_ms >= target_ms - tol;
            if !keep {
                self.dropped_stale.fetch_add(1, Ordering::Relaxed);
            }
            keep
        });
        // retain() cannot hand back removed buffers; the bounded queue keeps
        // this path from growing without limit.

        // Newest frame at or before target (+ a small tolerance for rounding).
        let chosen = buf
            .iter()
            .rposition(|f| f.source_ms <= target_ms + tol)
            .map(|idx| (idx, buf[idx].source_ms));
        let Some((index, served_ms)) = chosen else {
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
        *self.last_served_ms.lock().unwrap() = served_ms;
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
        self.segment_epoch.store(epoch, Ordering::Release);
        self.cvar.notify_all();
    }
}

struct GstWindow {
    consumer: String,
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
}

impl GstWindow {
    /// Seek this window's existing pipeline in place instead of destroying and
    /// rebuilding it. This is what Playback_EXP does; recreating on every
    /// reposition caused multi-hundred-millisecond stalls during scrubbing.
    fn seek(&self, target_ms: f64, epoch: u64) -> Result<()> {
        self.pipeline.seek_simple(
            SeekFlags::FLUSH | SeekFlags::KEY_UNIT | SeekFlags::ACCURATE,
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
    segment_epoch: Arc<AtomicU64>,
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
fn build_window(
    path: &Path,
    width: u32,
    height: u32,
    start_ms: f64,
    consumer: &str,
    epoch: u64,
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
    let videoconvert = ElementFactory::make("videoconvert").build()?;
    let videoscale = ElementFactory::make("videoscale").build()?;
    let capsfilter = ElementFactory::make("capsfilter")
        .property("caps", &caps)
        .build()?;
    // Audio is deliberately routed to a silent sink: Octavius's AudioSession
    // owns sound and the clock. This also avoids an unlinked-pad error.
    let fakesink = ElementFactory::make("fakesink")
        .property("sync", false)
        .property("async", false)
        .build()?;

    pipeline.add_many(&[
        &source,
        &decodebin,
        &video_queue,
        &videoconvert,
        &videoscale,
        &capsfilter,
        appsink.upcast_ref(),
        &fakesink,
    ])?;

    Element::link_many(&[&source, &decodebin])?;
    Element::link_many(&[
        &video_queue,
        &videoconvert,
        &videoscale,
        &capsfilter,
        appsink.upcast_ref(),
    ])?;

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
        segment_epoch: Arc::clone(&queue.segment_epoch),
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
) {
    let bus = pipeline.bus();
    let mut segment_epoch = window_epoch.load(Ordering::Acquire);
    let mut previous_source_ms: Option<f64> = None;
    let mut last_valid_segment_start: Option<i64> = None;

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

                // Detect a new segment (seek/flush) without inventing an
                // origin: segment-to-stream-time already yields media time.
                if let Some(segment) = sample.segment() {
                    let start = segment.start().value();
                    if last_valid_segment_start.is_some_and(|prior| prior != start) {
                        segment_epoch = segment_epoch.wrapping_add(1);
                        counters
                            .segment_epoch
                            .store(segment_epoch, Ordering::Release);
                        // Frames queued under the previous segment are
                        // rejected by the envelope epoch check in take_for.
                    }
                    last_valid_segment_start = Some(start);
                }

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
                    let interval = ((source_ms - previous) * 1000.0).max(0.0) as u64;
                    counters
                        .observed_interval_ms
                        .fetch_max(interval, Ordering::Relaxed);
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
                    segment_epoch,
                    source_ms,
                };
            if !queue.push(envelope) {
                break;
            }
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
            drop(windows);
            let epoch = self.next_epoch.fetch_add(1, Ordering::Relaxed);
            window.seek(target_ms, epoch)?;
            self.restarts.fetch_add(1, Ordering::Relaxed);
            return Ok(());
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
        if let Some(window) = self.window_for(consumer) {
            if !window.dead.load(Ordering::Acquire)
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
                .take_for("", window.epoch.load(Ordering::Acquire), time_ms, fd)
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
        );
        let detail = window.queue.last_miss_detail.lock().unwrap().clone();
        if frame.is_none() && !detail.is_empty() {
            *self.last_miss_reason.lock().unwrap() = detail;
        }
        if frame.is_some() {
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
        for window in windows.iter() {
            depth += window.queue.buf.lock().unwrap().len();
            capacity += QUEUE_CAPACITY;
            high = high.max(window.queue.high_watermark.load(Ordering::Relaxed));
            pushed += window.queue.produced.load(Ordering::Relaxed);
            consumed += window.queue.served_count.load(Ordering::Relaxed);
            if let Some(value) = *window.queue.last_produced_ms.lock().unwrap() {
                last_produced = Some(value);
            }
            if let Some(value) = *window.queue.last_produced_at.lock().unwrap() {
                last_produced_at = Some(value);
            }
        }
        let ms_since_last_produce = last_produced_at.map(|at| at.elapsed().as_millis() as u64);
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
