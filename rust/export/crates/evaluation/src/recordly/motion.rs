//! Motion generation for a finished screen recording.
//!
//! This is the native authority for turning captured clicks into edit-able
//! keyframes. It runs once at stop, on the telemetry the capture session
//! already owns, so no per-frame work happens in the UI. The output is a sparse
//! set of canonical transform tracks (`x`, `y`, `scaleX`, `scaleY`) that the
//! editor's existing keyframe system and the export evaluator both sample.
//!
//! Design contract:
//! - deterministic: no clocks, no randomness, stable keyframe ids;
//! - sparse: four to six keys per click cluster, never a 60 fps dump;
//! - editable: keys carry `source: "tracking"` so the UI can distinguish them;
//! - safe: every time is clamped into the clip and strictly increasing.

use serde::{Deserialize, Serialize};

use super::appearance::resolve_canvas_size;
use super::types::{CursorInteraction, TelemetryPoint};

/// Consecutive clicks closer than this are one focus point.
const CLUSTER_GAP_MS: f64 = 1200.0;
/// Padding around a cluster, in milliseconds.
const PAD_BEFORE_MS: f64 = 250.0;
const PAD_AFTER_MS: f64 = 700.0;
/// Clusters this close to the previous zoom are joined by a pan instead of a
/// zoom-out/zoom-in pair.
const PAN_GAP_MS: f64 = 1200.0;
/// Generated keys are never closer than this (no duplicate timestamps).
const MIN_STEP_MS: f64 = 1.0;

/// The three camera treatments offered in the record dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MotionPresetId {
    Subtle,
    Balanced,
    Bold,
}

impl Default for MotionPresetId {
    fn default() -> Self {
        Self::Balanced
    }
}

impl MotionPresetId {
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("subtle") => Self::Subtle,
            Some("bold") => Self::Bold,
            _ => Self::Balanced,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Subtle => "subtle",
            Self::Balanced => "balanced",
            Self::Bold => "bold",
        }
    }

    /// Canonical `scaleX`/`scaleY` values are percentages (100 = native).
    fn scale(self) -> f64 {
        match self {
            Self::Subtle => 140.0,
            Self::Balanced => 180.0,
            Self::Bold => 240.0,
        }
    }

    fn zoom_in_ms(self) -> f64 {
        match self {
            Self::Subtle => 220.0,
            Self::Balanced => 340.0,
            Self::Bold => 460.0,
        }
    }

    fn zoom_out_ms(self) -> f64 {
        match self {
            Self::Subtle => 260.0,
            Self::Balanced => 400.0,
            Self::Bold => 540.0,
        }
    }

    fn zoom_in_easing(self) -> &'static str {
        match self {
            Self::Subtle => "easeOut",
            Self::Balanced => "quadOut",
            Self::Bold => "snappy",
        }
    }

    fn zoom_out_easing(self) -> &'static str {
        "easeOut"
    }
}

/// What the UI shows for each preset. Sent in `RecordingCapabilities` so the
/// picker never hard-codes Rust's options.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionPresetInfo {
    pub id: MotionPresetId,
    pub label: &'static str,
    pub description: &'static str,
}

pub const MOTION_PRESETS: [MotionPresetInfo; 3] = [
    MotionPresetInfo {
        id: MotionPresetId::Subtle,
        label: "Subtle",
        description: "A gentle 1.4x push on each click.",
    },
    MotionPresetInfo {
        id: MotionPresetId::Balanced,
        label: "Balanced",
        description: "A natural 1.8x zoom with smooth panning.",
    },
    MotionPresetInfo {
        id: MotionPresetId::Bold,
        label: "Bold",
        description: "A strong 2.4x zoom for dense screens.",
    },
];

