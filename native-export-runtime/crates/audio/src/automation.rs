//! automation.rs — Audio keyframe automation evaluation (contract §2, §4).
//!
//! Mirrors the editor's outgoing-segment interpolation semantics
//! (video-editor/src/features/editor/engine/keyframe-engine.ts) and the
//! AutomationLane semantics of audio/automation/resolve-automation.ts:
//!   - segment A→B uses A's OUTGOING interpolation
//!     (`outgoing_interpolation` falls back to `interpolation`)
//!   - "hold" = zero-order hold, "linear" = lerp,
//!     "ease-in"/"ease-out"/"ease-in-out" = CSS-style cubic bezier presets,
//!     "bezier" = the keyframe's outHandle.
//!
//! Values are UI-domain (dB, Hz, ms, %); each DSP stage converts per the
//! contract's parameter-domain table. Times are clip-local milliseconds.

use ner_protocol::snapshot::{ExportKeyframeTrack, Keyframe};

/// Resolved parameter stream for one (effect, param): static value + optional
/// keyframe track. `value_at(t)` is the single read API used by every stage.
#[derive(Debug, Clone, Default)]
pub struct ParamAutomation {
    pub static_value: f64,
    pub keyframes: Vec<Keyframe>,
}

impl ParamAutomation {
    pub fn constant(v: f64) -> Self {
        Self {
            static_value: v,
            keyframes: Vec::new(),
        }
    }

