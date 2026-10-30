//! Vendored donor math: Spherize.
//!
//! Source: `filmcraft-main/crates/render/src/vfx/distort.rs:95-112`
//! (`spherize`). Donor params: `radius` (px), `center` (point, NaN → image
//! center). Radius < 0.5 is the identity.
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: Octavius `radius` is % (−100..100) → px via
//! `|r|/100 * min(w,h)` (donor takes px; the % mapping keeps panel values
//! resolution-independent); negative radius is the identity (donor has no
//! negative radii). Octavius `centerX/centerY` (%) is the donor `center`
//! point (NaN → image center). Octavius `mode`
//! (normal/horizontal/vertical) restricts the warp to both/one axis — an
//! Octavius extension of the donor math, documented here and tested.

/// Axis restriction for the spherize warp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpherizeAxis {
    Both,
    Horizontal,
    Vertical,
}

impl SpherizeAxis {
    pub fn from_octavius(mode: &str) -> Self {
        match mode {
            "horizontal" => Self::Horizontal,
            "vertical" => Self::Vertical,
            _ => Self::Both,
        }
    }
}

/// Validated Spherize warp in working-pixel space.
#[derive(Debug, Clone, Copy)]
pub struct Spherize {
    r: f64,
    cx: f64,
    cy: f64,
    axis: SpherizeAxis,
}

impl Spherize {
    /// `radius_pct` is Octavius % (−100..100). `center` is Octavius %
    /// (donor point, default 50/50 = image center). `None` for identity
    /// (radius 0/negative) or non-finite inputs.
    pub fn new(
        radius_pct: f64,
        axis: SpherizeAxis,
        cx_pct: f64,
        cy_pct: f64,
        w: f64,
        h: f64,
    ) -> Option<Self> {
        if !radius_pct.is_finite()
            || !cx_pct.is_finite()
            || !cy_pct.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return None;
        }
        if radius_pct <= 0.0 {
            return None;
        }
        let r = radius_pct / 100.0 * w.min(h);
        if r < 0.5 {
            return None;
        }
        Some(Self {
            r,
            cx: cx_pct / 100.0 * w,
            cy: cy_pct / 100.0 * h,
            axis,
        })
    }

    /// Map an output pixel center to the source coordinate.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (x - self.cx, y - self.cy);
        let d = dx.hypot(dy);
        if d >= self.r || d < 1e-9 {
            return (x, y);
        }
        let n = d / self.r;
        let k = 1.0 - 0.5 * (1.0 - n * n).sqrt();
        match self.axis {
            SpherizeAxis::Both => (self.cx + dx * k, self.cy + dy * k),
            SpherizeAxis::Horizontal => (self.cx + dx * k, y),
            SpherizeAxis::Vertical => (x, self.cy + dy * k),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_positive_radius_is_identity() {
        assert!(Spherize::new(0.0, SpherizeAxis::Both, 50.0, 50.0, 64.0, 36.0).is_none());
        assert!(Spherize::new(-50.0, SpherizeAxis::Both, 50.0, 50.0, 64.0, 36.0).is_none());
    }

    #[test]
    fn center_is_fixed_point() {
        let s = Spherize::new(100.0, SpherizeAxis::Both, 50.0, 50.0, 64.0, 36.0).expect("valid");
        assert_eq!(s.map(32.0, 18.0), (32.0, 18.0));
    }

    #[test]
    fn horizontal_mode_preserves_y() {
        let s =
            Spherize::new(100.0, SpherizeAxis::Horizontal, 50.0, 50.0, 64.0, 36.0).expect("valid");
        let (u, v) = s.map(40.5, 20.5);
        assert!((v - 20.5).abs() < 1e-12, "y must be untouched: {v}");
        assert!((u - 40.5).abs() > 1e-9, "x must move");
    }
}
