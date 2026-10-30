//! Cursor / appearance arm of the `recordly` schema mirror.
//!
//! Split out of [`super::schema`] only to keep every file small; the parsing
//! rules are the same zod semantics (replace, don't fail).

use serde_json::{Map, Value};

use super::schema::{bool_or, bounded, finite_or, is_aspect_ratio, object_of, string_or};
use super::settings::{AppearanceSettings, CropRegion, CursorSettings, Padding};
use super::types::{ClickEffectStyle, CursorInteraction, CursorType, SpringTuning, TelemetryPoint};

/// `springSchema.default(...)`: absent → the caller's documented default.
fn spring_or_default(value: Option<&Value>, fallback: SpringTuning) -> SpringTuning {
    match value.and_then(|v| v.as_object()) {
        None => fallback,
        Some(map) => SpringTuning {
            stiffness_multiplier: bounded(map.get("stiffnessMultiplier"), 0.25, 3.0, 1.0),
            damping_multiplier: bounded(map.get("dampingMultiplier"), 0.25, 3.0, 1.0),
            mass_multiplier: bounded(map.get("massMultiplier"), 0.25, 3.0, 1.0),
        },
    }
}

/// One telemetry sample. `Err(())` marks a value the zod enum rejects without a
/// `.catch()`, which discards the WHOLE telemetry array.
///
/// zod semantics, exactly: `.optional()` fires for an ABSENT key only, so a
/// present `null` still reaches the inner schema. `pressure` is
/// `finite(0).optional()` — its `.catch` turns `null` into `Some(0.0)` — while
/// `interactionType` / `cursorType` are bare `z.enum(...).optional()`, so a
/// `null` (or a non-enum string) fails the point and empties the array.
fn parse_telemetry_point(item: &Map<String, Value>) -> Result<TelemetryPoint, ()> {
    let interaction = match item.get("interactionType") {
        None => None,
        Some(v) => Some(CursorInteraction::parse(v.as_str().ok_or(())?).ok_or(())?),
    };
    let cursor_type = match item.get("cursorType") {
        None => None,
        Some(v) => Some(CursorType::parse(v.as_str().ok_or(())?).ok_or(())?),
    };
    Ok(TelemetryPoint {
        time_ms: finite_or(item.get("timeMs"), 0.0),
        cx: bounded(item.get("cx"), 0.0, 1.0, 0.5),
        cy: bounded(item.get("cy"), 0.0, 1.0, 0.5),
        pressure: item.get("pressure").map(|v| finite_or(Some(v), 0.0)),
        interaction,
        cursor_type,
    })
}

/// `z.array(cursorTelemetrySchema).catch([])`.
fn parse_telemetry(value: Option<&Value>) -> Vec<TelemetryPoint> {
    let Some(items) = value.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut parsed = Vec::with_capacity(items.len());
    for item in items {
        let Some(map) = item.as_object() else {
            return Vec::new();
        };
        match parse_telemetry_point(map) {
            Ok(point) => parsed.push(point),
            Err(()) => return Vec::new(),
        }
    }
    parsed
}

/// `cursorSchema`.
pub fn parse_cursor(map: &Map<String, Value>) -> CursorSettings {
    let defaults = CursorSettings::default();
    CursorSettings {
        enabled: bool_or(map.get("enabled"), true),
        loop_: bool_or(map.get("loop"), false),
        style: string_or(map.get("style"), "tahoe"),
        size: bounded(map.get("size"), 0.25, 20.0, defaults.size),
        smoothing: bounded(map.get("smoothing"), 0.0, 2.0, defaults.smoothing),
        motion_blur: bounded(map.get("motionBlur"), 0.0, 1.0, defaults.motion_blur),
        click_bounce: bounded(map.get("clickBounce"), 0.0, 10.0, defaults.click_bounce),
        click_bounce_duration: bounded(
            map.get("clickBounceDuration"),
            60.0,
            500.0,
            defaults.click_bounce_duration,
        ),
        click_effect: match map.get("clickEffect").and_then(|v| v.as_str()) {
            Some(value) => ClickEffectStyle::parse(value),
            None => ClickEffectStyle::None,
        },
        click_effect_color: super::schema::parse_color_value(map.get("clickEffectColor")),
        click_effect_scale: bounded(map.get("clickEffectScale"), 0.1, 5.0, 1.0),
        click_effect_opacity: bounded(map.get("clickEffectOpacity"), 0.0, 1.0, 1.0),
        click_effect_duration_ms: bounded(map.get("clickEffectDurationMs"), 120.0, 1200.0, 600.0),
        sway: bounded(map.get("sway"), 0.0, 2.0, defaults.sway),
        spring: spring_or_default(map.get("spring"), SpringTuning::default()),
        custom_asset_ref: map
            .get("customAssetRef")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        telemetry: parse_telemetry(map.get("telemetry")),
    }
}

/// `paddingSchema`.
pub fn parse_padding(map: Option<&Map<String, Value>>) -> Padding {
    let defaults = Padding::default();
    match map {
        None => defaults,
        Some(p) => Padding {
            top: bounded(p.get("top"), 0.0, 250.0, defaults.top),
            bottom: bounded(p.get("bottom"), 0.0, 250.0, defaults.bottom),
            left: bounded(p.get("left"), 0.0, 250.0, defaults.left),
            right: bounded(p.get("right"), 0.0, 250.0, defaults.right),
            linked: p.get("linked").and_then(|v| v.as_bool()),
        },
    }
}

/// `cropSchema`.
pub fn parse_crop(map: Option<&Map<String, Value>>) -> CropRegion {
    match map {
        None => CropRegion::default(),
        Some(c) => CropRegion {
            x: bounded(c.get("x"), 0.0, 1.0, 0.0),
            y: bounded(c.get("y"), 0.0, 1.0, 0.0),
            width: bounded(c.get("width"), 0.0, 1.0, 1.0),
            height: bounded(c.get("height"), 0.0, 1.0, 1.0),
        },
    }
}

/// `appearanceSchema`.
pub fn parse_appearance(map: &Map<String, Value>) -> AppearanceSettings {
    AppearanceSettings {
        wallpaper: string_or(map.get("wallpaper"), "color:#0B0B0F"),
        shadow_intensity: bounded(map.get("shadowIntensity"), 0.0, 1.0, 0.67),
        background_blur: bounded(map.get("backgroundBlur"), 0.0, 100.0, 0.0),
        border_radius: bounded(map.get("borderRadius"), 0.0, 100.0, 12.0),
        padding: parse_padding(object_of(map, "padding")),
        crop_region: parse_crop(object_of(map, "cropRegion")),
        aspect_ratio: match map.get("aspectRatio").and_then(|v| v.as_str()) {
            Some(s) if is_aspect_ratio(s) => s.to_string(),
            _ => "native".to_string(),
        },
        remove_background: bool_or(map.get("removeBackground"), false),
    }
}
