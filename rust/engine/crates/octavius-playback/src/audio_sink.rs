//! Native audio sink — replaces WebAudio scheduling (plan §2).
//!
//! DSP math / measure / loudness (ner-audio) is reused, never reimplemented.
//! The audio graph (`audio_chain` + `audio_export` + `ner_audio::AudioMixer`)
//! renders the *entire* project into one interleaved-stereo `Vec<f32>` at
//! 48 kHz (decode + resample + mix, once). The device sink then streams that
//! PCM through cpal in real time, with sample-accurate seek and a playhead
//! derived from the audio device clock.
//!
//! Why render-once + stream: the mixer is a pull-based full-project renderer,
//! not a real-time per-clip decoder. Caching the mixed PCM and playing it back
//! from a linear buffer is simpler and glitch-free for preview.
//!
//! `load()` deliberately does NOT open an audio device — it only renders the
//! buffer. Opening/owning a device and wall-clock A/V sync stay in the manual
//! verification gate (real hardware), so every piece of non-device logic
//! (render length, seek math, volume scaling, end-of-buffer silence) is
//! unit-tested headless.
//!
//! THREADING NOTE: `cpal::Stream` is `!Send` on Windows (it embeds `*mut ()`
//! WASAPI/COM handles), so it can never be stored in `AppState` — Tauri
//! requires managed state to be `Send + Sync`. The stream is therefore owned
//! by a dedicated audio thread and driven through a command channel, while the
//! device callback reads the shared `Arc<Mutex<SinkState>>`, which *is*
//! `Send + Sync`.

use std::path::Path;
#[cfg(feature = "legacy-audio-sink")]
use std::sync::{Arc, Mutex};

use octavius_core::model::Project;

#[cfg(feature = "legacy-audio-sink")]
use crate::audio_export::{project_to_audio_snapshot, AUDIO_TARGET_CHANNELS, AUDIO_TARGET_RATE};

/// Native audio output contract.
///
/// Kept intentionally minimal — `play`/`pause`/`set_volume` are the only
/// cross-device operations. Buffer loading, seeking, and playhead reading are
/// device-specific and live on the concrete sinks / `PreviewAudioSink` handle.
pub trait AudioSink {
    fn play(&mut self);
    fn pause(&mut self);
    fn set_volume(&mut self, volume_0_1: f32);
}

/// No-op sink for headless/tests (and the build with `legacy-audio-sink` off).
#[derive(Debug, Default)]
pub struct NullSink {
    pub volume: f32,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub playing: bool,
    pub active: bool,
    pub playhead_ms: f64,
}

impl AudioSink for NullSink {
    fn play(&mut self) {
        if self.active {
            self.playing = true;
        }
    }
    fn pause(&mut self) {
        self.playing = false;
    }
    fn set_volume(&mut self, volume_0_1: f32) {
        self.volume = volume_0_1;
    }
}

impl NullSink {
    pub fn seek(&mut self, playhead_ms: f64) {
        self.playhead_ms = playhead_ms;
    }
    pub fn current_playhead_ms(&self) -> f64 {
        self.playhead_ms
    }
    pub fn is_active(&self) -> bool {
        self.active
    }
    pub fn is_playing(&self) -> bool {
        self.playing
    }
    pub fn install_test_buffer(&mut self, samples: Vec<f32>) {
        self.active = !samples.is_empty();
    }
}

// ---------------------------------------------------------------------------
// cpal device sink (legacy render-once sink, gated behind `legacy-audio-sink`).
// ---------------------------------------------------------------------------

#[cfg(feature = "legacy-audio-sink")]
mod cpal_impl {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::FromSample;

    /// Transport commands for the dedicated audio thread that owns the
    /// `!Send` cpal `Stream`.
    enum AudioCmd {
        Play,
        Pause,
    }

    /// Shared, lock-protected sink state. The cpal data callback runs on the
    /// device thread and reaches this through an `Arc` clone; the UI thread
    /// (play/pause/seek/volume) reaches it through the same `Arc`. The buffer
    /// is large (whole project) but the critical section is a straight copy.
    struct SinkState {
        /// Interleaved stereo PCM @ `AUDIO_TARGET_RATE` (source channels = 2).
        buffer: Vec<f32>,
        /// Read cursor, in interleaved *source* samples (not device samples).
        position: usize,
        volume: f32,
        playing: bool,
        ended: bool,
        /// Transport-gain fade ramps (ms). Linear in/out applied per frame in
        /// `fill_f32`, so preview fades match the TS `audio-renderer`
        /// `linearRamp` shape without touching rack DSP (still parked).
        fade_in_ms: f64,
        fade_out_ms: f64,
    }

