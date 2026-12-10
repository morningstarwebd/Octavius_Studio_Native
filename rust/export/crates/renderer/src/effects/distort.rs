use crate::*;

/// True Twirl warp, driving the vendored donor coordinate math
/// (`vendor::twirl::Twirl`, copied from
/// `filmcraft-main/crates/render/src/effects.rs:209-224`).
///
/// Sampling is edge-clamped bilinear (`sample_bilinear`), matching the
/// donor's clamp-to-edge fetch
/// (`filmcraft-main/crates/render/src/image.rs:29-30`).
///
/// Parameter mapping (donor `twirl`,
/// `filmcraft-main/crates/project/src/effect.rs:638-646`):
/// donor `radius` is % of `min(w,h)`; Octavius `radius` is px, so the kernel
/// takes px directly. Donor `center` NaN defaults to image center; Octavius
/// `centerX/centerY` are % with 50/50 default — the same point.
/// Angle 0 or radius <= 0 is the exact identity (via `Twirl::new` → `None`).
pub fn apply_twirl(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    angle_deg: f32,
    radius_px: f32,
    cx_pct: f32,
    cy_pct: f32,
) {
    if width == 0 || height == 0 {
        return;
    }
    let Some(twirl) = vendor::twirl::Twirl::new(
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
        angle_deg as f64,
        radius_px as f64,
    ) else {
        return;
    };
    let Ok(src) = try_clone_bytes("cpu_distort_src", pixels) else {
        return;
    };
    for (y, row) in pixels.chunks_mut(width as usize * 4).enumerate() {
        for x in 0..width as usize {
            let (u, v) = twirl.map(x as f64 + 0.5, y as f64 + 0.5);
            // Transparent-outside, verbatim donor `warp` (see apply_warp_map).
            let (r, g, b, a) = sample_bilinear_zero_pad(&src, width, height, u, v);
            row[x * 4] = r;
            row[x * 4 + 1] = g;
            row[x * 4 + 2] = b;
            row[x * 4 + 3] = a;
        }
    }
}

/// Shared inverse-map warp driver for the vendored distort kernels:
/// each output pixel center maps to a source coordinate, sampled with
/// transparent-outside bilinear — verbatim donor `warp`/`warp_opt`
/// (`get_or_clear`: `filmcraft-main/crates/render/src/image.rs:43-62`).
/// `None` maps resolve to transparent (corner pin).
pub(crate) fn apply_warp_map(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    mut map: impl FnMut(f64, f64) -> Option<(f64, f64)>,
) {
    if width == 0 || height == 0 {
        return;
    }
    let Ok(src) = try_clone_bytes("cpu_distort_src", pixels) else {
        return;
    };
    for (y, row) in pixels.chunks_mut(width as usize * 4).enumerate() {
        for x in 0..width as usize {
            match map(x as f64 + 0.5, y as f64 + 0.5) {
                Some((u, v)) => {
                    let (r, g, b, a) = sample_bilinear_zero_pad(&src, width, height, u, v);
                    row[x * 4] = r;
                    row[x * 4 + 1] = g;
                    row[x * 4 + 2] = b;
                    row[x * 4 + 3] = a;
                }
                None => {
                    row[x * 4] = 0;
                    row[x * 4 + 1] = 0;
                    row[x * 4 + 2] = 0;
                    row[x * 4 + 3] = 0;
                }
            }
        }
    }
}

/// Wave Warp (`vendor::wave`). `shape_code`: 0 sine, 1 square, 2 triangle,
/// 3 noise.
pub fn apply_wave_warp(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    height_px: f32,
    width_px: f32,
    dir_deg: f32,
    phase_rad: f32,
    shape_code: f32,
) {
    use vendor::wave::{WaveShape, WaveWarp};
    let shape = match shape_code as u32 {
        1 => WaveShape::Square,
        2 => WaveShape::Triangle,
        3 => WaveShape::Noise,
        _ => WaveShape::Sine,
    };
    let Some(warp) = WaveWarp::new(
        height_px as f64,
        width_px as f64,
        dir_deg as f64,
        phase_rad as f64,
        shape,
    ) else {
        return;
    };
    apply_warp_map(pixels, width, height, |x, y| Some(warp.map(x, y)));
}

/// Lens Distortion (`vendor::lens`).
pub fn apply_lens_distortion(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    curvature: f32,
    h_dec: f32,
    v_dec: f32,
) {
    use vendor::lens::LensDistortion;
    let Some(lens) = LensDistortion::new(
        curvature as f64,
        h_dec as f64,
        v_dec as f64,
        width as f64,
        height as f64,
    ) else {
        return;
    };
    apply_warp_map(pixels, width, height, |x, y| Some(lens.map(x, y)));
}

/// Spherize (`vendor::spherize`). `axis_code`: 0 both, 1 horizontal,
/// 2 vertical. Center is Octavius % (donor point, 50/50 = image center).
pub fn apply_spherize(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    radius_pct: f32,
    axis_code: f32,
    cx_pct: f32,
    cy_pct: f32,
) {
    use vendor::spherize::{Spherize, SpherizeAxis};
    let axis = match axis_code as u32 {
        1 => SpherizeAxis::Horizontal,
        2 => SpherizeAxis::Vertical,
        _ => SpherizeAxis::Both,
    };
    let Some(sph) = Spherize::new(
        radius_pct as f64,
        axis,
        cx_pct as f64,
        cy_pct as f64,
        width as f64,
        height as f64,
    ) else {
        return;
    };
    apply_warp_map(pixels, width, height, |x, y| Some(sph.map(x, y)));
}

