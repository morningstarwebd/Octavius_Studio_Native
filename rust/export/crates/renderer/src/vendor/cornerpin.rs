//! Vendored donor math: Corner Pin projective warp.
//!
//! Source: `filmcraft-main/crates/render/src/vfx/distort.rs:47-60`
//! (`corner_pin`) with `square_to_quad`/`h_inverse`/`h_apply`
//! (`vfx/distort.rs:12-45`, vendored in `super::warp`).
//!
//! Donor params: four corner points (default = identity corners).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: none to the math. Octavius registry/controls for corner pin
//! are added alongside (percent controls defaulting to the identity
//! corners); samples outside the quad resolve to transparent exactly like
//! the donor's `warp_opt` (`None → [0,0,0,0]`), so the caller must use
//! zero-pad sampling.

use super::warp::{h_apply, h_inverse, square_to_quad, H3};

/// Validated Corner Pin warp.
#[derive(Debug, Clone, Copy)]
pub struct CornerPin {
    inv: H3,
    w: f64,
    h: f64,
}

impl CornerPin {
    /// Corners in working px, order: upper-left, upper-right, lower-right,
    /// lower-left. `None` for the identity (all corners at the image
    /// corners), singular maps, or non-finite inputs.
    pub fn new(corners_px: [[f64; 2]; 4], w: f64, h: f64) -> Option<Self> {
        if !corners_px.iter().flatten().all(|v| v.is_finite()) || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let ident = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        if corners_px
            .iter()
            .zip(&ident)
            .all(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6)
        {
            return None;
        }
        let inv = h_inverse(&square_to_quad(corners_px))?;
        Some(Self { inv, w, h })
    }

    /// Map an output pixel center to the source coordinate. `None` outside
    /// the quad (caller: transparent).
    pub fn map(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let (u, v) = h_apply(&self.inv, x, y)?;
        (u >= -1e-3 && v >= -1e-3 && u <= 1.0 + 1e-3 && v <= 1.0 + 1e-3)
            .then_some((u * self.w, v * self.h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_corners_yield_none() {
        assert!(CornerPin::new(
            [[0.0, 0.0], [64.0, 0.0], [64.0, 36.0], [0.0, 36.0]],
            64.0,
            36.0
        )
        .is_none());
    }

    #[test]
    fn half_scale_pin_maps_center_to_center() {
        // Quad = centered half-size box: output center samples source center.
        let cp = CornerPin::new(
            [[16.0, 9.0], [48.0, 9.0], [48.0, 27.0], [16.0, 27.0]],
            64.0,
            36.0,
        )
        .expect("valid");
        let (u, v) = cp.map(32.0, 18.0).expect("inside");
        assert!(
            (u - 32.0).abs() < 1e-6 && (v - 18.0).abs() < 1e-6,
            "({u},{v})"
        );
    }

    #[test]
    fn outside_quad_yields_none() {
        let cp = CornerPin::new(
            [[16.0, 9.0], [48.0, 9.0], [48.0, 27.0], [16.0, 27.0]],
            64.0,
            36.0,
        )
        .expect("valid");
        assert!(cp.map(2.0, 2.0).is_none());
    }
}
