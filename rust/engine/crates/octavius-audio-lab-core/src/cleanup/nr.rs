//! Spectral noise reduction (Subtract / Wiener) + noise-profile learning.

use craft_audio::AudioBuffer;
use rustfft::num_complex::Complex;
use rustfft::FftPlanner;

use super::{frame_list, hann, windowed, WIN};

/// Spectral gain estimator selection (Phase 2 experiment; default stays Subtract).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NrMode { Subtract, Wiener }

/// Baseline spectral-subtraction noise reduction (frozen Phase 2 baseline).
/// `strength` 0..1. Profile frames are taken from `profile` (frame range)
/// or, if None, the quietest 20% of frames.
pub fn noise_reduce(buf: &mut AudioBuffer, strength: f32, profile: Option<(usize, usize)>) {
    noise_reduce_mode(buf, strength, profile, NrMode::Subtract, None);
}

/// Decision-directed Wiener-style estimator (candidate, measured against baseline).
pub fn noise_reduce_wiener(buf: &mut AudioBuffer, strength: f32, profile: Option<(usize, usize)>) {
    noise_reduce_mode(buf, strength, profile, NrMode::Wiener, None);
}

/// Suppression diagnostics (CRITICAL AUDIT Rule 5): describes the ACTUAL
/// applied per-bin gains (after all smoothing, i.e. the values multiplied
/// into the FFT), measured during reduction. Collecting them never alters
/// the gains. Gain dB histogram resolution is 0.25 dB over [-60, 0] dB.
/// Frame classification: "speech-active" = mono frame RMS > 2x the median
/// RMS of the profile-selected frames; "noise-only" = RMS < 1.25x that
/// median (frames between are in neither class). Counts are channel-frames.
#[derive(Clone, Debug)]
pub struct NrDiagnostics {
    pub total_bins: u64,
    pub mean_gain_db: f32,
    pub median_gain_db: f32,
    pub pct_at_least_3db: f32,
    pub pct_at_least_6db: f32,
    pub pct_at_least_10db: f32,
    pub pct_at_least_15db: f32,
    pub speech_bins: u64,
    pub speech_mean_gain_db: f32,
    pub speech_median_gain_db: f32,
    pub speech_pct_at_least_6db: f32,
    pub speech_pct_at_least_10db: f32,
    pub noise_bins: u64,
    pub noise_mean_gain_db: f32,
    pub noise_median_gain_db: f32,
    pub noise_pct_at_least_6db: f32,
    pub noise_pct_at_least_10db: f32,
    /// Energy-weighted (by bin power |X|^2) mean gain dB. Unweighted bin
    /// means are dominated by empty bins even during speech; these show
    /// what happens to the energy-carrying bins.
    pub weighted_mean_gain_db: f32,
    pub speech_weighted_mean_gain_db: f32,
    pub noise_weighted_mean_gain_db: f32,
    /// Mean applied gain (dB) per band [20-120, 120-400, 400-1k, 1-3k, 3-7k, 7-12k, 12k+].
    pub band_mean_gain_db: [f32; 7],
    pub band_noise_mean_gain_db: [f32; 7],
    /// Estimated noise power per band: mean over bins of profile_mag^2 * 1.443
    /// (STFT magnitude^2 scale, same scaling as the reducer's gamma).
    pub band_profile_power: [f32; 7],
}

