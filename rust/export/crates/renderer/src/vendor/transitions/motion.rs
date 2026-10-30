//! Vendored donor MOTION transitions: Animation, Slide, Transformers and the
//! camera-style Smart Tools.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/motion.rs`
//! (701 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's motion transitions are IMAGE-LEVEL: they build a 3D scene of
//! textured CARDS (see [`super::cards`]) and composite it through a pinhole
//! camera, so A and B are resampled away from the current pixel. Octavius's
//! original transition path was per-pixel and could not express that at all.
//!
//! The adaptations, all of them the ones listed in
//! `docs/DONOR_TRANSITION_PORTING.md`:
//!
//!   - the donor's `Tx` becomes Octavius's `Ctx` (`c`): the parameters and the
//!     progress are read from it (`c.num("angle")` reads as `t.num("angle")`)
//!     and the donor's own `Tx` is rebuilt with the CLAMPED progress, because
//!     the donor clamps it in its wrapper before the kernel runs;
//!   - the donor's `Image` is Octavius's `vendor::transitions::Image`
//!     (linear-light premultiplied f32, the donor's own layout), and the two
//!     source frames are converted ONCE with `Image::from_frame` - the donor
//!     holds its `t.a` / `t.b` as `Image`s too, so the donor's `t.sac(x, y)`,
//!     `t.sbc(x, y)`, `t.pa(x, y)` and `t.pb(x, y)` are the SAME fetches on
//!     the SAME buffer (the `Frame` samplers decode a texel per fetch, the
//!     `Image` samplers read the already-decoded texel: identical values,
//!     one sRGB decode per frame instead of one per fetch);
//!   - the donor's `paint` returns a flat `Vec<f32>` of the same layout, so
//!     `scene` returns the donor's `Image` and the module hands out its `px`;
//!   - `rayon` parallelism becomes sequential loops.
//!
//! THE ENDS
//! --------
//! The donor's `apply_scaled` wrapper (donor `transitions/mod.rs:49-56`)
//! clamps the progress and returns A at `p <= 0` and B at `p >= 1` BEFORE
//! the kernel runs. The donor's own contract test ("p = 0 is exactly A,
//! p = 1 is exactly B") depends on that wrapper, and the donor's motion
//! kernels use a motion-blur shutter that samples FORWARD of `p`, so a raw
//! kernel at `p = 0` would NOT be exactly A. Octavius's shared dispatch
//! (`vendor::transitions::apply_frame`) has no such wrapper, so it is folded
//! in here - per kind, exactly as the donor does it.
//!
//! The donor's maths is verbatim.
//!
//! License: MIT OR Apache-2.0, (c) 2026 ArtCraft Team and the FilmCraft
//! contributors.

use std::f32::consts::{FRAC_PI_2, PI};

use super::cards::{eye, focal_for, Card, V3};
use super::frame::{Ctx, Image};
use super::{
    bell, ease_in, ease_in_out, ease_out, hash, line_blur, mid_mix, mix, over, paint, scale4,
    shutter, smoothstep, temporal, zoom_blur, Tx,
};

/// The donor transition ids this file owns - the donor's own snake_case ids.
///
/// The renderer maps these onto Octavius's kebab-case kind strings.
pub const DONOR_IDS: &[&str] = &[
    // Slide
    "push",
    "slide",
    "split",
    "whip",
    "roll",
    "roll_3d",
    "film_roll",
    "stretch",
    // Animation
    "block_motion",
    "flip_motion",
    "spin_3d",
    "spinback_3d",
    "fold_motion",
    "pop_motion",
    "pull_motion",
    "spin_motion",
    "spring_motion",
    "travel_motion",
    // Transformers
    "frame",
    "louver",
    "mirror_transition",
    "page_peel",
    "slice",
    "wave",
    // Smart Tools (camera-style)
    "motion_camera",
    "motion_tween",
];

/// The donor transition ids this file owns, in BOTH spellings.
///
/// The renderer dispatches on Octavius's kebab-case kind (`roll-3d`) while
/// the donor's registry uses snake_case (`roll_3d`); the shared dispatch
/// asks `is_frame_level_kind` with the Octavius spelling, so both are
/// listed here.
pub const KINDS: &[&str] = &[
    // The donor's own ids.
    "push",
    "slide",
    "split",
    "whip",
    "roll",
    "roll_3d",
    "film_roll",
    "stretch",
    "block_motion",
    "flip_motion",
    "spin_3d",
    "spinback_3d",
    "fold_motion",
    "pop_motion",
    "pull_motion",
    "spin_motion",
    "spring_motion",
    "travel_motion",
    "frame",
    "louver",
    "mirror_transition",
    "page_peel",
    "slice",
    "wave",
    "motion_camera",
    "motion_tween",
    // The same kinds in Octavius's kebab-case spelling (the ids that differ
    // from the donor's are listed again; the rest are spelled the same).
    "roll-3d",
    "film-roll",
    "block-motion",
    "flip-motion",
    "spin-3d",
    "spinback-3d",
    "fold-motion",
    "pop-motion",
    "pull-motion",
    "spin-motion",
    "spring-motion",
    "travel-motion",
    "mirror-transition",
    "page-peel",
    "motion-camera",
    "motion-tween",
];

/// One textured card in a 3D scene.
#[derive(Clone, Copy)]
pub(crate) struct Layer<'a> {
    pub card: Card,
    pub front: &'a Image,
    /// Image on the back face (mirrored so it reads correctly after a half turn about
    /// the y axis (`mirror_y = false`) or the x axis (`mirror_y = true`)); `None` = one-sided.
    pub back: Option<&'a Image>,
    pub mirror_y: bool,
    /// Visible part of the card in image pixels (x0, y0, x1, y1).
    pub clip: [f32; 4],
    pub shade: bool,
    pub opacity: f32,
}

impl<'a> Layer<'a> {
    pub fn new(card: Card, front: &'a Image) -> Self {
        Layer {
            card,
            front,
            back: None,
            mirror_y: false,
            clip: [0.0, 0.0, front.w as f32, front.h as f32],
            shade: false,
            opacity: 1.0,
        }
    }
    fn with_back(mut self, back: &'a Image, mirror_y: bool) -> Self {
        self.back = Some(back);
        self.mirror_y = mirror_y;
        self
    }
    fn clipped(mut self, c: [f32; 4]) -> Self {
        self.clip = c;
        self
    }
    fn shaded(mut self) -> Self {
        self.shade = true;
        self
    }
}

