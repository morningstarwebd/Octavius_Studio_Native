use crate::*;

/// Echo Glow (`vendor::lights`): glow repeated in widening echoes that
/// fade by Decay.
#[allow(clippy::too_many_arguments)]
pub fn apply_echo_glow(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    threshold_pct: f32,
    echoes: f32,
    radius_px: f32,
    spread: f32,
    intensity_pct: f32,
    decay_pct: f32,
    color_255: [f32; 3],
) {
    use vendor::lights::{add_light, gaussian_f32, highlight_factor, lin, tint_px};
    use vendor::stylize::{enc, luma709};
    if width == 0 || height == 0 {
        return;
    }
    let th = (threshold_pct / 100.0).clamp(0.0, 1.0);
    let n = (echoes.clamp(1.0, 12.0)) as usize;
    let r = radius_px * 0.5;
    let spread = spread.max(1.0);
    let inten = intensity_pct / 100.0;
    let decay = 1.0 - decay_pct / 100.0;
    let col = lin([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
        1.0,
    ]);
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    let (w, h) = (width as usize, height as usize);
    // Highlights isolation (donor `highlights`, soft 0.1).
    for px in src.chunks_exact_mut(4) {
        let a = px[3];
        if a <= 1e-6 {
            px[0] = 0.0;
            px[1] = 0.0;
            px[2] = 0.0;
            px[3] = 0.0;
            continue;
        }
        let l = enc([px[0] / a, px[1] / a, px[2] / a]);
        let k = highlight_factor(luma709(l[0], l[1], l[2]), th, 0.1);
        for v in px.iter_mut() {
            *v *= k;
        }
    }
    let hi = src.clone();
    // Echo layers: widening blurs with decaying weights (donor collects
    // `(blurred(hi, r*spread^i), decay^i)`).
    let mut acc = vec![0.0f32; w * h * 4];
    let mut wsum = 0.0f32;
    for i in 0..n {
        let mut layer = hi.clone();
        gaussian_f32(
            &mut layer,
            w,
            h,
            r * spread.powi(i as i32),
            r * spread.powi(i as i32),
            false,
        );
        let wgt = decay.powi(i as i32);
        wsum += wgt;
        for (a, b) in acc.iter_mut().zip(layer.iter()) {
            *a += *b * wgt;
        }
    }
    let norm = inten / wsum.max(1e-6) * 2.0;
    // Full tint toward the glow colour, then Add.
    let Ok(mut img) = load_linear_premult(pixels) else { return; };
    for (p, l) in img.chunks_exact_mut(4).zip(acc.chunks_exact(4)) {
        let mut rgb = [l[0], l[1], l[2]];
        tint_px(&mut rgb, col, 1.0);
        add_light(p, [rgb[0] * norm, rgb[1] * norm, rgb[2] * norm]);
    }
    store_linear_premult(pixels, &img);
}

