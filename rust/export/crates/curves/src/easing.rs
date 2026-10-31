//! Canonical easing catalog and preset evaluation.

use std::collections::HashMap;

use crate::curves::solve_cubic_bezier;

/// Evaluates progress $u \in [0, 1]$ under a named easing preset.
pub fn evaluate_preset(preset_id: &str, params: Option<&HashMap<String, f64>>, u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    match preset_id {
        "linear" => u,
        "hold" | "step" => 0.0,
        "ease" => solve_cubic_bezier(0.25, 0.1, 0.25, 1.0, u),
        "easeIn" | "ease-in" => solve_cubic_bezier(0.42, 0.0, 1.0, 1.0, u),
        "easeOut" | "ease-out" => solve_cubic_bezier(0.0, 0.0, 0.58, 1.0, u),
        "easeInOut" | "ease-in-out" => solve_cubic_bezier(0.42, 0.0, 0.58, 1.0, u),
        "snappy" => solve_cubic_bezier(0.2, 0.0, 0.0, 1.0, u),

        // Quad
        "quadIn" | "easeInQuad" => u * u,
        "quadOut" | "easeOutQuad" => 1.0 - (1.0 - u) * (1.0 - u),
        "quadInOut" | "easeInOutQuad" => {
            if u < 0.5 {
                2.0 * u * u
            } else {
                1.0 - (-2.0 * u + 2.0).powi(2) / 2.0
            }
        }

        // Cubic
        "cubicIn" | "easeInCubic" => u * u * u,
        "cubicOut" | "easeOutCubic" => 1.0 - (1.0 - u).powi(3),
        "cubicInOut" | "easeInOutCubic" => {
            if u < 0.5 {
                4.0 * u * u * u
            } else {
                1.0 - (-2.0 * u + 2.0).powi(3) / 2.0
            }
        }

        // Quart
        "quartIn" | "easeInQuart" => u.powi(4),
        "quartOut" | "easeOutQuart" => 1.0 - (1.0 - u).powi(4),
        "quartInOut" | "easeInOutQuart" => {
            if u < 0.5 {
                8.0 * u.powi(4)
            } else {
                1.0 - (-2.0 * u + 2.0).powi(4) / 2.0
            }
        }

        // Quint
        "quintIn" | "easeInQuint" => u.powi(5),
        "quintOut" | "easeOutQuint" => 1.0 - (1.0 - u).powi(5),
        "quintInOut" | "easeInOutQuint" => {
            if u < 0.5 {
                16.0 * u.powi(5)
            } else {
                1.0 - (-2.0 * u + 2.0).powi(5) / 2.0
            }
        }

        // Sine
        "sineIn" | "easeInSine" => 1.0 - ((u * std::f64::consts::PI) / 2.0).cos(),
        "sineOut" | "easeOutSine" => ((u * std::f64::consts::PI) / 2.0).sin(),
        "sineInOut" | "easeInOutSine" => -(((u * std::f64::consts::PI).cos() - 1.0) / 2.0),

        // Expo
        "expoIn" | "easeInExpo" => {
            if u == 0.0 {
                0.0
            } else {
                2.0_f64.powf(10.0 * u - 10.0)
            }
        }
        "expoOut" | "easeOutExpo" => {
            if u == 1.0 {
                1.0
            } else {
                1.0 - 2.0_f64.powf(-10.0 * u)
            }
        }
        "expoInOut" | "easeInOutExpo" => {
            if u == 0.0 {
                0.0
            } else if u == 1.0 {
                1.0
            } else if u < 0.5 {
                2.0_f64.powf(20.0 * u - 10.0) / 2.0
            } else {
                (2.0 - 2.0_f64.powf(-20.0 * u + 10.0)) / 2.0
            }
        }

        // Circ
        "circIn" | "easeInCirc" => 1.0 - (1.0 - u * u).max(0.0).sqrt(),
        "circOut" | "easeOutCirc" => (1.0 - (u - 1.0).powi(2)).max(0.0).sqrt(),
        "circInOut" | "easeInOutCirc" => {
            if u < 0.5 {
                (1.0 - (1.0 - (2.0 * u).powi(2)).max(0.0).sqrt()) / 2.0
            } else {
                ((1.0 - (-2.0 * u + 2.0).powi(2)).max(0.0).sqrt() + 1.0) / 2.0
            }
        }

        // Back
        "backIn" | "easeInBack" => {
            let s = params.and_then(|p| p.get("overshoot")).copied().unwrap_or(1.70158);
            let c3 = s + 1.0;
            c3 * u * u * u - s * u * u
        }
        "backOut" | "easeOutBack" => {
            let s = params.and_then(|p| p.get("overshoot")).copied().unwrap_or(1.70158);
            let c3 = s + 1.0;
            1.0 + c3 * (u - 1.0).powi(3) + s * (u - 1.0).powi(2)
        }
        "backInOut" | "easeInOutBack" => {
            let s = params.and_then(|p| p.get("overshoot")).copied().unwrap_or(1.70158);
            let c2 = s * 1.525;
            if u < 0.5 {
                ((2.0 * u).powi(2) * ((c2 + 1.0) * 2.0 * u - c2)) / 2.0
            } else {
                ((2.0 * u - 2.0).powi(2) * ((c2 + 1.0) * (u * 2.0 - 2.0) + c2) + 2.0) / 2.0
            }
        }

        // Bounce
        "bounceOut" | "easeOutBounce" => evaluate_bounce_out(u),
        "bounceIn" | "easeInBounce" => 1.0 - evaluate_bounce_out(1.0 - u),
        "bounceInOut" | "easeInOutBounce" => {
            if u < 0.5 {
                (1.0 - evaluate_bounce_out(1.0 - 2.0 * u)) / 2.0
            } else {
                (1.0 + evaluate_bounce_out(2.0 * u - 1.0)) / 2.0
            }
        }

        // Elastic
        "elasticOut" | "easeOutElastic" => {
            if u == 0.0 {
                0.0
            } else if u == 1.0 {
                1.0
            } else {
                let c4 = (2.0 * std::f64::consts::PI) / 3.0;
                2.0_f64.powf(-10.0 * u) * ((u * 10.0 - 0.75) * c4).sin() + 1.0
            }
        }

        _ => u,
    }
}

