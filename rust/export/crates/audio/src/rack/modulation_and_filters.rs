use super::dynamics::Limiter;
use super::time_effects::{delay_read_linear, lfo_wave};
use super::types::*;
use crate::dsp::{db_to_gain, fft, Biquad, BiquadCoeffs, BiquadType};

pub struct Chorus {
    pub triangle: bool,
    pub depth_ms: f64,
    pub spread_ms: f64,
    dl_l: Vec<f32>,
    dl_r: Vec<f32>,
    phase_l: f64,
    phase_r: f64,
}
impl Chorus {
    pub fn new(triangle: bool, depth_ms: f64, spread_ms: f64) -> Self {
        Self {
            triangle,
            depth_ms,
            spread_ms,
            dl_l: Vec::new(),
            dl_r: Vec::new(),
            phase_l: 0.0,
            phase_r: 0.25,
        }
    }
}
impl Default for Chorus {
    fn default() -> Self {
        Self::new(false, 1.5, 8.0)
    }
}
impl Stage for Chorus {
    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        0.1
    }
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.1 * sr) as u64 // delay lines (~35 ms) + margin
    }
    fn rebuild_from_zero_on_seek(&self, auto: &EffectAutomation) -> bool {
        auto.is_animated("rateHz") // incremental phase accumulator
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let n = buf.len();
        let triangle = self.triangle;
        let depth_ms = self.depth_ms;
        let spread_ms = self.spread_ms;
        let mut out_l = vec![0.0f32; n];
        let mut out_r = vec![0.0f32; n];
        for i in 0..n {
            let t_ms = (origin_frames + i as u64) as f64 / sr * 1000.0;
            // `rateHz` is a `freq`-domain binding in the editor.
            let rate = auto.value_freq("rateHz", t_ms, 1.5).max(0.0);
            let mix = (auto.value("mixPct", t_ms, 40.0) / 100.0).clamp(0.0, 1.0) as f32;
            let step = rate / sr.max(1.0);
            // Host graph: base 25 ms L, 25 ms + spread R; ±depthMs swing.
            // Phase is a closed-form function of absolute clip-local frame
            // for static `rateHz` (bit-exact across whole-buffer/block
            // renders and after seeks/structural swaps). Only an animated
            // rate lane needs incremental integration — and that forces a
            // full rebuild-from-zero on seek (worker handles it).
            let t_frames = (origin_frames + i as u64) as f64;
            let (phase_l, phase_r) = if auto.is_animated("rateHz") {
                let pl = self.phase_l;
                let pr = self.phase_r;
                self.phase_l = (self.phase_l + step).rem_euclid(1.0);
                self.phase_r = (self.phase_r + step).rem_euclid(1.0);
                (pl, pr)
            } else {
                (
                    (rate * t_frames / sr).rem_euclid(1.0),
                    (rate * t_frames / sr + 0.25).rem_euclid(1.0),
                )
            };
            let dl = (25.0 + lfo_wave(triangle, phase_l) as f64 * depth_ms) / 1000.0 * sr;
            let dr =
                (25.0 + spread_ms + lfo_wave(triangle, phase_r) as f64 * depth_ms) / 1000.0 * sr;
            let xl = buf.l[i];
            let xr = buf.r[i];
            self.dl_l.push(xl);
            self.dl_r.push(xr);
            let wl = delay_read_linear(&self.dl_l, dl.max(0.0));
            let wr = delay_read_linear(&self.dl_r, dr.max(0.0));
            out_l[i] = xl + mix * (wl - xl);
            out_r[i] = xr + mix * (wr - xr);
            let max_len = (0.5 * sr) as usize + 8;
            if self.dl_l.len() > max_len {
                self.dl_l.drain(0..4);
                self.dl_r.drain(0..4);
            }
        }
        buf.l = out_l;
        buf.r = out_r;
    }
}

