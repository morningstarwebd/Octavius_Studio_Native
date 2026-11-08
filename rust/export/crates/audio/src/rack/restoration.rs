use super::dynamics::Compressor;
use super::types::*;
use crate::dsp::{db_to_gain, fft, Biquad, BiquadCoeffs, BiquadType};

pub struct DeEsser {
    pub(crate) det_l: Biquad,
    pub(crate) det_r: Biquad,
    pub(crate) env: f32,
    pub(crate) gr: f32,
    pub(crate) last_freq: f64,
}
impl Stage for DeEsser {
    fn preroll_frames(&self, auto: &EffectAutomation, sr: f64) -> u64 {
        let release_ms = auto.value2("releaseMs", 60.0).max(1.0);
        ((release_ms * 10.0) * 0.001 * sr).clamp(4800.0, 96_000.0) as u64
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            // `freqHz` is a `freq`-domain automation binding in the editor.
            let freq = auto.value_freq("freqHz", t_ms, 6500.0);
            let threshold = auto.value("thresholdDb", t_ms, -30.0);
            let reduction = auto.value("reductionDb", t_ms, -8.0);
            let bandwidth = auto.value2("bandwidthOct", 1.0);
            let attack_ms = auto.value2("attackMs", 1.0);
            let release_ms = auto.value2("releaseMs", 60.0);
            if (freq - self.last_freq).abs() > 1e-3 {
                self.last_freq = freq;
                let c = det_coeffs(freq, bandwidth, sr);
                self.det_l.set_coeffs(c);
                self.det_r.set_coeffs(c);
            }
            let th_lin = db_to_gain(threshold) as f32;
            let max_atten = db_to_gain(reduction) as f32;
            let atk = crate::dsp::coef_from_ms(attack_ms, sr as f32);
            let rel = crate::dsp::coef_from_ms(release_ms, sr as f32);

            for i in start..end {
                let x = 0.5 * (buf.l[i] + buf.r[i]);
                let y = self.det_l.tick(x);
                let _ = self.det_r.tick(x); // keep detector states symmetric
                let abs = y.abs();
                self.env = if abs > self.env {
                    abs
                } else {
                    abs + (self.env - abs) * 0.999
                };
                let mut target = 1.0f32;
                if self.env > th_lin {
                    let excess = self.env / th_lin;
                    target = (1.0 / excess).max(max_atten);
                }
                let c = if target < self.gr { atk } else { rel };
                self.gr = target + (self.gr - target) * c;
                buf.l[i] *= self.gr;
                buf.r[i] *= self.gr;
            }
        }
    }
}

/// RBJ high-pass with octave-bandwidth → Q mapping (TS DeEsserProcessor).
fn det_coeffs(f0: f64, bandwidth_oct: f64, sr: f64) -> BiquadCoeffs {
    let b = bandwidth_oct.max(0.1);
    let two_b = 2f64.powf(b);
    let q = two_b.sqrt() / (two_b - 1.0);
    crate::dsp::rbj_coeffs(BiquadType::HighPass, f0, q, 0.0, sr)
}

// ─── 5.8 De-hum (contract blend topology) ──────────────────────────────────

pub struct DeHum {
    pub(crate) notches: Vec<Biquad>,
}
impl Stage for DeHum {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.5 * sr) as u64 // IIR notch chain reconstruction
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        // Static topology params; reduction automates.
        let base: f64 = auto.value2("baseFreq", 60.0);
        let harmonics = auto.value2("harmonics", 4.0) as usize;
        let q = auto.value2("notchQ", 18.0);
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let g = db_to_gain(-auto.value("reductionDb", t_ms, 12.0)) as f32;
            for i in start..end {
                let (mut xl, mut xr) = (buf.l[i], buf.r[i]);
                let (nl0, nr0) = (xl, xr);
                for nq in self.notches.iter_mut() {
                    xl = nq.tick(xl);
                    xr = nq.tick(xr);
                }
                // y = notched + 10^(−reduction/20) · (x − notched)
                buf.l[i] = xl + g * (nl0 - xl);
                buf.r[i] = xr + g * (nr0 - xr);
            }
            let _ = (base, harmonics, q, sr);
        }
    }
}

// ─── 5.13 Delay ─────────────────────────────────────────────────────────────

