//! Vendored donor math: Batch-5/6 generate + gpufx adoptions.
//!
//! Batch 5 (generate, `filmcraft-main/crates/render/src/effects.rs`):
//! * grid `408-429`, circle `387-406`, replicate `186-197`,
//!   median dispatch `103-104` + `median()` `849-867`, ramp `368-386` with
//!   `fill_over` `474-486`.
//! Batch 6 (gpufx, `filmcraft-main/crates/render/src/gpufx.rs`):
//! * crop eval `323-340` + `crop_px` (`effects.rs:513-528`),
//!   edge_feather eval `341-344`, leave_color eval `251-258` + apply
//!   `521-532`, change_to_color eval `260-268` + apply `533-543`,
//!   transform eval `345-369` + `resample`/`minifies` `202-220`.
//! 2-D affine convention (`filmcraft-main/crates/geom/src/lib.rs:86-145`):
//! `[a c e; b d f]`, clockwise-deg rotation, `then_apply` = self ∘ other.
//!
//! Donor defs: grid/circle/replicate/median/ramp
//! (`filmcraft-main/crates/project/src/effect.rs:573,591,741-775`),
//! crop/edge_feather/transform/mirror/offset (`effect.rs:585-636`),
//! leave_color/change_to_color (`effect.rs:376-397`).
//!
//! Adaptation: the donor runs on linear-light premultiplied `f32`. Paint
//! kernels (grid/circle/ramp) load the frame with `load_linear_premult`,
//! run the donor pixel loop verbatim (donor `dec()` colors =
//! `srgb_to_linear`), and store back. Colors arrive 0..255 sRGB
//! (EffectParams convention) and are normalized + linearized. Replicate
//! resamples through the host clamped bilinear (donor
//! `sample_bilinear_clamped`; RGB already interpolates in linear via LUT).
//! Median runs per-channel on the linear premultiplied buffer, verbatim
//! donor `median()` with clamped edges. `px_scale` is 1 (native resolution).

use super::color::{linear_to_srgb, srgb_to_linear};
use super::keying::{hsl_to_rgb, rgb_to_hsl};
use crate::{load_linear_premult, store_linear_premult};
use rayon::prelude::*;

/// Normalize a 0..255 sRGB channel triple to 0..1.
fn norm255(c: [f32; 3]) -> [f32; 3] {
    if c[0] > 1.0 || c[1] > 1.0 || c[2] > 1.0 {
        [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0]
    } else {
        c
    }
}

/// Grid (`effects.rs:408-429`): centered grid lines of `border` px over
/// `size`-px cells, `color` at `opacity`.
pub fn grid(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    size_px: f32,
    border_px: f32,
    color_255: [f32; 3],
    opacity_pct: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let size = size_px.max(1.0);
    let border = border_px.max(0.0);
    let c = norm255(color_255);
    let lc = [
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
    ];
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    if op <= 0.0 {
        return;
    }
    let (w, _h) = (width as usize, height as usize);
    let (ox, oy) = (width as f32 / 2.0, height as f32 / 2.0);
    let Ok(mut px) = load_linear_premult(pixels) else { return; };
    px.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                // Donor: mirrored modulo distance to the cell edge.
                let gx =
                    ((x as f32 - ox).rem_euclid(size)).min(size - (x as f32 - ox).rem_euclid(size));
                let gy =
                    ((y as f32 - oy).rem_euclid(size)).min(size - (y as f32 - oy).rem_euclid(size));
                let a = (border * 0.5 - gx.min(gy) + 0.5).clamp(0.0, 1.0) * op;
                if a > 0.0 {
                    let p = &mut row[x * 4..x * 4 + 4];
                    for k in 0..3 {
                        p[k] = lc[k] * a + p[k] * (1.0 - a);
                    }
                    p[3] = a + p[3] * (1.0 - a);
                }
            }
        });
    store_linear_premult(pixels, &px);
}

/// Circle (`effects.rs:387-406`): filled disc at (`cx`,`cy`) px, radius px.
pub fn circle(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    cx_px: f32,
    cy_px: f32,
    radius_px: f32,
    color_255: [f32; 3],
    opacity_pct: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let c = norm255(color_255);
    let lc = [
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
    ];
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    if op <= 0.0 || radius_px < 0.5 {
        return;
    }
    let w = width as usize;
    let Ok(mut px) = load_linear_premult(pixels) else { return; };
    px.par_chunks_exact_mut(w * 4)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                let d = (x as f32 + 0.5 - cx_px).hypot(y as f32 + 0.5 - cy_px);
                let a = (radius_px - d + 0.5).clamp(0.0, 1.0) * op;
                if a > 0.0 {
                    let p = &mut row[x * 4..x * 4 + 4];
                    for k in 0..3 {
                        p[k] = lc[k] * a + p[k] * (1.0 - a);
                    }
                    p[3] = a + p[3] * (1.0 - a);
                }
            }
        });
    store_linear_premult(pixels, &px);
}

/// Replicate (`effects.rs:186-197`): `count`×`count` tiled copies.
/// Operates on straight sRGB bytes with clamped bilinear (donor clamps too).
pub fn replicate(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    count: usize,
    sample: impl Fn(&[u8], u32, u32, f64, f64) -> (u8, u8, u8, u8) + Sync,
) {
    if width == 0 || height == 0 {
        return;
    }
    let n = count.clamp(1, 16);
    if n == 1 {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    let src = pixels.to_vec();
    for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
        for x in 0..w {
            let u = (x * n) % w;
            let v = (y * n) % h;
            // Donor: (u + 0.5 + (n−1)·0.5/n, v + 0.5), clamped.
            let (r, g, b, a) = sample(
                &src,
                width,
                height,
                u as f64 + 0.5 + (n as f64 - 1.0) * 0.5 / n as f64,
                v as f64 + 0.5,
            );
            row[x * 4..x * 4 + 4].copy_from_slice(&[r, g, b, a]);
        }
    }
}

/// Median (`effects.rs:849-867`): per-channel box median radius 0..4 with
/// clamped edges, on the linear premultiplied buffer.
pub fn median(pixels: &mut [u8], width: u32, height: u32, radius: isize) {
    if width == 0 || height == 0 {
        return;
    }
    let r = radius.clamp(0, 4);
    if r == 0 {
        return;
    }
    let (w, h) = (width as isize, height as isize);
    let Ok(mut px) = load_linear_premult(pixels) else { return; };
    let src = px.clone();
    let at = |x: isize, y: isize, k: usize| -> f32 {
        let cx = x.clamp(0, w - 1) as usize;
        let cy = y.clamp(0, h - 1) as usize;
        src[(cy * w as usize + cx) * 4 + k]
    };
    let mut buf = Vec::with_capacity((2 * r + 1) as usize * (2 * r + 1) as usize);
    for (y, row) in px.chunks_exact_mut(width as usize * 4).enumerate() {
        for x in 0..width as usize {
            for k in 0..4 {
                buf.clear();
                for dy in -r..=r {
                    for dx in -r..=r {
                        buf.push(at(x as isize + dx, y as isize + dy, k));
                    }
                }
                let mid = buf.len() / 2;
                buf.select_nth_unstable_by(mid, |a: &f32, b: &f32| a.total_cmp(b));
                row[x * 4 + k] = buf[mid];
            }
        }
    }
    store_linear_premult(pixels, &px);
}

