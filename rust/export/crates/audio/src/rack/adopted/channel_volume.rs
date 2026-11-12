//! Filmcraft `ChannelVolume` (channel.rs): per-channel volume in dB.
//! Adopted 2026-11-12. Stereo-only — the six Filmcraft params are accepted
//! (so projects round-trip), only `left` / `right` are audible.

use crate::dsp::db_to_gain;
use crate::rack::types::{EffectAutomation, StereoBuf, Stage, BLOCK};

pub struct ChannelVolume;

impl ChannelVolume {
    pub fn new(_sr: f64, _params: &std::collections::HashMap<String, serde_json::Value>) -> Self {
        Self
    }
}

impl Stage for ChannelVolume {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let l_db = auto.value("left", t_ms, 0.0) as f32;
            let r_db = auto.value("right", t_ms, 0.0) as f32;
            let gl = if l_db <= -96.0 { 0.0 } else { db_to_gain(l_db as f64) };
            let gr = if r_db <= -96.0 { 0.0 } else { db_to_gain(r_db as f64) };

            for i in start..end {
                buf.l[i] *= gl;
                buf.r[i] *= gr;
            }
        }
    }
}