pub struct Flanger {
    pub triangle: bool,
    pub phase_off: f64,
    dl_l: Vec<f32>,
    dl_r: Vec<f32>,
    phase_l: f64,
    phase_r: f64,
}
impl Flanger {
    pub fn new(triangle: bool, phase_off: f64) -> Self {
        Self {
            triangle,
            phase_off,
            dl_l: Vec::new(),
            dl_r: Vec::new(),
            phase_l: 0.0,
            phase_r: phase_off.rem_euclid(1.0),
        }
    }
}
impl Stage for Flanger {
    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        0.1
    }
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.1 * sr) as u64 // delay lines (~7 ms) + feedback margin
    }
    fn rebuild_from_zero_on_seek(&self, auto: &EffectAutomation) -> bool {
        auto.is_animated("rateHz")
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let n = buf.len();
        let triangle = self.triangle;
        let mut out_l = vec![0.0f32; n];
        let mut out_r = vec![0.0f32; n];
        for i in 0..n {
            let t_ms = (origin_frames + i as u64) as f64 / sr * 1000.0;
            // `rateHz` is a `freq`-domain binding in the editor.
            let rate = auto.value_freq("rateHz", t_ms, 0.5).max(0.0);
            let fb = (auto.value("feedbackPct", t_ms, 45.0) / 100.0).clamp(0.0, 0.9) as f32;
            let mix = (auto.value("mixPct", t_ms, 50.0) / 100.0).clamp(0.0, 1.0) as f32;
            let depth_ms = auto.value("depthPct", t_ms, 50.0) / 100.0 * 2.0;
            let step = rate / sr.max(1.0);
            // Host graph: 5 ms base with ±depthMs swing, feedback loop.
            let t_frames = (origin_frames + i as u64) as f64;
            let (phase_l, phase_r) = if auto.is_animated("rateHz") {
                let pl = self.phase_l;
                let pr = self.phase_r;
                self.phase_l = (self.phase_l + step).rem_euclid(1.0);
                self.phase_r = (self.phase_r + step).rem_euclid(1.0);
                (pl, pr)
            } else {
                (
                    (rate * t_frames / sr).rem_euclid(1.0),
                    (rate * t_frames / sr + self.phase_off).rem_euclid(1.0),
                )
            };
            let dl = (5.0 + lfo_wave(triangle, phase_l) as f64 * depth_ms) / 1000.0 * sr;
            let dr = (5.0 + lfo_wave(triangle, phase_r) as f64 * depth_ms) / 1000.0 * sr;
            let xl = buf.l[i];
            let xr = buf.r[i];
            let yl = delay_read_linear(&self.dl_l, dl.max(0.0));
            let yr = delay_read_linear(&self.dl_r, dr.max(0.0));
            self.dl_l.push(xl + fb * yl);
            self.dl_r.push(xr + fb * yr);
            out_l[i] = xl + mix * (yl - xl);
            out_r[i] = xr + mix * (yr - xr);
            let max_len = (0.5 * sr) as usize + 8;
            if self.dl_l.len() > max_len {
                self.dl_l.drain(0..4);
                self.dl_r.drain(0..4);
            }
        }
        buf.l = out_l;
        buf.r = out_r;
    }
}

