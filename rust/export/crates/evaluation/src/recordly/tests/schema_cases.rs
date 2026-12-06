//! The defensive JSON reader: every junk shape must produce a value, never a
//! panic, and must follow the zod `.catch()` / `.default()` precedence.

use std::collections::HashMap;

use serde_json::{json, Value};

use crate::recordly::schema::{
    parse_recordly_data, parse_recordly_data_with_issues, read_recordly_data,
};
use crate::recordly::settings::{AppearanceSettings, CameraSettings, CursorSettings};
use crate::recordly::types::{RecordlyClipData, ZoomDepth, ZoomEasing};

#[test]
fn schema_absorbs_junk_without_panicking() {
    // A non-object root or a `.default()` sub-schema fed a non-object fails the
    // whole parse, so `parseRecordlyData` falls back to `parse({})`.
    for junk in [
        json!(null),
        json!(42),
        json!("recordly"),
        json!([]),
        json!({ "camera": [1, 2, 3] }),
    ] {
        let parsed = parse_recordly_data(&junk);
        assert_eq!(parsed, RecordlyClipData::default(), "junk {junk}");
    }
    assert_eq!(parse_recordly_data(&json!({})), RecordlyClipData::default());
    assert!(parse_recordly_data(&json!({ "enabled": "yes" })).enabled);
    assert_eq!(parse_recordly_data(&json!({ "version": 99 })).version, 1);

    // Fields with their own `.catch(...)` repair locally instead of poisoning
    // the root: the telemetry array falls back to empty and the cursor keeps
    // its parsed colour; a zoom region with junk numbers keeps the region.
    let cursor_junk = parse_recordly_data(&json!({ "cursor": { "telemetry": "not-an-array" } }));
    assert!(cursor_junk.cursor.telemetry.is_empty());
    assert_eq!(cursor_junk.cursor.click_effect_color, "#FFFFFF");
    let region_junk =
        parse_recordly_data(&json!({ "camera": { "regions": [{ "startMs": "x", "depth": {} }] } }));
    assert_eq!(region_junk.camera.regions.len(), 1);
    assert_eq!(region_junk.camera.regions[0].depth, ZoomDepth::Three);
    assert_eq!(region_junk.camera.regions[0].start_ms, 0.0);
}

#[test]
fn schema_clamps_ranges_and_defaults_each_group() {
    let parsed = parse_recordly_data(&json!({
        "camera": { "zoomInDurationMs": 1e9, "zoomOutDurationMs": -5, "zoomSmoothness": "x",
                    "zoomInEasing": "bogus", "regions": [
                        { "id": "", "startMs": 100, "endMs": 200, "depth": 3.0 },
                        { "id": "b", "startMs": 300, "endMs": 400, "depth": 9 }
                    ] },
        "cursor": { "size": 1000, "clickEffectColor": "#f00", "style": 7,
                    "telemetry": [{ "timeMs": 0, "cx": 5, "cy": -3, "pressure": null }] },
        "appearance": { "padding": { "top": 999, "left": 10, "linked": true },
                        "aspectRatio": "not-a-ratio", "cropRegion": { "x": 2 } }
    }));
    assert_eq!(parsed.camera.zoom_in_duration_ms, 10000.0);
    assert_eq!(parsed.camera.zoom_out_duration_ms, 1.0);
    assert_eq!(parsed.camera.zoom_smoothness, 0.5, "junk → DEFAULT_CAMERA");
    assert_eq!(parsed.camera.zoom_in_easing, ZoomEasing::Recordly);
    assert_eq!(parsed.camera.regions.len(), 2);
    assert_eq!(parsed.camera.regions[0].id, "zoom", "empty id → catch");
    assert_eq!(
        parsed.camera.regions[0].depth,
        ZoomDepth::Three,
        "3.0 is the literal 3"
    );
    assert_eq!(
        parsed.camera.regions[1].depth,
        ZoomDepth::Three,
        "9 → catch"
    );
    assert_eq!(parsed.cursor.size, 20.0);
    assert_eq!(parsed.cursor.click_effect_color, "#FF0000");
    assert_eq!(parsed.cursor.style, "tahoe");
    assert_eq!(parsed.cursor.telemetry[0].cx, 1.0);
    assert_eq!(parsed.cursor.telemetry[0].cy, 0.0);
    assert_eq!(
        parsed.cursor.telemetry[0].pressure,
        Some(0.0),
        "null → finite(0).catch"
    );
    assert_eq!(
        parsed.appearance.padding.top, 250.0,
        "paddingSchema caps at 250"
    );
    assert_eq!(parsed.appearance.padding.left, 10.0);
    assert_eq!(parsed.appearance.aspect_ratio, "native");
    assert_eq!(parsed.appearance.crop_region.x, 1.0);
}

#[test]
fn rc3_malformed_camera_preserves_cursor_and_reports_issue() {
    // The required RC-3 scenario, verbatim.
    let (data, issues) =
        parse_recordly_data_with_issues(&json!({ "camera": "x", "cursor": { "size": 9 } }));
    assert_eq!(data.camera, CameraSettings::default(), "malformed camera gets its defaults");
    assert_eq!(data.cursor.size, 9.0, "valid cursor section survives");
    assert!(
        issues.iter().any(|i| i.starts_with("camera:")),
        "an issue must identify the malformed camera field: {issues:?}"
    );
}

