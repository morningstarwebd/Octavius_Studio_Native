//! Exact pixel preprocessing, coordinate mapping, and logit slicing for SAM 2.1 / MobileSAM.
//!
//! Follows the canonical contracts:
//! - SAM pixel normalization: mean [123.675, 116.28, 103.53], std [58.395, 57.12, 57.375].
//! - Longest side scaled to 1024, zero-padded in normalized tensor space (0.0f).
//! - Pixel-center coordinate alignment for continuous sub-pixel sampling.
//! - Logit slicing to the unpadded valid region at 256x256 and bilinear resampling to source.

use crate::error::{MaskError, MaskResult};

pub const SAM_MEAN: [f32; 3] = [123.675, 116.28, 103.53];
pub const SAM_STD: [f32; 3] = [58.395, 57.12, 57.375];
pub const TARGET_SIZE: u32 = 1024;
pub const LOGIT_SIZE: u32 = 256;

/// Geometry parameters for aspect-preserving scaling and zero-padding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreprocessGeometry {
    pub orig_width: u32,
    pub orig_height: u32,
    pub scale: f32,
    pub scaled_width: u32,
    pub scaled_height: u32,
    pub valid_logit_w: u32,
    pub valid_logit_h: u32,
}

impl PreprocessGeometry {
    pub fn new(orig_width: u32, orig_height: u32) -> MaskResult<Self> {
        if orig_width == 0 || orig_height == 0 {
            return Err(MaskError::InvalidMatte("Image dimensions must be non-zero".into()));
        }
        let max_dim = orig_width.max(orig_height) as f32;
        let scale = TARGET_SIZE as f32 / max_dim;
        let scaled_width = ((orig_width as f32 * scale).round() as u32).min(TARGET_SIZE);
        let scaled_height = ((orig_height as f32 * scale).round() as u32).min(TARGET_SIZE);

        let valid_logit_w = ((scaled_width as f32 * LOGIT_SIZE as f32 / TARGET_SIZE as f32).round() as u32).min(LOGIT_SIZE);
        let valid_logit_h = ((scaled_height as f32 * LOGIT_SIZE as f32 / TARGET_SIZE as f32).round() as u32).min(LOGIT_SIZE);

        Ok(Self {
            orig_width,
            orig_height,
            scale,
            scaled_width,
            scaled_height,
            valid_logit_w,
            valid_logit_h,
        })
    }

    /// Map normalized viewer coordinate (u, v) in [0.0, 1.0]^2 to continuous model tensor coordinate.
    pub fn map_viewer_to_model(&self, u: f32, v: f32) -> [f32; 2] {
        let x_source = u.clamp(0.0, 1.0) * (self.orig_width.saturating_sub(1) as f32) + 0.5;
        let y_source = v.clamp(0.0, 1.0) * (self.orig_height.saturating_sub(1) as f32) + 0.5;
        [x_source * self.scale, y_source * self.scale]
    }

    /// Map model tensor coordinate back to continuous source coordinates.
    pub fn map_model_to_source(&self, xm: f32, ym: f32) -> [f32; 2] {
        if self.scale <= 0.0 {
            return [0.0, 0.0];
        }
        [xm / self.scale, ym / self.scale]
    }
}

/// Preprocess an RGBA8 / RGB8 frame into a 1x3x1024x1024 planar float tensor with SAM normalization.
/// Unused padded regions are 0.0f in normalized tensor space.
pub fn preprocess_image_tensor(
    image_rgba: &[u8],
    width: u32,
    height: u32,
    geom: &PreprocessGeometry,
) -> MaskResult<Vec<f32>> {
    let expected_bytes = (width * height * 4) as usize;
    if image_rgba.len() < expected_bytes {
        return Err(MaskError::InvalidMatte(format!(
            "Buffer size {} is less than required {} for {}x{} RGBA",
            image_rgba.len(),
            expected_bytes,
            width,
            height
        )));
    }

    // Allocate 1 x 3 x 1024 x 1024 float buffer initialized to 0.0f (padding contract)
    let channel_stride = (TARGET_SIZE * TARGET_SIZE) as usize;
    let mut tensor = vec![0.0f32; 3 * channel_stride];

    let inv_scale_x = (width as f32) / (geom.scaled_width as f32);
    let inv_scale_y = (height as f32) / (geom.scaled_height as f32);

    for sy in 0..geom.scaled_height {
        let src_y = ((sy as f32 + 0.5) * inv_scale_y - 0.5).clamp(0.0, (height - 1) as f32);
        let y0 = src_y.floor() as usize;
        let y1 = (y0 + 1).min(height as usize - 1);
        let fy = src_y - y0 as f32;

        let row_offset = (sy * TARGET_SIZE) as usize;

        for sx in 0..geom.scaled_width {
            let src_x = ((sx as f32 + 0.5) * inv_scale_x - 0.5).clamp(0.0, (width - 1) as f32);
            let x0 = src_x.floor() as usize;
            let x1 = (x0 + 1).min(width as usize - 1);
            let fx = src_x - x0 as f32;

            // Bilinear sampling of input RGBA
            let idx00 = (y0 * width as usize + x0) * 4;
            let idx01 = (y0 * width as usize + x1) * 4;
            let idx10 = (y1 * width as usize + x0) * 4;
            let idx11 = (y1 * width as usize + x1) * 4;

            for c in 0..3 {
                let p00 = image_rgba[idx00 + c] as f32;
                let p01 = image_rgba[idx01 + c] as f32;
                let p10 = image_rgba[idx10 + c] as f32;
                let p11 = image_rgba[idx11 + c] as f32;

                let top = p00 * (1.0 - fx) + p01 * fx;
                let bot = p10 * (1.0 - fx) + p11 * fx;
                let val = top * (1.0 - fy) + bot * fy;

                // Normalize: (val - mean) / std
                let norm = (val - SAM_MEAN[c]) / SAM_STD[c];
                tensor[c * channel_stride + row_offset + sx as usize] = norm;
            }
        }
    }

    Ok(tensor)
}