/// One generated key. Shape matches the editor's `Keyframe` so ingest can
/// dispatch `SET_KEYFRAME_TRACKS` without rebuilding domain values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedKeyframe {
    pub id: String,
    pub time_ms: f64,
    pub value: f64,
    pub interpolation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset_id: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedKeyframeTrack {
    pub property: String,
    pub default_value: f64,
    pub keyframes: Vec<GeneratedKeyframe>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedKeyframes {
    pub tracks: Vec<GeneratedKeyframeTrack>,
}

/// A click cluster and its pan targets, all in clip-local milliseconds.
#[derive(Clone, Copy)]
struct FocusPoint {
    time_ms: f64,
    cx: f64,
    cy: f64,
    weight: f64,
}

fn is_click(interaction: Option<CursorInteraction>) -> bool {
    matches!(
        interaction,
        Some(CursorInteraction::Click)
            | Some(CursorInteraction::DoubleClick)
            | Some(CursorInteraction::RightClick)
            | Some(CursorInteraction::MiddleClick)
    )
}

fn clusters(telemetry: &[TelemetryPoint], duration_ms: f64) -> Vec<Vec<FocusPoint>> {
    let mut clicks: Vec<FocusPoint> = telemetry
        .iter()
        .filter(|point| is_click(point.interaction))
        .map(|point| FocusPoint {
            time_ms: point.time_ms.clamp(0.0, duration_ms),
            cx: point.cx.clamp(0.0, 1.0),
            cy: point.cy.clamp(0.0, 1.0),
            weight: if point.interaction == Some(CursorInteraction::DoubleClick) {
                2.0
            } else {
                1.0
            },
        })
        .collect();
    clicks.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
    let mut groups: Vec<Vec<FocusPoint>> = Vec::new();
    for point in clicks {
        match groups.last_mut() {
            Some(group) if point.time_ms - group.last().unwrap().time_ms <= CLUSTER_GAP_MS => {
                group.push(point);
            }
            _ => groups.push(vec![point]),
        }
    }
    groups
}

/// Choose the most deliberate click in a cluster: double-clicks win, then the
/// latest click. Deterministic on equal keys.
fn dominant(group: &[FocusPoint]) -> FocusPoint {
    let mut best = group[0];
    for &point in &group[1..] {
        if point.weight >= best.weight {
            best = point;
        }
    }
    best
}

/// A zoom span: one entry focus plus optional pan targets (chained clicks).
struct Span {
    start_ms: f64,
    end_ms: f64,
    foci: Vec<FocusPoint>,
}

fn build_spans(groups: &[Vec<FocusPoint>], duration_ms: f64) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for group in groups {
        let focus = dominant(group);
        let start = (focus.time_ms - PAD_BEFORE_MS).clamp(0.0, duration_ms);
        // Leave room for the final return-to-native key inside the clip.
        let end = (focus.time_ms + PAD_AFTER_MS).clamp(0.0, (duration_ms - MIN_STEP_MS).max(0.0));
        if let Some(last) = spans.last_mut() {
            if focus.time_ms - last.end_ms <= PAN_GAP_MS {
                last.end_ms = end;
                last.foci.push(focus);
                continue;
            }
        }
        spans.push(Span {
            start_ms: start,
            end_ms: end,
            foci: vec![focus],
        });
    }
    spans
}

fn push_key(
    keys: &mut Vec<GeneratedKeyframe>,
    property: &str,
    index: usize,
    time_ms: f64,
    value: f64,
    interpolation: &str,
    preset_id: Option<&str>,
    limit_ms: f64,
) {
    let time_ms = time_ms.max(keys.last().map_or(0.0, |key: &GeneratedKeyframe| key.time_ms) + MIN_STEP_MS);
    if time_ms > limit_ms {
        return;
    }
    keys.push(GeneratedKeyframe {
        id: format!("motion-{property}-{index}"),
        time_ms,
        value,
        interpolation: interpolation.to_string(),
        preset_id: preset_id.map(str::to_string),
        source: "tracking".to_string(),
    });
}

