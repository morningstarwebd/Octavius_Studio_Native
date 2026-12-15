//! Whole-buffer voice-cleanup chain: the exact stage order the standalone
//! Audio Lab server runs (`apps/audio-lab-server/src/main.rs`), extracted so
//! both that server's JSON adapter and the Tauri shell's path-based commands
//! share one implementation. Callers own decode/encode; this module owns the
//! chain + measurements. `state` is the `FxState` JSON (`types.ts` mirror).

use craft_audio::AudioBuffer;
use serde_json::Value;

use crate::cleanup;
use crate::{measure_loudness, measure_loudness_and_true_peak, peak_linear, spectrogram_db};

/// Everything one render produces. `cleaned` is the final processed buffer;
/// `audition` is what the UI should play (cleaned, or the NR residual when
/// `state.audition == "residual"`). Peaks/spectrum/spectrogram are always
/// measured on `cleaned`, matching the standalone server.
pub struct ProcessOutcome {
    pub cleaned: AudioBuffer,
    pub audition: AudioBuffer,
    pub lufs_before: f32,
    pub lufs_after: f32,
    pub peak_db_after: f32,
    pub true_peak_after: f32,
    pub duration_sec: f64,
    pub sample_rate: u32,
    pub channels: usize,
    pub peaks: Vec<[f32; 3]>,
    pub orig_peaks: Vec<[f32; 3]>,
    pub residual_peaks: Option<Vec<[f32; 3]>>,
    pub spectrogram: Vec<f32>,
    pub spectrum: Vec<f32>,
    pub clicks: Vec<f64>,
    pub clicks_removed: usize,
    pub manual_filled_regions: usize,
    pub nr_profile_source: String,
    pub nr_profile_duration_sec: f64,
    pub nr_reduction_db: Option<f64>,
    pub speech_leakage_db: Option<f64>,
    pub nr_profile_spectrum_db: Vec<f32>,
    pub nr_mode: String,
}

/// Multiresolution peaks: column count scales with duration (480..6000),
/// each column [min, max, rms].
mod analysis;
mod stages;

use analysis::{peaks_of, peaks_of_diff, spectrum_of};

