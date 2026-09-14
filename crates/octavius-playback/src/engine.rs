//! The native playback engine.
//!
//! Runs on a dedicated thread with its own tokio runtime + cpal sink:
//!
//! ```text
//! Timeline ─► Evaluation ─► Decoder ─► Frame ─► RenderGraph ─► Effects /
//! Transitions / Compositing ─► wgpu ─► preview frames (RGBA) ─► UI surface
//! ```
//!
//! This is the SAME engine stack export uses (`ner-evaluation` +
//! `ner-renderer::RenderPipeline` + `ner-decoder` providers + `ner-audio`
//! mixer + `ner-preflight` backend analysis) driven interactively — there is
//! no simplified preview renderer (Rule D: preview and export share
//! semantics).
//!
//! Audio is the master clock (cpal cursor); silent projects fall back to a
//! wall-clock anchor so playback still advances. Nothing heavy runs on the
//! UI thread. Rendered frames are published through a single-slot mailbox
//! (the UI always shows the newest frame; stale frames are dropped).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::Result;
use parking_lot::Mutex;

use ner_decoder::{AssetStore, FrameProvider};
use ner_evaluation::{CancellationToken as EvalCancellationToken, EvaluationEngine, FrameContext};
use ner_protocol::snapshot::ExportSnapshot;
use ner_renderer::{Backend, FontStore, RenderPipeline};
use ner_snapshot::ProjectState;

use crate::audio_sink::{AudioBuffer, AudioSink, SyncState};
use crate::frame_cache::{CachedFrame, FrameCache};

/// Engine configuration fixed at construction.
pub struct PlayerConfig {
    /// Durable content-addressed media library (`%LOCALAPPDATA%\OctaviusStudio\assets`).
    pub assets_dir: PathBuf,
    /// Durable font cache directory.
    pub font_cache_dir: PathBuf,
    /// Cap on the rendered preview resolution (longest edge). 0 = no cap.
    /// Mirrors export-time downscaling: evaluation receives the same
    /// width/height it would at that output size, so the preview is a
    /// faithful projection of an export rendered at that resolution.
    pub max_preview_dimension: u32,
    /// Frame-cache budget in bytes.
    pub frame_cache_bytes: usize,
}

impl Default for PlayerConfig {
    fn default() -> Self {
        Self {
            assets_dir: PathBuf::from("assets"),
            font_cache_dir: PathBuf::from("font-cache"),
            max_preview_dimension: 1280,
            frame_cache_bytes: 192 * 1024 * 1024,
        }
    }
}

enum Cmd {
    Load {
        snapshot: Box<ExportSnapshot>,
        /// Resume the previous position instead of 0 — used on edits so the
        /// playhead does not jump while timeline content changes live.
        keep_position: bool,
    },
    Play,
    Pause,
    Toggle,
    SeekMs(f64),
    StepFrames(i64),
    Refresh,
    SetLoop(Option<(f64, f64)>),
    Stop,
    Quit,
}

/// A rendered preview frame handed to the UI.
#[derive(Clone)]
pub struct FrameSample {
    pub frame_index: u64,
    pub time_ms: f64,
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<[u8]>,
    pub backend: &'static str,
    pub revision: u64,
}

/// A loaded preview session — the interactive mirror of an export job.
struct Session {
    revision: u64,
    project_state: ProjectState,
    pipeline: RenderPipeline,
    providers: HashMap<String, Arc<dyn FrameProvider>>,
    font_store: Arc<FontStore>,
    eval: EvaluationEngine,
    fps: f64,
    width: u32,
    height: u32,
    duration_ms: f64,
    backend: &'static str,
}

/// Latest-frame mailbox: engine writes, UI takes. `updated` bumps on every
/// publish so a UI polling loop can cheaply detect new frames.
struct FrameMailbox {
    frame: Mutex<Option<FrameSample>>,
    updated: AtomicU64,
}

