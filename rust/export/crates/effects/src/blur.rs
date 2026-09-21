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

    kernel
}
