//! Persistent streaming video decode for continuous native preview playback.
//!
//! The per-frame path (`VideoProvider::decode_frame_sync_with_timeout`) spawns
//! a fresh `ffmpeg -ss … -frames:v 1` child per cache miss (~58 ms mean at the
//! measured fixture). This provider instead opens ONE ffmpeg child emitting a
//! continuous rawvideo pipe and serves sequential `get_frame` calls from it,
//! restarting the child only on large seeks. It implements the same
//! `FrameProvider` contract, so it is a drop-in `Arc<dyn FrameProvider>`;
//! `VideoProvider` is retained as the random-access fallback (and as the
//! pixel-correctness oracle in tests).
//!
//! Design constraints (reviewed):
//!
//! * Prefetch is deliberately shallow (`PREFETCH_CAP` frames): the preview
//!   renderer decides which frame it wants, so a deep buffer would decode
//!   frames a scrub discards. The reader parks on backpressure instead of
//!   dropping, so pause/resume always finds the resume frame buffered.
//! * Decode failures are NEVER fabricated into gray frames here. A dead or
//!   stalled stream is killed and the request is retried through the proven
//!   single-frame path; only if that also fails does `get_frame` return `Err`
//!   (the renderer then reports the clip skipped — an honest signal).
//! * No `unsafe`. Pipes use the same drain-thread discipline as
//!   `run_ffmpeg_bounded`, and child teardown reuses `kill_child_tree`
//!   (`taskkill /PID /T /F` on Windows).

use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command as StdCommand, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{Context, Result};
use tracing::{debug, info, warn};

use super::{
    find_ffmpeg, kill_child_tree, probe_video_sync_with_timeout, FrameProvider, VideoFrame,
    VideoProvider, FFMPEG_DECODE_TIMEOUT, FFMPEG_PROBE_TIMEOUT,
};

/// Prefetched frames held ahead of consumption. Shallow on purpose (see
/// module docs): 8 frames ≈ 8× `w*h*4` bytes (2.4 MB at 320×240).
const PREFETCH_CAP: usize = 8;

/// Forward jumps within this many frames are served by decoding-and-discarding
/// from the live stream (no respawn); larger jumps restart the child.
const FORWARD_DISCARD_MAX_FRAMES: i64 = 90;

/// A sequential read that produces nothing within this long kills the stream
/// and falls back to single-frame decode. Stream *open* reuses
/// [`FFMPEG_DECODE_TIMEOUT`] for first-frame arrival instead.
const STREAM_READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Reader/writer state for one live child, shared with its reader thread.
struct Shared {
    buf: Mutex<VecDeque<VideoFrame>>,
    cvar: Condvar,
    shutdown: Mutex<bool>,
    dead: Mutex<bool>,
    /// PTS the stream assigns to the next pushed frame.
    next_pts_ms: Mutex<f64>,
    frame_duration_ms: f64,
    width: u32,
    height: u32,
}

/// One live ffmpeg child plus its reader plumbing.
struct Stream {
    child: Child,
    reader: Option<JoinHandle<()>>,
    stderr: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
    /// PTS of the last frame handed to (or discarded for) the renderer.
    /// Initialized to `seek − one frame` so the first request is sequential.
    last_served_ms: f64,
}

/// Long-lived video decoder: one ffmpeg child, sequential reads, seeks by
/// restart. Implements [`FrameProvider`] so it drops into
/// `MediaProviderCache` wherever `VideoProvider` does.
pub struct StreamingVideoProvider {
    width: u32,
    height: u32,
    duration_ms: f64,
    fps: f64,
    path: PathBuf,
    cache: Mutex<HashMap<i64, VideoFrame>>,
    cache_size: usize,
    state: Mutex<StreamState>,
    /// Diagnostic: how often the child was (re)spawned. Exposed for tests.
    restarts: AtomicU64,
}

enum StreamState {
    Idle,
    Live(Stream),
}