    impl SinkState {
        fn new() -> Self {
            Self {
                buffer: Vec::new(),
                position: 0,
                volume: 1.0,
                playing: false,
                ended: false,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
            }
        }
    }

    /// Real native output sink backed by cpal (Windows WASAPI, macOS CoreAudio,
    /// Linux ALSA/Pulse). Device ownership + wall-clock sync are the manual gate.
    ///
    /// The cpal `Stream` is NOT held here — it is owned by a spawned thread
    /// (see the module docs) so that this type stays `Send + Sync` and can be
    /// stored in Tauri managed state.
    pub struct CpalSink {
        state: Arc<Mutex<SinkState>>,
        /// Channel to the dedicated audio thread; the thread keeps the stream
        /// alive for as long as this `Sender` exists.
        cmd_tx: Mutex<Option<std::sync::mpsc::Sender<AudioCmd>>>,
    }

    impl Default for CpalSink {
        fn default() -> Self {
            Self::new()
        }
    }

    impl CpalSink {
        pub fn new() -> Self {
            Self {
                state: Arc::new(Mutex::new(SinkState::new())),
                cmd_tx: Mutex::new(None),
            }
        }

        /// Render the project's full mixed PCM into the shared buffer.
        ///
        /// Does NOT open a device (so it is headless-safe and testable). The
        /// audio thread is spawned lazily by `play()`. Re-rendering after a
        /// project edit simply replaces the buffer the callback reads.
        pub fn load(&mut self, project: &Project, assets_dir: &Path) -> anyhow::Result<()> {
            let snapshot = project_to_audio_snapshot(project);
            let mixer = ner_audio::AudioMixer::new(AUDIO_TARGET_RATE, AUDIO_TARGET_CHANNELS);
            let mixed = mixer
                .render_audio(&snapshot, assets_dir)
                .map_err(|e| anyhow::anyhow!("ner-audio mix failed: {:?}", e))?;
            let mut st = self.state.lock().unwrap();
            st.buffer = mixed.samples;
            st.position = 0;
            st.playing = false;
            st.ended = false;
            Ok(())
        }

