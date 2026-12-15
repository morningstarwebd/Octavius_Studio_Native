//! Own cleanup cores that SoundCraft does not provide:
//! spectral noise reduction (profile + STFT gain + overlap-add),
//! declick detection/interpolation repair, hum notch cascade,
//! and manual room-tone fill. All operate in place on planar f32.

use rustfft::num_complex::Complex;

pub(crate) const WIN: usize = 2048;
pub(crate) const HOP: usize = 512;

pub(crate) fn hann(n: usize) -> Vec<f32> {
    (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos()).collect()
}

/// Frame RMS list of the mono mix, frame k starting at k*HOP (zero-padded tails).
pub(crate) fn frame_list(sig: &[f32]) -> Vec<usize> {
    if sig.is_empty() { return Vec::new(); }
    let mut starts = Vec::new();
    let mut s = 0usize;
    while s < sig.len() { starts.push(s); s += HOP; }
    starts
}

pub(crate) fn windowed(sig: &[f32], start: usize, win: &[f32], fft_in: &mut [Complex<f32>]) {
    for i in 0..WIN {
        let v = sig.get(start + i).copied().unwrap_or(0.0);
        fft_in[i] = Complex::new(v * win[i], 0.0);
    }
}

pub mod nr;
pub mod restore;

pub use nr::{
    noise_reduce, noise_reduce_diag, noise_reduce_wiener, noise_reduce_wiener_diag,
    profile_spectrum_db, NrDiagnostics, NrMode,
};
pub use restore::{declick, declick_with_locations, fill_regions_with_tone, hum_notch, hum_notch_q, pause_gate};

#[cfg(test)]
mod tests;
