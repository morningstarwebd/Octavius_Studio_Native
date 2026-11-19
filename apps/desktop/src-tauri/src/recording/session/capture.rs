//! The session's owned capture state: the media clock, the encoder process,
//! the sampler thread and the button classifier.
//!
//! Nothing here touches the global runtime or the transition table; the parent
//! module decides when a segment is spawned, finalized or aborted.

use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ner_evaluation::recordly::MotionPresetId;
use parking_lot::Mutex;

use super::{capture_root, is_owned_dir};
use crate::recording::ffmpeg;
use crate::recording::platform::{self, Buttons, ResolvedSource};
use crate::recording::types::{
    clamp_fps, CaptureRect, CursorSample, PauseInterval, RecordingError, StartRequest,
    MAX_TELEMETRY_SAMPLES,
};

/// Cursor sampling period: ~60 Hz, the rate the evaluator interpolates at.
const SAMPLE_INTERVAL: Duration = Duration::from_millis(16);
/// Two left presses inside this window are a double-click.
const DOUBLE_CLICK_WINDOW_MS: f64 = 450.0;

// ─── Clock ──────────────────────────────────────────────────────────────────

/// Monotonic media clock with paused spans removed.
pub struct CaptureClock {
    inner: Mutex<ClockInner>,
}

/// Enough pauses for a full day of start/stop; the vector is capped so a
/// misbehaving client cannot grow it without bound.
const MAX_PAUSE_INTERVALS: usize = 10_000;

struct ClockInner {
    started: Instant,
    paused_total: Duration,
    /// When the clock paused, plus that moment's wall offset from `started`
    /// (the interval's `start_ms`).
    paused_at: Option<(Instant, f64)>,
    intervals: Vec<PauseInterval>,
}

impl CaptureClock {
    pub(crate) fn new() -> Self {
        Self {
            inner: Mutex::new(ClockInner {
                started: Instant::now(),
                paused_total: Duration::ZERO,
                paused_at: None,
                intervals: Vec::new(),
            }),
        }
    }

    pub(crate) fn elapsed(&self) -> Duration {
        let inner = self.inner.lock();
        let now = Instant::now();
        let paused = inner.paused_total
            + inner
                .paused_at
                .map(|(at, _)| now.saturating_duration_since(at))
                .unwrap_or(Duration::ZERO);
        now.saturating_duration_since(inner.started)
            .saturating_sub(paused)
    }

    pub(crate) fn pause(&self) {
        let mut inner = self.inner.lock();
        if inner.paused_at.is_none() {
            let at = Instant::now();
            let wall = at.saturating_duration_since(inner.started).as_secs_f64() * 1000.0;
            inner.paused_at = Some((at, wall));
        }
    }

    /// Close an open pause and record it. Idempotent.
    pub(crate) fn resume(&self) {
        let mut inner = self.inner.lock();
        if let Some((at, start)) = inner.paused_at.take() {
            let now = Instant::now();
            inner.paused_total += now.saturating_duration_since(at);
            let end_ms = now.saturating_duration_since(inner.started).as_secs_f64() * 1000.0;
            if inner.intervals.len() < MAX_PAUSE_INTERVALS {
                inner.intervals.push(PauseInterval {
                    start_ms: start,
                    end_ms,
                });
            }
        }
    }

    /// Close a pause left open when the session stops, so the interval is
    /// reported. Idempotent; `finalize` calls it before reading elapsed time.
    pub(crate) fn close_pause(&self) {
        self.resume();
    }

    /// The paused spans recorded so far, in capture order.
    pub(crate) fn intervals(&self) -> Vec<PauseInterval> {
        self.inner.lock().intervals.clone()
    }
}

// ─── Session ────────────────────────────────────────────────────────────────

