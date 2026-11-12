//! Regression: RBJ shelf coefficients (2026-11-12).
//!
//! The LowShelf/HighShelf coefficient blocks in `dsp::rbj_coeffs` were wrong
//! in three ways (outer A factor missing on b terms, alpha used in a0/a2
//! instead of 2*sqrt(A)*sin(w0), swapped (A-1)/(A+1) weighting in a1). The
//! feedback polynomial placed a pole OUTSIDE the unit circle for negative
//! shelf gains (worst case radius 3.7 at -12 dB), the recursive filter grew
//! to infinity, the `process_from` non-finite guard tripped, and the native
//! preview session create failed — so the whole timeline preview went silent.
//!
//! These tests pin finiteness across the shelf grid and across every
//! supported effect kind on an energetic signal.

use ner_audio::rack::{self, EffectAutomation, StereoBuf};
use ner_protocol::snapshot::Effect;
use serde_json::json;
use std::collections::HashMap;

fn effect(kind: &str, params: HashMap<String, serde_json::Value>) -> Effect {
    Effect {
        id: format!("effect_{kind}_shelf_regression"),
        kind: kind.into(),
        params,
        enabled: true,
    }
}

fn process(fx: Vec<Effect>, input: impl Fn(usize) -> (f32, f32)) -> Result<(), String> {
    let rack = rack::build_rack(&fx, "clip", &|e: &Effect| {
        EffectAutomation::collect(None, "clip", &e.id, &e.params)
    })?;
    let frames = 48_000;
    let (mut l, mut r) = (Vec::with_capacity(frames), Vec::with_capacity(frames));
    for i in 0..frames {
        let (a, b) = input(i);
        l.push(a);
        r.push(b);
    }
    let mut rack = rack;
    rack.process(&mut StereoBuf { l, r }, 48_000.0)
}

fn square(i: usize) -> (f32, f32) {
    if i % 110 < 55 {
        (0.9, -0.9)
    } else {
        (-0.9, 0.9)
    }
}

#[test]
fn bass_treble_shelves_at_negative_gain_stay_finite() {
    // The exact reported case: bass-treble with -12 dB shelves.
    let fx = vec![effect(
        "bass-treble",
        HashMap::from([
            ("bassGain".to_string(), json!(-12.0)),
            ("bassFreq".to_string(), json!(40.0)),
            ("trebleGain".to_string(), json!(-12.0)),
            ("trebleFreq".to_string(), json!(16000.0)),
        ]),
    )];
    process(fx, square).expect("bass-treble cut must not produce non-finite samples");
}

#[test]
fn parametric_eq_shelf_bands_negative_gain_stay_finite() {
    // parametric-eq drives the same rbj_coeffs path through shelf band types.
    let fx = vec![effect(
        "parametric-eq",
        HashMap::from([
            ("lowShelfEnable".to_string(), json!(true)),
            ("lowShelfType".to_string(), json!("lowshelf")),
            ("lowShelfFreq".to_string(), json!(60.0)),
            ("lowShelfGain".to_string(), json!(-18.0)),
            ("highShelfEnable".to_string(), json!(true)),
            ("highShelfType".to_string(), json!("highshelf")),
            ("highShelfFreq".to_string(), json!(12000.0)),
            ("highShelfGain".to_string(), json!(-18.0)),
        ]),
    )];
    process(fx, square).expect("parametric-eq shelf bands must not produce non-finite samples");
}

#[test]
fn every_supported_kind_full_scale_square_wave_stays_finite() {
    let kinds = [
        ("amplify-gain", json!({ "gainDb": 12.0 })),
        ("normalize", json!({ "targetPeakDb": -1.0 })),
        ("loudness-normalize", json!({ "targetLufs": -9.0 })),
        ("compressor", json!({})),
        ("limiter", json!({})),
        ("noise-gate", json!({})),
        ("expander", json!({})),
        ("de-esser", json!({})),
        ("de-hum", json!({})),
        ("noise-reduction", json!({})),
        ("pitch-shift", json!({})),
        ("de-click", json!({})),
        ("delay", json!({})),
        ("chorus", json!({})),
        ("flanger", json!({})),
        ("phaser", json!({})),
        ("graphic-eq", json!({})),
        ("multitap-delay", json!({})),
        ("analog-delay", json!({})),
        ("tube-compressor", json!({})),
        ("channel-mixer", json!({})),
        ("reverb", json!({})),
        ("stereo-tools", json!({})),
        ("speech-focus", json!({})),
        ("audio-saturation", json!({})),
        ("multiband-compressor", json!({})),
        ("scientific-filter", json!({})),
        ("standalone-filter", json!({})),
        ("dereverb", json!({})),
        ("fft-filter", json!({})),
        ("channel-volume", json!({ "left": 3.0, "right": -3.0 })),
        ("notch-filter", json!({ "n1_on": true, "n1_freq": 100.0, "n1_gain": -20.0, "width": 0 })),
        ("simple-eq", json!({ "low": 6.0, "mid": 6.0, "high": 6.0, "output": 0.0 })),
        ("distortion", json!({ "drive": 12.0, "curve": 0 })),
        ("dynamics-rack", json!({ "comp_on": true, "gate_on": true, "lim_on": true, "soft_clip": true })),
        ("vocal-enhancer", json!({ "mode": 0 })),
        ("binauralizer", json!({ "angle": 30.0, "head_size": 17.5, "mix": 100.0 })),
        ("ambisonics-panner", json!({ "pan": 45.0, "tilt": 20.0, "roll": 15.0 })),
        ("guitar-suite", json!({ "compressor": 30.0, "distortion": 40.0, "amp": 1, "filter": 0, "mix": 100.0 })),
        ("mastering", json!({ "eq_low": 3.0, "eq_mid": 2.0, "eq_high": 2.0, "exciter": 20.0, "loudness": 10.0, "widener": 120.0, "reverb": 10.0 })),
        ("surround-reverb", json!({ "room_size": 50.0, "decay": 1.5, "wet": 50.0, "dry": 50.0 })),
    ];
    for (kind, params) in kinds {
        let map: HashMap<String, serde_json::Value> = params
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let fx = vec![effect(kind, map)];
        if let Err(e) = process(fx, square) {
            panic!("supported kind {kind} produced non-finite output: {e}");
        }
    }
}
