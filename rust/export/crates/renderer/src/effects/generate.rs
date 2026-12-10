use crate::*;

/// Ellipse (`vendor::adopted::ellipse`): center % → px.
#[allow(clippy::too_many_arguments)]
pub fn apply_ellipse(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    cx_pct: f32,
    cy_pct: f32,
    width_px: f32,
    height_px: f32,
    thickness_px: f32,
    softness_pct: f32,
    inside_255: [f32; 3],
    outside_255: [f32; 3],
    composite: bool,
) {
    vendor::adopted::ellipse(
        pixels,
        width,
        height,
        cx_pct / 100.0 * width as f32,
        cy_pct / 100.0 * height as f32,
        width_px,
        height_px,
        thickness_px,
        softness_pct,
        inside_255,
        outside_255,
        composite,
    );
}

/// Checkerboard (`vendor::adopted::checkerboard`): anchor % → px, square
/// forces height = width.
#[allow(clippy::too_many_arguments)]
pub fn apply_checkerboard(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    anchor_x_pct: f32,
    anchor_y_pct: f32,
    cell_w_px: f32,
    cell_h_px: f32,
    square: bool,
    feather_px: f32,
    color_255: [f32; 3],
    opacity_pct: f32,
    mode: f32,
) {
    // Donor anchor default is (0,0) px (`vfx.rs:68`).
    vendor::adopted::checkerboard(
        pixels,
        width,
        height,
        anchor_x_pct / 100.0 * width as f32,
        anchor_y_pct / 100.0 * height as f32,
        cell_w_px,
        if square { cell_w_px } else { cell_h_px },
        feather_px,
        color_255,
        opacity_pct,
        mode.clamp(0.0, 5.0) as u32,
    );
}

/// Cell Pattern (`vendor::adopted::cell_pattern`).
#[allow(clippy::too_many_arguments)]
pub fn apply_cell_pattern(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    pattern: f32,
    invert: bool,
    contrast_pct: f32,
    overflow: f32,
    disperse: f32,
    size_px: f32,
    offset_x_px: f32,
    offset_y_px: f32,
    evolution_deg: f32,
    seed: f32,
) {
    vendor::adopted::cell_pattern(
        pixels,
        width,
        height,
        pattern.clamp(0.0, 7.0) as u32,
        invert,
        contrast_pct,
        overflow.clamp(0.0, 2.0) as u32,
        disperse,
        size_px,
        offset_x_px,
        offset_y_px,
        evolution_deg,
        seed.max(0.0) as u64,
    );
}

/// Paint Bucket (`vendor::adopted::paint_bucket`): fill point % → px, 0.5px
/// feather blur through the host Gaussian (radius rounds to 1).
#[allow(clippy::too_many_arguments)]
pub fn apply_paint_bucket(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    point_x_pct: f32,
    point_y_pct: f32,
    selector: f32,
    tolerance_255: f32,
    invert_fill: bool,
    color_255: [f32; 3],
    opacity_pct: f32,
    mode: f32,
) {
    vendor::adopted::paint_bucket(
        pixels,
        width,
        height,
        point_x_pct / 100.0 * width as f32,
        point_y_pct / 100.0 * height as f32,
        selector.clamp(0.0, 3.0) as u32,
        tolerance_255,
        invert_fill,
        color_255,
        opacity_pct,
        mode.clamp(0.0, 4.0) as u32,
        |a, w, h, r| blur_alpha_plane(a, w, h, r),
    );
}

/// Gradient (`vendor::generate`): linear / radial / reflected / diamond
/// ramp with midpoint and scatter, generated over the frame.
#[allow(clippy::too_many_arguments)]
pub fn apply_gradient(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    start_x_pct: f32,
    start_y_pct: f32,
    start_255: [f32; 3],
    end_x_pct: f32,
    end_y_pct: f32,
    end_255: [f32; 3],
    shape: f32,
    scatter_pct: f32,
    mid_pct: f32,
    blend_pct: f32,
) {
    use vendor::generate::{gradient_color, gradient_scatter, gradient_shaped_t, gradient_t};
    if width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as f32, height as f32);
    let (sx, sy) = (start_x_pct / 100.0 * w, start_y_pct / 100.0 * h);
    let (ex, ey) = (end_x_pct / 100.0 * w, end_y_pct / 100.0 * h);
    let sc = [
        start_255[0] / 255.0,
        start_255[1] / 255.0,
        start_255[2] / 255.0,
        1.0,
    ];
    let ec = [
        end_255[0] / 255.0,
        end_255[1] / 255.0,
        end_255[2] / 255.0,
        1.0,
    ];
    let shape = shape as u32;
    let scatter = (scatter_pct / 100.0).clamp(0.0, 1.0);
    let mid = (mid_pct / 100.0).clamp(0.01, 0.99);
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0);
    let (vx, vy) = (ex - sx, ey - sy);
    let l2 = (vx * vx + vy * vy).max(1e-6);
    let l = l2.sqrt();
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    for y in 0..height as usize {
        for x in 0..width as usize {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (px - sx, py - sy);
            let along = (dx * vx + dy * vy) / l2;
            let across = (-dx * vy + dy * vx) / l2;
            let r = dx.hypot(dy);
            let mut t = gradient_t(shape, along, across, r, l);
            t += gradient_scatter(x, y, scatter);
            let t = gradient_shaped_t(t, mid);
            let g = gradient_color(sc, ec, t);
            let oi = (y * width as usize + x) * 4;
            for k in 0..4 {
                src[oi + k] = g[k] + (src[oi + k] - g[k]) * blend;
            }
        }
    }
    store_linear_premult(pixels, &src);
}

