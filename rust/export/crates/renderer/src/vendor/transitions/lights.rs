//! Vendored donor LIGHTS & BLURS transitions.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/lights.rs`
//! (266 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's lights are IMAGE-LEVEL: they paint a whole frame, blur WHOLE
//! frames (the glow blurs a copy of the frame, the cross zoom samples A and
//! B through a zoom blur, the lens blur uses a disc blur), and some of them
//! resample A and B away from the current pixel.
//!
//! The adaptations, all of them the ones listed in
//! `docs/DONOR_TRANSITION_PORTING.md`:
//!
//!   - the donor's `Tx` becomes Octavius's `Ctx` (`c`), which derefs to the
//!     parameter accessor, so `t.num("angle")` reads as `c.num("angle")`;
//!   - the donor's `Image` becomes Octavius's `vendor::transitions::Image`
//!     (linear-light premultiplied f32, the donor's own layout). The donor
//!     holds A and B as `&Image`; Octavius holds them as borrowed sRGB
//!     `Frame`s, so the two frames are converted into the donor's own space
//!     with `Image::from_frame` where a kernel needs the donor's buffer
//!     (the blur helpers);
//!   - the donor's `Image::lerp` (`image.rs:138-147`) is transcribed below -
//!     the Octavius `Image` has no `lerp`;
//!   - the donor's `paint` returns a flat `Vec<f32>` of the same layout. The
//!     donor paints an intermediate frame in two places (the glow's blurred
//!     copy and the ray's `bright` image); those keep the donor's own
//!     `Image` buffer (`paint_image`);
//!   - `rayon` parallelism becomes sequential loops;
//!   - `tx.scale` is 1 - Octavius's kernels run at the clip's own raster
//!     resolution.
//!
//! The donor's maths is verbatim.

use std::f32::consts::PI;

use super::frame::{Ctx, Image};
use super::wipe::angle_dir;
use super::{
    add_light, bell, blurred, disc_blur, ease_in, ease_out, hash, line_blur, luma, mid_mix, mix,
    paint, perceptual_luma, smoothstep, spin_blur, taps, zoom_blur,
};

/// The donor transition ids this file owns.
pub const KINDS: &[&str] = &[
    "burn_chroma",
    "chroma_leak",
    "light_leak",
    "cross_zoom",
    "zoom_blur",
    "directional_blur_transition",
    "flare",
    "flash",
    "glow",
    "lens_blur",
    "light_sweep",
    "phosphor",
    "radial_blur",
    "ray",
    "solarize",
    "stripe",
];

/// Soft round light blob.
///
/// Donor `lights.rs:12-16`, verbatim.
#[inline]
fn blob(x: f32, y: f32, cx: f32, cy: f32, r: f32) -> f32 {
    let d2 = ((x - cx).powi(2) + (y - cy).powi(2)) / (r * r).max(1e-6);
    (-d2).exp()
}

/// The midpoint mix of A and B (unwarped).
///
/// Donor `lights.rs:18-27`, verbatim.
fn base(t: &Ctx<'_, '_>, x: f32, y: f32, k: f32) -> [f32; 4] {
    if k <= 0.0 {
        t.pa(x, y)
    } else if k >= 1.0 {
        t.pb(x, y)
    } else {
        mix(t.pa(x, y), t.pb(x, y), k)
    }
}

/// `self × (1 − w) + other × w` (same size; premultiplied, so this is a
/// proper cross-fade).
///
/// Donor `image.rs:138-147`, verbatim.
fn lerp(mut this: Image, other: &Image, w: f32) -> Image {
    if other.w != this.w || other.h != this.h {
        return this;
    }
    for (a, b) in this.px.iter_mut().zip(&other.px) {
        *a += (*b - *a) * w;
    }
    this
}

/// The donor's `paint` into a donor-space `Image`.
///
/// The donor paints an intermediate frame in two kernels (the glow's blurred
/// copy and the ray's `bright` image) and then blurs it, so the intermediate
/// must keep the donor's own buffer layout.
fn paint_image(w: usize, h: usize, f: impl Fn(f32, f32) -> [f32; 4] + Sync) -> Image {
    Image {
        w,
        h,
        px: paint(w, h, f),
    }
}

