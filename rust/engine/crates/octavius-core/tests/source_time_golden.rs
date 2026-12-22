//! Cross-runtime golden corpus for the shared display→source mapping.
//!
//! Fixture: `verify/fixtures/keyframe-segment-golden.json` (`displayCases`),
//! consumed identically by `apps/editor-ui/tests/source-time-parity.test.ts`.
//! Expected values follow the documented contract:
//!   rel = max(0, display - start) * |speed|; forward = from + rel; reverse = to - rel.

use std::path::PathBuf;

use octavius_core::time_convert::{source_time_for_display, DisplayMs, SourceMs};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    #[serde(rename = "displayCases", default)]
    display_cases: Vec<DisplayCase>,
}

#[derive(Deserialize)]
struct DisplayCase {
    name: String,
    #[serde(rename = "displayMs")]
    display_ms: f64,
    #[serde(rename = "clipStartMs")]
    clip_start_ms: f64,
    #[serde(rename = "trimFrom")]
    trim_from: f64,
    #[serde(rename = "trimTo")]
    trim_to: f64,
    speed: f64,
    reverse: bool,
    expected: f64,
}

#[test]
fn shared_display_mapping_matches_both_runtimes() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../verify/fixtures/keyframe-segment-golden.json");
    let raw = std::fs::read_to_string(path).expect("read shared fixture");
    let fixture: Fixture = serde_json::from_str(&raw).expect("parse shared fixture");
    assert!(!fixture.display_cases.is_empty(), "display corpus must not be empty");

    for case in fixture.display_cases {
        let got = source_time_for_display(
            DisplayMs(case.display_ms),
            DisplayMs(case.clip_start_ms),
            SourceMs(case.trim_from),
            SourceMs(case.trim_to),
            case.speed,
            case.reverse,
        )
        .expect("finite mapping")
        .0;
        assert!(
            (got - case.expected).abs() < 1e-9,
            "{}: expected {}, got {}",
            case.name,
            case.expected,
            got
        );
    }
}
