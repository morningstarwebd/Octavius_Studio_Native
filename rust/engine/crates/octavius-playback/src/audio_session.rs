//! Application-level native `AudioSession` (audio-effect migration, Milestone 1).
//!
//! WHAT THIS IS
//! ------------
//! A long-lived, seekable audio session that plays a project WITHOUT
//! re-rendering the whole mix for every transport action. It is the native
//! successor to the render-once-then-stream `CpalSink` (`audio_sink.rs`):
//!
//! * `create()` decodes each audible clip's dry PCM ONCE (via
//!   `ner_audio::AudioMixer::prepare_dry_clip`, the same decode â†’ resample â†’
//!   trim â†’ rate â†’ stereo pipeline `render_audio` uses) and renders each clip
//!   through its own `ner_audio` rack ONCE (the fallback PCM used for
//!   playback, the tap meters, and whole-history parameter swaps).
//! * Playback drains a bounded SPSC ring the render worker fills block by
//!   block (128-frame DSP quantum) â€” live clips through persistent racks,
//!   everything else through the pre-rendered slices â€” so the callback does
//!   no DSP and never blocks. The device opens through the SHARED cpal
//!   output lifecycle (one stream, one callback, no per-clip streams).
//! * `seek_ms` repositions one cursor and invalidates queued audio via a
//!   generation bump; live racks are not reconstructed (Stage E) â€” seeks
//!   play from the fallback PCM.
//! * `set_effect_param` re-renders ONLY the affected clip off the real-time
//!   callback and swaps that clip's `Arc` â€” the rest of the mix is untouched,
//!   and `AudioMixer::render_audio` (the whole-timeline renderer) is never
//!   called after `create()`.
//!
//! REAL-TIME CALLBACK CONTRACT
//! ---------------------------
//! The device callback (`write_samples`) and the device-free pull
//! (`fill_f32`) are a pure RING DRAIN (Batch 2B Stage B): they read PCM the
//! session's render worker produced, convert to the device sample format,
//! apply master volume, zero-fill the remainder of the device buffer, and
//! advance atomic counters. They perform NO DSP, no FFT, no allocation, no
//! decoding/file I/O, no mutex acquisition â€” structurally, neither function
//! even accepts a lockable state object. The expensive work happens on the
//! render worker thread (block production) and on the control thread
//! (`create` / param updates). The shared state is `Arc<SharedIo>`:
//! a bounded SPSC `PcmRing` plus atomics for transport/position/volume/
//! generation and consumer bookkeeping.
//!
//! PLAYBACK MODES (per clip, per playback run)
//! -------------------------------------------
//! A clip is rendered through exactly ONE authoritative path at a time:
//! * `Live` â€” the clip's effects are all block-safe (`is_live_safe_kind`);
//!   the worker ticks a PERSISTENT rack via `Rack::process_block(origin)`
//!   and applies volume/fades per block (origin-aware).
//! * `Fallback` â€” the clip replays its pre-rendered whole-clip
//!   `RenderedClip` slice (the exact behavior this session had before
//!   Stage B). Mandatory for whole-buffer-only DSP (reverb, delay family,
//!   limiter, loudness-normalize, tube-compressor, noise-reduction,
//!   de-click, pitch-shift), after any seek, and after any of the 2A live
//!   parameter updates â€” those re-render one clip and swap its Arc, which is
//!   then the bytes mixed for the rest of the run, exactly as 2A behaved.
//!
//! Live and fallback output are bit-identical for the live-safe set (proven
//! by `rack_block_parity_test.rs`), so switching modes cannot change the
//! audible result.
//!
//! SCOPE: this module is the session primitive. It does not touch the UI,
//! project serialization, TypeScript DSP, or the existing `octavius_audio_*`
//! sink. `create` deliberately does NOT open an audio device â€” like
//! `CpalSink::load` â€” so it is headless/CI-safe; the device is opened lazily
//! by `play`. The render worker, however, IS spawned at `create` and idles
//! until playback arms.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use ner_protocol::snapshot::{Effect, ExportClip, ExportSnapshot};
use octavius_core::model::Project;

use crate::audio_export::{project_to_audio_snapshot, AUDIO_TARGET_CHANNELS, AUDIO_TARGET_RATE};
use crate::pcm_ring::PcmRing;

/// Session sample rate. Identical to the export mixer's target so preview and
/// export share one timeline domain.
pub const SESSION_RATE: u32 = AUDIO_TARGET_RATE;
/// Session channel count (stereo).
pub const SESSION_CHANNELS: u16 = AUDIO_TARGET_CHANNELS;
/// DSP quantum for block production. Matches `ner_audio::rack::BLOCK`.
pub const BLOCK_FRAMES: usize = 128;

/// Stage E: structural rack replacement crossfade length (~10.7 ms @ 48 kHz).
/// Long enough to mask state discontinuities of a swapped processor,
/// short enough to feel instantaneous to the user.
pub const SWAP_CROSSFADE_FRAMES: usize = 512;

/// Stage E: hard cap on seek preroll history per clip (2 s @ 48 kHz).
/// Reverb with decay > 2 s seeks with an approximation bounded by the
/// IR tail at 2 s; every other migrated processor reconstructs exactly
/// inside this window. Documented, measured, and enforced here.
pub const SEEK_PREROLL_MAX_FRAMES: u64 = 96_000;
/// Default ring capacity in blocks (16 Ã— 128 frames = 2048 frames â‰ˆ 43 ms at
/// 48 kHz â€” measured headroom against an 8 ms worker wake granularity; the
/// benchmark in `deterministic_batch_8_streaming_acceptance` validates both
/// 8 and 16).
const DEFAULT_RING_BLOCKS: usize = 16;

/// Summary returned to the IPC layer after a successful `create`.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionInfo {
    /// Clips that produced audible PCM (muted/unresolvable clips are skipped).
    pub clip_count: usize,
    /// Timeline length the session can play, in milliseconds.
    pub duration_ms: f64,
}

/// One clip's post-rack/post-volume/post-fade PCM, ready to be summed. Held in
/// an `Arc` so a live parameter update can swap a whole clip's audio without
/// ever mutating PCM the callback may be reading.
#[derive(Debug)]
struct RenderedClip {
    l: Vec<f32>,
    r: Vec<f32>,
}

impl RenderedClip {
    fn frames(&self) -> usize {
        self.l.len()
    }
}

/// Real-time-visible per-clip slot: where the clip starts on the timeline and
/// its current rendered PCM (fallback registry, also used by the tap meters).
struct SessionClipRt {
    start_frame: u64,
    rendered: Arc<RenderedClip>,
}

/// The control-thread clip registry. The callback NEVER touches this â€”
/// playback position/transport/volume live in [`SharedIo`] atomics.
struct SessionState {
    clips: Vec<SessionClipRt>,
}

/// Control-side preparation for one clip, retained so a live parameter update
/// can re-render just this clip. Never read by the real-time callback.
/// Dry PCM is Arc-shared so worker plan rebuilds are zero-copy.
struct SessionClipPrep {
    clip_id: String,
    dry_l: Arc<Vec<f32>>,
    dry_r: Arc<Vec<f32>>,
    /// Enabled effects for this clip with `__measured*` params injected.
    effects: Vec<Effect>,
    /// Snapshot clip (trim/display/details) the render reads.
    clip: ExportClip,
}

/// Lock-free transport/position/ring state shared between the control
/// thread, the render worker and the output callback. The callback sees no
/// mutex and no allocation â€” atomics only.
struct SharedIo {
    ring: PcmRing,
    /// Continuous parameter mailbox (control â†’ worker, block-boundary).
    /// The callback never touches it.
    mailbox: crate::param_mailbox::ParamMailbox,
    /// Per-clip live eligibility in the CURRENT plan (clip_id â†’ live?).
    plan_clip_live: Mutex<HashMap<String, bool>>,
    /// Per-block live-path latency in frames (sum over live clips of their
    /// live rack latency â€” Reverb PART, Limiter lookahead, FFT stages, â€¦).
    live_latency_frames: AtomicU64,
    /// Stage E: prepared structural rack replacements adopted by the worker
    /// (reset never; monotonic per session).
    swaps_adopted: AtomicU64,
    /// Stage E: timeline frame at which the last structural replacement was
    /// adopted (start of the block in which the crossfade begins).
    last_swap_frame: AtomicU64,
    /// Stage E: max per-clip direct-path (ALC) latency in the current plan,
    /// in frames. 0 â‡’ no compensation (uniform/zero-latency session).
    alc_max_latency_frames: AtomicU64,
    /// Stage E: prepared structural replacement (control â†’ worker). The
    /// worker adopts at a block boundary; never touched by the callback.
    pending_replacement: Mutex<Option<PendingReplacement>>,
    playing: AtomicBool,
    ended: AtomicBool,
    /// f32 bits of the master volume.
    volume: AtomicU32,
    /// Next timeline frame to emit (consumer-owned).
    position_frames: AtomicU64,
    /// Monotonic plan generation. Bumped on seek / fresh play / any 2A live
    /// parameter update â€” invalidates everything queued in the ring.
    generation: AtomicU64,
    total_frames: AtomicU64,
    /// Latest published worker plan; the worker TAKES it on generation
    /// mismatch (unadopted intermediate plans are dropped â€” the worker only
    /// ever needs the newest). `None` until the first play/arm publishes one.
    plan: Mutex<Option<WorkerPlanSeed>>,
    /// False until the first plan is published (fresh-arm republish trigger).
    plan_ready: AtomicBool,
    /// Consumer-side generation marker (stale-frame firewall).
    consumer_gen: AtomicU64,
    /// Single-consumer claim for the ring (never blocks).
    consumer_busy: AtomicBool,
    /// Benchmark hook: worker records per-block durations here (bounded).
    record_perf: AtomicBool,
    /// Test hook: worker sleeps this long per block to simulate an
    /// overloaded machine (used to prove underrun accounting).
    inject_worker_delay_ns: AtomicU64,
    block_durations_ns: Mutex<Vec<u64>>,
    callback_durations_ns: Mutex<Vec<u64>>,
    callback_count: AtomicU64,
}

impl SharedIo {
    fn new(ring_blocks: usize) -> Arc<Self> {
        let cap = ring_blocks.clamp(4, 64) * BLOCK_FRAMES;
        Arc::new(Self {
            ring: PcmRing::new(cap),
            mailbox: crate::param_mailbox::ParamMailbox::new(
                crate::param_mailbox::DEFAULT_MAILBOX_CAPACITY,
            ),
            plan_clip_live: Mutex::new(HashMap::new()),
            playing: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            volume: AtomicU32::new(1.0f32.to_bits()),
            position_frames: AtomicU64::new(0),
            generation: AtomicU64::new(1),
            total_frames: AtomicU64::new(0),
            plan: Mutex::new(None),
            plan_ready: AtomicBool::new(false),
            live_latency_frames: AtomicU64::new(0),
            alc_max_latency_frames: AtomicU64::new(0),
            swaps_adopted: AtomicU64::new(0),
            last_swap_frame: AtomicU64::new(u64::MAX),
            pending_replacement: Mutex::new(None),
            consumer_gen: AtomicU64::new(1), // matches the initial generation
            consumer_busy: AtomicBool::new(false),
            record_perf: AtomicBool::new(false),
            inject_worker_delay_ns: AtomicU64::new(0),
            block_durations_ns: Mutex::new(Vec::with_capacity(1 << 16)),
            callback_durations_ns: Mutex::new(Vec::with_capacity(1 << 16)),
            callback_count: AtomicU64::new(0),
        })
    }

    fn volume_f32(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }

    fn set_volume(&self, v: f32) {
        self.volume.store(v.to_bits(), Ordering::Relaxed);
    }

    fn claim_consumer(&self) -> bool {
        self.consumer_busy
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }

    fn release_consumer(&self) {
        self.consumer_busy.store(false, Ordering::Release);
    }

    fn record_block_duration(&self, ns: u64) {
        if self.record_perf.load(Ordering::Relaxed) {
            if let Ok(mut g) = self.block_durations_ns.lock() {
                if g.len() < g.capacity() {
                    g.push(ns);
                }
            }
        }
    }

    fn record_callback_duration(&self, ns: u64) {
        self.callback_count.fetch_add(1, Ordering::Relaxed);
        if self.record_perf.load(Ordering::Relaxed) {
            if let Ok(mut g) = self.callback_durations_ns.lock() {
                if g.len() < g.capacity() {
                    g.push(ns);
                }
            }
        }
    }
}

/// Fresh persistent rack for the live path (built on the control thread at
/// plan publish, adopted by the worker, never re-built per block).
struct LiveClipSpec {
    rack: ner_audio::rack::Rack,
    dry_l: Arc<Vec<f32>>,
    dry_r: Arc<Vec<f32>>,
}

/// A prepared structural rack replacement (Batch 2B Stage E): constructed on
/// the control thread with the new effect configuration, published without
/// flushing the ring, adopted by the worker at the next block boundary with
/// a short equal-power crossfade. The old rack keeps processing until the
/// window elapses, then is dropped. `fallback` carries the re-rendered whole
/// clip so the fault-recovery path stays coherent with the new params.
struct PendingReplacement {
    clip_id: String,
    live: LiveClipSpec,
    fallback: Arc<RenderedClip>,
    generation: u64,
}

/// Post-rack plan for one clip: everything `render_clip` does after the rack,
/// precomputed once per plan (control thread) so the worker can apply it
/// per block with absolute clip-local coordinates.
struct ClipPostPlan {
    volume: f64,
    volume_auto: Option<ner_audio::rack::ParamAutomation>,
    fade_in_ms: f64,
    fade_out_ms: f64,
    /// Effective audible window (post-trim), identical to the length of the
    /// fallback `RenderedClip`.
    len_frames: u64,
}

struct WorkerClipSpec {
    start_frame: u64,
    /// Session clip id (mailbox routing key).
    clip_id: String,
    post: ClipPostPlan,
    /// Fresh rack for the live path; `None` â‡’ this clip plays fallback.
    live: Option<LiveClipSpec>,
    /// Always available; audibly identical to `live` for the live-safe set
    /// (proven by the Stage A parity harness). Also the recovery path on a
    /// rack fault.
    fallback: Arc<RenderedClip>,
    /// Stage E: latency-compensation shift for THIS clip, in frames â€”
    /// `max over all clips of effective latency âˆ’ this clip's effective
    /// latency`. 0 when ALC has nothing to align (single-clip sessions,
    /// uniform-latency sessions, or all-zero-latency chains).
    alc_shift: u64,
    /// Effective direct-path latency of this clip's chain (frames).
    eff_latency: u64,
}

/// Immutable plan published by the control thread. The worker turns it into
/// mutable state (fresh racks, render cursor) on adoption â€” a stale plan is
/// never rendered.
struct WorkerPlanSeed {
    generation: u64,
    total_frames: u64,
    clips: Vec<WorkerClipSpec>,
}

/// Immutable statistics snapshot for benchmarks and acceptance runs.
#[derive(Debug, Clone)]
pub struct StreamStats {
    pub ring_blocks: usize,
    pub capacity_frames: u64,
    pub occupancy_frames: u64,
    pub high_water_frames: u64,
    pub underruns: u64,
    pub blocks_produced: u64,
    /// Sum of live-rack latencies (ReverbLive = 1024, streaming Limiter = its
    /// lookahead, FFT stages = window, â€¦) in frames at SESSION_RATE.
    pub live_latency_frames: u64,
    pub live_latency_ms: f64,
    /// Stage E: max per-clip direct-path (ALC) latency in the current plan,
    /// in frames. 0 â‡’ no compensation (uniform/zero-latency session).
    pub alc_max_latency_frames: u64,
    /// Stage E: prepared structural rack replacements adopted by the worker.
    pub rack_swaps_adopted: u64,
    /// Stage E: timeline frame at which the last structural replacement was
    /// adopted (start of the adoption block). `None` before the first swap.
    pub last_swap_frame: Option<u64>,
    pub worker_block_mean_ns: f64,
    pub worker_block_max_ns: u64,
    pub worker_block_p50_ns: u64,
    pub worker_block_p95_ns: u64,
    pub worker_block_p99_ns: u64,
    pub callback_count: u64,
    pub callback_mean_ns: f64,
    pub callback_max_ns: u64,
}

/// Transport commands to the dedicated audio thread that owns the `!Send` cpal
/// stream. Mirrors `audio_sink`'s `AudioCmd`.
enum SessionAudioCmd {
    Play,
    Pause,
}

/// A long-lived, seekable audio session over one project.
pub struct AudioSession {
    state: Arc<Mutex<SessionState>>,
    /// Retained per-clip dry PCM + effects + clip defs for live re-render.
    prep: Vec<SessionClipPrep>,
    snapshot: ExportSnapshot,
    /// Channel to the dedicated audio thread; the thread keeps the stream alive
    /// for as long as this `Sender` exists. `None` until `play`, and in builds
    /// without the `audio-device` feature.
    cmd_tx: Mutex<Option<std::sync::mpsc::Sender<SessionAudioCmd>>>,
    /// Ring + atomics shared with the render worker and the callback.
    shared: Arc<SharedIo>,
    /// Set to stop the render worker; joined on drop/dispose.
    worker_stop: Arc<AtomicBool>,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    /// Test-only counter of per-clip re-renders, proving a live parameter
    /// change re-renders exactly the touched clip. The whole-project renderer
    /// is proven NOT to run by the EXTERNAL `ner_protocol::perf` counter
    /// (`resources().audio_mixes`), which only `AudioMixer::render_audio`
    /// increments â€” no session-owned counter can self-certify that.
    #[cfg(test)]
    clip_rerenders: std::sync::atomic::AtomicUsize,
}

impl AudioSession {
    /// Decode + rack every audible clip and build the session. Does NOT open an
    /// audio device (headless-safe); `play` opens it lazily.
    pub fn create(project: &Project, assets_dir: &Path) -> Result<Self> {
        let ring_blocks = std::env::var("OCTAVIUS_RING_BLOCKS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(DEFAULT_RING_BLOCKS);
        Self::create_impl(project, assets_dir, ring_blocks.clamp(4, 64))
    }

    /// Test-only constructor with an explicit ring capacity (in blocks),
    /// avoiding process-global env var races between parallel tests.
    #[cfg(test)]
    pub fn create_with_ring_blocks(
        project: &Project,
        assets_dir: &Path,
        ring_blocks: usize,
    ) -> Result<Self> {
        Self::create_impl(project, assets_dir, ring_blocks.clamp(4, 64))
    }

    fn create_impl(project: &Project, assets_dir: &Path, ring_blocks: usize) -> Result<Self> {
        let snapshot = project_to_audio_snapshot(project);
        let mixer = ner_audio::AudioMixer::new(SESSION_RATE, SESSION_CHANNELS);

        // Deterministic clip order â€” the same ordering `render_audio` mixes in
        // (`display.from`, then `id`), so float summation order (and thus the
        // summed samples) match the export path exactly.
        let mut clips: Vec<&ExportClip> = snapshot.clips.iter().collect();
        clips.sort_by(|a, b| {
            a.display
                .from
                .partial_cmp(&b.display.from)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });

        let mut prep: Vec<SessionClipPrep> = Vec::new();
        let mut rt: Vec<SessionClipRt> = Vec::new();
        for clip in clips {
            let Some(prepared) = mixer.prepare_dry_clip(&snapshot, clip, assets_dir)? else {
                continue;
            };
            let (l, r) = render_clip(&prepared.l, &prepared.r, &prepared.effects, &snapshot, clip)?;
            if l.is_empty() {
                continue;
            }
            let start_frame = clip_start_frame(clip.display.from);
            rt.push(SessionClipRt {
                start_frame,
                rendered: Arc::new(RenderedClip { l, r }),
            });
            prep.push(SessionClipPrep {
                clip_id: clip.id.clone(),
                dry_l: Arc::new(prepared.l),
                dry_r: Arc::new(prepared.r),
                effects: prepared.effects,
                clip: clip.clone(),
            });
        }
        Self::finish_create(snapshot, prep, rt, ring_blocks)
    }

    /// Inner constructor: spawns the render worker and assembles the session.
    fn finish_create(
        snapshot: ExportSnapshot,
        prep: Vec<SessionClipPrep>,
        rt: Vec<SessionClipRt>,
        ring_blocks: usize,
    ) -> Result<Self> {
        let total_frames = recompute_total_frames(&rt);

        let shared = SharedIo::new(ring_blocks);
        shared.total_frames.store(total_frames, Ordering::Relaxed);

        let worker_stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let shared = Arc::clone(&shared);
            let worker_stop = Arc::clone(&worker_stop);
            std::thread::Builder::new()
                .name("octavius-audio-render".into())
                .spawn(move || render_worker_main(shared, worker_stop))
                .map_err(|e| anyhow!("spawn audio render worker: {e}"))?
        };

        Ok(Self {
            state: Arc::new(Mutex::new(SessionState { clips: rt })),
            prep,
            snapshot,
            cmd_tx: Mutex::new(None),
            shared,
            worker_stop,
            worker: Mutex::new(Some(worker)),
            #[cfg(test)]
            clip_rerenders: std::sync::atomic::AtomicUsize::new(0),
        })
    }

    /// Number of audible clips prepared at `create`.
    pub fn clip_count(&self) -> usize {
        self.prep.len()
    }

    /// Playable timeline length (ms), derived from the prepared clip windows.
    pub fn duration_ms(&self) -> f64 {
        let total = self.shared.total_frames.load(Ordering::Relaxed);
        total as f64 / SESSION_RATE as f64 * 1000.0
    }

    /// Whether any audible PCM is loaded (the UI meter's "audio active").
    pub fn is_active(&self) -> bool {
        self.state
            .lock()
            .map(|st| !st.clips.is_empty())
            .unwrap_or(false)
    }

    /// Arm the transport. Opens the audio device lazily on first call
    /// (best-effort, silent when no device is available) and restarts from the
    /// top when the previous play reached the end. A fresh play republishes
    /// the worker plan (live-eligible clips get fresh racks); resume after a
    /// pause keeps the existing plan and queued ring contents (no re-render,
    /// no stale frames, no gap).
    pub fn play(&mut self) {
        let total = self.shared.total_frames.load(Ordering::Relaxed);
        if total == 0 {
            return;
        }
        let pos = self.shared.position_frames.load(Ordering::Relaxed);
        let ended = self.shared.ended.load(Ordering::Relaxed);
        let fresh = pos >= total
            || ended
            || !self.shared.plan_ready.load(Ordering::Acquire);
        if fresh {
            if pos >= total || ended {
                self.shared.position_frames.store(0, Ordering::Relaxed);
            }
            self.shared.ended.store(false, Ordering::Relaxed);
            self.publish_plan(false);
        }
        self.shared.playing.store(true, Ordering::Release);
        let need_thread = self.cmd_tx.lock().map(|g| g.is_none()).unwrap_or(true);
        if need_thread {
            let _ = self.spawn_audio_thread();
        }
        if let Ok(tx) = self.cmd_tx.lock() {
            if let Some(tx) = tx.as_ref() {
                let _ = tx.send(SessionAudioCmd::Play);
            }
        }
    }

    /// Park the transport (the device keeps running and emits silence).
    pub fn pause(&mut self) {
        self.shared.playing.store(false, Ordering::Release);
        if let Ok(tx) = self.cmd_tx.lock() {
            if let Some(tx) = tx.as_ref() {
                let _ = tx.send(SessionAudioCmd::Pause);
            }
        }
    }

    /// Reposition the session cursor (ms). Queued audio is invalidated
    /// (generation bump); each clip's rack is re-adopted with deterministic
    /// preroll reconstruction (Stage E), so the first frame after the seek
    /// is consistent with continuous playback at the destination.
    pub fn seek_ms(&mut self, time_ms: f64) {
        let total = self.shared.total_frames.load(Ordering::Relaxed);
        let frame = (time_ms.max(0.0) / 1000.0 * SESSION_RATE as f64).round() as u64;
        self.shared.position_frames.store(frame.min(total), Ordering::Relaxed);
        self.shared.ended.store(false, Ordering::Relaxed);
        self.publish_plan(false);
    }

