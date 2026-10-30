//! The appearance frame's backdrop: the wallpaper (with its blur overscan) and
//! the frame shadow, painted straight into an RGBA canvas.
//!
//! DOM order decides everything here. In
//! `player/items/screen-recording-layer.tsx` the layer is
//!
//! 1. the wallpaper element (`AbsoluteFill`, `inset: -overscanPx`, the authored
//!    `background`, `filter: blur(blurPx)`), then
//! 2. the frame div (`left/top = frame.x/y`, `borderRadius`, `boxShadow`,
//!    `overflow: hidden`) — whose own shadow is painted behind its content, then
//! 3. the camera-zoomed footage, then 4. the cursor.
//!
//! So both of these go onto the canvas BEFORE the media composite writes the
//! footage, which is what `super::prepare` arranges. The wallpaper is *not*
//! clipped to the frame — it is the stage-wide backdrop the padded frame sits on
//! — and neither is the shadow: an outset `box-shadow` is drawn behind the
//! element's box and survives that element's own `overflow: hidden`.
//!
//! Blur of a flat fill is a no-op except at the element's edges, and the element
//! is inset by `overscanPx = ceil(2 * blurPx)` — at least 4σ on every side — so
//! those edges sit far outside the canvas: for the two classes this port paints
//! (solid, linear gradient) the convolution is provably invisible and is
//! skipped. What the blur *does* change is the gradient box, which grows by the
//! overscan; that shift is mirrored here. An `url()` / image backdrop would need
//! the real convolution and has no sampler yet (see `super::css_backdrop`).

use crate::composite_blend;
use crate::types::BlendMode;

use super::css_backdrop::{Backdrop, GradientStop, LinearGradient, Stop};
use super::rounded_clip::FrameClip;

