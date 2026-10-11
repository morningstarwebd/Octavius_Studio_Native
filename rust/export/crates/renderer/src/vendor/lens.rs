//! Vendored donor math: Lens Distortion.
//!
//! Source: `filmcraft-main/crates/render/src/effects.rs:237-250`
//! (`"lens_distortion"` arm). Donor params (`effect.rs:627-636`):
//! `curvature` (-100..100), `v_decentering`/`h_decentering` (-100..100).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: none (verbatim math). Octavius controls
//! (`curvature`, `verticalDecentering`, `horizontalDecentering`) match the
//! donor 1:1.

/// Validated Lens Distortion in working-pixel space.
#[derive(Debug, Clone, Copy)]
pub struct LensDistortion {
    k: f64,
    cxp: f64,
    cyp: f64,
    norm: f64,
}

impl LensDistortion {
    /// `None` when the warp is the identity (`curvature == 0`) or inputs are
    /// non-finite.
    pub fn new(
        curvature: f64,
        h_decentering: f64,
        v_decentering: f64,
        w: f64,
        h: f64,
    ) -> Option<Self> {
        if !curvature.is_finite()
            || !h_decentering.is_finite()
            || !v_decentering.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return None;
        }
        if curvature == 0.0 {
            return None;
        }
        Some(Self {
            k: curvature / 100.0,
            cxp: w / 2.0 + h_decentering / 100.0 * w / 2.0,
            cyp: h / 2.0 + v_decentering / 100.0 * h / 2.0,
            norm: (w / 2.0).hypot(h / 2.0),
        })
    }

    /// Map an output pixel center to the source coordinate.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = ((x - self.cxp) / self.norm, (y - self.cyp) / self.norm);
        let r2 = dx * dx + dy * dy;
        let s = 1.0 - self.k * r2;
        (self.cxp + dx * s * self.norm, self.cyp + dy * s * self.norm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_curvature_is_identity() {
        assert!(LensDistortion::new(0.0, 0.0, 0.0, 64.0, 36.0).is_none());
    }

    #[test]
    fn center_is_fixed_point() {
        let lens = LensDistortion::new(50.0, 0.0, 0.0, 64.0, 36.0).expect("valid");
        let (u, v) = lens.map(32.0, 18.0);
        assert!((u - 32.0).abs() < 1e-9 && (v - 18.0).abs() < 1e-9);
    }

    #[test]
    fn positive_curvature_pulls_corners_inward() {
        // k>0: s = 1-k*r² < 1 off-center → sampled closer to center.
        let lens = LensDistortion::new(50.0, 0.0, 0.0, 64.0, 36.0).expect("valid");
        let (u, _) = lens.map(63.5, 18.0);
        assert!(u < 63.5 && u > 32.0, "corner pulled inward: {u}");
    }
}
