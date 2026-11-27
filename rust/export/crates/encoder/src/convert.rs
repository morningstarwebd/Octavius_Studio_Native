//! Explicit, deterministic RGBA → planar YUV 4:2:0 conversion.
//!
//! Today FFmpeg performs this conversion internally, so the pipeline cannot
//! measure it and a native encoder cannot consume rendered frames. This module
//! makes the conversion an explicit stage with an explicitly chosen matrix,
//! range and chroma siting. It does not guess a colour transform: the caller
//! states BT.601 / BT.709 / BT.2020 and limited / full range.
//!
//! Coefficients are from ITU-T H.273. Chroma sits at the centre of the 2x2
//! block; edge pixels are repeated for odd dimensions, so 4:2:0 works for any
//! width and height including 1x1.

use crate::backend::PlanarFrame;

/// Matrix coefficients, ITU-T H.273 code points 5, 1 and 9.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatrixCoefficients {
    Bt601,
    #[default]
    Bt709,
    Bt2020,
}

impl MatrixCoefficients {
    fn coefficients(self) -> (f64, f64, f64) {
        match self {
            Self::Bt601 => (0.299, 0.587, 0.114),
            Self::Bt709 => (0.2126, 0.7152, 0.0722),
            Self::Bt2020 => (0.2627, 0.6780, 0.0593),
        }
    }

    /// Parse an Octavius colour-matrix string. Unknown values are refused —
    /// see `ner_muxer::EncodeOptions::color_args` for the metadata side.
    pub fn parse(value: &str) -> Option<Self> {
        let normalized: String = value
            .to_ascii_lowercase()
            .chars()
            .filter(|c| *c != '-' && *c != '_')
            .collect();
        match normalized.as_str() {
            "bt601" | "bt470bg" | "smpte170m" => Some(Self::Bt601),
            "bt709" => Some(Self::Bt709),
            "bt2020" | "bt2020nc" => Some(Self::Bt2020),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Range {
    #[default]
    Limited,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertError {
    pub reason: String,
}

impl std::fmt::Display for ConvertError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "rgba to yuv conversion failed: {}", self.reason)
    }
}
impl std::error::Error for ConvertError {}

/// Owned planar YUV 4:2:0 8-bit picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Yuv420 {
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl Yuv420 {
    pub fn as_planar(&self) -> PlanarFrame<'_> {
        PlanarFrame {
            y: &self.y,
            u: &self.u,
            v: &self.v,
            y_stride: self.width as usize,
            uv_stride: self.width.div_ceil(2) as usize,
        }
    }
}

fn clamp_byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

