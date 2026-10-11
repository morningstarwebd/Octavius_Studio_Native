//! Vendored donor math: Stylize (Brush Strokes / Color Emboss / Roughen
//! Edges / Mosaic / Find Edges / Strobe Light) + Utility Stroke.
//!
//! Sources:
//! - `filmcraft-main/crates/render/src/vfx/stylize.rs:11-157`
//!   (`brush_strokes`, `color_emboss`, `roughen_edges`)
//! - `filmcraft-main/crates/render/src/vfx/stylize.rs:262-303`
//!   (`stroke`, with `edt_1d`/`distance_to` at `:202-260`)
//! - `filmcraft-main/crates/render/src/vfx/distort.rs:489-522` (`mosaic`)
//! - `filmcraft-main/crates/render/src/effects.rs:136-165` (`mosaic`
//!   block average, `find_edges` Sobel), `:199-208` (`strobe` gate)
//! - `filmcraft-main/crates/render/src/vfx/mod.rs:223-409` (`luma`,
//!   `lerp3`, `smoothstep`, `over`, `hash_u`, `hash01`, `fade`, `grad3`,
//!   `noise3`, `fbm`, `highlights` helpers)
//! - `filmcraft-main/crates/render/src/image.rs:64-81`
//!   (`sample_bilinear_clamped` semantics)
//! - `filmcraft-main/crates/color/src/lib.rs:180-186,252-254`
//!   (`srgb_to_linear`, `linear_to_srgb`, `luma709`)
//! - `filmcraft-main/crates/render/src/effects.rs:72-78` (`enc`/`dec`)
//!
//! Donor defs: `filmcraft-main/crates/project/src/effect.rs:550-584`
//! (posterize, mosaic `horizontal,vertical,sharp`, find_edges
//! `invert,blend`, strobe `color,blend,duration,period`),
//! `filmcraft-main/crates/project/src/effect/vfx.rs:584-626` (brush
//! `angle,size,length,density,randomness,surface,blend`; color_emboss
//! `direction,relief,contrast,blend`; roughen `edge_type,edge_color,
//! border,sharpness,influence,scale,stretch,offset,complexity,evolution,
//! seed`), `:777-788` (stroke `color,width,position,opacity,only`), and the
//! vfx `mosaic` variant appending `softness`
//! (`effect/vfx.rs:1044`).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: donor works on linear-light premultiplied `f32` images.
//! Octavius buffers are straight-alpha sRGB `u8`, so this module exposes
//! the verbatim scalar math plus an `f32` working-image convention the
//! renderer builds per call: sRGB `u8` → linear `f32` straight (donor
//! `dec` on unpremultiplied colour), effect math in linear, → sRGB `u8`
//! on store (donor `enc`). Premultiplication is a straight scale by the
//! output alpha, exactly as the donor `over`/`add_light` paths assume.
//!
//! Deliberately NOT adopted:
//! - mosaic `sharp`: the donor def carries it but neither donor
//!   implementation reads it (only a local variable is named `sharp` in
//!   `distort.rs:512`). Exposing it would be a no-op control.
//! - donor `emboss` / `median` / `replicate` / `bevel_alpha`: donor
//!   OBSOLETE. `color_emboss` is the supported relief effect.
//! - `alpha_glow`: donor LEGACY; the host has a native `glow`.

/// sRGB EOTF (encoded → linear), verbatim donor (`color/src/lib.rs:180`).
#[inline]
pub fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear → sRGB, verbatim donor (`color/src/lib.rs:184`).
#[inline]
pub fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Rec.709 luma, verbatim donor (`color/src/lib.rs:252`).
#[inline]
pub fn luma709(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Linear → encoded triple, verbatim donor `enc` (`effects.rs:72`).
#[inline]
pub fn enc(c: [f32; 3]) -> [f32; 3] {
    [
        linear_to_srgb(c[0].max(0.0)),
        linear_to_srgb(c[1].max(0.0)),
        linear_to_srgb(c[2].max(0.0)),
    ]
}

/// Encoded → linear triple, verbatim donor `dec` (`effects.rs:76`).
#[inline]
pub fn dec(c: [f32; 3]) -> [f32; 3] {
    [
        srgb_to_linear(c[0].clamp(0.0, 1.0)),
        srgb_to_linear(c[1].clamp(0.0, 1.0)),
        srgb_to_linear(c[2].clamp(0.0, 1.0)),
    ]
}

#[inline]
pub fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Premultiplied `src` over premultiplied `dst`, verbatim donor (`mod.rs:267`).
#[inline]
pub fn over(dst: &mut [f32], src: [f32; 4]) {
    let k = 1.0 - src[3];
    for c in 0..4 {
        dst[c] = src[c] + dst[c] * k;
    }
}

#[inline]
pub fn hash_u(x: i64, y: i64, z: i64, seed: u64) -> u64 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as u64).wrapping_mul(0x1656_67B1_9E37_79F9)
        ^ seed.wrapping_mul(0x27D4_EB2F_1656_67C5);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 32)
}

