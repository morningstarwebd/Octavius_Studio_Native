//! Batch 2B Stage E — authoritative latency model tests.
//!
//! Verifies: cumulative per-rack latency sums (integer frames), stage-kind
//! classification, bypassed/disabled stages are excluded, whole-buffer vs
//! streaming limiter compensation semantics, and the seek preroll window
//! calculation (including the rebuild-from-zero sentinel for animated LFO
//! rate lanes).
use ner_audio::rack::{build_rack, build_rack_live, LatencyInfo, LatencyKind, Rack};
use ner_protocol::snapshot::{Effect, ExportKeyframeTrack, Keyframe};
use serde_json::json;
use std::collections::HashMap;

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

fn disabled(mut e: Effect) -> Effect {
    e.enabled = false;
    e
}

fn build(effects: &[Effect]) -> Rack {
    build_rack(effects, "clip", &|e| {
        ner_audio::rack::EffectAutomation::collect(None, "clip", &e.id, &e.params)
    })
    .expect("rack builds")
}

fn build_live(effects: &[Effect]) -> Rack {
    build_rack_live(effects, "clip", &|e| {
        ner_audio::rack::EffectAutomation::collect(None, "clip", &e.id, &e.params)
    })
    .expect("rack builds")
}

fn limiter() -> Effect {
    fx(
        "lim",
        "limiter",
        vec![
            ("lookaheadMs", json!(5.0)),
            ("ceilingDb", json!(-1.0)),
            ("thresholdDb", json!(-1.5)),
            ("releaseMs", json!(100.0)),
            ("outputGainDb", json!(0.0)),
        ],
    )
}

#[test]
fn cumulative_rack_latency_is_integer_sum_of_enabled_stages() {
    let effects = vec![
        fx("g", "amplify-gain", vec![("gainDb", json!(3.0)), ("channelLink", json!(true))]),
        limiter(),
    ];
    let rack = build_live(&effects);
    assert_eq!(rack.latency_samples(48_000.0), 240);
    let rep = rack.latency_report(48_000.0);
    assert_eq!(rep.total_frames, 240);
    assert_eq!(rep.compensation_frames, 240); // streaming: true direct-path shift
    assert_eq!(rep.stages.len(), 2);
    assert_eq!(rep.stages[1].kind, LatencyKind::Lookahead);
}

#[test]
fn whole_buffer_limiter_self_compensates_but_reports_lookahead() {
    let rack = build(&[limiter()]);
    assert_eq!(rack.latency_samples(48_000.0), 240);
    assert_eq!(rack.compensation_latency_samples(48_000.0), 0);
    let rep = rack.latency_report(48_000.0);
    assert_eq!(rep.compensation_frames, 0);
    assert_eq!(rep.stages[0].kind, LatencyKind::Lookahead);
}

#[test]
fn bypassed_effect_contributes_no_latency() {
    let rack = build_live(&[
        fx("g", "amplify-gain", vec![("gainDb", json!(3.0)), ("channelLink", json!(true))]),
        disabled(limiter()),
    ]);
    assert_eq!(rack.latency_samples(48_000.0), 0);
    assert_eq!(rack.compensation_latency_samples(48_000.0), 0);
    assert_eq!(rack.latency_report(48_000.0).stages.len(), 1);
}

#[test]
fn reverb_live_reports_wet_partition_but_direct_path_is_transparent() {
    let rack = build_live(&[fx(
        "rev",
        "reverb",
        vec![
            ("roomSize", json!("room")),
            ("decaySec", json!(1.2)),
            ("damping", json!(40.0)),
            ("preDelayMs", json!(10.0)),
            ("wetPct", json!(30.0)),
            ("dryPct", json!(100.0)),
        ],
    )]);
    let rep = rack.latency_report(48_000.0);
    assert_eq!(rep.total_frames, 1024); // PART — wet branch pipeline
    assert_eq!(rep.compensation_frames, 0); // dry is transparent — no ALC shift
    assert_eq!(rep.stages[0].kind, LatencyKind::Algorithmic);
}