/// Edge Glow (`vendor::lights`): coloured glow along the picture's edges.
#[allow(clippy::too_many_arguments)]
pub fn apply_edge_glow(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    threshold_pct: f32,
    width_px: f32,
    radius_px: f32,
    intensity_pct: f32,
    color_255: [f32; 3],
    only: bool,
) {
    use vendor::lights::{add_light, edge_magnitude, edge_sample_weight, gaussian_f32, lin};
    use vendor::stylize::{luma709, smoothstep};
    if width == 0 || height == 0 {
        return;
    }
    let th = (threshold_pct / 100.0).clamp(0.0, 1.0);
    let r = radius_px * 0.5;
    let inten = intensity_pct / 100.0;
    let col = lin([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
        1.0,
    ]);
    let (w, h) = (width as usize, height as usize);
    let Ok(src) = load_linear_premult(pixels) else { return; };
    let get = |x: isize, y: isize| {
        let x = x.clamp(0, w as isize - 1) as usize;
        let y = y.clamp(0, h as isize - 1) as usize;
        let i = (y * w + x) * 4;
        [src[i], src[i + 1], src[i + 2], src[i + 3]]
    };
    let mut m = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let l = |dx: isize, dy: isize| {
                let p = get(x as isize + dx, y as isize + dy);
                edge_sample_weight(luma709(p[0], p[1], p[2]), p[3])
            };
            let gx = l(1, -1) + 2.0 * l(1, 0) + l(1, 1) - l(-1, -1) - 2.0 * l(-1, 0) - l(-1, 1);
            let gy = l(-1, 1) + 2.0 * l(0, 1) + l(1, 1) - l(-1, -1) - 2.0 * l(0, -1) - l(1, -1);
            m[y * w + x] = smoothstep(th, th + 0.1, edge_magnitude(gx, gy));
        }
    }
    if width_px > 1.0 {
        let mut plane = vec![0.0f32; w * h * 4];
        for (i, v) in m.iter().enumerate() {
            plane[i * 4] = *v;
        }
        gaussian_f32(&mut plane, w, h, width_px * 0.5, width_px * 0.5, false);
        m = plane
            .chunks_exact(4)
            .map(|p| (p[0] * 3.0).min(1.0))
            .collect();
    }
    let core = m.clone();
    let mut halo_plane = vec![0.0f32; w * h * 4];
    for (i, v) in m.iter().enumerate() {
        halo_plane[i * 4] = *v;
    }
    gaussian_f32(&mut halo_plane, w, h, r, r, false);
    let mut img = if only { vec![0.0f32; w * h * 4] } else { src };
    for (i, p) in img.chunks_exact_mut(4).enumerate() {
        let halo = halo_plane[i * 4];
        let v = (core[i] * 0.6 + halo * 1.6) * inten;
        add_light(p, [col[0] * v, col[1] * v, col[2] * v]);
    }
    store_linear_premult(pixels, &img);
}

/// Glint (`vendor::lights`): star streaks from the brightest points.
#[allow(clippy::too_many_arguments)]
pub fn apply_glint(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    threshold_pct: f32,
    rays_choice: f32,
    length_px: f32,
    rotation_deg: f32,
    intensity_pct: f32,
    color_255: [f32; 3],
    colorize_pct: f32,
) {
    use vendor::lights::{
        add_light, glint_ray_count, highlight_factor, lin, sample_transparent, streak_atten,
        streak_norm, tint_px,
    };
    use vendor::stylize::{enc, luma709};
    if width == 0 || height == 0 {
        return;
    }
    let th = (threshold_pct / 100.0).clamp(0.0, 1.0);
    let rays = glint_ray_count(rays_choice as u32);
    let len = length_px;
    let rot = rotation_deg.to_radians();
    let inten = intensity_pct / 100.0 * 3.0;
    let col = lin([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
        1.0,
    ]);
    let colorize = (colorize_pct / 100.0).clamp(0.0, 1.0);
    let (w, h) = (width as usize, height as usize);
    let Ok(mut hi) = load_linear_premult(pixels) else { return; };
    for px in hi.chunks_exact_mut(4) {
        let a = px[3];
        if a <= 1e-6 {
            px[0] = 0.0;
            px[1] = 0.0;
            px[2] = 0.0;
            px[3] = 0.0;
            continue;
        }
        let l = enc([px[0] / a, px[1] / a, px[2] / a]);
        let k = highlight_factor(luma709(l[0], l[1], l[2]), th, 0.08);
        for v in px.iter_mut() {
            *v *= k;
        }
    }
    // Exponentially-decaying streaks by doubling (donor `streak`).
    let a = streak_atten(len * 0.35);
    let norm = streak_norm(a);
    let mut acc = vec![0.0f32; w * h * 4];
    for i in 0..rays {
        let ang = rot + std::f32::consts::TAU * i as f32 / rays as f32;
        let (dx, dy) = (ang.cos(), ang.sin());
        let mut s = hi.clone();
        let mut step = 1.0f32;
        while step < len * 0.35 * 3.0 {
            let prev = s.clone();
            let k = a.powf(step);
            let (ox, oy) = (dx * step, dy * step);
            for y in 0..h {
                for x in 0..w {
                    let q =
                        sample_transparent(&prev, w, h, x as f32 + 0.5 - ox, y as f32 + 0.5 - oy);
                    let o = (y * w + x) * 4;
                    for c in 0..4 {
                        s[o + c] += q[c] * k;
                    }
                }
            }
            step *= 2.0;
        }
        for v in s.iter_mut() {
            *v *= norm;
        }
        for (dst, v) in acc.iter_mut().zip(s.iter()) {
            *dst += *v;
        }
    }
    let Ok(mut img) = load_linear_premult(pixels) else { return; };
    let gain = [
        inten * col[0].max(0.2),
        inten * col[1].max(0.2),
        inten * col[2].max(0.2),
    ];
    for (p, q) in img.chunks_exact_mut(4).zip(acc.chunks_exact(4)) {
        let mut rgb = [q[0], q[1], q[2]];
        tint_px(&mut rgb, col, colorize);
        add_light(p, [rgb[0] * gain[0], rgb[1] * gain[1], rgb[2] * gain[2]]);
    }
    store_linear_premult(pixels, &img);
}

