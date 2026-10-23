//! The image-level evaluation context for the vendored donor transitions.
//!
//! WHY AN IMAGE-LEVEL PATH
//! -----------------------
//! The donor's transitions are IMAGE-LEVEL: they paint a whole frame and
//! some of them resample A and B at positions other than the current pixel
//! (a mosaic samples at a block centre, a wipe samples along a field, a
//! card flip samples a warped quad). Octavius's ORIGINAL transition path
//! was per-pixel - it received one pixel of A and one pixel of B and
//! returned one pixel - so a donor transition could not be expressed in it
//! at all.
//!
//! The renderer ALREADY has an image-level path
//! (`apply_transition_frame`, used by `whip` / `cross-zoom` / `band-slide`),
//! so this module is the vendor-side half of it: the two source frames, the
//! parameter accessor, and the sampling helpers the donor's own code calls.
//!
//! COLOUR SPACE
//! ------------
//! The donor's `Image` is LINEAR-LIGHT PREMULTIPLIED `f32`. Octavius's
//! buffers are sRGB `u8` with straight alpha. The bridge is the same one the
//! other vendor modules use: decode sRGB -> linear -> premultiply on the way
//! in; unpremultiply -> encode sRGB on the way out. See `decode` / `encode`
//! in the parent module.
//!
//! Donor source: `filmcraft-main/crates/render/src/image.rs` (the samplers)
//! and `filmcraft-main/crates/render/src/transitions/mod.rs` (`Tx`, `paint`).

use std::ops::Deref;

use super::{Tx, decode};

/// A source frame.
///
/// The bytes are sRGB `u8` with straight alpha (Octavius's buffer
/// convention); every accessor returns LINEAR-LIGHT PREMULTIPLIED `f32`
/// (the donor's convention), so the donor's maths can be used unchanged.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub w: usize,
    pub h: usize,
    pub px: &'a [u8],
}

impl<'a> Frame<'a> {
    pub fn new(w: usize, h: usize, px: &'a [u8]) -> Self {
        Self { w, h, px }
    }

    /// The donor's `Image::sample_bilinear` (donor `image.rs:43-62`):
    /// bilinear with TRANSPARENT outside the frame.
    ///
    /// The donor puts pixel centres at +0.5, so the sample coordinate is
    /// shifted by -0.5 before the floor.
    pub fn sample_bilinear(&self, x: f32, y: f32) -> [f32; 4] {
        let fx = x - 0.5;
        let fy = y - 0.5;
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = fx - x0;
        let ty = fy - y0;
        let (x0, y0) = (x0 as isize, y0 as isize);
        let a = self.get_or_clear(x0, y0);
        let b = self.get_or_clear(x0 + 1, y0);
        let c = self.get_or_clear(x0, y0 + 1);
        let d = self.get_or_clear(x0 + 1, y0 + 1);
        let mut o = [0.0f32; 4];
        for k in 0..4 {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bot = c[k] + (d[k] - c[k]) * tx;
            o[k] = top + (bot - top) * ty;
        }
        o
    }

