//! Scanline / coverage rasterisers for the screen-recording overlay.
//!
//! There is no polygon rasteriser anywhere in the renderer (grep of
//! `timeline`, `effects`, `vendor`), so this module provides the three the
//! cursor needs: an anti-aliased even-odd polygon fill, an anti-aliased thick
//! polyline stroke (the SVG `stroke`/`strokeLinejoin` the preview draws) and
//! anti-aliased discs / rings (the `dot` cursor and the click effects). Every
//! one writes straight-alpha sRGB into a caller-supplied RGBA buffer and only
//! touches pixels inside its own bounding box, so a no-op overlay never
//! disturbs the rest of the canvas.
//!
//! The preview draws each cursor `<path>` with the default SVG `fill-rule`,
//! which for these simple, non-self-intersecting polygons is identical to the
//! even-odd test used here; multi-rectangle styles (open/closed hand) are a
//! list of separate polygons filled one at a time, exactly as the DOM nests one
//! `<path>` per sub-shape.

/// Anti-aliasing grid per axis (3×3 = nine coverage samples per pixel).
const SUBSAMPLES: u32 = 3;

/// Parse an `#RRGGBB` / `#RGB` colour (case-insensitive) into 0..255 channels.
/// Only a bare hex value parses — the wallpaper field's `color:#...` form is
/// deliberately NOT accepted here so `resolve_wallpaper_background` stays
/// faithful to the preview, which paints nothing for that form.
pub(crate) fn parse_hex_color(value: &str) -> Option<[f64; 3]> {
    let hex = value.trim().strip_prefix('#')?;
    let expand = |c: u8| (c as u32 * 0x11) as f64;
    let byte = |chars: &[u8]| -> Option<f64> {
        let hi = (chars[0] as char).to_digit(16)?;
        let lo = (chars[1] as char).to_digit(16)?;
        Some(f64::from(hi * 16 + lo))
    };
    let bytes = hex.as_bytes();
    let rgb = match bytes.len() {
        3 => [expand(bytes[0]), expand(bytes[1]), expand(bytes[2])],
        6 => [
            byte(&bytes[0..2])?,
            byte(&bytes[2..4])?,
            byte(&bytes[4..6])?,
        ],
        _ => return None,
    };
    Some(rgb)
}

/// Straight-alpha source-over of one premultiplied-by-`alpha` sRGB colour into
/// `canvas` at `index` (a multiple of 4). `color` channels are 0..255.
#[inline]
fn blend_pixel(canvas: &mut [u8], index: usize, color: [f64; 3], alpha: f64) {
    if alpha <= 0.0 {
        return;
    }
    let src_a = alpha.clamp(0.0, 1.0);
    let dst = &mut canvas[index..index + 4];
    let dst_a = f64::from(dst[3]) / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a <= 0.0 {
        return;
    }
    let mix = |src: f64, dst_byte: u8| {
        let dst_c = f64::from(dst_byte) / 255.0;
        (src / 255.0 * src_a + dst_c * dst_a * (1.0 - src_a)) / out_a
    };
    dst[0] = (mix(color[0], dst[0]).clamp(0.0, 1.0) * 255.0) as u8;
    dst[1] = (mix(color[1], dst[1]).clamp(0.0, 1.0) * 255.0) as u8;
    dst[2] = (mix(color[2], dst[2]).clamp(0.0, 1.0) * 255.0) as u8;
    dst[3] = (out_a.clamp(0.0, 1.0) * 255.0) as u8;
}

/// Even-odd point-in-polygon test. `points` are `[x, y]` in canvas space.
fn point_in_polygon(px: f64, py: f64, points: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let count = points.len();
    if count < 3 {
        return false;
    }
    let mut j = count - 1;
    for i in 0..count {
        let [xi, yi] = points[i];
        let [xj, yj] = points[j];
        if (yi > py) != (yj > py) {
            let denom = yj - yi;
            if denom.abs() > f64::EPSILON {
                let x_cross = (xj - xi) * (py - yi) / denom + xi;
                if px < x_cross {
                    inside = !inside;
                }
            }
        }
        j = i;
    }
    inside
}

/// Squared distance from `(px, py)` to segment `a`→`b`.
fn distance_sq_to_segment(px: f64, py: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let vx = b[0] - a[0];
    let vy = b[1] - a[1];
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq <= f64::EPSILON {
        0.0
    } else {
        (((px - a[0]) * vx + (py - a[1]) * vy) / len_sq).clamp(0.0, 1.0)
    };
    let cx = a[0] + t * vx;
    let cy = a[1] + t * vy;
    (px - cx) * (px - cx) + (py - cy) * (py - cy)
}

/// Clamp a floating bounding box to integer canvas pixels.
fn clamp_bounds(
    min_x: f64,
    min_y: f64,
    max_x: f64,
    max_y: f64,
    width: u32,
    height: u32,
) -> Option<(i64, i64, i64, i64)> {
    let left = min_x.floor().max(0.0) as i64;
    let top = min_y.floor().max(0.0) as i64;
    let right = max_x.ceil().min(f64::from(width)) as i64;
    let bottom = max_y.ceil().min(f64::from(height)) as i64;
    if right <= left || bottom <= top {
        return None;
    }
    Some((left, top, right, bottom))
}