        /// Spawn the dedicated audio thread, which builds and owns the cpal
        /// `Stream`. The stream is `!Send` on Windows, so it is created here,
        /// inside its own thread, and never crosses a thread boundary.
        fn spawn_audio_thread(&self) -> anyhow::Result<()> {
            let (tx, rx) = std::sync::mpsc::channel::<AudioCmd>();
            let state = self.state.clone();
            std::thread::spawn(move || {
                let stream = match build_output_stream(&state) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("octavius audio: device unavailable ({})", e);
                        return;
                    }
                };
                // Start silent; the transport drives play/pause.
                let _ = stream.pause();
                // Hold the stream alive until the sink (and thus `tx`) drops.
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        AudioCmd::Play => {
                            let _ = stream.play();
                        }
                        AudioCmd::Pause => {
                            let _ = stream.pause();
                        }
                    }
                }
            });
            let mut guard = self
                .cmd_tx
                .lock()
                .map_err(|_| anyhow::anyhow!("cmd_tx lock poisoned"))?;
            *guard = Some(tx);
            Ok(())
        }

        /// Seek to an absolute playhead (ms). Repositions the read cursor in the
        /// rendered buffer; safe to call while playing (enables scrub-follow).
        pub fn seek(&mut self, playhead_ms: f64) {
            let mut st = self.state.lock().unwrap();
            let frame = (playhead_ms / 1000.0 * AUDIO_TARGET_RATE as f64).round() as usize;
            st.position = (frame * AUDIO_TARGET_CHANNELS as usize).min(st.buffer.len());
            st.ended = false;
        }

        /// Current playhead in ms, derived from how many source samples the
        /// device callback has consumed.
        pub fn current_playhead_ms(&self) -> f64 {
            let st = self.state.lock().unwrap();
            (st.position as f64 / AUDIO_TARGET_CHANNELS as f64 / AUDIO_TARGET_RATE as f64) * 1000.0
        }

        pub fn is_ended(&self) -> bool {
            self.state.lock().unwrap().ended
        }

        /// Transport-armed flag the device callback keys off. The shell's
        /// pause path asserts this is false after pausing.
        pub fn is_playing(&self) -> bool {
            self.state.lock().map(|st| st.playing).unwrap_or(false)
        }

        pub fn buffer_len(&self) -> usize {
            self.state.lock().unwrap().buffer.len()
        }

        /// Synchronous, device-free pull of `frames` worth of output samples
        /// (used by tests to exercise the exact callback math). Returns
        /// interleaved samples laid out for `device_channels`.
        pub fn render_into(&self, device_channels: u16, frames: usize) -> Vec<f32> {
            let mut out = vec![0.0f32; frames * device_channels as usize];
            fill_f32(&self.state, device_channels, &mut out);
            out
        }

        /// Headless test hook: arm/disarm the transport WITHOUT opening a
        /// device, so the pull math (seek advance, volume scaling, end-of-buffer
        /// silence) is deterministic and CI-safe — no device, and no real-time
        /// device callbacks racing the assertions on machines that have one.
        #[cfg(test)]
        pub fn arm_transport(&mut self, playing: bool) {
            let mut st = self.state.lock().unwrap();
            st.playing = playing;
            if playing {
                st.ended = false;
            }
        }

        /// Transport-gain fade ramps (ms, negatives clamped to 0). Linear
        /// in/out applied per frame in `fill_f32`; rack DSP stays parked.
        pub fn set_fade(&mut self, fade_in_ms: f64, fade_out_ms: f64) {
            let mut st = self.state.lock().unwrap();
            st.fade_in_ms = fade_in_ms.max(0.0);
            st.fade_out_ms = fade_out_ms.max(0.0);
        }
    }

    impl CpalSink {
        /// Test/diagnostic buffer install (see `PreviewAudioSink::install_test_buffer`).
        pub(crate) fn install_test_buffer(&mut self, samples: Vec<f32>) {
            let mut st = self.state.lock().unwrap();
            st.buffer = samples;
            st.position = 0;
            st.playing = false;
            st.ended = false;
        }
    }

    impl AudioSink for CpalSink {
        fn play(&mut self) {
            // Transport intent first: the sink keeps tracking (silently) even
            // when the device cannot be opened, so a no-device machine degrades
            // to silent playback rather than a frozen transport.
            {
                let mut st = self.state.lock().unwrap();
                if st.buffer.is_empty() {
                    return;
                }
                // Restart from the top if we had already reached the end.
                if st.position >= st.buffer.len() {
                    st.position = 0;
                }
                st.playing = true;
                st.ended = false;
            }
            // Device is best-effort: spawn its thread lazily, keep going
            // silently if the device is unavailable.
            let need_thread = self.cmd_tx.lock().map(|g| g.is_none()).unwrap_or(true);
            if need_thread {
                if let Err(e) = self.spawn_audio_thread() {
                    eprintln!("octavius audio: device init skipped ({})", e);
                    return;
                }
            }
            if let Ok(tx) = self.cmd_tx.lock() {
                if let Some(tx) = tx.as_ref() {
                    let _ = tx.send(AudioCmd::Play);
                }
            }
        }

        fn pause(&mut self) {
            {
                let mut st = self.state.lock().unwrap();
                st.playing = false;
            }
            if let Ok(tx) = self.cmd_tx.lock() {
                if let Some(tx) = tx.as_ref() {
                    let _ = tx.send(AudioCmd::Pause);
                }
            }
        }

        fn set_volume(&mut self, volume_0_1: f32) {
            let mut st = self.state.lock().unwrap();
            st.volume = volume_0_1.clamp(0.0, 4.0);
        }
    }

    /// Build the cpal output stream for the default device, preferring a
    /// 48 kHz / stereo config (matching the rendered buffer).
    ///
    /// MUST be called on the thread that will own the returned `Stream` — it is
    /// `!Send` on Windows and must never cross a thread boundary.
    fn build_output_stream(state: &Arc<Mutex<SinkState>>) -> anyhow::Result<cpal::Stream> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| anyhow::anyhow!("no default audio output device"))?;

        let configs: Vec<_> = device
            .supported_output_configs()
            .map_err(|e| anyhow::anyhow!("supported output configs: {}", e))?
            .collect();

        // Prefer a config that supports our target rate and >= 2 channels.
        let chosen = configs
            .iter()
            .find(|c| {
                c.channels() >= AUDIO_TARGET_CHANNELS
                    && c.min_sample_rate().0 <= AUDIO_TARGET_RATE
                    && c.max_sample_rate().0 >= AUDIO_TARGET_RATE
            })
            .or_else(|| configs.first())
            .ok_or_else(|| anyhow::anyhow!("no supported output config"))?;

        let device_channels = chosen.channels().min(AUDIO_TARGET_CHANNELS);
        let supported: cpal::SupportedStreamConfig = if chosen.min_sample_rate().0
            <= AUDIO_TARGET_RATE
            && chosen.max_sample_rate().0 >= AUDIO_TARGET_RATE
        {
            chosen
                .clone()
                .with_sample_rate(cpal::SampleRate(AUDIO_TARGET_RATE))
        } else {
            // Device can't do 48 kHz — fall back to its own rate. The buffer
            // then plays at the device rate (slight pitch/speed shift). This is
            // a preview-only fallback; the manual gate validates on real hw.
            chosen.clone().with_sample_rate(chosen.min_sample_rate())
        };
        let sample_format = supported.sample_format();
        let stream_config: cpal::StreamConfig = supported.into();

        let err_fn = |e: cpal::StreamError| {
            eprintln!("octavius audio stream error: {}", e);
        };

        // One typed arm per `cpal::SampleFormat`.
        //
        // WHY A MACRO AND NOT A `SINK!` TRAIT OBJECT
        // -------------------------------------------
        // `build_output_stream` is generic over the callback's sample slice, so
        // the device callback must be monomorphised per sample type — there is
        // no single erased stream type to branch to. The *body* is identical
        // for every format, because `write_samples` already does the
        // f32 -> device-format conversion, so the arms are generated rather
        // than copy-pasted. A typo in one arm is a compile error, not a silent
        // runtime hole.
        //
        // WHY THE MATCH NAMES EVERY VARIANT
        // ----------------------------------
        // There is deliberately no `other =>` arm that reports the format as
        // merely unsupported and lets the caller read it as a missing sound
        // card. A previous version rejected anything outside f32/i16/u16 with
        // `unsupported cpal sample format: U8`, which `spawn_audio_thread`
        // then surfaced as "device unavailable" — indistinguishable from a
        // machine with no audio hardware, and it is exactly what a real
        // Windows device hit. Every `SampleFormat` cpal can name is now
        // dispatched.
        //
        // The trailing wildcard is not that old arm: `cpal::SampleFormat` is
        // `#[non_exhaustive]`, so the compiler requires one for forward
        // compatibility. It exists only so a future cpal variant is a clear
        // error instead of a compile break, and it is unreachable for every
        // format in use today.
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
                return Err(anyhow::anyhow!(
                    "cpal device offered sample format {other:?}, which this build has no \
                     conversion for (all ten cpal 0.15 formats are handled; this is a newer cpal)"
                ));
            }
        }
        .map_err(|e| anyhow::anyhow!("build output stream: {}", e))?;

        Ok(stream)
    }

    /// Linear transport-gain fade multiplier for one frame (0..1).
    ///
    /// Zero-length ramps pass through; positions outside the ramps pass
    /// through. Matches the TS `audio-renderer` `linearRamp` shape.
    fn fade_gain(pos_ms: f64, duration_ms: f64, fade_in_ms: f64, fade_out_ms: f64) -> f32 {
        let attack = if fade_in_ms > 0.0 {
            (pos_ms / fade_in_ms).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let release = if fade_out_ms > 0.0 {
            ((duration_ms - pos_ms) / fade_out_ms).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (attack * release) as f32
    }

    /// Core fill routine: pull up to `out.len()/device_channels` frames from the
    /// buffer starting at the shared cursor, apply volume, and lay them out for
    /// `device_channels` (mono -> take L; stereo -> L,R; >2 -> L,R + silence).
    /// Silence (and end-of-buffer) when not playing or past the end.
    fn fill_f32(state: &Arc<Mutex<SinkState>>, device_channels: u16, out: &mut [f32]) {
        let mut st = state.lock().unwrap();
        let src_channels = AUDIO_TARGET_CHANNELS as usize;
        let frames = out.len() / device_channels as usize;
        let vol = st.volume;
        if !st.playing {
            for s in out.iter_mut() {
                *s = 0.0;
            }
            return;
        }
        let (fade_in_ms, fade_out_ms) = (st.fade_in_ms, st.fade_out_ms);
        let duration_ms =
            st.buffer.len() as f64 / src_channels as f64 / AUDIO_TARGET_RATE as f64 * 1000.0;
        let mut pos = st.position;
        let buf = &st.buffer;
        for f in 0..frames {
            let (l, r) = if pos + 1 < buf.len() {
                (buf[pos], buf[pos + 1])
            } else {
                (0.0f32, 0.0f32)
            };
            pos += src_channels;
            let pos_ms = pos as f64 / src_channels as f64 / AUDIO_TARGET_RATE as f64 * 1000.0;
            let gain = vol * fade_gain(pos_ms, duration_ms, fade_in_ms, fade_out_ms);
            let base = f * device_channels as usize;
            for c in 0..device_channels as usize {
                out[base + c] = match c {
                    0 => l,
                    1 => r,
                    _ => 0.0f32,
                } * gain;
            }
        }
        st.position = pos;
        if st.position >= st.buffer.len() {
            st.playing = false;
            st.ended = true;
        }
    }

    /// cpal callback adapter: fill a buffer of ANY `cpal::Sample` type with the
    /// same device-free math via a temporary f32 scratch (cheap, ~8 KB per
    /// callback).
    ///
    /// This is the single conversion point for every device sample format —
    /// `build_output_stream` only chooses which `T` to instantiate it with. The
    /// mixer always produces interleaved stereo `f32`; the device gets whatever
    /// format it asked for, quantised by `cpal::FromSample`.
    fn write_samples<T: cpal::Sample + FromSample<f32>>(
        state: &Arc<Mutex<SinkState>>,
        device_channels: u16,
        data: &mut [T],
    ) {
        let mut tmp = vec![0.0f32; data.len()];
        fill_f32(state, device_channels, &mut tmp);
        for (i, s) in tmp.iter().enumerate() {
            data[i] = T::from_sample(*s);
        }
    }

    #[cfg(test)]
    mod sample_format_tests {
        use super::*;
        // `dasp_sample` puts `from_sample` on the `Sample` trait as a provided
        // method over `FromSample<S>`. `use super::*` does not re-export
        // `cpal_impl`'s private imports, and the calls below sit outside the
        // `T: cpal::Sample` bound that makes it resolve in `write_samples`, so
        // the trait must be in scope here too.
        use cpal::Sample;

        /// Interleaved stereo at +/-0.5 so the quantiser is exercised in both
        /// directions, in every format, without depending on a real device.
        const TONE: [f32; 8] = [0.5, -0.5, 0.5, -0.5, 0.5, -0.5, 0.5, -0.5];

        fn state_with_tone(playing: bool) -> Arc<Mutex<SinkState>> {
            let mut st = SinkState::new();
            st.buffer = TONE.to_vec();
            st.playing = playing;
            Arc::new(Mutex::new(st))
        }

        /// THE regression guard for the removed `other =>` arm.
        ///
        /// `build_output_stream` instantiates `write_samples` once per
        /// `cpal::SampleFormat`. If any format is missing from the dispatch, the
        /// stream never starts and the failure is reported as "device
        /// unavailable" — indistinguishable from a machine with no sound card.
        /// A real Windows device offered `U8` and hit exactly that.
        ///
        /// This asserts the conversion is *faithful* for all ten formats: the
        /// device buffer must equal `T::from_sample` of the very same `f32`
        /// values the shared mixer produced. It deliberately does NOT hardcode
        /// quantiser constants, because those belong to cpal; it pins the
        /// property we own — every format gets identical math.
        #[test]
        fn every_sample_format_receives_identical_f32_math() {
            // Each arm needs its OWN state: `fill_f32` advances `position`, so a
            // reference pass and a `write_samples` pass cannot share one.
            macro_rules! assert_format {
                ($ty:ty) => {{
                    let reference = state_with_tone(true);
                    let mut expected = vec![0.0f32; TONE.len()];
                    fill_f32(&reference, 2, &mut expected);
                    // Qualified, not `<$ty>::from_sample`: the bare path is only
                    // disambiguated by an explicit `Self: FromSample<f32>` bound.
                    let want: Vec<$ty> = expected
                        .iter()
                        .copied()
                        .map(<$ty as Sample>::from_sample)
                        .collect();

                    let actual_state = state_with_tone(true);
                    let mut actual = vec![<$ty as Default>::default(); TONE.len()];
                    write_samples::<$ty>(&actual_state, 2, &mut actual);

                    assert_eq!(
                        actual,
                        want,
                        "format {} must receive the shared f32 math verbatim",
                        stringify!($ty)
                    );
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

        /// A parked transport must emit the format's zero, not its minimum.
        ///
        /// Unsigned PCM has no negative range, so a format whose "silence" is
        /// wrong shows up as a DC offset — a constant buzz rather than a quiet
        /// pause. This is the check that would catch an `f32`-only `fill_f32`
        /// being reused for `u8` without conversion.
        #[test]
        fn a_parked_transport_silences_every_format_at_its_own_zero() {
            macro_rules! assert_zero {
                ($ty:ty) => {{
                    let state = state_with_tone(false);
                    let mut out = vec![<$ty as Default>::default(); TONE.len()];
                    write_samples::<$ty>(&state, 2, &mut out);

                    let zero = <$ty as Sample>::from_sample(0.0f32);
                    assert!(
                        out.iter().all(|&s| s == zero),
                        "format {} parked output must be its zero ({zero}), got {:?}",
                        stringify!($ty),
                        out
                    );
                }};
            }

            assert_zero!(f32);
            assert_zero!(f64);
            assert_zero!(i8);
            assert_zero!(i16);
            assert_zero!(i32);
            assert_zero!(i64);
            assert_zero!(u8);
            assert_zero!(u16);
            assert_zero!(u32);
            assert_zero!(u64);
        }

        /// The type parameter must actually change the buffer's contents.
        ///
        /// Without this, `every_sample_format_receives_identical_f32_math` would
        /// still pass if `write_samples` were accidentally monomorphised to
        /// `f32` for every arm.
        ///
        /// Unsigned PCM has no negative range, so a converter that dropped the
        /// sign would turn a +/-0.5 tone into a constant DC offset — a
        /// constant buzz instead of audio. This asserts the property we own
        /// (sign survives, nothing clips) without hardcoding dasp_sample's
        /// scaling, which maps half-scale to 192/64 rather than 127/128.
        #[test]
        fn an_unsigned_format_keeps_the_sign_of_the_signal() {
            let state = state_with_tone(true);
            let mut out = vec![0u8; TONE.len()];
            write_samples::<u8>(&state, 2, &mut out);

            for (i, (&sample, &source)) in out.iter().zip(TONE.iter()).enumerate() {
                if source > 0.0 {
                    assert!(
                        sample > 128,
                        "positive half-scale must sit above the u8 midpoint, got {sample} at {i}"
                    );
                } else {
                    assert!(
                        sample < 128,
                        "negative half-scale must sit below the u8 midpoint, got {sample} at {i}"
                    );
                }
                assert!(
                    sample > 0 && sample < 255,
                    "half-scale must not clip to either rail, got {sample} at {i}"
                );
            }
        }
    }
}

#[cfg(feature = "legacy-audio-sink")]
pub use cpal_impl::CpalSink;

/// Feature-aware sink handle used by the Tauri shell. Selects `CpalSink` when
/// the legacy `legacy-audio-sink` feature is compiled in, otherwise `NullSink`, so the
/// shell code is identical across both builds.
pub enum PreviewAudioSink {
    #[cfg(feature = "legacy-audio-sink")]
    Cpal(CpalSink),
    Null(NullSink),
}

impl Default for PreviewAudioSink {
    fn default() -> Self {
        Self::new()
    }
}

impl PreviewAudioSink {
    pub fn new() -> Self {
        #[cfg(feature = "legacy-audio-sink")]
        {
            PreviewAudioSink::Cpal(CpalSink::new())
        }
        #[cfg(not(feature = "legacy-audio-sink"))]
        {
            PreviewAudioSink::Null(NullSink::default())
        }
    }

    /// Render the project PCM (device-free). No-op on `NullSink`.
    pub fn load(&mut self, _project: &Project, _assets_dir: &Path) -> anyhow::Result<()> {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.load(_project, _assets_dir),
            PreviewAudioSink::Null(_) => Ok(()),
        }
    }

    /// Seek to an absolute playhead (ms).
    pub fn seek(&mut self, _playhead_ms: f64) {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.seek(_playhead_ms),
            PreviewAudioSink::Null(s) => s.seek(_playhead_ms),
        }
    }

    /// Current playhead in ms (audio-device clock). 0.0 on `NullSink`.
    pub fn current_playhead_ms(&self) -> f64 {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.current_playhead_ms(),
            PreviewAudioSink::Null(s) => s.current_playhead_ms(),
        }
    }

    /// True when a real PCM buffer is loaded (so drift-correction in the shell
    /// should steer the video clock toward this playhead).
    pub fn is_active(&self) -> bool {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.buffer_len() > 0,
            PreviewAudioSink::Null(s) => s.is_active(),
        }
    }

    /// True while the sink's transport is armed (device callback emits PCM
    /// rather than silence). The pause path asserts this is false after
    /// pausing — "audio confirmed stopped" as far as software state reaches;
    /// the device callback keys off the same flag, so no buffered audio can
    /// outlive it.
    pub fn is_playing(&self) -> bool {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.is_playing(),
            PreviewAudioSink::Null(s) => s.is_playing(),
        }
    }

    /// Install a synthetic PCM buffer so transport-coupling tests can arm
    /// `playing` without decoding media or opening a device. Test and
    /// diagnostic use only: production fills the buffer via `load`. The
    /// device thread is never started by this; `play()` sets the same
    /// software `playing` flag the device callback keys off, which is exactly
    /// the state the shell's pause/seek tripwires assert on.
    pub fn install_test_buffer(&mut self, _samples: Vec<f32>) {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.install_test_buffer(_samples),
            PreviewAudioSink::Null(s) => s.install_test_buffer(_samples),
        }
    }

    /// Transport-gain fade ramps (ms). No-op on `NullSink` output.
    pub fn set_fade(&mut self, fade_in_ms: f64, fade_out_ms: f64) {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.set_fade(fade_in_ms, fade_out_ms),
            PreviewAudioSink::Null(s) => {
                s.fade_in_ms = fade_in_ms.max(0.0);
                s.fade_out_ms = fade_out_ms.max(0.0);
            }
        }
    }

    pub fn is_ended(&self) -> bool {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.is_ended(),
            PreviewAudioSink::Null(_) => false,
        }
    }
}

