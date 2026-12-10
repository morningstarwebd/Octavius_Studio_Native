use crate::*;

/// Long Shadow (`vendor::perspective`): extruded, optionally fading shadow
/// behind the layer's alpha; step distance found by doubling (min-plus).
#[allow(clippy::too_many_arguments)]
pub fn apply_long_shadow(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    angle_deg: f32,
    length_px: f32,
    color_255: [f32; 3],
    opacity_pct: f32,
    fade: bool,
    only: bool,
) {
    use vendor::lights::{gaussian_f32, over};
    use vendor::perspective::{long_shadow_alpha, long_shadow_dir};
    use vendor::stylize::dec;
    if width == 0 || height == 0 || length_px < 0.5 {
        return;
    }
    let col = dec([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
    ]);
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    let (dx, dy) = long_shadow_dir(angle_deg);
    let (w, h) = (width as usize, height as usize);
    let Ok(src) = load_linear_premult(pixels) else { return; };
    let inf = f32::INFINITY;
    // The donor seeds the min-plus field from the LAYER'S ALPHA
    // (`stylize.rs:174`: `if p[3] > 0.5 { 0.0 } else { inf }`). On an opaque
    // frame that seeds EVERY pixel, so the shadow covers the frame and the
    // composite is a no-op - so an opaque buffer seeds from the subject
    // matte instead. See `subject_matte`.
    let matte = if buffer_is_opaque(pixels, width, height) {
        subject_matte(pixels, width, height)
    } else {
        None
    };
    let mut d: Vec<f32> = match &matte {
        Some(m) => m.iter().map(|&a| if a > 0.5 { 0.0 } else { inf }).collect(),
        None => src
            .chunks_exact(4)
            .map(|p| if p[3] > 0.5 { 0.0 } else { inf })
            .collect(),
    };
    let mut s = 1.0f32;
    while s <= length_px * 2.0 {
        let prev = d.clone();
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = ((x as f32 - dx * s).round(), (y as f32 - dy * s).round());
                if sx >= 0.0 && sy >= 0.0 && (sx as usize) < w && (sy as usize) < h {
                    let q = prev[sy as usize * w + sx as usize] + s;
                    let v = &mut d[y * w + x];
                    if q < *v {
                        *v = q;
                    }
                }
            }
        }
        s *= 2.0;
    }
    let sh: Vec<f32> = d
        .iter()
        .map(|&v| long_shadow_alpha(v, length_px, fade, op))
        .collect();
    // Soften the shadow field (donor `blur_plane` sigma 0.6).
    let mut plane = vec![0.0f32; w * h * 4];
    for (i, v) in sh.iter().enumerate() {
        plane[i * 4] = *v;
    }
    gaussian_f32(&mut plane, w, h, 0.6, 0.6, false);
    let mut out = src.clone();
    for (i, o) in out.chunks_exact_mut(4).enumerate() {
        let a = plane[i * 4].clamp(0.0, 1.0);
        let mut sh_px = [col[0] * a, col[1] * a, col[2] * a, a];
        match &matte {
            // OPAQUE FRAME: the donor composites the shadow UNDER the layer
            // (`stylize.rs:193-198`), and an opaque layer hides it completely
            // - the shadow would be invisible. So the shadow is composited
            // OVER the BACKGROUND instead, and the subject (the matte) keeps
            // its own pixels. This is what a shadow cast on the backdrop
            // looks like.
            Some(m) => {
                let m = m[i];
                let mut comp = [0.0f32; 4];
                for k in 0..4 {
                    comp[k] = sh_px[k] + o[k] * (1.0 - sh_px[3]);
                }
                for k in 0..4 {
                    o[k] = o[k] * m + comp[k] * (1.0 - m);
                }
            }
            // ALPHA-BEARING MEDIA: the donor's own compositing, unchanged.
            None => {
                if !only {
                    over(&mut sh_px, [o[0], o[1], o[2], o[3]]);
                }
                o.copy_from_slice(&sh_px);
            }
        }
    }
    store_linear_premult(pixels, &out);
}