/// Convert one RGBA image. `rgba` must contain at least `width * height * 4`
/// bytes; extra padding is ignored.
pub fn rgba_to_yuv420(
    rgba: &[u8],
    width: u32,
    height: u32,
    matrix: MatrixCoefficients,
    range: Range,
) -> Result<Yuv420, ConvertError> {
    let w = width as usize;
    let h = height as usize;
    let needed = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| ConvertError { reason: "image dimensions overflow".into() })?;
    if rgba.len() < needed {
        return Err(ConvertError {
            reason: format!("RGBA buffer too small: need {needed} bytes, got {}", rgba.len()),
        });
    }
    let (kr, kg, kb) = matrix.coefficients();
    let (y_offset, y_scale, c_scale) = match range {
        Range::Limited => (16.0f64, 219.0f64 / 255.0, 224.0f64),
        Range::Full => (0.0f64, 1.0f64, 255.0f64),
    };
    // Cb = (B' - Y') / (2(1-Kb)), Cr = (R' - Y') / (2(1-Kr)), with normalized
    // R'G'B'. The factor 1/2 is essential: omitting it produces U=52 for red
    // instead of the standard ~90.
    let (cb_r, cb_g, cb_b) = (
        -kr / (2.0 * (1.0 - kb)),
        -kg / (2.0 * (1.0 - kb)),
        0.5,
    );
    let (cr_r, cr_g, cr_b) = (
        0.5,
        -kg / (2.0 * (1.0 - kr)),
        -kb / (2.0 * (1.0 - kr)),
    );

    let mut y_plane = vec![0u8; w * h];
    let uv_w = w.div_ceil(2);
    let uv_h = h.div_ceil(2);
    let mut u_plane = vec![0u8; uv_w * uv_h];
    let mut v_plane = vec![0u8; uv_w * uv_h];

    for row in 0..h {
        for col in 0..w {
            let i = (row * w + col) * 4;
            let (r, g, b) = (
                f64::from(rgba[i]),
                f64::from(rgba[i + 1]),
                f64::from(rgba[i + 2]),
            );
            y_plane[row * w + col] = clamp_byte(y_offset + y_scale * (kr * r + kg * g + kb * b));
        }
    }

    for crow in 0..uv_h {
        for ccol in 0..uv_w {
            let mut r = 0.0f64;
            let mut g = 0.0f64;
            let mut b = 0.0f64;
            let mut count = 0u32;
            for dy in 0..2 {
                let y = (crow * 2 + dy).min(h - 1);
                for dx in 0..2 {
                    let x = (ccol * 2 + dx).min(w - 1);
                    let i = (y * w + x) * 4;
                    r += f64::from(rgba[i]);
                    g += f64::from(rgba[i + 1]);
                    b += f64::from(rgba[i + 2]);
                    count += 1;
                }
            }
            let inv = 1.0 / (f64::from(count) * 255.0);
            let (r, g, b) = (r * inv, g * inv, b * inv);
            let idx = crow * uv_w + ccol;
            u_plane[idx] = clamp_byte(128.0 + c_scale * (cb_r * r + cb_g * g + cb_b * b));
            v_plane[idx] = clamp_byte(128.0 + c_scale * (cr_r * r + cr_g * g + cr_b * b));
        }
    }

    Ok(Yuv420 {
        y: y_plane,
        u: u_plane,
        v: v_plane,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_range_bt709_white_maps_to_legal_video_levels() {
        let rgba = vec![255u8; 4 * 4];
        let yuv = rgba_to_yuv420(&rgba, 2, 2, MatrixCoefficients::Bt709, Range::Limited).unwrap();
        assert!(yuv.y.iter().all(|&v| v == 235), "{:?}", yuv.y);
        assert!(yuv.u.iter().all(|&v| v == 128));
        assert!(yuv.v.iter().all(|&v| v == 128));
    }

    #[test]
    fn limited_range_bt601_red_matches_the_standard_code_points() {
        let rgba = [255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255];
        let yuv = rgba_to_yuv420(&rgba, 2, 2, MatrixCoefficients::Bt601, Range::Limited).unwrap();
        assert!((81..=82).contains(&yuv.y[0]), "Y={}", yuv.y[0]);
        assert!((89..=91).contains(&yuv.u[0]), "U={}", yuv.u[0]);
        assert!((239..=241).contains(&yuv.v[0]), "V={}", yuv.v[0]);
    }

    #[test]
    fn full_range_black_is_zero() {
        let rgba = [0u8; 16];
        let yuv = rgba_to_yuv420(&rgba, 2, 2, MatrixCoefficients::Bt709, Range::Full).unwrap();
        assert_eq!(yuv.y, vec![0; 4]);
        assert_eq!(yuv.u, vec![128; 1]);
        assert_eq!(yuv.v, vec![128; 1]);
    }

    #[test]
    fn odd_dimensions_are_handled_without_panicking() {
        let rgba = vec![90u8; 3 * 3 * 4];
        let yuv = rgba_to_yuv420(&rgba, 3, 3, MatrixCoefficients::Bt709, Range::Limited).unwrap();
        assert_eq!(yuv.y.len(), 9);
        assert_eq!(yuv.u.len(), 4);
        assert_eq!(yuv.v.len(), 4);
        assert_eq!(yuv.as_planar().y_stride, 3);
        assert_eq!(yuv.as_planar().uv_stride, 2);
    }

    #[test]
    fn a_short_buffer_is_refused_not_padded() {
        assert!(rgba_to_yuv420(&[0; 4], 2, 2, MatrixCoefficients::Bt709, Range::Limited).is_err());
    }

    #[test]
    fn matrix_names_are_parsed_explicitly() {
        assert_eq!(MatrixCoefficients::parse("bt709"), Some(MatrixCoefficients::Bt709));
        assert_eq!(MatrixCoefficients::parse("BT-2020-NC"), Some(MatrixCoefficients::Bt2020));
        assert_eq!(MatrixCoefficients::parse("unknown"), None);
    }
}
