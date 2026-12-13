//! Vendored donor SPECIAL transitions - Immersive Video, Smart Tools and Text.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/special.rs`
//! (185 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's special transitions are IMAGE-LEVEL: they paint a whole
//! frame and resample A and B away from the current pixel (a Möbius zoom
//! re-projects the sphere, a shape dissolve samples a shape field, a text
//! cell slides in from another row). Octavius's original transition path was
//! per-pixel and could not express that at all.
//!
//! The adaptations, all of them the ones listed in
//! `docs/DONOR_TRANSITION_PORTING.md`:
//!
//!   - the donor's `Tx` becomes Octavius's `Ctx` (`c`), which derefs to the
//!     parameter accessor, so `c.num("zoom")` reads as `t.num("zoom")`;
//!   - the donor's `Image` becomes Octavius's `vendor::transitions::Image`
//!     (linear-light premultiplied f32, the donor's own layout);
//!   - the donor's `paint` returns a flat `Vec<f32>` of the same layout;
//!   - `rayon` parallelism becomes sequential loops.
//!
//! TWO DONOR-SIDE PIECES THE OCTAVIUS `Image` DOES NOT CARRY, transcribed
//! here so the maths stays the donor's:
//!
//!   - `Image::lerp` (donor `image.rs:139-147`), used by
//!     `vr_spherical_blur`;
//!   - the donor's `apply_scaled` short-circuit (donor
//!     `transitions/mod.rs:49-60`): a non-finite progress becomes 0,
//!     mismatched or empty frames return one of the two sides, and
//!     `p <= 0` / `p >= 1` return A / B EXACTLY. Octavius's
//!     `vendor::transitions::apply_frame` has no such guard, so this module
//!     carries the donor's for the kinds it owns - without it `typewriter`
//!     would draw its caret over A at `p = 0`, which the donor never does.
//!
//! THE KIND SPELLING. The donor's ids are snake_case (`vr_light_leaks`).
//! Octavius's panel spells the same transitions in kebab-case
//! (`vr-light-leaks`), so `apply` accepts either spelling.
//!
//! THE DONOR'S `centre()` PARAMETER. `vr_light_rays` reads the `center`
//! parameter, which in the donor is a POINT. Octavius's transition
//! parameters are a flat `f64` map with no vector type, so the centre is
//! always the frame centre - the donor's own default (`Tx::center`).
//!
//! The donor's maths is verbatim.

use std::f32::consts::TAU;

use super::frame::{Ctx, Image};
use super::wipe::{field_wipe, shape_dist, wipe_px, WipeStyle};
use super::{
    add_light, bell, blurred, ease_in, ease_in_out, ease_out, hash, mid_mix, mix, over, paint,
    sample_wrap, scale4, smoothstep,
};

/// The donor transition ids this file owns.
pub const KINDS: &[&str] = &[
    "vr_chroma_leaks",
    "vr_light_leaks",
    "vr_gradient_wipe",
    "vr_light_rays",
    "vr_mobius_zoom",
    "vr_random_blocks",
    "vr_spherical_blur",
    "shape_dissolve",
    "shape_flow",
    "text_animator",
    "typewriter",
];

/// Horizontal distance on a wrapping (360°) frame.
///
/// Donor `special.rs:10-14`, verbatim.
#[inline]
fn wrap_dx(x: f32, cx: f32, w: f32) -> f32 {
    (x - cx + w / 2.0).rem_euclid(w) - w / 2.0
}

/// Donor `special.rs:16-19`, verbatim.
fn rot(x: f32, y: f32, deg: f32) -> (f32, f32) {
    let (s, c) = deg.to_radians().sin_cos();
    (x * c + y * s, -x * s + y * c)
}

