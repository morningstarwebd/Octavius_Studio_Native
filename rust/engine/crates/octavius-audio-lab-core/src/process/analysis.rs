//! Measurement helpers for `process_buffer` (peaks / spectrum), moved from
//! the standalone server verbatim.

use crate::AudioBuffer;

pub(super) fn peaks_of(buf: &AudioBuffer) -> Vec<[f32; 3]> {
    let frames = buf.channels.first().map(|c| c.len()).unwrap_or(0);
    if frames == 0 {
        return Vec::new();
    }
    let cols = (frames / 128).clamp(480, 6000);
    let per = (frames / cols).max(1);
    let mut out = Vec::new();
    for i in 0..cols {
        let a = i * per;
        let b = ((i + 1) * per).min(frames);
        if a >= b {
            break;
        }
        let (mut mn, mut mx, mut e, mut n) = (1f32, -1f32, 0f64, 0u64);
        for c in &buf.channels {
            for &v in &c[a..b] {
                mn = mn.min(v);
                mx = mx.max(v);
                e += (v as f64) * (v as f64);
                n += 1;
            }
        }
        let rms = if n > 0 {
            ((e / n as f64).sqrt()) as f32
        } else {
            0.0
        };
        out.push([mn, mx, rms]);
    }
    out
}

/// Peaks of (orig - proc) computed on the fly — no residual buffer clone.
pub(super) fn peaks_of_diff(orig: &AudioBuffer, proc: &AudioBuffer) -> Vec<[f32; 3]> {
    let frames = orig.channels.first().map(|c| c.len()).unwrap_or(0);
    if frames == 0 {
        return Vec::new();
    }
    let cols = (frames / 128).clamp(480, 6000);
    let per = (frames / cols).max(1);
    let mut out = Vec::new();
    for i in 0..cols {
        let a = i * per;
        let b = ((i + 1) * per).min(frames);
        if a >= b {
            break;
        }
        let (mut mn, mut mx, mut e, mut n) = (1f32, -1f32, 0f64, 0u64);
        for c in 0..orig.channels.len() {
            for j in a..b {
                let v = orig.channels[c][j] - proc.channels[c][j];
                mn = mn.min(v);
                mx = mx.max(v);
                e += (v as f64) * (v as f64);
                n += 1;
            }
        }
        let rms = if n > 0 {
            ((e / n as f64).sqrt()) as f32
        } else {
            0.0
        };
        out.push([mn, mx, rms]);
    }
    out
}

pub(super) fn spectrum_of(buf: &AudioBuffer) -> Vec<f32> {
    let ch0 = &buf.channels[0];
    let start = ch0.len().saturating_sub(8192) / 2;
    let seg: Vec<f32> = ch0[start..(start + 8192).min(ch0.len())].to_vec();
    let mags = soundcraft_dsp::spectrum::magnitude_db(&seg, 8192);
    let mut out = Vec::with_capacity(96);
    for i in 0..96 {
        let f = (i as f32 / 95.0).powf(2.2);
        let idx = ((f * (mags.len() as f32 - 1.0)) as usize).min(mags.len() - 1);
        out.push(mags[idx]);
    }
    out
}