/// Drop Shadow (`vendor::perspective`): translated, tinted, softened copy
/// of the alpha composited under the layer. Translation samples
/// transparent outside, exactly like the donor `transformed`.
#[allow(clippy::too_many_arguments)]
pub fn apply_drop_shadow(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    color_255: [f32; 3],
    opacity_pct: f32,
    direction_deg: f32,
    distance_px: f32,
    softness: f32,
    only: bool,
) {
    use vendor::lights::{gaussian_f32, over, sample_transparent};
    use vendor::perspective::drop_shadow_offset;
    use vendor::stylize::dec;
    if width == 0 || height == 0 {
        return;
    }
    let lc = dec([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
    ]);
    let op = (opacity_pct / 100.0).clamp(0.0, 1.0);
    let (dx, dy) = drop_shadow_offset(direction_deg as f64, distance_px as f64);
    let (w, h) = (width as usize, height as usize);
    let Ok(src) = load_linear_premult(pixels) else { return; };
    // The donor drops a shadow of the LAYER'S ALPHA (`effects.rs:282-306`).
    // On an opaque frame that alpha is 1 everywhere, so the shadow covers
    // the frame and the composite is a no-op - so an opaque buffer casts
    // from the subject matte instead. See `subject_matte`.
    let matte = if buffer_is_opaque(pixels, width, height) {
        subject_matte(pixels, width, height)
    } else {
        None
    };
    let mut sh = vec![0.0f32; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let q = sample_transparent(
                &src,
                w,
                h,
                x as f32 + 0.5 - dx as f32,
                y as f32 + 0.5 - dy as f32,
            );
            let silhouette = match &matte {
                Some(m) => {
                    // The matte travels with the SHADOW: sample it at the
                    // SOURCE position the drop shadow came from.
                    let sx = (x as f32 + 0.5 - dx as f32 - 0.5).round();
                    let sy = (y as f32 + 0.5 - dy as f32 - 0.5).round();
                    if sx < 0.0 || sy < 0.0 || sx >= w as f32 || sy >= h as f32 {
                        0.0
                    } else {
                        m[sy as usize * w + sx as usize]
                    }
                }
                None => q[3],
            };
            let a = silhouette * op;
            let o = (y * w + x) * 4;
            sh[o] = lc[0] * a;
            sh[o + 1] = lc[1] * a;
            sh[o + 2] = lc[2] * a;
            sh[o + 3] = a;
        }
    }
    let soft = softness * 0.5;
    if soft > 0.3 {
        gaussian_f32(&mut sh, w, h, soft, soft, false);
    }
    match &matte {
        // OPAQUE FRAME: the donor composites the shadow UNDER the layer
        // (`effects.rs:282-306`), and an opaque layer hides it completely.
        // So the shadow is composited OVER the BACKGROUND, and the subject
        // (the matte) keeps its own pixels.
        Some(m) => {
            for (i, (dst, p)) in sh.chunks_exact_mut(4).zip(src.chunks_exact(4)).enumerate() {
                let m = m[i];
                let mut comp = [0.0f32; 4];
                for k in 0..4 {
                    comp[k] = dst[k] + p[k] * (1.0 - dst[3]);
                }
                for k in 0..4 {
                    dst[k] = p[k] * m + comp[k] * (1.0 - m);
                }
            }
        }
        // ALPHA-BEARING MEDIA: the donor's own compositing, unchanged.
        None => {
            if !only {
                for (dst, p) in sh.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                    let mut o = [dst[0], dst[1], dst[2], dst[3]];
                    over(&mut o, [p[0], p[1], p[2], p[3]]);
                    dst.copy_from_slice(&o);
                }
            }
        }
    }
    store_linear_premult(pixels, &sh);
}

/// Echo Glow: a multi-layered glow with an echoing falloff.