/// Ramp (`effects.rs:368-386` + `fill_over` `474-486`): linear/radial
/// gradient between two colors, blended with the original by `blend`.
#[allow(clippy::too_many_arguments)]
pub fn ramp(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    start_x: f32,
    start_y: f32,
    start_255: [f32; 3],
    end_x: f32,
    end_y: f32,
    end_255: [f32; 3],
    radial: bool,
    blend_pct: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let norm = |c: [f32; 3]| {
        let c = norm255(c);
        [
            srgb_to_linear(c[0]),
            srgb_to_linear(c[1]),
            srgb_to_linear(c[2]),
        ]
    };
    let (sc, ec) = (norm(start_255), norm(end_255));
    // Donor `fill_over(img, 1 − blend, …)`.
    let op = 1.0 - (blend_pct / 100.0).clamp(0.0, 1.0);
    if op <= 0.0 {
        return;
    }
    let (vx, vy) = (end_x - start_x, end_y - start_y);
    let len2 = (vx * vx + vy * vy).max(1e-9);
    let len = len2.sqrt();
    let w = width as usize;
    let Ok(mut px) = load_linear_premult(pixels) else { return; };
    for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = if radial {
                ((fx - start_x).hypot(fy - start_y) / len).clamp(0.0, 1.0)
            } else {
                (((fx - start_x) * vx + (fy - start_y) * vy) / len2).clamp(0.0, 1.0)
            };
            let p = &mut row[x * 4..x * 4 + 4];
            for k in 0..3 {
                let c = sc[k] + (ec[k] - sc[k]) * t;
                p[k] = c * op + p[k] * (1.0 - op);
            }
            p[3] = op + p[3] * (1.0 - op);
        }
    }
    store_linear_premult(pixels, &px);
}

// ──────────────────────────────────────────────────── Batch 6 (gpufx) ──

/// 2-D affine `[a c e; b d f]` (donor `filmcraft_geom::Affine`), mapping
/// `(x, y) → (a·x + c·y + e, b·x + d·y + f)`.
#[derive(Debug, Clone, Copy)]
pub struct Affine2 {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Affine2 {
    pub fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }
    pub fn translate(x: f64, y: f64) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::identity()
        }
    }
    pub fn scale(sx: f64, sy: f64) -> Self {
        Self {
            a: sx,
            d: sy,
            ..Self::identity()
        }
    }
    /// Clockwise-on-screen rotation (donor `rotate_deg`, `geom:112-115`).
    pub fn rotate_deg(deg: f64) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        Self {
            a: c,
            b: s,
            c: -s,
            d: c,
            ..Self::identity()
        }
    }
    /// `self ∘ o`: apply `o` first, then `self` (donor `then_apply`).
    pub fn then_apply(&self, o: &Affine2) -> Affine2 {
        Affine2 {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }
    /// Donor `inverse` (`geom:134-145`): `None` below 1e-12 determinant.
    pub fn inverse(&self) -> Option<Affine2> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-12 {
            return None;
        }
        let inv = 1.0 / det;
        let (a, b, c, d) = (self.d * inv, -self.b * inv, -self.c * inv, self.a * inv);
        Some(Affine2 {
            a,
            b,
            c,
            d,
            e: -(a * self.e + c * self.f),
            f: -(b * self.e + d * self.f),
        })
    }
    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

/// Crop rectangle fade (`effects.rs:513-528`): alpha fades toward the edges
/// of `x0..x1 × y0..y1` over `feather` px inside it (half-pixel AA edge when
/// 0). Verbatim donor `crop_px`, including the all-4-channels scale which is
/// identical on straight-alpha bytes.
pub fn crop_rect_alpha(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    feather: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let fe = feather.max(0.0);
    let w = width as usize;
    for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
        let py = y as f32 + 0.5;
        for x in 0..w {
            let px = x as f32 + 0.5;
            let d = (px - x0).min(x1 - px).min(py - y0).min(y1 - py);
            let a = if fe > 0.0 {
                (d / fe).clamp(0.0, 1.0)
            } else {
                (d + 0.5).clamp(0.0, 1.0)
            };
            if a < 1.0 {
                for v in &mut row[x * 4..x * 4 + 4] {
                    *v = (*v as f32 * a) as u8;
                }
            }
        }
    }
}

/// Leave Color (`gpufx.rs:521-532`): pixels near `key` (hue distance) keep
/// color, the rest decay to luma by `amount`. Hue is read on sRGB (donor
/// `enc`), the luma mix runs in linear light (donor `luma709` on linear).
pub fn leave_color(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    key_255: [f32; 3],
    amount_pct: f32,
    tolerance_pct: f32,
    softness: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let kc = norm255(key_255);
    let kh = rgb_to_hsl(kc[0], kc[1], kc[2])[0];
    let amt = (amount_pct / 100.0).clamp(0.0, 1.0);
    if amt <= 0.0 {
        return;
    }
    let tol = tolerance_pct / 100.0;
    let soft = (softness / 100.0 + 1e-4).max(1e-4);
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    for p in buf.chunks_exact_mut(4) {
        let a = p[3];
        if a <= 1e-6 {
            continue;
        }
        let un = [p[0] / a, p[1] / a, p[2] / a];
        let ec = [
            linear_to_srgb(un[0].max(0.0)),
            linear_to_srgb(un[1].max(0.0)),
            linear_to_srgb(un[2].max(0.0)),
        ];
        let h = rgb_to_hsl(ec[0], ec[1], ec[2])[0];
        let d = (h - kh).abs().min(1.0 - (h - kh).abs()) * 2.0;
        let keep = 1.0 - ((d - tol) / soft).clamp(0.0, 1.0);
        let l = 0.2126 * un[0] + 0.7152 * un[1] + 0.0722 * un[2];
        let k = amt * (1.0 - keep);
        p[0] = (un[0] + (l - un[0]) * k) * a;
        p[1] = (un[1] + (l - un[1]) * k) * a;
        p[2] = (un[2] + (l - un[2]) * k) * a;
    }
    store_linear_premult(pixels, &buf);
}

/// Change to Color (`gpufx.rs:533-543`): rotates hues near `from` toward
/// `to`, weighted by the hue-distance ramp. sRGB hue domain, linear-light
/// storage — verbatim donor stage order.
pub fn change_to_color(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    from_255: [f32; 3],
    to_255: [f32; 3],
    hue_tol_pct: f32,
    softness_pct: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let (fc, tc) = (norm255(from_255), norm255(to_255));
    let fh = rgb_to_hsl(fc[0], fc[1], fc[2])[0];
    let th = rgb_to_hsl(tc[0], tc[1], tc[2])[0];
    let tol = hue_tol_pct / 100.0;
    let soft = (softness_pct / 100.0 * 0.3 + 1e-4).max(1e-4);
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    for p in buf.chunks_exact_mut(4) {
        let a = p[3];
        if a <= 1e-6 {
            continue;
        }
        let un = [p[0] / a, p[1] / a, p[2] / a];
        let ec = [
            linear_to_srgb(un[0].max(0.0)),
            linear_to_srgb(un[1].max(0.0)),
            linear_to_srgb(un[2].max(0.0)),
        ];
        let mut hsl = rgb_to_hsl(ec[0], ec[1], ec[2]);
        let d = (hsl[0] - fh).abs().min(1.0 - (hsl[0] - fh).abs());
        let w = 1.0 - ((d - tol) / soft).clamp(0.0, 1.0);
        if w <= 0.0 {
            continue;
        }
        hsl[0] = (hsl[0] + (th - fh) * w).rem_euclid(1.0);
        let o = hsl_to_rgb(hsl[0], hsl[1], hsl[2]);
        // Donor `dec()`: back to linear, re-premultiplied.
        p[0] = srgb_to_linear(o[0].clamp(0.0, 1.0)) * a;
        p[1] = srgb_to_linear(o[1].clamp(0.0, 1.0)) * a;
        p[2] = srgb_to_linear(o[2].clamp(0.0, 1.0)) * a;
    }
    store_linear_premult(pixels, &buf);
}

