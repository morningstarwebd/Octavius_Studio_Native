//! Native audio sink — cpal/WASAPI output driven by the mixed-timeline PCM
//! buffer produced by `ner-audio`'s AudioMixer (identical mix path as export).
//!
//! Audio is the MASTER CLOCK: the sink callback advances the shared cursor;
//! the video pump reads it. No audio work happens on the UI thread.
//!
//! The cursor counts DEVICE output frames (integer, no accumulation error).
//! Source position = cursor × src_sr / device_sr with linear interpolation on
//! read, so any device rate (44.1k/48k/96k) tracks the 48k mix.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Stream, StreamConfig};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// Interleaved f32 PCM at 48 kHz (the mixer's target format).
#[derive(Debug)]
pub struct AudioBuffer {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub channels: u16,
}

impl AudioBuffer {
    pub fn empty() -> Self {
        Self { samples: Vec::new(), sample_rate: 48000, channels: 2 }
    }
    pub fn total_src_frames(&self) -> u64 {
        if self.channels == 0 {
            0
        } else {
            (self.samples.len() / self.channels as usize) as u64
        }
    }
}

/// Shared playback sync state — written by the cpal callback + engine thread,
/// read by the UI.
pub struct SyncState {
    /// 0=stopped,1=playing,2=paused,3=seeking,4=buffering
    pub state_code: AtomicU64,
    pub playing: AtomicBool,
    /// Next DEVICE output frame index.
    pub cursor: AtomicU64,
    /// Device sample rate (set when the stream opens).
    pub out_sample_rate: AtomicU64,
    /// Mixer source rate (usually 48000).
    pub src_sample_rate: AtomicU64,
    /// Timeline duration in ms × 1000 (fixed point).
    pub duration_ms_bits: AtomicU64,
    /// Loop region (in_ms, out_ms) each × 1000 (fixed point); None = no loop.
    pub loop_ms_bits: Mutex<Option<(u64, u64)>>,
    /// Set when the audio stream errored — engine reopens the device.
    pub device_lost: AtomicBool,
}

impl SyncState {
    fn base() -> Self {
        Self {
            state_code: AtomicU64::new(0),
            playing: AtomicBool::new(false),
            cursor: AtomicU64::new(0),
            out_sample_rate: AtomicU64::new(48000),
            src_sample_rate: AtomicU64::new(48000),
            duration_ms_bits: AtomicU64::new(0),
            loop_ms_bits: Mutex::new(None),
            device_lost: AtomicBool::new(false),
        }
    }

    pub fn new() -> Arc<Self> {
        Arc::new(Self::base())
    }

    /// Current timeline position in ms (audio-master while playing).
    pub fn position_ms(&self) -> f64 {
        let out_sr = self.out_sample_rate.load(Ordering::Relaxed).max(1) as f64;
        self.cursor.load(Ordering::Relaxed) as f64 / out_sr * 1000.0
    }

    pub fn set_position_ms(&self, ms: f64) {
        let ms = ms.max(0.0);
        let out_sr = self.out_sample_rate.load(Ordering::Relaxed).max(1) as f64;
        self.cursor.store(((ms / 1000.0) * out_sr) as u64, Ordering::Relaxed);
    }
}

impl Default for SyncState {
    fn default() -> Self {
        Self::base()
    }
}