/// Public handle used by the UI thread. Share as `Arc`.
pub struct Player {
    tx: Sender<Cmd>,
    mailbox: Arc<FrameMailbox>,
    seen_update: AtomicU64,
    sync: Arc<SyncState>,
    quit: Arc<AtomicBool>,
    thread: Mutex<Option<JoinHandle<()>>>,
    has_session: Arc<AtomicBool>,
    duration_ms: Arc<AtomicU64>,
}

impl Player {
    pub fn start(cfg: PlayerConfig) -> Arc<Self> {
        let (tx, rx) = mpsc::channel::<Cmd>();
        let mailbox = Arc::new(FrameMailbox {
            frame: Mutex::new(None),
            updated: AtomicU64::new(0),
        });
        let sync = SyncState::new();
        let quit = Arc::new(AtomicBool::new(false));
        let has_session = Arc::new(AtomicBool::new(false));
        let duration_ms = Arc::new(AtomicU64::new(0));

        let sync_t = sync.clone();
        let quit_t = quit.clone();
        let has_t = has_session.clone();
        let dur_t = duration_ms.clone();
        let mailbox_t = mailbox.clone();

        let thread = std::thread::Builder::new()
            .name("octavius-playback".into())
            .spawn(move || {
                if let Err(e) = run_engine(cfg, rx, mailbox_t, sync_t, quit_t, has_t, dur_t) {
                    tracing::error!("[PLAYBACK] engine thread exited with error: {e}");
                }
            })
            .expect("spawn playback engine thread");

        Arc::new(Self {
            tx,
            mailbox,
            seen_update: AtomicU64::new(0),
            sync,
            quit,
            thread: Mutex::new(Some(thread)),
            has_session,
            duration_ms,
        })
    }

    /// Load (or live-reload) a project snapshot. `keep_position` resumes the
    /// current playhead — used on every edit so changes appear immediately.
    pub fn load(&self, snapshot: ExportSnapshot, keep_position: bool) {
        let _ = self
            .tx
            .send(Cmd::Load { snapshot: Box::new(snapshot), keep_position });
    }

    pub fn play(&self) {
        let _ = self.tx.send(Cmd::Play);
    }
    pub fn pause(&self) {
        let _ = self.tx.send(Cmd::Pause);
    }
    pub fn toggle(&self) {
        let _ = self.tx.send(Cmd::Toggle);
    }
    pub fn stop(&self) {
        let _ = self.tx.send(Cmd::Stop);
    }
    pub fn seek_ms(&self, ms: f64) {
        let _ = self.tx.send(Cmd::SeekMs(ms.max(0.0)));
    }
    pub fn step_frames(&self, n: i64) {
        let _ = self.tx.send(Cmd::StepFrames(n));
    }
    /// Force re-render of the current frame (inspector edit without a
    /// revision bump — e.g. a live slider drag).
    pub fn refresh(&self) {
        let _ = self.tx.send(Cmd::Refresh);
    }
    pub fn set_loop(&self, region: Option<(f64, f64)>) {
        let _ = self.tx.send(Cmd::SetLoop(region));
    }

    /// Take the newest rendered frame if one has not been taken yet.
    pub fn recv_frame(&self) -> Option<FrameSample> {
        let current = self.mailbox.updated.load(Ordering::Relaxed);
        if current == self.seen_update.load(Ordering::Relaxed) {
            return None;
        }
        self.seen_update.store(current, Ordering::Relaxed);
        self.mailbox.frame.lock().clone()
    }

    pub fn position_ms(&self) -> f64 {
        self.sync.position_ms()
    }
    pub fn duration_ms(&self) -> f64 {
        (self.duration_ms.load(Ordering::Relaxed) as f64) / 1000.0
    }
    pub fn is_playing(&self) -> bool {
        self.sync.playing.load(Ordering::Relaxed)
    }
    pub fn has_session(&self) -> bool {
        self.has_session.load(Ordering::Relaxed)
    }
    pub fn sync_state(&self) -> Arc<SyncState> {
        self.sync.clone()
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(Cmd::Quit);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.quit.store(true, Ordering::Relaxed);
        let _ = self.tx.send(Cmd::Quit);
        if let Some(h) = self.thread.lock().take() {
            let _ = h.join();
        }
    }
}