/// Basic 3D (`vendor::perspective`): inverse perspective mapping of the
/// layer onto a swivel/tilt-rotated plane. Rays missing the plane render
/// transparent (donor `warp_opt`).
pub fn apply_basic_3d(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    swivel_deg: f32,
    tilt_deg: f32,
    distance: f32,
) {
    use vendor::lights::sample_transparent;
    use vendor::perspective::basic_3d_map;
    if width == 0 || height == 0 {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    let Ok(src) = load_linear_premult(pixels) else { return; };
    let mut out = vec![0.0f32; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            match basic_3d_map(
                x as f64 + 0.5,
                y as f64 + 0.5,
                width as f64,
                height as f64,
                swivel_deg as f64,
                tilt_deg as f64,
                distance as f64,
            ) {
                Some((u, v)) => {
                    let s = sample_transparent(&src, w, h, u as f32, v as f32);
                    out[o..o + 4].copy_from_slice(&s);
                }
                None => {
                    out[o] = 0.0;
                    out[o + 1] = 0.0;
                    out[o + 2] = 0.0;
                    out[o + 3] = 0.0;
                }
            }
        }
    }
    store_linear_premult(pixels, &out);
}

/// Inverse-map warp through a `place` matrix with transparent-outside
/// sampling (donor `transformed`/`warp_opt` semantics).
pub(crate) fn warp_place(pixels: &mut [u8], width: u32, height: u32, m: &[f64; 6]) {
    use vendor::transform::place_inverse;
    if width == 0 || height == 0 {
        return;
    }
    let src = pixels.to_vec();
    for y in 0..height as usize {
        for x in 0..width as usize {
            let o = (y * width as usize + x) * 4;
            match place_inverse(m, x as f64 + 0.5, y as f64 + 0.5) {
                Some((u, v)) => {
                    let (r, g, b, a) = sample_bilinear_zero_pad(&src, width, height, u, v);
                    pixels[o] = r;
                    pixels[o + 1] = g;
                    pixels[o + 2] = b;
                    pixels[o + 3] = a;
                }
                None => {
                    pixels[o] = 0;
                    pixels[o + 1] = 0;
                    pixels[o + 2] = 0;
                    pixels[o + 3] = 0;
                }
            }
        }
    }
}

/// Grow / Shrink (`vendor::transform`): eased scale about a center.
/// `scale_pct` is precomputed at evaluation
/// (`from + (to - from) * ease(progress)`).
pub fn apply_grow_shrink(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    scale_pct: f32,
    cx_pct: f32,
    cy_pct: f32,
) {
    use vendor::transform::place_matrix;
    if width == 0 || height == 0 {
        return;
    }
    let s = (scale_pct as f64 / 100.0).max(1e-4);
    let m = place_matrix(
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
        0.0,
        0.0,
        s,
        0.0,
    );
    warp_place(pixels, width, height, &m);
}

/// Move (`vendor::transform`): eased slide with optional 5-tap motion blur.
/// `progress`/`span` are precomputed at evaluation from clip-local time.
#[allow(clippy::too_many_arguments)]
pub fn apply_move_fx(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    from_x: f32,
    from_y: f32,
    to_x: f32,
    to_y: f32,
    easing: f32,
    progress: f32,
    blur: f32,
    span: f32,
) {
    use vendor::transform::{ease, place_matrix};
    if width == 0 || height == 0 {
        return;
    }
    let n = if blur > 0.0 && span > 0.0 { 5 } else { 1 };
    let (cx, cy) = (width as f64 / 2.0, height as f64 / 2.0);
    let mut acc = vec![0.0f64; pixels.len()];
    for i in 0..n {
        let k = if n == 1 {
            0.0
        } else {
            i as f64 / (n - 1) as f64 - 0.5
        };
        let q = ease(
            easing as u32,
            progress as f64 + k * blur as f64 * span as f64,
        );
        let m = place_matrix(
            cx,
            cy,
            from_x as f64 + (to_x as f64 - from_x as f64) * q,
            from_y as f64 + (to_y as f64 - from_y as f64) * q,
            1.0,
            0.0,
        );
        let mut tap = pixels.to_vec();
        warp_place(&mut tap, width, height, &m);
        for (a, b) in acc.iter_mut().zip(tap.iter()) {
            *a += *b as f64;
        }
    }
    // Donor `motion_blurred` averages the taps (n == 1 is identity).
    for (p, a) in pixels.iter_mut().zip(acc.iter()) {
        *p = (*a / n as f64).round().clamp(0.0, 255.0) as u8;
    }
}