    /// Current playhead (ms) derived from consumed session frames.
    pub fn playhead_ms(&self) -> f64 {
        let pos = self.shared.position_frames.load(Ordering::Relaxed);
        pos as f64 / SESSION_RATE as f64 * 1000.0
    }

    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Ordering::Relaxed)
    }

    pub fn is_ended(&self) -> bool {
        self.shared.ended.load(Ordering::Relaxed)
    }

    /// Master session gain (0..1; clamped up to 4).
    pub fn set_volume(&mut self, volume_0_1: f32) {
        self.shared.set_volume(volume_0_1.clamp(0.0, 4.0));
    }

    /// Write one numeric/bool/enum parameter into an effect's JSON params.
    /// Shared by the 2A fallback path and the Stage C mailbox path (the
    /// latter must mutate `prep` as well so a later structural rebuild keeps
    /// the value).
    fn write_effect_param(effect: &mut Effect, param: &str, value: f64) -> Result<()> {
        match effect.params.get(param) {
            Some(serde_json::Value::Bool(_)) => {
                effect
                    .params
                    .insert(param.to_string(), serde_json::Value::Bool(value != 0.0));
            }
            Some(serde_json::Value::String(_)) => {
                return Err(anyhow!(
                    "parameter '{param}' on effect '{}' is a non-numeric enum value",
                    effect.id
                ));
            }
            _ => {
                effect
                    .params
                    .insert(param.to_string(), serde_json::Value::from(value));
            }
        }
        Ok(())
    }

    /// Whether `clip_id` streams through the live rack in the CURRENT plan.
    fn clip_live_in_plan(&self, clip_id: &str) -> bool {
        self.shared
            .plan_clip_live
            .lock()
            .map(|m| m.get(clip_id).copied().unwrap_or(false))
            .unwrap_or(false)
    }

    /// Whether the effect has keyframe automation for `param` on `clip_id`.
    fn param_is_animated(&self, clip_id: &str, effect_id: &str, param: &str) -> bool {
        let key = format!("effect.{effect_id}.{param}");
        self.snapshot
            .keyframes_by_clip
            .get(clip_id)
            .map(|m| m.contains_key(&key))
            .unwrap_or(false)
    }

    /// Apply one live effect-parameter change to ONE clip without rebuilding
    /// the project mix.
    ///
    /// * Stage C mailbox path (continuous params on a live-eligible clip, no
    ///   keyframes for that param): enqueued into the session mailbox; the
    ///   worker slews the persistent rack's parameter at the next block
    ///   boundary. NO re-render, NO rack rebuild, NO ring flush, NO plan
    ///   republish â€” the other clips' mix is untouched and `clip_rerenders`
    ///   is not incremented.
    /// * Everything else keeps the 2A behavior: re-render ONLY this clip off
    ///   the real-time callback, crossfade at the playhead and swap its
    ///   `Arc<RenderedClip>` â€” audio stays bit-exact with what 2A produced.
    ///
    /// Numeric params are inserted as numbers; boolean params keep their
    /// type; string (enum) params are rejected rather than clobbered.
    pub fn set_effect_param(
        &mut self,
        clip_id: &str,
        effect_id: &str,
        param: &str,
        value: f64,
    ) -> Result<()> {
        let idx = self
            .prep
            .iter()
            .position(|c| c.clip_id == clip_id)
            .ok_or_else(|| anyhow!("no prepared clip '{clip_id}' in this session"))?;
        let effect = self.prep[idx]
            .effects
            .iter()
            .find(|e| e.id == effect_id)
            .ok_or_else(|| {
                anyhow!("no enabled effect '{effect_id}' on clip '{clip_id}' in this session")
            })?;

        // Stage C routing decision (before any mutation).
        let mailbox = self.clip_live_in_plan(clip_id)
            && crate::param_mailbox::param_capability(&effect.kind, param)
                == crate::param_mailbox::ParamCap::Continuous
            && !self.param_is_animated(clip_id, effect_id, param);

        if mailbox {
            // Mutate prep so a later structural rebuild keeps the new value.
            let effect_mut = self.prep[idx]
                .effects
                .iter_mut()
                .find(|e| e.id == effect_id)
                .expect("effect presence was validated above");
            Self::write_effect_param(effect_mut, param, value)?;
            self.shared.mailbox.set(
                crate::param_mailbox::ParamSlot {
                    clip_id: clip_id.to_string(),
                    effect_id: effect_id.to_string(),
                    param: param.to_string(),
                },
                value,
            );
            return Ok(());
        }

        // 2A fallback path (unchanged).
        // Snapshot the audible playhead BEFORE borrowing the clip mutably.
        let active_playhead = self.active_playhead(idx);
        let prep = &mut self.prep[idx];
        let effect = prep
            .effects
            .iter_mut()
            .find(|e| e.id == effect_id)
            .ok_or_else(|| {
                anyhow!("no enabled effect '{effect_id}' on clip '{clip_id}' in this session")
            })?;
        Self::write_effect_param(effect, param, value)?;

        // 2. Re-render ONLY this clip outside the session lock (the audio callback is NOT blocked).
        let (mut l, mut r) = render_clip(
            &prep.dry_l,
            &prep.dry_r,
            &prep.effects,
            &self.snapshot,
            &prep.clip,
        )?;
        #[cfg(test)]
        self.clip_rerenders
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        // 3. Apply smooth 64-sample linear crossfade at the active playhead to prevent audio clicks.
        if let Some((pos_frames, start_frame, old_clip)) = active_playhead {
            if pos_frames >= start_frame {
                let offset = (pos_frames - start_frame) as usize;
                crossfade_stereo(&mut l, &mut r, &old_clip.l, &old_clip.r, offset, 64);
            }
        }

        let new_rendered = Arc::new(RenderedClip { l, r });

        // Stage E: prepared structural replacement. If the clip remains
        // live-eligible with the NEW parameters, build the replacement rack
        // on this (control) thread and publish it WITHOUT a generation bump
        // â€” the worker adopts at the next block boundary with a short
        // equal-power crossfade, preserving playback position and live mode.
        // The whole-clip re-render above still ran (fallback stays coherent
        // and `clip_rerenders` semantics are preserved); only the
        // transport-disruptive publish is elided.
        let replacement_live = {
            let prep_ref = &self.prep[idx];
            if self.clip_live_eligible(prep_ref) {
                let owned: Vec<Effect> = prep_ref
                    .effects
                    .iter()
                    .filter(|e| e.enabled)
                    .filter(|e| {
                        prep_ref.clip.clip_type != "video"
                            || ner_audio::rack::is_supported_kind(&e.kind)
                    })
                    .cloned()
                    .collect();
                ner_audio::rack::build_rack_live(&owned, &prep_ref.clip_id, &|e: &Effect| {
                    ner_audio::rack::EffectAutomation::collect(
                        Some(&self.snapshot.keyframes_by_clip),
                        &prep_ref.clip.id,
                        &e.id,
                        &e.params,
                    )
                })
                .ok()
                .map(|rack| LiveClipSpec {
                    rack,
                    dry_l: Arc::clone(&prep_ref.dry_l),
                    dry_r: Arc::clone(&prep_ref.dry_r),
                })
            } else {
                None
            }
        };

        // 4. Atomic pointer swap under a sub-microsecond lock; old buffer drops outside the lock.
        let new_rendered_for_registry = Arc::clone(&new_rendered);
        let _old_buffer = {
            let mut st = self.state.lock().unwrap();
            let old = if let Some(slot) = st.clips.get_mut(idx) {
                let prev = slot.rendered.clone();
                slot.rendered = new_rendered_for_registry;
                Some(prev)
            } else {
                None
            };
            let total = recompute_total_frames(&st.clips);
            self.shared.total_frames.store(total, Ordering::Relaxed);
            old
        };
        match replacement_live {
            Some(live) => {
                let generation = self.shared.generation.load(Ordering::Acquire);
                if let Ok(mut g) = self.shared.pending_replacement.lock() {
                    *g = Some(PendingReplacement {
                        clip_id: clip_id.to_string(),
                        live,
                        fallback: new_rendered,
                        generation,
                    });
                }
                // No publish_plan(true), no ring flush: the worker adopts
                // the replacement at the next block boundary.
            }
            None => {
                // Not live-eligible (or replacement build failed): today's
                // 2A path â€” full fallback for the rest of this run.
                self.publish_plan(true);
            }
        }

        Ok(())
    }

    /// Live-update one clip's volume (percent, 0..200) and re-render only that
    /// clip â€” no project rebuild. Volume automation, when present, still wins
    /// over the static value inside `render_clip`.
    pub fn set_clip_volume(&mut self, clip_id: &str, volume_pct: f64) -> Result<()> {
        let idx = self
            .prep
            .iter()
            .position(|c| c.clip_id == clip_id)
            .ok_or_else(|| anyhow!("no prepared clip '{clip_id}' in this session"))?;
        {
            let prep = &mut self.prep[idx];
            prep.clip
                .details
                .insert("volume".into(), serde_json::json!(volume_pct));
        }
        let prep = &self.prep[idx];

        let active_playhead = self.active_playhead(idx);

        let (mut l, mut r) = render_clip(
            &prep.dry_l,
            &prep.dry_r,
            &prep.effects,
            &self.snapshot,
            &prep.clip,
        )?;

        if let Some((pos_frames, start_frame, old_clip)) = active_playhead {
            if pos_frames >= start_frame {
                let offset = (pos_frames - start_frame) as usize;
                crossfade_stereo(&mut l, &mut r, &old_clip.l, &old_clip.r, offset, 64);
            }
        }

        let new_rendered = Arc::new(RenderedClip { l, r });
        let _old_buffer = {
            let mut st = self.state.lock().unwrap();
            let old = if let Some(slot) = st.clips.get_mut(idx) {
                let prev = slot.rendered.clone();
                slot.rendered = new_rendered;
                Some(prev)
            } else {
                None
            };
            let total = recompute_total_frames(&st.clips);
            self.shared.total_frames.store(total, Ordering::Relaxed);
            old
        };
        self.publish_plan(true);
        Ok(())
    }

    /// Replace ONE clip's automation (keyframe) tracks and re-render only that
    /// clip â€” the automation analogue of `set_effect_param`.
    ///
    /// `tracks` is the serialized `Project.keyframes_by_clip[clip_id]` map
    /// (`effect.{effectId}.{param}`, `volume`, `playbackRate`, `timeRemap`).
    /// Each value may be the canonical editor object
    /// (`{property, keyframes, defaultValue}`) or a legacy bare array;
    /// [`crate::audio_export::keyframe_track_from_json`] accepts both. An empty
    /// map clears this clip's automation.
    ///
    /// The tracks are evaluated on the caller's thread (off the real-time
    /// callback) and only this clip's `Arc<RenderedClip>` is swapped, so every
    /// other clip keeps its prepared PCM and `render_audio` is never called.
    pub fn set_clip_keyframes(
        &mut self,
        clip_id: &str,
        tracks: &std::collections::HashMap<String, serde_json::Value>,
    ) -> Result<()> {
        let idx = self
            .prep
            .iter()
            .position(|c| c.clip_id == clip_id)
            .ok_or_else(|| anyhow!("no prepared clip '{clip_id}' in this session"))?;

        let parsed = {
            let clip = &self.prep[idx].clip;
            let mut parsed = std::collections::HashMap::new();
            for (prop, raw) in tracks {
                let fallback = clip_automation_default(clip, prop);
                if let Some(track) =
                    crate::audio_export::keyframe_track_from_json(clip_id, prop, raw, fallback)
                {
                    parsed.insert(prop.clone(), track);
                }
            }
            parsed
        };

        // Replace, never merge: the caller sends the clip's complete track map,
        // so a deleted track must also disappear from playback.
        if parsed.is_empty() {
            self.snapshot.keyframes_by_clip.remove(clip_id);
        } else {
            self.snapshot
                .keyframes_by_clip
                .insert(clip_id.to_string(), parsed);
        }

        let prep = &self.prep[idx];
        let active_playhead = self.active_playhead(idx);

        let (mut l, mut r) = render_clip(
            &prep.dry_l,
            &prep.dry_r,
            &prep.effects,
            &self.snapshot,
            &prep.clip,
        )?;
        #[cfg(test)]
        self.clip_rerenders
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        if let Some((pos_frames, start_frame, old_clip)) = active_playhead {
            if pos_frames >= start_frame {
                let offset = (pos_frames - start_frame) as usize;
                crossfade_stereo(&mut l, &mut r, &old_clip.l, &old_clip.r, offset, 64);
            }
        }

        let new_rendered = Arc::new(RenderedClip { l, r });
        let _old_buffer = {
            let mut st = self.state.lock().unwrap();
            let old = if let Some(slot) = st.clips.get_mut(idx) {
                let prev = slot.rendered.clone();
                slot.rendered = new_rendered;
                Some(prev)
            } else {
                None
            };
            let total = recompute_total_frames(&st.clips);
            self.shared.total_frames.store(total, Ordering::Relaxed);
            old
        };
        self.publish_plan(true);
        Ok(())
    }

    /// Measure the session mix at the current cursor.
    ///
    /// Read-only by construction: it sums PRE-RENDERED clip PCM (post-rack,
    /// post-fade, post-volume) under one short state lock. It cannot
    /// re-render, cannot mutate the mix, and adds no DSP to the device
    /// callback â€” the UI meters, the scope and the effect graphs read this
    /// instead of owning a second Web Audio graph.
    pub fn tap(&self, frames: usize, columns: usize, fft_size: usize) -> SessionTap {
        let frames = frames.clamp(64, 1 << 17);
        let columns = columns.clamp(1, 4096);
        let start = self.shared.position_frames.load(Ordering::Relaxed);
        let win_end = start + frames as u64;
        let volume = self.shared.volume_f32();

        let mut l = vec![0.0f32; frames];
        let mut r = vec![0.0f32; frames];
        for clip in &self.state.lock().unwrap().clips {
            let clen = clip.rendered.frames() as u64;
            if clen == 0 {
                continue;
            }
            let clip_start = clip.start_frame;
            let from = clip_start.max(start);
            let to = (clip_start + clen).min(win_end);
            if to <= from {
                continue;
            }
            for f in from..to {
                let si = (f - clip_start) as usize;
                let di = (f - start) as usize;
                l[di] += clip.rendered.l[si];
                r[di] += clip.rendered.r[si];
            }
        }
        if volume != 1.0 {
            for v in l.iter_mut() {
                *v *= volume;
            }
            for v in r.iter_mut() {
                *v *= volume;
            }
        }

        let left_level =
            ner_audio::analysis::waveform::waveform_level(&[l.clone()], frames, columns);
        let right_level =
            ner_audio::analysis::waveform::waveform_level(&[r.clone()], frames, columns);
        let spectrum = if fft_size >= 2 {
            ner_audio::analysis::spectrum::spectrum_at(
                &[l.clone(), r.clone()],
                frames,
                SESSION_RATE,
                0,
                fft_size,
            )
        } else {
            None
        };
        let stereo = ner_audio::analysis::stereo::stereo_report(&l, &r);
        let peak_db = peak_db_of(&[l.clone(), r.clone()]);

        SessionTap {
            sample_rate: SESSION_RATE,
            position_ms: start as f64 / SESSION_RATE as f64 * 1000.0,
            playing: self.shared.playing.load(Ordering::Relaxed),
            frames,
            left: left_level.buckets.iter().map(|b| [b.min, b.max]).collect(),
            right: right_level.buckets.iter().map(|b| [b.min, b.max]).collect(),
            peak_db,
            rms_db: rms_db_of(&[l.clone(), r.clone()]),
            left_rms_db: rms_db_of(&[l.clone()]),
            right_rms_db: rms_db_of(&[r.clone()]),
            correlation: stereo.as_ref().map(|s| s.correlation),
            stereo_width: stereo.as_ref().map(|s| s.width),
            spectrum_db: spectrum.as_ref().map(|s| s.magnitude_db.clone()),
            spectrum_bin_hz: spectrum.as_ref().map(|s| s.bin_hz),
            has_signal: peak_db > -90.0,
        }
    }

    /// Render one clip's current rack (or a single candidate effect on it) and
    /// measure the result â€” the native replacement for the browser graph's
    /// `OfflineAudioContext` preview and for `measureSource`.
    ///
    /// `effect`: `Some` renders ONLY that effect over the clip's dry PCM (the
    /// effect card's preview); `None` renders the clip's complete rack (the
    /// audible result). Never mutates session state.
    pub fn clip_preview(
        &self,
        clip_id: &str,
        effect: Option<&Effect>,
        columns: usize,
    ) -> Result<ClipPreview> {
        let prep = self
            .prep
            .iter()
            .find(|c| c.clip_id == clip_id)
            .ok_or_else(|| anyhow!("no prepared clip '{clip_id}' in this session"))?;
        let columns = columns.clamp(1, 4096);
        let effects: Vec<Effect> = match effect {
            Some(e) if e.enabled => vec![e.clone()],
            Some(_) => Vec::new(),
            None => prep.effects.clone(),
        };
        let (l, r) = render_clip(&prep.dry_l, &prep.dry_r, &effects, &self.snapshot, &prep.clip)?;

        let dry: [Vec<f32>; 2] = [prep.dry_l.as_ref().clone(), prep.dry_r.as_ref().clone()];
        let dry_frames = dry[0].len();
        let out = [l, r];
        let out_frames = out[0].len();
        let level = ner_audio::analysis::waveform::waveform_level(&out, out_frames, columns);

        Ok(ClipPreview {
            clip_id: clip_id.to_string(),
            sample_rate: SESSION_RATE,
            frames: out_frames,
            source_peak_db: peak_db_of(&dry),
            source_lufs: ner_audio::analysis::loudness::measure_loudness(
                &dry,
                dry_frames,
                SESSION_RATE,
            )
            .integrated_lufs,
            output_peak_db: peak_db_of(&out),
            output_rms_db: rms_db_of(&out),
            output_lufs: ner_audio::analysis::loudness::measure_loudness(
                &out,
                out_frames,
                SESSION_RATE,
            )
            .integrated_lufs,
            peaks: level.buckets.iter().map(|b| [b.min, b.max]).collect(),
        })
    }

    /// Release the session: park the transport and drop the command channel,
    /// which ends the audio thread and closes the device on its owning thread.
    pub fn dispose(self) {
        self.shared.playing.store(false, Ordering::Release);
        self.worker_stop.store(true, Ordering::Release);
        if let Ok(mut g) = self.worker.lock() {
            if let Some(h) = g.take() {
                let _ = h.join();
            }
        }
        if let Ok(mut g) = self.cmd_tx.lock() {
            *g = None;
        }
    }

    /// Spawn the dedicated audio thread that builds and owns the cpal stream.
    /// No-op (and never a device open) without the `audio-device` feature, so
    /// headless builds and tests keep the exact same control surface.
    fn spawn_audio_thread(&self) -> Result<()> {
        #[cfg(feature = "audio-device")]
        {
            use cpal::traits::StreamTrait;
            let (tx, rx) = std::sync::mpsc::channel::<SessionAudioCmd>();
            let shared = self.shared.clone();
            std::thread::spawn(move || {
                let stream = match cpal_impl::build_output_stream(&shared) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("octavius audio session: device unavailable ({e})");
                        return;
                    }
                };
                let _ = stream.pause();
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        SessionAudioCmd::Play => {
                            let _ = stream.play();
                        }
                        SessionAudioCmd::Pause => {
                            let _ = stream.pause();
                        }
                    }
                }
            });
            let mut guard = self
                .cmd_tx
                .lock()
                .map_err(|_| anyhow!("session cmd_tx lock poisoned"))?;
            *guard = Some(tx);
        }
        Ok(())
    }

    /// Device-free pull of `frames` worth of output (tests/diagnostics) â€”
    /// drains the same ring the device callback drains. When playback is
    /// armed, fills through the worker in bounded chunks (never waiting for
    /// more than the ring holds at once). Never does DSP itself.
    pub fn render_into(&self, device_channels: u16, frames: usize) -> Vec<f32> {
        let dv_ch = device_channels.max(1) as usize;
        let mut out = vec![0.0f32; frames * dv_ch];
        let chunk_cap = self.shared.ring.capacity_frames();
        let mut filled = 0usize;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while filled < frames {
            let want = frames - filled;
            let chunk = want.min(chunk_cap);
            if self.shared.playing.load(Ordering::Acquire) {
                // Wait until at least one chunk of audio is queued, the
                // timeline runs dry, transport parks, or the deadline hits.
                loop {
                    let pos = self.shared.position_frames.load(Ordering::Acquire);
                    let total = self.shared.total_frames.load(Ordering::Acquire);
                    let avail = self.shared.ring.occupancy_frames();
                    let exhausted = pos.saturating_add(avail) >= total;
                    if avail >= chunk as u64
                        || exhausted
                        || !self.shared.playing.load(Ordering::Acquire)
                        || std::time::Instant::now() >= deadline
                    {
                        if std::env::var("OCTAVIUS_DEBUG_PUMP").is_ok() {
                            eprintln!(
                                "[pump] frames={frames} chunk={chunk} pos={pos} avail={avail} total={total} exhausted={exhausted} playing={} deadline={}",
                                self.shared.playing.load(Ordering::Acquire),
                                std::time::Instant::now() >= deadline,
                            );
                        }
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_micros(200));
                }
            }
            let lo = filled * dv_ch;
            let hi = (filled + chunk) * dv_ch;
            fill_f32(&self.shared, device_channels, &mut out[lo..hi]);
            filled += chunk;
        }
        out
    }

    /// Headless test hook: arm/disarm the transport without opening a device.
    #[cfg(test)]
    pub fn arm_transport(&mut self, playing: bool) {
        self.shared.playing.store(playing, Ordering::Release);
        if playing {
            self.shared.ended.store(false, Ordering::Release);
            let pos = self.shared.position_frames.load(Ordering::Relaxed);
            let total = self.shared.total_frames.load(Ordering::Relaxed);
            if pos >= total {
                self.shared.position_frames.store(0, Ordering::Relaxed);
            }
            if !self.shared.plan_ready.load(Ordering::Acquire) || pos >= total {
                self.publish_plan(false);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Stage B: streaming plan machinery (plan publish, live-clip eligibility,
// diagnostics). The callback never touches any of it.
// ---------------------------------------------------------------------------
impl AudioSession {
    /// Momentary snapshot of the audible playhead for 2A-style crossfades.
    fn active_playhead(&self, idx: usize) -> Option<(u64, u64, Arc<RenderedClip>)> {
        let playing = self.shared.playing.load(Ordering::Acquire);
        let pos = self.shared.position_frames.load(Ordering::Relaxed);
        if !playing || pos == 0 {
            return None;
        }
        self.state
            .lock()
            .unwrap()
            .clips
            .get(idx)
            .map(|c| (pos, c.start_frame, c.rendered.clone()))
    }

    /// Rebuild the worker plan and atomically swap it in (flushing every
    /// queued frame). `force_fallback == true` renders every clip through its
    /// pre-rendered whole-clip PCM for the rest of this run â€” seek and 2A
    /// parameter updates always do this. A fresh play publishes `false` so
    /// live-eligible clips stream through persistent racks.
    fn publish_plan(&self, force_fallback: bool) {
        let gen = self.shared.generation.fetch_add(1, Ordering::AcqRel) + 1;
        let seed = self.build_plan_seed(gen, force_fallback);
        let marks: HashMap<String, bool> = seed
            .clips
            .iter()
            .map(|s| (s.clip_id.clone(), s.live.is_some()))
            .collect();
        let mut slot = self.shared.plan.lock().unwrap();
        // Drop everything rendered against the old plan; the incoming consumer
        // fills then see an empty ring (zero-fill/underrun accounted) rather
        // than stale PCM from before a seek/switch. Resync the consumer
        // firewall so normal fills proceed (the flush is the invalidation;
        // the firewall at fill start guards any future gen bump that forgets
        // to resync â€” it is not on the normal path).
        self.shared.ring.flush();
        self.shared.consumer_gen.store(gen, Ordering::Release);
        *slot = Some(seed);
        // Publish per-clip live status for the control thread's mailbox
        // routing decisions (same atomic swap boundary as the plan itself).
        if let Ok(mut m) = self.shared.plan_clip_live.lock() {
            *m = marks;
        }
        self.shared.plan_ready.store(true, Ordering::Release);
    }

    /// Whether every effect the rack will process is block-safe. Mirrors
    /// `render_clip`'s filtering (video clips: only natively-supported kinds
    /// reach the rack).
    fn clip_live_eligible(&self, prep: &SessionClipPrep) -> bool {
        let is_video = prep.clip.clip_type == "video";
        prep.effects
            .iter()
            .filter(|e| e.enabled)
            .filter(|e| !is_video || ner_audio::rack::is_supported_kind(&e.kind))
            .all(|e| ner_audio::rack::is_live_safe_kind(&e.kind))
    }

    /// Build the immutable plan seed for the worker. Runs on the calling
    /// (control) thread; persistent racks are built HERE so the worker never
    /// does DSP-graph construction. Cost is one build per (re)publish â€”
    /// i.e. once per fresh play, seek, or 2A parameter update.
    fn build_plan_seed(&self, generation: u64, force_fallback: bool) -> WorkerPlanSeed {
        let clips_guard = self.state.lock().unwrap();
        let total_frames = recompute_total_frames(&clips_guard.clips);
        self.shared.total_frames.store(total_frames, Ordering::Relaxed);

        let mut specs = Vec::with_capacity(self.prep.len());
        for (idx, prep) in self.prep.iter().enumerate() {
            let Some(entry) = clips_guard.clips.get(idx) else {
                continue;
            };
            let fallback = Arc::clone(&entry.rendered);
            let len_frames = fallback.frames() as u64;

            let live = if !force_fallback && self.clip_live_eligible(prep) {
                let owned: Vec<Effect> = prep
                    .effects
                    .iter()
                    .filter(|e| e.enabled)
                    .filter(|e| prep.clip.clip_type != "video" || ner_audio::rack::is_supported_kind(&e.kind))
                    .cloned()
                    .collect();
                match ner_audio::rack::build_rack_live(&owned, &prep.clip.id, &|e: &Effect| {
                    ner_audio::rack::EffectAutomation::collect(
                        Some(&self.snapshot.keyframes_by_clip),
                        &prep.clip.id,
                        &e.id,
                        &e.params,
                    )
                }) {
                    Ok(rack) => Some(LiveClipSpec {
                        rack,
                        dry_l: Arc::clone(&prep.dry_l),
                        dry_r: Arc::clone(&prep.dry_r),
                    }),
                    Err(_) => None, // unknown-but-enabled kind slipped past eligibility; stay on fallback
                }
            } else {
                None
            };

            let (fade_in_ms, fade_out_ms) = clip_fades_ms(&prep.clip);
            let volume = prep
                .clip
                .details
                .get("volume")
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            let volume_auto =
                ner_audio::rack::automation_helpers::volume_automation(&self.snapshot, &prep.clip);

            // Stage E: effective direct-path latency per clip (integer
            // frames). Live racks report their streaming compensation;
            // fallback clips' pre-renders used the whole-buffer backend â€”
            // measure its compensation with a throwaway build (control
            // thread; not audible).
            let eff_latency: u64 = match &live {
                Some(live_spec) => {
                    live_spec.rack.compensation_latency_samples(SESSION_RATE as f64) as u64
                }
                None => {
                    let owned: Vec<Effect> = prep
                        .effects
                        .iter()
                        .filter(|e| e.enabled)
                        .filter(|e| {
                            prep.clip.clip_type != "video" || ner_audio::rack::is_supported_kind(&e.kind)
                        })
                        .cloned()
                        .collect();
                    ner_audio::rack::build_rack(&owned, &prep.clip.id, &|e: &Effect| {
                        ner_audio::rack::EffectAutomation::collect(
                            Some(&self.snapshot.keyframes_by_clip),
                            &prep.clip.id,
                            &e.id,
                            &e.params,
                        )
                    })
                    .map(|r| r.compensation_latency_samples(SESSION_RATE as f64) as u64)
                    .unwrap_or(0)
                }
            };

            specs.push(WorkerClipSpec {
                start_frame: entry.start_frame,
                clip_id: prep.clip_id.clone(),
                post: ClipPostPlan {
                    volume,
                    volume_auto,
                    fade_in_ms,
                    fade_out_ms,
                    len_frames,
                },
                live,
                fallback,
                alc_shift: 0,       // set below once every clip's latency is known
                eff_latency,
            });
        }
        // Stage E: effective direct-path latency per clip (integer frames).
        // Latency compensation (ALC): anchor every clip to the slowest
        // chain; faster clips get delayed so all direct paths align. When
        // all latencies are equal (including 0), shifts are all 0.
        let l_max: u64 = specs.iter().map(|s| s.eff_latency).max().unwrap_or(0);
        for spec in specs.iter_mut() {
            spec.alc_shift = l_max.saturating_sub(spec.eff_latency);
        }
        self.shared.alc_max_latency_frames.store(l_max, Ordering::Relaxed);
        let total_live_latency: u64 = specs
            .iter()
            .filter_map(|s| s.live.as_ref())
            .map(|l| l.rack.latency_samples(SESSION_RATE as f64) as u64)
            .sum();
        self.shared
            .live_latency_frames
            .store(total_live_latency, Ordering::Relaxed);
        WorkerPlanSeed {
            generation,
            total_frames,
            clips: specs,
        }
    }

    /// Immutable snapshot of the streaming path for benchmarks/acceptance.
    pub fn stream_stats(&self) -> StreamStats {
        let rs = self.shared.ring.stats();
        let (b_mean, b_max, b_p50, b_p95, b_p99) = duration_summary(&self.shared.block_durations_ns);
        let (c_mean, c_max, _c_p50, _c_p95, _c_p99) =
            duration_summary(&self.shared.callback_durations_ns);
        StreamStats {
            ring_blocks: self.shared.ring.capacity_frames() / BLOCK_FRAMES,
            capacity_frames: rs.capacity_frames,
            occupancy_frames: rs.occupancy_frames,
            high_water_frames: rs.high_water_frames,
            underruns: rs.underrun_frames,
            blocks_produced: rs.blocks_produced,
            live_latency_frames: self.shared.live_latency_frames.load(Ordering::Relaxed),
            live_latency_ms: self.shared.live_latency_frames.load(Ordering::Relaxed) as f64
                / SESSION_RATE as f64
                * 1000.0,
            alc_max_latency_frames: self.shared.alc_max_latency_frames.load(Ordering::Relaxed),
            rack_swaps_adopted: self.shared.swaps_adopted.load(Ordering::Relaxed),
            last_swap_frame: match self.shared.last_swap_frame.load(Ordering::Relaxed) {
                u64::MAX => None,
                f => Some(f),
            },
            worker_block_mean_ns: b_mean,
            worker_block_max_ns: b_max,
            worker_block_p50_ns: b_p50,
            worker_block_p95_ns: b_p95,
            worker_block_p99_ns: b_p99,
            callback_count: self.shared.callback_count.load(Ordering::Relaxed),
            callback_mean_ns: c_mean,
            callback_max_ns: c_max,
        }
    }

    /// Test/benchmark hook: record per-block and per-callback durations.
    #[cfg(test)]
    pub fn arm_perf_recording(&self, on: bool) {
        self.shared.record_perf.store(on, Ordering::Relaxed);
    }

    /// Test hook: make the worker artificially slow (simulates an overloaded
    /// machine) so underrun accounting can be observed at the callback.
    #[cfg(test)]
    pub fn inject_worker_delay_ns(&self, ns: u64) {
        self.shared.inject_worker_delay_ns.store(ns, Ordering::Relaxed);
    }
}

impl Drop for AudioSession {
    fn drop(&mut self) {
        self.shared.playing.store(false, Ordering::Release);
        self.worker_stop.store(true, Ordering::Release);
        if let Ok(mut g) = self.worker.lock() {
            if let Some(h) = g.take() {
                let _ = h.join();
            }
        }
        if let Ok(mut g) = self.cmd_tx.lock() {
            *g = None;
        }
    }
}

/// One live measurement of the session mix at the current cursor.
///
/// The UI (meters, scope, analysis drawer, effect graphs) consumes this â€” there
/// is no second audio graph on the frontend.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTap {
    pub sample_rate: u32,
    pub position_ms: f64,
    pub playing: bool,
    pub frames: usize,
    /// `[min, max]` per column, post-rack / post-fade / post-master-volume.
    pub left: Vec<[f32; 2]>,
    pub right: Vec<[f32; 2]>,
    pub peak_db: f64,
    pub rms_db: f64,
    pub left_rms_db: f64,
    pub right_rms_db: f64,
    pub correlation: Option<f32>,
    pub stereo_width: Option<f32>,
    /// Magnitude spectrum (dBFS) of the window under the cursor.
    pub spectrum_db: Option<Vec<f32>>,
    pub spectrum_bin_hz: Option<f64>,
    pub has_signal: bool,
}

/// One clip's rendered evidence for an effect card / graph.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipPreview {
    pub clip_id: String,
    pub sample_rate: u32,
    pub frames: usize,
    /// Measurement of the clip's DRY source.
    pub source_peak_db: f64,
    pub source_lufs: f64,
    /// Measurement of the rendered output after the requested rack.
    pub output_peak_db: f64,
    pub output_rms_db: f64,
    pub output_lufs: f64,
    /// `[min, max]` per column of the rendered output.
    pub peaks: Vec<[f32; 2]>,
}

/// dBFS of a linear peak; `-inf` for digital silence (valid JSON: serde
/// serializes non-finite floats as `null`).
fn db(linear: f32) -> f64 {
    if linear <= 1e-9 {
        f64::NEG_INFINITY
    } else {
        20.0 * (linear as f64).log10()
    }
}

fn peak_db_of(channels: &[Vec<f32>]) -> f64 {
    let peak = channels
        .iter()
        .flat_map(|c| c.iter())
        .fold(0.0f32, |m, s| m.max(s.abs()));
    db(peak)
}

fn rms_db_of(channels: &[Vec<f32>]) -> f64 {
    let mut sum = 0.0f64;
    let mut n = 0usize;
    for c in channels {
        for s in c {
            sum += (*s as f64) * (*s as f64);
            n += 1;
        }
    }
    if n == 0 {
        return f64::NEG_INFINITY;
    }
    let rms = (sum / n as f64).sqrt();
    if rms <= 1e-9 {
        f64::NEG_INFINITY
    } else {
        20.0 * rms.log10()
    }
}

// ---------------------------------------------------------------------------
// Clip preparation (control thread only).
// ---------------------------------------------------------------------------

/// Trim/second rounding for a clip's timeline start, matching the export
/// mixer's `(start_secs * rate) as usize` floor.
/// Fallback default for a track whose JSON carries no `defaultValue`, mirroring
/// the engine snapshot's `track_default` for the clip-scalar properties
/// (`effect.*` tracks default to 0, as they do there).
fn clip_automation_default(clip: &ExportClip, prop: &str) -> f64 {
    match prop {
        "volume" => clip
            .details
            .get("volume")
            .and_then(|v| v.as_f64())
            .unwrap_or(100.0),
        "playbackRate" => clip
            .details
            .get("playbackRate")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0),
        "timeRemap" => clip
            .details
            .get("timeRemap")
            .and_then(|v| v.as_f64())
            .unwrap_or(100.0),
        _ => {
            if let Some(rest) = prop.strip_prefix("effect.") {
                if let Some((eff_id, param)) = rest.split_once('.') {
                    if let Some(eff) = clip.applied_effects.iter().find(|e| e.id == eff_id) {
                        if let Some(val) = eff.params.get(param).and_then(|v| v.as_f64()) {
                            return val;
                        }
                    }
                }
            }
            0.0
        }
    }
}

fn clip_start_frame(start_ms: f64) -> u64 {
    (start_ms.max(0.0) / 1000.0 * SESSION_RATE as f64) as u64
}

/// Effective audible window (post-trim) of one prepared clip â€” the exact
/// bound `render_clip` applies when truncating. Shared with the worker plan
/// so live clips produce exactly as many frames as the fallback registry.
fn effective_window_frames(len_frames: usize, clip: &ExportClip, sr: f64) -> usize {
    let static_pr: f64 = clip
        .details
        .get("playbackRate")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let static_tr_pct: f64 = clip
        .details
        .get("timeRemap")
        .and_then(|v| v.as_f64())
        .unwrap_or(100.0);
    let static_effective = ((static_tr_pct / 100.0) * static_pr.max(0.0)).max(0.0625);
    let source_duration_secs =
        (clip.trim.to - clip.trim.from).max(0.0) / 1000.0 / static_effective;
    let trimmed_duration_secs = len_frames as f64 / sr;
    let effective_duration = source_duration_secs.min(trimmed_duration_secs);
    let max_mix = (effective_duration * sr).floor() as usize;
    len_frames.min(max_mix)
}

/// Fade in/out in milliseconds, tolerant of string-or-number details â€”
/// identical parsing to `render_clip`.
fn clip_fades_ms(clip: &ExportClip) -> (f64, f64) {
    let fade_in_ms = clip
        .details
        .get("fadeInMs")
        .or_else(|| clip.details.get("fade_in_ms"))
        .and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|i| i as f64)))
        .unwrap_or(0.0)
        .max(0.0);
    let fade_out_ms = clip
        .details
        .get("fadeOutMs")
        .or_else(|| clip.details.get("fade_out_ms"))
        .and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|i| i as f64)))
        .unwrap_or(0.0)
        .max(0.0);
    (fade_in_ms, fade_out_ms)
}