/// The donor's `apply`: returns `Some` for the kinds this file owns.
///
/// Donor `lights.rs:29-266`, transcribed.
pub fn apply(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    let mut canon = id;
    for p in ["ocx-tr-", "ocx-", "fi-"] { if let Some(s) = canon.strip_prefix(p) { canon = s; break; } }
    let id_owned = canon.replace('-', "_");
    let id = id_owned.as_str();

    let p = c.p;
    let (w, h) = (c.wf, c.hf);
    let k = mid_mix(p);
    let env = bell(p);
    Some(match id {
        "burn_chroma" => {
            let amt = c.frac("amount");
            let hue = p * PI * 2.0;
            let tint = [
                1.0 + 0.5 * hue.cos(),
                1.0 + 0.5 * (hue + 2.1).cos(),
                1.0 + 0.5 * (hue + 4.2).cos(),
                1.0,
            ];
            paint(c.w, c.h, |x, y| {
                let cc = base(c, x, y, k);
                let g = amt * env * 1.8;
                let l = luma(cc);
                [
                    cc[0] * (1.0 + g * tint[0]) + l * g * 0.3,
                    cc[1] * (1.0 + g * tint[1]) + l * g * 0.2,
                    cc[2] * (1.0 + g * tint[2]) + l * g * 0.1,
                    cc[3],
                ]
            })
        }
        "chroma_leak" | "light_leak" => {
            let amt = c.frac("amount");
            let s = c.seed();
            let leak = id == "light_leak";
            let user = c.color("color");
            let cols: [[f32; 4]; 3] = if leak {
                [
                    user,
                    [user[0], user[1] * 0.8, user[2] * 0.5, 1.0],
                    [1.0, 0.9, 0.7, 1.0],
                ]
            } else {
                [
                    [1.0, 0.15, 0.6, 1.0],
                    [0.1, 0.8, 1.0, 1.0],
                    [1.0, 0.85, 0.1, 1.0],
                ]
            };
            let blobs: Vec<(f32, f32, f32, [f32; 4])> = (0..3)
                .map(|i| {
                    let r0 = hash(i, 1, s);
                    let r1 = hash(i, 2, s);
                    let side = if leak { 0.0 } else { r0 };
                    let cx = w * (side + (r1 - 0.5) * 0.4 + (p - 0.5) * (0.8 + r0));
                    let cy = h * (0.2 + 0.6 * hash(i, 3, s) + (p - 0.5) * (r1 - 0.5));
                    (
                        cx,
                        cy,
                        w.max(h) * (0.25 + 0.25 * hash(i, 4, s)),
                        cols[i as usize],
                    )
                })
                .collect();
            paint(c.w, c.h, |x, y| {
                let mut cc = base(c, x, y, k);
                for &(cx, cy, r, col) in &blobs {
                    cc = add_light(cc, col, blob(x, y, cx, cy, r) * amt * env * 0.7);
                }
                cc
            })
        }
        "cross_zoom" | "zoom_blur" => {
            let (cx, cy) = c.center();
            let st = c.frac("strength");
            let zooms = id == "cross_zoom";
            let za = if zooms {
                1.0 + 3.0 * st * ease_in((p / 0.5).min(1.0))
            } else {
                1.0 + 0.1 * st * ease_in(p)
            };
            let zb = if zooms {
                1.0 + 3.0 * st * (1.0 - ease_out(((p - 0.5) / 0.5).clamp(0.0, 1.0)))
            } else {
                1.0 + 0.1 * st * (1.0 - ease_out(p))
            };
            let blur = st * env * 0.6;
            let n = taps(blur * w.max(h) * 0.5);
            let ia = Image::from_frame(&c.a);
            let ib = Image::from_frame(&c.b);
            paint(c.w, c.h, |x, y| {
                let s = |img: &Image, z: f32| {
                    zoom_blur(img, (x - cx) / z + cx, (y - cy) / z + cy, cx, cy, blur, n)
                };
                let a = if k < 1.0 { s(&ia, za) } else { [0.0; 4] };
                let b = if k > 0.0 { s(&ib, zb) } else { [0.0; 4] };
                mix(a, b, k)
            })
        }
        "directional_blur_transition" => {
            let (dx, dy) = angle_dir(c.num("angle"));
            let len = c.px("blur") * env;
            let n = taps(len * 2.0);
            let shift = len * 0.5;
            let ia = Image::from_frame(&c.a);
            let ib = Image::from_frame(&c.b);
            paint(c.w, c.h, |x, y| {
                let a = if k < 1.0 {
                    line_blur(
                        &ia,
                        x - dx * shift * p,
                        y - dy * shift * p,
                        dx * len,
                        dy * len,
                        n,
                    )
                } else {
                    [0.0; 4]
                };
                let b = if k > 0.0 {
                    line_blur(
                        &ib,
                        x + dx * shift * (1.0 - p),
                        y + dy * shift * (1.0 - p),
                        dx * len,
                        dy * len,
                        n,
                    )
                } else {
                    [0.0; 4]
                };
                mix(a, b, k)
            })
        }
        "flare" => {
            let col = c.color("color");
            let amt = c.frac("amount");
            let (dx, dy) = angle_dir(c.num("angle") + 90.0);
            let diag = (w * w + h * h).sqrt();
            let (fx, fy) = (
                w / 2.0 + dx * diag * (p - 0.5) * 0.9,
                h / 2.0 + dy * diag * (p - 0.5) * 0.9,
            );
            let unit = h.max(1.0);
            paint(c.w, c.h, |x, y| {
                let cc = base(c, x, y, k);
                let (rx, ry) = (x - fx, y - fy);
                // core, wide halo, anamorphic streak along the flare's axis, two ghosts mirrored through the centre
                let along = rx * dx + ry * dy;
                let across = -rx * dy + ry * dx;
                let core =
                    blob(x, y, fx, fy, unit * 0.06) * 3.0 + blob(x, y, fx, fy, unit * 0.35) * 0.6;
                let streak = (-(across.abs() / (unit * 0.01))).exp()
                    * (-(along.abs() / (diag * 0.35))).exp()
                    * 1.5;
                let (gx, gy) = (w - fx, h - fy);
                let ghost = blob(x, y, gx, gy, unit * 0.08) * 0.4
                    + blob(x, y, (gx + fx) / 2.0, (gy + fy) / 2.0, unit * 0.05) * 0.3;
                add_light(cc, col, (core + streak + ghost) * amt * env)
            })
        }
        "flash" => {
            let col = c.color("color");
            let inten = c.frac("intensity").clamp(0.0, 1.0);
            let cut = smoothstep(0.45, 0.55, p);
            // a short flash centred on the cut
            let f = inten * (-((p - 0.5) / 0.12).powi(2)).exp() * smoothstep(0.0, 0.2, env);
            paint(c.w, c.h, |x, y| mix(base(c, x, y, cut), col, f))
        }
        "glow" => {
            let r = c.px("radius").max(1.0);
            let inten = c.frac("intensity");
            let b = lerp(Image::from_frame(&c.a), &Image::from_frame(&c.b), k);
            let g = blurred(&b, r * 0.5);
            let gain = inten * env * 2.0;
            paint(c.w, c.h, |x, y| {
                let cc = b.get(x as usize, y as usize);
                let gl = g.get(x as usize, y as usize);
                [
                    cc[0] + gl[0] * gain,
                    cc[1] + gl[1] * gain,
                    cc[2] + gl[2] * gain,
                    cc[3].max(gl[3] * gain.min(1.0)),
                ]
            })
        }
        "lens_blur" => {
            let r = c.px("radius");
            let ra = r * smoothstep(0.0, 0.55, p);
            let rb = r * (1.0 - smoothstep(0.45, 1.0, p));
            let n = ((r * 0.8) as usize).clamp(8, 48);
            let ia = Image::from_frame(&c.a);
            let ib = Image::from_frame(&c.b);
            paint(c.w, c.h, |x, y| {
                let a = if k < 1.0 {
                    disc_blur(&ia, x, y, ra, n)
                } else {
                    [0.0; 4]
                };
                let b = if k > 0.0 {
                    disc_blur(&ib, x, y, rb, n)
                } else {
                    [0.0; 4]
                };
                mix(a, b, k)
            })
        }
        "light_sweep" => {
            let (dx, dy) = angle_dir(c.num("angle"));
            let bw = c.px("width").max(2.0);
            let col = c.color("color");
            let amt = c.frac("amount");
            let ends = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
                .map(|(cx, cy): (f32, f32)| cx * dx + cy * dy);
            let lo = ends.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = ends.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let e = lo - bw + p * (hi - lo + 2.0 * bw);
            paint(c.w, c.h, |x, y| {
                let d = x * dx + y * dy - e;
                let cc = mix(
                    c.pa(x, y),
                    c.pb(x, y),
                    1.0 - smoothstep(-bw * 0.3, bw * 0.3, d),
                );
                add_light(cc, col, (-(d / (bw * 0.35)).powi(2)).exp() * amt * 2.0)
            })
        }
        "phosphor" => {
            let col = c.color("color");
            let decay = c.frac("decay").clamp(0.0, 1.0);
            let kk = smoothstep(0.15, 0.85, p);
            let persist = (1.0 - p).powf(0.5 + 3.0 * decay) * smoothstep(0.0, 0.15, p);
            paint(c.w, c.h, |x, y| {
                let a = c.pa(x, y);
                let cc = mix(a, c.pb(x, y), kk);
                let l = perceptual_luma(a).powi(2);
                add_light(cc, col, l * persist * 1.5)
            })
        }
        "radial_blur" => {
            let (cx, cy) = c.center();
            let max = c.num("angle").to_radians();
            let ang = max * env;
            let n = taps(ang * w.max(h) * 0.5);
            let (ra, rb) = (max * 0.25 * ease_in(p), -max * 0.25 * (1.0 - ease_out(p)));
            let ia = Image::from_frame(&c.a);
            let ib = Image::from_frame(&c.b);
            paint(c.w, c.h, |x, y| {
                let rot = |r: f32| {
                    let (s, cs) = (-r).sin_cos();
                    let (ux, uy) = (x - cx, y - cy);
                    (cx + ux * cs - uy * s, cy + ux * s + uy * cs)
                };
                let a = if k < 1.0 {
                    let (sx, sy) = rot(ra);
                    spin_blur(&ia, sx, sy, cx, cy, ang, n)
                } else {
                    [0.0; 4]
                };
                let b = if k > 0.0 {
                    let (sx, sy) = rot(rb);
                    spin_blur(&ib, sx, sy, cx, cy, ang, n)
                } else {
                    [0.0; 4]
                };
                mix(a, b, k)
            })
        }
        "ray" => {
            let (cx, cy) = c.center();
            let amt = c.frac("amount");
            let len = c.frac("length").clamp(0.0, 1.0);
            let b0 = lerp(Image::from_frame(&c.a), &Image::from_frame(&c.b), k);
            let bright = paint_image(c.w, c.h, |x, y| {
                let cc = b0.get(x as usize, y as usize);
                let l = (perceptual_luma(cc) - 0.55).max(0.0) * 2.2;
                [cc[0] * l, cc[1] * l, cc[2] * l, cc[3] * l]
            });
            let n = 24;
            paint(c.w, c.h, |x, y| {
                let cc = b0.get(x as usize, y as usize);
                let r = zoom_blur(&bright, x, y, cx, cy, len * 0.9, n);
                let g = amt * env * 3.0;
                [
                    cc[0] + r[0] * g,
                    cc[1] + r[1] * g,
                    cc[2] + r[2] * g,
                    cc[3].max(r[3] * g.min(1.0)),
                ]
            })
        }
        "solarize" => {
            let amt = c.frac("amount").clamp(0.0, 1.0) * env;
            paint(c.w, c.h, |x, y| {
                let cc = base(c, x, y, k);
                let sol = |v: f32| {
                    let g = v.max(0.0).powf(1.0 / 2.2).min(1.0);
                    let s = if g > 0.5 { 1.0 - g } else { g } * 2.0;
                    s.min(1.0).powf(2.2)
                };
                let a = cc[3];
                let s = [sol(cc[0]) * a, sol(cc[1]) * a, sol(cc[2]) * a, a];
                mix(cc, s, amt)
            })
        }
        "stripe" => {
            let n = c.num("stripes").round().clamp(1.0, 64.0);
            let (dx, dy) = angle_dir(c.num("angle") + 90.0);
            let (px_, py_) = (-dy, dx);
            let col = c.color("color");
            let ends = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
            let rng = |f: &dyn Fn(f32, f32) -> f32| {
                let v = ends.map(|(a, b)| f(a, b));
                (
                    v.iter().copied().fold(f32::INFINITY, f32::min),
                    v.iter().copied().fold(f32::NEG_INFINITY, f32::max),
                )
            };
            let (alo, ahi) = rng(&|x, y| x * dx + y * dy);
            let (clo, chi) = rng(&|x, y| x * px_ + y * py_);
            let span = (ahi - alo).max(1.0);
            let bar = span * 0.08;
            paint(c.w, c.h, |x, y| {
                let i = (((x * px_ + y * py_) - clo) / (chi - clo).max(1.0) * n)
                    .floor()
                    .clamp(0.0, n - 1.0);
                let qi = ((p - 0.4 * i / n) / 0.6).clamp(0.0, 1.0);
                let e = alo - bar + qi * (span + 2.0 * bar);
                let d = x * dx + y * dy - e;
                let cc = mix(c.pa(x, y), c.pb(x, y), 1.0 - smoothstep(-1.0, 1.0, d));
                let light = if d >= 0.0 && d < bar {
                    (1.0 - d / bar).powi(2)
                        * smoothstep(0.0, 0.1, qi)
                        * (1.0 - smoothstep(0.9, 1.0, qi))
                } else {
                    0.0
                };
                add_light(cc, col, light * 1.5)
            })
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendor::transitions::{decode, Frame, Tx};
    use std::collections::HashMap;

    const W: usize = 128;
    const H: usize = 72;

    // ---------------------------------------------------------------------
    // Test frames (the donor's own test content, in the donor's LINEAR space
    // and encoded to Octavius's sRGB bytes).
    // ---------------------------------------------------------------------

    /// One linear colour as Octavius's sRGB straight-alpha bytes.
    fn to_bytes(c: [f32; 4]) -> [u8; 4] {
        let s = |v: f32| (crate::linear_to_srgb(v.clamp(0.0, 1.0) as f64) * 255.0 + 0.5) as u8;
        [
            s(c[0]),
            s(c[1]),
            s(c[2]),
            (c[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8,
        ]
    }

    /// The donor's outgoing test frame: a warm horizontal ramp with a checker
    /// overlay (donor `transitions/tests.rs:17-22`).
    fn frame_a() -> Vec<u8> {
        let mut out = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let u = x as f32 / W as f32;
                let cell = W as f32 / 8.0;
                let chk = if ((x as f32 / cell).floor() as i32 + (y as f32 / cell).floor() as i32)
                    % 2
                    == 0
                {
                    0.15
                } else {
                    0.0
                };
                let c = [
                    0.2 + 0.7 * u + chk,
                    0.1 + 0.3 * (y as f32 / H as f32),
                    0.05 + chk,
                    1.0,
                ];
                let o = (y * W + x) * 4;
                out[o..o + 4].copy_from_slice(&to_bytes(c));
            }
        }
        out
    }

    /// The donor's incoming test frame: a cool vertical ramp with a bright
    /// disc (donor `transitions/tests.rs:23-32`).
    fn frame_b() -> Vec<u8> {
        let mut out = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let v = y as f32 / H as f32;
                let d = ((x as f32 - W as f32 * 0.62).powi(2)
                    + (y as f32 - H as f32 * 0.4).powi(2))
                .sqrt();
                let disc = if d < H as f32 * 0.22 { 0.6 } else { 0.0 };
                let c = [0.05 + disc, 0.2 + 0.2 * v + disc, 0.4 + 0.5 * v, 1.0];
                let o = (y * W + x) * 4;
                out[o..o + 4].copy_from_slice(&to_bytes(c));
            }
        }
        out
    }

    /// A frame of one flat linear colour.
    fn solid(c: [f32; 4]) -> Vec<u8> {
        let mut out = vec![0u8; W * H * 4];
        let b = to_bytes(c);
        for i in 0..(W * H) {
            out[i * 4..i * 4 + 4].copy_from_slice(&b);
        }
        out
    }

    /// A frame that is `c` everywhere except for a bright dot of radius `r`
    /// centred on `(cx, cy)`.
    fn dot(cx: f32, cy: f32, r: f32, c: [f32; 4], bg: [f32; 4]) -> Vec<u8> {
        let mut out = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                let v = if d <= r { c } else { bg };
                let o = (y * W + x) * 4;
                out[o..o + 4].copy_from_slice(&to_bytes(v));
            }
        }
        out
    }

    /// A frame of vertical stripes (a strong horizontal gradient) over a
    /// smooth vertical ramp (a weak vertical gradient).
    fn stripes() -> Vec<u8> {
        let mut out = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let s = if x % 8 < 4 { 0.75 } else { 0.25 };
                let v = 0.8 + 0.2 * (y as f32 / H as f32);
                let o = (y * W + x) * 4;
                out[o..o + 4].copy_from_slice(&to_bytes([s * v, s * v, s * v, 1.0]));
            }
        }
        out
    }

    /// A horizontal ramp from `lo` to `hi` (linear).
    fn ramp(lo: f32, hi: f32) -> Vec<u8> {
        let mut out = vec![0u8; W * H * 4];
        for x in 0..W {
            let v = lo + (hi - lo) * (x as f32 / (W - 1) as f32);
            for y in 0..H {
                let o = (y * W + x) * 4;
                out[o..o + 4].copy_from_slice(&to_bytes([v, v, v, 1.0]));
            }
        }
        out
    }

    // ---------------------------------------------------------------------
    // Harness
    // ---------------------------------------------------------------------

    fn map(params: &[(&str, f64)]) -> HashMap<String, f64> {
        params.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
    }

    fn ctx<'a>(
        kind: &'a str,
        p: f32,
        params: &'a HashMap<String, f64>,
        a: &'a [u8],
        b: &'a [u8],
    ) -> Ctx<'a, 'a> {
        Ctx {
            tx: Tx::new(kind, p, params, W, H),
            a: Frame::new(W, H, a),
            b: Frame::new(W, H, b),
        }
    }

    fn render(kind: &str, p: f32, params: &HashMap<String, f64>, a: &[u8], b: &[u8]) -> Vec<f32> {
        apply(kind, &ctx(kind, p, params, a, b))
            .unwrap_or_else(|| panic!("{kind} must be owned by the lights module"))
    }

    /// The largest absolute difference between an output and a source frame,
    /// in the donor's linear-light premultiplied space.
    fn max_diff(out: &[f32], frame: &[u8]) -> f32 {
        out.chunks(4)
            .zip(frame.chunks(4))
            .map(|(o, f)| {
                let c = decode(f[0], f[1], f[2], f[3]);
                (0..4).map(|k| (o[k] - c[k]).abs()).fold(0.0f32, f32::max)
            })
            .fold(0.0f32, f32::max)
    }

    /// The mean absolute difference between an output and a source frame.
    fn mean_abs(out: &[f32], frame: &[u8]) -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for (o, f) in out.chunks(4).zip(frame.chunks(4)) {
            let c = decode(f[0], f[1], f[2], f[3]);
            for k in 0..4 {
                sum += (o[k] - c[k]).abs();
                n += 1;
            }
        }
        sum / n as f32
    }

    /// The mean absolute difference between two outputs.
    fn mean_diff(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).abs())
            .sum::<f32>()
            / a.len() as f32
    }

    /// The mean absolute horizontal gradient of an output.
    fn h_gradient(out: &[f32]) -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for y in 0..H {
            for x in 0..W - 1 {
                let o = (y * W + x) * 4;
                sum += (out[o] - out[o + 4]).abs();
                n += 1;
            }
        }
        sum / n as f32
    }

    /// The mean absolute vertical gradient of an output.
    fn v_gradient(out: &[f32]) -> f32 {
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for y in 0..H - 1 {
            for x in 0..W {
                let o = (y * W + x) * 4;
                sum += (out[o] - out[o + W * 4]).abs();
                n += 1;
            }
        }
        sum / n as f32
    }

    /// The mean value of one channel of an output.
    fn channel(out: &[f32], k: usize) -> f32 {
        out.iter().skip(k).step_by(4).sum::<f32>() / (out.len() / 4) as f32
    }

    /// The number of pixels whose red channel is above `t`.
    fn lit(out: &[f32], t: f32) -> usize {
        out.chunks(4).filter(|c| c[0] > t).count()
    }

    /// One pixel of an output, for the failure messages.
    fn px(out: &[f32], x: usize, y: usize) -> [f32; 4] {
        let o = (y * W + x) * 4;
        [out[o], out[o + 1], out[o + 2], out[o + 3]]
    }

    /// THE DONOR'S CONTRACT, per kind: `p = 0` is exactly A, `p = 1` is
    /// exactly B, the output is finite, and it changes continuously near both
    /// ends.
    ///
    /// The donor's own `apply` short-circuits `p <= 0` and `p >= 1` to the
    /// source frame, so the donor never runs a kernel at the ends. Octavius
    /// has no such short-circuit - the kernel runs there too - so the
    /// contract is asserted on the KERNEL's output. `tol` is the largest
    /// deviation the donor's own maths allows at the ends: it is 1e-6 for
    /// every kernel except `light_sweep`, whose sweep leaves a residual
    /// glow of about 5e-4 at `p = 0` (the donor never showed it because it
    /// short-circuited).
    fn contract(kind: &str, params: &[(&str, f64)], tol: f32) {
        let a = frame_a();
        let b = frame_b();
        let m = map(params);

        let at0 = render(kind, 0.0, &m, &a, &b);
        let at1 = render(kind, 1.0, &m, &a, &b);
        assert_eq!(at0.len(), W * H * 4, "{kind}: wrong output length");
        assert_eq!(at1.len(), W * H * 4, "{kind}: wrong output length");
        assert!(
            at0.iter().all(|v| v.is_finite()),
            "{kind}: p=0 is not finite"
        );
        assert!(
            at1.iter().all(|v| v.is_finite()),
            "{kind}: p=1 is not finite"
        );
        let d0 = max_diff(&at0, &a);
        let d1 = max_diff(&at1, &b);
        assert!(d0 <= tol, "{kind}: p=0 is not A (Δ {d0} > {tol})");
        assert!(d1 <= tol, "{kind}: p=1 is not B (Δ {d1} > {tol})");

        // continuity near both ends (the donor's own thresholds)
        let near0 = render(kind, 0.01, &m, &a, &b);
        let near1 = render(kind, 0.99, &m, &a, &b);
        assert!(
            near0.iter().all(|v| v.is_finite()),
            "{kind}: p=0.01 is not finite"
        );
        assert!(
            near1.iter().all(|v| v.is_finite()),
            "{kind}: p=0.99 is not finite"
        );
        let c0 = mean_abs(&near0, &a);
        let c1 = mean_abs(&near1, &b);
        assert!(c0 < 0.06, "{kind}: p=0.01 jumps away from A by {c0}");
        assert!(c1 < 0.06, "{kind}: p=0.99 jumps away from B by {c1}");

        // the midpoint is a real transition and sane (the donor's own test)
        for p in [0.3f32, 0.5, 0.7] {
            let mid = render(kind, p, &m, &a, &b);
            assert!(
                mid.iter().all(|v| v.is_finite()),
                "{kind} p={p}: not finite"
            );
            assert!(
                mid.chunks(4).all(|c| (-1e-4..=1.0 + 1e-4).contains(&c[3])),
                "{kind} p={p}: alpha out of range"
            );
            assert!(
                mid.iter().all(|v| *v > -0.3 && *v < 50.0),
                "{kind} p={p}: wild values"
            );
        }
        let mid = render(kind, 0.5, &m, &a, &b);
        let (da, db) = (mean_abs(&mid, &a), mean_abs(&mid, &b));
        assert!(
            da > 0.005 && db > 0.005,
            "{kind}: the midpoint equals one side (ΔA {da}, ΔB {db})"
        );
    }

    /// The donor's `every_parameter_changes_the_picture`: a parameter that
    /// cannot be seen is a bug.
    fn param_changes(kind: &str, params: &[(&str, f64)], id: &str, v: f64) -> bool {
        let a = frame_a();
        let b = frame_b();
        let base = map(params);
        let mut other = base.clone();
        other.insert(id.to_string(), v);
        [0.25f32, 0.5, 0.75].iter().any(|&p| {
            let r0 = render(kind, p, &base, &a, &b);
            let r1 = render(kind, p, &other, &a, &b);
            mean_diff(&r0, &r1) > 1e-4
        })
    }

    // ---------------------------------------------------------------------
    // Per-kind tests
    // ---------------------------------------------------------------------

    #[test]
    fn burn_chroma_tints_the_picture_and_burns_at_the_midpoint() {
        let params = &[("amount", 80.0)];
        contract("burn_chroma", params, 1e-6);

        // The donor's tint rotates with the progress: at p = 0.25 the hue is
        // a quarter turn (red dominant), at p = 0.5 it is a half turn (green
        // dominant). A flat grey pair makes the tint the only variable.
        let grey = solid([0.5, 0.5, 0.5, 1.0]);
        let m = map(params);
        let q = render("burn_chroma", 0.25, &m, &grey, &grey);
        let half = render("burn_chroma", 0.5, &m, &grey, &grey);
        assert!(
            px(&q, 0, 0)[0] > px(&q, 0, 0)[1],
            "at a quarter turn the burn is red dominant, got {:?}",
            px(&q, 0, 0)
        );
        assert!(
            px(&half, 0, 0)[1] > px(&half, 0, 0)[0],
            "at a half turn the burn is green dominant, got {:?}",
            px(&half, 0, 0)
        );
        // the burn is absent at the ends (the contract) and strongest in the
        // middle: the midpoint is brighter than the quarter turn.
        assert!(
            px(&half, 0, 0)[1] > px(&q, 0, 0)[1],
            "the burn must peak at the midpoint, q={:?} half={:?}",
            px(&q, 0, 0),
            px(&half, 0, 0)
        );
        assert!(
            param_changes("burn_chroma", params, "amount", 20.0),
            "the amount must change the picture"
        );
    }

    #[test]
    fn chroma_leak_adds_moving_light_blobs() {
        let params = &[("amount", 70.0), ("seed", 1.0)];
        contract("chroma_leak", params, 1e-6);

        // The leak blobs DRIFT with the progress, so two progress values in
        // the middle are not the same picture.
        let a = frame_a();
        let b = frame_b();
        let m = map(params);
        let r1 = render("chroma_leak", 0.3, &m, &a, &b);
        let r2 = render("chroma_leak", 0.7, &m, &a, &b);
        assert!(
            mean_diff(&r1, &r2) > 1e-3,
            "the leak blobs must move with the progress"
        );
        assert!(
            param_changes("chroma_leak", params, "seed", 77.0),
            "the seed must change the picture"
        );
    }

    #[test]
    fn light_leak_uses_the_users_colour() {
        let params = &[
            ("amount", 80.0),
            ("seed", 1.0),
            ("colorR", 1.0),
            ("colorG", 0.0),
            ("colorB", 0.0),
        ];
        contract("light_leak", params, 1e-6);

        // The donor's `light_leak` paints the USER's colour into the blobs
        // (and two shades of it), so a red leak must add red light only.
        let black = solid([0.0, 0.0, 0.0, 1.0]);
        let m = map(params);
        let mid = render("light_leak", 0.5, &m, &black, &black);
        assert!(
            channel(&mid, 0) > channel(&mid, 2) + 0.05,
            "a red leak must add red light, got r={} b={}",
            channel(&mid, 0),
            channel(&mid, 2)
        );
    }

    #[test]
    fn cross_zoom_zooms_much_harder_than_zoom_blur() {
        let params = &[("strength", 60.0)];
        contract("cross_zoom", params, 1e-6);

        // The donor's `cross_zoom` zooms by `1 + 3·strength·ease_in(...)`
        // while `zoom_blur` zooms by `1 + 0.1·strength·ease_in(p)` - the
        // cross zoom is a real zoom, the zoom blur is barely one.
        let a = frame_a();
        let b = frame_b();
        let m = map(params);
        let cross = render("cross_zoom", 0.25, &m, &a, &b);
        let zoom = render("zoom_blur", 0.25, &m, &a, &b);
        let dc = mean_abs(&cross, &a);
        let dz = mean_abs(&zoom, &a);
        assert!(
            dc > dz * 1.4 && dc > 0.02,
            "the cross zoom must move the picture much further than the zoom blur (Δ {dc} vs {dz})"
        );
        assert!(
            param_changes("cross_zoom", params, "strength", 20.0),
            "the zoom strength must change the picture"
        );
    }

    #[test]
    fn zoom_blur_keeps_the_frame_and_blurs_it() {
        let params = &[("strength", 50.0)];
        contract("zoom_blur", params, 1e-6);
        let a = frame_a();
        let b = frame_b();
        let m = map(params);
        let mid = render("zoom_blur", 0.5, &m, &a, &b);
        assert!(
            mean_abs(&mid, &a) > 0.005,
            "the zoom blur must blur the frame at the midpoint"
        );
        assert!(
            param_changes("zoom_blur", params, "strength", 10.0),
            "the strength must change the picture"
        );
    }

    #[test]
    fn directional_blur_smears_horizontally_only() {
        let params = &[("angle", 90.0), ("blur", 400.0)];
        contract("directional_blur_transition", params, 1e-6);

        // The donor's angle is 90° for a horizontal blur, so the HORIZONTAL
        // gradient is crushed while the VERTICAL one (a smooth ramp) is
        // untouched.
        let s = stripes();
        let m = map(params);
        let mid = render("directional_blur_transition", 0.5, &m, &s, &s);
        let h0 = h_gradient(&render("directional_blur_transition", 0.01, &m, &s, &s));
        let h1 = h_gradient(&mid);
        let v0 = v_gradient(&render("directional_blur_transition", 0.01, &m, &s, &s));
        let v1 = v_gradient(&mid);
        assert!(
            h1 < h0 * 0.4,
            "the horizontal gradient must be crushed (Δ {h0} -> {h1})"
        );
        assert!(
            (v1 - v0).abs() < v0.max(1e-4) * 0.2 + 1e-4,
            "the vertical gradient must survive (Δ {v0} -> {v1})"
        );
        assert!(
            param_changes("directional_blur_transition", params, "blur", 40.0),
            "the blur length must change the picture"
        );
    }

    #[test]
    fn flare_puts_a_tinted_blob_at_the_centre_of_the_midpoint() {
        let params = &[
            ("amount", 80.0),
            ("angle", 20.0),
            ("colorR", 1.0),
            ("colorG", 0.0),
            ("colorB", 0.0),
        ];
        contract("flare", params, 1e-6);

        // The donor's flare sits at the frame centre at p = 0.5 and travels
        // along the flare axis; it is painted in the flare's colour.
        let grey = solid([0.25, 0.25, 0.25, 1.0]);
        let m = map(params);
        let half = render("flare", 0.5, &m, &grey, &grey);
        let early = render("flare", 0.2, &m, &grey, &grey);
        let centre = (H / 2) * W + (W / 2);
        let c0 = &half[centre * 4..centre * 4 + 4];
        let c1 = &early[centre * 4..centre * 4 + 4];
        assert!(
            c0[0] > c1[0] * 3.0,
            "the flare core must be at the centre at the midpoint ({c0:?} vs {c1:?})"
        );
        assert!(
            c0[0] > c0[2] + 0.5,
            "the flare must be painted in its colour, got {c0:?}"
        );
        assert!(
            param_changes("flare", params, "amount", 20.0),
            "the amount must change the picture"
        );
    }

    #[test]
    fn flash_is_a_short_white_burst_at_the_midpoint() {
        let params = &[
            ("intensity", 100.0),
            ("colorR", 1.0),
            ("colorG", 1.0),
            ("colorB", 1.0),
        ];
        contract("flash", params, 1e-6);

        // The donor's flash is a narrow gaussian centred on p = 0.5, so the
        // midpoint IS the flash colour and a third of the way in is not.
        let a = frame_a();
        let b = frame_b();
        let m = map(params);
        let half = render("flash", 0.5, &m, &a, &b);
        let third = render("flash", 0.3, &m, &a, &b);
        assert!(
            channel(&half, 0) > 0.95 && channel(&half, 1) > 0.95,
            "the midpoint must be the flash colour, got {} {}",
            channel(&half, 0),
            channel(&half, 1)
        );
        assert!(
            channel(&third, 0) < 0.9,
            "the flash must be short, third={} half={}",
            channel(&third, 0),
            channel(&half, 0)
        );
        assert!(
            param_changes("flash", params, "intensity", 30.0),
            "the intensity must change the picture"
        );
    }

    #[test]
    fn glow_adds_a_blurred_copy_that_peaks_at_the_midpoint() {
        let params = &[("radius", 40.0), ("intensity", 80.0)];
        contract("glow", params, 1e-6);

        // The donor's glow adds the BLURRED frame, so a bright dot spreads
        // into its neighbours - and the gain peaks at the midpoint.
        let src = dot(
            W as f32 / 2.0,
            H as f32 / 2.0,
            2.0,
            [1.0, 1.0, 1.0, 1.0],
            [0.0; 4],
        );
        let black = solid([0.0, 0.0, 0.0, 1.0]);
        let m = map(params);
        let half = render("glow", 0.5, &m, &src, &black);
        let early = render("glow", 0.05, &m, &src, &black);
        let neighbour = (H / 2) * W + (W / 2 + 8);
        assert!(
            half[neighbour * 4] > early[neighbour * 4] * 3.0,
            "the glow must spread the dot at the midpoint ({:?} vs {:?})",
            px(&half, W / 2 + 8, H / 2),
            px(&early, W / 2 + 8, H / 2)
        );
        assert!(
            param_changes("glow", params, "radius", 10.0),
            "the radius must change the picture"
        );
    }

    #[test]
    fn lens_blur_blurs_into_a_disc_at_the_midpoint() {
        let params = &[("radius", 30.0)];
        contract("lens_blur", params, 1e-6);

        // The donor's disc blur radius peaks at the midpoint, so the frame is
        // crisp near the ends and soft in the middle.
        let s = stripes();
        let m = map(params);
        let near = render("lens_blur", 0.01, &m, &s, &s);
        let half = render("lens_blur", 0.5, &m, &s, &s);
        assert!(
            h_gradient(&near) > h_gradient(&half) * 3.0,
            "the disc blur must soften the frame at the midpoint ({} vs {})",
            h_gradient(&near),
            h_gradient(&half)
        );
        assert!(
            param_changes("lens_blur", params, "radius", 8.0),
            "the radius must change the picture"
        );
    }

    #[test]
    fn light_sweep_sweeps_a_band_across_the_frame() {
        let params = &[("angle", 70.0), ("width", 160.0), ("amount", 80.0)];
        contract("light_sweep", params, 1e-3);

        // The donor's sweep travels along the angle axis, so the brightest
        // column moves as the progress rises.
        let black = solid([0.0, 0.0, 0.0, 1.0]);
        let m = map(params);
        let brightest = |out: &[f32]| {
            let mut best = (0usize, f32::MIN);
            for x in 0..W {
                let v = out[(H / 2) * W + x] + out[(H / 2) * W + x + 1];
                if v > best.1 {
                    best = (x, v);
                }
            }
            best.0
        };
        let early = brightest(&render("light_sweep", 0.2, &m, &black, &black));
        let late = brightest(&render("light_sweep", 0.8, &m, &black, &black));
        assert!(
            late > early,
            "the sweep must travel across the frame ({early} -> {late})"
        );
        assert!(
            param_changes("light_sweep", params, "width", 30.0),
            "the width must change the picture"
        );
    }

    #[test]
    fn phosphor_leaves_an_afterglow_behind() {
        let params = &[
            ("decay", 50.0),
            ("colorR", 0.55),
            ("colorG", 1.0),
            ("colorB", 0.6),
        ];
        contract("phosphor", params, 1e-6);

        // The donor's phosphor adds the LUMINANCE of A, squared, in the
        // phosphor colour, and the afterglow persists after the cut.
        let grey = solid([0.5, 0.5, 0.5, 1.0]);
        let black = solid([0.0, 0.0, 0.0, 1.0]);
        let m = map(params);
        let early = render("phosphor", 0.2, &m, &grey, &black);
        assert!(
            channel(&early, 1) > channel(&early, 0) + 0.1,
            "the afterglow must be painted in the phosphor colour ({} vs {})",
            channel(&early, 1),
            channel(&early, 0)
        );
        assert!(
            param_changes("phosphor", params, "decay", 10.0),
            "the decay must change the picture"
        );
    }

    #[test]
    fn radial_blur_smears_the_frame_round_the_centre() {
        let params = &[("angle", 40.0)];
        contract("radial_blur", params, 1e-6);

        // The donor's spin blur is strongest at the midpoint, so a bright
        // dot off the centre is smeared along an arc there.
        let src = dot(
            W as f32 * 0.75,
            H as f32 * 0.5,
            2.0,
            [1.0, 1.0, 1.0, 1.0],
            [0.0; 4],
        );
        let black = solid([0.0, 0.0, 0.0, 1.0]);
        let m = map(params);
        let half = render("radial_blur", 0.5, &m, &src, &black);
        let early = render("radial_blur", 0.05, &m, &src, &black);
        assert!(
            lit(&half, 0.02) > lit(&early, 0.02),
            "the spin blur must smear the dot at the midpoint ({} vs {} lit)",
            lit(&half, 0.02),
            lit(&early, 0.02)
        );
        assert!(
            param_changes("radial_blur", params, "angle", 120.0),
            "the angle must change the picture"
        );
    }

    #[test]
    fn ray_draws_radial_streaks_along_the_radius() {
        let params = &[("amount", 80.0), ("length", 50.0)];
        contract("ray", params, 1e-6);

        // The donor's ray is a ZOOM blur of the bright parts of the frame:
        // every pixel gathers light along the RADIUS towards the centre, so
        // a bright dot off the centre streaks along that radius - and only
        // along it.
        let src = dot(
            W as f32 * 0.9,
            H as f32 * 0.5,
            2.0,
            [1.0, 1.0, 1.0, 1.0],
            [0.0; 4],
        );
        let black = solid([0.0, 0.0, 0.0, 1.0]);
        let m = map(params);
        let mid = render("ray", 0.5, &m, &src, &black);
        let dot_x = (W as f32 * 0.9) as usize;
        // on the radius, further out: the streak
        let streak_x = dot_x + 9;
        // the same distance from the centre, but off the radius
        let off_axis = (dot_x, H / 2 + 24);
        assert!(
            px(&mid, streak_x, H / 2)[0] > 0.01,
            "the ray must streak along the radius ({:?})",
            px(&mid, streak_x, H / 2)
        );
        assert!(
            px(&mid, off_axis.0, off_axis.1)[0] < 0.005,
            "the ray must not spread off the radius ({:?})",
            px(&mid, off_axis.0, off_axis.1)
        );
        assert!(
            px(&mid, dot_x, H / 2)[0] > px(&mid, streak_x, H / 2)[0],
            "the source must stay the brightest ({:?} vs {:?})",
            px(&mid, dot_x, H / 2),
            px(&mid, streak_x, H / 2)
        );
        assert!(
            param_changes("ray", params, "length", 10.0),
            "the length must change the picture"
        );
    }

    #[test]
    fn solarize_inverts_the_tone_curve_at_the_midpoint() {
        let params = &[("amount", 100.0)];
        contract("solarize", params, 1e-6);

        // The donor's solarize inverts the tonal response: dark pixels get
        // brighter and bright pixels get darker.
        let r = ramp(0.05, 0.9);
        let m = map(params);
        let mid = render("solarize", 0.5, &m, &r, &r);
        let dark = mid[4 * 0];
        let bright = mid[4 * (W - 1)];
        assert!(
            dark > 0.05,
            "a dark pixel must get brighter under solarize, got {dark}"
        );
        assert!(
            bright < 0.3,
            "a bright pixel must get darker under solarize, got {bright}"
        );
        assert!(
            param_changes("solarize", params, "amount", 30.0),
            "the amount must change the picture"
        );
    }

    #[test]
    fn stripe_sweeps_bands_across_the_frame() {
        let params = &[
            ("stripes", 8.0),
            ("angle", 30.0),
            ("colorR", 1.0),
            ("colorG", 1.0),
            ("colorB", 1.0),
        ];
        contract("stripe", params, 1e-6);

        // The donor's stripes sweep across the frame, so the picture at
        // p = 0.3 and at p = 0.7 is not the same picture.
        let a = frame_a();
        let b = frame_b();
        let m = map(params);
        let r1 = render("stripe", 0.3, &m, &a, &b);
        let r2 = render("stripe", 0.7, &m, &a, &b);
        assert!(
            mean_diff(&r1, &r2) > 1e-3,
            "the stripes must sweep across the frame"
        );
        assert!(
            param_changes("stripe", params, "stripes", 3.0),
            "the stripe count must change the picture"
        );
    }
}