pub struct Phaser {
    pub stages: usize,
    pub center: f64,
    pub spread_oct: f64,
    ap_l: Vec<Biquad>,
    ap_r: Vec<Biquad>,
    loop_l: Vec<f32>,
    loop_r: Vec<f32>,
    loop_pos: u64,
    phase: f64,
}
impl Phaser {
    pub fn new(stages: usize, center: f64, spread_oct: f64) -> Self {
        let stages = stages.clamp(2, 8);
        let center = center.clamp(40.0, 20000.0);
        let ap_l: Vec<Biquad> = (0..stages)
            .map(|_| Biquad::new(BiquadType::AllPass, center, 1.0, 0.0, 48000.0))
            .collect();
        let loop_d = ((0.001 * 48000.0) as usize).max(1);
        Self {
            stages,
            center,
            spread_oct,
            ap_l: ap_l.clone(),
            ap_r: ap_l,
            loop_l: vec![0.0; loop_d],
            loop_r: vec![0.0; loop_d],
            loop_pos: 0,
            phase: 0.0,
        }
    }
}
impl Stage for Phaser {
    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        0.05
    }
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.1 * sr) as u64 // feedback loop + allpass memory margin
    }
    fn rebuild_from_zero_on_seek(&self, auto: &EffectAutomation) -> bool {
        auto.is_animated("rateHz")
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let n = buf.len();
        let stages = self.stages.clamp(2, 8);
        let center = self.center.clamp(40.0, 20000.0);
        let spread_oct = self.spread_oct;
        let mut out_l = vec![0.0f32; n];
        let mut out_r = vec![0.0f32; n];
        let loop_d = self.loop_l.len().max(1);
        for i in 0..n {
            let t_ms = (origin_frames + i as u64) as f64 / sr * 1000.0;
            // `rateHz` is a `freq`-domain binding in the editor.
            let rate = auto.value_freq("rateHz", t_ms, 0.8).max(0.0);
            let depth = (auto.value("depthPct", t_ms, 60.0) / 100.0).clamp(0.0, 1.0);
            let fb = (auto.value("feedbackPct", t_ms, 30.0) / 100.0).clamp(0.0, 0.9) as f32;
            let mix = (auto.value("mixPct", t_ms, 50.0) / 100.0).clamp(0.0, 1.0) as f32;
            let t_frames = (origin_frames + i as u64) as f64;
            let phase = if auto.is_animated("rateHz") {
                let p = self.phase;
                self.phase = (self.phase + rate / sr.max(1.0)).rem_euclid(1.0);
                p
            } else {
                (rate * t_frames / sr).rem_euclid(1.0)
            };
            let sweep = (std::f64::consts::TAU * phase).sin() * depth;
            // Re-coeff every stage around its own center (host modulation
            // edges; swing capped so stages stay >= 20 Hz).
            for (s, ap) in self.ap_l.iter_mut().enumerate() {
                let pos = if stages > 1 {
                    s as f64 / (stages - 1) as f64 - 0.5
                } else {
                    0.0
                };
                let f = (center * 2f64.powf(pos * spread_oct)).max(40.0);
                let mod_gain = (f * 0.9).min((f - 20.0).max(0.0));
                let fs = (f + sweep * mod_gain).max(20.0);
                ap.set_coeffs(crate::dsp::rbj_coeffs(
                    BiquadType::AllPass,
                    fs,
                    1.0,
                    0.0,
                    sr,
                ));
            }
            for (s, ap) in self.ap_r.iter_mut().enumerate() {
                let pos = if stages > 1 {
                    s as f64 / (stages - 1) as f64 - 0.5
                } else {
                    0.0
                };
                let f = (center * 2f64.powf(pos * spread_oct)).max(40.0);
                let mod_gain = (f * 0.9).min((f - 20.0).max(0.0));
                let fs = (f + sweep * mod_gain).max(20.0);
                ap.set_coeffs(crate::dsp::rbj_coeffs(
                    BiquadType::AllPass,
                    fs,
                    1.0,
                    0.0,
                    sr,
                ));
            }
            let li = (self.loop_pos as usize) % loop_d;
            self.loop_pos = self.loop_pos.wrapping_add(1);
            let xl = buf.l[i] + fb * self.loop_l[li];
            let xr = buf.r[i] + fb * self.loop_r[li];
            let mut yl = xl;
            let mut yr = xr;
            for ap in self.ap_l.iter_mut() {
                yl = ap.tick(yl);
            }
            for ap in self.ap_r.iter_mut() {
                yr = ap.tick(yr);
            }
            self.loop_l[li] = yl;
            self.loop_r[li] = yr;
            out_l[i] = buf.l[i] + mix * (yl - buf.l[i]);
            out_r[i] = buf.r[i] + mix * (yr - buf.r[i]);
        }
        buf.l = out_l;
        buf.r = out_r;
    }
}

// ─── Modulation batch B: graphic EQ, multitap/analog delay, tube ───────────
// Native offline ports of the donor DSP in
// filmcraft-main/crates/audio-dsp/src/effects (filters.rs GraphicEq with
// GEQ10/20/30 tables, modulation.rs MultitapDelay/AnalogDelay, multiband.rs
// TubeCompressor) plus the donor ChannelMixer (special.rs). Band/mode
// selects resolve at build time; gains and times read automation per block.

/// Q of a peaking band `octaves` wide (donor `q_for_octaves`,
/// `filters.rs:15-18`).
fn graphic_q(octaves: f64) -> f64 {
    let p = 2f64.powf(octaves);
    p.sqrt() / (p - 1.0)
}