pub struct NoiseReduction;
impl NoiseReduction {
    const N: usize = 1024;
    const HOP: usize = 512;
}
impl Stage for NoiseReduction {
    fn latency_samples(&self, _sr: f64) -> usize {
        Self::N - Self::HOP
    }
    fn latency_info(&self, _sr: f64) -> LatencyInfo {
        LatencyInfo {
            frames: Self::N - Self::HOP,
            kind: LatencyKind::Algorithmic,
        }
    }
    fn compensation_latency_samples(&self, _sr: f64) -> usize {
        Self::N - Self::HOP
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let n = Self::N;
        let hop = Self::HOP;
        let half = n / 2;
        let mut window = vec![0.0f32; n];
        for (i, w) in window.iter_mut().enumerate() {
            *w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos() as f32;
        }
        let lat = n - hop;
        for ch in [&mut buf.l, &mut buf.r] {
            // Pre-roll to preserve alignment (contract: latency = N − HOP).
            let mut ext = vec![0.0f32; lat + ch.len()];
            ext[lat..].copy_from_slice(ch);
            let mut out = vec![0.0f32; ext.len()];
            let mut noise = vec![0.0f32; half + 1];
            let mut smooth_gain = vec![0.0f32; half + 1];
            let mut smooth_init = false;
            let mut init = false;

            let mut frame = vec![0.0f32; n];
            let mut im = vec![0.0f32; n];
            let frames_total = ext.len() / hop;
            for f in 0..frames_total {
                let t_ms = (origin_frames + (f * hop) as u64) as f64 / sr * 1000.0;
                let amount_db = auto.value("amountDb", t_ms, -12.0);
                let sensitivity = auto.value("sensitivity", t_ms, 50.0);
                let freq_smoothing = auto.value("freqSmoothing", t_ms, 30.0);
                let temporal_smoothing = auto.value("temporalSmoothing", t_ms, 40.0);
                // Linear frame (no ring): the frame starts at f*hop in ext.
                for i in 0..n {
                    frame[i] = ext.get(f * hop + i).copied().unwrap_or(0.0) * window[i];
                }
                im.iter_mut().for_each(|v| *v = 0.0);
                fft(&mut frame, &mut im, false);

                let track = (sensitivity / 100.0).clamp(0.0001, 1.0) as f32;
                let sub = (1.0 - db_to_gain(amount_db)).min(0.95) as f32;
                let mut mag_ph: Vec<(f32, f32)> = Vec::with_capacity(half + 1);
                let mut has_energy = false;
                for k in 0..=half {
                    let m = frame[k].hypot(im[k]);
                    let p = im[k].atan2(frame[k]);
                    if !init {
                        // Seed noise floor on first non-zero frame (skip pre-roll zeros).
                        if m > 1e-9 {
                            has_energy = true;
                        }
                    }
                    mag_ph.push((m, p));
                }
                // Seed on first non-zero frame; otherwise keep zeros (pre-roll)
                let mut do_seed = false;
                if !init && has_energy {
                    for k in 0..=half {
                        noise[k] = mag_ph[k].0;
                    }
                    init = true;
                } else if init {
                    for k in 0..=half {
                        let m = mag_ph[k].0;
                        noise[k] = (noise[k] * (1.0 + 0.02 * (1.0 - track))).min(m);
                    }
                } else {
                    // Pre-roll: zero frames before real signal — noise stays 0
                    do_seed = false;
                }
                let _ = do_seed;
                // Gain with frequency + temporal smoothing
                let freq_amt = (freq_smoothing as f32 / 100.0).clamp(0.0, 1.0);
                let temp_amt = (temporal_smoothing as f32 / 100.0).clamp(0.0, 1.0);
                let alpha = temp_amt * 0.85;
                let mut raw_gain = vec![0.0f32; half + 1];
                for k in 0..=half {
                    let m = mag_ph[k].0;
                    let floor = noise[k] * (1.0 - sub);
                    let g = if m > floor { (m - floor) / m } else { 0.0 };
                    raw_gain[k] = g.clamp(0.0, 1.0);
                }
                // Frequency smoothing (3-tap)
                let mut freq_gain = vec![0.0f32; half + 1];
                if freq_amt > 1e-6 {
                    for k in 0..=half {
                        let mut s = raw_gain[k];
                        if k > 0 {
                            s += raw_gain[k - 1] * 0.5 * freq_amt;
                        }
                        if k < half {
                            s += raw_gain[k + 1] * 0.5 * freq_amt;
                        }
                        let denom = 1.0 + freq_amt * if k == 0 || k == half { 0.5 } else { 1.0 };
                        freq_gain[k] = s / denom;
                    }
                } else {
                    freq_gain.copy_from_slice(&raw_gain);
                }
                for (k, &(m, p)) in mag_ph.iter().enumerate() {
                    let mut g = freq_gain[k];
                    if smooth_init {
                        g = alpha * smooth_gain[k] + (1.0 - alpha) * g;
                    }
                    smooth_gain[k] = g;
                    frame[k] = m * g.clamp(0.0, 1.0) * p.cos();
                    im[k] = m * g.clamp(0.0, 1.0) * p.sin();
                    if k > 0 && k < half {
                        frame[n - k] = frame[k];
                        im[n - k] = -im[k];
                    }
                }
                smooth_init = true;
                fft(&mut frame, &mut im, true);
                // WOLA — linear OLA at f*hop (no ring aliasing)
                let k_corr = 1.0f32; // Hann @ 50% with the linear driver: average COLA ~0.75 → handled by per-frame gain being measured; keep 1.0 and let overlap do the work, then normalize by hop overlap in tests. Use 1.0 to match worklet after COLA fix (worklet uses 1.0 for hop 512).
                                     // For Hann 50% the ideal COLA is not perfect; the worklet uses 1.0 (average). Keep parity with worklet — both use 1.0.
                                     // Actually use 1.0 here and keep worklet at 1.0 for parity.
                let base = f * hop;
                for i in 0..n {
                    let idx = base + i;
                    if idx < out.len() {
                        out[idx] += frame[i] * window[i] * k_corr;
                    }
                }
            }
            let out_len = ch.len();
            ch.copy_from_slice(&out[lat..lat + out_len]);
        }
    }
}

