//! Block-origin parity harness (Batch 2B Stage A).
//!
//! Reference: one whole-buffer `Rack::process` call (origin 0) — this is the
//! exact code path the export mixer and the current session pre-render use.
//! Candidate: `Rack::process_block` in chunks of 64 / 128 / 256 / 512 frames,
//! each call carrying the running absolute clip-local frame origin.
//!
//! Both racks are built independently from the same effect list, so no state
//! is shared between reference and candidate.
//!
//! PARITY SCOPE
//! ------------
//! * Static-param chains: every block size (64/128/256/512) must match,
//!   except effects whose DSP deliberately resets per internal 128-frame
//!   block (graphic-eq, speech-focus, scientific-filter — see the cases
//!   below). Those match only at 128-frame-aligned block grids.
//! * Animated chains: 128/256/512 must match bit-for-bit. 64-frame blocks
//!   are excluded *by construction*: the whole-buffer reference quantizes
//!   automation reads to its internal 128-frame blocks, while a 64-frame
//!   renderer reads automation at 64-frame boundaries — that is a finer
//!   automation sampling, not a bug. It is also not comparable against the
//!   128-block reference at a tight tolerance.
//! * Whole-buffer-only effects (noise-reduction, de-click, pitch-shift,
//!   tube-compressor, loudness-normalize) allocate per-call DSP state and
//!   are intentionally absent from this harness; they stay on the whole-clip
//!   fallback until their state is refactored to be persistent.
//! * Stage C refactored the limiter (true-latency backlog mode used by the
//!   live rack), delay, chorus, flanger, phaser and reverb (streaming
//!   overlap-save convolver used by the live rack) into persistent-state
//!   stages — covered by the "*_live" cases below.
//! * Live-mode stages are built via `build_rack_live` and expose `streaming`
//!   variants internally; whole vs blocks must remain bit-exact at aligned
//!   grids (all sizes here).
//!
//! Tolerance: 1e-6 absolute on f32 samples. Nothing here is relaxed to make
//! a failure pass — if an effect diverges, the test reports it.

use ner_audio::rack::{build_rack, build_rack_live, Rack, StereoBuf};
use ner_protocol::snapshot::{Effect, ExportKeyframeTrack, Keyframe};
use serde_json::json;
use std::collections::HashMap;

const SR: f64 = 48000.0;
const FRAMES: usize = 48000; // 1 s

fn kf(time_ms: f64, value: f64) -> Keyframe {
    Keyframe {
        extra: Default::default(),
        typed_value: None,
        id: String::new(),
        time: time_ms,
        value,
        interpolation: "linear".into(),
        handles: None,
        outgoing_interpolation: None,
        incoming_interpolation: None,
        out_handle: None,
        in_handle: None,
        preset_id: None,
        preset_params: None,
    }
}

fn fx(id: &str, kind: &str, params: Vec<(&str, serde_json::Value)>) -> Effect {
    Effect {
        id: id.into(),
        kind: kind.into(),
        params: params
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
        enabled: true,
    }
}

/// Deterministic 1 s stereo signal: low sub, two mid partials, an air partial,
/// and a slow transient burst every 4096 frames so dynamics stages move.
fn source_signal(frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f64 / SR;
        let burst = if i % 4096 < 64 { 1.8 } else { 1.0 };
        l.push(
            (0.08
                * (2.0 * std::f64::consts::PI * 97.0 * t + 1.1).sin()
                + 0.60 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()
                + 0.25 * (2.0 * std::f64::consts::PI * 2000.0 * t + 0.3).sin()) as f32
                * burst as f32,
        );
        r.push(
            (0.10 * (2.0 * std::f64::consts::PI * 131.0 * t + 2.0).sin()
                + 0.55 * (2.0 * std::f64::consts::PI * 523.25 * t + 0.2).sin()
                + 0.30 * (2.0 * std::f64::consts::PI * 3100.0 * t).sin()) as f32
                * burst as f32,
        );
    }
    (l, r)
}

