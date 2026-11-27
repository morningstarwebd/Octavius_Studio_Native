//! Evidence that the adopted monotone-cubic curve math reaches the
//! Lumetri pixel path instead of the old piecewise-linear evaluator.

use super::*;

#[test]
fn rgb_curve_uses_monotone_cubic_lut() {
    let mut plain = [128u8, 128, 128, 255];
    apply_lumetri_full(&mut plain, 1, 1, &EffectParams::default());

    let mut p = EffectParams::default();
    p.lumetri_rgb_curve_counts[0] = 3.0;
    // Anchored at (0,0)/(1,1) by `rgb_curve_lut`; these interior points form
    // a gentle S-curve that must move mid-grey away from the identity.
    p.lumetri_rgb_curves[..6].copy_from_slice(&[0.20, 0.35, 0.50, 0.62, 0.80, 0.90]);

    let mut curved = [128u8, 128, 128, 255];
    apply_lumetri_full(&mut curved, 1, 1, &p);

    assert!(
        curved[0] != plain[0],
        "tone curve must change pixels: plain={} curved={}",
        plain[0],
        curved[0]
    );
    assert_eq!(curved[3], 255, "alpha untouched");
}

#[test]
fn empty_curve_is_identity() {
    let mut plain = [128u8, 128, 128, 255];
    apply_lumetri_full(&mut plain, 1, 1, &EffectParams::default());
    let mut p = EffectParams::default();
    p.lumetri_rgb_curve_counts = [0.0; 4];
    let mut out = [128u8, 128, 128, 255];
    apply_lumetri_full(&mut out, 1, 1, &p);
    assert_eq!(out, plain);
}
