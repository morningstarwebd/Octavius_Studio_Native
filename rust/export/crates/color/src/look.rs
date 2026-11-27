//! Creative Look transforms owned by Octavius.
//!
//! These five looks were previously CSS-only preview decoration
//! (`apps/editor-ui/.../color.ts`). Their exact CSS filter strings were
//! audited in `docs/missing-pieces/11_CREATIVE_LOOK_NATIVE_EQUIVALENCE_AUDIT.md`
//! and are reproduced here as native math on **display-encoded 0..1 RGB** —
//! the same domain as the Lumetri stage that calls this module.
//!
//! No FilmCraft code is involved. `code()` maps a semantic ID from the
//! canonical `CREATIVE_LOOK_OPTIONS` authority to an internal shader selector;
//! the number is never a persisted identity or a UI value. Unknown IDs fail
//! closed to identity.

use crate::spaces::apply3;

/// Semantic IDs with a native implementation in this module.
pub const IMPLEMENTED_IDS: [&str; 5] = [
    "cinematic",
    "vintage",
    "vibrant",
    "muted",
    "high-contrast",
];

/// Internal shader selector. 0 is identity; 1..5 are matched by name below
/// and must never be derived from an option-list position.
pub fn code(id: &str) -> u8 {
    match id {
        "cinematic" => 1,
        "vintage" => 2,
        "vibrant" => 3,
        "muted" => 4,
        "high-contrast" => 5,
        _ => 0,
    }
}

#[inline]
fn clamp01(v: f32) -> f32 {
    if !v.is_finite() {
        return 0.0;
    }
    v.clamp(0.0, 1.0)
}

#[inline]
fn clamp_rgb(c: [f32; 3]) -> [f32; 3] {
    [clamp01(c[0]), clamp01(c[1]), clamp01(c[2])]
}

#[inline]
fn brightness(k: f32, c: [f32; 3]) -> [f32; 3] {
    clamp_rgb([c[0] * k, c[1] * k, c[2] * k])
}

#[inline]
fn contrast(k: f32, c: [f32; 3]) -> [f32; 3] {
    clamp_rgb([
        (c[0] - 0.5) * k + 0.5,
        (c[1] - 0.5) * k + 0.5,
        (c[2] - 0.5) * k + 0.5,
    ])
}

/// CSS `saturate(k)` matrix, Rec.709 luma weights.
fn saturate(k: f32, c: [f32; 3]) -> [f32; 3] {
    let m = [
        [0.213 + 0.787 * k, 0.715 - 0.715 * k, 0.072 - 0.072 * k],
        [0.213 - 0.213 * k, 0.715 + 0.285 * k, 0.072 - 0.072 * k],
        [0.213 - 0.213 * k, 0.715 - 0.715 * k, 0.072 + 0.928 * k],
    ];
    clamp_rgb(apply3(&m, c))
}

/// CSS `sepia(k)` matrix = identity lerped toward the full sepia matrix.
fn sepia(k: f32, c: [f32; 3]) -> [f32; 3] {
    let full = [
        [0.393, 0.769, 0.189],
        [0.349, 0.686, 0.168],
        [0.272, 0.534, 0.131],
    ];
    let mut m = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let identity = if i == j { 1.0 } else { 0.0 };
            m[i][j] = identity + (full[i][j] - identity) * k;
        }
    }
    clamp_rgb(apply3(&m, c))
}

/// Apply one look at full strength. Operations compose left to right exactly
/// as the audited CSS filter string, with a clamp after each operation.
fn full(code: u8, c: [f32; 3]) -> [f32; 3] {
    match code {
        // contrast(1.15) saturate(0.85) sepia(0.12)
        1 => sepia(0.12, saturate(0.85, contrast(1.15, c))),
        // sepia(0.5) contrast(0.9) saturate(0.8) brightness(1.05)
        2 => brightness(1.05, saturate(0.8, contrast(0.9, sepia(0.5, c)))),
        // saturate(1.5) contrast(1.15)
        3 => contrast(1.15, saturate(1.5, c)),
        // saturate(0.6) contrast(1.1)
        4 => contrast(1.1, saturate(0.6, c)),
        // contrast(1.4) brightness(1.1)
        5 => brightness(1.1, contrast(1.4, c)),
        _ => clamp_rgb(c),
    }
}

