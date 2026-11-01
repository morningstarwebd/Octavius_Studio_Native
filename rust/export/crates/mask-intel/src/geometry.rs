//! Vector Bézier mask paths and adaptive chord flattening.
//!
//! Adopted from FilmCraft (`filmcraft-project::mask`) with Wang's bound chord
//! flattening, tangent handles, affine transforms, and component serialization
//! for vertex-wise keyframing.

use serde::{Deserialize, Serialize};

/// Circle tangent constant for 4-segment cubic quarter-circle approximation.
pub const KAPPA: f64 = 0.552_284_749_830_793_4;

/// One Bézier path vertex with incoming and outgoing tangent handles (relative to `p`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PathVertex {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub p: [f64; 2],
    #[serde(default, skip_serializing_if = "is_zero_pair")]
    pub handle_in: [f64; 2],
    #[serde(default, skip_serializing_if = "is_zero_pair")]
    pub handle_out: [f64; 2],
}

fn is_zero_pair(v: &[f64; 2]) -> bool {
    v[0] == 0.0 && v[1] == 0.0
}

impl PathVertex {
    pub fn corner(p: [f64; 2]) -> Self {
        Self { id: None, p, handle_in: [0.0, 0.0], handle_out: [0.0, 0.0] }
    }
    pub fn corner_with_id(id: impl Into<String>, p: [f64; 2]) -> Self {
        Self { id: Some(id.into()), p, handle_in: [0.0, 0.0], handle_out: [0.0, 0.0] }
    }
    pub fn smooth(p: [f64; 2], handle_out: [f64; 2]) -> Self {
        Self { id: None, p, handle_in: [-handle_out[0], -handle_out[1]], handle_out }
    }
    pub fn smooth_with_id(id: impl Into<String>, p: [f64; 2], handle_out: [f64; 2]) -> Self {
        Self { id: Some(id.into()), p, handle_in: [-handle_out[0], -handle_out[1]], handle_out }
    }
    pub fn is_corner(&self) -> bool {
        is_zero_pair(&self.handle_in) && is_zero_pair(&self.handle_out)
    }
}

/// A closed or open cubic Bézier vector path.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BezierPath {
    pub vertices: Vec<PathVertex>,
    #[serde(default = "default_closed")]
    pub closed: bool,
}

fn default_closed() -> bool {
    true
}

impl BezierPath {
    pub fn new(vertices: Vec<PathVertex>, closed: bool) -> Self {
        Self { vertices, closed }
    }

    /// An axis-aligned ellipse centered at `center` with radii `[rx, ry]`.
    pub fn ellipse(center: [f64; 2], radii: [f64; 2]) -> Self {
        let (cx, cy) = (center[0], center[1]);
        let (rx, ry) = (radii[0], radii[1]);
        let k = KAPPA;
        let vertices = vec![
            PathVertex::smooth([cx, cy - ry], [rx * k, 0.0]),
            PathVertex::smooth([cx + rx, cy], [0.0, ry * k]),
            PathVertex::smooth([cx, cy + ry], [-rx * k, 0.0]),
            PathVertex::smooth([cx - rx, cy], [0.0, -ry * k]),
        ];
        Self {
            vertices,
            closed: true,
        }
    }

    /// A polygonal path through `points` (sharp corner vertices).
    pub fn polygon(points: &[[f64; 2]]) -> Self {
        Self {
            vertices: points.iter().map(|p| PathVertex::corner(*p)).collect(),
            closed: true,
        }
    }