/// Channel-aware frame filler used by every typed cpal callback —
/// `out.len() = frames × channels`. Advances the shared cursor while playing.
fn fill_f32_ch(buf: &Arc<AudioBuffer>, sync: &SyncState, out: &mut [f32], out_ch: usize) {
    let out_ch = out_ch.max(1);
    if !sync.playing.load(Ordering::Relaxed) || buf.samples.is_empty() || buf.sample_rate == 0 {
        out.iter_mut().for_each(|s| *s = 0.0);
        return;
    }
    let out_sr = sync.out_sample_rate.load(Ordering::Relaxed).max(1) as f64;
    let src_sr = buf.sample_rate.max(1) as f64;
    let src_ch = (buf.channels as usize).max(1);
    let total_src = buf.total_src_frames() as usize;
    if total_src == 0 {
        out.iter_mut().for_each(|s| *s = 0.0);
        return;
    }
    let dur_ms = sync.duration_ms_bits.load(Ordering::Relaxed) as f64 / 1000.0;
    let end_src = if dur_ms > 0.0 {
        total_src.min(((dur_ms / 1000.0) * src_sr) as usize)
    } else {
        total_src
    };
    let loop_bits = *sync.loop_ms_bits.lock();

    let frames = out.len() / out_ch;
    let mut pos = 0usize;
    for _ in 0..frames {
        let cursor = sync.cursor.load(Ordering::Relaxed);
        let src_f = cursor as f64 * src_sr / out_sr;

        // Loop wrap (ms-based, rate independent): jump cursor back to loop-in
        // and emit one silent block; the next callback resumes at loop-in.
        if let Some((li, lo)) = loop_bits {
            let cur_ms = src_f / src_sr * 1000.0;
            let lo_ms = lo as f64 / 1000.0;
            if cur_ms >= lo_ms {
                let li_ms = li as f64 / 1000.0;
                let li_cursor = ((li_ms / 1000.0) * out_sr) as u64;
                sync.cursor.store(li_cursor, Ordering::Relaxed);
                out[pos..].iter_mut().for_each(|s| *s = 0.0);
                return;
            }
        }

        if src_f as usize >= end_src {
            // Reached the end — pause exactly at the boundary.
            sync.playing.store(false, Ordering::Relaxed);
            sync.state_code.store(2, Ordering::Relaxed);
            out[pos..].iter_mut().for_each(|s| *s = 0.0);
            return;
        }

        let f0 = (src_f as usize).min(total_src - 1);
        let f1 = (f0 + 1).min(total_src - 1);
        let frac = (src_f - f0 as f64) as f32;
        for c in 0..out_ch {
            let sc = c.min(src_ch - 1);
            let s0 = buf.samples[f0 * src_ch + sc];
            let s1 = buf.samples[f1 * src_ch + sc];
            out[pos] = s0 + (s1 - s0) * frac;
            pos += 1;
        }
        sync.cursor.store(cursor + 1, Ordering::Relaxed);
    }
}

/// Owns the cpal stream. The engine thread keeps this alive; `close()` stops
/// the stream and `open()` (re)creates it — used for device-loss recovery.
pub struct AudioSink {
    stream: Option<Stream>,
    buffer: Arc<Mutex<Arc<AudioBuffer>>>,
    sync: Arc<SyncState>,
}

impl AudioSink {
    pub fn new(sync: Arc<SyncState>) -> Self {
        Self {
            stream: None,
            buffer: Arc::new(Mutex::new(Arc::new(AudioBuffer::empty()))),
            sync,
        }
    }

    pub fn set_buffer(&self, buf: AudioBuffer) {
        self.sync.src_sample_rate.store(buf.sample_rate.max(1) as u64, Ordering::Relaxed);
        *self.buffer.lock() = Arc::new(buf);
    }

    pub fn sync(&self) -> Arc<SyncState> {
        self.sync.clone()
    }

