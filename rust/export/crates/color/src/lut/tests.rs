//! Donor parity tests for the LUT module, kept verbatim from FilmCraft
//! `crates/color/src/lut.rs` (dual MIT/Apache-2.0).

use super::*;

/// Brute-force tetrahedral reference: find the Kuhn simplex (one of the 6
/// tetrahedra along the cell diagonal) whose barycentric coordinates are all ≥ 0.
fn brute_tetra(l: &Lut3d, rgb: [f32; 3]) -> [f32; 3] {
    let n = l.size;
    let g: Vec<f64> = (0..3).map(|c| ((rgb[c] - l.domain_min[c]) / (l.domain_max[c] - l.domain_min[c])).clamp(0.0, 1.0) as f64 * (n - 1) as f64).collect();
    let base: Vec<usize> = g.iter().map(|v| (*v as usize).min(n - 2)).collect();
    let f = [g[0] - base[0] as f64, g[1] - base[1] as f64, g[2] - base[2] as f64];
    let perms = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for p in perms {
        // vertices: 0, e_p0, e_p0+e_p1, 1
        let mut v = [[0usize; 3]; 4];
        v[1][p[0]] = 1;
        v[2] = v[1];
        v[2][p[1]] = 1;
        v[3] = [1, 1, 1];
        // solve f = a1 v1 + a2 v2 + a3 v3 (v0 = 0)
        let m = [
            [v[1][0] as f64, v[2][0] as f64, v[3][0] as f64],
            [v[1][1] as f64, v[2][1] as f64, v[3][1] as f64],
            [v[1][2] as f64, v[2][2] as f64, v[3][2] as f64],
        ];
        let a = crate::spaces::mul_vec(&crate::spaces::inverse(&m), f);
        let a0 = 1.0 - a[0] - a[1] - a[2];
        if [a0, a[0], a[1], a[2]].iter().all(|w| *w >= -1e-9) {
            let ws = [a0, a[0], a[1], a[2]];
            let mut o = [0f64; 3];
            for (k, vert) in v.iter().enumerate() {
                let c = l.at(base[0] + vert[0], base[1] + vert[1], base[2] + vert[2]);
                for ch in 0..3 {
                    o[ch] += ws[k] * c[ch] as f64;
                }
            }
            return o.map(|x| x as f32);
        }
    }
    unreachable!("point in no tetrahedron")
}

fn wild(size: usize) -> Lut3d {
    // a non-linear, non-separable LUT
    Lut3d::from_fn(size, |c| [(c[0] * c[1] + c[2].powi(2)).sin(), c[1].powf(0.45) * (1.0 - 0.3 * c[0]), (c[0] - c[2]).abs() + 0.1 * c[1]])
}

#[test]
fn tetrahedral_matches_brute_force() {
    let mut s = 12345u64;
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s % 1_000_001) as f32 / 1_000_000.0
    };
    for size in [2, 5, 17, 33] {
        let l = wild(size);
        for _ in 0..2000 {
            let c = [rnd() * 1.1 - 0.05, rnd(), rnd()];
            let a = l.apply(c);
            let b = brute_tetra(&l, c);
            for k in 0..3 {
                assert!((a[k] - b[k]).abs() < 1e-5, "size {size} {c:?}: {a:?} vs {b:?}");
            }
        }
    }
}

#[test]
fn tetrahedral_exact_on_affine_and_nodes() {
    let aff = |c: [f32; 3]| [0.2 + 0.5 * c[0] - 0.1 * c[2], 0.3 * c[1] + 0.4 * c[0], 0.9 * c[2] - 0.05];
    let l = Lut3d::from_fn(9, aff);
    for c in [[0.13, 0.77, 0.5], [0.99, 0.01, 0.42], [0.5, 0.5, 0.5]] {
        let (a, b) = (l.apply(c), aff(c));
        assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1e-5));
    }
    let w = wild(7);
    for (r, g, b) in [(0, 0, 0), (3, 5, 1), (6, 6, 6)] {
        let c = [r as f32 / 6.0, g as f32 / 6.0, b as f32 / 6.0];
        let (a, t, want) = (w.apply(c), w.apply_trilinear(c), w.at(r, g, b));
        assert!((0..3).all(|k| (a[k] - want[k]).abs() < 1e-6 && (t[k] - want[k]).abs() < 1e-6));
    }
}

