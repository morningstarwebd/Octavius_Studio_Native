//! Deserialization + normalisation of `clip.details.recordly`.
//!
//! Mirrors `recordly/schema.ts` (zod) field for field: every field has a
//! documented default, invalid values are REPLACED (never propagated), and
//! since RC-3 a malformed SECTION falls back to its own defaults while
//! valid sibling sections survive — exactly the TS per-section `.catch()`
//! behavior. `collect_recordly_issues` mirrors the TS issue collector.

use serde_json::{Map, Value};

use super::cursor::normalize_click_effect_color;
use super::settings::{AppearanceSettings, CameraSettings, CursorSettings};
use super::types::{
    default_camera_spring, SpringTuning, ZoomDepth, ZoomEasing, ZoomFocus, ZoomMode,
    ZoomMotionBlurTuning, ZoomRegion,
};
use super::RecordlyClipData;

pub use super::schema_cursor::{parse_appearance, parse_crop, parse_cursor, parse_padding};

/// `finite(fallback)`: non-number / NaN / Infinity take the catch value.
pub(super) fn finite_or(value: Option<&Value>, fallback: f64) -> f64 {
    value
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .unwrap_or(fallback)
}

/// `bounded(min, max, fallback)` = finite-catch then clamp.
pub(super) fn bounded(value: Option<&Value>, min: f64, max: f64, fallback: f64) -> f64 {
    finite_or(value, fallback).clamp(min, max)
}

pub(super) fn bool_or(value: Option<&Value>, fallback: bool) -> bool {
    value.and_then(|v| v.as_bool()).unwrap_or(fallback)
}

pub(super) fn string_or(value: Option<&Value>, fallback: &str) -> String {
    match value.and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => fallback.to_string(),
    }
}

/// `color` = `#RGB` / `#RRGGBB` only, expanded + upper-cased, else `#FFFFFF`.
pub(super) fn parse_color_value(value: Option<&Value>) -> String {
    match value.and_then(|v| v.as_str()) {
        Some(raw) => normalize_click_effect_color(raw, "#FFFFFF"),
        None => "#FFFFFF".to_string(),
    }
}

pub(super) fn object_of<'a>(
    parent: &'a Map<String, Value>,
    key: &str,
) -> Option<&'a Map<String, Value>> {
    parent.get(key).and_then(|v| v.as_object())
}

fn value_kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn section_issue(issues: &mut Vec<String>, path: &str, v: Option<&Value>) {
    if let Some(v) = v {
        if !v.is_object() {
            issues.push(format!(
                "{path}: expected object, got {} — replaced with defaults",
                value_kind(v)
            ));
        }
    }
}