    /// Open the default output stream. Idempotent: closes any existing stream.
    pub fn open(&mut self) -> anyhow::Result<()> {
        self.close();
        let device = cpal::default_host()
            .default_output_device()
            .ok_or_else(|| anyhow::anyhow!("no audio output device"))?;
        let config = device.default_output_config()?;
        let sample_format = config.sample_format();
        let stream_cfg: StreamConfig = config.config();

        self.sync.out_sample_rate.store(stream_cfg.sample_rate.0.max(1) as u64, Ordering::Relaxed);
        self.sync.cursor.store(0, Ordering::Relaxed);

        let buffer = self.buffer.clone();
        let sync = self.sync.clone();
        let err_fn = {
            let sync = sync.clone();
            move |e| {
                tracing::error!("[AUDIO] stream error: {e} — device will be reopened");
                sync.device_lost.store(true, Ordering::Relaxed);
            }
        };

        let out_ch = stream_cfg.channels.max(1) as usize;
        let mut built: Option<Stream> = None;

        macro_rules! try_build {
            ($ty:ty, $convert:expr) => {{
                let buffer2 = buffer.clone();
                let sync2 = sync.clone();
                let convert: fn(f32) -> $ty = $convert;
                let result = device.build_output_stream(
                    &stream_cfg,
                    move |data: &mut [$ty], _: &cpal::OutputCallbackInfo| {
                        let buf = buffer2.lock().clone();
                        let mut scratch: Vec<f32> = vec![0.0; data.len()];
                        fill_f32_ch(&buf, &sync2, &mut scratch, out_ch);
                        for (d, s) in data.iter_mut().zip(scratch.iter()) {
                            *d = convert(*s);
                        }
                    },
                    err_fn.clone(),
                    None,
                );
                match result {
                    Ok(s) => Some(s),
                    Err(e) => {
                        tracing::warn!("[AUDIO] build_output_stream failed: {e}");
                        None
                    }
                }
            }};
        }

        built = match sample_format {
            cpal::SampleFormat::F32 => try_build!(f32, |v: f32| v),
            cpal::SampleFormat::I16 => {
                try_build!(i16, |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i16)
            }
            cpal::SampleFormat::I32 => {
                try_build!(i32, |v: f32| (v.clamp(-1.0, 1.0) * i32::MAX as f32) as i32)
            }
            cpal::SampleFormat::F64 => try_build!(f64, |v: f32| v as f64),
            other => {
                tracing::warn!("[AUDIO] unsupported sample format {other:?} — running silent");
                None
            }
        };

        if let Some(s) = built {
            s.play()?;
            tracing::info!(
                "[AUDIO] cpal/WASAPI stream open: {} Hz, {} ch, format {sample_format:?}",
                stream_cfg.sample_rate.0,
                stream_cfg.channels,
            );
            self.stream = Some(s);
        }
        Ok(())
    }

    pub fn close(&mut self) {
        // cpal: dropping the Stream stops playback and releases the device.
        let _ = self.stream.take();
    }

    pub fn is_open(&self) -> bool {
        self.stream.is_some()
    }
}

impl Drop for AudioSink {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_state_position_roundtrip() {
        let s = SyncState::new();
        s.out_sample_rate.store(48000, Ordering::Relaxed);
        s.set_position_ms(1500.0);
        assert!((s.position_ms() - 1500.0).abs() < 0.1);
    }

    #[test]
    fn fill_silent_when_not_playing() {
        let s = SyncState::new();
        let buf = Arc::new(AudioBuffer {
            samples: vec![0.5; 4800],
            sample_rate: 48000,
            channels: 2,
        });
        let mut out = vec![1.0f32; 16];
        fill_f32_ch(&buf, &s, &mut out, 2);
        assert!(out.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn fill_advances_cursor_and_produces_samples() {
        let s = SyncState::new();
        s.playing.store(true, Ordering::Relaxed);
        s.out_sample_rate.store(48000, Ordering::Relaxed);
        s.duration_ms_bits.store(10_000_000, Ordering::Relaxed); // 10 s
        let mut samples = vec![0.0f32; 48000 * 2]; // 1 s of stereo
        for (i, v) in samples.iter_mut().enumerate() {
            *v = ((i % 2) as f32) * 0.25; // L=0, R=0.25
        }
        let buf = Arc::new(AudioBuffer { samples, sample_rate: 48000, channels: 2 });
        let mut out = vec![9.0f32; 8]; // 4 stereo frames
        fill_f32_ch(&buf, &s, &mut out, 2);
        assert_eq!(out[0], 0.0);
        assert_eq!(out[1], 0.25);
        assert_eq!(s.cursor.load(Ordering::Relaxed), 4);
    }

    #[test]
    fn fill_stops_at_end() {
        let s = SyncState::new();
        s.playing.store(true, Ordering::Relaxed);
        s.out_sample_rate.store(48000, Ordering::Relaxed);
        s.duration_ms_bits.store(0, Ordering::Relaxed);
        let buf = Arc::new(AudioBuffer {
            samples: vec![0.1; 4], // 1 stereo frame only
            sample_rate: 48000,
            channels: 2,
        });
        let mut out = vec![1.0f32; 8];
        fill_f32_ch(&buf, &s, &mut out, 2);
        assert!(!s.playing.load(Ordering::Relaxed));
    }
}