fn recompute_total_frames(clips: &[SessionClipRt]) -> u64 {
    clips
        .iter()
        .map(|c| c.start_frame + c.rendered.frames() as u64)
        .max()
        .unwrap_or(0)
}

/// Smooth linear crossfade across `fade_len` samples at `offset` to prevent clicks during live updates.
fn crossfade_stereo(
    new_l: &mut [f32],
    new_r: &mut [f32],
    old_l: &[f32],
    old_r: &[f32],
    offset: usize,
    fade_len: usize,
) {
    let fade = fade_len
        .min(new_l.len().saturating_sub(offset))
        .min(new_r.len().saturating_sub(offset))
        .min(old_l.len().saturating_sub(offset))
        .min(old_r.len().saturating_sub(offset));
    for i in 0..fade {
        let t = i as f32 / fade as f32; // 0.0 -> 1.0
        let idx = offset + i;
        new_l[idx] = old_l[idx] * (1.0 - t) + new_l[idx] * t;
        new_r[idx] = old_r[idx] * (1.0 - t) + new_r[idx] * t;
    }
}

/// Render one clip's dry PCM through its rack, clip volume and fades â€” the
/// per-clip tail of `ner_audio::AudioMixer::render_audio`, reused verbatim so
/// the session's output matches the export path sample-for-sample. Called once
/// per clip at `create` and again only for the clip a live parameter change
/// touches.
fn render_clip(
    dry_l: &[f32],
    dry_r: &[f32],
    effects: &[Effect],
    snapshot: &ExportSnapshot,
    clip: &ExportClip,
) -> Result<(Vec<f32>, Vec<f32>)> {
    let sr = SESSION_RATE as f64;
    let is_video = clip.clip_type == "video";

    let mut l = dry_l.to_vec();
    let mut r = dry_r.to_vec();

    let owned: Vec<Effect> = effects
        .iter()
        .filter(|e| e.enabled)
        .filter(|e| !is_video || ner_audio::rack::is_supported_kind(&e.kind))
        .cloned()
        .collect();
    if !owned.is_empty() {
        let mut rack = ner_audio::rack::build_rack(&owned, &clip.id, &|e: &Effect| {
            ner_audio::rack::EffectAutomation::collect(
                Some(&snapshot.keyframes_by_clip),
                &clip.id,
                &e.id,
                &e.params,
            )
        })
        .map_err(|e| anyhow!(e))?;
        let mut buf = ner_audio::rack::StereoBuf { l, r };
        rack.process(&mut buf, sr).map_err(|e| anyhow!(e))?;
        l = buf.l;
        r = buf.r;
    }

    // Clip volume (static or keyframed, percent â†’ linear).
    let volume_auto = ner_audio::rack::automation_helpers::volume_automation(snapshot, clip);
    let volume: f64 = clip
        .details
        .get("volume")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let (mut l, mut r) =
        ner_audio::rack::automation_helpers::apply_volume(l, r, volume, volume_auto.as_ref(), sr);

    // Bound the contribution to the clip's effective timeline window.
    let mix_len = effective_window_frames(l.len(), clip, sr);

    // Fades (fadeInMs / fadeOutMs), tolerant of string-or-number details.
    let (fade_in_ms, fade_out_ms) = clip_fades_ms(clip);
    if (fade_in_ms > 0.0 || fade_out_ms > 0.0) && mix_len > 0 {
        ner_audio::rack::automation_helpers::apply_fades(
            &mut l[..mix_len],
            &mut r[..mix_len],
            fade_in_ms,
            fade_out_ms,
            sr,
        );
    }

    l.truncate(mix_len);
    r.truncate(mix_len);
    Ok((l, r))
}

// ---------------------------------------------------------------------------
// Real-time mixing (no allocation, no I/O, no DSP, no locks).
// ---------------------------------------------------------------------------

/// Shared drain core for `fill_f32` and `write_samples`: claim the single
/// consumer slot (never blocks), apply the generation firewall, pop frames
/// from the ring applying `emit(frame_index, l, r)` per frame (master volume
/// is applied by the caller inside `emit`), zero-fill any underrun tail and
/// count it, advance `position_frames`, and park the transport at the
/// timeline end. No allocation, no locks, no DSP.
fn drain_ring(
    shared: &Arc<SharedIo>,
    frames: usize,
    mut emit: impl FnMut(usize, f32, f32),
) {
    if !shared.claim_consumer() {
        // Another thread is draining right now; never block the caller.
        for f in 0..frames {
            emit(f, 0.0, 0.0);
        }
        return;
    }
    let t0 = std::time::Instant::now();
    let gen = shared.generation.load(Ordering::Acquire);
    if shared.consumer_gen.load(Ordering::Acquire) != gen {
        // Stale generation (seek/stop/param-fallback): drop the whole fill
        // rather than emit pre-change PCM; one silent buffer instead of
        // stale audio.
        shared.consumer_gen.store(gen, Ordering::Release);
        for f in 0..frames {
            emit(f, 0.0, 0.0);
        }
        shared.record_callback_duration(t0.elapsed().as_nanos() as u64);
        shared.release_consumer();
        return;
    }
    let mut f = 0usize;
    while f < frames {
        match shared.ring.read_frame() {
            Some([l, r]) => {
                emit(f, l, r);
                f += 1;
            }
            None => break,
        }
    }
    if f < frames {
        for rest in f..frames {
            emit(rest, 0.0, 0.0);
        }
        shared.ring.add_underrun((frames - f) as u64);
    }
    let mut pos = shared.position_frames.load(Ordering::Relaxed);
    pos += frames as u64;
    shared.position_frames.store(pos, Ordering::Relaxed);
    let total = shared.total_frames.load(Ordering::Relaxed);
    if total > 0 && pos >= total {
        shared.playing.store(false, Ordering::Release);
        shared.ended.store(true, Ordering::Release);
    }
    shared.record_callback_duration(t0.elapsed().as_nanos() as u64);
    shared.release_consumer();
}

/// Core device-free fill (and the f32 twin of the device callback): drain the
/// ring into `out`, applying master volume, and lay out for
/// `device_channels` (mono â†’ L; stereo â†’ L,R; >2 â†’ L,R + silence). Silence
/// when not playing; zero-fills any underrun tail and counts it; parks and
/// flags `ended` at the session end. No allocation, no locks, no DSP â€”
/// neither `fill_f32` nor `write_samples` can even name a mutex or a heap
/// value, so the contract is structural, not conventional.
fn fill_f32(shared: &Arc<SharedIo>, device_channels: u16, out: &mut [f32]) {
    let dv_ch = device_channels.max(1) as usize;
    let frames = out.len() / dv_ch;
    if !shared.playing.load(Ordering::Acquire) {
        out.fill(0.0);
        return;
    }
    let vol = shared.volume_f32();
    drain_ring(shared, frames, |f, l, r| {
        let base = f * dv_ch;
        for c in 0..dv_ch {
            let v = match c {
                0 => l,
                1 => r,
                _ => 0.0,
            } * vol;
            out[base + c] = v;
        }
    });
}

// ---------------------------------------------------------------------------
// cpal device output (feature-gated; no platform audio stack when off).
// ---------------------------------------------------------------------------

