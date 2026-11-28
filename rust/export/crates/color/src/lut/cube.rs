//! `.cube` parsing/writing for [`super::Lut`] and [`super::Lut3d`].
//! Adopted verbatim from FilmCraft `crates/color/src/lut.rs`.

use std::fmt::Write as _;

use super::{fmt6, floats, write_domain, Lut, Lut1d, Lut3d};

impl Lut3d {
    /// Parse a `.cube` file that contains a 3D table (a shaper, if present, is rejected; use
    /// [`Lut::parse_cube`] for those).
    pub fn parse_cube(text: &str) -> Result<Lut3d, String> {
        let l = Lut::parse_cube(text)?;
        match (l.shaper, l.cube) {
            (None, Some(c)) => Ok(c),
            (Some(_), _) => Err("the file has a 1D shaper; load it as a Lut".into()),
            (None, None) => Err("no 3D table".into()),
        }
    }

    pub fn to_cube(&self) -> String {
        Lut { title: self.title.clone(), shaper: None, cube: Some(self.clone()) }.to_cube()
    }
}

impl Lut {
    pub fn parse_cube(text: &str) -> Result<Lut, String> {
        let mut size1 = 0usize;
        let mut size3 = 0usize;
        let mut title = String::new();
        let mut dmin = [0.0f32; 3];
        let mut dmax = [1.0f32; 3];
        let mut range1: Option<[f32; 2]> = None;
        let mut range3: Option<[f32; 2]> = None;
        let mut rows: Vec<[f32; 3]> = Vec::new();
        for (ln, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let mut it = line.split_whitespace();
            let key = it.next().unwrap_or("");
            let err = |m: &str| format!("line {}: {m}", ln + 1);
            if key.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                if !rows.is_empty() {
                    return Err(err("keyword after table data"));
                }
                match key {
                    "TITLE" => title = line[5..].trim().trim_matches('"').to_string(),
                    "LUT_1D_SIZE" => {
                        size1 = it.next().and_then(|v| v.parse().ok()).ok_or_else(|| err("bad LUT_1D_SIZE"))?;
                        if !(2..=65536).contains(&size1) {
                            return Err(err("LUT_1D_SIZE must be 2–65536"));
                        }
                    }
                    "LUT_3D_SIZE" => {
                        size3 = it.next().and_then(|v| v.parse().ok()).ok_or_else(|| err("bad LUT_3D_SIZE"))?;
                        if !(2..=256).contains(&size3) {
                            return Err(err("LUT_3D_SIZE must be 2–256"));
                        }
                    }
                    "DOMAIN_MIN" | "DOMAIN_MAX" => {
                        let v = floats(&line[key.len()..]).map_err(|e| err(&e))?;
                        if v.len() != 3 {
                            return Err(err(&format!("{key} needs 3 values")));
                        }
                        let t = if key == "DOMAIN_MIN" { &mut dmin } else { &mut dmax };
                        t.copy_from_slice(&v);
                    }
                    "LUT_1D_INPUT_RANGE" | "LUT_3D_INPUT_RANGE" => {
                        let v = floats(&line[key.len()..]).map_err(|e| err(&e))?;
                        if v.len() != 2 {
                            return Err(err(&format!("{key} needs 2 values")));
                        }
                        let r = Some([v[0], v[1]]);
                        if key == "LUT_1D_INPUT_RANGE" { range1 = r } else { range3 = r }
                    }
                    // unknown keywords (vendor extensions) are ignored, as the spec allows
                    _ => {}
                }
                continue;
            }
            let v = floats(line).map_err(|e| err(&e))?;
            if v.len() != 3 {
                return Err(err("data rows need 3 values"));
            }
            rows.push([v[0], v[1], v[2]]);
        }
        if size1 == 0 && size3 == 0 {
            return Err("no LUT_1D_SIZE or LUT_3D_SIZE".into());
        }
        let want = size1 + size3 * size3 * size3;
        if rows.len() != want {
            return Err(format!("expected {want} table rows, found {}", rows.len()));
        }
        for d in 0..3 {
            if dmax[d] <= dmin[d] {
                return Err("DOMAIN_MAX must exceed DOMAIN_MIN".into());
            }
        }
        let both = size1 > 0 && size3 > 0;
        let dom = |r: Option<[f32; 2]>, own: bool| match r {
            Some(r) => ([r[0]; 3], [r[1]; 3]),
            None if own => (dmin, dmax),
            None => ([0.0; 3], [1.0; 3]),
        };
        let shaper = (size1 > 0).then(|| {
            let (lo, hi) = dom(range1, true);
            Lut1d { domain_min: lo, domain_max: hi, data: rows[..size1].to_vec() }
        });
        let cube = (size3 > 0).then(|| {
            // with a shaper in front, the cube sees the shaper's output (0..1 unless stated)
            let (lo, hi) = dom(range3, !both);
            Lut3d { title: title.clone(), size: size3, domain_min: lo, domain_max: hi, data: rows[size1..].to_vec() }
        });
        Ok(Lut { title, shaper, cube })
    }

    pub fn to_cube(&self) -> String {
        let mut s = String::new();
        if !self.title.is_empty() {
            let _ = writeln!(s, "TITLE \"{}\"", self.title.replace('"', "'"));
        }
        let both = self.shaper.is_some() && self.cube.is_some();
        if let Some(sh) = &self.shaper {
            let _ = writeln!(s, "LUT_1D_SIZE {}", sh.size());
            if both {
                if sh.domain_min != [0.0; 3] || sh.domain_max != [1.0; 3] {
                    let _ = writeln!(s, "LUT_1D_INPUT_RANGE {} {}", sh.domain_min[0], sh.domain_max[0]);
                }
            } else {
                write_domain(&mut s, sh.domain_min, sh.domain_max);
            }
        }
        if let Some(c) = &self.cube {
            let _ = writeln!(s, "LUT_3D_SIZE {}", c.size);
            if both {
                if c.domain_min != [0.0; 3] || c.domain_max != [1.0; 3] {
                    let _ = writeln!(s, "LUT_3D_INPUT_RANGE {} {}", c.domain_min[0], c.domain_max[0]);
                }
            } else {
                write_domain(&mut s, c.domain_min, c.domain_max);
            }
        }
        for d in self.shaper.iter().flat_map(|l| &l.data).chain(self.cube.iter().flat_map(|l| &l.data)) {
            let _ = writeln!(s, "{} {} {}", fmt6(d[0]), fmt6(d[1]), fmt6(d[2]));
        }
        s
    }
}
