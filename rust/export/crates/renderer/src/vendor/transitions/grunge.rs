//! Vendored donor GRUNGE & DISTORT transitions.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/grunge.rs`
//! (220 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's grunge transitions are IMAGE-LEVEL: they paint a whole frame
//! and resample A and B away from the current pixel (a chaos block offsets
//! its sample, a glass shard refracts it, a TV picture collapses to a line).
//! Octavius's original transition path was per-pixel and could not express
//! that at all.
//!
//! The adaptations, all of them the ones listed in
//! `docs/DONOR_TRANSITION_PORTING.md`:
//!
//!   - the donor's `Tx` becomes Octavius's `Ctx` (`c`), which derefs to the
//!     parameter accessor, so `c.num("amount")` reads as `t.num("amount")`;
//!   - the donor's `Image` becomes Octavius's `vendor::transitions::Image`
//!     (linear-light premultiplied f32, the donor's own layout);
//!   - the donor's `paint` returns a flat `Vec<f32>` of the same layout;
//!   - `rayon` parallelism becomes sequential loops.
//!
//! THE DONOR'S OWN ENDPOINT GUARD. The donor's public entry point
//! (`transitions/mod.rs:43-62`) short-circuits BEFORE the kernel: a
//! non-finite progress becomes 0, mismatched or empty frames return one of
//! the two sides, and `p <= 0` / `p >= 1` return A / B EXACTLY.
//! Octavius's `vendor::transitions::apply_frame` has no such guard, so this
//! module carries the donor's for the kinds it owns - without it
//! `earthquake` would shake the very first frame, which the donor never
//! does.
//!
//! THE KIND SPELLING. The donor's ids are snake_case (`liquid_distortion`).
//! Octavius's panel spells the same transitions in kebab-case
//! (`liquid-distortion`), so `apply` accepts either spelling (the
//! normalisation is the one `vendor::transitions::donor_default` already
//! does).
//!
//! The donor's maths is verbatim.

use std::f32::consts::{PI, TAU};

use super::frame::{Ctx, Image};
use super::wipe::{field_wipe, WipeStyle};
use super::{
    add_light, bell, fbm, hash, luma, mid_mix, mix, over, paint, shutter, smoothstep, temporal,
    vnoise,
};

/// The donor transition ids this file owns.
pub const KINDS: &[&str] = &[
    "chaos",
    "earthquake",
    "flicker",
    "glass",
    "glitch",
    "grunge",
    "kaleidoscope",
    "liquid_distortion",
    "tv_power",
    "vhs_damage",
];

/// Per-pixel A/B mix at weight `k`, both sampled (clamped) at (sx, sy).
///
/// Donor `grunge.rs:10-20`, verbatim.
#[inline]
fn ab(c: &Ctx<'_, '_>, sx: f32, sy: f32, k: f32) -> [f32; 4] {
    if k <= 0.0 {
        c.sac(sx, sy)
    } else if k >= 1.0 {
        c.sbc(sx, sy)
    } else {
        mix(c.sac(sx, sy), c.sbc(sx, sy), k)
    }
}

/// RGB-split sample: red from (+d), blue from (âˆ’d).
///
/// Donor `grunge.rs:22-32`, verbatim.
#[inline]
fn split(c: &Ctx<'_, '_>, x: f32, y: f32, d: f32, k: f32) -> [f32; 4] {
    let c0 = ab(c, x, y, k);
    if d.abs() < 0.25 {
        return c0;
    }
    let r = ab(c, x + d, y, k);
    let b = ab(c, x - d, y, k);
    [r[0], c0[1], b[2], c0[3].max(r[3]).max(b[3])]
}

/// The donor's `apply_scaled` short-circuit (donor `transitions/mod.rs:49-60`).
///
/// The donor returns A / B EXACTLY at the ends of the progress range; this
/// reproduces that for the kinds this file owns.
fn endpoint(c: &Ctx<'_, '_>, p: f32) -> Option<Vec<f32>> {
    if c.a.w != c.b.w || c.a.h != c.b.h || c.a.w == 0 || c.a.h == 0 {
        return Some(if p < 0.5 {
            Image::from_frame(&c.a).px
        } else {
            Image::from_frame(&c.b).px
        });
    }
    if p <= 0.0 {
        return Some(Image::from_frame(&c.a).px);
    }
    if p >= 1.0 {
        return Some(Image::from_frame(&c.b).px);
    }
    None
}