/// Uniform 0..1 from integer coordinates, verbatim donor (`mod.rs:301`).
#[inline]
pub fn hash01(x: i64, y: i64, z: i64, seed: u64) -> f32 {
    (hash_u(x, y, z, seed) >> 40) as f32 / (1u64 << 24) as f32
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn grad3(h: u64, x: f32, y: f32, z: f32) -> f32 {
    match h % 12 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x + z,
        5 => -x + z,
        6 => x - z,
        7 => -x - z,
        8 => y + z,
        9 => -y + z,
        10 => y - z,
        _ => -y - z,
    }
}

/// 3-D gradient noise in about −1..1, verbatim donor (`mod.rs:329`).
pub fn noise3(x: f32, y: f32, z: f32, seed: u64) -> f32 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (xf, yf, zf) = (x - xi, y - yi, z - zi);
    let (xi, yi, zi) = (xi as i64, yi as i64, zi as i64);
    let (u, v, w) = (fade(xf), fade(yf), fade(zf));
    let g = |dx: i64, dy: i64, dz: i64| {
        grad3(
            hash_u(xi + dx, yi + dy, zi + dz, seed),
            xf - dx as f32,
            yf - dy as f32,
            zf - dz as f32,
        )
    };
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = l(g(0, 0, 0), g(1, 0, 0), u);
    let x10 = l(g(0, 1, 0), g(1, 1, 0), u);
    let x01 = l(g(0, 0, 1), g(1, 0, 1), u);
    let x11 = l(g(0, 1, 1), g(1, 1, 1), u);
    l(l(x00, x10, v), l(x01, x11, v), w) * 0.9
}

/// Fractal (fBm) noise, verbatim donor (`mod.rs:344`).
pub fn fbm(x: f32, y: f32, z: f32, octaves: f32, seed: u64) -> f32 {
    let n = octaves.clamp(1.0, 10.0);
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    let mut i = 0;
    while (i as f32) < n {
        let k = (n - i as f32).min(1.0);
        sum += noise3(
            x * freq,
            y * freq,
            z * freq + i as f32 * 17.13,
            seed.wrapping_add(i as u64),
        ) * amp
            * k;
        norm += amp * k;
        amp *= 0.5;
        freq *= 2.0;
        i += 1;
    }
    sum / norm.max(1e-6)
}

/// Bilinear sample at continuous pixel coords (centres at +0.5),
/// clamp-to-edge, verbatim donor (`image.rs:64-81`).
pub fn sample_clamped(buf: &[f32], w: usize, h: usize, x: f32, y: f32) -> [f32; 4] {
    debug_assert_eq!(buf.len(), w * h * 4);
    let fx = (x - 0.5).clamp(0.0, w as f32 - 1.0);
    let fy = (y - 0.5).clamp(0.0, h as f32 - 1.0);
    let x0 = fx.floor() as usize;
    let y0 = fy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let get = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    };
    let (a, b, c, d) = (get(x0, y0), get(x1, y0), get(x0, y1), get(x1, y1));
    let mut o = [0.0; 4];
    for k in 0..4 {
        let top = a[k] + (b[k] - a[k]) * tx;
        let bot = c[k] + (d[k] - c[k]) * tx;
        o[k] = top + (bot - top) * ty;
    }
    o
}