/// Slice raw 256x256 logits to valid unpadded region and bilinearly resample to source resolution.
/// Converts logits to soft alpha matte [0..255] via sigmoid thresholding.
pub fn slice_and_resample_logits(
    raw_logits: &[f32],
    geom: &PreprocessGeometry,
) -> MaskResult<Vec<u8>> {
    let logit_count = (LOGIT_SIZE * LOGIT_SIZE) as usize;
    if raw_logits.len() < logit_count {
        return Err(MaskError::InvalidMatte(format!(
            "Logits size {} is less than required {}",
            raw_logits.len(),
            logit_count
        )));
    }

    let valid_w = geom.valid_logit_w.max(1);
    let valid_h = geom.valid_logit_h.max(1);
    let orig_w = geom.orig_width as usize;
    let orig_h = geom.orig_height as usize;

    let mut output_alpha = vec![0u8; orig_w * orig_h];

    let scale_x = (valid_w as f32) / (orig_w as f32);
    let scale_y = (valid_h as f32) / (orig_h as f32);

    for oy in 0..orig_h {
        let ly = ((oy as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (valid_h - 1) as f32);
        let y0 = ly.floor() as usize;
        let y1 = (y0 + 1).min(valid_h as usize - 1);
        let dy = ly - y0 as f32;

        let out_row = oy * orig_w;

        for ox in 0..orig_w {
            let lx = ((ox as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (valid_w - 1) as f32);
            let x0 = lx.floor() as usize;
            let x1 = (x0 + 1).min(valid_w as usize - 1);
            let dx = lx - x0 as f32;

            let l00 = raw_logits[y0 * LOGIT_SIZE as usize + x0];
            let l01 = raw_logits[y0 * LOGIT_SIZE as usize + x1];
            let l10 = raw_logits[y1 * LOGIT_SIZE as usize + x0];
            let l11 = raw_logits[y1 * LOGIT_SIZE as usize + x1];

            let top = l00 * (1.0 - dx) + l01 * dx;
            let bot = l10 * (1.0 - dx) + l11 * dx;
            let logit = top * (1.0 - dy) + bot * dy;

            // Sigmoid: 1.0 / (1.0 + exp(-logit))
            let prob = 1.0 / (1.0 + (-logit).exp());
            let alpha = (prob * 255.0).round().clamp(0.0, 255.0) as u8;
            output_alpha[out_row + ox] = alpha;
        }
    }

    Ok(output_alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_geometry_aspect_ratio_and_padding() {
        let geom = PreprocessGeometry::new(1920, 1080).expect("valid geometry");
        assert_eq!(geom.orig_width, 1920);
        assert_eq!(geom.orig_height, 1080);
        assert_eq!(geom.scaled_width, 1024);
        assert_eq!(geom.scaled_height, 576);
        assert_eq!(geom.valid_logit_w, 256);
        assert_eq!(geom.valid_logit_h, 144);

        // Center mapping
        let pt = geom.map_viewer_to_model(0.5, 0.5);
        assert!((pt[0] - 512.0).abs() < 1.0);
        assert!((pt[1] - 288.0).abs() < 1.0);
    }

    #[test]
    fn test_zero_padding_contract_in_normalized_space() {
        let geom = PreprocessGeometry::new(512, 256).expect("geom");
        let dummy_rgba = vec![128u8; 512 * 256 * 4];
        let tensor = preprocess_image_tensor(&dummy_rgba, 512, 256, &geom).expect("preprocessed");

        let channel_stride = (TARGET_SIZE * TARGET_SIZE) as usize;
        // Check padding at y = 800 (beyond scaled height 512)
        let pad_idx = 800 * TARGET_SIZE as usize + 500;
        assert_eq!(tensor[pad_idx], 0.0f32, "Padding must be 0.0f in normalized tensor space");
        assert_eq!(tensor[channel_stride + pad_idx], 0.0f32);
        assert_eq!(tensor[2 * channel_stride + pad_idx], 0.0f32);
    }

    #[test]
    fn test_logit_slicing_and_sigmoid_output() {
        let geom = PreprocessGeometry::new(64, 64).expect("geom");
        let mut raw_logits = vec![-10.0f32; (LOGIT_SIZE * LOGIT_SIZE) as usize];
        // Set a positive logit region in the valid slice
        for y in 0..100 {
            for x in 0..100 {
                raw_logits[y * LOGIT_SIZE as usize + x] = 10.0f32; // high confidence foreground
            }
        }

        let alpha = slice_and_resample_logits(&raw_logits, &geom).expect("resample");
        assert_eq!(alpha.len(), 64 * 64);
        assert_eq!(alpha[0], 255, "Positive logit yields foreground 255");
        assert_eq!(alpha[63 * 64 + 63], 0, "Negative logit yields background 0");
    }
}
