use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Process-wide cache of separable Gaussian kernels by radius. The kernel is
/// a pure function of `radius`, and slider drags re-render the same radii
/// every frame — recomputing `exp()` per tap per frame is pure waste. Entries
/// are tiny (`2·radius + 1` floats); callers clone the `Vec` on hit.
fn kernel_cache() -> &'static Mutex<HashMap<u32, Vec<f32>>> {
    static CACHE: OnceLock<Mutex<HashMap<u32, Vec<f32>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn gaussian_blur(pixels: &mut [u8], width: u32, height: u32, radius: u32) {
    if radius == 0 || pixels.is_empty() {
        return;
    }

    // Separable two-pass Gaussian blur
    let kernel = compute_kernel(radius);
    let mut temp = vec![0u8; pixels.len()];

    // Horizontal pass
    for y in 0..height {
        for x in 0..width {
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;
            let mut weight_sum = 0.0f32;

            for k in -(radius as i32)..=(radius as i32) {
                let sx = (x as i32 + k).clamp(0, width as i32 - 1) as u32;
                let idx = ((y * width + sx) * 4) as usize;
                let w = kernel[(k + radius as i32) as usize];
                r += pixels[idx] as f32 * w;
                g += pixels[idx + 1] as f32 * w;
                b += pixels[idx + 2] as f32 * w;
                a += pixels[idx + 3] as f32 * w;
                weight_sum += w;
            }

            let idx = ((y * width + x) * 4) as usize;
            temp[idx] = (r / weight_sum) as u8;
            temp[idx + 1] = (g / weight_sum) as u8;
            temp[idx + 2] = (b / weight_sum) as u8;
            temp[idx + 3] = (a / weight_sum) as u8;
        }
    }

    // Vertical pass
    for y in 0..height {
        for x in 0..width {
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;
            let mut weight_sum = 0.0f32;

            for k in -(radius as i32)..=(radius as i32) {
                let sy = (y as i32 + k).clamp(0, height as i32 - 1) as u32;
                let idx = ((sy * width + x) * 4) as usize;
                let w = kernel[(k + radius as i32) as usize];
                r += temp[idx] as f32 * w;
                g += temp[idx + 1] as f32 * w;
                b += temp[idx + 2] as f32 * w;
                a += temp[idx + 3] as f32 * w;
                weight_sum += w;
            }

            let idx = ((y * width + x) * 4) as usize;
            pixels[idx] = (r / weight_sum) as u8;
            pixels[idx + 1] = (g / weight_sum) as u8;
            pixels[idx + 2] = (b / weight_sum) as u8;
            pixels[idx + 3] = (a / weight_sum) as u8;
        }
    }
}

pub(crate) fn compute_kernel(radius: u32) -> Vec<f32> {
    if let Some(hit) = kernel_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(&radius)
    {
        return hit.clone();
    }
    let size = (radius * 2 + 1) as usize;
    let mut kernel = vec![0.0f32; size];
    let sigma = radius as f32 / 3.0;
    let two_sigma_sq = 2.0 * sigma * sigma;

    for i in 0..size {
        let x = i as f32 - radius as f32;
        kernel[i] = (-x * x / two_sigma_sq).exp();
    }

    let sum: f32 = kernel.iter().sum();
    for k in kernel.iter_mut() {
        *k /= sum;
    }

    kernel_cache()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(radius, kernel.clone());
    kernel
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernel_memo_returns_identical_normalized_kernels_per_radius() {
        // The memo must be behavior-preserving: a cached kernel equals a
        // fresh one, stays normalized, and never leaks across radii.
        for radius in [1u32, 3, 8, 25] {
            let first = compute_kernel(radius);
            let second = compute_kernel(radius);
            assert_eq!(first, second, "radius {radius} must memo identically");
            assert_eq!(first.len(), (radius * 2 + 1) as usize);
            let sum: f32 = first.iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "radius {radius} must stay normalized");
        }
        assert_ne!(compute_kernel(2), compute_kernel(5));
    }
}
