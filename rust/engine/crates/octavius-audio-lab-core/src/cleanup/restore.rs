//! Restoration stages: declick, hum notch cascade, pause gate, manual room-tone fill.

use craft_audio::AudioBuffer;
use soundcraft_dsp::biquad::{Biquad, Coeffs, FilterType};

/// Declick: detect short transients via second-derivative outliers against a
/// robust MAD threshold, repair by linear interpolation. Returns region count.
pub fn declick(buf: &mut AudioBuffer, sensitivity: f32, large: bool) -> usize {
    declick_with_locations(buf, sensitivity, large).len()
}

/// As `declick`, additionally returning repair locations (frame of each
/// region start, channel 0) for diagnostics display.
pub fn declick_with_locations(buf: &mut AudioBuffer, sensitivity: f32, large: bool) -> Vec<usize> {
    let sens = sensitivity.clamp(0.0, 1.0);
    let mut locations: Vec<usize> = Vec::new();
    for (ci, ch) in buf.channels.iter_mut().enumerate() {
        if ch.len() < 16 { continue; }
        let mut d2: Vec<f32> = vec![0.0; ch.len()];
        for i in 1..ch.len() - 1 { d2[i] = ch[i] - 0.5 * (ch[i - 1] + ch[i + 1]); }
        let mut abs: Vec<f32> = d2.iter().map(|v| v.abs()).collect();
        abs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mad = abs[abs.len() / 2].max(1e-9);
        let thresh = mad * (44.0 - sens * 28.0);
        let half = if large { 24usize } else { 4usize };
        // Local RMS in 256-sample blocks: a click must also dwarf its neighbourhood,
        // which rejects ordinary speech/noise curvature.
        let block_rms: Vec<f32> = ch.chunks(256).map(|b| (b.iter().map(|v| v * v).sum::<f32>() / b.len() as f32).sqrt()).collect();
        let mut flagged = vec![false; ch.len()];
        for i in 1..ch.len() - 1 {
            let local = block_rms[(i / 256).min(block_rms.len() - 1)];
            if d2[i].abs() > thresh && ch[i].abs() > 3.0 * local { flagged[i] = true; }
        }
        let mut i = 0usize;
        while i < ch.len() {
            if !flagged[i] { i += 1; continue; }
            let a = i.saturating_sub(half);
            let mut b = i;
            while b + 1 < ch.len() && (flagged[b + 1] || b + 1 - i <= half) && b + 1 < i + half * 8 { b += 1; }
            let lo_v = ch[a]; let hi_v = *ch.get(b + 1).unwrap_or(&ch[b]);
            let span = (b - a + 2).max(2) as f32;
            for j in a..=b { ch[j] = lo_v + (hi_v - lo_v) * ((j - a + 1) as f32 / span); }
            if ci == 0 { locations.push(a); }
            i = b + 2;
        }
    }
    locations
}

