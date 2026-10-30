//! Cursor sampling and visual state.
//!
//! Mirror of `recordly/cursor.ts`. Telemetry is a sparse list of
//! `{ timeMs, cx, cy, interactionType, cursorType }` samples; evaluation is
//! pure, so preview and export sample the same array with the same rules.

use super::easing::{clamp, clamp01};
use super::frame::{ClickEffectState, RecordlyCursorFrame};
use super::settings::CursorSettings;
use super::spring::clamp_delta_ms;
use super::types::{
    ClickEffectStyle, CursorInteraction, CursorType, TelemetryPoint, ZoomFocus, CURSOR_BASE_HEIGHT,
    CURSOR_REFERENCE_VIEWPORT_WIDTH,
};

const CURSOR_SWAY_MAX_ROTATION: f64 = std::f64::consts::PI / 18.0;
const CURSOR_SWAY_SPEED_REFERENCE: f64 = 1400.0;
const CURSOR_SWAY_VERTICAL_WEIGHT: f64 = 0.65;
const CURSOR_SWAY_INTENSITY_SCALE: f64 = 3.0;

/// `wrapTime` — folds a time past the end back into the telemetry loop.
fn wrap_time(samples: &[TelemetryPoint], time_ms: f64) -> f64 {
    if samples.len() < 2 {
        return time_ms;
    }
    let start = samples[0].time_ms;
    let end = samples[samples.len() - 1].time_ms;
    let span = end - start;
    if span <= 0.0 {
        return time_ms;
    }
    if time_ms < start {
        return start;
    }
    if time_ms <= end {
        return time_ms;
    }
    start + ((time_ms - start) % span)
}

