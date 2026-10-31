use ner_evaluation::types::*;
use rayon::prelude::*;

/// Parallel compositing operations using rayon for row-level parallelism.
/// This module provides optimized versions of the most performance-critical
/// compositing operations.

/// Parallel row-level compositing for the inner loop.
/// Processes rows in parallel using rayon's parallel iterator.
pub fn parallel_composite_clip(
    canvas: &mut [u8],
    src_pixels: &[u8],
    src_w: i64,
    src_h: i64,
    dst_w: i64,
    dst_h: i64,
    canvas_w: i64,
    canvas_h: i64,
    canvas_origin_x: i64,
    canvas_origin_y: i64,
    scale_x: f64,
    scale_y: f64,
    anchor_px_x: f64,
    anchor_px_y: f64,
    cos_rot: f64,
    sin_rot: f64,
    has_rotation: bool,
    flip_x: bool,
    flip_y: bool,
    crop_left_px: i64,
    crop_top_px: i64,
    crop_right_px: i64,
    crop_bottom_px: i64,
    opacity: f64,
    masks: &ResolvedMaskStack<'_>,
    blend_mode: BlendMode,
    blend_param: f64,
    additive_blend: bool,
) {
    let canvas_w_usize = canvas_w as usize;

    // Process rows in parallel
    canvas
        .par_chunks_mut(canvas_w_usize * 4)
        .enumerate()
        .for_each(|(row_idx, canvas_row)| {
            let dy = row_idx as i64;
            if dy >= dst_h {
                return;
            }

            for dx in 0..dst_w {
                let mut rel_x = dx as f64 - anchor_px_x;
                let mut rel_y = dy as f64 - anchor_px_y;

                if has_rotation {
                    let rx = rel_x * cos_rot + rel_y * sin_rot;
                    let ry = -rel_x * sin_rot + rel_y * cos_rot;
                    rel_x = rx;
                    rel_y = ry;
                }

                let sx_f = rel_x * scale_x + src_w as f64 / 2.0;
                let sy_f = rel_y * scale_y + src_h as f64 / 2.0;

                let sx_f = if flip_x {
                    src_w as f64 - 1.0 - sx_f
                } else {
                    sx_f
                };
                let sy_f = if flip_y {
                    src_h as f64 - 1.0 - sy_f
                } else {
                    sy_f
                };

                let sx = sx_f as i64;
                let sy = sy_f as i64;

                if sx < crop_left_px
                    || sx >= src_w - crop_right_px
                    || sy < crop_top_px
                    || sy >= src_h - crop_bottom_px
                {
                    continue;
                }

                // Mask test
                let mut mask_coverage = 1.0;
                if !masks.is_empty() {
                    // Canonical pixel-center sampling (see MatteFrame::sample_norm).
                    let nx = (sx as f64 + 0.5) / src_w as f64;
                    let ny = (sy as f64 + 0.5) / src_h as f64;
                    mask_coverage = masks.coverage(nx, ny, src_w as f64, src_h as f64);
                    if mask_coverage <= 0.0 {
                        continue;
                    }
                }

                if sx < 0 || sx >= src_w || sy < 0 || sy >= src_h {
                    continue;
                }

                let canvas_px_x = dx + canvas_origin_x;
                let canvas_px_y = dy + canvas_origin_y;

                if canvas_px_x < 0
                    || canvas_px_x >= canvas_w
                    || canvas_px_y < 0
                    || canvas_px_y >= canvas_h
                {
                    continue;
                }

                let src_idx = ((sy as u32 * src_w as u32 + sx as u32) * 4) as usize;
                let dst_idx =
                    ((canvas_px_y as u32 * canvas_w as u32 + canvas_px_x as u32) * 4) as usize;

                if src_idx + 3 >= src_pixels.len() || dst_idx + 3 >= canvas_row.len() {
                    continue;
                }

                let eff_opacity = opacity * mask_coverage;

                if additive_blend {
                    // Same LUT routing as the serial `composite_clip` additive
                    // path: byte-derived inputs are bit-identical through the
                    // forward LUT; encodes go through `linear_to_srgb_lut`.
                    let src_r = srgb_byte_to_linear(src_pixels[src_idx]);
                    let src_g = srgb_byte_to_linear(src_pixels[src_idx + 1]);
                    let src_b = srgb_byte_to_linear(src_pixels[src_idx + 2]);

                    let dst_r = srgb_byte_to_linear(canvas_row[dst_idx]);
                    let dst_g = srgb_byte_to_linear(canvas_row[dst_idx + 1]);
                    let dst_b = srgb_byte_to_linear(canvas_row[dst_idx + 2]);

                    let lr = dst_r + src_r * eff_opacity;
                    let lg = dst_g + src_g * eff_opacity;
                    let lb = dst_b + src_b * eff_opacity;

                    canvas_row[dst_idx] = (linear_to_srgb_lut(lr.clamp(0.0, 1.0)) * 255.0) as u8;
                    canvas_row[dst_idx + 1] =
                        (linear_to_srgb_lut(lg.clamp(0.0, 1.0)) * 255.0) as u8;
                    canvas_row[dst_idx + 2] =
                        (linear_to_srgb_lut(lb.clamp(0.0, 1.0)) * 255.0) as u8;
                    // Same coverage write as the serial `composite_clip`
                    // additive path: an additive layer must publish alpha or
                    // a missing outgoing side leaves a transparent canvas.
                    let src_a = (src_pixels[src_idx + 3] as f64 / 255.0) * eff_opacity;
                    let dst_a = canvas_row[dst_idx + 3] as f64 / 255.0;
                    canvas_row[dst_idx + 3] =
                        ((src_a + dst_a * (1.0 - src_a)).clamp(0.0, 1.0) * 255.0) as u8;
                } else {
                    let src_r = src_pixels[src_idx] as f64 / 255.0;
                    let src_g = src_pixels[src_idx + 1] as f64 / 255.0;
                    let src_b = src_pixels[src_idx + 2] as f64 / 255.0;
                    let src_a = (src_pixels[src_idx + 3] as f64 / 255.0) * eff_opacity;

                    let dst_r = canvas_row[dst_idx] as f64 / 255.0;
                    let dst_g = canvas_row[dst_idx + 1] as f64 / 255.0;
                    let dst_b = canvas_row[dst_idx + 2] as f64 / 255.0;
                    let dst_a = canvas_row[dst_idx + 3] as f64 / 255.0;

                    let (out_r, out_g, out_b, out_a) = composite_blend(
                        dst_r,
                        dst_g,
                        dst_b,
                        dst_a,
                        src_r,
                        src_g,
                        src_b,
                        src_a,
                        blend_mode,
                        blend_param,
                    );
                    canvas_row[dst_idx] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas_row[dst_idx + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas_row[dst_idx + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas_row[dst_idx + 3] = (out_a * 255.0) as u8;
                }
            }
        });
}

/// Parallel shape rendering.
pub fn parallel_render_shape(
    canvas: &mut [u8],
    scratch: &[u8],
    canvas_w: i64,
    canvas_h: i64,
    shape_w: i64,
    shape_h: i64,
    canvas_origin_x: i64,
    canvas_origin_y: i64,
    radius_px: f64,
    opacity: f64,
    masks: &ResolvedMaskStack<'_>,
    src_w: u32,
    src_h: u32,
) {
    let canvas_w_usize = canvas_w as usize;

    canvas
        .par_chunks_mut(canvas_w_usize * 4)
        .enumerate()
        .for_each(|(row_idx, canvas_row)| {
            let dy = row_idx as i64;
            if dy >= shape_h {
                return;
            }

            for dx in 0..shape_w {
                let px = dx + canvas_origin_x;
                let py = dy + canvas_origin_y;

                if px < 0 || px >= canvas_w || py < 0 || py >= canvas_h {
                    continue;
                }

                if !pixel_in_rounded_rect(
                    dx as f64,
                    dy as f64,
                    shape_w as f64,
                    shape_h as f64,
                    radius_px,
                ) {
                    continue;
                }

                let mut mask_coverage = 1.0;
                if !masks.is_empty() {
                    let nx = (px as f64 + 0.5) / canvas_w as f64;
                    let ny = (py as f64 + 0.5) / canvas_h as f64;
                    mask_coverage = masks.coverage(nx, ny, canvas_w as f64, canvas_h as f64);
                    if mask_coverage <= 0.0 {
                        continue;
                    }
                }

                let sx = ((dx as f64 / shape_w as f64) * (src_w as f64 - 1.0)).round() as i64;
                let sy = ((dy as f64 / shape_h as f64) * (src_h as f64 - 1.0)).round() as i64;
                let sidx = ((sy as u32 * src_w + sx as u32) * 4) as usize;
                let idx = ((py as u32 * canvas_w as u32 + px as u32) * 4) as usize;

                if sidx + 3 < scratch.len() && idx + 3 < canvas_row.len() {
                    canvas_row[idx] = scratch[sidx];
                    canvas_row[idx + 1] = scratch[sidx + 1];
                    canvas_row[idx + 2] = scratch[sidx + 2];
                    canvas_row[idx + 3] = (opacity * mask_coverage * 255.0) as u8;
                }
            }
        });
}

/// Helper function to check if a pixel is inside a rounded rectangle.
fn pixel_in_rounded_rect(x: f64, y: f64, w: f64, h: f64, radius: f64) -> bool {
    if radius <= 0.0 {
        return true;
    }

    let hw = w / 2.0;
    let hh = h / 2.0;
    let r = radius / hw.min(hh);

    let ax = ((x - hw) / hw).abs();
    let ay = ((y - hh) / hh).abs();

    if ax <= 1.0 - r && ay <= 1.0 - r {
        return true;
    }

    if ax > 1.0 || ay > 1.0 {
        return false;
    }

    let dx = ax - (1.0 - r);
    let dy = ay - (1.0 - r);
    dx * dx + dy * dy <= r * r
}

use super::{linear_to_srgb_lut, srgb_byte_to_linear};

fn composite_blend(
    _dst_r: f64,
    _dst_g: f64,
    _dst_b: f64,
    _dst_a: f64,
    _src_r: f64,
    _src_g: f64,
    _src_b: f64,
    _src_a: f64,
    _blend_mode: BlendMode,
    _blend_param: f64,
) -> (f64, f64, f64, f64) {
    // Placeholder - in real implementation this would be the full composite_blend function
    let alpha_out = _src_a + _dst_a * (1.0 - _src_a);
    if alpha_out <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let r = (_src_r * _src_a + _dst_r * _dst_a * (1.0 - _src_a)) / alpha_out;
    let g = (_src_g * _src_a + _dst_g * _dst_a * (1.0 - _src_a)) / alpha_out;
    let b = (_src_b * _src_a + _dst_b * _dst_a * (1.0 - _src_a)) / alpha_out;

    (r, g, b, alpha_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pixel_in_rounded_rect() {
        // Center should always be inside
        assert!(pixel_in_rounded_rect(50.0, 50.0, 100.0, 100.0, 10.0));

        // Corner with radius should be outside
        assert!(!pixel_in_rounded_rect(0.0, 0.0, 100.0, 100.0, 10.0));

        // No radius means everything is inside
        assert!(pixel_in_rounded_rect(0.0, 0.0, 100.0, 100.0, 0.0));
    }

    #[test]
    fn test_srgb_linear_conversion() {
        // Round-trip through the shared converters (same tables the serial
        // composite path uses): mid-gray must survive within 1 LSB.
        let back = (linear_to_srgb_lut(srgb_byte_to_linear(128)) * 255.0 + 0.5) as u8;
        assert!((back as i16 - 128).abs() <= 1);
    }
}
