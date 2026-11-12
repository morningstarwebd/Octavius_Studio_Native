//! Filmcraft `SimpleEq` (eq.rs): Low shelf → Mid peak → High shelf + output gain.
//! Adopted 2026-11-12. Param keys match the Filmcraft wire format verbatim.

use std::collections::HashMap;

use serde_json::Value;

use crate::dsp::{db_to_gain, rbj_coeffs};
use crate::rack::dynamics::EqBand;
use crate::rack::types::{EffectAutomation, Stage, StereoBuf, BLOCK};

pub struct SimpleEq {
    bands: Vec<EqBand>,
}

impl SimpleEq {
    pub fn new(_sr: f64, params: &HashMap<String, Value>) -> Self {
        let get = |k: &str, fb: f64| params.get(k).and_then(|v| v.as_f64()).unwrap_or(fb);
        let q1 = std::f64::consts::FRAC_1_SQRT_2;
        let mk = |ty, freq_param: &str, gain_param: &str, q_param: &str, df, dg, dq| EqBand {
            ty,
            param_freq: freq_param.into(),
            param_gain: gain_param.into(),
            param_q: q_param.into(),
            default_freq: df,
            default_gain: dg,
            default_q: dq,
            gain_is_db_param: true,
            filter_l: crate::dsp::Biquad::new(ty, df, dq, dg, 48000.0),
            filter_r: crate::dsp::Biquad::new(ty, df, dq, dg, 48000.0),
        };
        let low_f = get("low_freq", 200.0);
        let low_g = get("low", 0.0);
        let mid_f = get("mid_freq", 1000.0);
        let mid_g = get("mid", 0.0);
        let mid_q = get("mid_q", 0.7);
        let high_f = get("high_freq", 5000.0);
        let high_g = get("high", 0.0);
        Self {
            bands: vec![
                mk(crate::dsp::BiquadType::LowShelf, "low_freq", "low", "", low_f, low_g, q1),
                mk(crate::dsp::BiquadType::Peaking, "mid_freq", "mid", "mid_q", mid_f, mid_g, mid_q),
                mk(crate::dsp::BiquadType::HighShelf, "high_freq", "high", "", high_f, high_g, q1),
            ],
        }
    }
}

impl Stage for SimpleEq {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.5 * sr) as u64
    }

    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            for band in self.bands.iter_mut() {
                let f = auto.value_freq(&band.param_freq, t_ms, band.default_freq);
                let g = auto.value(&band.param_gain, t_ms, band.default_gain);
                let q = if band.param_q.is_empty() {
                    band.default_q
                } else {
                    auto.value(&band.param_q, t_ms, band.default_q)
                };
                let coeffs = rbj_coeffs(band.ty, f, q, g, sr);
                band.filter_l.set_coeffs(coeffs);
                band.filter_r.set_coeffs(coeffs);
            }
            for i in start..end {
                let mut s = buf.l[i];
                let mut s2 = buf.r[i];
                for band in self.bands.iter_mut() {
                    s = band.filter_l.tick(s);
                    s2 = band.filter_r.tick(s2);
                }
                buf.l[i] = s;
                buf.r[i] = s2;
            }
            let out_db = auto.value2("output", 0.0);
            if out_db != 0.0 {
                let g = db_to_gain(out_db) as f32;
                for i in start..end {
                    buf.l[i] *= g;
                    buf.r[i] *= g;
                }
            }
        }
    }
}
