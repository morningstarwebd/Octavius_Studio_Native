//! Canvas raster primitives for the screen-recording overlay.
//!
//! The renderer had no polygon rasteriser at all (`Shape` clips go through the
//! donor `generate`/`vector` paths, and nothing before this needed an arbitrary
//! outline), so this module owns the two primitives the cursor artwork needs —
//! an anti-aliased scanline polygon filler and a distance-band polygon stroker
//! with round joins — plus an analytic anti-aliased disc.
//!
//! Rings are NOT hand-rolled: `stroke_ring` reuses the renderer's existing
//! anti-aliased ellipse (`crate::vendor::adopted::ellipse`) so the click-effect
//! and cursor circles get the donor's coverage model. `ellipse` walks the whole
//! buffer it is handed and round-trips every pixel through linear premultiplied
//! space, which would perturb untouched canvas pixels by up to 1 LSB, so it runs
//! on a zeroed window-sized scratch and the result is blended back here. That
//! keeps the canvas byte-identical outside the ring.
//!
//! Everything composites with the same source-over path the media composite uses
//! (`crate::composite_blend` in `Normal` mode, sRGB byte space), modulated by the
//! clip's compositing opacity, so the overlay dims exactly like the footage it
//! rides on.

use crate::*;
use vendor::geom::Vec2;

use super::frame::FrameClip;
use super::geometry::{dist_sq_to_segment, edge_coverage, polygon_extent, ClipQuad};

/// One anti-aliased paint command in canvas space.
#[derive(Clone, Debug)]
pub(crate) enum Op {
    /// Solid disc (`spotlight` halo, `echo` centre dot, the `dot` cursor).
    Disc {
        centre: Vec2,
        rx: f64,
        ry: f64,
        color: [u8; 4],
        alpha: f64,
    },
    /// Ring of `thickness` around the ellipse with radii `rx`/`ry`.
    Ring {
        centre: Vec2,
        rx: f64,
        ry: f64,
        thickness: f64,
        color: [u8; 4],
        alpha: f64,
    },
    /// Nonzero-winding fill of a closed outline.
    FillPolygon {
        points: Vec<Vec2>,
        color: [u8; 4],
        alpha: f64,
    },
    /// Round-joined stroke of a closed outline.
    StrokePolygon {
        points: Vec<Vec2>,
        width: f64,
        color: [u8; 4],
        alpha: f64,
    },
}

/// The overlay's draw target: the live canvas plus the clip's compositing
/// opacity, the frame's four edges and its rounded corners.
pub(crate) struct Surface<'a> {
    canvas: &'a mut [u8],
    width: i64,
    height: i64,
    opacity: f64,
    clip: Option<ClipQuad>,
    rounded: Option<FrameClip>,
}

/// Vertical AA sub-samples per pixel row for the polygon fill. Four is the
/// cheapest count that still resolves a diagonal edge to well under one LSB of
/// banding at the sizes a cursor occupies (8..300 px).
const SUBSAMPLES: usize = 4;

impl<'a> Surface<'a> {
    pub(crate) fn new(
        canvas: &'a mut [u8],
        width: u32,
        height: u32,
        opacity: f64,
        clip: Option<ClipQuad>,
        rounded: Option<FrameClip>,
    ) -> Self {
        Self {
            canvas,
            width: width as i64,
            height: height as i64,
            opacity: opacity.clamp(0.0, 1.0),
            clip,
            rounded,
        }
    }

    pub(crate) fn paint(&mut self, op: &Op) {
        match op {
            Op::Disc {
                centre,
                rx,
                ry,
                color,
                alpha,
            } => self.fill_disc(*centre, *rx, *ry, *color, *alpha),
            Op::Ring {
                centre,
                rx,
                ry,
                thickness,
                color,
                alpha,
            } => self.stroke_ring(*centre, *rx, *ry, *thickness, *color, *alpha),
            Op::FillPolygon {
                points,
                color,
                alpha,
            } => self.fill_polygon(points, *color, *alpha),
            Op::StrokePolygon {
                points,
                width,
                color,
                alpha,
            } => self.stroke_polygon(points, *width, *color, *alpha),
        }
    }