/// Light Leaks (`vendor::lights`): drifting warm washes, procedural and
/// seeded. `leak_t` is precomputed at evaluation (`seconds * speed`) so
/// the kernel stays a pure pixel function.
#[allow(clippy::too_many_arguments)]
pub fn apply_light_leaks(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    c1_255: [f32; 3],
    c2_255: [f32; 3],
    intensity_pct: f32,
    scale_pct: f32,
    direction_deg: f32,
    leak_t: f32,
    seed: f32,
    mode: f32,
) {
    use vendor::lights::{blend_simple, leak_bias, lin};
    use vendor::stylize::{fbm, lerp3, smoothstep, unpremul};
    if width == 0 || height == 0 {
        return;
    }
    let c1 = lin([c1_255[0] / 255.0, c1_255[1] / 255.0, c1_255[2] / 255.0, 1.0]);
    let c2 = lin([c2_255[0] / 255.0, c2_255[1] / 255.0, c2_255[2] / 255.0, 1.0]);
    let inten = (intensity_pct / 100.0).clamp(0.0, 10.0);
    let scale = (scale_pct / 100.0).max(0.05) * width.max(height) as f32 * 0.6;
    let dir = direction_deg.to_radians();
    let t = leak_t;
    let seed = seed.max(0.0) as u64;
    let mode = mode as u32;
    let (dx, dy) = (dir.cos(), dir.sin());
    let (w, h) = (width as f32, height as f32);
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    for y in 0..height as usize {
        for x in 0..width as usize {
            let oi = (y * width as usize + x) * 4;
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (u, v) = (px / scale, py / scale);
            let along = ((px / w - 0.5) * dx + (py / h - 0.5) * dy) * 2.0;
            let bias = leak_bias(along);
            let n = fbm(u + dx * t * 0.3, v + dy * t * 0.3, t * 0.15, 3.0, seed) * 0.5 + 0.5;
            let m = fbm(u * 0.7 + 5.2, v * 0.7, t * 0.1 + 9.0, 2.0, seed) * 0.5 + 0.5;
            let k = smoothstep(0.35, 0.85, n) * bias * inten;
            let light = lerp3(c1, c2, m).map(|c| c * k);
            let base = unpremul([src[oi], src[oi + 1], src[oi + 2], src[oi + 3]]);
            let o = match mode {
                1 => [base[0] + light[0], base[1] + light[1], base[2] + light[2]],
                2 => blend_simple(4, base, lerp3(base, light.map(|q| q + 0.5), k.min(1.0))),
                _ => blend_simple(2, base, light),
            };
            let a = src[oi + 3] + (1.0 - src[oi + 3]) * k.min(1.0);
            src[oi] = o[0] * a;
            src[oi + 1] = o[1] * a;
            src[oi + 2] = o[2] * a;
            src[oi + 3] = a;
        }
    }
    store_linear_premult(pixels, &src);
}