const HIST_BINS: usize = 241; // 0.25 dB steps over [-60, 0]
#[derive(Clone)]
struct DiagCollector {
    hist_all: [u64; HIST_BINS], hist_speech: [u64; HIST_BINS], hist_noise: [u64; HIST_BINS],
    sum_all: f64, sum_speech: f64, sum_noise: f64,
    wsum_all: f64, wsum_speech: f64, wsum_noise: f64,
    wtot_all: f64, wtot_speech: f64, wtot_noise: f64,
    cnt_all: u64, cnt_speech: u64, cnt_noise: u64,
    band_sum: [f64; 7], band_cnt: [u64; 7],
    band_noise_sum: [f64; 7], band_noise_cnt: [u64; 7],
    band_profile_power: [f32; 7],
}
impl DiagCollector {
    fn new() -> Self {
        Self { hist_all: [0; HIST_BINS], hist_speech: [0; HIST_BINS], hist_noise: [0; HIST_BINS],
               sum_all: 0.0, sum_speech: 0.0, sum_noise: 0.0,
               wsum_all: 0.0, wsum_speech: 0.0, wsum_noise: 0.0, wtot_all: 0.0, wtot_speech: 0.0, wtot_noise: 0.0,
               cnt_all: 0, cnt_speech: 0, cnt_noise: 0,
               band_sum: [0.0; 7], band_cnt: [0; 7], band_noise_sum: [0.0; 7], band_noise_cnt: [0; 7],
               band_profile_power: [0.0; 7] }
    }
    fn push(&mut self, gain: f32, speech: bool, noise: bool, band: usize, power: f32) {
        let db = (20.0 * gain.max(1e-6).log10()).clamp(-60.0, 0.0) as f64;
        let p = power as f64;
        let idx = (((db + 60.0) / 0.25) as usize).min(HIST_BINS - 1);
        self.hist_all[idx] += 1; self.sum_all += db; self.cnt_all += 1;
        self.wsum_all += db * p; self.wtot_all += p;
        self.band_sum[band] += db; self.band_cnt[band] += 1;
        if speech {
            self.hist_speech[idx] += 1; self.sum_speech += db; self.cnt_speech += 1;
            self.wsum_speech += db * p; self.wtot_speech += p;
        }
        if noise {
            self.hist_noise[idx] += 1; self.sum_noise += db; self.cnt_noise += 1;
            self.wsum_noise += db * p; self.wtot_noise += p;
            self.band_noise_sum[band] += db; self.band_noise_cnt[band] += 1;
        }
    }
    fn median(hist: &[u64; HIST_BINS], cnt: u64) -> f32 {
        if cnt == 0 { return 0.0; }
        let target = cnt.div_ceil(2);
        let mut acc = 0u64;
        for (i, &c) in hist.iter().enumerate() {
            acc += c;
            if acc >= target { return -60.0 + i as f32 * 0.25 + 0.125; }
        }
        0.0
    }
    fn pct_at_least(hist: &[u64; HIST_BINS], cnt: u64, db: f32) -> f32 {
        if cnt == 0 { return 0.0; }
        // bins entirely below -db (histogram resolution 0.25 dB)
        let upto = (((-db + 60.0) / 0.25) as usize).min(HIST_BINS);
        100.0 * hist[..upto].iter().sum::<u64>() as f32 / cnt as f32
    }
    fn finish(self) -> NrDiagnostics {
        let mean = |s: f64, c: u64| if c > 0 { (s / c as f64) as f32 } else { 0.0 };
        let mut band_mean = [0f32; 7]; let mut band_noise = [0f32; 7];
        for b in 0..7 {
            band_mean[b] = mean(self.band_sum[b], self.band_cnt[b]);
            band_noise[b] = mean(self.band_noise_sum[b], self.band_noise_cnt[b]);
        }
        NrDiagnostics {
            total_bins: self.cnt_all,
            mean_gain_db: mean(self.sum_all, self.cnt_all),
            median_gain_db: Self::median(&self.hist_all, self.cnt_all),
            pct_at_least_3db: Self::pct_at_least(&self.hist_all, self.cnt_all, 3.0),
            pct_at_least_6db: Self::pct_at_least(&self.hist_all, self.cnt_all, 6.0),
            pct_at_least_10db: Self::pct_at_least(&self.hist_all, self.cnt_all, 10.0),
            pct_at_least_15db: Self::pct_at_least(&self.hist_all, self.cnt_all, 15.0),
            speech_bins: self.cnt_speech,
            speech_mean_gain_db: mean(self.sum_speech, self.cnt_speech),
            speech_median_gain_db: Self::median(&self.hist_speech, self.cnt_speech),
            speech_pct_at_least_6db: Self::pct_at_least(&self.hist_speech, self.cnt_speech, 6.0),
            speech_pct_at_least_10db: Self::pct_at_least(&self.hist_speech, self.cnt_speech, 10.0),
            noise_bins: self.cnt_noise,
            noise_mean_gain_db: mean(self.sum_noise, self.cnt_noise),
            noise_median_gain_db: Self::median(&self.hist_noise, self.cnt_noise),
            noise_pct_at_least_6db: Self::pct_at_least(&self.hist_noise, self.cnt_noise, 6.0),
            noise_pct_at_least_10db: Self::pct_at_least(&self.hist_noise, self.cnt_noise, 10.0),
            weighted_mean_gain_db: if self.wtot_all > 0.0 { (self.wsum_all / self.wtot_all) as f32 } else { 0.0 },
            speech_weighted_mean_gain_db: if self.wtot_speech > 0.0 { (self.wsum_speech / self.wtot_speech) as f32 } else { 0.0 },
            noise_weighted_mean_gain_db: if self.wtot_noise > 0.0 { (self.wsum_noise / self.wtot_noise) as f32 } else { 0.0 },
            band_mean_gain_db: band_mean,
            band_noise_mean_gain_db: band_noise,
            band_profile_power: self.band_profile_power,
        }
    }
}