impl StreamingVideoProvider {
    /// Blocking open with the default probe budget. The stream itself starts
    /// lazily on the first `get_frame`, so open stays fast.
    ///
    /// # Errors
    ///
    /// Returns the probe failure when the file is not a readable video.
    pub fn open_blocking(path: &Path) -> Result<Self> {
        Self::open_blocking_with_timeout(path, FFMPEG_PROBE_TIMEOUT)
    }

    /// Blocking open with a caller-supplied probe budget (same contract as
    /// `VideoProvider::open_blocking_with_timeout`, so the media cache can
    /// pass its remaining snapshot budget straight through).
    ///
    /// # Errors
    ///
    /// Returns the probe failure (including the killed-child timeout) when the
    /// file cannot be probed within `timeout`.
    pub fn open_blocking_with_timeout(path: &Path, timeout: Duration) -> Result<Self> {
        let info = probe_video_sync_with_timeout(path, timeout)?;
        info!(
            "Video (streaming): {}x{} @ {:.2}fps, {:.1}s",
            info.width,
            info.height,
            info.fps,
            info.duration_ms / 1000.0
        );
        Ok(Self {
            width: info.width,
            height: info.height,
            duration_ms: info.duration_ms,
            fps: info.fps,
            path: path.to_path_buf(),
            cache: Mutex::new(HashMap::new()),
            cache_size: VideoProvider::DEFAULT_CACHE_SIZE,
            state: Mutex::new(StreamState::Idle),
            restarts: AtomicU64::new(0),
        })
    }

    /// How often the ffmpeg child was (re)spawned. Diagnostic/test counter:
    /// sequential playback must not increase it, seeks must increase it by one
    /// per large jump.
    pub fn stream_restarts(&self) -> u64 {
        self.restarts.load(Ordering::Relaxed)
    }

    fn frame_index(&self, time_ms: f64) -> i64 {
        (time_ms * self.fps / 1000.0).round() as i64
    }

    fn frame_duration_ms(&self) -> f64 {
        if self.fps > 0.0 {
            1000.0 / self.fps
        } else {
            33.333
        }
    }

    /// Same EOF clamp as the single-frame path: never ask ffmpeg for a
    /// timestamp past the last decodable frame.
    fn clamp_target(&self, target_ms: f64) -> f64 {
        let max_ms = (self.duration_ms - self.frame_duration_ms()).max(0.0);
        target_ms.min(max_ms)
    }

    fn memoize(&self, frame_idx: i64, frame: VideoFrame) {
        let mut cache = self.cache.lock().unwrap();
        if cache.len() >= self.cache_size {
            if let Some(min_key) = cache.keys().min().copied() {
                cache.remove(&min_key);
            }
        }
        cache.insert(frame_idx, frame);
    }

    /// True when the live child can serve `target_ms` without restarting:
    /// sequential next frames, same-frame tolerance, and forward jumps inside
    /// the decode-and-discard window. Anything else (idle, backward, far
    /// forward) needs a fresh child positioned at the request.
    fn stream_covers(state: &StreamState, target_ms: f64, frame_duration_ms: f64) -> bool {
        match state {
            StreamState::Idle => false,
            StreamState::Live(stream) => {
                let diff = target_ms - stream.last_served_ms;
                diff >= -frame_duration_ms * 1.5
                    && diff <= frame_duration_ms * FORWARD_DISCARD_MAX_FRAMES as f64
            }
        }
    }