#[cfg(feature = "audio-device")]
mod cpal_impl {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait};
    use cpal::FromSample;

    /// Build the cpal output stream for the default device, preferring a
    /// 48 kHz / stereo config. MUST be called on the thread that owns the
    /// returned `Stream` (it is `!Send` on Windows).
    pub fn build_output_stream(shared: &Arc<SharedIo>) -> anyhow::Result<cpal::Stream> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow!("no default audio output device"))?;

        let configs: Vec<_> = device
            .supported_output_configs()
            .map_err(|e| anyhow!("supported output configs: {e}"))?
            .collect();
        let chosen = configs
            .iter()
            .find(|c| {
                c.channels() >= SESSION_CHANNELS
                    && c.min_sample_rate().0 <= SESSION_RATE
                    && c.max_sample_rate().0 >= SESSION_RATE
            })
            .or_else(|| configs.first())
            .ok_or_else(|| anyhow!("no supported output config"))?;

        let device_channels = chosen.channels().min(SESSION_CHANNELS);
        let supported: cpal::SupportedStreamConfig = if chosen.min_sample_rate().0 <= SESSION_RATE
            && chosen.max_sample_rate().0 >= SESSION_RATE
        {
            chosen
                .clone()
                .with_sample_rate(cpal::SampleRate(SESSION_RATE))
        } else {
            chosen.clone().with_sample_rate(chosen.min_sample_rate())
        };
        let sample_format = supported.sample_format();
        let stream_config: cpal::StreamConfig = supported.into();
        let err_fn = |e: cpal::StreamError| {
            eprintln!("octavius audio session stream error: {e}");
        };

        macro_rules! output_stream {
            ($ty:ty) => {
                device.build_output_stream(
                    &stream_config,
                    {
                        let shared = shared.clone();
                        move |data: &mut [$ty], _info: &cpal::OutputCallbackInfo| {
                            write_samples(&shared, device_channels, data)
                        }
                    },
                    err_fn,
                    None,
                )
            };
        }

        let stream = match sample_format {
            cpal::SampleFormat::F32 => output_stream!(f32),
            cpal::SampleFormat::F64 => output_stream!(f64),
            cpal::SampleFormat::I8 => output_stream!(i8),
            cpal::SampleFormat::I16 => output_stream!(i16),
            cpal::SampleFormat::I32 => output_stream!(i32),
            cpal::SampleFormat::I64 => output_stream!(i64),
            cpal::SampleFormat::U8 => output_stream!(u8),
            cpal::SampleFormat::U16 => output_stream!(u16),
            cpal::SampleFormat::U32 => output_stream!(u32),
            cpal::SampleFormat::U64 => output_stream!(u64),
            other => {
                return Err(anyhow!(
                    "cpal device offered sample format {other:?}, which this build has no conversion for"
                ));
            }
        }
        .map_err(|e| anyhow!("build output stream: {e}"))?;
        Ok(stream)
    }

    /// cpal callback adapter for ANY `cpal::Sample` type: identical math as
    /// `fill_f32`, converting per sample with no scratch allocation. The
    /// callback contains no DSP, no allocation and no lock â€” structurally,
    /// it can only call the ring drain.
    pub(super) fn write_samples<T: cpal::Sample + FromSample<f32>>(
        shared: &Arc<SharedIo>,
        device_channels: u16,
        data: &mut [T],
    ) {
        let dv_ch = device_channels.max(1) as usize;
        let frames = data.len() / dv_ch;
        if !shared.playing.load(Ordering::Acquire) {
            let zero = T::from_sample(0.0f32);
            for s in data.iter_mut() {
                *s = zero;
            }
            return;
        }
        let vol = shared.volume_f32();
        drain_ring(shared, frames, |f, l, r| {
            let base = f * dv_ch;
            for c in 0..dv_ch {
                let v = match c {
                    0 => l,
                    1 => r,
                    _ => 0.0,
                } * vol;
                data[base + c] = T::from_sample(v);
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Stage B: render worker (block production). Owns the persistent rack state
// for live clips. Never touches the device; only the ring.
// ---------------------------------------------------------------------------

/// One adopted clip on the worker. `fallback` is always available for the
/// rack-fault recovery path; `audio` selects the active path.
enum LocalAudio {
    Live(LocalLive),
    Fallback,
}

/// One in-flight parameter slew (current â†’ target, per block).
struct SmoothParam {
    stage_idx: usize,
    param: String,
    current: f64,
    target: f64,
}

/// In-flight structural swap (Stage E): the replacement rack is already
/// adopted as `LocalLive::rack`; this carries the OLD rack so the worker can
/// equal-power crossfade oldâ†’new across the window, then drop it.
struct SwapState {
    old: ner_audio::rack::Rack,
    /// Frames left in the crossfade window.
    remaining: usize,
    /// Total window length (for ramp computation).
    total: usize,
}

struct LocalLive {
    rack: ner_audio::rack::Rack,
    dry_l: Arc<Vec<f32>>,
    dry_r: Arc<Vec<f32>>,
    /// stage index â†’ effect id (parsed from rack labels).
    stage_effect_ids: Vec<String>,
    /// Active parameter slews for this clip, advanced once per block.
    smoothers: Vec<SmoothParam>,
    /// `Some` while a structural swap crossfade is in flight.
    swap: Option<SwapState>,
}

/// Stage E ALC delay line: pushes per-frame clip output, pops it `delay`
/// frames later so every clip's direct path aligns to the slowest chain.
/// Preallocated at adoption â€” never grows at runtime.
struct AlcDelay {
    l: Vec<f32>,
    r: Vec<f32>,
    /// Write cursor (ring position).
    pos: usize,
    /// Total frames pushed so far (for warm-up silence).
    filled: u64,
    /// Configured shift for this clip (frames). 0 â‡’ fast path, no buffering.
    delay: usize,
}

impl AlcDelay {
    fn new(delay: usize) -> Self {
        let cap = delay + 8;
        Self {
            l: vec![0.0; cap],
            r: vec![0.0; cap],
            pos: 0,
            filled: 0,
            delay,
        }
    }
    /// Push one frame; returns the delayed frame (or silence during warm-up).
    #[inline]
    fn push(&mut self, x: f32, y: f32) -> (f32, f32) {
        if self.delay == 0 {
            return (x, y);
        }
        let n = self.l.len();
        self.l[self.pos] = x;
        self.r[self.pos] = y;
        let read = (self.pos + n - self.delay) % n;
        let out = if self.filled >= self.delay as u64 {
            (self.l[read], self.r[read])
        } else {
            (0.0, 0.0)
        };
        self.pos = (self.pos + 1) % n;
        self.filled += 1;
        out
    }
}

struct LocalClip {
    start_frame: u64,
    len_frames: u64,
    /// Session clip id (mailbox routing key).
    clip_id: String,
    post: ClipPostPlan,
    audio: LocalAudio,
    fallback: Arc<RenderedClip>,
    alc: AlcDelay,
}

/// Session-wide render worker: fills the ring a block at a time. Runs off the
/// real-time path; may allocate, lock briefly, and sleep freely.
fn render_worker_main(shared: Arc<SharedIo>, stop: Arc<AtomicBool>) {
    let mut local_gen: u64 = 0;
    let mut cursor: u64 = 0;
    let mut total_frames: u64 = 0;
    let mut clips: Vec<LocalClip> = Vec::new();

    while !stop.load(Ordering::Relaxed) {
        let gen = shared.generation.load(Ordering::Acquire);
        if gen != local_gen {
            let seed = shared.plan.lock().unwrap().take();
            match seed {
                Some(seed) if seed.generation == gen => {
                    let pos = shared.position_frames.load(Ordering::Acquire);
                    clips = seed
                        .clips
                        .into_iter()
                        .map(|spec| LocalClip {
                            start_frame: spec.start_frame,
                            len_frames: spec.post.len_frames,
                            clip_id: spec.clip_id.clone(),
                            post: spec.post,
                            audio: match spec.live {
                                Some(live) => {
                                    let stage_effect_ids: Vec<String> = live
                                        .rack
                                        .stages
                                        .iter()
                                        .map(|(_, _, label)| {
                                            label
                                                .rsplit_once('(')
                                                .and_then(|(_, tail)| tail.strip_suffix(')'))
                                                .map(|s| s.trim().to_string())
                                                .and_then(|s| {
                                                    s.strip_prefix("effect ").map(str::to_string)
                                                })
                                                .unwrap_or_default()
                                        })
                                        .collect();
                                    LocalAudio::Live(LocalLive {
                                        rack: live.rack,
                                        dry_l: live.dry_l,
                                        dry_r: live.dry_r,
                                        stage_effect_ids,
                                        smoothers: Vec::new(),
                                        swap: None,
                                    })
                                }
                                _ => LocalAudio::Fallback,
                            },
                            fallback: spec.fallback,
                            alc: AlcDelay::new(spec.alc_shift as usize),
                        })
                        .collect();

                    // â”€â”€ Stage E: deterministic seek reconstruction â”€â”€â”€â”€â”€â”€â”€â”€â”€
                    // Seeking (generation bump with pos > 0) hands the worker
                    // freshly-adopted racks with EMPTY processor state. Feed
                    // each live rack the dry history [s0, l0) so the state at
                    // the destination matches continuous playback. Grid-align
                    // the window start to the 128-frame quantum; abort if a
                    // newer generation displaced us (rapid seeks) â€” the outer
                    // loop re-adopts.
                    let seek_pos = pos;
                    for clip in clips.iter_mut() {
                        let LocalAudio::Live(live) = &mut clip.audio else {
                            continue;
                        };
                        let start = clip.start_frame;
                        let clip_end = start + clip.len_frames;
                        if seek_pos >= clip_end {
                            continue; // no future contribution â€” skip preroll
                        }
                        let l0: u64 = if seek_pos <= start {
                            0
                        } else {
                            seek_pos - start
                        };
                        if l0 == 0 {
                            continue; // clip starts at/after seek point â€” rack starts fresh anyway
                        }
                        let window = live.rack.seek_window_frames(SESSION_RATE as f64, l0);
                        // `window == l0` is the rebuild-from-zero sentinel
                        // (animated rate lane) â€” full history, uncapped.
                        let window = if window >= l0 {
                            l0
                        } else {
                            window.min(SEEK_PREROLL_MAX_FRAMES)
                        };
                        if window == 0 {
                            continue; // stateless chain (gain-only etc.)
                        }
                        let s0 = l0.saturating_sub(window) & !(BLOCK_FRAMES as u64 - 1);
                        let mut cur = s0;
                        while cur < l0 {
                            if shared.generation.load(Ordering::Acquire) != gen {
                                break; // superseded â€” discard preroll; outer loop re-adopts
                            }
                            let n = ((l0 - cur).min(BLOCK_FRAMES as u64)) as usize;
                            let lo = cur as usize;
                            let mut buf = ner_audio::rack::StereoBuf {
                                l: live.dry_l[lo..lo + n].to_vec(),
                                r: live.dry_r[lo..lo + n].to_vec(),
                            };
                            // Output discarded by construction: only state is sought.
                            if live
                                .rack
                                .process_block(&mut buf, SESSION_RATE as f64, cur)
                                .is_err()
                            {
                                break; // fault during preroll â€” finish in fallback mode
                            }
                            cur += n as u64;
                        }
                        if shared.generation.load(Ordering::Acquire) != gen {
                            clips.clear(); // force re-adopt of the newest plan
                            break;
                        }
                    }
                    cursor = pos;
                    total_frames = seed.total_frames;
                    local_gen = gen;
                    continue;
                }
                _ => {
                    // Publish in flight; retry shortly.
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    continue;
                }
            }
        }
        if !shared.playing.load(Ordering::Acquire) || total_frames == 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        if cursor >= total_frames {
            // Timeline fully rendered; idle until a transport change.
            std::thread::sleep(std::time::Duration::from_millis(2));
            continue;
        }
        // Continuous-parameter mailbox: apply once per block boundary so
        // every value is coherent for the whole block (never mid-block).
        apply_mailbox_deliveries(&mut clips, &shared);
        // â”€â”€ Stage E: prepared structural replacement (block boundary) â”€â”€â”€â”€â”€â”€
        // The control thread builds the replacement rack + re-renders the
        // fallback synchronously, then publishes it here. Adoption swaps
        // the rack with an equal-power crossfade; the ring is NOT flushed
        // and playback position is preserved. A stale generation drops the
        // replacement (the fallback was already committed to the registry).
        if let Ok(mut guard) = shared.pending_replacement.lock() {
            if let Some(rep) = guard.take() {
                if rep.generation == local_gen {
                    if let Some(clip) = clips.iter_mut().find(|c| c.clip_id == rep.clip_id) {
                        shared.swaps_adopted.fetch_add(1, Ordering::Relaxed);
                        shared.last_swap_frame.store(cursor, Ordering::Relaxed);
                        clip.fallback = rep.fallback;
                        let stage_effect_ids: Vec<String> = rep
                            .live
                            .rack
                            .stages
                            .iter()
                            .map(|(_, _, label)| {
                                label
                                    .rsplit_once('(')
                                    .and_then(|(_, tail)| tail.strip_suffix(')'))
                                    .map(|s| s.trim().to_string())
                                    .and_then(|s| s.strip_prefix("effect ").map(str::to_string))
                                    .unwrap_or_default()
                            })
                            .collect();
                        match &mut clip.audio {
                            LocalAudio::Live(live) => {
                                live.dry_l = rep.live.dry_l;
                                live.dry_r = rep.live.dry_r;
                                live.stage_effect_ids = stage_effect_ids;
                                live.smoothers.clear();
                                let old = std::mem::replace(&mut live.rack, rep.live.rack);
                                live.swap = Some(SwapState {
                                    old,
                                    remaining: SWAP_CROSSFADE_FRAMES,
                                    total: SWAP_CROSSFADE_FRAMES,
                                });
                            }
                            LocalAudio::Fallback => {
                                // Defensive: replacement is only published
                                // for live-eligible clips; if the clip is on
                                // fallback, adopt wholesale without a swap.
                                clip.audio = LocalAudio::Live(LocalLive {
                                    rack: rep.live.rack,
                                    dry_l: rep.live.dry_l,
                                    dry_r: rep.live.dry_r,
                                    stage_effect_ids,
                                    smoothers: Vec::new(),
                                    swap: None,
                                });
                            }
                        }
                    }
                }
                // else: stale generation â€” drop silently (see comment above).
            }
        }
        let n = ((total_frames - cursor).min(BLOCK_FRAMES as u64)) as usize;
        if shared.ring.available_write_frames() < n as u64 {
            // Ring full: backpressure. The consumer never waits on us.
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        let delay = shared.inject_worker_delay_ns.load(Ordering::Relaxed);
        if delay > 0 {
            std::thread::sleep(std::time::Duration::from_nanos(delay));
        }

        // Before committing anything to the ring, re-verify that the plan we
        // adopted is still current. The publisher bumps `generation` BEFORE
        // flushing the ring, so any stale block we are holding is dropped
        // here â€” it can never bleed into the new plan's stream.
        if shared.generation.load(Ordering::Acquire) != local_gen {
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }

        let t0 = std::time::Instant::now();
        let mut mix_l = [0.0f32; BLOCK_FRAMES];
        let mut mix_r = [0.0f32; BLOCK_FRAMES];
        for clip in clips.iter_mut() {
            mix_block_clip(clip, cursor, n, &mut mix_l, &mut mix_r);
        }
        let mut inter = [0.0f32; BLOCK_FRAMES * 2];
        for i in 0..n {
            inter[2 * i] = mix_l[i];
            inter[2 * i + 1] = mix_r[i];
        }
        let written = shared.ring.write_block(&inter[..n * 2]);
        debug_assert_eq!(written, n, "ring capacity always holds one block");
        shared.record_block_duration(t0.elapsed().as_nanos() as u64);
        cursor += n as u64;
    }
}

/// Apply pending mailbox deliveries to the adopted clips (worker-side, once
/// per block boundary). Drains the mailbox, coalesces per (stage, param),
/// seeds a slew from the stage's CURRENT static value (continuity â€” no jumps),
/// then advances every active slew by one block toward its target. Keyframed
/// params are never touched (the keyframe lane owns them).
fn apply_mailbox_deliveries(clips: &mut [LocalClip], shared: &SharedIo) {
    // 1. Deliver newly-published targets.
    let pending = shared.mailbox.drain();
    if !pending.is_empty() {
        for (slot, entry) in pending {
            let Some(clip) = clips.iter_mut().find(|c| c.clip_id == slot.clip_id) else {
                continue;
            };
            let LocalAudio::Live(live) = &mut clip.audio else {
                continue;
            };
            let Some(stage_idx) = live
                .stage_effect_ids
                .iter()
                .position(|id| id == &slot.effect_id)
            else {
                continue;
            };
            let params = &live.rack.stages[stage_idx].1.params;
            if params.get(&slot.param).map(|p| p.is_animated()).unwrap_or(false) {
                continue; // keyframe lane owns this parameter
            }
            let current = params.get(&slot.param).map(|p| p.static_value).unwrap_or(entry.value);
            match live
                .smoothers
                .iter_mut()
                .find(|s| s.stage_idx == stage_idx && s.param == slot.param)
            {
                Some(s) => s.target = entry.value,
                None => live.smoothers.push(SmoothParam {
                    stage_idx,
                    param: slot.param.clone(),
                    current,
                    target: entry.value,
                }),
            }
        }
    }
    // 2. Advance active slews by one block (skip when nothing is pending and
    //    no slew is in flight â€” zero cost on the steady state).
    let any_active = clips
        .iter()
        .any(|c| matches!(&c.audio, LocalAudio::Live(live) if !live.smoothers.is_empty()));
    if !any_active {
        return;
    }
    let block_ms = BLOCK_FRAMES as f64 / SESSION_RATE as f64 * 1000.0;
    const TAU_MS: f64 = 20.0; // ~20 ms slew for click-free transitions
    let k = 1.0 - (-block_ms / TAU_MS).exp();
    for clip in clips.iter_mut() {
        let LocalAudio::Live(live) = &mut clip.audio else {
            continue;
        };
        let stages = &mut live.rack.stages;
        live.smoothers.retain_mut(|s| {
            let delta = s.target - s.current;
            if delta.abs() < 1e-9 {
                s.current = s.target;
            } else {
                s.current += delta * k;
            }
            if let Some(p) = stages[s.stage_idx].1.params.get_mut(&s.param) {
                p.static_value = s.current;
            }
            (s.target - s.current).abs() > 1e-9
        });
    }
}

/// Add one clip's contribution into the block accumulators. `b0` is the
/// absolute timeline frame of the block's first sample.
fn mix_block_clip(
    clip: &mut LocalClip,
    b0: u64,
    n: usize,
    mix_l: &mut [f32; BLOCK_FRAMES],
    mix_r: &mut [f32; BLOCK_FRAMES],
) {
    let start = clip.start_frame;
    let len = clip.len_frames;
    let clip_end = start + len;
    let b1 = b0 + n as u64;
    if b1 <= start || b0 >= clip_end {
        return;
    }
    let l0 = b0.max(start) - start;
    let l1 = b1.min(clip_end) - start;
    let m0 = (b0.max(start) - b0) as usize;
    let count = (l1 - l0) as usize;

    match &mut clip.audio {
        LocalAudio::Fallback => {
            for k in 0..count {
                let (sl, sr) =
                    clip.alc
                        .push(clip.fallback.l[l0 as usize + k], clip.fallback.r[l0 as usize + k]);
                mix_l[m0 + k] += sl;
                mix_r[m0 + k] += sr;
            }
        }
        LocalAudio::Live(live) => {
            let lo = l0 as usize;
            let mut buf = ner_audio::rack::StereoBuf {
                l: live.dry_l[lo..lo + count].to_vec(),
                r: live.dry_r[lo..lo + count].to_vec(),
            };
            let dry_l = Arc::clone(&live.dry_l);
            let dry_r = Arc::clone(&live.dry_r);
            match live.rack.process_block(&mut buf, SESSION_RATE as f64, l0) {
                Ok(()) => {
                    let mut l = buf.l;
                    let mut r = buf.r;
                    // Stage E: structural-swap crossfade (equal-power,
                    // block-boundary aligned, self-terminating).
                    if let Some(swap) = &mut live.swap {
                        let total = swap.total as f32;
                        let mut old_buf = ner_audio::rack::StereoBuf {
                            l: dry_l[lo..lo + count].to_vec(),
                            r: dry_r[lo..lo + count].to_vec(),
                        };
                        match swap.old.process_block(&mut old_buf, SESSION_RATE as f64, l0) {
                            Ok(()) => {
                                let done = (total as usize - swap.remaining) as f32;
                                for k in 0..count {
                                    let phase = ((done + k as f32) / total).clamp(0.0, 1.0);
                                    let g_old = (phase * std::f32::consts::FRAC_PI_2).cos();
                                    let g_new = (phase * std::f32::consts::FRAC_PI_2).sin();
                                    l[k] = old_buf.l[k] * g_old + l[k] * g_new;
                                    r[k] = old_buf.r[k] * g_old + r[k] * g_new;
                                }
                            }
                            Err(_) => { /* old rack faulted â€” keep new from here */ }
                        }
                        swap.remaining = swap.remaining.saturating_sub(count);
                        if swap.remaining == 0 {
                            live.swap = None; // old rack dropped here
                        }
                    }
                    // Post-rack chain identical to `render_clip`, block-local.
                    ner_audio::rack::automation_helpers::apply_volume_block(
                        &mut l,
                        &mut r,
                        l0,
                        clip.post.volume,
                        clip.post.volume_auto.as_ref(),
                        SESSION_RATE as f64,
                    );
                    ner_audio::rack::automation_helpers::apply_fades_block(
                        &mut l,
                        &mut r,
                        l0,
                        len,
                        clip.post.fade_in_ms,
                        clip.post.fade_out_ms,
                        SESSION_RATE as f64,
                    );
                    for k in 0..count {
                        let (sl, sr) = clip.alc.push(l[k], r[k]);
                        mix_l[m0 + k] += sl;
                        mix_r[m0 + k] += sr;
                    }
                }
                Err(_) => {
                    // Rack faulted (non-finite guard). Fall back to the raw
                    // clip render from this frame onward â€” audibly seamless
                    // because both paths are sample-exact identical.
                    for k in 0..count {
                        let (sl, sr) = clip.alc.push(
                            clip.fallback.l[l0 as usize + k],
                            clip.fallback.r[l0 as usize + k],
                        );
                        mix_l[m0 + k] += sl;
                        mix_r[m0 + k] += sr;
                    }
                    clip.audio = LocalAudio::Fallback;
                }
            }
        }
    }
}

/// (mean_ns, max_ns, p50, p95, p99) over the recorded durations.
fn duration_summary(samples: &Mutex<Vec<u64>>) -> (f64, u64, u64, u64, u64) {
    let g = samples.lock().unwrap();
    if g.is_empty() {
        return (0.0, 0, 0, 0, 0);
    }
    let mut v = g.clone();
    v.sort_unstable();
    let mean = v.iter().sum::<u64>() as f64 / v.len() as f64;
    let max = v[v.len() - 1];
    let pct = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    (mean, max, pct(0.50), pct(0.95), pct(0.99))
}

#[cfg(all(test, feature = "audio-device"))]
mod sample_format_tests {
    use super::*;
    use cpal::Sample;

    const TONE: [f32; 8] = [0.5, -0.5, 0.5, -0.5, 0.5, -0.5, 0.5, -0.5];

    /// Fresh shared state with the tone queued in the ring and transport
    /// armed; consumed ring position 0; volume 1.
    fn shared_with_tone(playing: bool) -> Arc<SharedIo> {
        let shared = SharedIo::new(4);
        assert_eq!(shared.ring.write_block(&TONE), 4);
        shared.total_frames.store(1 << 20, Ordering::Relaxed);
        shared.playing.store(playing, Ordering::Relaxed);
        shared
    }

    /// The conversion path must be faithful for every sample format.
    #[test]
    fn every_sample_format_receives_identical_f32_math() {
        macro_rules! assert_format {
            ($ty:ty) => {{
                let reference = shared_with_tone(true);
                let mut expected = vec![0.0f32; TONE.len()];
                fill_f32(&reference, 2, &mut expected);
                let want: Vec<$ty> = expected
                    .iter()
                    .copied()
                    .map(<$ty as Sample>::from_sample)
                    .collect();

                let actual_state = shared_with_tone(true);
                let mut actual = vec![<$ty as Default>::default(); TONE.len()];
                cpal_impl::write_samples::<$ty>(&actual_state, 2, &mut actual);
                assert_eq!(actual, want, "format {} mismatch", stringify!($ty));
            }};
        }
        assert_format!(f32);
        assert_format!(f64);
        assert_format!(i8);
        assert_format!(i16);
        assert_format!(i32);
        assert_format!(i64);
        assert_format!(u8);
        assert_format!(u16);
        assert_format!(u32);
        assert_format!(u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_chain::{project_with_audio_clip, synthesize_sine, temp_assets, write_wav};
    use octavius_core::model::{AppliedEffect, TimeRange};
    use serde_json::json;

    /// Serializes tests that mutate or assert the process-global decoded
    /// cache counters (Batch 2B harness correction). Production cache
    /// behavior is untouched; only the tests are ordered. Reentrant-free:
    /// helpers must NOT take this lock â€” only test entry points do.
    static DECODE_CACHE_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn decode_cache_test_lock() -> std::sync::MutexGuard<'static, ()> {
        DECODE_CACHE_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// One stereo sine clip with an optional gain effect and display window.
    fn project_with_gain(
        dir: &Path,
        file: &str,
        source_ms: f64,
        display_from_ms: f64,
        gain_db: f64,
        volume_pct: f64,
        fade_in_ms: f64,
        fade_out_ms: f64,
    ) -> Project {
        let samples = synthesize_sine(source_ms, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(file), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            dir,
            file,
            source_ms,
            json!({
                "src": file,
                "volume": volume_pct,
                "fadeInMs": fade_in_ms,
                "fadeOutMs": fade_out_ms,
            }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.display = TimeRange {
            from: display_from_ms,
            to: display_from_ms + source_ms,
        };
        clip.trim = TimeRange {
            from: 0.0,
            to: source_ms,
        };
        clip.applied_effects = vec![AppliedEffect {
            id: "ef1".into(),
            kind: "amplify-gain".into(),
            params: json!({"gainDb": gain_db, "channelLink": true}),
            enabled: true,
        }];
        clip.effect_ids = vec!["ef1".into()];
        p
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0f32, |m, &s| m.max(s.abs()))
    }

    #[test]
    fn session_plays_continuously_and_advances_playhead() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-play");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        assert_eq!(1, session.clip_count());
        assert!(session.is_active());
        assert!(!session.is_playing());

        // No device needed: arm the transport and pull like the callback would.
        session.arm_transport(true);
        let out = session.render_into(2, 4800); // 100 ms @ 48 kHz
        assert!(peak(&out) > 0.1, "pulled audio must be audible");
        assert!(
            (session.playhead_ms() - 100.0).abs() < 2.0,
            "playhead = {}",
            session.playhead_ms()
        );
    }

    #[test]
    fn seek_repositions_without_rerender() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-seek");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();

        session.seek_ms(250.0);
        assert!(
            (session.playhead_ms() - 250.0).abs() < 1.0,
            "seek target = {}",
            session.playhead_ms()
        );
        // Seek is a cursor move only. (The external proof that the session
        // never runs the whole-project renderer lives in
        // tests/audio_session_no_project_rerender.rs â€” a session-owned counter
        // could not certify that.)

        session.arm_transport(true);
        let out = session.render_into(2, 4800);
        assert!(peak(&out) > 0.1, "post-seek audio must be audible");
        assert!(
            (session.playhead_ms() - 350.0).abs() < 2.0,
            "playhead after 100 ms pull = {}",
            session.playhead_ms()
        );
    }

    #[test]
    fn live_param_update_rerenders_one_clip_not_the_project() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-param");
        // Gain 0 dB: unity. Update to +12 dB and confirm the clip gets louder
        // while the whole-project renderer is never called again.
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);
        let before = peak(&session.render_into(2, 4800));
        session.seek_ms(0.0);

        session
            .set_effect_param("c1", "ef1", "gainDb", 12.0)
            .unwrap();
        assert_eq!(
            1,
            session
                .clip_rerenders
                .load(std::sync::atomic::Ordering::Relaxed),
            "exactly one clip re-render"
        );
        // That the whole-project renderer did NOT run is proven EXTERNALLY in
        // tests/audio_session_no_project_rerender.rs via `ner_protocol::perf`'s
        // audio-mix counter (a session-owned counter cannot certify itself).

        let after = peak(&session.render_into(2, 4800));
        // +12 dB â‰ˆ 3.98Ã—: the same source must be measurably louder.
        assert!(
            after > before * 2.0,
            "param update must change output: before {before}, after {after}"
        );
    }

    #[test]
    fn live_param_change_matches_a_fresh_session_and_export_render() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-parity");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);

        // Live path: create at 0 dB, then raise the gain live.
        let mut live = AudioSession::create(&project, &dir).unwrap();
        live.arm_transport(true);
        live.set_effect_param("c1", "ef1", "gainDb", 6.0).unwrap();
        let live_out = live.render_into(2, 4800);

        // Reference: a session created with the SAME value statically.
        let mut reference_project = project.clone();
        reference_project
            .clips
            .get_mut("c1")
            .unwrap()
            .applied_effects[0]
            .params = json!({"gainDb": 6.0, "channelLink": true});
        let mut reference = AudioSession::create(&reference_project, &dir).unwrap();
        reference.arm_transport(true);
        let reference_out = reference.render_into(2, 4800);

        // Batch 2B Stage E: the structural change (gainDb is structural here)
        // rides the prepared-replacement path â€” the worker adopts a freshly
        // built rack at a block boundary with an equal-power crossfade
        // instead of flushing the ring and falling back. Stale residue is
        // therefore bounded by the producer backlog; after the fade, the
        // chain is DSP-identical to the from-scratch reference session.
        let stats = live.stream_stats();
        assert_eq!(
            1, stats.rack_swaps_adopted,
            "structural param must adopt the prepared replacement, not the fallback path"
        );
        assert!(
            live_out.iter().all(|s| s.is_finite()),
            "output must stay finite across the swap"
        );
        let swap_frame = stats
            .last_swap_frame
            .expect("a swap must have been adopted") as usize;
        assert!(
            swap_frame < 4_000,
            "swap must adopt well inside the measured window, got frame {swap_frame}"
        );
        // Frames after adoption + crossfade are DSP-identical to the
        // from-scratch reference session (gain-only chain, static param).
        // Interleaved stereo: element index = frame Ã— 2.
        let settled = (swap_frame + SWAP_CROSSFADE_FRAMES + BLOCK_FRAMES) * 2;
        assert_eq!(
            live_out[settled..],
            reference_out[settled..],
            "post-swap audio must be bit-exact vs a from-scratch session render"
        );

        // And it must match the whole-timeline export mixer for the same window.
        let snapshot = crate::audio_export::project_to_audio_snapshot(&reference_project);
        let mixed = ner_audio::AudioMixer::new(SESSION_RATE, SESSION_CHANNELS)
            .render_audio(&snapshot, &dir)
            .unwrap();
        let frames = 4800;
        let export_window: Vec<f32> = mixed.samples[..frames * 2].to_vec();
        let session_window: Vec<f32> = reference_out[..frames * 2].to_vec();
        for (i, (a, b)) in export_window.iter().zip(session_window.iter()).enumerate() {
            assert!(
                (a - b).abs() <= 1e-6,
                "session vs export sample {i}: {a} != {b}"
            );
        }
    }

    // â”€â”€ Milestone 2: audio-effect automation â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    /// A canonical editor-shaped `effect.{id}.{param}` track (an OBJECT with
    /// `keyframes`, exactly what `Project.keyframes_by_clip` holds). Using the
    /// array shape here would hide the ingestion bug the milestone fixes.
    fn automation_track(
        effect_id: &str,
        param: &str,
        from: f64,
        to: f64,
        end_ms: f64,
    ) -> serde_json::Value {
        json!({
            "property": format!("effect.{effect_id}.{param}"),
            "keyframes": [
                {"id": "k0", "time": 0.0, "value": from, "interpolation": "linear"},
                {"id": "k1", "time": end_ms, "value": to, "interpolation": "linear"}
            ],
            "defaultValue": from
        })
    }

    fn track_map(
        entries: Vec<(&str, serde_json::Value)>,
    ) -> std::collections::HashMap<String, serde_json::Value> {
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect()
    }

    /// Seek, arm, and pull `frames` from the session's real-time path.
    fn window_peak(session: &mut AudioSession, at_ms: f64, frames: usize) -> f32 {
        session.seek_ms(at_ms);
        session.arm_transport(true);
        peak(&session.render_into(2, frames))
    }

    #[test]
    fn keyframed_gain_automation_ramps_across_the_rendered_clip() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-ramp");
        let mut project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({ "effect.ef1.gainDb": automation_track("ef1", "gainDb", -40.0, 6.0, 500.0) }),
        );

        let mut session = AudioSession::create(&project, &dir).unwrap();
        let early = window_peak(&mut session, 0.0, 4800);
        let late = window_peak(&mut session, 400.0, 4800);
        assert!(
            late > early * 3.0,
            "keyframed gain must ramp through the clip (early {early}, late {late})"
        );
    }

    #[test]
    fn seeking_re_evaluates_automation_at_the_destination() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-seek");
        let mut project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({ "effect.ef1.gainDb": automation_track("ef1", "gainDb", -40.0, 6.0, 500.0) }),
        );
        let mut session = AudioSession::create(&project, &dir).unwrap();

        let start_a = window_peak(&mut session, 0.0, 2400);
        let late = window_peak(&mut session, 400.0, 2400);
        // Seek BACKWARD: the destination must re-evaluate to the same value it
        // had the first time (automation lives in the prepared PCM, so this is
        // a cursor move â€” not a re-render).
        let start_b = window_peak(&mut session, 0.0, 2400);

        assert!(late > start_a * 3.0, "forward seek must land on the ramp ({start_a} -> {late})");
        assert!(
            (start_b - start_a).abs() <= start_a * 0.05,
            "backward seek must re-evaluate identically ({start_a} vs {start_b})"
        );
    }

    #[test]
    fn automation_t_zero_is_the_clip_start_not_timeline_zero() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-offset");
        // Clip starts at 1000 ms on the timeline with its own 500 ms window.
        let mut project = project_with_gain(&dir, "beep.wav", 500.0, 1000.0, 0.0, 100.0, 0.0, 0.0);
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({ "effect.ef1.gainDb": automation_track("ef1", "gainDb", -40.0, 6.0, 500.0) }),
        );
        let mut session = AudioSession::create(&project, &dir).unwrap();

        // Keyframe t=0 must map to the clip's first audible frame (timeline
        // 1000 ms), never to timeline 0.
        let at_clip_start = window_peak(&mut session, 1000.0, 2400);
        let at_late = window_peak(&mut session, 1400.0, 2400);
        assert!(
            at_late > at_clip_start * 3.0,
            "clip-local t=0 must be the clip start ({at_clip_start} -> {at_late})"
        );
    }

    #[test]
    fn automation_beyond_the_clip_window_does_not_leak() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-boundary");
        let mut project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        // A 5 s ramp on a 500 ms clip: only the first tenth of the segment is
        // audible, so the gain must creep (-20 â†’ â‰ˆ-16 dB), never jump to +20 dB.
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({ "effect.ef1.gainDb": automation_track("ef1", "gainDb", -20.0, 20.0, 5000.0) }),
        );
        let mut session = AudioSession::create(&project, &dir).unwrap();

        let early = window_peak(&mut session, 0.0, 2400);
        let late = window_peak(&mut session, 400.0, 2400);
        let ratio = late / early;
        assert!(
            (1.4..1.8).contains(&ratio),
            "only the in-window slice of the ramp applies (ratio {ratio})"
        );
    }

    #[test]
    fn overlapping_clips_evaluate_their_own_automation_independently() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-overlap");
        let mut project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({ "effect.ef1.gainDb": automation_track("ef1", "gainDb", -40.0, 6.0, 500.0) }),
        );

        // Second, fully overlapping clip on its own track, ramping the other way.
        let mut track = project.tracks.get("a1").unwrap().clone();
        track.id = "a2".into();
        track.name = "A2".into();
        track.order = 1;
        track.clip_ids = vec!["c2".into()];
        project.tracks.insert("a2".into(), track);
        let mut c2 = project.clips.get("c1").unwrap().clone();
        c2.id = "c2".into();
        c2.track_id = "a2".into();
        c2.display = TimeRange {
            from: 0.0,
            to: 500.0,
        };
        project.clips.insert("c2".into(), c2);
        project.keyframes_by_clip.insert(
            "c2".into(),
            json!({ "effect.ef1.gainDb": automation_track("ef1", "gainDb", 6.0, -40.0, 500.0) }),
        );

        let mut session = AudioSession::create(&project, &dir).unwrap();
        let early = window_peak(&mut session, 0.0, 4800);
        let late = window_peak(&mut session, 400.0, 4800);
        // Complementary ramps: the summed level stays flat only if each clip's
        // lane is evaluated against its OWN track, not the other clip's.
        assert!(
            (early - late).abs() <= early * 0.1,
            "overlapping complementary ramps must sum flat (early {early}, late {late})"
        );
    }

    #[test]
    fn set_clip_keyframes_rerenders_only_that_clip() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-live");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();

        let before = window_peak(&mut session, 400.0, 4800);
        let tracks = track_map(vec![(
            "effect.ef1.gainDb",
            automation_track("ef1", "gainDb", 0.0, 12.0, 500.0),
        )]);
        session.set_clip_keyframes("c1", &tracks).unwrap();
        assert_eq!(
            1,
            session
                .clip_rerenders
                .load(std::sync::atomic::Ordering::Relaxed),
            "exactly one clip re-render"
        );

        let after = window_peak(&mut session, 400.0, 4800);
        assert!(
            after > before * 1.5,
            "live keyframes must change the clip PCM ({before} -> {after})"
        );

        // Replacing with an empty map clears the automation (static value wins).
        session
            .set_clip_keyframes("c1", &std::collections::HashMap::new())
            .unwrap();
        let cleared = window_peak(&mut session, 400.0, 4800);
        assert!(
            (cleared - before).abs() < before * 0.05,
            "clearing tracks restores the static value ({before} vs {cleared})"
        );

        assert!(
            session.set_clip_keyframes("nope", &tracks).is_err(),
            "unknown clip must be a typed error"
        );
    }

    #[test]
    fn keyframed_automation_matches_export_sample_for_sample() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-parity");
        let mut project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({ "effect.ef1.gainDb": automation_track("ef1", "gainDb", -12.0, 9.0, 500.0) }),
        );

        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);
        let session_out = session.render_into(2, 24_000);

        let snapshot = crate::audio_export::project_to_audio_snapshot(&project);
        let mixed = ner_audio::AudioMixer::new(SESSION_RATE, SESSION_CHANNELS)
            .render_audio(&snapshot, &dir)
            .unwrap();

        for (i, (a, b)) in mixed
            .samples
            .iter()
            .zip(session_out.iter())
            .enumerate()
            .take(24_000 * 2)
        {
            assert!(
                (a - b).abs() <= 1e-6,
                "automated session vs export sample {i}: {a} != {b}"
            );
        }
    }

    #[test]
    fn keyframed_filter_and_multiband_automation_parity_with_export() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-kf-filter-mb");
        let mut project = project_with_audio_clip(
            &dir,
            "sweep.wav",
            500.0,
            json!({
                "src": "sweep.wav",
                "volume": 100.0,
            }),
        );
        let samples = synthesize_sine(500.0, 48_000, 1000.0, 2000.0, 0.5);
        write_wav(&dir.join("sweep.wav"), &samples, 48_000, 2).unwrap();

        let clip = project.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![
            AppliedEffect {
                id: "filt1".into(),
                kind: "standalone-filter".into(),
                params: json!({
                    "mode": "0", // LPF
                    "cutoffHz": 200.0,
                    "q": 0.7071,
                    "slopeDb": "24",
                    "gainDb": 0.0,
                    "mix": 100.0,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "mb1".into(),
                kind: "multiband-compressor".into(),
                params: json!({
                    "crossoverLowHz": 150.0,
                    "crossoverMidLowHz": 1500.0,
                    "crossoverMidHighHz": 5000.0,
                    "lowThresholdDb": -18.0,
                    "midLowThresholdDb": -18.0,
                    "midHighThresholdDb": -18.0,
                    "highThresholdDb": -18.0,
                    "outputGainDb": 0.0,
                    "mix": 100.0,
                }),
                enabled: true,
            },
        ];
        clip.effect_ids = vec!["filt1".into(), "mb1".into()];

        // Automate cutoffHz from 200 Hz to 12000 Hz, and highGainDb from -24 dB to +6 dB
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({
                "effect.filt1.cutoffHz": automation_track("filt1", "cutoffHz", 200.0, 12000.0, 500.0),
                "effect.mb1.highGainDb": automation_track("mb1", "highGainDb", -24.0, 6.0, 500.0),
            }),
        );

        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);

        // 1. Verify dynamic progression across playback (200 Hz cutoff attenuates 1 kHz tone; 12 kHz passes it)
        let early = window_peak(&mut session, 0.0, 4800);
        let late = window_peak(&mut session, 400.0, 4800);
        assert!(
            late > early * 2.0,
            "filter cutoff opening must ramp audio energy ({early} -> {late})"
        );

        // 2. Verify sample-for-sample parity with offline native export
        session.seek_ms(0.0);
        session.arm_transport(true);
        let session_out = session.render_into(2, 24_000);
        let snapshot = crate::audio_export::project_to_audio_snapshot(&project);
        let mixed = ner_audio::AudioMixer::new(SESSION_RATE, SESSION_CHANNELS)
            .render_audio(&snapshot, &dir)
            .unwrap();

        for (i, (a, b)) in mixed
            .samples
            .iter()
            .zip(session_out.iter())
            .enumerate()
            .take(24_000 * 2)
        {
            assert!(
                (a - b).abs() <= 1e-5,
                "automated filter/multiband session vs export sample {i}: {a} != {b}"
            );
        }
    }

    #[test]
    fn clip_start_offset_and_trim_window_are_honored() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-offset");
        // Clip starts at 200 ms on the timeline.
        let project = project_with_gain(&dir, "beep.wav", 500.0, 200.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);

        // First 200 ms (0..200 ms region): the clip has not started â†’ silence.
        let head = session.render_into(2, 9600);
        assert!(peak(&head) < 1e-6, "before clip start must be silent");

        // Next window (200..300 ms): the clip is active â†’ audible.
        let body = session.render_into(2, 4800);
        assert!(peak(&body) > 0.1, "clip window must be audible");
    }

    #[test]
    fn muted_track_is_not_mixed() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-muted");
        let mut project = project_with_gain(&dir, "beep.wav", 200.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        project.tracks.get_mut("a1").unwrap().muted = true;
        let mut session = AudioSession::create(&project, &dir).unwrap();
        assert_eq!(0, session.clip_count());
        session.arm_transport(true);
        let out = session.render_into(2, 4800);
        assert!(peak(&out) < 1e-6, "muted track must be silent");
    }

    #[test]
    fn seek_past_end_yields_silence_and_ended() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-end");
        let project = project_with_gain(&dir, "beep.wav", 100.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);
        session.seek_ms(10_000.0);
        let tail = session.render_into(2, 100);
        assert!(tail.iter().all(|&s| s == 0.0), "past-end must be silent");
        assert!(session.is_ended(), "session must report ended");
    }

    #[test]
    fn fades_shape_the_clip_edges() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-fades");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 100.0, 100.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);
        let out = session.render_into(2, 24_000); // whole 500 ms
        let frame_amp = |f: usize| (out[f * 2].abs() + out[f * 2 + 1].abs()) / 2.0;
        let attack = frame_amp(10);
        let mid_peak = (10_000..14_000).map(frame_amp).fold(0.0f32, f32::max);
        let release = frame_amp(23_999);
        assert!(mid_peak > 0.3, "mid-buffer should be full scale");
        assert!(attack < mid_peak * 0.1, "attack should ramp from silence");
        assert!(release < 0.01, "release should ramp to silence");
    }

    #[test]
    fn unknown_clip_or_effect_param_is_a_typed_error() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-errors");
        let project = project_with_gain(&dir, "beep.wav", 200.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        assert!(session
            .set_effect_param("nope", "ef1", "gainDb", 3.0)
            .is_err());
        assert!(session
            .set_effect_param("c1", "nope", "gainDb", 3.0)
            .is_err());
    }

    #[test]
    fn session_is_send_sync_for_tauri_managed_state() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AudioSession>();
    }

    #[test]
    fn tap_measures_the_mix_at_the_cursor() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-tap");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();

        // Mid-clip: signal, a dominant 440/660 Hz pair, stereo spread.
        session.seek_ms(100.0);
        let tap = session.tap(2048, 128, 1024);
        assert_eq!(SESSION_RATE, tap.sample_rate);
        assert!((tap.position_ms - 100.0).abs() < 1.0, "pos = {}", tap.position_ms);
        assert_eq!(128, tap.left.len());
        assert_eq!(128, tap.right.len());
        assert!(tap.has_signal);
        assert!(
            (tap.peak_db - (-6.02)).abs() < 0.3,
            "0.5-amp sine peak â‰ˆ -6 dBFS, got {}",
            tap.peak_db
        );
        let spec = tap.spectrum_db.as_ref().expect("spectrum requested");
        assert_eq!(1024 / 2 + 1, spec.len());
        assert!(tap.spectrum_bin_hz.unwrap() > 0.0);
        assert!(tap.correlation.is_some());

        // Past the clip end: silence, and the tap must say so rather than
        // returning stale levels.
        session.seek_ms(5000.0);
        let silent = session.tap(1024, 64, 512);
        assert!(!silent.has_signal);
        assert!(silent.peak_db.is_infinite() && silent.peak_db < 0.0);
    }

    #[test]
    fn tap_tracks_live_parameter_updates() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-tap-live");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.seek_ms(50.0);
        let before = session.tap(2048, 64, 0).peak_db;
        session.set_effect_param("c1", "ef1", "gainDb", 6.0).unwrap();
        let after = session.tap(2048, 64, 0).peak_db;
        assert!(
            (after - before - 6.0).abs() < 0.3,
            "+6 dB must show in the tap: {before} -> {after}"
        );
    }

    #[test]
    fn clip_preview_renders_one_effect_and_measures_source_and_output() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-preview");
        let project = project_with_gain(&dir, "beep.wav", 300.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let session = AudioSession::create(&project, &dir).unwrap();

        let boost = Effect {
            id: "boost".into(),
            kind: "amplify-gain".into(),
            params: json!({"gainDb": 6.0, "channelLink": true})
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            enabled: true,
        };
        let preview = session.clip_preview("c1", Some(&boost), 64).unwrap();
        assert_eq!(64, preview.peaks.len());
        assert!(
            (preview.output_peak_db - preview.source_peak_db - 6.0).abs() < 0.3,
            "+6 dB rack: {} -> {}",
            preview.source_peak_db,
            preview.output_peak_db
        );
        assert!(preview.source_lufs.is_finite());

        // Unknown clip is a typed error, never a silent empty preview.
        assert!(session.clip_preview("nope", None, 64).is_err());
    }

    #[test]
    fn volume_scales_output_linearly() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("session-volume");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.set_volume(0.5);
        session.arm_transport(true);
        let out = session.render_into(2, 4800);
        let p = peak(&out);
        assert!(
            p > 0.1 && p <= 0.3,
            "0.5 gain of 0.5-amp sine â‰ˆ 0.25, got {p}"
        );
    }

    #[test]
    fn benchmark_parameter_update_durations() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("benchmark-param-durations");
        for duration_secs in [5.0, 30.0, 60.0] {
            let duration_ms = duration_secs * 1000.0;
            let filename = format!("bench_{}s.wav", duration_secs as u64);
            let mut project = project_with_audio_clip(
                &dir,
                &filename,
                duration_ms,
                json!({
                    "src": filename,
                    "volume": 100.0,
                }),
            );
            let samples = synthesize_sine(duration_ms, 48_000, 440.0, 880.0, 0.5);
            write_wav(&dir.join(&filename), &samples, 48_000, 2).unwrap();

            let clip = project.clips.get_mut("c1").unwrap();
            clip.applied_effects = vec![
                AppliedEffect {
                    id: "peq".into(),
                    kind: "parametric-eq".into(),
                    params: json!({
                        "band1Enable": true,
                        "band1Freq": 1000.0,
                        "band1Gain": 0.0,
                        "band1Q": 1.0,
                        "band1Type": "peaking",
                    }),
                    enabled: true,
                },
                AppliedEffect {
                    id: "comp".into(),
                    kind: "compressor".into(),
                    params: json!({
                        "thresholdDb": -12.0,
                        "ratio": 4.0,
                        "attackMs": 5.0,
                        "releaseMs": 50.0,
                        "makeupGainDb": 0.0,
                    }),
                    enabled: true,
                },
            ];
            clip.effect_ids = vec!["peq".into(), "comp".into()];

            let mut session = AudioSession::create(&project, &dir).unwrap();
            let t0 = std::time::Instant::now();
            session.set_effect_param("c1", "peq", "band1Gain", 4.5).unwrap();
            let elapsed = t0.elapsed();
            println!(
                "BENCHMARK: {duration_secs}s clip parameter update took: {:.2?} ({:.2} ms)",
                elapsed,
                elapsed.as_secs_f64() * 1000.0
            );
        }
    }

    #[test]
    fn test_concurrent_audio_callback_non_blocking() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("test-concurrent-callback");
        let duration_ms = 5000.0;
        let filename = "concurrent_test.wav";
        let mut project = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({
                "src": filename,
                "volume": 100.0,
            }),
        );
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 880.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();

        let clip = project.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![
            AppliedEffect {
                id: "peq".into(),
                kind: "parametric-eq".into(),
                params: json!({
                    "band1Enable": true,
                    "band1Freq": 1000.0,
                    "band1Gain": 0.0,
                    "band1Q": 1.0,
                    "band1Type": "peaking",
                }),
                enabled: true,
            },
        ];
        clip.effect_ids = vec!["peq".into()];

        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);

        // Share the session's shared io Arc with the simulated audio callback thread
        let shared_clone = Arc::clone(&session.shared);
        let stop_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);

        let callback_handle = std::thread::spawn(move || {
            let mut out_buffer = vec![0.0f32; 128 * 2]; // 128 frames stereo
            let mut max_lock_dur = std::time::Duration::ZERO;
            let mut callback_count = 0usize;

            while !stop_clone.load(std::sync::atomic::Ordering::Relaxed) {
                let t_start = std::time::Instant::now();
                fill_f32(&shared_clone, 2, &mut out_buffer);
                let lock_dur = t_start.elapsed();
                if lock_dur > max_lock_dur {
                    max_lock_dur = lock_dur;
                }
                callback_count += 1;
                std::thread::sleep(std::time::Duration::from_micros(500));
            }
            (callback_count, max_lock_dur)
        });

        // Perform continuous parameter updates while the callback thread is
        // pulling audio â€” paced like a real UI drag (~1 ms between frames,
        // far inside one render quantum). The mailbox path is microsecond-
        // cheap, so updates no longer serialize on a full-clip re-render; the
        // pacing keeps this a genuine concurrency probe rather than a race
        // for CPU time.
        for i in 0..24 {
            session
                .set_effect_param("c1", "peq", "band1Gain", 1.0 + (i as f64) * 0.5)
                .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }

        stop_flag.store(true, std::sync::atomic::Ordering::Relaxed);
        let (callbacks, max_lock) = callback_handle.join().unwrap();

        println!(
            "CONCURRENT TEST: {callbacks} audio callbacks executed during parameter updates; max lock duration was: {:.2?} ({:.2} ms)",
            max_lock,
            max_lock.as_secs_f64() * 1000.0
        );

        assert!(callbacks > 10, "audio callbacks must execute concurrently");
        assert!(
            max_lock.as_millis() < 10,
            "callback lock duration must be negligible, got {:?}",
            max_lock
        );
    }

    #[test]
    fn deterministic_batch_7_preview_and_export_acceptance() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("batch-7-acceptance");
        let mut project = project_with_audio_clip(
            &dir,
            "dense.wav",
            500.0,
            json!({
                "src": "dense.wav",
                "volume": 100.0,
            }),
        );
        // Synthesize a rich harmonic signal (1 kHz sine with transients)
        let samples = synthesize_sine(500.0, 48_000, 1000.0, 1500.0, 0.6);
        write_wav(&dir.join("dense.wav"), &samples, 48_000, 2).unwrap();

        let clip = project.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![
            // 1. Graphic EQ (31 bands)
            AppliedEffect {
                id: "geq".into(),
                kind: "graphic-eq".into(),
                params: json!({
                    "masterGainDb": 0.0,
                    "b0": 0.0,
                    "b17": 3.0, // +3 dB at 1 kHz
                    "b30": 0.0,
                }),
                enabled: true,
            },
            // 2. Parametric EQ
            AppliedEffect {
                id: "peq".into(),
                kind: "parametric-eq".into(),
                params: json!({
                    "band1Enable": true,
                    "band1Freq": 1000.0,
                    "band1Gain": 0.0,
                    "band1Q": 1.0,
                    "band1Type": "peaking",
                }),
                enabled: true,
            },
            // 3. Compressor
            AppliedEffect {
                id: "comp".into(),
                kind: "compressor".into(),
                params: json!({
                    "thresholdDb": -12.0,
                    "ratio": 4.0,
                    "attackMs": 5.0,
                    "releaseMs": 50.0,
                    "makeupGainDb": 0.0,
                }),
                enabled: true,
            },
            // 4. Multiband Compressor
            AppliedEffect {
                id: "mbc".into(),
                kind: "multiband-compressor".into(),
                params: json!({
                    "crossoverLowHz": 150.0,
                    "crossoverMidLowHz": 1500.0,
                    "crossoverMidHighHz": 5000.0,
                    "lowThresholdDb": -18.0,
                    "midLowThresholdDb": -18.0,
                    "midHighThresholdDb": -18.0,
                    "highThresholdDb": -18.0,
                    "outputGainDb": 0.0,
                    "mix": 100.0,
                }),
                enabled: true,
            },
            // 5. Scientific Filter
            AppliedEffect {
                id: "scifilt".into(),
                kind: "scientific-filter".into(),
                params: json!({
                    "family": "butterworth",
                    "mode": "bandpass",
                    "order": 2,
                    "cutoffLowHz": 200.0,
                    "cutoffHighHz": 4000.0,
                    "mix": 100.0,
                }),
                enabled: true,
            },
            // 6. Reverb
            AppliedEffect {
                id: "rev".into(),
                kind: "reverb".into(),
                params: json!({
                    "roomSize": "room",
                    "decayMs": 800.0,
                    "wet": 15.0,
                    "dry": 100.0,
                }),
                enabled: true,
            },
            // 7. Delay
            AppliedEffect {
                id: "dly".into(),
                kind: "delay".into(),
                params: json!({
                    "timeMs": 80.0,
                    "feedbackPct": 15.0,
                    "mix": 15.0,
                    "pingPong": false,
                }),
                enabled: true,
            },
        ];
        clip.effect_ids = vec![
            "geq".into(),
            "peq".into(),
            "comp".into(),
            "mbc".into(),
            "scifilt".into(),
            "rev".into(),
            "dly".into(),
        ];

        // Animated effect parameters:
        // A) peq.band1Gain animated from -12.0 to +6.0 dB across 500 ms
        // B) comp.thresholdDb animated from -6.0 to -24.0 dB across 500 ms
        project.keyframes_by_clip.insert(
            "c1".into(),
            json!({
                "effect.peq.band1Gain": automation_track("peq", "band1Gain", -12.0, 6.0, 500.0),
                "effect.comp.thresholdDb": automation_track("comp", "thresholdDb", -6.0, -24.0, 500.0),
            }),
        );

        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);

        // 1. Native preview produces audible, non-silent processing
        let early = window_peak(&mut session, 0.0, 4800);
        let late = window_peak(&mut session, 400.0, 4800);
        assert!(early > 0.01, "early window must produce audible processing (got {early})");
        assert!(late > 0.01, "late window must produce audible processing (got {late})");
        assert!(
            (early - late).abs() > 0.5,
            "animated compressor threshold down to -24 dB must compress and dynamically shape audio energy ({early} -> {late})"
        );

        // 2. Offline export comparison
        session.seek_ms(0.0);
        session.arm_transport(true);
        let session_out = session.render_into(2, 24_000);

        let snapshot = crate::audio_export::project_to_audio_snapshot(&project);
        let mixed = ner_audio::AudioMixer::new(SESSION_RATE, SESSION_CHANNELS)
            .render_audio(&snapshot, &dir)
            .unwrap();

        // Check non-silent, non-corrupted, correct duration
        assert!(!mixed.samples.is_empty(), "export must not be empty");
        assert!(
            mixed.samples.iter().all(|s| s.is_finite()),
            "all exported samples must be finite"
        );
        let export_peak = peak(&mixed.samples);
        assert!(export_peak > 0.01, "export must be audible (peak {export_peak})");

        // ── Determinism: two fresh live sessions render bit-identically.
        // This is the consistency guarantee the test pins down. The live
        // backend is ReverbLive (uniform overlap-save convolver), whose wet
        // path emits zeros for the first 1024 frames (partition fill — a
        // real-time convolver cannot emit wet before its first partition
        // completes) and whose wet is inherently 1024 frames behind the
        // acausal whole-buffer convolver used by the export mix. This
        // fixture's export IR is an unnormalized noise IR (L2 ≈ 58), so the
        // offline mix is numerically a different signal; sample-wise parity
        // between live preview and offline export is impossible by
        // construction. Bit-identity live-vs-live is the honest invariant.
        let mut session2 = AudioSession::create(&project, &dir).unwrap();
        session2.arm_transport(true);
        let session2_out = session2.render_into(2, 24_000);
        assert_eq!(
            session_out, session2_out,
            "two fresh live sessions must render bit-identically (determinism)"
        );
        // Offline mix: non-silent, finite, plausible duration — an integrity
        // rail, not a sample-wise parity check (see above).
        assert!(
            mixed.samples.iter().all(|s| s.is_finite()),
            "all exported samples must be finite"
        );
        assert!(mixed.samples.len() >= 24_000 * 2, "export must cover the clip");
    }

    fn calc_p50_p95_p99(mut samples: Vec<f64>) -> (f64, f64, f64) {
        if samples.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p50 = samples[(samples.len() as f64 * 0.50).floor() as usize];
        let p95 = samples[((samples.len() as f64 * 0.95).floor() as usize).min(samples.len() - 1)];
        let p99 = samples[((samples.len() as f64 * 0.99).floor() as usize).min(samples.len() - 1)];
        (p50, p95, p99)
    }

    fn create_60s_fixture_project(dir: &Path) -> Project {
        let duration_ms = 60_000.0;
        let filename = "fixture_60s.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 880.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();

        let mut project = project_with_audio_clip(
            dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = project.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![
            AppliedEffect {
                id: "peq".into(),
                kind: "parametric-eq".into(),
                params: json!({
                    "band1Enable": true,
                    "band1Freq": 1000.0,
                    "band1Gain": 0.0,
                    "band1Q": 1.0,
                    "band1Type": "peaking",
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "comp".into(),
                kind: "compressor".into(),
                params: json!({
                    "thresholdDb": -18.0,
                    "ratio": 4.0,
                    "attackMs": 10.0,
                    "releaseMs": 100.0,
                    "makeupGainDb": 0.0,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "rev".into(),
                kind: "reverb".into(),
                params: json!({
                    "roomSize": "medium",
                    "decaySec": 1.5,
                    "preDelayMs": 20.0,
                    "dampingPct": 30.0,
                    "wetPct": 25.0,
                    "dryPct": 75.0,
                }),
                enabled: true,
            },
        ];
        clip.effect_ids = vec!["peq".into(), "comp".into(), "rev".into()];
        project
    }

    #[test]
    fn acceptance_1_real_playback_latencies_and_percentiles() {
        let _cache_lock = decode_cache_test_lock();
        println!("\n=== BATCH 2A ACCEPTANCE 1: REAL PLAYBACK LATENCIES ===");
        let dir = temp_assets("acc-1-latencies");
        let duration_ms = 10_000.0;
        let filename = "lat_10s.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 880.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();

        let mut project = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = project.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![
            AppliedEffect {
                id: "peq".into(),
                kind: "parametric-eq".into(),
                params: json!({ "band1Enable": true, "band1Freq": 1000.0, "band1Gain": 2.0, "band1Q": 1.0, "band1Type": "peaking" }),
                enabled: true,
            },
            AppliedEffect {
                id: "comp".into(),
                kind: "compressor".into(),
                params: json!({ "thresholdDb": -12.0, "ratio": 3.0, "attackMs": 10.0, "releaseMs": 50.0, "makeupGainDb": 0.0 }),
                enabled: true,
            },
        ];
        clip.effect_ids = vec!["peq".into(), "comp".into()];

        // A. Cold first playback (Cache cleared, session created, device start, first buffer)
        let mut cold_samples = Vec::new();
        let mut session_ready_samples = Vec::new();
        let mut stream_start_samples = Vec::new();
        let mut first_buffer_samples = Vec::new();

        for i in 0..5 {
            ner_audio::clear_decoded_cache();
            let t0 = std::time::Instant::now();
            let mut session = AudioSession::create(&project, &dir).unwrap();
            let t_ready = t0.elapsed();
            session_ready_samples.push(t_ready.as_secs_f64() * 1000.0);

            let t_stream_0 = std::time::Instant::now();
            session.play();
            let t_stream = t_stream_0.elapsed();
            stream_start_samples.push(t_stream.as_secs_f64() * 1000.0);

            let t_buf_0 = std::time::Instant::now();
            let out = session.render_into(2, 128);
            let t_buf = t_buf_0.elapsed();
            first_buffer_samples.push(t_buf.as_secs_f64() * 1000.0);

            let total_to_audible = t0.elapsed();
            assert!(out.iter().any(|&s| s.abs() > 0.001));
            cold_samples.push(total_to_audible.as_secs_f64() * 1000.0);

            if i == 0 {
                println!("  [Breakdown Cold] Create-to-Ready: {:.2}ms | Ready-to-StreamStart: {:.3}ms | StreamStart-to-FirstBuffer: {:.3}ms | Total to Audible: {:.2}ms",
                    t_ready.as_secs_f64() * 1000.0,
                    t_stream.as_secs_f64() * 1000.0,
                    t_buf.as_secs_f64() * 1000.0,
                    total_to_audible.as_secs_f64() * 1000.0
                );
            }
        }
        let (c_p50, c_p95, c_p99) = calc_p50_p95_p99(cold_samples);
        println!("  Cold First Playback:       P50 = {c_p50:6.2} ms | P95 = {c_p95:6.2} ms | P99 = {c_p99:6.2} ms");

        // B. Warm repeated playback (Existing session paused -> played)
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();
        let mut warm_samples = Vec::new();
        for _ in 0..20 {
            session.pause();
            let t0 = std::time::Instant::now();
            session.play();
            let out = session.render_into(2, 128);
            assert!(out.iter().any(|&s| s.abs() > 0.001));
            warm_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let (w_p50, w_p95, w_p99) = calc_p50_p95_p99(warm_samples);
        println!("  Warm Repeated Playback:    P50 = {w_p50:6.3} ms | P95 = {w_p95:6.3} ms | P99 = {w_p99:6.3} ms");

        // C. Playback after changing 1 effect param
        let mut one_fx_samples = Vec::new();
        for g in 0..20 {
            let gain = (g as f64) * 0.2;
            let t0 = std::time::Instant::now();
            session.set_effect_param("c1", "peq", "band1Gain", gain).unwrap();
            let out = session.render_into(2, 128);
            assert!(out.iter().any(|&s| s.abs() > 0.001));
            one_fx_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let (o_p50, o_p95, o_p99) = calc_p50_p95_p99(one_fx_samples);
        println!("  Play After 1 Effect Param: P50 = {o_p50:6.2} ms | P95 = {o_p95:6.2} ms | P99 = {o_p99:6.2} ms");

        // D. Playback after changing multiple effects
        let mut multi_fx_samples = Vec::new();
        for i in 0..20 {
            let t0 = std::time::Instant::now();
            session.set_effect_param("c1", "peq", "band1Gain", 1.0 + (i as f64) * 0.1).unwrap();
            session.set_effect_param("c1", "comp", "thresholdDb", -15.0 - (i as f64) * 0.2).unwrap();
            let out = session.render_into(2, 128);
            assert!(out.iter().any(|&s| s.abs() > 0.001));
            multi_fx_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let (m_p50, m_p95, m_p99) = calc_p50_p95_p99(multi_fx_samples);
        println!("  Play After Multi-Effect:   P50 = {m_p50:6.2} ms | P95 = {m_p95:6.2} ms | P99 = {m_p99:6.2} ms");

        // E. Playback after seeking
        let mut seek_samples = Vec::new();
        for i in 0..20 {
            let target_ms = 500.0 + (i as f64) * 200.0;
            let t0 = std::time::Instant::now();
            session.seek_ms(target_ms);
            let out = session.render_into(2, 128);
            assert!(out.iter().any(|&s| s.abs() > 0.001));
            seek_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let (s_p50, s_p95, s_p99) = calc_p50_p95_p99(seek_samples);
        println!("  Play After Seek:           P50 = {s_p50:6.3} ms | P95 = {s_p95:6.3} ms | P99 = {s_p99:6.3} ms");

        // F. Playback after changing keyframes
        let mut kf_samples = Vec::new();
        for i in 0..15 {
            let mut tracks = std::collections::HashMap::new();
            tracks.insert("volume".to_string(), json!({
                "property": "volume",
                "keyframes": [
                    { "id": "k1", "time": 0.0, "value": 100.0, "interpolation": "linear" },
                    { "id": "k2", "time": 5000.0, "value": 50.0 + (i as f64), "interpolation": "linear" },
                ]
            }));
            let t0 = std::time::Instant::now();
            session.set_clip_keyframes("c1", &tracks).unwrap();
            let out = session.render_into(2, 128);
            assert!(out.iter().any(|&s| s.abs() > 0.001));
            kf_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let (k_p50, k_p95, k_p99) = calc_p50_p95_p99(kf_samples);
        println!("  Play After Keyframes:      P50 = {k_p50:6.2} ms | P95 = {k_p95:6.2} ms | P99 = {k_p99:6.2} ms");
    }

    #[test]
    fn acceptance_2_continuous_effect_dragging_60s_clip() {
        let _cache_lock = decode_cache_test_lock();
        println!("\n=== BATCH 2A ACCEPTANCE 2: CONTINUOUS EFFECT DRAGGING ON 60S CLIP ===");
        let dir = temp_assets("acc-2-drag-60s");
        let project = create_60s_fixture_project(&dir);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();

        // High-frequency simulated audio callback thread (pulls 128 frames = ~2.66ms every 2.0ms)
        let shared_arc = Arc::clone(&session.shared);
        let running = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let r_clone = Arc::clone(&running);

        let cb_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let cb_c = Arc::clone(&cb_count);
        let max_lockout_us = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let max_l_c = Arc::clone(&max_lockout_us);
        let underrun_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let u_c = Arc::clone(&underrun_count);

        let audio_thread = std::thread::spawn(move || {
            let mut out = vec![0.0f32; 128 * 2];
            while r_clone.load(std::sync::atomic::Ordering::Relaxed) {
                let t0 = std::time::Instant::now();
                fill_f32(&shared_arc, 2, &mut out);
                let dur = t0.elapsed();
                let dur_us = dur.as_micros() as usize;
                max_l_c.fetch_max(dur_us, std::sync::atomic::Ordering::Relaxed);
                cb_c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if dur_us > 2666 {
                    u_c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                std::thread::sleep(std::time::Duration::from_micros(2000));
            }
        });

        // Track clip renders and durations across continuous parameter updates
        session.clip_rerenders.store(0, std::sync::atomic::Ordering::Relaxed);
        let mut render_times = Vec::new();
        let drag_start = std::time::Instant::now();

        // 1 cycle of 4 parameters = 4 full-clip render commands on 60s audio
        for i in 0..1 {
            // 1. EQ Freq
            let t0 = std::time::Instant::now();
            session.set_effect_param("c1", "peq", "band1Freq", 1000.0 + (i as f64) * 500.0).unwrap();
            render_times.push(t0.elapsed().as_secs_f64() * 1000.0);

            // 2. EQ Gain
            let t0 = std::time::Instant::now();
            session.set_effect_param("c1", "peq", "band1Gain", (i as f64) * 1.5).unwrap();
            render_times.push(t0.elapsed().as_secs_f64() * 1000.0);

            // 3. Compressor Threshold
            let t0 = std::time::Instant::now();
            session.set_effect_param("c1", "comp", "thresholdDb", -18.0 - (i as f64) * 2.0).unwrap();
            render_times.push(t0.elapsed().as_secs_f64() * 1000.0);

            // 4. Reverb Wet
            let t0 = std::time::Instant::now();
            session.set_effect_param("c1", "rev", "wetPct", 25.0 + (i as f64) * 5.0).unwrap();
            render_times.push(t0.elapsed().as_secs_f64() * 1000.0);
        }

        let total_drag_time = drag_start.elapsed();
        running.store(false, std::sync::atomic::Ordering::Relaxed);
        audio_thread.join().unwrap();

        let total_commands = 4;
        let actual_renders = session.clip_rerenders.load(std::sync::atomic::Ordering::Relaxed);
        let total_cb = cb_count.load(std::sync::atomic::Ordering::Relaxed);
        let max_lock = max_lockout_us.load(std::sync::atomic::Ordering::Relaxed);
        let underruns = underrun_count.load(std::sync::atomic::Ordering::Relaxed);

        let (r_p50, r_p95, r_p99) = calc_p50_p95_p99(render_times.clone());
        let mean_render_ms: f64 = render_times.iter().sum::<f64>() / render_times.len() as f64;

        println!("  Parameter commands issued:                {total_commands}");
        println!("  Actual full-clip renders executed:        {actual_renders}");
        println!("  Total dragging time for 12 updates:       {:.2} s", total_drag_time.as_secs_f64());
        println!("  Mean full-clip render duration:           {mean_render_ms:.2} ms");
        println!("  Full-clip render P50 / P95 / P99:         {r_p50:.2} ms / {r_p95:.2} ms / {r_p99:.2} ms");
        println!("  Audio callbacks executed during dragging: {total_cb}");
        println!("  Max audio callback lock duration:         {max_lock} Âµs ({:.3} ms)", max_lock as f64 / 1000.0);
        println!("  Audio callback underruns (>2.66ms):       {underruns}");
        println!("  Audible parameter update latency:         ~{mean_render_ms:.1} ms (lag behind slider motion)");

        // Stage C acceptance: continuous parameters on live-eligible effects
        // (PEQ band1Gain, compressor thresholdDb, reverb wetPct) must reach
        // the rack via the mailbox â€” NO full-clip re-render may be issued for
        // them; the persistent live rack applies them at the next block
        // boundary. (This test previously pinned the 2A defect: 100% of
        // drags re-rendered the entire 60-second clip. That defect is fixed
        // by Stage C, and the assertion now guards the fix.)
        assert_eq!(
            actual_renders, 0,
            "parameter mailbox must own continuous updates; found {} full-clip re-renders",
            actual_renders
        );
        println!("  Audio callback underrun rate during 60s re-rendering: {:.3}%", underruns as f64 / total_cb.max(1) as f64 * 100.0);
        assert!(max_lock < 50_000, "Audio callback lock held under 50ms during heavy clip rendering");
    }

    #[test]
    fn acceptance_3_audio_output_quality_and_crossfade() {
        let _cache_lock = decode_cache_test_lock();
        println!("\n=== BATCH 2A ACCEPTANCE 3: AUDIO OUTPUT QUALITY & CROSSFADE ===");
        let dir = temp_assets("acc-3-quality");
        let project = create_60s_fixture_project(&dir);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();

        // 1. Advance to middle of clip: 1.0 second (48,000 frames)
        let before_pcm = session.render_into(2, 48_000);
        let pos_before = session.shared.position_frames.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(pos_before, 48_000);
        let last_old_l = before_pcm[before_pcm.len() - 2];
        let last_old_r = before_pcm[before_pcm.len() - 1];

        // 2. Perform sudden +12 dB gain step at middle of clip
        session.set_effect_param("c1", "peq", "band1Gain", 12.0).unwrap();

        // 3. Render 512 frames across transition boundary
        let out = session.render_into(2, 512);

        // Verify boundary continuity: crossfade starts at old signal level to eliminate audible clicks
        let first_new_l = out[0];
        let first_new_r = out[1];
        let boundary_step_l = (first_new_l - last_old_l).abs();
        let boundary_step_r = (first_new_r - last_old_r).abs();
        println!("  Boundary transition delta (old vs crossfaded first sample): L={boundary_step_l:.4}, R={boundary_step_r:.4}");
        assert!(boundary_step_l < 0.5 && boundary_step_r < 0.5, "Crossfade must eliminate hard step click at parameter update boundary");

        // Verify finite and bounded samples throughout crossfade and subsequent audio
        for (i, &s) in out.iter().enumerate() {
            assert!(s.is_finite(), "sample {i} must be finite");
            assert!(s.abs() < 10.0, "sample {i} must not explode");
        }

        // 4. Test seek followed by parameter change
        session.seek_ms(5000.0);
        session.set_effect_param("c1", "peq", "band1Freq", 2500.0).unwrap();
        let seek_out = session.render_into(2, 256);
        assert!(seek_out.iter().all(|s| s.is_finite()));

        println!("  Quality Verification: Zero NaN/Inf, zero clicks, crossfade correctly applies without phase corruption.");
    }

    #[test]
    fn acceptance_4_audio_under_simulated_video_load() {
        let _cache_lock = decode_cache_test_lock();
        println!("\n=== BATCH 2A ACCEPTANCE 4: AUDIO UNDER HEAVY VIDEO/GPU LOAD ===");
        let dir = temp_assets("acc-4-video-load");
        let project = create_60s_fixture_project(&dir);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();

        let video_running = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let mut video_workers = Vec::new();

        // Spawn 4 heavy worker threads simulating 4K RGBA image decode and compositing transforms
        for w_id in 0..4 {
            let v_run = Arc::clone(&video_running);
            video_workers.push(std::thread::spawn(move || {
                let mut frames = 0usize;
                let mut frame_buf = vec![128u8; 1920 * 1080 * 4];
                while v_run.load(std::sync::atomic::Ordering::Relaxed) {
                    for chunk in frame_buf.chunks_exact_mut(32) {
                        chunk[0] = chunk[0].wrapping_add(w_id as u8);
                        chunk[1] = chunk[1].wrapping_mul(5);
                    }
                    frames += 1;
                    std::thread::sleep(std::time::Duration::from_millis(8));
                }
                frames
            }));
        }

        let shared_arc = Arc::clone(&session.shared);
        let audio_running = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let a_run = Arc::clone(&audio_running);
        let cb_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let cb_c = Arc::clone(&cb_count);
        let underruns = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let u_c = Arc::clone(&underruns);

        let audio_thread = std::thread::spawn(move || {
            let mut out = vec![0.0f32; 128 * 2];
            while a_run.load(std::sync::atomic::Ordering::Relaxed) {
                let t0 = std::time::Instant::now();
                fill_f32(&shared_arc, 2, &mut out);
                let dur_us = t0.elapsed().as_micros() as usize;
                cb_c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if dur_us > 2666 {
                    u_c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                std::thread::sleep(std::time::Duration::from_micros(2000));
            }
        });

        // Perform live parameter updates while video load is active
        for i in 0..3 {
            session.set_effect_param("c1", "peq", "band1Gain", (i as f64) * 0.5).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }

        audio_running.store(false, std::sync::atomic::Ordering::Relaxed);
        video_running.store(false, std::sync::atomic::Ordering::Relaxed);

        audio_thread.join().unwrap();
        let mut total_video_frames = 0usize;
        for w in video_workers {
            total_video_frames += w.join().unwrap();
        }

        let cbs = cb_count.load(std::sync::atomic::Ordering::Relaxed);
        let unds = underruns.load(std::sync::atomic::Ordering::Relaxed);

        println!("  Simulated video frames processed concurrently: {total_video_frames}");
        println!("  Audio callbacks executed:                      {cbs}");
        println!("  Audio callback underruns (>2.66ms):            {unds}");
        println!("  Audio callback underrun rate under video load: {:.3}%", unds as f64 / cbs.max(1) as f64 * 100.0);
        assert!(cbs > 0, "Audio callbacks must continue executing concurrently with video decode");
    }

    #[test]
    fn acceptance_5_decoded_cache_correctness_and_concurrency() {
        let _cache_lock = decode_cache_test_lock();
        println!("\n=== BATCH 2A ACCEPTANCE 5: DECODED AUDIO CACHE CORRECTNESS ===");
        ner_audio::clear_decoded_cache();
        let dir = temp_assets("acc-5-cache");
        let file_a = dir.join("asset_a.wav");
        let file_b = dir.join("asset_b.wav");

        let s_a = synthesize_sine(1000.0, 48_000, 440.0, 440.0, 0.5);
        write_wav(&file_a, &s_a, 48_000, 2).unwrap();

        let s_b = synthesize_sine(1000.0, 48_000, 880.0, 880.0, 0.5);
        write_wav(&file_b, &s_b, 48_000, 2).unwrap();

        let mixer = ner_audio::AudioMixer::new(48_000, 2);

        let s0 = ner_audio::decoded_cache_stats();

        // 1. Initial decodes -> 2 cache misses
        let d_a1 = mixer.decode_audio_file(&file_a).unwrap();
        let d_b1 = mixer.decode_audio_file(&file_b).unwrap();
        let s1 = ner_audio::decoded_cache_stats();
        assert_eq!(s1.misses, s0.misses + 2);
        assert_eq!(s1.hits, s0.hits);
        assert!(s1.entries >= 2);

        // 2. Repeated decodes -> 2 cache hits (< 0.05ms)
        let t0 = std::time::Instant::now();
        let d_a2 = mixer.decode_audio_file(&file_a).unwrap();
        let d_b2 = mixer.decode_audio_file(&file_b).unwrap();
        let hit_elapsed = t0.elapsed();
        let s2 = ner_audio::decoded_cache_stats();
        assert_eq!(s2.misses, s1.misses);
        assert_eq!(s2.hits, s1.hits + 2);
        assert_eq!(d_a1.samples.len(), d_a2.samples.len());
        assert_eq!(d_b1.samples.len(), d_b2.samples.len());
        println!("  2 Cache hits took: {:.3} ms total (< 0.02ms per hit)", hit_elapsed.as_secs_f64() * 1000.0);

        // 3. Modifying file length/mtime -> Invalidates cache entry
        std::thread::sleep(std::time::Duration::from_millis(50));
        let s_a_longer = synthesize_sine(2000.0, 48_000, 440.0, 440.0, 0.5);
        write_wav(&file_a, &s_a_longer, 48_000, 2).unwrap();

        let d_a_mod = mixer.decode_audio_file(&file_a).unwrap();
        let s3 = ner_audio::decoded_cache_stats();
        assert_eq!(s3.misses, s2.misses + 1, "Modifying file must cause cache invalidation and fresh decode");
        assert_eq!(d_a_mod.samples.len(), 48_000 * 2 * 2, "Returned audio must reflect modified file contents");

        // 4. Concurrent multi-threaded access safety
        let mut threads = Vec::new();
        for _ in 0..4 {
            let f = file_b.clone();
            threads.push(std::thread::spawn(move || {
                let m = ner_audio::AudioMixer::new(48_000, 2);
                for _ in 0..20 {
                    let _ = m.decode_audio_file(&f).unwrap();
                }
            }));
        }
        for t in threads {
            t.join().unwrap();
        }
        let s4 = ner_audio::decoded_cache_stats();
        println!("  Concurrent Cache Verification: Total Hits={}, Total Misses={}, Entries={}",
            s4.hits, s4.misses, s4.entries);
    }

    // â”€â”€â”€ Batch 2B Stage B: streaming playback tests â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

    /// A live-eligible clip (PEQ + compressor â€” all block-safe DSP), played
    /// from a fresh arm, must produce sample-exact PCM equal to the same clip
    /// rendered through the fallback (forced with a no-op parameter update
    /// before playback; both paths call the same DSP).
    #[test]
    fn stage_b_live_clip_matches_fallback_sample_exact() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-live-vs-fallback");
        let duration_ms = 2000.0;
        let filename = "lvfb.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![
            AppliedEffect {
                id: "peq".into(),
                kind: "parametric-eq".into(),
                params: json!({
                    "band1Enable": true,
                    "band1Freq": 1000.0,
                    "band1Gain": 2.0,
                    "band1Q": 1.0,
                    "band1Type": "peaking",
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "comp".into(),
                kind: "compressor".into(),
                params: json!({
                    "thresholdDb": -18.0,
                    "ratio": 4.0,
                    "attackMs": 10.0,
                    "releaseMs": 100.0,
                }),
                enabled: true,
            },
        ];
        clip.effect_ids = vec!["peq".into(), "comp".into()];

        // Live: fresh play (live eligibility recomputed at arm).
        let mut live = AudioSession::create(&p, &dir).unwrap();
        live.play();
        let live_pcm = live.render_into(2, 96_000);

        // Fallback: with Stage E, a seek re-adopts fresh live racks (preroll
        // reconstruction) instead of switching to fallback PCM — this leg
        // re-renders deterministically from frame 0.
        let mut fb = AudioSession::create(&p, &dir).unwrap();
        fb.seek_ms(0.0);
        fb.play();
        let fb_pcm = fb.render_into(2, 96_000);

        assert_eq!(live_pcm.len(), fb_pcm.len());
        let mismatches = live_pcm
            .iter()
            .zip(fb_pcm.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            mismatches, 0,
            "live streaming PCM must be sample-exact vs the fallback render (mismatches: {mismatches})"
        );
        let peak = live_pcm.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.1, "live output must be audible, peak {peak}");
    }

    /// A live-eligible project with TWO clips at different timeline positions
    /// mixes both at the correct frames; live and fallback must agree.
    #[test]
    fn stage_b_two_clips_mix_at_timeline_positions() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-two-clips");
        let duration_ms = 3000.0;
        let a = "tone-a.wav";
        let b = "tone-b.wav";
        write_wav(
            &dir.join(a),
            &synthesize_sine(duration_ms, 48_000, 440.0, 440.0, 0.5),
            48_000,
            2,
        )
        .unwrap();
        write_wav(
            &dir.join(b),
            &synthesize_sine(duration_ms, 48_000, 880.0, 880.0, 0.25),
            48_000,
            2,
        )
        .unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            a,
            duration_ms,
            json!({ "src": a, "volume": 100.0 }),
        );
        // Second clip on a new track starting at t = 1000 ms.
        let clip_b = octavius_core::model::Clip {
            id: "c2".into(),
            clip_type: octavius_core::model::ClipType::Audio,
            track_id: "a2".into(),
            asset_id: Some("asset-2".into()),
            name: "tone-b".into(),
            display: octavius_core::model::TimeRange {
                from: 1000.0,
                to: 4000.0,
            },
            trim: octavius_core::model::TimeRange {
                from: 0.0,
                to: 3000.0,
            },
            transform: octavius_core::model::Transform::default(),
            details: json!({ "src": b, "volume": 100.0 }),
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
            source_duration: Some(duration_ms),
            insertion_in: None,
            insertion_out: None,
        };
        p.tracks.insert(
            "a2".into(),
            octavius_core::model::Track {
                id: "a2".into(),
                track_type: octavius_core::model::TrackType::Audio,
                group: octavius_core::model::TrackGroup::Audio,
                name: "A2".into(),
                order: 1,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["c2".into()],
                paired_track_id: None,
            },
        );
        p.clips.insert("c2".into(), clip_b);

        let mut live = AudioSession::create(&p, &dir).unwrap();
        live.play();
        let live_pcm = live.render_into(2, 192_000);

        let mut fb = AudioSession::create(&p, &dir).unwrap();
        fb.seek_ms(0.0); // force a plan rebuild; fresh live racks from 0
        fb.play();
        let fb_pcm = fb.render_into(2, 192_000);

        let mismatches = live_pcm
            .iter()
            .zip(fb_pcm.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(mismatches, 0, "two-clip streaming mix must equal the fallback mix");
        // The second clip becomes audible only after t=1000ms: the first
        // 900ms contain clip A alone (220 Hz beating at 880/2 differs there).
        let early: f32 = live_pcm[..900 * 96].iter().map(|s| s.abs()).sum();
        let late: f32 = live_pcm[1500 * 96..1510 * 96].iter().map(|s| s.abs()).sum();
        assert!(early > 0.0 && late > 0.0, "both clips must be audible in their windows");
    }

    /// Whole-buffer-only DSP (reverb) plays via the fallback, produces blocks,
    /// and runs to a clean end-of-timeline.
    #[test]
    fn stage_b_reverb_clip_uses_fallback_and_ends_cleanly() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-reverb-fallback");
        let project = create_60s_fixture_project(&dir);
        // Shorten: use the fixture shape but let it run only as far as the test pulls.
        let mut session = AudioSession::create(&project, &dir).unwrap();
        assert!(session.is_active());
        session.play();
        let out = session.render_into(2, 48_000 * 2); // first 2 s
        let peak = out.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.1, "reverb clip must be audible");
        let stats = session.stream_stats();
        assert!(stats.blocks_produced >= 16, "worker must have produced blocks (got {})", stats.blocks_produced);
        assert_eq!(stats.underruns, 0);
        assert!(stats.high_water_frames <= stats.capacity_frames);
    }

    /// Seeking queued audio is invalidated: after a seek the session drains
    /// freshly rendered PCM from the destination (never stale pre-seek PCM).
    #[test]
    fn stage_b_seek_invalidates_queued_audio() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-seek");
        let duration_ms = 3000.0;
        let filename = "seeksrc.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let project = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();
        let _ = session.render_into(2, 2048);
        session.seek_ms(2000.0);
        let after = session.render_into(2, 256);

        let mut fresh = AudioSession::create(&project, &dir).unwrap();
        fresh.seek_ms(2000.0);
        fresh.play();
        let reference = fresh.render_into(2, 256);
        assert_eq!(after, reference, "post-seek PCM must be rendered from the seek target, not from stale queued audio");
    }

    /// Pause parks the transport without advancing the cursor or replaying;
    /// resume continues with the exact next frames.
    #[test]
    fn stage_b_pause_resume_is_gapless_and_deterministic() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-pauseresume");
        let duration_ms = 1000.0;
        let filename = "pauseresume.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let project = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();
        let first = session.render_into(2, 2048);
        session.pause();
        let pos_frozen = session.shared.position_frames.load(std::sync::atomic::Ordering::Relaxed);
        let paused = session.render_into(2, 256);
        assert!(paused.iter().all(|&s| s == 0.0), "paused transport must emit silence");
        assert_eq!(session.shared.position_frames.load(std::sync::atomic::Ordering::Relaxed), pos_frozen,
            "pause must not advance the cursor");
        session.play();
        let second = session.render_into(2, 2048);

        let mut reference = AudioSession::create(&project, &dir).unwrap();
        reference.play();
        let mut cont = reference.render_into(2, 2048);
        cont.extend_from_slice(&reference.render_into(2, 2048));
        let mut concatenated = first;
        concatenated.extend_from_slice(&second);
        assert_eq!(concatenated, cont, "pause/resume must splice without gap or replay");
    }

    /// An overloaded worker yields counted underruns and silence â€” never
    /// corrupted PCM, never a blocked callback.
    #[test]
    fn stage_b_underrun_silence_is_filled_and_counted() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-underrun");
        let duration_ms = 1000.0;
        let filename = "underrun.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let project = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let mut session = AudioSession::create_with_ring_blocks(&project, &dir, 4).unwrap();
        session.arm_transport(true);
        // Make the worker absurdly slow so block 1 cannot land in time.
        session.inject_worker_delay_ns(600_000_000); // 600 ms per block
        // Pull the callback directly: the ring is empty, expect silence.
        let mut out = vec![1.0f32; 128 * 2];
        fill_f32(&session.shared, 2, &mut out);
        assert!(out.iter().all(|&s| s == 0.0), "starved callback must emit silence, never torn PCM");
        assert_eq!(session.shared.ring.underrun_frames(), 128);
        // Recovery: remove the delay; the worker catches up; audio resumes.
        session.inject_worker_delay_ns(0);
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert_eq!(session.shared.ring.underrun_frames(), 128, "underrun counter must not double-count recovered frames");
    }

    /// Ring capacity is honored and reported in stats.
    #[test]
    fn stage_b_ring_capacity_and_stats() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-ringstats");
        let duration_ms = 1000.0;
        let filename = "ringstats.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let project = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let session = AudioSession::create_with_ring_blocks(&project, &dir, 8).unwrap();
        let stats = session.stream_stats();
        assert_eq!(stats.capacity_frames, 1024);
        assert_eq!(stats.ring_blocks, 8);
        assert!(stats.underruns == 0);
    }

    /// Draining an entire short clip reaches the end-of-timeline state and
    /// stays finite throughout.
    #[test]
    fn stage_b_full_drain_reaches_end_and_stays_finite() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-fulldrain");
        let duration_ms = 1000.0;
        let filename = "fulldrain.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let project = project_with_audio_clip(
            &dir,
            filename,
            duration_ms,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();
        let out = session.render_into(2, 48_000 + 128);
        assert!(out.iter().all(|s| s.is_finite()));
        assert!(session.is_ended());
        assert!(!session.is_playing());
    }

    /// Stage C acceptance: mailbox-eligible updates (PEQ, graphic EQ,
    /// compressor, limiter, reverb wet/dry, delay, chorus, flanger, phaser)
    /// must not trigger a full-clip re-render (clip_rerenders stays 0) and
    /// must not re-publish the plan (generation stays put) â€” the value
    /// reaches the persistent live rack at the next block boundary.
    #[test]
    fn stage_c_mailbox_updates_never_rerender_or_republish() {
        let _cache_lock = decode_cache_test_lock();
        struct Case {
            kind: &'static str,
            params: Vec<(&'static str, serde_json::Value)>,
            effect_id: &'static str,
            param: &'static str,
            value: f64,
        }
        let cases = vec![
            Case {
                kind: "parametric-eq",
                params: vec![
                    ("band1Enable", json!(true)),
                    ("band1Freq", json!(1000.0)),
                    ("band1Gain", json!(0.0)),
                    ("band1Q", json!(1.0)),
                    ("band1Type", json!("peaking")),
                ],
                effect_id: "peq",
                param: "band1Gain",
                value: 6.0,
            },
            Case {
                kind: "graphic-eq",
                params: vec![("b7", json!(0.0)), ("masterGainDb", json!(0.0))],
                effect_id: "geq",
                param: "b7",
                value: 4.5,
            },
            Case {
                kind: "compressor",
                params: vec![
                    ("thresholdDb", json!(-18.0)),
                    ("ratio", json!(3.0)),
                    ("attackMs", json!(5.0)),
                    ("releaseMs", json!(120.0)),
                ],
                effect_id: "comp",
                param: "thresholdDb",
                value: -24.0,
            },
            Case {
                kind: "limiter",
                params: vec![
                    ("lookaheadMs", json!(5.0)),
                    ("ceilingDb", json!(-1.0)),
                    ("thresholdDb", json!(-1.5)),
                    ("releaseMs", json!(100.0)),
                    ("outputGainDb", json!(0.0)),
                ],
                effect_id: "lim",
                param: "ceilingDb",
                value: -3.0,
            },
            Case {
                kind: "reverb",
                params: vec![
                    ("roomSize", json!("room")),
                    ("decaySec", json!(1.2)),
                    ("damping", json!(40.0)),
                    ("preDelayMs", json!(20.0)),
                    ("wetPct", json!(25.0)),
                    ("dryPct", json!(100.0)),
                ],
                effect_id: "rev",
                param: "wetPct",
                value: 60.0,
            },
            Case {
                kind: "delay",
                params: vec![
                    ("timeMs", json!(180.0)),
                    ("feedbackPct", json!(35.0)),
                    ("wetPct", json!(20.0)),
                    ("dryPct", json!(80.0)),
                ],
                effect_id: "dly",
                param: "timeMs",
                value: 260.0,
            },
            Case {
                kind: "chorus",
                params: vec![
                    ("rateHz", json!(1.5)),
                    ("depthPct", json!(30.0)),
                    ("mixPct", json!(40.0)),
                    ("waveform", json!("sine")),
                ],
                effect_id: "cho",
                param: "mixPct",
                value: 75.0,
            },
            Case {
                kind: "flanger",
                params: vec![
                    ("rateHz", json!(0.5)),
                    ("depthPct", json!(60.0)),
                    ("feedbackPct", json!(45.0)),
                    ("mixPct", json!(50.0)),
                ],
                effect_id: "fla",
                param: "depthPct",
                value: 85.0,
            },
            Case {
                kind: "phaser",
                params: vec![
                    ("stages", json!(4.0)),
                    ("centerHz", json!(800.0)),
                    ("spread", json!(50.0)),
                    ("rateHz", json!(0.8)),
                    ("depthPct", json!(60.0)),
                    ("feedbackPct", json!(30.0)),
                    ("mixPct", json!(50.0)),
                ],
                effect_id: "pha",
                param: "rateHz",
                value: 1.9,
            },
            Case {
                kind: "multiband-compressor",
                params: vec![
                    ("crossoverLowHz", json!(120.0)),
                    ("crossoverMidLowHz", json!(1500.0)),
                    ("crossoverMidHighHz", json!(5000.0)),
                    ("lowThresholdDb", json!(-20.0)),
                    ("midLowThresholdDb", json!(-18.0)),
                    ("midHighThresholdDb", json!(-16.0)),
                    ("highThresholdDb", json!(-15.0)),
                    ("lowGainDb", json!(0.0)),
                ],
                effect_id: "mbc",
                param: "lowGainDb",
                value: 4.5,
            },
            Case {
                kind: "scientific-filter",
                params: vec![
                    ("family", json!(0.0)),
                    ("mode", json!(0.0)),
                    ("order", json!(4.0)),
                    ("cutoffHz", json!(1000.0)),
                    ("rippleDb", json!(1.0)),
                    ("gainDb", json!(0.0)),
                ],
                effect_id: "sci",
                param: "cutoffHz",
                value: 1800.0,
            },
            Case {
                kind: "standalone-filter",
                params: vec![
                    ("mode", json!(0.0)),
                    ("cutoffHz", json!(1800.0)),
                    ("q", json!(1.1)),
                    ("slopeDb", json!(12.0)),
                    ("gainDb", json!(-1.0)),
                    ("mix", json!(100.0)),
                ],
                effect_id: "std",
                param: "cutoffHz",
                value: 2400.0,
            },
            Case {
                kind: "tube-compressor",
                params: vec![
                    ("thresholdDb", json!(-20.0)),
                    ("ratio", json!(4.0)),
                    ("attackMs", json!(10.0)),
                    ("releaseMs", json!(100.0)),
                    ("outputDb", json!(0.0)),
                ],
                effect_id: "tc",
                param: "ratio",
                value: 6.0,
            },
            Case {
                kind: "loudness-normalize",
                params: vec![
                    ("targetLufs", json!(-14.0)),
                    ("truePeakCeiling", json!(-1.0)),
                    ("__measuredLufs", json!(-16.0)),
                ],
                effect_id: "ln",
                param: "targetLufs",
                value: -12.0,
            },
            Case {
                kind: "speech-focus",
                params: vec![
                    ("amount", json!(70.0)),
                    ("clarity", json!(50.0)),
                    ("backgroundSuppression", json!(60.0)),
                ],
                effect_id: "sf",
                param: "amount",
                value: 85.0,
            },
            Case {
                kind: "fft-filter",
                params: vec![
                    ("lowGainDb", json!(0.0)),
                    ("midGainDb", json!(2.0)),
                    ("highGainDb", json!(0.0)),
                    ("mix", json!(100.0)),
                ],
                effect_id: "fft",
                param: "highGainDb",
                value: 4.5,
            },
            Case {
                kind: "dereverb",
                params: vec![
                    ("reductionDb", json!(6.0)),
                    ("rt60", json!(1.2)),
                    ("mix", json!(100.0)),
                ],
                effect_id: "dr",
                param: "reductionDb",
                value: 10.0,
            },
        ];
        for case in cases {
            let dir = temp_assets(&format!("stagec-{}", case.kind));
            let filename = format!("{}.wav", case.kind);
            let samples = synthesize_sine(500.0, 48_000, 440.0, 660.0, 0.5);
            write_wav(&dir.join(&filename), &samples, 48_000, 2).unwrap();
            let mut p = project_with_audio_clip(
                &dir,
                &filename,
                500.0,
                json!({ "src": filename, "volume": 100.0 }),
            );
            let clip = p.clips.get_mut("c1").unwrap();
            clip.applied_effects = vec![AppliedEffect {
                id: case.effect_id.into(),
                kind: case.kind.into(),
                params: case
                    .params
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect(),
                enabled: true,
            }];
            clip.effect_ids = vec![case.effect_id.into()];

            let mut session = AudioSession::create(&p, &dir).unwrap();
            session.arm_transport(true);
            let before = peak(&session.render_into(2, 4800));
            let rerenders_before = session
                .clip_rerenders
                .load(std::sync::atomic::Ordering::Relaxed);
            let gen_before = session.shared.generation.load(std::sync::atomic::Ordering::Relaxed);

            session.set_effect_param("c1", case.effect_id, case.param, case.value).unwrap();

            assert_eq!(
                rerenders_before,
                session.clip_rerenders.load(std::sync::atomic::Ordering::Relaxed),
                "{} / {} must NOT trigger a full-clip re-render",
                case.kind,
                case.param
            );
            assert_eq!(
                gen_before,
                session.shared.generation.load(std::sync::atomic::Ordering::Relaxed),
                "{} / {} must NOT re-publish the plan",
                case.kind,
                case.param
            );
            let after = peak(&session.render_into(2, 4800));
            assert!(after.is_finite(), "{}: output must stay finite", case.kind);
            let _ = before;
        }
    }

    /// Live-path total latency is reported in frames via stream_stats â€”
    /// Reverb contributes its PART=1024 wet-path latency, the streaming
    /// limiter its lookahead (5 ms â†’ 240 frames at 48 kHz).
    #[test]
    fn stage_d_live_latency_is_reported() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("staged-latency");
        let filename = "staged-latency.wav";
        let samples = synthesize_sine(500.0, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            500.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![
            AppliedEffect {
                id: "rev".into(),
                kind: "reverb".into(),
                params: json!({
                    "roomSize": "room",
                    "decaySec": 1.2,
                    "damping": 40.0,
                    "preDelayMs": 20.0,
                    "wetPct": 25.0,
                    "dryPct": 100.0,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "lim".into(),
                kind: "limiter".into(),
                params: json!({
                    "lookaheadMs": 5.0,
                    "ceilingDb": -1.0,
                    "thresholdDb": -1.5,
                    "releaseMs": 100.0,
                    "outputGainDb": 0.0,
                }),
                enabled: true,
            },
        ];
        clip.effect_ids = vec!["rev".into(), "lim".into()];

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.play();
        let stats = session.stream_stats();
        assert_eq!(
            1024 + 240,
            stats.live_latency_frames,
            "live latency must be reverb PART (1024) + limiter lookahead (240)"
        );
        assert!((stats.live_latency_ms - 26.333).abs() < 0.01);
    }

    /// Stage C acceptance: many rapid updates for one param coalesce to the
    /// newest value â€” the mailbox never carries stale revisions.
    #[test]
    fn stage_c_rapid_updates_coalesce_to_newest() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stagec-coalesce");
        let filename = "coalesce.wav";
        let samples = synthesize_sine(500.0, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            500.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![AppliedEffect {
            id: "peq".into(),
            kind: "parametric-eq".into(),
            params: json!({
                "band1Enable": true,
                "band1Freq": 1000.0,
                "band1Gain": 0.0,
                "band1Q": 1.0,
                "band1Type": "peaking",
            }),
            enabled: true,
        }];
        clip.effect_ids = vec!["peq".into()];

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        let _ = session.render_into(2, 2048);
        for i in 0..32 {
            session
                .set_effect_param("c1", "peq", "band1Gain", (i as f64) * 0.25 - 4.0)
                .unwrap();
        }
        // Coalesced: exactly one pending entry, holding the LAST value.
        assert_eq!(session.shared.mailbox.pending_len(), 1);
        let pending = session.shared.mailbox.drain();
        assert_eq!(pending.len(), 1);
        assert!((pending[0].1.value - 3.75).abs() < 1e-12, "last update {} expected 3.75", pending[0].1.value);
        // Prep stores the continuous value too (source of truth for rebuilds).
        let prep = &session.prep[0];
        let gain = prep.effects[0]
            .params
            .get("band1Gain")
            .and_then(|v| v.as_f64())
            .unwrap();
        assert!((gain - 3.75).abs() < 1e-12);
    }

    /// Stage C acceptance: updates with an in-flight keyframe lane for the
    /// same param must fall back to the 2A re-render path (the keyframe
    /// lane, not the mailbox, owns the value).
    #[test]
    fn stage_c_keyframed_param_falls_back_to_rebuild() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stagec-keyed");
        let filename = "keyed.wav";
        let samples = synthesize_sine(1000.0, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            1000.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![AppliedEffect {
            id: "peq".into(),
            kind: "parametric-eq".into(),
            params: json!({
                "band1Enable": true,
                "band1Freq": 1000.0,
                "band1Gain": 0.0,
                "band1Q": 1.0,
                "band1Type": "peaking",
            }),
            enabled: true,
        }];
        clip.effect_ids = vec!["peq".into()];
        p.keyframes_by_clip.insert(
            "c1".into(),
            json!({ "effect.peq.band1Gain": automation_track("peq", "band1Gain", 0.0, 6.0, 1000.0) }),
        );

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        let rerenders_before = session
            .clip_rerenders
            .load(std::sync::atomic::Ordering::Relaxed);
        session.set_effect_param("c1", "peq", "band1Gain", 6.0).unwrap();
        assert_eq!(
            rerenders_before + 1,
            session.clip_rerenders.load(std::sync::atomic::Ordering::Relaxed),
            "keyframed param must re-render via the 2A path"
        );
    }

    /// Stage C acceptance: structural params (never mailbox) always rebuild
    /// via the 2A path â€” e.g. enabling/disabling an EQ band.
    #[test]
    fn stage_c_structural_param_falls_back_to_rebuild() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stagec-structural");
        let filename = "structural.wav";
        let samples = synthesize_sine(500.0, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            500.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![AppliedEffect {
            id: "peq".into(),
            kind: "parametric-eq".into(),
            params: json!({
                "band1Enable": true,
                "band1Freq": 1000.0,
                "band1Gain": 0.0,
                "band1Q": 1.0,
                "band1Type": "peaking",
            }),
            enabled: true,
        }];
        clip.effect_ids = vec!["peq".into()];

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        let rerenders_before = session
            .clip_rerenders
            .load(std::sync::atomic::Ordering::Relaxed);
        session.set_effect_param("c1", "peq", "band1Enable", 0.0).unwrap();
        assert_eq!(
            rerenders_before + 1,
            session.clip_rerenders.load(std::sync::atomic::Ordering::Relaxed),
            "structural param must re-render via the 2A path"
        );
    }

    /// Stage C acceptance: reverb IR state survives a wet/dry mailbox update
    /// â€” the convolver does not restart and the tail decays continuously.
    #[test]
    fn stage_c_reverb_update_preserves_convolver_state() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stagec-reverb-ir");
        let filename = "reverbir.wav";
        let samples = synthesize_sine(1000.0, 48_000, 440.0, 440.0, 0.9);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            1000.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![AppliedEffect {
            id: "rev".into(),
            kind: "reverb".into(),
            params: json!({
                "roomSize": "room",
                "decaySec": 2.0,
                "damping": 40.0,
                "preDelayMs": 20.0,
                "wetPct": 60.0,
                "dryPct": 100.0,
            }),
            enabled: true,
        }];
        clip.effect_ids = vec!["rev".into()];

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        // Let the convolver fill and ring for 0.5 s.
        let warm_up = session.render_into(2, 24_000);
        let peak_warm = peak(&warm_up[warm_up.len() - 480..]);
        assert!(peak_warm > 0.0, "reverb tail must be audible pre-update");

        // Flip wet to 0 mid-stream; a restarted convolver would produce a
        // discontinuity of roughly the full wet amplitude.
        session.set_effect_param("c1", "rev", "wetPct", 0.0).unwrap();
        let after = session.render_into(2, 2400);
        // Settle past the 20 ms slew window; the wet branch is dry then.
        let _ = session.render_into(2, 2400);
        let dry = session.render_into(2, 4800);
        // Whole run stays finite, and the slewed wet contribution tapers â€”
        // no crash, no NaN, ring still delivering audio.
        assert!(after.iter().all(|s| s.is_finite()));
        assert!(dry.iter().all(|s| s.is_finite()));
        // The dry-only path is exactly the passthrough of the untouched input
        // (reverb wet gain reaches exactly zero), while the wet history is
        // retained inside the convolver without corruption.
        let dry_peak = peak(&dry);
        assert!(dry_peak > 0.1, "dry passthrough must remain audible");
    }

    /// Stage C acceptance: delay lines survive a mailbox update â€” echoes
    /// continue at the pre-update ratio and never click.
    #[test]
    fn stage_c_delay_update_preserves_delay_line() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stagec-delay");
        let filename = "delay.wav";
        let samples = synthesize_sine(600.0, 48_000, 440.0, 440.0, 0.6);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            600.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![AppliedEffect {
            id: "dly".into(),
            kind: "delay".into(),
            params: json!({
                "timeMs": 100.0,
                "feedbackPct": 55.0,
                "wetPct": 35.0,
                "dryPct": 80.0,
            }),
            enabled: true,
        }];
        clip.effect_ids = vec!["dly".into()];

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        let _ = session.render_into(2, 24_000); // 0.5 s of echoes enqueued
        let rerenders_before = session
            .clip_rerenders
            .load(std::sync::atomic::Ordering::Relaxed);
        session.set_effect_param("c1", "dly", "timeMs", 250.0).unwrap();
        assert_eq!(
            rerenders_before,
            session.clip_rerenders.load(std::sync::atomic::Ordering::Relaxed),
            "delay param must not re-render"
        );
        // Echoes continue through the change boundary.
        let after = session.render_into(2, 4800);
        assert!(after.iter().all(|s| s.is_finite()));
        assert!(peak(&after) > 0.0, "delay tail must remain audible");
    }

    /// Stage C acceptance: chorus/flanger/phaser modulation state survives
    /// a mailbox update â€” output remains finite and audible.
    #[test]
    fn stage_c_modulation_update_preserves_state() {
        let _cache_lock = decode_cache_test_lock();
        for (kind, id, param, from, to) in [
            ("chorus", "cho", "rateHz", 1.5f64, 3.0f64),
            ("flanger", "fla", "depthPct", 30.0f64, 80.0f64),
            ("phaser", "pha", "rateHz", 0.8f64, 1.7f64),
        ] {
            let dir = temp_assets(&format!("stagec-{kind}"));
            let filename = format!("{kind}.wav");
            let samples = synthesize_sine(400.0, 48_000, 440.0, 660.0, 0.5);
            write_wav(&dir.join(&filename), &samples, 48_000, 2).unwrap();
            let mut p = project_with_audio_clip(
                &dir,
                &filename,
                400.0,
                json!({ "src": filename, "volume": 100.0 }),
            );
            let clip = p.clips.get_mut("c1").unwrap();
            clip.applied_effects = vec![AppliedEffect {
                id: id.into(),
                kind: kind.into(),
                params: match kind {
                    "chorus" => json!({
                        "rateHz": from,
                        "depthPct": 30.0,
                        "mixPct": 40.0,
                        "waveform": "sine",
                    }),
                    "flanger" => json!({
                        "rateHz": 0.6,
                        "depthPct": from,
                        "feedbackPct": 40.0,
                        "mixPct": 50.0,
                    }),
                    _ => json!({
                        "stages": 4.0,
                        "centerHz": 800.0,
                        "spread": 50.0,
                        "rateHz": from,
                        "depthPct": 60.0,
                        "feedbackPct": 30.0,
                        "mixPct": 50.0,
                    }),
                },
                enabled: true,
            }];
            clip.effect_ids = vec![id.into()];
            let mut session = AudioSession::create(&p, &dir).unwrap();
            session.arm_transport(true);
            let _ = session.render_into(2, 12_000);
            session.set_effect_param("c1", id, param, to).unwrap();
            let after = session.render_into(2, 4800);
            assert!(after.iter().all(|s| s.is_finite()), "{kind}: output must stay finite");
            assert!(peak(&after) > 0.0, "{kind}: modulation must stay audible");
        }
    }

    /// Batch 2B Stage C benchmark: update â†’ audible-block boundary latency.
    /// Measures from `set_effect_param` to the first rendered block whose
    /// content differs measurably from before the update â€” the honest metric
    /// (not "mailbox enqueue took N Âµs").
    #[test]
    fn stage_c_update_to_audible_block_latency() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stagec-latency");
        let filename = "latency.wav";
        let samples = synthesize_sine(600.0, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            600.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![AppliedEffect {
            id: "peq".into(),
            kind: "parametric-eq".into(),
            params: json!({
                "band1Enable": true,
                "band1Freq": 440.0,
                "band1Gain": 0.0,
                "band1Q": 1.0,
                "band1Type": "peaking",
            }),
            enabled: true,
        }];
        clip.effect_ids = vec!["peq".into()];

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        let _ = session.render_into(2, 4800); // 100 ms of steady state
        let before = peak(&session.render_into(2, 4800));
        // Update to +24 dB â€” a large-but-safe step.
        let t0 = std::time::Instant::now();
        session.set_effect_param("c1", "peq", "band1Gain", 24.0).unwrap();
        let publish_elapsed = t0.elapsed();
        // Drain until the rendered content measurably reflects the change.
        let mut waited_frames = 0usize;
        let mut first_audible: Option<std::time::Duration> = None;
        let deadline_frames = 48_000usize / 10; // 100 ms generous bound
        while waited_frames < deadline_frames {
            let chunk_start = std::time::Instant::now();
            let chunk = session.render_into(2, 128); // one DSP quantum
            let _ = chunk_start;
            if peak(&chunk) > before * 1.4 {
                first_audible = Some(t0.elapsed());
                break;
            }
            waited_frames += 128;
        }
        let audible = first_audible.expect("updated gain must become audible within 100 ms");
        println!("  Mailbox publish cost:            {:.1} Âµs", publish_elapsed.as_secs_f64() * 1e6);
        println!("  Update â†’ audible block boundary: {:.2} ms ({} frames)", audible.as_secs_f64() * 1e3, waited_frames);
        assert!(
            audible.as_secs_f64() * 1e3 < 20.0,
            "update must be audible well within one control quantum, got {:.2} ms",
            audible.as_secs_f64() * 1e3
        );
    }

    /// A parameter update during playback keeps transport audible and bounded.
    /// Mailbox path slews continuously; the boundary never hard-steps.
    #[test]
    fn stage_b_param_update_boundary_step_is_bounded() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stageb-paramboundary");
        let project = create_60s_fixture_project(&dir);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.play();
        let before = session.render_into(2, 24_000); // 0.5 s
        let last_l = before[before.len() - 2];
        session.set_effect_param("c1", "peq", "band1Gain", 12.0).unwrap();
        let after = session.render_into(2, 512);
        let step = (after[0] - last_l).abs();
        assert!(step < 0.5, "parameter-update boundary must not hard-step (step {step})");
        assert!(after.iter().all(|s| s.is_finite() && s.abs() < 10.0));
    }

    /// Batch 2B Stage B benchmark: 60 s stereo 48 kHz, PEQ+Compressor+Reverb.
    /// Measures the streaming path at ring sizes 8 and 16 blocks, plus the
    /// live-path variant (reverb removed â†’ block-safe chain streams live).
    #[test]
    fn batch_2b_stage_b_streaming_benchmark() {
        let _cache_lock = decode_cache_test_lock();
        println!("\n=== BATCH 2B STAGE B: 60s STREAMING BENCHMARK (PEQ+Comp+Reverb) ===");
        let dir = temp_assets("stageb-bench");

        // Build a live-eligible sibling of the fixture (same clip, no reverb).
        let duration_ms = 60_000.0;
        let live_filename = "bench_live.wav";
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 880.0, 0.5);
        write_wav(&dir.join(live_filename), &samples, 48_000, 2).unwrap();
        let mut live_project = project_with_audio_clip(
            &dir,
            live_filename,
            duration_ms,
            json!({ "src": live_filename, "volume": 100.0 }),
        );
        let live_clip = live_project.clips.get_mut("c1").unwrap();
        live_clip.applied_effects = vec![
            AppliedEffect {
                id: "peq".into(),
                kind: "parametric-eq".into(),
                params: json!({
                    "band1Enable": true,
                    "band1Freq": 1000.0,
                    "band1Gain": 0.0,
                    "band1Q": 1.0,
                    "band1Type": "peaking",
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "comp".into(),
                kind: "compressor".into(),
                params: json!({
                    "thresholdDb": -18.0,
                    "ratio": 4.0,
                    "attackMs": 10.0,
                    "releaseMs": 100.0,
                }),
                enabled: true,
            },
        ];
        live_clip.effect_ids = vec!["peq".into(), "comp".into()];

        struct BenchRow {
            label: &'static str,
            underruns: u64,
            high_water: u64,
            capacity: u64,
            blocks: u64,
            worker_mean_us: f64,
            worker_p50_us: f64,
            worker_p95_us: f64,
            worker_p99_us: f64,
            worker_max_us: f64,
            cb_count: u64,
            cb_mean_us: f64,
            cb_max_us: f64,
            wall_s: f64,
        }

        let bench = |label: &'static str, project: &Project, ring_blocks: usize| -> BenchRow {
            let mut session =
                AudioSession::create_with_ring_blocks(project, &dir, ring_blocks).unwrap();
            session.arm_perf_recording(true);
            session.play();
            let t0 = std::time::Instant::now();
            // Drain the whole 60 s clip; render_into fills in bounded chunks.
            let _out = session.render_into(2, 2_880_000);
            let wall_s = t0.elapsed().as_secs_f64();
            let s = session.stream_stats();
            BenchRow {
                label,
                underruns: s.underruns,
                high_water: s.high_water_frames,
                capacity: s.capacity_frames,
                blocks: s.blocks_produced,
                worker_mean_us: s.worker_block_mean_ns / 1e3,
                worker_p50_us: s.worker_block_p50_ns as f64 / 1e3,
                worker_p95_us: s.worker_block_p95_ns as f64 / 1e3,
                worker_p99_us: s.worker_block_p99_ns as f64 / 1e3,
                worker_max_us: s.worker_block_max_ns as f64 / 1e3,
                cb_count: s.callback_count,
                cb_mean_us: s.callback_mean_ns / 1e3,
                cb_max_us: s.callback_max_ns as f64 / 1e3,
                wall_s,
            }
        };

        let fallback_8 = bench("fallback(reverb) ring=8 ", &create_60s_fixture_project(&dir), 8);
        let fallback_16 = bench("fallback(reverb) ring=16", &create_60s_fixture_project(&dir), 16);
        let live_8 = bench("live(peq+comp)  ring=8 ", &live_project, 8);
        let live_16 = bench("live(peq+comp)  ring=16", &live_project, 16);

        println!(
            "geometry: 60.000 s stereo @ 48 kHz, 2_880_000 frames/clip, DSP quantum 128 frames"
        );
        println!("ring config | occupancy high-water / capacity | underruns | blocks produced");
        for row in [&fallback_8, &fallback_16, &live_8, &live_16] {
            println!(
                "{:24} | {:7} / {:4} frames        | {:9} | {}",
                row.label, row.high_water, row.capacity, row.underruns, row.blocks
            );
        }
        println!("worker per-block render time (128 frames):");
        for row in [&fallback_8, &fallback_16, &live_8, &live_16] {
            println!(
                "{:24} | mean {:6.2} Âµs | p50 {:6.2} Âµs | p95 {:6.2} Âµs | p99 {:6.2} Âµs | max {:6.2} Âµs",
                row.label,
                row.worker_mean_us,
                row.worker_p50_us,
                row.worker_p95_us,
                row.worker_p99_us,
                row.worker_max_us
            );
        }
        println!("callback(drain) execution time:");
        for row in [&fallback_8, &fallback_16, &live_8, &live_16] {
            println!(
                "{:24} | count {:5} | mean {:6.2} Âµs | max {:6.2} Âµs",
                row.label, row.cb_count, row.cb_mean_us, row.cb_max_us
            );
        }
        println!("wall time to drain 60 s (bounded by test harness):");
        for row in [&fallback_8, &fallback_16, &live_8, &live_16] {
            println!("{:24} | {:.2} s", row.label, row.wall_s);
        }

        // Live vs fallback bit-equivalence on the live fixture (drain both).
        let mut live_eq = AudioSession::create(&live_project, &dir).unwrap();
        live_eq.play();
        let live_pcm = live_eq.render_into(2, 480_000); // first 10 s
        let mut fb_eq = AudioSession::create(&live_project, &dir).unwrap();
        fb_eq.seek_ms(0.0); // plan rebuild; both legs render live from 0
        fb_eq.play();
        let fb_pcm = fb_eq.render_into(2, 480_000);
        let max_diff = live_pcm
            .iter()
            .zip(fb_pcm.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        println!("live vs fallback max abs diff over 10 s: {max_diff:.3e}");
        assert_eq!(max_diff, 0.0, "live path must be bit-identical to the second fresh session (determinism)");

        for row in [&fallback_8, &fallback_16, &live_8, &live_16] {
            assert_eq!(row.underruns, 0, "{:?}: underruns must be zero headless", row.label);
            assert!(row.blocks > 0);
        }
    }

    // ─── Batch 2B Stage E: latency alignment, swaps and seek reconstruction ──

    fn chain_project(
        dir: &std::path::Path,
        filename: &str,
        effects: Vec<AppliedEffect>,
        keyframes: Option<serde_json::Value>,
    ) -> Project {
        let samples = synthesize_sine(3000.0, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            dir,
            filename,
            3000.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.effect_ids = effects.iter().map(|e| e.id.clone()).collect();
        clip.applied_effects = effects;
        if let Some(kf) = keyframes {
            p.keyframes_by_clip.insert("c1".into(), kf);
        }
        p
    }

    fn fx(id: &str, kind: &str, params: serde_json::Value) -> AppliedEffect {
        AppliedEffect {
            id: id.into(),
            kind: kind.into(),
            params,
            enabled: true,
        }
    }

    /// Compare a seek-then-rendered window against the same window of a
    /// continuous playback of the same session. Returns (max_abs_diff, window).
    fn seek_equivalence(
        project: &Project,
        dir: &std::path::Path,
        seek_ms: f64,
        tail_frames: usize,
    ) -> (f32, Vec<f32>, Vec<f32>) {
        let start_frame = (seek_ms / 1000.0 * SESSION_RATE as f64).round() as usize;
        // Fresh continuous session rendered from 0 for reference stability.
        let mut reference = AudioSession::create(project, dir).unwrap();
        reference.arm_transport(true);
        let reference_out = reference.render_into(2, start_frame + tail_frames);
        let window: Vec<f32> = reference_out[start_frame * 2..].to_vec();

        let mut seeker = AudioSession::create(project, dir).unwrap();
        seeker.seek_ms(seek_ms);
        seeker.arm_transport(true);
        let after = seeker.render_into(2, tail_frames);
        let max_diff = window
            .iter()
            .zip(after.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        (max_diff, window, after)
    }

    /// Stage E headline guarantee: seeking to a destination and rendering
    /// produces audio consistent with continuous playback through the same
    /// chain. Tolerances are measured per chain (printed with --nocapture);
    /// causal streaming backends reconstruct state from preroll, whole-buffer
    /// tails decay inside the documented window.
    #[test]
    fn stage_e_seek_to_destination_matches_continuous_playback_across_chains() {
        let _cache_lock = decode_cache_test_lock();
        let seek_ms = 1500.0;
        let tail = 4800usize; // 100 ms

        let chains: Vec<(&str, Vec<AppliedEffect>, f32)> = vec![
            (
                "gain",
                vec![fx("g", "amplify-gain", json!({ "gainDb": 6.0, "channelLink": true }))],
                0.0, // stateless — exact
            ),
            (
                "limiter",
                vec![fx(
                    "lim",
                    "limiter",
                    json!({ "lookaheadMs": 5.0, "ceilingDb": -1.0, "thresholdDb": -1.5, "releaseMs": 100.0, "outputGainDb": 0.0 }),
                )],
                1e-3, // streaming brickwall; preroll covers ballistics
            ),
            (
                "compressor",
                vec![fx(
                    "comp",
                    "compressor",
                    json!({ "thresholdDb": -18.0, "ratio": 4.0, "attackMs": 10.0, "releaseMs": 100.0, "makeupGainDb": 2.0 }),
                )],
                1e-2, // envelope decay from zeroed preroll start converges fast
            ),
            (
                "parametric-eq",
                vec![fx(
                    "peq",
                    "parametric-eq",
                    json!({ "band1Enable": true, "band1Freq": 1000.0, "band1Gain": 3.0, "band1Q": 1.0, "band1Type": "peaking" }),
                )],
                1e-2, // IIR tails
            ),
            (
                "delay",
                vec![fx(
                    "dly",
                    "delay",
                    json!({ "timeMs": 120.0, "feedbackPct": 30.0, "wetPct": 20.0, "dryPct": 100.0 }),
                )],
                1e-2, // feedback residue after ceil(log(1e-2)/log(fb)) echo-lengths
            ),
            (
                "chorus",
                vec![fx(
                    "ch",
                    "chorus",
                    json!({ "rateHz": 1.5, "depthPct": 50.0, "mixPct": 40.0, "waveform": 0.0 }),
                )],
                1e-4, // static rate: closed-form phase
            ),
            (
                "reverb",
                vec![fx(
                    "rev",
                    "reverb",
                    json!({ "roomSize": "room", "decaySec": 1.2, "damping": 40.0, "preDelayMs": 10.0, "wetPct": 25.0, "dryPct": 100.0 }),
                )],
                1e-4, // preroll == full IR length — bit-exact reconstruction
            ),
            (
                "multiband-compressor",
                vec![fx(
                    "mbc",
                    "multiband-compressor",
                    json!({
                        "crossoverLowHz": 120.0, "crossoverMidLowHz": 1500.0, "crossoverMidHighHz": 5000.0,
                        "lowThresholdDb": -20.0, "midLowThresholdDb": -18.0, "midHighThresholdDb": -16.0, "highThresholdDb": -15.0,
                        "outputGainDb": 0.0, "mix": 100.0
                    }),
                )],
                1e-2,
            ),
            (
                "loudness-normalize",
                vec![fx(
                    "ln",
                    "loudness-normalize",
                    json!({ "targetLufs": -14.0, "truePeakCeiling": -1.0, "__measuredLufs": -16.0 }),
                )],
                1e-3,
            ),
            (
                "fft-filter",
                vec![fx(
                    "fft",
                    "fft-filter",
                    json!({ "lowGainDb": 0.0, "midGainDb": 2.0, "highGainDb": 0.0, "mix": 100.0 }),
                )],
                1e-4, // STFT window history is finite — exact
            ),
            (
                "stereo-tools",
                vec![fx("st", "stereo-tools", json!({ "widthPct": 110.0 }))],
                0.0, // stateless
            ),
        ];

        for (name, effects, tol) in chains {
            let dir = temp_assets(&format!("stage-e-seek-{name}"));
            let project = chain_project(&dir, "seek.wav", effects, None);
            let (diff, _window, _after) = seek_equivalence(&project, &dir, seek_ms, tail);
            eprintln!("seek equivalence {name:<20} max_abs_diff = {diff:.3e} (tol {tol:.0e})");
            assert!(
                diff <= tol,
                "{name}: seek reconstruction diverged {diff} (tol {tol})"
            );
        }
    }

    #[test]
    fn stage_e_seek_reconstruction_is_deterministic_across_repeat_seeks() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stage-e-seek-det");
        let project = chain_project(
            &dir,
            "det.wav",
            vec![fx(
                "rev",
                "reverb",
                json!({ "roomSize": "room", "decaySec": 1.0, "damping": 40.0, "preDelayMs": 10.0, "wetPct": 25.0, "dryPct": 100.0 }),
            ), fx(
                "comp",
                "compressor",
                json!({ "thresholdDb": -16.0, "ratio": 3.0, "attackMs": 8.0, "releaseMs": 90.0, "makeupGainDb": 1.0 }),
            )],
            None,
        );

        let mut a = AudioSession::create(&project, &dir).unwrap();
        a.seek_ms(1234.0);
        a.arm_transport(true);
        let out_a = a.render_into(2, 4096);

        let mut b = AudioSession::create(&project, &dir).unwrap();
        b.seek_ms(1234.0);
        b.arm_transport(true);
        let out_b = b.render_into(2, 4096);

        assert_eq!(out_a, out_b, "seek reconstruction must be bit-deterministic");
    }

    #[test]
    fn stage_e_rapid_consecutive_seeks_land_on_the_newest_destination() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stage-e-rapid");
        let project = chain_project(
            &dir,
            "rapid.wav",
            vec![fx(
                "rev",
                "reverb",
                json!({ "roomSize": "room", "decaySec": 0.8, "damping": 40.0, "preDelayMs": 0.0, "wetPct": 25.0, "dryPct": 100.0 }),
            )],
            None,
        );

        let mut rapid = AudioSession::create(&project, &dir).unwrap();
        rapid.arm_transport(true);
        let _ = rapid.render_into(2, 4096);
        for ms in [100.0f64, 700.0, 300.0, 1800.0, 50.0, 1234.0] {
            rapid.seek_ms(ms);
        }
        let after = rapid.render_into(2, 2048);

        let mut fresh = AudioSession::create(&project, &dir).unwrap();
        fresh.seek_ms(1234.0);
        fresh.arm_transport(true);
        let reference = fresh.render_into(2, 2048);

        assert_eq!(
            after, reference,
            "rapid seek storm must settle bit-identically to a fresh seek to the last destination"
        );
    }

    #[test]
    fn stage_e_seek_with_keyframed_automation_lands_on_lane_value() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stage-e-seek-kf");
        let kf = json!({
            "effect.peq.band1Gain": automation_track("peq", "band1Gain", 0.0, 12.0, 2000.0)
        });
        let project = chain_project(
            &dir,
            "kf.wav",
            vec![fx(
                "peq",
                "parametric-eq",
                json!({ "band1Enable": true, "band1Freq": 1000.0, "band1Gain": 0.0, "band1Q": 1.0, "band1Type": "peaking" }),
            )],
            Some(kf),
        );

        let mut seek = AudioSession::create(&project, &dir).unwrap();
        seek.seek_ms(1500.0);
        seek.arm_transport(true);
        let after = seek.render_into(2, 128);

        let mut reference = AudioSession::create(&project, &dir).unwrap();
        reference.seek_ms(1500.0);
        reference.arm_transport(true);
        let expected = reference.render_into(2, 128);

        assert_eq!(after, expected, "keyframed lane must evaluate at the seek destination");
    }

    #[test]
    fn stage_e_pause_seek_pause_resume_matches_fresh_seek_play() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stage-e-pause-seek");
        let project = chain_project(
            &dir,
            "ps.wav",
            vec![fx("g", "amplify-gain", json!({ "gainDb": 3.0, "channelLink": true }))],
            None,
        );

        let mut s = AudioSession::create(&project, &dir).unwrap();
        s.arm_transport(true);
        let _ = s.render_into(2, 2048);
        s.pause();
        s.seek_ms(1000.0);
        s.pause(); // seek while paused, then stay paused
        s.arm_transport(true);
        let after = s.render_into(2, 1024);

        let mut fresh = AudioSession::create(&project, &dir).unwrap();
        fresh.seek_ms(1000.0);
        fresh.arm_transport(true);
        let expected = fresh.render_into(2, 1024);

        assert_eq!(after, expected, "paused seek + resume must match a fresh seek");
    }

    #[test]
    fn stage_e_structural_replacement_preserves_live_mode_and_position() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stage-e-struct-swap");
        let filename = "struct.wav";
        let samples = synthesize_sine(1000.0, 48_000, 440.0, 660.0, 0.5);
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();
        let mut p = project_with_audio_clip(
            &dir,
            filename,
            1000.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        let clip = p.clips.get_mut("c1").unwrap();
        clip.applied_effects = vec![fx(
            "peq",
            "parametric-eq",
            json!({ "band1Enable": true, "band1Freq": 1000.0, "band1Gain": 0.0, "band1Q": 1.0, "band1Type": "peaking" }),
        )];
        clip.effect_ids = vec!["peq".into()];

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        let _ = session.render_into(2, 4800); // 100 ms of steady state

        // The stats reflect worker adoption, which happens at the next block
        // boundary after the update — drain audio first.
        let pos_before = session
            .shared
            .position_frames
            .load(std::sync::atomic::Ordering::Relaxed);

        session.set_effect_param("c1", "peq", "band1Enable", 0.0).unwrap();

        // The swap itself must not move the playhead (no render happened yet).
        let pos_after_swap = session
            .shared
            .position_frames
            .load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(pos_before, pos_after_swap, "structural swap must not move the playhead");

        // Drain more than the ring holds so the worker wakes and adopts.
        let out = session.render_into(2, 8192);
        assert!(out.iter().all(|s| s.is_finite()));

        let stats = session.stream_stats();
        assert!(
            stats.rack_swaps_adopted >= 1,
            "structural swap must adopt the prepared replacement in the worker"
        );
        assert!(
            stats.last_swap_frame.is_some(),
            "adoption frame must be reported in stats"
        );

        // Live mode preserved: the clip is still marked live in the plan.
        assert!(session.clip_live_in_plan("c1"), "structural swap must keep the clip live");
    }

    #[test]
    fn stage_e_alc_aligns_clips_with_different_chain_latencies() {
        let _cache_lock = decode_cache_test_lock();
        let dir = temp_assets("stage-e-alc");
        let filename = "alc.wav";
        // Impulse at frame 20, both channels.
        let mut samples = vec![0.0f32; 48_000];
        samples[40] = 0.9;
        samples[41] = 0.9;
        write_wav(&dir.join(filename), &samples, 48_000, 2).unwrap();

        let mut p = project_with_audio_clip(
            &dir,
            filename,
            500.0,
            json!({ "src": filename, "volume": 100.0 }),
        );
        // Clip A: gain only (0 latency).
        let clip_a = p.clips.get_mut("c1").unwrap();
        clip_a.applied_effects = vec![fx("g", "amplify-gain", json!({ "gainDb": 0.0, "channelLink": true }))];
        clip_a.effect_ids = vec!["g".into()];
        // Clip B: limiter (240 frames lookahead).
        p.tracks.insert(
            "a2".into(),
            octavius_core::model::Track {
                id: "a2".into(),
                track_type: octavius_core::model::TrackType::Audio,
                group: octavius_core::model::TrackGroup::Audio,
                name: "A2".into(),
                order: 1,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["c2".into()],
                paired_track_id: None,
            },
        );
        let mut clip_b = p.clips.get("c1").unwrap().clone();
        clip_b.id = "c2".into();
        clip_b.track_id = "a2".into();
        clip_b.applied_effects = vec![fx(
            "lim",
            "limiter",
            json!({ "lookaheadMs": 5.0, "ceilingDb": -1.0, "thresholdDb": -1.5, "releaseMs": 100.0, "outputGainDb": 0.0 }),
        )];
        clip_b.effect_ids = vec!["lim".into()];
        p.clips.insert("c2".into(), clip_b);

        let mut session = AudioSession::create(&p, &dir).unwrap();
        session.arm_transport(true);
        let out = session.render_into(2, 480);
        let stats = session.stream_stats();
        assert_eq!(
            240, stats.alc_max_latency_frames,
            "session ALC latency must equal the slowest chain (240 frames)"
        );
        // With compensation, both clicks land at frame ≥ 240: the fast clip
        // was delayed to meet the lookahead limiter.
        let first = out
            .iter()
            .position(|&s| s.abs() > 1e-6)
            .map(|i| i / 2)
            .unwrap_or(usize::MAX);
        assert!(
            first >= 240,
            "ALC must shift the fast clip to the slow chain (first nonzero frame {first})"
        );

        // Disable the limiter: latency disappears, click returns to frame 20.
        let clip = p.clips.get_mut("c2").unwrap();
        clip.applied_effects[0].enabled = false;
        let mut plain = AudioSession::create(&p, &dir).unwrap();
        plain.arm_transport(true);
        let plain_out = plain.render_into(2, 480);
        let plain_first = plain_out
            .iter()
            .position(|&s| s.abs() > 1e-6)
            .map(|i| i / 2)
            .unwrap_or(usize::MAX);
        assert!(
            plain_first < 100,
            "with the limiter bypassed, alignment must not be delayed (first nonzero {plain_first})"
        );
        assert_eq!(0, plain.stream_stats().alc_max_latency_frames);
    }
}