struct Case {
    name: &'static str,
    effects: Vec<Effect>,
    /// Keyframed automation tracks, clip-local `effect.{id}.{param}` space.
    keyframes: Vec<(String, ExportKeyframeTrack)>,
    /// Block sizes for which this case must match the whole-buffer reference.
    block_sizes: &'static [usize],
    /// Build the live-streaming rack (ReverbLive / streaming Limiter) instead
    /// of the export fallback.
    live: bool,
}

fn build(
    effects: &[Effect],
    clip_id: &str,
    kfs: &HashMap<String, ExportKeyframeTrack>,
    live: bool,
) -> Rack {
    let build = if live { build_rack_live } else { build_rack };
    build(effects, clip_id, &|e: &Effect| {
        ner_audio::rack::EffectAutomation::collect(
            Some(&keyframes_map(kfs)),
            clip_id,
            &e.id,
            &e.params,
        )
    })
    .expect("rack must build for parity case")
}

fn keyframes_map(
    tracks: &HashMap<String, ExportKeyframeTrack>,
) -> HashMap<String, HashMap<String, ExportKeyframeTrack>> {
    HashMap::from([("clip".to_string(), tracks.clone())])
}

fn render_whole(
    effects: &[Effect],
    kfs: &HashMap<String, ExportKeyframeTrack>,
    live: bool,
) -> (Vec<f32>, Vec<f32>) {
    let (l, r) = source_signal(FRAMES);
    let mut rack = build(effects, "clip", kfs, live);
    let mut buf = StereoBuf { l, r };
    rack.process(&mut buf, SR).expect("whole-buffer render");
    (buf.l, buf.r)
}

fn render_blocked(
    effects: &[Effect],
    kfs: &HashMap<String, ExportKeyframeTrack>,
    block: usize,
    live: bool,
) -> (Vec<f32>, Vec<f32>) {
    let (src_l, src_r) = source_signal(FRAMES);
    let mut rack = build(effects, "clip", kfs, live);
    let mut out_l = Vec::with_capacity(FRAMES);
    let mut out_r = Vec::with_capacity(FRAMES);
    let mut origin = 0u64;
    while (origin as usize) < FRAMES {
        let n = block.min(FRAMES - origin as usize);
        let mut buf = StereoBuf {
            l: src_l[origin as usize..origin as usize + n].to_vec(),
            r: src_r[origin as usize..origin as usize + n].to_vec(),
        };
        rack.process_block(&mut buf, SR, origin).expect("block render");
        out_l.extend_from_slice(&buf.l);
        out_r.extend_from_slice(&buf.r);
        origin += n as u64;
    }
    (out_l, out_r)
}

fn assert_parity(case: &Case) {
    let kfs: HashMap<String, ExportKeyframeTrack> = case.keyframes.iter().cloned().collect();
    let (wl, wr) = render_whole(&case.effects, &kfs, case.live);
    for &block in case.block_sizes {
        let (bl, br) = render_blocked(&case.effects, &kfs, block, case.live);
        assert_eq!(bl.len(), wl.len(), "{}: block {block} length", case.name);
        assert_eq!(br.len(), wr.len(), "{}: block {block} length", case.name);
        let max_diff_l = wl
            .iter()
            .zip(&bl)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        let max_diff_r = wr
            .iter()
            .zip(&br)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        let max_diff = max_diff_l.max(max_diff_r);
        eprintln!(
            "[parity] {:40} block={:4} max_abs_diff={:.3e}",
            case.name, block, max_diff
        );
        assert!(
            max_diff <= 1e-6,
            "{}: block {block} max abs diff {max_diff:.3e} exceeds 1e-6",
            case.name
        );
        assert!(
            bl.iter().all(|v| v.is_finite()) && br.iter().all(|v| v.is_finite()),
            "{}: block {block} produced non-finite samples",
            case.name
        );
    }
}

const ALL_BLOCKS: &[usize] = &[64, 128, 256, 512];
const ALIGNED_BLOCKS: &[usize] = &[128, 256, 512];