/// Generate the four canonical transform tracks for one finished take.
///
/// `width`/`height` are the captured frame size; `aspect_ratio` is the chosen
/// output format so pan distances use the same pixel space as the project
/// canvas. An empty telemetry set returns no tracks at all — the clip keeps its
/// static transform and pays nothing.
pub fn generate_motion(
    telemetry: &[TelemetryPoint],
    duration_ms: f64,
    width: u32,
    height: u32,
    aspect_ratio: Option<&str>,
    preset: MotionPresetId,
) -> GeneratedKeyframes {
    if !(duration_ms > 0.0) || width == 0 || height == 0 {
        return GeneratedKeyframes::default();
    }
    let groups = clusters(telemetry, duration_ms);
    if groups.is_empty() {
        return GeneratedKeyframes::default();
    }
    let spans = build_spans(&groups, duration_ms);
    let (canvas_w, canvas_h) = resolve_canvas_size(aspect_ratio.unwrap_or("native"), width as f64, height as f64);
    let scale_percent = preset.scale();
    let scale_factor = scale_percent / 100.0;
    let zoom_in = preset.zoom_in_ms();
    let zoom_out = preset.zoom_out_ms();
    let in_easing = preset.zoom_in_easing();
    let out_easing = preset.zoom_out_easing();

    let mut scale_keys: Vec<GeneratedKeyframe> = Vec::new();
    let mut x_keys: Vec<GeneratedKeyframe> = Vec::new();
    let mut y_keys: Vec<GeneratedKeyframe> = Vec::new();
    let offset = |focus: FocusPoint| {
        (
            (scale_factor - 1.0) * (0.5 - focus.cx) * canvas_w,
            (scale_factor - 1.0) * (0.5 - focus.cy) * canvas_h,
        )
    };

    // One counter for every key, so ids stay unique even with many pan targets.
    let mut next_id = 0usize;
    let mut add = |time: f64, s: f64, x: f64, y: f64, interp: &str, preset: Option<&str>| {
        let index = next_id;
        next_id += 1;
        push_key(&mut scale_keys, "scaleX", index, time, s, interp, preset, duration_ms);
        push_key(&mut x_keys, "x", index, time, x, interp, preset, duration_ms);
        push_key(&mut y_keys, "y", index, time, y, interp, preset, duration_ms);
    };

    for span in &spans {
        let in_start = (span.start_ms - zoom_in).max(0.0);
        let out_end = (span.end_ms + zoom_out).min(duration_ms);
        let (ox, oy) = offset(span.foci[0]);
        add(in_start, 100.0, 0.0, 0.0, "preset", Some(in_easing));

        let zoom_at = span.start_ms.max(in_start + MIN_STEP_MS);
        add(zoom_at, scale_percent, ox, oy, "preset", Some("sineInOut"));

        // Chained clicks pan between foci while the scale is held.
        for focus in span.foci.iter().skip(1) {
            let (px, py) = offset(*focus);
            let pan_at = (focus.time_ms - PAD_BEFORE_MS).max(zoom_at + MIN_STEP_MS);
            add(pan_at, scale_percent, px, py, "linear", None);
        }

        let (hx, hy) = offset(*span.foci.last().unwrap());
        add(span.end_ms, scale_percent, hx, hy, "preset", Some(out_easing));
        add(out_end, 100.0, 0.0, 0.0, "linear", None);
    }

    GeneratedKeyframes {
        tracks: vec![
            GeneratedKeyframeTrack {
                property: "scaleX".to_string(),
                default_value: 100.0,
                keyframes: scale_keys.clone(),
            },
            GeneratedKeyframeTrack {
                property: "scaleY".to_string(),
                default_value: 100.0,
                keyframes: scale_keys
                    .iter()
                    .map(|key| GeneratedKeyframe { id: key.id.replace("scaleX", "scaleY"), ..key.clone() })
                    .collect(),
            },
            GeneratedKeyframeTrack {
                property: "x".to_string(),
                default_value: 0.0,
                keyframes: x_keys,
            },
            GeneratedKeyframeTrack {
                property: "y".to_string(),
                default_value: 0.0,
                keyframes: y_keys,
            },
        ],
    }
}

#[cfg(test)]
#[path = "motion/tests.rs"]
mod tests;
