//! Filmcraft `Distortion` (special.rs): waveshaping distortion with curve
//! select, asymmetry bias (DC-blocked), tone low-pass, output and dry/wet.
//! Adopted 2026-11-12. Param keys match the Filmcraft wire format verbatim
//! (`curve`/`symmetry` — separate from the VIDEO effect's params).

use crate::dsp::db_to_gain;
use crate::rack::adopted::{DcBlock, OnePole};
use crate::rack::types::{EffectAutomation, Stage, StereoBuf, BLOCK};

/// Memoryless transfer curves (unity small-signal slope). Arc index = curve.
#[inline]
fn shape(kind: usize, v: f32) -> f32 {
    match kind {
        0 => v.tanh(),
        1 => v.clamp(-1.0, 1.0),
        2 => {
            if v >= 0.0 {
                v.tanh()
            } else {
                (1.6 * v).tanh() / 1.6
            }
        }
        _ => v.sin(),
    }
}

pub struct Distortion {
    dc: [DcBlock; 2],
    lp: [OnePole; 2],
}

impl Distortion {
    pub fn new(_sr: f64, _params: &std::collections::HashMap<String, serde_json::Value>) -> Self {
        Self { dc: [DcBlock::default(); 2], lp: [OnePole::default(); 2] }
    }
}

impl Stage for Distortion {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            // Block-constant decisions (all curves/toggles are static per block).
            let kind = auto.value2("curve", 0.0).round().clamp(0.0, 3.0) as usize;
            let tone = auto.value("tone", t_ms, 20000.0) as f32;
            let a = OnePole::alpha(tone, sr as f32);
            let r = DcBlock::r(sr as f32);
            let drive = db_to_gain(auto.value("drive", t_ms, 12.0)) as f32;
            let bias = 0.5 * (auto.value("symmetry", t_ms, 0.0) / 100.0) as f32;
            let output = db_to_gain(auto.value("output", t_ms, 0.0)) as f32;
            let mix = (auto.value("mix", t_ms, 100.0) / 100.0) as f32;
            for i in start..end {
                let x = buf.l[i];
                let y_raw = shape(kind, drive * x + bias) - shape(kind, bias);
                let mut y = self.dc[0].tick(r, y_raw);
                if tone < 19999.0 {
                    y = self.lp[0].lp(a, y);
                }
                buf.l[i] = x + mix * (y * output - x);

                let x = buf.r[i];
                let y_raw = shape(kind, drive * x + bias) - shape(kind, bias);
                let mut y = self.dc[1].tick(r, y_raw);
                if tone < 19999.0 {
                    y = self.lp[1].lp(a, y);
                }
                buf.r[i] = x + mix * (y * output - x);
            }
        }
    }
}
