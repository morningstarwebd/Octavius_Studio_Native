use crate::types::*;

pub(crate) fn stamp_glyph_alpha(
    mask: &mut [f32],
    mask_w: u32,
    mask_h: u32,
    outline: &ab_glyph::OutlinedGlyph,
    px: f64,
    py: f64,
    cut_x: Option<f64>,
) {
    outline.draw(|x, y, coverage| {
        let ax = px as i64 + x as i64;
        let ay = py as i64 + y as i64;
        if ax < 0 || ax >= mask_w as i64 || ay < 0 || ay >= mask_h as i64 {
            return;
        }
        if let Some(cut) = cut_x {
            if ax as f64 >= cut {
                return;
            }
        }
        let c = coverage.clamp(0.0, 1.0);
        let i = (ay as u32 * mask_w + ax as u32) as usize;
        if i < mask.len() && mask[i] < c {
            // Union semantics: overlapping contours never exceed full alpha.
            mask[i] = c;
        }
    });
}

/// One horizontal box-blur pass over a single-channel FLOAT mask with clamped
/// edges. O(n) via a running sum x cost is independent of the radius, so large
/// glow radii stay cheap. Float accumulators are essential: an integer mask
/// truncates a thin-glyph line to zero inside a large window (the mass must be
/// preserved like CSS's float convolution).
pub(crate) fn box_blur_h_f32(src: &[f32], dst: &mut [f32], w: u32, h: u32, r: u32) {
    let r = r as i64;
    let count = (2 * r + 1) as f32;
    for y in 0..h as i64 {
        let row = (y * w as i64) as usize;
        let mut sum: f32 = 0.0;
        for dx in -r..=r {
            let cx = dx.clamp(0, w as i64 - 1);
            sum += src[row + cx as usize];
        }
        for x in 0..w as i64 {
            dst[row + x as usize] = sum / count;
            let out_x = (x - r).clamp(0, w as i64 - 1);
            let in_x = (x + r + 1).clamp(0, w as i64 - 1);
            sum += src[row + in_x as usize] - src[row + out_x as usize];
        }
    }
}

/// Vertical counterpart of [`box_blur_h_f32`].
pub(crate) fn box_blur_v_f32(src: &[f32], dst: &mut [f32], w: u32, h: u32, r: u32) {
    let r = r as i64;
    let count = (2 * r + 1) as f32;
    for x in 0..w as i64 {
        let mut sum: f32 = 0.0;
        for dy in -r..=r {
            let cy = dy.clamp(0, h as i64 - 1);
            sum += src[(cy * w as i64 + x) as usize];
        }
        for y in 0..h as i64 {
            dst[(y * w as i64 + x) as usize] = sum / count;
            let out_y = (y - r).clamp(0, h as i64 - 1);
            let in_y = (y + r + 1).clamp(0, h as i64 - 1);
            sum += src[(in_y * w as i64 + x) as usize] - src[(out_y * w as i64 + x) as usize];
        }
    }
}

/// Box widths for a 3-pass box blur approximating a gaussian of `sigma`
/// (standard Ivan Kutskir construction). Widths are odd.
pub(crate) fn boxes_for_gauss(sigma: f64) -> [u32; 3] {
    let n = 3.0f64;
    let w_ideal = (12.0 * sigma * sigma / n + 1.0).sqrt();
    let mut wl = w_ideal.floor();
    if wl % 2.0 == 0.0 {
        wl -= 1.0;
    }
    if wl < 1.0 {
        wl = 1.0;
    }
    let wu = wl + 2.0;
    let m_ideal = (12.0 * sigma * sigma - n * wl * wl - 4.0 * n * wl - 3.0 * n) / (-4.0 * wl - 4.0);
    let m = m_ideal.round().clamp(0.0, n);
    let mut out = [0u32; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = (if (i as f64) < m { wl } else { wu }) as u32;
    }
    out
}

/// Approximate a gaussian blur of `sigma` on a single-channel alpha mask using
/// three box passes (central limit theorem). The mask holds 0..=1 coverage
/// (f32) so thin strokes keep their integrated energy exactly like CSS's
/// float convolution. In place.
pub(crate) fn blur_alpha_mask_f32(mask: &mut Vec<f32>, w: u32, h: u32, sigma: f64) {
    if sigma <= 0.0 || mask.is_empty() {
        return;
    }
    let boxes = boxes_for_gauss(sigma);
    let mut tmp: Vec<f32> = vec![0.0; mask.len()];
    for bw in boxes {
        let r = bw.saturating_sub(1) / 2;
        if r == 0 {
            continue;
        }
        box_blur_h_f32(mask, &mut tmp, w, h, r);
        box_blur_v_f32(&tmp, mask, w, h, r);
    }
}

