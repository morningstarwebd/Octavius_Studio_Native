//! Application-level native `AudioSession` (audio-effect migration, Milestone 1).
//!
//! WHAT THIS IS
//! ------------
//! A long-lived, seekable audio session that plays a project WITHOUT
//! re-rendering the whole mix for every transport action. It is the native
//! successor to the render-once-then-stream `CpalSink` (`audio_sink.rs`):
//!
//! * `create()` decodes each audible clip's dry PCM ONCE (via
//!   `ner_audio::AudioMixer::prepare_dry_clip`, the same decode → resample →
//!   trim → rate → stereo pipeline `render_audio` uses) and renders each clip
//!   through its own `ner_audio` rack ONCE.
//! * Playback mixes the active clips per frame through a SHARED cpal output
//!   lifecycle (one stream, one callback, no per-clip/per-effect streams).
//! * `seek_ms` repositions one cursor — it never re-renders.
//! * `set_effect_param` re-renders ONLY the affected clip off the real-time
//!   callback and swaps that clip's `Arc` — the rest of the mix is untouched,
//!   and `AudioMixer::render_audio` (the whole-timeline renderer) is never
//!   called after `create()`.
//!
//! REAL-TIME CALLBACK CONTRACT
//! ---------------------------
//! The device callback (`write_samples`) and the device-free pull
//! (`fill_f32`) only: read scalars, sum PRE-RENDERED clip PCM, and write the
//! caller's buffer. No allocation, no file I/O, no graph compilation, no IPC,
//! and no DSP — the expensive work happens in `create` / `set_effect_param`
//! on the control thread. The only shared-state access is one short mutex
//! hold for the duration of a fill, the SAME contract `audio_sink`'s
//! `SinkState` already documents (the `!Send` cpal `Stream` is owned by its
//! own thread and reached through a command channel).
//!
//! SCOPE: this module is the session primitive. It does not touch the UI,
//! project serialization, TypeScript DSP, or the existing `octavius_audio_*`
//! sink. `create` deliberately does NOT open an audio device — like
//! `CpalSink::load` — so it is headless/CI-safe; the device is opened lazily
//! by `play`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Result};
use ner_protocol::snapshot::{Effect, ExportClip, ExportSnapshot};
use octavius_core::model::Project;

use crate::audio_export::{project_to_audio_snapshot, AUDIO_TARGET_CHANNELS, AUDIO_TARGET_RATE};

/// Session sample rate. Identical to the export mixer's target so preview and
/// export share one timeline domain.
pub const SESSION_RATE: u32 = AUDIO_TARGET_RATE;
/// Session channel count (stereo).
pub const SESSION_CHANNELS: u16 = AUDIO_TARGET_CHANNELS;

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
/// its current rendered PCM.
struct SessionClipRt {
    start_frame: u64,
    rendered: Arc<RenderedClip>,
}

/// The single shared session state. Read/written by the control thread
/// (`play`/`pause`/`seek`/`set_effect_param`) and read by the device callback.
struct SessionState {
    clips: Vec<SessionClipRt>,
    position_frames: u64,
    total_frames: u64,
    playing: bool,
    ended: bool,
    volume: f32,
}

/// Control-side preparation for one clip, retained so a live parameter update
/// can re-render just this clip. Never read by the real-time callback.
struct SessionClipPrep {
    clip_id: String,
    dry_l: Vec<f32>,
    dry_r: Vec<f32>,
    /// Enabled effects for this clip with `__measured*` params injected.
    effects: Vec<Effect>,
    /// Snapshot clip (trim/display/details) the render reads.
    clip: ExportClip,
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
    /// Test-only counter of per-clip re-renders, proving a live parameter
    /// change re-renders exactly the touched clip. The whole-project renderer
    /// is proven NOT to run by the EXTERNAL `ner_protocol::perf` counter
    /// (`resources().audio_mixes`), which only `AudioMixer::render_audio`
    /// increments — no session-owned counter can self-certify that.
    #[cfg(test)]
    clip_rerenders: std::sync::atomic::AtomicUsize,
}