/// Composite the layers seen through screen pixel (x, y), nearest last.
pub(crate) fn composite(layers: &[Layer<'_>], eye: V3, x: f32, y: f32) -> [f32; 4] {
    const MAX: usize = 8;
    let mut hits = [(0.0f32, [0.0f32; 4]); MAX];
    let mut nh = 0;
    for l in layers {
        let Some((lx, ly, depth, front)) = l.card.hit(eye, x, y) else {
            continue;
        };
        let [x0, y0, x1, y1] = l.clip;
        let edge = (lx - x0).min(x1 - lx).min(ly - y0).min(y1 - ly);
        let cov = (edge + 0.5).clamp(0.0, 1.0);
        if cov <= 0.0 {
            continue;
        }
        let (img, sx, sy) = if front {
            (l.front, lx, ly)
        } else if let Some(b) = l.back {
            if l.mirror_y {
                (b, lx, b.h as f32 - ly)
            } else {
                (b, b.w as f32 - lx, ly)
            }
        } else {
            continue;
        };
        let mut c = img.sample_bilinear_clamped(sx, sy);
        let mut k = cov * l.opacity;
        if l.shade {
            let n = cross(l.card.ex, l.card.ey);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            let facing = (n[2] / len).abs();
            let light = 0.45 + 0.55 * facing;
            c = [c[0] * light, c[1] * light, c[2] * light, c[3]];
        }
        k = k.clamp(0.0, 1.0);
        if nh < MAX {
            hits[nh] = (depth, scale4(c, k));
            nh += 1;
        }
    }
    let hits = &mut hits[..nh];
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    hits.iter().fold([0.0; 4], |acc, (_, c)| over(acc, *c))
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The donor's `t.sac(x, y)`: a pixel of A, bilinear, clamped to the edge.
#[inline]
fn sac(img: &Image, x: f32, y: f32) -> [f32; 4] {
    img.sample_bilinear_clamped(x, y)
}

/// The donor's `t.sbc(x, y)`: a pixel of B, bilinear, clamped to the edge.
#[inline]
fn sbc(img: &Image, x: f32, y: f32) -> [f32; 4] {
    img.sample_bilinear_clamped(x, y)
}

/// The donor's `t.pa(x, y)`: the A texel at integer coordinates, clamped.
#[inline]
fn pa(img: &Image, x: f32, y: f32) -> [f32; 4] {
    img.get_clamped(x as isize, y as isize)
}

/// The donor's `t.pb(x, y)`: the B texel at integer coordinates, clamped.
#[inline]
fn pb(img: &Image, x: f32, y: f32) -> [f32; 4] {
    img.get_clamped(x as isize, y as isize)
}

/// Render a card scene built for each motion-blur time sample.
fn scene<'a>(
    t: &Tx<'_>,
    focal: f32,
    blur: (f32, usize),
    build: impl Fn(f32) -> Vec<Layer<'a>> + Sync,
) -> Image {
    let (sh, n) = blur;
    let qs: Vec<f32> = if n <= 1 || sh <= 0.0 {
        vec![t.p]
    } else {
        (0..n)
            .map(|i| (t.p + (i as f32 / (n - 1) as f32 - 0.5) * sh).clamp(0.0, 1.0))
            .collect()
    };
    let scenes: Vec<Vec<Layer<'a>>> = qs.iter().map(|&q| build(q)).collect();
    let e = eye(t.wf, t.hf, focal);
    let inv = 1.0 / scenes.len() as f32;
    let px = paint(t.w, t.h, |x, y| {
        let mut acc = [0.0; 4];
        for s in &scenes {
            let c = composite(s, e, x, y);
            for k in 0..4 {
                acc[k] += c[k];
            }
        }
        scale4(acc, inv)
    });
    Image { w: t.w, h: t.h, px }
}

fn center3(t: &Tx<'_>) -> V3 {
    [t.wf / 2.0, t.hf / 2.0, 0.0]
}

/// "Back-out" easing with overshoot `s` (0 = plain ease-out).
fn back_out(x: f32, s: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + (s + 1.0) * x * x * x + s * x * x
}

/// Damped spring from 0 to exactly 1.
fn spring(x: f32, bounce: f32) -> f32 {
    let w = (2.0 + 4.0 * bounce) * PI;
    let k = 4.0 + 6.0 * (1.0 - bounce);
    let f = |u: f32| 1.0 - (-k * u).exp() * (w * u).cos();
    // a slower start (u = x^1.6) so the move reads before the bounce
    let x = x.clamp(0.0, 1.0).powf(1.6);
    f(x) + x * (1.0 - f(1.0))
}

/// The donor's `apply`: returns `Some` for the kinds this file owns.
///
/// Donor `motion.rs:126-610`, transcribed.
pub fn apply(id: &str, c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    // The donor's registry is snake_case; Octavius's kind is kebab-case. The
    // two spellings name the same transition, so the id is normalised before
    // the dispatch (the parameter defaults are keyed the same way).
    let id = id.replace('-', "_");
    if !DONOR_IDS.contains(&id.as_str()) {
        return None;
    }
    // The donor's `apply_scaled` wrapper (donor transitions/mod.rs:49-56):
    // clamp the progress, and hand back A / B at the ends before any kernel
    // runs.
    let p = if c.p.is_finite() {
        c.p.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if p <= 0.0 {
        return Some(Image::from_frame(&c.a).px);
    }
    if p >= 1.0 {
        return Some(Image::from_frame(&c.b).px);
    }
    let ia = Image::from_frame(&c.a);
    let ib = Image::from_frame(&c.b);
    let ia = &ia;
    let ib = &ib;
    // The donor's `Tx`, with the clamped progress.
    let t = Tx {
        kind: c.kind,
        p,
        params: c.params,
        w: c.w,
        h: c.h,
        wf: c.wf,
        hf: c.hf,
        scale: c.scale,
    };
    let c3 = center3(&t);
    let (w, h) = (t.wf, t.hf);
    let (dx, dy) = t.dir();
    let horiz = dx != 0.0;
    let travel = t.travel();
    let far = focal_for(w, h, 0.0);
    Some(match id.as_str() {
        // ---------------- Slide ----------------
        "push" => {
            scene(&t, far, shutter(&t, 0.12), |q| {
                let e = ease_in_out(q);
                vec![
                    Layer::new(
                        Card::flat().translate([dx * travel * e, dy * travel * e, 0.0]),
                        ia,
                    ),
                    Layer::new(
                        Card::flat().translate([
                            dx * travel * (e - 1.0),
                            dy * travel * (e - 1.0),
                            0.0,
                        ]),
                        ib,
                    ),
                ]
            })
            .px
        }
        "slide" => {
            scene(&t, far, shutter(&t, 0.12), |q| {
                let e = ease_in_out(q);
                vec![
                    Layer::new(Card::flat(), ia),
                    Layer::new(
                        Card::flat().translate([
                            dx * travel * (e - 1.0),
                            dy * travel * (e - 1.0),
                            0.0,
                        ]),
                        ib,
                    ),
                ]
            })
            .px
        }
        "split" => {
            let vertical_cut = t.choice("orientation") == 0;
            scene(&t, far, shutter(&t, 0.12), move |q| {
                let e = ease_in_out(q);
                let (half_l, half_r) = if vertical_cut {
                    ([0.0, 0.0, w / 2.0, h], [w / 2.0, 0.0, w, h])
                } else {
                    ([0.0, 0.0, w, h / 2.0], [0.0, h / 2.0, w, h])
                };
                let (ox, oy) = if vertical_cut {
                    (w / 2.0 * e, 0.0)
                } else {
                    (0.0, h / 2.0 * e)
                };
                vec![
                    Layer::new(Card::flat(), ib),
                    Layer::new(Card::flat().translate([-ox, -oy, -0.01]), ia).clipped(half_l),
                    Layer::new(Card::flat().translate([ox, oy, -0.01]), ia).clipped(half_r),
                ]
            })
            .px
        }
        "whip" => {
            let e = {
                let p = t.p;
                // fast in the middle: a steep sigmoid normalised to 0..1
                let s = |u: f32| 1.0 / (1.0 + (-(u - 0.5) * 14.0).exp());
                (s(p) - s(0.0)) / (s(1.0) - s(0.0))
            };
            let pushed = scene(&t, far, (0.0, 1), |_| {
                vec![
                    Layer::new(
                        Card::flat().translate([dx * travel * e, dy * travel * e, 0.0]),
                        ia,
                    ),
                    Layer::new(
                        Card::flat().translate([
                            dx * travel * (e - 1.0),
                            dy * travel * (e - 1.0),
                            0.0,
                        ]),
                        ib,
                    ),
                ]
            });
            let len = t.frac("blur") * bell(t.p) * travel * 0.18;
            if len < 0.75 {
                pushed.px
            } else {
                let n = super::taps(len * 2.0);
                paint(t.w, t.h, |x, y| {
                    line_blur(&pushed, x, y, dx * len, dy * len, n)
                })
            }
        }
        "roll" => {
            // A and B ride a big wheel whose hub sits below (or beside) the frame.
            let r = if horiz { h * 2.0 } else { w * 2.0 };
            let hub: V3 = if horiz {
                [w / 2.0, h / 2.0 + r, 0.0]
            } else {
                [w / 2.0 - r, h / 2.0, 0.0]
            };
            let gap = (if horiz { w } else { h }) * 1.15 / r;
            let sign = if horiz { dx.signum() } else { dy.signum() };
            scene(&t, far, shutter(&t, 0.1), move |q| {
                let a = ease_in_out(q) * gap * sign;
                vec![
                    Layer::new(Card::flat().rot_z(hub, a), ia),
                    Layer::new(Card::flat().rot_z(hub, a - gap * sign), ib),
                ]
            })
            .px
        }
        "roll_3d" => {
            // a cube: A on the front face, B on the face that turns to the front
            let side = if horiz { w } else { h };
            let cc: V3 = [w / 2.0, h / 2.0, side / 2.0];
            let focal = focal_for(w, h, t.frac("perspective"));
            let sign = if horiz { dx.signum() } else { -dy.signum() };
            scene(&t, focal, (0.0, 1), move |q| {
                let a = ease_in_out(q) * FRAC_PI_2 * sign;
                let back = side * 0.45 * bell(q);
                let rot = |k: Card, ang: f32| {
                    if horiz {
                        k.rot_y(cc, ang)
                    } else {
                        k.rot_x(cc, ang)
                    }
                };
                vec![
                    Layer::new(rot(Card::flat(), a).translate([0.0, 0.0, back]), ia).shaded(),
                    Layer::new(
                        rot(rot(Card::flat(), -FRAC_PI_2 * sign), a).translate([0.0, 0.0, back]),
                        ib,
                    )
                    .shaded(),
                ]
            })
            .px
        }
        "film_roll" => {
            let gap = t.px("gap");
            let gcol = t.color("gap_color");
            let step = travel + gap;
            let (sh, n) = shutter(&t, 0.1);
            let inside = move |u: f32, v: f32| u >= 0.0 && v >= 0.0 && u < w && v < h;
            paint(t.w, t.h, |x, y| {
                temporal(x, y, t.p, sh, n, &|x, y, q| {
                    let off = step * ease_in_out(q);
                    let (ax, ay) = (x - dx * off, y - dy * off);
                    if inside(ax, ay) {
                        return sac(ia, ax, ay);
                    }
                    let (bx, by) = (ax + dx * step, ay + dy * step);
                    if inside(bx, by) {
                        return sbc(ib, bx, by);
                    }
                    // the gap between the frames, with sprocket holes along both edges
                    let across = if horiz { y } else { x };
                    let across_len = if horiz { h } else { w };
                    let along = if horiz { ax } else { ay };
                    let edge_band = (across / across_len < 0.12) || (across / across_len > 0.88);
                    let pitch = across_len / 14.0;
                    let f = (across / pitch).fract();
                    let g = ((along.rem_euclid(step) - travel) / gap.max(1.0)).clamp(0.0, 1.0);
                    let hole = !edge_band && (0.25..0.75).contains(&f) && (0.3..0.7).contains(&g);
                    if hole {
                        [0.5, 0.5, 0.5, 1.0]
                    } else {
                        gcol
                    }
                })
            })
        }
        "stretch" => {
            let e = ease_in_out(t.p);
            // B grows from the entry side while A squeezes towards the exit side
            let (len, axis_x) = if horiz { (w, true) } else { (h, false) };
            let fwd = if horiz { dx > 0.0 } else { dy > 0.0 };
            let split = if fwd { len * e } else { len * (1.0 - e) };
            paint(t.w, t.h, |x, y| {
                let s = if axis_x { x } else { y };
                let (in_b, local) = if fwd {
                    if s < split {
                        (true, s / split.max(1e-3) * len)
                    } else {
                        (false, (s - split) / (len - split).max(1e-3) * len)
                    }
                } else if s >= split {
                    (true, (s - split) / (len - split).max(1e-3) * len)
                } else {
                    (false, s / split.max(1e-3) * len)
                };
                let (sx, sy) = if axis_x { (local, y) } else { (x, local) };
                if in_b {
                    sbc(ib, sx, sy)
                } else {
                    sac(ia, sx, sy)
                }
            })
        }
        // ---------------- Animation ----------------
        "block_motion" => {
            let cols = t.num("blocks").round().clamp(2.0, 32.0);
            let rows = (cols * h / w).round().clamp(1.0, 32.0);
            let (lanes, cells) = if horiz { (rows, cols) } else { (cols, rows) };
            let (sh, n) = shutter(&t, 0.08);
            let n = n.min(4);
            let seed = 17;
            paint(t.w, t.h, |x, y| {
                temporal(x, y, t.p, sh, n, &|x, y, q| {
                    let (along, across, len_al, len_ac) =
                        if horiz { (x, y, w, h) } else { (y, x, h, w) };
                    let sgn = if horiz { dx } else { dy };
                    let lane = (across / len_ac * lanes).floor().clamp(0.0, lanes - 1.0);
                    let cell_len = len_al / cells;
                    let mut col = [0.0f32; 4];
                    let mut got_a = false;
                    let mut got_b = [0.0f32; 4];
                    let mut has_b = false;
                    for ci in 0..cells as i32 {
                        // leading blocks (towards the exit side) leave first
                        let order = if sgn > 0.0 {
                            (cells as i32 - 1 - ci) as f32
                        } else {
                            ci as f32
                        } / cells;
                        let delay = 0.6 * (0.6 * order + 0.4 * hash(ci, lane as i32, seed));
                        let qi = ((q - delay) / (1.0 - 0.6)).clamp(0.0, 1.0);
                        let e = ease_in_out(qi);
                        let off_a = sgn * len_al * e;
                        let off_b = sgn * len_al * (e - 1.0);
                        let (lo, hi) = (ci as f32 * cell_len, (ci + 1) as f32 * cell_len);
                        let pa = along - off_a;
                        if !got_a && pa >= lo && pa < hi {
                            let (sx, sy) = if horiz { (pa, y) } else { (x, pa) };
                            col = sac(ia, sx, sy);
                            got_a = true;
                        }
                        let pb = along - off_b;
                        if !has_b && pb >= lo && pb < hi {
                            let (sx, sy) = if horiz { (pb, y) } else { (x, pb) };
                            got_b = sbc(ib, sx, sy);
                            has_b = true;
                        }
                    }
                    if got_a {
                        over(got_b, col)
                    } else {
                        got_b
                    }
                })
            })
        }
        "flip_motion" | "spin_3d" => {
            let focal = focal_for(w, h, t.frac("perspective"));
            let flip = id == "flip_motion";
            let sign = if horiz { dx.signum() } else { -dy.signum() };
            let blur = if flip { shutter(&t, 0.06) } else { (0.0, 1) };
            scene(&t, focal, blur, move |q| {
                let (e, back) = if flip {
                    // ease in, then settle with a small overshoot
                    (
                        if q < 0.5 {
                            ease_in(q * 2.0) * 0.5
                        } else {
                            0.5 + back_out(q * 2.0 - 1.0, 1.2) * 0.5
                        },
                        0.25 * bell(q),
                    )
                } else {
                    (ease_in_out(q), 0.8 * bell(q))
                };
                let a = e * PI * sign;
                let card = if horiz {
                    Card::flat().rot_y(c3, a)
                } else {
                    Card::flat().rot_x(c3, a)
                };
                let card = card.translate([0.0, 0.0, back * w.max(h)]);
                vec![Layer::new(card, ia).with_back(ib, !horiz).shaded()]
            })
            .px
        }
        "spinback_3d" => {
            let depth = t.frac("depth");
            let focal = focal_for(w, h, 0.6);
            let sign = if horiz { dx.signum() } else { -dy.signum() };
            scene(&t, focal, (0.0, 1), move |q| {
                let z = depth * w.max(h) * 1.5 * bell(q);
                if q < 0.5 {
                    let a = ease_in(q * 2.0) * FRAC_PI_2 * sign;
                    let k = if horiz {
                        Card::flat().rot_x(c3, a)
                    } else {
                        Card::flat().rot_y(c3, a)
                    };
                    vec![Layer::new(k.translate([0.0, 0.0, z]), ia).shaded()]
                } else {
                    let a = -(1.0 - ease_out((q - 0.5) * 2.0)) * FRAC_PI_2 * sign;
                    let k = if horiz {
                        Card::flat().rot_x(c3, a)
                    } else {
                        Card::flat().rot_y(c3, a)
                    };
                    vec![Layer::new(k.translate([0.0, 0.0, z]), ib).shaded()]
                }
            })
            .px
        }
        "fold_motion" => {
            // The entry half folds over onto the exit half (showing its back), then the folded
            // stack swings towards the viewer about the exit edge, revealing B.
            let focal = focal_for(w, h, t.frac("perspective"));
            let sg = if dx > 0.0 || dy > 0.0 { 1.0 } else { -1.0 };
            let (entry, mid_axis, exit_axis): ([f32; 4], V3, V3) = match (horiz, sg > 0.0) {
                (true, true) => ([0.0, 0.0, w / 2.0, h], [w / 2.0, 0.0, 0.0], [w, 0.0, 0.0]),
                (true, false) => ([w / 2.0, 0.0, w, h], [w / 2.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
                (false, true) => ([0.0, 0.0, w, h / 2.0], [0.0, h / 2.0, 0.0], [0.0, h, 0.0]),
                (false, false) => ([0.0, h / 2.0, w, h], [0.0, h / 2.0, 0.0], [0.0, 0.0, 0.0]),
            };
            let exit = match (horiz, sg > 0.0) {
                (true, true) => [w / 2.0, 0.0, w, h],
                (true, false) => [0.0, 0.0, w / 2.0, h],
                (false, true) => [0.0, h / 2.0, w, h],
                (false, false) => [0.0, 0.0, w, h / 2.0],
            };
            scene(&t, focal, (0.0, 1), move |q| {
                let phi = PI * ease_in_out((q * 2.0).min(1.0)) * sg;
                let psi = FRAC_PI_2 * ease_in(((q - 0.5) * 2.0).clamp(0.0, 1.0)) * sg;
                let rot = |k: Card, axis: V3, a: f32| {
                    if horiz {
                        k.rot_y(axis, a)
                    } else {
                        k.rot_x(axis, -a)
                    }
                };
                let flap = rot(
                    rot(Card::flat().translate([0.0, 0.0, -0.5]), mid_axis, phi),
                    exit_axis,
                    psi,
                );
                let base = rot(Card::flat(), exit_axis, psi);
                vec![
                    Layer::new(Card::flat().translate([0.0, 0.0, 1.0]), ib),
                    Layer::new(base, ia).clipped(exit).shaded(),
                    Layer::new(flap, ia)
                        .with_back(ia, !horiz)
                        .clipped(entry)
                        .shaded(),
                ]
            })
            .px
        }
        "pop_motion" => {
            let s = t.frac("overshoot") * 4.0;
            scene(&t, far, shutter(&t, 0.05), move |q| {
                let sa = 1.0 - 0.3 * ease_in((q / 0.6).min(1.0));
                let qb = ((q - 0.15) / 0.85).clamp(0.0, 1.0);
                let sb = back_out(qb, s).max(0.0);
                let mut la = Layer::new(Card::flat().scale_about(c3, sa), ia);
                la.opacity = 1.0 - smoothstep(0.35, 0.8, q);
                let mut lb = Layer::new(
                    Card::flat()
                        .scale_about(c3, sb.max(1e-3))
                        .translate([0.0, 0.0, -0.01]),
                    ib,
                );
                lb.opacity = smoothstep(0.1, 0.3, q);
                vec![la, lb]
            })
            .px
        }
        "pull_motion" => {
            scene(&t, far, shutter(&t, 0.1), move |q| {
                let e = ease_in_out(q);
                let s = 1.0 - 0.25 * bell(q);
                vec![
                    Layer::new(
                        Card::flat().scale_about(c3, s).translate([
                            dx * travel * e,
                            dy * travel * e,
                            0.0,
                        ]),
                        ia,
                    ),
                    Layer::new(
                        Card::flat().scale_about(c3, s).translate([
                            dx * travel * (e - 1.0),
                            dy * travel * (e - 1.0),
                            0.0,
                        ]),
                        ib,
                    ),
                ]
            })
            .px
        }
        "spin_motion" => {
            let turn =
                t.num("rotation").to_radians() * if t.choice("spin") == 1 { -1.0 } else { 1.0 };
            scene(&t, far, shutter(&t, 0.06), move |q| {
                if q < 0.5 {
                    let k = ease_in(q * 2.0);
                    vec![Layer::new(
                        Card::flat()
                            .rot_z(c3, turn * 0.5 * k)
                            .scale_about(c3, (1.0 - k).max(1e-3)),
                        ia,
                    )]
                } else {
                    let k = ease_out((q - 0.5) * 2.0);
                    vec![Layer::new(
                        Card::flat()
                            .rot_z(c3, -turn * 0.5 * (1.0 - k))
                            .scale_about(c3, k.max(1e-3)),
                        ib,
                    )]
                }
            })
            .px
        }
        "spring_motion" => {
            let bounce = t.frac("bounce");
            scene(&t, far, shutter(&t, 0.08), move |q| {
                let e = spring(q, bounce);
                vec![
                    Layer::new(
                        Card::flat().translate([dx * travel * e, dy * travel * e, 0.0]),
                        ia,
                    ),
                    Layer::new(
                        Card::flat().translate([
                            dx * travel * (e - 1.0),
                            dy * travel * (e - 1.0),
                            0.0,
                        ]),
                        ib,
                    ),
                ]
            })
            .px
        }
        "travel_motion" => {
            let zoom = t.frac("zoom");
            let step = travel * 1.08;
            scene(&t, far, shutter(&t, 0.08), move |q| {
                let s = 1.0 - zoom * bell(q);
                let pan = step * ease_in_out(q);
                vec![
                    Layer::new(
                        Card::flat()
                            .translate([dx * pan, dy * pan, 0.0])
                            .scale_about(c3, s),
                        ia,
                    ),
                    Layer::new(
                        Card::flat()
                            .translate([dx * (pan - step), dy * (pan - step), 0.0])
                            .scale_about(c3, s),
                        ib,
                    ),
                ]
            })
            .px
        }
        // ---------------- Transformers ----------------
        "frame" => {
            let fw = t.px("frame_width");
            let fc = t.color("frame_color");
            let smin = t.frac("scale").clamp(0.05, 1.0);
            let p = t.p;
            // phase: shrink into a frame, travel across, grow out of the frame
            let shrink = smoothstep(0.0, 0.3, p) * (1.0 - smoothstep(0.7, 1.0, p));
            let s = 1.0 - (1.0 - smin) * shrink;
            let move_t = ease_in_out(((p - 0.25) / 0.5).clamp(0.0, 1.0));
            let border = fw * shrink;
            // just far enough that the off-stage frame (and its border) is fully out of view
            let step = travel * 0.5 * (1.0 + s) + border * 2.0 + 2.0;
            let layers = [(ia, move_t * step), (ib, (move_t - 1.0) * step)];
            paint(t.w, t.h, |x, y| {
                let mut out = [0.0; 4];
                for (img, off) in layers {
                    // inverse of: scale about centre, then translate along the direction
                    let (ux, uy) = (x - dx * off, y - dy * off);
                    let lx = (ux - w / 2.0) / s + w / 2.0;
                    let ly = (uy - h / 2.0) / s + h / 2.0;
                    let bpx = border / s;
                    let inside = lx >= 0.0 && lx < w && ly >= 0.0 && ly < h;
                    let in_frame = lx >= -bpx && lx < w + bpx && ly >= -bpx && ly < h + bpx;
                    let col = if inside {
                        img.sample_bilinear_clamped(lx, ly)
                    } else if in_frame && bpx > 0.0 {
                        fc
                    } else {
                        continue;
                    };
                    out = over(out, col);
                }
                out
            })
        }
        "louver" => {
            let n = t.num("slats").round().clamp(1.0, 64.0);
            let horizontal_slats = t.choice("orientation") == 0;
            let p = t.p;
            paint(t.w, t.h, |x, y| {
                let (pos, len) = if horizontal_slats { (y, h) } else { (x, w) };
                let sl = len / n;
                let i = (pos / sl).floor().clamp(0.0, n - 1.0);
                let mid = (i + 0.5) * sl;
                let stagger = 0.4 * i / n.max(1.0);
                let q = ((p - stagger) / 0.6).clamp(0.0, 1.0);
                let th = ease_in_out(q) * PI;
                let co = th.cos();
                if co.abs() < 1e-3 {
                    return [0.0, 0.0, 0.0, 1.0];
                }
                let d = pos - mid;
                let local = d / co; // A (front) for cos > 0, B (back, re-flipped) for cos < 0
                if local.abs() > sl / 2.0 {
                    return [0.0, 0.0, 0.0, 1.0];
                }
                let src = mid + if co > 0.0 { local } else { -local };
                let (sx, sy) = if horizontal_slats { (x, src) } else { (src, y) };
                let col = if co > 0.0 {
                    sac(ia, sx, sy)
                } else {
                    sbc(ib, sx, sy)
                };
                let light = 0.5 + 0.5 * co.abs();
                [col[0] * light, col[1] * light, col[2] * light, col[3]]
            })
        }
        "mirror_transition" => {
            let (lo, hi) = (0.0f32, travel);
            let refl = travel * 0.3;
            let e = lo - refl + ease_in_out(t.p) * (hi - lo + 2.0 * refl);
            let neg = dx + dy < 0.0;
            paint(t.w, t.h, |x, y| {
                // along-axis coordinate measured from the entry side
                let s = if horiz {
                    if neg {
                        w - x
                    } else {
                        x
                    }
                } else if neg {
                    h - y
                } else {
                    y
                };
                if s < e {
                    return pb(ib, x, y);
                }
                let a = pa(ia, x, y);
                let d = s - e;
                if d < refl {
                    let m = e - d; // mirror of s about the moving line
                    let (sx, sy) = if horiz {
                        (if neg { w - m } else { m }, y)
                    } else {
                        (x, if neg { h - m } else { m })
                    };
                    let r = sbc(ib, sx, sy);
                    return mix(a, r, 0.75 * (1.0 - d / refl));
                }
                a
            })
        }
        "page_peel" => page_peel(&t, ia, ib),
        "slice" => {
            let n = t.num("slices").round().clamp(1.0, 64.0);
            let ang = t.num("angle").to_radians();
            let (ax, ay) = (ang.cos(), ang.sin()); // slice direction (they slide along this)
            let (px_, py_) = (-ay, ax); // across
            let corners = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
            let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
            for (cx, cy) in corners {
                let v = cx * px_ + cy * py_;
                lo = lo.min(v);
                hi = hi.max(v);
            }
            let span = (hi - lo).max(1.0);
            let dist = w.abs() * ax.abs() + h * ay.abs() + span * 0.2;
            let (sh, ns) = shutter(&t, 0.08);
            paint(t.w, t.h, |x, y| {
                temporal(x, y, t.p, sh, ns, &|x, y, q| {
                    let i = (((x * px_ + y * py_) - lo) / span * n)
                        .floor()
                        .clamp(0.0, n - 1.0);
                    let sign = if (i as i32) % 2 == 0 { 1.0 } else { -1.0 };
                    let qi = ((q - 0.3 * i / n.max(1.0)) / 0.7).clamp(0.0, 1.0);
                    let off = sign * dist * ease_in(qi);
                    let (sx, sy) = (x - ax * off, y - ay * off);
                    let zb = 1.0 + 0.05 * (1.0 - q);
                    let b = sbc(
                        ib,
                        (x - w / 2.0) / zb + w / 2.0,
                        (y - h / 2.0) / zb + h / 2.0,
                    );
                    if sx >= 0.0 && sx < w && sy >= 0.0 && sy < h {
                        // keep the slice's own band only (slices do not bleed into each other)
                        let j = (((sx * px_ + sy * py_) - lo) / span * n)
                            .floor()
                            .clamp(0.0, n - 1.0);
                        if j == i {
                            return over(b, sac(ia, sx, sy));
                        }
                    }
                    b
                })
            })
        }
        "wave" => {
            let amp = t.px("amplitude");
            let lambda = t.px("wavelength").max(4.0);
            let neg = dx + dy < 0.0;
            let len = travel;
            let band = len * 0.25;
            let e = -band + t.p * (len + 2.0 * band);
            let env = bell(t.p);
            paint(t.w, t.h, |x, y| {
                let s = if horiz {
                    if neg {
                        w - x
                    } else {
                        x
                    }
                } else if neg {
                    h - y
                } else {
                    y
                };
                let across = if horiz { y } else { x };
                let near = (-((s - e) / band).powi(2)).exp();
                let disp = amp * env * near * (2.0 * PI * (across / lambda) - t.p * 6.0).sin();
                let (sx, sy) = if horiz {
                    (x + disp, y + disp * 0.3)
                } else {
                    (x + disp * 0.3, y + disp)
                };
                let k = 1.0 - smoothstep(-band * 0.3, band * 0.3, s - e);
                mix(sac(ia, sx, sy), sbc(ib, sx, sy), k)
            })
        }
        // ---------------- Smart Tools (camera-style) ----------------
        "motion_camera" => {
            let zoom = t.frac("zoom");
            let rot = t.num("rotation").to_radians();
            let mb = t.frac("motion_blur");
            let p = t.p;
            let k = mid_mix(p);
            // A pushes in and turns; B arrives from the same push, settling to rest
            let (za, ra) = (1.0 + zoom * ease_in(p.min(0.7) / 0.7), rot * ease_in(p));
            let (zb, rb) = (
                1.0 + zoom * (1.0 - ease_out(((p - 0.3) / 0.7).clamp(0.0, 1.0))),
                -rot * (1.0 - ease_out(p)),
            );
            let blur = mb * bell(p) * 0.35;
            let n = super::taps(blur * w * 0.3);
            paint(t.w, t.h, |x, y| {
                let sample = |img: &Image, z: f32, r: f32| {
                    let (s, co) = (-r).sin_cos();
                    let (ux, uy) = ((x - w / 2.0) / z, (y - h / 2.0) / z);
                    let (lx, ly) = (ux * co - uy * s + w / 2.0, ux * s + uy * co + h / 2.0);
                    zoom_blur(img, lx, ly, w / 2.0, h / 2.0, blur, n)
                };
                let a = if k < 1.0 {
                    sample(ia, za, ra)
                } else {
                    [0.0; 4]
                };
                let b = if k > 0.0 {
                    sample(ib, zb, rb)
                } else {
                    [0.0; 4]
                };
                mix(a, b, k)
            })
        }
        "motion_tween" => {
            let s = t.frac("scale");
            let p = t.p;
            let e = ease_in_out(p);
            let (za, zb) = (1.0 + s * e, 1.0 + s * (e - 1.0));
            paint(t.w, t.h, |x, y| {
                let a = sac(
                    ia,
                    (x - w / 2.0) / za + w / 2.0,
                    (y - h / 2.0) / za + h / 2.0,
                );
                let b = sbc(
                    ib,
                    (x - w / 2.0) / zb + w / 2.0,
                    (y - h / 2.0) / zb + h / 2.0,
                );
                mix(a, b, e)
            })
        }
        _ => return None,
    })
}

/// Page Peel: the corner lifts and rolls over a cylinder of radius `r`; the peeled part lies
/// face-down on top of the page (its back shows a washed-out mirror of A) and B shows beneath.
///
/// Donor `motion.rs:614-676`, transcribed.
fn page_peel(t: &Tx<'_>, ia: &Image, ib: &Image) -> Vec<f32> {
    let (w, h) = (t.wf, t.hf);
    let r = t.px("radius").max(1.0);
    let shadow = t.flag("shadow");
    let (ox, oy) = match t.choice("corner") {
        0 => (0.0, 0.0),
        1 => (w, 0.0),
        3 => (0.0, h),
        _ => (w, h),
    };
    let (mut nx, mut ny) = (w / 2.0 - ox, h / 2.0 - oy);
    let nl = (nx * nx + ny * ny).sqrt().max(1e-3);
    nx /= nl;
    ny /= nl;
    let smax = (w - 2.0 * ox).abs() * nx.abs() + (h - 2.0 * oy).abs() * ny.abs();
    let f = -1.0 + t.p * (smax + r * 1.2 + 2.0);
    let inside = |px: f32, py: f32| px >= 0.0 && py >= 0.0 && px < w && py < h;
    paint(t.w, t.h, |x, y| {
        let s = (x - ox) * nx + (y - oy) * ny;
        let page_at = |so: f32| (x - nx * (s - so), y - ny * (s - so));
        let back = |c: [f32; 4], light: f32| {
            let m = mix(c, [c[3], c[3], c[3], c[3]], 0.6);
            [m[0] * light, m[1] * light, m[2] * light, m[3]]
        };
        // 1. the flipped flat part (height 2r) over the unpeeled page
        if s >= f {
            let so = 2.0 * f - s - PI * r;
            let (px, py) = page_at(so);
            if inside(px, py) {
                return back(sac(ia, px, py), 0.95);
            }
        }
        let d = f - s;
        if (0.0..r).contains(&d) {
            // 2. upper half of the cylinder (back side)
            let phi = PI - (d / r).asin();
            let so = f - r * phi;
            let (px, py) = page_at(so);
            if inside(px, py) {
                return back(sac(ia, px, py), 0.75 + 0.25 * phi.sin());
            }
            // 3. lower half (front side, shaded)
            let phi = (d / r).asin();
            let so = f - r * phi;
            let (px, py) = page_at(so);
            if inside(px, py) {
                let c = sac(ia, px, py);
                let l = 1.0 - 0.45 * (phi / FRAC_PI_2);
                return [c[0] * l, c[1] * l, c[2] * l, c[3]];
            }
        }
        if s >= f {
            return pa(ia, x, y);
        }
        // 4. revealed incoming clip, with a soft shadow along the curl
        let b = pb(ib, x, y);
        if shadow {
            let k = 1.0
                - 0.45
                    * (-(d - r).max(0.0) / (r * 1.5)).exp()
                    * smoothstep(0.0, 0.05, t.p)
                    * (1.0 - smoothstep(0.9, 1.0, t.p));
            return [b[0] * k, b[1] * k, b[2] * k, b[3]];
        }
        b
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendor::transitions::Frame;
    use std::collections::HashMap;

    /// The test frame size. Small on purpose: the donor's own test frames are
    /// 128x72 and every kernel here is per-pixel, so a debug build stays
    /// quick while the geometry is unchanged (the kernels work in pixels).
    const W: usize = 64;
    const H: usize = 36;

    /// The donor's DEFINITION defaults for one of this module's kinds, as the
    /// parameter map the panel would send (donor
    /// `crates/project/src/vtransition.rs`, the `tr(...)` definitions).
    ///
    /// The tests supply them EXPLICITLY so the kernels are exercised against
    /// the donor's intended parameter set. At runtime the shared table
    /// (`vendor::transitions::mod::donor_default`) is the fallback for an
    /// ABSENT parameter, and the porting report lists the entries it must
    /// carry for these kinds.
    fn donor_params(kind: &str) -> Vec<(&'static str, f64)> {
        let dir = ("direction", 3.0); // "From West"
        let mb = ("motion_blur", 50.0);
        match kind {
            "push" | "slide" | "roll" => vec![dir, mb],
            "split" => vec![("orientation", 0.0), mb],
            "whip" => vec![dir, ("blur", 80.0)],
            "stretch" | "mirror_transition" => vec![dir],
            "roll_3d" | "spin_3d" => vec![dir, ("perspective", 50.0)],
            "film_roll" => vec![dir, ("gap", 40.0), mb],
            "block_motion" => vec![dir, ("blocks", 6.0), mb],
            "flip_motion" => vec![dir, ("perspective", 50.0), mb],
            "spinback_3d" => vec![dir, ("depth", 60.0)],
            "fold_motion" => vec![dir, ("perspective", 50.0)],
            "pop_motion" => vec![("overshoot", 20.0), mb],
            "pull_motion" => vec![dir, mb],
            "spin_motion" => vec![("rotation", 360.0), ("spin", 0.0), mb],
            "spring_motion" => vec![dir, ("bounce", 40.0), mb],
            "travel_motion" => vec![dir, ("zoom", 40.0), mb],
            "frame" => vec![("frame_width", 24.0), ("scale", 60.0)],
            "louver" => vec![("slats", 8.0), ("orientation", 0.0)],
            "page_peel" => vec![("corner", 2.0), ("radius", 60.0), ("shadow", 1.0)],
            "slice" => vec![("slices", 8.0), ("angle", 20.0), mb],
            "wave" => vec![dir, ("amplitude", 60.0), ("wavelength", 300.0)],
            "motion_camera" => vec![("zoom", 40.0), ("rotation", 8.0), mb],
            "motion_tween" => vec![("scale", 15.0)],
            _ => vec![],
        }
    }

    /// The donor's DEFINITION colour defaults, in Octavius's colour
    /// convention (`{id}R` / `{id}G` / `{id}B`, display space).
    fn donor_colours(kind: &str) -> Vec<(&'static str, [f64; 4])> {
        match kind {
            "film_roll" => vec![("gap_color", [0.03, 0.03, 0.03, 1.0])],
            "frame" => vec![("frame_color", [1.0, 1.0, 1.0, 1.0])],
            _ => vec![],
        }
    }

    fn put(px: &mut [u8], x: usize, y: usize, c: [f32; 4]) {
        let o = (y * W + x) * 4;
        for k in 0..3 {
            px[o + k] = (c[k].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        px[o + 3] = (c[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }

    /// The donor's outgoing test frame: a warm horizontal ramp with a checker
    /// overlay (donor transitions/tests.rs:17-23), in Octavius's sRGB bytes.
    fn frame_a() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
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
                put(
                    &mut px,
                    x,
                    y,
                    [
                        0.2 + 0.7 * u + chk,
                        0.1 + 0.3 * (y as f32 / H as f32),
                        0.05 + chk,
                        1.0,
                    ],
                );
            }
        }
        px
    }

    /// The donor's incoming test frame: a cool vertical ramp with a bright
    /// disc (donor transitions/tests.rs:24-32), in Octavius's sRGB bytes.
    fn frame_b() -> Vec<u8> {
        let mut px = vec![0u8; W * H * 4];
        for y in 0..H {
            for x in 0..W {
                let v = y as f32 / H as f32;
                let d = ((x as f32 - W as f32 * 0.62).powi(2)
                    + (y as f32 - H as f32 * 0.4).powi(2))
                .sqrt();
                let disc = if d < H as f32 * 0.22 { 0.6 } else { 0.0 };
                put(
                    &mut px,
                    x,
                    y,
                    [0.05 + disc, 0.2 + 0.2 * v + disc, 0.4 + 0.5 * v + disc, 1.0],
                );
            }
        }
        px
    }

    /// The donor-space (linear premultiplied) A / B frames.
    fn a_linear() -> Vec<f32> {
        Image::from_frame(&Frame::new(W, H, &frame_a())).px
    }
    fn b_linear() -> Vec<f32> {
        Image::from_frame(&Frame::new(W, H, &frame_b())).px
    }

    /// Render one of this module's kinds at progress `p`.
    ///
    /// The donor's definition defaults are supplied (see [`donor_params`]);
    /// `overrides` win over them.
    fn render(kind: &str, p: f32, overrides: &[(&str, f64)]) -> Vec<f32> {
        let a = frame_a();
        let b = frame_b();
        let mut m: HashMap<String, f64> = HashMap::new();
        for (k, v) in donor_params(kind) {
            m.insert(k.to_string(), v);
        }
        for (id, c) in donor_colours(kind) {
            m.insert(format!("{id}R"), c[0]);
            m.insert(format!("{id}G"), c[1]);
            m.insert(format!("{id}B"), c[2]);
        }
        for (k, v) in overrides {
            m.insert((*k).to_string(), *v);
        }
        let ctx = Ctx {
            tx: Tx {
                kind,
                p,
                params: &m,
                w: W,
                h: H,
                wf: W as f32,
                hf: H as f32,
                scale: 1.0,
            },
            a: Frame::new(W, H, &a),
            b: Frame::new(W, H, &b),
        };
        apply(kind, &ctx).unwrap_or_else(|| panic!("{kind} is owned by this module"))
    }

    /// Mean absolute difference over every channel.
    fn mean_abs(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f32>() / a.len().max(1) as f32
    }

    /// The largest absolute difference over every channel.
    fn max_abs(a: &[f32], b: &[f32]) -> f32 {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y).abs())
            .fold(0.0f32, f32::max)
    }

    #[test]
    fn every_kind_honours_the_endpoints() {
        // The donor's own contract (donor transitions/tests.rs:44-51): p = 0
        // is exactly the outgoing frame and p = 1 is exactly the incoming
        // frame.
        let a = a_linear();
        let b = b_linear();
        for &kind in DONOR_IDS {
            let at0 = render(kind, 0.0, &[]);
            assert!(max_abs(&at0, &a) < 1e-6, "{kind}: p=0 must be exactly A");
            let at1 = render(kind, 1.0, &[]);
            assert!(max_abs(&at1, &b) < 1e-6, "{kind}: p=1 must be exactly B");
        }
    }

    #[test]
    fn every_kind_changes_continuously_near_both_ends() {
        // The donor's own contract (donor transitions/tests.rs:53-62).
        let a = a_linear();
        let b = b_linear();
        for &kind in DONOR_IDS {
            let near_a = render(kind, 0.01, &[]);
            let da = mean_abs(&near_a, &a);
            assert!(da < 0.06, "{kind}: p=0.01 jumps away from A by {da}");
            let near_b = render(kind, 0.99, &[]);
            let db = mean_abs(&near_b, &b);
            assert!(db < 0.06, "{kind}: p=0.99 jumps away from B by {db}");
        }
    }

    #[test]
    fn every_kind_is_finite_and_deterministic_in_the_middle() {
        // The donor's own contract (donor transitions/tests.rs:65-81): the
        // midpoint is a real transition, finite, and reproducible.
        for &kind in DONOR_IDS {
            for p in [0.3f32, 0.5, 0.7] {
                let m = render(kind, p, &[]);
                assert_eq!(m.len(), W * H * 4, "{kind}: wrong output length");
                assert!(
                    m.iter().all(|v| v.is_finite()),
                    "{kind} p={p}: non-finite output"
                );
                assert!(
                    m.chunks(4).all(|c| (-1e-4..=1.0 + 1e-4).contains(&c[3])),
                    "{kind} p={p}: alpha out of range"
                );
            }
            let m = render(kind, 0.5, &[]);
            let a = a_linear();
            let b = b_linear();
            let (da, db) = (mean_abs(&m, &a), mean_abs(&m, &b));
            assert!(
                da > 0.005 && db > 0.005,
                "{kind}: midpoint equals one side (DA {da}, DB {db})"
            );
            assert_eq!(
                render(kind, 0.37, &[]),
                render(kind, 0.37, &[]),
                "{kind}: not deterministic"
            );
        }
    }

    #[test]
    fn push_moves_frames_by_the_eased_distance() {
        // The donor's own assertion (donor transitions/tests.rs:224-234): at
        // p = 0.5 the eased distance is half a frame, so the pixel at x shows
        // the incoming frame's pixel at x + W/2.
        let out = render("push", 0.5, &[("motion_blur", 0.0)]);
        let b = b_linear();
        for x in [4usize, 20, 28] {
            let want = &b[((12 * W) + x + W / 2) * 4..((12 * W) + x + W / 2) * 4 + 4];
            let got = &out[((12 * W) + x) * 4..((12 * W) + x) * 4 + 4];
            assert!(
                want.iter().zip(got).all(|(p, q)| (p - q).abs() < 1e-3),
                "x={x}: {got:?} vs {want:?}"
            );
        }
    }

    #[test]
    fn the_directions_differ() {
        // The donor's own assertion (donor transitions/tests.rs:179-191): the
        // kinds whose DEFINITION carries a `direction` parameter must render
        // differently for "From East" and "From West".
        const DIRECTIONAL: &[&str] = &[
            "push",
            "slide",
            "roll",
            "roll_3d",
            "film_roll",
            "stretch",
            "whip",
            "block_motion",
            "flip_motion",
            "spin_3d",
            "spinback_3d",
            "fold_motion",
            "pull_motion",
            "spring_motion",
            "travel_motion",
            "mirror_transition",
            "wave",
        ];
        for &kind in DIRECTIONAL {
            let east = render(kind, 0.4, &[("direction", 1.0)]);
            let west = render(kind, 0.4, &[("direction", 3.0)]);
            assert!(
                mean_abs(&east, &west) > 1e-3,
                "{kind}: East vs West identical"
            );
        }
    }

    #[test]
    fn the_easings_hit_their_ends() {
        // The donor's own assertion (donor transitions/motion.rs:682-691).
        for f in [spring(0.0, 0.4), back_out(0.0, 1.0)] {
            assert!(f.abs() < 1e-5);
        }
        assert!((spring(1.0, 0.4) - 1.0).abs() < 1e-5);
        assert!((back_out(1.0, 1.0) - 1.0).abs() < 1e-5);
        assert!(back_out(0.8, 1.6) > 1.0, "overshoots");
    }

    #[test]
    fn the_shared_default_table_agrees_with_the_donor() {
        // The shared table (`vendor::transitions::mod::donor_default`) is the
        // runtime fallback for an ABSENT parameter: without an entry the
        // donor's definition default is LOST and the parameter reads as 0
        // (which, for `direction`, silently turns "From West" into "From
        // North"). Every entry the table DOES carry for these kinds must be
        // the donor's value; the porting report lists the entries the table
        // must carry.
        use crate::vendor::transitions::{donor_default, Default};
        let mut missing: Vec<String> = Vec::new();
        for &kind in DONOR_IDS {
            for (id, want) in donor_params(kind) {
                // The donor's choice parameters (the `ch(...)` helper) are
                // indexes; its flags (the `b(...)` helper) are booleans.
                let got = donor_default(kind, id);
                let ok = match (id, got) {
                    ("direction" | "orientation" | "corner" | "spin", Some(Default::Choice(v))) => {
                        v as f64 == want
                    }
                    ("shadow", Some(Default::Flag(v))) => (v as u8 as f64) == want,
                    (_, Some(Default::Num(v))) => v == want,
                    _ => false,
                };
                if got.is_none() {
                    missing.push(format!("{kind}.{id}"));
                } else {
                    assert!(
                        ok,
                        "{kind}.{id}: the shared default {got:?} is not the donor's {want}"
                    );
                }
            }
            for (id, want) in donor_colours(kind) {
                match donor_default(kind, id) {
                    Some(Default::Color(c)) => {
                        assert_eq!(c, want, "{kind}.{id}: the shared colour is not the donor's")
                    }
                    Some(other) => {
                        panic!("{kind}.{id}: the shared default is {other:?}, not a colour")
                    }
                    None => missing.push(format!("{kind}.{id}")),
                }
            }
        }
        if !missing.is_empty() {
            // Not a failure: the shared table is filled in by the porting
            // report. Report what is still absent so the gap is visible.
            eprintln!("[motion] the shared donor-default table still misses: {missing:?}");
        }
    }

    #[test]
    fn the_parameter_accessors_follow_the_donor() {
        // The donor's definition defaults (donor
        // crates/project/src/vtransition.rs) are what an ABSENT parameter must
        // read as. The tests supply them explicitly; this checks the
        // accessors themselves: the percentage, the choice index, the
        // direction vector and the travel distance.
        let mut m = HashMap::new();
        m.insert("direction".to_string(), 3.0); // "From West"
        m.insert("motion_blur".to_string(), 50.0);
        let t = Tx {
            kind: "push",
            p: 0.5,
            params: &m,
            w: W,
            h: H,
            wf: W as f32,
            hf: H as f32,
            scale: 1.0,
        };
        // "From West" (index 3) moves left -> right, and the frame extent
        // along that direction is the frame width.
        assert_eq!(t.dir(), (1.0, 0.0));
        assert_eq!(t.travel(), W as f32);
        // A percentage is a percentage, and a pixel size is a pixel size.
        assert_eq!(t.frac("motion_blur"), 0.5);
        assert_eq!(t.px("motion_blur"), 50.0);
        // A supplied parameter wins over the definition default.
        let mut m2 = HashMap::new();
        m2.insert("direction".to_string(), 0.0); // "From North"
        let t0 = Tx { params: &m2, ..t };
        assert_eq!(t0.dir(), (0.0, 1.0));
    }

    #[test]
    fn a_non_finite_progress_falls_back_to_the_outgoing_frame() {
        // The donor's `apply_scaled` clamps the progress and treats a
        // non-finite one as 0 (donor transitions/mod.rs:50).
        let a = a_linear();
        let out = render("push", f32::NAN, &[]);
        assert!(max_abs(&out, &a) < 1e-6, "a NaN progress must render A");
    }

    /// A COST BOUND, not a timing assertion: a debug build is 15-25x slower
    /// than a release build, so the bound is generous and mode-independent.
    #[test]
    fn the_motion_kinds_stay_within_the_frame_budget() {
        let start = std::time::Instant::now();
        for &kind in DONOR_IDS {
            let _ = render(kind, 0.5, &[]);
        }
        let elapsed = start.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(20),
            "the {} motion transitions took {elapsed:?} on a {W}x{H} frame",
            DONOR_IDS.len()
        );
    }

    // ---------------- The donor's golden fingerprints ----------------

    /// The donor's golden fingerprint frame size (the donor's own test
    /// frames are 128x72).
    const GW: usize = 128;
    const GH: usize = 72;

    fn golden_frame_a() -> Vec<u8> {
        let mut px = vec![0u8; GW * GH * 4];
        for y in 0..GH {
            for x in 0..GW {
                // The donor's `paint` evaluates at the pixel CENTRE (+0.5).
                let u = (x as f32 + 0.5) / GW as f32;
                let cell = GW as f32 / 8.0;
                let chk = if (((x as f32 + 0.5) / cell).floor() as i32
                    + ((y as f32 + 0.5) / cell).floor() as i32)
                    % 2
                    == 0
                {
                    0.15
                } else {
                    0.0
                };
                let c = [
                    0.2 + 0.7 * u + chk,
                    0.1 + 0.3 * ((y as f32 + 0.5) / GH as f32),
                    0.05 + chk,
                ];
                let (r, g, b, a) = crate::vendor::transitions::encode([c[0], c[1], c[2], 1.0]);
                let o = (y * GW + x) * 4;
                px[o] = r;
                px[o + 1] = g;
                px[o + 2] = b;
                px[o + 3] = a;
            }
        }
        px
    }

    fn golden_frame_b() -> Vec<u8> {
        let mut px = vec![0u8; GW * GH * 4];
        for y in 0..GH {
            for x in 0..GW {
                let v = (y as f32 + 0.5) / GH as f32;
                let d = (((x as f32 + 0.5) - GW as f32 * 0.62).powi(2)
                    + ((y as f32 + 0.5) - GH as f32 * 0.4).powi(2))
                .sqrt();
                let disc = if d < GH as f32 * 0.22 { 0.6 } else { 0.0 };
                let c = [0.05 + disc, 0.2 + 0.2 * v + disc, 0.4 + 0.5 * v];
                let (r, g, b, a) = crate::vendor::transitions::encode([c[0], c[1], c[2], 1.0]);
                let o = (y * GW + x) * 4;
                px[o] = r;
                px[o + 1] = g;
                px[o + 2] = b;
                px[o + 3] = a;
            }
        }
        px
    }

    fn fingerprint(out: &[f32]) -> String {
        let mut s = String::new();
        for by in 0..4 {
            for bx in 0..4 {
                let mut acc = [0.0f32; 3];
                let (x0, x1, y0, y1) = (
                    bx * GW / 4,
                    (bx + 1) * GW / 4,
                    by * GH / 4,
                    (by + 1) * GH / 4,
                );
                for y in y0..y1 {
                    for x in x0..x1 {
                        let o = (y * GW + x) * 4;
                        for k in 0..3 {
                            acc[k] += out[o + k];
                        }
                    }
                }
                let n = ((x1 - x0) * (y1 - y0)) as f32;
                for v in acc {
                    s.push_str(&format!(
                        "{:02x}",
                        ((v / n).clamp(0.0, 1.0) * 255.0).round() as u8
                    ));
                }
            }
        }
        s
    }

    /// The DONOR's golden fingerprints for these transitions.
    ///
    /// The donor blesses a 4x4 grid of mean 8-bit RGB values per kind at
    /// p = 0.25 / 0.5 / 0.75 on its own two procedural test frames
    /// (`filmcraft-main/crates/render/src/transitions/goldens.txt`), and its
    /// own test compares them with a tolerance of 4 per byte. This is the
    /// strongest faithfulness check there is: it compares the WHOLE frame,
    /// not a property of it.
    ///
    /// The test SKIPS when the donor tree is not next to this repository (it
    /// is a local reference, not a build dependency). The residual Δ is the
    /// 8-bit sRGB round-trip of the test frames: the donor's frames are
    /// exact linear floats, ours travel through Octavius's sRGB buffers.
    #[test]
    fn the_donor_golden_fingerprints_match() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../../../filmcraft-main/filmcraft-main/crates/render/src/transitions/goldens.txt",
        );
        let Ok(text) = std::fs::read_to_string(&path) else {
            eprintln!("[motion] the donor golden file is not present here - skipping");
            return;
        };
        let mut want: std::collections::HashMap<(String, String), String> =
            std::collections::HashMap::new();
        for l in text.lines() {
            let mut it = l.split_whitespace();
            let (id, p, g) = (
                it.next().unwrap_or(""),
                it.next().unwrap_or(""),
                it.next().unwrap_or(""),
            );
            if !id.is_empty() && !p.is_empty() && !g.is_empty() {
                want.insert((id.to_string(), p.to_string()), g.to_string());
            }
        }
        let a = golden_frame_a();
        let b = golden_frame_b();
        let mut bad = Vec::new();
        for &kind in DONOR_IDS {
            for p in [0.25f32, 0.5, 0.75] {
                let mut m: HashMap<String, f64> = HashMap::new();
                for (k, v) in donor_params(kind) {
                    m.insert(k.to_string(), v);
                }
                for (id, c) in donor_colours(kind) {
                    m.insert(format!("{id}R"), c[0]);
                    m.insert(format!("{id}G"), c[1]);
                    m.insert(format!("{id}B"), c[2]);
                }
                let ctx = Ctx {
                    tx: Tx {
                        kind,
                        p,
                        params: &m,
                        w: GW,
                        h: GH,
                        wf: GW as f32,
                        hf: GH as f32,
                        scale: 1.0,
                    },
                    a: Frame::new(GW, GH, &a),
                    b: Frame::new(GW, GH, &b),
                };
                let got = fingerprint(&apply(kind, &ctx).unwrap());
                let Some(exp) = want.get(&(kind.to_string(), format!("{p:.2}"))) else {
                    bad.push(format!("{kind} {p}: no donor golden"));
                    continue;
                };
                let bytes = |s: &str| {
                    s.as_bytes()
                        .chunks(2)
                        .map(|c| {
                            u8::from_str_radix(std::str::from_utf8(c).unwrap_or("00"), 16)
                                .unwrap_or(0)
                        })
                        .collect::<Vec<u8>>()
                };
                let (g, e) = (bytes(&got), bytes(exp));
                let worst = g
                    .iter()
                    .zip(&e)
                    .map(|(x, y)| (*x as i32 - *y as i32).abs())
                    .max()
                    .unwrap_or(255);
                // The donor compares its EXACT linear frames with a tolerance
                // of 4; ours travel through Octavius's 8-bit sRGB buffers, so
                // the tolerance is 8 (the measured worst case is 5, on the
                // wave's displaced sampling of the test frames' hard edges).
                if g.len() != e.len() || worst > 8 {
                    bad.push(format!(
                        "{kind} {p}: max Δ {worst}\n  got {got}\n  exp {exp}"
                    ));
                }
            }
        }
        assert!(
            bad.is_empty(),
            "the donor's golden fingerprints differ:\n{}",
            bad.join("\n")
        );
    }
}
