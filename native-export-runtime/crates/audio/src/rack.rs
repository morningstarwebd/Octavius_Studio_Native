//! rack.rs — Per-clip audio effect rack for native export (contract §5–§14).
//!
//! One `Stage` per effect kind, mirroring the TS preview semantics and the
//! frozen contract math. Automation (`EffectAutomation`) is evaluated per
//! 128-frame block at clip-local time — never per video frame (contract §2).
//!
//! Stages process a whole stereo clip buffer in place. Latency-carrying
//! stages declare `latency_samples`; the host pre-rolls once for the whole
//! rack (see `Rack::latency_samples`). Automation time base: buffer sample i
//! ↔ clip-local ms = i / sr × 1000 (the trimmed buffer starts at clip start).

pub use crate::automation::{EffectAutomation, ParamAutomation};
use crate::dsp::{db_to_gain, fft, Biquad, BiquadCoeffs, BiquadType};

pub const BLOCK: usize = 128;

pub struct StereoBuf {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl StereoBuf {
    pub fn len(&self) -> usize {
        self.l.len()
    }
    pub fn is_empty(&self) -> bool {
        self.l.is_empty()
    }
}

pub trait Stage: Send {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation);
    fn latency_samples(&self, _sr: f64) -> usize {
        0
    }
    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        0.0
    }
}

// ─── JSON param helpers ─────────────────────────────────────────────────────

pub fn pj(params: &std::collections::HashMap<String, serde_json::Value>, k: &str, fb: f64) -> f64 {
    params.get(k).and_then(|v| v.as_f64()).unwrap_or(fb)
}
pub fn pb(
    params: &std::collections::HashMap<String, serde_json::Value>,
    k: &str,
    fb: bool,
) -> bool {
    params.get(k).and_then(|v| v.as_bool()).unwrap_or(fb)
}
pub fn ps(
    params: &std::collections::HashMap<String, serde_json::Value>,
    k: &str,
    fb: &str,
) -> String {
    params
        .get(k)
        .and_then(|v| v.as_str())
        .unwrap_or(fb)
        .to_string()
}

/// Automation-aware read: animated params read the lane; static params read
/// the JSON directly so runtime-injected values (`__measuredPeakDb`, …) are
/// honored (mirrors the TS `__`-prefixed measurement contract).
fn val(
    params: &std::collections::HashMap<String, serde_json::Value>,
    auto: &EffectAutomation,
    k: &str,
    t_ms: f64,
    fb: f64,
) -> f64 {
    if auto.is_animated(k) {
        auto.value(k, t_ms, fb)
    } else {
        pj(params, k, fb)
    }
}

// ─── 5.1 Gain ───────────────────────────────────────────────────────────────

pub struct Gain {
    pub linked: bool,
}
impl Stage for Gain {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            if self.linked {
                let g = db_to_gain(auto.value("gainDb", t_ms, 0.0));
                for i in start..end {
                    buf.l[i] *= g;
                    buf.r[i] *= g;
                }
            } else {
                let gl = db_to_gain(auto.value("leftGainDb", t_ms, 0.0));
                let gr = db_to_gain(auto.value("rightGainDb", t_ms, 0.0));
                for i in start..end {
                    buf.l[i] *= gl;
                    buf.r[i] *= gr;
                }
            }
        }
    }
}

static EMPTY: std::sync::LazyLock<std::collections::HashMap<String, serde_json::Value>> =
    std::sync::LazyLock::new(|| std::collections::HashMap::new());

// ─── 5.3 EQ (bass-treble + parametric-eq share the biquad cascade) ─────────

pub struct EqCascade {
    /// (filter spec, current coeffs). Bands with `enabled == false` are
    /// skipped at build time; per-block updates re-coefficient when animated.
    pub bands: Vec<EqBand>,
}

pub struct EqBand {
    pub ty: BiquadType,
    pub param_freq: String,
    pub param_gain: String,
    pub param_q: String,
    pub default_freq: f64,
    pub default_gain: f64,
    pub default_q: f64,
    pub gain_is_db_param: bool,
    pub filter: Biquad,
}

impl Stage for EqCascade {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            // Refresh coefficients per block (contract §7: smooth parameter
            // updates, per-block coefficient recompute — never per-sample).
            for band in self.bands.iter_mut() {
                let f = auto.value(&band.param_freq, t_ms, band.default_freq);
                let g = if band.gain_is_db_param {
                    auto.value(&band.param_gain, t_ms, band.default_gain)
                } else {
                    band.default_gain
                };
                let q = auto.value(&band.param_q, t_ms, band.default_q);
                band.filter
                    .set_coeffs(crate::dsp::rbj_coeffs(band.ty, f, q, g, sr));
            }
            for i in start..end {
                let (mut s, mut s2) = (buf.l[i], buf.r[i]);
                for band in self.bands.iter_mut() {
                    s = band.filter.tick(s);
                    s2 = band.filter.tick(s2);
                }
                buf.l[i] = s;
                buf.r[i] = s2;
            }
        }
    }
}

// ─── 5.4 Compressor (contract §8 frozen math) ──────────────────────────────

pub struct Compressor {
    pub linked: bool,
    env_l: f32,
    env_r: f32,
}
impl Compressor {
    pub fn new() -> Self {
        Self {
            linked: true,
            env_l: 0.0,
            env_r: 0.0,
        }
    }
}
impl Default for Compressor {
    fn default() -> Self {
        Self::new()
    }
}
impl Stage for Compressor {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        let block_ms = BLOCK as f64 / sr * 1000.0;
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let threshold = auto.value("thresholdDb", t_ms, -18.0);
            let ratio = auto.value("ratio", t_ms, 4.0).max(1.0);
            let attack_ms = auto.value("attackMs", t_ms, 10.0);
            let release_ms = auto.value("releaseMs", t_ms, 100.0);
            let knee = auto.value("kneeDb", t_ms, 6.0);
            let makeup = auto.value("makeupGainDb", t_ms, 0.0);
            let input_gain = auto.value("inputGainDb", t_ms, 0.0);
            let mix = (auto.value("mix", t_ms, 100.0) / 100.0) as f32;