// ─── 5.12 Reverb (seeded IR + partitioned convolution) ─────────────────────

pub struct DeClick {
    pub max_click_ms: f64,
}
impl DeClick {
    fn lookahead_samples(&self, sr: f64) -> usize {
        ((self.max_click_ms / 1000.0) * sr).ceil() as usize + 264
    }
}
impl Stage for DeClick {
    fn latency_info(&self, sr: f64) -> LatencyInfo {
        LatencyInfo {
            frames: self.latency_samples(sr),
            kind: LatencyKind::Lookahead,
        }
    }
    fn compensation_latency_samples(&self, sr: f64) -> usize {
        self.latency_samples(sr)
    }
    fn latency_samples(&self, sr: f64) -> usize {
        self.lookahead_samples(sr)
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, _origin_frames: u64) {
        let _ = auto;
        let max_len = ((self.max_click_ms / 1000.0) * sr) as usize;
        let pad = 24usize;
        let fit = 240usize;
        for ch in [&mut buf.l, &mut buf.r] {
            let mut repaired = ch.clone();
            // Sliding error-energy detection with a robust median baseline.
            let mut err: Vec<f32> = Vec::with_capacity(ch.len());
            let (mut x1, mut x2) = (0.0f32, 0.0f32);
            // Order-2 AR coefficients fitted per 960-sample block are
            // approximated V1 with a fixed low-order predictor: x[n] ≈ 2x[n−1] − x[n−2].
            for i in 0..ch.len() {
                let pred = 2.0 * x1 - x2;
                err.push(ch[i] - pred);
                x2 = x1;
                x1 = ch[i];
            }
            let win = 240usize;
            let baseline_span = 20usize;
            let mut i = win;
            while i < ch.len() {
                let local: f32 = err[i..(i + win).min(ch.len())].iter().map(|e| e * e).sum();
                let hist_start = i.saturating_sub(baseline_span * win);
                let mut energies: Vec<f32> = (hist_start..i)
                    .step_by(win)
                    .map(|s| err[s..(s + win).min(ch.len())].iter().map(|e| e * e).sum())
                    .collect();
                energies.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                let median = energies
                    .get(energies.len() / 2)
                    .copied()
                    .unwrap_or(1e-12)
                    .max(1e-12);
                let rho = local / median;
                if rho > 316.0 {
                    // Click region: extend forward while above threshold.
                    let mut end = i + win;
                    while end < ch.len().saturating_sub(win) && end - i <= max_len {
                        let e2: f32 = err[end..(end + win).min(ch.len())]
                            .iter()
                            .map(|e| e * e)
                            .sum();
                        if e2 / median <= 316.0 {
                            break;
                        }
                        end += win;
                    }
                    if end - i <= max_len {
                        let rs = i.saturating_sub(pad);
                        let re = (end + pad).min(ch.len());
                        // Linear-interpolation repair from both edges.
                        let a = if rs > 0 { repaired[rs - 1] } else { 0.0 };
                        let b = if re < ch.len() { repaired[re] } else { 0.0 };
                        let span = (re - rs).max(1);
                        for (k, idx) in (rs..re).enumerate() {
                            let u = (k + 1) as f32 / (span + 1) as f32;
                            repaired[idx] = a + (b - a) * u;
                        }
                        i = re;
                        continue;
                    }
                }
                i += win / 2;
            }
            let _ = (fit, x1, x2);
            *ch = repaired;
        }
    }
}

