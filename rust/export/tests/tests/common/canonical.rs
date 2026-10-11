//! Shared canonical-parity helpers: fixture->Clip building, Rust canonical
//! evaluation, and tolerant JSON deep-equality. Used by `canonical_parity_test`
//! and `caption_template_suite_resolves`. Each helper is exercised by at least
//! one of those binaries, so allow dead_code for the other.
#![allow(dead_code)]

use ner_evaluation::canonical::{
    typography_to_canonical_with_details, CanonicalLayout, CanonicalSchemaVersion,
    CanonicalTextFrame, SCHEMA_MAJOR, SCHEMA_MINOR, SCHEMA_PATCH,
};
use ner_evaluation::types::{EvaluatedTransform, HeuristicTextMeasurer};
use ner_evaluation::typography_eval::{build_layout, parse_typography_style};
use ner_evaluation::word_resolve::resolve_canonical_words;
use ner_protocol::snapshot::Transform;
use ner_snapshot::{Clip, ClipType};
use serde_json::Value;
use std::collections::HashMap;

pub fn build_clip_from_fixture(fixture: &Value) -> Clip {
    let clip_obj = fixture.get("clip").unwrap_or(fixture);

    let clip_type = clip_obj
        .get("clip_type")
        .and_then(|v| v.as_str())
        .unwrap_or("caption");
    let ct = match clip_type {
        "caption" => ClipType::Caption,
        "text" => ClipType::Text,
        _ => ClipType::Caption,
    };

    let display = clip_obj.get("display").and_then(|v| v.as_object());
    let display_from = display
        .and_then(|d| d.get("from"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let display_to = display
        .and_then(|d| d.get("to"))
        .and_then(|v| v.as_f64())
        .unwrap_or(5000.0);

    let trim = clip_obj.get("trim").and_then(|v| v.as_object());
    let trim_from = trim
        .and_then(|t| t.get("from"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let trim_to = trim
        .and_then(|t| t.get("to"))
        .and_then(|v| v.as_f64())
        .unwrap_or(display_to - display_from);

    let id = clip_obj
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("test-clip")
        .to_string();

    let mut details: HashMap<String, Value> = HashMap::new();
    if let Some(clip_details) = clip_obj.get("details").and_then(|v| v.as_object()) {
        for (k, v) in clip_details {
            details.insert(k.clone(), v.clone());
        }
    }

    Clip {
        id: id.clone(),
        name: id,
        clip_type: ct,
        track_id: "t0".to_string(),
        display: ner_protocol::snapshot::TimeRange {
            from: display_from,
            to: display_to,
        },
        trim: ner_protocol::snapshot::TimeRange {
            from: trim_from,
            to: trim_to,
        },
        transform: Transform::default(),
        details,
        effects: Vec::new(),
        keyframe_ids: Vec::new(),
        source_fps: None,
        source_duration: None,
        is_merged: false,
        merged_clip_data: Vec::new(),
        colormatte_color: None,
    }
}

/// Build a Clip from a template-suite entry: `details` plus display/trim.
pub fn build_clip_from_suite_entry(entry: &Value) -> Clip {
    let clip_obj = entry
        .get("details")
        .cloned()
        .unwrap_or(Value::Object(Default::default()));
    let display = entry.get("display").and_then(|v| v.as_object());
    let display_from = display
        .and_then(|d| d.get("from"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let display_to = display
        .and_then(|d| d.get("to"))
        .and_then(|v| v.as_f64())
        .unwrap_or(5000.0);
    let trim = entry.get("trim").and_then(|v| v.as_object());
    let trim_from = trim
        .and_then(|t| t.get("from"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let trim_to = trim
        .and_then(|t| t.get("to"))
        .and_then(|v| v.as_f64())
        .unwrap_or(display_to - display_from);

    let id = entry
        .get("templateId")
        .and_then(|v| v.as_str())
        .unwrap_or("suite-clip")
        .to_string();

    let mut details: HashMap<String, Value> = HashMap::new();
    if let Some(obj) = clip_obj.as_object() {
        for (k, v) in obj {
            details.insert(k.clone(), v.clone());
        }
    }

    Clip {
        id: id.clone(),
        name: id,
        clip_type: ClipType::Caption,
        track_id: "t0".to_string(),
        display: ner_protocol::snapshot::TimeRange {
            from: display_from,
            to: display_to,
        },
        trim: ner_protocol::snapshot::TimeRange {
            from: trim_from,
            to: trim_to,
        },
        transform: Transform::default(),
        details,
        effects: Vec::new(),
        keyframe_ids: Vec::new(),
        source_fps: None,
        source_duration: None,
        is_merged: false,
        merged_clip_data: Vec::new(),
        colormatte_color: None,
    }
}

pub fn build_rust_canonical(
    clip: &Clip,
    canvas_w: f64,
    canvas_h: f64,
    time_ms: f64,
    fps: f64,
) -> Option<CanonicalTextFrame> {
    let transform = EvaluatedTransform {
        x: 0.0,
        y: 0.0,
        scale_x: 1.0,
        scale_y: 1.0,
        rotate: 0.0,
        anchor_x: 0.5,
        anchor_y: 0.5,
        width: canvas_w,
        height: canvas_h,
        flip_x: false,
        flip_y: false,
    };

    // 1. Evaluate typography style from clip details
    let style = parse_typography_style(clip, canvas_w);

    // 2. Build the immutable layout: measure into the content box, then place
    //    the box at the object position (TRANSFORM_CONTRACT.md A5).
    let measurer = HeuristicTextMeasurer;
    let built = build_layout(
        clip, canvas_w, canvas_h, &transform, &measurer, time_ms, fps,
    );

    // 3. Resolve canonical words from the final canvas-absolute words
    let canonical_words = resolve_canonical_words(clip, &style, &built.words, time_ms, fps);

    // 4. Build canonical typography (container contract: legacy keys + glyph paint)
    let canonical_typography = typography_to_canonical_with_details(&style, &clip.details);

    // 5. Assemble CanonicalTextFrame
    Some(CanonicalTextFrame {
        schema_version: CanonicalSchemaVersion {
            schema_major: SCHEMA_MAJOR,
            schema_minor: SCHEMA_MINOR,
            schema_patch: SCHEMA_PATCH,
        },
        canonical_typography,
        canonical_words,
        layout: CanonicalLayout::from(&built.layout),
    })
}

/// Fixture-based canonical build (parity gate).
pub fn build_rust_canonical_from_fixture(fixture: &Value) -> Option<CanonicalTextFrame> {
    let clip = build_clip_from_fixture(fixture);
    let canvas_w = fixture
        .get("canvasWidth")
        .and_then(|v| v.as_f64())
        .unwrap_or(1920.0);
    let canvas_h = fixture
        .get("canvasHeight")
        .and_then(|v| v.as_f64())
        .unwrap_or(1080.0);
    let time_ms = fixture
        .get("timeMs")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let fps = fixture.get("fps").and_then(|v| v.as_f64()).unwrap_or(30.0);
    build_rust_canonical(&clip, canvas_w, canvas_h, time_ms, fps)
}

/// Tolerant deep-equality over JSON values (1e-6 numeric tolerance).
pub fn deep_eq(a: &Value, b: &Value, path: &str, diffs: &mut Vec<String>) {
    match (a, b) {
        (Value::Null, Value::Null) => {}
        (Value::Bool(a), Value::Bool(b)) => {
            if a != b {
                diffs.push(format!("{}: {} != {}", path, a, b));
            }
        }
        (Value::Number(a), Value::Number(b)) => {
            let av = a.as_f64().unwrap_or(0.0);
            let bv = b.as_f64().unwrap_or(0.0);
            if (av - bv).abs() > 1e-6 {
                diffs.push(format!(
                    "{}: {} != {} (delta={})",
                    path,
                    av,
                    bv,
                    (av - bv).abs()
                ));
            }
        }
        (Value::String(a), Value::String(b)) => {
            if a != b {
                diffs.push(format!("{}: \"{}\" != \"{}\"", path, a, b));
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                diffs.push(format!("{}: array length {} != {}", path, a.len(), b.len()));
                return;
            }
            for (i, (av, bv)) in a.iter().zip(b.iter()).enumerate() {
                deep_eq(av, bv, &format!("{}[{}]", path, i), diffs);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            let mut all_keys: Vec<String> =
                a.keys().chain(b.keys()).map(|k| k.to_string()).collect();
            all_keys.sort();
            all_keys.dedup();
            for key in all_keys {
                let av = a.get(&key).unwrap_or(&Value::Null);
                let bv = b.get(&key).unwrap_or(&Value::Null);
                deep_eq(av, bv, &format!("{}.{}", path, key), diffs);
            }
        }
        _ => {
            if a != b {
                diffs.push(format!("{}: {:?} != {:?}", path, a, b));
            }
        }
    }
}