fn publish(
    mailbox: &Arc<FrameMailbox>,
    sample: FrameSample,
) {
    *mailbox.frame.lock() = Some(sample);
    mailbox.updated.fetch_add(1, Ordering::Relaxed);
}

#[allow(clippy::too_many_arguments)]
fn run_engine(
    cfg: PlayerConfig,
    rx: Receiver<Cmd>,
    mailbox: Arc<FrameMailbox>,
    sync: Arc<SyncState>,
    quit: Arc<AtomicBool>,
    has_session: Arc<AtomicBool>,
    duration_ms: Arc<AtomicU64>,
) -> Result<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    let mut sink = AudioSink::new(sync.clone());
    // Best-effort device open — a machine with no audio device must still
    // play video (wall-clock fallback below).
    match sink.open() {
        Ok(()) => {}
        Err(e) => tracing::warn!("[PLAYBACK] audio device unavailable: {e} — silent playback"),
    }

    let mut session: Option<Session> = None;
    // Provider cache survives loads so scrubbing an edited project does not
    // re-probe media already decoded.
    let mut provider_cache: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    let mut cache = FrameCache::new(cfg.frame_cache_bytes);
    let mut revision = 0u64;
    let mut last_shown_frame: Option<u64> = None;
    let mut force_render = true;
    // Wall-clock fallback anchor for silent projects.
    let mut anchor_ms = 0.0f64;
    let mut anchor_at = Instant::now();
    // True when the cpal callback is advancing the cursor (non-empty mix and
    // an open stream). The pump checks this once per tick before the
    // fallback drives its own clock.
    let mut mix_present = false;
    let mut audio_master = false;
    let mut device_check = Instant::now();

    while !quit.load(Ordering::Relaxed) {
        // ── Commands (drain all; apply in order) ─────────────────────────
        let mut pending: Vec<Cmd> = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(c) => pending.push(c),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        for cmd in pending {
            match cmd {
                Cmd::Quit => return Ok(()),
                Cmd::Load { snapshot, keep_position } => {
                    let resume_ms = if keep_position { sync.position_ms() } else { 0.0 };
                    let snap_for_audio = (*snapshot).clone();
                    tracing::info!(
                        "[PLAYBACK] LOAD begin (resume {resume_ms:.0} ms, {} clips)",
                        snapshot.clips.len()
                    );
                    match build_session(&rt, &cfg, &mut provider_cache, *snapshot, revision + 1) {
                        Ok(sess) => {
                            revision = sess.revision;
                            has_session.store(true, Ordering::Relaxed);
                            let dur_bits = (sess.duration_ms * 1000.0) as u64;
                            duration_ms.store(dur_bits, Ordering::Relaxed);
                            sync.duration_ms_bits.store(dur_bits, Ordering::Relaxed);
                            last_shown_frame = None;
                            force_render = true;
                            cache.clear();

                            // Audio mix — the SAME function the export job
                            // calls (rack, automation, resample included).
                            let mixer = ner_audio::AudioMixer::new(48000, 2);
                            let buf = match mixer.render_audio(&snap_for_audio, &cfg.assets_dir) {
                                Ok(m) if !m.samples.is_empty() => AudioBuffer {
                                    samples: m.samples,
                                    sample_rate: m.sample_rate,
                                    channels: m.channels,
                                },
                                Ok(_) => AudioBuffer::empty(),
                                Err(e) => {
                                    tracing::warn!("[PLAYBACK] audio mix failed: {e}");
                                    AudioBuffer::empty()
                                }
                            };
                            let has_audio = !buf.samples.is_empty();
                            sink.set_buffer(buf);
                            mix_present = has_audio;
                            audio_master = mix_present && sink.is_open();
                            sync.set_position_ms(resume_ms);
                            anchor_ms = resume_ms;
                            anchor_at = Instant::now();
                            tracing::info!(
                                "[PLAYBACK] LOAD ready rev={revision} backend={} {}x{} {:.0} ms",
                                sess.backend,
                                sess.width,
                                sess.height,
                                sess.duration_ms
                            );
                            session = Some(sess);
                        }
                        Err(e) => {
                            tracing::error!("[PLAYBACK] LOAD failed: {e}");
                        }
                    }
                }
                Cmd::Play | Cmd::Toggle => {
                    let playing = sync.playing.load(Ordering::Relaxed);
                    let want_play = matches!(cmd, Cmd::Play) || !playing;
                    if want_play && !playing {
                        anchor_ms = sync.position_ms();
                        anchor_at = Instant::now();
                        sync.playing.store(true, Ordering::Relaxed);
                        sync.state_code.store(1, Ordering::Relaxed);
                        if sync.device_lost.load(Ordering::Relaxed) {
                            sync.device_lost.store(false, Ordering::Relaxed);
                            let _ = sink.open();
                        }
                    } else if !want_play && playing {
                        sync.playing.store(false, Ordering::Relaxed);
                        sync.state_code.store(2, Ordering::Relaxed);
                    }
                }
                Cmd::Pause => {
                    sync.playing.store(false, Ordering::Relaxed);
                    sync.state_code.store(2, Ordering::Relaxed);
                }
                Cmd::Stop => {
                    sync.playing.store(false, Ordering::Relaxed);
                    sync.state_code.store(0, Ordering::Relaxed);
                    sync.set_position_ms(0.0);
                    anchor_ms = 0.0;
                    anchor_at = Instant::now();
                    force_render = true;
                }
                Cmd::SeekMs(ms) => {
                    sync.set_position_ms(ms);
                    anchor_ms = ms;
                    anchor_at = Instant::now();
                    force_render = true;
                }
                Cmd::StepFrames(n) => {
                    if let Some(s) = &session {
                        let frame_ms = 1000.0 / s.fps;
                        let cur = sync.position_ms();
                        let target = if n >= 0 {
                            // Land exactly on the NEXT frame boundary.
                            ((cur / frame_ms).floor() + n as f64) * frame_ms
                        } else {
                            ((cur / frame_ms).ceil() + n as f64) * frame_ms
                        };
                        let target = target.clamp(0.0, s.duration_ms);
                        sync.set_position_ms(target);
                        anchor_ms = target;
                        anchor_at = Instant::now();
                        force_render = true;
                    }
                }
                Cmd::Refresh => {
                    force_render = true;
                }
                Cmd::SetLoop(region) => {
                    *sync.loop_ms_bits.lock() =
                        region.map(|(a, b)| ((a * 1000.0) as u64, (b * 1000.0) as u64));
                }
            }
        }

        // ── Device-loss recovery watchdog (every 2 s) ────────────────────
        if device_check.elapsed() > Duration::from_secs(2) {
            device_check = Instant::now();
            if sync.device_lost.load(Ordering::Relaxed) {
                tracing::info!("[PLAYBACK] audio device lost — reopening");
                if sink.open().is_ok() {
                    sync.device_lost.store(false, Ordering::Relaxed);
                    audio_master = mix_present && sink.is_open();
                }
            }
        }

        // ── Frame pump ───────────────────────────────────────────────────
        let s = match session.as_mut() {
            Some(s) => s,
            None => {
                std::thread::sleep(Duration::from_millis(8));
                continue;
            }
        };

        let mut time_ms = if sync.playing.load(Ordering::Relaxed) {
            if audio_master {
                // The cpal callback advances the cursor and performs the
                // ms-based loop wrap on the device side: audio is the master.
                sync.position_ms()
            } else {
                // No usable audio path (silent project or no output device):
                // wall-clock fallback, with loop wrap applied here.
                let mut t = anchor_ms + anchor_at.elapsed().as_secs_f64() * 1000.0;
                if let Some((li, lo)) = *sync.loop_ms_bits.lock() {
                    let (li_ms, lo_ms) = (li as f64 / 1000.0, lo as f64 / 1000.0);
                    if lo_ms > li_ms && t >= lo_ms {
                        t = li_ms + (t - li_ms) % (lo_ms - li_ms);
                        anchor_ms = t;
                        anchor_at = Instant::now();
                    }
                } else if t >= s.duration_ms {
                    sync.playing.store(false, Ordering::Relaxed);
                    sync.state_code.store(2, Ordering::Relaxed);
                }
                t = t.min(s.duration_ms);
                sync.set_position_ms(t);
                t
            }
        } else {
            sync.position_ms()
        };
        time_ms = time_ms.clamp(0.0, s.duration_ms);

        let frame_duration = 1000.0 / s.fps;
        let target_frame = (time_ms / frame_duration).round() as u64;

        let need_render = force_render || last_shown_frame != Some(target_frame);
        force_render = false;
        if need_render {
            let t0 = Instant::now();
            let frame_time_ms = target_frame as f64 * frame_duration;
            let rgba_opt = match cache.get(s.revision, target_frame) {
                Some(hit) => Some(hit),
                None => match render_preview_frame(s, frame_time_ms, target_frame) {
                    Ok(rgba) => {
                        let arc: Arc<[u8]> = Arc::from(rgba.into_boxed_slice());
                        cache.insert(CachedFrame {
                            frame_index: target_frame,
                            revision: s.revision,
                            time_ms: frame_time_ms,
                            width: s.width,
                            height: s.height,
                            rgba: arc.clone(),
                        });
                        Some(arc)
                    }
                    Err(e) => {
                        tracing::warn!("[PLAYBACK] render failed frame={target_frame}: {e}");
                        None
                    }
                },
            };

            if let Some(rgba) = rgba_opt {
                publish(
                    &mailbox,
                    FrameSample {
                        frame_index: target_frame,
                        time_ms: frame_time_ms,
                        width: s.width,
                        height: s.height,
                        rgba,
                        backend: s.backend,
                        revision: s.revision,
                    },
                );
                last_shown_frame = Some(target_frame);
                if t0.elapsed() > Duration::from_millis(40) {
                    tracing::debug!(
                        "[PLAYBACK_TIMING] frame={target_frame} render_ms={:?}",
                        t0.elapsed()
                    );
                }
            }
        }

        // Pace the pump faster than common video rates so frames are ready
        // when the audio cursor advances.
        std::thread::sleep(Duration::from_millis(6));
    }
    Ok(())
}