/// Constant-Q graphic EQ: 10/20/30/31 peaking bands + master gain (donor
/// `GraphicEq`, `filters.rs:133-199`).
pub struct GraphicEq {
    pub band_count: usize,
}
impl GraphicEq {
    pub fn freqs(band_count: usize) -> &'static [f32] {
        match band_count {
            10 => &[
                31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
            ],
            20 => &[
                31.5, 44.0, 63.0, 88.0, 125.0, 177.0, 250.0, 355.0, 500.0, 710.0, 1000.0, 1400.0,
                2000.0, 2800.0, 4000.0, 5600.0, 8000.0, 11200.0, 16000.0, 22400.0,
            ],
            30 => &[
                25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0,
                400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0,
                5000.0, 6300.0, 8000.0, 10000.0, 12500.0, 16000.0, 20000.0,
            ],
            _ => &[
                20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0,
                400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0,
                5000.0, 6300.0, 8000.0, 10000.0, 12500.0, 16000.0, 20000.0,
            ],
        }
    }
    pub fn q(band_count: usize) -> f64 {
        graphic_q(match band_count {
            10 => 1.0,
            20 => 0.5,
            _ => 1.0 / 3.0,
        })
    }
}
impl Stage for GraphicEq {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.5 * sr) as u64 // IIR bank reconstruction (see EqCascade)
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let n = self.band_count.clamp(10, 31);
        let freqs = Self::freqs(if n <= 10 {
            10
        } else if n <= 20 {
            20
        } else if n == 30 {
            30
        } else {
            31
        });
        let q = Self::q(if n <= 10 {
            10
        } else if n <= 20 {
            20
        } else {
            31
        });
        let nb = freqs.len();
        let is_31 = freqs.len() == 31;
        let mut bands_l: Vec<Biquad> = Vec::with_capacity(nb);
        let mut bands_r: Vec<Biquad> = Vec::with_capacity(nb);
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            // Per-block coefficients (donor smooths per-sample; block-rate
            // is the host automation contract §2).
            bands_l.clear();
            bands_r.clear();
            for (i, &f) in freqs.iter().enumerate() {
                // In 31-band mode: i=0 is 20 Hz ("b0"), i=1..30 is 25 Hz..20 kHz ("b1".."b30").
                // In 30-band or legacy mode: i=0 is 25 Hz ("b1").
                let key = if is_31 {
                    format!("b{}", i)
                } else {
                    format!("b{}", i + 1)
                };
                let g = auto.value(&key, t_ms, 0.0);
                let c = crate::dsp::rbj_coeffs(BiquadType::Peaking, f as f64, q, g, sr);
                bands_l.push(Biquad::from_coeffs(c));
                bands_r.push(Biquad::from_coeffs(c));
            }
            let master = db_to_gain(auto.value("masterGainDb", t_ms, 0.0));
            for i in start..end {
                let mut yl = buf.l[i];
                let mut yr = buf.r[i];
                for ap in bands_l.iter_mut() {
                    yl = ap.tick(yl);
                }
                for ap in bands_r.iter_mut() {
                    yr = ap.tick(yr);
                }
                buf.l[i] = yl * master;
                buf.r[i] = yr * master;
            }
        }
    }
}

/// Four independent feedback delay taps (donor `MultitapDelay`,
/// `modulation.rs:452-554`): per-tap time/feedback/level + mix.

pub struct ChannelMixer;
impl Stage for ChannelMixer {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let n = buf.len();
        for start in (0..n).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(n);
            let lfl = auto.value("leftFromLeftPct", t_ms, 100.0) / 100.0;
            let lfr = auto.value("leftFromRightPct", t_ms, 0.0) / 100.0;
            let rfl = auto.value("rightFromLeftPct", t_ms, 0.0) / 100.0;
            let rfr = auto.value("rightFromRightPct", t_ms, 100.0) / 100.0;
            let il = if auto.bool("invertLeft", false) {
                -1.0
            } else {
                1.0
            };
            let ir = if auto.bool("invertRight", false) {
                -1.0
            } else {
                1.0
            };
            for i in start..end {
                let (l, r) = (buf.l[i] as f64, buf.r[i] as f64);
                buf.l[i] = (il * (l * lfl + r * lfr)) as f32;
                buf.r[i] = (ir * (l * rfl + r * rfr)) as f32;
            }
        }
    }
}

