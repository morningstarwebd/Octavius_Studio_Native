//! RNNoise neural noise suppression — safe Rust wrapper over the official
//! Xiph C implementation (sources adopted into this repository under
//! `crates/rnnoise/src`, BSD-3-Clause, see `COPYING`).
//!
//! API facts (from `include/rnnoise.h` and `src/denoise.c`):
//! - 48 kHz only, mono float32 frames of `rnnoise_get_frame_size()` samples
//!   (480 = 10 ms). Stereo = one state per channel (independent gains).
//! - `rnnoise_process_frame` returns a voice-activity/gain value per frame.
//! - Streaming by design: state persists across frames; no flushing needed
//!   beyond zero-padding the final partial frame.
//!
//! AMPLITUDE CONTRACT (critical): the C API expects float samples at
//! signed-16-bit PCM scale (e.g. a 0.25 sample arrives as ~8192), exactly
//! as the official demo does (`x[i] = tmp[i]` from `short tmp[]`,
//! rnnoise_demo.c:53-58). This wrapper therefore converts normalized
//! [-1, 1] audio by x32768 on input and /32768 on output. CRITICAL AUDIT
//! (2026-12-14): the wrapper previously passed normalized floats straight
//! through; at that scale the band-energy sum E stays < 0.04 and
//! `rnn_compute_frame_features` takes its silence bypass on (nearly)
//! every frame (denoise.c:389), so the neural model never ran.

use std::ffi::{c_int, c_void};
use std::ptr::NonNull;

#[repr(C)]
struct DenoiseState {
    _private: [u8; 0],
}

unsafe extern "C" {
    fn rnnoise_create(model: *mut c_void) -> *mut DenoiseState;
    fn rnnoise_destroy(st: *mut DenoiseState);
    fn rnnoise_process_frame(st: *mut DenoiseState, out: *mut f32, inp: *const f32) -> f32;
    fn rnnoise_get_frame_size() -> c_int;
}

pub struct RnNoise {
    state: NonNull<DenoiseState>,
}

impl RnNoise {
    pub fn new() -> Self {
        let state = unsafe { rnnoise_create(std::ptr::null_mut()) };
        let state = NonNull::new(state).expect("rnnoise_create returned null");
        Self { state }
    }

    pub fn frame_size() -> usize {
        unsafe { rnnoise_get_frame_size() as usize }
    }

    /// Process one frame of NORMALIZED [-1, 1] audio. `out` and `inp` must
    /// each hold `frame_size()` samples. Internally converts to/from the
    /// int16 PCM scale the C API expects (see module docs); non-finite
    /// inputs become 0 and conversion is clamped to +-4.0 full scale as a
    /// safety bound only (legitimate float peaks slightly above 1.0 pass
    /// through unclipped, matching the float API).
    /// Returns the frame's voice-activity value from the C API.
    /// NOTE: output of frame k is the processed INPUT of frame k-1
    /// (one-frame synthesis delay inside the C code); see `denoise_mono`
    /// for delay compensation.
    pub fn process_frame(&mut self, inp: &[f32], out: &mut [f32]) -> f32 {
        const SCALE: f32 = 32768.0;
        let n = Self::frame_size();
        assert_eq!(inp.len(), n, "input frame must be {n} samples");
        assert_eq!(out.len(), n, "output frame must be {n} samples");
        let scaled_in: Vec<f32> = inp.iter().map(|v| {
            if v.is_finite() { (v * SCALE).clamp(-4.0 * SCALE, 4.0 * SCALE) } else { 0.0 }
        }).collect();
        let mut scaled_out = vec![0f32; n];
        let vad = unsafe { rnnoise_process_frame(self.state.as_ptr(), scaled_out.as_mut_ptr(), scaled_in.as_ptr()) };
        for (o, v) in out.iter_mut().zip(scaled_out.iter()) {
            *o = if v.is_finite() { (v / SCALE).clamp(-4.0, 4.0) } else { 0.0 };
        }
        vad
    }

