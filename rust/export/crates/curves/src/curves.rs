//! Authoritative cubic Bézier solvers, auto-tangent estimators and tangent alignment.

use serde::{Deserialize, Serialize};

/// Supported parameter interpolation modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InterpolationMode {
    Hold,
    Linear,
    Bezier,
    AutoBezier,
    ContinuousBezier,
    EaseIn,
    EaseOut,
    EaseInOut,
    Preset,
}

impl InterpolationMode {
    pub fn from_str_name(name: &str) -> Self {
        match name {
            "hold" | "step" => Self::Hold,
            "linear" => Self::Linear,
            "bezier" => Self::Bezier,
            "auto-bezier" | "auto" => Self::AutoBezier,
            "continuous-bezier" | "continuous" => Self::ContinuousBezier,
            "ease-in" => Self::EaseIn,
            "ease-out" => Self::EaseOut,
            "ease-in-out" | "ease" => Self::EaseInOut,
            "preset" => Self::Preset,
            _ => Self::Linear,
        }
    }
}

/// Evaluates cubic Bézier progress $y(t)$ for normalized time $x \in [0, 1]$.
///
/// Uses an 8-iteration Newton-Raphson solver followed by a 60-iteration
/// bisection fallback for numerical robustness.
pub fn solve_cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }

    // Direct linear shortcut
    if (x1 - y1).abs() < 1e-7 && (x2 - y2).abs() < 1e-7 {
        return x;
    }

    let mut t = x; // Initial estimate
    for _ in 0..8 {
        let x_err = sample_curve_x(x1, x2, t) - x;
        if x_err.abs() < 1e-7 {
            return sample_curve_y(y1, y2, t);
        }
        let dxdt = sample_curve_derivative_x(x1, x2, t);
        if dxdt.abs() < 1e-6 {
            break;
        }
        t -= x_err / dxdt;
        if !(0.0..=1.0).contains(&t) {
            break;
        }
    }

    // Bisection fallback
    let mut t0 = 0.0;
    let mut t1 = 1.0;
    t = x;
    for _ in 0..60 {
        let x_est = sample_curve_x(x1, x2, t);
        if (x_est - x).abs() < 1e-7 {
            return sample_curve_y(y1, y2, t);
        }
        if x > x_est {
            t0 = t;
        } else {
            t1 = t;
        }
        t = (t0 + t1) * 0.5;
    }

    sample_curve_y(y1, y2, t)
}

#[inline]
fn sample_curve_derivative_y(y1: f64, y2: f64, t: f64) -> f64 {
    3.0 * (1.0 - 3.0 * t) * (1.0 - t) * y1 + 3.0 * (2.0 - 3.0 * t) * t * y2 + 3.0 * t * t
}

/// Derivative dy/dx of the cubic bezier at normalized x.
/// Same two-phase solve as `solve_cubic_bezier`, then dy/dx = y'(t) / x'(t).
/// Endpoints return 0 (one-sided slope is not a finite value there).
pub fn solve_cubic_bezier_derivative(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return 0.0;
    }

    let mut t = x;
    let mut solved = false;
    for _ in 0..8 {
        let x_err = sample_curve_x(x1, x2, t) - x;
        if x_err.abs() < 1e-7 {
            solved = true;
            break;
        }
        let dxdt = sample_curve_derivative_x(x1, x2, t);
        if dxdt.abs() < 1e-6 {
            break;
        }
        t -= x_err / dxdt;
        if !(0.0..=1.0).contains(&t) {
            break;
        }
    }
    if !solved {
        let mut t0 = 0.0;
        let mut t1 = 1.0;
        t = x;
        for _ in 0..60 {
            let x_est = sample_curve_x(x1, x2, t);
            if (x_est - x).abs() < 1e-7 {
                break;
            }
            if x > x_est {
                t0 = t;
            } else {
                t1 = t;
            }
            t = (t0 + t1) * 0.5;
        }
    }

    let dxdt = sample_curve_derivative_x(x1, x2, t);
    if dxdt.abs() < 1e-12 {
        return 0.0;
    }
    sample_curve_derivative_y(y1, y2, t) / dxdt
}

#[inline]
fn sample_curve_x(x1: f64, x2: f64, t: f64) -> f64 {
    let one_minus_t = 1.0 - t;
    3.0 * one_minus_t * one_minus_t * t * x1 + 3.0 * one_minus_t * t * t * x2 + t * t * t
}

#[inline]
fn sample_curve_y(y1: f64, y2: f64, t: f64) -> f64 {
    let one_minus_t = 1.0 - t;
    3.0 * one_minus_t * one_minus_t * t * y1 + 3.0 * one_minus_t * t * t * y2 + t * t * t
}

#[inline]
fn sample_curve_derivative_x(x1: f64, x2: f64, t: f64) -> f64 {
    let one_minus_t = 1.0 - t;
    3.0 * (1.0 - 3.0 * t) * one_minus_t * x1 + 3.0 * (2.0 - 3.0 * t) * t * x2 + 3.0 * t * t
}