/// Composite a blurred, colorized alpha mask onto the RGBA canvas
/// (straight-alpha source-over), honoring the reveal-wipe cut.
///
/// The `+0.5` dither breaks the u8 quantization alignment: a uniform low-
/// alpha region would otherwise quantize EVERY pixel to the same nearest
/// level, producing visible 8-bit contour bands on large soft glows/shadows
/// (banding). A spatially-varying ±0.5 offset spreads the quantization error
/// across neighboring pixels — perceived smoothness matches Chrome's
/// dithered shadow compositing at zero memory cost.
pub fn composite_colorized_mask(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    mask: &[f32],
    mask_w: u32,
    mask_h: u32,
    ox: u32,
    oy: u32,
    color: [u8; 4],
    alpha: f64,
    reveal_cut_x: Option<f64>,
) {
    composite_colorized_mask_at(
        canvas,
        canvas_w,
        canvas_h,
        mask,
        mask_w,
        mask_h,
        ox as i64,
        oy as i64,
        color,
        alpha,
        reveal_cut_x,
    );
}

/// [`composite_colorized_mask`] with a SIGNED destination offset x glyph
/// text-shadows offset by negative x/y must not wrap or clip at the region
/// origin. Pixels landing outside the canvas are skipped.
pub(crate) fn composite_colorized_mask_at(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    mask: &[f32],
    mask_w: u32,
    mask_h: u32,
    ox: i64,
    oy: i64,
    color: [u8; 4],
    alpha: f64,
    reveal_cut_x: Option<f64>,
) {
    if alpha <= 0.0 {
        return;
    }
    // Ordered (Bayer 4x4) dither matrix, range -0.5..0.5 applied to the
    // final 0..255 rounding.
    const BAYER: [f64; 16] = [
        -0.375, 0.125, -0.25, 0.25, 0.125, -0.125, 0.375, -0.25, -0.25, 0.375, -0.125, 0.125, 0.25,
        -0.25, 0.125, -0.375,
    ];
    for my in 0..mask_h {
        let cy = oy + my as i64;
        if cy < 0 {
            continue;
        }
        if cy >= canvas_h as i64 {
            break;
        }
        for mx in 0..mask_w {
            let cx = ox + mx as i64;
            if cx < 0 {
                continue;
            }
            if cx >= canvas_w as i64 {
                break;
            }
            if let Some(cut) = reveal_cut_x {
                if cx as f64 >= cut {
                    continue;
                }
            }
            let m = mask[(my * mask_w + mx) as usize] as f64;
            let src_a = m * alpha;
            if src_a <= 0.0 {
                continue;
            }
            let idx = ((cy * canvas_w as i64 + cx) * 4) as usize;
            if idx + 3 >= canvas.len() {
                continue;
            }
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            let dither = BAYER[(((cy & 3) << 2) | (cx & 3)) as usize];
            let d = 1.0 - src_a;
            let write = |c: f64, old: u8| -> u8 {
                // `c` and `old` are byte-scale (0..255), so the premultiplied
                // composite is already in byte space — no final *255 (that
                // saturated every glow/shadow pixel over opaque destinations
                // to the full layer color regardless of alpha).
                let v = (c * src_a + old as f64 * dst_a * d) / out_a + dither;
                v.round().clamp(0.0, 255.0) as u8
            };
            canvas[idx] = write(color[0] as f64, canvas[idx]);
            canvas[idx + 1] = write(color[1] as f64, canvas[idx + 1]);
            canvas[idx + 2] = write(color[2] as f64, canvas[idx + 2]);
            canvas[idx + 3] = (out_a * 255.0 + dither).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Linear interpolation between two RGBA colors.
pub(crate) fn lerp_color(a: [u8; 4], b: [u8; 4], t: f64) -> [u8; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        (a[0] as f64 + (b[0] as f64 - a[0] as f64) * t) as u8,
        (a[1] as f64 + (b[1] as f64 - a[1] as f64) * t) as u8,
        (a[2] as f64 + (b[2] as f64 - a[2] as f64) * t) as u8,
        (a[3] as f64 + (b[3] as f64 - a[3] as f64) * t) as u8,
    ]
}

/// Compute the gradient color for a point inside the text block box.
pub(crate) fn gradient_color_at(
    gradient: &TextGradient,
    x: f64,
    y: f64,
    bbox: (f64, f64, f64, f64),
) -> [u8; 4] {
    if gradient.stops.is_empty() {
        return [255, 255, 255, 255];
    }
    let (x0, y0, x1, y1) = bbox;
    let span_x = (x1 - x0).max(1.0);
    let span_y = (y1 - y0).max(1.0);

    let t = match gradient.kind.as_str() {
        "radial" => {
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            let r = ((x1 - x0).max(y1 - y0)).max(1.0) * 0.5;
            ((x - cx).hypot(y - cy) / r).clamp(0.0, 1.0)
        }
        _ => {
            // Linear: project point onto the gradient axis, matching the CSS
            // `linear-gradient(<angle>)` convention. In CSS 0deg points to the
            // top, 90deg to the right, 180deg to the bottom. In our screen
            // coordinates (+y is down) that direction vector is
            // (sin θ, -cos θ). The gradient is anchored at the bbox CENTRE, with
            // the 0% stop at the corner opposite the direction, so t = 0.5 +
            // proj/span. (The old code used (cos, sin) from the top-left corner,
            // which rendered 90deg as vertical instead of horizontal.)
            let rad = gradient.angle.to_radians();
            let (dx, dy) = (rad.sin(), -rad.cos());
            let cx = (x0 + x1) * 0.5;
            let cy = (y0 + y1) * 0.5;
            let proj = (x - cx) * dx + (y - cy) * dy;
            let span = span_x * dx.abs() + span_y * dy.abs();
            if span > 0.0 {
                (0.5 + proj / span).clamp(0.0, 1.0)
            } else {
                0.5
            }
        }
    };

    let stops = &gradient.stops;
    if stops.len() == 1 {
        return stops[0].1;
    }
    // Find the two bounding stops and interpolate.
    let idx = stops
        .iter()
        .position(|(p, _)| *p >= t)
        .unwrap_or(stops.len() - 1)
        .max(1);
    let (p0, c0) = stops[idx - 1];
    let (p1, c1) = stops[idx];
    let span = (p1 - p0).max(1e-6);
    lerp_color(c0, c1, ((t - p0) / span).clamp(0.0, 1.0))
}

pub(crate) fn stamp_dilated(
    mask: &mut [f32],
    mask_w: u32,
    mask_h: u32,
    placed: &[(ab_glyph::OutlinedGlyph, f64, f64)],
    rx0: f64,
    ry0: f64,
    r: f64,
    reveal_cut_x: Option<f64>,
) {
    const DIRS: u32 = 32;
    for k in 0..DIRS {
        let a = std::f64::consts::TAU * k as f64 / DIRS as f64;
        let (dx, dy) = (a.cos() * r, a.sin() * r);
        for (outline, sx, sy) in placed {
            stamp_glyph_alpha(
                mask,
                mask_w,
                mask_h,
                outline,
                sx - rx0 + dx,
                sy - ry0 + dy,
                reveal_cut_x.map(|c| c - rx0),
            );
        }
    }
}

/// Public canonical block bounds for a word, mirroring the renderer's own
/// rasterization region (including folded static transforms, rotation over-
/// extent and blur). Used by the render-graph builder to size the GPU raster
/// texture so no effect pixel is clipped.

/// Source-over composite of a solid color at `(px, py)` with alpha `src_a`.
pub(crate) fn composite_src_over(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    px: i64,
    py: i64,
    color: [u8; 4],
    src_a: f64,
) {
    if px < 0 || px >= canvas_w as i64 || py < 0 || py >= canvas_h as i64 {
        return;
    }
    let idx = ((py as u32 * canvas_w + px as u32) * 4) as usize;
    if idx + 3 >= canvas.len() {
        return;
    }
    let dst_a = canvas[idx + 3] as f64 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);
    if out_a > 0.0 {
        canvas[idx] =
            ((color[0] as f64 * src_a + canvas[idx] as f64 * dst_a * (1.0 - src_a)) / out_a) as u8;
        canvas[idx + 1] = ((color[1] as f64 * src_a
            + canvas[idx + 1] as f64 * dst_a * (1.0 - src_a))
            / out_a) as u8;
        canvas[idx + 2] = ((color[2] as f64 * src_a
            + canvas[idx + 2] as f64 * dst_a * (1.0 - src_a))
            / out_a) as u8;
        canvas[idx + 3] = (out_a * 255.0) as u8;
    }
}