    /// An axis-aligned rectangle from top-left `[x0, y0]` to bottom-right `[x1, y1]`.
    pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self::polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
    }

    pub fn len(&self) -> usize {
        self.vertices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    /// Transform every vertex position and tangent by a 2D affine matrix `[a, b, c, d, tx, ty]`:
    /// `x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`.
    pub fn transform_affine(&self, a: f64, b: f64, c: f64, d: f64, tx: f64, ty: f64) -> Self {
        let map_pt = |p: [f64; 2]| [a * p[0] + c * p[1] + tx, b * p[0] + d * p[1] + ty];
        let map_vec = |v: [f64; 2]| [a * v[0] + c * v[1], b * v[0] + d * v[1]];

        let vertices = self
            .vertices
            .iter()
            .map(|v| PathVertex {
                id: v.id.clone(),
                p: map_pt(v.p),
                handle_in: map_vec(v.handle_in),
                handle_out: map_vec(v.handle_out),
            })
            .collect();

        Self {
            vertices,
            closed: self.closed,
        }
    }

    /// Flatten the Bézier curve into a polygon with chord deviation bounded by `tolerance`.
    ///
    /// Uses Wang's bound to determine the optimal number of chord subdivisions per segment.
    pub fn flatten(&self, tolerance: f64) -> Vec<[f64; 2]> {
        let n = self.vertices.len();
        if n == 0 {
            return Vec::new();
        }
        if n == 1 {
            return vec![self.vertices[0].p];
        }

        let mut out = Vec::new();
        out.push(self.vertices[0].p);

        let count = if self.closed { n } else { n - 1 };
        let tol = tolerance.max(1e-4);

        for i in 0..count {
            let last_seg = i + 1 == count;
            let v0 = &self.vertices[i];
            let v1 = &self.vertices[(i + 1) % n];

            let p0 = v0.p;
            let p1 = [v0.p[0] + v0.handle_out[0], v0.p[1] + v0.handle_out[1]];
            let p2 = [v1.p[0] + v1.handle_in[0], v1.p[1] + v1.handle_in[1]];
            let p3 = v1.p;

            let is_straight = (v0.handle_out[0].hypot(v0.handle_out[1]) < 1e-6)
                && (v1.handle_in[0].hypot(v1.handle_in[1]) < 1e-6);

            if !is_straight {
                // Wang's bound for a cubic Bézier
                let d1x = p0[0] - 2.0 * p1[0] + p2[0];
                let d1y = p0[1] - 2.0 * p1[1] + p2[1];
                let d2x = p1[0] - 2.0 * p2[0] + p3[0];
                let d2y = p1[1] - 2.0 * p2[1] + p3[1];

                let m = (d1x.hypot(d1y)).max(d2x.hypot(d2y));
                let steps = ((0.75 * m / tol).sqrt().ceil() as usize).clamp(1, 128);

                for k in 1..steps {
                    let t = k as f64 / steps as f64;
                    let u = 1.0 - t;
                    let x = u * u * u * p0[0]
                        + 3.0 * u * u * t * p1[0]
                        + 3.0 * u * t * t * p2[0]
                        + t * t * t * p3[0];
                    let y = u * u * u * p0[1]
                        + 3.0 * u * u * t * p1[1]
                        + 3.0 * u * t * t * p2[1]
                        + t * t * t * p3[1];
                    out.push([x, y]);
                }
            }

            if !last_seg || !self.closed {
                out.push(p3);
            }
        }

        out
    }

    /// Decompose vertices into numeric components: `[x, y, in.x, in.y, out.x, out.y]` per vertex.
    pub fn to_components(&self) -> Vec<f64> {
        self.vertices
            .iter()
            .flat_map(|v| [v.p[0], v.p[1], v.handle_in[0], v.handle_in[1], v.handle_out[0], v.handle_out[1]])
            .collect()
    }

    /// Reconstruct path from numeric components with matching vertex count.
    pub fn from_components(&self, components: &[f64]) -> Option<Self> {
        if components.len() % 6 != 0 {
            return None;
        }
        let vertices = components
            .chunks_exact(6)
            .map(|c| PathVertex {
                id: None,
                p: [c[0], c[1]],
                handle_in: [c[2], c[3]],
                handle_out: [c[4], c[5]],
            })
            .collect();

        Some(Self {
            vertices,
            closed: self.closed,
        })
    }

    /// Interpolate between two Bézier paths with factor `t` in [0.0, 1.0].
    ///
    /// If both paths have equal vertex counts, each vertex and its tangent
    /// handles are smoothly blended. When topologies differ (different vertex
    /// counts), step/hold interpolation is used (switches at t = 0.5).
    pub fn interpolate(&self, other: &Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        if t <= 0.0 {
            return self.clone();
        }
        if t >= 1.0 {
            return other.clone();
        }

        if self.vertices.len() == other.vertices.len() {
            let lerp_pt = |a: [f64; 2], b: [f64; 2]| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let vertices = self
                .vertices
                .iter()
                .zip(other.vertices.iter())
                .map(|(v0, v1)| PathVertex {
                    id: v0.id.clone().or_else(|| v1.id.clone()),
                    p: lerp_pt(v0.p, v1.p),
                    handle_in: lerp_pt(v0.handle_in, v1.handle_in),
                    handle_out: lerp_pt(v0.handle_out, v1.handle_out),
                })
                .collect();
            return Self {
                vertices,
                closed: if t < 0.5 { self.closed } else { other.closed },
            };
        }

        if t < 0.5 {
            self.clone()
        } else {
            other.clone()
        }
    }
}

