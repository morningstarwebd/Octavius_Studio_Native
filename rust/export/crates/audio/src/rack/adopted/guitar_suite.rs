//! Filmcraft `GuitarSuite` (special.rs): guitar chain — compressor → distortion
//! → amplifier/cabinet voicing → filter → mix → output.
//! Adopted 2026-11-12. Param keys (`compressor`, `distortion`, `dist_type`,
//! `amp`, `filter`, `filter_freq`, `filter_res`, `mix`, `output`) match the
//! Filmcraft wire format verbatim.

use std::collections::HashMap;

use serde_json::Value;

use crate::dsp::{Biquad, BiquadType, db_to_gain, rbj_coeffs};
use crate::rack::adopted::{DcBlock, coef, lin_db};
use crate::rack::types::{EffectAutomation, Stage, StereoBuf, BLOCK};

fn cab_design(amp: usize, sr: f64) -> [crate::dsp::BiquadCoeffs; 4] {
    let d = |ty, f, q, g| rbj_coeffs(ty, f as f64, q as f64, g as f64, sr);
    let identity = d(BiquadType::Peaking, 1000.0, 1.0, 0.0);
    match amp {
        1 => [d(BiquadType::HighPass, 70.0, 0.7, 0.0), d(BiquadType::Peaking, 400.0, 0.8, -2.0), d(BiquadType::Peaking, 2500.0, 1.0, 3.0), d(BiquadType::LowPass, 6000.0, 0.8, 0.0)],
        2 => [d(BiquadType::HighPass, 90.0, 0.7, 0.0), d(BiquadType::Peaking, 800.0, 0.7, 4.0), d(BiquadType::Peaking, 3000.0, 1.2, 2.0), d(BiquadType::LowPass, 4500.0, 0.9, 0.0)],
        3 => [d(BiquadType::HighPass, 60.0, 0.7, 0.0), d(BiquadType::LowShelf, 200.0, 0.7, 3.0), d(BiquadType::Peaking, 1200.0, 0.8, 2.0), d(BiquadType::LowPass, 4000.0, 0.7, 0.0)],
        4 => [d(BiquadType::HighPass, 100.0, 0.8, 0.0), d(BiquadType::Peaking, 500.0, 1.0, -5.0), d(BiquadType::Peaking, 2000.0, 0.8, 5.0), d(BiquadType::LowPass, 5000.0, 1.0, 0.0)],
        _ => [identity, identity, identity, identity],
    }
}

pub struct GuitarSuite {
    cab: [Biquad; 8], // 4 cab biquads × 2 channels
    filt: [Biquad; 2],
    filt_type: Option<BiquadType>,
    dc: [DcBlock; 2],
    env: f32,
    last_amp: usize,
    last_filter: usize,
    last_filter_freq: f64,
    last_filter_res: f64,
}

impl GuitarSuite {
    pub fn new(_sr: f64, _params: &HashMap<String, Value>) -> Self {
        let mk = |c: &crate::dsp::BiquadCoeffs| Biquad::from_coeffs(*c);
        let cab0 = cab_design(1, 48000.0);
        Self {
            cab: [mk(&cab0[0]), mk(&cab0[1]), mk(&cab0[2]), mk(&cab0[3]), mk(&cab0[0]), mk(&cab0[1]), mk(&cab0[2]), mk(&cab0[3])],
            filt: [Biquad::from_coeffs(cab0[0]), Biquad::from_coeffs(cab0[0])],
            filt_type: None,
            dc: [DcBlock::default(); 2],
            env: 0.0,
            last_amp: 1,
            last_filter: 0,
            last_filter_freq: 2000.0,
            last_filter_res: 20.0,
        }
    }

