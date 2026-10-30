//! The appearance frame's cut-out, in canvas pixels.
//!
//! The preview's frame div carries `overflow: hidden` plus a `borderRadius`, so
//! everything the layer paints inside it — the camera-zoomed footage and the
//! replayed cursor — is cut against one rounded rect in *stage* pixels. The
//! rect is not camera-transformed: the clip is the div's own box, the zoom
//! happens inside it, which is exactly why a zoom can never spill past the
//! frame.
//!
//! Natively there is no clip stack, so the same cut is expressed as a per-pixel
//! coverage: 1 inside, 0 outside and a one-pixel linear ramp across the edge,
//! from the analytic signed distance of the rounded rect. The media composite
//! multiplies that coverage into the pixel it already computed (so the footage
//! is cut), and the overlay composites its own result against the pixels it
//! captured before painting (so the cursor is cut), which keeps the ramp
//! consistent between the two without a scratch buffer per clip.
//!
//! Every length the evaluation carries is in project/stage pixels —
//! `apply_raster_scale` never touches `clip.recordly` — so `from_frame` is the
//! one place that turns them into canvas pixels.

/// Half a pixel: a sample exactly on an edge is half covered.
pub(crate) fn edge_coverage(signed_distance: f64) -> f64 {
    (0.5 - signed_distance).clamp(0.0, 1.0)
}

/// The frame rect in canvas pixels, with the corner radius CSS would clamp to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FrameClip {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    radius: f64,
}

impl FrameClip {
    /// The frame rect scaled into canvas px. `radius` is the authored
    /// `radiusPx` (already scaled by the frame's short side). `None` when any
    /// input is non-finite or the box has no area, which leaves the canvas
    /// untouched rather than clipping it away.
    pub(crate) fn new(x: f64, y: f64, width: f64, height: f64, radius: f64) -> Option<Self> {
        if !(x.is_finite() && y.is_finite() && width.is_finite() && height.is_finite()) {
            return None;
        }
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let radius = if radius.is_finite() {
            radius.max(0.0)
        } else {
            0.0
        };
        Some(Self {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
            radius: radius.min(width / 2.0).min(height / 2.0),
        })
    }

    /// Stage px → canvas px for one authored frame rect.
    pub(crate) fn from_frame(
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        radius: f64,
        raster: f64,
    ) -> Option<Self> {
        if !(raster.is_finite() && raster > 0.0) {
            return None;
        }
        Self::new(
            x * raster,
            y * raster,
            width * raster,
            height * raster,
            radius * raster,
        )
    }

    /// The whole canvas, with hard corners: coverage 1 everywhere.
    pub(crate) fn full_canvas(width: u32, height: u32) -> Self {
        Self {
            left: 0.0,
            top: 0.0,
            right: f64::from(width),
            bottom: f64::from(height),
            radius: 0.0,
        }
    }

    /// True when clipping to this rect cannot change a pixel of a
    /// `width × height` canvas, so the caller skips the whole clip path.
    pub(crate) fn covers(&self, width: u32, height: u32) -> bool {
        self.left <= 1e-9
            && self.top <= 1e-9
            && self.right >= f64::from(width) - 1e-9
            && self.bottom >= f64::from(height) - 1e-9
            && self.radius <= 1e-9
    }

    pub(crate) fn has_radius(&self) -> bool {
        self.radius > 0.0
    }

    /// The corner radius the clip actually used, after the CSS clamp to half
    /// the short side — what a shadow of the same box must round to too.
    pub(crate) fn radius(&self) -> f64 {
        self.radius
    }

    pub(crate) fn rect(&self) -> [f64; 4] {
        [self.left, self.top, self.right, self.bottom]
    }

    /// Signed distance to the rounded rect (negative inside). The formula is
    /// the standard exact SDF for a rounded box: the corner quarter-circle
    /// governs outside the inscribed core rect, the core itself is flat.
    pub(crate) fn signed_distance(&self, x: f64, y: f64) -> f64 {
        let half_w = (self.right - self.left) / 2.0;
        let half_h = (self.bottom - self.top) / 2.0;
        let centre_x = self.left + half_w;
        let centre_y = self.top + half_h;
        let qx = (x - centre_x).abs() - (half_w - self.radius);
        let qy = (y - centre_y).abs() - (half_h - self.radius);
        let outside = qx.max(0.0).hypot(qy.max(0.0));
        let inside = qx.max(qy).min(0.0);
        outside + inside - self.radius
    }

    /// Coverage at `(x, y)` in canvas px. Pass pixel *centres* (`x + 0.5`).
    pub(crate) fn coverage(&self, x: f64, y: f64) -> f64 {
        edge_coverage(self.signed_distance(x, y))
    }

    /// The integer bounding box the region can touch, clamped to the canvas —
    /// the window the overlay snapshots before it paints.
    pub(crate) fn bbox(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        let left = self.left.floor().clamp(0.0, f64::from(width)) as u32;
        let top = self.top.floor().clamp(0.0, f64::from(height)) as u32;
        let right = self.right.ceil().clamp(0.0, f64::from(width)) as u32;
        let bottom = self.bottom.ceil().clamp(0.0, f64::from(height)) as u32;
        (left, top, right.saturating_sub(left), bottom.saturating_sub(top))
    }
}