/// Blend the look into the source in the display-encoded domain.
/// `0` = identity, `50` = half strength, `100` = full look. Non-finite or
/// out-of-range values fail closed to identity.
pub fn apply_code(look_code: u8, intensity: f32, c: [f32; 3]) -> [f32; 3] {
    if look_code == 0 || !intensity.is_finite() {
        return clamp_rgb(c);
    }
    let k = (intensity / 100.0).clamp(0.0, 1.0);
    if k <= 0.0 {
        return clamp_rgb(c);
    }
    let looked = full(look_code, c);
    clamp_rgb([
        c[0] + (looked[0] - c[0]) * k,
        c[1] + (looked[1] - c[1]) * k,
        c[2] + (looked[2] - c[2]) * k,
    ])
}

/// Convenience: resolve a semantic ID and apply the look.
pub fn apply(id: &str, intensity: f32, c: [f32; 3]) -> [f32; 3] {
    apply_code(code(id), intensity, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLES: [[f32; 3]; 6] = [
        [0.501_960_8, 0.501_960_8, 0.501_960_8], // neutral grey #808080
        [1.0, 0.0, 0.0],                          // saturated red
        [0.101_960_78, 0.101_960_78, 0.101_960_78], // shadow #1a1a1a
        [0.4, 0.4, 0.4],                          // midtone #666666
        [0.901_960_8, 0.901_960_8, 0.901_960_8], // highlight #e6e6e6
        [0.776_470_6, 0.525_490_2, 0.258_823_5], // skin #c68642
    ];

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn semantic_ids_resolve_to_stable_distinct_selectors() {
        let codes: Vec<u8> = IMPLEMENTED_IDS.iter().map(|id| code(id)).collect();
        assert_eq!(codes, vec![1, 2, 3, 4, 5]);
        assert_eq!(code("none"), 0);
        assert_eq!(code("bw"), 0, "unimplemented look must fail closed");
        assert_eq!(code("made-up"), 0);
        assert_eq!(code(""), 0);
    }

    #[test]
    fn intensity_zero_and_unknown_are_identity() {
        for s in SAMPLES {
            for c in 1..=5 {
                let out = apply_code(c, 0.0, s);
                for i in 0..3 {
                    assert!(near(out[i], s[i]), "intensity 0 must be identity");
                }
            }
            let out = apply("made-up", 100.0, s);
            for i in 0..3 {
                assert!(near(out[i], s[i]), "unknown id must be identity");
            }
            let out = apply_code(1, f32::NAN, s);
            for i in 0..3 {
                assert!(near(out[i], s[i]), "non-finite intensity must fail closed");
            }
        }
    }

    #[test]
    fn intensity_fifty_is_the_display_encoded_midpoint() {
        for s in SAMPLES {
            for c in 1..=5 {
                let lo = apply_code(c, 0.0, s);
                let hi = apply_code(c, 100.0, s);
                let mid = apply_code(c, 50.0, s);
                for i in 0..3 {
                    assert!(near(mid[i], (lo[i] + hi[i]) * 0.5), "blend must be linear");
                }
            }
        }
    }

    #[test]
    fn full_looks_match_the_audited_css_values() {
        // Grey is invariant under every saturate/sepia/hue matrix, so these
        // two cases isolate contrast and brightness exactly.
        let grey = SAMPLES[0];
        let vibrant = apply("vibrant", 100.0, grey);
        assert!(near(vibrant[0], (grey[0] - 0.5) * 1.15 + 0.5));
        let hc = apply("high-contrast", 100.0, grey);
        let expected = ((grey[0] - 0.5) * 1.4 + 0.5) * 1.1;
        assert!(near(hc[0], expected));

        // Saturated red through `muted`: saturate(0.6) then contrast(1.1).
        let red = apply("muted", 100.0, [1.0, 0.0, 0.0]);
        assert!(near(red[0], ((0.213 + 0.787 * 0.6 - 0.5) * 1.1) + 0.5));
        assert!(near(red[1], ((0.213 - 0.213 * 0.6 - 0.5) * 1.1) + 0.5));
        assert!(near(red[2], red[1]));
    }

    #[test]
    fn all_looks_are_finite_and_bounded_on_every_sample() {
        for s in SAMPLES {
            for c in 1..=5 {
                for k in [0.0, 25.0, 50.0, 75.0, 100.0, 200.0, f32::NAN] {
                    let out = apply_code(c, k, s);
                    for i in 0..3 {
                        assert!(out[i].is_finite());
                        assert!((0.0..=1.0).contains(&out[i]));
                    }
                }
            }
        }
    }
}
