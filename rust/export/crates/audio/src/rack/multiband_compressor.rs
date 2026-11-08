use super::types::*;
use crate::dsp::{amp_to_db, coef_from_ms, db_to_gain, rbj_coeffs, Biquad, BiquadType};

/// Four-band Linkwitz-Riley (LR4) Multiband Compressor.
/// Bands sum to an all-pass (flat magnitude response across the spectrum).
pub struct MultibandCompressor {
    // 3 crossovers: low (e.g. 120 Hz), mid (e.g. 1500 Hz), high (e.g. 5000 Hz)
    xo_l: [XoCrossover; 3],
    xo_r: [XoCrossover; 3],
    // 4 compressor bands: low, low-mid, high-mid, high
    bands: [BandCompressor; 4],
    last_xo: [f64; 3],
}

struct XoCrossover {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
    ap: Biquad,
}

impl XoCrossover {
    fn new(freq: f64, sr: f64) -> Self {
        let q = std::f64::consts::FRAC_1_SQRT_2; // 0.7071 Butterworth
        let lp1 = Biquad::new(BiquadType::LowPass, freq, q, 0.0, sr);
        let lp2 = Biquad::new(BiquadType::LowPass, freq, q, 0.0, sr);
        let hp1 = Biquad::new(BiquadType::HighPass, freq, q, 0.0, sr);
        let hp2 = Biquad::new(BiquadType::HighPass, freq, q, 0.0, sr);
        let ap = Biquad::new(BiquadType::AllPass, freq, q, 0.0, sr);
        Self { lp1, lp2, hp1, hp2, ap }
    }

    fn update(&mut self, freq: f64, sr: f64) {
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let c_lp = rbj_coeffs(BiquadType::LowPass, freq, q, 0.0, sr);
        let c_hp = rbj_coeffs(BiquadType::HighPass, freq, q, 0.0, sr);
        let c_ap = rbj_coeffs(BiquadType::AllPass, freq, q, 0.0, sr);
        self.lp1.set_coeffs(c_lp);
        self.lp2.set_coeffs(c_lp);
        self.hp1.set_coeffs(c_hp);
        self.hp2.set_coeffs(c_hp);
        self.ap.set_coeffs(c_ap);
    }
}

#[derive(Default)]
struct BandCompressor {
    env_l: f32,
    env_r: f32,
}

impl MultibandCompressor {
    pub fn new(sr: f64) -> Self {
        let xo1 = 120.0;
        let xo2 = 1500.0;
        let xo3 = 5000.0;
        Self {
            xo_l: [
                XoCrossover::new(xo1, sr),
                XoCrossover::new(xo2, sr),
                XoCrossover::new(xo3, sr),
            ],
            xo_r: [
                XoCrossover::new(xo1, sr),
                XoCrossover::new(xo2, sr),
                XoCrossover::new(xo3, sr),
            ],
            bands: [
                BandCompressor::default(),
                BandCompressor::default(),
                BandCompressor::default(),
                BandCompressor::default(),
            ],
            last_xo: [xo1, xo2, xo3],
        }
    }
}

impl Stage for MultibandCompressor {
    fn preroll_frames(&self, auto: &EffectAutomation, sr: f64) -> u64 {
        // Per-band ballistics; 1 s settles ≤100 ms release envelopes.
        let rel = auto
            .value2("midLowReleaseMs", 150.0)
            .max(auto.value2("midHighReleaseMs", 150.0))
            .max(auto.value2("highReleaseMs", 150.0))
            .max(auto.value2("lowReleaseMs", 150.0))
            .max(1.0);
        ((rel * 7.0) * 0.001 * sr).clamp(4800.0, 96_000.0) as u64
    }
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        let n = buf.len();
        if n == 0 {
            return;
        }

        for start in (0..n).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(n);

            // Crossover frequencies
            let xo1 = auto.value_freq("crossoverLowHz", t_ms, 120.0).clamp(40.0, 1000.0);
            let xo2 = auto.value_freq("crossoverMidLowHz", t_ms, 1500.0).clamp(xo1 * 1.2, 8000.0);
            let xo3 = auto.value_freq("crossoverMidHighHz", t_ms, 5000.0).clamp(xo2 * 1.2, (sr * 0.45).min(18000.0));

            if [xo1, xo2, xo3] != self.last_xo {
                self.last_xo = [xo1, xo2, xo3];
                for i in 0..3 {
                    self.xo_l[i].update(self.last_xo[i], sr);
                    self.xo_r[i].update(self.last_xo[i], sr);
                }
            }

            // Read band parameters (threshold, ratio, attack, release, gain)
            let prefixes = ["low", "midLow", "midHigh", "high"];
            let default_thresholds = [-18.0, -18.0, -18.0, -18.0];
            let default_ratios = [3.0, 3.0, 3.0, 3.0];
            let default_attacks = [20.0, 10.0, 10.0, 5.0];
            let default_releases = [150.0, 100.0, 80.0, 50.0];

            let mut band_params = [(0.0f64, 0.0f64, 0.0f32, 0.0f32, 0.0f32, false, false); 4];
            let mut any_solo = false;