    /// Spawn the ffmpeg child positioned at `seek_ms` and start its reader.
    /// Frame 0 of the pipe is the frame at `seek_ms` (input `-ss`, same
    /// mechanism as the proven single-frame path — verified by oracle tests).
    fn spawn_stream(&self, seek_ms: f64) -> Result<Stream> {
        let ffmpeg = find_ffmpeg()?;
        let seek_sec = (seek_ms / 1000.0).max(0.0);
        let mut cmd = StdCommand::new(&ffmpeg);
        cmd.arg("-hide_banner")
            .arg("-loglevel")
            .arg("error")
            .arg("-ss")
            .arg(format!("{seek_sec:.6}"))
            .arg("-i")
            .arg(&self.path)
            .arg("-f")
            .arg("rawvideo")
            .arg("-pix_fmt")
            .arg("rgba")
            .arg("-")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = cmd.spawn().context("streaming ffmpeg spawn failed")?;
        let stdout: ChildStdout = child.stdout.take().context("streaming stdout not piped")?;
        let mut stderr = child.stderr.take().context("streaming stderr not piped")?;
        // Drain stderr so the child can never block on a full pipe (same
        // rationale as `run_ffmpeg_bounded`).
        let stderr_handle = std::thread::Builder::new()
            .name("ffmpeg-stream-stderr".into())
            .spawn(move || {
                let mut sink = Vec::new();
                let _ = stderr.read_to_end(&mut sink);
            })
            .ok();
        let frame_duration_ms = self.frame_duration_ms();
        let shared = Arc::new(Shared {
            buf: Mutex::new(VecDeque::new()),
            cvar: Condvar::new(),
            shutdown: Mutex::new(false),
            dead: Mutex::new(false),
            next_pts_ms: Mutex::new(seek_ms),
            frame_duration_ms,
            width: self.width,
            height: self.height,
        });
        let frame_bytes = (self.width * self.height * 4) as usize;
        let reader_shared = Arc::clone(&shared);
        let reader = std::thread::Builder::new()
            .name("ffmpeg-stream-reader".into())
            .spawn(move || reader_loop(stdout, reader_shared, frame_bytes));
        let reader = match reader {
            Ok(handle) => handle,
            Err(e) => {
                kill_child_tree(&mut child);
                return Err(e).context("streaming reader spawn failed");
            }
        };
        self.restarts.fetch_add(1, Ordering::Relaxed);
        debug!(
            target: "native_preview",
            seek_ms = seek_ms,
            restarts = self.stream_restarts(),
            "video.stream-open",
        );
        Ok(Stream {
            child,
            reader: Some(reader),
            stderr: stderr_handle,
            shared,
            last_served_ms: seek_ms - frame_duration_ms,
        })
    }

    /// Signal shutdown, kill the child tree, and join the plumbing threads.
    /// Reader threads exit on EOF once the child is gone, so the joins are
    /// bounded by process teardown, not by decode work.
    fn kill_stream(stream: &mut Stream) {
        *stream.shared.shutdown.lock().unwrap() = true;
        stream.shared.cvar.notify_all();
        kill_child_tree(&mut stream.child);
        if let Some(handle) = stream.reader.take() {
            let _ = handle.join();
        }
        if let Some(handle) = stream.stderr.take() {
            let _ = handle.join();
        }
    }

    /// Random-access fallback through the proven single-frame path (same
    /// module tree, so `VideoProvider`'s private decode is directly reusable —
    /// no logic duplicated). Failure surfaces as `Err`: the renderer then
    /// reports the clip skipped instead of painting a fabricated frame.
    fn single_frame_fallback(&self, target_ms: f64) -> Result<VideoFrame> {
        let provider = VideoProvider {
            width: self.width,
            height: self.height,
            duration_ms: self.duration_ms,
            fps: self.fps,
            path: self.path.clone(),
            cache: Mutex::new(HashMap::new()),
            cache_size: VideoProvider::DEFAULT_CACHE_SIZE,
        };
        provider.decode_frame_sync_with_timeout(target_ms, FFMPEG_DECODE_TIMEOUT)
    }
}

/// Reader thread: pull exact frames off the pipe, stamp PTS sequentially, and
/// park on backpressure instead of dropping (pause/resume keeps the resume
/// frame buffered). Exits on EOF/error (marks `dead`) or shutdown.
fn reader_loop(mut stdout: ChildStdout, shared: Arc<Shared>, frame_bytes: usize) {
    loop {
        {
            let mut buf = shared.buf.lock().unwrap();
            while buf.len() >= PREFETCH_CAP && !*shared.shutdown.lock().unwrap() {
                buf = shared.cvar.wait(buf).unwrap();
            }
            if *shared.shutdown.lock().unwrap() {
                return;
            }
        }
        let mut data = vec![0u8; frame_bytes];
        match stdout.read_exact(&mut data) {
            Ok(()) => {
                let pts_ms = {
                    let mut next = shared.next_pts_ms.lock().unwrap();
                    let pts = *next;
                    *next += shared.frame_duration_ms;
                    pts
                };
                {
                    let mut buf = shared.buf.lock().unwrap();
                    if *shared.shutdown.lock().unwrap() {
                        return;
                    }
                    buf.push_back(VideoFrame {
                        width: shared.width,
                        height: shared.height,
                        data,
                        pts_ms,
                    });
                }
                shared.cvar.notify_one();
            }
            Err(_) => {
                *shared.dead.lock().unwrap() = true;
                shared.cvar.notify_all();
                return;
            }
        }
    }
}

