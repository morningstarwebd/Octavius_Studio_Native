//! Vendored donor helpers: projective math, noise, blending.
//!
//! Sources (all `filmcraft-main/crates/render/src/`):
//! * `square_to_quad`, `h_inverse`, `h_apply` — `vfx/distort.rs:9-45`
//! * `smoothstep`, `blend_simple` — `vfx/mod.rs:230-263`
//! * `hash_u`, `hash01`, `fade`, `grad3`, `noise3`, `fbm` — `vfx/mod.rs:287-357`
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors (see `LICENSE-MIT`, `LICENSE-APACHE` in this directory).
//!
//! Adaptation: verbatim numeric copies. `blend_simple` operates on straight
//! RGB triples here (donor: straight linear RGB); the caller is responsible
//! for working in one representation (see `octavius-compat::pixels`).

/// 3×3 projective matrix, row-major, mapping (x, y, 1).
pub type H3 = [f64; 9];

/// Heckbert's square-to-quad: maps unit-square corners to `q`.
pub fn square_to_quad(q: [[f64; 2]; 4]) -> H3 {
    let [p0, p1, p2, p3] = q;
    let sx = p0[0] - p1[0] + p2[0] - p3[0];
    let sy = p0[1] - p1[1] + p2[1] - p3[1];
    if sx.abs() < 1e-12 && sy.abs() < 1e-12 {
        return [
            p1[0] - p0[0],
            p2[0] - p1[0],
            p0[0],
            p1[1] - p0[1],
            p2[1] - p1[1],
            p0[1],
            0.0,
            0.0,
            1.0,
        ];
    }
    let (dx1, dx2, dy1, dy2) = (p1[0] - p2[0], p3[0] - p2[0], p1[1] - p2[1], p3[1] - p2[1]);
    let det = dx1 * dy2 - dx2 * dy1;
    let g = (sx * dy2 - dx2 * sy) / det;
    let h = (dx1 * sy - sx * dy1) / det;
    [
        p1[0] - p0[0] + g * p1[0],
        p3[0] - p0[0] + h * p3[0],
        p0[0],
        p1[1] - p0[1] + g * p1[1],
        p3[1] - p0[1] + h * p3[1],
        p0[1],
        g,
        h,
        1.0,
    ]
}

/// Matrix inverse; `None` when singular.
pub fn h_inverse(m: &H3) -> Option<H3> {
    let [a, b, c, d, e, f, g, h, i] = *m;
    let co = [
        e * i - f * h,
        -(d * i - f * g),
        d * h - e * g,
        -(b * i - c * h),
        a * i - c * g,
        -(a * h - b * g),
        b * f - c * e,
        -(a * f - c * d),
        a * e - b * d,
    ];
    let det = a * co[0] + b * co[1] + c * co[2];
    if det.abs() < 1e-18 {
        return None;
    }
    Some([
        co[0] / det,
        co[3] / det,
        co[6] / det,
        co[1] / det,
        co[4] / det,
        co[7] / det,
        co[2] / det,
        co[5] / det,
        co[8] / det,
    ])
}

/// Apply projective map; `None` near the vanishing line.
pub fn h_apply(m: &H3, x: f64, y: f64) -> Option<(f64, f64)> {
    let w = m[6] * x + m[7] * y + m[8];
    if w.abs() < 1e-12 {
        return None;
    }
    Some((
        (m[0] * x + m[1] * y + m[2]) / w,
        (m[3] * x + m[4] * y + m[5]) / w,
    ))
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Blend `src` onto `base` with one of donor SIMPLE_BLEND
/// (0 Normal, 1 Add, 2 Screen, 3 Multiply, 4 Overlay).
#[inline]
pub fn blend_simple(mode: u32, base: [f32; 3], src: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0; 3];
    for k in 0..3 {
        let (b, s) = (base[k], src[k]);
        o[k] = match mode {
            1 => b + s,
            2 => 1.0 - (1.0 - b.min(1.0)) * (1.0 - s.min(1.0)),
            3 => b * s,
            4 => {
                if b < 0.5 {
                    2.0 * b * s
                } else {
                    1.0 - 2.0 * (1.0 - b.min(1.0)) * (1.0 - s.min(1.0))
                }
            }
            _ => s,
        };
    }
    o
}

#[inline]
fn hash_u(x: i64, y: i64, z: i64, seed: u64) -> u64 {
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

/// Uniform 0..1 from integer coordinates.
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
    // 12 edge directions of a cube (Perlin 2002)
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

/// 3-D gradient noise in about −1..1.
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

/// Fractal (fBm) noise with `octaves` (fractional octaves fade in), about −1..1.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn h_identity_round_trips() {
        let m: H3 = [2.0, 0.0, 5.0, 0.0, 3.0, 7.0, 0.0, 0.0, 1.0];
        let inv = h_inverse(&m).expect("invertible");
        let (x, y) = h_apply(
            &inv,
            h_apply(&m, 11.0, 13.0).unwrap().0,
            h_apply(&m, 11.0, 13.0).unwrap().1,
        )
        .unwrap();
        assert!((x - 11.0).abs() < 1e-9 && (y - 13.0).abs() < 1e-9);
    }

    #[test]
    fn h_singular_yields_none() {
        assert!(h_inverse(&[0.0; 9]).is_none());
    }

    #[test]
    fn fbm_bounded_and_deterministic() {
        let a = fbm(0.37, -1.2, 0.5, 4.0, 7);
        let b = fbm(0.37, -1.2, 0.5, 4.0, 7);
        assert_eq!(a, b);
        assert!(a.abs() <= 1.0 + 1e-6, "fbm out of range: {a}");
    }

    #[test]
    fn blend_simple_normal_is_src() {
        assert_eq!(
            blend_simple(0, [0.2, 0.3, 0.4], [0.9, 0.8, 0.7]),
            [0.9, 0.8, 0.7]
        );
    }
}
