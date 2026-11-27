//! Colour lookup tables: `.cube` (1D, 3D, or a 1D shaper followed by a 3D cube)
//! and Autodesk `.3dl`, parse and write, with tetrahedral 3D interpolation.
//!
//! * `.cube` follows the published "Cube LUT Specification 1.0" text format.
//!   A file with both sizes holds the 1D table first (a shaper), then the cube.
//! * `.3dl` (Lustre/Flame): optional `3DMESH`/`Mesh <in> <out>` header, one line
//!   of input mesh points, then `n³` rows with **blue changing fastest**.
//!
//! Interpolation: 1D tables linear per channel, 3D cubes tetrahedral (the cell
//! is split into six tetrahedra along its main diagonal).
//!
//! Adopted verbatim from FilmCraft `crates/color/src/lut.rs`, split into modules
//! to satisfy the Octavius 400-line file limit.

pub mod cube;
pub mod threedl;

#[cfg(test)]
mod tests;

use std::fmt::Write as _;

/// A per-channel 1D table.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut1d {
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub data: Vec<[f32; 3]>,
}

impl Lut1d {
    pub fn identity(size: usize) -> Self {
        let n = (size - 1) as f32;
        Lut1d { domain_min: [0.0; 3], domain_max: [1.0; 3], data: (0..size).map(|i| [i as f32 / n; 3]).collect() }
    }
    pub fn size(&self) -> usize {
        self.data.len()
    }
    #[inline]
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let n = self.data.len() - 1;
        let mut o = [0.0; 3];
        for c in 0..3 {
            let t = ((rgb[c] - self.domain_min[c]) / (self.domain_max[c] - self.domain_min[c])).clamp(0.0, 1.0) * n as f32;
            let i = (t as usize).min(n.saturating_sub(1));
            let f = t - i as f32;
            o[c] = self.data[i][c] + (self.data[(i + 1).min(n)][c] - self.data[i][c]) * f;
        }
        o
    }
}

/// A 3D cube, `size³` entries, red fastest.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut3d {
    pub title: String,
    pub size: usize,
    pub domain_min: [f32; 3],
    pub domain_max: [f32; 3],
    pub data: Vec<[f32; 3]>,
}

impl Lut3d {
    pub fn identity(size: usize) -> Self {
        Self::from_fn(size, |c| c)
    }

    /// Sample a colour transform on a `size³` grid over 0..1.
    pub fn from_fn(size: usize, f: impl Fn([f32; 3]) -> [f32; 3]) -> Self {
        let n = (size - 1) as f32;
        let mut data = Vec::with_capacity(size * size * size);
        for b in 0..size {
            for g in 0..size {
                for r in 0..size {
                    data.push(f([r as f32 / n, g as f32 / n, b as f32 / n]));
                }
            }
        }
        Lut3d { title: String::new(), size, domain_min: [0.0; 3], domain_max: [1.0; 3], data }
    }

    #[inline]
    pub fn at(&self, r: usize, g: usize, b: usize) -> [f32; 3] {
        self.data[r + g * self.size + b * self.size * self.size]
    }

    /// Normalised grid coordinate (0..size-1) of an input value.
    #[inline]
    fn coord(&self, v: f32, c: usize) -> f32 {
        ((v - self.domain_min[c]) / (self.domain_max[c] - self.domain_min[c])).clamp(0.0, 1.0) * (self.size - 1) as f32
    }

    /// Tetrahedral interpolation.
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let n = self.size;
        let (x, y, z) = (self.coord(rgb[0], 0), self.coord(rgb[1], 1), self.coord(rgb[2], 2));
        let (r0, g0, b0) = ((x as usize).min(n - 2), (y as usize).min(n - 2), (z as usize).min(n - 2));
        let (fr, fg, fb) = (x - r0 as f32, y - g0 as f32, z - b0 as f32);
        let c = |dr: usize, dg: usize, db: usize| self.at(r0 + dr, g0 + dg, b0 + db);
        let c000 = c(0, 0, 0);
        let c111 = c(1, 1, 1);
        // weights (w0 on c000, then the two intermediate corners, w3 on c111)
        let (ca, cb, w) = if fr > fg {
            if fg > fb {
                (c(1, 0, 0), c(1, 1, 0), [1.0 - fr, fr - fg, fg - fb, fb])
            } else if fr > fb {
                (c(1, 0, 0), c(1, 0, 1), [1.0 - fr, fr - fb, fb - fg, fg])
            } else {
                (c(0, 0, 1), c(1, 0, 1), [1.0 - fb, fb - fr, fr - fg, fg])
            }
        } else if fb > fg {
            (c(0, 0, 1), c(0, 1, 1), [1.0 - fb, fb - fg, fg - fr, fr])
        } else if fb > fr {
            (c(0, 1, 0), c(0, 1, 1), [1.0 - fg, fg - fb, fb - fr, fr])
        } else {
            (c(0, 1, 0), c(1, 1, 0), [1.0 - fg, fg - fr, fr - fb, fb])
        };
        let mut o = [0.0; 3];
        for k in 0..3 {
            o[k] = w[0] * c000[k] + w[1] * ca[k] + w[2] * cb[k] + w[3] * c111[k];
        }
        o
    }

    /// Trilinear interpolation (kept for comparison; LUTs render tetrahedrally).
    pub fn apply_trilinear(&self, rgb: [f32; 3]) -> [f32; 3] {
        let n = self.size;
        let (x, y, z) = (self.coord(rgb[0], 0), self.coord(rgb[1], 1), self.coord(rgb[2], 2));
        let (r0, g0, b0) = ((x as usize).min(n - 2), (y as usize).min(n - 2), (z as usize).min(n - 2));
        let (fr, fg, fb) = (x - r0 as f32, y - g0 as f32, z - b0 as f32);
        let mut out = [0f32; 3];
        for (k, o) in out.iter_mut().enumerate() {
            let c = |dr, dg, db| self.at(r0 + dr, g0 + dg, b0 + db)[k];
            let x00 = c(0, 0, 0) + (c(1, 0, 0) - c(0, 0, 0)) * fr;
            let x10 = c(0, 1, 0) + (c(1, 1, 0) - c(0, 1, 0)) * fr;
            let x01 = c(0, 0, 1) + (c(1, 0, 1) - c(0, 0, 1)) * fr;
            let x11 = c(0, 1, 1) + (c(1, 1, 1) - c(0, 1, 1)) * fr;
            let y0 = x00 + (x10 - x00) * fg;
            let y1 = x01 + (x11 - x01) * fg;
            *o = y0 + (y1 - y0) * fb;
        }
        out
    }
}

