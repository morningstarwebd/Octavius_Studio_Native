//! Vendored donor math: Magnify loupe.
//!
//! Source: `filmcraft-main/crates/render/src/vfx/distort.rs:62-93`
//! (`magnify`). Donor params: `shape` (Circle/Square), `center`,
//! `magnification` (%), `size` (px), `feather` (px), `opacity` (%),
//! `mode` (SIMPLE_BLEND: Normal/Add/Screen/Multiply/Overlay).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: Octavius exposes the full donor control set — `magnification`
//! (%), `centerX/centerY` (%), `size` (px), `shape` (Circle/Square),
//! `feather` (px), `opacity` (%), `mode` (SIMPLE_BLEND Normal/Add/Screen/
//! Multiply/Overlay) — composited by `apply_magnify` in straight space
//! (caller works on straight `u8`).

/// Validated Magnify loupe.
#[derive(Debug, Clone, Copy)]
pub struct Magnify {
    cx: f64,
    cy: f64,
    m: f64,
    r: f64,
    square: bool,
    feather: f64,
    opacity: f32,
}

impl Magnify {
    /// `magnification_pct` is donor % (>= 1 after the donor's `.max(0.01)`
    /// floor on the factor). `None` for the identity (100%) or non-finite /
    /// non-positive size.
    pub fn new(
        center_x_px: f64,
        center_y_px: f64,
        magnification_pct: f64,
        size_px: f64,
        square: bool,
        feather_px: f64,
        opacity_pct: f32,
    ) -> Option<Self> {
        if !center_x_px.is_finite()
            || !center_y_px.is_finite()
            || !magnification_pct.is_finite()
            || !size_px.is_finite()
            || !feather_px.is_finite()
            || !opacity_pct.is_finite()
        {
            return None;
        }
        if magnification_pct == 100.0 || size_px <= 0.0 {
            return None;
        }
        Some(Self {
            cx: center_x_px,
            cy: center_y_px,
            m: (magnification_pct / 100.0).max(0.01),
            r: size_px,
            square,
            feather: feather_px.max(0.0),
            opacity: (opacity_pct / 100.0).clamp(0.0, 1.0),
        })
    }

    /// Loupe coverage `k` in 0..1 with the source coordinate. `None` when
    /// the pixel is outside the loupe (donor `k <= 0 → continue`).
    /// Verbatim donor (`distort.rs:76-77`): square uses Chebyshev distance,
    /// feathered ramps `((r-d)/fe)` else hard-edged `(r-d+0.5)`, scaled by
    /// opacity.
    pub fn sample(&self, x: f64, y: f64) -> Option<((f64, f64), f32)> {
        let (dx, dy) = (x - self.cx, y - self.cy);
        let d = if self.square {
            dx.abs().max(dy.abs())
        } else {
            dx.hypot(dy)
        };
        let k = if self.feather > 0.0 {
            ((self.r - d) / self.feather).clamp(0.0, 1.0)
        } else {
            (self.r - d + 0.5).clamp(0.0, 1.0)
        } as f32
            * self.opacity;
        if k <= 0.0 {
            return None;
        }
        Some(((self.cx + dx / self.m, self.cy + dy / self.m), k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundred_percent_is_identity() {
        assert!(Magnify::new(32.0, 18.0, 100.0, 100.0, false, 0.0, 100.0).is_none());
    }

    #[test]
    fn center_samples_itself_with_full_coverage() {
        let m = Magnify::new(32.5, 18.5, 200.0, 100.0, false, 0.0, 100.0).expect("valid");
        let ((u, v), k) = m.sample(32.5, 18.5).expect("inside");
        assert_eq!((u, v), (32.5, 18.5));
        assert_eq!(k, 1.0);
    }

    #[test]
    fn outside_loupe_yields_none() {
        let m = Magnify::new(0.0, 0.0, 200.0, 10.0, false, 0.0, 100.0).expect("valid");
        assert!(m.sample(60.5, 60.5).is_none());
    }

    #[test]
    fn square_uses_chebyshev_distance() {
        // At (dx,dy) = (9,9) with r=10: circle d=12.7 → outside; square
        // d=9 → inside. Donor `distort.rs:76`.
        let circ = Magnify::new(0.0, 0.0, 200.0, 10.0, false, 0.0, 100.0).expect("valid");
        let sq = Magnify::new(0.0, 0.0, 200.0, 10.0, true, 0.0, 100.0).expect("valid");
        assert!(circ.sample(9.5, 9.5).is_none());
        assert!(sq.sample(9.5, 9.5).is_some());
    }

    #[test]
    fn opacity_scales_coverage() {
        let m = Magnify::new(32.5, 18.5, 200.0, 100.0, false, 0.0, 50.0).expect("valid");
        let (_, k) = m.sample(32.5, 18.5).expect("inside");
        assert!((k - 0.5).abs() < 1e-6, "got {k}");
    }
}