/// Unpremultiply a linear straight pixel (alpha-guarded), as the donor
/// does before colour reads.
#[inline]
pub fn unpremul(p: [f32; 4]) -> [f32; 3] {
    if p[3] <= 1e-6 {
        [0.0; 3]
    } else {
        [p[0] / p[3], p[1] / p[3], p[2] / p[3]]
    }
}

// ---------------------------------------------------------------- brush strokes

/// Stroke cell index for a pixel centre, donor (`stylize.rs:30`).
#[inline]
pub fn brush_cell(px: f32, py: f32, cell: f32) -> (i64, i64) {
    ((px / cell).floor() as i64, (py / cell).floor() as i64)
}

/// Per-cell angle jitter in radians, donor (`stylize.rs:31`).
#[inline]
pub fn brush_jitter(cxi: i64, cyi: i64, randomness: f32) -> f32 {
    (hash01(cxi, cyi, 1, 77) - 0.5) * randomness * std::f32::consts::FRAC_PI_2
}

/// Bristle texture multiplier across the stroke, donor (`stylize.rs:49`).
#[inline]
pub fn brush_bristle(
    px: f32,
    py: f32,
    dx: f32,
    dy: f32,
    nx: f32,
    ny: f32,
    size: f32,
    len: f32,
    cxi: i64,
) -> f32 {
    let perp = px * nx + py * ny;
    1.0 + 0.1
        * noise3(
            perp / size.max(1.0),
            (px * dx + py * dy) / len.max(1.0),
            cxi as f32 * 0.37,
            5,
        )
}

/// Stroke coverage from the cell hash, donor (`stylize.rs:54`).
#[inline]
pub fn brush_coverage(cxi: i64, cyi: i64) -> f32 {
    (0.75 + 0.25 * hash01(cxi, cyi, 3, 77)).min(1.0)
}

/// Surface compositing of a stroke colour, donor (`stylize.rs:55-64`).
/// `surface`: 0 original, 1 transparent (coverage-scaled), 2 white, 3 black.
pub fn brush_surface(o: [f32; 4], cov: f32, surface: u32) -> [f32; 4] {
    match surface {
        1 => o.map(|v| v * cov),
        2 | 3 => {
            let bg = if surface == 2 { 1.0 } else { 0.0 };
            let mut b = [bg, bg, bg, 1.0];
            over(&mut b, o.map(|v| v * cov));
            b
        }
        _ => o,
    }
}

// ---------------------------------------------------------------- color emboss

/// Relief sample offsets for an emboss direction, donor (`stylize.rs:79`).
#[inline]
pub fn emboss_offset(dir_rad: f32, relief: f32) -> (f32, f32) {
    (dir_rad.cos() * relief, -dir_rad.sin() * relief)
}

/// Emboss output triple from the luma difference, donor (`stylize.rs:84-87`).
/// `v` is the encoded original triple, `d` the signed luma difference.
#[inline]
pub fn emboss_out(v: [f32; 3], d: f32, contrast: f32, blend: f32) -> [f32; 3] {
    let o = v.map(|q| (q + d * contrast * 2.0).clamp(0.0, 1.0));
    lerp3(o, v, blend)
}

// ---------------------------------------------------------------- roughen edges

/// Erosion factor 0..1 for one pixel, donor (`stylize.rs:118-126`).
/// `kind` is the donor `edge_type` choice; `d` the blurred-alpha depth;
/// `n` the fBm sample.
pub fn roughen_k(kind: u32, d: f32, n: f32, sharp: f32, infl: f32) -> f32 {
    let mut nn = n;
    if kind == 3 {
        nn = 1.0 - 2.0 * nn.abs();
    }
    let mut k = ((d - 0.5 + nn * infl * 0.5) * (1.0 + sharp * 4.0) + 0.5).clamp(0.0, 1.0);
    if kind == 2 {
        k = if k > 0.5 { 1.0 } else { 0.0 };
    }
    k
}

/// Hole multiplier for the rust/photocopy kinds, donor (`stylize.rs:128-134`).
pub fn roughen_hole_scale(d: f32, hole: f32) -> f32 {
    if d < 0.97 && hole > 0.25 {
        1.0 - smoothstep(0.25, 0.4, hole) * (1.0 - d)
    } else {
        1.0
    }
}