impl AudioSession {
    /// Decode + rack every audible clip and build the session. Does NOT open an
    /// audio device (headless-safe); `play` opens it lazily.
    pub fn create(project: &Project, assets_dir: &Path) -> Result<Self> {
        let snapshot = project_to_audio_snapshot(project);
        let mixer = ner_audio::AudioMixer::new(SESSION_RATE, SESSION_CHANNELS);

        // Deterministic clip order — the same ordering `render_audio` mixes in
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
                dry_l: prepared.l,
                dry_r: prepared.r,
                effects: prepared.effects,
                clip: clip.clone(),
            });
        }
        let total_frames = recompute_total_frames(&rt);

        Ok(Self {
            state: Arc::new(Mutex::new(SessionState {
                clips: rt,
                position_frames: 0,
                total_frames,
                playing: false,
                ended: false,
                volume: 1.0,
            })),
            prep,
            snapshot,
            cmd_tx: Mutex::new(None),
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
        let total = self.state.lock().map(|st| st.total_frames).unwrap_or(0);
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
    /// top when the previous play reached the end.
    pub fn play(&mut self) {
        {
            let mut st = self.state.lock().unwrap();
            if st.total_frames == 0 {
                return;
            }
            if st.position_frames >= st.total_frames {
                st.position_frames = 0;
            }
            st.playing = true;
            st.ended = false;
        }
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
        if let Ok(mut st) = self.state.lock() {
            st.playing = false;
        }
        if let Ok(tx) = self.cmd_tx.lock() {
            if let Some(tx) = tx.as_ref() {
                let _ = tx.send(SessionAudioCmd::Pause);
            }
        }
    }

    /// Reposition the session cursor (ms). Pure cursor move: no clip is
    /// re-decoded, no mix is rebuilt.
    pub fn seek_ms(&mut self, time_ms: f64) {
        let mut st = self.state.lock().unwrap();
        let frame = (time_ms.max(0.0) / 1000.0 * SESSION_RATE as f64).round() as u64;
        st.position_frames = frame.min(st.total_frames);
        st.ended = false;
    }

    /// Current playhead (ms) derived from consumed session frames.
    pub fn playhead_ms(&self) -> f64 {
        let pos = self.state.lock().map(|st| st.position_frames).unwrap_or(0);
        pos as f64 / SESSION_RATE as f64 * 1000.0
    }

    pub fn is_playing(&self) -> bool {
        self.state.lock().map(|st| st.playing).unwrap_or(false)
    }

    pub fn is_ended(&self) -> bool {
        self.state.lock().map(|st| st.ended).unwrap_or(false)
    }

    /// Master session gain (0..1; clamped up to 4).
    pub fn set_volume(&mut self, volume_0_1: f32) {
        if let Ok(mut st) = self.state.lock() {
            st.volume = volume_0_1.clamp(0.0, 4.0);
        }
    }

    /// Apply one live effect-parameter change to ONE clip without rebuilding
    /// the project mix.
    ///
    /// Prepares the new clip PCM on the caller's thread (off the real-time
    /// callback), then swaps that clip's `Arc<RenderedClip>`; every other clip
    /// keeps its `Arc` untouched and `render_audio` is never called. Numeric
    /// params are inserted as numbers; boolean params keep their type; string
    /// (enum) params are rejected rather than clobbered.
    pub fn set_effect_param(
        &mut self,
        clip_id: &str,
        effect_id: &str,
        param: &str,
        value: f64,
    ) -> Result<()> {
        let mut st = self.state.lock().unwrap();
        let idx = self
            .prep
            .iter()
            .position(|c| c.clip_id == clip_id)
            .ok_or_else(|| anyhow!("no prepared clip '{clip_id}' in this session"))?;
        let prep = &mut self.prep[idx];
        let effect = prep
            .effects
            .iter_mut()
            .find(|e| e.id == effect_id)
            .ok_or_else(|| {
                anyhow!("no enabled effect '{effect_id}' on clip '{clip_id}' in this session")
            })?;
        match effect.params.get(param) {
            Some(serde_json::Value::Bool(_)) => {
                effect
                    .params
                    .insert(param.to_string(), serde_json::Value::Bool(value != 0.0));
            }
            Some(serde_json::Value::String(_)) => {
                return Err(anyhow!(
                    "parameter '{param}' on effect '{effect_id}' is a non-numeric enum value"
                ));
            }
            _ => {
                effect
                    .params
                    .insert(param.to_string(), serde_json::Value::from(value));
            }
        }

        // Re-render ONLY this clip (decode pipeline stays reused via dry PCM).
        let (l, r) = render_clip(
            &prep.dry_l,
            &prep.dry_r,
            &prep.effects,
            &self.snapshot,
            &prep.clip,
        )?;
        #[cfg(test)]
        self.clip_rerenders
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        // Swap the prepared PCM; clip index == prep index (built together).
        if let Some(slot) = st.clips.get_mut(idx) {
            slot.rendered = Arc::new(RenderedClip { l, r });
        }
        st.total_frames = recompute_total_frames(&st.clips);
        Ok(())
    }

    /// Live-update one clip's volume (percent, 0..200) and re-render only that
    /// clip — no project rebuild. Volume automation, when present, still wins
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
        let (l, r) = render_clip(
            &prep.dry_l,
            &prep.dry_r,
            &prep.effects,
            &self.snapshot,
            &prep.clip,
        )?;
        let mut st = self.state.lock().unwrap();
        if let Some(slot) = st.clips.get_mut(idx) {
            slot.rendered = Arc::new(RenderedClip { l, r });
        }
        st.total_frames = recompute_total_frames(&st.clips);
        Ok(())
    }

    /// Replace ONE clip's automation (keyframe) tracks and re-render only that
    /// clip — the automation analogue of `set_effect_param`.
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
        let (l, r) = render_clip(
            &prep.dry_l,
            &prep.dry_r,
            &prep.effects,
            &self.snapshot,
            &prep.clip,
        )?;
        #[cfg(test)]
        self.clip_rerenders
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        let mut st = self.state.lock().unwrap();
        if let Some(slot) = st.clips.get_mut(idx) {
            slot.rendered = Arc::new(RenderedClip { l, r });
        }
        st.total_frames = recompute_total_frames(&st.clips);
        Ok(())
    }

    /// Measure the session mix at the current cursor.
    ///
    /// Read-only by construction: it sums PRE-RENDERED clip PCM (post-rack,
    /// post-fade, post-volume) under one short state lock. It cannot
    /// re-render, cannot mutate the mix, and adds no DSP to the device
    /// callback — the UI meters, the scope and the effect graphs read this
    /// instead of owning a second Web Audio graph.
    pub fn tap(&self, frames: usize, columns: usize, fft_size: usize) -> SessionTap {
        let frames = frames.clamp(64, 1 << 17);
        let columns = columns.clamp(1, 4096);
        let st = self.state.lock().unwrap();
        let start = st.position_frames;
        let win_end = start + frames as u64;

        let mut l = vec![0.0f32; frames];
        let mut r = vec![0.0f32; frames];
        for clip in &st.clips {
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
        if st.volume != 1.0 {
            for v in l.iter_mut() {
                *v *= st.volume;
            }
            for v in r.iter_mut() {
                *v *= st.volume;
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
            playing: st.playing,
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
    /// measure the result — the native replacement for the browser graph's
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

        let dry = [prep.dry_l.clone(), prep.dry_r.clone()];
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
        if let Ok(mut st) = self.state.lock() {
            st.playing = false;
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
            let state = self.state.clone();
            std::thread::spawn(move || {
                let stream = match cpal_impl::build_output_stream(&state) {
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

    /// Device-free pull of `frames` worth of output (tests/diagnostics) —
    /// exercises the exact real-time math with no device.
    pub fn render_into(&self, device_channels: u16, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0f32; frames * device_channels.max(1) as usize];
        fill_f32(&self.state, device_channels, &mut out);
        out
    }

    /// Headless test hook: arm/disarm the transport without opening a device.
    #[cfg(test)]
    pub fn arm_transport(&mut self, playing: bool) {
        let mut st = self.state.lock().unwrap();
        st.playing = playing;
        if playing {
            st.ended = false;
        }
    }
}

impl Drop for AudioSession {
    fn drop(&mut self) {
        if let Ok(mut st) = self.state.lock() {
            st.playing = false;
        }
        if let Ok(mut g) = self.cmd_tx.lock() {
            *g = None;
        }
    }
}

/// One live measurement of the session mix at the current cursor.
///
/// The UI (meters, scope, analysis drawer, effect graphs) consumes this — there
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
        _ => 0.0,
    }
}

fn clip_start_frame(start_ms: f64) -> u64 {
    (start_ms.max(0.0) / 1000.0 * SESSION_RATE as f64) as u64
}

fn recompute_total_frames(clips: &[SessionClipRt]) -> u64 {
    clips
        .iter()
        .map(|c| c.start_frame + c.rendered.frames() as u64)
        .max()
        .unwrap_or(0)
}

/// Render one clip's dry PCM through its rack, clip volume and fades — the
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

    // Clip volume (static or keyframed, percent → linear).
    let volume_auto = ner_audio::rack::automation_helpers::volume_automation(snapshot, clip);
    let volume: f64 = clip
        .details
        .get("volume")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let (mut l, mut r) =
        ner_audio::rack::automation_helpers::apply_volume(l, r, volume, volume_auto.as_ref(), sr);

    // Bound the contribution to the clip's effective timeline window.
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
    let source_duration_secs = (clip.trim.to - clip.trim.from).max(0.0) / 1000.0 / static_effective;
    let trimmed_duration_secs = l.len() as f64 / sr;
    let effective_duration = source_duration_secs.min(trimmed_duration_secs);
    let max_mix = (effective_duration * sr).floor() as usize;
    let mix_len = l.len().min(max_mix);

    // Fades (fadeInMs / fadeOutMs), tolerant of string-or-number details.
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
// Real-time mixing (no allocation, no I/O, no DSP).
// ---------------------------------------------------------------------------

/// Sum every clip active at `frame` (additive, no soft clip — export contract).
#[inline]
fn mix_frame(st: &SessionState, frame: u64) -> (f32, f32) {
    let mut l = 0.0f32;
    let mut r = 0.0f32;
    for clip in &st.clips {
        if frame < clip.start_frame {
            continue;
        }
        let idx = (frame - clip.start_frame) as usize;
        if let Some(&sl) = clip.rendered.l.get(idx) {
            l += sl;
            r += clip.rendered.r.get(idx).copied().unwrap_or(0.0);
        }
    }
    (l, r)
}

/// Core device-free fill: sum clips from the shared cursor into `out`, applying
/// master volume, and lay out for `device_channels` (mono → L; stereo → L,R;
/// >2 → L,R + silence). Silence when not playing; parks and flags `ended` at
/// the session end. No allocation.
fn fill_f32(state: &Arc<Mutex<SessionState>>, device_channels: u16, out: &mut [f32]) {
    let mut st = state.lock().unwrap();
    let dv_ch = device_channels.max(1) as usize;
    let frames = out.len() / dv_ch;
    if !st.playing {
        for s in out.iter_mut() {
            *s = 0.0;
        }
        return;
    }
    let vol = st.volume;
    let mut pos = st.position_frames;
    for f in 0..frames {
        let (l, r) = mix_frame(&st, pos);
        let base = f * dv_ch;
        for c in 0..dv_ch {
            out[base + c] = match c {
                0 => l,
                1 => r,
                _ => 0.0,
            } * vol;
        }
        pos += 1;
    }
    st.position_frames = pos;
    if st.total_frames > 0 && st.position_frames >= st.total_frames {
        st.playing = false;
        st.ended = true;
    }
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
    pub fn build_output_stream(state: &Arc<Mutex<SessionState>>) -> anyhow::Result<cpal::Stream> {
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
                        let state = state.clone();
                        move |data: &mut [$ty], _info: &cpal::OutputCallbackInfo| {
                            write_samples(&state, device_channels, data)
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

    /// cpal callback adapter for ANY `cpal::Sample` type: identical mix math as
    /// `fill_f32`, converting per sample with no scratch allocation.
    pub(super) fn write_samples<T: cpal::Sample + FromSample<f32>>(
        state: &Arc<Mutex<SessionState>>,
        device_channels: u16,
        data: &mut [T],
    ) {
        let mut st = state.lock().unwrap();
        let dv_ch = device_channels.max(1) as usize;
        let frames = data.len() / dv_ch;
        if !st.playing {
            let zero = T::from_sample(0.0f32);
            for s in data.iter_mut() {
                *s = zero;
            }
            return;
        }
        let vol = st.volume;
        let mut pos = st.position_frames;
        for f in 0..frames {
            let (l, r) = mix_frame(&st, pos);
            let base = f * dv_ch;
            for c in 0..dv_ch {
                let v = match c {
                    0 => l,
                    1 => r,
                    _ => 0.0,
                } * vol;
                data[base + c] = T::from_sample(v);
            }
            pos += 1;
        }
        st.position_frames = pos;
        if st.total_frames > 0 && st.position_frames >= st.total_frames {
            st.playing = false;
            st.ended = true;
        }
    }
}

#[cfg(all(test, feature = "audio-device"))]
mod sample_format_tests {
    use super::*;
    use cpal::Sample;

    const TONE: [f32; 8] = [0.5, -0.5, 0.5, -0.5, 0.5, -0.5, 0.5, -0.5];

    fn state_with_tone(playing: bool) -> Arc<Mutex<SessionState>> {
        let clip = RenderedClip {
            l: vec![0.5f32; 4],
            r: vec![-0.5f32; 4],
        };
        Arc::new(Mutex::new(SessionState {
            clips: vec![SessionClipRt {
                start_frame: 0,
                rendered: Arc::new(clip),
            }],
            position_frames: 0,
            total_frames: 4,
            playing,
            ended: false,
            volume: 1.0,
        }))
    }

    /// The conversion path must be faithful for every sample format.
    #[test]
    fn every_sample_format_receives_identical_f32_math() {
        macro_rules! assert_format {
            ($ty:ty) => {{
                let reference = state_with_tone(true);
                let mut expected = vec![0.0f32; TONE.len()];
                fill_f32(&reference, 2, &mut expected);
                let want: Vec<$ty> = expected
                    .iter()
                    .copied()
                    .map(<$ty as Sample>::from_sample)
                    .collect();

                let actual_state = state_with_tone(true);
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
        // tests/audio_session_no_project_rerender.rs — a session-owned counter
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
        // +12 dB ≈ 3.98×: the same source must be measurably louder.
        assert!(
            after > before * 2.0,
            "param update must change output: before {before}, after {after}"
        );
    }

    #[test]
    fn live_param_change_matches_a_fresh_session_and_export_render() {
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

        assert_eq!(
            live_out, reference_out,
            "a live parameter change must match a from-scratch session render"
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

    // ── Milestone 2: audio-effect automation ─────────────────────────────────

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
        // a cursor move — not a re-render).
        let start_b = window_peak(&mut session, 0.0, 2400);

        assert!(late > start_a * 3.0, "forward seek must land on the ramp ({start_a} -> {late})");
        assert!(
            (start_b - start_a).abs() <= start_a * 0.05,
            "backward seek must re-evaluate identically ({start_a} vs {start_b})"
        );
    }

    #[test]
    fn automation_t_zero_is_the_clip_start_not_timeline_zero() {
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
        let dir = temp_assets("session-kf-boundary");
        let mut project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        // A 5 s ramp on a 500 ms clip: only the first tenth of the segment is
        // audible, so the gain must creep (-20 → ≈-16 dB), never jump to +20 dB.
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
    fn clip_start_offset_and_trim_window_are_honored() {
        let dir = temp_assets("session-offset");
        // Clip starts at 200 ms on the timeline.
        let project = project_with_gain(&dir, "beep.wav", 500.0, 200.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.arm_transport(true);

        // First 200 ms (0..200 ms region): the clip has not started → silence.
        let head = session.render_into(2, 9600);
        assert!(peak(&head) < 1e-6, "before clip start must be silent");

        // Next window (200..300 ms): the clip is active → audible.
        let body = session.render_into(2, 4800);
        assert!(peak(&body) > 0.1, "clip window must be audible");
    }

    #[test]
    fn muted_track_is_not_mixed() {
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
            "0.5-amp sine peak ≈ -6 dBFS, got {}",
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
        let dir = temp_assets("session-volume");
        let project = project_with_gain(&dir, "beep.wav", 500.0, 0.0, 0.0, 100.0, 0.0, 0.0);
        let mut session = AudioSession::create(&project, &dir).unwrap();
        session.set_volume(0.5);
        session.arm_transport(true);
        let out = session.render_into(2, 4800);
        let p = peak(&out);
        assert!(
            p > 0.1 && p <= 0.3,
            "0.5 gain of 0.5-amp sine ≈ 0.25, got {p}"
        );
    }
}
