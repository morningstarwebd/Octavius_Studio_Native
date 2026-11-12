//! Filmcraft `SurroundReverb` (reverbs.rs): surround/late reverb that feeds a
//! centre-weighted side input into a late field, then adds a discrete early-
//! reflection pattern (8 taps), low/high cut filters, width and dry/wet.
//! Adopted 2026-11-12. The late-field backend is OUR IR convolver (`Reverb`),
//! not Filmcraft's FDN — the surround structure around it is the Filmcraft
//! algorithm verbatim. Param keys match the Filmcraft wire format.

use std::collections::HashMap;

use serde_json::Value;

use crate::rack::adopted::{DelayLine, ER_GAIN, ER_MS, ER_TAPS, OnePole};
use crate::rack::reverb_live::ReverbLive;
use crate::rack::types::{EffectAutomation, ParamAutomation, Stage, StereoBuf, BLOCK};

fn late_auto(decay: f64, damping: f64, predelay: f64) -> EffectAutomation {
    let mk = |v: f64| ParamAutomation::constant(v);
    EffectAutomation {
        params: [
            ("decaySec".to_string(), mk(decay)),
            ("damping".to_string(), mk(damping)),
            ("preDelayMs".to_string(), mk(predelay)),
            ("wetPct".to_string(), mk(100.0)),
            ("dryPct".to_string(), mk(0.0)),
        ]
        .into_iter()
        .collect(),
    }
}

pub struct SurroundReverb {
    reverb: ReverbLive,
    inner_auto: EffectAutomation,
    last_room: String,
    last: (f64, f64, f64), // decay, damping, predelay at last rebuild
    er: DelayLine,
    lc: [OnePole; 2],
    hc: [OnePole; 2],
}

impl SurroundReverb {
    pub fn new(sr: f64, _params: &HashMap<String, Value>) -> Self {
        Self {
            reverb: ReverbLive::new("hall"),
            inner_auto: late_auto(1.5, 40.0, 20.0),
            last_room: "hall".into(),
            last: (1.5, 40.0, 20.0),
            er: DelayLine::new((0.1 * sr) as usize),
            lc: [OnePole::default(); 2],
            hc: [OnePole::default(); 2],
        }
    }

    fn maybe_rebuild(&mut self, room: f64, decay: f64, damping: f64, predelay: f64) {
        let room_name = if room < 25.0 {
            "room"
        } else if room < 50.0 {
            "chamber"
        } else if room < 75.0 {
            "hall"
        } else {
            "cathedral"
        };
        if room_name == self.last_room
            && (decay - self.last.0).abs() <= 1e-6
            && (damping - self.last.1).abs() <= 1e-6
            && (predelay - self.last.2).abs() <= 1e-6
        {
            return;
        }
        // A fresh convolver per distinct room signature — matches our whole-buffer
        // `Reverb` (fresh IR per build) and keeps tail behavior identical.
        self.reverb = ReverbLive::new(room_name);
        self.inner_auto = late_auto(decay, damping, predelay);
        self.last_room = room_name.into();
        self.last = (decay, damping, predelay);
    }
}

impl Stage for SurroundReverb {
    fn preroll_frames(&self, _auto: &EffectAutomation, sr: f64) -> u64 {
        (sr * 2.4) as u64
    }

    fn latency_samples(&self, sr: f64) -> usize {
        self.reverb.latency_samples(sr)
    }

    fn tail_seconds(&self, auto: &EffectAutomation) -> f64 {
        let pre = auto.value2("predelay", 20.0) / 1000.0;
        let decay = auto.value2("decay", 1.5);
        pre + decay
    }

    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());

            let room = auto.value("room_size", t_ms, 50.0);
            let decay = auto.value("decay", t_ms, 1.5);
            let damping = auto.value("damping", t_ms, 40.0);
            let predelay = auto.value("predelay", t_ms, 20.0);
            self.maybe_rebuild(room, decay, damping, predelay);

            let centre = (auto.value("center_input", t_ms, 100.0) / 100.0) as f32;
            let early = (auto.value("early", t_ms, 40.0) / 100.0) as f32;
            let width = (auto.value("width", t_ms, 100.0) / 100.0) as f32;
            let dry = (auto.value("dry", t_ms, 80.0) / 100.0) as f32;
            let wet = (auto.value("wet", t_ms, 30.0) / 100.0) as f32;
            let alc = OnePole::alpha(auto.value("low_cut", t_ms, 20.0) as f32, sr as f32);
            let ahc = OnePole::alpha(auto.value("high_cut", t_ms, 12000.0) as f32, sr as f32);
            let size = (0.5 + room / 100.0) as f32;
            let ms = (sr * 0.001) as f32;

            // Feed: centre-weighted mid + side into the late field (fully wet).
            let mut scratch = StereoBuf { l: Vec::with_capacity(end - start), r: Vec::with_capacity(end - start) };
            for i in start..end {
                let (l, r) = (buf.l[i], buf.r[i]);
                let (mid, side) = (0.5 * (l + r), 0.5 * (l - r));
                scratch.l.push(centre * mid + side);
                scratch.r.push(centre * mid - side);
            }
            self.reverb.process(&mut scratch, sr, &self.inner_auto, 0);

            for i in start..end {
                let x = 0.5 * (buf.l[i] + buf.r[i]); // mono tap for early reflections
                self.er.push(x);
                let mut el = 0.0f32;
                let mut er = 0.0f32;
                for k in 0..ER_TAPS {
                    let v = ER_GAIN[k] * self.er.read(ER_MS[k] * size * ms);
                    if k % 2 == 0 {
                        el += v;
                    } else {
                        er += v;
                    }
                }
                let j = i - start;
                let mut w = [scratch.l[j] + early * el, scratch.r[j] + early * er];
                for c in 0..2 {
                    w[c] = self.hc[c].lp(ahc, self.lc[c].hp(alc, w[c]));
                }
                let m = 0.5 * (w[0] + w[1]);
                let wl = m + width * (w[0] - m);
                let wr = m + width * (w[1] - m);
                buf.l[i] = dry * buf.l[i] + wet * wl;
                buf.r[i] = dry * buf.r[i] + wet * wr;
            }
        }
    }
}
