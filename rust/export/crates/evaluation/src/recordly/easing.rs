//! Easing catalog for zoom/camera animation.
//!
//! Mirror of `recordly/easing.ts`. The `recordly` curve is
//! `cubic-bezier(0.16, 1, 0.3, 1)`; the Newton + bisection solver below is the
//! same 8 + 10 iteration scheme the TypeScript uses, so both engines land on
//! the same `t` for a given progress.

use super::types::ZoomEasing;

pub fn clamp01(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
    value.clamp(min, max)
}

fn sample_cubic_bezier(a1: f64, a2: f64, t: f64) -> f64 {
    let one_minus_t = 1.0 - t;
    3.0 * a1 * one_minus_t * one_minus_t * t + 3.0 * a2 * one_minus_t * t * t + t * t * t
}

fn sample_cubic_bezier_derivative(a1: f64, a2: f64, t: f64) -> f64 {
    let one_minus_t = 1.0 - t;
    3.0 * a1 * one_minus_t * one_minus_t
        + 6.0 * (a2 - a1) * one_minus_t * t
        + 3.0 * (1.0 - a2) * t * t
}

/// Solve `x(t)` for the requested progress, then return `y(t)`.
pub fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    let target_x = clamp01(t);
    let mut solved_t = target_x;

    for _ in 0..8 {
        let current_x = sample_cubic_bezier(x1, x2, solved_t) - target_x;
        let derivative = sample_cubic_bezier_derivative(x1, x2, solved_t);
        if current_x.abs() < 1e-6 || derivative.abs() < 1e-6 {
            break;
        }
        solved_t -= current_x / derivative;
    }

    let mut lower = 0.0;
    let mut upper = 1.0;
    solved_t = clamp01(solved_t);
    for _ in 0..10 {
        let current_x = sample_cubic_bezier(x1, x2, solved_t);
        if (current_x - target_x).abs() < 1e-6 {
            break;
        }
        if current_x < target_x {
            lower = solved_t;
        } else {
            upper = solved_t;
        }
        solved_t = (lower + upper) / 2.0;
    }

    sample_cubic_bezier(y1, y2, solved_t)
}

pub fn ease_out_zoom(t: f64) -> f64 {
    cubic_bezier(0.16, 1.0, 0.3, 1.0, t)
}

pub fn ease_out_expo(t: f64) -> f64 {
    let clamped = clamp01(t);
    if clamped == 1.0 {
        1.0
    } else {
        1.0 - (-7.0 * clamped).exp2()
    }
}

pub fn ease_in_out_cubic(t: f64) -> f64 {
    let x = clamp01(t);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

pub fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - clamp01(t)).powi(3)
}

pub fn smooth_step(t: f64) -> f64 {
    let x = clamp01(t);
    x * x * (3.0 - 2.0 * x)
}

pub fn apply_zoom_easing(easing: ZoomEasing, t: f64) -> f64 {
    let x = clamp01(t);
    match easing {
        ZoomEasing::Linear => x,
        ZoomEasing::Smooth => smooth_step(x),
        ZoomEasing::Snappy => ease_out_cubic(x),
        ZoomEasing::Glide => ease_in_out_cubic(x),
        ZoomEasing::Recordly => ease_out_zoom(x),
    }
}