fn band_of_freq(f: f32) -> usize {
    if f < 120.0 { 0 } else if f < 400.0 { 1 } else if f < 1000.0 { 2 } else if f < 3000.0 { 3 }
    else if f < 7000.0 { 4 } else if f < 12000.0 { 5 } else { 6 }
}

/// Wiener with diagnostics (identical gains to `noise_reduce_wiener`).
pub fn noise_reduce_wiener_diag(buf: &mut AudioBuffer, strength: f32, profile: Option<(usize, usize)>) -> NrDiagnostics {
    let mut c = DiagCollector::new();
    noise_reduce_mode(buf, strength, profile, NrMode::Wiener, Some(&mut c));
    c.finish()
}

/// Subtract with diagnostics (identical gains to `noise_reduce`).
pub fn noise_reduce_diag(buf: &mut AudioBuffer, strength: f32, profile: Option<(usize, usize)>) -> NrDiagnostics {
    let mut c = DiagCollector::new();
    noise_reduce_mode(buf, strength, profile, NrMode::Subtract, Some(&mut c));
    c.finish()
}

fn noise_reduce_mode(buf: &mut AudioBuffer, strength: f32, profile: Option<(usize, usize)>, mode: NrMode, diag: Option<&mut DiagCollector>) {
    let strength = strength.clamp(0.0, 1.0);
    if strength <= 0.0 || buf.channels.is_empty() || buf.channels[0].len() < WIN { return; }
    let win = hann(WIN);
    let bins = WIN / 2 + 1;
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(WIN);
    let ifft = planner.plan_fft_inverse(WIN);
    let mono: Vec<f32> = buf.channels.iter().fold(vec![0f32; buf.channels[0].len()], |mut a, c| {
        for (x, y) in a.iter_mut().zip(c) { *x += y / buf.channels.len() as f32; }
        a
    });
    let starts = frame_list(&mono);
    if starts.len() < 4 { return; }

    // Profile: average magnitude per bin over selected frames.
    let mut profile_mag = vec![0f32; bins];
    let mut fft_in = vec![Complex::new(0f32, 0f32); WIN];
    let selected: Vec<usize> = select_profile_frames(&mono, &starts, profile);
    if selected.is_empty() { return; }
    // Per-bin MEDIAN magnitude over selected frames: robust when some
    // "quiet" frames still contain breath/quiet speech (mean would learn them).
    let mut mags: Vec<Vec<f32>> = Vec::with_capacity(selected.len());
    for &k in &selected {
        windowed(&mono, starts[k], &win, &mut fft_in);
        fft.process(&mut fft_in);
        mags.push(fft_in[..bins].iter().map(|c| c.norm()).collect());
    }
    for b in 0..bins {
        let mut col: Vec<f32> = mags.iter().map(|m| m[b]).collect();
        col.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
        profile_mag[b] = col[col.len() / 2];
    }

    // Diagnostics-only frame classification (no effect on gains): median
    // RMS of profile-selected frames is the noise reference level.
    let frame_rms: Vec<f32> = starts.iter().map(|&s| {
        let e: f32 = mono[s..(s + WIN).min(mono.len())].iter().map(|v| v * v).sum();
        e.sqrt()
    }).collect();
    let mut sel_rms: Vec<f32> = selected.iter().map(|&k| frame_rms[k]).collect();
    sel_rms.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let ref_rms = if sel_rms.is_empty() { 0.0 } else { sel_rms[sel_rms.len() / 2] };
    let frame_speech: Vec<bool> = frame_rms.iter().map(|r| ref_rms > 0.0 && *r > 2.0 * ref_rms).collect();
    let frame_noise: Vec<bool> = frame_rms.iter().map(|r| ref_rms > 0.0 && *r < 1.25 * ref_rms).collect();
    let sr_diag = buf.sample_rate as f32;
    let band_of_bin: Vec<usize> = (0..bins).map(|b| band_of_freq(b as f32 * sr_diag / WIN as f32)).collect();
    let mut diag = diag;
    if let Some(d) = diag.as_deref_mut() {
        // Estimated noise power per band (mean of profile_mag^2 * 1.443).
        let mut sums = [0f64; 7]; let mut counts = [0u64; 7];
        for b in 0..bins {
            let band = band_of_bin[b];
            sums[band] += (profile_mag[b] * profile_mag[b] * 1.443) as f64;
            counts[band] += 1;
        }
        for band in 0..7 {
            d.band_profile_power[band] = if counts[band] > 0 { (sums[band] / counts[band] as f64) as f32 } else { 0.0 };
        }
    }

    // Second pass per channel: smoothed spectral gains, overlap-add.
    let floor = 1.0 - strength * 0.97; // residual floor gain (85% -> 0.176 ~= -15.1 dB)
    // Frequency-dependent aggressiveness: speech fundamentals/formants live
    // below ~1 kHz (scale 1.0, unchanged); hiss dominates above 6 kHz where
    // speech energy is sparse, so scale strength up to 2.2x there (log ramp).
    // Measured motivation: reference output has ~14 dB less 7-12 kHz energy
    // during loud speech than ours at uniform strength.
    let sr_f = buf.sample_rate as f32;
    let hf_scale: Vec<f32> = (0..bins).map(|b| {
        let f = b as f32 * sr_f / WIN as f32;
        if f <= 1000.0 { 1.0 }
        else if f >= 6000.0 { 2.2 }
        else { 1.0 + 1.2 * ((f / 1000.0).ln() / (6.0f32).ln()) }
    }).collect();
    for ch in buf.channels.iter_mut() {
        let mut out = vec![0f32; ch.len() + WIN];
        let mut norm = vec![0f32; ch.len() + WIN];
        let mut prev_gain = vec![1f32; bins];
        let mut prev_gamma = vec![0f32; bins];
        for (fi, &s) in starts.iter().enumerate() {
            windowed(ch, s, &win, &mut fft_in);
            fft.process(&mut fft_in);
            let mut gains = vec![1f32; bins];
            let mut gammas = vec![0f32; bins];
            for b in 0..bins {
                let mag = fft_in[b].norm();
                gains[b] = match mode {
                    NrMode::Subtract => {
                        // Power-domain subtraction: sqrt(max(mag^2-(aP)^2, (floor*mag)^2))/mag
                        if mag <= 1e-9 { floor } else {
                            let sub = 2.6 * strength * hf_scale[b] * profile_mag[b];
                            ((mag * mag - sub * sub).max((floor * mag) * (floor * mag))).sqrt() / mag
                        }
                    }
                    NrMode::Wiener => {
                        // Decision-directed a priori SNR (Ephraim-Malah style):
                        // xi = a*G_prev^2*gamma_prev + (1-a)*max(gamma-1,0), a=0.98
                        // noise power from median magnitude (Rayleigh: E[x^2]=1.443*median^2)
                        let noise_pow = profile_mag[b] * profile_mag[b] * 1.443 * (1.0 + 1.5 * strength * hf_scale[b]);
                        let gamma = (mag * mag) / (noise_pow + 1e-12);
                        gammas[b] = gamma;
                        let xi = 0.98 * prev_gain[b] * prev_gain[b] * prev_gamma[b] + 0.02 * (gamma - 1.0).max(0.0);
                        (xi / (1.0 + xi)).clamp(floor, 1.0)
                    }
                };
            }
            // frequency smoothing (3-bin) then temporal smoothing (Subtract only;
            // Wiener smoothing is inherent in the decision-directed recursion)
            let smooth: Vec<f32> = (0..bins).map(|b| {
                let a = gains[b.saturating_sub(1)]; let c = gains[(b + 1).min(bins - 1)];
                (a + gains[b] + c) / 3.0
            }).collect();
            match mode {
                NrMode::Subtract => { for b in 0..bins { gains[b] = prev_gain[b] * 0.25 + smooth[b] * 0.75; } }
                NrMode::Wiener => { gains = smooth; }
            }
            // Diagnostics: record the FINAL applied gains (post-smoothing).
            if let Some(d) = diag.as_deref_mut() {
                let sp = frame_speech[fi]; let nz = frame_noise[fi];
                for b in 0..bins { d.push(gains[b], sp, nz, band_of_bin[b], fft_in[b].norm_sqr()); }
            }
            prev_gain = gains.clone();
            prev_gamma = gammas;
            for b in 0..bins { fft_in[b] *= gains[b]; }
            ifft.process(&mut fft_in);
            let scale = 1.0 / WIN as f32;
            for i in 0..WIN {
                out[s + i] += fft_in[i].re * win[i] * scale;
                norm[s + i] += win[i] * win[i];
            }
        }
        for i in 0..ch.len() {
            if norm[i] > 1e-6 { ch[i] = out[i] / norm[i]; }
        }
    }
}