/// `^\d+:\d+$` — the custom part of the zod aspect-ratio regex.
fn is_custom_ratio(value: &str) -> bool {
    let mut parts = value.split(':');
    let (Some(a), Some(b), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !a.is_empty()
        && !b.is_empty()
        && a.chars().all(|c| c.is_ascii_digit())
        && b.chars().all(|c| c.is_ascii_digit())
}

/// The zod `aspectRatio` regex alternation.
pub fn is_aspect_ratio(value: &str) -> bool {
    matches!(
        value,
        "native" | "16:9" | "9:16" | "1:1" | "4:3" | "4:5" | "16:10" | "10:16"
    ) || is_custom_ratio(value)
}

fn zoom_mode(value: Option<&Value>) -> Option<ZoomMode> {
    match value.and_then(|v| v.as_str()) {
        Some("auto") => Some(ZoomMode::Auto),
        Some("manual") => Some(ZoomMode::Manual),
        _ => None,
    }
}

/// `springSchema`: every multiplier is `bounded(0.25, 3, 1)`.
fn parse_spring(map: &Map<String, Value>) -> SpringTuning {
    SpringTuning {
        stiffness_multiplier: bounded(map.get("stiffnessMultiplier"), 0.25, 3.0, 1.0),
        damping_multiplier: bounded(map.get("dampingMultiplier"), 0.25, 3.0, 1.0),
        mass_multiplier: bounded(map.get("massMultiplier"), 0.25, 3.0, 1.0),
    }
}

/// `springSchema.default(...)`: absent → the caller's documented default.
fn spring_or_default(value: Option<&Value>, fallback: SpringTuning) -> SpringTuning {
    match value.and_then(|v| v.as_object()) {
        None => fallback,
        Some(map) => parse_spring(map),
    }
}

/// `z.union([z.literal(1) … z.literal(6)])`: JS has one number type, so `3.0`
/// is the literal `3`. Anything non-integral, non-numeric or out of range hits
/// the `.catch(DEFAULT_ZOOM_DEPTH)`, which `-1` encodes here.
fn depth_ordinal(value: Option<&Value>) -> i64 {
    match value.and_then(|v| v.as_f64()) {
        Some(v) if v.fract() == 0.0 && v >= i64::MIN as f64 && v <= i64::MAX as f64 => v as i64,
        _ => -1,
    }
}

/// `zoomRegionSchema` — one region.
fn parse_region(item: &Map<String, Value>) -> ZoomRegion {
    let id = match item.get("id").and_then(|v| v.as_str()) {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => "zoom".to_string(),
    };
    let focus = match object_of(item, "focus") {
        Some(f) => ZoomFocus {
            cx: bounded(f.get("cx"), 0.0, 1.0, 0.5),
            cy: bounded(f.get("cy"), 0.0, 1.0, 0.5),
        },
        None => ZoomFocus::center(),
    };
    ZoomRegion {
        id,
        start_ms: finite_or(item.get("startMs"), 0.0),
        end_ms: finite_or(item.get("endMs"), 0.0),
        depth: ZoomDepth::from_ordinal(depth_ordinal(item.get("depth"))),
        focus,
        mode: zoom_mode(item.get("mode")),
    }
}

/// `z.array(zoomRegionSchema).catch([])`: a non-object item, or an item whose
/// `focus` is present but not an object, empties the WHOLE array.
fn parse_regions(value: Option<&Value>) -> Vec<ZoomRegion> {
    let Some(items) = value.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut regions = Vec::with_capacity(items.len());
    for item in items {
        let Some(map) = item.as_object() else {
            return Vec::new();
        };
        if map.get("focus").is_some_and(|v| !v.is_object()) {
            return Vec::new();
        }
        regions.push(parse_region(map));
    }
    regions
}

/// `cameraSchema.zoomMotionBlurTuning` (all seven fields `bounded`).
fn parse_motion_blur_tuning(map: &Map<String, Value>) -> ZoomMotionBlurTuning {
    let defaults = ZoomMotionBlurTuning::default();
    ZoomMotionBlurTuning {
        pan_velocity_threshold: bounded(
            map.get("panVelocityThreshold"),
            0.0,
            1000.0,
            defaults.pan_velocity_threshold,
        ),
        zoom_velocity_threshold: bounded(
            map.get("zoomVelocityThreshold"),
            0.0,
            1000.0,
            defaults.zoom_velocity_threshold,
        ),
        max_directional_blur_px: bounded(
            map.get("maxDirectionalBlurPx"),
            0.0,
            200.0,
            defaults.max_directional_blur_px,
        ),
        max_radial_blur_strength: bounded(
            map.get("maxRadialBlurStrength"),
            0.0,
            2.0,
            defaults.max_radial_blur_strength,
        ),
        pan_response_per_second: bounded(
            map.get("panResponsePerSecond"),
            0.0,
            60.0,
            defaults.pan_response_per_second,
        ),
        zoom_response_per_second: bounded(
            map.get("zoomResponsePerSecond"),
            0.0,
            60.0,
            defaults.zoom_response_per_second,
        ),
        zoom_safe_zone_radius_px: bounded(
            map.get("zoomSafeZoneRadiusPx"),
            0.0,
            200.0,
            defaults.zoom_safe_zone_radius_px,
        ),
    }
}

/// `cameraSchema`.
pub fn parse_camera(map: &Map<String, Value>) -> CameraSettings {
    let defaults = CameraSettings::default();
    let tuning = match object_of(map, "zoomMotionBlurTuning") {
        None => defaults.zoom_motion_blur_tuning,
        Some(t) => parse_motion_blur_tuning(t),
    };
    let easing = |key: &str, fallback: ZoomEasing| -> ZoomEasing {
        match map.get(key).and_then(|v| v.as_str()) {
            Some(s) => ZoomEasing::parse(s, fallback),
            None => fallback,
        }
    };
    CameraSettings {
        connect_zooms: bool_or(map.get("connectZooms"), defaults.connect_zooms),
        zoom_in_duration_ms: bounded(
            map.get("zoomInDurationMs"),
            1.0,
            10000.0,
            defaults.zoom_in_duration_ms,
        ),
        zoom_in_overlap_ms: bounded(
            map.get("zoomInOverlapMs"),
            0.0,
            10000.0,
            defaults.zoom_in_overlap_ms,
        ),
        zoom_out_duration_ms: bounded(
            map.get("zoomOutDurationMs"),
            1.0,
            10000.0,
            defaults.zoom_out_duration_ms,
        ),
        connected_zoom_gap_ms: bounded(
            map.get("connectedZoomGapMs"),
            0.0,
            10000.0,
            defaults.connected_zoom_gap_ms,
        ),
        connected_zoom_duration_ms: bounded(
            map.get("connectedZoomDurationMs"),
            1.0,
            10000.0,
            defaults.connected_zoom_duration_ms,
        ),
        zoom_in_easing: easing("zoomInEasing", ZoomEasing::Recordly),
        zoom_out_easing: easing("zoomOutEasing", ZoomEasing::Recordly),
        connected_zoom_easing: easing("connectedZoomEasing", ZoomEasing::Glide),
        zoom_smoothness: bounded(
            map.get("zoomSmoothness"),
            0.0,
            1.0,
            defaults.zoom_smoothness,
        ),
        zoom_motion_blur: bounded(
            map.get("zoomMotionBlur"),
            0.0,
            1.0,
            defaults.zoom_motion_blur,
        ),
        zoom_motion_blur_tuning: tuning,
        classic_mode: bool_or(map.get("classicMode"), false),
        cursor_follow: bool_or(map.get("cursorFollow"), true),
        keyframes_driven: bool_or(map.get("keyframesDriven"), false),
        spring: spring_or_default(map.get("spring"), default_camera_spring()),
        regions: parse_regions(map.get("regions")),
    }
}

/// RC-3 issue collection — mirrors TS `collectRecordlyIssues` path for
/// path. Only PRESENT-but-malformed values are issues; absent sections
/// are defaults, not errors. The sections Rust actually parses are
/// camera / cursor / appearance (see `RecordlyClipData`); capture /
/// captions / webcam are not modelled here and are not reported.
pub fn collect_recordly_issues(root: &Map<String, Value>) -> Vec<String> {
    let mut issues = Vec::new();
    section_issue(&mut issues, "camera", root.get("camera"));
    if let Some(camera) = object_of(root, "camera") {
        section_issue(&mut issues, "camera.spring", camera.get("spring"));
        section_issue(
            &mut issues,
            "camera.zoomMotionBlurTuning",
            camera.get("zoomMotionBlurTuning"),
        );
    }
    section_issue(&mut issues, "cursor", root.get("cursor"));
    if let Some(cursor) = object_of(root, "cursor") {
        section_issue(&mut issues, "cursor.spring", cursor.get("spring"));
        if let Some(value) = cursor.get("customAssetRef") {
            if !value.is_string() && !value.is_null() {
                issues.push(format!(
                    "cursor.customAssetRef: expected string or null, got {} — replaced with defaults",
                    value_kind(value)
                ));
            }
        }
    }
    section_issue(&mut issues, "appearance", root.get("appearance"));
    if let Some(appearance) = object_of(root, "appearance") {
        section_issue(&mut issues, "appearance.padding", appearance.get("padding"));
        section_issue(
            &mut issues,
            "appearance.cropRegion",
            appearance.get("cropRegion"),
        );
        if object_of(appearance, "padding")
            .and_then(|p| p.get("linked"))
            .is_some_and(|v| !v.is_boolean())
        {
            issues.push(
                "appearance.padding.linked: expected boolean — replaced with defaults"
                    .to_string(),
            );
        }
    }
    issues
}

/// `parseRecordlyData`: never fails — invalid input degrades to the documented
/// defaults. RC-3: degradation is PER SECTION — a malformed section falls
/// back to its own defaults while valid sibling sections survive.
pub fn parse_recordly_data(value: &Value) -> RecordlyClipData {
    parse_recordly_data_with_issues(value).0
}

/// `parseRecordlyData` plus the RC-3 issue list (mirrors the TS result).
pub fn parse_recordly_data_with_issues(value: &Value) -> (RecordlyClipData, Vec<String>) {
    let Some(root) = value.as_object() else {
        return (
            RecordlyClipData::default(),
            vec!["recordly: expected object — replaced with defaults".to_string()],
        );
    };
    let issues = collect_recordly_issues(root);
    (
        RecordlyClipData {
        // `z.literal(1).catch(1)` — the version is always 1 after parsing.
        version: 1,
        enabled: bool_or(root.get("enabled"), true),
        camera: match object_of(root, "camera") {
            Some(camera) => parse_camera(camera),
            None => CameraSettings::default(),
        },
        cursor: match object_of(root, "cursor") {
            Some(cursor) => parse_cursor(cursor),
            None => CursorSettings::default(),
        },
        appearance: match object_of(root, "appearance") {
            Some(appearance) => parse_appearance(appearance),
            None => AppearanceSettings::default(),
        },
        },
        issues,
    )
}

/// Warn once per distinct issue: `read_recordly_data` runs on evaluation
/// paths, so identical corruption must not spam the log every frame.
fn warn_recordly_issues_once(issues: &[String]) {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    for issue in issues {
        let mut guard = seen.lock().unwrap_or_else(|e| e.into_inner());
        if guard.insert(issue.clone()) {
            tracing::warn!(target: "recordly", "invalid recordly settings field replaced with defaults: {issue}");
        }
    }
}

/// `readRecordlyData`: a clip without a `recordly` object, or with a
/// non-object one, is simply not a screen-recording clip.
pub fn read_recordly_data(
    details: &std::collections::HashMap<String, Value>,
) -> Option<RecordlyClipData> {
    let raw = details.get("recordly")?;
    if !raw.is_object() {
        return None;
    }
    let (data, issues) = parse_recordly_data_with_issues(raw);
    warn_recordly_issues_once(&issues);
    Some(data)
}
