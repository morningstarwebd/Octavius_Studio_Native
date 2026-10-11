//! Vendored donor math: Perspective (Long Shadow / Drop Shadow / Basic 3D).
//!
//! Sources:
//! - `filmcraft-main/crates/render/src/vfx/stylize.rs:159-200`
//!   (`long_shadow`: min-plus doubling distance, fade, shadow-only)
//! - `filmcraft-main/crates/render/src/effects.rs:251-281` (`basic_3d`:
//!   inverse perspective mapping) and `:282-306` (`drop_shadow`:
//!   translate + tint + gaussian + composite)
//!
//! Donor defs: `filmcraft-main/crates/project/src/effect/vfx.rs:569-582`
//! (long_shadow `angle,length,color,opacity,fade,only`) and
//! `filmcraft-main/crates/project/src/effect.rs:658-676` (basic_3d
//! `swivel,tilt,distance`; drop_shadow
//! `color,opacity,direction,distance,softness,only`).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: buffer loops live in the renderer (linear-light
//! premultiplied `f32`); this module holds the verbatim scalar/map math.
//! Drop-shadow translation samples transparent outside (donor
//! `transformed`), unlike the edge-clamped Batch A warp helper —
//! documented at the kernel.

/// Long-shadow direction for an angle in degrees, donor
/// (`stylize.rs:171`): `(sin, -cos)`.
#[inline]
pub fn long_shadow_dir(angle_deg: f32) -> (f32, f32) {
    let a = (angle_deg as f64).to_radians();
    (a.sin() as f32, -a.cos() as f32)
}

/// Long-shadow alpha for a step distance, donor (`stylize.rs:191`):
/// full `op` inside `len`, linearly faded when `fade` is set.
#[inline]
pub fn long_shadow_alpha(dist: f32, len: f32, fade: bool, op: f32) -> f32 {
    if dist <= len {
        (if fade { 1.0 - dist / len } else { 1.0 }) * op
    } else {
        0.0
    }
}

/// Drop-shadow offset for a direction in degrees, donor
/// (`effects.rs:289`): `(sin*d, -cos*d)`.
#[inline]
pub fn drop_shadow_offset(dir_deg: f64, dist: f64) -> (f64, f64) {
    let a = dir_deg.to_radians();
    (a.sin() * dist, -a.cos() * dist)
}

/// Basic 3D inverse perspective map, verbatim donor (`effects.rs:251-281`):
/// ray through `(x, y)` intersected with the swivel/tilt-rotated plane.
/// Returns `None` for rays parallel to or behind the plane (donor
/// `warp_opt` renders those transparent).
pub fn basic_3d_map(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    swivel_deg: f64,
    tilt_deg: f64,
    distance: f64,
) -> Option<(f64, f64)> {
    let sw = swivel_deg.to_radians();
    let tl = tilt_deg.to_radians();
    let (px, py) = (x - w / 2.0, y - h / 2.0);
    let (ss, cs) = sw.sin_cos();
    let (st, ct) = tl.sin_cos();
    // plane normal after rotation (Ry(swivel) * Rx(tilt)) of (0,0,1)
    let n = [ss * ct, -st, cs * ct];
    let u = [cs, 0.0, -ss];
    let v = [ss * st, ct, cs * st];
    let focal = w.max(h) * 1.2;
    let z0 = focal + distance * 10.0;
    let dir = [px, py, focal];
    let denom = n[0] * dir[0] + n[1] * dir[1] + n[2] * dir[2];
    if denom.abs() < 1e-9 {
        return None;
    }
    let tt = (n[2] * z0) / denom;
    if tt <= 0.0 {
        return None;
    }
    let hit = [dir[0] * tt, dir[1] * tt, dir[2] * tt - z0];
    let su = hit[0] * u[0] + hit[1] * u[1] + hit[2] * u[2];
    let sv = hit[0] * v[0] + hit[1] * v[1] + hit[2] * v[2];
    Some((su + w / 2.0, sv + h / 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_shadow_dir_matches_donor_convention() {
        // 135° (donor default): down-right in image space.
        let (dx, dy) = long_shadow_dir(135.0);
        assert!(dx > 0.7 && dy > 0.7, "({dx}, {dy})");
        // Alpha: full inside, faded by distance, zero past length.
        assert_eq!(long_shadow_alpha(5.0, 10.0, false, 0.5), 0.5);
        assert_eq!(long_shadow_alpha(5.0, 10.0, true, 0.5), 0.25);
        assert_eq!(long_shadow_alpha(11.0, 10.0, false, 0.5), 0.0);
    }

    #[test]
    fn drop_shadow_offset_matches_donor() {
        let (dx, dy) = drop_shadow_offset(135.0, 10.0);
        assert!((dx - 7.071).abs() < 1e-3, "{dx}");
        assert!((dy - 7.071).abs() < 1e-3, "{dy}");
    }

    #[test]
    fn basic_3d_identity_at_zero_angles() {
        // Zero swivel/tilt/distance: ray hits the plane at the same pixel.
        let (u, v) = basic_3d_map(30.5, 12.5, 100.0, 60.0, 0.0, 0.0, 0.0).unwrap();
        assert!((u - 30.5).abs() < 1e-6, "{u}");
        assert!((v - 12.5).abs() < 1e-6, "{v}");
    }

    #[test]
    fn basic_3d_degenerate_rays_are_none() {
        // 90° tilt turns the plane edge-on: parallel rays -> None.
        assert_eq!(basic_3d_map(50.0, 30.0, 100.0, 60.0, 0.0, 90.0, 0.0), None);
    }
}
