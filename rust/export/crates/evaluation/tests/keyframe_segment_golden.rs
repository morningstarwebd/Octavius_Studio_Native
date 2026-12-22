//! Shared golden corpus for keyframe segment evaluation.
//!
//! Fixture: `verify/fixtures/keyframe-segment-golden.json`, consumed identically
//! by `apps/editor-ui/tests/keyframe-segment-golden.test.ts`. Expected values are
//! derived from the documented canonical rule, not from this sampler.

use std::path::PathBuf;

use ner_evaluation::keyframe_eval::sample_track;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
    #[serde(rename = "speedCases", default)]
    speed_cases: Vec<SpeedCase>,
    #[serde(rename = "duplicateCases", default)]
    duplicate_cases: Vec<Case>,
}

#[derive(Deserialize)]
struct SpeedCase {
    name: String,
    #[serde(rename = "defaultValue")]
    default_value: f64,
    keyframes: Vec<GoldenKey>,
    samples: Vec<GoldenSample>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    #[serde(rename = "defaultValue")]
    default_value: f64,
    keyframes: Vec<GoldenKey>,
    samples: Vec<GoldenSample>,
}

#[derive(Deserialize)]
struct GoldenKey {
    time: f64,
    value: f64,
    interpolation: String,
}

#[derive(Deserialize)]
struct GoldenSample {
    t: f64,
    expected: f64,
}

fn fixture_path() -> PathBuf {
    // rust/export/crates/evaluation -> repo root is four levels up.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../verify/fixtures/keyframe-segment-golden.json")
}

#[test]
fn shared_speed_fixture_matches_source_time_integration() {
    let raw = std::fs::read_to_string(fixture_path()).expect("read shared fixture");
    let fixture: Fixture = serde_json::from_str(&raw).expect("parse shared fixture");
    assert!(!fixture.speed_cases.is_empty(), "speed corpus must not be empty");

    for case in fixture.speed_cases {
        let tuples: Vec<(f64, f64, String)> = case
            .keyframes
            .iter()
            .map(|k| (k.time, k.value, k.interpolation.clone()))
            .collect();
        for sample in &case.samples {
            let got = ner_evaluation::keyframe_eval::compute_source_time_at_frame(
                &tuples,
                case.default_value,
                sample.t,
                16,
            );
            assert!(
                (got - sample.expected).abs() < 1e-6,
                "{} at t={}: expected {}, got {}",
                case.name,
                sample.t,
                sample.expected,
                got
            );
        }
    }
}

#[test]
fn shared_fixture_matches_canonical_sampler() {    let raw = std::fs::read_to_string(fixture_path()).expect("read shared fixture");
    let fixture: Fixture = serde_json::from_str(&raw).expect("parse shared fixture");
    assert!(!fixture.cases.is_empty(), "corpus must not be empty");

    for case in fixture.cases {
        let track = ner_snapshot::KeyframeTrack {
            value_type_name: None,
            property: "x".to_string(),
            default_value: case.default_value,
            keyframes: case
                .keyframes
                .iter()
                .map(|k| ner_snapshot::Keyframe {
                    typed_value: None,
                    time: k.time,
                    value: k.value,
                    interpolation: k.interpolation.clone(),
                    out_handle: None,
                    in_handle: None,
                    preset_id: None,
                    preset_params: None,
                })
                .collect(),
        };
        for sample in &case.samples {
            let got = sample_track(&track, sample.t);
            assert!(
                (got - sample.expected).abs() < 1e-6,
                "{} at t={}: expected {}, got {}",
                case.name,
                sample.t,
                sample.expected,
                got
            );
        }
    }
}

/// Duplicate-timestamp policy (pinned cross-runtime): the segment ENTERING a
/// timestamp interpolates to the FIRST key there; an EXACT sample and the
/// segment LEAVING use the LAST key there. Duplicates can only arise from a
/// MOVE onto an occupied time or hand-authored tracks, because ADD replaces.
#[test]
fn duplicate_timestamps_resolve_by_the_documented_policy() {
    let raw = std::fs::read_to_string(fixture_path()).expect("read shared fixture");
    let fixture: Fixture = serde_json::from_str(&raw).expect("parse shared fixture");
    assert!(!fixture.duplicate_cases.is_empty(), "duplicate corpus must not be empty");

    for case in fixture.duplicate_cases {
        let track = ner_snapshot::KeyframeTrack {
            value_type_name: None,
            property: "x".to_string(),
            default_value: case.default_value,
            keyframes: case
                .keyframes
                .iter()
                .map(|k| ner_snapshot::Keyframe {
                    typed_value: None,
                    time: k.time,
                    value: k.value,
                    interpolation: k.interpolation.clone(),
                    out_handle: None,
                    in_handle: None,
                    preset_id: None,
                    preset_params: None,
                })
                .collect(),
        };
        for sample in &case.samples {
            let got = sample_track(&track, sample.t);
            assert!(
                (got - sample.expected).abs() < 1e-6,
                "{} at t={}: expected {}, got {}",
                case.name,
                sample.t,
                sample.expected,
                got
            );
        }
    }
}
