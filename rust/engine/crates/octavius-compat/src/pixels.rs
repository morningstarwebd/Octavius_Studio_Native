//! Pixel-format adapters: Octavius RGBA `u8` sRGB straight-alpha <->
//! donor linear-light premultiplied `f32`.
//!
//! Boundary facts (verified):
//! * Octavius frame boundary is RGBA `u8`
//!   (`rust/export/crates/renderer/src/lib.rs:25-29`); the renderer emits
//!   straight alpha (`rust/export/crates/muxer/profiles.rs:111-116`).
//! * Donor working image is premultiplied linear-light RGBA `f32`
//!   (`filmcraft-main/crates/render/src/image.rs:1`), decoded with explicit
//!   `ColorInfo` (`filmcraft-main/crates/color/src/lib.rs:5-6`).
//!
//! Per-kernel rule (review correction 2): the donor header states that
//! colour-grading math runs on display-encoded straight colour where artists
//! expect it, linear light elsewhere
//! (`filmcraft-main/crates/render/src/effects.rs:1-6`). The matrix must record
//! one [`PixelNeeds`] per kernel; the caller picks the matching converter.
//! Mask blending of original vs processed must happen in a single
//! representation — never mix.

/// What a donor kernel needs at its boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelNeeds {
    /// Linear-light premultiplied `f32` (spatial warps, blurs, composites —
    /// e.g. Twirl `filmcraft-main/crates/render/src/effects.rs:209-224`).
    LinearPremult,
    /// Display-encoded (sRGB) straight colour (grading math — contrast,
    /// levels, posterize — per the donor header above).
    DisplayStraight,
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Octavius RGBA `u8` straight -> linear-light premultiplied `f32`.
///
/// Mirrors donor ingest (`Rgba8: lut * a`,
/// `filmcraft-main/crates/frame/src/lib.rs:335-338`).
pub fn srgb_u8_straight_to_linear_premult(rgba: &[u8]) -> Vec<f32> {
    assert_eq!(
        rgba.len() % 4,
        0,
        "pixel buffer must hold whole RGBA pixels"
    );
    rgba.chunks_exact(4)
        .flat_map(|px| {
            let a = px[3] as f32 / 255.0;
            [0, 1, 2]
                .map(|i| srgb_to_linear(px[i] as f32 / 255.0) * a)
                .into_iter()
                .chain([a])
        })
        .collect()
}

/// Linear-light premultiplied `f32` -> Octavius RGBA `u8` straight.
///
/// Fully transparent pixels become `[0,0,0,0]`; otherwise un-premultiplies
/// before encoding. Mirrors `linear_premul_to_srgb8`
/// (`filmcraft-main/crates/frame/src/lib.rs:507-520`).
pub fn linear_premult_to_srgb_u8_straight(px: &[f32]) -> Vec<u8> {
    assert_eq!(px.len() % 4, 0, "pixel buffer must hold whole RGBA pixels");
    px.chunks_exact(4)
        .flat_map(|p| {
            let a = p[3].clamp(0.0, 1.0);
            if a <= 0.0 {
                [0, 0, 0, 0]
            } else {
                let rgb = [p[0] / a, p[1] / a, p[2] / a]
                    .map(|c| (linear_to_srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u8);
                [rgb[0], rgb[1], rgb[2], (a * 255.0).round() as u8]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_pixels_stay_transparent() {
        let out = linear_premult_to_srgb_u8_straight(&[0.5, 0.2, 0.1, 0.0]);
        assert_eq!(out, vec![0, 0, 0, 0]);
    }

    #[test]
    fn opaque_grey_round_trips() {
        let src = vec![128, 128, 128, 255];
        let back = linear_premult_to_srgb_u8_straight(&srgb_u8_straight_to_linear_premult(&src));
        assert!(
            back.iter()
                .zip(src.iter())
                .all(|(a, b)| a.abs_diff(*b) <= 1),
            "round-trip drifted: {back:?}"
        );
    }

    #[test]
    fn semi_transparent_edge_preserves_ratio() {
        // 50% red over transparent: converting there and back must keep red
        // dominant and alpha at ~128, not bleed to black or white.
        let src = vec![255, 0, 0, 128];
        let back = linear_premult_to_srgb_u8_straight(&srgb_u8_straight_to_linear_premult(&src));
        assert!(back[0] > 200, "red channel collapsed: {back:?}");
        assert!(back[1] < 40 && back[2] < 40, "spill introduced: {back:?}");
        assert!((back[3] as i16 - 128).abs() <= 1, "alpha shifted: {back:?}");
    }

    #[test]
    fn black_and_white_endpoints_exact() {
        assert_eq!(
            linear_premult_to_srgb_u8_straight(&srgb_u8_straight_to_linear_premult(&[
                0, 0, 0, 255
            ])),
            vec![0, 0, 0, 255]
        );
        assert_eq!(
            linear_premult_to_srgb_u8_straight(&srgb_u8_straight_to_linear_premult(&[
                255, 255, 255, 255
            ])),
            vec![255, 255, 255, 255]
        );
    }
}