    /// Source-over one coverage-weighted pixel. All the geometry below funnels
    /// through here, so the opacity and frame-clip rules live in one place.
    fn blend(&mut self, x: i64, y: i64, color: [u8; 4], coverage: f64) {
        if coverage <= 0.0 || self.opacity <= 0.0 {
            return;
        }
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
        if let Some(clip) = &self.clip {
            if !clip.contains(px, py) {
                return;
            }
        }
        let idx = ((y * self.width + x) * 4) as usize;
        if idx + 3 >= self.canvas.len() {
            return;
        }
        // The box that cuts the overlay rounds that cut — `borderRadius` on the
        // same `overflow: hidden` div — so the artwork loses coverage across the
        // corner arcs exactly where the footage does.
        let corners = self.rounded.map_or(1.0, |frame| frame.coverage(px, py));
        let src_a = (color[3] as f64 / 255.0) * coverage.min(1.0) * corners * self.opacity;
        if src_a <= 0.0 {
            return;
        }
        let (out_r, out_g, out_b, out_a) = composite_blend(
            self.canvas[idx] as f64 / 255.0,
            self.canvas[idx + 1] as f64 / 255.0,
            self.canvas[idx + 2] as f64 / 255.0,
            self.canvas[idx + 3] as f64 / 255.0,
            color[0] as f64 / 255.0,
            color[1] as f64 / 255.0,
            color[2] as f64 / 255.0,
            src_a,
            BlendMode::Normal,
            0.0,
        );
        self.canvas[idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
        self.canvas[idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
        self.canvas[idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
        self.canvas[idx + 3] = (out_a.clamp(0.0, 1.0) * 255.0) as u8;
    }

    /// Inclusive integer column/row range a float extent rasterises to, clamped
    /// to the canvas (plus `pad` device px for stroke halos).
    fn span(extent: (f64, f64), size: i64, pad: f64) -> Option<(i64, i64)> {
        let (lo, hi) = extent;
        if !(lo.is_finite() && hi.is_finite()) {
            return None;
        }
        let start = (lo - pad).floor().max(0.0) as i64;
        let end = (hi + pad).ceil().min(size as f64 - 1.0) as i64;
        if end < start {
            return None;
        }
        Some((start, end))
    }

    fn fill_disc(&mut self, centre: Vec2, rx: f64, ry: f64, color: [u8; 4], alpha: f64) {
        if alpha <= 0.0 || !(rx.is_finite() && ry.is_finite()) || rx <= 0.0 || ry <= 0.0 {
            return;
        }
        let xs = Self::span((centre.x - rx, centre.x + rx), self.width, 1.0);
        let ys = Self::span((centre.y - ry, centre.y + ry), self.height, 1.0);
        let (Some((x0, x1)), Some((y0, y1))) = (xs, ys) else {
            return;
        };
        // `d` is the normalised ellipse radius; `(d-1)*min(rx,ry)` converts it to
        // a device-space edge distance, exact for a circle and within a fraction
        // of a pixel for the mild non-uniform scales a camera zoom can produce.
        let scale = rx.min(ry);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f64 + 0.5 - centre.x) / rx;
                let dy = (y as f64 + 0.5 - centre.y) / ry;
                let d = (dx * dx + dy * dy).sqrt();
                let cov = edge_coverage((d - 1.0) * scale);
                if cov > 0.0 {
                    self.blend(x, y, color, cov * alpha);
                }
            }
        }
    }

    fn stroke_polygon(&mut self, points: &[Vec2], width: f64, color: [u8; 4], alpha: f64) {
        if alpha <= 0.0 || points.len() < 2 || !(width.is_finite() && width > 0.0) {
            return;
        }
        let half = width / 2.0;
        let xs = polygon_extent(points).0;
        let ys = polygon_extent(points).1;
        let (Some((x0, x1)), Some((y0, y1))) = (
            Self::span(xs, self.width, half + 1.0),
            Self::span(ys, self.height, half + 1.0),
        ) else {
            return;
        };
        // Closed outline: the last segment joins the polygon back up.
        let segments = points.len();
        for y in y0..=y1 {
            for x in x0..=x1 {
                let p = Vec2::new(x as f64 + 0.5, y as f64 + 0.5);
                let mut best = f64::INFINITY;
                for i in 0..segments {
                    let a = points[i];
                    let b = points[(i + 1) % segments];
                    let d = dist_sq_to_segment(p, a, b);
                    if d < best {
                        best = d;
                    }
                }
                let cov = edge_coverage(best.sqrt() - half);
                if cov > 0.0 {
                    self.blend(x, y, color, cov * alpha);
                }
            }
        }
    }

