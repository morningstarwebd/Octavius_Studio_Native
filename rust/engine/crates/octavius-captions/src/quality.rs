//! Audio quality metrics and adaptive thresholds (source `quality_estimator.py`).
//! STFT is computed in-process with rustfft; no librosa, no subprocess.

use rustfft::num_complex::Complex;
use rustfft::FftPlanner;

use crate::config::PipelineConfig;
use crate::error::{CaptionError, ErrorCode};
use crate::types::{AdaptiveThresholds, AudioMetrics};

const FRAME: usize = 1024;
const HOP: usize = 512;
const FALLBACK: AudioMetrics = AudioMetrics { snr_db: 20.0, speech_rate: 2.5, volume_rms: 0.05 };

fn round(v: f64, places: u32) -> f64 {
    let m = 10f64.powi(places as i32);
    (v * m).round() / m
}

/// Measure SNR, speech rate and RMS from decoded PCM samples.
pub fn measure_audio_quality(samples: &[f32], sample_rate: u32) -> Result<AudioMetrics, CaptionError> {
    if sample_rate == 0 {
        return Err(CaptionError::new(ErrorCode::InvalidAudio, "quality", "zero sample rate"));
    }
    if samples.is_empty() {
        return Err(CaptionError::new(ErrorCode::InvalidAudio, "quality", "empty audio"));
    }

    let rms = (samples.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt() as f64;

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FRAME);
    let mut frames: Vec<Vec<f32>> = Vec::new();
    let mut prev_mag: Option<Vec<f32>> = None;
    let mut flux_sum = 0.0f64;
    let mut flux_sq = 0.0f64;
    let mut onsets = 0usize;

    let mut pos = 0usize;
    while pos + FRAME <= samples.len() {
        let mut buf: Vec<Complex<f32>> = samples[pos..pos + FRAME]
            .iter().map(|&s| Complex::new(s, 0.0)).collect();
        fft.process(&mut buf);
        let mag: Vec<f32> = buf[..FRAME / 2].iter().map(|c| c.norm()).collect();

        // Harmonic/percussive proxy: local frequency smoothing keeps tonal
        // energy in "signal"; the residual is counted as noise.
        let half = 2usize;
        let smoothed: Vec<f32> = (0..mag.len()).map(|i| {
            let a = i.saturating_sub(half);
            let b = (i + half + 1).min(mag.len());
            mag[a..b].iter().sum::<f32>() / (b - a) as f32
        }).collect();

        let signal = smoothed.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / mag.len() as f64;
        let noise = mag.iter().zip(&smoothed)
            .map(|(m, s)| { let d = m - s; (d * d) as f64 })
            .sum::<f64>() / mag.len() as f64 + 1e-10;
        let snr = 10.0 * (signal / noise).log10();
        frames.push(vec![snr as f32]);

        if let Some(p) = &prev_mag {
            let flux = mag.iter().zip(p).map(|(m, q)| (m - q).max(0.0) as f64).sum::<f64>();
            flux_sum += flux;
            flux_sq += flux * flux;
        }
        prev_mag = Some(mag);
        pos += HOP;
    }

    // Onset detection: spectral-flux peaks above mean + 0.5σ.
    let count = frames.len().saturating_sub(1);
    if count > 0 {
        let mean = flux_sum / count as f64;
        let var = (flux_sq / count as f64 - mean * mean).max(0.0);
        let threshold = mean + 0.5 * var.sqrt();
        let mut prev_mag2: Option<Vec<f32>> = None;
        let mut p2 = 0usize;
        while p2 + FRAME <= samples.len() {
            let mut buf: Vec<Complex<f32>> = samples[p2..p2 + FRAME]
                .iter().map(|&s| Complex::new(s, 0.0)).collect();
            fft.process(&mut buf);
            let mag: Vec<f32> = buf[..FRAME / 2].iter().map(|c| c.norm()).collect();
            if let Some(p) = &prev_mag2 {
                let flux = mag.iter().zip(p).map(|(m, q)| (m - q).max(0.0) as f64).sum::<f64>();
                if flux > threshold { onsets += 1; }
            }
            prev_mag2 = Some(mag);
            p2 += HOP;
        }
    }

    let snr_db = frames.iter().map(|f| f[0] as f64).sum::<f64>() / frames.len().max(1) as f64;
    let duration = samples.len() as f64 / sample_rate as f64;
    let speech_rate = if duration > 0.0 { onsets as f64 / duration } else { 0.0 };

    Ok(AudioMetrics {
        snr_db: round(snr_db.clamp(-20.0, 60.0), 2),
        speech_rate: round(speech_rate, 2),
        volume_rms: round(rms, 4),
    })
}

