//! Voice-EQ/plugin stage and the loudness maximizer convergence, extracted
//! verbatim from `process_buffer` (stage order unchanged).

use craft_audio::AudioBuffer;
use serde_json::Value;
use soundcraft_dsp::biquad::{Biquad, Coeffs, FilterType};

use crate::{build_chain, measure_loudness, measure_true_peak_db, process_chunked, PluginSpec};

const BANDS: [f32; 10] = [
    31.0, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];
const BLOCK: usize = 8192;

pub(super) fn apply_voice_chain(
    buf: &mut AudioBuffer,
    state: &Value,
    sr: u32,
    nch: usize,
) -> Result<(), String> {
    let g = |k: &str, d: f64| state.get(k).and_then(|v| v.as_f64()).unwrap_or(d);
    let on = |k: &str, d: bool| state.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
    // Plugin chain specs (dynamic from state).
    let mut specs = Vec::new();
    let mut sat_params = [("drive", 0.0f32), ("mix", 100.0f32)];
    let mut eq1_specs: Vec<(f32, f32, f32, f32)> = Vec::new();
    if on("deessOn", true) {
        specs.push(PluginSpec {
            id: "de_esser",
            params: &[("freq", 6000.0), ("range", 12.0), ("threshold", -30.0)],
        });
    }
    if on("eqOn", true) {
        if on("lowcut", true) {
            eq1_specs.push((3.0, 80.0, 0.0, 0.707));
            eq1_specs.push((3.0, 80.0, 0.0, 0.707));
        }
        let w = g("warmth", 0.0) as f32;
        if w.abs() > 0.01 {
            eq1_specs.push((1.0, 150.0, w, 0.707));
        }
        let c = g("clarity", 0.0) as f32;
        if c.abs() > 0.01 {
            eq1_specs.push((0.0, 3000.0, c, 1.0));
        }
        let a = g("air", 0.0) as f32;
        if a.abs() > 0.01 {
            eq1_specs.push((2.0, 8000.0, a, 0.707));
        }
        if on("satOn", false) {
            sat_params[0].1 = (g("satAmt", 35.0) * 0.18) as f32;
            specs.push(PluginSpec {
                id: "saturator",
                params: &sat_params,
            });
        }
    }
    if on("levOn", true) {
        specs.push(PluginSpec {
            id: "compressor",
            params: &[
                ("threshold", -20.0),
                ("ratio", 3.0),
                ("attack", 10.0),
                ("release", 150.0),
                ("knee", 6.0),
                ("makeup", 3.0),
            ],
        });
    }
    // Low-cut + tilt sections via taken Biquad designs (same math as eq_1band).
    if on("eqOn", true) {
        let kinds = [
            FilterType::Peak,
            FilterType::LowShelf,
            FilterType::HighShelf,
            FilterType::HighPass,
        ];
        for &(ty, f, gn, q) in &eq1_specs {
            let coeffs = Coeffs::design(kinds[ty as usize], f, q, gn, sr as f32);
            for ch in buf.channels.iter_mut() {
                Biquad::new(coeffs).process_block(ch);
            }
        }
        if let Some(gains) = state.get("gains").and_then(|v| v.as_array()) {
            for (i, gv) in gains.iter().take(10).enumerate() {
                let gn = gv.as_f64().unwrap_or(0.0) as f32;
                if gn.abs() > 0.01 {
                    let coeffs = Coeffs::design(FilterType::Peak, BANDS[i], 1.41, gn, sr as f32);
                    for ch in buf.channels.iter_mut() {
                        Biquad::new(coeffs).process_block(ch);
                    }
                }
            }
        }
    }
    if !specs.is_empty() {
        let mut chain = build_chain(&specs, sr, nch, BLOCK)?;
        *buf = process_chunked(&mut chain, buf, BLOCK);
    }
    Ok(())
}

pub(super) fn apply_loudness(
    buf: &mut AudioBuffer,
    target: f32,
    sr: u32,
    nch: usize,
) -> Result<(), String> {
    // Maximizer is ALWAYS last; loudness converged via DRIVE so no
    // post-trim can undo the ceiling. True-peak re-check loop after.
    // (Caller gates on loudOn; `target` already resolved.)
    {
        let pre = buf.clone();
        let mut drive = 6.0f32;
        for _ in 0..5 {
            let thr = -drive;
            let maxspec = [PluginSpec {
                id: "maximizer",
                params: &[("threshold", thr), ("ceiling", -1.0), ("release", 50.0)],
            }];
            let mut mx = build_chain(&maxspec, sr, nch, BLOCK)?;
            *buf = process_chunked(&mut mx, &pre, BLOCK);
            let cur = measure_loudness(buf);
            if !cur.is_finite() {
                break;
            }
            let err = target - cur;
            if err.abs() <= 0.05 {
                break;
            }
            drive = (drive + err).clamp(0.0, 12.0);
        }
        for _ in 0..3 {
            let tp = measure_true_peak_db(buf);
            if !tp.is_finite() || tp <= -1.0 {
                break;
            }
            drive = (drive - (tp + 1.0)).clamp(0.0, 12.0);
            let thr = -drive;
            let maxspec = [PluginSpec {
                id: "maximizer",
                params: &[("threshold", thr), ("ceiling", -1.0), ("release", 50.0)],
            }];
            let mut mx = build_chain(&maxspec, sr, nch, BLOCK)?;
            *buf = process_chunked(&mut mx, &pre, BLOCK);
        }
    }
    Ok(())
}