// ─── 5.11 Stereo tools ───────────────────────────────────────────────────────

pub struct StereoTools;
impl Stage for StereoTools {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let mono = auto.bool("monoFold", false);
        let swap = auto.bool("swapChannels", false);
        let inv_l = auto.bool("invertPhaseL", false);
        let inv_r = auto.bool("invertPhaseR", false);
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let width = (auto.value("widthPct", t_ms, 100.0) / 100.0) as f32;
            let pan = (auto.value("pan", t_ms, 0.0) / 100.0) as f32;
            let theta = ((pan + 1.0) * std::f32::consts::FRAC_PI_4) as f32;
            let (pgl, pgr) = (theta.cos(), theta.sin());
            for i in start..end {
                let (l, r) = (buf.l[i], buf.r[i]);
                // Gain-compensated M/S (contract §3.7 — the frozen ½ variant).
                let m = (l + r) * 0.5;
                let s = (l - r) * 0.5;
                let (mut nl, mut nr) = if mono {
                    (m, m)
                } else {
                    (m + width * s, m - width * s)
                };
                if swap {
                    std::mem::swap(&mut nl, &mut nr);
                }
                if inv_l {
                    nl = -nl;
                }
                if inv_r {
                    nr = -nr;
                }
                // Equal-power pan law on the recombined stereo.
                buf.l[i] = nl * pgl;
                buf.r[i] = nr * pgr;
            }
        }
    }
}

// ─── 5.7 Noise reduction (STFT spectral subtraction, TS mirror) ────────────

/// Persistent limiter state. A fresh instance is bit-exact against the
/// previous per-call-construction version for a single whole-buffer call,
/// and correctly persistent across block calls for live playback.
pub struct LoudnessNormalize {
    pub measured_lufs: f64,
    limiter: Limiter,
}
impl LoudnessNormalize {
    pub fn new(measured_lufs: f64, sr: f64) -> Self {
        Self {
            measured_lufs,
            limiter: Limiter::streaming(2.5, sr),
        }
    }
}
/// K-weighting (BS.1770-4 Annex 1, 48 kHz coefficients — TS mirror).
fn k_weight_48k() -> (BiquadCoeffs, BiquadCoeffs) {
    // Stage 1: high-shelf; Stage 2: high-pass.
    (
        BiquadCoeffs {
            b0: 1.53512485958697,
            b1: -2.69169618940638,
            b2: 1.19839281085285,
            a1: -1.69065929318241,
            a2: 0.73248077421585,
        },
        BiquadCoeffs {
            b0: 1.0,
            b1: -2.0,
            b2: 1.0,
            a1: -1.99004745483398,
            a2: 0.99007225036621,
        },
    )
}

pub fn measure_lufs_stereo(l: &[f32], r: &[f32], sr: f64) -> f64 {
    let (s1, s2) = k_weight_48k();
    let mut f1l = Biquad::from_coeffs(s1);
    let mut f2l = Biquad::from_coeffs(s2);
    let mut f1r = Biquad::from_coeffs(s1);
    let mut f2r = Biquad::from_coeffs(s2);
    let block = (0.4 * sr) as usize;
    let hop = (0.1 * sr) as usize;
    let mut blocks: Vec<f64> = Vec::new();
    let n = l.len();
    let mut start = 0usize;
    while start + block <= n {
        let mut e = 0.0f64;
        for i in start..start + block {
            let zl = f2l.tick(f1l.tick(l[i])) as f64;
            let zr = f2r.tick(f1r.tick(r[i])) as f64;
            e += zl * zl + zr * zr;
        }
        let mean_sq = e / block as f64;
        blocks.push(-0.691 + 10.0 * mean_sq.max(1e-12).log10());
        start += hop;
    }
    // Absolute gate −70 LUFS, relative gate −10 LU.
    let above_abs: Vec<f64> = blocks.iter().copied().filter(|b| *b > -70.0).collect();
    if above_abs.is_empty() {
        return f64::NEG_INFINITY;
    }
    let ungated: f64 = -0.691
        + 10.0
            * (above_abs
                .iter()
                .map(|b| 10f64.powf((b + 0.691) / 10.0))
                .sum::<f64>()
                / above_abs.len() as f64)
                .log10();
    let rel_threshold = ungated - 10.0;
    let gated: Vec<f64> = above_abs
        .iter()
        .copied()
        .filter(|b| *b > rel_threshold)
        .collect();
    if gated.is_empty() {
        return ungated;
    }
    -0.691
        + 10.0
            * (gated
                .iter()
                .map(|b| 10f64.powf((b + 0.691) / 10.0))
                .sum::<f64>()
                / gated.len() as f64)
                .log10()
}