#[test]
fn fft_filter_reports_and_compensates_algorithmic_latency() {
    let rack = build_live(&[fx(
        "fft",
        "fft-filter",
        vec![
            ("lowGainDb", json!(0.0)),
            ("midGainDb", json!(0.0)),
            ("highGainDb", json!(3.0)),
            ("mix", json!(100.0)),
        ],
    )]);
    let rep = rack.latency_report(48_000.0);
    assert_eq!(rep.total_frames, 1024);
    assert_eq!(rep.compensation_frames, 1024);
}

#[test]
fn loudness_normalize_reports_internal_brickwall_latency() {
    let effects = vec![fx(
        "ln",
        "loudness-normalize",
        vec![
            ("targetLufs", json!(-14.0)),
            ("truePeakCeiling", json!(-1.0)),
            ("__measuredLufs", json!(-16.0)),
        ],
    )];
    let live = build_live(&effects);
    let rep = live.latency_report(48_000.0);
    assert_eq!(rep.total_frames, 120); // 2.5 ms streaming brickwall
    assert_eq!(rep.compensation_frames, 120);
    assert_eq!(rep.stages[0].kind, LatencyKind::Lookahead);
    // The export backend uses the same persistent streaming limiter (Stage D,
    // documented) — both backends report identically.
    let whole = build(&effects);
    assert_eq!(whole.compensation_latency_samples(48_000.0), 120);
}

#[test]
fn seek_window_covers_ir_and_uses_max_across_chain() {
    let reverb = fx(
        "rev",
        "reverb",
        vec![
            ("roomSize", json!("room")),
            ("decaySec", json!(1.5)),
            ("damping", json!(40.0)),
            ("preDelayMs", json!(10.0)),
            ("wetPct", json!(30.0)),
            ("dryPct", json!(100.0)),
        ],
    );
    let rack = build_live(&[reverb.clone()]);
    // 1.5 s IR => 72_000 frames of history required.
    assert_eq!(rack.seek_window_frames(48_000.0, 100_000), 72_000);

    // Chained: window is the MAX across stages (all ingest the same history).
    let chained = vec![reverb, limiter()];
    let rack = build_live(&chained);
    assert_eq!(rack.seek_window_frames(48_000.0, 100_000), 72_000);

    // Static modulation stage: bounded, small window.
    let chorus = fx(
        "ch",
        "chorus",
        vec![("rateHz", json!(1.5)), ("depthPct", json!(50.0)), ("mixPct", json!(40.0))],
    );
    let rack = build_live(&[chorus]);
    assert_eq!(rack.seek_window_frames(48_000.0, 100_000), 4800);
}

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

#[test]
fn animated_rate_lane_forces_rebuild_from_zero() {
    let chorus = fx(
        "ch",
        "chorus",
        vec![("rateHz", json!(1.5)), ("depthPct", json!(50.0)), ("mixPct", json!(40.0))],
    );
    let tracks: HashMap<String, ExportKeyframeTrack> = HashMap::from([(
        "effect.ch.rateHz".to_string(),
        ExportKeyframeTrack {
            property: "effect.ch.rateHz".into(),
            keyframes: vec![kf(0.0, 1.0), kf(5000.0, 3.0)],
            default_value: 1.5,
            value_type_name: None,
        },
    )]);
    let keyframes_map: HashMap<String, HashMap<String, ExportKeyframeTrack>> =
        HashMap::from([("clip".to_string(), tracks)]);
    let rack = build_rack_live(&[chorus], "clip", &|e| {
        ner_audio::rack::EffectAutomation::collect(Some(&keyframes_map), "clip", &e.id, &e.params)
    })
    .expect("rack builds");
    // Animated rate lane => full rebuild-from-zero sentinel (returns at_local).
    assert_eq!(rack.seek_window_frames(48_000.0, 123_456), 123_456);
}

#[test]
fn latency_info_defaults_are_sane() {
    let info = LatencyInfo::default();
    assert_eq!(info.frames, 0);
    assert_eq!(info.kind, LatencyKind::None);
}