/// Pause gate: RMS-based downward expander. Per 10 ms block, target gain
/// reduction = clamp((threshold − blockRMS_dB) × expansion, 0, range);
/// smoothed in the dB domain (open 5 ms / close 80 ms one-pole) and linearly
/// interpolated per sample. Linked across channels (max block RMS).
pub fn pause_gate(buf: &mut AudioBuffer, threshold_db: f32, expansion: f32, range_db: f32) {
    let sr = buf.sample_rate as usize;
    if sr == 0 || buf.channels.is_empty() { return; }
    let block = (sr / 100).max(64); // 10 ms
    let frames = buf.channels[0].len();
    let nblocks = frames.div_ceil(block);
    if nblocks == 0 { return; }
    let mut gr = vec![0f32; nblocks];
    for (bi, g) in gr.iter_mut().enumerate() {
        let a = bi * block; let b = ((bi + 1) * block).min(frames);
        let mut e = 0f64; let mut n = 0u64;
        for c in &buf.channels { for &v in &c[a..b] { e += (v as f64) * (v as f64); n += 1; } }
        let rms_db = if n > 0 { 10.0 * (e / n as f64).log10() } else { -144.0 };
        *g = ((threshold_db as f64 - rms_db) * expansion as f64).clamp(0.0, range_db as f64) as f32;
    }
    // Smooth: opening (GR decreasing) fast 5 ms, closing (GR increasing) 80 ms.
    let open_c = (-1.0f32 / (0.005 * sr as f32)).exp();
    let close_c = (-1.0f32 / (0.080 * sr as f32)).exp();
    let mut sm = vec![0f32; nblocks];
    let mut cur = gr[0];
    for i in 0..nblocks {
        let c = if gr[i] < cur { open_c.powf(block as f32) } else { close_c.powf(block as f32) };
        cur = gr[i] + (cur - gr[i]) * c;
        sm[i] = cur;
    }
    // Second smoothing pass backwards for pre-ramp before onsets.
    let mut cur = sm[nblocks - 1];
    for i in (0..nblocks).rev() {
        let c = if sm[i] < cur { open_c.powf(block as f32) } else { close_c.powf(block as f32) };
        cur = sm[i] + (cur - sm[i]) * c;
        sm[i] = cur;
    }
    for ch in buf.channels.iter_mut() {
        for i in 0..frames {
            let bi = (i / block).min(nblocks - 1);
            let frac = (i % block) as f32 / block as f32;
            let next = sm.get(bi + 1).copied().unwrap_or(sm[bi]);
            let g = sm[bi] + (next - sm[bi]) * frac;
            ch[i] *= 10f32.powf(-g / 20.0);
        }
    }
}

/// Hum removal: notch cascade at fundamental + harmonics (50 or 60 Hz).
/// Q=30 (original baseline; see `hum_notch_q` for the Phase-2D parameter).
pub fn hum_notch(buf: &mut AudioBuffer, hz: f32, harmonics: u32) {
    hum_notch_q(buf, hz, harmonics, 30.0);
}

/// Hum removal with explicit Q (Phase 2D candidate evaluation).
/// RBJ notch: pole radius → ringing decay τ ≈ Q/(π·f0) seconds, so at
/// 50 Hz Q=30 rings for ~0.19 s time-constant (~1 s visible tail) while
/// the exact-centre stopband zero is Q-independent. Lower Q widens the
/// stopband (better tolerance to hum frequency drift, more speech-band
/// intrusion near harmonics) and shortens the tail proportionally.
pub fn hum_notch_q(buf: &mut AudioBuffer, hz: f32, harmonics: u32, q: f32) {
    let sr = buf.sample_rate as f32;
    for h in 1..=harmonics {
        let f = hz * h as f32;
        if f >= sr / 2.0 { break; }
        let coeffs = Coeffs::design(FilterType::Notch, f, q, 0.0, sr);
        for ch in buf.channels.iter_mut() {
            let mut bq = Biquad::new(coeffs);
            bq.process_block(ch);
        }
    }
}

/// Manual clean: fill regions [(start_frame, end_frame)] with room tone
/// looped from the explicit `tone` source range, 5 ms edge fades.
/// Callers must supply a user-selected noise-only range; there is
/// deliberately no default-from-start behaviour.
pub fn fill_regions_with_tone(buf: &mut AudioBuffer, regions: &[(usize, usize)], tone_range: (usize, usize)) {
    let sr = buf.sample_rate as usize;
    let fade = (sr / 200).max(1);
    for ch in buf.channels.iter_mut() {
        let a_tone = tone_range.0.min(ch.len());
        let b_tone = tone_range.1.min(ch.len()).max(a_tone);
        if b_tone <= a_tone { return; }
        let tone: Vec<f32> = ch[a_tone..b_tone].to_vec();
        let tone_len = tone.len();
        for &(a, b) in regions {
            let a = a.min(ch.len()); let b = b.min(ch.len()).max(a);
            for i in a..b {
                let v = tone[(i - a) % tone_len];
                let fin = ((i - a) as f32 / fade as f32).min(1.0);
                let fout = (((b - i) as f32) / fade as f32).min(1.0);
                let g = fin.min(fout);
                ch[i] = ch[i] * (1.0 - g) + v * g;
            }
        }
    }
}

