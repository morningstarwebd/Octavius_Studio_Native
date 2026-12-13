//! End-to-end typed-keyframe round-trip tests (ADR D-003).
//!
//! Cover both directions: an old scalar v2 snapshot must still decode and
//! sample, and a new typed payload must survive protocol JSON → runtime
//! projection → typed sampler without loss, coercion or zeroing.

use std::collections::HashMap;

use ner_protocol::snapshot::{
    ExportClip, ExportKeyframeTrack, ExportSnapshot, ExportTrack, Keyframe, SNAPSHOT_VERSION,
    TypedKeyValue,
};
use ner_snapshot::ProjectState;

use crate::keyframe_eval::{sample_track, sample_track_checked, sample_typed_track, TypedSampleError};

fn snapshot_with(track: ExportKeyframeTrack) -> ExportSnapshot {
    let inner: HashMap<String, ExportKeyframeTrack> = [("opacity".to_string(), track)].into();
    let keyframes_by_clip = [("clip-1".to_string(), inner)].into();
    let clip: ExportClip = serde_json::from_value(serde_json::json!({
        "id": "clip-1",
        "type": "video",
        "track_id": "track-1",
        "display": { "from": 0.0, "to": 1000.0 },
        "trim": { "from": 0.0, "to": 1000.0 }
    }))
    .unwrap();
    let track: ExportTrack = serde_json::from_value(serde_json::json!({
        "id": "track-1",
        "type": "video",
        "clip_ids": ["clip-1"]
    }))
    .unwrap();
    ExportSnapshot {
        version: SNAPSHOT_VERSION,
        evaluator_version: 1,
        scene_revision: 1,
        id: "typed-roundtrip".to_string(),
        name: String::new(),
        fps: 30.0,
        width: 1920,
        height: 1080,
        duration_ms: 1000.0,
        start_frame: 0,
        end_frame: 30,
        total_frames: 30,
        background: Default::default(),
        tracks: vec![track],
        clips: vec![clip],
        transitions: vec![],
        keyframes_by_clip,
        fonts: vec![],
        global_grading: Default::default(),
        master_volume: 1.0,
        pixel_aspect: None,
    }
}

fn wire_roundtrip(snapshot: &ExportSnapshot) -> ExportSnapshot {
    let json = serde_json::to_string(snapshot).expect("protocol serialization");
    serde_json::from_str(&json).expect("protocol deserialization")
}

fn runtime_track(snapshot: ExportSnapshot) -> ner_snapshot::KeyframeTrack {
    // Conversion under test is the single protocol → runtime primitive. The
    // publication gate is exercised separately in the validation test below.
    let kt = snapshot.keyframes_by_clip["clip-1"]["opacity"].clone();
    ner_snapshot::keyframe_track_from_protocol(kt)
}

#[test]
fn d003_legacy_scalar_payload_still_decodes_and_samples() {
    let track = ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: None,
        keyframes: vec![Keyframe {
            id: "legacy-1".to_string(),
            time: 0.0,
            value: 0.25,
            interpolation: "linear".to_string(),
            ..Default::default()
        }],
    };
    let snapshot = snapshot_with(track);
    let json = serde_json::to_string(&snapshot).unwrap();
    assert!(
        !json.contains("typedValue") && !json.contains("typed_value"),
        "legacy v2 writer must not gain a new field"
    );

    let decoded = wire_roundtrip(&snapshot);
    assert_eq!(decoded.version, SNAPSHOT_VERSION);
    let runtime = runtime_track(decoded);
    assert!(runtime.keyframes[0].typed_value.is_none());
    assert_eq!(sample_track(&runtime, 0.0), 0.25);
    assert_eq!(
        sample_typed_track(&runtime, 0.0).unwrap(),
        TypedKeyValue::Number(0.25)
    );
}