pub(super) struct Session {
    pub(super) id: String,
    dir: PathBuf,
    pub(super) source: ResolvedSource,
    pub(super) fps: f64,
    pub(super) motion_preset: MotionPresetId,
    pub(super) aspect_ratio: Option<String>,
    pub(super) audio_device: Option<String>,
    ffmpeg: PathBuf,
    child: Option<Child>,
    log_path: PathBuf,
    segments: Vec<PathBuf>,
    pub(super) clock: Arc<CaptureClock>,
    pub(super) telemetry: Arc<Mutex<Vec<CursorSample>>>,
    pub(super) warnings: Arc<Mutex<Vec<String>>>,
    sampler_stop: Arc<AtomicBool>,
    sampler: Option<std::thread::JoinHandle<()>>,
}

pub(super) fn build_session(request: &StartRequest) -> Result<Session, RecordingError> {
    if request.system_audio == Some(true) {
        return Err(RecordingError::unsupported(
            "system audio capture needs a loopback device; this build only captures \
             microphones, so the request is refused instead of recording silence",
        ));
    }
    let source = platform::resolve_source(
        &request.source_id,
        request.area,
        request.aspect_ratio.as_deref(),
    )?;
    let ffmpeg = ffmpeg::find_ffmpeg()?;
    let id = uuid::Uuid::new_v4().to_string();
    let dir = capture_root().join(&id);
    std::fs::create_dir_all(&dir).map_err(|error| {
        RecordingError::capture_failed(format!(
            "create capture directory {}: {error}",
            dir.display()
        ))
    })?;

    let mut session = Session {
        id,
        log_path: dir.join("ffmpeg.log"),
        dir,
        source,
        fps: clamp_fps(request.fps),
        motion_preset: request.motion_preset(),
        aspect_ratio: request.aspect_ratio.clone(),
        audio_device: request
            .microphone
            .clone()
            .filter(|name| !name.trim().is_empty()),
        ffmpeg,
        child: None,
        segments: Vec::new(),
        clock: Arc::new(CaptureClock::new()),
        telemetry: Arc::new(Mutex::new(Vec::new())),
        warnings: Arc::new(Mutex::new(Vec::new())),
        sampler_stop: Arc::new(AtomicBool::new(false)),
        sampler: None,
    };
    if let Err(error) = session.spawn_segment() {
        // The directory was created before the spawn failed; `Session` has no
        // `Drop`, so remove it here instead of leaving an empty capture dir.
        session.cleanup_dir();
        return Err(error);
    }
    session.sampler = Some(spawn_sampler(
        Arc::clone(&session.clock),
        session.source.rect,
        Arc::clone(&session.telemetry),
        Arc::clone(&session.warnings),
        Arc::clone(&session.sampler_stop),
    ));
    Ok(session)
}

impl Session {
    pub(super) fn spawn_segment(&mut self) -> Result<(), RecordingError> {
        // A window may have moved since the picker resolved it; re-resolve so
        // the new segment follows the window. A window that closed keeps the
        // last rectangle and records a warning rather than failing the take.
        if self.source.kind == "window" {
            match platform::resolve_source(&self.source.id, None, self.aspect_ratio.as_deref()) {
                Ok(resolved) => self.source.rect = resolved.rect,
                Err(_) => self.warnings.lock().push(format!(
                    "window {} could not be re-resolved; capturing the last known rectangle",
                    self.source.id
                )),
            }
        }
        let index = self.segments.len();
        let path = self.dir.join(format!("segment-{index:03}.mp4"));
        let args = ffmpeg::capture_args(
            self.source.rect,
            self.fps,
            &path,
            self.audio_device.as_deref(),
        );
        let child = ffmpeg::spawn_segment(&self.ffmpeg, args, &self.log_path)?;
        self.child = Some(child);
        self.segments.push(path);
        Ok(())
    }

    pub(super) fn finish_current(&mut self) -> Result<(), RecordingError> {
        if let Some(mut child) = self.child.take() {
            ffmpeg::finish_segment(&mut child, &self.log_path)
                .map_err(RecordingError::capture_failed)?;
        }
        Ok(())
    }

    pub(super) fn stop_sampler(&mut self) {
        self.sampler_stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.sampler.take() {
            let _ = handle.join();
        }
    }

