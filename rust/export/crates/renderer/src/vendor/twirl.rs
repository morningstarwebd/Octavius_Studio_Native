//! Vendored donor math: Twirl warp coordinate mapping.
//!
//! Source: `filmcraft-main/crates/render/src/effects.rs:209-224`
//! (`"twirl"` arm of the CPU reference dispatcher), i.e.
//!
//! ```text
//! let c = point(e, "center", cx, img);            // working-px center
//! let ang = (f(e, "angle", cx) as f64).to_radians();
//! let rad = f(e, "radius", cx) as f64 / 100.0 * (img.w.min(img.h) as f64);
//! warp(img, |x, y| {
//!     let (dx, dy) = (x - c.x, y - c.y);
//!     let d = (dx * dx + dy * dy).sqrt();
//!     if d >= rad { return (x, y); }
//!     let k = 1.0 - d / rad;
//!     let a = ang * k * k;
//!     let (s, co) = a.sin_cos();
//!     (c.x + dx * co - dy * s, c.y + dx * s + dy * co)
//! });
//! ```
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors (see `LICENSE-MIT`, `LICENSE-APACHE` in this directory).
//!
//! Adaptation notes (behavior-preserving):
//! * Donor `radius` is % of `min(w,h)`; Octavius `radius` is px, so this
//!   module takes the radius in working px directly (no `/100*min` here).
//! * Donor `center` is a clip-px point with NaN defaulting to image center
//!   (`point()`, `effects.rs:62-69`); Octavius passes `centerX/centerY` %
//!   (50/50 default), resolved to px by the caller — the same point.
//! * Sampling stays with the caller (`sample_bilinear`, clamp-to-edge),
//!   matching the donor's clamp-to-edge fetch
//!   (`filmcraft-main/crates/render/src/image.rs:29-30`).

/// Validated Twirl warp in working-pixel space. Fields are private:
/// construct via [`Twirl::new`], which rejects the identity case and
/// non-finite inputs so the hot loop never branches on them.
#[derive(Debug, Clone, Copy)]
pub struct Twirl {
    cx: f64,
    cy: f64,
    angle_rad: f64,
    radius_px: f64,
}

impl Twirl {
    /// Returns `None` when the warp is the exact identity (angle 0 or
    /// radius <= 0) or any input is non-finite — the caller must skip
    /// rendering and leave pixels untouched.
    pub fn new(center_x_px: f64, center_y_px: f64, angle_deg: f64, radius_px: f64) -> Option<Self> {
        if !center_x_px.is_finite()
            || !center_y_px.is_finite()
            || !angle_deg.is_finite()
            || !radius_px.is_finite()
        {
            return None;
        }
        if angle_deg == 0.0 || radius_px <= 0.0 {
            return None;
        }
        Some(Self {
            cx: center_x_px,
            cy: center_y_px,
            angle_rad: angle_deg.to_radians(),
            radius_px,
        })
    }

    /// Map an output pixel center `(x, y)` to the source coordinate to
    /// sample. Pixels at/above the radius map to themselves.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let dx = x - self.cx;
        let dy = y - self.cy;
        let d = (dx * dx + dy * dy).sqrt();
        if d >= self.radius_px {
            return (x, y);
        }
        let k = 1.0 - d / self.radius_px;
        let a = self.angle_rad * k * k;
        let (s, co) = a.sin_cos();
        (self.cx + dx * co - dy * s, self.cy + dx * s + dy * co)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_inputs_yield_none() {
        assert!(Twirl::new(32.0, 32.0, 0.0, 50.0).is_none());
        assert!(Twirl::new(32.0, 32.0, 45.0, 0.0).is_none());
        assert!(Twirl::new(32.0, 32.0, 45.0, -5.0).is_none());
        assert!(Twirl::new(f64::NAN, 32.0, 45.0, 50.0).is_none());
        assert!(Twirl::new(32.0, 32.0, f64::INFINITY, 50.0).is_none());
    }

    #[test]
    fn center_maps_to_itself_for_any_angle() {
        let twirl = Twirl::new(32.5, 32.5, 120.0, 100.0).expect("valid warp");
        let (u, v) = twirl.map(32.5, 32.5);
        assert!((u - 32.5).abs() < 1e-12 && (v - 32.5).abs() < 1e-12);
    }

    #[test]
    fn outside_radius_maps_to_itself() {
        let twirl = Twirl::new(0.0, 0.0, 90.0, 10.0).expect("valid warp");
        assert_eq!(twirl.map(50.5, 50.5), (50.5, 50.5));
    }

    #[test]
    fn full_strength_rotation_matches_closed_form() {
        // At d -> 0 the falloff k -> 1, so a point one epsilon from the
        // center rotates by (almost) the full angle.
        let twirl = Twirl::new(0.0, 0.0, 90.0, 1000.0).expect("valid warp");
        let (u, v) = twirl.map(0.001, 0.0);
        // 90° rotation of (+x) is (+y): u ≈ 0, v ≈ +0.001.
        assert!(u.abs() < 1e-6, "u = {u}");
        assert!((v - 0.001).abs() < 1e-6, "v = {v}");
    }
}
