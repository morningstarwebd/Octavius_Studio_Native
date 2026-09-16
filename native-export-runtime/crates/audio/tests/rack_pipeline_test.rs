//! End-to-end rack pipeline tests: decode → effect rack (with automation)
//! → volume/playbackRate keyframes → mix. These verify the contract's core
//! promise: effect.* keyframes actually drive the rendered audio.

use ner_audio::AudioMixer;
use ner_protocol::snapshot::{
    Effect, ExportClip, ExportKeyframeTrack, ExportSnapshot, Keyframe, TimeRange,
};
use serde_json::json;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static WAV_COUNTER: AtomicU64 = AtomicU64::new(0);

fn empty_snapshot() -> ExportSnapshot {
    ExportSnapshot {
        version: 1,
        evaluator_version: 1,
        scene_revision: 1,
        id: "test".into(),
        name: "test".into(),
        fps: 30.0,
        width: 1920,
        height: 1080,
        duration_ms: 10000.0,
        start_frame: 0,
        end_frame: 300,
        total_frames: 300,
        background: Default::default(),
        tracks: vec![],
        clips: vec![],
        transitions: vec![],
        keyframes_by_clip: Default::default(),
        fonts: vec![],
        global_grading: Default::default(),
    }
}

fn audio_clip(id: &str, from_ms: f64, to_ms: f64, src: &str, effects: Vec<Effect>) -> ExportClip {
    let mut details: HashMap<String, serde_json::Value> = HashMap::new();
    details.insert("src".into(), json!(src));
    details.insert("volume".into(), json!(1.0));
    ExportClip {
        id: id.into(),
        clip_type: "audio".into(),
        track_id: "t0".into(),
        name: "audio".into(),
        display: TimeRange {
            from: from_ms,
            to: to_ms,
        },
        trim: TimeRange {
            from: 0.0,
            to: (to_ms - from_ms),
        },
        transform: Default::default(),
        details,
        applied_effects: effects,
        keyframe_ids: vec![],
        source_fps: None,
        source_duration: None,
        is_merged: None,
        merged_clip_data: None,
    }
}

/// Write a stereo PCM16 WAV of `seconds` of constant `amplitude` at 48 kHz.
fn write_const_wav(dir: &Path, name: &str, seconds: f64, amplitude: f32) -> PathBuf {
    const RATE: u32 = 48000;
    const CHANNELS: u16 = 2;
    const BITS: u16 = 16;
    let frame_count = (seconds * RATE as f64) as u32;
    let data_len = (frame_count as usize) * CHANNELS as usize * 2;
    let byte_rate = RATE * CHANNELS as u32 * (BITS / 8) as u32;
    let block_align = CHANNELS * (BITS / 8);
    let mut buf = Vec::with_capacity(44 + data_len);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len as u32).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&CHANNELS.to_le_bytes());
    buf.extend_from_slice(&RATE.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&BITS.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&(data_len as u32).to_le_bytes());
    let s = (amplitude * i16::MAX as f32) as i16;
    for _ in 0..frame_count * CHANNELS as u32 {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    let path = dir.join(name);
    let mut f = File::create(&path).expect("create wav");
    f.write_all(&buf).expect("write wav");
    path
}

