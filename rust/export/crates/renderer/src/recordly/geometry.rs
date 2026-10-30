//! Shared geometry for the screen-recording overlay raster.
//!
//! Split out of `draw.rs` so no source file in this module exceeds the project's
//! 400-line limit; nothing here touches a pixel.

use crate::vendor::geom::Vec2;

/// Linear 1-pixel ramp: `signed` is the device-space distance from the edge,
/// negative inside. `0.5` at the edge, saturated to a hard interior/exterior.
pub(crate) fn edge_coverage(signed: f64) -> f64 {
    (0.5 - signed).clamp(0.0, 1.0)
}

/// Squared distance from `p` to segment `a`→`b` (clamped parameter form, so the
/// endpoints are included: sweeping this field along a closed outline produces
/// SVG's `stroke-linejoin="round"`).
pub(crate) fn dist_sq_to_segment(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len_sq = dx * dx + dy * dy;
    let t = if len_sq <= 1e-12 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / len_sq).clamp(0.0, 1.0)
    };
    let qx = a.x + t * dx - p.x;
    let qy = a.y + t * dy - p.y;
    qx * qx + qy * qy
}

/// Inclusive `(min, max)` extent of a point list in both axes.
pub(crate) fn polygon_extent(points: &[Vec2]) -> ((f64, f64), (f64, f64)) {
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in points {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    ((min_x, max_x), (min_y, max_y))
}

/// The convex canvas-space rect the overlay is clipped to.
///
/// The preview's recording frame box has `overflow: hidden`, so the cursor and
/// its click effects are cut off at the recorded frame's edge. The frame box is
/// the displayed (cropped) footage rect, which in the native renderer is exactly
/// the region the media composite paints, so the clip is carried as the four
/// transformed corners and tested as four inward half-planes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClipQuad {
    corners: [Vec2; 4],
    /// `+1` / `-1`: the side of each edge the interior lies on.
    sign: [f64; 4],
}

impl ClipQuad {
    pub(crate) fn new(corners: [Vec2; 4]) -> Option<Self> {
        let area = quad_area(&corners);
        if !area.is_finite() || area.abs() < 1e-9 {
            return None;
        }
        let sign = std::array::from_fn(|_| if area > 0.0 { 1.0 } else { -1.0 });
        Some(Self { corners, sign })
    }

    pub(crate) fn contains(&self, x: f64, y: f64) -> bool {
        let p = Vec2::new(x, y);
        for i in 0..4 {
            let a = self.corners[i];
            let b = self.corners[(i + 1) % 4];
            let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
            if self.sign[i] * cross < 0.0 {
                return false;
            }
        }
        true
    }
}

fn quad_area(corners: &[Vec2; 4]) -> f64 {
    let mut sum = 0.0;
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        sum += a.x * b.y - b.x * a.y;
    }
    sum / 2.0
}
