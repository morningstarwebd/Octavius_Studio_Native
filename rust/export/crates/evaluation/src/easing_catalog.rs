//! easing_catalog — canonical easing evaluator (Rust side)
//!
//! This is the ONLY place easing math lives in Rust (hard rule §1.15).
//! Every call site that needs easing goes through `segment_progress()`.
//!
//! Coverage (2026-09-18): the full 36-preset catalog is implemented —
//! linear / polynomial (quad..quint) / sine / expo / circ (in|out|inout) /
//! ease / snappy, plus the Phase-5 physics families (back / overshoot /
//! elastic in|out|inout / bounce / spring) WITH their parameter overrides.
//! (The previous "Phase 1 … safe linear fallback" note was stale: the physics
//! formulas were already present, but `elasticInOut` had no dispatch arm and
//! every `params` override was dropped because the argument was `_params`.)
//!
//! Catalog vs evaluator-only ids: `easing-catalog.ts` lists 36 pickable
//! presets, but `curve-evaluator.ts` dispatches `circ`/`elastic` by direction,
//! so `circIn`, `circInOut` and `elasticInOut` are evaluatable without being
//! catalog entries. `is_known_preset_id` accepts all 39; the parity grid in
//! `octavius-core` covers all 39.
//!
//! Must stay byte-identical to the TS evaluators in:
//!   apps/editor-ui/src/features/editor/curves/curve-evaluator.ts   (authority)
//!   apps/editor-ui/src/features/editor/curves/easing-catalog.ts    (preset list)
//!   apps/editor-ui/src/features/editor/engine/keyframe-engine.ts
//!
//! `octavius-core::keyframes::evaluate_preset_progress` mirrors this table for
//! the native state boundary; a dev-only parity test in octavius-core locks the
//! two implementations together so they cannot drift.

use ner_protocol::snapshot::Keyframe;
use std::collections::HashMap;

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

/// Resolve one preset parameter with the TS `resolveParam` rule: a
/// non-finite override falls back to the declared default.
fn resolve_param(params: Option<&HashMap<String, f64>>, key: &str, default: f64) -> f64 {
    params
        .and_then(|p| p.get(key))
        .copied()
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

/// Evaluate one easing preset at local time `u ∈ [0,1]`.
///
/// Public so the editor-side mirror (`octavius-core::keyframes`) and any future
/// consumer can delegate instead of growing a fourth copy of the math
/// (hard rule §1.15: easing math lives in exactly one Rust place).
pub fn evaluate_preset(preset_id: &str, params: Option<&HashMap<String, f64>>, u: f64) -> f64 {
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

        // circ (TS curve-evaluator.ts circIn/circOut/circInOut)
        "circIn" => 1.0 - (1.0 - t * t).sqrt(),
        "circOut" => (1.0 - (t - 1.0).powi(2)).sqrt(),
        "circInOut" => {
            if t < 0.5 {
                (1.0 - (1.0 - (2.0 * t).powi(2)).sqrt()) / 2.0
            } else {
                ((1.0 - (-2.0 * t + 2.0).powi(2)).sqrt() + 1.0) / 2.0
            }
        }

        // ease + snappy
        "ease" => cubic_bezier(t, 0.25, 0.1, 0.25, 1.0),
        "easeIn" => cubic_bezier(t, 0.42, 0.0, 1.0, 1.0),
        "easeOut" => cubic_bezier(t, 0.0, 0.0, 0.58, 1.0),
        "easeInOut" => cubic_bezier(t, 0.42, 0.0, 0.58, 1.0),
        "snappy" => cubic_bezier(t, 0.22, 1.0, 0.36, 1.0),

        // physics — mirror of curve-evaluator.ts, INCLUDING param overrides.
        // Defaults are the TS `resolveParam` defaults (back/overshoot `amount`,
        // elastic `amplitude`/`frequency`/`damping`, spring
        // `stiffness`/`damping` mapped onto the elastic envelope).
        "backIn" => back_in(t, resolve_param(params, "amount", 1.70158)),
        "backOut" => back_out(t, resolve_param(params, "amount", 1.70158)),
        "backInOut" => back_in_out(t, resolve_param(params, "amount", 1.70158)),
        "overshoot" => back_out(t, resolve_param(params, "amount", 1.2)),
        "elastic" | "elasticOut" => elastic_out(
            t,
            elastic_amp(params),
            elastic_freq(params),
            elastic_damp(params),
        ),
        "elasticIn" => elastic_in(
            t,
            elastic_amp(params),
            elastic_freq(params),
            elastic_damp(params),
        ),
        "elasticInOut" => elastic_in_out(
            t,
            elastic_amp(params),
            elastic_freq(params),
            elastic_damp(params),
        ),
        "bounceIn" => bounce_in(t),
        "bounceOut" => bounce_out(t),
        "bounceInOut" => bounce_in_out(t),
        "spring" => {
            // TS: freq = clamp(stiffness/70, 0.5, 8); damping = clamp(damping/6, 0.2, 6).
            let stiffness = resolve_param(params, "stiffness", 170.0);
            let damping = resolve_param(params, "damping", 12.0);
            let freq = (stiffness / 70.0).clamp(0.5, 8.0);
            let damp = (damping / 6.0).clamp(0.2, 6.0);
            elastic_out(t, 1.0, freq, damp)
        }
        _ => t,
    }
}