/// Frame selection for the noise profile: explicit range, or the quietest
/// 20% of frames (by window RMS). Shared by reduction and profile display
/// so the displayed spectrum is the spectrum actually used.
fn select_profile_frames(mono: &[f32], starts: &[usize], profile: Option<(usize, usize)>) -> Vec<usize> {
    match profile {
        Some((a, b)) => starts.iter().enumerate().filter(|(k, _)| *k >= a && *k < b).map(|(k, _)| k).collect(),
        None => {
            let mut rms: Vec<(f32, usize)> = starts.iter().enumerate().map(|(k, &s)| {
                let e: f32 = mono[s..(s + WIN).min(mono.len())].iter().map(|v| v * v).sum();
                (e.sqrt(), k)
            }).collect();
            rms.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let take = (rms.len() / 5).max(1);
            rms[..take].iter().map(|r| r.1).collect()
        }
    }
}

/// Median-magnitude noise profile spectrum (dB, log-resampled to `out_bins`),
/// computed independently from the audio — the same estimator the reducer uses.
pub fn profile_spectrum_db(buf: &AudioBuffer, profile: Option<(usize, usize)>, out_bins: usize) -> Vec<f32> {
    if buf.channels.is_empty() || buf.channels[0].len() < WIN || out_bins == 0 { return Vec::new(); }
    let mono: Vec<f32> = buf.channels.iter().fold(vec![0f32; buf.channels[0].len()], |mut a, c| {
        for (x, y) in a.iter_mut().zip(c) { *x += y / buf.channels.len() as f32; }
        a
    });
    let starts = frame_list(&mono);
    let selected = select_profile_frames(&mono, &starts, profile);
    if selected.is_empty() { return Vec::new(); }
    let win = hann(WIN);
    let bins = WIN / 2 + 1;
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(WIN);
    let mut fft_in = vec![Complex::new(0f32, 0f32); WIN];
    let mut mags: Vec<Vec<f32>> = Vec::with_capacity(selected.len());
    for &k in &selected {
        windowed(&mono, starts[k], &win, &mut fft_in);
        fft.process(&mut fft_in);
        mags.push(fft_in[..bins].iter().map(|c| c.norm()).collect());
    }
    let mut prof = vec![0f32; bins];
    for b in 0..bins {
        let mut col: Vec<f32> = mags.iter().map(|m| m[b]).collect();
        col.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
        prof[b] = col[col.len() / 2];
    }
    let scale = 2.0 / (WIN as f32 * 0.5);
    (0..out_bins).map(|i| {
        let f = if out_bins == 1 { 0.0 } else { (i as f32 / (out_bins - 1) as f32).powf(2.2) };
        let idx = ((f * (bins - 1) as f32) as usize).min(bins - 1);
        soundcraft_dsp::gain_to_db(prof[idx] * scale)
    }).collect()
}