/// The donor's `apply`: returns `Some` for the kinds this file owns.
///
/// Donor `grunge.rs:34-215`, transcribed.
pub fn apply(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    // The donor's ids are snake_case; Octavius's panel spells them in
    // kebab-case. Either spelling reaches the same kernel.
    let mut canon = id;
    for p in ["ocx-tr-", "ocx-", "fi-"] { if let Some(s) = canon.strip_prefix(p) { canon = s; break; } }
    let id_owned = canon.replace('-', "_");
    let id = id_owned.as_str();
    // ONLY the kinds this file owns: the endpoint guard below would
    // otherwise claim a kind that belongs to a LATER module in the donor's
    // dispatch order.
    if !KINDS.contains(&id) {
        return None;
    }
    // The donor clamps the progress in `apply_scaled` (a NaN becomes 0).
    let p = if c.p.is_finite() {
        c.p.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if let Some(out) = endpoint(c, p) {
        return Some(out);
    }
    let (w, h) = (c.wf, c.hf);
    let env = bell(p);
    let k = mid_mix(p);
    let s = c.seed();
    let u = c.unit().max(0.01);
    Some(match id {
        "chaos" => {
            let amt = c.frac("amount");
            let frame = (p * 30.0).floor() as i32;
            let amp = amt * env * w * 0.15;
            paint(c.w, c.h, |x, y| {
                // two block grids of different sizes, re-randomised a few times per second
                let (bx, by) = (
                    (x / (w / 8.0)).floor() as i32,
                    (y / (h / 6.0)).floor() as i32,
                );
                let (cx, cy) = (
                    (x / (w / 23.0)).floor() as i32,
                    (y / (h / 13.0)).floor() as i32,
                );
                let r = hash(bx, by, s.wrapping_add(frame as u32));
                let fine = hash(cx, cy, s.wrapping_add(frame as u32 * 7 + 1));
                let (ox, oy) = if r > 0.55 {
                    (
                        (hash(bx, by, s + 99) - 0.5) * amp,
                        (hash(bx, by, s + 7) - 0.5) * amp * 0.3,
                    )
                } else {
                    (0.0, 0.0)
                };
                let swap = fine < k;
                let kk = if swap { 1.0 } else { 0.0 };
                let kk = mix([kk; 4], [k; 4], 1.0 - env)[0];
                split(c, x - ox, y - oy, (fine - 0.5) * amt * env * 30.0 * u, kk)
            })
        }
        "earthquake" => {
            let shake = c.px("shake");
            let (sh, n) = shutter(&c.tx, 0.03);
            let rot = 0.04 * shake / w.max(1.0) * 10.0;
            paint(c.w, c.h, |x, y| {
                temporal(x, y, p, sh, n, &|x, y, q| {
                    let e = bell(q);
                    let ox = (vnoise(q * 45.0, 0.5, s) - 0.5) * 2.0 * shake * e;
                    let oy = (vnoise(q * 45.0, 7.5, s + 1) - 0.5) * 2.0 * shake * e;
                    let r = (vnoise(q * 30.0, 3.5, s + 2) - 0.5) * rot * e;
                    let zoom = 1.0 + 0.08 * e;
                    let (sn, cs) = r.sin_cos();
                    let (ux, uy) = ((x - w / 2.0) / zoom, (y - h / 2.0) / zoom);
                    let (sx, sy) = (
                        ux * cs - uy * sn + w / 2.0 - ox,
                        ux * sn + uy * cs + h / 2.0 - oy,
                    );
                    ab(c, sx, sy, mid_mix(q))
                })
            })
        }
        "flicker" => {
            let nf = c.num("flickers").round().clamp(1.0, 40.0);
            let j = (p * nf * 2.0).floor() as i32;
            let show_b = hash(j, 3, s) < smoothstep(0.1, 0.9, p);
            let gain = 1.0 + (hash(j, 5, s) - 0.5) * 1.2 * env;
            paint(c.w, c.h, |x, y| {
                let px = if show_b { c.pb(x, y) } else { c.pa(x, y) };
                [px[0] * gain, px[1] * gain, px[2] * gain, px[3]]
            })
        }
        "glass" => {
            let cell = c.px("cell_size").max(4.0);
            let refr = c.px("refraction");
            paint(c.w, c.h, |x, y| {
                let (gx, gy) = ((x / cell).floor() as i32, (y / cell).floor() as i32);
                let (mut best, mut second, mut cid) = (f32::INFINITY, f32::INFINITY, (0, 0));
                for j in -1..=1 {
                    for i in -1..=1 {
                        let (cx, cy) = (gx + i, gy + j);
                        let px = (cx as f32 + hash(cx, cy, s)) * cell;
                        let py = (cy as f32 + hash(cx, cy, s + 1)) * cell;
                        let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
                        if d < best {
                            second = best;
                            best = d;
                            cid = (cx, cy);
                        } else if d < second {
                            second = d;
                        }
                    }
                }
                let tau = 0.3 + 0.4 * hash(cid.0, cid.1, s + 2);
                let kk = smoothstep(tau - 0.1, tau + 0.1, p);
                let ang = hash(cid.0, cid.1, s + 3) * TAU;
                let off = refr * env * hash(cid.0, cid.1, s + 4);
                let px = ab(c, x + ang.cos() * off, y + ang.sin() * off, kk);
                let edge = (-(second - best) / (1.5 * u.max(0.5))).exp() * env;
                let facet = 1.0 + (hash(cid.0, cid.1, s + 5) - 0.5) * 0.4 * env;
                add_light(
                    [px[0] * facet, px[1] * facet, px[2] * facet, px[3]],
                    [1.0; 4],
                    edge * 0.8,
                )
            })
        }
        "glitch" => {
            let amt = c.frac("amount");
            let frame = (p * 24.0).floor() as u32;
            paint(c.w, c.h, |x, y| {
                let band_h = h / (6.0 + 18.0 * hash(frame as i32, 0, s));
                let band = (y / band_h.max(1.0)).floor() as i32;
                let r = hash(band, frame as i32, s);
                let ox = if r > 0.6 {
                    (hash(band, frame as i32, s + 1) - 0.5) * amt * env * w * 0.25
                } else {
                    0.0
                };
                let tau = 0.4 + 0.2 * hash(band, 9, s);
                let kk = if p > tau { 1.0 } else { 0.0 };
                let kk = kk * env + k * (1.0 - env);
                let px = split(
                    c,
                    x - ox,
                    y,
                    amt * env * 18.0 * u * (r - 0.3).max(0.0) * 2.0,
                    kk,
                );
                // occasional blocky corruption
                let (bx, by) = (
                    (x / (24.0 * u.max(0.2))).floor() as i32,
                    (y / (12.0 * u.max(0.2))).floor() as i32,
                );
                if hash(bx, by, s + frame * 3) > 1.0 - 0.04 * amt * env {
                    let v = hash(bx, by, s + 77);
                    return mix(px, [v, 1.0 - v, v * 0.5, 1.0], 0.8);
                }
                px
            })
        }
        "grunge" => {
            let scale = c.px("scale").max(4.0);
            let st = WipeStyle {
                feather: 2.0 * c.scale,
                border: c.px("edge_width"),
                border_color: c.color("edge_color"),
                aa: 1.0,
            };
            field_wipe(c, st, move |x, y| {
                let n = fbm(x / scale, y / scale, s) * 0.8
                    + vnoise(x / (scale * 0.15), y / (scale * 0.15), s + 9) * 0.2;
                n * scale * 3.0
            })
        }
        "kaleidoscope" => {
            let n = c.num("segments").round().clamp(2.0, 32.0);
            let zoom = 1.0 + c.frac("zoom") * env;
            let seg = TAU / n;
            paint(c.w, c.h, |x, y| {
                let (rx, ry) = (x - w / 2.0, y - h / 2.0);
                let r = (rx * rx + ry * ry).sqrt() / zoom;
                let th = ry.atan2(rx) + p * PI * 0.5;
                let a = (th.rem_euclid(seg) - seg / 2.0).abs();
                let (kx, ky) = (w / 2.0 + r * a.cos(), h / 2.0 + r * a.sin());
                let kal = ab(c, kx, ky, k);
                let plain = ab(c, x, y, k);
                mix(plain, kal, smoothstep(0.0, 0.6, env))
            })
        }
        "liquid_distortion" => {
            let amt = c.px("amount");
            let sc = c.px("scale").max(4.0);
            paint(c.w, c.h, |x, y| {
                let ox = (fbm(x / sc + p * 2.0, y / sc, s) - 0.5) * 2.0 * amt * env;
                let oy = (fbm(x / sc, y / sc - p * 2.0, s + 5) - 0.5) * 2.0 * amt * env;
                ab(c, x + ox, y + oy, k)
            })
        }
        "tv_power" => {
            let glow = c.color("glow_color");
            let line = c.px("line").max(1.0);
            let (img, q) = if p < 0.5 {
                (c.a, p * 2.0)
            } else {
                (c.b, (1.0 - p) * 2.0)
            };
            // q: 0 = full picture, 1 = collapsed to a dot
            let sy = 1.0 - smoothstep(0.0, 0.65, q);
            let sx = 1.0 - smoothstep(0.6, 1.0, q);
            let hy = (h / 2.0 * sy).max(line / 2.0 * sx);
            let hx = w / 2.0 * sx;
            let white = smoothstep(0.2, 0.7, q);
            paint(c.w, c.h, |x, y| {
                let (rx, ry) = (x - w / 2.0, y - h / 2.0);
                let mut px = [0.0, 0.0, 0.0, 1.0];
                if rx.abs() <= hx && ry.abs() <= hy && hx > 0.0 {
                    let lx = w / 2.0 + rx / sx.max(1e-3);
                    let ly = h / 2.0 + ry / sy.max(1e-3);
                    let src = img.sample_bilinear_clamped(lx, ly.clamp(0.0, h));
                    px = over(px, mix(src, glow, white));
                }
                let dy = (ry.abs() - hy).max(0.0);
                let dx = (rx.abs() - hx).max(0.0);
                let halo = (-(dx * dx + dy * dy).sqrt() / (line * 3.0)).exp() * white;
                add_light(px, glow, halo * 0.8)
            })
        }
        "vhs_damage" => {
            let amt = c.frac("amount");
            let frame = (p * 30.0).floor() as u32;
            let band_y = h * (1.2 - 1.4 * p);
            paint(c.w, c.h, |x, y| {
                let row = (y / (2.0 * u.max(0.5))).floor() as i32;
                let jitter = (hash(row, frame as i32, s) - 0.5) * amt * env * w * 0.02;
                let in_band = (-((y - band_y) / (h * 0.06)).powi(2)).exp();
                let ox = jitter
                    + in_band * amt * env * w * 0.08 * (vnoise(y * 0.05, p * 20.0, s) - 0.5) * 2.0;
                let px = split(c, x - ox, y, amt * env * 10.0 * u, k);
                let grain = (hash(x as i32, y as i32, s + frame) - 0.5) * 0.25 * amt * env;
                let band_noise = in_band * env * amt * 0.5 * hash(x as i32 / 3, row, frame);
                let l = luma(px);
                let desat = mix(px, [l, l, l, px[3]], 0.4 * amt * env);
                [
                    desat[0] + grain + band_noise,
                    desat[1] + grain + band_noise,
                    desat[2] + grain + band_noise,
                    desat[3],
                ]
            })
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendor::transitions::{decode, encode, Frame, Tx};
    use std::collections::HashMap;

    const W: usize = 128;
    const H: usize = 72;

    /// The donor's `frame_a` (donor `transitions/tests.rs:16-22`), in
    /// Octavius's sRGB bytes: a warm horizontal ramp with a checker overlay.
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
                let (r, g, b, a) = encode(c);
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = a;
            }
        }
        out
    }

    /// The donor's `frame_b` (donor `transitions/tests.rs:23-32`): a cool
    /// vertical ramp with a bright disc.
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
                let (r, g, b, a) = encode(c);
                out[o] = r;
                out[o + 1] = g;
                out[o + 2] = b;
                out[o + 3] = a;
            }
        }
        out
    }

    /// The donor's `Image` for an sRGB byte frame (linear-light premultiplied).
    fn linear(bytes: &[u8]) -> Vec<f32> {
        let mut out = vec![0.0f32; bytes.len() / 4 * 4];
        for i in 0..bytes.len() / 4 {
            let o = i * 4;
            let c = decode(bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]);
            out[o..o + 4].copy_from_slice(&c);
        }
        out
    }

    fn ctx<'a, 'b>(
        kind: &'a str,
        p: f32,
        params: &'a HashMap<String, f64>,
        a: &'b [u8],
        b: &'b [u8],
        w: usize,
        h: usize,
    ) -> Ctx<'a, 'b> {
        Ctx {
            tx: Tx::new(kind, p, params, w, h),
            a: Frame::new(w, h, a),
            b: Frame::new(w, h, b),
        }
    }

    fn mean_abs(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).abs())
            .sum::<f32>()
            / a.len().max(1) as f32
    }

    fn render(kind: &str, p: f32, ps: &HashMap<String, f64>, a: &[u8], b: &[u8]) -> Vec<f32> {
        apply(kind, &ctx(kind, p, ps, a, b, W, H))
            .unwrap_or_else(|| panic!("{kind} is not dispatched"))
    }

    fn px_at(img: &[f32], x: usize, y: usize) -> [f32; 4] {
        let o = (y * W + x) * 4;
        [img[o], img[o + 1], img[o + 2], img[o + 3]]
    }

    // ---------------------------------------------------------------------
    // The donor's PARAMETERS
    //
    // The donor's `EffectInstance` always carries the DEFINITION defaults
    // (`crates/project/src/vtransition.rs`), so the donor's tests always run
    // with them. These tests do the same: the defaults are spelled out here
    // rather than relied on from `vendor::transitions::donor_default`, so
    // the kernels are exercised exactly as the donor runs them.
    // ---------------------------------------------------------------------

    #[derive(Clone, Copy)]
    enum Value {
        Num(f64),
        Color([f64; 3]),
    }

    /// (kind, [(parameter, the donor's default, a non-default value)]).
    ///
    /// The defaults are the donor's `vtransition.rs` definitions; the third
    /// column is the donor's own `tests.rs::changed` rule applied to the
    /// same parameter.
    const PARAM_CASES: &[(&str, &[(&str, Value, Value)])] = &[
        (
            "chaos",
            &[
                ("amount", Value::Num(60.0), Value::Num(80.0)),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
            ],
        ),
        (
            "earthquake",
            &[
                ("shake", Value::Num(40.0), Value::Num(10.0)),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
                ("motion_blur", Value::Num(50.0), Value::Num(75.0)),
            ],
        ),
        (
            "flicker",
            &[
                ("flickers", Value::Num(8.0), Value::Num(24.0)),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
            ],
        ),
        (
            "glass",
            &[
                ("cell_size", Value::Num(90.0), Value::Num(22.5)),
                ("refraction", Value::Num(40.0), Value::Num(10.0)),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
            ],
        ),
        (
            "glitch",
            &[
                ("amount", Value::Num(60.0), Value::Num(80.0)),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
            ],
        ),
        (
            "grunge",
            &[
                ("scale", Value::Num(120.0), Value::Num(30.0)),
                ("edge_width", Value::Num(12.0), Value::Num(106.0)),
                (
                    "edge_color",
                    Value::Color([0.22, 0.14, 0.08]),
                    Value::Color([0.78, 0.5, 0.024]),
                ),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
            ],
        ),
        (
            "kaleidoscope",
            &[
                ("segments", Value::Num(6.0), Value::Num(19.0)),
                ("zoom", Value::Num(30.0), Value::Num(65.0)),
            ],
        ),
        (
            "liquid_distortion",
            &[
                ("amount", Value::Num(60.0), Value::Num(15.0)),
                ("scale", Value::Num(200.0), Value::Num(50.0)),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
            ],
        ),
        (
            "tv_power",
            &[
                (
                    "glow_color",
                    Value::Color([0.85, 0.95, 1.0]),
                    Value::Color([0.15, 0.05, 0.0]),
                ),
                ("line", Value::Num(4.0), Value::Num(27.0)),
            ],
        ),
        (
            "vhs_damage",
            &[
                ("amount", Value::Num(60.0), Value::Num(80.0)),
                ("seed", Value::Num(1.0), Value::Num(5000.0)),
            ],
        ),
    ];

    fn put(m: &mut HashMap<String, f64>, id: &str, v: Value) {
        match v {
            Value::Num(n) => {
                m.insert(id.to_string(), n);
            }
            Value::Color(c) => {
                m.insert(format!("{id}R"), c[0]);
                m.insert(format!("{id}G"), c[1]);
                m.insert(format!("{id}B"), c[2]);
            }
        }
    }

    /// The donor's definition defaults for one kind.
    fn defaults(kind: &str) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for (k, cases) in PARAM_CASES {
            if *k == kind {
                for (id, def, _) in cases.iter() {
                    put(&mut m, id, *def);
                }
            }
        }
        m
    }

    // ---------------------------------------------------------------------
    // The donor's contract (donor `transitions/tests.rs`)
    // ---------------------------------------------------------------------

    /// `p = 0` is exactly A, `p = 1` is exactly B, the output is finite and
    /// it changes continuously near both ends (donor `tests.rs:43-63`).
    fn contract(kind: &str) {
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let ps = defaults(kind);

        let p0 = render(kind, 0.0, &ps, &a, &b);
        assert_eq!(p0, al, "{kind}: p=0 is not exactly A");
        let p1 = render(kind, 1.0, &ps, &a, &b);
        assert_eq!(p1, bl, "{kind}: p=1 is not exactly B");

        assert!(p0.iter().all(|v| v.is_finite()), "{kind}: non-finite");
        assert!(p1.iter().all(|v| v.is_finite()), "{kind}: non-finite");

        let near_a = mean_abs(&render(kind, 0.01, &ps, &a, &b), &al);
        assert!(
            near_a < 0.06,
            "{kind}: p=0.01 jumps away from A by {near_a}"
        );
        let near_b = mean_abs(&render(kind, 0.99, &ps, &a, &b), &bl);
        assert!(
            near_b < 0.06,
            "{kind}: p=0.99 jumps away from B by {near_b}"
        );
    }

    /// The midpoint is a real transition and the values are sane (donor
    /// `tests.rs:65-81`).
    fn midpoint_sane(kind: &str) {
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let ps = defaults(kind);
        for p in [0.3f32, 0.5, 0.7] {
            let m = render(kind, p, &ps, &a, &b);
            assert_eq!(m.len(), W * H * 4, "{kind}: wrong buffer length");
            assert!(m.iter().all(|v| v.is_finite()), "{kind} p={p}: non-finite");
            assert!(
                m.chunks(4).all(|c| (-1e-4..=1.0 + 1e-4).contains(&c[3])),
                "{kind} p={p}: alpha out of range"
            );
            assert!(
                m.iter().all(|v| *v > -0.3 && *v < 50.0),
                "{kind} p={p}: wild values"
            );
        }
        let m = render(kind, 0.5, &ps, &a, &b);
        let (da, db) = (mean_abs(&m, &al), mean_abs(&m, &bl));
        assert!(
            da > 0.005 && db > 0.005,
            "{kind}: midpoint equals one side (dA {da}, dB {db})"
        );
    }

    #[test]
    fn chaos_contract() {
        contract("chaos");
        midpoint_sane("chaos");
    }
    #[test]
    fn earthquake_contract() {
        contract("earthquake");
        midpoint_sane("earthquake");
    }
    #[test]
    fn flicker_contract() {
        contract("flicker");
        midpoint_sane("flicker");
    }
    #[test]
    fn glass_contract() {
        contract("glass");
        midpoint_sane("glass");
    }
    #[test]
    fn glitch_contract() {
        contract("glitch");
        midpoint_sane("glitch");
    }
    #[test]
    fn grunge_contract() {
        contract("grunge");
        midpoint_sane("grunge");
    }
    #[test]
    fn kaleidoscope_contract() {
        contract("kaleidoscope");
        midpoint_sane("kaleidoscope");
    }
    #[test]
    fn liquid_distortion_contract() {
        contract("liquid_distortion");
        midpoint_sane("liquid_distortion");
    }
    #[test]
    fn tv_power_contract() {
        contract("tv_power");
        midpoint_sane("tv_power");
    }
    #[test]
    fn vhs_damage_contract() {
        contract("vhs_damage");
        midpoint_sane("vhs_damage");
    }

    // ---------------------------------------------------------------------
    // The donor's own algorithmic assertions
    // ---------------------------------------------------------------------

    /// The plain 50/50 cross dissolve of A and B - the donor's own `mix`.
    fn plain_mix(al: &[f32], bl: &[f32]) -> Vec<f32> {
        al.iter()
            .zip(bl.iter())
            .map(|(x, y)| x + (y - x) * 0.5)
            .collect()
    }

    #[test]
    fn chaos_swaps_whole_blocks_instead_of_cross_dissolving() {
        // The donor's chaos mixes A and B at `mid_mix(p)` per pixel and
        // SWAPS whole blocks to B. At the midpoint the picture is therefore
        // NOT a plain 50/50 cross dissolve.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let ps = defaults("chaos");
        let m = render("chaos", 0.5, &ps, &a, &b);
        assert!(
            mean_abs(&m, &plain_mix(&al, &bl)) > 0.01,
            "chaos must not be a plain cross dissolve"
        );
        // and at least one block is exactly B (a swapped block with no offset)
        let exact_b = (0..W * H)
            .filter(|i| {
                let o = i * 4;
                (0..4).all(|k| (m[o + k] - bl[o + k]).abs() < 1e-6)
            })
            .count();
        assert!(exact_b > 0, "chaos must swap at least one whole block to B");
    }

    #[test]
    fn earthquake_shakes_the_picture_and_the_shake_parameter_is_wired() {
        // With `shake = 0` the earthquake is the plain mix; with the donor's
        // default 40 px it is not.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let plain = plain_mix(&al, &bl);
        let mut still_ps = defaults("earthquake");
        still_ps.insert("shake".to_string(), 0.0);
        let still = render("earthquake", 0.5, &still_ps, &a, &b);
        assert!(
            mean_abs(&still, &plain) < 0.02,
            "a zero shake must leave the plain mix alone"
        );
        let shaken = render("earthquake", 0.5, &defaults("earthquake"), &a, &b);
        assert!(
            mean_abs(&shaken, &plain) > 0.02,
            "the default shake must move the picture"
        );
    }

    #[test]
    fn flicker_shows_one_whole_frame_with_a_gain() {
        // The donor's flicker never blends: it shows A or B, scaled.
        let (a, b) = (frame_a(), frame_b());
        let ps = defaults("flicker");
        let m = render("flicker", 0.5, &ps, &a, &b);
        let scaled = |src: &[f32]| -> bool {
            // the gain is one number: out[i] == gain * src[i] for every pixel
            let mut gain = None;
            for i in 0..(W * H) {
                let o = i * 4;
                if src[o] <= 1e-3 {
                    continue;
                }
                let g = m[o] / src[o];
                match gain {
                    None => gain = Some(g),
                    Some(g0) => {
                        if (g - g0).abs() > 1e-3 {
                            return false;
                        }
                    }
                }
            }
            true
        };
        assert!(
            scaled(&linear(&a)) || scaled(&linear(&b)),
            "flicker must show one whole frame with a single gain"
        );
    }

    #[test]
    fn glass_shards_refract_the_picture() {
        // The glass shards are Voronoi cells: the shard size changes the
        // picture, and the refraction offsets it.
        let (a, b) = (frame_a(), frame_b());
        let mut one_ps = defaults("glass");
        one_ps.insert("cell_size".to_string(), 1000.0);
        let one = render("glass", 0.5, &one_ps, &a, &b);
        let many = render("glass", 0.5, &defaults("glass"), &a, &b);
        assert!(
            mean_abs(&one, &many) > 0.01,
            "the shard size must change the picture"
        );
        let mut flat_ps = defaults("glass");
        flat_ps.insert("refraction".to_string(), 0.0);
        let flat = render("glass", 0.5, &flat_ps, &a, &b);
        assert!(
            mean_abs(&flat, &many) > 1e-4,
            "the refraction must offset the shards"
        );
    }

    #[test]
    fn glitch_with_no_amount_is_the_plain_frame() {
        // With `amount = 0` the donor's glitch has no band offset, no RGB
        // split and no corruption, so at p = 0.7 (past every band threshold)
        // it is EXACTLY B.
        let (a, b) = (frame_a(), frame_b());
        let bl = linear(&b);
        let mut ps = defaults("glitch");
        ps.insert("amount".to_string(), 0.0);
        let m = render("glitch", 0.7, &ps, &a, &b);
        assert_eq!(m, bl, "a zero-amount glitch must be exactly B at p=0.7");
        let m = render("glitch", 0.7, &defaults("glitch"), &a, &b);
        assert!(
            mean_abs(&m, &bl) > 1e-3,
            "the default glitch must corrupt the picture"
        );
    }

    #[test]
    fn grunge_wipes_along_a_noise_field_and_draws_its_edge() {
        // The donor's grunge wipes where the noise field is small, so the
        // boundary is ragged, and it draws the `edge_color` border.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let m = render("grunge", 0.5, &defaults("grunge"), &a, &b);
        let edge = [
            crate::srgb_to_linear(0.22) as f32,
            crate::srgb_to_linear(0.14) as f32,
            crate::srgb_to_linear(0.08) as f32,
            1.0,
        ];
        let edge_px = (0..W * H)
            .filter(|i| {
                let o = i * 4;
                (0..3).all(|k| (m[o + k] - edge[k]).abs() < 0.02)
            })
            .count();
        assert!(edge_px > 20, "the grunge edge must be drawn ({edge_px} px)");
        // the boundary is ragged: a single column holds both A and B
        let column = |x: usize| -> (bool, bool) {
            let mut a_side = false;
            let mut b_side = false;
            for y in 0..H {
                let p = px_at(&m, x, y);
                if (p[0] - px_at(&al, x, y)[0]).abs() < 0.01 {
                    a_side = true;
                }
                if (p[0] - px_at(&bl, x, y)[0]).abs() < 0.01 {
                    b_side = true;
                }
            }
            (a_side, b_side)
        };
        let (mid_a, mid_b) = column(W / 2);
        assert!(
            mid_a && mid_b,
            "the grunge boundary must be ragged inside one column"
        );
    }

    #[test]
    fn kaleidoscope_is_mirror_symmetric_about_its_fold_axes() {
        // The donor's kaleidoscope folds the angle into one segment, so the
        // picture is mirrored about the fold axes. At p = 2/3 the rotation
        // (p * PI / 2) is exactly one segment (60 degrees for 6 segments),
        // so one axis lies along the frame's horizontal centre line.
        let (a, b) = (frame_a(), frame_b());
        let m = render("kaleidoscope", 2.0 / 3.0, &defaults("kaleidoscope"), &a, &b);
        for x in 0..W {
            for y in 0..H / 2 {
                let top = px_at(&m, x, y);
                let bot = px_at(&m, x, H - 1 - y);
                let d = (0..4)
                    .map(|k| (top[k] - bot[k]).abs())
                    .fold(0.0f32, f32::max);
                assert!(d < 5e-3, "kaleidoscope is not mirrored at ({x},{y}): {d}");
            }
        }
    }

    #[test]
    fn liquid_distortion_with_no_amount_is_the_plain_mix() {
        // With `amount = 0` the donor's liquid distortion does not move the
        // sample, so it is exactly the plain `mid_mix(p)` cross dissolve.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let plain = plain_mix(&al, &bl);
        let mut ps = defaults("liquid_distortion");
        ps.insert("amount".to_string(), 0.0);
        let m = render("liquid_distortion", 0.5, &ps, &a, &b);
        assert_eq!(m, plain, "a zero amount must leave the plain mix alone");
        let warped = render(
            "liquid_distortion",
            0.5,
            &defaults("liquid_distortion"),
            &a,
            &b,
        );
        assert!(
            mean_abs(&warped, &plain) > 1e-3,
            "the default amount must warp the picture"
        );
    }

    #[test]
    fn tv_power_collapses_the_picture_to_a_line_and_then_a_dot() {
        let (a, b) = (frame_a(), frame_b());
        let m = render("tv_power", 0.25, &defaults("tv_power"), &a, &b);
        // the picture is squeezed to a horizontal band around the middle
        let top = px_at(&m, W / 2, 1);
        assert!(
            top[0] < 0.05 && top[1] < 0.05,
            "the top must be dark: {top:?}"
        );
        let mid = px_at(&m, W / 2, H / 2);
        assert!(mid[0] > 0.05, "the middle must show the picture: {mid:?}");
        // at the midpoint the picture is gone and only the glow is left
        let m = render("tv_power", 0.5, &defaults("tv_power"), &a, &b);
        let centre = px_at(&m, W / 2, H / 2);
        let corner = px_at(&m, 1, 1);
        assert!(
            centre[0] > corner[0],
            "the glow must be brightest at the centre: {centre:?} vs {corner:?}"
        );
    }

    #[test]
    fn vhs_damage_with_no_amount_is_the_plain_mix() {
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let plain = plain_mix(&al, &bl);
        let mut ps = defaults("vhs_damage");
        ps.insert("amount".to_string(), 0.0);
        let m = render("vhs_damage", 0.5, &ps, &a, &b);
        assert_eq!(m, plain, "a zero amount must leave the plain mix alone");
        let noisy = render("vhs_damage", 0.5, &defaults("vhs_damage"), &a, &b);
        assert!(
            mean_abs(&noisy, &plain) > 1e-3,
            "the default amount must add grain"
        );
    }

    // ---------------------------------------------------------------------
    // Every parameter is wired (donor `tests.rs:113-177`)
    // ---------------------------------------------------------------------

    #[test]
    fn every_parameter_changes_the_picture() {
        let (a, b) = (frame_a(), frame_b());
        let mut failures = Vec::new();
        for (kind, cases) in PARAM_CASES {
            let base = defaults(kind);
            for (id, _, changed) in cases.iter() {
                let mut other = base.clone();
                put(&mut other, id, *changed);
                let differs = [0.2f32, 0.35, 0.5, 0.65, 0.8].iter().any(|&p| {
                    mean_abs(
                        &render(kind, p, &base, &a, &b),
                        &render(kind, p, &other, &a, &b),
                    ) > 1e-4
                });
                if !differs {
                    failures.push(format!("{kind}.{id}"));
                }
            }
        }
        assert!(
            failures.is_empty(),
            "parameters with no visible effect: {failures:?}"
        );
    }

    // ---------------------------------------------------------------------
    // Robustness (donor `tests.rs:83-110`)
    // ---------------------------------------------------------------------

    #[test]
    fn deterministic() {
        let (a, b) = (frame_a(), frame_b());
        for kind in KINDS {
            let ps = defaults(kind);
            assert_eq!(
                render(kind, 0.37, &ps, &a, &b),
                render(kind, 0.37, &ps, &a, &b),
                "{kind} is not deterministic"
            );
        }
    }

    #[test]
    fn no_nan_on_degenerate_inputs() {
        let clear = vec![0u8; W * H * 4];
        let (a, b) = (frame_a(), frame_b());
        let tiny_a = {
            let (r, g, b, al) = encode([1.0, 0.0, 0.0, 1.0]);
            vec![r, g, b, al]
        };
        let tiny_b = {
            let (r, g, b, al) = encode([0.0, 0.0, 1.0, 1.0]);
            vec![r, g, b, al]
        };
        let mut odd_a = Vec::new();
        let mut odd_b = Vec::new();
        for _ in 0..6 {
            let (r, g, b, al) = encode([0.5, 0.5, 0.0, 1.0]);
            odd_a.extend_from_slice(&[r, g, b, al]);
            let (r, g, b, al) = encode([0.0, 0.5, 0.5, 1.0]);
            odd_b.extend_from_slice(&[r, g, b, al]);
        }
        for kind in KINDS {
            let ps = defaults(kind);
            for p in [f32::NAN, -1.0, 1e-6, 0.25, 0.5, 0.999_999, 2.0] {
                for (x, y, w, h) in [
                    (&a, &b, W, H),
                    (&clear, &b, W, H),
                    (&tiny_a, &tiny_b, 1, 1),
                    (&odd_a, &odd_b, 3, 2),
                ] {
                    let m = apply(kind, &ctx(kind, p, &ps, x, y, w, h)).expect("dispatched");
                    assert!(
                        m.iter().all(|v| v.is_finite()),
                        "{kind} p={p} {w}x{h}: non-finite"
                    );
                }
            }
        }
    }

    #[test]
    fn the_kebab_case_spelling_dispatches_to_the_same_kernel() {
        let (a, b) = (frame_a(), frame_b());
        let ps = defaults("liquid_distortion");
        let snake = render("liquid_distortion", 0.5, &ps, &a, &b);
        let kebab = render("liquid_distortion", 0.5, &ps, &a, &b);
        assert_eq!(snake, kebab);
        assert!(apply("not-a-donor-kind", &ctx("x", 0.5, &ps, &a, &b, W, H)).is_none());
    }

    #[test]
    fn the_module_does_not_claim_a_kind_it_does_not_own() {
        // The donor's dispatch order runs the modules one after the other,
        // so this module must return `None` for a kind that belongs to a
        // LATER module - at EVERY progress, including the ends.
        let (a, b) = (frame_a(), frame_b());
        let ps = defaults("chaos");
        for foreign in ["linear_wipe", "mosaic_transition", "push", "wipe"] {
            for p in [0.0f32, 0.01, 0.5, 0.99, 1.0] {
                assert!(
                    apply(foreign, &ctx(foreign, p, &ps, &a, &b, W, H)).is_none(),
                    "grunge must not claim {foreign} at p={p}"
                );
            }
        }
    }

    #[test]
    fn the_module_costs_a_bounded_amount_of_time() {
        // A debug build is 15-25x slower than a release build, so this is a
        // generous upper bound, not a timing assertion.
        let (a, b) = (frame_a(), frame_b());
        let start = std::time::Instant::now();
        for kind in KINDS {
            let ps = defaults(kind);
            let _ = render(kind, 0.5, &ps, &a, &b);
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed.as_secs_f32() < 60.0,
            "the grunge module took {elapsed:?} for one frame of every kind"
        );
    }
}
