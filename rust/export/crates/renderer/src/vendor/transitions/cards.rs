//! Vendored donor CARD geometry: textured 3D quads under a pinhole camera.
//!
//! Source: `filmcraft-main/crates/render/src/transitions/cards.rs`
//! (103 lines, full file).
//!
//! ADAPTATION
//! ----------
//! The donor's `cards` module is NOT a transition: it is the BUILDING BLOCK
//! the donor's motion transitions use - textured 3D quads under a pinhole
//! camera (flips, spins, cubes, folds). It owns no transition id, so
//! [`KINDS`] is empty and [`apply`] always declines; the module stays in the
//! dispatch because `vendor::transitions::mod` lists it last in the donor's
//! own order (`transitions/mod.rs:65-71`).
//!
//! The maths below is verbatim donor code - there is nothing to adapt: the
//! card geometry is pure `f32` arithmetic over a world space measured in
//! pixels, and the module touches neither the frame buffers nor the
//! parameter accessors.
//!
//! The donor's maths is verbatim.
//!
//! License: MIT OR Apache-2.0, (c) 2026 ArtCraft Team and the FilmCraft
//! contributors.

use super::Ctx;

/// The donor transition ids this file owns: NONE.
///
/// The donor's `cards` module is a helper, not a transition - it registers no
/// transition id. It is still part of the image-level dispatch (the donor's
/// own order lists it last), so [`apply`] exists and always declines.
pub const KINDS: &[&str] = &[];

/// The donor's `apply`: returns `Some` for the kinds this file owns.
///
/// The donor's `cards` module owns none, so this always returns `None` and
/// the dispatch falls through to the next module.
pub fn apply(_id: &str, _c: &Ctx<'_, '_>) -> Option<Vec<f32>> {
    None
}

/// 3-vector.
pub type V3 = [f32; 3];

#[inline]
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// An affine placement of a card: world = origin + lx·ex + ly·ey for image pixel (lx, ly).
#[derive(Clone, Copy, Debug)]
pub struct Card {
    pub origin: V3,
    pub ex: V3,
    pub ey: V3,
}

impl Card {
    /// The identity card (covers the frame at z = 0).
    pub fn flat() -> Self {
        Card {
            origin: [0.0; 3],
            ex: [1.0, 0.0, 0.0],
            ey: [0.0, 1.0, 0.0],
        }
    }
    fn map(&self, f: impl Fn(V3) -> V3, lin: impl Fn(V3) -> V3) -> Self {
        Card {
            origin: f(self.origin),
            ex: lin(self.ex),
            ey: lin(self.ey),
        }
    }
    pub fn translate(self, d: V3) -> Self {
        self.map(|p| [p[0] + d[0], p[1] + d[1], p[2] + d[2]], |v| v)
    }
    /// Uniform scale about `c`.
    pub fn scale_about(self, c: V3, s: f32) -> Self {
        self.map(
            |p| {
                [
                    c[0] + (p[0] - c[0]) * s,
                    c[1] + (p[1] - c[1]) * s,
                    c[2] + (p[2] - c[2]) * s,
                ]
            },
            |v| [v[0] * s, v[1] * s, v[2] * s],
        )
    }
    /// Rotate about the vertical (y) axis through `c` by `a` radians (positive turns the right edge away).
    pub fn rot_y(self, c: V3, a: f32) -> Self {
        let (s, co) = a.sin_cos();
        let r = move |v: V3| [v[0] * co - v[2] * s, v[1], v[0] * s + v[2] * co];
        self.map(move |p| add(c, r(sub(p, c))), r)
    }
    /// Rotate about the horizontal (x) axis through `c` (positive turns the bottom edge away).
    pub fn rot_x(self, c: V3, a: f32) -> Self {
        let (s, co) = a.sin_cos();
        let r = move |v: V3| [v[0], v[1] * co - v[2] * s, v[1] * s + v[2] * co];
        self.map(move |p| add(c, r(sub(p, c))), r)
    }
    /// Rotate in the screen plane about `c` (positive = clockwise on screen).
    pub fn rot_z(self, c: V3, a: f32) -> Self {
        let (s, co) = a.sin_cos();
        let r = move |v: V3| [v[0] * co - v[1] * s, v[0] * s + v[1] * co, v[2]];
        self.map(move |p| add(c, r(sub(p, c))), r)
    }

