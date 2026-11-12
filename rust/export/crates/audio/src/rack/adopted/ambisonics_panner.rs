//! Filmcraft `AmbisonicsPanner` (special.rs): rotates the sound field (pan /
//! tilt / roll) of a stereo source pair placed at ±30° and re-renders to
//! stereo with constant-power panning. Sources turned behind the listener are
//! attenuated, raised/lowered sources softened. Identity at 0/0/0.
//! Adopted 2026-11-12. Param keys (`pan`, `tilt`, `roll`) match the Filmcraft
//! wire format verbatim.

use crate::rack::types::{EffectAutomation, Stage, StereoBuf, BLOCK};

const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;

pub struct AmbisonicsPanner;

impl AmbisonicsPanner {
    pub fn new(_sr: f64, _params: &std::collections::HashMap<String, serde_json::Value>) -> Self {
        Self
    }

    /// (left gain, right gain) for a source at azimuth `az` (degrees, + = left) after rotation.
    fn source_gains(az: f32, pan: f32, tilt: f32, roll: f32) -> (f32, f32) {
        let az = az.to_radians();
        let el = 0.0f32;
        // x forward, y left, z up
        let mut v = [el.cos() * az.cos(), el.cos() * az.sin(), el.sin()];
        let rot = |v: [f32; 3], axis: usize, ang: f32| -> [f32; 3] {
            let (s, c) = ang.to_radians().sin_cos();
            let [x, y, z] = v;
            match axis {
                0 => [x, c * y - s * z, s * y + c * z],
                1 => [c * x + s * z, y, -s * x + c * z],
                _ => [c * x - s * y, s * x + c * y, z],
            }
        };
        v = rot(v, 0, roll);
        v = rot(v, 1, tilt);
        v = rot(v, 2, pan);
        let p = (v[1] / 30f32.to_radians().sin()).clamp(-1.0, 1.0);
        // constant power: p = 1 → all left, −1 → all right
        let a = (1.0 - p) * 0.5 * FRAC_PI_2;
        let (mut gl, mut gr) = (a.cos(), a.sin());
        let att = (1.0 - 0.3 * (-v[0]).max(0.0)) * (1.0 - 0.2 * v[2].abs());
        gl *= att;
        gr *= att;
        (gl, gr)
    }

    fn clean(v: f32) -> f32 {
        if v.abs() < 1e-6 {
            0.0
        } else if (v - 1.0).abs() < 1e-6 {
            1.0
        } else {
            v
        }
    }
}

impl Stage for AmbisonicsPanner {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation, origin_frames: u64) {
        for start in (0..buf.len()).step_by(BLOCK) {
            let t_ms = (origin_frames + start as u64) as f64 / sr * 1000.0;
            let end = (start + BLOCK).min(buf.len());
            let pan = auto.value("pan", t_ms, 0.0) as f32;
            let tilt = auto.value("tilt", t_ms, 0.0) as f32;
            let roll = auto.value("roll", t_ms, 0.0) as f32;
            // Left (+30°) and right (−30°) speakers, two gain pairs each → 2×2 mix matrix.
            let (ll, rl) = Self::source_gains(30.0, pan, tilt, roll);
            let (lr, rr) = Self::source_gains(-30.0, pan, tilt, roll);
            let m = [Self::clean(ll), Self::clean(lr), Self::clean(rl), Self::clean(rr)];
            for i in start..end {
                let (x, y) = (buf.l[i], buf.r[i]);
                buf.l[i] = m[0] * x + m[1] * y;
                buf.r[i] = m[2] * x + m[3] * y;
            }
        }
    }
}
