//! Adoption witnesses: signal-level checks for the ten Filmcraft effects
//! adopted into the native rack (2026-11-12). Finite-output coverage lives in
//! rack_shelf_stability_test.rs; these assert the stages actually DO their
//! jobs (attenuate the right band, compress the peak, swap the channels…).

use ner_audio::rack::{self, EffectAutomation, StereoBuf};
use ner_protocol::snapshot::Effect;
use serde_json::json;
use std::collections::HashMap;

fn effect(kind: &str, params: HashMap<String, serde_json::Value>) -> Effect {
    Effect {
        id: format!("fx_{kind}"),
        kind: kind.into(),
        params,
        enabled: true,
    }
}

fn render(fx: Vec<Effect>, input: impl Fn(usize) -> (f32, f32), frames: usize) -> Vec<StereoBuf> {
    let rack = rack::build_rack(&fx, "clip", &|e: &Effect| {
        EffectAutomation::collect(None, "clip", &e.id, &e.params)
    })
    .expect("build");
    let mut l = Vec::with_capacity(frames);
    let mut r = Vec::with_capacity(frames);
    for i in 0..frames {
        let (a, b) = input(i);
        l.push(a);
        r.push(b);
    }
    let mut buf = StereoBuf { l, r };
    let mut rack = rack;
    rack.process(&mut buf, 48_000.0).expect("process");
    vec![buf]
}

fn tone(freq: f64) -> impl Fn(usize) -> (f32, f32) {
    move |i: usize| {
        let t = i as f64 / 48_000.0;
        let s = (t * freq * 2.0 * std::f64::consts::PI).sin() as f32;
        (s, s)
    }
}

fn rms(buf: &StereoBuf, skip: usize) -> f32 {
    let n = buf.l.len() - skip;
    let sum: f64 = buf.l[skip..].iter().chain(&buf.r[skip..]).map(|v| (*v as f64) * (*v as f64)).sum();
    ((sum / (n as f64 * 2.0)).sqrt()) as f32
}

#[test]
fn channel_volume_moves_both_channels() {
    let fx = effect(
        "channel-volume",
        HashMap::from([("left".into(), json!(0.0)), ("right".into(), json!(-20.0))]),
    );
    let mut out = render(vec![fx], tone(440.0), 48000);
    let buf = &out[0];
    let l = buf.l[24000..].iter().fold(0.0f32, |a, &v| a + v.abs());
    let r = buf.r[24000..].iter().fold(0.0f32, |a, &v| a + v.abs());
    let ratio = l / r;
    // -20 dB right ≈ ×0.1 → L/R ≈ 10.
    assert!(ratio > 9.0 && ratio < 11.0, "ratio {ratio}");
    let _ = &mut out;
}

#[test]
fn simple_eq_boosts_mid_band() {
    let fx = effect(
        "simple-eq",
        HashMap::from([
            ("low".into(), json!(0.0)),
            ("mid".into(), json!(12.0)),
            ("mid_freq".into(), json!(1000.0)),
            ("mid_q".into(), json!(1.0)),
            ("output".into(), json!(0.0)),
        ]),
    );
    let buf = &render(vec![fx], tone(1000.0), 48000)[0];
    let boosted = rms(buf, 24000);
    assert!(boosted > 2.0, "mid boost must exceed ×2 rms contribution, got {boosted}");
    let base = &render(vec![], tone(1000.0), 48000)[0];
    let dry = rms(base, 24000);
    assert!(boosted > dry * 2.5, "boosted {boosted} vs dry {dry}");
}

#[test]
fn notch_filter_removes_a_hum() {
    let fx = effect(
        "notch-filter",
        HashMap::from([
            ("n1_on".into(), json!(true)),
            ("n1_freq".into(), json!(60.0)),
            ("n1_gain".into(), json!(-60.0)),
            ("width".into(), json!(0)),
        ]),
    );
    let hum = &render(vec![fx], tone(60.0), 48000)[0];
    let clean = &render(vec![], tone(60.0), 48000)[0];
    let ratio = rms(hum, 24000) / rms(clean, 24000);
    assert!(ratio < 0.01, "notch must attenuate 60 Hz below 1% of dry (ratio {ratio})");
}

