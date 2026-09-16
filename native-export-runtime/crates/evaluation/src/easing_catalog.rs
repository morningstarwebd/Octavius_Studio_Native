//! easing_catalog — canonical easing evaluator (Rust side)
//!
//! This is the ONLY place easing math lives in Rust (hard rule §1.15).
//! Every call site that needs easing goes through `segment_progress()`.
//!
//! Phase 1 boundary: non-physics families (linear/polynomial/sine/expo/circ/
//! ease/snappy) are implemented. Physics families (back/overshoot/elastic/
//! bounce/spring) are interface + param contract + safe linear fallback —
//! precise formulas are finalized in Phase 5 with golden reference curves
//! and TS↔Rust parity.
//!
//! Must stay byte-identical to the TS evaluators in:
//!   video-editor/src/features/editor/engine/keyframe-engine.ts
//!   video-editor/src/features/editor/curves/curve-evaluator.ts
//!   video-editor/src/features/editor/render/shared/preview-evaluation.ts

use ner_protocol::snapshot::Keyframe;

// ─── Cubic bezier (Newton-Raphson, 8 iter — mirrors TS) ─────────────────────

fn cubic_bezier(t: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> f64 {
    let cx = 3.0 * p1x;
    let bx = 3.0 * (p2x - p1x) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * p1y;
    let by = 3.0 * (p2y - p1y) - cy;
    let ay = 1.0 - cy - by;

    let sample_curve_x = |tt: f64| ((ax * tt + bx) * tt + cx) * tt;
    let sample_derivative_x = |tt: f64| (3.0 * ax * tt + 2.0 * bx) * tt + cx;

    let mut t2 = t;
    for _ in 0..8 {
        let x2 = sample_curve_x(t2) - t;
        if x2.abs() < 1e-6 {
            break;
        }
        let d2 = sample_derivative_x(t2);
        if d2.abs() < 1e-12 {
            break;
        }
        t2 -= x2 / d2;
    }
    ((ay * t2 + by) * t2 + cy) * t2
}

// ─── Preset dispatch (Phase 1: non-physics only) ────────────────────────────

fn evaluate_preset(
    preset_id: &str,
    _params: Option<&std::collections::HashMap<String, f64>>,
    u: f64,
) -> f64 {
    let t = u.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }

    match preset_id {
        "linear" => t,

        // polynomial
        "quadIn" => t.powi(2),
        "quadOut" => 1.0 - (1.0 - t).powi(2),
        "quadInOut" => {
            if t < 0.5 {
                2.0 * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
            }
        }
        "cubicIn" => t.powi(3),
        "cubicOut" => 1.0 - (1.0 - t).powi(3),
        "cubicInOut" => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        "quartIn" => t.powi(4),
        "quartOut" => 1.0 - (1.0 - t).powi(4),
        "quartInOut" => {
            if t < 0.5 {
                8.0 * t * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(4) / 2.0
            }
        }
        "quintIn" => t.powi(5),
        "quintOut" => 1.0 - (1.0 - t).powi(5),
        "quintInOut" => {
            if t < 0.5 {
                16.0 * t * t * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(5) / 2.0
            }
        }

        // sine
        "sineIn" => 1.0 - (t * std::f64::consts::PI / 2.0).cos(),
        "sineOut" => (t * std::f64::consts::PI / 2.0).sin(),
        "sineInOut" => -((std::f64::consts::PI * t).cos() - 1.0) / 2.0,

        // expo
        "expoIn" => {
            if t == 0.0 {
                0.0
            } else {
                2_f64.powf(10.0 * t - 10.0)
            }
        }
        "expoOut" => {
            if t == 1.0 {
                1.0
            } else {
                1.0 - 2_f64.powf(-10.0 * t)
            }
        }
        "expoInOut" => {
            if t == 0.0 {
                0.0
            } else if t == 1.0 {
                1.0
            } else if t < 0.5 {
                2_f64.powf(20.0 * t - 10.0) / 2.0
            } else {
                (2.0 - 2_f64.powf(-20.0 * t + 10.0)) / 2.0
            }
        }

        // circ
        "circOut" => (1.0 - (t - 1.0).powi(2)).sqrt(),

        // ease + snappy
        "ease" => cubic_bezier(t, 0.25, 0.1, 0.25, 1.0),
        "easeIn" => cubic_bezier(t, 0.42, 0.0, 1.0, 1.0),
        "easeOut" => cubic_bezier(t, 0.0, 0.0, 0.58, 1.0),
        "easeInOut" => cubic_bezier(t, 0.42, 0.0, 0.58, 1.0),
        "snappy" => cubic_bezier(t, 0.22, 1.0, 0.36, 1.0),

        // physics — Phase 5 finalized (mirror of curve-evaluator.ts / keyframe-engine.ts)
        "backIn" => back_in(t, 1.70158),
        "backOut" => back_out(t, 1.70158),
        "backInOut" => back_in_out(t, 1.70158),
        "overshoot" => back_out(t, 1.2),
        "elastic" | "elasticOut" => elastic_out(t, 1.0, 2.5, 2.0),
        "elasticIn" => elastic_in(t, 1.0, 2.5, 2.0),
        "bounceIn" => bounce_in(t),
        "bounceOut" => bounce_out(t),
        "bounceInOut" => bounce_in_out(t),
        "spring" => elastic_out(t, 1.0, 170.0 / 70.0, 12.0 / 6.0),
        _ => t,
    }
}

