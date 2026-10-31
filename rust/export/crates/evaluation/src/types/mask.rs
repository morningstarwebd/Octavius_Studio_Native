use ner_mask_intel::{CombineMode, MatteInput};

#[derive(Clone, Debug)]
pub struct Mask {
    pub mask_type: MaskShape,
    /// Center x as a fraction of the element width (0..1).
    pub x: f64,
    /// Center y as a fraction of the element height (0..1).
    pub y: f64,
    /// Width as a fraction of the element width (0..1).
    pub width: f64,
    /// Height as a fraction of the element height (0..1).
    pub height: f64,
    pub rotation: f64,
    pub inverted: bool,
    /// How this mask folds into the coverage accumulated by earlier masks in
    /// the stack. Defaults to [`CombineMode::Lighten`] (`max`), which is the
    /// historical Octavius union behaviour, so untouched projects render
    /// identically.
    pub combine: ner_mask_intel::CombineMode,
    /// Feather distance as a fraction of the element width (0..1). 0 = hard
    /// edge. The visible transition width ≈ this distance, i.e. σ = ½·feather
    /// (see `coverage_at`).
    pub feather_norm: f64,
    /// Rounded-rect corner radius as a fraction of half the smaller rect
    /// dimension (0..1, clamped). 0 = square corners. Ignored for oval/custom.
    pub corner_radius: f64,
    /// Mask strength 0..1 — multiplies the mask coverage. 1 = fully opaque mask.
    pub opacity: f64,
    /// Pen/polygon expansion as a fraction of the element width (0..1).
    /// Shifts the custom-shape SDF by `d - expansion_norm * elem_w` px
    /// (positive dilates, negative erodes), matching the preview's stroke
    /// dilation / miter erosion. Oval/rect pre-apply expansion into their
    /// geometry at canonicalization time, so this field is consumed for
    /// custom shapes only. Defaults to 0 (no shift).
    pub expansion_norm: f64,
    /// Custom polygon vertices in normalized element coordinates (0..1).
    pub points: Vec<(f64, f64)>,
    /// Per-frame matte source. When `Some`, this entry's shape coverage is
    /// replaced by the resolved matte at `(px, py)`. `feather_norm` and
    /// `expansion_norm` are still honoured — they raster-refine the matte
    /// itself (see `ner_mask_intel::refine`) — but the geometry-only fields
    /// (`x`/`y`/`width`/`height`/`rotation`/`points`/`corner_radius`) are not.
    /// `None` is the geometry path and is byte-compatible with every existing
    /// project.
    pub matte: Option<MatteInput>,
    /// Optional vector Bézier path.
    pub bezier_path: Option<ner_mask_intel::BezierPath>,
    /// Keyframed path shapes across time.
    pub path_keyframes: Vec<PathKeyframe>,
}

/// A path geometry keyframe at a given clip-local timestamp.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PathKeyframe {
    pub id: String,
    pub time_ms: f64,
    pub path: ner_mask_intel::BezierPath,
    pub interpolation: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaskShape {
    Oval,
    Rectangle,
    Custom,
}

impl Default for Mask {
    fn default() -> Self {
        Self {
            mask_type: MaskShape::Oval,
            x: 0.5,
            y: 0.5,
            width: 0.0,
            height: 0.0,
            rotation: 0.0,
            inverted: false,
            combine: CombineMode::Lighten,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 1.0,
            expansion_norm: 0.0,
            points: Vec::new(),
            matte: None,
            bezier_path: None,
            path_keyframes: Vec::new(),
        }
    }
}

impl Mask {
    /// Hard-edge pixel test in normalized element coordinates (0..1). Honors
    /// rectangle corner radius, oval, and real point-in-polygon for custom
    /// paths. Rotation is applied about the mask center. Inversion flips the
    /// result. Feather and opacity are NOT considered here — see `coverage_at`.
    pub fn is_pixel_inside(&self, px: f64, py: f64) -> bool {
        let cx = self.x;
        let cy = self.y;
        let hw = self.width / 2.0;
        let hh = self.height / 2.0;

        // Rotate the sample about the mask center so geometry tests run in the
        // mask's local frame.
        let (rx, ry) = if self.rotation.abs() > 0.001 {
            let rad = self.rotation * std::f64::consts::PI / 180.0;
            let c = rad.cos();
            let s = rad.sin();
            let dx = px - cx;
            let dy = py - cy;
            (cx + dx * c - dy * s, cy + dx * s + dy * c)
        } else {
            (px, py)
        };

        let inside = match self.mask_type {
            MaskShape::Rectangle => {
                if hw <= 0.0 || hh <= 0.0 {
                    false
                } else {
                    let r = self.corner_radius.clamp(0.0, 1.0);
                    if r <= 0.0 {
                        rx >= cx - hw && rx <= cx + hw && ry >= cy - hh && ry <= cy + hh
                    } else {
                        let ax = (rx - cx).abs() / hw;
                        let ay = (ry - cy).abs() / hh;
                        if ax <= 1.0 - r && ay <= 1.0 - r {
                            true
                        } else if ax > 1.0 || ay > 1.0 {
                            false
                        } else {
                            let dx = ax - (1.0 - r);
                            let dy = ay - (1.0 - r);
                            dx * dx + dy * dy <= r * r
                        }
                    }
                }
            }
            MaskShape::Oval => {
                if hw <= 0.0 || hh <= 0.0 {
                    return false;
                }
                let nx = (rx - cx) / hw;
                let ny = (ry - cy) / hh;
                nx * nx + ny * ny <= 1.0
            }
            MaskShape::Custom => {
                if let Some(ref path) = self.bezier_path {
                    let pts = path.flatten(0.02);
                    pts.len() >= 3 && point_in_polygon(pts.into_iter().map(|p| (p[0], p[1])), rx, ry)
                } else {
                    self.points.len() >= 3 && point_in_polygon(self.points.iter().copied(), rx, ry)
                }
            }
        };

        if self.inverted {
            !inside
        } else {
            inside
        }
    }