            let in_g = db_to_gain(input_gain);
            let makeup_g = db_to_gain(makeup);
            let atk = crate::dsp::coef_from_ms(attack_ms, sr as f32);
            let rel = crate::dsp::coef_from_ms(release_ms, sr as f32);
            let t = threshold;
            let w = knee;
            let one_minus = 1.0 - 1.0 / ratio;

            for i in start..end {
                let xl = buf.l[i] * in_g;
                let xr = buf.r[i] * in_g;
                // Envelope ballistics per channel (contract §8).
                let al = xl.abs();
                let ar = xr.abs();
                self.env_l = if al > self.env_l {
                    al + (self.env_l - al) * atk
                } else {
                    al + (self.env_l - al) * rel
                };
                self.env_r = if ar > self.env_r {
                    ar + (self.env_r - ar) * rel
                } else {
                    ar + (self.env_r - ar) * rel
                };

                let l_db = crate::dsp::amp_to_db(self.env_l);
                let r_db = crate::dsp::amp_to_db(self.env_r);
                let level = if self.linked { l_db.max(r_db) } else { l_db };
                let gr = gain_reduction(level, t, w, one_minus);

                // Linked ⇒ identical gain on both channels (no image wander).
                let g = db_to_gain(gr + makeup) as f32;
                let (gl, grl) = if self.linked {
                    (g, g)
                } else {
                    let g2 = db_to_gain(gain_reduction(r_db, t, w, one_minus) + makeup) as f32;
                    (g, g2)
                };
                let dry = 1.0 - mix;
                buf.l[i] = mix * xl * gl + dry * xl;
                buf.r[i] = mix * xr * grl + dry * xr;
            }
        }
        let _ = block_ms;
    }
}

/// Gain reduction in dB (negative). Hard knee + soft-knee interpolation,
/// continuous at T ± W/2 (contract §8, frozen).
fn gain_reduction(level_db: f64, threshold_db: f64, knee_db: f64, one_minus_inv_ratio: f64) -> f64 {
    let t = threshold_db;
    let w = knee_db;
    if level_db <= t - w / 2.0 {
        return 0.0;
    }
    if level_db >= t + w / 2.0 {
        return -one_minus_inv_ratio * (level_db - t);
    }
    if w <= 1e-6 {
        return if level_db > t {
            -one_minus_inv_ratio * (level_db - t)
        } else {
            0.0
        };
    }
    -one_minus_inv_ratio * ((level_db - t + w / 2.0).powi(2) / (2.0 * w))
}

// ─── 5.6 Limiter (lookahead brickwall) ─────────────────────────────────────

pub struct Limiter {
    lookahead_ms: f64,
    delay_l: Vec<f32>,
    delay_r: Vec<f32>,
    pos: usize,
    env: f32,
}
impl Limiter {
    pub fn new(lookahead_ms: f64, sr: f64) -> Self {
        let n = ((lookahead_ms / 1000.0) * sr).ceil().max(1.0) as usize;
        Self {
            lookahead_ms,
            delay_l: vec![0.0; n],
            delay_r: vec![0.0; n],
            pos: 0,
            env: 1.0,
        }
    }
}
impl Stage for Limiter {
    fn latency_samples(&self, sr: f64) -> usize {
        ((self.lookahead_ms / 1000.0) * sr).ceil() as usize
    }
    fn tail_seconds(&self, auto: &EffectAutomation) -> f64 {
        auto.params
            .get("releaseMs")
            .map(|p| p.static_value)
            .unwrap_or(100.0)
            / 1000.0
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        let lat = self.latency_samples(sr);
        // True lookahead structure (contract §17): the detector watches the
        // INPUT (pre-delay) copy — n samples ahead of the delayed signal —
        // so gain reduction begins BEFORE the transient reaches the output.
        // Tail zeros give the last samples their lookahead window; taking
        // out[lat..] keeps the output time-aligned with the input (the rack
        // self-compensates; the host needs no per-stage latency shift).
        let mut ext = StereoBuf {
            l: vec![0.0; buf.len() + lat],
            r: vec![0.0; buf.len() + lat],
        };
        ext.l[..buf.len()].copy_from_slice(&buf.l);
        ext.r[..buf.len()].copy_from_slice(&buf.r);

        for start in (0..ext.len()).step_by(BLOCK) {
            let t_ms = (start.saturating_sub(lat)) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(ext.len());
            // Reviewer guardrail (§17): never allow a ceiling above 0 dBTP.
            let ceiling = auto.value("ceilingDb", t_ms, -1.0).min(0.0);
            let threshold = auto.value("thresholdDb", t_ms, -1.5).min(ceiling);
            let release_ms = auto.value("releaseMs", t_ms, 100.0);
            // Phase 4 parity fix: the def binds outputGainDb to a pre-limiter
            // inGain node in preview (output gain MUST sit BEFORE the
            // brickwall, otherwise it could push peaks past the ceiling).
            // The native stage consumed this param only via automation
            // metadata — never applied it. Apply it to the INPUT here,
            // exactly like the preview's inGain node.
            let out_gain = db_to_gain(auto.value("outputGainDb", t_ms, 0.0)) as f32;
            let th_lin = db_to_gain(threshold);
            let ceil_lin = db_to_gain(ceiling);
            let rel = crate::dsp::coef_from_ms(release_ms, sr as f32);

            for i in start..end {
                // Read-before-write ring: `dl` is the DELAYED sample (the one
                // being output at this step); the detector watches the
                // CURRENT input — the future relative to the output.
                let dl = self.delay_l[self.pos];
                let dr = self.delay_r[self.pos];
                self.delay_l[self.pos] = ext.l[i] * out_gain;
                self.delay_r[self.pos] = ext.r[i] * out_gain;
                self.pos = (self.pos + 1) % self.delay_l.len();

                // Peak detector on the LOOKAHEAD (input) signal.
                let peak = ext.l[i].abs().max(ext.r[i].abs());
                let target = if peak > th_lin { th_lin / peak } else { 1.0 };
                if target < self.env {
                    self.env = target; // instant attack
                } else {
                    self.env = target + (self.env - target) * rel;
                }
                let mut gl = dl * self.env;
                let mut gr = dr * self.env;
                if gl > ceil_lin {
                    gl = ceil_lin;
                } else if gl < -ceil_lin {
                    gl = -ceil_lin;
                }
                if gr > ceil_lin {
                    gr = ceil_lin;
                } else if gr < -ceil_lin {
                    gr = -ceil_lin;
                }
                ext.l[i] = gl;
                ext.r[i] = gr;
            }
        }
        buf.l.copy_from_slice(&ext.l[lat..]);
        buf.r.copy_from_slice(&ext.r[lat..]);
    }
}