fn temp_dir() -> PathBuf {
    let n = WAV_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("ner_audio_rack_{}_{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

fn kf(time_ms: f64, value: f64) -> Keyframe {
    Keyframe {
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

/// Keyframed effect gain (0 dB → +6.02 dB over 1 s) must actually change the
/// rendered amplitude: first quarter ≈ source, last quarter ≈ ×2.
#[test]
fn test_rack_keyframed_gain_drives_output() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "tone.wav", 2.0, 0.25);

    let gain_effect = Effect {
        id: "fx1".into(),
        kind: "amplify-gain".into(),
        params: {
            let mut m = HashMap::new();
            m.insert("gainDb".into(), json!(0.0));
            m.insert("channelLink".into(), json!(true));
            m
        },
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a1",
        0.0,
        2000.0,
        src.to_str().unwrap(),
        vec![gain_effect],
    )];
    snap.keyframes_by_clip.insert(
        "a1".into(),
        HashMap::from([(
            "effect.fx1.gainDb".into(),
            ExportKeyframeTrack {
                property: "effect.fx1.gainDb".into(),
                keyframes: vec![kf(0.0, 0.0), kf(1000.0, 6.0206)],
                default_value: 0.0,
                value_type_name: None,
            },
        )]),
    );

    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    assert!(
        result.duration_secs >= 2.0,
        "duration {}",
        result.duration_secs
    );

    let frames = result.samples.len() / 2;
    let quarter = frames / 4;
    let amp_at = |frame: usize| result.samples[frame * 2].abs();
    let early = amp_at(quarter / 2);
    let late = amp_at(frames - quarter / 2);
    // First half: gain ≈ 0..+3 dB → amplitude between 0.25 and 0.36.
    assert!(
        (early - 0.25).abs() < 0.05,
        "early amplitude should be ~0.25, got {}",
        early
    );
    // Second half: gain +6.02 dB → amplitude ≈ 0.5.
    assert!(
        (late - 0.5).abs() < 0.05,
        "late amplitude should be ~0.5 (keyframe driven), got {}",
        late
    );
}

/// Static limiter holds a hot source at the −6 dBFS ceiling.
#[test]
fn test_rack_limiter_holds_ceiling() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "hot.wav", 0.5, 0.9);

    let limiter = Effect {
        id: "fx2".into(),
        kind: "limiter".into(),
        params: {
            let mut m = HashMap::new();
            m.insert("ceilingDb".into(), json!(-6.0));
            m.insert("thresholdDb".into(), json!(-6.0));
            m.insert("lookaheadMs".into(), json!(1.0));
            m
        },
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a2",
        0.0,
        500.0,
        src.to_str().unwrap(),
        vec![limiter],
    )];

    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    // Clip is 0.5s; the mix is padded by the limiter's release tail (~0.1s).
    // Sample well inside the clip content (t ≈ 0.42s).
    let sample_idx = 20000 * 2;
    let tail_amp = result.samples[sample_idx].abs();
    let ceiling = 10f64.powf(-6.0 / 20.0) as f32;
    assert!(
        tail_amp <= ceiling + 0.01,
        "limiter output {} must not exceed ceiling {}",
        tail_amp,
        ceiling
    );
    assert!(
        tail_amp > ceiling - 0.05,
        "limiter output {} should be AT the ceiling (not over-attenuated)",
        tail_amp
    );
}

/// Keyframed clip volume (percent) automation.
#[test]
fn test_keyframed_volume_automation() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "vol.wav", 1.0, 0.4);

    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip("a3", 0.0, 1000.0, src.to_str().unwrap(), vec![])];
    snap.keyframes_by_clip.insert(
        "a3".into(),
        HashMap::from([(
            "volume".into(),
            ExportKeyframeTrack {
                property: "volume".into(),
                keyframes: vec![kf(0.0, 100.0), kf(1000.0, 25.0)],
                default_value: 100.0,
                value_type_name: None,
            },
        )]),
    );

    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let frames = result.samples.len() / 2;
    // Frame 1 (block 0, t=0): volume 100% → 0.4.
    let early = result.samples[2].abs();
    // Last block (~t=997ms): volume ≈ 25.2% → ≈ 0.1008.
    let late = result.samples[(frames - 2) * 2].abs();
    assert!((early - 0.4).abs() < 0.03, "early ~0.4, got {}", early);
    assert!(
        (late - 0.1).abs() < 0.03,
        "late should be ~0.1 (25% of 0.4 via keyframes), got {}",
        late
    );
}