    /// The donor's `Image::sample_bilinear_clamped` (donor `image.rs:64-81`):
    /// the sample coordinate is CLAMPED to the last texel before the floor,
    /// so a sample beyond the edge returns the edge texel exactly.
    pub fn sample_bilinear_clamped(&self, x: f32, y: f32) -> [f32; 4] {
        if self.w == 0 || self.h == 0 {
            return [0.0; 4];
        }
        let fx = (x - 0.5).clamp(0.0, self.w as f32 - 1.0);
        let fy = (y - 0.5).clamp(0.0, self.h as f32 - 1.0);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(self.w - 1);
        let y1 = (y0 + 1).min(self.h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let a = self.get(x0, y0);
        let b = self.get(x1, y0);
        let c = self.get(x0, y1);
        let d = self.get(x1, y1);
        let mut o = [0.0f32; 4];
        for k in 0..4 {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bot = c[k] + (d[k] - c[k]) * tx;
            o[k] = top + (bot - top) * ty;
        }
        o
    }

    /// The donor's `Image::get_clamped`: the nearest texel, clamped.
    pub fn get_clamped(&self, x: isize, y: isize) -> [f32; 4] {
        if self.w == 0 || self.h == 0 {
            return [0.0; 4];
        }
        let x = x.clamp(0, self.w as isize - 1) as usize;
        let y = y.clamp(0, self.h as isize - 1) as usize;
        self.get(x, y)
    }

    /// The texel at `(x, y)`, decoded into linear premultiplied.
    pub fn get(&self, x: usize, y: usize) -> [f32; 4] {
        let o = (y * self.w + x) * 4;
        if o + 3 >= self.px.len() {
            return [0.0; 4];
        }
        decode(
            self.px[o],
            self.px[o + 1],
            self.px[o + 2],
            self.px[o + 3],
        )
    }

    /// The whole frame in the donor's space: LINEAR-LIGHT PREMULTIPLIED
    /// `f32` RGBA, 4 values per pixel.
    pub fn to_linear(&self) -> Vec<f32> {
        let mut out = vec![0.0f32; self.w * self.h * 4];
        for i in 0..(self.w * self.h).min(self.px.len() / 4) {
            let o = i * 4;
            let c = decode(
                self.px[o],
                self.px[o + 1],
                self.px[o + 2],
                self.px[o + 3],
            );
            out[o..o + 4].copy_from_slice(&c);
        }
        out
    }

    /// The texel at `(x, y)`, or TRANSPARENT outside (donor `get_or_clear`).
    fn get_or_clear(&self, x: isize, y: isize) -> [f32; 4] {
        if x < 0 || y < 0 || x >= self.w as isize || y >= self.h as isize {
            return [0.0; 4];
        }
        self.get(x as usize, y as usize)
    }
}

/// The image-level evaluation context: the parameters plus BOTH frames.
///
/// `Ctx` derefs to `Tx`, so the donor's `t.num("x")` reads as `c.num("x")`
/// and the donor's `t.sa(x, y)` reads as `c.sa(x, y)` - a one-word change
/// per call site, with the maths untouched.
pub struct Ctx<'a, 'b> {
    pub tx: Tx<'a>,
    pub a: Frame<'b>,
    pub b: Frame<'b>,
}

impl<'a, 'b> Deref for Ctx<'a, 'b> {
    type Target = Tx<'a>;
    fn deref(&self) -> &Self::Target {
        &self.tx
    }
}

impl<'a, 'b> Ctx<'a, 'b> {
    /// A pixel of A, bilinear, transparent outside (the donor's `sa`).
    #[inline]
    pub fn sa(&self, x: f32, y: f32) -> [f32; 4] {
        self.a.sample_bilinear(x, y)
    }

    /// A pixel of B, bilinear, transparent outside (the donor's `sb`).
    #[inline]
    pub fn sb(&self, x: f32, y: f32) -> [f32; 4] {
        self.b.sample_bilinear(x, y)
    }

    /// A pixel of A, bilinear, clamped to the edge (the donor's `sac`).
    #[inline]
    pub fn sac(&self, x: f32, y: f32) -> [f32; 4] {
        self.a.sample_bilinear_clamped(x, y)
    }

    /// A pixel of B, bilinear, clamped to the edge (the donor's `sbc`).
    #[inline]
    pub fn sbc(&self, x: f32, y: f32) -> [f32; 4] {
        self.b.sample_bilinear_clamped(x, y)
    }

    /// The A texel at integer coordinates, clamped (the donor's `pa`).
    #[inline]
    pub fn pa(&self, x: f32, y: f32) -> [f32; 4] {
        self.a.get_clamped(x as isize, y as isize)
    }

    /// The B texel at integer coordinates, clamped (the donor's `pb`).
    #[inline]
    pub fn pb(&self, x: f32, y: f32) -> [f32; 4] {
        self.b.get_clamped(x as isize, y as isize)
    }
}

/// Evaluate `f(x, y)` at every pixel centre (the donor's `paint`,
/// `transitions/mod.rs:197-207`).
///
/// The donor writes into an `Image` (linear premultiplied f32); this writes
/// into a flat `Vec<f32>` of the same layout, which the renderer encodes
/// back to sRGB u8.
pub fn paint(w: usize, h: usize, f: impl Fn(f32, f32) -> [f32; 4] + Sync) -> Vec<f32> {
    let mut out = vec![0.0f32; w * h * 4];
    for y in 0..h {
        let fy = y as f32 + 0.5;
        let row = y * w * 4;
        for x in 0..w {
            let c = f(x as f32 + 0.5, fy);
            out[row + x * 4..row + x * 4 + 4].copy_from_slice(&c);
        }
    }
    out
}

/// The donor's `Image`: LINEAR-LIGHT PREMULTIPLIED `f32` RGBA.
///
/// The donor's transitions blur and resample WHOLE frames, so they need an
/// owned, mutable frame in the donor's own space. `Frame` is the borrowed
/// Octavius-side view (sRGB u8 on the wire); `Image` is the donor-side
/// buffer the kernels work in, and it carries the donor's `Image` API
/// verbatim so the ported code needs almost no rewriting.
///
/// Donor source: `filmcraft-main/crates/render/src/image.rs`.
#[derive(Clone)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<f32>,
}