/// Transform forward map (`gpufx.rs:345-369`):
/// `T(pos) · R(rot) · SK · S(sw,sh) · T(−anchor)` with
/// `SK = R(axis) · shear(tan(skew)) · R(−axis)`.
#[allow(clippy::too_many_arguments)]
pub fn transform_map(
    anchor_x: f64,
    anchor_y: f64,
    pos_x: f64,
    pos_y: f64,
    uniform: bool,
    scale_w_pct: f64,
    scale_h_pct: f64,
    skew_deg: f64,
    skew_axis_deg: f64,
    rotation_deg: f64,
) -> Affine2 {
    let sh = scale_h_pct / 100.0;
    let sw = if uniform { sh } else { scale_w_pct / 100.0 };
    let skew = skew_deg.to_radians().tan();
    let sk = Affine2::rotate_deg(skew_axis_deg)
        .then_apply(&Affine2 {
            a: 1.0,
            b: 0.0,
            c: skew,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        })
        .then_apply(&Affine2::rotate_deg(-skew_axis_deg));
    Affine2::translate(pos_x, pos_y)
        .then_apply(&Affine2::rotate_deg(rotation_deg))
        .then_apply(&sk)
        .then_apply(&Affine2::scale(sw, sh))
        .then_apply(&Affine2::translate(-anchor_x, -anchor_y))
}

// ──────────────────────────────────────────────────── Batch 7 (stylize) ──
// Sources: ellipse/checkerboard/cell_pattern/paint_bucket
// (`filmcraft-main/crates/render/src/vfx/stylize.rs:572-773`),
// bevel_alpha (`effects.rs:307-326`), alpha_glow (`vfx/lights.rs:351-383`),
// block_dissolve (`vfx/stylize.rs:341-369`).
// Donor defs (`filmcraft-main/crates/project/src/effect/vfx.rs:815-938`).

use super::stylize::over;
use super::warp::{blend_simple, hash01, smoothstep};

/// Linear interpolate three channels.
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Ellipse (`stylize.rs:664-689`): anti-aliased ring of `thickness` around
/// the normalized radius-1 ellipse, Inside Color at its core fading to
/// Outside Color; composited over the original only when `composite`.
#[allow(clippy::too_many_arguments)]
pub fn ellipse(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    cx_px: f32,
    cy_px: f32,
    width_px: f32,
    height_px: f32,
    thickness_px: f32,
    softness_pct: f32,
    inside_255: [f32; 3],
    outside_255: [f32; 3],
    composite: bool,
) {
    if width == 0 || height == 0 {
        return;
    }
    let (rx, ry) = ((width_px / 2.0).max(0.5), (height_px / 2.0).max(0.5));
    let th = thickness_px.max(0.5);
    let soft = (softness_pct / 100.0).clamp(0.0, 1.0);
    let lin = |c: [f32; 3]| {
        let c = norm255(c);
        [
            srgb_to_linear(c[0]),
            srgb_to_linear(c[1]),
            srgb_to_linear(c[2]),
        ]
    };
    let (inc, outc) = (lin(inside_255), lin(outside_255));
    let rmin = rx.min(ry);
    let w = width as usize;
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    for (y, row) in buf.chunks_exact_mut(w * 4).enumerate() {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = ((fx - cx_px) / rx, (fy - cy_px) / ry);
            let d = ((dx * dx + dy * dy).sqrt() - 1.0).abs() * rmin;
            let half = th / 2.0;
            let a = 1.0 - smoothstep(half * (1.0 - soft) - 0.5, half + 0.5, d);
            let inner = 1.0 - smoothstep(0.0, half, d);
            let col = lerp3(outc, inc, inner);
            let s = [col[0] * a, col[1] * a, col[2] * a, a];
            let p = &mut row[x * 4..x * 4 + 4];
            if composite {
                over(p, s);
            } else {
                p.copy_from_slice(&s);
            }
        }
    }
    store_linear_premult(pixels, &buf);
}

/// Checkerboard (`stylize.rs:629-661`): checker of Color and transparency
/// (mode 0), composited over (1) or blended (2-5: Normal/Add/Multiply/
/// Screen/Overlay via the donor's mode table).
#[allow(clippy::too_many_arguments)]
pub fn checkerboard(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    anchor_x_px: f32,
    anchor_y_px: f32,
    cell_w_px: f32,
    cell_h_px: f32,
    feather_px: f32,
    color_255: [f32; 3],
    opacity_pct: f32,
    mode: u32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let cw = cell_w_px.max(1.0);
    let ch = cell_h_px.max(1.0);
    let fe = feather_px.max(0.0);
    let c = norm255(color_255);
    let col = [
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
    ];
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    let w = width as usize;
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    for (y, row) in buf.chunks_exact_mut(w * 4).enumerate() {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let (u, v) = ((fx - anchor_x_px) / cw, (fy - anchor_y_px) / ch);
            let par = (u.floor() as i64 + v.floor() as i64).rem_euclid(2) as f32;
            let edge = {
                let du = (u - u.round()).abs() * cw;
                let dv = (v - v.round()).abs() * ch;
                if fe > 0.0 {
                    smoothstep(0.0, fe, du.min(dv))
                } else {
                    1.0
                }
            };
            let k = par * edge * op;
            if k <= 0.0 {
                if mode == 0 {
                    // Donor mode 0 replaces even transparent cells... with
                    // k = 0 that is transparent black.
                    let p = &mut row[x * 4..x * 4 + 4];
                    p.copy_from_slice(&[0.0, 0.0, 0.0, 0.0]);
                }
                continue;
            }
            let p = &mut row[x * 4..x * 4 + 4];
            match mode {
                0 => p.copy_from_slice(&[col[0] * k, col[1] * k, col[2] * k, k]),
                1 => over(p, [col[0] * k, col[1] * k, col[2] * k, k]),
                m => {
                    let a = p[3];
                    let base = if a > 1e-6 {
                        [p[0] / a, p[1] / a, p[2] / a]
                    } else {
                        [0.0, 0.0, 0.0]
                    };
                    let bm = [0u32, 0, 1, 3, 2, 4][m.min(5) as usize];
                    let o = lerp3(base, blend_simple(bm, base, col), k);
                    p[0] = o[0] * a;
                    p[1] = o[1] * a;
                    p[2] = o[2] * a;
                }
            }
        }
    }
    store_linear_premult(pixels, &buf);
}

/// Cell Pattern (`stylize.rs:572-626`): Worley-noise cells (Bubbles,
/// Crystals, Plates, Static Plates, Crystallize, Pillow, Mixed Crystals,
/// Tubular) with contrast/overflow shaping. The donor stores
/// `srgb_to_linear(val)`; displayed output equals `val` (EOTF cancels), so
/// the host writes `val` directly.
#[allow(clippy::too_many_arguments)]
pub fn cell_pattern(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    pattern: u32,
    invert: bool,
    contrast_pct: f32,
    overflow: u32,
    disperse: f32,
    size_px: f32,
    offset_x_px: f32,
    offset_y_px: f32,
    evolution_deg: f32,
    seed: u64,
) {
    if width == 0 || height == 0 {
        return;
    }
    let pat = pattern.min(7);
    let contrast = contrast_pct / 100.0;
    let disp = disperse.clamp(0.0, 1.5);
    let size = size_px.max(1.0);
    // Donor: evolution in radians except pattern 3 (Static Plates).
    let evo = if pat == 3 {
        0.0
    } else {
        evolution_deg.to_radians()
    };
    let w = width as usize;
    for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
        for x in 0..w {
            let (u, v) = (
                (x as f32 + 0.5 + offset_x_px) / size,
                (y as f32 + 0.5 + offset_y_px) / size,
            );
            let (ci, cj) = (u.floor() as i64, v.floor() as i64);
            let (mut f1, mut f2, mut id) = (f32::INFINITY, f32::INFINITY, 0.0f32);
            for dj in -1..=1 {
                for di in -1..=1 {
                    let (gi, gj) = (ci + di, cj + dj);
                    let ph = hash01(gi, gj, 9, seed) * std::f32::consts::TAU;
                    let jx = 0.5
                        + (hash01(gi, gj, 0, seed) - 0.5) * disp
                        + (evo + ph).cos() * 0.15 * disp;
                    let jy = 0.5
                        + (hash01(gi, gj, 1, seed) - 0.5) * disp
                        + (evo + ph).sin() * 0.15 * disp;
                    let d = ((gi as f32 + jx - u).powi(2) + (gj as f32 + jy - v).powi(2)).sqrt();
                    if d < f1 {
                        f2 = f1;
                        f1 = d;
                        id = hash01(gi, gj, 2, seed);
                    } else if d < f2 {
                        f2 = d;
                    }
                }
            }
            let mut val = match pat {
                0 => (1.0 - f1 * 1.4).max(0.0),
                1 => (f2 - f1) * 2.0,
                2 | 3 => id,
                4 => id * smoothstep(0.0, 0.12, f2 - f1),
                5 => (f2 - f1) / (f2 + f1).max(1e-4) * 2.0,
                6 => ((f2 - f1) * 2.0 + id) * 0.5,
                _ => 1.0 - smoothstep(0.0, 0.12, (f1 - 0.35).abs()),
            };
            val = (val - 0.5) * contrast + 0.5;
            val = match overflow {
                1 => 1.0 / (1.0 + (-(val - 0.5) * 4.0).exp()),
                2 => {
                    let m = val.rem_euclid(2.0);
                    if m > 1.0 {
                        2.0 - m
                    } else {
                        m
                    }
                }
                _ => val.clamp(0.0, 1.0),
            };
            if invert {
                val = 1.0 - val;
            }
            let g = (val.clamp(0.0, 1.0) * 255.0) as u8;
            row[x * 4..x * 4 + 4].copy_from_slice(&[g, g, g, 255]);
        }
    }
}

