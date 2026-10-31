use serde::{Deserialize, Serialize};

use crate::error::{MaskError, MaskResult};
use crate::time::MediaTime;

/// Storage precision for a matte frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatteFormat {
    /// 1 byte per pixel, 0..255 maps linearly to coverage 0..1.
    R8Unorm,
    /// 2 bytes per pixel, IEEE-754 binary16 storage, clamped on read.
    R16Float,
}

impl MatteFormat {
    pub fn bytes_per_px(self) -> usize {
        match self {
            MatteFormat::R8Unorm => 1,
            MatteFormat::R16Float => 2,
        }
    }

    pub fn from_wire(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "r8" | "r8unorm" | "r8_unorm" => Some(MatteFormat::R8Unorm),
            "r16f" | "r16float" | "r16_float" => Some(MatteFormat::R16Float),
            _ => None,
        }
    }
}

/// A timestamped soft-alpha matte. Values are fractional coverage, never a
/// hard bitmap: hair, motion blur and translucent edges all need in-between
/// alpha, even when the frame is stored as R8.
#[derive(Clone, Debug)]
pub struct MatteFrame {
    pub width: u32,
    pub height: u32,
    pub pts: MediaTime,
    pub format: MatteFormat,
    /// Tightly packed pixels, row-major, `format.bytes_per_px()` bytes each.
    pub data: Vec<u8>,
    /// Producer confidence in `0..1`. Diagnostic; never used as a blend weight.
    pub confidence: f32,
}

impl MatteFrame {
    pub fn new(
        width: u32,
        height: u32,
        pts: MediaTime,
        format: MatteFormat,
        data: Vec<u8>,
        confidence: f32,
    ) -> MaskResult<Self> {
        if width == 0 || height == 0 {
            return Err(MaskError::InvalidMatte("zero-sized frame".into()));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(format.bytes_per_px()))
            .ok_or_else(|| MaskError::InvalidMatte("frame size overflow".into()))?;
        if data.len() != expected {
            return Err(MaskError::InvalidMatte(format!(
                "expected {expected} bytes for {width}x{height}, got {}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pts,
            format,
            data,
            confidence: confidence.clamp(0.0, 1.0),
        })
    }

    /// Convenience constructor for 8-bit alphamattes.
    pub fn from_r8(
        width: u32,
        height: u32,
        pts: MediaTime,
        alpha: Vec<u8>,
        confidence: f32,
    ) -> MaskResult<Self> {
        Self::new(width, height, pts, MatteFormat::R8Unorm, alpha, confidence)
    }

    /// Coverage at a normalized position `(nx, ny)` in `0..1`, with bilinear
    /// interpolation so scaled previews do not alias. Out-of-range positions
    /// clamp to the edge (matching the SDF masks' behaviour outside geometry).
    ///
    /// Canonical sampling convention: `(nx, ny)` is a **continuous normalized
    /// coordinate**, and texels sit at pixel centers. A sample exactly at a
    /// pixel center `(x + 0.5)/w` lands on texel `x`, not halfway between two
    /// texels. This matches the GPU mask shader (`uv * size` at fragment
    /// centers), the CPU clip-mask sites and browser `Canvas2D.drawImage`.
    pub fn sample_norm(&self, nx: f64, ny: f64) -> f64 {
        let w = f64::from(self.width);
        let h = f64::from(self.height);
        let fx = (nx.clamp(0.0, 1.0) * w - 0.5).clamp(0.0, w - 1.0);
        let fy = (ny.clamp(0.0, 1.0) * h - 0.5).clamp(0.0, h - 1.0);
        let x0 = fx.floor() as u32;
        let y0 = fy.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let tx = fx - f64::from(x0);
        let ty = fy - f64::from(y0);

        let top = lerp(
            f64::from(self.texel(x0, y0)),
            f64::from(self.texel(x1, y0)),
            tx,
        );
        let bottom = lerp(
            f64::from(self.texel(x0, y1)),
            f64::from(self.texel(x1, y1)),
            tx,
        );
        lerp(top, bottom, ty).clamp(0.0, 1.0)
    }

    /// Coverage at a pixel coordinate (fractional allowed). `x`/`y` are
    /// continuous pixel coordinates, so the pixel center `0.0` maps to the
    /// normalized center of texel 0 — the same convention as `sample_norm`.
    pub fn sample_px(&self, x: f64, y: f64) -> f64 {
        let nx = (x + 0.5) / f64::from(self.width.max(1));
        let ny = (y + 0.5) / f64::from(self.height.max(1));
        self.sample_norm(nx, ny)
    }

    /// Mean coverage — cheap diagnostic for empty/lost frames.
    pub fn mean_coverage(&self) -> f64 {
        if self.data.is_empty() {
            return 0.0;
        }
        let mut sum = 0.0f64;
        for y in 0..self.height {
            for x in 0..self.width {
                sum += f64::from(self.texel(x, y));
            }
        }
        sum / f64::from(self.width * self.height)
    }

    pub(crate) fn texel(&self, x: u32, y: u32) -> f32 {
        let idx = (y as usize * self.width as usize + x as usize) * self.format.bytes_per_px();
        match self.format {
            MatteFormat::R8Unorm => f32::from(self.data[idx]) / 255.0,
            MatteFormat::R16Float => {
                let lo = u16::from(self.data[idx]);
                let hi = u16::from(self.data[idx + 1]) << 8;
                f16_to_f32(lo | hi).clamp(0.0, 1.0)
            }
        }
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// IEEE-754 binary32 → binary16, round-to-nearest-even. The encoder exists so
/// a refined R16Float matte can be written back with the same precision it was
/// read with; coverage lives in `0..1`, so the normal and subnormal paths are
/// the ones that run, and the extremes are handled rather than truncated.
pub fn f32_to_f16(value: f32) -> u16 {
    let sign = if value.is_sign_negative() { 0x8000u16 } else { 0 };
    if value.is_nan() {
        return sign | 0x7e00;
    }
    let x = value.abs();
    if x >= 65_520.0 {
        return sign | 0x7c00;
    }
    if x < 6.103_515_625e-5 {
        // Below the smallest normal half: count 2^-24 steps instead.
        return sign | ((x * 16_777_216.0).round() as u16);
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mant = bits & 0x007f_ffff;
    let dropped = mant & 0x1fff;
    let mut half_mant = mant >> 13;
    if dropped > 0x1000 || (dropped == 0x1000 && half_mant & 1 == 1) {
        half_mant += 1;
        if half_mant == 0x400 {
            half_mant = 0;
            exp += 1;
        }
    }
    if exp >= 31 {
        return sign | 0x7c00;
    }
    sign | (((exp as u32) << 10) | half_mant) as u16
}

/// IEEE-754 binary16 → binary32. Implemented locally to avoid a `half`
/// dependency for a single conversion.
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = ((bits >> 10) & 0x1f) as i32;
    let mant = (bits & 0x03ff) as f32;
    if exp == 0 {
        // Subnormal (and signed zero).
        sign * mant * 2f32.powi(-24)
    } else if exp == 31 {
        if mant == 0.0 {
            sign * f32::INFINITY
        } else {
            f32::NAN
        }
    } else {
        sign * (1.0 + mant / 1024.0) * 2f32.powi(exp - 15)
    }
}