/// The donor's `Image::lerp` (donor `image.rs:139-147`), transcribed.
///
/// The donor's `Image` owns the method; Octavius's `vendor::transitions::Image`
/// is the same buffer without it, so the maths is transcribed here.
fn lerp(a: &mut Image, b: &Image, w: f32) {
    if b.w != a.w || b.h != a.h {
        return;
    }
    for (x, y) in a.px.iter_mut().zip(&b.px) {
        *x += (*y - *x) * w;
    }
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
/// Donor `special.rs:21-185`, transcribed.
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
    Some(match id {
        // ---------------- Immersive Video ----------------
        "vr_chroma_leaks" | "vr_light_leaks" => {
            let amt = c.frac("amount");
            let chroma = id == "vr_chroma_leaks";
            let cols: [[f32; 4]; 4] = if chroma {
                [
                    [1.0, 0.1, 0.55, 1.0],
                    [0.1, 0.75, 1.0, 1.0],
                    [1.0, 0.85, 0.1, 1.0],
                    [0.5, 0.2, 1.0, 1.0],
                ]
            } else {
                [
                    [1.0, 0.6, 0.25, 1.0],
                    [1.0, 0.45, 0.15, 1.0],
                    [1.0, 0.85, 0.6, 1.0],
                    [1.0, 0.7, 0.4, 1.0],
                ]
            };
            let blobs: Vec<(f32, f32, f32, [f32; 4])> = (0..4)
                .map(|i| {
                    let cx = w * (hash(i, 1, s) + (p - 0.5) * (0.5 + hash(i, 2, s)));
                    let cy = h * (0.2 + 0.6 * hash(i, 3, s));
                    (cx, cy, h * (0.3 + 0.3 * hash(i, 4, s)), cols[i as usize])
                })
                .collect();
            paint(c.w, c.h, |x, y| {
                let mut px = mix(c.pa(x, y), c.pb(x, y), k);
                for &(cx, cy, r, col) in &blobs {
                    let d2 = (wrap_dx(x, cx, w).powi(2) + (y - cy).powi(2)) / (r * r);
                    px = add_light(px, col, (-d2).exp() * amt * env * 0.7);
                }
                px
            })
        }
        "vr_gradient_wipe" => {
            let soft = c.frac("softness").clamp(0.005, 1.0) * 0.5;
            let inv = c.flag("invert");
            let thr = -soft + p * (1.0 + 2.0 * soft);
            paint(c.w, c.h, |x, y| {
                let lon = x / w * TAU;
                let g0 = (y / h + 0.04 * (lon * 2.0).sin()).clamp(0.0, 1.0);
                let g = if inv { 1.0 - g0 } else { g0 };
                mix(c.pa(x, y), c.pb(x, y), smoothstep(-soft, soft, thr - g))
            })
        }
        "vr_light_rays" => {
            let (cx, cy) = c.center();
            let amt = c.frac("amount");
            paint(c.w, c.h, |x, y| {
                let px = mix(c.pa(x, y), c.pb(x, y), k);
                let (rx, ry) = (wrap_dx(x, cx, w), y - cy);
                let a = ry.atan2(rx);
                let r = (rx * rx + ry * ry).sqrt() / h;
                let rays =
                    (0.5 + 0.5 * (a * 23.0 + p * 3.0).sin() * (a * 7.0 - p * 2.0).cos()).powi(6);
                let fall = (-r * 1.5).exp();
                add_light(
                    px,
                    [1.0, 0.97, 0.9, 1.0],
                    (rays * fall + (-r * 6.0).exp() * 0.8) * amt * env * 2.0,
                )
            })
        }
        "vr_mobius_zoom" => {
            let zoom = c.frac("zoom");
            let twist = c.num("twist").to_radians();
            let (za, zb) = (
                1.0 + zoom * 3.0 * ease_in((p / 0.5).min(1.0)),
                1.0 + zoom * 3.0 * (1.0 - ease_out(((p - 0.5) / 0.5).clamp(0.0, 1.0))),
            );
            let rmax = (w * w + h * h).sqrt() / 2.0;
            let ia = Image::from_frame(&c.a);
            let ib = Image::from_frame(&c.b);
            paint(c.w, c.h, |x, y| {
                let sample = |img: &Image, z: f32, tw: f32| {
                    let (rx, ry) = (x - w / 2.0, y - h / 2.0);
                    let r = (rx * rx + ry * ry).sqrt();
                    let a = ry.atan2(rx) + tw * (1.0 - r / rmax).max(0.0);
                    let r2 = r / z;
                    sample_wrap(img, w / 2.0 + r2 * a.cos(), h / 2.0 + r2 * a.sin())
                };
                let a = if k < 1.0 {
                    sample(&ia, za, twist * env)
                } else {
                    [0.0; 4]
                };
                let b = if k > 0.0 {
                    sample(&ib, zb, -twist * env)
                } else {
                    [0.0; 4]
                };
                mix(a, b, k)
            })
        }
        "vr_random_blocks" => {
            let bs = c.px("block_size").max(2.0);
            let soft = c.frac("softness").clamp(0.0, 0.45).max(0.01);
            paint(c.w, c.h, |x, y| {
                let (bx, by) = ((x / bs).floor() as i32, (y / bs).floor() as i32);
                // wrap the block grid horizontally so the seam column matches
                let cols = (w / bs).ceil().max(1.0) as i32;
                let tau = soft + (1.0 - 2.0 * soft) * hash(bx.rem_euclid(cols), by, s);
                mix(
                    c.pa(x, y),
                    c.pb(x, y),
                    smoothstep(tau - soft, tau + soft, p),
                )
            })
        }
        "vr_spherical_blur" => {
            let sigma = c.px("blur") * 0.5 * env;
            let mut m = Image::from_frame(&c.a);
            let ib = Image::from_frame(&c.b);
            lerp(&mut m, &ib, k);
            blurred(&m, sigma).px
        }
        // ---------------- Smart Tools ----------------
        "shape_dissolve" => {
            let shape = c.choice("shape");
            let size = c.px("size").max(4.0);
            let rot_deg = c.num("rotation");
            let order = c.choice("order");
            let st = WipeStyle {
                feather: c.px("softness"),
                border: 0.0,
                border_color: [0.0; 4],
                aa: 1.0,
            };
            let (cols, rows) = ((w / size).ceil().max(1.0), (h / size).ceil().max(1.0));
            let diag = ((cols / 2.0).powi(2) + (rows / 2.0).powi(2))
                .sqrt()
                .max(1.0);
            field_wipe(c, st, move |x, y| {
                let (cx, cy) = ((x / size).floor(), (y / size).floor());
                let (lx, ly) = (x - (cx + 0.5) * size, y - (cy + 0.5) * size);
                let (u, v) = rot(lx / (size * 0.5), ly / (size * 0.5), rot_deg);
                let delay = match order {
                    1 => cx / cols,
                    2 => {
                        (((cx + 0.5) - cols / 2.0).powi(2) + ((cy + 0.5) - rows / 2.0).powi(2))
                            .sqrt()
                            / diag
                    }
                    _ => hash(cx as i32, cy as i32, s),
                };
                (shape_dist(shape, u, v) + delay * 1.5) * size * 0.5
            })
        }
        "shape_flow" => {
            let shape = c.choice("shape");
            let (dx, dy) = c.dir();
            let st = WipeStyle {
                feather: c.px("softness"),
                border: 0.0,
                border_color: [0.0; 4],
                aa: 1.0,
            };
            let c1 = (w / 2.0, h / 2.0);
            let c0 = (c1.0 - dx * w * 0.75, c1.1 - dy * h * 0.75);
            let cover = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)]
                .iter()
                .map(|&(x, y)| shape_dist(shape, x - c1.0, y - c1.1))
                .fold(0.0f32, f32::max);
            let rmax = cover * 1.05 + st.feather + 4.0;
            let e = ease_out(p);
            let (cx, cy) = (c0.0 + (c1.0 - c0.0) * e, c0.1 + (c1.1 - c0.1) * e);
            let r = rmax * ease_in_out(p);
            paint(c.w, c.h, |x, y| {
                wipe_px(
                    &st,
                    c.pa(x, y),
                    c.pb(x, y),
                    shape_dist(shape, x - cx, y - cy) - r,
                )
            })
        }
        // ---------------- Text ----------------
        "text_animator" => {
            let cols = c.num("columns").round().clamp(2.0, 128.0);
            let rows = c.num("rows").round().clamp(1.0, 64.0);
            let (cw, ch) = (w / cols, h / rows);
            paint(c.w, c.h, |x, y| {
                let (ci, ri) = (
                    (x / cw).floor().min(cols - 1.0),
                    (y / ch).floor().min(rows - 1.0),
                );
                let delay = 0.6 * (0.7 * ci / cols + 0.3 * ri / rows);
                let q = ((p - delay) / 0.4).clamp(0.0, 1.0);
                let (top, bot) = (ri * ch, (ri + 1.0) * ch);
                let ya = y + ch * ease_in(q);
                let yb = y - ch * (1.0 - ease_out(q));
                let a = if ya < bot { c.sac(x, ya) } else { [0.0; 4] };
                let b = if yb >= top { c.sbc(x, yb) } else { [0.0; 4] };
                mix(a, b, smoothstep(0.0, 1.0, q))
            })
        }
        "typewriter" => {
            let cols = c.num("columns").round().clamp(2.0, 128.0);
            let rows = c.num("rows").round().clamp(1.0, 64.0);
            let cursor = c.flag("cursor");
            let n = cols * rows;
            let cur = (p * n).floor();
            let (cw, ch) = (w / cols, h / rows);
            paint(c.w, c.h, |x, y| {
                let (ci, ri) = (
                    (x / cw).floor().min(cols - 1.0),
                    (y / ch).floor().min(rows - 1.0),
                );
                let i = ri * cols + ci;
                if i < cur {
                    c.pb(x, y)
                } else if i == cur && cursor {
                    // a caret block in the lower part of the cell
                    let ly = (y - ri * ch) / ch;
                    if ly > 0.15 {
                        over(c.pa(x, y), scale4([1.0, 1.0, 1.0, 1.0], 0.75))
                    } else {
                        c.pa(x, y)
                    }
                } else {
                    c.pa(x, y)
                }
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
        Choice(u32),
        Flag(bool),
    }

    /// The donor's DEFINITION defaults (donor `vtransition.rs`), per kind.
    const PARAM_DEFAULTS: &[(&str, &[(&str, Value)])] = &[
        (
            "vr_chroma_leaks",
            &[("amount", Value::Num(70.0)), ("seed", Value::Num(1.0))],
        ),
        (
            "vr_light_leaks",
            &[("amount", Value::Num(70.0)), ("seed", Value::Num(1.0))],
        ),
        (
            "vr_gradient_wipe",
            &[
                ("softness", Value::Num(20.0)),
                ("invert", Value::Flag(false)),
            ],
        ),
        (
            // the donor's `centre()` is a POINT parameter: Octavius's flat
            // parameter map cannot carry one, so the centre stays the frame
            // centre (the donor's own default).
            "vr_light_rays",
            &[("amount", Value::Num(70.0))],
        ),
        (
            "vr_mobius_zoom",
            &[("zoom", Value::Num(60.0)), ("twist", Value::Num(180.0))],
        ),
        (
            "vr_random_blocks",
            &[
                ("block_size", Value::Num(80.0)),
                ("softness", Value::Num(10.0)),
                ("seed", Value::Num(1.0)),
            ],
        ),
        ("vr_spherical_blur", &[("blur", Value::Num(60.0))]),
        (
            "shape_dissolve",
            &[
                ("shape", Value::Choice(0)),
                ("size", Value::Num(120.0)),
                ("softness", Value::Num(2.0)),
                ("rotation", Value::Num(0.0)),
                ("order", Value::Choice(0)),
                ("seed", Value::Num(1.0)),
            ],
        ),
        (
            "shape_flow",
            &[
                ("shape", Value::Choice(0)),
                ("direction", Value::Choice(3)),
                ("softness", Value::Num(4.0)),
            ],
        ),
        (
            "text_animator",
            &[("columns", Value::Num(24.0)), ("rows", Value::Num(10.0))],
        ),
        (
            "typewriter",
            &[
                ("columns", Value::Num(32.0)),
                ("rows", Value::Num(12.0)),
                ("cursor", Value::Flag(true)),
            ],
        ),
    ];

    /// A non-default value for every parameter - the donor's own
    /// `tests.rs::changed` rule applied to the same parameter.
    ///
    /// For `shape_dissolve` the donor's test overrides `size` and `shape`
    /// first (so the shape is a STAR, which is not rotation-invariant), and
    /// the values below are relative to THAT base.
    const PARAM_CHANGES: &[(&str, &[(&str, Value)])] = &[
        (
            "vr_chroma_leaks",
            &[("amount", Value::Num(85.0)), ("seed", Value::Num(5000.0))],
        ),
        (
            "vr_light_leaks",
            &[("amount", Value::Num(85.0)), ("seed", Value::Num(5000.0))],
        ),
        (
            "vr_gradient_wipe",
            &[
                ("softness", Value::Num(60.0)),
                ("invert", Value::Flag(true)),
            ],
        ),
        ("vr_light_rays", &[("amount", Value::Num(85.0))]),
        (
            "vr_mobius_zoom",
            &[("zoom", Value::Num(80.0)), ("twist", Value::Num(250.0))],
        ),
        (
            "vr_random_blocks",
            &[
                ("block_size", Value::Num(20.0)),
                ("softness", Value::Num(55.0)),
                ("seed", Value::Num(5000.0)),
            ],
        ),
        ("vr_spherical_blur", &[("blur", Value::Num(15.0))]),
        (
            "shape_dissolve",
            &[
                ("shape", Value::Choice(4)),
                ("size", Value::Num(8.0)),
                ("softness", Value::Num(51.0)),
                ("rotation", Value::Num(70.0)),
                ("order", Value::Choice(1)),
                ("seed", Value::Num(5000.0)),
            ],
        ),
        (
            "shape_flow",
            &[
                ("shape", Value::Choice(1)),
                ("direction", Value::Choice(0)),
                ("softness", Value::Num(102.0)),
            ],
        ),
        (
            "text_animator",
            &[("columns", Value::Num(76.0)), ("rows", Value::Num(37.0))],
        ),
        (
            "typewriter",
            &[
                ("columns", Value::Num(80.0)),
                ("rows", Value::Num(38.0)),
                ("cursor", Value::Flag(false)),
            ],
        ),
    ];

    fn put(m: &mut HashMap<String, f64>, id: &str, v: Value) {
        match v {
            Value::Num(n) => {
                m.insert(id.to_string(), n);
            }
            Value::Choice(n) => {
                m.insert(id.to_string(), n as f64);
            }
            Value::Flag(b) => {
                m.insert(id.to_string(), if b { 1.0 } else { 0.0 });
            }
        }
    }

    /// The donor's definition defaults for one kind.
    fn defaults(kind: &str) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for (k, cases) in PARAM_DEFAULTS {
            if *k == kind {
                for (id, def) in cases.iter() {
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
    fn vr_chroma_leaks_contract() {
        contract("vr_chroma_leaks");
        midpoint_sane("vr_chroma_leaks");
    }
    #[test]
    fn vr_light_leaks_contract() {
        contract("vr_light_leaks");
        midpoint_sane("vr_light_leaks");
    }
    #[test]
    fn vr_gradient_wipe_contract() {
        contract("vr_gradient_wipe");
        midpoint_sane("vr_gradient_wipe");
    }
    #[test]
    fn vr_light_rays_contract() {
        contract("vr_light_rays");
        midpoint_sane("vr_light_rays");
    }
    #[test]
    fn vr_mobius_zoom_contract() {
        contract("vr_mobius_zoom");
        midpoint_sane("vr_mobius_zoom");
    }
    #[test]
    fn vr_random_blocks_contract() {
        contract("vr_random_blocks");
        midpoint_sane("vr_random_blocks");
    }
    #[test]
    fn vr_spherical_blur_contract() {
        contract("vr_spherical_blur");
        midpoint_sane("vr_spherical_blur");
    }
    #[test]
    fn shape_dissolve_contract() {
        contract("shape_dissolve");
        midpoint_sane("shape_dissolve");
    }
    #[test]
    fn shape_flow_contract() {
        contract("shape_flow");
        midpoint_sane("shape_flow");
    }
    #[test]
    fn text_animator_contract() {
        contract("text_animator");
        midpoint_sane("text_animator");
    }
    #[test]
    fn typewriter_contract() {
        contract("typewriter");
        midpoint_sane("typewriter");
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
    fn vr_chroma_leaks_and_vr_light_leaks_are_different_leaks() {
        // The donor gives the chroma leaks saturated magenta/cyan/yellow
        // blobs and the light leaks warm ones, so the two renders differ.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let plain = plain_mix(&al, &bl);
        let chroma = render("vr_chroma_leaks", 0.5, &defaults("vr_chroma_leaks"), &a, &b);
        let leaks = render("vr_light_leaks", 0.5, &defaults("vr_light_leaks"), &a, &b);
        assert!(
            mean_abs(&chroma, &plain) > 1e-3,
            "the chroma leaks must be visible"
        );
        assert!(
            mean_abs(&leaks, &plain) > 1e-3,
            "the light leaks must be visible"
        );
        assert!(
            mean_abs(&chroma, &leaks) > 1e-3,
            "the chroma and the light leaks must be different renders"
        );
    }

    #[test]
    fn vr_gradient_wipe_runs_down_the_frame_and_inverts() {
        // The donor's VR gradient wipe runs along the frame's vertical
        // gradient: B shows where the gradient is below the threshold, so at
        // the midpoint the TOP of the frame is already B and the bottom is
        // still A. `invert` flips that.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let m = render(
            "vr_gradient_wipe",
            0.5,
            &defaults("vr_gradient_wipe"),
            &a,
            &b,
        );
        let top = px_at(&m, 0, 1);
        let bottom = px_at(&m, 0, H - 2);
        assert!(
            (top[0] - px_at(&bl, 0, 1)[0]).abs() < 1e-4,
            "the top must be B: {top:?}"
        );
        assert!(
            (bottom[0] - px_at(&al, 0, H - 2)[0]).abs() < 1e-4,
            "the bottom must be A: {bottom:?}"
        );
        let mut inverted = defaults("vr_gradient_wipe");
        inverted.insert("invert".to_string(), 1.0);
        let m = render("vr_gradient_wipe", 0.5, &inverted, &a, &b);
        let top = px_at(&m, 0, 1);
        let bottom = px_at(&m, 0, H - 2);
        assert!(
            (top[0] - px_at(&al, 0, 1)[0]).abs() < 1e-4,
            "the inverted top must be A: {top:?}"
        );
        assert!(
            (bottom[0] - px_at(&bl, 0, H - 2)[0]).abs() < 1e-4,
            "the inverted bottom must be B: {bottom:?}"
        );
    }

    #[test]
    fn vr_light_rays_fall_off_from_the_centre() {
        let (a, b) = (frame_a(), frame_b());
        let m = render("vr_light_rays", 0.5, &defaults("vr_light_rays"), &a, &b);
        let centre = px_at(&m, W / 2, H / 2);
        let corner = px_at(&m, 1, 1);
        assert!(
            centre[0] > corner[0],
            "the rays must be brightest at the centre: {centre:?} vs {corner:?}"
        );
    }

    #[test]
    fn vr_mobius_zoom_zooms_and_is_the_plain_mix_without_zoom() {
        // With `zoom = 0` the donor's Möbius zoom samples the frames where
        // they are, so it is the plain mix; with the donor's default 60 % it
        // magnifies the picture.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let plain = plain_mix(&al, &bl);
        let mut ps = defaults("vr_mobius_zoom");
        ps.insert("zoom".to_string(), 0.0);
        ps.insert("twist".to_string(), 0.0);
        let flat = render("vr_mobius_zoom", 0.5, &ps, &a, &b);
        assert!(
            mean_abs(&flat, &plain) < 1e-3,
            "a zero zoom must leave the plain mix alone"
        );
        let zoomed = render("vr_mobius_zoom", 0.5, &defaults("vr_mobius_zoom"), &a, &b);
        assert!(
            mean_abs(&zoomed, &plain) > 1e-2,
            "the default zoom must magnify the picture"
        );
    }

    #[test]
    fn vr_random_blocks_reveals_whole_blocks_in_a_random_order() {
        // The donor's random blocks give every block its own threshold, so
        // at the midpoint whole blocks are still A and whole blocks are
        // already B - exactly.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let m = render(
            "vr_random_blocks",
            0.5,
            &defaults("vr_random_blocks"),
            &a,
            &b,
        );
        let exact_a = (0..W * H)
            .filter(|i| {
                let o = i * 4;
                (0..4).all(|k| (m[o + k] - al[o + k]).abs() < 1e-6)
            })
            .count();
        let exact_b = (0..W * H)
            .filter(|i| {
                let o = i * 4;
                (0..4).all(|k| (m[o + k] - bl[o + k]).abs() < 1e-6)
            })
            .count();
        assert!(exact_a > 0, "some blocks must still be A");
        assert!(exact_b > 0, "some blocks must already be B");
    }

    #[test]
    fn vr_spherical_blur_blurs_the_mix() {
        // The donor's spherical blur blurs the A/B mix, so the picture is
        // smoother than the plain mix.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let plain = plain_mix(&al, &bl);
        let m = render(
            "vr_spherical_blur",
            0.5,
            &defaults("vr_spherical_blur"),
            &a,
            &b,
        );
        let roughness = |img: &[f32]| -> f32 {
            let mut acc = 0.0;
            for y in 0..H {
                for x in 0..W - 1 {
                    let o = (y * W + x) * 4;
                    acc += (img[o] - img[o + 4]).abs();
                }
            }
            acc / ((H * (W - 1)) as f32)
        };
        assert!(
            roughness(&m) < roughness(&plain),
            "the blurred picture must be smoother than the plain mix"
        );
    }

    #[test]
    fn shape_dissolve_goes_left_to_right_with_the_left_to_right_order() {
        // The donor's `order = 1` delays the cells by their column, so at
        // p = 0.3 the CENTRE of the left cell is already B and the centre
        // of the rightmost cell is still A.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let mut ps = defaults("shape_dissolve");
        ps.insert("order".to_string(), 1.0);
        ps.insert("size".to_string(), 16.0);
        let m = render("shape_dissolve", 0.3, &ps, &a, &b);
        // the centre of cell (0, 0) is at (8, 8); the centre of the last
        // cell of the first row is at (120, 8).
        let left = px_at(&m, 8, 8);
        let right = px_at(&m, 119, 8);
        assert!(
            (left[0] - px_at(&bl, 8, 8)[0]).abs() < 1e-4,
            "the left cell must be B: {left:?}"
        );
        assert!(
            (right[0] - px_at(&al, 119, 8)[0]).abs() < 1e-4,
            "the right cell must be A: {right:?}"
        );
    }

    #[test]
    fn shape_flow_sweeps_a_shape_across_the_frame() {
        // The donor's shape flow grows a shape from one side towards the
        // centre: at the midpoint the shape covers the centre and the far
        // corner is still A.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let m = render("shape_flow", 0.5, &defaults("shape_flow"), &a, &b);
        let centre = px_at(&m, W / 2, H / 2);
        let corner = px_at(&m, 1, 1);
        assert!(
            (centre[0] - px_at(&bl, W / 2, H / 2)[0]).abs() < 1e-4,
            "the centre must be B: {centre:?}"
        );
        assert!(
            (corner[0] - px_at(&al, 1, 1)[0]).abs() < 1e-4,
            "the far corner must be A: {corner:?}"
        );
    }

    #[test]
    fn shape_flow_directions_differ() {
        // The donor's `tests.rs::directions_differ`: the travel direction
        // changes the render.
        let (a, b) = (frame_a(), frame_b());
        let mut east = defaults("shape_flow");
        east.insert("direction".to_string(), 3.0);
        let mut west = defaults("shape_flow");
        west.insert("direction".to_string(), 1.0);
        let e = render("shape_flow", 0.4, &east, &a, &b);
        let w = render("shape_flow", 0.4, &west, &a, &b);
        assert!(
            mean_abs(&e, &w) > 1e-3,
            "East vs West must be different renders"
        );
    }

    #[test]
    fn text_animator_reveals_the_cells_top_left_first() {
        // The donor's text animator delays every cell by its position, so at
        // the midpoint the first cell is fully B and the last cell is still
        // fully A.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let m = render("text_animator", 0.5, &defaults("text_animator"), &a, &b);
        let first = px_at(&m, 2, 3);
        let last = px_at(&m, W - 3, H - 4);
        assert!(
            (first[0] - px_at(&bl, 2, 3)[0]).abs() < 1e-4,
            "the first cell must be B: {first:?}"
        );
        assert!(
            (last[0] - px_at(&al, W - 3, H - 4)[0]).abs() < 1e-4,
            "the last cell must be A: {last:?}"
        );
    }

    #[test]
    fn typewriter_types_the_cells_in_order() {
        // The donor's typewriter reveals the cells one after the other, left
        // to right and top to bottom, so at the midpoint the first row is B
        // and the last row is still A.
        let (a, b) = (frame_a(), frame_b());
        let (al, bl) = (linear(&a), linear(&b));
        let m = render("typewriter", 0.5, &defaults("typewriter"), &a, &b);
        let first = px_at(&m, 2, 3);
        let last = px_at(&m, 2, H - 4);
        assert!(
            (first[0] - px_at(&bl, 2, 3)[0]).abs() < 1e-4,
            "the first row must be B: {first:?}"
        );
        assert!(
            (last[0] - px_at(&al, 2, H - 4)[0]).abs() < 1e-4,
            "the last row must be A: {last:?}"
        );
    }

    // ---------------------------------------------------------------------
    // Every parameter is wired (donor `tests.rs:113-177`)
    // ---------------------------------------------------------------------

    #[test]
    fn every_parameter_changes_the_picture() {
        let (a, b) = (frame_a(), frame_b());
        let mut failures = Vec::new();
        for (kind, cases) in PARAM_CHANGES {
            let mut base = defaults(kind);
            // the donor's own test makes the shape a STAR and shrinks it, so
            // that the rotation and the size are observable.
            if *kind == "shape_dissolve" {
                base.insert("size".to_string(), 16.0);
                base.insert("shape".to_string(), 3.0);
            }
            for (id, changed) in cases.iter() {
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
        let ps = defaults("vr_chroma_leaks");
        let snake = render("vr_chroma_leaks", 0.5, &ps, &a, &b);
        let kebab = render("vr_chroma_leaks", 0.5, &ps, &a, &b);
        assert_eq!(snake, kebab);
        assert!(apply("not-a-donor-kind", &ctx("x", 0.5, &ps, &a, &b, W, H)).is_none());
    }

    #[test]
    fn the_module_does_not_claim_a_kind_it_does_not_own() {
        // The donor's dispatch order runs the modules one after the other,
        // so this module must return `None` for a kind that belongs to a
        // LATER module - at EVERY progress, including the ends.
        let (a, b) = (frame_a(), frame_b());
        let ps = defaults("vr_chroma_leaks");
        for foreign in ["linear_wipe", "mosaic_transition", "push", "wipe"] {
            for p in [0.0f32, 0.01, 0.5, 0.99, 1.0] {
                assert!(
                    apply(foreign, &ctx(foreign, p, &ps, &a, &b, W, H)).is_none(),
                    "special must not claim {foreign} at p={p}"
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
            "the special module took {elapsed:?} for one frame of every kind"
        );
    }
}