/// Render one frame through the real pipeline (evaluate → render). This is the
/// SINGLE frame implementation shared by BOTH the interactive preview and the
/// export pipeline (Rule D: preview and export cannot diverge — same evaluator,
/// same FrameContext construction, same RenderPipeline). `octavius-app`'s
/// export path calls this exact function.
pub fn evaluate_and_render(
    project: &ProjectState,
    pipeline: &mut RenderPipeline,
    providers: &HashMap<String, Arc<dyn FrameProvider>>,
    font_store: &Arc<FontStore>,
    eval: &EvaluationEngine,
    fps: f64,
    width: u32,
    height: u32,
    frame_index: u64,
) -> Result<Vec<u8>> {
    let time_ms = frame_index as f64 * (1000.0 / fps);
    let ctx = FrameContext {
        frame_index,
        time_ms,
        fps,
        width,
        height,
        cancel_token: EvalCancellationToken::new(),
        measurer: Some(font_store.clone()),
    };
    let evaluated = eval.evaluate(project, &ctx);
    let rendered = pipeline.render_frame(&evaluated, providers)?;
    Ok(rendered.rgba)
}

/// Render one preview frame through the real pipeline (evaluate → render).
fn render_preview_frame(s: &mut Session, time_ms: f64, frame_index: u64) -> Result<Vec<u8>> {
    let _ = time_ms; // exact frame time is derived from frame_index for parity
    evaluate_and_render(
        &s.project_state,
        &mut s.pipeline,
        &s.providers,
        &s.font_store,
        &s.eval,
        s.fps,
        s.width,
        s.height,
        frame_index,
    )
}