/// Fill the bounding box, computing per-pixel coverage by supersampling `pred`.
fn fill_region<F>(
    canvas: &mut [u8],
    width: u32,
    _height: u32,
    bounds: (i64, i64, i64, i64),
    color: [f64; 3],
    alpha: f64,
    pred: F,
) where
    F: Fn(f64, f64) -> bool,
{
    let (left, top, right, bottom) = bounds;
    let step = 1.0 / f64::from(SUBSAMPLES);
    let inv_area = 1.0 / f64::from(SUBSAMPLES * SUBSAMPLES);
    for py in top..bottom {
        for px in left..right {
            let mut hits = 0u32;
            for sy in 0..SUBSAMPLES {
                for sx in 0..SUBSAMPLES {
                    let sample_x = px as f64 + (f64::from(sx) + 0.5) * step;
                    let sample_y = py as f64 + (f64::from(sy) + 0.5) * step;
                    if pred(sample_x, sample_y) {
                        hits += 1;
                    }
                }
            }
            if hits == 0 {
                continue;
            }
            let coverage = f64::from(hits) * inv_area;
            let index = ((py as u32 * width + px as u32) * 4) as usize;
            if index + 3 < canvas.len() {
                blend_pixel(canvas, index, color, coverage * alpha);
            }
        }
    }
}

/// Anti-aliased even-odd polygon fill.
pub(crate) fn fill_polygon(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    points: &[[f64; 2]],
    color: [f64; 3],
    alpha: f64,
) {
    if points.len() < 3 || alpha <= 0.0 {
        return;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in points {
        min_x = min_x.min(point[0]);
        max_x = max_x.max(point[0]);
        min_y = min_y.min(point[1]);
        max_y = max_y.max(point[1]);
    }
    let Some(bounds) = clamp_bounds(min_x, min_y, max_x, max_y, width, height) else {
        return;
    };
    fill_region(canvas, width, height, bounds, color, alpha, |sx, sy| {
        point_in_polygon(sx, sy, points)
    });
}

/// Anti-aliased polyline stroke of `half` width, closing the loop when asked
/// (matching `strokeLinejoin="round"` with a distance-to-segment coverage).
#[allow(clippy::too_many_arguments)]
pub(crate) fn stroke_polyline(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    points: &[[f64; 2]],
    closed: bool,
    stroke_width: f64,
    color: [f64; 3],
    alpha: f64,
) {
    let segment_count = points.len();
    if segment_count < 2 || stroke_width <= 0.0 || alpha <= 0.0 {
        return;
    }
    let half = stroke_width / 2.0 + 0.5;
    let half_sq = half * half;
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for point in points {
        min_x = min_x.min(point[0]);
        max_x = max_x.max(point[0]);
        min_y = min_y.min(point[1]);
        max_y = max_y.max(point[1]);
    }
    let Some((left, top, right, bottom)) = clamp_bounds(
        min_x - half,
        min_y - half,
        max_x + half,
        max_y + half,
        width,
        height,
    ) else {
        return;
    };
    let edges: Vec<([f64; 2], [f64; 2])> = if closed {
        (0..segment_count)
            .map(|i| (points[i], points[(i + 1) % segment_count]))
            .collect()
    } else {
        (0..segment_count - 1)
            .map(|i| (points[i], points[i + 1]))
            .collect()
    };
    fill_region(
        canvas,
        width,
        height,
        (left, top, right, bottom),
        color,
        alpha,
        |sx, sy| {
            edges
                .iter()
                .any(|(a, b)| distance_sq_to_segment(sx, sy, *a, *b) <= half_sq)
        },
    );
}

/// Anti-aliased filled disc centred at `(cx, cy)` with radius `radius`.
pub(crate) fn fill_disc(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    color: [f64; 3],
    alpha: f64,
) {
    if radius <= 0.0 || alpha <= 0.0 {
        return;
    }
    let radius_sq = radius * radius;
    let Some(bounds) = clamp_bounds(
        cx - radius,
        cy - radius,
        cx + radius,
        cy + radius,
        width,
        height,
    ) else {
        return;
    };
    fill_region(canvas, width, height, bounds, color, alpha, |sx, sy| {
        let dx = sx - cx;
        let dy = sy - cy;
        dx * dx + dy * dy <= radius_sq
    });
}

/// Anti-aliased ring centred at `(cx, cy)`, mid radius `radius`, band `thickness`.
pub(crate) fn stroke_ring(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    cx: f64,
    cy: f64,
    radius: f64,
    thickness: f64,
    color: [f64; 3],
    alpha: f64,
) {
    if radius <= 0.0 || thickness <= 0.0 || alpha <= 0.0 {
        return;
    }
    let half = thickness / 2.0 + 0.5;
    let outer = radius + half;
    let Some(bounds) = clamp_bounds(
        cx - outer,
        cy - outer,
        cx + outer,
        cy + outer,
        width,
        height,
    ) else {
        return;
    };
    fill_region(canvas, width, height, bounds, color, alpha, |sx, sy| {
        let dx = sx - cx;
        let dy = sy - cy;
        ((dx * dx + dy * dy).sqrt() - radius).abs() <= half
    });
}
