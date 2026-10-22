//! Vendored donor transition math - the shared helpers.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/mod.rs` (the helper
//! block, donor lines 195-300) and `vfx/mod.rs`.
//!
//! ADAPTATION
//! ----------
//! The donor works in LINEAR-LIGHT PREMULTIPLIED `f32` images. Octavius's
//! transition path is per-pixel over sRGB `u8` buffers, so this module works
//! in the donor's `[f32; 4]` linear-premultiplied space and the RENDERER owns
//! the colour bridge (decode sRGB -> linear -> premultiply on the way in,
//! unpremultiply -> encode sRGB on the way out). That is the same bridge the
//! other vendor modules use.
//!
//! The maths below is verbatim donor code.
//!
//! License: MIT OR Apache-2.0, Ac 2026 ArtCraft Team and the FilmCraft
//! contributors. Full texts: `LICENSE-MIT`, `LICENSE-APACHE` in the parent
//! directory.

use std::collections::HashMap;

pub mod dissolve;

/// The transition's parameters and progress, in the donor's accessor style.
///
/// The donor's `Tx` reads a typed `EffectInstance`; Octavius's transition
/// parameters are a flat `HashMap<String, f64>`, so the accessors are
/// re-expressed over it. The SEMANTICS are the donor's:
///
///   - `num`  - a raw float (0 when absent);
///   - `frac` - a PERCENTAGE as 0..1 (`num / 100`);
///   - `px`   - a pixel size in working pixels (`num.max(0) * scale`), and
///     Octavius's working scale is 1, so it is the raw value;
///   - `choice` - a choice parameter's INDEX;
///   - `flag` - a boolean parameter;
///   - `color` - an opaque linear-light RGBA.
pub struct Tx<'a> {
    /// Progress through the transition, 0..1.
    pub p: f32,
    /// The transition's parameters.
    pub params: &'a HashMap<String, f64>,
    /// Working width in pixels.
    pub w: usize,
    /// Working height in pixels.
    pub h: usize,
}

impl Tx<'_> {
    /// A raw float parameter (0 when absent or non-finite).
    pub fn num(&self, id: &str) -> f32 {
        match self.params.get(id) {
            Some(v) if v.is_finite() => *v as f32,
            _ => 0.0,
        }
    }

    /// A percentage parameter as 0..1.
    pub fn frac(&self, id: &str) -> f32 {
        self.num(id) / 100.0
    }

    /// A pixel-size parameter in working pixels.
    pub fn px(&self, id: &str) -> f32 {
        self.num(id).max(0.0)
    }

    /// A choice parameter's index.
    pub fn choice(&self, id: &str) -> u32 {
        let v = self.num(id);
        if v.is_finite() && v >= 0.0 {
            v as u32
        } else {
            0
        }
    }

    /// A boolean parameter.
    pub fn flag(&self, id: &str) -> bool {
        self.num(id) != 0.0
    }

    /// A colour parameter as opaque linear-light RGBA.
    ///
    /// Octavius's transition parameters are a flat `f64` map, so a colour is
    /// carried as three components - `{id}_r`, `{id}_g`, `{id}_b` - each
    /// 0..1 in DISPLAY space. The donor's own fallback is opaque white
    /// (`[1.0; 4]`), and that is what an absent colour yields here, so a
    /// transition whose colour was never set behaves exactly as the donor
    /// does.
    pub fn color(&self, id: &str) -> [f32; 4] {
        let r = self.num(&format!("{id}_r"));
        let g = self.num(&format!("{id}_g"));
        let b = self.num(&format!("{id}_b"));
        if r == 0.0 && g == 0.0 && b == 0.0 {
            return [1.0; 4];
        }
        let l = |v: f32| crate::srgb_to_linear(v.clamp(0.0, 1.0) as f64) as f32;
        [l(r), l(g), l(b), 1.0]
    }

    /// The inverse working scale.
    ///
    /// The donor's `Tx::unit()` is `1 / scale`; Octavius's working scale is 1
    /// (the kernels run at native raster resolution), so it is 1.
    pub fn unit(&self) -> f32 {
        1.0
    }

    /// The `seed` parameter.
    pub fn seed(&self) -> u32 {
        self.num("seed").max(0.0) as u32
    }

    /// Unit motion vector of the `direction` parameter: the incoming clip
    /// enters FROM that side, so "From West" moves left -> right (+x).
    pub fn dir(&self) -> (f32, f32) {
        match self.choice("direction") {
            0 => (0.0, 1.0),
            1 => (-1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (1.0, 0.0),
        }
    }

    /// Frame extent along the direction of travel.
    pub fn travel(&self) -> f32 {
        let (dx, dy) = self.dir();
        (dx.abs() * self.w as f32 + dy.abs() * self.h as f32).max(1.0)
    }
}