/// Paint Bucket (`stylize.rs:692-773`): 4-connected flood fill from the fill
/// point within tolerance, composited by mode (Normal/Behind/Add/Multiply/
/// Screen). Similarity is tested on sRGB + alpha (donor `enc` + alpha).
/// The 0.5px feather blur uses a radius-1 Gaussian (nearest integer).
#[allow(clippy::too_many_arguments)]
pub fn paint_bucket(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    point_x_px: f32,
    point_y_px: f32,
    selector: u32,
    tolerance_255: f32,
    invert_fill: bool,
    color_255: [f32; 3],
    opacity_pct: f32,
    mode: u32,
    blur_alpha_plane: impl Fn(&[f32], u32, u32, f32) -> Vec<f32>,
) {
    if width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    let (sx, sy) = (point_x_px.floor() as isize, point_y_px.floor() as isize);
    if sx < 0 || sy < 0 || sx as usize >= w || sy as usize >= h {
        return;
    }
    let tol = tolerance_255 / 255.0;
    let c = norm255(color_255);
    let col = [
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
    ];
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    let at = |i: usize| -> [f32; 4] {
        [
            pixels[i * 4] as f32 / 255.0,
            pixels[i * 4 + 1] as f32 / 255.0,
            pixels[i * 4 + 2] as f32 / 255.0,
            pixels[i * 4 + 3] as f32 / 255.0,
        ]
    };
    let seed = at(sy as usize * w + sx as usize);
    let similar = |q: [f32; 4]| -> bool {
        match selector {
            0 => (0..4).all(|k| (q[k] - seed[k]).abs() <= tol),
            1 => (0..3).all(|k| (q[k] - seed[k]).abs() <= tol),
            2 => q[3] <= tol.max(1e-3),
            _ => (q[3] - seed[3]).abs() <= tol,
        }
    };
    let mut fill = vec![0f32; w * h];
    let mut queue = std::collections::VecDeque::new();
    let start = sy as usize * w + sx as usize;
    if similar(seed) {
        fill[start] = 1.0;
        queue.push_back(start);
    }
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        let mut visit = |j: usize| {
            if fill[j] == 0.0 && similar(at(j)) {
                fill[j] = 1.0;
                queue.push_back(j);
            }
        };
        if x > 0 {
            visit(i - 1);
        }
        if x + 1 < w {
            visit(i + 1);
        }
        if y > 0 {
            visit(i.wrapping_sub(w));
        }
        if y + 1 < h {
            visit(i + w);
        }
    }
    if invert_fill {
        fill.iter_mut().for_each(|v| *v = 1.0 - *v);
    }
    let fill = blur_alpha_plane(&fill, width, height, 0.5);
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    for (p, &f) in buf.chunks_exact_mut(4).zip(fill.iter()) {
        let k = f * op;
        if k <= 0.0 {
            continue;
        }
        let s = [col[0] * k, col[1] * k, col[2] * k, k];
        match mode {
            1 => {
                let mut q = s;
                over(&mut q, [p[0], p[1], p[2], p[3]]);
                p.copy_from_slice(&q);
            }
            2..=4 => {
                let a = p[3];
                let base = if a > 1e-6 {
                    [p[0] / a, p[1] / a, p[2] / a]
                } else {
                    [0.0, 0.0, 0.0]
                };
                let bm = [0u32, 0, 1, 3, 2][mode as usize];
                let o = lerp3(base, blend_simple(bm, base, col), k);
                p[0] = o[0] * a;
                p[1] = o[1] * a;
                p[2] = o[2] * a;
            }
            _ => over(p, s),
        }
    }
    store_linear_premult(pixels, &buf);
}

/// Clamped bilinear alpha sample (donor `sample_bilinear_clamped(...)[3]`).
fn sample_alpha_clamped(src: &[u8], w: u32, h: u32, sx: f32, sy: f32) -> f32 {
    let cx = (sx - 0.5).clamp(0.0, (w - 1) as f32);
    let cy = (sy - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (cx.floor() as usize, cy.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w as usize - 1), (y0 + 1).min(h as usize - 1));
    let (fx, fy) = (cx - x0 as f32, cy - y0 as f32);
    let at = |x: usize, y: usize| src[(y * w as usize + x) * 4 + 3] as f32 / 255.0;
    let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
    let bot = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
    top * (1.0 - fy) + bot * fy
}

/// Bevel Alpha (`effects.rs:307-326`): embosses the alpha edges with a
/// directional shade (`−(gx·lx + gy·ly)·intensity`), clamped to the pixel
/// alpha. Operates on straight bytes exactly like the donor's premult loop
/// (the add is proportional to alpha in both).
pub fn bevel_alpha(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    thickness_px: f32,
    angle_deg: f32,
    intensity_pct: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let th = thickness_px;
    let a = angle_deg.to_radians();
    let (lx, ly) = (a.cos() as f32, -a.sin() as f32);
    let inten = intensity_pct / 100.0;
    if inten <= 0.0 {
        return;
    }
    let src = pixels.to_vec();
    let w = width as usize;
    for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
        for x in 0..w {
            let sa = |dx: f32, dy: f32| {
                sample_alpha_clamped(
                    &src,
                    width,
                    height,
                    x as f32 + 0.5 + dx,
                    y as f32 + 0.5 + dy,
                )
            };
            let gx = sa(th, 0.0) - sa(-th, 0.0);
            let gy = sa(0.0, th) - sa(0.0, -th);
            let shade = -(gx * lx + gy * ly) * inten;
            let p = &mut row[x * 4..x * 4 + 4];
            let pa = p[3] as f32 / 255.0;
            for k in 0..3 {
                // Donor: (p[k] + shade·p[3]).clamp(0, p[3]) in premult;
                // straight-byte equivalent with alpha-scaled shade.
                let v = p[k] as f32 / 255.0 + shade * pa;
                p[k] = (v.clamp(0.0, pa) * 255.0) as u8;
            }
        }
    }
}