impl FrameProvider for StreamingVideoProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    fn duration_ms(&self) -> f64 {
        self.duration_ms
    }

    fn fps(&self) -> f64 {
        self.fps
    }

    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
        let frame_idx = self.frame_index(time_ms);
        if let Some(hit) = self.cache.lock().unwrap().get(&frame_idx).cloned() {
            return Ok(hit);
        }
        let frame_duration_ms = self.frame_duration_ms();
        let target_ms = self.clamp_target(time_ms);

        // Ensure a live child positioned at (or before) the request.
        let served = {
            let mut state = self.state.lock().unwrap();
            if !Self::stream_covers(&state, target_ms, frame_duration_ms) {
                if let StreamState::Live(stream) = &mut *state {
                    Self::kill_stream(stream);
                }
                *state = StreamState::Idle;
                let stream = self.spawn_stream(target_ms)?;
                *state = StreamState::Live(stream);
            }
            let stream = match &mut *state {
                StreamState::Live(stream) => stream,
                StreamState::Idle => unreachable!("stream ensured live above"),
            };
            let shared = Arc::clone(&stream.shared);
            let tol = frame_duration_ms * 0.5;
            // Discard prefetched frames older than the request (forward jumps
            // inside the discard window land here).
            {
                let mut buf = shared.buf.lock().unwrap();
                while buf.front().is_some_and(|f| f.pts_ms < target_ms - tol) {
                    if let Some(old) = buf.pop_front() {
                        stream.last_served_ms = old.pts_ms;
                    }
                }
            }
            let mut buf = shared.buf.lock().unwrap();
            loop {
                if let Some(front) = buf.front() {
                    if (front.pts_ms - target_ms).abs() <= tol {
                        let hit = buf.pop_front().expect("front checked");
                        stream.last_served_ms = hit.pts_ms;
                        // Wake the reader: one slot freed under backpressure.
                        shared.cvar.notify_one();
                        break Some(hit);
                    }
                }
                if *shared.dead.lock().unwrap() {
                    break None;
                }
                let (guard, timeout) = shared
                    .cvar
                    .wait_timeout_while(buf, STREAM_READ_TIMEOUT, |b| {
                        !*shared.dead.lock().unwrap()
                            && !(b
                                .front()
                                .is_some_and(|f| (f.pts_ms - target_ms).abs() <= tol))
                    })
                    .unwrap();
                buf = guard;
                if timeout.timed_out() {
                    warn!(
                        target: "native_preview",
                        requested_source_ms = target_ms,
                        "video.stream-read-timeout",
                    );
                    break None;
                }
            }
        };

        match served {
            Some(frame) => {
                self.memoize(frame_idx, frame.clone());
                Ok(frame)
            }
            None => {
                // Dead or stalled stream: park it (reopens lazily on the next
                // request) and serve this frame through single-frame decode.
                // A fallback failure returns Err — never a fabricated frame.
                {
                    let mut state = self.state.lock().unwrap();
                    if let StreamState::Live(stream) = &mut *state {
                        Self::kill_stream(stream);
                    }
                    *state = StreamState::Idle;
                }
                let frame = self.single_frame_fallback(target_ms)?;
                self.memoize(frame_idx, frame.clone());
                Ok(frame)
            }
        }
    }
}

impl Drop for StreamingVideoProvider {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            if let StreamState::Live(stream) = &mut *state {
                Self::kill_stream(stream);
            }
        }
    }
}