#[test]
fn parity_static_chain_all_block_sizes() {
    let case = Case {
        name: "static chain (gain→peq→comp→sat)",
        effects: vec![
            fx("g1", "amplify-gain", vec![("gainDb", json!(-2.5)), ("channelLink", json!(true))]),
            fx(
                "peq",
                "parametric-eq",
                vec![
                    ("hpfEnable", json!(true)),
                    ("hpfFreq", json!(80.0)),
                    ("hpfQ", json!(0.7)),
                    ("band1Enable", json!(true)),
                    ("band1Type", json!("peaking")),
                    ("band1Freq", json!(500.0)),
                    ("band1Gain", json!(3.0)),
                    ("band1Q", json!(1.2)),
                    ("highShelfEnable", json!(true)),
                    ("highShelfFreq", json!(12000.0)),
                    ("highShelfGain", json!(-4.0)),
                    ("highShelfQ", json!(0.9)),
                ],
            ),
            fx(
                "comp",
                "compressor",
                vec![
                    ("thresholdDb", json!(-18.0)),
                    ("ratio", json!(3.0)),
                    ("attackMs", json!(5.0)),
                    ("releaseMs", json!(120.0)),
                    ("makeupGainDb", json!(2.0)),
                ],
            ),
            fx(
                "sat",
                "audio-saturation",
                vec![("drive", json!(25.0)), ("mixPct", json!(35.0))],
            ),
        ],
        keyframes: vec![],
        block_sizes: ALL_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_static_graphic_eq_block_aligned() {
    // GraphicEq rebuilds its biquad bank (fresh filter memory) every internal
    // 128-frame block by design. Exact parity therefore requires the block
    // grid to stay aligned to those 128 frames (128/256/512, never 64).
    let case = Case {
        name: "graphic-eq static b4/b15",
        effects: vec![fx(
            "geq",
            "graphic-eq",
            vec![("b4", json!(1.5)), ("b15", json!(-2.0)), ("masterGainDb", json!(0.5))],
        )],
        keyframes: vec![],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_animated_chain_block_aligned_sizes() {
    let case = Case {
        name: "animated chain (gain+peq+comp+sat keys)",
        effects: vec![
            fx("g1", "amplify-gain", vec![("gainDb", json!(0.0)), ("channelLink", json!(true))]),
            fx(
                "peq",
                "parametric-eq",
                vec![
                    ("band1Enable", json!(true)),
                    ("band1Type", json!("peaking")),
                    ("band1Freq", json!(800.0)),
                    ("band1Gain", json!(0.0)),
                    ("band1Q", json!(1.0)),
                ],
            ),
            fx(
                "comp",
                "compressor",
                vec![
                    ("thresholdDb", json!(-14.0)),
                    ("ratio", json!(2.5)),
                    ("attackMs", json!(8.0)),
                    ("releaseMs", json!(150.0)),
                ],
            ),
            fx(
                "sat",
                "audio-saturation",
                vec![("outputGainDb", json!(0.0)), ("mixPct", json!(100.0))],
            ),
        ],
        keyframes: vec![
            (
                "effect.g1.gainDb".to_string(),
                ExportKeyframeTrack {
                    property: "effect.g1.gainDb".into(),
                    keyframes: vec![kf(0.0, 0.0), kf(1000.0, 6.0206)],
                    default_value: 0.0,
                    value_type_name: None,
                },
            ),
            (
                "effect.peq.band1Gain".to_string(),
                ExportKeyframeTrack {
                    property: "effect.peq.band1Gain".into(),
                    keyframes: vec![kf(0.0, 0.0), kf(500.0, 4.5), kf(1000.0, -3.0)],
                    default_value: 0.0,
                    value_type_name: None,
                },
            ),
            (
                "effect.comp.thresholdDb".to_string(),
                ExportKeyframeTrack {
                    property: "effect.comp.thresholdDb".into(),
                    keyframes: vec![kf(0.0, -10.0), kf(1000.0, -30.0)],
                    default_value: -10.0,
                    value_type_name: None,
                },
            ),
            (
                "effect.sat.outputGainDb".to_string(),
                ExportKeyframeTrack {
                    property: "effect.sat.outputGainDb".into(),
                    keyframes: vec![kf(0.0, 0.0), kf(1000.0, 6.0206)],
                    default_value: 0.0,
                    value_type_name: None,
                },
            ),
        ],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_de_esser_animated() {
    let case = Case {
        name: "de-esser (freqHz keys)",
        effects: vec![fx(
            "ds",
            "de-esser",
            vec![
                ("freqHz", json!(6500.0)),
                ("thresholdDb", json!(-30.0)),
                ("reductionDb", json!(-8.0)),
                ("bandwidthOct", json!(1.0)),
                ("attackMs", json!(1.0)),
                ("releaseMs", json!(60.0)),
            ],
        )],
        keyframes: vec![(
            "effect.ds.freqHz".to_string(),
            ExportKeyframeTrack {
                property: "effect.ds.freqHz".into(),
                keyframes: vec![kf(0.0, 5000.0), kf(1000.0, 8000.0)],
                default_value: 6500.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_noise_gate_animated() {
    let case = Case {
        name: "noise-gate (thresholdDb keys)",
        effects: vec![fx(
            "gate",
            "noise-gate",
            vec![
                ("thresholdDb", json!(-45.0)),
                ("rangeDb", json!(-60.0)),
                ("attackMs", json!(5.0)),
                ("releaseMs", json!(150.0)),
                ("holdMs", json!(50.0)),
                ("hysteresisDb", json!(3.0)),
                ("ratio", json!(2.0)),
            ],
        )],
        keyframes: vec![(
            "effect.gate.thresholdDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.gate.thresholdDb".into(),
                keyframes: vec![kf(0.0, -40.0), kf(1000.0, -55.0)],
                default_value: -45.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_bass_treble_animated() {
    let case = Case {
        name: "bass-treble (bassGain keys)",
        effects: vec![fx(
            "bt",
            "bass-treble",
            vec![
                ("bassFreq", json!(120.0)),
                ("bassGain", json!(0.0)),
                ("trebleFreq", json!(8000.0)),
                ("trebleGain", json!(2.0)),
            ],
        )],
        keyframes: vec![(
            "effect.bt.bassGain".to_string(),
            ExportKeyframeTrack {
                property: "effect.bt.bassGain".into(),
                keyframes: vec![kf(0.0, -3.0), kf(1000.0, 6.0)],
                default_value: 0.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_static_effects_all_block_sizes() {
    for (name, effect) in [
        ("channel-mixer", fx("cm", "channel-mixer", vec![("leftFromRightPct", json!(8.0)), ("rightFromLeftPct", json!(6.0))])),
        ("stereo-tools", fx("st", "stereo-tools", vec![("widthPct", json!(110.0))])),
        ("de-hum", fx("dh", "de-hum", vec![("baseFreq", json!("60")), ("harmonics", json!(4.0)), ("notchQ", json!(18.0))])),
        ("normalize", fx("nrm", "normalize", vec![("targetPeakDb", json!(-1.0)), ("maxBoostDb", json!(24.0)), ("maxCutDb", json!(36.0)), ("__measuredPeakDb", json!(-6.0))])),
        ("multiband-compressor", fx("mbc", "multiband-compressor", vec![("crossoverLowHz", json!(120.0)), ("crossoverMidLowHz", json!(1500.0)), ("crossoverMidHighHz", json!(5000.0)), ("lowThresholdDb", json!(-20.0)), ("midLowThresholdDb", json!(-18.0)), ("midHighThresholdDb", json!(-16.0)), ("highThresholdDb", json!(-15.0))])),
        ("standalone-filter", fx("std", "standalone-filter", vec![("mode", json!(0.0)), ("cutoffHz", json!(1800.0)), ("q", json!(1.1)), ("slopeDb", json!(12.0)), ("gainDb", json!(-1.0)), ("mix", json!(100.0))])),
        ("scientific-filter", fx("sci", "scientific-filter", vec![("family", json!(0.0)), ("mode", json!(0.0)), ("order", json!(4.0)), ("cutoffHz", json!(1000.0)), ("rippleDb", json!(1.0)), ("gainDb", json!(0.0))])),
    ] {
        let case = Case {
            name,
            effects: vec![effect],
            keyframes: vec![],
            block_sizes: ALL_BLOCKS,
        live: false,
        };
        assert_parity(&case);
    }
}

#[test]
fn parity_speech_focus_block_aligned() {
    // SpeechFocus recreates its biquad bank and compressor fresh per internal
    // 128-frame block (no cross-block filter memory by design) — parity holds
    // only at 128-frame-aligned blocks.
    let case = Case {
        name: "speech-focus aligned",
        effects: vec![fx(
            "sf",
            "speech-focus",
            vec![("amount", json!(70.0)), ("clarity", json!(50.0)), ("backgroundSuppression", json!(60.0))],
        )],
        keyframes: vec![],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_scientific_filter_block_aligned() {
    // Kept as a pinned reference case; scientific-filter is now also
    // covered at every block size in `parity_static_effects_all_block_sizes`.
    let case = Case {
        name: "scientific-filter aligned",
        effects: vec![fx(
            "sci",
            "scientific-filter",
            vec![("family", json!(0.0)), ("mode", json!(0.0)), ("order", json!(4.0)), ("cutoffHz", json!(1000.0)), ("rippleDb", json!(1.0)), ("gainDb", json!(0.0))],
        )],
        keyframes: vec![],
        block_sizes: ALL_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_tube_compressor_static_live() {
    let case = Case {
        name: "tube-compressor static",
        effects: vec![fx(
            "tc",
            "tube-compressor",
            vec![
                ("thresholdDb", json!(-20.0)),
                ("ratio", json!(4.0)),
                ("attackMs", json!(10.0)),
                ("releaseMs", json!(100.0)),
                ("outputDb", json!(0.0)),
            ],
        )],
        keyframes: vec![],
        block_sizes: ALL_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_tube_compressor_animated_live() {
    let case = Case {
        name: "tube-compressor threshold keys",
        effects: vec![fx(
            "tc",
            "tube-compressor",
            vec![
                ("thresholdDb", json!(-16.0)),
                ("ratio", json!(4.0)),
                ("attackMs", json!(10.0)),
                ("releaseMs", json!(100.0)),
            ],
        )],
        keyframes: vec![(
            "effect.tc.thresholdDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.tc.thresholdDb".into(),
                keyframes: vec![kf(0.0, -14.0), kf(1000.0, -26.0)],
                default_value: -16.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_loudness_normalize_static() {
    let case = Case {
        name: "loudness-normalize static",
        effects: vec![fx(
            "ln",
            "loudness-normalize",
            vec![
                ("targetLufs", json!(-14.0)),
                ("truePeakCeiling", json!(-1.0)),
                ("__measuredLufs", json!(-16.0)),
            ],
        )],
        keyframes: vec![],
        block_sizes: ALL_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_multiband_compressor_animated() {
    let case = Case {
        name: "multiband compressor midLowGain keys",
        effects: vec![fx(
            "mbc",
            "multiband-compressor",
            vec![
                ("crossoverLowHz", json!(120.0)),
                ("crossoverMidLowHz", json!(1500.0)),
                ("crossoverMidHighHz", json!(5000.0)),
                ("lowThresholdDb", json!(-20.0)),
                ("midLowThresholdDb", json!(-18.0)),
                ("midHighThresholdDb", json!(-16.0)),
                ("highThresholdDb", json!(-15.0)),
                ("midLowGainDb", json!(0.0)),
            ],
        )],
        keyframes: vec![(
            "effect.mbc.midLowGainDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.mbc.midLowGainDb".into(),
                keyframes: vec![kf(0.0, 0.0), kf(1000.0, 6.0)],
                default_value: 0.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_fft_filter_at_64_frames() {
    let case = Case {
        name: "fft-filter hiGain keys @64",
        effects: vec![fx(
            "ff",
            "fft-filter",
            vec![
                ("lowGainDb", json!(0.0)),
                ("midGainDb", json!(0.0)),
                ("highGainDb", json!(4.0)),
                ("mix", json!(100.0)),
            ],
        )],
        keyframes: vec![(
            "effect.ff.highGainDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.ff.highGainDb".into(),
                keyframes: vec![kf(0.0, 0.0), kf(1000.0, 6.0)],
                default_value: 4.0,
                value_type_name: None,
            },
        )],
        block_sizes: &[64],
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_dereverb_at_64_frames() {
    let case = Case {
        name: "dereverb reductionDb @64",
        effects: vec![fx(
            "dr",
            "dereverb",
            vec![
                ("reductionDb", json!(6.0)),
                ("rt60", json!(1.2)),
                ("mix", json!(100.0)),
            ],
        )],
        keyframes: vec![(
            "effect.dr.reductionDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.dr.reductionDb".into(),
                keyframes: vec![kf(0.0, 2.0), kf(1000.0, 12.0)],
                default_value: 6.0,
                value_type_name: None,
            },
        )],
        block_sizes: &[64],
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_fft_filter_animated() {
    let case = Case {
        name: "fft-filter (lowGainDb keys)",
        effects: vec![fx(
            "ff",
            "fft-filter",
            vec![
                ("lowGainDb", json!(0.0)),
                ("midGainDb", json!(0.0)),
                ("highGainDb", json!(0.0)),
                ("mix", json!(100.0)),
            ],
        )],
        keyframes: vec![(
            "effect.ff.lowGainDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.ff.lowGainDb".into(),
                keyframes: vec![kf(0.0, 0.0), kf(1000.0, 6.0)],
                default_value: 0.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_dereverb_animated() {
    let case = Case {
        name: "dereverb (reductionDb keys)",
        effects: vec![fx(
            "dr",
            "dereverb",
            vec![
                ("reductionDb", json!(6.0)),
                ("rt60", json!(1.2)),
                ("mix", json!(100.0)),
            ],
        )],
        keyframes: vec![(
            "effect.dr.reductionDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.dr.reductionDb".into(),
                keyframes: vec![kf(0.0, 2.0), kf(1000.0, 14.0)],
                default_value: 6.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

#[test]
fn parity_graphic_eq_block_aligned() {
    // GraphicEq rebuilds its biquad bank every internal 128-frame block in
    // both paths; animated bands must therefore also match at 128/256/512.
    let case = Case {
        name: "graphic-eq (b7 keys)",
        effects: vec![fx(
            "geq",
            "graphic-eq",
            vec![("b7", json!(0.0)), ("masterGainDb", json!(0.0))],
        )],
        keyframes: vec![(
            "effect.geq.b7".to_string(),
            ExportKeyframeTrack {
                property: "effect.geq.b7".into(),
                keyframes: vec![kf(0.0, 0.0), kf(1000.0, 5.0)],
                default_value: 0.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: false,
    };
    assert_parity(&case);
}

// --- Batch 2B Stage C: live streaming stages ---------------------------
// Limiter (true-latency backlog), Delay/Chorus/Flanger/Phaser (persistent
// state) and ReverbLive (uniform overlap-save convolver) are exercised via
// `live = true`, which builds the live rack backend. Whole vs blocks must
// match bit-for-bit at aligned grids.

#[test]
fn parity_delay_static_live() {
    let case = Case {
        name: "delay static live",
        effects: vec![fx(
            "dly",
            "delay",
            vec![
                ("timeMs", json!(180.0)),
                ("feedbackPct", json!(35.0)),
                ("wetPct", json!(25.0)),
                ("dryPct", json!(80.0)),
                ("lowCutHz", json!(200.0)),
                ("highCutHz", json!(8000.0)),
            ],
        )],
        keyframes: vec![],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}

#[test]
fn parity_delay_animated_live() {
    let case = Case {
        name: "delay animated timeMs live",
        effects: vec![fx(
            "dly",
            "delay",
            vec![
                ("timeMs", json!(150.0)),
                ("feedbackPct", json!(35.0)),
                ("wetPct", json!(20.0)),
                ("dryPct", json!(80.0)),
            ],
        )],
        keyframes: vec![(
            "effect.dly.timeMs".to_string(),
            ExportKeyframeTrack {
                property: "effect.dly.timeMs".into(),
                keyframes: vec![kf(0.0, 150.0), kf(1000.0, 320.0)],
                default_value: 150.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}

#[test]
fn parity_chorus_animated_live() {
    let case = Case {
        name: "chorus animated rate/mix live",
        effects: vec![fx(
            "cho",
            "chorus",
            vec![
                ("rateHz", json!(1.5)),
                ("depthPct", json!(30.0)),
                ("mixPct", json!(40.0)),
            ],
        )],
        keyframes: vec![(
            "effect.cho.rateHz".to_string(),
            ExportKeyframeTrack {
                property: "effect.cho.rateHz".into(),
                keyframes: vec![kf(0.0, 0.8), kf(1000.0, 2.4)],
                default_value: 1.5,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}

#[test]
fn parity_flanger_animated_live() {
    let case = Case {
        name: "flanger animated depth/mix live",
        effects: vec![fx(
            "fla",
            "flanger",
            vec![
                ("rateHz", json!(0.5)),
                ("depthPct", json!(60.0)),
                ("mixPct", json!(50.0)),
                ("feedbackPct", json!(45.0)),
            ],
        )],
        keyframes: vec![(
            "effect.fla.depthPct".to_string(),
            ExportKeyframeTrack {
                property: "effect.fla.depthPct".into(),
                keyframes: vec![kf(0.0, 20.0), kf(1000.0, 90.0)],
                default_value: 60.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}

#[test]
fn parity_phaser_animated_live() {
    let case = Case {
        name: "phaser animated rate/mix live",
        effects: vec![fx(
            "pha",
            "phaser",
            vec![
                ("stages", json!(4.0)),
                ("centerHz", json!(800.0)),
                ("spread", json!(50.0)),
                ("rateHz", json!(0.8)),
                ("depthPct", json!(60.0)),
                ("mixPct", json!(50.0)),
                ("feedbackPct", json!(30.0)),
            ],
        )],
        keyframes: vec![(
            "effect.pha.rateHz".to_string(),
            ExportKeyframeTrack {
                property: "effect.pha.rateHz".into(),
                keyframes: vec![kf(0.0, 0.4), kf(1000.0, 1.6)],
                default_value: 0.8,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}

#[test]
fn parity_reverb_live_wet_dry() {
    let case = Case {
        name: "reverb (wet/dry keys) live",
        effects: vec![fx(
            "rev",
            "reverb",
            vec![
                ("roomSize", json!("room")),
                ("decaySec", json!(1.2)),
                ("damping", json!(40.0)),
                ("preDelayMs", json!(20.0)),
                ("wetPct", json!(25.0)),
                ("dryPct", json!(100.0)),
            ],
        )],
        keyframes: vec![(
            "effect.rev.wetPct".to_string(),
            ExportKeyframeTrack {
                property: "effect.rev.wetPct".into(),
                keyframes: vec![kf(0.0, 10.0), kf(1000.0, 40.0)],
                default_value: 25.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}

#[test]
fn parity_limiter_live_static() {
    let case = Case {
        name: "limiter static live",
        effects: vec![fx(
            "lim",
            "limiter",
            vec![
                ("lookaheadMs", json!(5.0)),
                ("ceilingDb", json!(-1.0)),
                ("thresholdDb", json!(-1.5)),
                ("releaseMs", json!(100.0)),
                ("outputGainDb", json!(0.0)),
            ],
        )],
        keyframes: vec![],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}

#[test]
fn parity_limiter_live_animated() {
    let case = Case {
        name: "limiter ceiling/release animated live",
        effects: vec![fx(
            "lim",
            "limiter",
            vec![
                ("lookaheadMs", json!(2.0)),
                ("ceilingDb", json!(-1.0)),
                ("thresholdDb", json!(-1.5)),
                ("releaseMs", json!(100.0)),
                ("outputGainDb", json!(0.0)),
            ],
        )],
        keyframes: vec![(
            "effect.lim.ceilingDb".to_string(),
            ExportKeyframeTrack {
                property: "effect.lim.ceilingDb".into(),
                keyframes: vec![kf(0.0, -0.5), kf(1000.0, -6.0)],
                default_value: -1.0,
                value_type_name: None,
            },
        )],
        block_sizes: ALIGNED_BLOCKS,
        live: true,
    };
    assert_parity(&case);
}