    /// Scanline fill with nonzero winding, fractional-x column coverage and
    /// `SUBSAMPLES` vertical samples per row.
    fn fill_polygon(&mut self, points: &[Vec2], color: [u8; 4], alpha: f64) {
        if alpha <= 0.0 || points.len() < 3 {
            return;
        }
        let (xs, ys) = polygon_extent(points);
        let (Some((x0, x1)), Some((y0, y1))) = (
            Self::span(xs, self.width, 0.0),
            Self::span(ys, self.height, 0.0),
        ) else {
            return;
        };
        let row_w = (x1 - x0 + 1) as usize;
        let left = x0 as f64;
        let right = (x1 + 1) as f64;
        let mut cov = vec![0.0f64; row_w];
        let segments = points.len();
        for y in y0..=y1 {
            for value in cov.iter_mut() {
                *value = 0.0;
            }
            for sample in 0..SUBSAMPLES {
                let sy = y as f64 + (sample as f64 + 0.5) / SUBSAMPLES as f64;
                let mut hits: Vec<(f64, f64)> = Vec::new();
                for i in 0..segments {
                    let a = points[i];
                    let b = points[(i + 1) % segments];
                    // Half-open in y so a shared vertex is counted once.
                    if !((a.y <= sy && b.y > sy) || (b.y <= sy && a.y > sy)) {
                        continue;
                    }
                    let t = (sy - a.y) / (b.y - a.y);
                    hits.push((a.x + t * (b.x - a.x), if b.y > a.y { 1.0 } else { -1.0 }));
                }
                if hits.len() < 2 {
                    continue;
                }
                hits.sort_by(|l, r| l.0.total_cmp(&r.0));
                let mut winding = 0.0;
                for i in 0..hits.len() - 1 {
                    winding += hits[i].1;
                    if winding == 0.0 {
                        continue;
                    }
                    let xa = hits[i].0.max(left);
                    let xb = hits[i + 1].0.min(right);
                    if xb <= xa {
                        continue;
                    }
                    let ca = xa.floor() as i64 - x0;
                    let cb = (xb.ceil() as i64 - x0).min(row_w as i64);
                    for c in ca.max(0)..cb.max(0) {
                        let lo = xa.max((c + x0) as f64);
                        let hi = xb.min((c + x0 + 1) as f64);
                        if hi > lo {
                            cov[c as usize] += hi - lo;
                        }
                    }
                }
            }
            for (column, value) in cov.iter().enumerate() {
                let coverage = value / SUBSAMPLES as f64;
                if coverage > 0.0 {
                    self.blend(x0 + column as i64, y, color, coverage * alpha);
                }
            }
        }
    }

    /// Ring via the vendored anti-aliased ellipse, rasterised into a scratch the
    /// size of its own bounding box and blended back with this surface's rules.
    fn stroke_ring(
        &mut self,
        centre: Vec2,
        rx: f64,
        ry: f64,
        thickness: f64,
        color: [u8; 4],
        alpha: f64,
    ) {
        if alpha <= 0.0
            || !(centre.x.is_finite() && centre.y.is_finite())
            || !rx.is_finite()
            || !ry.is_finite()
            || rx <= 0.0
            || ry <= 0.0
        {
            return;
        }
        let th = thickness.max(0.5);
        let (Some((x0, x1)), Some((y0, y1))) = (
            Self::span(
                (centre.x - rx - th / 2.0, centre.x + rx + th / 2.0),
                self.width,
                1.5,
            ),
            Self::span(
                (centre.y - ry - th / 2.0, centre.y + ry + th / 2.0),
                self.height,
                1.5,
            ),
        ) else {
            return;
        };
        let w = (x1 - x0 + 1) as usize;
        let h = (y1 - y0 + 1) as usize;
        let mut scratch = vec![0u8; w * h * 4];
        vendor::adopted::ellipse(
            &mut scratch,
            w as u32,
            h as u32,
            (centre.x - x0 as f64) as f32,
            (centre.y - y0 as f64) as f32,
            (2.0 * rx) as f32,
            (2.0 * ry) as f32,
            th as f32,
            0.0,
            [color[0] as f32, color[1] as f32, color[2] as f32],
            [color[0] as f32, color[1] as f32, color[2] as f32],
            false,
        );
        for row in 0..h {
            for column in 0..w {
                let idx = (row * w + column) * 4;
                let a = scratch[idx + 3];
                if a == 0 {
                    continue;
                }
                self.blend(
                    x0 + column as i64,
                    y0 + row as i64,
                    [scratch[idx], scratch[idx + 1], scratch[idx + 2], 255],
                    (a as f64 / 255.0) * alpha,
                );
            }
        }
    }
}
