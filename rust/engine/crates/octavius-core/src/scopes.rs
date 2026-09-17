//! N9/N10 video scopes — behavior port of `compute-scopes.ts`.
//!
//! The browser computes from a GPU canvas capture at 320px. Native feeds the
//! real evaluated/rendered monitor frame here, so every bin is derived from
//! actual pixels; no placeholder counts are produced. Rec.709 formulas and
//! buffer layout are source-derived.

pub const CAPTURE_WIDTH: usize = 320;

#[derive(Debug, Clone, PartialEq)]
pub struct ScopeData {
    pub waveform: Vec<u16>,
    pub rgb_parade: [Vec<u16>; 3],
    pub histogram: [Vec<u32>; 4],
    pub vectorscope_u: Vec<f32>,
    pub vectorscope_v: Vec<f32>,
    pub vectorscope_length: usize,
}

impl Default for ScopeData {
    fn default() -> Self {
        Self::new()
    }
}

impl ScopeData {
    pub fn new() -> Self {
        let grid = CAPTURE_WIDTH * 256;
        Self {
            waveform: vec![0; grid],
            rgb_parade: [vec![0; grid], vec![0; grid], vec![0; grid]],
            histogram: [vec![0; 256], vec![0; 256], vec![0; 256], vec![0; 256]],
            vectorscope_u: vec![0.0; 8192],
            vectorscope_v: vec![0.0; 8192],
            vectorscope_length: 0,
        }
    }
}

/// Compute exactly like the frozen TypeScript `computeScopes` after scaling
/// the supplied RGBA frame to 320px source capture width.
pub fn compute_scopes(rgba: &[u8], width: u32, height: u32) -> ScopeData {
    let captured = capture_scaled_rgba(rgba, width, height);
    compute_scopes_from_captured(&captured.0, captured.1, captured.2)
}