/// Spin (`vendor::transform`): eased rotation with scale about a center.
/// `angle_deg` is precomputed (`amount * ease(progress)`).
pub fn apply_spin(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    angle_deg: f32,
    cx_pct: f32,
    cy_pct: f32,
    scale_pct: f32,
) {
    use vendor::transform::place_matrix;
    if width == 0 || height == 0 {
        return;
    }
    let m = place_matrix(
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
        0.0,
        0.0,
        (scale_pct as f64 / 100.0).max(1e-4),
        angle_deg as f64,
    );
    warp_place(pixels, width, height, &m);
}

/// Wiggle (`vendor::transform`): smooth random jitter. `wiggle_t` is
/// precomputed (`seconds * frequency`); noise runs in the kernel.
#[allow(clippy::too_many_arguments)]
pub fn apply_wiggle(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    wiggle_t: f64,
    seed: f32,
    amount_px: f32,
    rotation_deg: f32,
    scale_pct: f32,
    dims: f32,
) {
    use vendor::transform::{noise1, place_matrix};
    if width == 0 || height == 0 {
        return;
    }
    let seed = seed.max(0.0) as u64;
    let amt = amount_px as f64;
    let dims = dims as u32;
    let ox = if dims == 2 {
        0.0
    } else {
        noise1(wiggle_t, 0, seed) as f64 * amt * 1.6
    };
    let oy = if dims == 1 {
        0.0
    } else {
        noise1(wiggle_t, 1, seed) as f64 * amt * 1.6
    };
    let rot = noise1(wiggle_t, 2, seed) as f64 * rotation_deg as f64 * 1.6;
    let sc = 1.0 + noise1(wiggle_t, 3, seed) as f64 * scale_pct as f64 / 100.0 * 1.6;
    let m = place_matrix(
        width as f64 / 2.0,
        height as f64 / 2.0,
        ox,
        oy,
        sc.max(1e-3),
        rot,
    );
    warp_place(pixels, width, height, &m);
}

/// Camera Shake (`vendor::transform`): layered smooth noise with optional
/// 5-tap motion blur over time.
#[allow(clippy::too_many_arguments)]
pub fn apply_camera_shake(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    t0_seconds: f64,
    freq: f32,
    seed: f32,
    amount_px: f32,
    rotation_deg: f32,
    zoom_pct: f32,
    octaves: f32,
    blur: f32,
    fps: f32,
) {
    use vendor::transform::{place_matrix, shake_channel};
    if width == 0 || height == 0 {
        return;
    }
    let seed = seed.max(0.0) as u64;
    let octaves = (octaves.clamp(1.0, 6.0)) as usize;
    let n = if blur > 0.0 { 5 } else { 1 };
    let (cx, cy) = (width as f64 / 2.0, height as f64 / 2.0);
    let mut acc = vec![0.0f64; pixels.len()];
    for i in 0..n {
        let k = if n == 1 {
            0.0
        } else {
            i as f64 / (n - 1) as f64 - 0.5
        };
        let t = t0_seconds + k * blur as f64 / (fps as f64).max(1.0);
        let m = place_matrix(
            cx,
            cy,
            shake_channel(t, freq as f64, octaves, 0, seed) * amount_px as f64,
            shake_channel(t, freq as f64, octaves, 1, seed) * amount_px as f64,
            1.0 + zoom_pct as f64 / 100.0
                * (0.5 + 0.5 * shake_channel(t, freq as f64, octaves, 3, seed)),
            shake_channel(t, freq as f64, octaves, 2, seed) * rotation_deg as f64,
        );
        let mut tap = pixels.to_vec();
        warp_place(&mut tap, width, height, &m);
        for (a, b) in acc.iter_mut().zip(tap.iter()) {
            *a += *b as f64;
        }
    }
    for (p, a) in pixels.iter_mut().zip(acc.iter()) {
        *p = (*a / n as f64).round().clamp(0.0, 255.0) as u8;
    }
}