/// Streaming equivalent of [`measure_lufs_stereo`] (PRA-02): identical tick
/// order and gating math, but samples arrive one at a time and only the
/// current 400 ms block window is retained. The reference implementation
/// ticks the K-weighting biquads block-by-block (state deliberately carries
/// across blocks, overlapping segments re-ticked); this accumulator
/// reproduces that exact sequence by buffering samples until each block's
/// end, then ticking the buffered segment from the carried state.
#[derive(Debug)]
pub struct StreamingLufs {
    block: usize,
    hop: usize,
    f1l: Biquad,
    f2l: Biquad,
    f1r: Biquad,
    f2r: Biquad,
    buf_l: std::collections::VecDeque<f32>,
    buf_r: std::collections::VecDeque<f32>,
    next_frame: u64,
    next_block_start: u64,
    blocks: Vec<f64>,
}

impl StreamingLufs {
    pub fn new(sr: f64) -> Self {
        let (s1, s2) = k_weight_48k();
        Self {
            block: (0.4 * sr) as usize,
            hop: (0.1 * sr) as usize,
            f1l: Biquad::from_coeffs(s1),
            f2l: Biquad::from_coeffs(s2),
            f1r: Biquad::from_coeffs(s1),
            f2r: Biquad::from_coeffs(s2),
            buf_l: std::collections::VecDeque::new(),
            buf_r: std::collections::VecDeque::new(),
            next_frame: 0,
            next_block_start: 0,
            blocks: Vec::new(),
        }
    }

    pub fn push(&mut self, l: f32, r: f32) {
        if self.block == 0 || self.hop == 0 {
            return;
        }
        self.buf_l.push_back(l);
        self.buf_r.push_back(r);
        self.next_frame += 1;
        while self.next_block_start + self.block as u64 <= self.next_frame {
            let buffered_base = self.next_frame - self.buf_l.len() as u64;
            let skip = (self.next_block_start - buffered_base) as usize;
            let mut e = 0.0f64;
            for i in 0..self.block {
                let idx = skip + i;
                let zl = self.f2l.tick(self.f1l.tick(self.buf_l[idx])) as f64;
                let zr = self.f2r.tick(self.f1r.tick(self.buf_r[idx])) as f64;
                e += zl * zl + zr * zr;
            }
            let mean_sq = e / self.block as f64;
            self.blocks
                .push(-0.691 + 10.0 * mean_sq.max(1e-12).log10());
            self.next_block_start += self.hop as u64;
        }
        let have = self.buf_l.len() as u64;
        let base = self.next_frame - have;
        let drop_n = self.next_block_start.saturating_sub(base) as usize;
        for _ in 0..drop_n.min(self.buf_l.len()) {
            self.buf_l.pop_front();
            self.buf_r.pop_front();
        }
    }

    pub fn finish(self) -> f64 {
        let above_abs: Vec<f64> = self.blocks.iter().copied().filter(|b| *b > -70.0).collect();
        if above_abs.is_empty() {
            return f64::NEG_INFINITY;
        }
        let ungated: f64 = -0.691
            + 10.0
                * (above_abs
                    .iter()
                    .map(|b| 10f64.powf((b + 0.691) / 10.0))
                    .sum::<f64>()
                    / above_abs.len() as f64)
                    .log10();
        let rel_threshold = ungated - 10.0;
        let gated: Vec<f64> = above_abs
            .iter()
            .copied()
            .filter(|b| *b > rel_threshold)
            .collect();
        if gated.is_empty() {
            return ungated;
        }
        -0.691
            + 10.0
                * (gated
                    .iter()
                    .map(|b| 10f64.powf((b + 0.691) / 10.0))
                    .sum::<f64>()
                    / gated.len() as f64)
                    .log10()
    }
}

