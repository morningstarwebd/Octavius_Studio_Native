//! Filmcraft `Mastering` (special.rs): mastering chain —
//! 3-band EQ → optional reverb send → exciter → widener → loudness maximiser
//! → output gain. Transparent at defaults.
//! Adopted 2026-11-12. The embedded reverb is OUR IR convolver (Filmcraft
//! wraps its own FDN; structure preserved, backend swapped to the engine's
//! Reverb). Param keys match the Filmcraft wire format verbatim.

use std::collections::HashMap;

use serde_json::Value;

use crate::dsp::{Biquad, BiquadType, db_to_gain, rbj_coeffs};
use crate::rack::adopted::{OnePole, coef, lin_db, soft_clip};
use crate::rack::reverb_live::ReverbLive;
use crate::rack::types::{EffectAutomation, ParamAutomation, Stage, StereoBuf, BLOCK};

fn late_auto(decay: f64, damping: f64) -> EffectAutomation {
    let mk = |v: f64| ParamAutomation::constant(v);
    EffectAutomation {
        params: [
            ("decaySec".to_string(), mk(decay)),
            ("damping".to_string(), mk(damping)),
            ("wetPct".to_string(), mk(100.0)),
            ("dryPct".to_string(), mk(0.0)),
        ]
        .into_iter()
        .collect(),
    }
}

pub struct Mastering {
    eq: [crate::dsp::BiquadCoeffs; 3],
    st: [Biquad; 6], // 3 sections × 2 channels
    reverb: ReverbLive,
    inner_auto: EffectAutomation,
    hp: [OnePole; 2],
    lim_env: f32,
}

impl Mastering {
    pub fn new(sr: f64, _params: &HashMap<String, Value>) -> Self {
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let eq = [
            rbj_coeffs(BiquadType::LowShelf, 100.0, q, 0.0, sr),
            rbj_coeffs(BiquadType::Peaking, 1000.0, 1.0, 0.0, sr),
            rbj_coeffs(BiquadType::HighShelf, 8000.0, q, 0.0, sr),
        ];
        let mk = |c: &crate::dsp::BiquadCoeffs| Biquad::from_coeffs(*c);
        Self {
            eq,
            st: [mk(&eq[0]), mk(&eq[1]), mk(&eq[2]), mk(&eq[0]), mk(&eq[1]), mk(&eq[2])],
            reverb: ReverbLive::new("chamber"),
            inner_auto: late_auto(1.4, 40.0),
            hp: [OnePole::default(); 2],
            lim_env: 0.0,
        }
    }
}

impl Stage for Mastering {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (sr * 1.6) as u64
    }

    fn latency_samples(&self, sr: f64) -> usize {
        self.reverb.latency_samples(sr)
    }

    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        1.4
    }

    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let _ = origin_frames;
        for start in (0..buf.len()).step_by(BLOCK) {
            let end = (start + BLOCK).min(buf.len());
            // Block-constant parameters (all static controls — matches Filmcraft's smoothing).
            let q = std::f64::consts::FRAC_1_SQRT_2;
            let eq = [
                rbj_coeffs(BiquadType::LowShelf, 100.0, q, auto.value2("eq_low", 0.0), sr),
                rbj_coeffs(BiquadType::Peaking, auto.value2("eq_mid_freq", 1000.0), 1.0, auto.value2("eq_mid", 0.0), sr),
                rbj_coeffs(BiquadType::HighShelf, 8000.0, q, auto.value2("eq_high", 0.0), sr),
            ];
            self.eq = eq;
            for k in 0..3 {
                self.st[k].set_coeffs(eq[k]);
                self.st[3 + k].set_coeffs(eq[k]);
            }
            let use_rev = auto.value2("reverb", 0.0) > 0.0;
            let rev_amt = 0.4 * auto.value2("reverb", 0.0) as f32 / 100.0;
            let exc = 0.6 * auto.value2("exciter", 0.0) as f32 / 100.0;
            let mode = auto.value2("exciter_mode", 1.0).round().clamp(0.0, 2.0) as usize;
            let ahp = OnePole::alpha(3000.0, sr as f32);
            let width = (auto.value2("widener", 100.0) / 100.0) as f32;
            let loud = auto.value2("loudness", 0.0) > 0.0;
            let boost = db_to_gain(12.0 * auto.value2("loudness", 0.0) / 100.0) as f32;
            let ceiling = db_to_gain(-0.3) as f32;
            let rel = coef(60.0, sr as f32);
            let out_g = db_to_gain(auto.value2("output", 0.0)) as f32;

            // EQ in place, then capture a pre-exciter copy for the reverb send.
            let mut dry = StereoBuf { l: Vec::with_capacity(end - start), r: Vec::with_capacity(end - start) };
            for ch in 0..2 {
                let st = &mut self.st[ch * 3..ch * 3 + 3];
                let src = if ch == 0 { &mut buf.l } else { &mut buf.r };
                for i in start..end {
                    let mut y = src[i] as f64;
                    for k in 0..3 {
                        y = st[k].tick(y as f32) as f64;
                    }
                    let y = y as f32;
                    src[i] = y;
                    if ch == 0 {
                        dry.l.push(y);
                    } else {
                        dry.r.push(y);
                    }
                }
            }
            if use_rev {
                self.reverb.process(&mut dry, sr, &self.inner_auto, 0);
            }

            for i in start..end {
                let j = i - start;
                let mut y = [0.0f32; 2];
                for ch in 0..2 {
                    let mut v = if ch == 0 { buf.l[i] } else { buf.r[i] };
                    if use_rev {
                        v += rev_amt * if ch == 0 { dry.l[j] } else { dry.r[j] };
                    }
                    if exc > 0.0 {
                        let h = self.hp[ch].hp(ahp, v);
                        let s = match mode {
                            0 => (3.0 * h).clamp(-1.0, 1.0) / 3.0,
                            1 => (3.0 * h).tanh() / 3.0,
                            _ => ((3.0 * h + 0.2).tanh() - 0.2f32.tanh()) / 3.0,
                        };
                        v += exc * (s - h * 0.5) * 2.0;
                    }
                    y[ch] = v;
                }
                let (m, s) = (0.5 * (y[0] + y[1]), 0.5 * (y[0] - y[1]) * width);
                y = [m + s, m - s];
                if loud {
                    for v in y.iter_mut() {
                        *v *= boost;
                    }
                    let peak = y[0].abs().max(y[1].abs());
                    let target = (lin_db(ceiling) - lin_db(peak)).min(0.0);
                    if target < self.lim_env {
                        self.lim_env = target;
                    } else {
                        self.lim_env = rel * self.lim_env + (1.0 - rel) * target;
                    }
                    let g = db_to_gain(self.lim_env as f64) as f32;
                    for v in y.iter_mut() {
                        *v = soft_clip(*v * g, ceiling);
                    }
                }
                buf.l[i] = y[0] * out_g;
                buf.r[i] = y[1] * out_g;
            }
        }
    }
}