/// Rotate 3D (`vendor::transform`): true inverse-perspective rotation.
#[allow(clippy::too_many_arguments)]
pub fn apply_rotate_3d(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    ax_deg: f32,
    ay_deg: f32,
    az_deg: f32,
    z: f32,
    perspective: f32,
    hide_back: bool,
) {
    use vendor::transform::{rotate_3d_back_face, rotate_3d_map};
    if width == 0 || height == 0 {
        return;
    }
    if ax_deg.abs() < 1e-9 && ay_deg.abs() < 1e-9 && az_deg.abs() < 1e-9 && z.abs() < 1e-9 {
        return;
    }
    if hide_back && rotate_3d_back_face(ax_deg as f64, ay_deg as f64) {
        pixels.fill(0);
        return;
    }
    let src = pixels.to_vec();
    for y in 0..height as usize {
        for x in 0..width as usize {
            let o = (y * width as usize + x) * 4;
            match rotate_3d_map(
                x as f64 + 0.5,
                y as f64 + 0.5,
                width as f64,
                height as f64,
                ax_deg as f64,
                ay_deg as f64,
                az_deg as f64,
                z as f64,
                perspective.clamp(0.0, 100.0) as f64,
            ) {
                Some((u, v)) => {
                    let (r, g, b, a) = sample_bilinear_zero_pad(&src, width, height, u, v);
                    pixels[o] = r;
                    pixels[o + 1] = g;
                    pixels[o + 2] = b;
                    pixels[o + 3] = a;
                }
                None => {
                    pixels[o] = 0;
                    pixels[o + 1] = 0;
                    pixels[o + 2] = 0;
                    pixels[o + 3] = 0;
                }
            }
        }
    }
}

/// The canonical CSS-FX stage chain (see module comment above).
pub fn apply_css_fx(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    p: &ner_evaluation::types::EffectParams,
) {
    let needs_geom =
        p.fx_scale != 1.0 || p.fx_flip_x || p.fx_translate != [0.0, 0.0] || p.fx_rotate_deg != 0.0;
    if needs_geom {
        css_geom_remap(
            pixels,
            width,
            height,
            p.fx_scale,
            p.fx_flip_x,
            p.fx_translate[0],
            p.fx_translate[1],
            p.fx_rotate_deg,
        );
    }
    if p.fx_corner_radius_pct > 0.0 {
        css_corner_radius_alpha(pixels, width, height, p.fx_corner_radius_pct);
    }
    if p.fx_mosaic_block > 1.0 {
        css_mosaic(pixels, width, height, p.fx_mosaic_block);
    }
    if p.blur_radius > 0.01 {
        ner_effects::blur::gaussian_blur(
            pixels,
            width,
            height,
            p.blur_radius.round().max(1.0) as u32,
        );
    }
    if p.brightness != 1.0 {
        color_matrix::apply_brightness(pixels, p.brightness - 1.0);
    }
    if p.saturation != 1.0 {
        color_matrix::apply_saturate(pixels, p.saturation - 1.0);
    }
    if p.hue_rotate_deg.abs() > 0.001 {
        color_matrix::apply_hue_rotate(pixels, p.hue_rotate_deg);
    }
    if p.fx_vignette_amount > 0.0 {
        css_vignette(
            pixels,
            width,
            height,
            p.fx_vignette_amount,
            p.fx_vignette_mid,
        );
    }
    if p.fx_ring_size_px > 0.0 {
        css_ring_band(pixels, width, height, p.fx_ring_size_px, p.fx_ring_color);
    }
    if p.fx_opacity < 1.0 {
        let a = p.fx_opacity.clamp(0.0, 1.0) as f64;
        for chunk in pixels.chunks_exact_mut(4) {
            chunk[3] = (chunk[3] as f64 * a).round() as u8;
        }
    }
}

pub(crate) fn pixel_checksum(pixels: &[u8]) -> u64 {
    if pixels.is_empty() {
        return 0;
    }
    let mut sum: u64 = 0;
    let step = if pixels.len() > 4096 {
        pixels.len() / 256
    } else {
        4
    };
    let mut i = 0;
    while i < pixels.len() {
        sum = sum.wrapping_mul(31).wrapping_add(pixels[i] as u64);
        i += step;
    }
    sum
}