// ---------------------------------------------------------------- mosaic

/// Block size and tile-grid dims, donor (`distort.rs:492-498`).
/// Returns `(block_w, block_h, tiles_x, tiles_y)`.
pub fn mosaic_grid(w: usize, h: usize, bx: usize, by: usize) -> (f32, f32, usize, usize) {
    let bw = (w as f32 / bx.max(1) as f32).max(1.0);
    let bh = (h as f32 / by.max(1) as f32).max(1.0);
    let nx = (w as f32 / bw).ceil() as usize;
    let ny = (h as f32 / bh).ceil() as usize;
    (bw, bh, nx.max(1), ny.max(1))
}

// ---------------------------------------------------------------- find edges

/// Sobel magnitude clamped to 1, donor core (`effects.rs:152-154`).
#[inline]
pub fn sobel_mag(gx: f32, gy: f32) -> f32 {
    (gx * gx + gy * gy).sqrt().min(1.0)
}

/// Edge gray value after the donor invert flag (`effects.rs:155-157`).
#[inline]
pub fn edge_gray(m: f32, invert: bool) -> f32 {
    if invert {
        m
    } else {
        1.0 - m
    }
}

// ---------------------------------------------------------------- strobe

/// Strobe gate: the donor recolours while `seconds % period < duration`
/// (`effects.rs:202`), with the donor's `period.max(0.001)` guard.
#[inline]
pub fn strobe_on(seconds: f64, period: f64, duration: f64) -> bool {
    seconds.rem_euclid(period.max(0.001)) < duration
}

/// Strobe colour mix toward the strobe colour, donor (`effects.rs:206`).
#[inline]
pub fn strobe_mix(o: [f32; 3], lc: [f32; 3], blend: f32) -> [f32; 3] {
    [
        lc[0] + (o[0] - lc[0]) * blend,
        lc[1] + (o[1] - lc[1]) * blend,
        lc[2] + (o[2] - lc[2]) * blend,
    ]
}

// ---------------------------------------------------------------- stroke (EDT outline)

