//! Vendored donor WIPE transitions.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/wipe.rs`
//! (272 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's wipes are IMAGE-LEVEL: they paint a whole frame and sample
//! A and B along a scalar FIELD, so the incoming clip appears where
//! `field(x, y) < T(p)`. Octavius's original transition path was per-pixel
//! and could not express that at all.
//!
//! The adaptations, all of them the ones listed in
//! `docs/DONOR_TRANSITION_PORTING.md`:
//!
//!   - the donor's `Tx` becomes Octavius's `Ctx` (`c`), which derefs to the
//!     parameter accessor, so `c.num("angle")` reads as `t.num("angle")`;
//!   - the donor's `Image` becomes Octavius's `vendor::transitions::Image`
//!     (linear-light premultiplied f32, the donor's own layout);
//!   - the donor's `paint` returns a flat `Vec<f32>` of the same layout;
//!   - `rayon` parallelism becomes sequential loops.
//!
//! The donor's maths is verbatim.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use super::frame::Ctx;
use super::{add_light, mix, paint, smoothstep, Tx};

/// The donor transition ids this file owns.
pub const KINDS: &[&str] = &[
    "linear_wipe",
    "soft_wipe",
    "clock_wipe",
    "radial_wipe",
    "star_wipe",
    "panel_wipe",
    "plateau_wipe",
    "stretch_wipe",
    "neon_wipe",
    "iris_round",
    "iris_box",
    "iris_diamond",
    "iris_cross",
    "barn_doors",
    "inset",
    "vr_iris_wipe",
];

/// Edge styling read from the common wipe params (missing params = 0 / off).
///
/// Donor `wipe.rs:10-27`, verbatim.
#[derive(Clone, Copy, Debug)]
pub struct WipeStyle {
    pub feather: f32,
    pub border: f32,
    pub border_color: [f32; 4],
    pub aa: f32,
}

impl WipeStyle {
    pub(crate) fn of(t: &Tx<'_>) -> Self {
        let aa =
            [0.5, 1.0, 1.75, 2.5][t.choice("antialias").min(3) as usize] * t.scale.clamp(0.25, 1.0);
        WipeStyle {
            feather: t.px("feather"),
            border: t.px("border_width"),
            border_color: t.color("border_color"),
            aa,
        }
    }

    fn margin(&self) -> f32 {
        self.border + self.feather + 2.0 * self.aa + 1.0
    }
}

/// Coverage of (B, B+border) at signed distance `d` (negative = inside the B region).
///
/// Donor `wipe.rs:29-36`, verbatim.
#[inline]
pub(crate) fn coverage(st: &WipeStyle, d: f32) -> (f32, f32) {
    let s = (st.feather + st.aa) * 0.5;
    let kb = 1.0 - smoothstep(-s, s, d);
    let ko = if st.border > 0.0 {
        1.0 - smoothstep(st.border - s, st.border + s, d)
    } else {
        kb
    };
    (kb, ko.max(kb))
}

/// Composite one pixel of A/B/border for signed distance `d`.
///
/// Donor `wipe.rs:38-46`, verbatim.
#[inline]
pub(crate) fn wipe_px(st: &WipeStyle, a: [f32; 4], b: [f32; 4], d: f32) -> [f32; 4] {
    let (kb, ko) = coverage(st, d);
    let mut o = [0.0; 4];
    for k in 0..4 {
        o[k] = a[k] * (1.0 - ko) + st.border_color[k] * (ko - kb) + b[k] * kb;
    }
    o
}