    /// Per-pixel VISIBILITY in 0..1 (the share of the pixel the mask leaves
    /// shown), combining the hard/soft geometry test, Gaussian feather and mask
    /// opacity. This mirrors the preview's SVG mask luminance exactly:
    ///
    /// ```text
    ///   s        = soft shape coverage  (1 inside, 0 outside, feathered by erf)
    ///   normal:   vis = 1 - (1 - s) * opacity   (outside → (1 - opacity), inside → 1)
    ///   inverted: vis = 1 - s * opacity          (inside  → (1 - opacity), outside → 1)
    /// ```
    ///
    /// `elem_w`/`elem_h` are the element (source) pixel dimensions — used to make
    /// the feather band isotropic (σ = feather_norm * elem_w in px) and to evaluate
    /// geometry in pixel space.
    pub fn coverage_at(&self, px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        self.apply_mask_semantics(self.shape_coverage(px, py, elem_w, elem_h))
    }

    /// Raw geometric shape coverage (0 inside, 1 outside, feathered) with the
    /// mask's own `inverted` flag recovered out of `is_pixel_inside`. Opacity
    /// and the final inversion are applied by `apply_mask_semantics`, so a
    /// matte source can substitute this value without double-inverting.
    pub(crate) fn shape_coverage(&self, px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        if self.feather_norm <= 0.0 {
            // Custom polygons with expansion use the SDF even at a hard edge:
            // dilated/eroded membership is a distance predicate
            // (d - expansion_px <= 0) that point-in-polygon cannot express.
            // `is_pixel_inside` already folds in `inverted`; recover the raw
            // geometry-inside so we don't invert twice.
            if self.mask_type == MaskShape::Custom && self.expansion_norm != 0.0 {
                if self.sdf(px, py, elem_w, elem_h) <= 0.0 {
                    1.0
                } else {
                    0.0
                }
            } else if self.is_pixel_inside(px, py) != self.inverted {
                1.0
            } else {
                0.0
            }
        } else {
            let d = self.sdf(px, py, elem_w, elem_h);
            // Feather contract (preview + CPU + GPU identical): the slider
            // value IS the visible transition width, so σ = feather / 2 —
            // the ~±2σ ramp then spans ≈ the feather distance. This matches
            // the preview's feGaussianBlur stdDeviation and the guide ring.
            let sigma = self.feather_norm * elem_w * 0.5;
            if sigma <= 1e-6 {
                if d <= 0.0 {
                    1.0
                } else {
                    0.0
                }
            } else {
                // Exact profile of an ideal step edge convolved with a Gaussian
                // blur of std-dev σ — matches the preview's feGaussianBlur.
                // `d` is negative inside / positive outside, so coverage rises to
                // 1 as we go inside (erf(−∞) = −1).
                0.5 * (1.0 - erf(d / (sigma * std::f64::consts::SQRT_2)))
            }
        }
    }

    /// Apply mask opacity and inversion to a raw shape/matte coverage value.
    /// This is the single place those two controls alter coverage, shared by
    /// the geometry path and the matte path.
    pub(crate) fn apply_mask_semantics(&self, s: f64) -> f64 {
        if self.inverted {
            1.0 - s * self.opacity
        } else {
            1.0 - (1.0 - s) * self.opacity
        }
    }