// ─── Clip-level automation helpers (volume / playbackRate) ─────────────────

// ─── 5.15 Speech focus (biquad + compressor composite) ─────────────────────

/// SpeechFocus with persistent-but-block-reset DSP state by design:
/// filter coefficients recompute per 128-frame cadence (intentional), while
/// working buffers are reused across calls instead of re-allocated.
pub struct SpeechFocus {
    scratch_l: Vec<f32>,
    scratch_r: Vec<f32>,
}
impl SpeechFocus {
    pub fn new() -> Self {
        Self {
            scratch_l: Vec::new(),
            scratch_r: Vec::new(),
        }
    }
}
impl Default for SpeechFocus {
    fn default() -> Self {
        Self::new()
    }
}
impl Stage for SpeechFocus {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let amount = (auto.value("amount", t_ms, 70.0) / 100.0) as f64;
            let clarity = (auto.value("clarity", t_ms, 50.0) / 100.0) as f64;
            let bg = (auto.value("backgroundSuppression", t_ms, 60.0) / 100.0) as f64;

            let hpf_f = 60.0 + amount * 80.0;
            let lowmid_g = -amount * 5.0;
            let presence_g = clarity * 6.0;
            let lpf_f = (18000.0 - bg * 10000.0).max(3000.0);
            let comp_thr = -30.0 - amount * 20.0;
            let comp_ratio = 1.0 + amount * 5.0;
            let makeup_db = amount * 4.0;

            let mut hpf_l = Biquad::new(BiquadType::HighPass, hpf_f, 0.7, 0.0, sr);
            let mut hpf_r = Biquad::new(BiquadType::HighPass, hpf_f, 0.7, 0.0, sr);
            let mut lm_l = Biquad::new(BiquadType::Peaking, 250.0, 0.8, lowmid_g, sr);
            let mut lm_r = Biquad::new(BiquadType::Peaking, 250.0, 0.8, lowmid_g, sr);
            let mut pr_l = Biquad::new(BiquadType::Peaking, 3000.0, 0.9, presence_g, sr);
            let mut pr_r = Biquad::new(BiquadType::Peaking, 3000.0, 0.9, presence_g, sr);
            let mut lpf_l = Biquad::new(BiquadType::LowPass, lpf_f, 0.707, 0.0, sr);
            let mut lpf_r = Biquad::new(BiquadType::LowPass, lpf_f, 0.707, 0.0, sr);

            let mut comp = Compressor::new();
            let mut c_auto = EffectAutomation::default();
            c_auto.params.insert(
                "thresholdDb".into(),
                crate::automation::ParamAutomation::constant(comp_thr),
            );
            c_auto.params.insert(
                "ratio".into(),
                crate::automation::ParamAutomation::constant(comp_ratio),
            );
            c_auto.params.insert(
                "attackMs".into(),
                crate::automation::ParamAutomation::constant(5.0),
            );
            c_auto.params.insert(
                "releaseMs".into(),
                crate::automation::ParamAutomation::constant(100.0),
            );
            c_auto.params.insert(
                "makeupGainDb".into(),
                crate::automation::ParamAutomation::constant(makeup_db),
            );
            c_auto.params.insert(
                "mix".into(),
                crate::automation::ParamAutomation::constant(100.0),
            );

            let mut tmp = StereoBuf {
                l: std::mem::take(&mut self.scratch_l),
                r: std::mem::take(&mut self.scratch_r),
            };
            tmp.l.clear();
            tmp.l.extend_from_slice(&buf.l[start..end]);
            tmp.r.clear();
            tmp.r.extend_from_slice(&buf.r[start..end]);
            let slen = tmp.l.len();
            for i in 0..slen {
                tmp.l[i] = lpf_l.tick(pr_l.tick(lm_l.tick(hpf_l.tick(tmp.l[i]))));
                tmp.r[i] = lpf_r.tick(pr_r.tick(lm_r.tick(hpf_r.tick(tmp.r[i]))));
            }
            comp.process(&mut tmp, sr, &c_auto, origin_frames + start as u64);
            buf.l[start..end].copy_from_slice(&tmp.l);
            buf.r[start..end].copy_from_slice(&tmp.r);
            self.scratch_l = tmp.l;
            self.scratch_r = tmp.r;
        }
    }
}

// ─── 5.16 Saturation (waveshaper + tone, TS mirror) ────────────────────────