/// 1-D squared Euclidean distance transform, verbatim donor
/// (`stylize.rs:204-234`, Felzenszwalb & Huttenlocher).
pub fn edt_1d(f: &[f64], out: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0f64; n + 1];
    let mut k = 0usize;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let isect = |q: usize, p: usize| {
        ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * q as f64 - 2.0 * p as f64)
    };
    for q in 1..n {
        let mut s = isect(q, v[k]);
        while s <= z[k] {
            k -= 1;
            s = isect(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for (q, o) in out.iter_mut().enumerate() {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let p = v[k];
        *o = (q as f64 - p as f64).powi(2) + f[p];
    }
}

/// Euclidean distance from every pixel to the nearest pixel where
/// `inside` is true, verbatim donor (`stylize.rs:237-260`).
pub fn distance_to(inside: &[bool], w: usize, h: usize) -> Vec<f32> {
    let big = 1e12f64;
    let mut g: Vec<f64> = inside.iter().map(|&b| if b { 0.0 } else { big }).collect();
    for row in g.chunks_mut(w) {
        let f = row.to_vec();
        edt_1d(&f, row);
    }
    let mut out = vec![0f32; w * h];
    for x in 0..w {
        let f: Vec<f64> = (0..h).map(|y| g[y * w + x]).collect();
        let mut o = vec![0f64; h];
        edt_1d(&f, &mut o);
        for y in 0..h {
            out[y * w + x] = o[y].sqrt() as f32;
        }
    }
    out
}

/// Stroke band bounds from the donor `position` choice (`stylize.rs:289-293`).
/// Returns `(lo, hi)` for the signed distance (positive outside).
#[inline]
pub fn stroke_bounds(position: u32, width: f32) -> (f32, f32) {
    match position {
        0 => (0.0, width),
        1 => (-width / 2.0, width / 2.0),
        _ => (-width, 0.0),
    }
}

/// Stroke coverage for a signed distance, donor (`stylize.rs:294`).
#[inline]
pub fn stroke_band(s: f32, lo: f32, hi: f32, opacity: f32) -> f32 {
    ((s - lo + 0.5).clamp(0.0, 1.0)).min((hi - s + 0.5).clamp(0.0, 1.0)) * opacity
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash01_is_deterministic_in_unit_range() {
        let a = hash01(3, -7, 1, 77);
        assert_eq!(a, hash01(3, -7, 1, 77));
        assert!((0.0..1.0).contains(&a));
    }

    #[test]
    fn noise3_and_fbm_stay_in_range() {
        for i in 0..16 {
            let n = noise3(i as f32 * 0.7, 1.3, 4.1, 5);
            assert!(n >= -1.0 && n <= 1.0, "noise3 out of range: {n}");
            let f = fbm(i as f32 * 0.7, 1.3, 4.1, 3.0, 5);
            assert!(f >= -1.0 && f <= 1.0, "fbm out of range: {f}");
        }
    }

    #[test]
    fn transfer_roundtrip() {
        for v in [0.0, 0.18, 0.5, 1.0] {
            let rt = linear_to_srgb(srgb_to_linear(v));
            assert!((rt - v).abs() < 1e-6, "roundtrip failed at {v}: {rt}");
        }
    }

    #[test]
    fn brush_jitter_zero_randomness_is_zero() {
        assert_eq!(brush_jitter(4, 9, 0.0), 0.0);
        let j = brush_jitter(4, 9, 1.0);
        assert!(j.abs() <= std::f32::consts::FRAC_PI_4 + 1e-6);
    }

    #[test]
    fn brush_coverage_within_three_quarters_to_one() {
        for i in 0..32 {
            let c = brush_coverage(i, i * 3);
            assert!(c >= 0.75 && c <= 1.0, "coverage {c}");
        }
    }

    #[test]
    fn emboss_identity_at_zero_relief_and_contrast() {
        let v = [0.2, 0.4, 0.6];
        let o = emboss_out(v, 0.0, 1.0, 0.0);
        assert_eq!(o, v);
    }

    #[test]
    fn roughen_cut_is_binary() {
        for d in [0.0, 0.3, 0.7, 1.0] {
            let k = roughen_k(2, d, 0.1, 1.0, 1.0);
            assert!(k == 0.0 || k == 1.0, "cut not binary: {k}");
        }
    }

    #[test]
    fn mosaic_grid_matches_donor_tiling() {
        // 100px / 10 blocks → 10px tiles; pixel 95 sits in tile 9.
        let (bw, bh, nx, ny) = mosaic_grid(100, 60, 10, 6);
        assert_eq!((bw, bh, nx, ny), (10.0, 10.0, 10, 6));
        assert_eq!((95.0f32 / bw) as usize, 9);
    }

    #[test]
    fn strobe_gate_matches_donor() {
        assert!(strobe_on(0.1, 0.5, 0.2));
        assert!(!strobe_on(0.3, 0.5, 0.2));
        // Period guard: zero period never divides by zero.
        assert!(!strobe_on(5.0, 0.0, 0.0));
    }

    #[test]
    fn stroke_band_peaks_inside_bounds() {
        let (lo, hi) = stroke_bounds(0, 4.0);
        assert_eq!((lo, hi), (0.0, 4.0));
        assert!(stroke_band(2.0, lo, hi, 1.0) > stroke_band(10.0, lo, hi, 1.0));
        assert_eq!(stroke_band(10.0, lo, hi, 1.0), 0.0);
    }

    #[test]
    fn distance_to_single_pixel_center_is_zero() {
        let mut inside = vec![false; 25];
        inside[12] = true;
        let d = distance_to(&inside, 5, 5);
        assert_eq!(d[12], 0.0);
        assert!((d[0] - (8.0f32).sqrt()).abs() < 1e-4, "corner: {}", d[0]);
    }

    #[test]
    fn sample_clamped_matches_nearest_at_centers() {
        let buf: Vec<f32> = (0..4).flat_map(|i| [i as f32, 0.0, 0.0, 1.0]).collect();
        let p = sample_clamped(&buf, 2, 2, 0.5, 0.5);
        assert_eq!(p[0], 0.0);
        let q = sample_clamped(&buf, 2, 2, -50.0, 99.0);
        assert_eq!((q[0], q[3]), (2.0, 1.0)); // clamps to pixel (0,1)
    }
}
