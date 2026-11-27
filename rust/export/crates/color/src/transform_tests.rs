//! Donor parity tests for `transform.rs`, kept verbatim from FilmCraft
//! `crates/color/src/transform.rs` (dual MIT/Apache-2.0).

use super::transform::*;
use super::*;
use crate::log::{Domain, normalized_from_signal};
use crate::spaces::WorkingSpace;

fn hdr(w: WorkingSpace) -> ColorPipeline {
    ColorPipeline { working: w, wide_gamut: false, auto_tone_map: true }
}

#[test]
fn channel_roundtrips_every_curve() {
    for cs in ColorSpace::ALL {
        for range in [Range::Limited, Range::Full] {
            for i in 1..100 {
                let v = i as f64 / 100.0;
                if cs == ColorSpace::AppleLog && domain_value(v, range, Domain::Ire) < 0.0 {
                    continue; // Apple Log has no code values below its black floor
                }
                let l = decode_channel(v, cs.curve(), range);
                let back = encode_channel(l, cs.curve(), range);
                assert!((back - v).abs() < 2e-4, "{cs:?} {range:?}: {v} → {l} → {back}");
            }
        }
    }
}

#[test]
fn pq_and_hlg_reference_white() {
    // PQ 58 % ≈ 203 cd/m² (BT.2408 table 1) → 1.0
    let pq203 = pq_inverse_eotf(203.0 / 10_000.0) as f64;
    assert!((pq203 - 0.58).abs() < 0.002, "{pq203}");
    assert!((decode_channel(pq203, Curve::Pq, Range::Full) - 1.0).abs() < 1e-3);
    // HLG 75 % on a 1000 cd/m² display ≈ 203 cd/m² (BT.2408) → ≈ 1.0 working
    let t = InputTransform::new(ColorSpace::Rec2100Hlg, Range::Full, &hdr(WorkingSpace::Rec2100Hlg), None);
    let w = t.convert([0.75, 0.75, 0.75]);
    assert!((w[0] - 1.0).abs() < 0.01, "{w:?}");
    let o = OutputTransform::new(&hdr(WorkingSpace::Rec2100Hlg), ColorSpace::Rec2100Hlg);
    let e = o.encode(w);
    assert!((e[0] - 0.75).abs() < 1e-3, "{e:?}");
    let o = OutputTransform::new(&hdr(WorkingSpace::Rec2100Pq), ColorSpace::Rec2100Pq);
    assert!((o.encode([1.0; 3])[1] as f64 - pq203).abs() < 1e-4);
}

#[test]
fn eetf_properties() {
    // identity below the knee, continuous, monotone, hits the target peak
    let (s, d) = (1000.0, 203.0);
    assert!((bt2390_eetf(1.0, s, d) - 1.0).abs() < 1e-3);
    assert!((bt2390_eetf(s, s, d) - d).abs() < 0.5);
    let mut prev = 0.0;
    for i in 1..=1000 {
        let y = bt2390_eetf(i as f64, s, d);
        assert!(y >= prev - 1e-3 && y <= d + 0.05, "{i}: {y}");
        prev = y;
    }
    let rw = bt2390_eetf(203.0, s, d) / 203.0;
    assert!((0.7..0.9).contains(&rw), "{rw}");
    assert_eq!(bt2390_eetf(500.0, 203.0, 1000.0), 500.0f64.min(1000.0));
}

#[test]
fn tone_map_preserves_hue_and_maps_peak() {
    let tm = ToneMap::new(1000.0, 203.0);
    let c = [4.0f32, 2.0, 1.0];
    let o = tm.apply(c);
    assert!((o[0] / o[1] - 2.0).abs() < 1e-4 && (o[1] / o[2] - 2.0).abs() < 1e-4);
    let peak = tm.apply([1000.0 / 203.0; 3]);
    assert!((peak[0] - 1.0).abs() < 0.01, "{peak:?}");
    let dark = tm.apply([0.05; 3]);
    assert!((dark[0] - 0.05).abs() < 1e-3);
}

#[test]
fn gamut_compression() {
    // in-gamut colours are untouched
    for c in [[0.5f32, 0.4, 0.3], [1.0, 0.25, 0.25], [0.2, 0.2, 0.2]] {
        assert_eq!(gamut_compress(c), c);
    }
    // anything up to the limit comes back inside, hue order kept
    let o = gamut_compress([1.0, -0.2, 0.3]);
    assert!(o.iter().all(|v| *v >= 0.0), "{o:?}");
    assert!(o[0] > o[2] && o[2] > o[1]);
    // continuity at the threshold
    let a = gamut_compress([1.0, 0.2001, 0.5]);
    assert!((a[1] - 0.2001).abs() < 1e-3);
}

#[test]
fn log_sources_land_sensibly_in_rec709() {
    for cs in ColorSpace::ALL.into_iter().filter(|c| c.is_log()) {
        let Curve::Log(curve) = cs.curve() else { unreachable!() };
        let grey = normalized_from_signal(curve.encode(0.18), Range::Limited, curve.domain()) as f32;
        let t = InputTransform::new(cs, Range::Limited, &ColorPipeline::REC709, None);
        let g = t.convert([grey; 3]);
        assert!(g.iter().all(|v| (v - 0.18).abs() < 0.01), "{cs:?}: {g:?}");
        let red = t.convert([0.9, grey, grey]);
        assert!(red.iter().all(|v| *v >= -1e-6) && red.iter().all(|v| *v <= 1.0 + 1e-4), "{cs:?}: {red:?}");
        let disp = log_to_rec709(cs, [grey; 3], Range::Limited);
        assert!((disp[0] - linear_to_srgb(0.18)).abs() < 0.02);
    }
}

#[test]
fn sdr_in_hdr_keeps_values_and_display_tone_maps() {
    let pipe = hdr(WorkingSpace::Rec2100Pq);
    let t = InputTransform::new(ColorSpace::Rec709, Range::Limited, &pipe, None);
    let w = t.convert([1.0, 1.0, 1.0]);
    assert!(w.iter().all(|v| (v - 1.0).abs() < 1e-4), "709 white = reference white: {w:?}");
    let red = t.convert([1.0, 0.0, 0.0]);
    // 709 red in 2020 (BT.2087)
    assert!((red[0] - 0.6274).abs() < 1e-3 && (red[1] - 0.0691).abs() < 1e-3 && (red[2] - 0.0164).abs() < 1e-3);
    let d = OutputTransform::display(&pipe);
    let back = d.apply(red);
    assert!((back[0] - 0.8).abs() < 0.2 && back[1].abs() < 1e-4 && back[2].abs() < 1e-4, "{back:?}");
    // a BT.2020-only green is desaturated into 709 keeping its luminance
    let g = d.apply([0.0, 0.5, 0.0]);
    assert!(g.iter().all(|v| *v >= 0.0) && g[1] > g[0] && g[1] > g[2], "{g:?}");
    // a 1000-nit highlight comes back at SDR peak
    let hi = d.apply([1000.0 / 203.0; 3]);
    assert!((hi[0] - 1.0).abs() < 0.01);
    // plain pipeline is an identity
    assert!(OutputTransform::display(&ColorPipeline::REC709).is_identity());
}