/// Elastic envelope parameters shared by `elastic*` and `spring`.
fn elastic_amp(params: Option<&HashMap<String, f64>>) -> f64 {
    resolve_param(params, "amplitude", 1.0)
}
fn elastic_freq(params: Option<&HashMap<String, f64>>) -> f64 {
    resolve_param(params, "frequency", 2.5)
}
fn elastic_damp(params: Option<&HashMap<String, f64>>) -> f64 {
    resolve_param(params, "damping", 2.0)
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
///
/// NOTE — this set is deliberately **wider** than `EASING_PRESETS` in
/// `curves/easing-catalog.ts` (36 pickable entries). `curve-evaluator.ts`
/// dispatches `circ` and `elastic` by *direction*, so `circIn`, `circInOut` and
/// `elasticInOut` are evaluatable even though the catalog never exposes them as
/// pickable presets (it ships `circOut` only, and `elastic`/`elasticOut`/
/// `elasticIn` but not the in-out variant). Recognising them here means a
/// document authored elsewhere — or a future catalog addition — evaluates
/// correctly instead of silently degrading to linear. The count is 36 catalog
/// ids + 3 direction-only ids = 39.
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
            | "circIn"
            | "circOut"
            | "circInOut"
            | "elasticInOut"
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

    // -----------------------------------------------------------------------
    // §6 easing gaps closed 2026-09-18: circ in/inout, elasticInOut, params.
    // -----------------------------------------------------------------------

    /// Every preset id the catalog declares must produce a curve that is NOT
    /// the identity — i.e. no preset silently falls through to `_ => t`.
    ///
    /// This is the lock for the bug that motivated the fix: `elasticInOut` had
    /// an implementation but no dispatch arm, so it returned `t` and looked
    /// plausible in a UI that only rendered the endpoints.
    ///
    /// NOTE: the check must NOT be "value differs from 0.5 at u=0.5". Many
    /// presets are symmetric and land on exactly 0.5 at the midpoint by design
    /// (`quadInOut`, `cubicInOut`, `sineInOut`, `expoInOut`, `circInOut`,
    /// `bounceInOut`, `ease`, `easeInOut`, `snappy`, `elasticInOut`). The only
    /// valid signal is distance from the identity function over the domain.
    #[test]
    fn every_known_preset_id_is_actually_dispatchable() {
        const IDS: &[&str] = &[
            "linear",
            "quadIn",
            "quadOut",
            "quadInOut",
            "cubicIn",
            "cubicOut",
            "cubicInOut",
            "quartIn",
            "quartOut",
            "quartInOut",
            "quintIn",
            "quintOut",
            "quintInOut",
            "sineIn",
            "sineOut",
            "sineInOut",
            "expoIn",
            "expoOut",
            "expoInOut",
            "circIn",
            "circOut",
            "circInOut",
            "ease",
            "easeIn",
            "easeOut",
            "easeInOut",
            "snappy",
            "elastic",
            "elasticIn",
            "elasticOut",
            "elasticInOut",
            "backIn",
            "backOut",
            "backInOut",
            "bounceIn",
            "bounceOut",
            "bounceInOut",
            "overshoot",
            "spring",
        ];
        for id in IDS {
            assert!(is_known_preset_id(id), "{id} must be a known preset id");

            // Distance from identity over a dense interior grid.
            let deviation = (1..100)
                .map(|i| {
                    let u = i as f64 / 100.0;
                    (evaluate_preset(id, None, u) - u).abs()
                })
                .fold(0.0_f64, f64::max);

            if *id == "linear" {
                assert!(
                    deviation < 1e-12,
                    "linear must be the identity, deviation={deviation}"
                );
            } else {
                assert!(
                    deviation > 1e-3,
                    "{id} tracks the identity (max deviation {deviation}) — missing dispatch arm?"
                );
            }
        }
    }

    /// `circIn` / `circInOut` are the newly added circ directions and must match
    /// the TS formulas in `curves/curve-evaluator.ts`.
    #[test]
    fn circ_family_matches_ts_formulas() {
        // circIn(u) = 1 - sqrt(1 - u^2)
        assert!(
            (evaluate_preset("circIn", None, 0.5) - (1.0 - (1.0 - 0.25f64).sqrt())).abs() < 1e-12
        );
        // circOut(u) = sqrt(1 - (u-1)^2)
        assert!((evaluate_preset("circOut", None, 0.5) - (0.75f64).sqrt()).abs() < 1e-12);
        // circInOut: (1 - sqrt(1 - (2u)^2)) / 2 below the midpoint
        let expected = (1.0 - (1.0 - (2.0 * 0.25f64).powi(2)).sqrt()) / 2.0;
        assert!((evaluate_preset("circInOut", None, 0.25) - expected).abs() < 1e-12);
        // circIn is slow-start (below linear), circOut is fast-start (above).
        assert!(evaluate_preset("circIn", None, 0.25) < 0.25);
        assert!(evaluate_preset("circOut", None, 0.25) > 0.25);
        // Monotonic across the whole domain.
        let mut prev = 0.0;
        for i in 1..100 {
            let y = evaluate_preset("circInOut", None, i as f64 / 100.0);
            assert!(y >= prev - 1e-12, "circInOut must be monotonic");
            prev = y;
        }
    }

    /// `elasticInOut` must be a real elastic curve: it overshoots and mirrors
    /// around the midpoint (`elasticIn(t) = 1 - elasticOut(1-t)`).
    #[test]
    fn elastic_in_out_is_symmetric_and_overshoots() {
        let mid = evaluate_preset("elasticInOut", None, 0.5);
        assert!(
            (mid - 0.5).abs() < 1e-9,
            "elasticInOut(0.5) should be 0.5, got {mid}"
        );
        // Symmetry: f(t) + f(1-t) == 1 for the in/out pair.
        for i in 1..50 {
            let t = i as f64 / 100.0;
            let a = evaluate_preset("elasticInOut", None, t);
            let b = evaluate_preset("elasticInOut", None, 1.0 - t);
            assert!((a + b - 1.0).abs() < 1e-9, "asymmetric at t={t}: {a} + {b}");
        }
        // Overshoot: elasticInOut exceeds 1 somewhere before settling.
        let overshoots =
            (1..200).any(|i| evaluate_preset("elasticInOut", None, i as f64 / 200.0) > 1.0);
        assert!(overshoots, "elasticInOut should overshoot 1.0");
    }

    /// Param overrides must actually change the curve (they were previously
    /// dropped entirely because the argument was `_params`).
    #[test]
    fn param_overrides_change_the_curve() {
        let mut strong: HashMap<String, f64> = HashMap::new();
        strong.insert("amount".into(), 4.0);
        let default_back = evaluate_preset("backOut", None, 0.25);
        let strong_back = evaluate_preset("backOut", Some(&strong), 0.25);
        assert!(
            (default_back - strong_back).abs() > 1e-6,
            "back amount override ignored: {default_back} vs {strong_back}"
        );

        let mut slow: HashMap<String, f64> = HashMap::new();
        slow.insert("frequency".into(), 1.0);
        let default_el = evaluate_preset("elasticOut", None, 0.3);
        let slow_el = evaluate_preset("elasticOut", Some(&slow), 0.3);
        assert!(
            (default_el - slow_el).abs() > 1e-6,
            "elastic frequency override ignored"
        );

        let mut stiff: HashMap<String, f64> = HashMap::new();
        stiff.insert("stiffness".into(), 600.0);
        let default_sp = evaluate_preset("spring", None, 0.3);
        let stiff_sp = evaluate_preset("spring", Some(&stiff), 0.3);
        assert!(
            (default_sp - stiff_sp).abs() > 1e-6,
            "spring stiffness override ignored"
        );
    }

    /// A non-finite override falls back to the declared default (TS
    /// `isFiniteNumber` guard) instead of poisoning the curve with NaN.
    #[test]
    fn non_finite_param_falls_back_to_default() {
        let mut bad: HashMap<String, f64> = HashMap::new();
        bad.insert("amount".into(), f64::NAN);
        let with_nan = evaluate_preset("backOut", Some(&bad), 0.25);
        let default = evaluate_preset("backOut", None, 0.25);
        assert!(with_nan.is_finite(), "NaN override leaked into the curve");
        assert_eq!(with_nan, default);
    }

    /// Spring defaults must match the TS mapping
    /// (freq = clamp(stiffness/70, .5, 8), damp = clamp(damping/6, .2, 6)).
    #[test]
    fn spring_defaults_match_ts_mapping() {
        let spring = evaluate_preset("spring", None, 0.4);
        let explicit = elastic_out(
            0.4,
            1.0,
            (170.0f64 / 70.0).clamp(0.5, 8.0),
            (12.0f64 / 6.0).clamp(0.2, 6.0),
        );
        assert!((spring - explicit).abs() < 1e-12);
    }

    /// Every preset must be endpoint-exact: 0 at u<=0 and 1 at u>=1.
    #[test]
    fn all_presets_are_endpoint_exact() {
        const IDS: &[&str] = &[
            "circIn",
            "circOut",
            "circInOut",
            "elasticIn",
            "elasticOut",
            "elasticInOut",
            "backIn",
            "backOut",
            "backInOut",
            "bounceIn",
            "bounceOut",
            "bounceInOut",
            "overshoot",
            "spring",
            "snappy",
            "expoInOut",
        ];
        for id in IDS {
            assert_eq!(evaluate_preset(id, None, 0.0), 0.0, "{id} at 0");
            assert_eq!(evaluate_preset(id, None, 1.0), 1.0, "{id} at 1");
            assert_eq!(evaluate_preset(id, None, -1.0), 0.0, "{id} below 0");
            assert_eq!(evaluate_preset(id, None, 2.0), 1.0, "{id} above 1");
        }
    }

    /// Unknown ids stay linear (ledger H.7: `unknown → linear`).
    #[test]
    fn unknown_preset_is_linear() {
        assert!((evaluate_preset("nope", None, 0.25) - 0.25).abs() < 1e-12);
        assert!(!is_known_preset_id("nope"));
    }
}