/// Alpha Glow (`vfx/lights.rs:351-383`): glow outward from alpha edges,
/// Start Color fading to End Color; composited behind the layer. The blurred
/// alpha plane comes from the caller's Gaussian (radius = glow·0.5).
#[allow(clippy::too_many_arguments)]
pub fn alpha_glow(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    blurred_alpha: &[f32],
    brightness_255: f32,
    start_255: [f32; 3],
    end_255: [f32; 3],
    use_end: bool,
    fade_out: bool,
) {
    if width == 0 || height == 0 {
        return;
    }
    let bright = brightness_255 / 255.0;
    let lin = |c: [f32; 3]| {
        let c = norm255(c);
        [
            srgb_to_linear(c[0]),
            srgb_to_linear(c[1]),
            srgb_to_linear(c[2]),
        ]
    };
    let (sc, ec) = (lin(start_255), lin(end_255));
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    for (p, &g0) in buf.chunks_exact_mut(4).zip(blurred_alpha.iter()) {
        let gv = (g0 * 2.0).min(1.0);
        let k = if fade_out {
            gv * bright
        } else if gv > 0.02 {
            bright
        } else {
            0.0
        };
        if k <= 0.0 || p[3] >= 1.0 {
            continue;
        }
        let col = if use_end { lerp3(ec, sc, gv) } else { sc };
        let under = [col[0] * k, col[1] * k, col[2] * k, k];
        let front = [p[0], p[1], p[2], p[3]];
        let mut o = under;
        over(&mut o, front);
        p.copy_from_slice(&o);
    }
    store_linear_premult(pixels, &buf);
}

/// Block Dissolve (`stylize.rs:341-369`): per-block hash decides which blocks
/// vanish as completion rises; soft mode feathers with `feather/100·0.5`.
pub fn block_dissolve(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    completion_pct: f32,
    block_w_px: f32,
    block_h_px: f32,
    feather_pct: f32,
    soft: bool,
) {
    if width == 0 || height == 0 {
        return;
    }
    let c = (completion_pct / 100.0).clamp(0.0, 1.0);
    if c <= 0.0 {
        return;
    }
    let bw = block_w_px.max(1.0);
    let bh = block_h_px.max(1.0);
    let fe = feather_pct / 100.0 * 0.5;
    let w = width as usize;
    for (y, row) in pixels.chunks_exact_mut(w * 4).enumerate() {
        for x in 0..w {
            // Donor: hash01(block indices, z=0, seed 41).
            let r = hash01((x as f32 / bw) as i64, (y as f32 / bh) as i64, 0, 41);
            let a = if soft && fe > 0.0 {
                smoothstep(c - fe, c + fe, r)
            } else if r >= c {
                1.0
            } else {
                0.0
            };
            if c >= 1.0 || a < 1.0 {
                let a = if c >= 1.0 { 0.0 } else { a };
                for v in &mut row[x * 4..x * 4 + 4] {
                    *v = (*v as f32 * a) as u8;
                }
            }
        }
    }
}

// ──────────────────────────────────────────────────── Batch 8 (text) ──
// Single-line text raster for Simple Text / Timecode (donor `vfx/text.rs`,
// `graphics::burn_text`), using ab_glyph over the bundled Inter fallback
// (`ner-evaluation::text_renderer::fallback_font_bytes`). Layout: single
// line, aligned left/center/right on pos.x, first-baseline cap height
// centred on pos.y, optional black box. Multi-line/shaping parity with the
// donor text stack is a documented limitation (Phase 8).
//
// Cap height is approximated as 0.727·size (Inter capHeight/EM); the donor
// reads the true face metric. At 64px the difference is sub-pixel.

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

/// Burn `text` into the frame: single line at (`pos_x`,`pos_y`) px, `size`
/// px, aligned 0 = left / 1 = center / 2 = right on x, cap-height-centred on
/// y (donor `draw_text`/`burn_text`), `color` premultiplied over the frame
/// with an optional black box at `bg_opacity`.
#[allow(clippy::too_many_arguments)]
pub fn burn_text(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    text: &str,
    pos_x_px: f32,
    pos_y_px: f32,
    size_px: f32,
    align: u32,
    color_255: [f32; 3],
    bg_opacity_pct: f32,
    font_bytes: &[u8],
) {
    if width == 0 || height == 0 || text.is_empty() {
        return;
    }
    if !pos_x_px.is_finite() || !pos_y_px.is_finite() {
        return;
    }
    let size = size_px.max(2.0);
    let Ok(font) = FontRef::try_from_slice(font_bytes) else {
        return;
    };
    let upem = font.units_per_em().unwrap_or(2048.0);
    let range = font.ascent_unscaled() - font.descent_unscaled();
    let scale = PxScale::from(size * range / upem);
    let scaled = font.as_scaled(scale);
    let ascent = scaled.ascent();
    let descent = scaled.descent();
    // Donor centers the cap height on pos (`by = pos.y + cap/2`).
    let baseline = pos_y_px + size * 0.727 / 2.0;
    // Total advance with kerning (single line, no shaping).
    let mut adv = 0.0f32;
    let mut prev: Option<ab_glyph::GlyphId> = None;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(p) = prev {
            adv += scaled.kern(p, id);
        }
        adv += scaled.h_advance(id);
        prev = Some(id);
    }
    if adv <= 0.0 {
        return;
    }
    let x0 = match align {
        0 => pos_x_px,
        2 => pos_x_px - adv,
        _ => pos_x_px - adv / 2.0,
    };
    let c = norm255(color_255);
    let col = [
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
    ];
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    let (w, h) = (width as i32, height as i32);
    // Optional black box, padded by size·0.25 (donor `draw_text`).
    let bg = (bg_opacity_pct / 100.0).clamp(0.0, 1.0);
    if bg > 0.0 {
        let pad = size * 0.25;
        let (bx0, by0) = (
            (x0 - pad).floor() as i32,
            (baseline - ascent - pad).floor() as i32,
        );
        let (bx1, by1) = (
            (x0 + adv + pad).ceil() as i32,
            (baseline + descent + pad).ceil() as i32,
        );
        for y in by0.max(0)..by1.min(h) {
            for x in bx0.max(0)..bx1.min(w) {
                let p = &mut buf[(y as usize * width as usize + x as usize) * 4..][..4];
                over(p, [0.0, 0.0, 0.0, bg]);
            }
        }
    }
    let mut cx = x0;
    let mut prev: Option<ab_glyph::GlyphId> = None;
    for ch in text.chars() {
        let id = font.glyph_id(ch);
        if let Some(p) = prev {
            cx += scaled.kern(p, id);
        }
        prev = Some(id);
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(cx, baseline));
        cx += scaled.h_advance(id);
        let Some(out) = font.outline_glyph(glyph) else {
            continue;
        };
        let bb = out.px_bounds();
        out.draw(|gx, gy, cov| {
            if cov <= 0.0 {
                return;
            }
            let (x, y) = (bb.min.x as i32 + gx as i32, bb.min.y as i32 + gy as i32);
            if x < 0 || y < 0 || x >= w || y >= h {
                return;
            }
            let p = &mut buf[(y as usize * width as usize + x as usize) * 4..][..4];
            let k = cov.clamp(0.0, 1.0);
            over(p, [col[0] * k, col[1] * k, col[2] * k, k]);
        });
    }
    store_linear_premult(pixels, &buf);
}

// ──────────────────────────────────────────────────── Lightning ──
// Seeded, re-striking bolt with branches, glow + core colors
// (`filmcraft-main/crates/render/src/vfx/stylize.rs:448-569`).
// Donor def (`filmcraft-main/crates/project/src/effect/vfx.rs:817-836`).
// The strike index `(seconds·speed/10).floor` is resolved at evaluation
// from clip-local time (same pattern as wave phase / strobe gate); the
// kernel stays a pure pixel function.

/// Donor `Rng` (`stylize.rs:448-460`): splitmix-style, verbatim.
struct BoltRng(u64);

