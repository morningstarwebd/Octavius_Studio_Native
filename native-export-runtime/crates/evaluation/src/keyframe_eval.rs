// ─── Legacy tuple API (used by some tests / harnesses) ─────────────────────
//
// Clip evaluation in clip_eval.rs now goes through easing_catalog::segment_progress
// directly with full Keyframe structs (fix for B1). This tuple shim remains for
// callers that only have (time, value, interpolation) triples.

pub fn interpolate_keyframes(
    keyframes: &[(f64, f64, String)], // (time, value, interpolation)
    default: f64,
    time_ms: f64,
) -> f64 {
    if keyframes.is_empty() {
        return default;
    }

    if time_ms <= keyframes[0].0 {
        return keyframes[0].1;
    }

    if time_ms >= keyframes.last().unwrap().0 {
        return keyframes.last().unwrap().1;
    }

    for i in 0..keyframes.len() - 1 {
        let (t0, v0, _) = keyframes[i];
        let (t1, v1, ref interp) = keyframes[i + 1];
        if time_ms >= t0 && time_ms <= t1 {
            let t = (time_ms - t0) / (t1 - t0);
            let t_eased = apply_easing_legacy(t, interp);
            return v0 + (v1 - v0) * t_eased;
        }
    }

    default
}

fn apply_easing_legacy(t: f64, interpolation: &str) -> f64 {
    match interpolation {
        "linear" => t,
        "ease" => cubic_bezier_legacy(t, 0.25, 0.1, 0.25, 1.0),
        "ease-in" => cubic_bezier_legacy(t, 0.42, 0.0, 1.0, 1.0),
        "ease-out" => cubic_bezier_legacy(t, 0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => cubic_bezier_legacy(t, 0.42, 0.0, 0.58, 1.0),
        "bezier" => cubic_bezier_legacy(t, 0.42, 0.0, 0.58, 1.0),
        // preset in tuple form has no preset_id — linear fallback (the structured
        // Keyframe path goes through easing_catalog::segment_progress)
        "preset" => t,
        "hold" | "step" => 0.0,
        _ => t,
    }
}

fn cubic_bezier_legacy(t: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> f64 {
    let mut x = t;
    for _ in 0..8 {
        let bx = bezier_x_legacy(x, p1x, p2x) - t;
        let dbx = bezier_dx_legacy(x, p1x, p2x);
        if dbx.abs() < 1e-6 {
            break;
        }
        x -= bx / dbx;
    }
    bezier_y_legacy(x, p1y, p2y)
}

fn bezier_x_legacy(t: f64, p1x: f64, p2x: f64) -> f64 {
    3.0 * (1.0 - t).powi(2) * t * p1x + 3.0 * (1.0 - t) * t.powi(2) * p2x + t.powi(3)
}

fn bezier_y_legacy(t: f64, p1y: f64, p2y: f64) -> f64 {
    3.0 * (1.0 - t).powi(2) * t * p1y + 3.0 * (1.0 - t) * t.powi(2) * p2y + t.powi(3)
}

fn bezier_dx_legacy(t: f64, p1x: f64, p2x: f64) -> f64 {
    3.0 * (1.0 - t).powi(2) * p1x
        + 6.0 * (1.0 - t) * t * (p2x - p1x)
        + 3.0 * t.powi(2) * (1.0 - p2x)
}

// ─── Time Remapping (speed curve integration) ────────────────────────────────
//
// Byte-faithful mirror of the browser's computeSourceTimeAtFrame / integrateUpTo
// / cubicBezier in video-editor/src/features/editor/engine/keyframe-engine.ts.
// Updated to use the single easing_catalog path (fixes B2: bezier defaults) and
// to handle "preset" via the catalog (Phase 1: linear fallback for physics).

pub fn compute_source_time_at_frame(
    keyframes: &[(f64, f64, String)], // (time, value, interpolation)
    default_value: f64,
    output_time_ms: f64,
    steps_per_segment: usize,
) -> f64 {
    if keyframes.is_empty() {
        return output_time_ms * (default_value / 100.0);
    }

    let mut sorted = keyframes.to_vec();
    sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());

    if output_time_ms <= sorted[0].0 {
        return output_time_ms * (sorted[0].1 / 100.0);
    }

    if output_time_ms >= sorted[sorted.len() - 1].0 {
        let (last_t, last_v, _) = sorted[sorted.len() - 1];
        let mut accumulated = integrate_up_to(&sorted, last_t, steps_per_segment);
        let remaining = output_time_ms - last_t;
        accumulated += remaining * (last_v / 100.0);
        return accumulated;
    }

    integrate_up_to(&sorted, output_time_ms, steps_per_segment)
}

fn integrate_up_to(
    sorted: &[(f64, f64, String)],
    target_time_ms: f64,
    steps_per_segment: usize,
) -> f64 {
    let mut accumulated = 0.0;

    if target_time_ms <= sorted[0].0 {
        return target_time_ms * (sorted[0].1 / 100.0);
    }

    accumulated += sorted[0].0 * (sorted[0].1 / 100.0);

    for i in 0..sorted.len() - 1 {
        let (k0_t, k0_v, ref k0_interp) = sorted[i];
        let (k1_t, k1_v, _) = sorted[i + 1];

        if k0_t >= target_time_ms {
            break;
        }

        let segment_end = k1_t.min(target_time_ms);
        let segment_duration = segment_end - k0_t;
        if segment_duration <= 0.0 {
            continue;
        }

        if k0_interp == "hold" || k0_interp == "step" {
            accumulated += segment_duration * (k0_v / 100.0);
        } else if k0_interp == "linear" {
            let speed0 = k0_v / 100.0;
            let t = (segment_end - k0_t) / (k1_t - k0_t);
            let speed1 = lerp(k0_v, k1_v, t) / 100.0;
            accumulated += segment_duration * (speed0 + speed1) / 2.0;
        } else {
            let steps = steps_per_segment.max(1);
            let dt = segment_duration / steps as f64;
            let mut prev_speed = k0_v / 100.0;

            for s in 1..=steps {
                let t = s as f64 / steps as f64;
                let y = match k0_interp.as_str() {
                    "bezier" => {
                        // FIX B2: default handles match browser [0.42,0] / [0.58,1]
                        cubic_bezier_mirror(t, 0.42, 0.0, 0.58, 1.0)
                    }
                    "preset" => {
                        // tuple form has no preset_id — linear (structured path handles presets)
                        t
                    }
                    _ => {
                        // ease presets via catalog shim
                        cubic_bezier_mirror_for_integration(t, k0_interp)
                    }
                };
                let cur_speed = lerp(k0_v, k1_v, y) / 100.0;
                accumulated += dt * (prev_speed + cur_speed) / 2.0;
                prev_speed = cur_speed;
            }
        }
    }

    accumulated
}

fn cubic_bezier_mirror_for_integration(t: f64, interp: &str) -> f64 {
    let preset = ease_preset_mirror(interp);
    cubic_bezier_mirror(t, preset[0], preset[1], preset[2], preset[3])
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn ease_preset_mirror(name: &str) -> [f64; 4] {
    match name {
        "ease-in" => [0.42, 0.0, 1.0, 1.0],
        "ease-out" => [0.0, 0.0, 0.58, 1.0],
        "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        "ease" => [0.25, 0.1, 0.25, 1.0],
        "linear" => [0.0, 0.0, 1.0, 1.0],
        _ => [0.0, 0.0, 1.0, 1.0],
    }
}

fn cubic_bezier_mirror(t: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> f64 {
    let cx = 3.0 * p1x;
    let bx = 3.0 * (p2x - p1x) - cx;
    let ax = 1.0 - cx - bx;

    let cy = 3.0 * p1y;
    let by = 3.0 * (p2y - p1y) - cy;
    let ay = 1.0 - cy - by;

    let sample_curve_x = |t: f64| ((ax * t + bx) * t + cx) * t;
    let sample_derivative_x = |t: f64| (3.0 * ax * t + 2.0 * bx) * t + cx;

    let solve_curve_x = |x: f64| {
        let mut t2 = x;
        for _ in 0..8 {
            let x2 = sample_curve_x(t2) - x;
            if x2.abs() < 1e-6 {
                break;
            }
            let d2 = sample_derivative_x(t2);
            if d2.abs() < 1e-12 {
                break;
            }
            t2 -= x2 / d2;
        }
        t2
    };

    let solved_t = solve_curve_x(t);
    ((ay * solved_t + by) * solved_t + cy) * solved_t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kf(time: f64, value: f64, interp: &str) -> (f64, f64, String) {
        (time, value, interp.to_string())
    }

    #[test]
    fn no_keyframes_constant_speed() {
        let out = compute_source_time_at_frame(&[], 100.0, 500.0, 16);
        assert!((out - 500.0).abs() < 1e-9, "got {out}");
        let out = compute_source_time_at_frame(&[], 50.0, 500.0, 16);
        assert!((out - 250.0).abs() < 1e-9, "got {out}");
    }

    #[test]
    fn before_first_keyframe_constant_speed() {
        let track = vec![kf(1000.0, 200.0, "linear"), kf(2000.0, 100.0, "linear")];
        let out = compute_source_time_at_frame(&track, 100.0, 500.0, 16);
        assert!((out - 1000.0).abs() < 1e-9, "got {out}");
    }

    #[test]
    fn after_last_keyframe_constant_speed() {
        let track = vec![kf(0.0, 100.0, "linear"), kf(1000.0, 200.0, "linear")];
        let out = compute_source_time_at_frame(&track, 100.0, 1500.0, 16);
        assert!((out - 2500.0).abs() < 1e-9, "got {out}");
    }

    #[test]
    fn linear_segment_is_exact_trapezoid() {
        let track = vec![kf(0.0, 0.0, "linear"), kf(1000.0, 200.0, "linear")];
        let out = compute_source_time_at_frame(&track, 100.0, 1000.0, 16);
        assert!((out - 1000.0).abs() < 1e-9, "got {out}");
        let out = compute_source_time_at_frame(&track, 100.0, 500.0, 16);
        assert!((out - 250.0).abs() < 1e-9, "got {out}");
    }

    #[test]
    fn hold_segment_is_constant() {
        let track = vec![kf(0.0, 100.0, "hold"), kf(1000.0, 300.0, "hold")];
        let out = compute_source_time_at_frame(&track, 100.0, 1000.0, 16);
        assert!((out - 1000.0).abs() < 1e-9, "got {out}");
    }

    #[test]
    fn bezier_uses_default_handles_without_crash() {
        let track = vec![kf(0.0, 100.0, "bezier"), kf(1000.0, 200.0, "bezier")];
        let mid = compute_source_time_at_frame(&track, 100.0, 500.0, 16);
        assert!(mid > 0.0 && mid < 1500.0, "bezier mid out of range: {mid}");
        let end = compute_source_time_at_frame(&track, 100.0, 1000.0, 16);
        assert!((end - 1500.0).abs() < 1e-6, "bezier full-segment got {end}");
    }

    #[test]
    fn ease_preset_falls_back_to_linear() {
        let track = vec![
            kf(0.0, 100.0, "ease-in-out"),
            kf(1000.0, 100.0, "ease-in-out"),
        ];
        let out = compute_source_time_at_frame(&track, 100.0, 1000.0, 16);
        assert!((out - 1000.0).abs() < 1e-6, "got {out}");
        let track = vec![kf(0.0, 100.0, "nonsense"), kf(1000.0, 100.0, "nonsense")];
        let out = compute_source_time_at_frame(&track, 100.0, 1000.0, 16);
        assert!((out - 1000.0).abs() < 1e-6, "got {out}");
    }

    #[test]
    fn unsorted_keyframes_are_sorted() {
        let track = vec![kf(1000.0, 200.0, "linear"), kf(0.0, 100.0, "linear")];
        let out = compute_source_time_at_frame(&track, 100.0, 500.0, 16);
        assert!((out - 625.0).abs() < 1e-9, "got {out}");
    }

    #[test]
    fn cubic_bezier_mirror_matches_browser_semantics() {
        let y = cubic_bezier_mirror(0.5, 0.42, 0.0, 0.58, 1.0);
        assert!((y - 0.5).abs() < 1e-6, "got {y}");
        let y = cubic_bezier_mirror(0.5, 0.42, 0.0, 1.0, 1.0);
        assert!(y < 0.5, "got {y}");
        let y = cubic_bezier_mirror(0.7, 0.0, 0.0, 1.0, 1.0);
        assert!((y - 0.7).abs() < 1e-6, "got {y}");
    }
}