#[test]
fn cube_roundtrip_3d_1d_and_shaper() {
    let mut c = wild(17);
    c.title = "wild".into();
    c.domain_min = [-0.1, 0.0, 0.0];
    c.domain_max = [1.5, 1.0, 2.0];
    let lut = Lut::from_cube(c);
    let text = lut.to_cube();
    assert!(text.contains("DOMAIN_MIN -0.1 0 0") && text.contains("LUT_3D_SIZE 17"));
    let back = Lut::parse_cube(&text).unwrap();
    assert_eq!(back.title, "wild");
    let (a, b) = (lut.cube.as_ref().unwrap(), back.cube.as_ref().unwrap());
    assert_eq!((a.size, a.domain_min, a.domain_max), (b.size, b.domain_min, b.domain_max));
    assert!(a.data.iter().zip(&b.data).all(|(x, y)| (0..3).all(|k| (x[k] - y[k]).abs() < 1e-6)));
    // 1D only
    let one = Lut {
        title: String::new(),
        shaper: Some(Lut1d { domain_min: [0.0; 3], domain_max: [1.0; 3], data: (0..1024).map(|i| [(i as f32 / 1023.0).powf(2.2); 3]).collect() }),
        cube: None,
    };
    let back = Lut::parse_cube(&one.to_cube()).unwrap();
    assert_eq!(back.shaper.as_ref().unwrap().size(), 1024);
    assert!((back.apply([0.5; 3])[0] - 0.5f32.powf(2.2)).abs() < 1e-4);
    // shaper + cube
    let both = Lut { title: "s".into(), shaper: one.shaper.clone(), cube: Some(Lut3d::identity(9)) };
    let back = Lut::parse_cube(&both.to_cube()).unwrap();
    assert!(back.shaper.is_some() && back.cube.is_some());
    assert!((back.apply([0.5; 3])[1] - 0.5f32.powf(2.2)).abs() < 1e-3);
}

#[test]
fn cube_sizes_up_to_65_and_errors() {
    let l = Lut3d::identity(65);
    let back = Lut3d::parse_cube(&l.to_cube()).unwrap();
    assert_eq!(back.size, 65);
    let v = back.apply([0.3, 0.55, 0.91]);
    assert!((v[0] - 0.3).abs() < 1e-5 && (v[1] - 0.55).abs() < 1e-5 && (v[2] - 0.91).abs() < 1e-5);
    assert!(Lut3d::parse_cube("LUT_3D_SIZE 2\n0 0 0\n").is_err());
    assert!(Lut::parse_cube("LUT_3D_SIZE 1\n0 0 0\n").is_err());
    assert!(Lut::parse_cube("TITLE \"x\"\n").is_err());
    assert!(Lut::parse_cube("LUT_3D_SIZE 2\n0 0 0\nLUT_1D_SIZE 2\n").is_err());
    assert!(Lut::parse_cube("LUT_3D_SIZE 2\nDOMAIN_MIN 1 1 1\nDOMAIN_MAX 0 0 0\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n0 0 0\n").is_err());
    // comments, blank lines, Windows newlines, inline comments
    let txt = "# hi\r\nTITLE \"t\"\r\n\r\nLUT_3D_SIZE 2 # two\r\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";
    let l = Lut3d::parse_cube(txt).unwrap();
    assert_eq!(l.apply([0.25, 0.5, 0.75]), [0.25, 0.5, 0.75]);
}

#[test]
fn threedl_roundtrip_and_orientation() {
    // a LUT that swaps red and blue, so orientation errors show
    let swap = Lut::from_cube(Lut3d::from_fn(17, |c| [c[2], c[1] * 0.5, c[0]]));
    let text = swap.to_3dl().unwrap();
    assert!(text.lines().nth(1).unwrap().starts_with("0 64 128"));
    let back = Lut::parse_3dl(&text).unwrap();
    for c in [[0.1, 0.2, 0.9], [0.8, 0.5, 0.3]] {
        let (a, b) = (swap.apply(c), back.apply(c));
        assert!((0..3).all(|k| (a[k] - b[k]).abs() < 1.0 / 4095.0 + 1e-4), "{a:?} vs {b:?}");
    }
    // hand-written 2-point Lustre file, blue fastest, 12-bit output
    let lustre = "3DMESH\nMesh 1 12\n0 1023\n0 0 0\n0 0 4095\n0 4095 0\n0 4095 4095\n4095 0 0\n4095 0 4095\n4095 4095 0\n4095 4095 4095\n";
    let l = Lut::parse_3dl(lustre).unwrap();
    let v = l.apply([0.2, 0.4, 0.6]);
    assert!((v[0] - 0.2).abs() < 1e-4 && (v[1] - 0.4).abs() < 1e-4 && (v[2] - 0.6).abs() < 1e-4, "{v:?}");
    // non-uniform mesh → shaper
    let nu = "0 100 1023\n".to_string() + &(0..27).map(|i| format!("{} {} {}\n", (i / 9) * 2047, ((i / 3) % 3) * 2047, (i % 3) * 2047)).collect::<String>();
    let l = Lut::parse_3dl(&nu).unwrap();
    assert!(l.shaper.is_some());
    let v = l.apply([100.0 / 1023.0, 0.0, 1.0]);
    assert!((v[0] - 2047.0 / 4095.0).abs() < 2e-3, "{v:?}");
    assert!(Lut::parse_3dl("0 512 1023\n1 2 3\n").is_err());
    // format sniffing
    assert!(Lut::parse(&swap.to_cube(), None).is_ok());
    assert!(Lut::parse(&text, None).is_ok());
    assert_eq!(LutFormat::from_path("a/b/Look.CUBE"), Some(LutFormat::Cube));
}