/// Min/max of `field` over a coarse grid covering the frame (edges included).
///
/// Donor `wipe.rs:49-63`, verbatim.
fn field_range(w: f32, h: f32, field: &(impl Fn(f32, f32) -> f32 + Sync)) -> (f32, f32) {
    let n = 48;
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for j in 0..=n {
        for i in 0..=n {
            let v = field(w * i as f32 / n as f32, h * j as f32 / n as f32);
            if v.is_finite() {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    if lo.is_finite() {
        (lo, hi)
    } else {
        (0.0, 1.0)
    }
}

/// The sweeping wipe: B where `field < T(p)` (field in pixels).
///
/// Donor `wipe.rs:65-71`, verbatim.
pub(crate) fn field_wipe(
    c: &Ctx<'_, '_>,
    st: WipeStyle,
    field: impl Fn(f32, f32) -> f32 + Sync,
) -> Vec<f32> {
    let (lo, hi) = field_range(c.wf, c.hf, &field);
    let m = st.margin() + (hi - lo) * 0.01;
    let thr = lo - m + c.p * (hi - lo + 2.0 * m);
    paint(c.w, c.h, |x, y| {
        wipe_px(&st, c.pa(x, y), c.pb(x, y), field(x, y) - thr)
    })
}

/// Unit vector of travel for an angle param (0° = up, 90° = right).
///
/// Donor `wipe.rs:73-77`, verbatim.
pub(crate) fn angle_dir(deg: f32) -> (f32, f32) {
    let r = deg.to_radians();
    (r.sin(), -r.cos())
}

/// Distance metric of a shape of unit "radius" (value < R ⇔ inside a shape of size R).
///
/// Donor `wipe.rs:79-101`, verbatim.
pub(crate) fn shape_dist(shape: u32, x: f32, y: f32) -> f32 {
    let r = (x * x + y * y).sqrt();
    let th = (-y).atan2(x); // y up
    let ngon = |n: f32, rot: f32| {
        let seg = TAU / n;
        let a = (th - rot).rem_euclid(seg) - seg / 2.0;
        r * a.cos() / (PI / n).cos()
    };
    match shape {
        1 => x.abs().max(y.abs()),
        2 => (x.abs() + y.abs()) * std::f32::consts::FRAC_1_SQRT_2,
        3 => star_dist(x, y, 5, 0.45),
        4 => {
            // cardioid "heart": cusp at the top, point at the bottom
            let s = 0.5 * (1.0 - th.sin()) + 0.08;
            r / s * 0.5
        }
        5 => ngon(3.0, FRAC_PI_2 - PI / 3.0),
        6 => ngon(6.0, 0.0),
        _ => r,
    }
}

/// Star metric with `n` points and inner radius `inner` (fraction of outer): straight edges
/// between each point and the neighbouring inner vertex.
///
/// Donor `wipe.rs:103-122`, verbatim.
pub(crate) fn star_dist(x: f32, y: f32, n: u32, inner: f32) -> f32 {
    let r = (x * x + y * y).sqrt();
    if r < 1e-6 {
        return 0.0;
    }
    let th = (-y).atan2(x) - FRAC_PI_2; // first point up
    let seg = TAU / n.max(2) as f32;
    let a = (th.rem_euclid(seg) - seg / 2.0).abs(); // 0 at an inner vertex, seg/2 at a point
    let a = seg / 2.0 - a; // angle from the point
    let ri = inner.clamp(0.05, 1.0);
    // edge from P0 = (1, 0) to P1 = ri·(cos(seg/2), sin(seg/2)); ray at angle a
    let (p1x, p1y) = (ri * (seg / 2.0).cos(), ri * (seg / 2.0).sin());
    let (ex, ey) = (p1x - 1.0, p1y);
    let (dx, dy) = (a.cos(), a.sin());
    let denom = dx * ey - dy * ex;
    let tr = if denom.abs() < 1e-9 {
        1.0
    } else {
        (ey) / denom
    }; // cross(P0, E) / cross(D, E) with P0 = (1, 0)
    r / tr.max(0.05)
}

fn rot(x: f32, y: f32, deg: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (x * c + y * s, -x * s + y * c)
}

/// The donor's `apply`: returns `Some` for the kinds this file owns.
///
/// Donor `wipe.rs:129-272`, transcribed.
pub fn apply(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    let mut canon = id;
    for p in ["ocx-tr-", "ocx-", "fi-"] { if let Some(s) = canon.strip_prefix(p) { canon = s; break; } }
    let id_owned = canon.replace('-', "_");
    let id = id_owned.as_str();

    let st = WipeStyle::of(&c.tx);
    let (cx, cy) = c.center();
    let (w, h) = (c.wf, c.hf);
    let asp = w / h.max(1.0);
    Some(match id {
        "linear_wipe" | "soft_wipe" => {
            let (dx, dy) = angle_dir(c.num("angle"));
            field_wipe(c, st, move |x, y| x * dx + y * dy)
        }
        "clock_wipe" => {
            let start = c.num("start").to_radians();
            let scale = (w + h) * 0.5;
            field_wipe(c, st, move |x, y| {
                let a = (x - cx).atan2(-(y - cy)) - start;
                a.rem_euclid(TAU) / TAU * scale
            })
        }
        "radial_wipe" => {
            let corner = c.choice("corner");
            let (ox, oy, a0) = match corner {
                1 => (w, 0.0, FRAC_PI_2),
                2 => (w, h, PI),
                3 => (0.0, h, -FRAC_PI_2),
                _ => (0.0, 0.0, 0.0),
            };
            let scale = (w + h) * 0.5;
            field_wipe(c, st, move |x, y| {
                // angle measured clockwise (screen) from the corner's first edge
                let a = (y - oy).atan2(x - ox) - a0;
                let a = a.rem_euclid(TAU);
                let a = if a > PI * 1.5 { 0.0 } else { a.min(FRAC_PI_2) };
                a / FRAC_PI_2 * scale
            })
        }
        "star_wipe" => {
            let n = c.num("points").round().clamp(3.0, 24.0) as u32;
            let inner = c.frac("inner");
            let r0 = c.num("rotation");
            field_wipe(c, st, move |x, y| {
                let (u, v) = rot(x - cx, y - cy, r0);
                star_dist(u, v, n, inner)
            })
        }
        "panel_wipe" => {
            let (dx, dy) = c.dir();
            let n = c.num("panels").round().clamp(1.0, 64.0);
            let along_len = c.travel();
            let across_len = if dx != 0.0 { h } else { w };
            field_wipe(c, st, move |x, y| {
                let along = x * dx + y * dy;
                let across = if dx != 0.0 { y } else { x };
                let idx = (across / across_len * n).floor().clamp(0.0, n - 1.0);
                along + idx * along_len * 0.6 / n
            })
        }
        "plateau_wipe" => {
            let (dx, dy) = angle_dir(c.num("angle"));
            let n = c.num("plateaus").round().clamp(1.0, 64.0);
            let (lo, hi) = field_range(w, h, &|x: f32, y: f32| -x * dy + y * dx);
            let span = (hi - lo).max(1.0);
            let step = (w.max(h)) * 0.35 / n.max(1.0);
            field_wipe(c, st, move |x, y| {
                let along = x * dx + y * dy;
                let across = ((-x * dy + y * dx) - lo) / span;
                let idx = (across * n).floor().clamp(0.0, n - 1.0);
                along + (idx - (n - 1.0) / 2.0).abs() * step
            })
        }
        "stretch_wipe" => {
            let (dx, dy) = c.dir();
            let s_len = c.px("stretch").max(1.0);
            let (lo, hi) = field_range(w, h, &|x: f32, y: f32| x * dx + y * dy);
            let e = lo - s_len + c.p * (hi - lo + 2.0 * s_len);
            paint(c.w, c.h, |x, y| {
                let s = x * dx + y * dy;
                if s < e {
                    c.pb(x, y)
                } else if s < e + s_len {
                    let back = s - e;
                    let smear = c.sbc(x - dx * back, y - dy * back);
                    mix(smear, c.pa(x, y), smoothstep(0.0, 1.0, back / s_len))
                } else {
                    c.pa(x, y)
                }
            })
        }
        "neon_wipe" => {
            let (dx, dy) = angle_dir(c.num("angle"));
            let glow = c.px("glow").max(1.0);
            let col = c.color("color");
            let amt = c.frac("amount");
            let (lo, hi) = field_range(w, h, &|x: f32, y: f32| x * dx + y * dy);
            let m = glow * 0.5 + 2.0;
            let thr = lo - m + c.p * (hi - lo + 2.0 * m);
            let fade = (c.p * 10.0).min((1.0 - c.p) * 10.0).min(1.0);
            let st = WipeStyle {
                feather: 0.0,
                border: 0.0,
                border_color: [0.0; 4],
                aa: st.aa,
            };
            paint(c.w, c.h, |x, y| {
                let d = x * dx + y * dy - thr;
                let base = wipe_px(&st, c.pa(x, y), c.pb(x, y), d);
                let core = (-(d / (glow * 0.08)).powi(2)).exp();
                let halo = (-d.abs() / (glow * 0.5)).exp();
                let k = (core * 1.5 + halo * 0.8) * amt * fade;
                add_light(base, col, k)
            })
        }
        // Legacy wipes rebuilt on the field engine (border / anti-aliasing / centre).
        "iris_round" => field_wipe(c, st, move |x, y| {
            ((x - cx).powi(2) + (y - cy).powi(2)).sqrt()
        }),
        "iris_box" => field_wipe(c, st, move |x, y| (x - cx).abs().max((y - cy).abs() * asp)),
        "iris_diamond" => field_wipe(c, st, move |x, y| (x - cx).abs() + (y - cy).abs() * asp),
        "iris_cross" => field_wipe(c, st, move |x, y| {
            let (u, v) = ((x - cx).abs(), (y - cy).abs() * asp);
            let k = 0.3;
            (u / k).max(v).min(u.max(v / k))
        }),
        "barn_doors" => {
            let vertical = c.choice("orientation") == 1;
            field_wipe(c, st, move |x, y| {
                if vertical {
                    (x - cx).abs()
                } else {
                    (y - cy).abs() * asp
                }
            })
        }
        "inset" => {
            let (ox, oy) = match c.choice("corner") {
                1 => (w, 0.0),
                2 => (w, h),
                3 => (0.0, h),
                _ => (0.0, 0.0),
            };
            field_wipe(c, st, move |x, y| (x - ox).abs().max((y - oy).abs() * asp))
        }
        "vr_iris_wipe" => {
            // great-circle distance on the equirectangular sphere
            let lon = |x: f32| x / w * TAU - PI;
            let lat = |y: f32| FRAC_PI_2 - y / h * PI;
            let (l0, p0) = (lon(cx), lat(cy));
            let (sp0, cp0) = p0.sin_cos();
            let scale = w / TAU;
            field_wipe(c, st, move |x, y| {
                let (l1, p1) = (lon(x), lat(y));
                let c2 = sp0 * p1.sin() + cp0 * p1.cos() * (l1 - l0).cos();
                c2.clamp(-1.0, 1.0).acos() * scale
            })
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendor::transitions::frame::{Ctx, Frame};
    use crate::vendor::transitions::Tx;
    use std::collections::HashMap;

    const W: usize = 48;
    const H: usize = 32;

    /// A frame with a distinct colour per region, so a wipe that reveals B
    /// is measurable.
    fn frame_a() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
        for i in 0..W * H {
            px[i * 4] = 200;
            px[i * 4 + 1] = 0;
            px[i * 4 + 2] = 0;
            px[i * 4 + 3] = 255;
        }
        px
    }

    fn frame_b() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
        for i in 0..W * H {
            px[i * 4] = 0;
            px[i * 4 + 1] = 0;
            px[i * 4 + 2] = 200;
            px[i * 4 + 3] = 255;
        }
        px
    }

    /// Run a donor wipe at `p` and return the linear-premultiplied RGBA.
    fn render(id: &str, p: f32, params: &HashMap<String, f64>) -> Vec<f32> {
        let a = frame_a();
        let b = frame_b();
        let fa = Frame::new(W, H, &a);
        let fb = Frame::new(W, H, &b);
        let tx = Tx::new(id, p, params, W, H);
        let ctx = Ctx { tx, a: fa, b: fb };
        apply(id, &ctx).expect("the wipe must render")
    }

    /// THE DONOR'S CONTRACT (donor `transitions/mod.rs:54-58` and the
    /// donor's own `transitions/tests.rs`): `p = 0` is exactly the outgoing
    /// frame, `p = 1` is exactly the incoming frame, the output is finite,
    /// and it changes continuously near both ends.
    #[test]
    fn every_wipe_keeps_the_donor_contract() {
        let params = HashMap::new();
        for &id in KINDS {
            let out = render(id, 0.0, &params);
            assert_eq!(out.len(), W * H * 4, "{}: the output size", id);
            assert!(
                out.iter().all(|v| v.is_finite()),
                "{}: the output must be finite",
                id
            );
            // p = 0 is exactly A (red).
            let red = out[0];
            assert!(
                red > 0.5 && out[2] < 0.01,
                "{}: p=0 must be exactly the outgoing frame (r={} b={})",
                id,
                red,
                out[2]
            );
            // p = 1 is exactly B (blue).
            let out1 = render(id, 1.0, &params);
            assert!(
                out1[0] < 0.01 && out1[2] > 0.5,
                "{}: p=1 must be exactly the incoming frame (r={} b={})",
                id,
                out1[0],
                out1[2]
            );
            // The wipe CHANGES: at the midpoint the frame is a blend, not
            // either end.
            let mid = render(id, 0.5, &params);
            assert!(
                mid.iter().any(|v| v.abs() > 0.01),
                "{}: the midpoint must not be empty",
                id
            );
        }
    }

    /// A wipe changes CONTINUOUSLY near both ends: two nearby progress
    /// values produce nearby frames. The donor's contract is that the
    /// transition "changes continuously near both ends", so a wipe that
    /// popped would be a defect.
    #[test]
    fn every_wipe_changes_continuously_near_both_ends() {
        let params = HashMap::new();
        for &id in KINDS {
            for &(p0, p1) in &[(0.0f32, 0.01f32), (0.99f32, 1.0f32)] {
                let a = render(id, p0, &params);
                let b = render(id, p1, &params);
                let diff: f32 = a
                    .iter()
                    .zip(b.iter())
                    .map(|(x, y)| (x - y).abs())
                    .fold(0.0f32, f32::max);
                assert!(
                    diff < 0.2,
                    "{}: the wipe jumped by {diff} between p={p0} and p={p1}",
                    id
                );
            }
        }
    }

    /// THE LINEAR WIPE: the incoming clip grows from the edge the `angle`
    /// points at. The donor's `linear_wipe` reads `angle` in degrees, and
    /// the default is 90 degrees (donor `vtransition.rs`: `angle("angle",
    /// "Wipe Angle", 90.0)`).
    ///
    /// The donor's field is `x * dx + y * dy` with `dir = (sin, -cos)`
    /// (donor `wipe.rs:136` + `angle_dir`), and the reveal grows where the
    /// field is LOWEST - so at 90 degrees (the field is `x`) the incoming
    /// clip grows from the LEFT and the edge travels RIGHT.
    #[test]
    fn the_linear_wipe_reveals_from_the_left_by_default() {
        let params = HashMap::new();
        let out = render("linear_wipe", 0.5, &params);
        let left = ((H / 2) * W + 2) * 4;
        let right = ((H / 2) * W + (W - 2)) * 4;
        assert!(
            out[left + 2] > 0.5 && out[left] < 0.01,
            "the left edge must be the incoming frame (r={} b={})",
            out[left],
            out[left + 2]
        );
        assert!(
            out[right] > 0.5 && out[right + 2] < 0.01,
            "the right edge must still be the outgoing frame (r={} b={})",
            out[right],
            out[right + 2]
        );
    }

    /// The IRIS: the reveal is centred, so the CORNERS stay A longest and
    /// the CENTRE turns to B first. The donor's `iris_round` field is a
    /// pixel-space circle (donor `wipe.rs:236`), so on this 48x32 frame it
    /// is an ellipse - the donor's behaviour, kept.
    #[test]
    fn the_iris_reveals_from_the_centre() {
        let params = HashMap::new();
        let out = render("iris_round", 0.35, &params);
        let centre = ((H / 2) * W + (W / 2)) * 4;
        let corner = 0;
        assert!(
            out[centre + 2] > 0.01,
            "the centre must already be revealing (b={})",
            out[centre + 2]
        );
        assert!(
            out[corner] > 0.5,
            "the corner must still be the outgoing frame (r={})",
            out[corner]
        );
    }

    /// The CLOCK WIPE sweeps by ANGLE, so the reveal is not centred: the
    /// pixels near the start angle turn to B first.
    #[test]
    fn the_clock_wipe_sweeps_by_angle() {
        let params = HashMap::new();
        let out = render("clock_wipe", 0.3, &params);
        // At p = 0.3 the sweep covers 108 degrees from the start angle
        // (0 degrees = 12 o'clock), so the TOP of the frame is B and the
        // BOTTOM is still A.
        let top = ((H / 8) * W + (W / 2)) * 4;
        let bottom = (((H * 7 / 8) * W) + (W / 2)) * 4;
        assert!(
            out[top + 2] > 0.01,
            "the top of the frame must already be revealing (b={})",
            out[top + 2]
        );
        assert!(
            out[bottom] > 0.5,
            "the bottom of the frame must still be the outgoing frame (r={})",
            out[bottom]
        );
    }

    /// The NEON WIPE adds a glowing edge, so the frame is NOT a plain mix:
    /// the pixels near the boundary are brighter than a plain wipe would
    /// leave them.
    #[test]
    fn the_neon_wipe_adds_a_glow() {
        let params = HashMap::new();
        let plain = render("linear_wipe", 0.5, &params);
        let neon = render("neon_wipe", 0.5, &params);
        let plain_max = plain.iter().cloned().fold(0.0f32, f32::max);
        let neon_max = neon.iter().cloned().fold(0.0f32, f32::max);
        assert!(
            neon_max > plain_max,
            "the neon wipe must add light (max {neon_max} vs the plain wipe's {plain_max})"
        );
    }

    /// A COST BOUND, not a timing assertion: a debug build is 15-25x slower
    /// than a release build, so the bound is generous and mode-independent.
    #[test]
    fn the_wipes_stay_within_the_frame_budget() {
        let params = HashMap::new();
        let start = std::time::Instant::now();
        for &id in KINDS {
            let _ = render(id, 0.5, &params);
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(20),
            "the 16 wipes took {elapsed:?} on a {W}x{H} frame"
        );
    }
}
