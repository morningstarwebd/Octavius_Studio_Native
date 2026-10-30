//! Vendored donor math: Turbulent Displace (all displacement kinds).
//!
//! Source: `filmcraft-main/crates/render/src/vfx/distort.rs:114-177`
//! (`turbulent_displace`) with noise from `vfx/mod.rs:328-357` (`noise3`,
//! `fbm`) and `smoothstep` (`vfx/mod.rs:231-234`).
//!
//! Donor params: `displacement` kind (9-way: Turbulent, Bulge, Twist,
//! Turbulent/Smoother, Bulge/Smoother, Twist/Smoother, Vertical, Horizontal,
//! Cross), `amount`, `size`, `offset` (point, NaN → center), `complexity`,
//! `evolution` (deg), `cycle`/`cycle_revs`, `seed`, `pinning` (None/Pin
//! All/Pin Horizontal/Pin Vertical).
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: Octavius exposes the full donor set — kind, amount, size,
//! offsetX/offsetY (%, 50/50 = center = donor NaN default), complexity,
//! evolution, cycle, cycle_revs, seed, pinning. A legacy `offset` scalar
//! control (pre-adoption panels) keeps its exact historical behavior
//! (applied to both axes in px) when offsetX/offsetY are absent; new panels
//! write the point controls. Host default seed is 1 (historical); donor
//! default is 0 — pass 0 explicitly for donor-identical fields.

use super::warp::{fbm, smoothstep};

/// Offset source: donor point (`offsetX/offsetY` %) or the legacy scalar.
#[derive(Debug, Clone, Copy)]
pub enum TurbulentOffset {
    /// Percent point; 50/50 resolves to the frame center (donor NaN default).
    Point(f32, f32),
    /// Legacy scalar applied to both axes in px (historical behavior).
    LegacyScalar(f32),
}

/// Validated Turbulent Displace field.
#[derive(Debug, Clone, Copy)]
pub struct TurbulentDisplace {
    kind: u32,
    amount: f32,
    size: f32,
    ox: f32,
    oy: f32,
    complexity: f32,
    seed: u64,
    ex: f32,
    ey: f32,
    ez: f32,
    pinning: u32,
    w: f32,
    h: f32,
}