/// HARD FAIL rule: an audio effect without a native implementation must
/// REFUSE export, never render dry with a warning.
#[test]
fn test_unsupported_audio_effect_is_hard_error() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "unsup.wav", 0.3, 0.3);

    let mystery = Effect {
        id: "fx9".into(),
        kind: "mystery-effect-xyz".into(),
        params: HashMap::new(),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a9",
        0.0,
        300.0,
        src.to_str().unwrap(),
        vec![mystery],
    )];

    let mixer = AudioMixer::new(48000, 2);
    let err = mixer
        .render_audio(&snap, &dir)
        .expect_err("unsupported effect must hard-fail the export");
    assert!(
        err.to_string().contains("mystery-effect-xyz"),
        "error should name the effect: {}",
        err
    );
}

/// Combined acceptance chain (reviewer's cross-effect test, native side):
/// Gain (0→+6 dB keyframed) → Compressor (threshold −10→−30 keyframed) →
/// Limiter (−6 dB ceiling). Verifies sequencing, automation interplay, and
/// that the limiter caps the boosted signal.
#[test]
fn test_combined_rack_automation_chain() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "chain.wav", 2.0, 0.9);

    let gain = Effect {
        id: "g1".into(),
        kind: "amplify-gain".into(),
        params: HashMap::from([
            ("gainDb".into(), json!(0.0)),
            ("channelLink".into(), json!(true)),
        ]),
        enabled: true,
    };
    let comp = Effect {
        id: "c1".into(),
        kind: "compressor".into(),
        params: HashMap::from([
            ("thresholdDb".into(), json!(-10.0)),
            ("ratio".into(), json!(3.0)),
            ("attackMs".into(), json!(10.0)),
            ("releaseMs".into(), json!(100.0)),
            ("kneeDb".into(), json!(6.0)),
            ("makeupGainDb".into(), json!(0.0)),
            ("inputGainDb".into(), json!(0.0)),
            ("mix".into(), json!(100.0)),
        ]),
        enabled: true,
    };
    let limiter = Effect {
        id: "l1".into(),
        kind: "limiter".into(),
        params: HashMap::from([
            ("ceilingDb".into(), json!(-6.0)),
            ("thresholdDb".into(), json!(-6.0)),
            ("lookaheadMs".into(), json!(1.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a5",
        0.0,
        2000.0,
        src.to_str().unwrap(),
        vec![gain, comp, limiter],
    )];
    let mut kf_map: HashMap<String, ExportKeyframeTrack> = HashMap::new();
    kf_map.insert(
        "effect.g1.gainDb".into(),
        ExportKeyframeTrack {
            property: "effect.g1.gainDb".into(),
            keyframes: vec![kf(0.0, 0.0), kf(2000.0, 6.0206)],
            default_value: 0.0,
            value_type_name: None,
        },
    );
    kf_map.insert(
        "effect.c1.thresholdDb".into(),
        ExportKeyframeTrack {
            property: "effect.c1.thresholdDb".into(),
            keyframes: vec![kf(0.0, -10.0), kf(2000.0, -30.0)],
            default_value: -10.0,
            value_type_name: None,
        },
    );
    snap.keyframes_by_clip.insert("a5".into(), kf_map);

    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let ceiling = 10f64.powf(-6.0 / 20.0) as f32;

    let frames = result.samples.len() / 2;
    let max_sample = (0..frames)
        .map(|f| result.samples[f * 2].abs())
        .fold(0.0f32, f32::max);
    // Limiter is last: nothing may exceed the ceiling.
    assert!(
        max_sample <= ceiling + 0.01,
        "chain output {} must be capped by the limiter ceiling {}",
        max_sample,
        ceiling
    );

    // With MORE gain AND a LOWER threshold, the compressor works harder over
    // time: the late amplitude must be clearly below the early one.
    let early = result.samples[12000].abs(); // ~250 ms
    let late = result.samples[168000].abs(); // ~1750 ms
    assert!(
        late < early * 0.6,
        "automation interplay: late ({}) should be well below early ({})",
        late,
        early
    );
}

/// De-hum at 0 dB reduction is a bit-identical bypass (contract §10).
#[test]
fn test_de_hum_zero_reduction_is_bypass() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "hum.wav", 0.4, 0.3);

    let dehum = Effect {
        id: "fx3".into(),
        kind: "de-hum".into(),
        params: {
            let mut m = HashMap::new();
            m.insert("baseFreq".into(), json!("60"));
            m.insert("harmonics".into(), json!(4));
            m.insert("reductionDb".into(), json!(0.0));
            m.insert("notchQ".into(), json!(18.0));
            m
        },
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a4",
        0.0,
        400.0,
        src.to_str().unwrap(),
        vec![dehum],
    )];

    let mixer = AudioMixer::new(48000, 2);
    let processed = mixer.render_audio(&snap, &dir).unwrap();

    let mut bare = empty_snapshot();
    bare.clips = vec![audio_clip("a4", 0.0, 400.0, src.to_str().unwrap(), vec![])];
    let dry = mixer.render_audio(&bare, &dir).unwrap();

    // Constant-tone source: with 0 dB reduction the output equals the input.
    let n = processed.samples.len().min(dry.samples.len());
    let max_diff = (0..n)
        .map(|i| (processed.samples[i] - dry.samples[i]).abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_diff < 1e-4,
        "de-hum @ 0 dB must be a bypass; max sample diff {}",
        max_diff
    );
}