    pub(super) fn finalize(&mut self) -> Result<(PathBuf, f64), RecordingError> {
        // A stop taken while paused still owns a pause interval; close it so the
        // result reports it and the media clock is final.
        self.clock.close_pause();
        self.finish_current()?;
        // The display name the media library inherits from the import.
        let output = self.dir.join("Screen Recording.mp4");
        let list = self.dir.join("segments.ffconcat");
        ffmpeg::concat_segments(&self.ffmpeg, &self.segments, &output, &list)?;
        let duration_ms = self.clock.elapsed().as_secs_f64() * 1000.0;
        Ok((output, duration_ms))
    }

    /// Kill the encoder, stop the sampler and delete the session directory.
    pub(super) fn abort(&mut self) {
        self.sampler_stop.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(handle) = self.sampler.take() {
            let _ = handle.join();
        }
        self.cleanup_dir();
    }

    pub(super) fn cleanup_dir(&self) {
        if is_owned_dir(&self.dir) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// Where this session's live encoder log is written.
    pub(super) fn log_path(&self) -> &std::path::Path {
        &self.log_path
    }

    /// Copy the encoder log out of the temporary capture directory so it
    /// survives `cleanup_dir` and the later `discard`. Returns the copy's path
    /// when a log exists.
    pub(super) fn preserve_log(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(&self.log_path).ok()?;
        let target = super::diagnostics_log_path(&self.id);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).ok()?;
        }
        std::fs::write(&target, text).ok()?;
        Some(target)
    }
}

// ─── Cursor telemetry ───────────────────────────────────────────────────────

fn spawn_sampler(
    clock: Arc<CaptureClock>,
    rect: CaptureRect,
    telemetry: Arc<Mutex<Vec<CursorSample>>>,
    warnings: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("octavius-cursor-sampler".to_string())
        .spawn(move || {
            let mut previous: Option<(f64, f64)> = None;
            let mut buttons = Buttons::default();
            let mut last_left_down_ms: Option<f64> = None;
            let mut warned_overflow = false;
            while !stop.load(Ordering::Relaxed) {
                let time_ms = clock.elapsed().as_secs_f64() * 1000.0;
                let current = platform::poll_buttons();
                let interaction =
                    classify_buttons(&mut buttons, current, time_ms, &mut last_left_down_ms);
                if let Some((cx, cy)) = platform::cursor_sample(rect) {
                    let moved = previous
                        .map(|(px, py)| {
                            (px - cx).abs() > 0.0005 || (py - cy).abs() > 0.0005
                        })
                        .unwrap_or(true);
                    if moved || interaction.is_some() {
                        let mut buffer = telemetry.lock();
                        if buffer.len() < MAX_TELEMETRY_SAMPLES {
                            buffer.push(CursorSample {
                                time_ms,
                                cx,
                                cy,
                                interaction: interaction.map(str::to_string),
                            });
                        } else if !warned_overflow {
                            warned_overflow = true;
                            warnings.lock().push(format!(
                                "cursor telemetry reached {MAX_TELEMETRY_SAMPLES} samples; \
                                 further movement was not recorded"
                            ));
                        }
                        previous = Some((cx, cy));
                    }
                }
                std::thread::sleep(SAMPLE_INTERVAL);
            }
        })
        .expect("spawn the cursor sampler thread")
}

/// Turn button edge transitions into the schema's interaction strings.
///
/// Polling cannot see sub-sample clicks; it sees the button being down at the
/// next 16 ms sample. A click that starts and ends inside one sampling period
/// is therefore invisible — the documented cost of a polling sampler.
pub fn classify_buttons(
    previous: &mut Buttons,
    current: Buttons,
    time_ms: f64,
    last_left_down_ms: &mut Option<f64>,
) -> Option<&'static str> {
    if current.left && !previous.left {
        let double = last_left_down_ms
            .map(|last| time_ms - last <= DOUBLE_CLICK_WINDOW_MS)
            .unwrap_or(false);
        *last_left_down_ms = if double { None } else { Some(time_ms) };
        *previous = current;
        return Some(if double { "double-click" } else { "click" });
    }
    let interaction = if current.right && !previous.right {
        Some("right-click")
    } else if current.middle && !previous.middle {
        Some("middle-click")
    } else {
        None
    };
    *previous = current;
    interaction
}