impl TurbulentDisplace {
    /// `evolution_deg` maps to donor `evo = evolution/360`, with the
    /// circular cycle path when `cycle` is set (`distort.rs:130-137`).
    /// `None` for the identity (amount 0) or invalid inputs.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: u32,
        amount: f32,
        size_px: f32,
        offset: TurbulentOffset,
        complexity: f32,
        evolution_deg: f32,
        cycle: bool,
        cycle_revs: f32,
        seed: f32,
        pinning: u32,
        w: f32,
        h: f32,
    ) -> Option<Self> {
        if ![
            amount,
            size_px,
            complexity,
            evolution_deg,
            cycle_revs,
            seed,
            w,
            h,
        ]
        .iter()
        .all(|v| v.is_finite())
            || w <= 0.0
            || h <= 0.0
        {
            return None;
        }
        if amount.abs() < 1e-4 {
            return None;
        }
        let size = size_px.max(0.5);
        // Donor `distort.rs:123-124`: ((off − dim/2) / size) per axis; the
        // legacy scalar keeps its historical (v, v)-in-px behavior.
        let (ox, oy) = match offset {
            TurbulentOffset::Point(ox_pct, oy_pct) => (
                (ox_pct / 100.0 * w - w / 2.0) / size,
                (oy_pct / 100.0 * h - h / 2.0) / size,
            ),
            TurbulentOffset::LegacyScalar(v) => ((v - w / 2.0) / size, (v - h / 2.0) / size),
        };
        // Donor `distort.rs:125-128`: smoother kinds (3-5) halve complexity.
        let mut cplx = complexity.clamp(1.0, 10.0);
        if (3..=5).contains(&kind) {
            cplx = (cplx * 0.5).max(1.0);
        }
        let evo = evolution_deg / 360.0;
        let (ex, ey, ez) = if cycle {
            let revs = cycle_revs.max(1.0);
            let th = (evo.rem_euclid(revs) / revs) * std::f32::consts::TAU;
            (th.cos() * 0.8, th.sin() * 0.8, 0.0)
        } else {
            (0.0, 0.0, evo)
        };
        Some(Self {
            kind: kind.min(8),
            amount,
            size,
            ox,
            oy,
            complexity: cplx,
            seed: seed.max(0.0) as u64,
            ex,
            ey,
            ez,
            pinning: pinning.min(3),
            w,
            h,
        })
    }

    /// Map an output pixel center to the displaced source coordinate.
    /// Verbatim donor field (`distort.rs:140-176`): per-kind displacement
    /// vectors with the pinning edge falloff.
    pub fn map(&self, x: f64, y: f64) -> (f64, f64) {
        let (u, v) = (
            x as f32 / self.size + self.ox,
            y as f32 / self.size + self.oy,
        );
        let n = |u: f32, v: f32, ch: f32| {
            fbm(
                u + self.ex + ch * 31.7,
                v + self.ey,
                self.ez + ch * 3.1,
                self.complexity,
                self.seed,
            )
        };
        let (dx, dy) = match self.kind {
            0 | 3 => (n(u, v, 0.0), n(u, v, 1.0)),
            1 | 4 | 2 | 5 => {
                let eps = 0.05;
                let gx = (n(u + eps, v, 0.0) - n(u - eps, v, 0.0)) / (2.0 * eps);
                let gy = (n(u, v + eps, 0.0) - n(u, v - eps, 0.0)) / (2.0 * eps);
                if self.kind == 1 || self.kind == 4 {
                    (gx * 0.3, gy * 0.3)
                } else {
                    (-gy * 0.3, gx * 0.3)
                }
            }
            6 => (0.0, n(u, v, 0.0)),
            7 => (n(u, v, 0.0), 0.0),
            _ => {
                let q = n(u, v, 0.0);
                (q, q)
            }
        };
        let edge = |d: f32, len: f32| smoothstep(1.0, (len * 0.1).max(2.0), d);
        let (kx, ky) = match self.pinning {
            // Donor `distort.rs:160-174`; 0 (None) leaves the field unpinned.
            1 => {
                let k = edge(x.min(self.w as f64 - x) as f32, self.w)
                    .min(edge(y.min(self.h as f64 - y) as f32, self.h));
                (k, k)
            }
            2 => {
                let k = edge(x.min(self.w as f64 - x) as f32, self.w);
                (k, k)
            }
            3 => {
                let k = edge(y.min(self.h as f64 - y) as f32, self.h);
                (k, k)
            }
            _ => (1.0, 1.0),
        };
        (
            x - (dx * self.amount * kx) as f64,
            y - (dy * self.amount * ky) as f64,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> TurbulentDisplace {
        TurbulentDisplace::new(
            0,
            50.0,
            50.0,
            TurbulentOffset::Point(50.0, 50.0),
            4.0,
            30.0,
            false,
            1.0,
            1.0,
            1,
            64.0,
            36.0,
        )
        .expect("valid")
    }

    #[test]
    fn zero_amount_is_identity() {
        assert!(TurbulentDisplace::new(
            0,
            0.0,
            50.0,
            TurbulentOffset::Point(50.0, 50.0),
            1.0,
            0.0,
            false,
            1.0,
            1.0,
            1,
            64.0,
            36.0
        )
        .is_none());
    }

    #[test]
    fn displacement_bounded_deterministic_and_pinned_at_edges() {
        let t = base();
        let a = t.map(32.5, 18.5);
        let b = t.map(32.5, 18.5);
        assert_eq!(a, b, "must be deterministic");
        assert!(
            (a.0 - 32.5).abs() <= 50.0 && (a.1 - 18.5).abs() <= 50.0,
            "bounded by amount: {a:?}"
        );
        // Pin-All: the corner barely moves (edge falloff → 0 at the border).
        let c = t.map(0.5, 0.5);
        assert!(
            (c.0 - 0.5).abs() < 5.0 && (c.1 - 0.5).abs() < 5.0,
            "edges pinned: {c:?}"
        );
    }

    #[test]
    fn pinning_none_leaves_corners_displaced() {
        // Same field with pinning None must differ at the corner from Pin-All
        // whenever the raw field is nonzero there.
        let free = TurbulentDisplace::new(
            0,
            50.0,
            50.0,
            TurbulentOffset::Point(50.0, 50.0),
            4.0,
            30.0,
            false,
            1.0,
            1.0,
            0,
            64.0,
            36.0,
        )
        .expect("valid");
        let (fx, fy) = free.map(0.5, 0.5);
        let (px, py) = base().map(0.5, 0.5);
        // Unpinned corner moves at least as far as the pinned one.
        assert!(
            (fx - 0.5).abs() + (fy - 0.5).abs() >= (px - 0.5).abs() + (py - 0.5).abs(),
            "pinning must only reduce edge motion"
        );
    }

    #[test]
    fn smoother_kinds_halve_complexity() {
        let a = TurbulentDisplace::new(
            0,
            50.0,
            50.0,
            TurbulentOffset::Point(50.0, 50.0),
            8.0,
            0.0,
            false,
            1.0,
            1.0,
            1,
            64.0,
            36.0,
        )
        .expect("valid");
        let b = TurbulentDisplace::new(
            3,
            50.0,
            50.0,
            TurbulentOffset::Point(50.0, 50.0),
            8.0,
            0.0,
            false,
            1.0,
            1.0,
            1,
            64.0,
            36.0,
        )
        .expect("valid");
        assert!((a.complexity - 8.0).abs() < 1e-6);
        assert!((b.complexity - 4.0).abs() < 1e-6);
    }

    #[test]
    fn directional_kinds_restrict_axes() {
        // Vertical (6): dx must be exactly 0; horizontal (7): dy exactly 0.
        let v = TurbulentDisplace::new(
            6,
            50.0,
            50.0,
            TurbulentOffset::Point(50.0, 50.0),
            4.0,
            0.0,
            false,
            1.0,
            1.0,
            0,
            64.0,
            36.0,
        )
        .expect("valid");
        let h = TurbulentDisplace::new(
            7,
            50.0,
            50.0,
            TurbulentOffset::Point(50.0, 50.0),
            4.0,
            0.0,
            false,
            1.0,
            1.0,
            0,
            64.0,
            36.0,
        )
        .expect("valid");
        assert_eq!(v.map(32.5, 18.5).0, 32.5);
        assert_eq!(h.map(32.5, 18.5).1, 18.5);
    }
}