/// Keep only the 8-connected foreground component containing the seed points.
/// Zeroes out any disconnected background noise, outer borders, or text.
pub fn select_connected_foreground(alpha: &mut [u8], width: u32, height: u32, seeds: &[[f32; 2]]) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || alpha.len() < w * h || seeds.is_empty() { return; }
    let mut keep = vec![false; w * h];
    let mut queue = std::collections::VecDeque::new();
    for seed in seeds {
        let (sx, sy) = ((seed[0] * w as f32).clamp(0.0, (w - 1) as f32) as usize, (seed[1] * h as f32).clamp(0.0, (h - 1) as f32) as usize);
        let mut best_pt = (sx, sy);
        let mut best_val = alpha[sy * w + sx];
        if best_val <= 32 {
            for dy in -3isize..=3 {
                for dx in -3isize..=3 {
                    let (nx, ny) = (sx as isize + dx, sy as isize + dy);
                    if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                        let v = alpha[ny as usize * w + nx as usize];
                        if v > best_val { best_val = v; best_pt = (nx as usize, ny as usize); }
                    }
                }
            }
        }
        if best_val > 32 && !keep[best_pt.1 * w + best_pt.0] {
            keep[best_pt.1 * w + best_pt.0] = true;
            queue.push_back(best_pt);
        }
    }
    const DX: [isize; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
    const DY: [isize; 8] = [0, 1, 1, 1, 0, -1, -1, -1];
    while let Some((cx, cy)) = queue.pop_front() {
        for d in 0..8 {
            let (nx, ny) = (cx as isize + DX[d], cy as isize + DY[d]);
            if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                let idx = ny as usize * w + nx as usize;
                if !keep[idx] && alpha[idx] > 32 {
                    keep[idx] = true;
                    queue.push_back((nx as usize, ny as usize));
                }
            }
        }
    }
    if keep.iter().any(|&v| v) {
        for i in 0..(w * h) { if !keep[i] { alpha[i] = 0; } }
    }
}

/// Trace outer boundary of segmented alpha mask into an ordered polygon contour.
pub fn extract_contour_points(alpha: &[u8], width: u32, height: u32, target_count: usize) -> Vec<[f32; 2]> {
    let (w, h) = (width as usize, height as usize);
    if w < 4 || h < 4 || alpha.len() < w * h { return Vec::new(); }

    let mut start = None;
    for y in 0..h {
        for x in 0..w {
            if alpha[y * w + x] > 64 { start = Some((x, y)); break; }
        }
        if start.is_some() { break; }
    }
    let Some(start) = start else { return Vec::new(); };

    const DX: [isize; 8] = [1, 1, 0, -1, -1, -1, 0, 1];
    const DY: [isize; 8] = [0, 1, 1, 1, 0, -1, -1, -1];

    let mut contour = Vec::new();
    let mut curr = start;
    let mut dir = 0usize;
    let max_steps = (w + h) * 4;

    for _ in 0..max_steps {
        contour.push(curr);
        let mut found = false;
        let check_start = (dir + 5) % 8;
        for i in 0..8 {
            let ndir = (check_start + i) % 8;
            let nx = curr.0 as isize + DX[ndir];
            let ny = curr.1 as isize + DY[ndir];
            if nx >= 0 && nx < w as isize && ny >= 0 && ny < h as isize {
                if alpha[(ny as usize) * w + (nx as usize)] > 64 {
                    curr = (nx as usize, ny as usize);
                    dir = ndir;
                    found = true;
                    break;
                }
            }
        }
        if !found || curr == start { break; }
    }

    if contour.len() < 3 { return Vec::new(); }

    let n = target_count.clamp(12, 48);
    let step = (contour.len() as f32) / (n as f32);
    (0..n).map(|i| {
        let idx = ((i as f32 * step) as usize).min(contour.len() - 1);
        let (x, y) = contour[idx];
        [x as f32 / width as f32, y as f32 / height as f32]
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rect_flatten_corner_preservation() {
        let pts = BezierPath::rect(0.0, 0.0, 100.0, 50.0).flatten(0.05);
        assert_eq!(pts.len(), 4);
        assert_eq!((pts[0], pts[1], pts[2], pts[3]), ([0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]));
    }

    #[test]
    fn test_ellipse_flatten_smoothness() {
        let pts = BezierPath::ellipse([50.0, 50.0], [30.0, 20.0]).flatten(0.05);
        assert!(pts.len() > 16);
    }

    #[test]
    fn test_components_roundtrip() {
        let path = BezierPath::ellipse([10.0, 20.0], [5.0, 5.0]);
        let comp = path.to_components();
        assert_eq!(path, path.from_components(&comp).unwrap());
    }

    #[test]
    fn test_bezier_path_interpolation() {
        let mid = BezierPath::rect(0.0, 0.0, 10.0, 10.0).interpolate(&BezierPath::rect(10.0, 10.0, 20.0, 20.0), 0.5);
        assert_eq!(mid.vertices.len(), 4);
        assert!((mid.vertices[0].p[0] - 5.0).abs() < 1e-6);
        assert!((mid.vertices[2].p[0] - 15.0).abs() < 1e-6);
    }
}
