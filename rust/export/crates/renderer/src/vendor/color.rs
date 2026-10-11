//! Vendored donor math: Image-Control / Keying-alpha pixel ops.
//!
//! Sources:
//! - `filmcraft-main/crates/render/src/gpufx.rs:241-273,370-371,393-417`
//!   (FxOp eval) and `:497-500,544-561,617-633,670-711` (FxOp apply), plus
//!   `filmcraft-main/crates/render/src/vfx/color.rs:223-259` (`logo_cutout`)
//!   dispatched at `vfx/mod.rs:465`. Donor defs:
//!   `filmcraft-main/crates/project/src/effect.rs:502-509,605-606` and
//!   `filmcraft-main/crates/project/src/effect/vfx.rs:407-472`.
//! - `filmcraft-main/crates/render/src/vfx/color.rs:193-218` (`vignette`),
//!   `:398-436` (`cineon` / `cineon_value`) and `:439-471` (`noise`, whose
//!   grain hash is `effects.rs:80-88`).
//!   Donor defs: `.../effect/vfx.rs:298-309` (vignette), `:752-765`
//!   (cineon_converter), `:1042-1049` (noise).
//!
//! Covered kinds: `black-white`, `color-pass`, `gamma-correction`,
//! `channel-mix`, `color-replace`, `alpha-adjust`, `horizontal-flip`,
//! `vertical-flip`, `logo-cutout`, `vignette`, `cineon-converter`, `noise`.
//!
//! License: MIT OR Apache-2.0, © 2026 ArtCraft Team and the FilmCraft
//! contributors.
//!
//! Adaptation: donor `map_rgb` closures run on linear-light pixels bracketed
//! by `enc` (→ sRGB) and `dec` (→ linear). Since Octavius buffers ARE sRGB,
//! applying the same formulas directly to sRGB 0..1 values yields identical
//! displayed pixels (the trailing `dec` + display EOTF cancel out). The two
//! exceptions are luma-derived grays (`black_white`, `color_pass` fallback),
//! which the donor computes in linear light: those convert sRGB → linear,
//! take `luma709`, and re-encode, reproducing donor display output exactly.
//! `px_scale` is 1 (native resolution).
//!
//! `vignette` and `noise` colour params are sRGB 0..1 (donor `cv`/`lin`).
//! `noise` hashes grain-cell coordinates per frame, so the frame index is a
//! resolved input (donor `cx.seconds * 30`), never wall-clock.