impl BoltRng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
    fn signed(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

/// Midpoint-displacement bolt (`stylize.rs:463-492`), verbatim.
fn bolt(
    a: (f32, f32),
    b: (f32, f32),
    segs: usize,
    amp: f32,
    levels: usize,
    detail_amp: f32,
    rng: &mut BoltRng,
) -> Vec<(f32, f32)> {
    let mut pts = vec![a];
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (nx, ny) = (-dy / len, dx / len);
    for i in 1..segs {
        let t = i as f32 / segs as f32;
        let o = rng.signed() * amp;
        pts.push((a.0 + dx * t + nx * o, a.1 + dy * t + ny * o));
    }
    pts.push(b);
    let mut a2 = amp / segs as f32 * 2.0 * detail_amp.max(0.05) * 4.0;
    for _ in 0..levels {
        let mut np = Vec::with_capacity(pts.len() * 2);
        for w in pts.windows(2) {
            let (p, q) = (w[0], w[1]);
            let (ex, ey) = (q.0 - p.0, q.1 - p.1);
            let l = (ex * ex + ey * ey).sqrt().max(1e-3);
            let o = rng.signed() * a2.min(l * 0.5);
            np.push(p);
            np.push((
                (p.0 + q.0) / 2.0 - ey / l * o,
                (p.1 + q.1) / 2.0 + ex / l * o,
            ));
        }
        if let Some(&last) = pts.last() {
            np.push(last);
        }
        pts = np;
        a2 *= 0.5;
    }
    pts
}

/// Lightning (`stylize.rs:495-569`): distance field over the bolt + branch
/// segments, exponential glow + smoothstep core, composited by mode
/// (0 over, else SIMPLE_BLEND mix with alpha join — verbatim donor).
#[allow(clippy::too_many_arguments)]
pub fn lightning(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    start_x: f32,
    start_y: f32,
    end_x: f32,
    end_y: f32,
    segments: usize,
    amplitude_pct: f32,
    detail_levels: usize,
    detail_amp: f32,
    branching: f32,
    line_width_px: f32,
    core: f32,
    outside_255: [f32; 3],
    inside_255: [f32; 3],
    seed: u64,
    strike: u64,
    mode: u32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    let dist = ((end_x - start_x).hypot(end_y - start_y)) as f32;
    let amp = amplitude_pct / 100.0 * dist * 0.5;
    let lw = line_width_px.max(0.5);
    let lin = |c: [f32; 3]| {
        let c = norm255(c);
        [
            srgb_to_linear(c[0]),
            srgb_to_linear(c[1]),
            srgb_to_linear(c[2]),
        ]
    };
    let (outc, inc) = (lin(outside_255), lin(inside_255));
    let mut rng = BoltRng(seed.wrapping_mul(7919).wrapping_add(strike));
    let main = bolt(
        (start_x, start_y),
        (end_x, end_y),
        segments.max(1),
        amp,
        detail_levels.min(6),
        detail_amp,
        &mut rng,
    );
    let mut lines: Vec<(Vec<(f32, f32)>, f32)> = vec![(main.clone(), lw)];
    for i in 1..main.len().saturating_sub(1) {
        if rng.next() < branching * 0.25 {
            let p = main[i];
            let (dx, dy) = (main[i + 1].0 - main[i - 1].0, main[i + 1].1 - main[i - 1].1);
            let a = dy.atan2(dx) + rng.signed() * 0.6;
            let l = dist * (0.15 + rng.next() * 0.25);
            let q = (p.0 + a.cos() * l, p.1 + a.sin() * l);
            lines.push((
                bolt(
                    p,
                    q,
                    4,
                    amp * 0.4,
                    detail_levels.min(3),
                    detail_amp,
                    &mut rng,
                ),
                lw * 0.6,
            ));
        }
    }
    let mut dmap = vec![f32::INFINITY; w * h];
    for (pts, lw) in &lines {
        for seg in pts.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let r = lw * 3.0;
            let (x0, x1) = (
                (a.0.min(b.0) - r).floor().max(0.0) as usize,
                ((a.0.max(b.0) + r).ceil().max(0.0) as usize).min(w),
            );
            let (y0, y1) = (
                (a.1.min(b.1) - r).floor().max(0.0) as usize,
                ((a.1.max(b.1) + r).ceil().max(0.0) as usize).min(h),
            );
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let l2 = (ex * ex + ey * ey).max(1e-6);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let t = (((px - a.0) * ex + (py - a.1) * ey) / l2).clamp(0.0, 1.0);
                    let d = ((px - a.0 - ex * t).powi(2) + (py - a.1 - ey * t).powi(2)).sqrt() / lw;
                    let i = y * w + x;
                    if d < dmap[i] {
                        dmap[i] = d;
                    }
                }
            }
        }
    }
    let Ok(mut buf) = load_linear_premult(pixels) else { return; };
    for (p, &d) in buf.chunks_exact_mut(4).zip(dmap.iter()) {
        if !d.is_finite() {
            continue;
        }
        let glow = (-(d * 1.6)).exp() * 0.9;
        let c = 1.0 - smoothstep(core * 0.5, core * 0.5 + 0.2, d);
        let col = lerp3(outc.map(|v| v * glow), inc, c);
        let a = glow.max(c).min(1.0);
        let pa = p[3];
        let base = if pa > 1e-6 {
            [p[0] / pa, p[1] / pa, p[2] / pa]
        } else {
            [0.0, 0.0, 0.0]
        };
        let o = match mode {
            0 => {
                over(p, [col[0] * a, col[1] * a, col[2] * a, a]);
                continue;
            }
            // Donor passes the raw mode; `blend_simple` falls back to
            // Normal for unknown indices.
            m => blend_simple(m, base, col),
        };
        let na = pa + (1.0 - pa) * a;
        let mixed = lerp3(base, o, a);
        p[0] = mixed[0] * na;
        p[1] = mixed[1] * na;
        p[2] = mixed[2] * na;
        p[3] = na;
    }
    store_linear_premult(pixels, &buf);
}

/// Alpha from a wipe source g (0..1) (`stylize.rs:373-379`): pixels whose g
/// is below the completion vanish first.
fn wipe_alpha(g: f32, c: f32, soft: f32) -> f32 {
    if soft <= 1e-4 {
        return if c <= 0.0 || g >= c { 1.0 } else { 0.0 };
    }
    let t = c * (1.0 + soft);
    ((g - t + soft) / soft).clamp(0.0, 1.0)
}