/// `backgroundBlendMode` is `normal` in the preview, so plain source-over is the
/// right composite here; `composite_blend` divides by the output alpha, which is
/// what the DOM's own compositing does.
fn over(canvas: &mut [u8], index: usize, src: [u8; 4]) {
    if src[3] == 0 {
        return;
    }
    let Some(dst) = canvas.get(index..index + 4) else {
        return;
    };
    let (r, g, b, a) = composite_blend(
        f64::from(dst[0]) / 255.0,
        f64::from(dst[1]) / 255.0,
        f64::from(dst[2]) / 255.0,
        f64::from(dst[3]) / 255.0,
        f64::from(src[0]) / 255.0,
        f64::from(src[1]) / 255.0,
        f64::from(src[2]) / 255.0,
        f64::from(src[3]) / 255.0,
        BlendMode::Normal,
        0.0,
    );
    let Some(slot) = canvas.get_mut(index..index + 4) else {
        return;
    };
    slot[0] = (r.clamp(0.0, 1.0) * 255.0) as u8;
    slot[1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
    slot[2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
    slot[3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
}

fn to_byte(value: f64) -> u8 {
    value.clamp(0.0, 255.0).round() as u8
}

/// Paint the resolved backdrop across the whole canvas (the wallpaper element
/// covers the stage plus its overscan), multiplied by the layer's own `opacity`.
pub(crate) fn paint_wallpaper(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    backdrop: &Backdrop,
    overscan: f64,
    opacity: f64,
) {
    if !(opacity.is_finite() && opacity > 0.0) || width == 0 || height == 0 {
        return;
    }
    match backdrop {
        // The preview renders nothing for an unrasterisable value, so neither
        // does this — the canvas keeps whatever the layers below put on it.
        Backdrop::Unsupported(_) => {}
        Backdrop::Solid(stop) => {
            let color = [
                to_byte(stop.rgb[0]),
                to_byte(stop.rgb[1]),
                to_byte(stop.rgb[2]),
                to_byte(stop.a * 255.0 * opacity),
            ];
            for index in (0..canvas.len()).step_by(4) {
                over(canvas, index, color);
            }
        }
        Backdrop::Linear(gradient) => {
            paint_gradient(canvas, width, height, gradient, overscan, opacity);
        }
    }
}

/// The linear gradient over the wallpaper element's padding box, which is the
/// stage grown by the blur overscan on every side (`inset: -overscanPx`).
fn paint_gradient(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    gradient: &LinearGradient,
    overscan: f64,
    opacity: f64,
) {
    if gradient.stops.len() < 2 {
        return;
    }
    let overscan = if overscan.is_finite() {
        overscan.max(0.0)
    } else {
        0.0
    };
    let box_left = -overscan;
    let box_top = -overscan;
    let box_width = f64::from(width) + 2.0 * overscan;
    let box_height = f64::from(height) + 2.0 * overscan;
    if !(box_width > 0.0 && box_height > 0.0) {
        return;
    }
    let angle = gradient
        .direction
        .angle_deg(box_width, box_height)
        .to_radians();
    let (sin_a, cos_a) = angle.sin_cos();
    // CSS gradient line: direction `(sin θ, -cos θ)` in a y-down box (0deg
    // points up), length `|w·sin θ| + |h·cos θ|`, centred on the box.
    let length = (box_width * sin_a).abs() + (box_height * cos_a).abs();
    if !(length > 1e-9) {
        return;
    }
    let centre_x = box_left + box_width / 2.0;
    let centre_y = box_top + box_height / 2.0;
    let start_x = centre_x - sin_a * length / 2.0;
    let start_y = centre_y + cos_a * length / 2.0;
    let inv = 1.0 / (length * length);
    for y in 0..height {
        for x in 0..width {
            let dx = f64::from(x) + 0.5 - start_x;
            let dy = f64::from(y) + 0.5 - start_y;
            let along = (dx * sin_a - dy * cos_a) * inv;
            let color = sample_stops(&gradient.stops, along, opacity);
            over(canvas, ((y * width + x) * 4) as usize, color);
        }
    }
}

/// The stop ramp at `t` along the gradient line. CSS interpolates in `sRGB`
/// channels (non-premultiplied) by default, so a stop's alpha multiplies the
/// result instead of darkening the colour toward transparent.
fn sample_stops(stops: &[GradientStop], t: f64, opacity: f64) -> [u8; 4] {
    let first = stops[0];
    let last = stops[stops.len() - 1];
    let picked = if t <= first.position {
        first.color
    } else if t >= last.position {
        last.color
    } else {
        let upper = stops
            .iter()
            .position(|stop| stop.position >= t)
            .unwrap_or(stops.len() - 1);
        let below = stops[upper - 1];
        let above = stops[upper];
        let span = above.position - below.position;
        let f = if span > 1e-9 {
            (t - below.position) / span
        } else {
            0.0
        };
        let mix = |a: f64, b: f64| a + (b - a) * f;
        Stop {
            rgb: [
                mix(below.color.rgb[0], above.color.rgb[0]),
                mix(below.color.rgb[1], above.color.rgb[1]),
                mix(below.color.rgb[2], above.color.rgb[2]),
            ],
            a: mix(below.color.a, above.color.a),
        }
    };
    [
        to_byte(picked.rgb[0]),
        to_byte(picked.rgb[1]),
        to_byte(picked.rgb[2]),
        to_byte(picked.a * 255.0 * opacity),
    ]
}

/// The frame's `box-shadow`, painted before the footage.
///
/// `0 <offset>px <blur>px rgba(0, 0, 0, alpha)` is one blurred copy of the
/// frame's border box pushed down by `offset_y`. A box-shadow's Gaussian has
/// σ = blur / 2, so a pixel's coverage is the normal CDF of its signed distance
/// to the rounded rect — exact for the straight edges and the quarter-circle
/// corners, which is what the browser's own filter computes. The band is
/// truncated at 3σ, like every real implementation, so the pass is O(band).
///
/// `offset_y` / `blur` are already in canvas px (`super::prepare` scales the
/// authored stage px by the clip's raster factor).
pub(crate) fn paint_frame_shadow(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    frame: &FrameClip,
    offset_y: f64,
    blur: f64,
    alpha: f64,
) {
    if !(alpha.is_finite() && alpha > 0.0) || width == 0 || height == 0 {
        return;
    }
    let sigma = if blur.is_finite() {
        (blur / 2.0).max(0.5)
    } else {
        0.5
    };
    let offset = if offset_y.is_finite() { offset_y } else { 0.0 };
    let [left, top, right, bottom] = frame.rect();
    let reach = 3.0 * sigma;
    let x0 = (left - reach).max(0.0) as u32;
    let x1 = (right + reach).ceil().min(f64::from(width)) as u32;
    let y0 = (top - reach + offset).max(0.0) as u32;
    let y1 = (bottom + reach + offset).ceil().min(f64::from(height)) as u32;
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let shape = FrameClip::new(
        left,
        top + offset,
        right - left,
        bottom - top,
        frame.radius(),
    )
    .unwrap_or_else(|| FrameClip::full_canvas(width, height));
    for y in y0..y1 {
        for x in x0..x1 {
            let coverage = shadow_alpha(
                shape.signed_distance(f64::from(x) + 0.5, f64::from(y) + 0.5),
                sigma,
            );
            if coverage <= 0.0 {
                continue;
            }
            let src = [0u8, 0, 0, to_byte(coverage * alpha * 255.0)];
            over(canvas, ((y * width + x) * 4) as usize, src);
        }
    }
}

/// `Φ(-d / σ)`: the blurred edge's coverage at signed distance `d`.
fn shadow_alpha(signed_distance: f64, sigma: f64) -> f64 {
    if !(sigma > 0.0) || !signed_distance.is_finite() {
        return if signed_distance <= 0.0 { 1.0 } else { 0.0 };
    }
    normal_cdf(-signed_distance / sigma)
}

fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}

/// Abramowitz & Stegun 7.1.26 (|ε| ≤ 1.5e-7), the same approximation the
/// text-shadow blur in this crate uses.
fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let poly = t
        * (0.254829592
            + t * (-0.284496736
                + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    sign * (1.0 - poly * (-x * x).exp())
}