impl Stage for LoudnessNormalize {
    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        0.15
    }
    fn latency_samples(&self, sr: f64) -> usize {
        self.limiter.latency_samples(sr)
    }
    fn latency_info(&self, sr: f64) -> LatencyInfo {
        LatencyInfo {
            frames: self.latency_samples(sr),
            // Internal brickwall (streaming lookahead) — true shift.
            kind: LatencyKind::Lookahead,
        }
    }
    fn compensation_latency_samples(&self, sr: f64) -> usize {
        self.latency_samples(sr)
    }
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (1.0 * sr) as u64 // ballistics settle-in for the brickwall stage
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let target = auto.value2("targetLufs", -14.0);
        let ceiling = auto.value2("truePeakCeiling", -1.0);
        let measured = if self.measured_lufs.is_finite() {
            self.measured_lufs
        } else {
            -18.0
        };
        let gain = db_to_gain(target - measured);
        for v in buf.l.iter_mut() {
            *v *= gain;
        }
        for v in buf.r.iter_mut() {
            *v *= gain;
        }
        // Safety stage: brickwall at the ceiling (lookahead 2.5 ms), persistent state.
        let mut lim_auto = EffectAutomation::default();
        lim_auto.params.insert(
            "ceilingDb".into(),
            crate::automation::ParamAutomation::constant(ceiling),
        );
        lim_auto.params.insert(
            "thresholdDb".into(),
            crate::automation::ParamAutomation::constant(ceiling),
        );
        self.limiter.process(buf, sr, &lim_auto, origin_frames);
    }
}

// ─── 5.9 De-click (V1: detection + AR repair) ──────────────────────────────

/// Saturation. The tone low-pass is persistent processing state (per-block
/// re-coefficienting, never resetting z-history — contract §7). It was
/// constructed fresh per `process` call, which silently zeroed filter memory
/// on every call; whole-buffer renders saw one extra construction per clip,
/// block renders saw one per block. Persistent now.
pub struct Saturation {
    tone: Biquad,
    mode: String,
}
impl Saturation {
    pub fn new() -> Self {
        Self::with_mode("soft-clip")
    }
    /// The waveshaper mode is a static, build-time constant (it changes the
    /// topology of the shaping function, never mutates per block). Callers
    /// that have the real parameter MUST pass it; unknown modes fall back to
    /// `soft-clip` (the historical silent default).
    pub fn with_mode(mode: impl Into<String>) -> Self {
        let mode = mode.into();
        let mode = match mode.as_str() {
            "tube" | "tape" | "overdrive" | "hard-clip" | "foldback" | "bit-crush"
            | "soft-clip" => mode,
            _ => "soft-clip".to_string(),
        };
        Self {
            tone: Biquad::new(BiquadType::LowPass, 12000.0, 0.7, 0.0, 48000.0),
            mode,
        }
    }
}
impl Default for Saturation {
    fn default() -> Self {
        Self::new()
    }
}
impl Stage for Saturation {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let mode = self.mode.clone();
        // Drive/Bias are NOT animatable in the editor (no `animatable` flag, no
        // automation binding), so they stay build-time constants here.
        let drive = (auto.value2("drive", 20.0) / 100.0) as f32;
        let bias = (auto.value2("bias", 0.0) / 100.0) as f32;
        let d = 1.0 + drive.max(0.0).min(1.0) * 9.0;
        let shape = |x: f32| -> f32 {
            let xd = (x * d + bias).clamp(-2.0, 2.0);
            match mode.as_str() {
                "tube" => {
                    if xd >= 0.0 {
                        xd.tanh()
                    } else {
                        xd.tanh() * 0.72
                    }
                }
                "tape" => (xd * 1.6).atan() / 1.6f32.atan(),
                "overdrive" => {
                    let y = (xd * 2.0).tanh() * 0.8;
                    y.clamp(-1.0, 1.0)
                }
                "hard-clip" => xd.clamp(-0.9, 0.9),
                "foldback" => {
                    let y = if xd.abs() > 0.75 {
                        (xd.abs() - 1.5).abs() * xd.signum()
                    } else {
                        xd
                    };
                    y.clamp(-1.0, 1.0)
                }
                "bit-crush" => {
                    let steps = 16.0;
                    (xd * steps).round() / steps
                }
                _ => xd.tanh(), // soft-clip
            }
        };
        // Tone (frequency domain), Mix and Output gain ARE animatable: refresh
        // them per 128-frame block, re-coefficienting the low-pass WITHOUT
        // resetting its state (per-block, never per-sample — contract §7).
        let tone = &mut self.tone;
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let tone_hz = auto.value_freq("toneHz", t_ms, 12000.0);
            tone.set_coeffs(crate::dsp::rbj_coeffs(
                BiquadType::LowPass,
                tone_hz,
                0.7,
                0.0,
                sr,
            ));
            let mix = (auto.value("mixPct", t_ms, 100.0) / 100.0) as f32;
            let out_gain = db_to_gain(auto.value("outputGainDb", t_ms, 0.0)) as f32;
            for i in start..end {
                let y = shape(buf.l[i]);
                let y2 = shape(buf.r[i]);
                buf.l[i] = (mix * tone.tick(y) + (1.0 - mix) * y) * out_gain;
                buf.r[i] = (mix * tone.tick(y2) + (1.0 - mix) * y2) * out_gain;
            }
        }
    }
}