    /// Signed distance (px) from `(px, py)` to the mask boundary. Negative =
    /// inside, positive = outside. Geometry is evaluated in pixel space so the
    /// feather band stays isotropic; rotation is applied about the mask center.
    fn sdf(&self, px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        let cx = self.x * elem_w;
        let cy = self.y * elem_h;
        // `px`/`py` arrive in normalized (0..1) element space; convert to the
        // same pixel space used for `cx`/`cy` so the SDF is isotropic.
        let px_px = px * elem_w;
        let py_px = py * elem_h;
        let (rx, ry) = if self.rotation.abs() > 1e-3 {
            let rad = self.rotation * std::f64::consts::PI / 180.0;
            let c = rad.cos();
            let s = rad.sin();
            let dx = px_px - cx;
            let dy = py_px - cy;
            (cx + dx * c - dy * s, cy + dx * s + dy * c)
        } else {
            (px_px, py_px)
        };

        match self.mask_type {
            MaskShape::Oval => {
                let hx = (self.width / 2.0).max(1e-6) * elem_w;
                let hy = (self.height / 2.0).max(1e-6) * elem_h;
                let nx = (rx - cx) / hx;
                let ny = (ry - cy) / hy;
                // Linearized signed distance of the implicit ellipse
                // g = nx² + ny² − 1 (accurate within the feather band).
                let g = nx * nx + ny * ny - 1.0;
                let grad = (2.0 * (nx / hx)).hypot(2.0 * (ny / hy)).max(1e-9);
                g / grad
            }
            MaskShape::Rectangle => {
                let hx = (self.width / 2.0).max(1e-6) * elem_w;
                let hy = (self.height / 2.0).max(1e-6) * elem_h;
                let cr = (self.corner_radius.clamp(0.0, 1.0) * hx).min(hx).min(hy);
                let qx = (rx - cx).abs() - hx + cr;
                let qy = (ry - cy).abs() - hy + cr;
                let ox = qx.max(0.0);
                let oy = qy.max(0.0);
                let outside = (ox * ox + oy * oy).sqrt();
                let inside = qx.max(qy).min(0.0);
                outside + inside - cr
            }
            MaskShape::Custom => {
                let pts: Vec<(f64, f64)> = if let Some(ref path) = self.bezier_path {
                    path.flatten(0.02).into_iter().map(|p| (p[0], p[1])).collect()
                } else {
                    self.points.clone()
                };
                if pts.len() < 3 {
                    return f64::MAX;
                }
                let pts_px: Vec<(f64, f64)> = pts
                    .iter()
                    .map(|(x, y)| (x * elem_w, y * elem_h))
                    .collect();
                let d = sd_polygon(&pts_px, rx, ry);
                // Expansion shifts the boundary: positive dilates (a point
                // `e` px outside the original boundary is ON the new one),
                // negative erodes. Mirrors the preview's stroke dilation /
                // miter erosion and the WGSL mask shader.
                d - self.expansion_norm * elem_w
            }
        }
    }

    /// Fold the ordered mask stack into one coverage value using each mask's
    /// [`CombineMode`]. An empty stack is fully visible (1.0). The default mode
    /// (`Lighten` = `max`) reproduces the historical union behaviour.
    ///
    /// GEOMETRY ONLY: entries carrying a [`Mask::matte`] must go through
    /// [`crate::types::ResolvedMaskStack`], which resolves their frames and preserves the
    /// missing-frame policy. Calling this with matte entries would silently
    /// evaluate them as geometry, so render paths never do.
    pub fn combined_coverage(masks: &[Mask], px: f64, py: f64, elem_w: f64, elem_h: f64) -> f64 {
        let mut acc: Option<f64> = None;
        for mask in masks {
            let m = mask.coverage_at(px, py, elem_w, elem_h).clamp(0.0, 1.0);
            acc = Some(match acc {
                Some(a) => mask.combine.combine(a, m),
                None => mask.combine.combine(mask.combine.start(), m),
            });
        }
        acc.unwrap_or(1.0)
    }

    /// True when any eligible mask entry resolves coverage from a matte.
    pub fn has_matte(&self) -> bool {
        self.matte.is_some()
    }
}

/// Ray-casting point-in-polygon test (winding-independent). Handles convex and
/// concave polygons; `points` must contain at least 3 vertices.
pub fn point_in_polygon(points: impl Iterator<Item = (f64, f64)>, px: f64, py: f64) -> bool {
    let pts: Vec<(f64, f64)> = points.collect();
    if pts.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Abramowitz & Stegun 7.1.26 approximation of the error function (max abs
/// error ~1.5e-7) — used for the Gaussian feather ramp.
pub fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let poly = t
        * (0.254829592
            + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let y = 1.0 - poly * (-ax * ax).exp();
    sign * y
}

/// Signed distance (px) from `(px, py)` to a polygon. Negative inside, positive
/// outside. Combines ray-casting inside/outside with nearest-segment distance.
fn sd_polygon(points: &[(f64, f64)], px: f64, py: f64) -> f64 {
    let inside = point_in_polygon(points.iter().copied(), px, py);
    let n = points.len();
    if n < 3 {
        return f64::MAX;
    }
    let mut min_d2 = f64::MAX;
    for i in 0..n {
        let a = points[i];
        let b = points[(i + 1) % n];
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            (((px - a.0) * dx + (py - a.1) * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = a.0 + t * dx;
        let cy = a.1 + t * dy;
        let d2 = (px - cx) * (px - cx) + (py - cy) * (py - cy);
        if d2 < min_d2 {
            min_d2 = d2;
        }
    }
    let d = min_d2.sqrt();
    if inside {
        -d
    } else {
        d
    }
}