/// Linear Wipe (`stylize.rs:423-446`): directional reveal by completion
/// with feather, verbatim donor including the frame-extent normalization.
pub fn linear_wipe(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    completion_pct: f32,
    angle_deg: f32,
    feather_px: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let c = (completion_pct / 100.0).clamp(0.0, 1.0);
    if c <= 0.0 {
        return;
    }
    let ang = angle_deg.to_radians();
    let (dx, dy) = (ang.sin(), -ang.cos());
    let (w, h) = (width as f32, height as f32);
    let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].map(|(x, y)| x * dx + y * dy);
    let (lo, hi) = (
        corners.iter().copied().fold(f32::INFINITY, f32::min),
        corners.iter().copied().fold(f32::NEG_INFINITY, f32::max),
    );
    let ext = (hi - lo).max(1.0);
    let soft = feather_px.max(0.0) / ext;
    let wi = width as usize;
    for (y, row) in pixels.chunks_exact_mut(wi * 4).enumerate() {
        for x in 0..wi {
            let g = ((x as f32 + 0.5) * dx + (y as f32 + 0.5) * dy - lo) / ext;
            let a = wipe_alpha(g, c, soft);
            if a < 1.0 {
                for v in &mut row[x * 4..x * 4 + 4] {
                    *v = (*v as f32 * a) as u8;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 8;
    const H: u32 = 8;

    fn opaque() -> Vec<u8> {
        vec![255u8; (W * H * 4) as usize]
    }

    #[test]
    fn grid_paints_centered_lines() {
        // size 4, border 2, white at full opacity on black: the center
        // column (x=4, frame center 4.0) must be lit.
        let mut px = vec![0u8; (W * H * 4) as usize];
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        grid(&mut px, W, H, 4.0, 2.0, [255.0, 255.0, 255.0], 100.0);
        assert!(px[(4 * 8 + 4) * 4] > 200, "center crossing must be white");
        assert_eq!(px[(4 * 8 + 2) * 4 + 3], 255);
    }

    #[test]
    fn grid_zero_opacity_is_identity() {
        let mut px = opaque();
        let before = px.clone();
        grid(&mut px, W, H, 4.0, 2.0, [255.0, 255.0, 255.0], 0.0);
        assert_eq!(px, before);
    }

    #[test]
    fn circle_covers_center() {
        let mut px = vec![0u8; (W * H * 4) as usize];
        circle(&mut px, W, H, 4.0, 4.0, 3.0, [255.0, 0.0, 0.0], 100.0);
        assert!(px[(4 * 8 + 4) * 4] > 200, "disc center must be red");
        assert_eq!(px[(4 * 8 + 4) * 4 + 3], 255, "disc center must be opaque");
        assert_eq!(px[3], 0, "far corner stays transparent");
    }

    #[test]
    fn replicate_count_one_is_identity() {
        let mut px = opaque();
        let before = px.clone();
        replicate(&mut px, W, H, 1, |_, _, _, _, _| (0, 0, 0, 0));
        assert_eq!(px, before);
    }

    #[test]
    fn median_zero_is_identity() {
        let mut px = opaque();
        let before = px.clone();
        median(&mut px, W, H, 0);
        assert_eq!(px, before);
    }

    #[test]
    fn median_removes_salt() {
        // Single white texel in black field, radius 1: median kills it.
        let mut px = vec![0u8; (W * H * 4) as usize];
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        px[(4 * 8 + 4) * 4] = 255;
        px[(4 * 8 + 4) * 4 + 1] = 255;
        px[(4 * 8 + 4) * 4 + 2] = 255;
        median(&mut px, W, H, 1);
        assert_eq!(px[(4 * 8 + 4) * 4], 0, "salt texel must go black");
    }

    #[test]
    fn ramp_linear_endpoints() {
        // Black→white left→right on 8px, in linear light (donor
        // `fill_over`): the sRGB-encoded ends are ~69 (t=1/16) and ~249
        // (t=15/16) — monotonic with the linear ramp, not naive sRGB.
        let mut px = vec![0u8; (W * H * 4) as usize];
        for p in px.chunks_exact_mut(4) {
            p[3] = 255;
        }
        ramp(
            &mut px,
            W,
            H,
            0.0,
            4.0,
            [0.0, 0.0, 0.0],
            8.0,
            4.0,
            [255.0, 255.0, 255.0],
            false,
            0.0,
        );
        let l = px[(4 * 8 + 0) * 4];
        let r = px[(4 * 8 + 7) * 4];
        assert!(l < 100, "left must be dark, got {l}");
        assert!(r > 200, "right must be bright, got {r}");
        assert!(l < r, "ramp must be monotonic");
    }

    #[test]
    fn crop_rect_alpha_fades_edges() {
        // Full-frame rect, no feather: half-pixel AA edge keeps the frame
        // interior opaque; outside the rect goes transparent.
        let mut px = opaque();
        crop_rect_alpha(&mut px, W, H, 2.0, 6.0, 2.0, 6.0, 0.0);
        assert_eq!(px[(4 * 8 + 4) * 4 + 3], 255, "interior stays opaque");
        assert_eq!(px[3], 0, "outside goes transparent");
        // Feather ramps: pixel just inside the edge is partial.
        let mut fpx = opaque();
        crop_rect_alpha(&mut fpx, W, H, 2.0, 6.0, 2.0, 6.0, 2.0);
        let a = fpx[(4 * 8 + 2) * 4 + 3];
        assert!(a > 0 && a < 255, "feather ramps, got {a}");
    }

    #[test]
    fn affine_inverse_round_trips() {
        let m = Affine2::translate(10.0, -3.0)
            .then_apply(&Affine2::rotate_deg(30.0))
            .then_apply(&Affine2::scale(2.0, 0.5));
        let inv = m.inverse().expect("invertible");
        let (x, y) = m.apply(4.0, 7.0);
        let (rx, ry) = inv.apply(x, y);
        assert!((rx - 4.0).abs() < 1e-9 && (ry - 7.0).abs() < 1e-9);
        // Singular maps have no inverse (donor 1e-12 gate).
        assert!(Affine2::scale(0.0, 1.0).inverse().is_none());
    }

    #[test]
    fn leave_color_keeps_key_decays_rest() {
        // Pure red kept, pure blue decayed to luma at full amount.
        let mut px = vec![0u8; 8 * 4];
        px[0..4].copy_from_slice(&[255, 0, 0, 255]);
        px[4..8].copy_from_slice(&[0, 0, 255, 255]);
        leave_color(&mut px, 2, 1, [255.0, 0.0, 0.0], 100.0, 15.0, 0.0);
        assert_eq!((px[0], px[1], px[2]), (255, 0, 0), "key untouched");
        // Blue → luma709(linear blue) ≈ linear_to_srgb(0.0722) ≈ 0.30 → ~76.
        assert!(
            (px[4] as i16 - 76).abs() < 6,
            "blue decays to luma, got {}",
            px[4]
        );
        assert_eq!(px[7], 255);
    }

    #[test]
    fn change_to_color_rotates_near_hues() {
        // Red → blue at full weight: red texel becomes blue-ish.
        let mut px = vec![255u8, 0, 0, 255];
        change_to_color(
            &mut px,
            1,
            1,
            [255.0, 0.0, 0.0],
            [0.0, 0.0, 255.0],
            5.0,
            50.0,
        );
        assert!(px[2] > 200, "red must rotate toward blue, got {:?}", px);
    }

    #[test]
    fn block_dissolve_endpoints() {
        // Completion 0 is the identity; 100% clears everything.
        let mut px = opaque();
        let before = px.clone();
        block_dissolve(&mut px, W, H, 0.0, 2.0, 2.0, 0.0, true);
        assert_eq!(px, before);
        let mut full = opaque();
        block_dissolve(&mut full, W, H, 100.0, 2.0, 2.0, 0.0, true);
        assert!(full.iter().all(|&v| v == 0), "full completion clears");
        // Partial completion removes some but not all texels.
        let mut part = opaque();
        block_dissolve(&mut part, W, H, 50.0, 2.0, 2.0, 0.0, true);
        let gone = part.chunks_exact(4).filter(|p| p[3] == 0).count();
        assert!(gone > 0 && gone < 64, "partial dissolve, gone={gone}");
    }

    #[test]
    fn checkerboard_alternates_cells() {
        // 4px cells, anchor origin: cell (0,0) spans u,v in [0,1) → even →
        // transparent in mode 0; the +1 cell is painted.
        let mut px = vec![0u8; (W * H * 4) as usize];
        checkerboard(
            &mut px,
            W,
            H,
            0.0,
            0.0,
            4.0,
            4.0,
            0.0,
            [255.0, 255.0, 255.0],
            100.0,
            0,
        );
        assert_eq!(px[(1 * 8 + 1) * 4 + 3], 0, "even cell transparent");
        assert!(px[(1 * 8 + 5) * 4] > 200, "odd cell painted");
        assert_eq!(px[(1 * 8 + 5) * 4 + 3], 255);
    }

    #[test]
    fn ellipse_ring_lights_center_band() {
        // Wide ring centered: the middle row inside the band is lit.
        let mut px = vec![0u8; (W * H * 4) as usize];
        ellipse(
            &mut px,
            W,
            H,
            4.0,
            4.0,
            8.0,
            8.0,
            4.0,
            15.0,
            [255.0, 255.0, 255.0],
            [0.0, 0.0, 255.0],
            false,
        );
        let lit = px.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(lit > 0 && lit < 64, "ring is a band, lit={lit}");
    }

    #[test]
    fn cell_pattern_bubbles_deterministic() {
        let mut a = vec![0u8; (W * H * 4) as usize];
        let mut b = vec![0u8; (W * H * 4) as usize];
        cell_pattern(&mut a, W, H, 0, false, 100.0, 0, 1.0, 4.0, 0.0, 0.0, 0.0, 7);
        cell_pattern(&mut b, W, H, 0, false, 100.0, 0, 1.0, 4.0, 0.0, 0.0, 0.0, 7);
        assert_eq!(a, b, "deterministic");
        assert!(a.chunks_exact(4).any(|p| p[0] < 255), "bubbles shade");
        assert!(a.chunks_exact(4).all(|p| p[3] == 255), "opaque output");
    }

    #[test]
    fn paint_bucket_fills_uniform_region() {
        // Uniform gray fills entirely red at full opacity, Normal mode.
        let mut px = vec![128u8; (W * H * 4) as usize];
        paint_bucket(
            &mut px,
            W,
            H,
            4.0,
            4.0,
            0,
            10.0,
            false,
            [255.0, 0.0, 0.0],
            100.0,
            0,
            |a, w, h, r| crate::blur_alpha_plane(a, w, h, r),
        );
        assert!(px.chunks_exact(4).all(|p| p[0] > 200 && p[1] < 60));
    }

    #[test]
    fn bevel_alpha_flat_field_is_identity() {
        // No alpha edges → zero gradient → no shade.
        let mut px = opaque();
        let before = px.clone();
        bevel_alpha(&mut px, W, H, 2.0, -60.0, 40.0);
        assert_eq!(px, before);
    }

    #[test]
    fn alpha_glow_hugs_alpha_edges() {
        // Half-opaque frame blurred through the real Gaussian: glow spreads
        // past the edge into transparency; fully opaque texels are skipped
        // (donor p[3] >= 1).
        let mut px = vec![0u8; (W * H * 4) as usize];
        for (x, p) in px.chunks_exact_mut(4).enumerate() {
            if x % 8 < 4 {
                p[0] = 255;
                p[1] = 255;
                p[2] = 255;
                p[3] = 255;
            }
        }
        let alpha: Vec<f32> = px.chunks_exact(4).map(|p| p[3] as f32 / 255.0).collect();
        let blur = crate::blur_alpha_plane(&alpha, W, H, 15.0);
        alpha_glow(
            &mut px,
            W,
            H,
            &blur,
            252.0,
            [255.0, 255.0, 255.0],
            [255.0, 255.0, 255.0],
            false,
            true,
        );
        assert!(px[(4 * 8 + 6) * 4 + 3] > 0, "glow extends past alpha");
        assert_eq!((px[0], px[3]), (255, 255), "opaque texels skipped");
    }

    fn test_font() -> &'static [u8] {
        ner_evaluation::text_renderer::fallback_font_bytes()
    }

    #[test]
    fn burn_text_empty_is_identity() {
        let mut px = opaque();
        let before = px.clone();
        burn_text(
            &mut px,
            W,
            H,
            "",
            4.0,
            4.0,
            8.0,
            1,
            [255.0, 255.0, 255.0],
            0.0,
            test_font(),
        );
        assert_eq!(px, before);
    }

    #[test]
    fn burn_text_paints_glyphs() {
        // White "A" centered on 64x32 at 16px must light texels.
        let (w, h) = (64u32, 32u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        burn_text(
            &mut px,
            w,
            h,
            "A",
            32.0,
            16.0,
            16.0,
            1,
            [255.0, 255.0, 255.0],
            0.0,
            test_font(),
        );
        let lit = px.chunks_exact(4).filter(|p| p[0] > 10).count();
        assert!(lit > 5, "glyph must paint, lit={lit}");
        // Fully inside: no transparent halos beyond the glyph... alpha only
        // where coverage landed.
        assert!(px.chunks_exact(4).any(|p| p[3] > 0));
    }

    #[test]
    fn burn_text_alignment_shifts_start() {
        // Left-aligned at x=2 starts painting near x=2; right-aligned at
        // x=62 starts much later.
        let (w, h) = (64u32, 32u32);
        let mut left = vec![0u8; (w * h * 4) as usize];
        let mut right = vec![0u8; (w * h * 4) as usize];
        burn_text(
            &mut left,
            w,
            h,
            "A",
            2.0,
            16.0,
            16.0,
            0,
            [255.0, 255.0, 255.0],
            0.0,
            test_font(),
        );
        burn_text(
            &mut right,
            w,
            h,
            "A",
            62.0,
            16.0,
            16.0,
            2,
            [255.0, 255.0, 255.0],
            0.0,
            test_font(),
        );
        let first_lit = |px: &[u8]| {
            px.chunks_exact(4)
                .enumerate()
                .find(|(_, p)| p[0] > 10)
                .map(|(i, _)| i % 64)
        };
        let (fl, fr) = (first_lit(&left), first_lit(&right));
        assert!(fl.is_some() && fr.is_some());
        assert!(
            fl.unwrap() < 10 && fr.unwrap() > 40,
            "align shifts: {fl:?} vs {fr:?}"
        );
    }

    #[test]
    fn burn_text_box_paints_background() {
        // Black box at 100% behind text on transparent: box region opaque.
        let (w, h) = (64u32, 32u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        burn_text(
            &mut px,
            w,
            h,
            "A",
            32.0,
            16.0,
            16.0,
            1,
            [255.0, 255.0, 255.0],
            100.0,
            test_font(),
        );
        let boxed = px.chunks_exact(4).filter(|p| p[3] == 255).count();
        assert!(boxed > 50, "box must cover the text area, boxed={boxed}");
    }

    fn bolt_run(seed: u64, strike: u64) -> Vec<u8> {
        let (w, h) = (64u32, 32u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        lightning(
            &mut px,
            w,
            h,
            6.0,
            3.0,
            58.0,
            29.0,
            7,
            10.0,
            2,
            0.3,
            0.3,
            10.0,
            0.4,
            [89.0, 77.0, 255.0],
            [255.0, 255.0, 255.0],
            seed,
            strike,
            1,
        );
        px
    }

    #[test]
    fn lightning_paints_and_is_deterministic() {
        let a = bolt_run(0, 0);
        let b = bolt_run(0, 0);
        assert_eq!(a, b, "same seed+strike must match");
        let lit = a.chunks_exact(4).filter(|p| p[0] > 10 || p[2] > 10).count();
        assert!(lit > 10, "bolt must paint, lit={lit}");
    }

    #[test]
    fn lightning_restrikes_over_time() {
        // Different strike indices re-seed the bolt (donor `strike`).
        let a = bolt_run(0, 0);
        let b = bolt_run(0, 3);
        assert_ne!(a, b, "new strike must re-draw the bolt");
    }

    #[test]
    fn linear_wipe_endpoints() {
        let mut px = opaque();
        let before = px.clone();
        linear_wipe(&mut px, W, H, 0.0, 90.0, 0.0);
        assert_eq!(px, before, "completion 0 is the identity");
        let mut full = opaque();
        linear_wipe(&mut full, W, H, 100.0, 90.0, 0.0);
        assert!(full.iter().all(|&v| v == 0), "completion 100 clears");
        // Half completion at 90° (wipe along +x): left gone, right kept.
        let mut half = opaque();
        linear_wipe(&mut half, W, H, 50.0, 90.0, 0.0);
        assert_eq!(
            half[(4 * 8 + 0) * 4 + 3],
            0,
            "behind the wipe front vanishes"
        );
        assert_eq!(half[(4 * 8 + 7) * 4 + 3], 255, "ahead of the front stays");
    }

    #[test]
    fn wipe_alpha_matches_donor_gate() {
        // Hard gate: below completion vanishes, at/above stays.
        assert_eq!(wipe_alpha(0.2, 0.5, 0.0), 0.0);
        assert_eq!(wipe_alpha(0.5, 0.5, 0.0), 1.0);
        assert_eq!(wipe_alpha(0.9, 0.5, 0.0), 1.0);
        // Soft ramp between.
        let m = wipe_alpha(0.5, 0.5, 0.5);
        assert!(m > 0.0 && m < 1.0, "soft ramp, got {m}");
    }
}
