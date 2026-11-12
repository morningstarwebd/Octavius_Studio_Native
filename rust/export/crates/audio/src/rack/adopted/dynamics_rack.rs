//! Filmcraft `DynamicsRack` (multiband.rs): Premiere-style Dynamics —
//! Auto Gate, Expander, Compressor, Limiter sections in series (stereo-linked
//! peak detection), plus soft clip and output gain.
//! Adopted 2026-11-12. Param keys match the Filmcraft wire format verbatim.

use crate::dsp::db_to_gain;
use crate::rack::adopted::{coef, compressor_curve, expander_curve, lin_db, smooth, soft_clip};
use crate::rack::types::{EffectAutomation, Stage, StereoBuf, BLOCK};

/// Attenuation of a closed gate (dB).
const GATE_RANGE: f32 = 80.0;
/// Most expander attenuation (dB).
const EXP_RANGE: f32 = 60.0;

pub struct DynamicsRack {
    gate_env: f32,
    gate_hold: u32,
    exp_env: f32,
    comp_env: f32,
    lim_env: f32,
}

impl DynamicsRack {
    pub fn new(_sr: f64, _params: &std::collections::HashMap<String, serde_json::Value>) -> Self {
        Self { gate_env: 0.0, gate_hold: 0, exp_env: 0.0, comp_env: 0.0, lim_env: 0.0 }
    }

    fn makeup_db(auto: &EffectAutomation) -> f64 {
        if !auto.bool("comp_on", true) {
            return 0.0;
        }
        let mut auto_makeup = 0.0;
        if auto.bool("comp_auto", false) {
            let (t, r) = (auto.value2("comp_threshold", -20.0), auto.value2("comp_ratio", 2.0));
            auto_makeup = -0.5 * t * (1.0 - 1.0 / r.max(1.0001));
        }
        auto.value2("comp_makeup", 0.0) + auto_makeup
    }
}

impl Stage for DynamicsRack {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let _ = origin_frames;
        let sr_f = sr as f32;
        for start in (0..buf.len()).step_by(BLOCK) {
            let end = (start + BLOCK).min(buf.len());
            // Block-constant reads (sections toggle rarely; lanes are block-rate).
            let (gate_on, gt) = (auto.bool("gate_on", false), auto.value2("gate_threshold", -50.0) as f32);
            let (exp_on, et, er) = (auto.bool("exp_on", false), auto.value2("exp_threshold", -60.0) as f32, auto.value2("exp_ratio", 2.0) as f32);
            let (comp_on, ct, cr) = (auto.bool("comp_on", true), auto.value2("comp_threshold", -20.0) as f32, auto.value2("comp_ratio", 2.0) as f32);
            let (lim_on, lt) = (auto.bool("lim_on", false), auto.value2("lim_threshold", -1.0) as f32);
            let clip = auto.bool("soft_clip", false);
            let ceiling = db_to_gain(lt as f64) as f32;
            let out_db = auto.value2("output", 0.0) + Self::makeup_db(auto);
            let out_g = db_to_gain(out_db) as f32;
            let c_gate = [coef(auto.value2("gate_attack", 2.0) as f32, sr_f), coef(auto.value2("gate_release", 100.0) as f32, sr_f), coef(1.0, sr_f), coef(80.0, sr_f)];
            let c_comp = [coef(auto.value2("comp_attack", 10.0) as f32, sr_f), coef(auto.value2("comp_release", 100.0) as f32, sr_f)];
            let hold = (auto.value2("gate_hold", 50.0) as f32 * 0.001 * sr_f) as u32;

            for i in start..end {
                let peak = buf.l[i].abs().max(buf.r[i].abs());
                let mut l = lin_db(peak);
                let mut g = 0.0f32;

                if gate_on {
                    let target = if l < gt { -GATE_RANGE } else { 0.0 };
                    if target >= 0.0 {
                        self.gate_hold = hold;
                        smooth(&mut self.gate_env, 0.0, c_gate[1], c_gate[0]);
                    } else if self.gate_hold > 0 {
                        self.gate_hold -= 1;
                    } else {
                        smooth(&mut self.gate_env, target, c_gate[1], c_gate[1]);
                    }
                    g += self.gate_env;
                    l += self.gate_env;
                }
                if exp_on {
                    let target = expander_curve(l, et, er, EXP_RANGE) - l;
                    smooth(&mut self.exp_env, target, c_gate[2], c_gate[3]);
                    g += self.exp_env;
                }
                if comp_on {
                    let target = compressor_curve(l, ct, cr, 0.0) - l;
                    smooth(&mut self.comp_env, target, c_comp[0], c_comp[1]);
                    g += self.comp_env;
                    l += self.comp_env;
                }
                if lim_on {
                    let target = (lt - l).min(0.0);
                    if target < self.lim_env {
                        self.lim_env = target;
                    } else {
                        smooth(&mut self.lim_env, target, 0.0, coef(auto.value2("lim_release", 50.0) as f32, sr_f));
                    }
                    g += self.lim_env;
                }

                let gain = db_to_gain(g as f64) as f32;
                for ch in 0..2 {
                    let x = if ch == 0 { buf.l[i] } else { buf.r[i] };
                    let mut y = x * gain;
                    if lim_on {
                        y = if clip { soft_clip(y, ceiling) } else { y.clamp(-ceiling, ceiling) };
                    }
                    if ch == 0 {
                        buf.l[i] = y * out_g;
                    } else {
                        buf.r[i] = y * out_g;
                    }
                }
            }
        }
    }
}
