//! Vendored donor math: Transform presets (Grow / Shrink / Move / Spin /
//! Wiggle / Camera Shake / Rotate 3D / Spacer).
//!
//! Sources:
//! - `filmcraft-main/crates/render/src/vfx/distort.rs:180-232`
//!   (`rotate_3d`), `:234-241` (`grow`), `:262-284` (`move_fx`, `spin`),
//!   `:286-330` (`wiggle`, `camera_shake`), `:332-386` (`spacer`,
//!   `round_rect_sdf`, `round_rect_alpha`)
//! - `filmcraft-main/crates/render/src/vfx/mod.rs:429-449` (`ease`,
//!   `clip_progress`), `:359-362` (`noise1`)
//! - `filmcraft-main/crates/geom/src/lib.rs:86-148` (`Affine` composition
//!   and inverse, `rotate_deg` clockwise convention)
//!
//! Donor defs: `filmcraft-main/crates/project/src/effect/vfx.rs:629-642`
//! (rotate_3d `rot_x,rot_y,rot_z,perspective,z,hide_back`), `:643-739`
//! (auto_reframe — temporal, NOT adopted here; camera_shake, grow,
//! shrink, move, spin, spacer, wiggle).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: shared noise lives in `super::stylize` (same donor
//! original). Time (`seconds`, clip progress) is resolved at evaluation
//! from clip-local time; kernels receive resolved scalars plus the raw
//! noise inputs (`t`, frequency, seed) and stay deterministic. Warps sample
//! transparent outside (donor `transformed`/`warp_opt`), via the host
//! zero-pad sampler — documented at each kernel.
//!
//! Deliberately NOT adopted here: `auto_reframe` and `warp_stabilizer`
//! need multi-frame source access and analysis caches (temporal
//! interface, separate wave). `move`/`camera_shake` motion blur renders
//! N=5 taps (donor `motion_blurred`), precomputed span at evaluation.

use super::stylize::noise3;

/// Easing curves for the donor `EASINGS` (`mod.rs:429-437`): Linear,
/// Ease In, Ease Out, Ease In and Out.
pub fn ease(kind: u32, t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        1 => t * t,
        2 => 1.0 - (1.0 - t) * (1.0 - t),
        3 => t * t * (3.0 - 2.0 * t),
        _ => t,
    }
}

/// Progress through the clip, donor `clip_progress` (`mod.rs:439-449`):
/// 0 at the first frame, 1 at the last; 0 when duration is unknown
/// (donor `None` env).
pub fn clip_progress(seconds: f64, clip_seconds: f64) -> f64 {
    if clip_seconds <= 1e-9 {
        0.0
    } else {
        (seconds / clip_seconds).clamp(0.0, 1.0)
    }
}

/// Smooth 1-D noise over time (−1..1), verbatim donor (`mod.rs:360-362`).
pub fn noise1(t: f64, channel: u64, seed: u64) -> f32 {
    noise3(t as f32, channel as f32 * 7.31 + 0.5, 0.37, seed)
}

/// Layered shake channel, verbatim donor `camera_shake` closure
/// (`distort.rs:310-319`).
pub fn shake_channel(t: f64, freq: f64, octaves: usize, channel: u64, seed: u64) -> f64 {
    let (mut s, mut a, mut f, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        s += noise1(t * freq * f, channel * 10 + o as u64, seed) as f64 * a;
        norm += a;
        a *= 0.5;
        f *= 2.0;
    }
    s / norm * 1.6
}

/// Grow/Shrink scale factor, donor (`distort.rs:236-240`).
pub fn grow_scale(from_pct: f64, to_pct: f64, eased: f64) -> f64 {
    (from_pct + (to_pct - from_pct) * eased) / 100.0
}

/// 2D affine as `[a b c d e f]`, donor `Affine` convention
/// (`geom/src/lib.rs:86`): (x,y) → (a·x + c·y + e, b·x + d·y + f).
pub type Affine2 = [f64; 6];