    /// Denoise a whole mono buffer in place, normalized [-1, 1] in/out.
    /// Zero-pads the final partial frame and appends one extra silent
    /// frame to flush the last real frame through the C synthesis delay,
    /// then discards the first (all-zero) output frame — exactly like the
    /// official demo (`if (!first) fwrite(...)`, rnnoise_demo.c:59) — so
    /// output is sample-aligned with input. State persists across all
    /// frames of this call. Sample rate must be 48 000 Hz.
    pub fn denoise_mono(&mut self, samples: &mut [f32]) {
        if samples.is_empty() { return; }
        let n = Self::frame_size();
        let orig_len = samples.len();
        let frames = orig_len.div_ceil(n);
        // Input frames + 1 flush frame of zeros.
        let mut padded = vec![0f32; (frames + 1) * n];
        padded[..orig_len].copy_from_slice(samples);
        let mut processed = vec![0f32; (frames + 1) * n];
        let mut out = vec![0f32; n];
        for i in 0..=frames {
            let inp: Vec<f32> = padded[i * n..(i + 1) * n].to_vec();
            self.process_frame(&inp, &mut out);
            processed[i * n..(i + 1) * n].copy_from_slice(&out);
        }
        // Drop first output frame (synthesis of zero state), shift by one
        // frame to compensate the internal delay, trim padding/flush.
        samples.copy_from_slice(&processed[n..n + orig_len]);
    }
}

impl Drop for RnNoise {
    fn drop(&mut self) {
        unsafe { rnnoise_destroy(self.state.as_ptr()) };
    }
}

impl Default for RnNoise {
    fn default() -> Self { Self::new() }
}

// SAFETY: DenoiseState is only accessed through process_frame calls on the
// owning thread; moving the handle between threads transfers that ownership.
unsafe impl Send for RnNoise {}

#[cfg(test)]
mod tests {
    use super::*;