fn evaluate_bounce_out(mut x: f64) -> f64 {
    let n1 = 7.5625;
    let d1 = 2.75;
    if x < 1.0 / d1 {
        n1 * x * x
    } else if x < 2.0 / d1 {
        x -= 1.5 / d1;
        n1 * x * x + 0.75
    } else if x < 2.5 / d1 {
        x -= 2.25 / d1;
        n1 * x * x + 0.9375
    } else {
        x -= 2.625 / d1;
        n1 * x * x + 0.984375
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_presets_endpoints() {
        let presets = [
            "linear", "ease", "ease-in", "ease-out", "ease-in-out",
            "easeInQuad", "easeOutQuad", "easeInOutQuad",
            "easeInCubic", "easeOutCubic", "easeInOutCubic",
            "easeInSine", "easeOutSine", "easeInOutSine",
            "easeInExpo", "easeOutExpo", "easeInOutExpo",
            "easeInCirc", "easeOutCirc", "easeInOutCirc",
            "easeInBack", "easeOutBack", "easeInOutBack",
            "easeInBounce", "easeOutBounce", "easeInOutBounce",
            "easeOutElastic",
        ];
        for p in presets {
            let start = evaluate_preset(p, None, 0.0);
            let end = evaluate_preset(p, None, 1.0);
            assert!(start.abs() < 1e-4, "{p} start={start}");
            assert!((end - 1.0).abs() < 1e-4, "{p} end={end}");
        }
    }
}