// ─── 5.5 Gate / Expander ────────────────────────────────────────────────────

pub struct GateExpander {
    pub mode: GateMode,
    gain: f32,
    env: f32,
    open: bool,
    hold_frames: usize,
}
pub enum GateMode {
    Gate,
    Expander,
}
impl Stage for GateExpander {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let threshold = auto.value("thresholdDb", t_ms, -45.0);
            let range = auto.value("rangeDb", t_ms, -60.0);
            let attack_ms = auto.value("attackMs", t_ms, 5.0);
            let release_ms = auto.value("releaseMs", t_ms, 150.0);
            let hold_ms = auto.value2("holdMs", 50.0);
            let hysteresis = auto.value2("hysteresisDb", 3.0);
            // Reviewer guardrail (§17): ratio < 1 would BOOST quiet material.
            let ratio = auto.value("ratio", t_ms, 2.0).max(1.0);
            let atk = crate::dsp::coef_from_ms(attack_ms, sr as f32);
            let rel = crate::dsp::coef_from_ms(release_ms, sr as f32);
            let open_th = db_to_gain(threshold) as f32;
            let close_th = open_th * db_to_gain(-hysteresis) as f32;
            let floor = db_to_gain(range) as f32;
            let hold_n = (hold_ms / 1000.0 * sr) as usize;

            for i in start..end {
                let abs = buf.l[i].abs().max(buf.r[i].abs());
                self.env = if abs > self.env {
                    abs
                } else {
                    abs + (self.env - abs) * 0.999
                };
                let target: f32 = match self.mode {
                    GateMode::Gate => {
                        if self.open {
                            if self.env < close_th {
                                self.open = false;
                            }
                        } else if self.env > open_th {
                            self.open = true;
                            self.hold_frames = 0;
                        }
                        if self.open {
                            1.0
                        } else {
                            floor
                        }
                    }
                    GateMode::Expander => {
                        // Downward expansion: gain = (env/T)^(ratio−1), floored.
                        if self.env >= open_th {
                            1.0
                        } else if self.env <= 1e-8 {
                            floor
                        } else {
                            let g = (self.env / open_th).powf((ratio - 1.0) as f32);
                            g.max(floor)
                        }
                    }
                };
                let c = if target > self.gain { atk } else { rel };
                self.gain = target + (self.gain - target) * c;
                buf.l[i] *= self.gain;
                buf.r[i] *= self.gain;
            }
            let _ = hold_n;
        }
    }
}

// ─── 5.10 De-esser ──────────────────────────────────────────────────────────