/// Compose `place`: T(cx+ox, cy+oy) · R(rot) · S(s) · T(−cx, −cy), donor
/// (`mod.rs:420-426`, `geom` composition `then_apply`).
pub fn place_matrix(cx: f64, cy: f64, ox: f64, oy: f64, s: f64, rot_deg: f64) -> Affine2 {
    // R(rot) · S(s), clockwise rotation like donor rotate_deg.
    let (sn, cs) = rot_deg.to_radians().sin_cos();
    let (a, b, c, d) = (cs * s, sn * s, -sn * s, cs * s);
    // T(cx+ox, cy+oy) ∘ (R·S) ∘ T(−cx, −cy).
    let e = -a * cx - c * cy + cx + ox;
    let f = -b * cx - d * cy + cy + oy;
    [a, b, c, d, e, f]
}

/// Inverse-map one destination pixel through a `place_matrix`, donor
/// `Affine::inverse` (`geom/src/lib.rs:134-145`); `None` when singular.
pub fn place_inverse(m: &Affine2, x: f64, y: f64) -> Option<(f64, f64)> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let (a, b, c, d) = (m[3] * inv, -m[1] * inv, -m[2] * inv, m[0] * inv);
    let e = -(a * m[4] + c * m[5]);
    let f = -(b * m[4] + d * m[5]);
    Some((a * x + c * y + e, b * x + d * y + f))
}

/// Rotate-3D inverse map, verbatim donor (`distort.rs:180-232`).
/// `None` for rays parallel to or behind the plane (render transparent).
#[allow(clippy::too_many_arguments)]
pub fn rotate_3d_map(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    ax_deg: f64,
    ay_deg: f64,
    az_deg: f64,
    z: f64,
    persp: f64,
) -> Option<(f64, f64)> {
    let (ax, ay, az) = (
        ax_deg.to_radians(),
        ay_deg.to_radians(),
        az_deg.to_radians(),
    );
    let (sx, cxr) = ax.sin_cos();
    let (sy, cy) = ay.sin_cos();
    let (sz, cz) = az.sin_cos();
    // R = Rz · Ry · Rx.
    let rx = [[1.0, 0.0, 0.0], [0.0, cxr, -sx], [0.0, sx, cxr]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let mul = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| {
        let mut o = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
            }
        }
        o
    };
    let r = mul(rz, mul(ry, rx));
    let (u, v, n) = (
        [r[0][0], r[1][0], r[2][0]],
        [r[0][1], r[1][1], r[2][1]],
        [r[0][2], r[1][2], r[2][2]],
    );
    let f = if persp <= 0.0 {
        1e7
    } else {
        w.max(h) * (0.6 + (100.0 - persp) / 100.0 * 4.0)
    };
    let c = [0.0, 0.0, f + z];
    let nc = n[0] * c[0] + n[1] * c[1] + n[2] * c[2];
    let d = [x - w / 2.0, y - h / 2.0, f];
    let den = n[0] * d[0] + n[1] * d[1] + n[2] * d[2];
    if den.abs() < 1e-12 {
        return None;
    }
    let t = nc / den;
    if t <= 0.0 {
        return None;
    }
    let l = [d[0] * t - c[0], d[1] * t - c[1], d[2] * t - c[2]];
    let su = l[0] * u[0] + l[1] * u[1] + l[2] * u[2];
    let sv = l[0] * v[0] + l[1] * v[1] + l[2] * v[2];
    Some((su + w / 2.0, sv + h / 2.0))
}

/// Back-face test for `hide_back`, donor (`distort.rs:210-214`):
/// the plane normal's z after rotation (az-independent).
pub fn rotate_3d_back_face(ax_deg: f64, ay_deg: f64) -> bool {
    let (ax, ay) = (ax_deg.to_radians(), ay_deg.to_radians());
    let (sx, cxr) = ax.sin_cos();
    let (sy, cy) = ay.sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, cxr, -sx], [0.0, sx, cxr]];
    let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let n_2 = ry[2][0] * rx[0][2] + ry[2][1] * rx[1][2] + ry[2][2] * rx[2][2];
    n_2 < 0.0
}