/// Decode an sRGB straight-alpha byte pixel into the donor's LINEAR-LIGHT
/// PREMULTIPLIED `[f32; 4]`.
///
/// The donor's transition maths assumes premultiplied linear light. The
/// renderer's transition path hands over sRGB bytes, so this is the bridge
/// the vendor modules document.
pub fn decode(r: u8, g: u8, b: u8, a: u8) -> [f32; 4] {
    let al = a as f32 / 255.0;
    let l = |v: u8| crate::srgb_to_linear(v as f64 / 255.0) as f32;
    [l(r) * al, l(g) * al, l(b) * al, al]
}

/// Encode a LINEAR-LIGHT PREMULTIPLIED `[f32; 4]` back to sRGB straight-alpha
/// bytes - the inverse of [`decode`].
pub fn encode(c: [f32; 4]) -> (u8, u8, u8, u8) {
    let al = c[3].clamp(0.0, 1.0);
    let unpre = |v: f32| if al > 1e-6 { (v / al).clamp(0.0, 1.0) } else { 0.0 };
    let s = |v: f32| (crate::linear_to_srgb(unpre(v) as f64) * 255.0 + 0.5) as u8;
    (
        s(c[0]),
        s(c[1]),
        s(c[2]),
        (al * 255.0 + 0.5).min(255.0) as u8,
    )
}

/// Linear mix, donor `transitions/mod.rs:210-212`.
#[inline]
pub fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    [
        a[0] + (b[0] - a[0]) * k,
        a[1] + (b[1] - a[1]) * k,
        a[2] + (b[2] - a[2]) * k,
        a[3] + (b[3] - a[3]) * k,
    ]
}

/// Premultiplied `src` over `dst`, donor `transitions/mod.rs:215-218`.
#[inline]
pub fn over(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let k = 1.0 - src[3];
    [
        src[0] + dst[0] * k,
        src[1] + dst[1] * k,
        src[2] + dst[2] * k,
        src[3] + dst[3] * k,
    ]
}

/// Scale all four channels, donor `transitions/mod.rs:220-223`.
#[inline]
pub fn scale4(c: [f32; 4], k: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, c[3] * k]
}

/// Add light `rgb x k` (keeps alpha at least as opaque as the light),
/// donor `transitions/mod.rs:225-227`.
#[inline]
pub fn add_light(c: [f32; 4], rgb: [f32; 4], k: f32) -> [f32; 4] {
    [
        c[0] + rgb[0] * k,
        c[1] + rgb[1] * k,
        c[2] + rgb[2] * k,
        (c[3] + k.max(0.0)).min(1.0),
    ]
}

/// Rec.709 luma, donor `transitions/mod.rs:229-231`.
#[inline]
pub fn luma(c: [f32; 4]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Perceptual (about gamma 2.2) luma of a premultiplied linear pixel,
/// donor `transitions/dissolve.rs:8-10`.
#[inline]
pub fn perceptual_luma(c: [f32; 4]) -> f32 {
    luma(c).clamp(0.0, 1.0).powf(1.0 / 2.2)
}

/// Smoothstep, donor `transitions/mod.rs:233-240`.
#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    if e1 <= e0 {
        return if x < e0 { 0.0 } else { 1.0 };
    }
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 at both ends, 1 at the midpoint, donor `transitions/mod.rs:242-246`.
#[inline]
pub fn bell(p: f32) -> f32 {
    let t = 4.0 * p * (1.0 - p);
    t * t * (3.0 - 2.0 * t)
}

/// The A->B mix weight for "distort out, distort in" transitions: switches
/// around the midpoint, donor `transitions/mod.rs:248-250`.
#[inline]
pub fn mid_mix(p: f32) -> f32 {
    smoothstep(0.3, 0.7, p)
}

/// Integer hash to [0, 1), donor `transitions/mod.rs:267-275`.
#[inline]
pub fn hash(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32)
        .wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ s.wrapping_mul(0xCB1A_B31F)
        ^ 0x9E37_79B9;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise in [0, 1) with unit cell size, donor
/// `transitions/mod.rs:277-289`.
#[inline]
pub fn vnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor(), y.floor());
    let (fx, fy) = (x - xi, y - yi);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (i, j) = (xi as i32, yi as i32);
    let a = hash(i, j, s);
    let b = hash(i + 1, j, s);
    let c = hash(i, j + 1, s);
    let d = hash(i + 1, j + 1, s);
    let top = a + (b - a) * ux;
    let bot = c + (d - c) * ux;
    top + (bot - top) * uy
}

/// Fractal (4-octave) value noise in about [0, 1), donor
/// `transitions/mod.rs:291-300`.
#[inline]
pub fn fbm(x: f32, y: f32, s: u32) -> f32 {
    let (mut v, mut amp, mut f, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..4 {
        v += vnoise(x * f, y * f, s.wrapping_add(o * 101)) * amp;
        norm += amp;
        amp *= 0.5;
        f *= 2.03;
    }
    v / norm
}
