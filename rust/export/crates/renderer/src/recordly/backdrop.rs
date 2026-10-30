//! The recording backdrop: the wallpaper layer and the frame's drop shadow.
//!
//! Paint order follows the preview's DOM (`screen-recording-layer.tsx`): the
//! wallpaper `AbsoluteFill` first, then the frame box with its `boxShadow`, then
//! the clipped footage, then the cursor. Everything here runs *before* the
//! footage composite in `composite_clip`, and the footage paints over it inside
//! the frame clip, so the only backdrop pixels that survive are the ones the
//! frame does not cover — which is exactly what padding is for.
//!
//! The blur of the wallpaper layer is *not* re-run as a convolution. A CSS
//! `blur()` of a flat fill is that same fill: the layer is inset by
//! `overscan = 2 * blurPx` (≥ 4 sigma) on every side, so every canvas pixel is
//! far enough inside that the convolution is fully developed and a solid colour
//! stays solid, while a linear ramp stays the same ramp (a Gaussian of a
//! linear function is that linear function). The only visible effect of the
//! setting is therefore the box the gradient is mapped across — which is applied
//! here — plus the edge fade, which lands outside the canvas by construction.
//! That holds for the two classes this module paints; an image wallpaper would
//! need a real blur pass, and none is painted (see `super::wallpaper`).

use super::frame::{FrameClip, FrameRect, FrameShadow};
use super::wallpaper::{LinearGradient, Wallpaper};
use crate::{composite_blend, BlendMode};

