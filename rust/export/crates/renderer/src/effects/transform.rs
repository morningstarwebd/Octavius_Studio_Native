use crate::*;

/// Inverse-map an affine forward map with transparent-outside sampling
/// and an opacity-scaled alpha — the host `FxOp::Resample` path
/// (`gpufx.rs:608-616`: `resample_cpu` + `scale_alpha`). A singular map
/// yields transparent black, verbatim donor (`Resample{inv:None}`).
pub(crate) fn apply_affine_resample(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    map: vendor::adopted::Affine2,
    opacity_pct: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let Some(inv) = map.inverse() else {
        for v in pixels.iter_mut() {
            *v = 0;
        }
        return;
    };
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    let Ok(src) = try_clone_bytes("cpu_affine_src", pixels) else {
        return;
    };
    for (y, row) in pixels.chunks_mut(width as usize * 4).enumerate() {
        for x in 0..width as usize {
            let (u, v) = inv.apply(x as f64 + 0.5, y as f64 + 0.5);
            let (r, g, b, a) = sample_bilinear_zero_pad(&src, width, height, u, v);
            let i = x * 4;
            row[i] = r;
            row[i + 1] = g;
            row[i + 2] = b;
            row[i + 3] = (a as f32 * op) as u8;
        }
    }
}

/// Crop (`vendor::adopted`, donor `gpufx.rs:323-340`): zoom branch rescales
/// through the crop box, otherwise the crop-rectangle alpha fade.
pub fn apply_crop(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    left_pct: f32,
    top_pct: f32,
    right_pct: f32,
    bottom_pct: f32,
    zoom: bool,
    feather_px: f32,
) {
    use vendor::adopted::{crop_rect_alpha, Affine2};
    if width == 0 || height == 0 {
        return;
    }
    let (l, t, r, b) = (
        left_pct / 100.0,
        top_pct / 100.0,
        right_pct / 100.0,
        bottom_pct / 100.0,
    );
    let (fw, fh) = (width as f64, height as f64);
    if zoom && l + r < 0.99 && t + b < 0.99 {
        // Donor `gpufx.rs:330-336`: scale ∘ translate(−l·w, −t·h).
        let m = Affine2::scale(1.0 / (1.0 - (l + r) as f64), 1.0 / (1.0 - (t + b) as f64))
            .then_apply(&Affine2::translate(-(l as f64) * fw, -(t as f64) * fh));
        apply_affine_resample(pixels, width, height, m, 100.0);
    } else {
        // Donor `crop()`: x1 = w·(1−r), y1 = h·(1−b).
        crop_rect_alpha(
            pixels,
            width,
            height,
            l * width as f32,
            width as f32 * (1.0 - r),
            t * height as f32,
            height as f32 * (1.0 - b),
            feather_px,
        );
    }
}

/// Edge Feather (`vendor::adopted`, donor `gpufx.rs:341-344`): full-frame
/// crop-rect fade with `amount` = `amt% · min(w,h) · 0.5`.
pub fn apply_edge_feather(pixels: &mut [u8], width: u32, height: u32, amount_pct: f32) {
    use vendor::adopted::crop_rect_alpha;
    if width == 0 || height == 0 {
        return;
    }
    let amt = amount_pct / 100.0 * (width.min(height) as f32) * 0.5;
    if amt <= 0.0 {
        return;
    }
    crop_rect_alpha(
        pixels,
        width,
        height,
        0.0,
        width as f32,
        0.0,
        height as f32,
        amt,
    );
}

/// Transform (`vendor::adopted::transform_map`, donor `gpufx.rs:345-369`):
/// anchor/position/scale/skew/rotation/opacity around the anchor point.
/// Shutter angle is intentionally not exposed: the donor CPU path ignores it
/// (`FxOp::Resample` carries no shutter).
#[allow(clippy::too_many_arguments)]
pub fn apply_transform(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    anchor_x_pct: f32,
    anchor_y_pct: f32,
    pos_x_pct: f32,
    pos_y_pct: f32,
    uniform: bool,
    scale_w_pct: f64,
    scale_h_pct: f64,
    skew_deg: f64,
    skew_axis_deg: f64,
    rotation_deg: f64,
    opacity_pct: f32,
) {
    use vendor::adopted::transform_map;
    if width == 0 || height == 0 {
        return;
    }
    // Donor points are working-px, NaN → center; host % with 50/50 = center.
    let m = transform_map(
        anchor_x_pct as f64 / 100.0 * width as f64,
        anchor_y_pct as f64 / 100.0 * height as f64,
        pos_x_pct as f64 / 100.0 * width as f64,
        pos_y_pct as f64 / 100.0 * height as f64,
        uniform,
        scale_w_pct,
        scale_h_pct,
        skew_deg,
        skew_axis_deg,
        rotation_deg,
    );
    apply_affine_resample(pixels, width, height, m, opacity_pct);
}

/// Batch-7 apply shims (thin %→px mapping over `vendor::adopted`).

/// Corner Pin (`vendor::cornerpin`): percent corners/// `[ULx,ULy,URx,URy,LRx,LRy,LLx,LLy]`; outside the quad → transparent.
pub fn apply_corner_pin(pixels: &mut [u8], width: u32, height: u32, corners_pct: [f32; 8]) {
    use vendor::cornerpin::CornerPin;
    if width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as f64, height as f64);
    let corners = [
        [
            corners_pct[0] as f64 / 100.0 * w,
            corners_pct[1] as f64 / 100.0 * h,
        ],
        [
            corners_pct[2] as f64 / 100.0 * w,
            corners_pct[3] as f64 / 100.0 * h,
        ],
        [
            corners_pct[4] as f64 / 100.0 * w,
            corners_pct[5] as f64 / 100.0 * h,
        ],
        [
            corners_pct[6] as f64 / 100.0 * w,
            corners_pct[7] as f64 / 100.0 * h,
        ],
    ];
    let Some(pin) = CornerPin::new(corners, w, h) else {
        return;
    };
    apply_warp_map(pixels, width, height, |x, y| pin.map(x, y));
}

/// Horizontal / Vertical Flip (`vendor::color`, donor HFlip/VFlip): lossless
/// pixel mirroring, always exact.
pub fn apply_hflip(pixels: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    for y in 0..h {
        for x in 0..w / 2 {
            let a = (y * w + x) * 4;
            let b = (y * w + (w - 1 - x)) * 4;
            for k in 0..4 {
                pixels.swap(a + k, b + k);
            }
        }
    }
}

/// Vertical Flip (`vendor::color`, donor VFlip).
pub fn apply_vflip(pixels: &mut [u8], width: u32, height: u32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 {
        return;
    }
    for y in 0..h / 2 {
        for x in 0..w {
            let a = (y * w + x) * 4;
            let b = ((h - 1 - y) * w + x) * 4;
            for k in 0..4 {
                pixels.swap(a + k, b + k);
            }
        }
    }
}