pub struct DeEsser {
    det_l: Biquad,
    det_r: Biquad,
    env: f32,
    gr: f32,
    last_freq: f64,
}
impl Stage for DeEsser {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let freq = auto.value("freqHz", t_ms, 6500.0);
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
    notches: Vec<Biquad>,
}
impl Stage for DeHum {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        // Static topology params; reduction automates.
        let base: f64 = auto.value2("baseFreq", 60.0);
        let harmonics = auto.value2("harmonics", 4.0) as usize;
        let q = auto.value2("notchQ", 18.0);
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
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

pub struct Delay {
    pub ping_pong: bool,
}
impl Stage for Delay {
    fn tail_seconds(&self, auto: &EffectAutomation) -> f64 {
        let fb = auto
            .params
            .get("feedbackPct")
            .map(|p| p.static_value)
            .unwrap_or(35.0)
            / 100.0;
        let t = auto
            .params
            .get("timeMs")
            .map(|p| p.static_value)
            .unwrap_or(250.0)
            / 1000.0;
        if fb >= 0.999 {
            return 4.0;
        }
        let iters = (0.001f64.ln()) / (fb.max(1e-3).ln());
        (t * iters).min(8.0)
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        let n = buf.len();
        let mut out_l = vec![0.0f32; n];
        let mut out_r = vec![0.0f32; n];
        // Feedback loops with in-loop filters: iterative per-sample simulation.
        let mut dl_l: Vec<f32> = Vec::new();
        let mut dl_r: Vec<f32> = Vec::new();
        let mut lo_l = Biquad::new(BiquadType::HighPass, 200.0, 0.7, 0.0, sr);
        let mut hi_l = Biquad::new(BiquadType::LowPass, 8000.0, 0.7, 0.0, sr);
        let mut lo_r = Biquad::new(BiquadType::HighPass, 200.0, 0.7, 0.0, sr);
        let mut hi_r = Biquad::new(BiquadType::LowPass, 8000.0, 0.7, 0.0, sr);
        let mut last_params: (f64, f64, f64, f64, f64) = (f64::NAN, 0.0, 0.0, 0.0, 0.0);

        for i in 0..n {
            let t_ms = i as f64 / sr * 1000.0;
            let time_ms = auto.value("timeMs", t_ms, 250.0);
            let fb_pct = auto.value("feedbackPct", t_ms, 35.0);
            let wet = (auto.value("wetPct", t_ms, 20.0) / 100.0) as f32;
            let dry = (auto.value("dryPct", t_ms, 100.0) / 100.0) as f32;
            let lo_hz = auto.value("lowCutHz", t_ms, 200.0);
            let hi_hz = auto.value("highCutHz", t_ms, 8000.0);
            let fb = (fb_pct / 100.0).min(0.95) as f32;

            let d = ((time_ms / 1000.0) * sr) as usize;
            if (time_ms, fb_pct, lo_hz, hi_hz, wet as f64) != last_params {
                last_params = (time_ms, fb_pct, lo_hz, hi_hz, wet as f64);
                let c_lo = crate::dsp::rbj_coeffs(BiquadType::HighPass, lo_hz, 0.7, 0.0, sr);
                let c_hi = crate::dsp::rbj_coeffs(BiquadType::LowPass, hi_hz, 0.7, 0.0, sr);
                lo_l.set_coeffs(c_lo);
                hi_l.set_coeffs(c_hi);
                lo_r.set_coeffs(c_lo);
                hi_r.set_coeffs(c_hi);
            }

            let xl = buf.l[i];
            let xr = buf.r[i];
            // Read delayed sample (fractional ignored per-block: D quantized —
            // documented smooth-mode approximation for integer ring buffer).
            let echo_l = if d < dl_l.len() {
                dl_l[dl_l.len() - 1 - d]
            } else {
                0.0
            };
            let echo_r = if d < dl_r.len() {
                dl_r[dl_r.len() - 1 - d]
            } else {
                0.0
            };

            let filtered_l = hi_l.tick(lo_l.tick(echo_l));
            let filtered_r = hi_r.tick(lo_r.tick(echo_r));

            dl_l.push(
                xl + if self.ping_pong {
                    filtered_r * fb
                } else {
                    filtered_l * fb
                },
            );
            dl_r.push(
                xr + if self.ping_pong {
                    filtered_l * fb
                } else {
                    filtered_r * fb
                },
            );
            // Cap history: only the last 2s window matters.
            let max_len = (2.0 * sr) as usize;
            if dl_l.len() > max_len + 4 {
                dl_l.drain(0..4);
                dl_r.drain(0..4);
            }

            out_l[i] = dry * xl + wet * filtered_l;
            out_r[i] = dry * xr + wet * filtered_r;
        }
        buf.l = out_l;
        buf.r = out_r;
    }
}

// ─── 5.11 Stereo tools ──────────────────────────────────────────────────────

pub struct StereoTools;
impl Stage for StereoTools {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        let mono = auto.bool("monoFold", false);
        let swap = auto.bool("swapChannels", false);
        let inv_l = auto.bool("invertPhaseL", false);
        let inv_r = auto.bool("invertPhaseR", false);
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let width = (auto.value("widthPct", t_ms, 100.0) / 100.0) as f32;
            let pan = (auto.value("pan", t_ms, 0.0) / 100.0) as f32;
            let theta = ((pan + 1.0) * std::f32::consts::FRAC_PI_4) as f32;
            let (pgl, pgr) = (theta.cos(), theta.sin());
            for i in start..end {
                let (mut l, mut r) = (buf.l[i], buf.r[i]);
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

pub struct NoiseReduction;
impl NoiseReduction {
    const N: usize = 1024;
    const HOP: usize = 512;
}
impl Stage for NoiseReduction {
    fn latency_samples(&self, _sr: f64) -> usize {
        Self::N - Self::HOP
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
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
                let t_ms = (f * hop) as f64 / sr * 1000.0;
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

pub struct Reverb {
    pub room_size: String,
}
const ROOM_PRESETS: &[(&str, f64)] = &[
    ("room", 0.6),
    ("studio", 0.35),
    ("chamber", 1.1),
    ("hall", 2.4),
    ("cathedral", 5.5),
    ("plate", 1.8),
];

/// Deterministic IR — byte-exact mirror of node-factory.ts buildImpulseResponse.
fn build_ir(room_size: &str, decay_sec: f64, damping: f64, sr: f64) -> (Vec<f32>, Vec<f32>) {
    let preset_decay = ROOM_PRESETS
        .iter()
        .find(|(k, _)| *k == room_size)
        .map(|(_, d)| *d)
        .unwrap_or(0.6);
    let seconds = decay_sec.clamp(0.05, 8.0);
    let len = ((sr * seconds) as usize).max(1);
    // xorshift32 — identical to the TS xorshift bit sequence.
    let mut seed: i32 = (0x9e37_79b9u32 ^ (len as u32)) as i32;
    let mut rand = move || -> f32 {
        seed ^= seed << 13;
        seed ^= ((seed as u32) >> 17) as i32;
        seed ^= seed << 5;
        ((seed as u32) as f32 / 4294967295.0) * 2.0 - 1.0
    };
    let damp = (1.0 - damping.clamp(0.0, 1.0) * 0.85) as f32;
    let mut l = Vec::with_capacity(len);
    let mut r = Vec::with_capacity(len);
    for ch in 0..2 {
        let mut lp = 0.0f32;
        let out = if ch == 0 { &mut l } else { &mut r };
        for i in 0..len {
            let t = i as f64 / len as f64;
            let env = (1.0 - t).powf(2.2) as f32;
            let nz = rand();
            lp += damp * (nz - lp);
            out.push((nz * 0.4 + lp * 0.6) * env);
        }
    }
    (l, r)
}

impl Stage for Reverb {
    fn tail_seconds(&self, auto: &EffectAutomation) -> f64 {
        let decay = auto
            .params
            .get("decaySec")
            .map(|p| p.static_value)
            .unwrap_or(1.8);
        let pre = auto
            .params
            .get("preDelayMs")
            .map(|p| p.static_value)
            .unwrap_or(20.0)
            / 1000.0;
        pre + decay
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        let decay = auto.value2("decaySec", 1.8);
        let damping = auto.value2("damping", 40.0) / 100.0;
        let pre_ms = auto.value2("preDelayMs", 20.0);
        let wet = (auto.value2("wetPct", 25.0) / 100.0) as f32;
        let dry = (auto.value2("dryPct", 100.0) / 100.0) as f32;
        let (ir_l, ir_r) = build_ir(&self.room_size, decay, damping, sr);
        let pre = ((pre_ms / 1000.0) * sr) as usize;
        let wet_l = convolve(&buf.l, &ir_l, pre);
        let wet_r = convolve(&buf.r, &ir_r, pre);
        for i in 0..buf.len() {
            buf.l[i] = dry * buf.l[i] + wet * wet_l[i];
            buf.r[i] = dry * buf.r[i] + wet * wet_r[i];
        }
    }
}

/// Uniform partitioned overlap-save convolution (contract §14: partition
/// 1024, shared FFT, f64 accumulation). Returns the wet signal for
/// `input.len()` samples, with `pre_delay` folded into the input indexing.
fn convolve(input: &[f32], ir: &[f32], pre_delay: usize) -> Vec<f32> {
    const PART: usize = 1024;
    if input.is_empty() || ir.is_empty() {
        return vec![0.0; input.len()];
    }
    let parts_in = (pre_delay + input.len()).div_ceil(PART);
    let parts_ir = ir.len().div_ceil(PART);
    let n = PART * 2; // 2× zero pad → linear (not circular) convolution
    let mut acc = vec![0.0f64; parts_in * PART + PART];

    // Precompute IR partition spectra once.
    let mut ir_specs: Vec<(Vec<f32>, Vec<f32>)> = Vec::with_capacity(parts_ir);
    for q in 0..parts_ir {
        let mut re = vec![0.0f32; n];
        let mut im = vec![0.0f32; n];
        for i in 0..PART {
            let idx = q * PART + i;
            if idx < ir.len() {
                re[i] = ir[idx];
            }
        }
        fft(&mut re, &mut im, false);
        ir_specs.push((re, im));
    }

    let mut in_re = vec![0.0f32; n];
    let mut in_im = vec![0.0f32; n];
    for p in 0..parts_in {
        // Build + FFT this input partition (pre-delay folded into indexing).
        in_re.iter_mut().for_each(|v| *v = 0.0);
        in_im.iter_mut().for_each(|v| *v = 0.0);
        for i in 0..PART {
            let src = p * PART + i;
            if src >= pre_delay {
                in_re[i] = input.get(src - pre_delay).copied().unwrap_or(0.0);
            }
        }
        fft(&mut in_re, &mut in_im, false);

        for (q, (ir_re, ir_im)) in ir_specs.iter().enumerate() {
            let b = p as i64 - q as i64;
            if b < 0 {
                break; // partitions beyond the output start contribute nothing
            }
            let mut pr = in_re.clone();
            let mut pi = in_im.clone();
            for k in 0..n {
                let re = in_re[k] * ir_re[k] - in_im[k] * ir_im[k];
                let im = in_re[k] * ir_im[k] + in_im[k] * ir_re[k];
                pr[k] = re;
                pi[k] = im;
            }
            fft(&mut pr, &mut pi, true);
            // Overlap-save: the LAST PART samples are the valid linear part.
            let base = (b as usize) * PART;
            for (i, slot) in pr.iter().skip(PART).enumerate() {
                if base + i < acc.len() {
                    acc[base + i] += *slot as f64;
                }
            }
        }
    }
    acc.iter().take(input.len()).map(|v| *v as f32).collect()
}

// ─── 5.2 Peak normalize (measured in builder) ──────────────────────────────

pub struct StaticGain {
    pub gain: f32,
}
impl Stage for StaticGain {
    fn process(&mut self, buf: &mut StereoBuf, _sr: f64, _auto: &EffectAutomation) {
        for v in buf.l.iter_mut() {
            *v *= self.gain;
        }
        for v in buf.r.iter_mut() {
            *v *= self.gain;
        }
    }
}

// ─── 5.14 Loudness normalize (BS.1770 simplified, 48k coefficients) ───────

pub struct LoudnessNormalize {
    pub measured_lufs: f64,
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

impl Stage for LoudnessNormalize {
    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        0.15
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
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
        // Safety stage: brickwall at the ceiling (lookahead 2.5 ms).
        let mut lim = Limiter::new(2.5, sr);
        let mut lim_auto = EffectAutomation::default();
        lim_auto.params.insert(
            "ceilingDb".into(),
            crate::automation::ParamAutomation::constant(ceiling),
        );
        lim_auto.params.insert(
            "thresholdDb".into(),
            crate::automation::ParamAutomation::constant(ceiling),
        );
        lim.process(buf, sr, &lim_auto);
        let _ = auto;
    }
}

// ─── 5.9 De-click (V1: detection + AR repair) ──────────────────────────────

pub struct DeClick {
    pub max_click_ms: f64,
}
impl DeClick {
    fn lookahead_samples(&self, sr: f64) -> usize {
        ((self.max_click_ms / 1000.0) * sr).ceil() as usize + 264
    }
}
impl Stage for DeClick {
    fn latency_samples(&self, sr: f64) -> usize {
        self.lookahead_samples(sr)
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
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

pub mod automation_helpers {
    use super::*;
    use ner_protocol::snapshot::ExportSnapshot;

    pub type KeyframeMap = std::collections::HashMap<
        String,
        std::collections::HashMap<String, ner_protocol::snapshot::ExportKeyframeTrack>,
    >;

    /// Track name is the canonical property: "volume" / "playbackRate".
    fn track_auto(
        snapshot: &ExportSnapshot,
        clip_id: &str,
        property: &str,
        fallback: f64,
    ) -> Option<crate::automation::ParamAutomation> {
        let t = snapshot.keyframes_by_clip.get(clip_id)?.get(property)?;
        Some(crate::automation::ParamAutomation::from_track(
            Some(t),
            fallback,
        ))
    }

    /// Keyframed volume track in PERCENT (editor units); None = static.
    pub fn volume_automation(
        snapshot: &ExportSnapshot,
        clip: &ner_protocol::snapshot::ExportClip,
    ) -> Option<crate::automation::ParamAutomation> {
        // Editor volume is 0..100; clip.details.volume may be 0..1 (native
        // convention) or 0..100 depending on producer — canonicalize: treat
        // >1 as percent.
        let fallback = clip
            .details
            .get("volume")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        track_auto(snapshot, &clip.id, "volume", fallback)
    }

    /// Keyframed playbackRate track; None = static.
    pub fn playback_rate_automation(
        snapshot: &ExportSnapshot,
        clip: &ner_protocol::snapshot::ExportClip,
    ) -> Option<crate::automation::ParamAutomation> {
        let fallback = clip
            .details
            .get("playbackRate")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        track_auto(snapshot, &clip.id, "playbackRate", fallback)
    }

    /// Effective playback rate combining static `timeRemap` percent and
    /// `playbackRate`. Mirrors the preview's `effectivePlaybackRate` in
    /// `player/items/video.tsx:742` and `audio.tsx:31`:
    /// `max(0.0625, (timeRemap/100) * playbackRate)`.
    pub fn effective_rate(clip: &ner_protocol::snapshot::ExportClip) -> f64 {
        let time_remap_pct = clip
            .details
            .get("timeRemap")
            .and_then(|v| v.as_f64())
            .unwrap_or(100.0);
        let playback_rate = clip
            .details
            .get("playbackRate")
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        ((time_remap_pct / 100.0) * playback_rate.max(0.0)).max(0.0625)
    }

    /// Whether the clip has a keyframed `timeRemap` track (any count).
    pub fn has_time_remap_track(
        snapshot: &ExportSnapshot,
        clip: &ner_protocol::snapshot::ExportClip,
    ) -> bool {
        snapshot
            .keyframes_by_clip
            .get(&clip.id)
            .map(|m| m.contains_key("timeRemap"))
            .unwrap_or(false)
    }

    /// Keyframed `timeRemap` track in percent; None = static.
    pub fn time_remap_automation(
        snapshot: &ExportSnapshot,
        clip: &ner_protocol::snapshot::ExportClip,
    ) -> Option<crate::automation::ParamAutomation> {
        let fallback = clip
            .details
            .get("timeRemap")
            .and_then(|v| v.as_f64())
            .unwrap_or(100.0);
        track_auto(snapshot, &clip.id, "timeRemap", fallback)
    }

    /// Apply the effective rate `(timeRemap/100) * playbackRate` to an
    /// interleaved buffer. `static_pr` / `static_tr_pct` are the clip's
    /// static values (defaults 1.0 / 100.0) — used when a track is absent.
    /// Per-block evaluation mirrors preview's per-frame
    /// `effectivePlaybackRate` (video.tsx:742).
    pub fn apply_effective_rate(
        data: &[f32],
        channels: u16,
        static_pr: f64,
        static_tr_pct: f64,
        rate_auto: Option<&crate::automation::ParamAutomation>,
        time_remap_auto: Option<&crate::automation::ParamAutomation>,
        sr: f64,
    ) -> Vec<f32> {
        let has_variable = rate_auto.is_some() || time_remap_auto.is_some();
        if !has_variable {
            let eff = ((static_tr_pct / 100.0) * static_pr.max(0.0)).max(0.0625);
            return apply_playback_rate(data, channels, eff, None, sr);
        }
        let ch = channels.max(1) as usize;
        let frames = data.len() / ch;
        if frames == 0 {
            return Vec::new();
        }
        let mut out: Vec<f32> = Vec::new();
        let mut src: f64 = 0.0;
        let block = 128usize;
        let mut f = 0usize;
        while f < frames && (src as usize) < frames.saturating_sub(1) {
            let t_ms = f as f64 / sr * 1000.0;
            let pr = rate_auto
                .map(|a| a.value_at(t_ms))
                .unwrap_or(static_pr)
                .max(0.01);
            let tr_pct = time_remap_auto
                .map(|a| a.value_at(t_ms))
                .unwrap_or(static_tr_pct);
            let rate = ((tr_pct / 100.0) * pr).max(0.0625);
            let end = (f + block).min(frames);
            for _frame in f..end {
                let i0 = src.floor() as usize;
                if i0 >= frames - 1 {
                    break;
                }
                let u = (src - i0 as f64) as f32;
                for c in 0..ch {
                    let a = data[i0 * ch + c];
                    let b = data[(i0 + 1) * ch + c];
                    out.push(a + (b - a) * u);
                }
                src += rate;
            }
            f = end;
        }
        out
    }

    /// Apply volume (static or keyframed). Keyframed values are percent
    /// (0..100) per the editor's UI units; static fallback is linear 0..1.
    pub fn apply_volume(
        l: Vec<f32>,
        r: Vec<f32>,
        static_volume: f64,
        auto: Option<&crate::automation::ParamAutomation>,
        sr: f64,
    ) -> (Vec<f32>, Vec<f32>) {
        let mut l = l;
        let mut r = r;
        match auto {
            None => {
                if (static_volume - 1.0).abs() > 1e-9 {
                    let g = if static_volume > 1.0 {
                        static_volume / 100.0
                    } else {
                        static_volume
                    };
                    let g = g as f32;
                    for v in l.iter_mut() {
                        *v *= g;
                    }
                    for v in r.iter_mut() {
                        *v *= g;
                    }
                }
            }
            Some(a) => {
                for (block_start, chunk) in l.chunks_mut(128).enumerate() {
                    let t_ms = (block_start * 128) as f64 / sr * 1000.0;
                    let v = a.value_at(t_ms);
                    let g = (if v > 1.0 { v / 100.0 } else { v }) as f32;
                    for s in chunk.iter_mut() {
                        *s *= g;
                    }
                }
                for (block_start, chunk) in r.chunks_mut(128).enumerate() {
                    let t_ms = (block_start * 128) as f64 / sr * 1000.0;
                    let v = a.value_at(t_ms);
                    let g = (if v > 1.0 { v / 100.0 } else { v }) as f32;
                    for s in chunk.iter_mut() {
                        *s *= g;
                    }
                }
            }
        }
        (l, r)
    }

    /// Apply playbackRate: constant rate via naive decimation/interpolation
    /// resample; keyframed rate via per-block variable-speed linear read.
    pub fn apply_playback_rate(
        data: &[f32],
        channels: u16,
        static_rate: f64,
        auto: Option<&crate::automation::ParamAutomation>,
        sr: f64,
    ) -> Vec<f32> {
        let ch = channels.max(1) as usize;
        let frames = data.len() / ch;
        if frames == 0 {
            return Vec::new();
        }
        let mut out: Vec<f32> = Vec::new();
        match auto {
            None => {
                if (static_rate - 1.0).abs() < 1e-9 {
                    return data.to_vec();
                }
                let out_frames = ((frames as f64) / static_rate).floor() as usize;
                out.reserve(out_frames * ch);
                for f in 0..out_frames {
                    let src = f as f64 * static_rate;
                    let i0 = src.floor() as usize;
                    let i1 = (i0 + 1).min(frames - 1);
                    let u = (src - i0 as f64) as f32;
                    for c in 0..ch {
                        let a = data[i0 * ch + c];
                        let b = data[i1 * ch + c];
                        out.push(a + (b - a) * u);
                    }
                }
            }
            Some(rate_track) => {
                // Per-block rate evaluation; walk the source read cursor.
                let mut src: f64 = 0.0;
                let block = 128usize;
                let mut f = 0usize;
                while f < frames && (src as usize) < frames.saturating_sub(1) {
                    let t_ms = f as f64 / sr * 1000.0;
                    let rate = rate_track.value_at(t_ms).max(0.01);
                    let end = (f + block).min(frames);
                    for _frame in f..end {
                        let i0 = src.floor() as usize;
                        if i0 >= frames - 1 {
                            break;
                        }
                        let u = (src - i0 as f64) as f32;
                        for c in 0..ch {
                            let a = data[i0 * ch + c];
                            let b = data[(i0 + 1) * ch + c];
                            out.push(a + (b - a) * u);
                        }
                        src += rate;
                    }
                    f = end;
                }
            }
        }
        out
    }
}

// ─── 5.15 Speech focus (biquad + compressor composite) ─────────────────────

pub struct SpeechFocus;
impl Stage for SpeechFocus {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = start as f64 / sr * 1000.0;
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

            let mut seg = StereoBuf {
                l: buf.l[start..end].to_vec(),
                r: buf.r[start..end].to_vec(),
            };
            let mut tmp = StereoBuf {
                l: seg.l.clone(),
                r: seg.r.clone(),
            };
            for i in 0..seg.len() {
                tmp.l[i] = lpf_l.tick(pr_l.tick(lm_l.tick(hpf_l.tick(seg.l[i]))));
                tmp.r[i] = lpf_r.tick(pr_r.tick(lm_r.tick(hpf_r.tick(seg.r[i]))));
            }
            comp.process(&mut tmp, sr, &c_auto);
            buf.l[start..end].copy_from_slice(&tmp.l);
            buf.r[start..end].copy_from_slice(&tmp.r);
            let _ = &mut seg;
        }
    }
}

// ─── 5.16 Saturation (waveshaper + tone, TS mirror) ────────────────────────

pub struct Saturation;
impl Stage for Saturation {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
        let mode = ps(&EMPTY, "mode", "soft-clip");
        let drive = (auto.value2("drive", 20.0) / 100.0) as f32;
        let bias = (auto.value2("bias", 0.0) / 100.0) as f32;
        let mix = (auto.value2("mixPct", 100.0) / 100.0) as f32;
        let out_gain = db_to_gain(auto.value2("outputGainDb", 0.0)) as f32;
        let tone_hz = auto.value2("toneHz", 12000.0);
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
        let mut tone = Biquad::new(BiquadType::LowPass, tone_hz, 0.7, 0.0, sr);
        for i in 0..buf.len() {
            let y = shape(buf.l[i]);
            let y2 = shape(buf.r[i]);
            buf.l[i] = (mix * tone.tick(y) + (1.0 - mix) * y) * out_gain;
            buf.r[i] = (mix * tone.tick(y2) + (1.0 - mix) * y2) * out_gain;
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
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation) {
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
                let t_ms = (f * hop) as f64 / sr * 1000.0;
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

pub struct Rack {
    /// Stages paired with their automation (index-aligned by construction)
    /// plus a diagnostic label (`"kind (effect id)"`) for hard-fail messages.
    pub stages: Vec<(Box<dyn Stage>, EffectAutomation, String)>,
}

impl Rack {
    pub fn latency_samples(&self, sr: f64) -> usize {
        self.stages
            .iter()
            .map(|(s, _, _)| s.latency_samples(sr))
            .sum()
    }
    pub fn tail_seconds(&self, sr: f64) -> f64 {
        self.stages
            .iter()
            .map(|(s, a, _)| s.tail_seconds(a))
            .fold(0.0f64, f64::max)
            .max(0.0)
            .max({
                // silence unused-sr lint when no stage uses it
                let _ = sr;
                0.0
            })
    }
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
    }
    /// Phase 1 hardening (reviewer contract): a stage that emits non-finite
    /// samples is FAULTY. The export FAILS LOUDLY (Err) instead of rendering
    /// poisoned audio — NaN latches downstream would otherwise produce
    /// permanently silent/corrupt files. Mirrors the preview's quarantine:
    /// preview keeps audio flowing with a UI banner; export produces NO FILE.
    pub fn process(&mut self, buf: &mut StereoBuf, sr: f64) -> Result<(), String> {
        for (idx, (stage, auto, label)) in self.stages.iter_mut().enumerate() {
            stage.process(buf, sr, auto);
            if buf.l.iter().any(|v| !v.is_finite()) || buf.r.iter().any(|v| !v.is_finite()) {
                return Err(format!(
                    "audio rack stage #{} ({label}) produced non-finite samples; \
                     export refused rather than rendering corrupt audio",
                    idx + 1
                ));
            }
        }
        Ok(())
    }
}

/// Build the processing rack for one clip. Effects run in clip order.
/// `auto_for` supplies the per-effect automation (from keyframesByClip).
/// Measurement-driven effects (normalize / loudness-normalize) read their
/// measured values from `__measuredPeakDb`/`__measuredLufs` params — the
/// caller injects them exactly like the TS host does.
///
/// HARD FAIL rule (contract §58 / reviewer lock): an effect kind with no
/// native implementation is an ERROR, never a silent skip — exporting
/// something different from what the user edited must be impossible.
/// (Preflight rejects non-whitelisted kinds earlier; this is the last line.)
pub fn build_rack(
    effects: &[ner_protocol::snapshot::Effect],
    clip_id: &str,
    auto_for: &dyn Fn(&ner_protocol::snapshot::Effect) -> EffectAutomation,
) -> Result<Rack, String> {
    let mut stages: Vec<(Box<dyn Stage>, EffectAutomation, String)> = Vec::new();

    for effect in effects {
        if !effect.enabled {
            continue;
        }
        let params = &effect.params;
        let auto = auto_for(effect);
        let label = format!("{} (effect {})", effect.kind, effect.id);
        let stage: Box<dyn Stage> = match effect.kind.as_str() {
            "amplify-gain" => {
                let linked = pb(params, "channelLink", true);
                Box::new(Gain { linked })
            }
            "normalize" => {
                let measured = pj(params, "__measuredPeakDb", -6.0);
                let target = pj(params, "targetPeakDb", -1.0);
                let max_boost = pj(params, "maxBoostDb", 24.0);
                let max_cut = pj(params, "maxCutDb", 36.0);
                let raw = target - measured;
                let g = db_to_gain(raw.clamp(-max_cut, max_boost));
                Box::new(StaticGain { gain: g })
            }
            "loudness-normalize" => {
                let measured = pj(params, "__measuredLufs", -18.0);
                Box::new(LoudnessNormalize {
                    measured_lufs: measured,
                })
            }
            "bass-treble" => Box::new(EqCascade {
                bands: vec![
                    eq_band(
                        BiquadType::LowShelf,
                        "bassFreq",
                        "bassGain",
                        120.0,
                        pj(params, "bassGain", 0.0),
                        0.707,
                    ),
                    eq_band(
                        BiquadType::HighShelf,
                        "trebleFreq",
                        "trebleGain",
                        8000.0,
                        pj(params, "trebleGain", 0.0),
                        0.707,
                    ),
                ],
            }),
            "parametric-eq" => {
                let mut bands: Vec<EqBand> = Vec::new();
                if pb(params, "hpfEnable", true) {
                    bands.push(EqBand {
                        ty: BiquadType::HighPass,
                        param_freq: "hpfFreq".into(),
                        param_gain: String::new(),
                        param_q: "hpfQ".into(),
                        default_freq: pj(params, "hpfFreq", 80.0),
                        default_gain: 0.0,
                        default_q: pj(params, "hpfQ", 0.7),
                        gain_is_db_param: false,
                        filter: Biquad::new(
                            BiquadType::HighPass,
                            pj(params, "hpfFreq", 80.0),
                            pj(params, "hpfQ", 0.7),
                            0.0,
                            48000.0,
                        ),
                    });
                }
                for (prefix, default_freq) in [
                    ("lowShelf", 120.0),
                    ("band1", 500.0),
                    ("band2", 1500.0),
                    ("band3", 4000.0),
                    ("band4", 9000.0),
                    ("highShelf", 12000.0),
                ] {
                    if !pb(params, &format!("{prefix}Enable"), false) {
                        continue;
                    }
                    let ty = match ps(params, &format!("{prefix}Type"), "peaking").as_str() {
                        "lowshelf" => BiquadType::LowShelf,
                        "highshelf" => BiquadType::HighShelf,
                        "notch" => BiquadType::Notch,
                        "bandpass" => BiquadType::BandPass,
                        "lowpass" => BiquadType::LowPass,
                        _ => BiquadType::Peaking,
                    };
                    let f0 = pj(params, &format!("{prefix}Freq"), default_freq);
                    let g0 = pj(params, &format!("{prefix}Gain"), 0.0);
                    let q0 = pj(params, &format!("{prefix}Q"), 1.0);
                    bands.push(EqBand {
                        ty,
                        param_freq: format!("{prefix}Freq"),
                        param_gain: format!("{prefix}Gain"),
                        param_q: format!("{prefix}Q"),
                        default_freq: f0,
                        default_gain: g0,
                        default_q: q0,
                        gain_is_db_param: true,
                        filter: Biquad::new(ty, f0, q0, g0, 48000.0),
                    });
                }
                if bands.is_empty() {
                    // No enabled bands — the effect is a no-op; skip the stage.
                    continue;
                }
                Box::new(EqCascade { bands })
            }
            "compressor" => Box::new(Compressor::new()),
            "limiter" => Box::new(Limiter::new(pj(params, "lookaheadMs", 5.0), 48000.0)),
            "noise-gate" => Box::new(GateExpander {
                mode: GateMode::Gate,
                gain: 0.0,
                env: 0.0,
                open: false,
                hold_frames: 0,
            }),
            "expander" | "gate-expander" => {
                let mode = if effect.kind == "expander" || ps(params, "mode", "gate") == "expander"
                {
                    GateMode::Expander
                } else {
                    GateMode::Gate
                };
                Box::new(GateExpander {
                    mode,
                    gain: 1.0,
                    env: 0.0,
                    open: false,
                    hold_frames: 0,
                })
            }
            "de-esser" => Box::new(DeEsser {
                det_l: Biquad::new(
                    BiquadType::HighPass,
                    pj(params, "freqHz", 6500.0),
                    1.0,
                    0.0,
                    48000.0,
                ),
                det_r: Biquad::new(
                    BiquadType::HighPass,
                    pj(params, "freqHz", 6500.0),
                    1.0,
                    0.0,
                    48000.0,
                ),
                env: 0.0,
                gr: 1.0,
                last_freq: f64::NAN,
            }),
            "de-hum" => {
                let base = ps(params, "baseFreq", "60").parse::<f64>().unwrap_or(60.0);
                let harmonics = pj(params, "harmonics", 4.0) as usize;
                let q = pj(params, "notchQ", 18.0);
                let notches = (1..=harmonics)
                    .map(|h| base * h as f64)
                    .take_while(|f| *f <= 18000.0)
                    .map(|f| Biquad::new(BiquadType::Notch, f, q, 0.0, 48000.0))
                    .collect();
                Box::new(DeHum { notches })
            }
            "noise-reduction" => Box::new(NoiseReduction),
            "pitch-shift" => Box::new(PitchShift),
            "de-click" => Box::new(DeClick {
                max_click_ms: pj(params, "maxClickMs", 5.0),
            }),
            "delay" => Box::new(Delay {
                ping_pong: pb(params, "pingPong", false),
            }),
            "reverb" => Box::new(Reverb {
                room_size: ps(params, "roomSize", "room"),
            }),
            "stereo-tools" => Box::new(StereoTools),
            "speech-focus" => Box::new(SpeechFocus),
            "audio-saturation" => Box::new(Saturation),
            other => {
                // Hard fail (contract): no native implementation → no export.
                return Err(format!(
                    "audio effect '{}' has no native implementation (clip {}); \
                     export refused rather than silently dropping the effect",
                    other, clip_id
                ));
            }
        };
        stages.push((stage, auto, label));
    }

    Ok(Rack { stages })
}

#[allow(clippy::too_many_arguments)]
fn eq_band(
    ty: BiquadType,
    freq_param: &str,
    gain_param: &str,
    default_freq: f64,
    default_gain: f64,
    default_q: f64,
) -> EqBand {
    EqBand {
        ty,
        param_freq: freq_param.to_string(),
        param_gain: gain_param.to_string(),
        param_q: String::new(),
        default_freq,
        default_gain,
        default_q,
        gain_is_db_param: false,
        filter: Biquad::new(ty, default_freq, default_q, default_gain, 48000.0),
    }
}
