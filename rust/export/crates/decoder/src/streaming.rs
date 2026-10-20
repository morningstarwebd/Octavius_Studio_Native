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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::{Context, Result};
use tracing::{debug, info, warn};

use super::{
    find_ffmpeg, is_tail_zone, kill_child_tree, probe_video_sync_with_timeout, FrameProvider,
    VideoFrame, VideoProvider, FFMPEG_DECODE_TIMEOUT, FFMPEG_PROBE_TIMEOUT,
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

/// No-arrival cutoff inside the wait episode: when the live child pushes no
/// frame at all for this long, it is stalled (not slow) — a healthy local
/// spawn produces its first frame in well under a second, and a flowing
/// stream pushes constantly even while the waiter discards stale fronts.
/// Kill + single-frame fallback instead of parking the full 5 s. The outer
/// `STREAM_READ_TIMEOUT` still bounds slow-but-moving streams; this only
/// short-circuits the silent child (the 5.3 s mid-clip freeze signature).
const NO_ARRIVAL_CUTOFF: Duration = Duration::from_millis(600);

/// Wait granularity while watching for arrivals: the waiter parks in slices
/// of at most this long so the no-arrival cutoff is checked promptly. A
/// single 5 s park would defer the cutoff to the outer deadline and defeat
/// it; spurious wakeups at this cadence are a handful of condvar rounds per
/// request.
const ARRIVAL_CHECK_SLICE: Duration = Duration::from_millis(250);

/// Wait-episode bound for requests inside the source-boundary dead-zone
/// (last ~7 frames of the container duration). There the video stream may
/// already be exhausted while the container claims more media, and a child
/// can stall without frames or EOF. 800 ms still covers any healthy local
/// seek many times over; on expiry the single-frame fallback (with
/// hold-last-frame step-back) takes over instead of blocking preview work
/// for the full 5 s.
const DEAD_ZONE_READ_TIMEOUT: Duration = Duration::from_millis(800);

/// One-shot switch for per-`get_frame` stall diagnosis. Off by default:
/// production pays a single atomic load per call and nothing else. The
/// harness enables it around reproduction runs and drains the records after.
static DIAGNOSE_STREAM: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Enable or disable streaming stall diagnosis (measurement only).
pub fn set_stream_diagnosis(on: bool) {
    DIAGNOSE_STREAM.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether streaming stall diagnosis is currently armed.
///
/// Read by the shell so a snapshot can say "the decode counters are zero
/// because diagnosis is off" instead of letting a zero be misread as "decode is
/// healthy".
pub fn streaming_diagnosis_enabled() -> bool {
    DIAGNOSE_STREAM.load(std::sync::atomic::Ordering::Relaxed)
}

/// Per-`get_frame` stall record: which phase consumed the wall time.
/// Diagnostic only — pushed solely while diagnosis is enabled, ring-capped so
/// a long reproduction run cannot grow memory.
#[derive(Debug, Clone)]
pub struct StreamOpRecord {
    /// Caller-requested timestamp.
    pub requested_ms: f64,
    /// EOF-clamped timestamp actually served.
    pub target_ms: f64,
    /// Memoize-cache frame index.
    pub frame_idx: i64,
    /// Served from the memoize cache (no stream interaction).
    pub cache_hit: bool,
    /// Live child covered the request (no kill/respawn).
    pub covered: bool,
    /// Child restarts before/after this call.
    pub restarts_before: u64,
    pub restarts_after: u64,
    /// Prefetch buffer length when the call arrived.
    pub buf_len_at_entry: usize,
    /// Prefetched frames discarded as older than the request.
    pub discarded: u64,
    /// `kill_child_tree` wall time (0 when no kill).
    pub kill_us: u64,
    /// `spawn_stream` wall time, including reader-thread startup (0 when none).
    pub spawn_us: u64,
    /// Total time parked in the buffer-wait loop.
    pub wait_us: u64,
    /// Wait-loop iterations (each parks up to `STREAM_READ_TIMEOUT`).
    pub wait_rounds: u32,
    /// A wait round exhausted `STREAM_READ_TIMEOUT`.
    pub timed_out: bool,
    /// The child pushed nothing for `NO_ARRIVAL_CUTOFF` mid-wait (stalled,
    /// not slow): killed early instead of parking the full timeout.
    pub stalled: bool,
    /// The stream was observed dead while waiting.
    pub dead_seen: bool,
    /// Served through the single-frame fallback path.
    pub fallback: bool,
    /// Served through the known-dead-tail short-circuit below (no child was
    /// spawned, no wait episode ran — the memo already proved the region).
    /// Counted separately from `fallback` so diagnosis can tell "stream
    /// repositioned" apart from "dead region skipped outright".
    pub tail_skip: bool,
    /// Fallback wall time (0 when none).
    pub fallback_us: u64,
    /// PTS handed to the renderer (None on error).
    pub served_pts_ms: Option<f64>,
    /// Whole-`get_frame` wall time.
    pub total_us: u64,
    /// Whether the call succeeded.
    pub ok: bool,
    /// Correlated live tick (`FrameProvider::note_live_tick`) at call time:
    /// which render-loop tick this request belongs to. Zero for stills and
    /// tests that never noted a tick.
    pub live_tick: u64,
}

/// Ring capacity for stall records; oldest evicted first.
const OP_RECORD_CAP: usize = 1024;

/// Reader/writer state for one live child, shared with its reader thread.
struct Shared {
    buf: Mutex<VecDeque<VideoFrame>>,
    cvar: Condvar,
    shutdown: Mutex<bool>,
    dead: Mutex<bool>,
    /// PTS the stream assigns to the next pushed frame.
    next_pts_ms: Mutex<f64>,
    /// Frames pushed by the reader since spawn. The waiter's no-arrival
    /// cutoff keys off this (not the buffer length, which also moves when
    /// the waiter itself discards stale fronts): only a child producing
    /// nothing counts as stalled.
    pushed: Mutex<u64>,
    /// PTS of the last frame handed to (or discarded for) the renderer.
    /// Lives here — not on `Stream` — so the wait episode and the peek path
    /// can read/update it from the shared handle WITHOUT holding the
    /// provider-level `state` lock (which must never be held across a slow
    /// operation, or the live peek blocks on whoever holds it).
    /// Initialized to `seek − one frame` so the first request is sequential.
    last_served_ms: Mutex<f64>,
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
    /// Serializes slow stream-pool reconfiguration while keeping the state
    /// mutex free during process spawn/teardown and live peeks.
    ensure_lock: Mutex<()>,
    /// Diagnostic: how often the child was (re)spawned. Exposed for tests.
    restarts: AtomicU64,
    /// Non-blocking peek outcomes (`try_get_frame`): hits served a frame,
    /// misses held. Exposed for tests and playback-cadence diagnosis.
    try_hits: AtomicU64,
    try_misses: AtomicU64,
    /// Correlated live-tick identifier (see `FrameProvider::note_live_tick`):
    /// the render worker's per-tick counter, stored once per tick so every
    /// log and stall record from this provider carries the same tick the
    /// worker, graph, and Media node log. Zero when no live tick was noted.
    live_tick: AtomicU64,
    /// Diagnostic: per-call stall records (populated only while
    /// `set_stream_diagnosis(true)`; ring-capped at `OP_RECORD_CAP`).
    ops: Mutex<std::collections::VecDeque<StreamOpRecord>>,
    /// Cumulative fold of every stall record seen while diagnosis was enabled.
    ///
    /// Separate from `ops` because the ring is DRAINED by
    /// `take_stream_op_records`, while this is the lifetime total a throughput
    /// verdict needs: "the child respawned 1,240 times" is the answer, and it
    /// must survive a drain.
    stalls: Mutex<crate::DecodeStallSummary>,
    /// Current render generation's cancellation flag (weak: the worker owns
    /// it). While set, the buffer-wait episode aborts immediately instead of
    /// parking up to `STREAM_READ_TIMEOUT` plus a fallback decode for a frame
    /// nobody will display. Installed/cleared per render call via
    /// [`FrameProvider::set_cancel_flag`]; `None` (the default) waits normally.
    cancel_flag: Mutex<Option<Weak<AtomicBool>>>,
    /// Known-dead source tail: the lowest source timestamp at/above which the
    /// 3-attempt ladder already failed and hold-last-frame rescued (set only
    /// for rescues inside the source-boundary dead-zone — a mid-clip
    /// transient must retry the true target next time, never memorize a lie).
    /// Requests at/above it step back one frame BEFORE the ladder, so a
    /// repeated tail request (loop replay, scrub) pays one direct decode
    /// instead of three guaranteed failures.
    dead_tail_from_ms: Mutex<Option<f64>>,
    /// Persistent single-frame fallback decoder (built from the probe this
    /// stream already did — construction spawns nothing). Shared across calls
    /// so the end-of-stream floor and the held final frame survive between
    /// tail ticks: a fresh fallback per call discarded that memoization and
    /// re-ran the full recovery ladder for EVERY frame past the last
    /// decodable timestamp (the 647.9 ms transition frame in the 15 Oct
    /// capture).
    ///
    /// Wrapped in `Arc` so the live peek path can clone the handle under a
    /// microsecond lock and query the EOS memo OUTSIDE it: the slot lock is
    /// held across whole fallback decodes (serializing same-asset rescues),
    /// and a peek that waited on it would block on a multi-second decode.
    fallback: Mutex<Option<Arc<VideoProvider>>>,
    /// How often a request was DEFERRED because the live-window pool was
    /// full. Exposed for tests and for the capacity diagnosis: a non-zero
    /// count says the project asked for more concurrent source windows than
    /// one cursor can serve, and the answer was a typed deferral rather than
    /// a silent eviction of somebody else's cursor.
    capacity_deferrals: AtomicU64,
}

enum StreamState {
    Idle,
    Live(Vec<Stream>),
}

/// A transition may have two clip instances backed by the same source but
/// positioned at unrelated source times. One sequential FFmpeg cursor cannot
/// serve both; retain a cursor per visible side and recycle stale windows.
const MAX_LIVE_STREAMS: usize = 2;

/// The stable prefix of the typed capacity error.
///
/// A caller can recognise the outcome by this prefix without matching the
/// whole message, and the message never changes meaning: the request was
/// DEFERRED because every live window slot is taken. It was not served from
/// the wrong timestamp, and no cursor was evicted to make room.
pub const CAPACITY_EXHAUSTED: &str = "decoder-cursor-capacity-exhausted";

/// Acquire the stream-state lock, RECORDING poison evidence without changing
/// the existing lock semantics.
///
/// # Why this exists
///
/// `state` is taken by the live render peek, the blocking `get_frame`, AND
/// the warmer's `prime_for`. A panic while any of them holds the mutex
/// poisons it, and every later `state.lock().unwrap()` then panics too —
/// silently killing the render loop and the warmer together, with no further
/// output.
///
/// # Semantics preserved
///
/// This does NOT recover a poisoned lock and does NOT change what happens
/// next: the `.unwrap()` still runs and still panics. All it adds is one
/// `ERROR` line naming the exact operation that hit the poison, so the
/// originating operation is identifiable instead of inferred.
fn lock_state<'a>(
    lock: &'a std::sync::Mutex<StreamState>,
    at: &str,
) -> std::sync::MutexGuard<'a, StreamState> {
    // `is_poisoned` is a non-locking query, so this adds evidence without
    // changing what the `.unwrap()` below does or panics with.
    if lock.is_poisoned() {
        tracing::error!(
            target: "native_preview",
            provider = "StreamingVideoProvider",
            operation = at,
            "[NATIVE-PREVIEW][DIAG] poisoned stream-state lock at {at}; \
             an earlier panic held this mutex. Propagating unchanged.",
        );
    }
    lock.lock().unwrap()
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
            ensure_lock: Mutex::new(()),
            restarts: AtomicU64::new(0),
            try_hits: AtomicU64::new(0),
            try_misses: AtomicU64::new(0),
            live_tick: AtomicU64::new(0),
            ops: Mutex::new(std::collections::VecDeque::new()),
            stalls: Mutex::new(crate::DecodeStallSummary::default()),
            cancel_flag: Mutex::new(None),
            dead_tail_from_ms: Mutex::new(None),
            fallback: Mutex::new(None),
            capacity_deferrals: AtomicU64::new(0),
        })
    }

    /// Drain and clear the stall records collected while diagnosis was on.
    pub fn take_stream_op_records(&self) -> Vec<StreamOpRecord> {
        self.ops.lock().unwrap().drain(..).collect()
    }

    /// True when the installed render-generation flag (if any) has been set:
    /// the worker already targets a newer frame, so a parked wait must abort
    /// instead of consuming its timeout. A dead weak reference (flag dropped)
    /// or no flag means "wait normally".
    fn cancel_requested(&self) -> bool {
        self.cancel_flag
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .and_then(|weak| weak.upgrade())
            .is_some_and(|flag| flag.load(Ordering::Acquire))
    }

    /// Lifetime stall totals, independent of the drainable record ring.
    pub fn stall_summary(&self) -> crate::DecodeStallSummary {
        *self.stalls.lock().unwrap()
    }

    /// Store one stall record, evicting the oldest past the ring cap.
    /// Callers gate on the diagnosis flag; this never runs in production.
    fn push_op_record(&self, rec: StreamOpRecord) {
        {
            let mut ops = self.ops.lock().unwrap();
            if ops.len() >= OP_RECORD_CAP {
                ops.pop_front();
            }
            ops.push_back(rec.clone());
        }
        // Fold into the lifetime totals on the same path, so a drained ring
        // never loses the only copy of the evidence.
        let mut stalls = self.stalls.lock().unwrap();
        stalls.calls += 1;
        if rec.tail_skip {
            stalls.tail_skips += 1;
        } else if rec.cache_hit {
            stalls.cache_hits += 1;
        } else if rec.covered {
            stalls.covered += 1;
        } else {
            stalls.respawns += 1;
        }
        if rec.timed_out {
            stalls.timeouts += 1;
        }
        if rec.stalled {
            stalls.stall_cutoffs += 1;
        }
        if rec.fallback {
            stalls.fallbacks += 1;
        }
        stalls.kill_us += rec.kill_us;
        stalls.spawn_us += rec.spawn_us;
        stalls.wait_us += rec.wait_us;
        if rec.total_us > stalls.max_total_us {
            stalls.max_total_us = rec.total_us;
        }
    }

    /// How often the ffmpeg child was (re)spawned. Diagnostic/test counter:
    /// sequential playback must not increase it, seeks must increase it by one
    /// per large jump.
    pub fn stream_restarts(&self) -> u64 {
        self.restarts.load(Ordering::Relaxed)
    }

    /// Non-blocking peek outcomes since construction: `(hits, misses)`.
    /// A healthy playing stream shows hits climbing and misses only around
    /// seeks and stream (re)opens; misses climbing every tick means the
    /// decoder cannot keep up and the renderer is holding frames.
    pub fn try_peek_stats(&self) -> (u64, u64) {
        (
            self.try_hits.load(Ordering::Relaxed),
            self.try_misses.load(Ordering::Relaxed),
        )
    }

    /// How many live source windows this cursor currently holds.
    ///
    /// One cursor can hold more than one window when a transition's two sides
    /// map to distant timestamps in the same source. The count is the
    /// capacity that [`Self::capacity_deferrals`] measures against.
    pub fn live_window_count(&self) -> usize {
        match &*lock_state(&self.state, "live_window_count") {
            StreamState::Live(streams) => streams.len(),
            StreamState::Idle => 0,
        }
    }

    /// How many requests were DEFERRED because the live-window pool was full.
    ///
    /// A non-zero count is the capacity diagnosis: the project asked for more
    /// concurrent source windows than one cursor can serve. The answer was a
    /// typed deferral — never an eviction of a cursor another consumer may
    /// still be reading, and never a frame from the wrong timestamp.
    pub fn capacity_deferrals(&self) -> u64 {
        self.capacity_deferrals.load(Ordering::Relaxed)
    }

    /// Open (or reuse) the live source window for `time_ms`.
    ///
    /// Returns the typed capacity error ([`CAPACITY_EXHAUSTED`]) when every
    /// live-window slot is already taken. The caller can recognise the
    /// outcome by the error's prefix — the request was DEFERRED, not served
    /// from the wrong timestamp, and no cursor was evicted to make room.
    ///
    /// This is the same path the background warmer takes; it is public so the
    /// capacity contract can be asserted directly rather than inferred from a
    /// log line.
    pub fn ensure_source_window(&self, time_ms: f64) -> Result<()> {
        self.ensure_live_shared(time_ms, self.frame_duration_ms(), true, true)
            .map(|_| ())
    }

    /// Exactly one round of the `get_frame` wait loop — discard stale fronts,
    /// serve an in-tolerance front — with no waiting, no fallback decode, no
    /// spawn, no kill, and no join. The `state` lock is held only to clone
    /// the live child's shared handle (microseconds); every slow operation
    /// (child spawn/teardown, EOS discovery) belongs to [`Self::prime_for`]
    /// on the background warmer thread. A peek that spawned or killed inline
    /// measured hundreds of milliseconds of "decode" on the live render
    /// thread — the 1,122.5 ms live overrun in the Oct log.
    ///
    /// Opening or repositioning the child is FORBIDDEN here. An uncovered,
    /// dead, or absent child reports a miss so the caller holds its last
    /// frame; the warmer's prime pass (fed by the same warm queue every live
    /// tick) performs the kill/spawn off-loop.
    fn try_peek_frame(&self, time_ms: f64) -> Option<VideoFrame> {
        let tick = self.live_tick.load(Ordering::Relaxed);
        let frame_idx = self.frame_index(time_ms);
        if let Some(hit) = self.cache.lock().unwrap().get(&frame_idx).cloned() {
            self.try_hits.fetch_add(1, Ordering::Relaxed);
            return Some(hit);
        }
        let frame_duration_ms = self.frame_duration_ms();
        let target_ms = self.clamp_target(time_ms);
        // Proven dead tail: never spawn, reposition, or wait here. Serve the
        // held final frame when the persistent fallback already memoized it;
        // otherwise miss so the caller holds its last frame (the blocking
        // path resolves through the step-back fallback). Either way this tick
        // costs no child and no decode — without this, every tail tick past
        // coverage killed a healthy stream and spawned a dead child.
        //
        // The fallback handle is cloned under a microsecond lock and queried
        // OUTSIDE it: the slot lock is held across whole fallback decodes by
        // `single_frame_fallback` (serializing same-asset rescues), and a
        // peek parked on it would block on a multi-second decode.
        if self.tail_wait_skippable(target_ms) {
            let fallback = self
                .fallback
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
            return match fallback.and_then(|provider| provider.eos_cached(target_ms)) {
                Some(frame) => {
                    self.memoize(frame_idx, frame.clone());
                    self.try_hits.fetch_add(1, Ordering::Relaxed);
                    Some(frame)
                }
                None => {
                    self.try_misses.fetch_add(1, Ordering::Relaxed);
                    debug!(
                        target: "native_preview",
                        live_tick = tick,
                        requested_source_ms = time_ms,
                        target_ms = target_ms,
                        "video.peek-miss reason=dead-tail-unmemoized",
                    );
                    None
                }
            };
        }
        // Clone the live handle under a short lock, then work on the clone
        // with NO provider-level lock held. Uncovered/dead/absent children
        // are the warmer's job (prime), never this tick's.
        let shared = {
            let state = lock_state(&self.state, "try_get_frame.peek");
            match &*state {
                StreamState::Live(streams) => streams.iter().find_map(|stream| {
                    (!*stream.shared.dead.lock().unwrap()
                        && Self::shared_covers(&stream.shared, target_ms, frame_duration_ms))
                    .then(|| Arc::clone(&stream.shared))
                }),
                StreamState::Idle => None,
            }
        };
        let Some(shared) = shared else {
            self.try_misses.fetch_add(1, Ordering::Relaxed);
            debug!(
                target: "native_preview",
                live_tick = tick,
                requested_source_ms = time_ms,
                target_ms = target_ms,
                "video.peek-miss reason=stream-not-covering",
            );
            return None;
        };
        let tol = frame_duration_ms * 0.5;
        let mut buf = shared.buf.lock().unwrap();
        // Drop-late at the source: fronts older than the request are already
        // late and must never be presented — discard exactly like the wait
        // loop's first round, then serve an in-tolerance front or miss.
        // Cheap (pointer moves under one short lock); the reader is woken so
        // freed slots keep it producing toward the target.
        let mut freed = false;
        while buf.front().is_some_and(|f| f.pts_ms < target_ms - tol) {
            if let Some(old) = buf.pop_front() {
                *shared.last_served_ms.lock().unwrap() = old.pts_ms;
                freed = true;
            }
        }
        if freed {
            shared.cvar.notify_one();
        }
        let hit = match buf.front() {
            Some(front) if (front.pts_ms - target_ms).abs() <= tol => {
                let hit = buf.pop_front().expect("front checked");
                *shared.last_served_ms.lock().unwrap() = hit.pts_ms;
                shared.cvar.notify_one();
                Some(hit)
            }
            _ => None,
        };
        drop(buf);
        match hit {
            Some(frame) => {
                self.memoize(frame_idx, frame.clone());
                self.try_hits.fetch_add(1, Ordering::Relaxed);
                Some(frame)
            }
            None => {
                self.try_misses.fetch_add(1, Ordering::Relaxed);
                debug!(
                    target: "native_preview",
                    live_tick = tick,
                    requested_source_ms = time_ms,
                    target_ms = target_ms,
                    "video.peek-miss reason=buffer-empty",
                );
                None
            }
        }
    }

    /// Ensure a live child covers `target_ms`, performing kill/spawn work
    /// OUTSIDE the provider-level lock and swapping under it. Used by the
    /// blocking path (`get_frame`) and the background primer
    /// (`prime_for`) — never by the live peek. Returns the shared handle the
    /// caller then works on lock-free, plus (covered, kill_us, spawn_us) for
    /// the stall record.
    ///
    /// `replace_dead`: the primer passes true (recovering a dead child is
    /// its job); `get_frame` passes false so a dead child keeps serving its
    /// buffered frames first and falls back exactly like before — an eager
    /// respawn here would restart the child at every tail tick (the
    /// sequential-playback single-child contract) and re-run EOF discovery
    /// per frame.
    fn ensure_live_shared(
        &self,
        target_ms: f64,
        frame_duration_ms: f64,
        replace_dead: bool,
        allow_concurrent_windows: bool,
    ) -> Result<(Arc<Shared>, bool, u64, u64)> {
        let _ensure = self.ensure_lock.lock().unwrap_or_else(|p| p.into_inner());
        // Fast path: clone the handle and go. A covering child qualifies,
        // as does a dead one with the request at/after the last served
        // frame when the caller has no replacement duty: the wait episode
        // drains the remaining buffer, observes `dead`, and falls back —
        // an eager respawn here would restart the child at every tail tick
        // (EOF churn: the sequential-playback single-child contract).
        // Genuine repositions fall through to the replace path below: an
        // uncovered live child (a seek), a dead child under the primer, and
        // a backward seek over a dead child (target behind last served).
        {
            let state = lock_state(&self.state, "ensure_live_shared.fast-path");
            if let StreamState::Live(streams) = &*state {
                if let Some(stream) = streams.iter().find(|stream| {
                    let dead = *stream.shared.dead.lock().unwrap();
                    let served = *stream.shared.last_served_ms.lock().unwrap();
                    let diff = target_ms - served;
                    let covers = diff >= -frame_duration_ms * 1.5
                        && diff <= frame_duration_ms * FORWARD_DISCARD_MAX_FRAMES as f64;
                    (covers && (!dead || !replace_dead))
                        || (dead
                            && !replace_dead
                            && target_ms >= served - frame_duration_ms * 1.5)
                }) {
                    return Ok((Arc::clone(&stream.shared), true, 0, 0));
                }
            }
        }
        // The live primer may keep a second stream for the two sides of a
        // transition that map to distant timestamps in the same source. The
        // blocking random-access path retains the original single-cursor
        // behavior: each uncovered seek replaces the child, preserving its
        // exact seek/PTS semantics.
        //
        // CAPACITY EXHAUSTION IS EXPLICIT. When the pool is full, the request
        // is DEFERRED with a typed error — never served by evicting a cursor
        // that another consumer may still be reading.
        //
        // The old behaviour killed the "furthest" stream and spawned a new
        // one in its place. That is a silent eviction of a resource whose
        // owner is not known to this provider: the stream that was killed may
        // be the one the render is currently reading, and the next frame of
        // that clip pays a full respawn. Deferring is honest — the request
        // simply is not warmed, and the render path opens the window it needs
        // on its own terms.
        //
        // What this can NEVER do is publish a frame from the wrong source
        // timestamp: `try_peek_frame` only serves a stream whose buffered
        // range COVERS the requested timestamp, and the blocking path
        // replaces its cursor rather than serving a stale frame.
        let old = {
            let mut state = lock_state(&self.state, "ensure_live_shared.slow-path");
            match &mut *state {
                StreamState::Live(streams)
                    if allow_concurrent_windows && streams.len() < MAX_LIVE_STREAMS => None,
                StreamState::Live(streams) if allow_concurrent_windows => {
                    let open = streams.len();
                    drop(state);
                    self.capacity_deferrals.fetch_add(1, Ordering::Relaxed);
                    return Err(anyhow::anyhow!(
                        "{CAPACITY_EXHAUSTED}: {open} live source windows are already open \
                         (max {MAX_LIVE_STREAMS}); the request for {target_ms} ms is DEFERRED, \
                         not served by evicting a cursor another consumer may still be reading",
                    ));
                }
                StreamState::Live(_) => match std::mem::replace(&mut *state, StreamState::Idle) {
                    StreamState::Live(streams) => Some(streams),
                    StreamState::Idle => None,
                },
                StreamState::Idle => None,
            }
        };
        let mut kill_us = 0u64;
        if let Some(mut stream_or_streams) = old {
            let kill_t0 = std::time::Instant::now();
            for stream in &mut stream_or_streams {
                Self::kill_stream(stream);
            }
            kill_us = kill_t0.elapsed().as_micros() as u64;
        }
        let spawn_t0 = std::time::Instant::now();
        let stream = self.spawn_stream(target_ms)?;
        let spawn_us = spawn_t0.elapsed().as_micros() as u64;
        let shared = Arc::clone(&stream.shared);
        {
            let mut state = lock_state(&self.state, "ensure_live_shared.install");
            match &mut *state {
                StreamState::Idle => *state = StreamState::Live(vec![stream]),
                StreamState::Live(streams) => streams.push(stream),
            }
        }
        debug!(
            target: "native_preview",
            live_tick = self.live_tick.load(Ordering::Relaxed),
            target_ms = target_ms,
            kill_us = kill_us,
            spawn_us = spawn_us,
            restarts = self.stream_restarts(),
            "video.stream-ensure",
        );
        Ok((shared, false, kill_us, spawn_us))
    }

    /// Park the live child (if any): take it out under a short lock, tear it
    /// down with no lock held. Used when a wait is superseded or falls back
    /// so the next request reopens lazily instead of inheriting a dead child
    /// — without ever parking a lock-holder on thread joins.
    fn park_stream(&self) {
        let _ensure = self.ensure_lock.lock().unwrap_or_else(|p| p.into_inner());
        let old = {
            let mut state = lock_state(&self.state, "park_stream");
            match std::mem::replace(&mut *state, StreamState::Idle) {
                StreamState::Live(streams) => Some(streams),
                StreamState::Idle => None,
            }
        };
        if let Some(mut streams) = old {
            for stream in &mut streams {
                Self::kill_stream(stream);
            }
        }
    }

    /// Background priming for the live path (see
    /// [`FrameProvider::prime_for`]): runs on the warmer thread, which owns
    /// no frame budget. Two cases:
    ///
    /// * Dead tail: run end-of-stream discovery NOW and memoize the held
    ///   frame under the requested index, so the live peek serves it as a
    ///   cache HIT instead of missing every tail tick. Skips silently when
    ///   the index is already memoized (one discovery per index, not one per
    ///   warmer drain).
    /// * Live stream: ensure a covering child WITHOUT consuming anything —
    ///   no buffer pops, no drop-late, no waits. The reader fills the buffer
    ///   on its own; the live tick consumes in order.
    fn prime_for_stream(&self, time_ms: f64) {
        let tick = self.live_tick.load(Ordering::Relaxed);
        let target_ms = self.clamp_target(time_ms);
        let frame_idx = self.frame_index(time_ms);
        // Memo-availability short-circuit: the live peek serves a cached
        // frame WITHOUT touching the shared child, so priming for one is pure
        // wasted work. Critically, when two clips share one provider across a
        // transition, the outgoing side clamps to a constant source time: once
        // its frame is memoized, re-priming it would drag the single shared
        // child back to the outgoing position every warmer drain, then the
        // incoming request drags it forward again — an endless ping-pong that
        // starves both. Skipping cached frames leaves the child tracking only
        // the side that actually advances.
        if self.cache.lock().unwrap().contains_key(&frame_idx) {
            return;
        }
        // Dead tails go through EOS discovery even before the memo exists:
        // a dead child in the tail zone would otherwise respawn a doomed
        // ffmpeg on every warmer drain (EOF churn off-loop instead of
        // on-loop — still churn). The fallback memoizes the held frame, the
        // dead-tail floor gets noted, and later ticks serve peek HITS.
        let dead_child = {
            let state = lock_state(&self.state, "prime_for.dead-child");
            matches!(&*state, StreamState::Live(streams)
                if streams.iter().any(|stream| *stream.shared.dead.lock().unwrap()))
        };
        if self.tail_wait_skippable(target_ms)
            || (dead_child && is_tail_zone(target_ms, self.duration_ms, self.fps))
        {
            if self.cache.lock().unwrap().contains_key(&frame_idx) {
                return;
            }
            let prime_t0 = std::time::Instant::now();
            match self.single_frame_fallback(target_ms) {
                Ok(frame) => {
                    if frame.pts_ms < target_ms - self.frame_duration_ms() * 0.5
                        && target_ms >= self.duration_ms - self.frame_duration_ms() * 7.0
                    {
                        self.note_dead_tail(frame.pts_ms);
                    }
                    self.memoize(frame_idx, frame.clone());
                    info!(
                        target: "native_preview",
                        live_tick = tick,
                        requested_source_ms = time_ms,
                        target_ms = target_ms,
                        served_pts_ms = frame.pts_ms,
                        prime_us = prime_t0.elapsed().as_micros() as u64,
                        "video.prime-tail-memoized",
                    );
                }
                Err(e) => {
                    debug!(
                        target: "native_preview",
                        live_tick = tick,
                        requested_source_ms = time_ms,
                        target_ms = target_ms,
                        error = format!("{e:#}"),
                        "video.prime-tail-failed",
                    );
                }
            }
            return;
        }
        let frame_duration_ms = self.frame_duration_ms();
        let covered = {
            let state = lock_state(&self.state, "prime_for.covered");
            matches!(&*state, StreamState::Live(streams)
                if streams.iter().any(|stream| !*stream.shared.dead.lock().unwrap()
                    && Self::shared_covers(&stream.shared, target_ms, frame_duration_ms)))
        };
        if covered {
            return;
        }
        let prime_t0 = std::time::Instant::now();
        match self.ensure_source_window(target_ms) {
            Ok(_) => {
                info!(
                    target: "native_preview",
                    live_tick = tick,
                    requested_source_ms = time_ms,
                    target_ms = target_ms,
                    prime_us = prime_t0.elapsed().as_micros() as u64,
                    restarts = self.stream_restarts(),
                    "video.prime-stream-ready",
                );
            }
            Err(e) => {
                warn!(
                    target: "native_preview",
                    live_tick = tick,
                    requested_source_ms = time_ms,
                    target_ms = target_ms,
                    error = format!("{e:#}"),
                    "video.prime-stream-failed",
                );
            }
        }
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
    /// Coverage from the shared handle alone (no `state` lock needed): the
    /// peek path and the primer use this after cloning the `Arc`, so neither
    /// ever holds the provider-level lock across anything slow.
    fn shared_covers(shared: &Shared, target_ms: f64, frame_duration_ms: f64) -> bool {
        let served = *shared.last_served_ms.lock().unwrap();
        let diff = target_ms - served;
        diff >= -frame_duration_ms * 1.5
            && diff <= frame_duration_ms * FORWARD_DISCARD_MAX_FRAMES as f64
    }

    /// Stall predicate for the wait episode: the child pushed nothing since
    /// `last_progress`. Pure so the cutoff wiring is unit-testable without
    /// spawning ffmpeg.
    fn arrival_stalled(last_progress: std::time::Instant, now: std::time::Instant) -> bool {
        now.duration_since(last_progress) > NO_ARRIVAL_CUTOFF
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
            pushed: Mutex::new(0),
            last_served_ms: Mutex::new(seek_ms - frame_duration_ms),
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

    /// Known-dead tail read: the lowest source timestamp at/above which the
    /// ladder already failed outright (see `note_dead_tail`).
    fn dead_tail_from(&self) -> Option<f64> {
        *self
            .dead_tail_from_ms
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Remember a genuinely dead tail: `rescued_pts_ms` is the older frame
    /// hold-last-frame fell back to, so the tail dies just after it. Folds
    /// with `min` — tails only shrink as more evidence arrives, never grow
    /// back over a transient.
    fn note_dead_tail(&self, rescued_pts_ms: f64) {
        let floor = rescued_pts_ms + self.frame_duration_ms();
        let mut slot = self
            .dead_tail_from_ms
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *slot = Some(slot.map_or(floor, |prev| prev.min(floor)));
    }

    /// Fallback target for a request the dead tail already covers: one frame
    /// earlier, where a real frame exists. Pure so the step-back is testable
    /// without spawning ffmpeg.
    fn dead_tail_step_back(&self, target_ms: f64) -> f64 {
        (target_ms - self.frame_duration_ms()).max(0.0)
    }

    /// Pure gate for the known-dead short-circuit in `get_frame`: a request
    /// at/above the memoized dead-tail floor skips the spawn+wait episode.
    /// Testable without media.
    fn tail_wait_skippable(&self, target_ms: f64) -> bool {
        self.dead_tail_from()
            .is_some_and(|dead_from| target_ms >= dead_from)
    }

    /// Random-access fallback through the proven single-frame path (same
    /// module tree, so `VideoProvider`'s private decode is directly reusable —
    /// no logic duplicated). Failure surfaces as `Err`: the renderer then
    /// reports the clip skipped instead of painting a fabricated frame.
    ///
    /// The fallback decoder is PERSISTENT (built once from this stream's own
    /// probe, reused across calls): its end-of-stream floor and held final
    /// frame survive between tail ticks, so only the first request past the
    /// last decodable frame pays for discovery and every later one serves the
    /// cached final frame with zero spawns.
    fn single_frame_fallback(&self, target_ms: f64) -> Result<VideoFrame> {
        // Known-dead tail: skip the 3-attempt ladder (every rung is a
        // guaranteed zero-byte spawn at a timestamp with no frame) and decode
        // one frame earlier directly. The served PTS names the older frame —
        // the same approximation hold-last-frame already returns, and the
        // caller memoizes it under the requested index exactly as before.
        let eff_target = match self.dead_tail_from() {
            Some(dead_from) if target_ms >= dead_from => {
                let stepped = self.dead_tail_step_back(target_ms);
                debug!(
                    target: "native_preview",
                    requested_source_ms = target_ms,
                    stepped_target_ms = stepped,
                    dead_tail_from_ms = dead_from,
                    "video.tail-known-dead-skipping-ladder",
                );
                stepped
            }
            _ => target_ms,
        };
        let provider = VideoProvider::from_parts(
            self.width,
            self.height,
            self.duration_ms,
            self.fps,
            self.path.clone(),
        );
        // The fallback ladder is part of the same supersede-able wait:
        // forward the installed flag so a mid-fallback supersede aborts
        // between rungs instead of after the whole rescue decode.
        let live = self
            .cancel_flag
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .and_then(|weak| weak.upgrade());
        let outcome = {
            let mut slot = self
                .fallback
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let persistent: &Arc<VideoProvider> =
                slot.get_or_insert_with(|| Arc::new(provider));
            // The slot lock is held across this decode: concurrent fallback
            // decodes for the SAME asset serialize instead of each spawning
            // ffmpeg (thundering herd on one dead tail), while different
            // assets use different providers and never contend. Live peeks
            // never take this lock (they clone the Arc out first), so the
            // serialization cannot stall the render thread.
            persistent.set_cancel_flag(live);
            let outcome =
                persistent.decode_frame_sync_with_timeout(eff_target, FFMPEG_DECODE_TIMEOUT);
            // Never leak this generation's flag into the next render: a stale
            // installed flag would abort an unrelated future decode.
            persistent.set_cancel_flag(None);
            outcome
        };
        outcome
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
                        synthetic: false,
                    });
                    *shared.pushed.lock().unwrap() += 1;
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

    /// The streaming leg's cumulative stall totals, so a caller holding
    /// `Arc<dyn FrameProvider>` can attribute decode cost without a downcast.
    fn stall_summary(&self) -> Option<crate::DecodeStallSummary> {
        Some(self.stall_summary())
    }

    /// Non-blocking peek for the live fast path: buffer peek only, never a
    /// spawn, kill, join, fallback decode, or wait. Dispatches through
    /// `Arc<dyn FrameProvider>` with no downcast.
    fn try_get_frame(&self, time_ms: f64) -> Option<VideoFrame> {
        self.try_peek_frame(time_ms)
    }

    /// Background priming (warmer thread): EOS discovery for dead tails,
    /// stream ensure for live ranges — both strictly non-consuming, so the
    /// primer can never starve the live tick it warms.
    fn prime_for(&self, time_ms: f64) {
        self.prime_for_stream(time_ms);
    }

    /// Store the render worker's per-tick counter for correlated logging.
    fn note_live_tick(&self, tick: u64) {
        self.live_tick.store(tick, Ordering::Relaxed);
    }

    /// Install (or clear) the render generation's cancellation flag; the
    /// buffer-wait episode in `get_frame` observes it every round.
    fn set_cancel_flag(&self, cancel: Option<Arc<AtomicBool>>) {
        *self
            .cancel_flag
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            cancel.map(|flag| Arc::downgrade(&flag));
    }

    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> {
        // Cooperative generation boundary at entry: a superseded request must
        // not even reach the child spawn or wait episode — return the cancel
        // sentinel immediately, mirroring the rung checks inside decode.
        if self.cancel_requested() {
            return Err(crate::preview_cancel_error());
        }
        // total, no control-flow effect). The record is built and stored only
        // while diagnosis is enabled; production pays one atomic load.
        let diagnose = DIAGNOSE_STREAM.load(std::sync::atomic::Ordering::Relaxed);
        let total_t0 = std::time::Instant::now();
        let frame_idx = self.frame_index(time_ms);
        if let Some(hit) = self.cache.lock().unwrap().get(&frame_idx).cloned() {
            if diagnose {
                self.push_op_record(StreamOpRecord {
                    requested_ms: time_ms,
                    target_ms: time_ms,
                    frame_idx,
                    cache_hit: true,
                    covered: true,
                    restarts_before: self.stream_restarts(),
                    restarts_after: self.stream_restarts(),
                    buf_len_at_entry: 0,
                    discarded: 0,
                    kill_us: 0,
                    spawn_us: 0,
                    wait_us: 0,
                    wait_rounds: 0,
                    timed_out: false,
                    stalled: false,
                    dead_seen: false,
                    fallback: false,
                    tail_skip: false,
                    fallback_us: 0,
                    served_pts_ms: Some(hit.pts_ms),
                    total_us: total_t0.elapsed().as_micros() as u64,
                    ok: true,
                    live_tick: self.live_tick.load(Ordering::Relaxed),
                });
            }
            return Ok(hit);
        }
        let frame_duration_ms = self.frame_duration_ms();
        let target_ms = self.clamp_target(time_ms);
        let restarts_before = self.stream_restarts();

        // Known-dead tail short-circuit (transition-tail stall fix): the
        // ladder already proved this region holds no frame and
        // `note_dead_tail` memoized the floor. Spawning a child and waiting
        // out the stall-cutoff/timeout buys nothing but 600–800 ms per fresh
        // frame index — during a transition tail that is EVERY tick — and
        // always ends in the same step-back fallback. Resolve straight
        // through it: no spawn, no wait, one bounded decode.
        if self.tail_wait_skippable(target_ms) {
            let skip_t0 = std::time::Instant::now();
            let outcome = self.single_frame_fallback(target_ms);
            let fallback_us = skip_t0.elapsed().as_micros() as u64;
            let (served_pts_ms, ok, result) = match outcome {
                Ok(frame) => {
                    if frame.pts_ms < target_ms - frame_duration_ms * 0.5
                        && target_ms >= self.duration_ms - frame_duration_ms * 7.0
                    {
                        self.note_dead_tail(frame.pts_ms);
                    }
                    self.memoize(frame_idx, frame.clone());
                    (Some(frame.pts_ms), true, Ok(frame))
                }
                Err(e) => (None, false, Err(e)),
            };
            if diagnose {
                self.push_op_record(StreamOpRecord {
                    requested_ms: time_ms,
                    target_ms,
                    frame_idx,
                    cache_hit: false,
                    covered: false,
                    restarts_before,
                    restarts_after: restarts_before,
                    buf_len_at_entry: 0,
                    discarded: 0,
                    kill_us: 0,
                    spawn_us: 0,
                    wait_us: 0,
                    wait_rounds: 0,
                    timed_out: false,
                    stalled: false,
                    dead_seen: false,
                    fallback: true,
                    tail_skip: true,
                    fallback_us,
                    served_pts_ms,
                    total_us: total_t0.elapsed().as_micros() as u64,
                    ok,
                    live_tick: self.live_tick.load(Ordering::Relaxed),
                });
            }
            return result;
        }

        // Ensure a live child positioned at (or before) the request. The
        // returned shared handle is worked on WITHOUT the provider-level
        // `state` lock from here on: the wait episode below parks on the
        // child's condvar for up to seconds, and any thread holding `state`
        // across that park (the old code did) blocks every live peek on the
        // mutex — the 1,122.5 ms "non-blocking" overrun in the Oct log, where
        // the render thread waited on the warmer's blocking decode.
        let tick = self.live_tick.load(Ordering::Relaxed);
        let (shared, covered, kill_us, spawn_us) =
            self.ensure_live_shared(target_ms, frame_duration_ms, false, false)?;
        let buf_len_at_entry;
        let mut discarded = 0u64;
        let wait_us;
        let mut wait_rounds = 0u32;
        let mut timed_out = false;
        let mut stalled = false;
        let mut dead_seen = false;
        let mut cancelled = false;
        let served = {
            // Dead-zone short timeout (source-boundary fix): within ~7
            // frames of the container end the video stream itself may
            // already be exhausted (container duration > stream end —
            // observed 9.11s vs last packet 9.0757s). A child spawned there
            // can produce nothing — neither frames nor EOF — parking this
            // request for the whole STREAM_READ_TIMEOUT (5 s) before the
            // fallback runs. Bound the wait episode here so the
            // single-frame fallback (which holds the last decodable frame
            // via step-back) takes over promptly. A live stream that
            // already covers the target (sequential tail playback) keeps
            // the full timeout — frames are flowing, nothing is skipped.
            let dead_zone = target_ms >= self.duration_ms - frame_duration_ms * 7.0
                && !covered;
            let read_timeout = if dead_zone {
                debug!(
                    target: "native_preview",
                    live_tick = tick,
                    requested_source_ms = time_ms,
                    target_ms = target_ms,
                    "video.stream-dead-zone-short-timeout",
                );
                DEAD_ZONE_READ_TIMEOUT
            } else {
                STREAM_READ_TIMEOUT
            };
            let tol = frame_duration_ms * 0.5;
            // Buffer level at entry (diagnostic only); stale-frame discarding
            // happens inside the wait loop below, every round.
            buf_len_at_entry = shared.buf.lock().unwrap().len();
            // Wait episode: plain `wait_timeout` (NOT `wait_timeout_while`) so
            // every reader push wakes this loop to discard stale frames and
            // re-check the front. `wait_timeout_while` would keep sleeping
            // through pushes whose frames are all older than the target (its
            // predicate only exits on match/dead) — the exact 5 s deadlock
            // this diagnoses. One deadline bounds the whole episode, matching
            // the old single-shot timeout semantics.
            //
            // NOTE: no provider-level lock is held here (see above). The
            // episode works purely on the cloned shared handle; a concurrent
            // prime may replace the child mid-wait, in which case this
            // waiter observes `dead` and falls back — correct pixels, never
            // a deadlock.
            let wait_t0 = std::time::Instant::now();
            let deadline = wait_t0 + read_timeout;
            // No-arrival cutoff: track reader output (not buffer length, which
            // the discards below also move). A child that pushes nothing for
            // NO_ARRIVAL_CUTOFF is stalled, not slow — kill it and fall back
            // instead of parking the full outer timeout.
            let mut last_pushed = *shared.pushed.lock().unwrap();
            let mut last_progress = wait_t0;
            let mut buf = shared.buf.lock().unwrap();
            let outcome = loop {
                // Discard stale frames EVERY round and wake the reader when
                // slots free up — not just at entry. The reader parks at
                // PREFETCH_CAP; a jump ahead of the prefetch horizon would
                // otherwise leave it parked on stale frames while this loop
                // waits for a PTS that can never arrive (5 s timeout). Per
                // round discarding keeps the reader producing toward the
                // target; only genuinely stalled/dead children still time out.
                let mut freed = false;
                while buf.front().is_some_and(|f| f.pts_ms < target_ms - tol) {
                    if let Some(old) = buf.pop_front() {
                        *shared.last_served_ms.lock().unwrap() = old.pts_ms;
                        discarded += 1;
                        freed = true;
                    }
                }
                if freed {
                    shared.cvar.notify_one();
                }
                if let Some(front) = buf.front() {
                    if (front.pts_ms - target_ms).abs() <= tol {
                        let hit = buf.pop_front().expect("front checked");
                        *shared.last_served_ms.lock().unwrap() = hit.pts_ms;
                        // Wake the reader: one slot freed under backpressure.
                        shared.cvar.notify_one();
                        break Some(hit);
                    }
                }
                if *shared.dead.lock().unwrap() {
                    dead_seen = true;
                    break None;
                }
                // Cooperative generation boundary: the worker superseded this
                // request mid-wait. Abort NOW — no timeout countdown, no
                // fallback decode — so the render thread advances to the
                // newer frame instead of freezing behind a stalled source.
                if self.cancel_requested() {
                    cancelled = true;
                    break None;
                }
                // Stalled child (not slow stream): nothing pushed since the
                // cutoff window opened. Kill + fall back now — the outer
                // deadline stays the bound for streams that ARE moving.
                let pushed_now = *shared.pushed.lock().unwrap();
                if pushed_now != last_pushed {
                    last_pushed = pushed_now;
                    last_progress = std::time::Instant::now();
                } else if Self::arrival_stalled(last_progress, std::time::Instant::now()) {
                    stalled = true;
                    warn!(
                        target: "native_preview",
                        live_tick = tick,
                        requested_source_ms = target_ms,
                        silent_ms = last_progress.elapsed().as_millis() as u64,
                        "video.stream-stall-no-arrival",
                    );
                    break None;
                }
                wait_rounds += 1;
                if std::time::Instant::now() >= deadline {
                    timed_out = true;
                    warn!(
                        target: "native_preview",
                        live_tick = tick,
                        requested_source_ms = target_ms,
                        "video.stream-read-timeout",
                    );
                    break None;
                }
                // Park in slices, not one shot to the deadline: a single 5 s
                // park would defer the cutoff above to the outer deadline and
                // defeat it. The deadline still bounds the whole episode.
                let remaining = deadline - std::time::Instant::now();
                let park = remaining.min(ARRIVAL_CHECK_SLICE);
                let (guard, _) = shared.cvar.wait_timeout(buf, park).unwrap();
                buf = guard;
                // Any wakeup (reader push, shutdown, dead, spurious, or slice
                // expiry) falls through to the discard/match above; the
                // deadline bounds us.
            };
            wait_us = wait_t0.elapsed().as_micros() as u64;
            outcome
        };

        let restarts_after = self.stream_restarts();
        let mut fallback = false;
        let mut fallback_us = 0u64;
        let mut served_pts_ms: Option<f64> = None;
        let mut ok = true;
        let result = match served {
            Some(frame) => {
                self.memoize(frame_idx, frame.clone());
                served_pts_ms = Some(frame.pts_ms);
                Ok(frame)
            }
            None => {
                if cancelled {
                    // Superseded mid-wait: park the (possibly stalled) child
                    // NOW so the newer request reopens lazily instead of
                    // inheriting it — then fail fast with NO fallback decode.
                    // A 15 s single-frame rescue for a frame nobody will
                    // display is exactly the worker freeze this observes.
                    // Canonical sentinel (see `crate::preview_cancel_error`)
                    // so renderers recognize cancellation vs failure.
                    // Parked with no provider lock held (see `park_stream`),
                    // so a concurrent live peek never waits on thread joins.
                    self.park_stream();
                    ok = false;
                    Err(crate::preview_cancel_error())
                } else {
                    // Dead or stalled stream: park it (reopens lazily on the next
                    // request) and serve this frame through single-frame decode.
                    // A fallback failure returns Err — never a fabricated frame.
                    self.park_stream();
                    fallback = true;
                    let fallback_t0 = std::time::Instant::now();
                    let outcome = self.single_frame_fallback(target_ms);
                    fallback_us = fallback_t0.elapsed().as_micros() as u64;
                    match outcome {
                        Ok(frame) => {
                            // Hold-last rescue (served an older frame than
                            // asked): the tail at/above the request is dead.
                            // Memorize it ONLY in the source-boundary
                            // dead-zone — a mid-clip transient must retry the
                            // true target next time, never memorize a lie.
                            // Future tail requests step back BEFORE the
                            // ladder (see `single_frame_fallback`) instead of
                            // re-running three guaranteed failures.
                            if frame.pts_ms < target_ms - frame_duration_ms * 0.5
                                && target_ms >= self.duration_ms - frame_duration_ms * 7.0
                            {
                                self.note_dead_tail(frame.pts_ms);
                            }
                            self.memoize(frame_idx, frame.clone());
                            served_pts_ms = Some(frame.pts_ms);
                            Ok(frame)
                        }
                        Err(e) => {
                            ok = false;
                            Err(e)
                        }
                    }
                }
            }
        };
        if diagnose {
            self.push_op_record(StreamOpRecord {
                requested_ms: time_ms,
                target_ms,
                frame_idx,
                cache_hit: false,
                covered,
                restarts_before,
                restarts_after,
                buf_len_at_entry,
                discarded,
                kill_us,
                spawn_us,
                wait_us,
                wait_rounds,
                timed_out,
                stalled,
                dead_seen,
                fallback,
                tail_skip: false,
                fallback_us,
                served_pts_ms,
                total_us: total_t0.elapsed().as_micros() as u64,
                ok,
                live_tick: tick,
            });
        }
        result
    }
}

impl Drop for StreamingVideoProvider {
    fn drop(&mut self) {
        self.park_stream();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unopened_provider() -> StreamingVideoProvider {
        // No media touched: the cancel mechanism is stream-independent.
        StreamingVideoProvider {
            width: 0,
            height: 0,
            duration_ms: 0.0,
            fps: 0.0,
            path: PathBuf::new(),
            cache: Mutex::new(HashMap::new()),
            cache_size: 0,
            state: Mutex::new(StreamState::Idle),
            ensure_lock: Mutex::new(()),
            restarts: AtomicU64::new(0),
            try_hits: AtomicU64::new(0),
            try_misses: AtomicU64::new(0),
            live_tick: AtomicU64::new(0),
            ops: Mutex::new(std::collections::VecDeque::new()),
            stalls: Mutex::new(crate::DecodeStallSummary::default()),
            cancel_flag: Mutex::new(None),
            dead_tail_from_ms: Mutex::new(None),
            fallback: Mutex::new(None),
            capacity_deferrals: AtomicU64::new(0),
        }
    }

    #[test]
    fn cancel_flag_is_observed_only_while_a_live_flag_is_set() {
        use crate::FrameProvider;

        let provider = unopened_provider();
        // Default: no flag, waits behave normally.
        assert!(!provider.cancel_requested());
        provider.set_cancel_flag(None);
        assert!(!provider.cancel_requested());
        // Installed but unset: the common playing state, no abort.
        let flag = Arc::new(AtomicBool::new(false));
        provider.set_cancel_flag(Some(Arc::clone(&flag)));
        assert!(!provider.cancel_requested());
        // Set: a superseded generation aborts parked waits immediately.
        flag.store(true, Ordering::Release);
        assert!(provider.cancel_requested());
        // Clearing restores normal waits (the still-path protocol).
        provider.set_cancel_flag(None);
        assert!(!provider.cancel_requested());
        // A dropped flag (worker gone) never aborts: weak upgrade fails.
        let dying = Arc::new(AtomicBool::new(true));
        provider.set_cancel_flag(Some(Arc::clone(&dying)));
        drop(dying);
        assert!(!provider.cancel_requested());
    }

    #[test]
    fn arrival_cutoff_fires_only_past_the_silence_window() {
        let now = std::time::Instant::now();
        // Just inside the window: a slow-but-moving spawn, not a stall.
        assert!(!StreamingVideoProvider::arrival_stalled(
            now,
            now + NO_ARRIVAL_CUTOFF - std::time::Duration::from_millis(1)
        ));
        // Past it: the child produced nothing for the whole window.
        assert!(StreamingVideoProvider::arrival_stalled(
            now,
            now + NO_ARRIVAL_CUTOFF + std::time::Duration::from_millis(1)
        ));
    }

    #[test]
    fn dead_tail_memory_folds_to_the_earliest_floor() {
        // fps 0 => 33.333 ms fallback frame duration.
        let provider = unopened_provider();
        assert_eq!(provider.dead_tail_from(), None);
        provider.note_dead_tail(100.0);
        assert!(
            (provider.dead_tail_from().unwrap() - 133.333).abs() < 0.01,
            "floor sits one frame past the rescue, got {:?}",
            provider.dead_tail_from()
        );
        // An earlier rescue shrinks the dead region; a later one must not
        // grow it back over a transient.
        provider.note_dead_tail(90.0);
        assert!((provider.dead_tail_from().unwrap() - 123.333).abs() < 0.01);
        provider.note_dead_tail(200.0);
        assert!(
            (provider.dead_tail_from().unwrap() - 123.333).abs() < 0.01,
            "tails only shrink, got {:?}",
            provider.dead_tail_from()
        );
    }

    #[test]
    fn dead_tail_step_back_subtracts_exactly_one_frame() {
        let provider = unopened_provider();
        assert!((provider.dead_tail_step_back(100.0) - 66.667).abs() < 0.01);
        assert_eq!(provider.dead_tail_step_back(10.0), 0.0, "clamped at zero");
    }

    #[test]
    fn tail_wait_skips_only_at_or_above_the_memoized_floor() {
        let provider = unopened_provider();
        assert!(
            !provider.tail_wait_skippable(500.0),
            "no memo yet: every request waits normally"
        );
        // fps 0 => 33.333 ms frame duration; floor lands at 133.333.
        provider.note_dead_tail(100.0);
        assert!(!provider.tail_wait_skippable(100.0));
        assert!(!provider.tail_wait_skippable(133.0));
        assert!(provider.tail_wait_skippable(134.0));
        assert!(provider.tail_wait_skippable(5000.0));
    }

    #[test]
    fn persistent_fallback_keeps_one_decoder_and_its_eos_memo() {        // Regression for the 15 Oct capture: the fallback used to be a fresh
        // `VideoProvider` per call, so the EOS floor memoized by one tail
        // tick was discarded before the next tick and every frame past the
        // last decodable timestamp re-ran the full recovery ladder.
        let provider = unopened_provider();
        assert!(provider.fallback.lock().unwrap().is_none());
        let seed = VideoProvider::from_parts(64, 36, 9110.0, 30.0, PathBuf::from("clip.mp4"));
        {
            let mut slot = provider.fallback.lock().unwrap();
            slot.get_or_insert_with(|| Arc::new(seed));
        }
        // EOS evidence recorded on the persistent instance stays visible to
        // every later tail tick sharing this stream (same asset, same probe).
        let last = crate::VideoFrame {
            width: 64,
            height: 36,
            data: vec![3u8; 64 * 36 * 4],
            pts_ms: 9043.27,
            synthetic: false,
        };
        {
            let slot = provider.fallback.lock().unwrap();
            let persistent = slot.as_ref().expect("fallback created above");
            persistent.note_success(&last, 9076.63);
            let held = persistent
                .eos_cached(9076.63)
                .expect("proven tail serves the cached final frame");
            assert_eq!(held.pts_ms, 9043.27);
        }
        // Still exactly one decoder instance: the slot was reused, not rebuilt.
        assert!(provider.fallback.lock().unwrap().is_some());
    }

    fn stream_tail_provider() -> StreamingVideoProvider {
        // Field geometry: ~9.11 s container at 30 fps. No media touched —
        // both cases below return before any child could spawn.
        StreamingVideoProvider {
            width: 64,
            height: 36,
            duration_ms: 9110.0,
            fps: 30.0,
            path: PathBuf::from("clip.mp4"),
            cache: Mutex::new(HashMap::new()),
            cache_size: 8,
            state: Mutex::new(StreamState::Idle),
            ensure_lock: Mutex::new(()),
            restarts: AtomicU64::new(0),
            try_hits: AtomicU64::new(0),
            try_misses: AtomicU64::new(0),
            live_tick: AtomicU64::new(0),
            ops: Mutex::new(std::collections::VecDeque::new()),
            stalls: Mutex::new(crate::DecodeStallSummary::default()),
            cancel_flag: Mutex::new(None),
            dead_tail_from_ms: Mutex::new(None),
            fallback: Mutex::new(None),
            capacity_deferrals: AtomicU64::new(0),
        }
    }

    #[test]
    fn peek_serves_a_proven_tail_without_spawning() {
        let provider = stream_tail_provider();
        provider.note_dead_tail(9043.27);
        {
            let mut slot = provider.fallback.lock().unwrap();
            let fallback = slot.get_or_insert_with(|| {
                Arc::new(VideoProvider::from_parts(
                    64,
                    36,
                    9110.0,
                    30.0,
                    PathBuf::from("clip.mp4"),
                ))
            });
            fallback.note_success(
                &crate::VideoFrame {
                    width: 64,
                    height: 36,
                    data: vec![3u8; 64 * 36 * 4],
                    pts_ms: 9043.27,
                    synthetic: false,
                },
                9076.63,
            );
        }
        let hit = provider
            .try_peek_frame(9080.0)
            .expect("a proven tail peeks the held final frame");
        assert_eq!(hit.pts_ms, 9043.27);
        assert_eq!(
            provider.stream_restarts(),
            0,
            "the nonblocking peek must never spawn into a proven dead tail"
        );
    }

    #[test]
    fn peek_misses_a_proven_tail_without_memo_instead_of_spawning() {
        // Floor known at the stream level (a hold the stream itself served)
        // but the fallback never proved it: the peek misses so the caller
        // holds — and still spawns nothing.
        let provider = stream_tail_provider();
        provider.note_dead_tail(9043.27);
        assert!(provider.try_peek_frame(9080.0).is_none());
        assert_eq!(provider.stream_restarts(), 0);
    }

    #[test]
    fn tail_skip_folds_into_its_own_counter_not_respawns() {
        // A skipped wait is evidence the memo absorbed a dead region — it
        // must not inflate `respawns` (the "fix stream coverage" signal) or
        // `covered` (the healthy-serve signal).
        let provider = unopened_provider();
        provider.push_op_record(StreamOpRecord {
            requested_ms: 9000.0,
            target_ms: 9000.0,
            frame_idx: 270,
            cache_hit: false,
            covered: false,
            restarts_before: 0,
            restarts_after: 0,
            buf_len_at_entry: 0,
            discarded: 0,
            kill_us: 0,
            spawn_us: 0,
            wait_us: 0,
            wait_rounds: 0,
            timed_out: false,
            stalled: false,
            dead_seen: false,
            fallback: true,
            tail_skip: true,
            fallback_us: 1000,
            served_pts_ms: Some(8966.0),
            total_us: 1500,
            ok: true,
            live_tick: 7,
        });
        let stalls = provider.stall_summary();
        assert_eq!(stalls.calls, 1);
        assert_eq!(stalls.tail_skips, 1, "skips need their own counter");
        assert_eq!(stalls.respawns, 0, "a skip is not a respawn");
        assert_eq!(stalls.covered, 0, "a skip is not a healthy serve");
        assert_eq!(stalls.fallbacks, 1, "the step-back fallback still ran");
    }

    #[test]
    fn peek_never_spawns_kills_or_waits_on_the_live_thread() {
        // Regression for the Oct 1,122.5 ms live overrun: the "non-blocking"
        // peek killed dead children and spawned replacements inline, so a
        // supposedly non-blocking live frame paid process spawn + thread
        // joins on the render thread. The peek must be buffer-only: an Idle
        // provider (post-seek, pre-prime) misses fast with zero restarts, and
        // a second peek still spawns nothing — recovery is the primer's job.
        let provider = stream_tail_provider();
        for target in [100.0, 500.0, 1000.0] {
            let t0 = std::time::Instant::now();
            assert!(
                provider.try_peek_frame(target).is_none(),
                "idle stream has no buffered frames to serve"
            );
            assert!(
                t0.elapsed() < std::time::Duration::from_secs(1),
                "a peek must return promptly, took {:?}",
                t0.elapsed()
            );
        }
        assert_eq!(
            provider.stream_restarts(),
            0,
            "peeks must never spawn children"
        );
        let (hits, misses) = provider.try_peek_stats();
        assert_eq!(hits, 0);
        assert_eq!(misses, 3, "every uncovered peek records its miss");
    }

    #[test]
    fn prime_note_live_tick_is_observable_in_diagnosis() {
        // The correlated tick (`FrameProvider::note_live_tick`) must reach
        // the provider so spawn/stall logs carry the worker's tick.
        use crate::FrameProvider;
        let provider = stream_tail_provider();
        provider.note_live_tick(4242);
        assert_eq!(provider.live_tick.load(Ordering::Relaxed), 4242);
    }

    fn tiny_frame(pts_ms: f64) -> crate::VideoFrame {
        crate::VideoFrame {
            width: 2,
            height: 1,
            data: vec![7u8; 8],
            pts_ms,
            synthetic: false,
        }
    }

    #[test]
    fn shared_decoder_retains_both_transition_frames() {
        // One provider serves two clips of the SAME source across a
        // transition: the outgoing clamps to the tail (high frame index), the
        // incoming advances from the head (low indices). Min-key eviction must
        // retain BOTH, or the incoming loses its frame and the outgoing frame
        // silently substitutes for it.
        let provider = stream_tail_provider(); // 30 fps, cache_size 8
        provider.memoize(272, tiny_frame(9066.666)); // ~tail (outgoing)
        for idx in 2..8 {
            provider.memoize(idx, tiny_frame(idx as f64 * 1000.0 / 30.0)); // incoming head advancing
        }
        let cache = provider.cache.lock().unwrap();
        assert!(
            cache.contains_key(&272),
            "min-key eviction must not drop the outgoing tail frame"
        );
        assert!(
            cache.contains_key(&2),
            "the incoming head frame must survive alongside the outgoing frame"
        );
    }

    #[test]
    fn priming_an_already_memoized_frame_never_touches_the_shared_child() {
        // Regression for the shared-decoder ping-pong: the warmer used to
        // reposition the single shared child for the outgoing's CACHED frame
        // every drain, then drag it back for the incoming. A cached frame is
        // served by the live peek, so priming it must return immediately
        // without opening/repositioning the stream.
        let provider = stream_tail_provider();
        // frame_index(60.0) = round(60 * 30 / 1000) = round(1.8) = 2.
        provider.memoize(2, tiny_frame(60.0));
        provider.prime_for_stream(60.0);
        assert!(
            matches!(*provider.state.lock().unwrap(), StreamState::Idle),
            "priming a cached frame must not open the stream"
        );
        assert_eq!(provider.stream_restarts(), 0);
    }
}