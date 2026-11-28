//! Autodesk `.3dl` parsing/writing for [`super::Lut`].
//! Adopted verbatim from FilmCraft `crates/color/src/lut.rs`.

use std::fmt::Write as _;

use super::{bit_max, floats, Lut, Lut1d, Lut3d};

impl Lut {
    /// Parse an Autodesk `.3dl`.
    pub fn parse_3dl(text: &str) -> Result<Lut, String> {
        let mut mesh: Option<Vec<f32>> = None;
        let mut out_bits: Option<u32> = None;
        let mut rows: Vec<[f32; 3]> = Vec::new();
        for (ln, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let err = |m: &str| format!("line {}: {m}", ln + 1);
            let first = line.split_whitespace().next().unwrap_or("");
            if first.eq_ignore_ascii_case("3DMESH") || first.eq_ignore_ascii_case("LUT8") || first.eq_ignore_ascii_case("GAMMA") {
                continue;
            }
            if first.eq_ignore_ascii_case("Mesh") {
                let v: Vec<u32> = line.split_whitespace().skip(1).filter_map(|x| x.parse().ok()).collect();
                if v.len() == 2 {
                    out_bits = Some(v[1]);
                }
                continue;
            }
            let v = floats(line).map_err(|e| err(&e))?;
            if mesh.is_none() {
                if v.len() < 2 {
                    return Err(err("expected the input mesh line"));
                }
                mesh = Some(v);
                continue;
            }
            if v.len() != 3 {
                return Err(err("data rows need 3 values"));
            }
            rows.push([v[0], v[1], v[2]]);
        }
        let mesh = mesh.ok_or("empty .3dl")?;
        let n = mesh.len();
        if rows.len() != n * n * n {
            return Err(format!("expected {}³ = {} rows, found {}", n, n * n * n, rows.len()));
        }
        if mesh.windows(2).any(|w| w[1] <= w[0]) {
            return Err("input mesh must increase".into());
        }
        let in_max = bit_max(mesh[n - 1]);
        let peak = rows.iter().flat_map(|r| r.iter()).fold(0f32, |a, b| a.max(*b));
        let out_max = match out_bits {
            Some(b) if (8..=16).contains(&b) => ((1u32 << b) - 1) as f32,
            _ => bit_max(peak),
        };
        // blue fastest in the file → red fastest in memory
        let mut data = vec![[0f32; 3]; n * n * n];
        for (i, r) in rows.iter().enumerate() {
            let (ri, gi, bi) = (i / (n * n), (i / n) % n, i % n);
            data[ri + gi * n + bi * n * n] = [r[0] / out_max, r[1] / out_max, r[2] / out_max];
        }
        let lo = mesh[0] / in_max;
        let hi = mesh[n - 1] / in_max;
        let uniform = mesh.iter().enumerate().all(|(i, m)| (m - (mesh[0] + (mesh[n - 1] - mesh[0]) * i as f32 / (n - 1) as f32)).abs() <= 1.0);
        let shaper = (!uniform).then(|| {
            // piecewise-linear map from input value to the mesh index, as a 1D shaper
            let size = 4096;
            let data = (0..size)
                .map(|k| {
                    let x = k as f32 / (size - 1) as f32 * in_max;
                    let j = mesh.iter().position(|m| *m > x).unwrap_or(n).clamp(1, n - 1);
                    let t = ((x - mesh[j - 1]) / (mesh[j] - mesh[j - 1])).clamp(0.0, 1.0);
                    [((j - 1) as f32 + t) / (n - 1) as f32; 3]
                })
                .collect();
            Lut1d { domain_min: [0.0; 3], domain_max: [1.0; 3], data }
        });
        let (dmin, dmax) = if uniform { ([lo; 3], [hi; 3]) } else { ([0.0; 3], [1.0; 3]) };
        Ok(Lut { title: String::new(), shaper, cube: Some(Lut3d { title: String::new(), size: n, domain_min: dmin, domain_max: dmax, data }) })
    }

    /// Write a `.3dl` (10-bit input mesh, 12-bit output). Shapers are baked into the cube.
    pub fn to_3dl(&self) -> Result<String, String> {
        let cube = self.baked_cube(33)?;
        let n = cube.size;
        let mut s = String::from("# written by FilmCraft\n");
        if !self.title.is_empty() {
            let _ = writeln!(s, "# {}", self.title);
        }
        let mesh: Vec<String> = (0..n).map(|i| ((i as f64 * 1023.0 / (n - 1) as f64).round() as u32).to_string()).collect();
        let _ = writeln!(s, "{}", mesh.join(" "));
        let q = |v: f32| (v.clamp(0.0, 1.0) * 4095.0).round() as u32;
        for r in 0..n {
            for g in 0..n {
                for b in 0..n {
                    let v = cube.at(r, g, b);
                    let _ = writeln!(s, "{} {} {}", q(v[0]), q(v[1]), q(v[2]));
                }
            }
        }
        Ok(s)
    }
}