// ─── 5.17 Pitch Shift (phase-vocoder, TS mirror) ─────────────────────────

pub struct PitchShift;
impl PitchShift {
    const N: usize = 1024;
    const HOP: usize = 256;
}
impl Stage for PitchShift {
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
            let mut ext = vec![0.0f32; lat + ch.len()];
            ext[lat..].copy_from_slice(ch);
            let mut out = vec![0.0f32; ext.len()];
            let mut prev_phase = vec![0.0f32; half + 1];
            let mut sum_phase = vec![0.0f32; half + 1];
            let mut frame = vec![0.0f32; n];
            let mut im = vec![0.0f32; n];
            let frames_total = ext.len() / hop;
            for f in 0..frames_total {
                let t_ms = (origin_frames + (f * hop) as u64) as f64 / sr * 1000.0;
                let semis = auto.value("semitones", t_ms, 0.0);
                let cents = auto.value("cents", t_ms, 0.0);
                let ratio = (2.0f64).powf((semis * 100.0 + cents) / 1200.0);
                let r = ratio.clamp(0.25, 4.0) as f32;
                for i in 0..n {
                    frame[i] = ext.get(f * hop + i).copied().unwrap_or(0.0) * window[i];
                }
                im.iter_mut().for_each(|v| *v = 0.0);
                fft(&mut frame, &mut im, false);
                for k in 0..=half {
                    let mag = frame[k].hypot(im[k]);
                    let ph = im[k].atan2(frame[k]);
                    let omega = 2.0 * std::f32::consts::PI * k as f32 * hop as f32 / n as f32;
                    let mut dev = ph - prev_phase[k] - omega;
                    while dev > std::f32::consts::PI {
                        dev -= 2.0 * std::f32::consts::PI;
                    }
                    while dev < -std::f32::consts::PI {
                        dev += 2.0 * std::f32::consts::PI;
                    }
                    prev_phase[k] = ph;
                    sum_phase[k] += (omega + dev) * r;
                    // keep bounded for float precision
                    if sum_phase[k].abs() > 1e6 {
                        sum_phase[k] %= 2.0 * std::f32::consts::PI;
                    }
                    let out_ph = sum_phase[k];
                    frame[k] = mag * out_ph.cos();
                    im[k] = mag * out_ph.sin();
                    if k > 0 && k < half {
                        frame[n - k] = frame[k];
                        im[n - k] = -im[k];
                    }
                }
                fft(&mut frame, &mut im, true);
                let k_corr = 2.0f32 / 3.0; // Hann 75% overlap COLA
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

// ─── Builder ────────────────────────────────────────────────────────────────