/// Fallback wrapper: any measurement error yields the source fallback values.
pub fn measure_audio_quality_safe(samples: &[f32], sample_rate: u32) -> AudioMetrics {
    measure_audio_quality(samples, sample_rate).unwrap_or(FALLBACK)
}

/// Adaptive threshold deltas, clamps and rounding are byte-identical to source.
pub fn adaptive_thresholds(snr_db: f64, speech_rate: f64, cfg: &PipelineConfig) -> AdaptiveThresholds {
    let v = &cfg.values;
    let mut dual = v.dual_score_threshold;
    let mut align = v.align_avg_threshold;
    if snr_db < v.noisy_snr_threshold {
        dual += v.noisy_dual_delta;
        align += v.noisy_align_delta;
    }
    if speech_rate > v.fast_speech_threshold {
        align += v.fast_speech_align_delta;
    }
    AdaptiveThresholds {
        dual_score: (dual.max(0.60) * 100.0).round() / 100.0,
        align_avg: (align.max(0.50) * 100.0).round() / 100.0,
        confidence: v.confidence_reprocess,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PowerWordRules;

    fn cfg() -> PipelineConfig { PipelineConfig::default() }

    #[test]
    fn t068_adaptive_noisy() {
        let t = adaptive_thresholds(8.0, 2.5, &cfg());
        assert_eq!(t.dual_score, 0.75);
        assert_eq!(t.align_avg, 0.6);
    }

    #[test]
    fn t069_adaptive_fast_speech() {
        let t = adaptive_thresholds(20.0, 4.0, &cfg());
        assert_eq!(t.dual_score, 0.8);
        assert_eq!(t.align_avg, 0.62);
    }

    #[test]
    fn t070_adaptive_clamps() {
        let t = adaptive_thresholds(0.0, 9.0, &cfg());
        assert!(t.dual_score >= 0.60);
        assert!(t.align_avg >= 0.50);
        assert_eq!(t.dual_score, 0.75);
        assert_eq!(t.align_avg, 0.57);
    }

    #[test]
    fn t071_adaptive_rounding() {
        let t = adaptive_thresholds(9.999, 3.499, &cfg());
        assert_eq!(t.dual_score, 0.75);
        assert_eq!(t.align_avg, 0.60);
    }

    #[test]
    fn t072_quality_fallback_on_decode_error() {
        assert_eq!(measure_audio_quality_safe(&[], 16_000), FALLBACK);
        assert!(measure_audio_quality(&[], 16_000).is_err());
    }

    #[test]
    fn t073_quality_empty_audio() {
        assert_eq!(measure_audio_quality_safe(&[], 0), FALLBACK);
    }

    #[test]
    fn t155_parity_adaptive_thresholds() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/02_DATASETS/parity-golden-fixtures.json"
        )).unwrap();
        for case in fixture["fixtures"]["adaptive_threshold_cases"].as_array().unwrap() {
            let t = adaptive_thresholds(case["snr_db"].as_f64().unwrap(), case["speech_rate"].as_f64().unwrap(), &cfg());
            assert_eq!(t.dual_score, case["expected"]["dual_score"].as_f64().unwrap());
            assert_eq!(t.align_avg, case["expected"]["align_avg"].as_f64().unwrap());
        }
        assert_eq!(PowerWordRules::get().short_segment_threshold, 4);
    }
}
