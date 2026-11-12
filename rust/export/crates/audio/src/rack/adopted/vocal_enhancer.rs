//! Filmcraft `VocalEnhancer` (special.rs): fixed voicings — Male / Female
//! (rumble cut, de-mud, presence & air, gentle 2:1 compression) or Music
//! (carves the vocal presence range so a voice sits on top).
//! Adopted 2026-11-12. Param key (`mode`) matches the Filmcraft wire format.

use std::collections::HashMap;

use serde_json::Value;

use crate::dsp::{Biquad, BiquadType, db_to_gain, rbj_coeffs};
use crate::rack::adopted::coef;
use crate::rack::types::{EffectAutomation, Stage, StereoBuf};

fn design(mode: usize, sr: f64) -> [crate::dsp::BiquadCoeffs; 4] {
    let d = |ty, f, q, g| rbj_coeffs(ty, f as f64, q as f64, g as f64, sr);
    match mode {
        1 => [
            d(BiquadType::HighPass, 120.0, 0.707, 0.0),
            d(BiquadType::Peaking, 400.0, 1.0, -2.0),
            d(BiquadType::Peaking, 5000.0, 1.0, 3.0),
            d(BiquadType::HighShelf, 10000.0, 0.707, 2.0),
        ],
        2 => [
            d(BiquadType::HighPass, 40.0, 0.707, 0.0),
            d(BiquadType::Peaking, 1500.0, 0.7, -4.0),
            d(BiquadType::Peaking, 3500.0, 1.0, -2.0),
            // Music mode has no shelf section — a flat peaking stands in.
            d(BiquadType::Peaking, 8000.0, 0.707, 0.0),
        ],
        _ => [
            d(BiquadType::HighPass, 80.0, 0.707, 0.0),
            d(BiquadType::Peaking, 250.0, 1.0, -3.0),
            d(BiquadType::Peaking, 3000.0, 1.0, 3.0),
            d(BiquadType::HighShelf, 10000.0, 0.707, 1.5),
        ],
    }
}

pub struct VocalEnhancer {
    st: [Biquad; 8], // 4 sections × 2 channels (L, R)
    eq: [crate::dsp::BiquadCoeffs; 4],
    current_mode: usize,
    env: f32,
}

impl VocalEnhancer {
    pub fn new(sr: f64, params: &HashMap<String, Value>) -> Self {
        let mode = params
            .get("mode")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 2.0) as usize;
        let eq = design(mode, sr);
        let mk = |c: &crate::dsp::BiquadCoeffs| Biquad::from_coeffs(*c);
        Self {
            st: [mk(&eq[0]), mk(&eq[1]), mk(&eq[2]), mk(&eq[3]), mk(&eq[0]), mk(&eq[1]), mk(&eq[2]), mk(&eq[3])],
            eq,
            current_mode: mode,
            env: 0.0,
        }
    }
}

impl Stage for VocalEnhancer {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.5 * sr) as u64
    }

    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, _origin_frames: u64) {
        // Mode is a static toggle per block — re-derive only when it changes.
        let mode = auto.value2("mode", self.current_mode as f64).round().clamp(0.0, 2.0) as usize;
        if mode != self.current_mode {
            self.eq = design(mode, sr);
            self.current_mode = mode;
            for k in 0..4 {
                self.st[k].set_coeffs(self.eq[k]);
                self.st[4 + k].set_coeffs(self.eq[k]);
            }
        }
        let (att, rel) = (coef(5.0, sr as f32), coef(150.0, sr as f32));
        let voice = mode < 2;
        for i in 0..buf.len() {
            for ch in 0..2 {
                let sample = if ch == 0 { buf.l[i] } else { buf.r[i] };
                let mut y = sample as f64;
                for k in 0..4 {
                    y = self.st[ch * 4 + k].tick(y as f32) as f64;
                }
                if ch == 0 {
                    buf.l[i] = y as f32;
                } else {
                    buf.r[i] = y as f32;
                }
            }
            if voice {
                let peak = buf.l[i].abs().max(buf.r[i].abs());
                let level = 20.0 * (peak.max(1e-10) as f64).log10() as f32;
                let target = if level > -18.0 { (-18.0 + (level + 18.0) / 2.0) - level } else { 0.0 };
                let c = if target < self.env { att } else { rel };
                self.env = c * self.env + (1.0 - c) * target;
                if self.env.abs() < 1e-7 {
                    self.env = 0.0;
                }
                let g = db_to_gain(self.env as f64) as f32;
                buf.l[i] *= g;
                buf.r[i] *= g;
            }
        }
    }
}
