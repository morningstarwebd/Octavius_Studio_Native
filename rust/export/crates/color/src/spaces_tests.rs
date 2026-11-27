//! Donor parity tests for `spaces.rs`, kept verbatim from FilmCraft
//! `crates/color/src/spaces.rs` (dual MIT/Apache-2.0).

use super::spaces::*;
use super::*;

#[test]
fn bt709_npm_matches_published_matrix() {
    // ITU-R BT.709 / sRGB RGB→XYZ (IEC 61966-2-1 rounds to 4 places).
    let m = Gamut::Bt709.to_xyz();
    let want = [[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]];
    for i in 0..3 {
        for j in 0..3 {
            assert!((m[i][j] - want[i][j]).abs() < 1e-4, "{i}{j}: {}", m[i][j]);
        }
    }
    // BT.2020 luma coefficients (BT.2020-2 table 4).
    let l = Gamut::Bt2020.luma();
    assert!((l[0] - 0.2627).abs() < 1e-4 && (l[1] - 0.6780).abs() < 1e-4 && (l[2] - 0.0593).abs() < 1e-4);
}

#[test]
fn bt2020_to_709_matches_bt2087() {
    // ITU-R BT.2087-0, linear BT.2020 → BT.709 (inverse of the published 709→2020 matrix).
    let m = gamut_matrix(Gamut::Bt709, Gamut::Bt2020);
    let want = [[0.6274, 0.3293, 0.0433], [0.0691, 0.9195, 0.0114], [0.0164, 0.0880, 0.8956]];
    for i in 0..3 {
        for j in 0..3 {
            assert!((m[i][j] - want[i][j]).abs() < 1e-4, "{i}{j}: {}", m[i][j]);
        }
    }
    // white maps to white for every gamut pair
    for a in [Gamut::SGamut3Cine, Gamut::Awg4, Gamut::CinemaGamut, Gamut::DGamut, Gamut::VGamut] {
        let w = mul_vec(&gamut_matrix(a, Gamut::Bt709), [1.0, 1.0, 1.0]);
        assert!(w.iter().all(|v| (v - 1.0).abs() < 1e-9), "{a:?}: {w:?}");
        let back = mul(&gamut_matrix(Gamut::Bt709, a), &gamut_matrix(a, Gamut::Bt709));
        for i in 0..3 {
            for j in 0..3 {
                assert!((back[i][j] - IDENTITY[i][j]).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn ids_parse() {
    for c in ColorSpace::ALL {
        assert_eq!(ColorSpace::parse(c.id()), Some(c));
        assert_eq!(ColorSpace::parse(c.label()), Some(c));
    }
    assert_eq!(WorkingSpace::parse("Rec. 2100 PQ"), Some(WorkingSpace::Rec2100Pq));
    assert_eq!(WorkingSpace::parse("rec709"), Some(WorkingSpace::Rec709));
    let hdr = ColorInfo { transfer: Transfer::Hlg, primaries: Primaries::Bt2020, ..ColorInfo::REC709 };
    assert_eq!(ColorSpace::from_info(&hdr), ColorSpace::Rec2100Hlg);
    assert_eq!(ColorSpace::from_info(&ColorInfo::REC709), ColorSpace::Rec709);
}
