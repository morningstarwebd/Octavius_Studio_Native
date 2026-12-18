//! Master true-peak lookahead limiter (ITU-R BS.1770-4 4× polyphase detection).
//!
//! Enforces a true-peak ceiling (default `-1.0 dBTP`) at the master output bus
//! for both offline export (`AudioMixer`) and live preview (`AudioSession`).
//! Signals whose 4× oversampled true peak stays at or below the ceiling pass
//! through at exact `1.0` unity gain (bit-exact).

use crate::analysis::loudness::{polyphase_table, Polyphase, TP_HALF_TAPS, TP_TAPS};

/// Default broadcast/delivery true-peak ceiling in dBTP.
pub const DEFAULT_CEILING_DBTP: f64 = -1.0;

/// Default lookahead in milliseconds (~64 frames at 48 kHz, >= `TP_HALF_TAPS`).
pub const DEFAULT_LOOKAHEAD_MS: f64 = 1.3334;

/// Default gain-recovery release time constant in milliseconds.
pub const DEFAULT_RELEASE_MS: f64 = 100.0;

/// Safety margin (~0.02 dB) below `ceiling_dbtp` so smooth lookahead gain ramps
/// never cause a fractional-dB inter-sample overshoot above `ceiling_dbtp`.
const CEILING_GUARD_LINEAR: f64 = 0.9975;

#[derive(Debug, Clone, Copy)]
pub struct MasterLimiterConfig {
    pub ceiling_dbtp: f64,
    pub lookahead_ms: f64,
    pub release_ms: f64,
}

impl Default for MasterLimiterConfig {
    fn default() -> Self {
        Self {
            ceiling_dbtp: DEFAULT_CEILING_DBTP,
            lookahead_ms: DEFAULT_LOOKAHEAD_MS,
            release_ms: DEFAULT_RELEASE_MS,
        }
    }
}

/// Stateful, channel-linked lookahead true-peak limiter.
///
/// Zero heap allocations occur inside [`Self::push_frame`] or
/// [`Self::process_interleaved`], making it safe for real-time worker loops.
pub struct MasterTruePeakLimiter {
    channels: usize,
    lookahead: usize,
    ramp_len: usize,
    target_ceiling: f64,
    release_coeff: f32,
    table: Polyphase,
    /// Circular delay line: `lookahead * channels` interleaved samples.
    delay_buf: Vec<f32>,
    /// Circular lookahead gain envelope: `lookahead` frames.
    gain_buf: Vec<f32>,
    /// Per-channel `TP_TAPS`-sample history for 4× polyphase evaluation.
    tp_hist: Vec<[f32; TP_TAPS]>,
    tp_pos: usize,
    delay_idx: usize,
    env: f32,
}

impl MasterTruePeakLimiter {
    pub fn new(channels: usize, sample_rate: u32, config: MasterLimiterConfig) -> Self {
        let ch = channels.max(1);
        let sr = (sample_rate.max(1)) as f64;
        let lookahead = ((config.lookahead_ms / 1000.0) * sr)
            .ceil()
            .max((TP_HALF_TAPS + 1) as f64) as usize;
        let ramp_len = lookahead - TP_HALF_TAPS;
        let target_ceiling = 10.0_f64.powf(config.ceiling_dbtp / 20.0) * CEILING_GUARD_LINEAR;
        let release_samples = ((config.release_ms / 1000.0) * sr).max(1.0);
        let release_coeff = (-1.0 / release_samples).exp() as f32;

        Self {
            channels: ch,
            lookahead,
            ramp_len,
            target_ceiling,
            release_coeff,
            table: polyphase_table(),
            delay_buf: vec![0.0; lookahead * ch],
            gain_buf: vec![1.0; lookahead],
            tp_hist: vec![[0.0; TP_TAPS]; ch],
            tp_pos: 0,
            delay_idx: 0,
            env: 1.0,
        }
    }

    pub fn lookahead_frames(&self) -> usize {
        self.lookahead
    }

    pub fn set_ceiling_dbtp(&mut self, ceiling_dbtp: f64) {
        self.target_ceiling = 10.0_f64.powf(ceiling_dbtp / 20.0) * CEILING_GUARD_LINEAR;
    }