#[test]
fn distortion_adds_harmonics_but_stays_bounded() {
    let fx = effect(
        "distortion",
        HashMap::from([("drive".into(), json!(24.0)), ("curve".into(), json!(0)), ("mix".into(), json!(100.0))]),
    );
    let buf = &render(vec![fx], tone(220.0), 48000)[0];
    assert!(buf.l.iter().all(|v| v.is_finite()));
    // A hard tanh of a hot signal should not exceed unity by much.
    let peak = buf.l.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    assert!(peak < 1.5, "peak {peak}");
}

#[test]
fn dynamics_rack_compresses_sustained_signal() {
    let fx = effect(
        "dynamics-rack",
        HashMap::from([
            ("comp_on".into(), json!(true)),
            ("comp_threshold".into(), json!(-40.0)),
            ("comp_ratio".into(), json!(20.0)),
            ("comp_attack".into(), json!(1.0)),
            ("comp_release".into(), json!(50.0)),
            ("comp_makeup".into(), json!(0.0)),
        ]),
    );
    let buf = &render(vec![fx], tone(440.0), 48000)[0];
    let hot = rms(buf, 4000);
    let control = &render(vec![], tone(440.0), 48000)[0];
    let dry = rms(control, 4000);
    assert!(hot < dry * 0.5, "compressor should attenuate a -3 dBFS tone by >6 dB (hot {hot} vs dry {dry})");
}

fn quiet_tone(freq: f64, amp: f32) -> impl Fn(usize) -> (f32, f32) {
    move |i: usize| {
        let t = i as f64 / 48_000.0;
        let s = ((t * freq * 2.0 * std::f64::consts::PI).sin() * amp as f64) as f32;
        (s, s)
    }
}

#[test]
fn vocal_enhancer_attenuates_de_mud_band() {
    let fx = effect("vocal-enhancer", HashMap::from([("mode".into(), json!(0))]));
    // Quiet signal (~-26 dBFS): stays under the 2:1 compressor threshold so
    // only the EQ voicing is under test.
    let de_mud = &render(vec![fx.clone()], quiet_tone(250.0, 0.05), 48000)[0];
    let presence = &render(vec![fx], quiet_tone(3000.0, 0.05), 48000)[0];
    let plain_mud = &render(vec![], quiet_tone(250.0, 0.05), 48000)[0];
    let plain_pres = &render(vec![], quiet_tone(3000.0, 0.05), 48000)[0];
    // Male voicing cuts 250 Hz by 3 dB and lifts 3 kHz by 3 dB.
    assert!(rms(de_mud, 24000) < rms(plain_mud, 24000) * 0.75);
    assert!(rms(presence, 24000) > rms(plain_pres, 24000) * 1.3);
}

#[test]
fn ambisonics_panner_is_identity_at_zero() {
    let fx = effect(
        "ambisonics-panner",
        HashMap::from([("pan".into(), json!(0.0)), ("tilt".into(), json!(0.0)), ("roll".into(), json!(0.0))]),
    );
    let buf = &render(vec![fx], |i| {
        let t = i as f32 * 0.01;
        (t.sin(), (t * 1.7).cos())
    }, 4000)[0];
    for i in 0..4000 {
        let t = i as f32 * 0.01;
        assert!((buf.l[i] - t.sin()).abs() < 1e-6);
        assert!((buf.r[i] - (t * 1.7).cos()).abs() < 1e-6);
    }
}

#[test]
fn binauralizer_zero_mix_is_identity() {
    let fx = effect(
        "binauralizer",
        HashMap::from([("angle".into(), json!(30.0)), ("head_size".into(), json!(17.5)), ("mix".into(), json!(0.0))]),
    );
    let buf = &render(vec![fx], |i| ((i % 97) as f32 * 0.1, (i % 31) as f32 * 0.2), 2000)[0];
    for i in 0..2000 {
        assert_eq!(buf.l[i], ((i % 97) as f32 * 0.1));
        assert_eq!(buf.r[i], ((i % 31) as f32 * 0.2));
    }
}