/// RGB Split (`vendor::lights`): red/blue sampled from opposite offsets.
#[allow(clippy::too_many_arguments)]
pub fn apply_rgb_split(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    radial: bool,
    amount_px: f32,
    angle_deg: f32,
    cx_pct: f32,
    cy_pct: f32,
    blend_pct: f32,
) {
    if width == 0 || height == 0 || amount_px.abs() < 1e-3 {
        return;
    }
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0);
    let ang = angle_deg.to_radians() as f64;
    let (cx, cy) = (
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
    );
    let maxd = ((width as f64).hypot(height as f64) / 2.0) as f32;
    let src = pixels.to_vec();
    let (w, h) = (width as usize, height as usize);
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (ox, oy) = if radial {
                let (dx, dy) = (px - cx as f32, py - cy as f32);
                (dx / maxd * amount_px, dy / maxd * amount_px)
            } else {
                (ang.cos() as f32 * amount_px, ang.sin() as f32 * amount_px)
            };
            // Donor: red from -offset, green from center, blue from +offset.
            let (rr, _, _, ra) =
                sample_bilinear(&src, width, height, (px - ox) as f64, (py - oy) as f64);
            let o = (y * w + x) * 4;
            let g = [src[o], src[o + 1], src[o + 2], src[o + 3]];
            let (_, _, bb, ba) =
                sample_bilinear(&src, width, height, (px + ox) as f64, (py + oy) as f64);
            let out = [rr, g[1], bb, ra.max(g[3]).max(ba)];
            for k in 0..4 {
                pixels[o + k] = (out[k] as f32 + (g[k] as f32 - out[k] as f32) * blend) as u8;
            }
        }
    }
}

/// Volumetric Rays (`vendor::lights`): shafts radiating from a source point.
#[allow(clippy::too_many_arguments)]
pub fn apply_volumetric_rays(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    cx_pct: f32,
    cy_pct: f32,
    threshold_pct: f32,
    length_pct: f32,
    intensity_pct: f32,
    color_255: [f32; 3],
    only: bool,
) {
    use vendor::lights::{add_light, downsample2_avg, highlight_factor, lin, ray_tap_weight};
    use vendor::stylize::{enc, luma709, sample_clamped};
    if width == 0 || height == 0 {
        return;
    }
    let (fw, fh) = (width as usize, height as usize);
    let (ccx, ccy) = (
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
    );
    let len = (length_pct / 100.0).clamp(0.0, 1.0);
    let inten = intensity_pct / 100.0;
    let col = lin([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
        1.0,
    ]);
    let th = (threshold_pct / 100.0).clamp(0.0, 1.0);
    let Ok(mut hi) = load_linear_premult(pixels) else { return; };
    for px in hi.chunks_exact_mut(4) {
        let a = px[3];
        if a <= 1e-6 {
            px[0] = 0.0;
            px[1] = 0.0;
            px[2] = 0.0;
            px[3] = 0.0;
            continue;
        }
        let l = enc([px[0] / a, px[1] / a, px[2] / a]);
        let k = highlight_factor(luma709(l[0], l[1], l[2]), th, 0.1);
        for v in px.iter_mut() {
            *v *= k;
        }
    }
    // Downsample pyramid while wider than 960 (donor), tracking scale.
    let (mut lw, mut lh) = (fw, fh);
    let mut down = 1.0f64;
    let mut small = hi;
    while lw > 960 {
        let (d, nw, nh) = downsample2_avg(&small, lw, lh);
        small = d;
        lw = nw;
        lh = nh;
        down *= 2.0;
    }
    const N: usize = 48;
    let src = small.clone();
    let (scx, scy) = ((ccx / down) as f32, (ccy / down) as f32);
    let mut rays = small.clone();
    for y in 0..lh {
        for x in 0..lw {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut acc = [0.0f32; 4];
            let mut wsum = 0.0;
            for i in 0..N {
                let t = i as f32 / N as f32 * len;
                let s = sample_clamped(&src, lw, lh, px + (scx - px) * t, py + (scy - py) * t);
                let wgt = ray_tap_weight(i, N);
                for k in 0..4 {
                    acc[k] += s[k] * wgt;
                }
                wsum += wgt;
            }
            let o = (y * lw + x) * 4;
            for k in 0..4 {
                rays[o + k] = acc[k] / wsum;
            }
        }
    }
    // Back to full resolution (donor `transformed` scale-up).
    let mut full = vec![0.0f32; fw * fh * 4];
    if down > 1.0 {
        for y in 0..fh {
            for x in 0..fw {
                let q = sample_clamped(
                    &rays,
                    lw,
                    lh,
                    (x as f32 + 0.5) / down as f32,
                    (y as f32 + 0.5) / down as f32,
                );
                let o = (y * fw + x) * 4;
                full[o..o + 4].copy_from_slice(&q);
            }
        }
    } else {
        full = rays;
    }
    let mut img = if only {
        match try_zeroed_f32("cpu_rays_img", fw * fh * 4) {
            Ok(v) => v,
            Err(_) => return,
        }
    } else {
        match load_linear_premult(pixels) {
            Ok(v) => v,
            Err(_) => return,
        }
    };
    let gain = [
        col[0] * inten * 2.5,
        col[1] * inten * 2.5,
        col[2] * inten * 2.5,
    ];
    for (p, l) in img.chunks_exact_mut(4).zip(full.chunks_exact(4)) {
        add_light(p, [l[0] * gain[0], l[1] * gain[1], l[2] * gain[2]]);
    }
    store_linear_premult(pixels, &img);
}