/// Source-over one already-clamped coverage onto a canvas pixel.
fn over(canvas: &mut [u8], index: usize, color: [u8; 4], src_a: f64) {
    if src_a <= 0.0 || index + 3 >= canvas.len() {
        return;
    }
    let dst_a = canvas[index + 3] as f64 / 255.0;
    let (out_r, out_g, out_b, out_a) = composite_blend(
        canvas[index] as f64 / 255.0,
        canvas[index + 1] as f64 / 255.0,
        canvas[index + 2] as f64 / 255.0,
        dst_a,
        color[0] as f64 / 255.0,
        color[1] as f64 / 255.0,
        color[2] as f64 / 255.0,
        (color[3] as f64 / 255.0) * src_a,
        BlendMode::Normal,
        0.0,
    );
    canvas[index] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
    canvas[index + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
    canvas[index + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
    canvas[index + 3] = (out_a.clamp(0.0, 1.0) * 255.0) as u8;
}

/// Paint the wallpaper across the canvas, expanded by `overscan` canvas px.
pub(crate) fn paint_wallpaper(
    canvas: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    wallpaper: &Wallpaper,
    overscan: f64,
    opacity: f64,
) {
    if opacity <= 0.0 {
        return;
    }
    let width = canvas_width as i64;
    let height = canvas_height as i64;
    match wallpaper {
        Wallpaper::Unsupported(_) => {}
        Wallpaper::Solid(color) => {
            for y in 0..height {
                for x in 0..width {
                    let index = ((y * width + x) * 4) as usize;
                    over(canvas, index, *color, opacity);
                }
            }
        }
        Wallpaper::Linear(gradient) => {
            // The gradient box is the layer's own border box: the stage plus
            // the blur overscan on every side.
            let box_x = -overscan;
            let box_y = -overscan;
            let box_w = canvas_width as f64 + 2.0 * overscan;
            let box_h = canvas_height as f64 + 2.0 * overscan;
            for y in 0..height {
                for x in 0..width {
                    let color = gradient.color_at(
                        x as f64 + 0.5,
                        y as f64 + 0.5,
                        box_x,
                        box_y,
                        box_w,
                        box_h,
                    );
                    let index = ((y * width + x) * 4) as usize;
                    over(canvas, index, color, opacity);
                }
            }
        }
    }
}

impl LinearGradient {
    /// sRGB-space interpolation between the stops (the legacy browser gradient
    /// ramp); the fraction is measured along the gradient line of `box`.
    fn color_at(
        &self,
        px: f64,
        py: f64,
        box_x: f64,
        box_y: f64,
        box_w: f64,
        box_h: f64,
    ) -> [u8; 4] {
        let theta = self.angle_deg.to_radians();
        let (sin, cos) = theta.sin_cos();
        // CSS: the gradient line has length |w·sinθ| + |h·cosθ|, is centred on
        // the box, and 0° points up (−y) with angles increasing clockwise.
        let length = (box_w * sin).abs() + (box_h * cos).abs();
        if self.stops.is_empty() {
            return [0, 0, 0, 0];
        }
        if length <= 1e-9 {
            return self.stops[0].color;
        }
        let centre_x = box_x + box_w / 2.0;
        let centre_y = box_y + box_h / 2.0;
        let start_x = centre_x - length / 2.0 * sin;
        let start_y = centre_y + length / 2.0 * cos;
        let along = ((px - start_x) * sin - (py - start_y) * cos) / length;
        sample_stops(&self.stops, along)
    }
}

/// The colour at fraction `t` of a stop list (already sorted by position).
fn sample_stops(stops: &[super::wallpaper::Stop], t: f64) -> [u8; 4] {
    if stops.len() == 1 || t <= stops[0].at {
        return stops[0].color;
    }
    let last = stops.len() - 1;
    if t >= stops[last].at {
        return stops[last].color;
    }
    let mut index = 0usize;
    while index + 1 < last && stops[index + 1].at < t {
        index += 1;
    }
    let a = stops[index];
    let b = stops[index + 1];
    let span = b.at - a.at;
    let f = if span > 1e-9 {
        ((t - a.at) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mix = |x: u8, y: u8| {
        (x as f64 + (y as f64 - x as f64) * f)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [
        mix(a.color[0], b.color[0]),
        mix(a.color[1], b.color[1]),
        mix(a.color[2], b.color[2]),
        mix(a.color[3], b.color[3]),
    ]
}

/// Paint the frame's `box-shadow` (`0 offset blur rgba(0,0,0,alpha)`), blurred
/// analytically from the rounded-rect signed distance.
///
/// A CSS box-shadow is the frame silhouette convolved with a Gaussian of
/// `sigma = blur / 2`. Convolving an axis-aligned rectangle is exact and
/// separable, but the authored corner radius makes the true integral awkward;
/// the distance field is used instead, which is exact along straight edges and
/// off by well under one LSB across the corner arcs — invisible under a shadow
/// that is itself 40–120 px wide.
pub(crate) fn paint_frame_shadow(
    canvas: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    clip: &FrameClip,
    shadow: &FrameShadow,
    opacity: f64,
) {
    if opacity <= 0.0 || shadow.alpha <= 0.0 {
        return;
    }
    // A zero CSS blur is a hard copy; half a pixel keeps the distance-field
    // falloff finite and the edge one LSB wide, which is what a raster gives.
    let sigma = (shadow.blur / 2.0).max(0.5);
    let rect = clip.rect();
    let shape = FrameClip::new(FrameRect {
        x: rect.x,
        y: rect.y + shadow.offset_y,
        width: rect.width,
        height: rect.height,
        radius: rect.radius,
    });
    let reach = sigma * 3.0;
    let x0 = (rect.x - reach).floor().max(0.0) as i64;
    let y0 = (rect.y - reach).floor().max(0.0) as i64;
    let x1 = (rect.x + rect.width + reach)
        .ceil()
        .min(canvas_width as f64 - 1.0) as i64;
    let y1 = (rect.y + rect.height + shadow.offset_y + reach)
        .ceil()
        .min(canvas_height as f64 - 1.0) as i64;
    if x1 < x0 || y1 < y0 {
        return;
    }
    let width = canvas_width as i64;
    let black = [0u8, 0, 0, 255];
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let distance = shape.signed_distance(px, py);
            // A CSS `box-shadow` without `inset` lives entirely *outside* the
            // border box: the frame's own rect cuts the silhouette, so the
            // footage area never gets a black wash under a semi-transparent
            // layer. This pass runs before the composite, so a naive full
            // silhouette would still show through the clip's own opacity.
            let coverage = normal_cdf(-distance / sigma) * (1.0 - clip.coverage(px, py));
            if coverage > 0.0 {
                let index = ((y * width + x) * 4) as usize;
                over(canvas, index, black, coverage * shadow.alpha * opacity);
            }
        }
    }
}

/// Standard normal CDF, via the Numerical Recipes error-function approximation
/// (|error| ≤ 1.2e-7 — four orders below one 8-bit step).
fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}

fn erf(x: f64) -> f64 {
    let z = x.abs();
    let t = 1.0 / (1.0 + 0.5 * z);
    // Numerical Recipes 13.3.8, bracketed innermost-first so the Horner fold
    // below is the whole nesting: `-1.26551223 + t·(c1 + t·(c2 + … (c8 + t·c9)))`.
    let coefficients = [
        1.00002368,
        0.37409196,
        0.09678418,
        -0.18628806,
        0.27886807,
        -1.13558493,
        1.48824426,
        -0.82884802,
        0.03682912,
    ];
    let mut nested = *coefficients.last().unwrap_or(&0.0);
    for coefficient in coefficients[..coefficients.len() - 1].iter().rev() {
        nested = coefficient + t * nested;
    }
    let polynomial = -1.26551223 + t * nested;
    let value = 1.0 - t * (-z * z + polynomial).exp();
    if x < 0.0 {
        -value
    } else {
        value
    }
}