    fn rng(seed: u64) -> impl FnMut() -> f32 {
        let mut s = seed;
        move || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((s >> 40) as f32 / (1u64 << 23) as f32) - 1.0
        }
    }
    fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }

    /// Speech-like harmonic bursts (no added noise), amp ~0.3, 48 kHz.
    fn speech_like(secs: f32, amp: f32) -> Vec<f32> {
        let sr = 48_000f32;
        let n = (sr * secs) as usize;
        (0..n).map(|i| {
            let t = i as f32 / sr;
            let env = if (0.2..1.2).contains(&t) || (1.6..2.6).contains(&t) { 1.0 } else { 0.0 };
            amp * env * (0.6 * (2.0 * std::f32::consts::PI * 150.0 * t).sin()
                + 0.3 * (2.0 * std::f32::consts::PI * 410.0 * t).sin()
                + 0.15 * (2.0 * std::f32::consts::PI * 900.0 * t).sin())
        }).collect()
    }

    #[test]
    fn frame_size_is_480() { assert_eq!(RnNoise::frame_size(), 480); }

    #[test]
    fn silence_stays_silent_and_finite() {
        let mut st = RnNoise::new();
        let mut x = vec![0f32; 48_000];
        st.denoise_mono(&mut x);
        assert!(x.iter().all(|v| v.is_finite() && *v == 0.0), "silence must stay exact silence");
    }

    #[test]
    fn loud_speech_like_input_engages_model() {
        // Official RNNoise expects int16-scale floats; at normalized scale an
        // unscaled wrapper never reaches the network (E < 0.04 bypass in
        // denoise.c) and VAD stays exactly 0.0 on every frame.
        let sig = speech_like(3.0, 0.30);
        let mut st = RnNoise::new();
        let n = RnNoise::frame_size();
        let mut engaged = 0usize;
        let mut out = vec![0f32; n];
        for fr in sig.chunks(n) {
            if fr.len() < n { break; }
            let vad = st.process_frame(fr, &mut out);
            if vad > 0.1 { engaged += 1; }
        }
        eprintln!("engaged frames (VAD>0.1): {engaged}");
        assert!(engaged >= 10, "model never engaged: only {engaged} frames with VAD>0.1");
    }

    #[test]
    fn noise_only_is_suppressed_at_normalized_levels() {
        for level in [0.02f32, 0.001] {
            let mut r = rng(1234);
            let mut x: Vec<f32> = (0..96_000).map(|_| r() * level).collect();
            let before = rms(&x);
            let mut st = RnNoise::new();
            st.denoise_mono(&mut x);
            let after = rms(&x[4800..86_400]); // skip warm-up, inspect steady state
            eprintln!("noise level {level}: rms {before:.6} -> {after:.6}");
            assert!(x.iter().all(|v| v.is_finite()));
            assert!(after < before * 0.7, "level {level}: {before} -> {after} (no suppression)");
        }
    }

    #[test]
    fn first_frame_is_not_dropped_or_delayed() {
        // rnnoise_process_frame synthesizes the PREVIOUS frame (delayed_X);
        // the official demo discards the first output frame. A wrapper that
        // keeps it emits one all-zero frame and shifts audio 480 samples.
        let mut sig = speech_like(1.0, 0.30);
        // make signal loud from sample 0 (speech_like starts at 0.2 s)
        for (i, v) in sig.iter_mut().enumerate() {
            let t = i as f32 / 48_000.0;
            *v = 0.30 * (0.6 * (2.0 * std::f32::consts::PI * 150.0 * t).sin() + 0.3 * (2.0 * std::f32::consts::PI * 410.0 * t).sin());
        }
        let mut st = RnNoise::new();
        st.denoise_mono(&mut sig);
        let first = rms(&sig[..480]);
        eprintln!("first-frame rms: {first}");
        // Before the fix this was EXACTLY 0.0 (synthesis of zero state).
        // After delay compensation it is the (warm-up-attenuated but
        // non-zero) processed first input frame, like the official demo's
        // first written frame.
        assert!(first > 1e-4, "first output frame is silent: {first} — delay not compensated");
    }

    #[test]
    fn near_full_scale_is_finite_and_bounded() {
        let mut sig: Vec<f32> = (0..48_000).map(|i| 0.99 * (2.0 * std::f32::consts::PI * 997.0 * i as f32 / 48_000.0).sin()).collect();
        let mut st = RnNoise::new();
        st.denoise_mono(&mut sig);
        assert!(sig.iter().all(|v| v.is_finite()));
        let peak = sig.iter().map(|v| v.abs()).fold(0f32, f32::max);
        eprintln!("near-full-scale out peak: {peak}, rms: {}", rms(&sig));
        assert!(peak < 2.0, "output peak exploded: {peak}");
        // NOTE: steady RMS is intentionally NOT asserted here. RNNoise is a
        // speech model; a pure 997 Hz tone is non-speech and the reference
        // implementation suppresses it strongly (observed steady-state RMS
        // ratio ~1e-3..1e-5 on this fixture after the scaling fix, vs ~1.0
        // in the broken bypass pass-through). Speech preservation is
        // verified on the real recording in the audit (speech p90 -11.7 vs
        // -11.6 dBFS original), not with sine fixtures.
    }

    #[test]
    fn one_khz_sine_finite_bounded_no_dc() {
        let mut sig: Vec<f32> = (0..48_000).map(|i| 0.25 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 48_000.0).sin()).collect();
        let mut st = RnNoise::new();
        st.denoise_mono(&mut sig);
        let r = rms(&sig[4800..43_200]) / (0.25 / std::f32::consts::SQRT_2);
        let dc = sig.iter().sum::<f32>() / sig.len() as f32;
        let peak = sig.iter().map(|v| v.abs()).fold(0f32, f32::max);
        eprintln!("1kHz sine steady-state rms ratio: {r}, dc: {dc}, peak: {peak}");
        assert!(sig.iter().all(|v| v.is_finite()));
        assert!(peak <= 0.4, "sine output peak amplified beyond input: {peak}");
        assert!(dc.abs() < 1e-3, "DC offset introduced: {dc}");
    }
}
