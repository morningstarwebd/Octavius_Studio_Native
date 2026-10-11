//! Vendored donor math: Mirror + Offset (affine reflector / wrap shift).
//!
//! Sources (`filmcraft-main/crates/render/src/gpufx.rs`):
//! * Mirror eval `372-377`, apply `634-648` (`FxOp::Mirror{cx,cy,nx,ny}`).
//! * Offset eval `378-383`, apply `649-665` (`FxOp::Offset{dx,dy,blend}`).
//!
//! Donor params: mirror `center` (point, NaN → image center) + `angle` (deg);
//! offset `shift` (point, NaN → image center, i.e. zero shift) + `blend`
//! (0..100%).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: Octavius mirror exposes `reflectionAngle` + `centerX/centerY`
//! (%, donor `center` point, NaN → image center). Octavius offset exposes
//! `shiftX/shiftY` px (donor wraps via `rem_euclid`) + `blend` 0..100%,
//! verbatim donor `out = shifted + (unshifted − shifted)·blend`
//! (`gpufx.rs:661`); blend 0 is the donor default (pure shift).

/// Validated mirror reflector: point + unit normal.
#[derive(Debug, Clone, Copy)]
pub struct Mirror {
    cx: f64,
    cy: f64,
    nx: f64,
    ny: f64,
}

impl Mirror {
    /// `angle_deg` is the reflection angle; the mirror line passes through
    /// (`cx_px`, `cy_px`) with normal `(cos, sin)` — verbatim donor
    /// `FxOp::Mirror{cx,cy,nx,ny}` (`gpufx.rs:634-648`). Always active
    /// (`None` only for non-finite inputs).
    pub fn new(angle_deg: f64, cx_px: f64, cy_px: f64, w: f64, h: f64) -> Option<Self> {
        if !angle_deg.is_finite()
            || !cx_px.is_finite()
            || !cy_px.is_finite()
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
        {
            return None;
        }
        let a = angle_deg.to_radians();
        Some(Self {
            cx: cx_px,
            cy: cy_px,
            nx: a.cos(),
            ny: a.sin(),
        })
    }

    /// Map an output pixel center to the source coordinate: points on the
    /// positive side of the line are reflected.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let d = (x - self.cx) * self.nx + (y - self.cy) * self.ny;
        if d > 0.0 {
            (x - 2.0 * d * self.nx, y - 2.0 * d * self.ny)
        } else {
            (x, y)
        }
    }
}

/// Validated wrap-around shift.
#[derive(Debug, Clone, Copy)]
pub struct Offset {
    dx: f64,
    dy: f64,
}

impl Offset {
    /// Shifts wrap via `rem_euclid` (donor behavior). `None` for the
    /// identity (zero shift) or non-finite inputs.
    pub fn new(shift_x_px: f64, shift_y_px: f64, w: f64, h: f64) -> Option<Self> {
        if !shift_x_px.is_finite() || !shift_y_px.is_finite() || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let dx = shift_x_px.rem_euclid(w);
        let dy = shift_y_px.rem_euclid(h);
        if dx == 0.0 && dy == 0.0 {
            return None;
        }
        Some(Self { dx, dy })
    }

    /// Map an output pixel center to the wrapped source coordinate.
    pub fn map(&self, x: f64, y: f64, w: f64, h: f64) -> (f64, f64) {
        ((x - self.dx).rem_euclid(w), (y - self.dy).rem_euclid(h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirror_angle_zero_splits_frame() {
        // Normal (1,0): right half (d>0) reflects onto the left half.
        let m = Mirror::new(0.0, 32.0, 18.0, 64.0, 36.0).expect("valid");
        assert_eq!(m.map(10.5, 5.5), (10.5, 5.5));
        assert_eq!(m.map(60.5, 5.5), (3.5, 5.5));
    }

    #[test]
    fn mirror_center_moves_the_seam() {
        // Center at x=48: pixel 40.5 (left of seam) stays, 60.5 reflects
        // across x=48 → 35.5.
        let m = Mirror::new(0.0, 48.0, 18.0, 64.0, 36.0).expect("valid");
        assert_eq!(m.map(40.5, 5.5), (40.5, 5.5));
        assert_eq!(m.map(60.5, 5.5), (35.5, 5.5));
    }

    #[test]
    fn offset_zero_is_identity_and_wrap_matches_rem_euclid() {
        assert!(Offset::new(0.0, 0.0, 64.0, 36.0).is_none());
        let o = Offset::new(200.0, -40.0, 64.0, 36.0).expect("valid");
        assert_eq!(
            o.map(10.5, 5.5, 64.0, 36.0),
            (
                (10.5f64 - 8.0).rem_euclid(64.0),
                (5.5f64 + 4.0).rem_euclid(36.0)
            )
        );
    }
}