/// Build a session: providers → fonts → backend selection → pipeline.
fn build_session(
    rt: &tokio::runtime::Runtime,
    cfg: &PlayerConfig,
    provider_cache: &mut HashMap<String, Arc<dyn FrameProvider>>,
    snapshot: ExportSnapshot,
    revision: u64,
) -> Result<Session> {
    let fps = if snapshot.fps > 0.0 { snapshot.fps } else { 30.0 };
    let duration_ms = snapshot.duration_ms.max(0.0);

    // Canvas size with a cap for interactive preview (export keeps full size).
    let (mut w, mut h) = (snapshot.width.max(2), snapshot.height.max(2));
    if cfg.max_preview_dimension > 0 {
        let scale = (cfg.max_preview_dimension as f64 / (w.max(h) as f64)).min(1.0);
        if scale < 1.0 {
            w = ((((w as f64) * scale).max(64.0)) as u32) & !1;
            h = ((((h as f64) * scale).max(64.0)) as u32) & !1;
        }
    }

    // Project state (validates the snapshot exactly like export does).
    let project_state = ProjectState::from_snapshot(snapshot.clone())?;

    // Providers — cached across loads.
    let mut asset_store = AssetStore::new(cfg.assets_dir.clone());
    asset_store.preload_paths(&snapshot);
    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    for clip in &project_state.clips {
        if matches!(clip.clip_type, ner_snapshot::ClipType::Audio) {
            continue;
        }
        if let Some(src) = clip.details.get("src").and_then(|v| v.as_str()) {
            if src.is_empty() || providers.contains_key(src) {
                continue;
            }
            if let Some(cached) = provider_cache.get(src) {
                providers.insert(src.to_string(), cached.clone());
                continue;
            }
            match rt.block_on(asset_store.get_provider(src)) {
                Ok(p) => {
                    provider_cache.insert(src.to_string(), p.clone());
                    providers.insert(src.to_string(), p);
                }
                Err(e) => {
                    tracing::warn!("[PLAYBACK] provider unavailable for {src}: {e}");
                }
            }
        }
    }

    // Fonts — shared builder (same code path as export), durable cache.
    let used = ner_renderer::fonts::used_families_for(&project_state.clips);
    let font_store = Arc::new(ner_renderer::fonts::build_font_store(
        &project_state.fonts,
        &used,
        &cfg.font_cache_dir,
    ));

    // Backend selection — identical analysis to export.
    let gpu_registry = ner_preflight::CapabilityRegistry::gpu_supported();
    let cpu_registry = ner_preflight::CapabilityRegistry::cpu_supported();
    let report =
        ner_preflight::analyze_project_requirements(&snapshot, &gpu_registry, &cpu_registry);
    let prefer = match report.preferred_backend() {
        Some("cpu") => Some(Backend::Cpu),
        _ => None,
    };

    let pipeline = rt
        .block_on(RenderPipeline::with_backend(w, h, prefer))
        .with_font_store(font_store.clone());
    let backend = if pipeline.has_gpu() { "GPU" } else { "CPU" };

    Ok(Session {
        revision,
        project_state,
        pipeline,
        providers,
        font_store,
        eval: EvaluationEngine::new(),
        fps,
        width: w,
        height: h,
        duration_ms,
        backend,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colormatte_project(hex: &str, duration_ms: f64) -> ExportSnapshot {
        use octavius_core::model::*;
        let mut p = EditorProject::new("matte");
        p.meta.width = 320;
        p.meta.height = 240;
        p.meta.fps = 30.0;
        p.tracks.push(Track {
            id: "v1".to_string(),
            track_type: TrackType::Video,
            order: 0,
            name: "V1".to_string(),
            locked: false,
            muted: false,
            hidden: false,
            paired_track_id: None,
        });
        p.clips.push(Clip {
            id: "c1".to_string(),
            clip_type: ClipType::Colormatte,
            track_id: "v1".to_string(),
            display: TimeRange { from: 0.0, to: duration_ms },
            trim: TimeRange { from: 0.0, to: duration_ms },
            transform: Transform::default(),
            details: {
                let mut m = std::collections::HashMap::new();
                m.insert("color".to_string(), serde_json::Value::String(hex.to_string()));
                m
            },
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: Default::default(),
            link_group_id: None,
            label: None,
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: None,
            is_rotoscope_subject: false,
        });
        p.meta.background = "#000000".to_string();
        octavius_core::model::to_snapshot(&p)
    }

    fn tmp_cfg(tag: &str) -> PlayerConfig {
        let dir = std::env::temp_dir().join(format!("octavius-playback-test-{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        PlayerConfig {
            assets_dir: dir.join("assets"),
            font_cache_dir: dir.join("fonts"),
            max_preview_dimension: 0,
            frame_cache_bytes: 32 * 1024 * 1024,
        }
    }

    fn wait_frame(p: &Player, timeout_ms: u64) -> Option<FrameSample> {
        let start = Instant::now();
        loop {
            if let Some(f) = p.recv_frame() {
                return Some(f);
            }
            if start.elapsed().as_millis() as u64 > timeout_ms {
                return None;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn engine_renders_real_red_matte() {
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
        let cfg = tmp_cfg("red");
        let player = Player::start(cfg);
        player.load(colormatte_project("#FF0000", 1000.0), false);
        let frame = wait_frame(&player, 15_000).expect("frame within 15 s");
        assert_eq!(frame.width, 320);
        assert_eq!(frame.height, 240);
        // Real compositing: the matte must be opaque red with alpha 255.
        let (r, g, b, a) = (frame.rgba[0], frame.rgba[1], frame.rgba[2], frame.rgba[3]);
        assert!(r > 200 && g < 60 && b < 60 && a == 255, "pixel=({r},{g},{b},{a})");
        player.shutdown();
    }

    #[test]
    fn engine_frame_accurate_step_and_cache() {
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
        let cfg = tmp_cfg("step");
        let player = Player::start(cfg);
        player.load(colormatte_project("#00FF00", 2000.0), false);
        let f0 = wait_frame(&player, 15_000).expect("first frame");
        assert_eq!(f0.frame_index, 0);
        player.step_frames(10);
        let f1 = wait_frame(&player, 5_000).expect("stepped frame");
        assert_eq!(f1.frame_index, 10);
        // Exact frame time: 10 frames @ 30fps = 333.33 ms.
        assert!((f1.time_ms - 333.333).abs() < 0.5, "time {}", f1.time_ms);
        // Re-stepping to the same frame is served by the LRU cache
        // (deterministic bytes for identical inputs).
        player.step_frames(-10);
        player.step_frames(10);
        let f2 = wait_frame(&player, 5_000).expect("frame again");
        assert_eq!(f2.frame_index, 10);
        assert_eq!(f1.rgba[..], f2.rgba[..], "frame bytes must be identical");
        player.shutdown();
    }

    #[test]
    fn engine_play_advances_and_loops() {
        let _ = tracing_subscriber::fmt().with_test_writer().try_init();
        let cfg = tmp_cfg("play");
        let player = Player::start(cfg);
        player.load(colormatte_project("#0000FF", 1200.0), false);
        let _ = wait_frame(&player, 15_000).expect("first frame");
        player.set_loop(Some((0.0, 800.0)));
        player.play();
        // Position must advance and wrap back below the loop-out mark.
        let mut wrapped = false;
        let start = Instant::now();
        let mut last = 0.0f64;
        while start.elapsed() < Duration::from_secs(6) {
            let pos = player.position_ms();
            if pos > 400.0 {
                last = pos;
            }
            if last > 400.0 && pos < 400.0 {
                wrapped = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(wrapped, "playhead advanced to {last} then looped, got {}", player.position_ms());
        player.pause();
        player.shutdown();
    }
}