/// Run the full chain over `src` (consumed; the original is cloned up front
/// for orig peaks / residual diagnostics, exactly as the server does).
pub fn process_buffer(src: AudioBuffer, state: &Value) -> Result<ProcessOutcome, String> {
    let g = |k: &str, d: f64| state.get(k).and_then(|v| v.as_f64()).unwrap_or(d);
    let on = |k: &str, d: bool| state.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
    let mut buf = src;
    let sr = buf.sample_rate;
    let nch = buf.channels.len();
    let frames = buf.channels.first().map(|c| c.len()).unwrap_or(0);
    if frames == 0 || nch == 0 {
        return Err("empty audio (no frames)".to_string());
    }
    // Whole-buffer guard: the chain holds several full-buffer copies.
    if frames > sr as usize * 1800 {
        return Err(format!(
            "audio too long for whole-buffer processing ({} min > 30 min max)",
            frames / sr as usize / 60
        ));
    }
    let lufs_before = measure_loudness(&buf);
    let orig_peaks = peaks_of(&buf);
    let mut clicks_removed = 0usize;
    let mut click_locations: Vec<f64> = Vec::new();
    let mut manual_filled = 0usize;
    let orig_buf = buf.clone();
    let mut nr_profile_source = "auto".to_string();
    let mut nr_profile_duration = 0.0f64;
    let mut nr_profile_range: Option<(usize, usize)> = None;
    let mut nr_profile_arg_used: Option<(usize, usize)> = None;
    let mut after_nr: Option<AudioBuffer> = None;

    if on("master", true) {
        // Manual clean: regions filled ONLY from an explicitly selected
        // room-tone range. No tone set -> untouched, reported unfilled.
        let tone_range = state.get("roomTone").and_then(|t| {
            let a = t.get(0)?.as_f64()?;
            let b = t.get(1)?.as_f64()?;
            Some((
                ((a * sr as f64) as usize).min(frames),
                (((b * sr as f64) as usize).min(frames)),
            ))
        });
        if let (Some(regs), Some(tone)) = (
            state.get("manualRegions").and_then(|v| v.as_array()),
            tone_range,
        ) {
            let regions: Vec<(usize, usize)> = regs
                .iter()
                .filter_map(|r| {
                    let a = r.get(0)?.as_f64()?;
                    let b = r.get(1)?.as_f64()?;
                    Some((
                        (a * sr as f64) as usize,
                        ((b * sr as f64) as usize).min(frames),
                    ))
                })
                .collect();
            if !regions.is_empty() && tone.1 > tone.0 {
                cleanup::fill_regions_with_tone(&mut buf, &regions, tone);
                manual_filled = regions.len();
            }
        }
        // Declick FIRST (MAD detector designed for raw audio; after the gate
        // it false-repairs gate edges — Phase 2E). Also before hum so clicks
        // cannot excite notch ringing.
        if on("clickOn", true) {
            let locs = cleanup::declick_with_locations(
                &mut buf,
                (g("clickSens", 50.0) / 100.0) as f32,
                on("clickLarge", true),
            );
            clicks_removed = locs.len();
            click_locations = locs.iter().map(|&f| f as f64 / sr as f64).collect();
        }
        // Hum BEFORE noise reduction, Q=15 (Phase 2D): notch ringing tail is
        // cleaned with the pause instead of refilling it.
        if on("humOn", true) {
            cleanup::hum_notch_q(&mut buf, g("humHz", 50.0) as f32, 5, 15.0);
        }
        if on("nrOn", true) {
            let strength = (g("nrStrength", 85.0) / 100.0) as f32;
            let mut profile_arg: Option<(usize, usize)> = None;
            if let Some(pv) = state.get("nrProfile").filter(|v| !v.is_null()) {
                let psr = pv.get("sampleRate").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let pch = pv.get("channels").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                if psr == sr && pch == nch {
                    if let (Some(a), Some(b)) = (
                        pv.get("start").and_then(|v| v.as_f64()),
                        pv.get("end").and_then(|v| v.as_f64()),
                    ) {
                        let k0 = ((a * sr as f64) / 512.0).floor() as usize;
                        let k1 = (((b * sr as f64) / 512.0).ceil() as usize).max(k0 + 1);
                        profile_arg = Some((k0, k1));
                        nr_profile_source = "manual".to_string();
                        nr_profile_duration = b - a;
                        nr_profile_range = Some((
                            ((a * sr as f64) as usize).min(frames),
                            (((b * sr as f64) as usize).min(frames)),
                        ));
                    }
                } else {
                    nr_profile_source = "auto-fallback-incompatible".to_string();
                }
            }
            nr_profile_arg_used = profile_arg;
            if state.get("nrMode").and_then(|v| v.as_str()) == Some("rnnoise") {
                let orig_sr = sr;
                if orig_sr != 48_000 {
                    buf.channels =
                        soundcraft_dsp::offline::resample(&buf.channels, orig_sr, 48_000);
                    buf.sample_rate = 48_000;
                }
                for ch in buf.channels.iter_mut() {
                    let mut st = rnnoise::RnNoise::new();
                    st.denoise_mono(ch);
                }
                if orig_sr != 48_000 {
                    buf.channels =
                        soundcraft_dsp::offline::resample(&buf.channels, 48_000, orig_sr);
                    buf.sample_rate = orig_sr;
                }
            } else if state.get("nrMode").and_then(|v| v.as_str()) == Some("wiener") {
                cleanup::noise_reduce_wiener(&mut buf, strength, profile_arg);
            } else {
                cleanup::noise_reduce(&mut buf, strength, profile_arg);
            }
            after_nr = Some(buf.clone());
            // Pause gate: threshold auto-set from post-NR noise floor
            // (15th-percentile 0.25 s window RMS + 5..6 dB).
            if on("gateOn", true) {
                let win = (sr as usize) / 4;
                if win > 0 && frames > win {
                    let mut levels: Vec<f64> = Vec::new();
                    let mut s = 0usize;
                    while s + win <= frames {
                        let mut e = 0f64;
                        let mut n = 0u64;
                        for c in &buf.channels {
                            for &v in &c[s..s + win] {
                                e += (v as f64) * (v as f64);
                                n += 1;
                            }
                        }
                        if n > 0 {
                            levels.push((e / n as f64).sqrt());
                        }
                        s += win;
                    }
                    levels.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    if !levels.is_empty() {
                        let floor_rms =
                            levels[((levels.len() as f32 * 0.15) as usize).min(levels.len() - 1)];
                        let floor_db = 20.0 * floor_rms.log10().max(-144.0);
                        let thr = (floor_db + 6.0).clamp(-60.0, -12.0) as f32;
                        cleanup::pause_gate(&mut buf, thr, 3.0, 42.0);
                    }
                }
            }
        }
        stages::apply_voice_chain(&mut buf, state, sr, nch)?;
        if on("loudOn", true) {
            stages::apply_loudness(&mut buf, g("loudTarget", -14.0) as f32, sr, nch)?;
        }
    }

    let cleaned = buf;
    let (lufs_after, true_peak_after) = measure_loudness_and_true_peak(&cleaned);
    let peak = peak_linear(&cleaned);
    // NR diagnostics: RMS reduction over the manual profile range.
    let nr_reduction_db: Option<f64> = nr_profile_range.and_then(|(a, b)| {
        if b <= a {
            return None;
        }
        let rms = |src: &AudioBuffer| -> f64 {
            let mut e = 0f64;
            let mut n = 0u64;
            for c in &src.channels {
                for &v in &c[a..b] {
                    e += (v as f64) * (v as f64);
                    n += 1;
                }
            }
            if n == 0 {
                0.0
            } else {
                (e / n as f64).sqrt()
            }
        };
        let (o, p) = (rms(&orig_buf), rms(&cleaned));
        if o > 0.0 && p > 0.0 {
            Some(20.0 * (o / p).log10())
        } else {
            None
        }
    });
    // Residual audition buffer: original - after-NR (what NR removed).
    let audition_mode = state
        .get("audition")
        .and_then(|v| v.as_str())
        .unwrap_or("cleaned")
        .to_string();
    let audition = if audition_mode == "residual" {
        if let Some(ref an) = after_nr {
            let mut resid = orig_buf.clone();
            for (rc, ac) in resid.channels.iter_mut().zip(an.channels.iter()) {
                for (r, a) in rc.iter_mut().zip(ac.iter()) {
                    *r -= *a;
                }
            }
            resid
        } else {
            cleaned.clone()
        }
    } else {
        cleaned.clone()
    };
    let residual_peaks = after_nr.as_ref().map(|an| peaks_of_diff(&orig_buf, an));
    let speech_leakage_db: Option<f64> = after_nr.as_ref().map(|an| {
        let blk = 4096usize;
        let mut pairs: Vec<(f64, f64)> = Vec::new();
        let mut i = 0usize;
        while i < frames {
            let b = (i + blk).min(frames);
            let (mut eo, mut er, mut n) = (0f64, 0f64, 0u64);
            for c in 0..orig_buf.channels.len() {
                let ch_o = &orig_buf.channels[c];
                let ch_r = &an.channels[c];
                for j in i..b {
                    let o = ch_o[j] as f64;
                    let r = (ch_o[j] - ch_r[j]) as f64;
                    eo += o * o;
                    er += r * r;
                    n += 1;
                }
            }
            if n > 0 {
                pairs.push((eo / n as f64, er / n as f64));
            }
            i += blk;
        }
        pairs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let take = (pairs.len() / 10).max(1);
        let (so, sr_): (f64, f64) = pairs[..take]
            .iter()
            .fold((0.0, 0.0), |(ao, ar), p| (ao + p.0, ar + p.1));
        if so > 0.0 {
            10.0 * (sr_ / so).log10()
        } else {
            f64::NAN
        }
    });
    let nr_profile_spectrum_db = if on("nrOn", true) {
        cleanup::profile_spectrum_db(&orig_buf, nr_profile_arg_used, 64)
    } else {
        Vec::new()
    };
    let spectrogram = spectrogram_db(&cleaned, 240, 96);
    let spectrum = spectrum_of(&cleaned);
    let peaks = peaks_of(&cleaned);
    Ok(ProcessOutcome {
        cleaned,
        audition,
        lufs_before,
        lufs_after,
        peak_db_after: if peak > 0.0 {
            20.0 * peak.log10()
        } else {
            -144.0
        },
        true_peak_after,
        duration_sec: frames as f64 / sr as f64,
        sample_rate: sr,
        channels: nch,
        peaks,
        orig_peaks,
        residual_peaks,
        spectrogram,
        spectrum,
        clicks: click_locations,
        clicks_removed,
        manual_filled_regions: manual_filled,
        nr_profile_source,
        nr_profile_duration_sec: nr_profile_duration,
        nr_reduction_db,
        speech_leakage_db,
        nr_profile_spectrum_db,
        nr_mode: state
            .get("nrMode")
            .and_then(|v| v.as_str())
            .unwrap_or("subtract")
            .to_string(),
    })
}

#[cfg(test)]
mod tests;