    /// Intersect the eye ray through screen point (x, y): local image coords, depth along the
    /// ray, and whether the front face (the side with the normal towards the eye) is seen.
    #[inline]
    pub fn hit(&self, eye: V3, x: f32, y: f32) -> Option<(f32, f32, f32, bool)> {
        let d = sub([x, y, 0.0], eye);
        // eye + t·d = origin + lx·ex + ly·ey  →  lx·ex + ly·ey − t·d = eye − origin
        let rhs = sub(eye, self.origin);
        let nd = [-d[0], -d[1], -d[2]];
        let det = dot(self.ex, cross(self.ey, nd));
        if det.abs() < 1e-9 {
            return None;
        }
        let lx = dot(rhs, cross(self.ey, nd)) / det;
        let ly = dot(self.ex, cross(rhs, nd)) / det;
        let t = dot(self.ex, cross(self.ey, rhs)) / det;
        if t <= 1e-4 {
            return None;
        }
        let n = cross(self.ex, self.ey); // +z for the flat card (faces away from the eye at −z)
        let front = dot(n, d) > 0.0;
        Some((lx, ly, t, front))
    }
}

#[inline]
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The camera eye for a frame of `w`×`h` with a focal distance of `focal` pixels.
pub fn eye(w: f32, h: f32, focal: f32) -> V3 {
    [w / 2.0, h / 2.0, -focal.max(1.0)]
}

/// Focal distance for a "Perspective" percentage (0 % = nearly orthographic, 100 % = wide angle).
pub fn focal_for(w: f32, h: f32, perspective: f32) -> f32 {
    let d = w.max(h);
    d * (6.0 - 5.0 * perspective.clamp(0.0, 1.0)).max(0.6)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn flat_card_maps_pixels_to_themselves() {
        // The donor's own assertion (donor transitions/cards.rs:693-699).
        let e = eye(64.0, 36.0, 500.0);
        let (lx, ly, _, front) = Card::flat().hit(e, 10.5, 20.5).unwrap();
        assert!((lx - 10.5).abs() < 1e-3 && (ly - 20.5).abs() < 1e-3 && front);
        let flipped = Card::flat().rot_y([32.0, 18.0, 0.0], PI);
        let (lx, _, _, front) = flipped.hit(e, 10.5, 20.5).unwrap();
        assert!(!front && (lx - 53.5).abs() < 1e-2, "{lx}");
    }

    #[test]
    fn the_eye_sits_in_front_of_the_screen_centre() {
        // The donor's `eye` (donor cards.rs:95-97): the eye is at the frame
        // centre, `focal` pixels IN FRONT of the screen plane (negative z,
        // because +z points away from the viewer).
        let e = eye(64.0, 36.0, 500.0);
        assert_eq!(e, [32.0, 18.0, -500.0]);
        // A non-positive focal distance is clamped to 1 pixel, never to zero
        // (a zero focal length would make the projection singular).
        assert_eq!(eye(64.0, 36.0, 0.0)[2], -1.0);
        assert_eq!(eye(64.0, 36.0, -10.0)[2], -1.0);
    }

    #[test]
    fn focal_for_spans_orthographic_to_wide_angle() {
        // The donor's `focal_for` (donor cards.rs:100-103): 0 % is nearly
        // orthographic (6 frame widths away), 100 % is a wide angle (1 frame
        // width away), and the value never drops below 0.6 of the frame.
        let d = 1920.0f32.max(1080.0);
        assert!((focal_for(1920.0, 1080.0, 0.0) - d * 6.0).abs() < 1e-3);
        assert!((focal_for(1920.0, 1080.0, 1.0) - d).abs() < 1e-3);
        assert!((focal_for(1920.0, 1080.0, 0.5) - d * 3.5).abs() < 1e-3);
        // Out-of-range percentages clamp into 0..1.
        assert_eq!(
            focal_for(1920.0, 1080.0, -1.0),
            focal_for(1920.0, 1080.0, 0.0)
        );
        assert_eq!(
            focal_for(1920.0, 1080.0, 2.0),
            focal_for(1920.0, 1080.0, 1.0)
        );
        // The floor is 0.6 of the frame extent.
        assert!(focal_for(1.0, 1.0, 1.0) >= 0.6);
    }

    #[test]
    fn the_card_transforms_are_the_donors() {
        // A translation moves the card's origin and leaves its axes alone; a
        // uniform scale about `c` scales the axes and the offset from `c`.
        let c = Card::flat().translate([10.0, 20.0, 0.0]);
        assert_eq!(c.origin, [10.0, 20.0, 0.0]);
        assert_eq!(c.ex, [1.0, 0.0, 0.0]);
        assert_eq!(c.ey, [0.0, 1.0, 0.0]);

        let s = Card::flat().scale_about([32.0, 18.0, 0.0], 0.5);
        assert_eq!(s.ex, [0.5, 0.0, 0.0]);
        assert_eq!(s.ey, [0.0, 0.5, 0.0]);
        assert_eq!(s.origin, [16.0, 9.0, 0.0]);
    }

    #[test]
    fn this_module_owns_no_transition() {
        // The donor's `cards` is a helper: it registers no transition id, so
        // the image-level dispatch must never claim a kind here.
        assert!(KINDS.is_empty());
    }
}