#[test]
fn d003_typed_color_survives_every_boundary_and_is_sampled_component_wise() {
    let track = ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: Some("color".to_string()),
        keyframes: vec![
            Keyframe {
                id: "c1".to_string(),
                time: 0.0,
                // Scalar projection is deliberately NOT the authority.
                value: 0.0,
                interpolation: "linear".to_string(),
                typed_value: Some(TypedKeyValue::Color([0.2, 0.4, 0.6, 1.0])),
                ..Default::default()
            },
            Keyframe {
                id: "c2".to_string(),
                time: 1000.0,
                value: 0.0,
                interpolation: "linear".to_string(),
                typed_value: Some(TypedKeyValue::Color([0.8, 0.2, 0.1, 1.0])),
                ..Default::default()
            },
        ],
    };
    let decoded = wire_roundtrip(&snapshot_with(track));
    let protocol_track = &decoded.keyframes_by_clip["clip-1"]["opacity"];
    assert_eq!(
        protocol_track.keyframes[0].typed_value,
        Some(TypedKeyValue::Color([0.2, 0.4, 0.6, 1.0]))
    );
    assert_eq!(protocol_track.value_type_name.as_deref(), Some("color"));

    let runtime = runtime_track(decoded);
    assert_eq!(runtime.value_type_name.as_deref(), Some("color"));
    assert_eq!(runtime.keyframes[0].typed_value, Some(TypedKeyValue::Color([0.2, 0.4, 0.6, 1.0])));
    match sample_typed_track(&runtime, 500.0).unwrap() {
        TypedKeyValue::Color([r, g, b, a]) => {
            assert!((r - 0.5).abs() < 1e-12);
            assert!((g - 0.3).abs() < 1e-12);
            assert!((b - 0.35).abs() < 1e-12);
            assert!((a - 1.0).abs() < 1e-12);
        }
        other => panic!("expected interpolated color, got {other:?}"),
    }
    assert_eq!(
        sample_typed_track(&runtime, 0.0).unwrap(),
        TypedKeyValue::Color([0.2, 0.4, 0.6, 1.0]),
        "the scalar projection 0.0 must never replace the typed color"
    );
}

#[test]
fn d003_discrete_domains_hold_between_keys() {
    let keyframe = |id: &str, time: f64, value: bool| Keyframe {
        id: id.to_string(),
        time,
        value: if value { 1.0 } else { 0.0 },
        interpolation: "linear".to_string(),
        typed_value: Some(TypedKeyValue::Bool(value)),
        ..Default::default()
    };
    let runtime = runtime_track(wire_roundtrip(&snapshot_with(ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: Some("boolean".to_string()),
        keyframes: vec![keyframe("b1", 0.0, false), keyframe("b2", 1000.0, true)],
    })));
    assert_eq!(sample_typed_track(&runtime, 500.0).unwrap(), TypedKeyValue::Bool(false));
    assert_eq!(sample_typed_track(&runtime, 1000.0).unwrap(), TypedKeyValue::Bool(true));
}

#[test]
fn d003_unknown_payload_and_unknown_fields_are_preserved_not_coerced() {
    // A future writer emits a type this version does not know, plus an extra
    // key. Both must survive a load → save cycle byte-for-byte.
    let raw = serde_json::json!({
        "id": "future-1",
        "time": 100.0,
        "value": 0.0,
        "interpolation": "linear",
        "typedValue": { "type": "waveform", "data": [1, 2, 3] },
        "futureField": 7
    });
    let keyframe: Keyframe = serde_json::from_value(raw).unwrap();
    assert_eq!(keyframe.extra.get("futureField"), Some(&serde_json::json!(7)));
    assert!(matches!(keyframe.typed_value, Some(TypedKeyValue::Unknown(_))));

    let reencoded = serde_json::to_value(&keyframe).unwrap();
    assert_eq!(reencoded["futureField"], serde_json::json!(7));
    // The Rust writer uses the protocol's existing snake_case spelling; the
    // reader accepts both (ADR D-003 wire compatibility).
    assert_eq!(reencoded["typed_value"]["type"], serde_json::json!("waveform"));
    assert_eq!(reencoded["typed_value"]["data"], serde_json::json!([1, 2, 3]));

    let mut later = keyframe.clone();
    later.id = "future-2".to_string();
    later.time = 200.0;
    let runtime = runtime_track(wire_roundtrip(&snapshot_with(ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: None,
        keyframes: vec![keyframe, later],
    })));
    let preserved = TypedKeyValue::Unknown(
        serde_json::json!({ "type": "waveform", "data": [1, 2, 3] }),
    );
    assert_eq!(sample_typed_track(&runtime, 100.0).unwrap(), preserved);
    assert_eq!(
        sample_typed_track(&runtime, 150.0),
        Err(TypedSampleError::Unsupported(preserved)),
        "interpolating an unknown payload must fail explicitly, never become zero"
    );
}