            for b in 0..4 {
                let p = prefixes[b];
                let th = auto.value(&format!("{p}ThresholdDb"), t_ms, default_thresholds[b]);
                let r = auto.value(&format!("{p}Ratio"), t_ms, default_ratios[b]).max(1.0);
                let atk_ms = auto.value(&format!("{p}AttackMs"), t_ms, default_attacks[b]);
                let rel_ms = auto.value(&format!("{p}ReleaseMs"), t_ms, default_releases[b]);
                let g_db = auto.value(&format!("{p}GainDb"), t_ms, 0.0);
                let solo = auto.params.get(&format!("{p}Solo")).map(|v| v.static_value > 0.5).unwrap_or(false);
                let bypass = auto.params.get(&format!("{p}Bypass")).map(|v| v.static_value > 0.5).unwrap_or(false);

                if solo {
                    any_solo = true;
                }
                band_params[b] = (
                    th,
                    r,
                    coef_from_ms(atk_ms, sr as f32),
                    coef_from_ms(rel_ms, sr as f32),
                    db_to_gain(g_db),
                    solo,
                    bypass,
                );
            }

            let mix = (auto.value("mix", t_ms, 100.0) / 100.0).clamp(0.0, 1.0) as f32;
            let out_gain = db_to_gain(auto.value("outputGainDb", t_ms, 0.0));

            for i in start..end {
                let dry_l = buf.l[i];
                let dry_r = buf.r[i];

                // Split into 4 bands per channel using LR4 tree
                // Stage 1: split at xo1
                let l_lp1 = self.xo_l[0].lp2.tick(self.xo_l[0].lp1.tick(dry_l));
                let l_hp1 = self.xo_l[0].hp2.tick(self.xo_l[0].hp1.tick(dry_l));

                let r_lp1 = self.xo_r[0].lp2.tick(self.xo_r[0].lp1.tick(dry_r));
                let r_hp1 = self.xo_r[0].hp2.tick(self.xo_r[0].hp1.tick(dry_r));

                // Band 1 is l_lp1 passed through all-pass filters of xo2 and xo3 for phase alignment
                let tmp_b1_l = self.xo_l[1].ap.tick(l_lp1);
                let b1_l = self.xo_l[2].ap.tick(tmp_b1_l);

                let tmp_b1_r = self.xo_r[1].ap.tick(r_lp1);
                let b1_r = self.xo_r[2].ap.tick(tmp_b1_r);

                // Stage 2: split l_hp1 at xo2
                let l_lp2 = self.xo_l[1].lp2.tick(self.xo_l[1].lp1.tick(l_hp1));
                let l_hp2 = self.xo_l[1].hp2.tick(self.xo_l[1].hp1.tick(l_hp1));

                let r_lp2 = self.xo_r[1].lp2.tick(self.xo_r[1].lp1.tick(r_hp1));
                let r_hp2 = self.xo_r[1].hp2.tick(self.xo_r[1].hp1.tick(r_hp1));

                // Band 2 is l_lp2 passed through all-pass filter of xo3
                let b2_l = self.xo_l[2].ap.tick(l_lp2);
                let b2_r = self.xo_r[2].ap.tick(r_lp2);

                // Stage 3: split l_hp2 at xo3
                let b3_l = self.xo_l[2].lp2.tick(self.xo_l[2].lp1.tick(l_hp2));
                let b3_r = self.xo_r[2].lp2.tick(self.xo_r[2].lp1.tick(r_hp2));

                let b4_l = self.xo_l[2].hp2.tick(self.xo_l[2].hp1.tick(l_hp2));
                let b4_r = self.xo_r[2].hp2.tick(self.xo_r[2].hp1.tick(r_hp2));

                let raw_bands = [(b1_l, b1_r), (b2_l, b2_r), (b3_l, b3_r), (b4_l, b4_r)];
                let mut sum_l = 0.0f32;
                let mut sum_r = 0.0f32;

                for b in 0..4 {
                    let (th, ratio, atk, rel, band_gain, solo, bypass) = band_params[b];
                    if any_solo && !solo {
                        continue;
                    }

                    let (bl, br) = raw_bands[b];
                    if bypass {
                        sum_l += bl * band_gain;
                        sum_r += br * band_gain;
                        continue;
                    }

                    // Compressor for band b
                    let al = bl.abs();
                    let ar = br.abs();
                    let bc = &mut self.bands[b];

                    bc.env_l = if al > bc.env_l {
                        al + (bc.env_l - al) * atk
                    } else {
                        al + (bc.env_l - al) * rel
                    };
                    bc.env_r = if ar > bc.env_r {
                        ar + (bc.env_r - ar) * atk
                    } else {
                        ar + (bc.env_r - ar) * rel
                    };

                    let peak_db = amp_to_db(bc.env_l.max(bc.env_r));
                    let gr_db = if peak_db > th {
                        -(1.0 - 1.0 / ratio) * (peak_db - th)
                    } else {
                        0.0
                    };

                    let comp_gain = db_to_gain(gr_db) * band_gain;
                    sum_l += bl * comp_gain;
                    sum_r += br * comp_gain;
                }

                let wet_l = sum_l * out_gain;
                let wet_r = sum_r * out_gain;

                buf.l[i] = dry_l * (1.0 - mix) + wet_l * mix;
                buf.r[i] = dry_r * (1.0 - mix) + wet_r * mix;
            }
        }
    }
}