/// Write a stereo PCM16 WAV with DIFFERENT L/R constant amplitudes (48 kHz).
fn write_lr_wav(dir: &Path, name: &str, seconds: f64, amp_l: f32, amp_r: f32) -> PathBuf {
    const RATE: u32 = 48000;
    const CHANNELS: u16 = 2;
    const BITS: u16 = 16;
    let frame_count = (seconds * RATE as f64) as u32;
    let data_len = (frame_count as usize) * CHANNELS as usize * 2;
    let byte_rate = RATE * CHANNELS as u32 * (BITS / 8) as u32;
    let block_align = CHANNELS * (BITS / 8);
    let mut buf = Vec::with_capacity(44 + data_len);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len as u32).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&CHANNELS.to_le_bytes());
    buf.extend_from_slice(&RATE.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&BITS.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&(data_len as u32).to_le_bytes());
    let sl = (amp_l * i16::MAX as f32) as i16;
    let sr = (amp_r * i16::MAX as f32) as i16;
    for _ in 0..frame_count {
        buf.extend_from_slice(&sl.to_le_bytes());
        buf.extend_from_slice(&sr.to_le_bytes());
    }
    let path = dir.join(name);
    let mut f = File::create(&path).expect("create wav");
    f.write_all(&buf).expect("write wav");
    path
}