/// Mirror (`vendor::mirror`): reflection angle + center (%).
pub fn apply_mirror(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    angle_deg: f32,
    cx_pct: f32,
    cy_pct: f32,
) {
    use vendor::mirror::Mirror;
    let Some(mirror) = Mirror::new(
        angle_deg as f64,
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
        width as f64,
        height as f64,
    ) else {
        return;
    };
    apply_warp_map(pixels, width, height, |x, y| Some(mirror.map(x, y)));
}

/// Offset with wrap-around (`vendor::mirror::Offset`) + donor blend
/// (`gpufx.rs:661`): `out = shifted + (unshifted − shifted)·blend`.
pub fn apply_offset(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    shift_x: f32,
    shift_y: f32,
    blend_pct: f32,
) {
    use vendor::mirror::Offset;
    let Some(off) = Offset::new(shift_x as f64, shift_y as f64, width as f64, height as f64) else {
        return;
    };
    let (w, h) = (width as f64, height as f64);
    let blend = (blend_pct / 100.0).clamp(0.0, 1.0) as f64;
    let Ok(src) = try_clone_bytes("cpu_distort_src", pixels) else {
        return;
    };
    // Donor samples the shifted tap CLAMPED (`sample_bilinear_clamped`,
    // `gpufx.rs:658`) — unlike the other warps, offset never goes
    // transparent at the border.
    for (y, row) in pixels.chunks_mut(width as usize * 4).enumerate() {
        for x in 0..width as usize {
            let (u, v) = off.map(x as f64 + 0.5, y as f64 + 0.5, w, h);
            let (r, g, b, a) = sample_bilinear(&src, width, height, u, v);
            let i = x * 4;
            if blend <= 0.0 {
                row[i] = r;
                row[i + 1] = g;
                row[i + 2] = b;
                row[i + 3] = a;
            } else {
                // Donor: p + (o − p)·blend with p = shifted, o = unshifted src.
                row[i] = (f64::from(r) + (f64::from(src[i]) - f64::from(r)) * blend) as u8;
                row[i + 1] = (f64::from(g) + (f64::from(src[i + 1]) - f64::from(g)) * blend) as u8;
                row[i + 2] = (f64::from(b) + (f64::from(src[i + 2]) - f64::from(b)) * blend) as u8;
                row[i + 3] = (f64::from(a) + (f64::from(src[i + 3]) - f64::from(a)) * blend) as u8;
            }
        }
    }
}

/// Magnify loupe (`vendor::magnify`): circle/square loupe with feather,
/// opacity and SIMPLE_BLEND modes, verbatim donor (`distort.rs:62-93`),
/// composited in straight space.
pub fn apply_magnify(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    mag_pct: f32,
    cx_pct: f32,
    cy_pct: f32,
    size_px: f32,
    square: bool,
    feather_px: f32,
    opacity_pct: f32,
    blend_mode: f32,
) {
    use vendor::magnify::Magnify;
    use vendor::warp::blend_simple;
    if width == 0 || height == 0 {
        return;
    }
    let Some(loupe) = Magnify::new(
        cx_pct as f64 / 100.0 * width as f64,
        cy_pct as f64 / 100.0 * height as f64,
        mag_pct as f64,
        size_px as f64,
        square,
        feather_px as f64,
        opacity_pct,
    ) else {
        return;
    };
    let Ok(src) = try_clone_bytes("cpu_distort_src", pixels) else {
        return;
    };
    let mode = blend_mode.clamp(0.0, 4.0) as u32;
    for (y, row) in pixels.chunks_mut(width as usize * 4).enumerate() {
        for x in 0..width as usize {
            if let Some(((u, v), k)) = loupe.sample(x as f64 + 0.5, y as f64 + 0.5) {
                // Transparent-outside, verbatim donor `magnify`
                // (`src.sample_bilinear`, `distort.rs:81`).
                let (r, g, b, a) = sample_bilinear_zero_pad(&src, width, height, u, v);
                let kf = f64::from(k);
                let i = x * 4;
                let base = [
                    row[i] as f32 / 255.0,
                    row[i + 1] as f32 / 255.0,
                    row[i + 2] as f32 / 255.0,
                ];
                let smp = [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0];
                // Donor `distort.rs:83-89`: blend the unpremultiplied source
                // onto the base, then cover by k (which already holds opacity).
                let mixed = blend_simple(mode, base, smp);
                row[i] = (row[i] as f64 + (f64::from(mixed[0]) * 255.0 - row[i] as f64) * kf) as u8;
                row[i + 1] = (row[i + 1] as f64
                    + (f64::from(mixed[1]) * 255.0 - row[i + 1] as f64) * kf)
                    as u8;
                row[i + 2] = (row[i + 2] as f64
                    + (f64::from(mixed[2]) * 255.0 - row[i + 2] as f64) * kf)
                    as u8;
                row[i + 3] = (row[i + 3] as f64 + (f64::from(a) - row[i + 3] as f64) * kf) as u8;
            }
        }
    }
}

/// Turbulent Displace, all donor kinds (`vendor::turbulent`, verbatim
/// `distort.rs:114-177`).
pub fn apply_turbulent_displace(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    kind: u32,
    amount: f32,
    size_px: f32,
    offset: vendor::turbulent::TurbulentOffset,
    complexity: f32,
    evolution_deg: f32,
    cycle: bool,
    cycle_revs: f32,
    seed: f32,
    pinning: u32,
) {
    use vendor::turbulent::TurbulentDisplace;
    let Some(field) = TurbulentDisplace::new(
        kind,
        amount,
        size_px,
        offset,
        complexity,
        evolution_deg,
        cycle,
        cycle_revs,
        seed,
        pinning,
        width as f32,
        height as f32,
    ) else {
        return;
    };
    apply_warp_map(pixels, width, height, |x, y| Some(field.map(x, y)));
}