/// sRGB EOTF (donor `filmcraft_color::srgb_to_linear`).
pub fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Inverse EOTF (donor `filmcraft_color::linear_to_srgb`).
pub fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Rec.709 luma (donor `filmcraft_color::luma709`).
pub fn luma709(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Donor-faithful gray for BlackWhite / ColorPass fallback: linear luma
/// re-encoded to sRGB (`gpufx.rs:497-500,553-554`).
pub fn donor_gray(r_srgb: f32, g_srgb: f32, b_srgb: f32) -> f32 {
    linear_to_srgb(
        luma709(
            srgb_to_linear(r_srgb),
            srgb_to_linear(g_srgb),
            srgb_to_linear(b_srgb),
        )
        .max(0.0),
    )
}

/// ColorPass keep test (`gpufx.rs:548-549`): euclidean sRGB distance within
/// `similarity * 1.2`, optionally reversed.
pub fn color_pass_keep(px: [f32; 3], key: [f32; 3], similarity: f32, reverse: bool) -> bool {
    let d = ((px[0] - key[0]).powi(2) + (px[1] - key[1]).powi(2) + (px[2] - key[2]).powi(2)).sqrt();
    (d <= similarity * 1.2) != reverse
}

/// ColorReplace weight (`gpufx.rs:682`): 1 below `sim*0.85`, 0 above `sim`.
pub fn color_replace_weight(dist: f32, sim: f32) -> f32 {
    1.0 - super::keying::smoothstep(sim * 0.85, sim.max(1e-4), dist)
}

/// LogoCutout foreground ratio (`color.rs:241-250`): max per-channel distance
/// from the background normalized by available room.
pub fn logo_foreground_ratio(v: [f32; 3], bg: [f32; 3]) -> f32 {
    let mut a0 = 0.0f32;
    for k in 0..3 {
        let d = v[k] - bg[k];
        let room = if d >= 0.0 { 1.0 - bg[k] } else { bg[k] };
        if room > 1e-6 {
            a0 = a0.max(d.abs() / room);
        }
    }
    a0.clamp(0.0, 1.0)
}

// ─────────────────────────────────────────────── Vignette (`color.rs:193`)

/// Normalized radial position of a pixel, donor (`color.rs:206-214`).
/// Returns 0 at the centre and 1 at the frame corner. `roundness` > 0 pulls
/// towards a circle, < 0 towards the frame rectangle (higher p-norm).
/// `aspect` is `w / h` of the frame; `nx`/`ny` are the −1..1 frame coords.
pub fn vignette_distance(nx: f32, ny: f32, aspect: f32, roundness: f32) -> f32 {
    let mut nx = nx;
    if roundness > 0.0 {
        nx *= 1.0 + (aspect - 1.0) * roundness;
    }
    let p = if roundness < 0.0 {
        2.0 + (-roundness) * 6.0
    } else {
        2.0
    };
    (nx.abs().powf(p) + ny.abs().powf(p)).powf(1.0 / p) / 2.0f32.powf(1.0 / p)
}

/// Vignette per-pixel blend, donor (`color.rs:216`). `c` and `target` are both
/// straight sRGB 0..1 (the donor's `lerp3(enc(c), target, ..)` runs in encoded
/// space on any Octavius buffer, because Octavius stores sRGB already).
pub fn vignette_mix(c: [f32; 3], target: [f32; 3], edge: f32, amount: f32) -> [f32; 3] {
    super::stylize::lerp3(c, target, edge * amount.abs())
}

/// Negative Amount darkens towards `color`; positive Amount lightens towards
/// white (donor `color.rs:202`).
pub fn vignette_target(amount: f32, color: [f32; 3]) -> [f32; 3] {
    if amount < 0.0 {
        color
    } else {
        [1.0; 3]
    }
}

// ──────────────────────────────────────────────── Cineon (`color.rs:398`)

/// Kodak Cineon printing-density conversion, verbatim donor `cineon_value`
/// (`color.rs:410-436`). `v` is sRGB 0..1; mode 0 = Log→Linear,
/// 1 = Linear→Log, 2 = Log→Log. `black`/`white` are 10-bit code values,
/// `ib`/`iw` are 0..1 internal points, `roll` is a 0..1 highlight rolloff.
#[allow(clippy::too_many_arguments)]
pub fn cineon_value(
    v: f32,
    mode: u32,
    black: f32,
    white: f32,
    ib: f32,
    iw: f32,
    gamma: f32,
    roll: f32,
) -> f32 {
    let k = 0.002 / 0.6;
    let offset = 10f32.powf((black - white) * k);
    match mode {
        0 => {
            let code = v * 1023.0;
            let linv = ((10f32.powf((code - white) * k) - offset) / (1.0 - offset)).max(0.0);
            let mut o = linv.powf(1.0 / gamma);
            o = ib + o * (iw - ib);
            let r0 = 1.0 - roll;
            if roll > 1e-4 && o > r0 {
                o = r0 + roll * (1.0 - (-(o - r0) / roll).exp());
            }
            o.clamp(0.0, 1.0)
        }
        1 => {
            let d = ((v - ib) / (iw - ib).max(1e-4)).clamp(0.0, 1.0);
            let linv = d.powf(gamma);
            let code = white + (linv * (1.0 - offset) + offset).max(1e-6).log10() / k;
            (code / 1023.0).clamp(0.0, 1.0)
        }
        _ => {
            let code = v * 1023.0;
            (((code - black) / (white - black)) * (685.0 - 95.0) + 95.0) / 1023.0
        }
    }
}

// ──────────────────────────────────────────────────── Noise (`color.rs:439`)

/// Donor grain hash, verbatim `hash3` (`filmcraft-main/crates/render/src/
/// effects.rs:80-86`): the plane seed is ADDED to the frame index before the
/// final mix (`z = frame + seed`), not XORed under a separate constant.
/// Callers pass donor seeds 0 / 7777 / 99991 (`vfx/color.rs:457-459`).
pub fn grain_hash(gx: usize, gy: usize, frame: u64, seed: u64) -> f32 {
    let z = frame.wrapping_add(seed);
    let mut h = (gx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (gy as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ z.wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    ((h >> 40) as f32) / ((1u64 << 24) as f32)
}

/// Centered noise value in −0.5..0.5 (donor `hash3(gx, gy, z) - 0.5`).
pub fn grain_offset(gx: usize, gy: usize, frame: u64, seed: u64) -> f32 {
    grain_hash(gx, gy, frame, seed) - 0.5
}

/// Frame index for a grain seed, donor (`color.rs:447`): `seconds * 30`.
pub fn grain_frame_index(seconds: f64) -> u64 {
    (seconds * 30.0) as u64
}

/// Grain cell size in pixels (donor `color.rs:446`): `max(grain_size, 1)`
/// scaled by `px_scale` (1 here), floored at 1 px.
pub fn grain_cell_px(grain_size: f32) -> f32 {
    grain_size.max(1.0).max(1.0)
}

/// Grain-cell coordinates for a pixel (donor `color.rs:456`).
pub fn grain_cell(x: usize, y: usize, grain: f32) -> (usize, usize) {
    ((x as f32 / grain) as usize, (y as f32 / grain) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gray_endpoints_match_donor() {
        assert!((donor_gray(0.0, 0.0, 0.0) - 0.0).abs() < 1e-6);
        assert!((donor_gray(1.0, 1.0, 1.0) - 1.0).abs() < 1e-3);
        // EOTF round-trips: uniform gray maps to itself.
        assert!((donor_gray(0.5, 0.5, 0.5) - 0.5).abs() < 1e-6);
        // Pure red: linear luma 0.2126 re-encoded â‰ˆ 0.499 â€” proving the
        // linear-light path (naive sRGB luma would give 0.2126).
        let g = donor_gray(1.0, 0.0, 0.0);
        assert!((g - 0.499).abs() < 0.01, "got {g}");
    }

    #[test]
    fn color_pass_keeps_near_key() {
        assert!(color_pass_keep(
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            0.1,
            false
        ));
        assert!(!color_pass_keep(
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            0.1,
            false
        ));
        assert!(!color_pass_keep(
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            0.1,
            true
        ));
    }

    #[test]
    fn logo_ratio_is_zero_on_background_one_off_it() {
        assert_eq!(logo_foreground_ratio([1.0, 1.0, 1.0], [1.0, 1.0, 1.0]), 0.0);
        assert_eq!(logo_foreground_ratio([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), 1.0);
    }
}