fn back_in(t: f64, s: f64) -> f64 {
    t * t * ((s + 1.0) * t - s)
}
fn back_out(t: f64, s: f64) -> f64 {
    let tt = t - 1.0;
    tt * tt * ((s + 1.0) * tt + s) + 1.0
}
fn back_in_out(t: f64, s: f64) -> f64 {
    let s1 = s * 1.525;
    if t < 0.5 {
        let tt = t * 2.0;
        (tt * tt * ((s1 + 1.0) * tt - s1)) / 2.0
    } else {
        let tt = t * 2.0 - 2.0;
        (tt * tt * ((s1 + 1.0) * tt + s1) + 2.0) / 2.0
    }
}
fn elastic_out(t: f64, amp: f64, freq: f64, damp: f64) -> f64 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let a = amp.max(0.1);
    let f = freq.clamp(0.5, 8.0);
    let d = damp.clamp(0.2, 10.0);
    let p = 0.3 * (2.0 / f);
    let s = p / 4.0;
    let decay = (-d * t * 1.2).exp();
    let base =
        a * 2_f64.powf(-10.0 * t) * (((t - s) * (2.0 * std::f64::consts::PI)) / p).sin() + 1.0;
    decay * base + (1.0 - decay) * t
}
fn elastic_in(t: f64, amp: f64, freq: f64, damp: f64) -> f64 {
    1.0 - elastic_out(1.0 - t, amp, freq, damp)
}
fn elastic_in_out(t: f64, amp: f64, freq: f64, damp: f64) -> f64 {
    if t < 0.5 {
        elastic_in(t * 2.0, amp, freq, damp) / 2.0
    } else {
        elastic_out(t * 2.0 - 1.0, amp, freq, damp) / 2.0 + 0.5
    }
}
fn bounce_out(t: f64) -> f64 {
    let n1 = 7.5625;
    let d1 = 2.75;
    let mut tt = t;
    if tt < 1.0 / d1 {
        n1 * tt * tt
    } else if tt < 2.0 / d1 {
        tt -= 1.5 / d1;
        n1 * tt * tt + 0.75
    } else if tt < 2.5 / d1 {
        tt -= 2.25 / d1;
        n1 * tt * tt + 0.9375
    } else {
        tt -= 2.625 / d1;
        n1 * tt * tt + 0.984375
    }
}
fn bounce_in(t: f64) -> f64 {
    1.0 - bounce_out(1.0 - t)
}
fn bounce_in_out(t: f64) -> f64 {
    if t < 0.5 {
        bounce_in(t * 2.0) / 2.0
    } else {
        bounce_out(t * 2.0 - 1.0) / 2.0 + 0.5
    }
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

fn outgoing_mode(kf: &Keyframe) -> String {
    kf.outgoing_interpolation
        .clone()
        .unwrap_or_else(|| kf.interpolation.clone())
}

// ─── Public: segment progress ────────────────────────────────────────────────

/// Eased progress of segment a→b at local time u ∈ [0,1].
/// For "hold"/"step" the caller holds at a.value — this returns 0 as a
/// sentinel. All easing call sites must go through here (hard rule §1.15).
pub fn segment_progress(a: &Keyframe, b: &Keyframe, u: f64) -> f64 {
    let mode = outgoing_mode(a);
    match mode.as_str() {
        "hold" | "step" => 0.0,
        "bezier" => {
            let out = a.out_handle.unwrap_or([0.42, 0.0]);
            let inp = b.in_handle.unwrap_or([0.58, 1.0]);
            cubic_bezier(u, out[0], out[1], inp[0], inp[1])
        }
        "preset" => {
            let pid = a.preset_id.as_deref().unwrap_or("linear");
            evaluate_preset(pid, a.preset_params.as_ref(), u)
        }
        "ease-in" => cubic_bezier(u, 0.42, 0.0, 1.0, 1.0),
        "ease-out" => cubic_bezier(u, 0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => cubic_bezier(u, 0.42, 0.0, 0.58, 1.0),
        "ease" => cubic_bezier(u, 0.25, 0.1, 0.25, 1.0),
        "linear" => u,
        _ => u,
    }
}

/// Snapshot Keyframe variant of segment_progress (used by clip_eval).
/// Works with ner_snapshot::Keyframe which has the same fields post-conversion.
pub fn segment_progress_snapshot(
    a: &ner_snapshot::Keyframe,
    b: &ner_snapshot::Keyframe,
    u: f64,
) -> f64 {
    match a.interpolation.as_str() {
        "hold" | "step" => 0.0,
        "bezier" => {
            let out = a.out_handle.unwrap_or([0.42, 0.0]);
            let inp = b.in_handle.unwrap_or([0.58, 1.0]);
            cubic_bezier(u, out[0], out[1], inp[0], inp[1])
        }
        "preset" => {
            let pid = a.preset_id.as_deref().unwrap_or("linear");
            evaluate_preset(pid, a.preset_params.as_ref(), u)
        }
        "ease-in" => cubic_bezier(u, 0.42, 0.0, 1.0, 1.0),
        "ease-out" => cubic_bezier(u, 0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => cubic_bezier(u, 0.42, 0.0, 0.58, 1.0),
        "ease" => cubic_bezier(u, 0.25, 0.1, 0.25, 1.0),
        "linear" => u,
        _ => u,
    }
}

/// Whether a preset id is known (used by validation for warnings).
pub fn is_known_preset_id(id: &str) -> bool {
    matches!(
        id,
        "linear"
            | "quadIn"
            | "quadOut"
            | "quadInOut"
            | "cubicIn"
            | "cubicOut"
            | "cubicInOut"
            | "quartIn"
            | "quartOut"
            | "quartInOut"
            | "quintIn"
            | "quintOut"
            | "quintInOut"
            | "sineIn"
            | "sineOut"
            | "sineInOut"
            | "expoIn"
            | "expoOut"
            | "expoInOut"
            | "circOut"
            | "ease"
            | "easeIn"
            | "easeOut"
            | "easeInOut"
            | "snappy"
            | "elastic"
            | "elasticIn"
            | "elasticOut"
            | "backIn"
            | "backOut"
            | "backInOut"
            | "bounceIn"
            | "bounceOut"
            | "bounceInOut"
            | "overshoot"
            | "spring"
    )
}

// ─── Legacy apply_easing shim (kept for transition_eval call sites) ─────────

/// Transition easing (string enum) — separate from keyframe segment easing.
/// Kept for transition_eval.rs; keyframe paths must use `segment_progress`.
///
/// This is the SAME mapping as `transition_eval::apply_easing` (an intentional
/// duplicate that previously drifted). It must stay in lockstep with
/// `engine/transition-overlap.ts:67-82` — the frozen TS polynomial set, NOT
/// CSS cubic-bezier:
/// ```ts
/// case "ease-in":          return raw * raw;
/// case "ease-out":         return 1 - (1 - raw) * (1 - raw);
/// case "ease-in-out":      return 3*raw*raw - 2*raw*raw*raw;
/// case "ease-in-out-cubic":return raw < 0.5 ? 4*raw*raw*raw
///                                           : 1 - Math.pow(-2*raw + 2, 3) / 2;
/// default:                 return raw;
/// ```
/// (`spring` from `render/transition-engine.ts:38-39`.)
pub fn apply_transition_easing(t: f64, easing: &str) -> f64 {
    match easing {
        "linear" => t,
        "ease-in" => t * t,
        "ease-out" => 1.0 - (1.0 - t) * (1.0 - t),
        "ease-in-out" => 3.0 * t * t - 2.0 * t * t * t,
        "ease-in-out-cubic" => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
            }
        }
        "spring" => 1.0 - (t * std::f64::consts::PI * 2.5).cos() * (-t * 4.0).exp(),
        _ => t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kf_with(interp: &str) -> Keyframe {
        Keyframe {
            interpolation: interp.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn preset_endpoints() {
        for id in &[
            "linear",
            "quadIn",
            "quadOut",
            "cubicInOut",
            "sineInOut",
            "expoInOut",
            "circOut",
            "easeInOut",
            "snappy",
        ] {
            let a = {
                let mut k = kf_with("preset");
                k.preset_id = Some(id.to_string());
                k
            };
            let b = kf_with("linear");
            assert!(
                (segment_progress(&a, &b, 0.0) - 0.0).abs() < 1e-9,
                "preset {id} at 0"
            );
            assert!(
                (segment_progress(&a, &b, 1.0) - 1.0).abs() < 1e-9,
                "preset {id} at 1"
            );
        }
    }

    #[test]
    fn bezier_uses_both_handles() {
        let mut a = kf_with("bezier");
        a.out_handle = Some([0.2, 0.8]);
        let mut b = kf_with("linear");
        b.in_handle = Some([0.9, 0.1]);
        let y = segment_progress(&a, &b, 0.5);
        assert!(y.is_finite(), "bezier y must be finite, got {y}");
        assert!(y > 0.0 && y < 1.0, "bezier y in (0,1), got {y}");
    }

    #[test]
    fn hold_returns_zero_sentinel() {
        let a = kf_with("hold");
        let b = kf_with("linear");
        assert_eq!(segment_progress(&a, &b, 0.5), 0.0);
    }

    #[test]
    fn unknown_interpolation_is_linear() {
        let a = kf_with("nonsense");
        let b = kf_with("linear");
        assert!((segment_progress(&a, &b, 0.37) - 0.37).abs() < 1e-9);
    }
}