#[test]
fn schema_isolates_sections_like_zod_catch() {
    // RC-3 (replaces the old whole-document collapse contract): a junk
    // section falls back to ITS defaults; sibling sections and scalars
    // (here `enabled: false`) survive.
    for key in ["camera", "cursor", "appearance"] {
        let mut junk = serde_json::Map::new();
        junk.insert(key.to_string(), json!(5));
        junk.insert("enabled".into(), json!(false));
        let parsed = parse_recordly_data(&Value::Object(junk));
        assert!(!parsed.enabled, "`{key}` junk must not reset the document");
    }
    let cam_junk = parse_recordly_data(&json!({ "camera": 5, "enabled": false }));
    assert_eq!(cam_junk.camera, CameraSettings::default());
    let cursor_junk = parse_recordly_data(&json!({ "cursor": 5, "enabled": false }));
    assert_eq!(cursor_junk.cursor, CursorSettings::default());
    let app_junk = parse_recordly_data(&json!({ "appearance": 5, "enabled": false }));
    assert_eq!(app_junk.appearance, AppearanceSettings::default());
    // Sections Rust does not model never poison the modelled ones.
    for key in ["capture", "captions", "webcam"] {
        let mut junk = serde_json::Map::new();
        junk.insert(key.to_string(), json!(5));
        junk.insert("enabled".into(), json!(false));
        assert!(
            !parse_recordly_data(&Value::Object(junk)).enabled,
            "`{key}` junk must not collapse the document"
        );
    }
    // Nested junk isolates to its sub-object where the field parsers are
    // tolerant, and to its section otherwise — never the whole document.
    let spring_junk = parse_recordly_data(&json!({ "enabled": false, "cursor": { "spring": 5, "size": 7 } }));
    assert!(!spring_junk.enabled);
    assert_eq!(spring_junk.cursor.size, 7.0, "valid cursor fields survive a junk spring");
    assert_eq!(spring_junk.cursor.spring, CursorSettings::default().spring);
    let blur_junk = parse_recordly_data(&json!({ "enabled": false, "camera": { "zoomMotionBlurTuning": [] } }));
    assert!(!blur_junk.enabled);
    assert_eq!(blur_junk.camera.zoom_motion_blur_tuning, CameraSettings::default().zoom_motion_blur_tuning);
    let linked_junk = parse_recordly_data(&json!({ "enabled": false, "appearance": { "padding": { "linked": "yes" } } }));
    assert!(!linked_junk.enabled);
    // Field-level isolation (mirrors TS paddingSchema linked catch): only
    // the junk `linked` is dropped; the padding defaults otherwise apply.
    assert_eq!(linked_junk.appearance.padding.linked, None);
    assert_eq!(
        linked_junk.appearance.padding.top,
        AppearanceSettings::default().padding.top
    );
    let ref_junk = parse_recordly_data(&json!({ "enabled": false, "cursor": { "customAssetRef": 12, "size": 6 } }));
    assert!(!ref_junk.enabled);
    assert_eq!(ref_junk.cursor.custom_asset_ref, None);
    assert_eq!(ref_junk.cursor.size, 6.0);
    for junk in [
        json!({ "enabled": false, "captions": { "settings": "x" } }),
        json!({ "enabled": false, "webcam": { "visibleRanges": [7] } }),
    ] {
        assert!(!parse_recordly_data(&junk).enabled, "no collapse: {junk}");
    }
    // The telemetry array DOES carry `.catch([])`, so a `null` enum inside it
    // empties the array instead of failing the cursor schema — and a present
    // cursor uses zod's `.catch("#FFFFFF")`, not the TS default.
    let null_enum = parse_recordly_data(&json!({ "cursor": { "telemetry": [
        { "cx": 0.5, "interactionType": null }
    ] } }));
    assert!(null_enum.cursor.telemetry.is_empty());
    assert_eq!(null_enum.cursor.click_effect_color, "#FFFFFF");
    // A present `cursor` uses zod's `.catch("#FFFFFF")`, not the TS default.
    assert_eq!(
        parse_recordly_data(&json!({ "cursor": { "size": 4 } }))
            .cursor
            .click_effect_color,
        "#FFFFFF"
    );
    assert_eq!(CursorSettings::default().click_effect_color, "#2563EB");
    // `customAssetRef: null` is legal (`nullable()`), unlike a number.
    assert_eq!(
        parse_recordly_data(&json!({ "cursor": { "customAssetRef": null } }))
            .cursor
            .custom_asset_ref,
        None
    );
}

#[test]
fn read_recordly_data_only_accepts_object_payloads() {
    let mut details: HashMap<String, Value> = HashMap::new();
    assert!(read_recordly_data(&details).is_none());
    details.insert("recordly".into(), json!("nope"));
    assert!(read_recordly_data(&details).is_none());
    details.insert("recordly".into(), json!({ "enabled": false }));
    let data = read_recordly_data(&details).expect("object payload");
    assert!(!data.enabled);
}