/// Wonder Glow (`vendor::lights`): rich multi-scale glow.
#[allow(clippy::too_many_arguments)]
pub fn apply_wonder_glow(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    threshold_pct: f32,
    radius_px: f32,
    intensity_pct: f32,
    saturation_pct: f32,
    use_color: bool,
    color_255: [f32; 3],
    screen: bool,
) {
    use vendor::lights::{
        add_light, gaussian_f32, highlight_factor, lin, saturate_px, screen_light, tint_px,
    };
    use vendor::stylize::{enc, luma709};
    if width == 0 || height == 0 {
        return;
    }
    let th = (threshold_pct / 100.0).clamp(0.0, 1.0);
    let r = radius_px * 0.5;
    let inten = intensity_pct / 100.0;
    let (w, h) = (width as usize, height as usize);
    let Ok(mut hi) = load_linear_premult(pixels) else { return; };
    for px in hi.chunks_exact_mut(4) {
        let a = px[3];
        if a <= 1e-6 {
            px[0] = 0.0;
            px[1] = 0.0;
            px[2] = 0.0;
            px[3] = 0.0;
            continue;
        }
        let l = enc([px[0] / a, px[1] / a, px[2] / a]);
        let k = highlight_factor(luma709(l[0], l[1], l[2]), th, 0.15);
        for v in px.iter_mut() {
            *v *= k;
        }
        let mut rgb = [px[0], px[1], px[2]];
        saturate_px(&mut rgb, saturation_pct / 100.0);
        px[0] = rgb[0];
        px[1] = rgb[1];
        px[2] = rgb[2];
    }
    if use_color {
        let col = lin([
            color_255[0] / 255.0,
            color_255[1] / 255.0,
            color_255[2] / 255.0,
            1.0,
        ]);
        for px in hi.chunks_exact_mut(4) {
            let mut rgb = [px[0], px[1], px[2]];
            tint_px(&mut rgb, col, 1.0);
            px[0] = rgb[0];
            px[1] = rgb[1];
            px[2] = rgb[2];
        }
    }
    // Three radii, donor weights (0.25→0.45, 1.0→0.35, 3.0→0.2).
    let mut acc = vec![0.0f32; w * h * 4];
    for (k, wgt) in [(0.25f32, 0.45f32), (1.0, 0.35), (3.0, 0.2)] {
        let mut layer = hi.clone();
        gaussian_f32(&mut layer, w, h, r * k, r * k, false);
        for (a, b) in acc.iter_mut().zip(layer.iter()) {
            *a += *b * wgt;
        }
    }
    let Ok(mut img) = load_linear_premult(pixels) else { return; };
    let gain = [inten * 1.5; 3];
    for (p, l) in img.chunks_exact_mut(4).zip(acc.chunks_exact(4)) {
        if screen {
            screen_light(p, [l[0], l[1], l[2], l[3]], gain);
        } else {
            add_light(p, [l[0] * gain[0], l[1] * gain[1], l[2] * gain[2]]);
        }
    }
    store_linear_premult(pixels, &img);
}