impl AudioSink for PreviewAudioSink {
    fn play(&mut self) {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.play(),
            PreviewAudioSink::Null(s) => s.play(),
        }
    }
    fn pause(&mut self) {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.pause(),
            PreviewAudioSink::Null(s) => s.pause(),
        }
    }
    fn set_volume(&mut self, volume_0_1: f32) {
        match self {
            #[cfg(feature = "legacy-audio-sink")]
            PreviewAudioSink::Cpal(s) => s.set_volume(volume_0_1),
            PreviewAudioSink::Null(s) => s.set_volume(volume_0_1),
        }
    }
}

#[cfg(all(test, feature = "legacy-audio-sink"))]
mod tests {
    use super::*;
    use crate::audio_chain::{project_with_audio_clip, synthesize_sine, temp_assets, write_wav};

    fn fixture_project(dir: &Path, duration_ms: f64) -> Project {
        let asset = dir.join("beep.wav");
        let samples = synthesize_sine(duration_ms, 48_000, 440.0, 880.0, 0.5);
        write_wav(&asset, &samples, 48_000, 2).unwrap();
        project_with_audio_clip(
            dir,
            "beep.wav",
            duration_ms,
            serde_json::json!({"src": "beep.wav", "volume": 100}),
        )
    }

    #[test]
    fn load_renders_full_pcm_buffer_headless() {
        let dir = temp_assets("sink-load");
        let project = fixture_project(&dir, 250.0);
        let mut sink = CpalSink::new();
        // `load` must NOT open a device — it only renders PCM.
        sink.load(&project, &dir).unwrap();
        // 250 ms @ 48 kHz stereo => >= 24_000 interleaved f32 samples.
        assert!(
            sink.buffer_len() >= 24_000,
            "buffer len = {}",
            sink.buffer_len()
        );
    }