/// Four-Color Gradient (`vendor::generate`): inverse-distance blend of
/// four corner colours, filled over the image at opacity.
pub fn apply_four_color_gradient(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    c1_255: [f32; 3],
    c2_255: [f32; 3],
    c3_255: [f32; 3],
    c4_255: [f32; 3],
    blend: f32,
    opacity_pct: f32,
) {
    use vendor::generate::four_color_mix;
    if width == 0 || height == 0 {
        return;
    }
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    let blend_exp = 1.0 + blend / 100.0;
    let norm = |c: [f32; 3]| [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, 1.0];
    let cs = [norm(c1_255), norm(c2_255), norm(c3_255), norm(c4_255)];
    let (w, h) = (width as f32, height as f32);
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    for y in 0..height as usize {
        for x in 0..width as usize {
            let c = four_color_mix(cs, x as f32 + 0.5, y as f32 + 0.5, w, h, blend_exp);
            let oi = (y * width as usize + x) * 4;
            for k in 0..3 {
                src[oi + k] = c[k] * op + src[oi + k] * (1.0 - op);
            }
            src[oi + 3] = op + src[oi + 3] * (1.0 - op);
        }
    }
    store_linear_premult(pixels, &src);
}

/// Spacer (`vendor::transform`): inset + fit + rounded corners + fill.
/// `uniform` folds the four margins into `left` (donor semantics).
#[allow(clippy::too_many_arguments)]
pub fn apply_spacer(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    uniform: bool,
    radius: f32,
    fill: bool,
    color_255: [f32; 3],
) {
    use vendor::transform::{round_rect_coverage, round_rect_sdf, spacer_box};
    if width == 0 || height == 0 {
        return;
    }
    let (t, r, b) = if uniform {
        (left, left, left)
    } else {
        (top, right, bottom)
    };
    let (w, h) = (width as f64, height as f64);
    let (_, _, s, dw, dh, x0, y0) = spacer_box(w, h, left as f64, t as f64, r as f64, b as f64);
    // Forward map M = T(x0,y0)·S(s): source = (dest − offset) / s.
    let Ok(src) = try_clone_bytes("cpu_spacer_src", pixels) else {
        return;
    };
    for y in 0..height as usize {
        for x in 0..width as usize {
            let o = (y * width as usize + x) * 4;
            let (r, g, b, a) = sample_bilinear_zero_pad(
                &src,
                width,
                height,
                (x as f64 + 0.5 - x0) / s,
                (y as f64 + 0.5 - y0) / s,
            );
            pixels[o] = r;
            pixels[o + 1] = g;
            pixels[o + 2] = b;
            pixels[o + 3] = a;
        }
    }
    let rad = (radius as f64).min(dw.min(dh) / 2.0);
    if rad > 0.0 {
        for y in 0..height as usize {
            for x in 0..width as usize {
                let d = round_rect_sdf(
                    x as f32 + 0.5,
                    y as f32 + 0.5,
                    x0 as f32,
                    y0 as f32,
                    (x0 + dw) as f32,
                    (y0 + dh) as f32,
                    rad as f32,
                );
                let a = round_rect_coverage(d);
                if a < 1.0 {
                    let o = (y * width as usize + x) * 4;
                    for k in 0..4 {
                        pixels[o + k] = (pixels[o + k] as f32 * a) as u8;
                    }
                }
            }
        }
    }
    if fill {
        // Under-fill in sRGB space (donor composites linear; sub-LSB delta,
        // documented in VENDOR.md).
        for p in pixels.chunks_exact_mut(4) {
            let k = 1.0 - p[3] as f32 / 255.0;
            if k > 0.0 {
                p[0] = (p[0] as f32 + color_255[0] * k).clamp(0.0, 255.0) as u8;
                p[1] = (p[1] as f32 + color_255[1] * k).clamp(0.0, 255.0) as u8;
                p[2] = (p[2] as f32 + color_255[2] * k).clamp(0.0, 255.0) as u8;
                p[3] = 255;
            }
        }
    }
}