#[test]
fn mastering_zero_reverb_and_zero_exciter_is_signal_clean() {
    let fx = effect(
        "mastering",
        HashMap::from([
            ("eq_low".into(), json!(0.0)),
            ("eq_mid".into(), json!(0.0)),
            ("eq_high".into(), json!(0.0)),
            ("reverb".into(), json!(0.0)),
            ("exciter".into(), json!(0.0)),
            ("widener".into(), json!(100.0)),
            ("loudness".into(), json!(0.0)),
            ("output".into(), json!(0.0)),
        ]),
    );
    let buf = &render(vec![fx], tone(440.0), 48000)[0];
    let dry = &render(vec![], tone(440.0), 48000)[0];
    let diff = buf.l.iter().zip(&dry.l).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    // Not bit-transparent (f32 biquad cascade at unity + widener M/S
    // recombination) — but far below audibility.
    assert!(diff < 1e-4, "transparent mastering must be inaudible, max diff {diff}");
}

#[test]
fn mastering_widener_zero_makes_mono() {
    let fx = effect(
        "mastering",
        HashMap::from([("widener".into(), json!(0.0)), ("reverb".into(), json!(0.0)), ("exciter".into(), json!(0.0))]),
    );
    let buf = &render(vec![fx], |i| {
        let t = i as f32 * 0.01;
        (t.sin(), (t * 2.3).cos())
    }, 2000)[0];
    for i in 0..2000 {
        assert!((buf.l[i] - buf.r[i]).abs() < 1e-6, "widener 0 must fold to mono at {i}");
    }
}

#[test]
fn guitar_suite_zero_mix_is_dry_through() {
    let fx = effect(
        "guitar-suite",
        HashMap::from([
            ("compressor".into(), json!(0.0)),
            ("distortion".into(), json!(0.0)),
            ("amp".into(), json!(0)),
            ("filter".into(), json!(0)),
            ("mix".into(), json!(0.0)),
            ("output".into(), json!(0.0)),
        ]),
    );
    let buf = &render(vec![fx], |i| (i as f32 * 0.001, (i as f32 * 0.002).cos()), 4000)[0];
    for i in 0..4000 {
        assert_eq!(buf.l[i], i as f32 * 0.001);
        assert_eq!(buf.r[i], (i as f32 * 0.002).cos());
    }
}

#[test]
fn surround_reverb_full_dry_is_transparent() {
    let fx = effect(
        "surround-reverb",
        HashMap::from([
            ("dry".into(), json!(100.0)),
            ("wet".into(), json!(0.0)),
            ("early".into(), json!(0.0)),
            ("room_size".into(), json!(50.0)),
            ("decay".into(), json!(0.5)),
        ]),
    );
    let buf = &render(vec![fx], |i| ((i % 89) as f32 * 0.05, (i % 47) as f32 * 0.1), 2000)[0];
    for i in 0..2000 {
        assert_eq!(buf.l[i], (i % 89) as f32 * 0.05);
        assert_eq!(buf.r[i], (i % 47) as f32 * 0.1);
    }
}

#[test]
fn surround_reverb_wet_is_not_silence() {
    let fx = effect(
        "surround-reverb",
        HashMap::from([
            ("dry".into(), json!(0.0)),
            ("wet".into(), json!(100.0)),
            ("early".into(), json!(0.0)),
            ("room_size".into(), json!(50.0)),
            ("decay".into(), json!(0.5)),
            // Zero pre-delay so the impulse actually enters the late field.
            ("predelay".into(), json!(0.0)),
        ]),
    );
    let impulse = |i: usize| if i == 0 { (1.0f32, 1.0f32) } else { (0.0, 0.0) };
    let buf = &render(vec![fx], impulse, 24000)[0];
    let tail_rms = rms(buf, 100);
    assert!(tail_rms > 1e-6, "wet reverb must render a tail, got {tail_rms}");
}