/// A LUT file: an optional 1D table (alone, or as a shaper) and an optional 3D cube.
#[derive(Clone, Debug, PartialEq)]
pub struct Lut {
    pub title: String,
    pub shaper: Option<Lut1d>,
    pub cube: Option<Lut3d>,
}

/// File formats [`Lut::parse`] understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LutFormat {
    Cube,
    ThreeDl,
}

impl LutFormat {
    pub fn from_path(path: &str) -> Option<LutFormat> {
        let ext = path.rsplit('.').next()?.to_ascii_lowercase();
        match ext.as_str() {
            "cube" => Some(LutFormat::Cube),
            "3dl" => Some(LutFormat::ThreeDl),
            _ => None,
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            LutFormat::Cube => "cube",
            LutFormat::ThreeDl => "3dl",
        }
    }
}

pub(crate) fn floats(line: &str) -> Result<Vec<f32>, String> {
    line.split_whitespace().map(|x| x.parse::<f32>().map_err(|_| format!("not a number: {x:?}"))).collect()
}

impl Lut {
    pub fn from_cube(cube: Lut3d) -> Self {
        Lut { title: cube.title.clone(), shaper: None, cube: Some(cube) }
    }

    /// Parse by format (sniffs `LUT_*_SIZE` for `.cube` when the format is unknown).
    pub fn parse(text: &str, format: Option<LutFormat>) -> Result<Lut, String> {
        match format {
            Some(LutFormat::Cube) => Lut::parse_cube(text),
            Some(LutFormat::ThreeDl) => Lut::parse_3dl(text),
            None if text.contains("LUT_3D_SIZE") || text.contains("LUT_1D_SIZE") => Lut::parse_cube(text),
            None => Lut::parse_3dl(text),
        }
    }

    /// The LUT as a single cube over 0..1 (resampled when there is a shaper or a non-unit domain).
    pub fn baked_cube(&self, size: usize) -> Result<Lut3d, String> {
        match (&self.shaper, &self.cube) {
            (None, Some(c)) if c.domain_min == [0.0; 3] && c.domain_max == [1.0; 3] => Ok(c.clone()),
            (None, None) => Err("empty LUT".into()),
            _ => Ok(Lut3d { title: self.title.clone(), ..Lut3d::from_fn(size, |c| self.apply(c)) }),
        }
    }

    #[inline]
    pub fn apply(&self, rgb: [f32; 3]) -> [f32; 3] {
        let mut c = rgb;
        if let Some(s) = &self.shaper {
            c = s.apply(c);
        }
        if let Some(l) = &self.cube {
            c = l.apply(c);
        }
        c
    }
}

pub(crate) fn write_domain(s: &mut String, lo: [f32; 3], hi: [f32; 3]) {
    if lo != [0.0; 3] || hi != [1.0; 3] {
        let _ = writeln!(s, "DOMAIN_MIN {} {} {}", lo[0], lo[1], lo[2]);
        let _ = writeln!(s, "DOMAIN_MAX {} {} {}", hi[0], hi[1], hi[2]);
    }
}

pub(crate) fn fmt6(v: f32) -> String {
    let s = format!("{v:.6}");
    if s == "-0.000000" { "0.000000".into() } else { s }
}

/// Full-scale value of the smallest common integer depth that holds `v`.
pub(crate) fn bit_max(v: f32) -> f32 {
    [255.0, 1023.0, 4095.0, 16383.0, 65535.0].into_iter().find(|m| v <= *m).unwrap_or(65535.0)
}