fn capture_scaled_rgba(rgba: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    if width == 0 || height == 0 {
        return (Vec::new(), 0, 0);
    }
    if width as usize == CAPTURE_WIDTH {
        return (rgba.to_vec(), width, height);
    }
    let out_h = ((height as f64) * (CAPTURE_WIDTH as f64 / width as f64))
        .round()
        .max(1.0) as u32;
    let mut out = vec![0u8; CAPTURE_WIDTH * out_h as usize * 4];
    for y in 0..out_h as usize {
        let sy = (y as u64 * height as u64 / out_h.max(1) as u64).min(height as u64 - 1) as usize;
        for x in 0..CAPTURE_WIDTH {
            let sx =
                (x as u64 * width as u64 / CAPTURE_WIDTH as u64).min(width as u64 - 1) as usize;
            let si = (sy * width as usize + sx) * 4;
            let di = (y * CAPTURE_WIDTH + x) * 4;
            out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    (out, CAPTURE_WIDTH as u32, out_h)
}

fn compute_scopes_from_captured(data: &[u8], width: u32, height: u32) -> ScopeData {
    let mut scope = ScopeData::new();
    if width == 0 || height == 0 {
        return scope;
    }
    let col_scale = CAPTURE_WIDTH as f64 / width as f64;
    let pixel_count = (width as usize * height as usize).min(data.len() / 4);
    let vs_step = (pixel_count / 8192).max(1);
    let mut vs_idx = 0usize;

    for i in 0..pixel_count {
        let px = (i % width as usize) as f64;
        let idx = i * 4;
        let r = data[idx];
        let g = data[idx + 1];
        let b = data[idx + 2];
        let rn = r as f64 / 255.0;
        let gn = g as f64 / 255.0;
        let bn = b as f64 / 255.0;
        let y = 0.2126 * rn + 0.7152 * gn + 0.0722 * bn;
        let luma_bin = ((y * 100.0 * 2.55).round().max(0.0) as usize).min(255);
        let col = (px * col_scale).round().min((CAPTURE_WIDTH - 1) as f64) as usize;
        scope.waveform[col * 256 + luma_bin] =
            saturating_add_u16(scope.waveform[col * 256 + luma_bin]);
        let col_r = ((px * col_scale / 3.0).round() as usize).min(CAPTURE_WIDTH - 1);
        let col_g = ((px * col_scale / 3.0 + CAPTURE_WIDTH as f64 / 3.0).round() as usize)
            .min(CAPTURE_WIDTH - 1);
        let col_b = ((px * col_scale / 3.0 + 2.0 * CAPTURE_WIDTH as f64 / 3.0).round() as usize)
            .min(CAPTURE_WIDTH - 1);
        scope.rgb_parade[0][col_r * 256 + r as usize] =
            saturating_add_u16(scope.rgb_parade[0][col_r * 256 + r as usize]);
        scope.rgb_parade[1][col_g * 256 + g as usize] =
            saturating_add_u16(scope.rgb_parade[1][col_g * 256 + g as usize]);
        scope.rgb_parade[2][col_b * 256 + b as usize] =
            saturating_add_u16(scope.rgb_parade[2][col_b * 256 + b as usize]);
        scope.histogram[0][r as usize] = scope.histogram[0][r as usize].saturating_add(1);
        scope.histogram[1][g as usize] = scope.histogram[1][g as usize].saturating_add(1);
        scope.histogram[2][b as usize] = scope.histogram[2][b as usize].saturating_add(1);
        let lum_hist = (y * 255.0).round().max(0.0) as usize;
        scope.histogram[3][lum_hist.min(255)] =
            scope.histogram[3][lum_hist.min(255)].saturating_add(1);
        if i % vs_step == 0 && vs_idx < 8192 {
            scope.vectorscope_u[vs_idx] = (0.492 * (bn - y)) as f32;
            scope.vectorscope_v[vs_idx] = (0.877 * (rn - y)) as f32;
            vs_idx += 1;
        }
    }
    scope.vectorscope_length = vs_idx;
    scope
}

fn saturating_add_u16(v: u16) -> u16 {
    v.saturating_add(1)
}

pub fn waveform_peak(scope: &ScopeData) -> u16 {
    scope.waveform.iter().copied().max().unwrap_or(0)
}

pub fn histogram_total(scope: &ScopeData, channel: usize) -> u64 {
    scope.histogram[channel].iter().map(|v| *v as u64).sum()
}

pub fn vectorscope_mean_u(scope: &ScopeData) -> f32 {
    if scope.vectorscope_length == 0 {
        return 0.0;
    }
    scope.vectorscope_u[..scope.vectorscope_length]
        .iter()
        .sum::<f32>()
        / scope.vectorscope_length as f32
}

pub fn vectorscope_mean_v(scope: &ScopeData) -> f32 {
    if scope.vectorscope_length == 0 {
        return 0.0;
    }
    scope.vectorscope_v[..scope.vectorscope_length]
        .iter()
        .sum::<f32>()
        / scope.vectorscope_length as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, px: [u8; 3]) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..(w * h) {
            v.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        v
    }

    #[test]
    fn source_buffers_have_exact_dimensions() {
        let s = ScopeData::new();
        assert_eq!(s.waveform.len(), 320 * 256);
        assert_eq!(s.rgb_parade.len(), 3);
        assert_eq!(s.histogram.len(), 4);
        assert_eq!(s.vectorscope_u.len(), 8192);
    }

    #[test]
    fn red_frame_maps_rec709_luma_bins() {
        let s = compute_scopes(&solid(16, 9, [255, 0, 0]), 16, 9);
        let red_bin = ((0.2126_f64 * 255.0).round()) as usize;
        assert_eq!(s.histogram[0][255], (CAPTURE_WIDTH * 180) as u32);
        assert_eq!(s.histogram[3][red_bin], (CAPTURE_WIDTH * 180) as u32);
        assert!(waveform_peak(&s) > 0);
        let v = vectorscope_mean_v(&s);
        assert!(v > 0.6, "red must have positive V (got {v})");
    }

    #[test]
    fn blue_frame_maps_positive_u() {
        let s = compute_scopes(&solid(16, 9, [0, 0, 255]), 16, 9);
        assert!(vectorscope_mean_u(&s) > 0.2, "blue must have positive U");
        assert!(vectorscope_mean_v(&s) < 0.0, "blue must have negative V");
        assert_eq!(s.histogram[2][255], (CAPTURE_WIDTH * 180) as u32);
    }

    #[test]
    fn neutral_gray_has_zero_vectorscope() {
        let s = compute_scopes(&solid(16, 9, [128, 128, 128]), 16, 9);
        assert!(vectorscope_mean_u(&s).abs() < 0.005);
        assert!(vectorscope_mean_v(&s).abs() < 0.005);
    }

    #[test]
    fn rgb_parade_has_three_channel_clouds() {
        let mut rgba = solid(2, 1, [10, 20, 30]);
        rgba.extend_from_slice(&[200, 100, 50, 255]);
        let s = compute_scopes(&rgba, 2, 1);
        assert!(s.rgb_parade[0].iter().any(|v| *v > 0));
        assert!(s.rgb_parade[1].iter().any(|v| *v > 0));
        assert!(s.rgb_parade[2].iter().any(|v| *v > 0));
    }
}
