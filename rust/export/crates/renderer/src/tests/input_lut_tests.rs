//! Evidence that the adopted FilmCraft colour science is actually wired into
//! the Lumetri pixel path, not just present as an unused crate.

use super::*;

/// S-Log3 18 % grey in the renderer's sRGB-byte signal space: donor spec code
/// 420/1023, converted to limited-range normalised signal
/// `(420 - 64) / 876 ≈ 0.4064`, i.e. byte 104.
const SLOG3_MID_GREY_BYTE: u8 = 104;

#[test]
fn input_lut_applies_a_real_log_to_rec709_transform() {
    let mut plain = [SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, 255];
    apply_lumetri_full(&mut plain, 1, 1, &EffectParams::default());

    let mut p = EffectParams::default();
    p.lumetri_input_lut = ner_color::builtin::input_lut_index("sony-slog") as f32;
    let mut graded = [SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, 255];
    apply_lumetri_full(&mut graded, 1, 1, &p);

    // Donor `log_to_rec709` maps S-Log3 18 % grey to ≈ linear 0.18, i.e.
    // sRGB byte ≈ 118. The untransformed byte stays at 104.
    assert!(
        graded[0] > plain[0] + 5,
        "Input LUT must change pixels: plain={} graded={}",
        plain[0],
        graded[0]
    );
    assert_eq!(graded[3], 255, "alpha must be untouched");
}

#[test]
fn input_lut_fails_closed_for_unknown_and_unsupported_values() {
    let mut plain = [SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, 255];
    apply_lumetri_full(&mut plain, 1, 1, &EffectParams::default());

    // Out-of-range index and a legacy wire value with no donor curve both
    // resolve to identity — never an approximation of another camera curve.
    for index in [999.0, ner_color::builtin::input_lut_index("red-log") as f32] {
        let mut p = EffectParams::default();
        p.lumetri_input_lut = index;
        let mut out = [SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, SLOG3_MID_GREY_BYTE, 255];
        apply_lumetri_full(&mut out, 1, 1, &p);
        assert_eq!(out, plain, "index {index} must be identity");
    }
}