    #[test]
    fn seek_and_pull_advance_playhead_by_real_time() {
        let dir = temp_assets("sink-seek");
        let project = fixture_project(&dir, 500.0);
        let mut sink = CpalSink::new();
        sink.load(&project, &dir).unwrap();

        sink.seek(250.0);
        assert!(
            (sink.current_playhead_ms() - 250.0).abs() < 1.0,
            "playhead after seek = {}",
            sink.current_playhead_ms()
        );

        // Arm the transport without a device so the pull is deterministic.
        sink.arm_transport(true);
        assert!(
            sink.is_playing(),
            "an armed transport must report playing (the shell pause path asserts the negation)"
        );
        // Pull 100 ms (4800 frames) and confirm the playhead advanced ~100 ms.
        let _ = sink.render_into(2, 4800);
        assert!(
            (sink.current_playhead_ms() - 350.0).abs() < 2.0,
            "playhead after 100 ms pull = {}",
            sink.current_playhead_ms()
        );
    }

    #[test]
    fn volume_scales_output_and_end_of_buffer_silences() {
        let dir = temp_assets("sink-vol");
        let project = fixture_project(&dir, 100.0);
        let mut sink = CpalSink::new();
        sink.load(&project, &dir).unwrap();
        sink.seek(0.0);
        sink.set_volume(0.5);

        sink.arm_transport(true);
        let out = sink.render_into(2, 1000);
        // A sine starts at phase 0, so assert on the window PEAK rather than
        // sample 0: source amp 0.5 at sink volume 0.5 => peak ≈ 0.25.
        let peak = out.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
        assert!(
            peak > 0.2 && peak <= 0.3,
            "volume 0.5 of 0.5-amp sine should peak ≈ 0.25, got {}",
            peak
        );

        // Seeking past the end must produce silence and flag `ended`.
        sink.seek(10_000.0);
        let tail = sink.render_into(2, 100);
        assert!(
            tail.iter().all(|&s| s == 0.0),
            "past-end output must be silent"
        );
        assert!(sink.is_ended(), "should report ended past buffer");
    }