/// Phase 2 (reviewer §2): unlinked gains are INDEPENDENT per channel —
/// boosting only Left Gain must scale only the left channel.
#[test]
fn test_rack_unlinked_gain_is_per_channel() {
    let dir = temp_dir();
    let src = write_lr_wav(&dir, "lr.wav", 0.3, 0.2, 0.2);

    let gain = Effect {
        id: "gl1".into(),
        kind: "amplify-gain".into(),
        params: HashMap::from([
            ("channelLink".into(), json!(false)),
            ("leftGainDb".into(), json!(6.0206)), // ×2 on L only
            ("rightGainDb".into(), json!(0.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a6",
        0.0,
        300.0,
        src.to_str().unwrap(),
        vec![gain],
    )];

    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let mid = 10000 * 2; // well inside the clip
    let l = result.samples[mid].abs();
    let r = result.samples[mid + 1].abs();
    assert!(
        (l - 0.4).abs() < 0.03,
        "left channel should be boosted ×2 (0.2→0.4), got {}",
        l
    );
    assert!(
        (r - 0.2).abs() < 0.03,
        "right channel must be untouched (0.2), got {}",
        r
    );
}

/// Phase 2 (reviewer §2): linked mode moves BOTH channels with one gain.
#[test]
fn test_rack_linked_gain_moves_both_channels() {
    let dir = temp_dir();
    let src = write_lr_wav(&dir, "lr2.wav", 0.3, 0.2, 0.2);

    let gain = Effect {
        id: "gl2".into(),
        kind: "amplify-gain".into(),
        params: HashMap::from([
            ("channelLink".into(), json!(true)),
            ("gainDb".into(), json!(6.0206)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a7",
        0.0,
        300.0,
        src.to_str().unwrap(),
        vec![gain],
    )];

    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let mid = 10000 * 2;
    let l = result.samples[mid].abs();
    let r = result.samples[mid + 1].abs();
    assert!((l - 0.4).abs() < 0.03, "linked gain boosts L, got {}", l);
    assert!(
        (r - 0.4).abs() < 0.03,
        "linked gain boosts R equally, got {}",
        r
    );
}

/// Phase 1 hardening (reviewer contract): a stage that emits non-finite
/// samples is FAULTY — the rack must FAIL with a diagnostic naming the stage,
/// never render poisoned audio (preview quarantines + banners; export errs).
#[test]
fn test_rack_fails_loudly_on_non_finite_stage_output() {
    use ner_audio::rack::{self, EffectAutomation, StereoBuf};

    let effect = Effect {
        id: "g1".into(),
        kind: "amplify-gain".into(),
        params: {
            let mut m = HashMap::new();
            m.insert("gainDb".into(), json!(0.0));
            m.insert("channelLink".into(), json!(true));
            m
        },
        enabled: true,
    };
    let mut rack = rack::build_rack(&[effect], "clip-nan", &|_| {
        EffectAutomation::collect(None, "", "", &HashMap::new())
    })
    .expect("gain rack builds");

    // A single NaN sample (the Phase 0 latch seed) must abort the render.
    let mut buf = StereoBuf {
        l: vec![0.1, f32::NAN, 0.1],
        r: vec![0.1, 0.1, 0.1],
    };
    let err = rack
        .process(&mut buf, 48000.0)
        .expect_err("non-finite stage output must fail the export");
    assert!(
        err.contains("amplify-gain") && err.contains("effect g1"),
        "error must name the stage and effect: {}",
        err
    );

    // Same for ±Inf.
    let mut rack2 = rack::build_rack(
        &[Effect {
            id: "g2".into(),
            kind: "amplify-gain".into(),
            params: HashMap::new(),
            enabled: true,
        }],
        "clip-inf",
        &|_| EffectAutomation::collect(None, "", "", &HashMap::new()),
    )
    .unwrap();
    let mut buf2 = StereoBuf {
        l: vec![f32::INFINITY],
        r: vec![0.0],
    };
    let err2 = rack2
        .process(&mut buf2, 48000.0)
        .expect_err("Inf stage output must fail the export");
    assert!(
        err2.contains("effect g2"),
        "error names the effect: {}",
        err2
    );

    // Clean audio passes.
    let mut buf3 = StereoBuf {
        l: vec![0.1, -0.1, 0.2],
        r: vec![0.1, -0.1, 0.2],
    };
    rack.process(&mut buf3, 48000.0)
        .expect("clean audio passes the finite check");
}

/// Reviewer guardrails (§17): limiter ceiling can never exceed 0 dBTP even
/// with a corrupted/automated value, and expander ratio is floored at 1:1.
#[test]
fn test_rack_guardrails_clamp_extreme_params() {
    use ner_audio::rack::{self, EffectAutomation, StereoBuf};

    let limiter = Effect {
        id: "l1".into(),
        kind: "limiter".into(),
        params: HashMap::from([
            ("ceilingDb".into(), json!(6.0)), // invalid: above 0 dBTP
            ("thresholdDb".into(), json!(0.0)),
            ("lookaheadMs".into(), json!(1.0)),
        ]),
        enabled: true,
    };
    let mut rack = rack::build_rack(&[limiter], "clip-grd", &|_| {
        EffectAutomation::collect(None, "", "", &HashMap::new())
    })
    .unwrap();
    // Full-scale input; the ceiling clamp must hold output at ≤ 1.0.
    let mut buf = StereoBuf {
        l: vec![1.0; 480],
        r: vec![1.0; 480],
    };
    rack.process(&mut buf, 48000.0)
        .expect("clamped params stay finite");
    let max_l = buf.l.iter().fold(0.0f32, |a, &v| a.max(v));
    assert!(
        max_l <= 1.0 + 1e-4,
        "ceiling must clamp to ≤ 0 dBTP (1.0 linear), got {}",
        max_l
    );
}

/// Phase 5 (reviewer §16) — gate fixtures (native side; preview counterparts
/// in audio-gate-fixtures.test.ts). Above threshold → passes; below → Range
/// floor; extreme threshold → documented valid silence (finite).
#[test]
fn test_gate_fixture_open_passes() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "gopen.wav", 0.4, 0.5); // −6 dBFS > −45
    let gate = Effect {
        id: "gopen".into(),
        kind: "noise-gate".into(),
        params: HashMap::from([
            ("thresholdDb".into(), json!(-45.0)),
            ("rangeDb".into(), json!(-60.0)),
            ("attackMs".into(), json!(1.0)),
            ("releaseMs".into(), json!(20.0)),
            ("holdMs".into(), json!(0.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a12",
        0.0,
        400.0,
        src.to_str().unwrap(),
        vec![gate],
    )];
    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let mid = 12000 * 2;
    let out = result.samples[mid].abs();
    assert!(
        (out - 0.5).abs() < 0.03,
        "open gate passes unity (0.5), got {}",
        out
    );
}

#[test]
fn test_gate_fixture_closed_floors() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "gclosed.wav", 0.4, 0.002); // −54 dBFS < −45
    let gate = Effect {
        id: "gclosed".into(),
        kind: "noise-gate".into(),
        params: HashMap::from([
            ("thresholdDb".into(), json!(-45.0)),
            ("rangeDb".into(), json!(-60.0)),
            ("attackMs".into(), json!(1.0)),
            ("releaseMs".into(), json!(20.0)),
            ("holdMs".into(), json!(0.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a13",
        0.0,
        400.0,
        src.to_str().unwrap(),
        vec![gate],
    )];
    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let frames = result.samples.len() / 2;
    let max_sample = (0..frames)
        .map(|f| result.samples[f * 2].abs())
        .fold(0.0f32, f32::max);
    // −54 dBFS input × Range −60 dB → ≈ −114 dBFS; finite (Range, not −∞).
    assert!(
        max_sample < 1e-4,
        "closed gate floors the signal, max sample {}",
        max_sample
    );
    assert!(
        max_sample == max_sample && max_sample.is_finite(),
        "floor must be finite (never NaN/Inf)"
    );
}

#[test]
fn test_gate_fixture_extreme_threshold_floor() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "gextreme.wav", 0.4, 0.9); // −0.9 dBFS < 0 dB
    let gate = Effect {
        id: "gextreme".into(),
        kind: "noise-gate".into(),
        params: HashMap::from([
            ("thresholdDb".into(), json!(0.0)),
            ("rangeDb".into(), json!(-80.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a14",
        0.0,
        400.0,
        src.to_str().unwrap(),
        vec![gate],
    )];
    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let frames = result.samples.len() / 2;
    let max_sample = (0..frames)
        .map(|f| result.samples[f * 2].abs())
        .fold(0.0f32, f32::max);
    // The Phase 0 user repro: valid floor silence, all samples FINITE.
    assert!(
        max_sample <= 1e-3,
        "extreme threshold yields the Range floor, max {}",
        max_sample
    );
    assert!(max_sample.is_finite(), "floor silence is finite, never NaN");
}

/// Phase 4 (reviewer §15) — limiter fixtures against controlled vectors.
/// PCM16 cannot encode >full-scale, so hot input is produced by a pre-limiter
/// gain stage — which also exercises the outputGainDb parity path.
///
/// Fixture 1: +6 dBFS into a −6 dB ceiling → output true-peak ≤ −6 dBFS.
#[test]
fn test_limiter_fixture_hot_input_holds_ceiling() {
    let dir = temp_dir();
    // 0.5 (−6 dBFS) × gain +12 dB → +6 dBFS into the limiter.
    let src = write_const_wav(&dir, "hot6.wav", 0.4, 0.5);
    let gain = Effect {
        id: "hg".into(),
        kind: "amplify-gain".into(),
        params: HashMap::from([
            ("channelLink".into(), json!(true)),
            ("gainDb".into(), json!(12.0)),
        ]),
        enabled: true,
    };
    let limiter = Effect {
        id: "hl".into(),
        kind: "limiter".into(),
        params: HashMap::from([
            ("ceilingDb".into(), json!(-6.0)),
            ("thresholdDb".into(), json!(-6.0)),
            ("lookaheadMs".into(), json!(1.0)),
            ("releaseMs".into(), json!(50.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a8",
        0.0,
        400.0,
        src.to_str().unwrap(),
        vec![gain, limiter],
    )];
    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let ceiling = 10f64.powf(-6.0 / 20.0) as f32;
    let frames = result.samples.len() / 2;
    let max_sample = (0..frames)
        .map(|f| result.samples[f * 2].abs())
        .fold(0.0f32, f32::max);
    assert!(
        max_sample <= ceiling + 0.01,
        "hot input ({}) must be held at the −6 dB ceiling ({})",
        max_sample,
        ceiling
    );
    assert!(
        max_sample > ceiling - 0.05,
        "limiter should limit, not crush: output near the ceiling, got {}",
        max_sample
    );
}

/// Fixture 2: −20 dBFS into a −6 dB ceiling → essentially NO gain reduction.
#[test]
fn test_limiter_fixture_quiet_input_is_transparent() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "quiet.wav", 0.3, 0.1); // −20 dBFS
    let limiter = Effect {
        id: "ql".into(),
        kind: "limiter".into(),
        params: HashMap::from([
            ("ceilingDb".into(), json!(-6.0)),
            ("thresholdDb".into(), json!(-6.0)),
            ("lookaheadMs".into(), json!(1.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a10",
        0.0,
        300.0,
        src.to_str().unwrap(),
        vec![limiter],
    )];
    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let mid = 10000 * 2;
    let out = result.samples[mid].abs();
    assert!(
        (out - 0.1).abs() < 0.01,
        "quiet input must pass essentially untouched (0.1), got {}",
        out
    );
}

/// Fixture 3: −3 dBFS into a −6 dB ceiling → clear attenuation.
#[test]
fn test_limiter_fixture_mild_over_attenuates() {
    let dir = temp_dir();
    let src = write_const_wav(&dir, "mild.wav", 0.3, 0.708); // ≈ −3 dBFS
    let limiter = Effect {
        id: "ml".into(),
        kind: "limiter".into(),
        params: HashMap::from([
            ("ceilingDb".into(), json!(-6.0)),
            ("thresholdDb".into(), json!(-6.0)),
            ("lookaheadMs".into(), json!(1.0)),
        ]),
        enabled: true,
    };
    let mut snap = empty_snapshot();
    snap.clips = vec![audio_clip(
        "a11",
        0.0,
        300.0,
        src.to_str().unwrap(),
        vec![limiter],
    )];
    let mixer = AudioMixer::new(48000, 2);
    let result = mixer.render_audio(&snap, &dir).unwrap();
    let ceiling = 10f64.powf(-6.0 / 20.0) as f32;
    let mid = 10000 * 2;
    let out = result.samples[mid].abs();
    assert!(
        out < 0.708 - 0.05,
        "−3 dBFS input must be attenuated (got {}), not passed through",
        out
    );
    assert!(
        out <= ceiling + 0.01,
        "attenuated output must respect the ceiling ({} vs {})",
        out,
        ceiling
    );
}