#[test]
fn d003_incompatible_typed_payloads_fail_closed() {
    let runtime = runtime_track(wire_roundtrip(&snapshot_with(ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: None,
        keyframes: vec![
            Keyframe {
                id: "n1".to_string(),
                time: 0.0,
                value: 0.0,
                interpolation: "linear".to_string(),
                typed_value: Some(TypedKeyValue::Number(0.0)),
                ..Default::default()
            },
            Keyframe {
                id: "v1".to_string(),
                time: 1000.0,
                value: 1.0,
                interpolation: "linear".to_string(),
                typed_value: Some(TypedKeyValue::Vec2([1.0, 1.0])),
                ..Default::default()
            },
        ],
    })));
    assert_eq!(
        sample_typed_track(&runtime, 500.0),
        Err(TypedSampleError::IncompatiblePayloads)
    );
}

#[test]
fn remediation_a02_production_sampler_prefers_typed_values() {
    // The same `sample_track` entry point every production property path uses
    // must honour typed payloads, not the scalar projection (which is 0 here).
    let key = |id: &str, time: f64, value: f64| Keyframe {
        id: id.to_string(),
        time,
        value: 0.0,
        interpolation: "linear".to_string(),
        typed_value: Some(TypedKeyValue::Number(value)),
        ..Default::default()
    };
    let runtime = runtime_track(wire_roundtrip(&snapshot_with(ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: None,
        keyframes: vec![key("n1", 0.0, 10.0), key("n2", 1000.0, 20.0)],
    })));
    assert!((sample_track(&runtime, 500.0) - 15.0).abs() < 1e-12);
    assert_eq!(sample_track_checked(&runtime, 500.0).unwrap(), 15.0);

    // Boolean domains hold instead of producing a 0.5 intermediate value.
    let key = |id: &str, time: f64, value: bool| Keyframe {
        id: id.to_string(),
        time,
        value: 0.0,
        interpolation: "linear".to_string(),
        typed_value: Some(TypedKeyValue::Bool(value)),
        ..Default::default()
    };
    let bool_track = runtime_track(wire_roundtrip(&snapshot_with(ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: Some("boolean".to_string()),
        keyframes: vec![key("b1", 0.0, false), key("b2", 1000.0, true)],
    })));
    assert_eq!(sample_track(&bool_track, 500.0), 0.0);
    assert_eq!(sample_track(&bool_track, 1000.0), 1.0);
}

const CONFORMANCE_FIXTURE: &str =
    include_str!("../../../tests/fixtures/typed-boundary-snapshot.json");

#[test]
fn stage4_cross_language_typed_conformance() {
    // Fixture is the native-wire shape produced by TS `convertSnapshot`.
    let snapshot: ExportSnapshot = serde_json::from_str(CONFORMANCE_FIXTURE).unwrap();
    let state = ProjectState::from_snapshot(snapshot.clone()).expect("valid native snapshot");

    // Nonzero clip origin: keyframe times stay clip-local (ADR D-001).
    assert_eq!(state.clips[0].display.from, 10_000.0);
    let x = &state.keyframe_tracks["clip-1"]["x"];
    assert_eq!(x.keyframes[0].time, 0.0);
    assert_eq!(x.keyframes[1].time, 1000.0);

    // Production sampler uses the authoritative typed value, not the 0.0
    // scalar projection emitted by the editor writer for typed tracks.
    assert!((sample_track(x, 500.0) - 200.0).abs() < 1e-12);
    let flag = &state.keyframe_tracks["clip-1"]["opacity"];
    assert_eq!(sample_track(flag, 500.0), 0.0);
    assert_eq!(sample_track(flag, 1000.0), 1.0);

    // Save/reload keeps typed payloads and the domain hint.
    let reloaded: ExportSnapshot =
        serde_json::from_str(&serde_json::to_string(&snapshot).unwrap()).unwrap();
    let rt = &reloaded.keyframes_by_clip["clip-1"]["x"];
    assert_eq!(rt.keyframes[0].typed_value, Some(TypedKeyValue::Number(100.0)));
    assert_eq!(
        reloaded.keyframes_by_clip["clip-1"]["opacity"]
            .value_type_name
            .as_deref(),
        Some("boolean")
    );
}

#[test]
fn remediation_a02_validation_rejects_non_numeric_typed_domain() {
    let track = ExportKeyframeTrack {
        property: "opacity".to_string(),
        default_value: 0.0,
        value_type_name: Some("color".to_string()),
        keyframes: vec![Keyframe {
            id: "c1".to_string(),
            time: 0.0,
            value: 0.0,
            interpolation: "linear".to_string(),
            typed_value: Some(TypedKeyValue::Color([0.2, 0.4, 0.6, 1.0])),
            ..Default::default()
        }],
    };
    let error = ProjectState::from_snapshot(snapshot_with(track)).unwrap_err();
    assert!(error.to_string().contains("Non-numeric typed keyframe payload"));
}
