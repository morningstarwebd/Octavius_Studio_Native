//! Parity fixture: the exact demo generator the standalone server uses
//! (`apps/audio-lab-server/src/main.rs::fixture`), driven through the
//! extracted chain with the web UI's DEFAULT_STATE (`types.ts`).

use super::*;
use serde_json::json;

fn fixture() -> AudioBuffer {
    let sr = 48_000u32;
    let frames = (sr * 3) as usize;
    let mut ch = vec![0f32; frames];
    let mut rng: u64 = 0x1234_5678_9abc_def0;
    let mut lcg = move || {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((rng >> 40) as f32 / (1u64 << 23) as f32) - 1.0
    };
    let bursts = [(0.20, 0.90), (1.10, 1.80), (2.00, 2.70)];
    let mut prev = 0f32;
    for (i, s) in ch.iter_mut().enumerate() {
        let t = i as f32 / sr as f32;
        let mut env = 0f32;
        for &(a, b) in &bursts {
            if t >= a && t <= b {
                env = env.max(((t - a) / 0.03).min((b - t) / 0.03).clamp(0.0, 1.0));
            }
        }
        let voice = 0.30 * (2.0 * std::f32::consts::PI * 140.0 * t).sin()
            + 0.16 * (2.0 * std::f32::consts::PI * 420.0 * t).sin()
            + 0.07 * (2.0 * std::f32::consts::PI * 2400.0 * t).sin();
        let n = lcg();
        let d = n - prev;
        prev = n;
        let sib = if (1.25..1.45).contains(&t) {
            d * 0.10
        } else {
            0.0
        };
        *s = voice * env + n * 0.012 + sib;
    }
    AudioBuffer {
        sample_rate: sr,
        channels: vec![ch],
    }
}

fn default_state() -> Value {
    json!({
        "master": true, "nrOn": true, "nrStrength": 85, "nrMode": "wiener",
        "nrProfile": null, "audition": "cleaned", "gateOn": true,
        "clickOn": true, "clickSens": 50, "clickLarge": true,
        "humOn": true, "humHz": 50, "deessOn": true, "levOn": true,
        "eqOn": true, "lowcut": true, "preset": "natural",
        "gains": [0, 0, 0, -1.5, -0.5, 0, 0, 0, 0, 0],
        "warmth": 0, "clarity": 0, "air": 0, "satOn": false, "satAmt": 35,
        "loudOn": true, "loudTarget": -14, "match": true,
        "manualRegions": [], "roomTone": null
    })
}

#[test]
fn demo_fixture_default_state_converges_to_target() {
    let out = process_buffer(fixture(), &default_state()).expect("process");
    assert!(
        (out.duration_sec - 3.0).abs() < 0.01,
        "duration {}",
        out.duration_sec
    );
    assert_eq!(out.sample_rate, 48_000);
    assert_eq!(out.channels, 1);
    assert_eq!(out.cleaned.channels[0].len(), 144_000, "length preserved");
    assert!(
        out.lufs_after > -15.0 && out.lufs_after < -13.0,
        "loudness must converge near -14 LUFS, got {}",
        out.lufs_after
    );
    assert!(
        out.true_peak_after <= -0.5,
        "true peak {} dBTP",
        out.true_peak_after
    );
    assert!(out.lufs_before.is_finite() && out.lufs_after.is_finite());
    assert!(out.peaks.len() >= 480, "peaks {}", out.peaks.len());
    assert_eq!(out.spectrogram.len(), 240 * 96);
    assert_eq!(out.spectrum.len(), 96);
    assert!(out.orig_peaks.len() == out.peaks.len());
}

#[test]
fn master_off_is_passthrough_but_measured() {
    let mut state = default_state();
    state["master"] = json!(false);
    let src = fixture();
    let expected_first = src.channels[0][1000];
    let out = process_buffer(src, &state).expect("process");
    assert_eq!(out.cleaned.channels[0][1000], expected_first);
    assert_eq!(out.clicks_removed, 0);
}

#[test]
fn empty_audio_is_typed_error() {
    let empty = AudioBuffer {
        sample_rate: 48_000,
        channels: vec![vec![]],
    };
    assert!(process_buffer(empty, &default_state()).is_err());
}
