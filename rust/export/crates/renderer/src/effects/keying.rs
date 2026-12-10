use crate::*;

/// Alpha Glow (`vendor::adopted::alpha_glow`): blurred alpha plane at radius
/// glow·0.5 through the host Gaussian.
#[allow(clippy::too_many_arguments)]
pub fn apply_alpha_glow(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    glow: f32,
    brightness_255: f32,
    start_255: [f32; 3],
    end_255: [f32; 3],
    use_end: bool,
    fade_out: bool,
) {
    if width == 0 || height == 0 {
        return;
    }
    // Donor early-out (`lights.rs:353`): r = glow·0.5 ≤ 0.3.
    let r = glow * 0.5;
    if r <= 0.3 {
        return;
    }
    let alpha: Vec<f32> = pixels
        .chunks_exact(4)
        .map(|p| p[3] as f32 / 255.0)
        .collect();
    let blurred = blur_alpha_plane(&alpha, width, height, r);
    vendor::adopted::alpha_glow(
        pixels,
        width,
        height,
        &blurred,
        brightness_255,
        start_255,
        end_255,
        use_end,
        fade_out,
    );
}

/// Ultra Key (`vendor::keying`, routed donor impl `vfx/color.rs:263-365`):
/// chroma-projection matte with setting multipliers, highlight/shadow
/// recovery, choke/soften cleanup and limit-based spill suppression.
#[allow(clippy::too_many_arguments)]
pub fn apply_ultra_key(
    pixels: &mut [u8],
    width: u32,
    height: u32,
    key_color_255: [f32; 3],
    output: f32,
    setting: f32,
    transparency: f32,
    highlight_pct: f32,
    shadow_pct: f32,
    tolerance: f32,
    pedestal: f32,
    choke_pct: f32,
    soften_pct: f32,
    spill: f32,
    contrast_pct: f32,
    mid_point_pct: f32,
    desaturate_pct: f32,
    spill_range_pct: f32,
    spill_luma_pct: f32,
    cc_saturation_pct: f32,
    cc_hue_deg: f32,
    cc_luminance_pct: f32,
) {
    use vendor::keying::{
        rgb_to_ycbcr_bt709, ultra_contrast, ultra_keyness, ultra_matte_params, ultra_spill_correct,
    };
    if width == 0 || height == 0 {
        return;
    }
    let kc = [
        key_color_255[0] / 255.0,
        key_color_255[1] / 255.0,
        key_color_255[2] / 255.0,
    ];
    let kycc = rgb_to_ycbcr_bt709(kc[0], kc[1], kc[2]);
    let kmag2 = (kycc[1] * kycc[1] + kycc[2] * kycc[2]).max(1e-6);
    let (tol, ped, gain) = ultra_matte_params(setting, tolerance, transparency, pedestal);
    let (hl, sh) = (highlight_pct / 100.0, shadow_pct / 100.0);
    let dom = if kc[1] >= kc[0] && kc[1] >= kc[2] {
        1
    } else if kc[2] >= kc[0] {
        2
    } else {
        0
    };
    let n = (width as usize) * (height as usize);
    let mut alpha = vec![1.0f32; n];
    for (i, p) in pixels.chunks_exact(4).enumerate() {
        let a = p[3] as f32 / 255.0;
        if a <= 1e-6 {
            alpha[i] = 0.0;
            continue;
        }
        let c = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        let ycc = rgb_to_ycbcr_bt709(c[0], c[1], c[2]);
        alpha[i] = ultra_keyness(ycc, kycc, kmag2, tol, ped, gain, hl, sh);
    }
    // Cleanup: choke (blurred-matte min) then soften (matte blur), verbatim
    // donor structure (`color.rs:310-318`); blur runs on the alpha plane
    // through the host Gaussian.
    if choke_pct > 0.0 {
        let r = (choke_pct / 100.0 * 4.0).max(0.5);
        let b = blur_alpha_plane(&alpha, width, height, r);
        let c = choke_pct / 100.0 * 0.5;
        for (a, bb) in alpha.iter_mut().zip(b.iter()) {
            *a = a.min(((bb - c) / (1.0 - c)).clamp(0.0, 1.0));
        }
    }
    if soften_pct > 0.0 {
        // Length guard: blur_alpha_plane returns empty only at hard
        // exhaustion; keep the unsoftened matte instead of truncating it.
        let softened = blur_alpha_plane(&alpha, width, height, soften_pct / 100.0 * 10.0);
        if softened.len() == alpha.len() {
            alpha = softened;
        }
    }
    // Donor `color.rs:319-322`: matte contrast after blur cleanup.
    let (contrast_f, mid_f) = (
        (contrast_pct / 100.0).clamp(0.0, 1.0),
        (mid_point_pct / 100.0).clamp(0.0, 1.0),
    );
    if contrast_f > 0.0 {
        for a in alpha.iter_mut() {
            *a = ultra_contrast(*a, contrast_f, mid_f);
        }
    }
    // Donor `color.rs:324-328`: spill + color-correction fractions.
    let spill_f = (spill / 100.0).clamp(0.0, 1.0);
    let (range_f, desat_f, sluma_f) = (
        (spill_range_pct / 100.0).clamp(0.0, 1.0),
        (desaturate_pct / 100.0).clamp(0.0, 1.0),
        (spill_luma_pct / 100.0).clamp(0.0, 1.0),
    );
    let (cc_s, cc_h, cc_l) = (
        (cc_saturation_pct / 100.0).clamp(0.0, 2.0),
        (cc_hue_deg / 360.0).clamp(-1.0, 1.0),
        (cc_luminance_pct / 100.0).clamp(0.0, 2.0),
    );
    let out = output as u32;
    for (p, a) in pixels.chunks_exact_mut(4).zip(alpha.iter()) {
        let src_a = p[3] as f32 / 255.0;
        let mut v = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        v = ultra_spill_correct(v, dom, spill_f, range_f, desat_f, sluma_f, cc_s, cc_h, cc_l);
        match out {
            1 => {
                let g = (a * src_a * 255.0).clamp(0.0, 255.0) as u8;
                p[0] = g;
                p[1] = g;
                p[2] = g;
            }
            2 => {
                p[0] = (v[0] * src_a * 255.0).clamp(0.0, 255.0) as u8;
                p[1] = (v[1] * src_a * 255.0).clamp(0.0, 255.0) as u8;
                p[2] = (v[2] * src_a * 255.0).clamp(0.0, 255.0) as u8;
            }
            _ => {
                let na = a * src_a;
                p[0] = (v[0] * na * 255.0).clamp(0.0, 255.0) as u8;
                p[1] = (v[1] * na * 255.0).clamp(0.0, 255.0) as u8;
                p[2] = (v[2] * na * 255.0).clamp(0.0, 255.0) as u8;
                p[3] = (na * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Blur a single-channel alpha plane through the host Gaussian (donor
/// `blur_plane` equivalent for ultra-key choke/soften cleanup, paint-bucket
/// feather and alpha-glow fields).
pub(crate) fn blur_alpha_plane(alpha: &[f32], width: u32, height: u32, radius_px: f32) -> Vec<f32> {
    let Ok(len) = rgba8_len(width, height) else {
        // Dimension overflow: return an (unblurred) fallible clone; empty
        // only at hard exhaustion (callers zip/guard by length).
        return try_clone_f32("cpu_alpha_plane_clone", alpha).unwrap_or_default();
    };
    let Ok(mut buf) = try_zeroed_rgba("cpu_alpha_plane", len) else {
        return try_clone_f32("cpu_alpha_plane_clone", alpha).unwrap_or_default();
    };
    for (i, a) in alpha.iter().enumerate() {
        let v = (a.clamp(0.0, 1.0) * 255.0) as u8;
        buf[i * 4] = v;
        buf[i * 4 + 1] = v;
        buf[i * 4 + 2] = v;
        buf[i * 4 + 3] = 255;
    }
    let r = radius_px.round().clamp(1.0, 64.0) as u32;
    ner_effects::blur::gaussian_blur(&mut buf, width, height, r);
    buf.chunks_exact(4).map(|p| p[0] as f32 / 255.0).collect()
}

/// Color Key (`vendor::keying`): same distance, tolerance/feather shaping.
pub fn apply_color_key(
    pixels: &mut [u8],
    key_color_255: [f32; 3],
    tolerance_255: f32,
    feather: f32,
) {
    use vendor::keying::{chroma_distance, key_alpha, key_alpha_params, rgb_to_ycbcr_bt709};
    let kc = [
        key_color_255[0] / 255.0,
        key_color_255[1] / 255.0,
        key_color_255[2] / 255.0,
    ];
    let kycc = rgb_to_ycbcr_bt709(kc[0], kc[1], kc[2]);
    let (tol, soft) = key_alpha_params(tolerance_255, feather);
    for p in pixels.chunks_exact_mut(4) {
        let a = p[3] as f32 / 255.0;
        if a <= 0.0 {
            continue;
        }
        let c = [
            p[0] as f32 / 255.0,
            p[1] as f32 / 255.0,
            p[2] as f32 / 255.0,
        ];
        let ycc = rgb_to_ycbcr_bt709(c[0], c[1], c[2]);
        let alpha = key_alpha(chroma_distance(ycc, kycc), tol, soft);
        let na = a * alpha;
        p[0] = (c[0] * na * 255.0).clamp(0.0, 255.0) as u8;
        p[1] = (c[1] * na * 255.0).clamp(0.0, 255.0) as u8;
        p[2] = (c[2] * na * 255.0).clamp(0.0, 255.0) as u8;
        p[3] = (na * 255.0).clamp(0.0, 255.0) as u8;
    }
}

/// Luma Key (`vendor::keying`): verbatim donor ramp on the ENCODE of the
/// linear luma (`effects.rs:335`: `linear_to_srgb(luma709(unpremul linear))`),
/// NOT the luma of the encoded channels — the two agree on neutrals but
/// differ on saturated colors (pure red: donor ~0.50, naive sRGB luma 0.21).
pub fn apply_luma_key(pixels: &mut [u8], threshold_pct: f32, cutoff_pct: f32) {
    use vendor::color::{linear_to_srgb, srgb_to_linear};
    use vendor::keying::luma_alpha;
    for p in pixels.chunks_exact_mut(4) {
        let a = p[3] as f32 / 255.0;
        if a <= 0.0 {
            continue;
        }
        let lin = [
            srgb_to_linear(p[0] as f32 / 255.0),
            srgb_to_linear(p[1] as f32 / 255.0),
            srgb_to_linear(p[2] as f32 / 255.0),
        ];
        let l = linear_to_srgb(0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]);
        let k = luma_alpha(l, threshold_pct, cutoff_pct);
        let na = a * k;
        p[0] = (p[0] as f32 * k).clamp(0.0, 255.0) as u8;
        p[1] = (p[1] as f32 * k).clamp(0.0, 255.0) as u8;
        p[2] = (p[2] as f32 * k).clamp(0.0, 255.0) as u8;
        p[3] = (na * 255.0).clamp(0.0, 255.0) as u8;
    }
}

/// The SUBJECT MATTE: the silhouette the alpha-driven Perspective kernels
/// cast from, derived from the frame's LUMINANCE.
///
/// WHY THIS EXISTS
/// ---------------
/// The donor's `long_shadow` (donor `vfx/stylize.rs:159-200`), `drop_shadow`
/// (donor `effects.rs:282-306`) and `basic_3d` are **LAYER** effects: they
/// cast from the LAYER'S ALPHA. Octavius applies effects to a flattened clip
/// buffer, and for opaque video that buffer's alpha is 1 everywhere - so the
/// donor's maths degenerates to a pixel-identical no-op: the shadow of an
/// opaque rectangle IS the rectangle, and an opaque rectangle composited
/// over itself is unchanged.
///
/// Octavius therefore derives the silhouette from the frame's LUMINANCE: the
/// parts of the frame brighter than the frame's own mean are the subject,
/// the rest is background. That is the same decision a colourist makes when
/// they key a subject out of a shot, and it is the only silhouette a flat
/// frame buffer can offer.
///
/// THIS IS THE SINGLE DOCUMENTED DIVERGENCE for the Perspective family:
/// donor = layer alpha, Octavius = luminance matte. The donor's own maths
/// (the min-plus doubling, the fade, the tint, the compositing) is unchanged.
///
/// Media that DOES carry alpha (a PNG with transparency) keeps the donor's
/// behaviour: the buffer's own alpha wins and the matte is not used.
pub fn subject_matte(pixels: &[u8], width: u32, height: u32) -> Option<Vec<f32>> {
    let n = (width as usize) * (height as usize);
    // Fallible: allocation pressure yields None (callers skip the shadow
    // cast) instead of aborting the process.
    let mut out = try_zeroed_f32("cpu_subject_matte", n).ok()?;
    if n == 0 || pixels.len() < n * 4 {
        return Some(out);
    }
    let luma =
        |p: &[u8]| (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
    let mut sum = 0.0f32;
    for (i, p) in pixels.chunks_exact(4).enumerate() {
        let l = luma(p);
        out[i] = l;
        sum += l;
    }
    let mean = sum / n as f32;
    // A soft edge of 0.12 around the frame's mean luma: bright parts of the
    // frame are the subject, dark parts are the background.
    let (lo, hi) = (mean, mean + 0.12);
    for v in out.iter_mut() {
        let t = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
        *v = t * t * (3.0 - 2.0 * t);
    }
    Some(out)
}

/// `true` when every pixel of the buffer is fully opaque.
pub(crate) fn buffer_is_opaque(pixels: &[u8], width: u32, height: u32) -> bool {
    let n = (width as usize) * (height as usize);
    if n == 0 || pixels.len() < n * 4 {
        return true;
    }
    pixels.chunks_exact(4).take(n).all(|p| p[3] >= 128)
}