/// `interpolateCursorPosition` — linear sample of the telemetry at `time_ms`.
pub fn interpolate_cursor_position(
    samples: &[TelemetryPoint],
    time_ms: f64,
    loop_: bool,
) -> Option<ZoomFocus> {
    if samples.is_empty() {
        return None;
    }
    let t = if loop_ {
        wrap_time(samples, time_ms)
    } else {
        time_ms
    };

    let first = &samples[0];
    if t <= first.time_ms {
        return Some(ZoomFocus {
            cx: first.cx,
            cy: first.cy,
        });
    }
    let last = &samples[samples.len() - 1];
    if t >= last.time_ms {
        return Some(ZoomFocus {
            cx: last.cx,
            cy: last.cy,
        });
    }

    let mut lo = 0usize;
    let mut hi = samples.len() - 1;
    while lo < hi.saturating_sub(1) {
        let mid = (lo + hi) / 2;
        if samples[mid].time_ms <= t {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    let a = &samples[lo];
    let b = &samples[hi];
    let span = b.time_ms - a.time_ms;
    if span <= 0.0 {
        return Some(ZoomFocus { cx: a.cx, cy: a.cy });
    }
    let progress = (t - a.time_ms) / span;
    Some(ZoomFocus {
        cx: a.cx + (b.cx - a.cx) * progress,
        cy: a.cy + (b.cy - a.cy) * progress,
    })
}

/// `getCursorViewportScale` — artwork scales with the canvas, floored at
/// `minimum_scale` (the TS default is 0).
pub fn get_cursor_viewport_scale(viewport_width: f64, minimum_scale: f64) -> f64 {
    let scaled = viewport_width.max(0.0) / CURSOR_REFERENCE_VIEWPORT_WIDTH;
    scaled.max(minimum_scale)
}

/// `computeCursorSwayRotation` — motion-derived tilt, in radians.
pub fn compute_cursor_sway_rotation(dx: f64, dy: f64, delta_ms: f64, sway: f64) -> f64 {
    if sway <= 0.0 {
        return 0.0;
    }
    let distance = dx.hypot(dy);
    if !distance.is_finite() || distance < 0.01 {
        return 0.0;
    }
    let speed = distance / (clamp_delta_ms(delta_ms) / 1000.0);
    let speed_factor = clamp(speed / CURSOR_SWAY_SPEED_REFERENCE, 0.0, 1.0);
    if speed_factor <= 0.0 {
        return 0.0;
    }
    let directional_bias = clamp(
        (dx + dy * CURSOR_SWAY_VERTICAL_WEIGHT) / distance,
        -1.0,
        1.0,
    );
    directional_bias * speed_factor * CURSOR_SWAY_MAX_ROTATION * sway * CURSOR_SWAY_INTENSITY_SCALE
}

fn is_click(interaction: Option<CursorInteraction>) -> bool {
    matches!(
        interaction,
        Some(
            CursorInteraction::Click
                | CursorInteraction::DoubleClick
                | CursorInteraction::RightClick
                | CursorInteraction::MiddleClick
        )
    )
}

/// `latestClick` — the most recent click sample at or before `time_ms`.
pub fn latest_click(samples: &[TelemetryPoint], time_ms: f64) -> Option<TelemetryPoint> {
    samples
        .iter()
        .rev()
        .find(|sample| sample.time_ms <= time_ms && is_click(sample.interaction))
        .cloned()
}

/// `latestCursorType` — the shape held at `time_ms`; clicks do not set it.
pub fn latest_cursor_type(samples: &[TelemetryPoint], time_ms: f64) -> CursorType {
    for sample in samples.iter().rev() {
        if sample.time_ms > time_ms {
            continue;
        }
        if is_click(sample.interaction) {
            continue;
        }
        if let Some(cursor_type) = sample.cursor_type {
            return cursor_type;
        }
    }
    CursorType::Arrow
}

/// `CursorVisualState` — bounce and click-effect clocks for one timestamp.
#[derive(Clone, Debug)]
pub struct CursorVisualState {
    pub cursor_type: CursorType,
    pub click_sample: Option<TelemetryPoint>,
    pub click_bounce_progress: f64,
    pub click_progress: f64,
}

/// `getCursorVisualState`. The effect lags the bounce by half its duration.
pub fn get_cursor_visual_state(
    samples: &[TelemetryPoint],
    time_ms: f64,
    click_bounce_duration: f64,
    click_effect_duration_ms: f64,
) -> CursorVisualState {
    let click = latest_click(samples, time_ms);
    let age_ms = match &click {
        Some(sample) => (time_ms - sample.time_ms).max(0.0),
        None => f64::INFINITY,
    };
    let effect_delay_ms = click_bounce_duration * 0.5;
    let effect_age_ms = age_ms - effect_delay_ms;

    let bounce_progress = match &click {
        Some(_) if age_ms <= click_bounce_duration => 1.0 - age_ms / click_bounce_duration.max(1.0),
        _ => 0.0,
    };
    let effect_progress = match &click {
        Some(_) if effect_age_ms >= 0.0 && effect_age_ms <= click_effect_duration_ms => {
            1.0 - effect_age_ms / click_effect_duration_ms.max(1.0)
        }
        _ => 0.0,
    };

    CursorVisualState {
        cursor_type: latest_cursor_type(samples, time_ms),
        click_sample: click,
        click_bounce_progress: clamp01(bounce_progress),
        click_progress: clamp01(effect_progress),
    }
}

/// `cursorBounceScale` — the click squash, clamped so the cursor never vanishes.
pub fn cursor_bounce_scale(bounce_progress: f64, click_bounce: f64) -> f64 {
    (1.0 - (bounce_progress * std::f64::consts::PI).sin() * (0.08 * click_bounce)).max(0.72)
}

/// `cursorStyleSizeMultiplier` — measured asset-normalisation factors. These
/// are facts about how tall each platform's artwork sits inside its canvas, not
/// copied artwork; the clean-room shapes use the same sizing.
pub fn cursor_style_size_multiplier(style: &str) -> f64 {
    match style {
        "macos" => (851.0 / 958.0) / (386.0 / 746.0),
        "windows11" => 32.0 / 19.0625,
        _ => 1.0,
    }
}

/// `ClickEffectMetrics` — radii / alphas for one click-effect frame.
#[derive(Clone, Copy, Debug)]
pub struct ClickEffectMetrics {
    pub kind: ClickEffectStyle,
    pub reveal: f64,
    pub alpha: f64,
    pub base_radius: f64,
    pub stroke_width: f64,
    /// Ripple only.
    pub ripple_radius: f64,
    pub ripple_alpha: f64,
    pub ripple_stroke_width: f64,
    /// Spotlight / echo.
    pub outer_radius: f64,
    pub inner_radius: f64,
    pub dot_radius: f64,
}

/// `clickEffectMetrics` — `progress` runs 1 → 0 across the effect window.
pub fn click_effect_metrics(
    kind: ClickEffectStyle,
    cursor_size: f64,
    progress: f64,
    effect_scale: f64,
    effect_opacity: f64,
) -> ClickEffectMetrics {
    let p = clamp01(progress);
    let reveal = 1.0 - p;
    let alpha = p * effect_opacity;
    let base_radius = (cursor_size * 0.55 * effect_scale).max(12.0);
    let stroke_width = (cursor_size * 0.08).max(2.0);

    let eased = 1.0 - p.powi(3);
    let fade = p.powi(3);
    let ripple_radius = (eased * cursor_size * 1.95 * effect_scale).max(0.5);
    let ripple_alpha = clamp(fade * 0.6 * effect_opacity, 0.0, 1.0);
    let ripple_stroke_width = (2.0 * fade).max(1.0);

    let outer_radius = base_radius + reveal * cursor_size * 1.22 * effect_scale;
    let inner_radius = (base_radius * 0.58).max(outer_radius * 0.62);
    let dot_radius = (base_radius * 0.18).max(3.0);

    ClickEffectMetrics {
        kind,
        reveal,
        alpha,
        base_radius,
        stroke_width,
        ripple_radius,
        ripple_alpha,
        ripple_stroke_width,
        outer_radius,
        inner_radius,
        dot_radius,
    }
}

/// The schema/evaluation colour fallback, `DEFAULT_CURSOR_CLICK_EFFECT_COLOR`.
pub fn default_click_effect_color() -> &'static str {
    "#2563EB"
}

/// `normalizeClickEffectColor` — trims, expands `#RGB`, upper-cases.
/// Returns `fallback` when the value is not a 3/6 digit hex colour.
pub fn normalize_click_effect_color(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    let Some(digits) = trimmed.strip_prefix('#') else {
        return fallback.to_string();
    };
    let all_hex = digits.chars().all(|c| c.is_ascii_hexdigit());
    let expanded = match digits.len() {
        3 if all_hex => {
            let chars: Vec<char> = digits.chars().collect();
            format!(
                "#{}{}{}{}{}{}",
                chars[0], chars[0], chars[1], chars[1], chars[2], chars[2]
            )
        }
        6 if all_hex => trimmed.to_string(),
        _ => return fallback.to_string(),
    };
    expanded.to_uppercase()
}

/// `evaluateCursor` — the whole cursor visual at a source timestamp.
/// `viewport_width` sizes the artwork, `canvas_width` converts the normalised
/// telemetry delta into pixels for the sway calculation.
pub fn evaluate_cursor(
    settings: &CursorSettings,
    time_ms: f64,
    viewport_width: f64,
    canvas_width: f64,
) -> Option<RecordlyCursorFrame> {
    if !settings.enabled {
        return None;
    }
    let point = interpolate_cursor_position(&settings.telemetry, time_ms, settings.loop_)?;

    let visual = get_cursor_visual_state(
        &settings.telemetry,
        time_ms,
        settings.click_bounce_duration,
        settings.click_effect_duration_ms,
    );
    let viewport_scale = get_cursor_viewport_scale(viewport_width, 0.0);
    let base_height = (settings.size * CURSOR_BASE_HEIGHT * viewport_scale).max(8.0);
    let bounce = cursor_bounce_scale(visual.click_bounce_progress, settings.click_bounce);
    let draw_height = base_height * cursor_style_size_multiplier(&settings.style) * bounce;

    // Sway comes from the local telemetry delta so it is seek-stable.
    let step_ms = 1000.0 / 60.0;
    let before =
        interpolate_cursor_position(&settings.telemetry, time_ms - step_ms, settings.loop_);
    let rotation = match before {
        Some(previous) => compute_cursor_sway_rotation(
            (point.cx - previous.cx) * canvas_width,
            (point.cy - previous.cy) * canvas_width,
            step_ms,
            settings.sway,
        ),
        None => 0.0,
    };

    let click_effect =
        if settings.click_effect == ClickEffectStyle::None || visual.click_progress <= 0.0 {
            None
        } else {
            Some(ClickEffectState {
                kind: settings.click_effect,
                progress: visual.click_progress,
                color: normalize_click_effect_color(
                    &settings.click_effect_color,
                    default_click_effect_color(),
                ),
                scale: settings.click_effect_scale,
                opacity: settings.click_effect_opacity,
            })
        };

    // The shape is the same lookup the preview's cursor overlay does at draw
    // time (`getCursorShape(style, cursorType)`), so the hotspot the frame
    // carries and the artwork a renderer picks from `cursor_style` cannot
    // disagree.
    let shape = super::cursor_shapes::get_cursor_shape(&settings.style, visual.cursor_type);

    Some(RecordlyCursorFrame {
        visible: true,
        cx: point.cx,
        cy: point.cy,
        scale: draw_height,
        rotation,
        cursor_type: visual.cursor_type,
        hotspot: shape.hotspot,
        cursor_style: settings.style.clone(),
        click_effect,
    })
}