    #[test]
    fn sink_is_send_sync_for_tauri_managed_state() {
        // Guards the threading contract: `cpal::Stream` is !Send, so the sink
        // must remain Send + Sync by keeping the stream on its own thread.
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<CpalSink>();
        assert_send_sync::<PreviewAudioSink>();
    }

    #[test]
    fn fade_ramps_shape_output_linearly() {
        let dir = temp_assets("sink-fade");
        let project = fixture_project(&dir, 500.0);
        let mut sink = CpalSink::new();
        sink.load(&project, &dir).unwrap();
        sink.set_fade(100.0, 100.0);
        sink.seek(0.0);
        sink.arm_transport(true);

        // Pull the whole 500 ms buffer (24_000 frames) in one go.
        let out = sink.render_into(2, 24_000);
        let frame_amp = |f: usize| (out[f * 2].abs() + out[f * 2 + 1].abs()) / 2.0;
        // Attack: frame ~10 (≈0.2 ms) must be far quieter than mid-buffer.
        let attack = frame_amp(10);
        // Middle of the buffer (250 ms): full scale, peak ≈ 0.5-amp sine.
        let mid_peak = (10_000..14_000).map(frame_amp).fold(0.0f32, f32::max);
        // Release: last frame (≈500 ms) must be back near silence.
        let release = frame_amp(23_999);
        assert!(
            mid_peak > 0.3,
            "mid-buffer peak should be full scale, got {}",
            mid_peak
        );
        assert!(
            attack < mid_peak * 0.1,
            "attack frame should be <10% of mid {}, got {}",
            mid_peak,
            attack
        );
        assert!(
            release < 0.01,
            "release frame should be near silence, got {}",
            release
        );
    }
}