    /// Build from an optional snapshot track; falls back to `static_value`.
    pub fn from_track(track: Option<&ExportKeyframeTrack>, static_value: f64) -> Self {
        match track {
            None => Self::constant(static_value),
            Some(t) if t.keyframes.is_empty() => Self::constant(static_value),
            Some(t) => {
                let mut kfs = t.keyframes.clone();
                kfs.sort_by(|a, b| {
                    a.time
                        .partial_cmp(&b.time)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                Self {
                    static_value,
                    keyframes: kfs,
                }
            }
        }
    }

    pub fn is_animated(&self) -> bool {
        !self.keyframes.is_empty()
    }

    /// UI-domain value at clip-local `t_ms`.
    pub fn value_at(&self, t_ms: f64) -> f64 {
        let kfs = &self.keyframes;
        if kfs.is_empty() {
            return self.static_value;
        }
        if t_ms <= kfs[0].time {
            return kfs[0].value;
        }
        let last = &kfs[kfs.len() - 1];
        if t_ms >= last.time {
            return last.value;
        }
        for i in 0..kfs.len() - 1 {
            let a = &kfs[i];
            let b = &kfs[i + 1];
            if t_ms >= a.time && t_ms <= b.time {
                let span = (b.time - a.time).max(1e-9);
                let u = (t_ms - a.time) / span;
                return interp_segment(a, b, u);
            }
        }
        last.value
    }
}

fn outgoing_interp(kf: &Keyframe) -> String {
    kf.outgoing_interpolation
        .clone()
        .unwrap_or_else(|| kf.interpolation.clone())
        .to_lowercase()
}

fn interp_segment(a: &Keyframe, b: &Keyframe, u: f64) -> f64 {
    let mode = outgoing_interp(a);
    match mode.as_str() {
        "hold" | "step" => a.value,
        "bezier" => {
            // FIX B3: use b.in_handle for P2 (was incorrectly reflecting a.out_handle)
            let out_h = a.out_handle.unwrap_or([0.42, 0.0]);
            let in_h = b.in_handle.unwrap_or([0.58, 1.0]);
            a.value + (b.value - a.value) * cubic_bezier_y(u, out_h[0], out_h[1], in_h[0], in_h[1])
        }
        "preset" => {
            // Delegate to a local preset evaluator (mirrors TS curve-evaluator / easing_catalog)
            // Phase 1: non-physics via cubic_bezier_y / polynomial; physics → linear
            let pid = a.preset_id.as_deref().unwrap_or("linear");
            let y = evaluate_preset_local(pid, a.preset_params.as_ref(), u);
            a.value + (b.value - a.value) * y
        }
        "ease-in" => a.value + (b.value - a.value) * cubic_bezier_y(u, 0.42, 0.0, 1.0, 1.0),
        "ease-out" => a.value + (b.value - a.value) * cubic_bezier_y(u, 0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => a.value + (b.value - a.value) * cubic_bezier_y(u, 0.42, 0.0, 0.58, 1.0),
        "ease" => a.value + (b.value - a.value) * cubic_bezier_y(u, 0.25, 0.1, 0.25, 1.0),
        _ => a.value + (b.value - a.value) * u,
    }
}

fn evaluate_preset_local(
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
        "sineIn" => 1.0 - (t * std::f64::consts::PI / 2.0).cos(),
        "sineOut" => (t * std::f64::consts::PI / 2.0).sin(),
        "sineInOut" => -((std::f64::consts::PI * t).cos() - 1.0) / 2.0,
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
        "circOut" => (1.0 - (t - 1.0).powi(2)).sqrt(),
        "ease" => cubic_bezier_y(t, 0.25, 0.1, 0.25, 1.0),
        "easeIn" => cubic_bezier_y(t, 0.42, 0.0, 1.0, 1.0),
        "easeOut" => cubic_bezier_y(t, 0.0, 0.0, 0.58, 1.0),
        "easeInOut" => cubic_bezier_y(t, 0.42, 0.0, 0.58, 1.0),
        "snappy" => cubic_bezier_y(t, 0.22, 1.0, 0.36, 1.0),
        "backIn" => {
            let s = 1.70158;
            t * t * ((s + 1.0) * t - s)
        }
        "backOut" => {
            let s = 1.70158;
            let tt = t - 1.0;
            tt * tt * ((s + 1.0) * tt + s) + 1.0
        }
        "backInOut" => {
            let s = 1.70158 * 1.525;
            if t < 0.5 {
                let tt = t * 2.0;
                (tt * tt * ((s + 1.0) * tt - s)) / 2.0
            } else {
                let tt = t * 2.0 - 2.0;
                (tt * tt * ((s + 1.0) * tt + s) + 2.0) / 2.0
            }
        }
        "overshoot" => {
            let s = 1.2;
            let tt = t - 1.0;
            tt * tt * ((s + 1.0) * tt + s) + 1.0
        }
        "elastic" | "elasticOut" => {
            if t <= 0.0 {
                0.0
            } else if t >= 1.0 {
                1.0
            } else {
                let p = 0.3 * (2.0 / 2.5);
                let s = p / 4.0;
                let decay = (-2.0 * t * 1.2).exp();
                let base = 1.0
                    * 2_f64.powf(-10.0 * t)
                    * (((t - s) * (2.0 * std::f64::consts::PI)) / p).sin()
                    + 1.0;
                decay * base + (1.0 - decay) * t
            }
        }
        "elasticIn" => {
            let tt = 1.0 - t;
            let v = if tt <= 0.0 {
                0.0
            } else if tt >= 1.0 {
                1.0
            } else {
                let p = 0.3 * (2.0 / 2.5);
                let s = p / 4.0;
                let decay = (-2.0 * tt * 1.2).exp();
                let base = 1.0
                    * 2_f64.powf(-10.0 * tt)
                    * (((tt - s) * (2.0 * std::f64::consts::PI)) / p).sin()
                    + 1.0;
                decay * base + (1.0 - decay) * tt
            };
            1.0 - v
        }
        "bounceOut" => {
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
        "bounceIn" => {
            let n1 = 7.5625;
            let d1 = 2.75;
            let bo = |mut tt: f64| -> f64 {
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
            };
            1.0 - bo(1.0 - t)
        }
        "bounceInOut" => {
            let n1 = 7.5625;
            let d1 = 2.75;
            let bo = |mut tt: f64| -> f64 {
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
            };
            let bi = |tt: f64| -> f64 { 1.0 - bo(1.0 - tt) };
            if t < 0.5 {
                bi(t * 2.0) / 2.0
            } else {
                bo(t * 2.0 - 1.0) / 2.0 + 0.5
            }
        }
        "spring" => {
            let p = 0.3 * (2.0 / (170.0 / 70.0));
            let s = p / 4.0;
            let decay = (-(12.0 / 6.0) * t * 1.2).exp();
            if t <= 0.0 {
                0.0
            } else if t >= 1.0 {
                1.0
            } else {
                let base = 2_f64.powf(-10.0 * t)
                    * (((t - s) * (2.0 * std::f64::consts::PI)) / p).sin()
                    + 1.0;
                decay * base + (1.0 - decay) * t
            }
        }
        "linear" => t,
        _ => t,
    }
}

fn cubic_bezier_y(t: f64, p1x: f64, p1y: f64, p2x: f64, p2y: f64) -> f64 {
    // Newton-Raphson on x(t), then evaluate y(t) — mirror of keyframe_eval.rs.
    let cx = 3.0 * p1x;
    let bx = 3.0 * (p2x - p1x) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * p1y;
    let by = 3.0 * (p2y - p1y) - cy;
    let ay = 1.0 - cy - by;
    let mut ts = t;
    for _ in 0..8 {
        let x = ((ax * ts + bx) * ts + cx) * ts - t;
        let d = (3.0 * ax * ts + 2.0 * bx) * ts + cx;
        if x.abs() < 1e-6 || d.abs() < 1e-12 {
            break;
        }
        ts -= x / d;
    }
    ((ay * ts + by) * ts + cy) * ts
}

/// All automation tracks for one effect instance, keyed by param name.
#[derive(Debug, Clone, Default)]
pub struct EffectAutomation {
    pub params: std::collections::HashMap<String, ParamAutomation>,
}

impl EffectAutomation {
    /// Collect `effect.{effectId}.{param}` tracks for this effect instance.
    /// Numeric static params are merged in as constants so every stage can
    /// read ANY param through `value()` — animated or static (the `__`
    /// measurement params injected by the host land here too).
    pub fn collect(
        keyframes_by_clip: Option<
            &std::collections::HashMap<
                String,
                std::collections::HashMap<String, ExportKeyframeTrack>,
            >,
        >,
        clip_id: &str,
        effect_id: &str,
        static_params: &std::collections::HashMap<String, serde_json::Value>,
    ) -> Self {
        let mut params = std::collections::HashMap::new();
        // Static numeric + boolean values first (constants). Booleans become
        // 0.0/1.0 so `bool()` can read them.
        for (k, v) in static_params {
            if let Some(n) = v.as_f64() {
                params.insert(k.clone(), ParamAutomation::constant(n));
            } else if let Some(b) = v.as_bool() {
                params.insert(
                    k.clone(),
                    ParamAutomation::constant(if b { 1.0 } else { 0.0 }),
                );
            }
        }
        // Keyframed tracks override constants.
        if let Some(by_clip) = keyframes_by_clip {
            if let Some(clip_kfs) = by_clip.get(clip_id) {
                let prefix = format!("effect.{}.", effect_id);
                for (property, track) in clip_kfs {
                    if let Some(param) = property.strip_prefix(&prefix) {
                        let sv = static_params
                            .get(param)
                            .and_then(|v| v.as_f64())
                            .unwrap_or(track.default_value);
                        params.insert(
                            param.to_string(),
                            ParamAutomation::from_track(Some(track), sv),
                        );
                    }
                }
            }
        }
        Self { params }
    }

    /// Read a numeric param (static or animated) at clip-local `t_ms`.
    pub fn value(&self, name: &str, t_ms: f64, fallback: f64) -> f64 {
        match self.params.get(name) {
            Some(p) => p.value_at(t_ms),
            None => fallback,
        }
    }

    /// Boolean param read (static only — structural toggles are never animated).
    pub fn bool(&self, name: &str, fallback: bool) -> bool {
        match self.params.get(name) {
            Some(p) => p.static_value != 0.0,
            None => fallback,
        }
    }

    /// Static numeric read (time-independent). Used for parameters that are
    /// structural in the current implementation (e.g. reverb IR properties —
    /// contract §14 documents them as static in the native V1 path).
    pub fn value2(&self, name: &str, fallback: f64) -> f64 {
        match self.params.get(name) {
            Some(p) => p.static_value,
            None => fallback,
        }
    }

    pub fn is_animated(&self, name: &str) -> bool {
        self.params
            .get(name)
            .map(|p| p.is_animated())
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ner_protocol::snapshot::Keyframe;

    fn kf(t: f64, v: f64, interp: &str) -> Keyframe {
        Keyframe {
            id: String::new(),
            time: t,
            value: v,
            interpolation: interp.to_string(),
            handles: None,
            outgoing_interpolation: None,
            incoming_interpolation: None,
            out_handle: None,
            in_handle: None,
            preset_id: None,
            preset_params: None,
        }
    }

    #[test]
    fn linear_midpoint() {
        let mut p = ParamAutomation::constant(0.0);
        p.keyframes = vec![kf(0.0, 0.0, "linear"), kf(1000.0, 6.0, "linear")];
        assert!((p.value_at(500.0) - 3.0).abs() < 1e-9);
        assert_eq!(p.value_at(-10.0), 0.0);
        assert_eq!(p.value_at(2000.0), 6.0);
    }

    #[test]
    fn hold_holds() {
        let mut p = ParamAutomation::constant(0.0);
        p.keyframes = vec![
            kf(0.0, 1.0, "linear"),
            kf(1000.0, 5.0, "hold"),
            kf(2000.0, 9.0, "linear"),
        ];
        assert_eq!(p.value_at(1500.0), 5.0);
        assert_eq!(p.value_at(1999.0), 5.0);
        assert_eq!(p.value_at(2000.0), 9.0);
    }

    #[test]
    fn ease_in_midpoint_below_linear() {
        let mut p = ParamAutomation::constant(0.0);
        // Segment interpolation comes from the STARTING keyframe's outgoing interp.
        p.keyframes = vec![kf(0.0, 0.0, "ease-in"), kf(1000.0, 10.0, "linear")];
        let mid = p.value_at(500.0);
        assert!(
            mid < 5.0,
            "ease-in at u=0.5 should be below linear (got {})",
            mid
        );
    }
}