/// Lens Flare (`vendor::lights`): core glow, halo, ghosts and streak.
#[allow(clippy::too_many_arguments)]
pub fn apply_lens_flare(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    cx_pct: f32,
    cy_pct: f32,
    brightness_pct: f32,
    blend_pct: f32,
    lens_type: f32,
    color_255: [f32; 3],
    size_pct: f32,
    ghosts: f32,
) {
    use vendor::lights::{add_light, ghost_params, lens_core_k, lin};
    if width == 0 || height == 0 {
        return;
    }
    let (cx, cy) = (
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
    );
    let br = (brightness_pct / 100.0).clamp(0.0, 3.0);
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0);
    let lens = lens_type as u32;
    let tintc = lin([
        color_255[0] / 255.0,
        color_255[1] / 255.0,
        color_255[2] / 255.0,
        1.0,
    ]);
    let size = (size_pct / 100.0).max(0.05) as f64;
    let ghosts = (ghosts.clamp(0.0, 8.0)) as usize;
    let (w, h) = (width as f64, height as f64);
    let (mx, my) = (w / 2.0, h / 2.0);
    let scale = w.max(h) * size;
    let core_k = lens_core_k(lens);
    let ghost_list: Vec<(f64, f64, [f32; 3])> =
        (0..ghosts).map(|i| ghost_params(i, lens)).collect();
    let Ok(mut src) = load_linear_premult(pixels) else { return; };
    for y in 0..height as usize {
        for x in 0..width as usize {
            let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
            let d = (px - cx).hypot(py - cy) / scale;
            let core = 0.35 * (-d * core_k).exp() + 0.08 * (-d * 3.0).exp();
            let mut add = [core as f32; 3];
            if lens == 1 || lens == 2 {
                let ring = (1.0 - ((d - 0.12) / 0.012).abs()).max(0.0) * 0.08;
                let tints = [0.6, 0.8, 1.0];
                for (k, v) in add.iter_mut().enumerate() {
                    *v += (ring * tints[k]) as f32;
                }
            }
            if lens == 3 {
                let s = (-((py - cy).abs() / scale) * 160.0).exp()
                    * (-((px - cx).abs() / scale) * 2.0).exp()
                    * 0.5;
                add[0] += s as f32 * 0.5;
                add[1] += s as f32 * 0.7;
                add[2] += s as f32;
            }
            for (t, rad, hue) in &ghost_list {
                let gx = cx + (mx - cx) * 2.0 * t;
                let gy = cy + (my - cy) * 2.0 * t;
                let dd = (px - gx).hypot(py - gy) / scale;
                let g = ((1.0 - ((dd - rad) / 0.01).abs()).max(0.0) * 0.12
                    + if dd < *rad { 0.05 } else { 0.0 }) as f32;
                for k in 0..3 {
                    add[k] += hue[k] * g;
                }
            }
            let oi = (y * width as usize + x) * 4;
            let k = br * (1.0 - blend);
            let p = &mut src[oi..oi + 4];
            add_light(
                p,
                [
                    add[0] * tintc[0] * k,
                    add[1] * tintc[1] * k,
                    add[2] * tintc[2] * k,
                ],
            );
        }
    }
    store_linear_premult(pixels, &src);
}
