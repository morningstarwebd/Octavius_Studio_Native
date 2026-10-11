//! Vendored donor math: Wave Warp.
//!
//! Source: `filmcraft-main/crates/render/src/effects.rs:225-236`
//! (`"wave_warp"` arm). Donor params (`effect.rs`, `wave_warp` def):
//! `height`, `width`, `direction`, `speed`; phase advances with clip time:
//! `phase = seconds * speed * TAU`.
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: Octavius controls are `waveHeight/Width(px)`,
//! `direction(deg)`, `waveSpeed`, `phase(deg)` (static offset) and
//! `waveType` (sine/square/triangle/noise). The caller folds clip time into
//! `phase_rad = seconds * speed * TAU + phase_deg.to_radians()` (donor phase
//! formula + static offset). Sine follows the donor exactly; square/triangle
//! are the same warp with closed-form waveshapes (Octavius extension,
//! documented); noise uses the vendored fBm (`warp::fbm`, same donor noise
//! family as Turbulent Displace).

use super::warp::fbm;

/// Wave shape selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveShape {
    Sine,
    Square,
    Triangle,
    Noise,
}

impl WaveShape {
    pub fn from_octavius(s: &str) -> Self {
        match s {
            "square" => Self::Square,
            "triangle" => Self::Triangle,
            "noise" => Self::Noise,
            _ => Self::Sine,
        }
    }
}

/// Validated Wave Warp in working-pixel space.
#[derive(Debug, Clone, Copy)]
pub struct WaveWarp {
    height_px: f64,
    width_px: f64,
    ux: f64,
    uy: f64,
    phase_rad: f64,
    shape: WaveShape,
}

impl WaveWarp {
    /// `None` when the warp is the identity (height 0, width < 1 after the
    /// donor's `.max(1.0)` floor) or inputs are non-finite.
    pub fn new(
        height_px: f64,
        width_px: f64,
        direction_deg: f64,
        phase_rad: f64,
        shape: WaveShape,
    ) -> Option<Self> {
        if !height_px.is_finite()
            || !width_px.is_finite()
            || !direction_deg.is_finite()
            || !phase_rad.is_finite()
        {
            return None;
        }
        if height_px == 0.0 {
            return None;
        }
        let dir = direction_deg.to_radians();
        Some(Self {
            height_px,
            width_px: width_px.max(1.0),
            ux: dir.sin(),
            uy: -dir.cos(),
            phase_rad,
            shape,
        })
    }

    fn wave(&self, t: f64) -> f64 {
        match self.shape {
            WaveShape::Sine => t.sin(),
            WaveShape::Square => {
                if t.sin() >= 0.0 {
                    1.0
                } else {
                    -1.0
                }
            }
            WaveShape::Triangle => t.sin().asin() * (2.0 / std::f64::consts::PI),
            WaveShape::Noise => {
                fbm(t as f32 * 0.35, self.phase_rad as f32 * 0.25, 0.0, 3.0, 7) as f64 * 1.4
            }
        }
    }

    /// Map an output pixel center to the source coordinate.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let along = x * self.ux + y * self.uy;
        let off = self.height_px
            * self.wave(along / self.width_px * std::f64::consts::TAU - self.phase_rad);
        (x - self.uy * off, y + self.ux * off)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_height_is_identity() {
        assert!(WaveWarp::new(0.0, 120.0, 90.0, 0.0, WaveShape::Sine).is_none());
    }

    #[test]
    fn zero_phase_zero_along_is_fixed() {
        // along=0, phase=0 → sin(0)=0 → no offset at the origin line.
        let w = WaveWarp::new(50.0, 120.0, 90.0, 0.0, WaveShape::Sine).expect("valid");
        let (u, v) = w.map(0.0, 0.0);
        assert!((u - 0.0).abs() < 1e-9 && (v - 0.0).abs() < 1e-9);
    }

    #[test]
    fn all_shapes_finite_and_deterministic() {
        for shape in [
            WaveShape::Sine,
            WaveShape::Square,
            WaveShape::Triangle,
            WaveShape::Noise,
        ] {
            let w = WaveWarp::new(30.0, 64.0, 45.0, 1.7, shape).expect("valid");
            let a = w.map(10.5, 20.5);
            let b = w.map(10.5, 20.5);
            assert_eq!(a, b);
            assert!(a.0.is_finite() && a.1.is_finite(), "{shape:?} non-finite");
        }
    }
}
