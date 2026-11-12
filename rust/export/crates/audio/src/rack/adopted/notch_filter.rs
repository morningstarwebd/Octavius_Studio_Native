//! Filmcraft `NotchFilter` (filters.rs): up to six narrow cut biquads.
//! Adopted 2026-11-12. `width` selects the shared Q (Narrow 8 / Very Narrow 20 /
//! Super Narrow 50); each band enables individually via `n{1..6}_on` toggles.
//! Param keys match the Filmcraft wire format verbatim.

use std::collections::HashMap;

use serde_json::Value;

use crate::dsp::{Biquad, BiquadType, rbj_coeffs};
use crate::rack::types::{EffectAutomation, Stage, StereoBuf, BLOCK};

const NOTCH_IDS: [(&str, &str, &str); 6] = [
    ("n1_on", "n1_freq", "n1_gain"),
    ("n2_on", "n2_freq", "n2_gain"),
    ("n3_on", "n3_freq", "n3_gain"),
    ("n4_on", "n4_freq", "n4_gain"),
    ("n5_on", "n5_freq", "n5_gain"),
    ("n6_on", "n6_freq", "n6_gain"),
];
const NOTCH_Q: [f64; 3] = [8.0, 20.0, 50.0];
const DEFAULT_FREQ: [f64; 6] = [60.0, 120.0, 180.0, 240.0, 300.0, 360.0];

pub struct NotchFilter {
    bands: [Biquad; 6],
    bands_r: [Biquad; 6],
    width: usize,
}

impl NotchFilter {
    pub fn new(_sr: f64, params: &HashMap<String, Value>) -> Self {
        let width = params
            .get("width")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
            .round()
            .clamp(0.0, 2.0) as usize;
        Self {
            bands: std::array::from_fn(|i| Biquad::new(BiquadType::Peaking, DEFAULT_FREQ[i], NOTCH_Q[width], 0.0, 48000.0)),
            bands_r: std::array::from_fn(|i| Biquad::new(BiquadType::Peaking, DEFAULT_FREQ[i], NOTCH_Q[width], 0.0, 48000.0)),
            width,
        }
    }
}

impl Stage for NotchFilter {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (0.5 * sr) as u64
    }

    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let width = auto.value2("width", self.width as f64).round().clamp(0.0, 2.0) as usize;
        let q = NOTCH_Q[width];
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            // Enable mask is a block-constant decision (toggles never animate).
            let mut enabled = [false; 6];
            for (i, (on_key, freq_key, gain_key)) in NOTCH_IDS.iter().enumerate() {
                if auto.bool(on_key, false) {
                    enabled[i] = true;
                    let f = auto.value_freq(freq_key, t_ms, DEFAULT_FREQ[i]);
                    let g = auto.value(gain_key, t_ms, -30.0);
                    let coeffs = rbj_coeffs(BiquadType::Peaking, f, q, g, sr);
                    self.bands[i].set_coeffs(coeffs);
                    self.bands_r[i].set_coeffs(coeffs);
                }
            }
            for i in start..end {
                let mut s = buf.l[i];
                let mut s2 = buf.r[i];
                for band in 0..6 {
                    if !enabled[band] {
                        continue;
                    }
                    s = self.bands[band].tick(s);
                    s2 = self.bands_r[band].tick(s2);
                }
                buf.l[i] = s;
                buf.r[i] = s2;
            }
        }
    }
}