impl Image {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![0.0; w * h * 4],
        }
    }

    /// A donor-space copy of an Octavius frame.
    pub fn from_frame(f: &Frame<'_>) -> Self {
        let mut out = Self::new(f.w, f.h);
        for i in 0..(f.w * f.h).min(f.px.len() / 4) {
            let o = i * 4;
            let c = decode(f.px[o], f.px[o + 1], f.px[o + 2], f.px[o + 3]);
            out.px[o..o + 4].copy_from_slice(&c);
        }
        out
    }

    /// The texel at `(x, y)` (donor `Image::get`).
    pub fn get(&self, x: usize, y: usize) -> [f32; 4] {
        let o = (y * self.w + x) * 4;
        if o + 3 >= self.px.len() {
            return [0.0; 4];
        }
        [
            self.px[o],
            self.px[o + 1],
            self.px[o + 2],
            self.px[o + 3],
        ]
    }

    /// The texel at `(x, y)`, clamped (donor `Image::get_clamped`).
    pub fn get_clamped(&self, x: isize, y: isize) -> [f32; 4] {
        if self.w == 0 || self.h == 0 {
            return [0.0; 4];
        }
        let x = x.clamp(0, self.w as isize - 1) as usize;
        let y = y.clamp(0, self.h as isize - 1) as usize;
        self.get(x, y)
    }

    /// Bilinear sample, TRANSPARENT outside (donor `Image::sample_bilinear`).
    pub fn sample_bilinear(&self, x: f32, y: f32) -> [f32; 4] {
        let fx = x - 0.5;
        let fy = y - 0.5;
        let x0 = fx.floor();
        let y0 = fy.floor();
        let tx = fx - x0;
        let ty = fy - y0;
        let (x0, y0) = (x0 as isize, y0 as isize);
        let a = self.get_or_clear(x0, y0);
        let b = self.get_or_clear(x0 + 1, y0);
        let c = self.get_or_clear(x0, y0 + 1);
        let d = self.get_or_clear(x0 + 1, y0 + 1);
        let mut o = [0.0f32; 4];
        for k in 0..4 {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bot = c[k] + (d[k] - c[k]) * tx;
            o[k] = top + (bot - top) * ty;
        }
        o
    }

    /// Bilinear sample, clamped to the edge (donor
    /// `Image::sample_bilinear_clamped`).
    pub fn sample_bilinear_clamped(&self, x: f32, y: f32) -> [f32; 4] {
        if self.w == 0 || self.h == 0 {
            return [0.0; 4];
        }
        let fx = (x - 0.5).clamp(0.0, self.w as f32 - 1.0);
        let fy = (y - 0.5).clamp(0.0, self.h as f32 - 1.0);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(self.w - 1);
        let y1 = (y0 + 1).min(self.h - 1);
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let a = self.get(x0, y0);
        let b = self.get(x1, y0);
        let c = self.get(x0, y1);
        let d = self.get(x1, y1);
        let mut o = [0.0f32; 4];
        for k in 0..4 {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bot = c[k] + (d[k] - c[k]) * tx;
            o[k] = top + (bot - top) * ty;
        }
        o
    }

    /// The texel at `(x, y)`, or TRANSPARENT outside (donor `get_or_clear`).
    fn get_or_clear(&self, x: isize, y: isize) -> [f32; 4] {
        if x < 0 || y < 0 || x >= self.w as isize || y >= self.h as isize {
            return [0.0; 4];
        }
        self.get(x as usize, y as usize)
    }

    /// Encode back to Octavius's sRGB u8 straight alpha.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.w * self.h * 4];
        for i in 0..(self.w * self.h) {
            let o = i * 4;
            let c = super::encode([
                self.px[o],
                self.px[o + 1],
                self.px[o + 2],
                self.px[o + 3],
            ]);
            out[o] = c.0;
            out[o + 1] = c.1;
            out[o + 2] = c.2;
            out[o + 3] = c.3;
        }
        out
    }
}