/// Spacer box geometry, donor (`distort.rs:334-344`).
/// Returns `(box_w, box_h, scale, draw_w, draw_h, x0, y0)`.
pub fn spacer_box(
    w: f64,
    h: f64,
    l: f64,
    t: f64,
    r: f64,
    b: f64,
) -> (f64, f64, f64, f64, f64, f64, f64) {
    let (bw, bh) = ((w - l - r).max(1.0), (h - t - b).max(1.0));
    let s = (bw / w).min(bh / h);
    let (dw, dh) = (w * s, h * s);
    let (x0, y0) = (l + (bw - dw) / 2.0, t + (bh - dh) / 2.0);
    (bw, bh, s, dw, dh, x0, y0)
}

/// Signed distance to a rounded rectangle, verbatim donor
/// (`distort.rs:362-370`).
#[inline]
pub fn round_rect_sdf(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
    let (qx, qy) = ((px - cx).abs() - hx, (py - cy).abs() - hy);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    outside + qx.max(qy).min(0.0) - r
}

/// Rounded-rectangle alpha coverage, donor `round_rect_alpha`
/// (`distort.rs:372-386`, `feather = 0` here as in `spacer`).
#[inline]
pub fn round_rect_coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_curves_match_donor() {
        assert_eq!(ease(0, 0.5), 0.5);
        assert_eq!(ease(1, 0.5), 0.25);
        assert_eq!(ease(2, 0.5), 0.75);
        assert_eq!(ease(3, 0.5), 0.5);
        assert_eq!(ease(9, 0.3), 0.3);
    }

    #[test]
    fn progress_clamps_and_defaults_to_zero() {
        assert_eq!(clip_progress(5.0, 10.0), 0.5);
        assert_eq!(clip_progress(99.0, 10.0), 1.0);
        assert_eq!(clip_progress(5.0, 0.0), 0.0);
    }

    #[test]
    fn noise1_stays_in_range_and_varies() {
        let a = noise1(1.7, 0, 3);
        let b = noise1(4.2, 0, 3);
        assert!(a >= -1.0 && a <= 1.0);
        assert!(b >= -1.0 && b <= 1.0);
        assert!((a - b).abs() > 1e-4);
    }

    #[test]
    fn place_identity_roundtrips() {
        let m = place_matrix(16.0, 16.0, 0.0, 0.0, 1.0, 0.0);
        let (u, v) = place_inverse(&m, 10.5, 20.5).unwrap();
        assert!((u - 10.5).abs() < 1e-9);
        assert!((v - 20.5).abs() < 1e-9);
    }

    #[test]
    fn place_offset_shifts_source() {
        // Offset (+4, 0): destination samples 4px left in the source.
        let m = place_matrix(16.0, 16.0, 4.0, 0.0, 1.0, 0.0);
        let (u, v) = place_inverse(&m, 10.5, 20.5).unwrap();
        assert!((u - 6.5).abs() < 1e-9);
        assert!((v - 20.5).abs() < 1e-9);
    }

    #[test]
    fn rotate_3d_identity_at_zero_angles() {
        let (u, v) = rotate_3d_map(30.5, 12.5, 100.0, 60.0, 0.0, 0.0, 0.0, 0.0, 50.0).unwrap();
        assert!((u - 30.5).abs() < 1e-6, "{u}");
        assert!((v - 12.5).abs() < 1e-6, "{v}");
    }

    #[test]
    fn back_face_triggers_past_90_degrees() {
        assert!(!rotate_3d_back_face(0.0, 0.0));
        assert!(rotate_3d_back_face(0.0, 120.0));
    }

    #[test]
    fn spacer_box_matches_donor_layout() {
        // 100x100 frame, 10px uniform margins: box 80x80, scale 0.8.
        let (_, _, s, dw, dh, x0, y0) = spacer_box(100.0, 100.0, 10.0, 10.0, 10.0, 10.0);
        assert_eq!((s, dw, dh, x0, y0), (0.8, 80.0, 80.0, 10.0, 10.0));
    }

    #[test]
    fn round_rect_coverage_edges() {
        assert_eq!(round_rect_coverage(-10.0), 1.0);
        assert_eq!(round_rect_coverage(10.0), 0.0);
        assert_eq!(round_rect_coverage(0.0), 0.5);
    }
}