    fn redesign(&mut self, amp: usize, filter: usize, filter_freq: f64, filter_res: f64, sr: f64) {
        let cab = cab_design(amp, sr);
        for k in 0..4 {
            self.cab[k].set_coeffs(cab[k]);
            self.cab[4 + k].set_coeffs(cab[k]);
        }
        self.last_amp = amp;
        match filter {
            1 | 2 | 3 => {
                let q = 0.5 + 7.5 * filter_res / 100.0;
                let ty = if filter == 1 { BiquadType::LowPass } else if filter == 2 { BiquadType::HighPass } else { BiquadType::BandPass };
                let c = rbj_coeffs(ty, filter_freq, q, 0.0, sr);
                self.filt[0].set_coeffs(c);
                self.filt[1].set_coeffs(c);
                self.filt_type = Some(ty);
            }
            _ => self.filt_type = None,
        }
        self.last_filter = filter;
        self.last_filter_freq = filter_freq;
        self.last_filter_res = filter_res;
    }
}

impl Stage for GuitarSuite {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.5 * sr) as u64
    }

    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let _ = origin_frames;
        for start in (0..buf.len()).step_by(BLOCK) {
            let end = (start + BLOCK).min(buf.len());
            let comp = (auto.value2("compressor", 30.0) / 100.0) as f32;
            let (thr, ratio) = (-6.0 - 30.0 * comp, 1.0 + 7.0 * comp);
            let att = coef(5.0, sr as f32);
            let rel = coef(120.0, sr as f32);
            let kind = match auto.value2("dist_type", 0.0).round().clamp(0.0, 2.0) as usize {
                0 => 0,
                1 => 1,
                _ => 2,
            };
            let amp = auto.value2("amp", 1.0).round().clamp(0.0, 4.0) as usize;
            let filter = auto.value2("filter", 0.0).round().clamp(0.0, 3.0) as usize;
            let filter_freq = auto.value2("filter_freq", 2000.0);
            let filter_res = auto.value2("filter_res", 20.0);
            if amp != self.last_amp
                || filter != self.last_filter
                || (filter_freq - self.last_filter_freq).abs() > 1e-6
                || (filter_res - self.last_filter_res).abs() > 1e-6
            {
                self.redesign(amp, filter, filter_freq, filter_res, sr);
            }
            let mix = (auto.value2("mix", 100.0) / 100.0) as f32;
            let out_g = db_to_gain(auto.value2("output", 0.0)) as f32;
            let drive = db_to_gain(36.0 * auto.value2("distortion", 40.0) / 100.0) as f32;
            let comp_out = 1.0 / drive.sqrt();
            let r = DcBlock::r(sr as f32);

            for i in start..end {
                let peak = buf.l[i].abs().max(buf.r[i].abs());
                let level = lin_db(peak);
                let target = if comp > 0.0 && level > thr { (thr + (level - thr) / ratio) - level } else { 0.0 };
                let c = if target < self.env { att } else { rel };
                self.env = c * self.env + (1.0 - c) * target;
                if self.env.abs() < 1e-7 {
                    self.env = 0.0;
                }
                let gain = db_to_gain(self.env as f64) as f32;

                for ch in 0..2 {
                    let x = if ch == 0 { buf.l[i] } else { buf.r[i] };
                    let v = x * gain * drive;
                    let mut y = match kind {
                        0 => v.tanh(),
                        1 => v.clamp(-1.0, 1.0),
                        _ => (v + 0.3).tanh() - 0.3f32.tanh() + 0.5 * (2.0 * v).tanh(),
                    } * comp_out;
                    y = self.dc[ch].tick(r, y);
                    let base = ch * 4;
                    let mut yd = y as f64;
                    for k in 0..4 {
                        yd = self.cab[base + k].tick(yd as f32) as f64;
                    }
                    if self.filt_type.is_some() {
                        yd = self.filt[ch].tick(yd as f32) as f64;
                    }
                    let y = yd as f32 * out_g;
                    if ch == 0 {
                        buf.l[i] = x + mix * (y - x);
                    } else {
                        buf.r[i] = x + mix * (y - x);
                    }
                }
            }
        }
    }
}