    pub fn reset(&mut self) {
        self.delay_buf.fill(0.0);
        self.gain_buf.fill(1.0);
        for hist in &mut self.tp_hist {
            hist.fill(0.0);
        }
        self.tp_pos = 0;
        self.delay_idx = 0;
        self.env = 1.0;
    }

    /// Push one interleaved input frame (`frame.len() >= self.channels`) and
    /// write the delayed, limited output frame into `out` (`out.len() >= self.channels`).
    #[inline]
    pub fn push_frame(&mut self, frame: &[f32], out: &mut [f32]) {
        let ch = self.channels;
        // 1. Update per-channel 13-tap true-peak history with incoming frame.
        for c in 0..ch {
            let s = frame[c];
            self.tp_hist[c][self.tp_pos] = if s.is_finite() { s } else { 0.0 };
        }
        self.tp_pos = (self.tp_pos + 1) % TP_TAPS;

        // 2. Evaluate 4× BS.1770-4 true peak at `eval_idx` (`TP_HALF_TAPS` frames
        //    behind `delay_idx`, so 6 past + 6 future samples are resident).
        let center_hist = (self.tp_pos + TP_TAPS - 1 - TP_HALF_TAPS) % TP_TAPS;
        let mut tp_max = 0.0f64;
        for c in 0..ch {
            let hist = &self.tp_hist[c];
            let sample_abs = hist[center_hist].abs() as f64;
            if sample_abs > tp_max {
                tp_max = sample_abs;
            }
            // Gate: only run polyphase FIR when local sample energy can exceed
            // half the target ceiling (same band-limited invariant as loudness.rs).
            let next_hist = hist[(center_hist + 1) % TP_TAPS].abs() as f64;
            if sample_abs.max(next_hist) >= self.target_ceiling * 0.45 {
                let base = (self.tp_pos + TP_TAPS - TP_TAPS) % TP_TAPS; // oldest = self.tp_pos
                for phase in self.table.iter().skip(1) {
                    let mut acc = 0.0f64;
                    for (k, &w) in phase.iter().enumerate() {
                        acc += hist[(base + k) % TP_TAPS] as f64 * w;
                    }
                    let v = acc.abs();
                    if v > tp_max {
                        tp_max = v;
                    }
                }
            }
        }

        // 3. Channel-linked required gain for `eval_idx` and smooth lookahead ramp.
        if tp_max > self.target_ceiling && tp_max > 0.0 {
            let g_req = (self.target_ceiling / tp_max) as f32;
            let eval_idx = (self.delay_idx + self.lookahead - TP_HALF_TAPS) % self.lookahead;
            if g_req < self.gain_buf[eval_idx] {
                self.gain_buf[eval_idx] = g_req;
            }
            for k in 1..self.ramp_len {
                let idx = (eval_idx + self.lookahead - k) % self.lookahead;
                let t = k as f32 / self.ramp_len as f32;
                let g_k = g_req + (1.0 - g_req) * t;
                if g_k < self.gain_buf[idx] {
                    self.gain_buf[idx] = g_k;
                }
            }
        }

        // 4. Emit oldest frame from `delay_idx` with smooth release envelope.
        let g_target = self.gain_buf[self.delay_idx];
        self.gain_buf[self.delay_idx] = 1.0;
        let released = self.env + (1.0 - self.release_coeff) * (1.0 - self.env);
        self.env = if g_target < released { g_target } else { released };
        // Snap exact unity when no gain reduction is active so below-ceiling
        // signals remain bit-exact (`x * 1.0 == x`).
        if g_target >= 1.0 && (1.0 - self.env) < 1e-6 {
            self.env = 1.0;
        }

        let base = self.delay_idx * ch;
        let gain = self.env;
        for c in 0..ch {
            out[c] = self.delay_buf[base + c] * gain;
            let s = frame[c];
            self.delay_buf[base + c] = if s.is_finite() { s } else { 0.0 };
        }
        self.delay_idx = (self.delay_idx + 1) % self.lookahead;
    }