/// Computes smooth auto-Bézier tangents for `curr` using Catmull-Rom harmonic slope estimation.
///
/// Returns `(in_handle, out_handle)` NORMALIZED as control points for
/// `solve_cubic_bezier`: dx is a fraction of the adjacent segment's
/// duration (±1/3), dy a fraction of that segment's value delta. FX-1:
/// this previously returned raw millisecond deltas (e.g. dx ≈ 333 for a
/// 1000 ms segment), which the sampler fed straight into the normalized
/// bezier solve — wild overshoot on every auto-bezier segment.
pub fn compute_auto_bezier_handles(
    prev: Option<(f64, f64)>,
    curr: (f64, f64),
    next: Option<(f64, f64)>,
) -> ([f64; 2], [f64; 2]) {
    // dy in value-fraction units of the segment it belongs to.
    let norm_dy = |raw_dy: f64, dv: f64| if dv.abs() > 1e-9 { raw_dy / dv } else { 0.0 };
    match (prev, next) {
        (Some(p), Some(n)) => {
            let dt1 = (curr.0 - p.0).max(1e-6);
            let dt2 = (n.0 - curr.0).max(1e-6);
            let s1 = (curr.1 - p.1) / dt1;
            let s2 = (n.1 - curr.1) / dt2;
            let slope = if s1 * s2 <= 0.0 {
                0.0
            } else {
                2.0 * s1 * s2 / (s1 + s2)
            };
            let in_dx = -1.0 / 3.0;
            let in_dy = norm_dy((-dt1 / 3.0) * slope, curr.1 - p.1);
            let out_dx = 1.0 / 3.0;
            let out_dy = norm_dy((dt2 / 3.0) * slope, n.1 - curr.1);
            ([in_dx, in_dy], [out_dx, out_dy])
        }
        (Some(p), None) => {
            let dt = (curr.0 - p.0).max(1e-6);
            let slope = (curr.1 - p.1) / dt;
            let in_dy = norm_dy((-dt / 3.0) * slope, curr.1 - p.1);
            ([-1.0 / 3.0, in_dy], [0.0, 0.0])
        }
        (None, Some(n)) => {
            let dt = (n.0 - curr.0).max(1e-6);
            let slope = (n.1 - curr.1) / dt;
            let out_dy = norm_dy((dt / 3.0) * slope, n.1 - curr.1);
            ([0.0, 0.0], [1.0 / 3.0, out_dy])
        }
        (None, None) => ([0.0, 0.0], [0.0, 0.0]),
    }
}

/// Aligns incoming and outgoing handles to maintain collinear continuity.
///
/// When `changed_is_out` is true, `in_handle` rotates to be collinear with `out_handle`.
/// When false, `out_handle` rotates to be collinear with `in_handle`.
pub fn align_continuous_bezier_handles(
    in_handle: [f64; 2],
    out_handle: [f64; 2],
    changed_is_out: bool,
) -> ([f64; 2], [f64; 2]) {
    if changed_is_out {
        let out_len = (out_handle[0].powi(2) + out_handle[1].powi(2)).sqrt();
        let in_len = (in_handle[0].powi(2) + in_handle[1].powi(2)).sqrt();
        if out_len < 1e-6 || in_len < 1e-6 {
            return (in_handle, out_handle);
        }
        let scale = in_len / out_len;
        let new_in = [-out_handle[0] * scale, -out_handle[1] * scale];
        (new_in, out_handle)
    } else {
        let in_len = (in_handle[0].powi(2) + in_handle[1].powi(2)).sqrt();
        let out_len = (out_handle[0].powi(2) + out_handle[1].powi(2)).sqrt();
        if in_len < 1e-6 || out_len < 1e-6 {
            return (in_handle, out_handle);
        }
        let scale = out_len / in_len;
        let new_out = [-in_handle[0] * scale, -in_handle[1] * scale];
        (in_handle, new_out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_solve_cubic_bezier_linear() {
        assert!((solve_cubic_bezier(0.0, 0.0, 1.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_solve_cubic_bezier_ease_in_out() {
        let mid = solve_cubic_bezier(0.42, 0.0, 0.58, 1.0, 0.5);
        assert!((mid - 0.5).abs() < 1e-4);
    }

    #[test]
    fn test_auto_bezier_handles_are_normalized() {
        // FX-1: a linear ramp over a 1000 ms segment must yield the
        // normalized ±1/3 control points, NOT raw ms (333.33…).
        let (in_h, out_h) =
            compute_auto_bezier_handles(Some((0.0, 0.0)), (1000.0, 50.0), Some((2000.0, 100.0)));
        assert!((in_h[0] + 1.0 / 3.0).abs() < 1e-9, "in dx: {}", in_h[0]);
        assert!((in_h[1] + 1.0 / 3.0).abs() < 1e-9, "in dy: {}", in_h[1]);
        assert!((out_h[0] - 1.0 / 3.0).abs() < 1e-9, "out dx: {}", out_h[0]);
        assert!((out_h[1] - 1.0 / 3.0).abs() < 1e-9, "out dy: {}", out_h[1]);
        // Single-neighbor arms normalize the same way.
        let (_, out1) = compute_auto_bezier_handles(None, (0.0, 0.0), Some((1000.0, 50.0)));
        assert!((out1[0] - 1.0 / 3.0).abs() < 1e-9 && (out1[1] - 1.0 / 3.0).abs() < 1e-9);
        let (in1, _) = compute_auto_bezier_handles(Some((0.0, 0.0)), (1000.0, 50.0), None);
        assert!((in1[0] + 1.0 / 3.0).abs() < 1e-9 && (in1[1] + 1.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn test_auto_bezier_handles_flat_peak() {
        let prev = Some((0.0, 0.0));
        let curr = (100.0, 50.0);
        let next = Some((200.0, 0.0));
        let (in_h, out_h) = compute_auto_bezier_handles(prev, curr, next);
        assert_eq!(in_h[1], 0.0);
        assert_eq!(out_h[1], 0.0);
    }

    #[test]
    fn test_align_continuous_handles() {
        let in_h = [-10.0, 0.0];
        let out_h = [10.0, 5.0];
        let (new_in, _) = align_continuous_bezier_handles(in_h, out_h, true);
        assert!(new_in[0] < 0.0);
        assert!(new_in[1] < 0.0);
    }
}