    /// Process an interleaved buffer in-place with zero-latency lookahead alignment
    /// (offline export path: feeds `lookahead` trailing zeros and writes aligned
    /// output back into `samples`).
    pub fn process_interleaved_offline(&mut self, samples: &mut [f32]) {
        let ch = self.channels;
        if ch == 0 || samples.len() < ch {
            return;
        }
        self.reset();
        let total_frames = samples.len() / ch;
        let mut tmp = [0.0f32; 16];
        let zero = [0.0f32; 16];
        debug_assert!(ch <= 16, "master limiter supports up to 16 channels");
        let use_heap = ch > 16;
        let mut heap_tmp = if use_heap { vec![0.0f32; ch] } else { Vec::new() };
        let heap_zero = if use_heap { vec![0.0f32; ch] } else { Vec::new() };

        let lat = self.lookahead;
        for f in 0..total_frames {
            let off = f * ch;
            let out_slice = if use_heap {
                &mut heap_tmp[..]
            } else {
                &mut tmp[..ch]
            };
            self.push_frame(&samples[off..off + ch], out_slice);
            if f >= lat {
                let dst = (f - lat) * ch;
                samples[dst..dst + ch].copy_from_slice(out_slice);
            }
        }
        for f in total_frames..total_frames + lat {
            let z_slice = if use_heap {
                &heap_zero[..]
            } else {
                &zero[..ch]
            };
            let out_slice = if use_heap {
                &mut heap_tmp[..]
            } else {
                &mut tmp[..ch]
            };
            self.push_frame(z_slice, out_slice);
            if f >= lat {
                let dst = (f - lat) * ch;
                samples[dst..dst + ch].copy_from_slice(out_slice);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::loudness::true_peak;

    const SR: u32 = 48_000;

    fn deinterleave(inter: &[f32], ch: usize) -> Vec<Vec<f32>> {
        let frames = inter.len() / ch;
        let mut out = vec![vec![0.0f32; frames]; ch];
        for (f, chunk) in inter.chunks_exact(ch).enumerate() {
            for c in 0..ch {
                out[c][f] = chunk[c];
            }
        }
        out
    }

    #[test]
    fn ceiling_compliance_on_plus_12_db_mix() {
        let frames = 4800;
        let mut inter = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f64 / SR as f64;
            let l = (4.0 * (2.0 * std::f64::consts::PI * 997.0 * t).sin()) as f32;
            let r = (3.5 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) as f32;
            inter.push(l);
            inter.push(r);
        }
        let mut limiter = MasterTruePeakLimiter::new(2, SR, MasterLimiterConfig::default());
        limiter.process_interleaved_offline(&mut inter);

        let tp = true_peak(&deinterleave(&inter, 2));
        assert!(
            tp.peak_dbtp <= -1.0 + 1e-3,
            "true peak {:.3} dBTP exceeded -1.0 dBTP ceiling",
            tp.peak_dbtp
        );
        assert!(
            tp.peak_dbtp > -1.5,
            "limiter over-attenuated signal to {:.3} dBTP",
            tp.peak_dbtp
        );
    }

    #[test]
    fn inter_sample_peak_overshoot_is_caught_and_limited() {
        // 12 kHz (fs/4) at 45° phase: sample peak is 0.707*A (-0.5 dBFS when A=1.35),
        // true peak is A (+2.6 dBTP). Sample peak alone is misleading; 4× BS.1770 catches it.
        let frames = 4800;
        let amp = 1.35;
        let mut ch0 = Vec::with_capacity(frames);
        for i in 0..frames {
            let phase = (i as f64) * std::f64::consts::FRAC_PI_2 + std::f64::consts::FRAC_PI_4;
            ch0.push((amp * phase.sin()) as f32);
        }
        let sample_peak_before = ch0.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(sample_peak_before < 1.0, "pre-limit sample peak is below 0 dBFS: {sample_peak_before}");

        let mut limiter = MasterTruePeakLimiter::new(1, SR, MasterLimiterConfig::default());
        limiter.process_interleaved_offline(&mut ch0);

        let tp = true_peak(&[ch0]);
        assert!(
            tp.peak_dbtp <= -1.0 + 1e-3,
            "inter-sample true peak {:.3} dBTP exceeded -1.0 dBTP",
            tp.peak_dbtp
        );
    }

    #[test]
    fn transient_handling_has_no_overshoot_or_discontinuity() {
        let frames = 4800;
        let mut inter = vec![0.0f32; frames * 2];
        // Sudden 0 -> +6 dB transient impulse/burst at frame 1000.
        for i in 1000..1100 {
            let t = (i - 1000) as f64 / SR as f64;
            let s = (2.5 * (2.0 * std::f64::consts::PI * 3000.0 * t).sin()) as f32;
            inter[i * 2] = s;
            inter[i * 2 + 1] = s * 0.5;
        }
        let mut limiter = MasterTruePeakLimiter::new(2, SR, MasterLimiterConfig::default());
        limiter.process_interleaved_offline(&mut inter);

        let tp = true_peak(&deinterleave(&inter, 2));
        assert!(
            tp.peak_dbtp <= -1.0 + 1e-3,
            "transient true peak {:.3} dBTP exceeded -1.0 dBTP",
            tp.peak_dbtp
        );
        assert!(inter.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn stereo_and_multichannel_channel_link_preserves_ratio() {
        // Channel 0 hits +6 dBFS while channel 2 stays at 0.25. All channels
        // must receive the exact same linked gain so balance/imaging is preserved.
        let frames = 2400;
        let ch = 6;
        let mut inter = vec![0.0f32; frames * ch];
        for i in 0..frames {
            let t = i as f64 / SR as f64;
            let s = (2.0 * std::f64::consts::PI * 500.0 * t).sin() as f32;
            inter[i * ch] = s * 2.0;
            inter[i * ch + 1] = s * 1.0;
            inter[i * ch + 2] = s * 0.25;
            inter[i * ch + 3] = s * 0.125;
        }
        let mut limiter = MasterTruePeakLimiter::new(ch, SR, MasterLimiterConfig::default());
        limiter.process_interleaved_offline(&mut inter);

        let channels = deinterleave(&inter, ch);
        let tp = true_peak(&channels);
        assert!(tp.peak_dbtp <= -1.0 + 1e-3);

        // Ratio ch0 / ch2 must stay 8.0 everywhere non-negligible.
        for i in 200..frames - 200 {
            if channels[2][i].abs() > 0.02 {
                let ratio = channels[0][i] / channels[2][i];
                assert!(
                    (ratio - 8.0).abs() < 1e-4,
                    "channel-link ratio drifted at frame {i}: {ratio}"
                );
            }
        }
    }

    #[test]
    fn silence_and_low_level_signals_are_bit_exact() {
        let mut silence = vec![0.0f32; 1024 * 2];
        let mut limiter = MasterTruePeakLimiter::new(2, SR, MasterLimiterConfig::default());
        limiter.process_interleaved_offline(&mut silence);
        assert!(silence.iter().all(|&s| s == 0.0));

        // -6 dBFS sine (0.5 amp, well below -1.0 dBTP): must pass bit-exact.
        let orig: Vec<f32> = (0..2400 * 2)
            .map(|i| 0.5 * ((i / 2) as f32 * 0.05).sin())
            .collect();
        let mut low = orig.clone();
        limiter.process_interleaved_offline(&mut low);
        assert_eq!(low, orig, "below-ceiling signal must pass through bit-exact");
    }

    #[test]
    fn seek_reset_and_determinism() {
        let mut a: Vec<f32> = (0..4800 * 2)
            .map(|i| 2.0 * ((i / 2) as f32 * 0.08).sin())
            .collect();
        let mut b = a.clone();

        let mut lim = MasterTruePeakLimiter::new(2, SR, MasterLimiterConfig::default());
        lim.process_interleaved_offline(&mut a);

        // Dirty internal state, then reset and process identical input.
        lim.reset();
        lim.process_interleaved_offline(&mut b);
        assert_eq!(a, b, "reset + identical input must be deterministic");
    }
}
