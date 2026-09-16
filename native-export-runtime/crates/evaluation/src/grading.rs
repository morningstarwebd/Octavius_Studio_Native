//! Global grading parameter parsing.
//!
//! Mirrors the uniform mapping in
//! `video-editor/src/features/editor/render/gpu-video-wrapper.tsx`
//! (the preview shader that actually renders `globalGrading`), so the native
//! renderer applies exactly the same adjustment values as the browser.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

/// Fully-resolved global grading parameters in browser uniform space.
///
/// Field units intentionally match `gpu-video-wrapper.tsx`:
/// - `saturation` / `contrast` / `highlights` / `shadows` / `whites` / `blacks`
///   are already divided by 100 (1.0 = identity / no-op).
/// - wheel colors keep their raw -100..100 range (the shader scales by 0.01).
/// - `temperature` / `tint` / `exposure` / HSL / vignette keep browser units.
#[derive(Debug, Clone, Serialize)]
pub struct GlobalGradingParams {
    pub enabled: bool,

    // White balance
    pub temperature: f32,
    pub tint: f32,
    pub saturation: f32,

    // Light
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,

    // Color wheels
    pub shadows_rgb: [f32; 3],
    pub midtones_rgb: [f32; 3],
    pub highlights_rgb: [f32; 3],

    // Creative
    pub creative_saturation: f32,
    pub vibrance: f32,
    pub faded_film: f32,
    pub sharpen: f32,
    pub shadow_tint: [f32; 3],
    pub highlight_tint: [f32; 3],
    pub tint_balance: f32,

    // RGB curves (already reduced to a per-channel scalar strength)
    pub rgb_curve_master: f32,
    pub rgb_curve_red: f32,
    pub rgb_curve_green: f32,
    pub rgb_curve_blue: f32,

    // Global HSL secondary (single-key proximity)
    pub hsl_h: f32,
    pub hsl_s: f32,
    pub hsl_l: f32,
    pub correction_rgb: [f32; 3],
    pub correction_temp: f32,
    pub correction_tint: f32,
    pub correction_contrast: f32,
    pub correction_sat: f32,

    // Vignette
    pub vig_amount: f32,
    pub vig_midpoint: f32,
    pub vig_roundness: f32,
    pub vig_feather: f32,
    pub vig_invert: f32,
}

impl GlobalGradingParams {
    pub fn disabled() -> Self {
        Self::default()
    }
}

impl Default for GlobalGradingParams {
    fn default() -> Self {
        Self {
            enabled: false,
            temperature: 0.0,
            tint: 0.0,
            saturation: 1.0,
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            shadows_rgb: [0.0; 3],
            midtones_rgb: [0.0; 3],
            highlights_rgb: [0.0; 3],
            creative_saturation: 100.0,
            vibrance: 0.0,
            faded_film: 0.0,
            sharpen: 0.0,
            shadow_tint: [0.0; 3],
            highlight_tint: [0.0; 3],
            tint_balance: 0.0,
            rgb_curve_master: 0.0,
            rgb_curve_red: 0.0,
            rgb_curve_green: 0.0,
            rgb_curve_blue: 0.0,
            hsl_h: 0.0,
            hsl_s: 50.0,
            hsl_l: 50.0,
            correction_rgb: [0.0; 3],
            correction_temp: 0.0,
            correction_tint: 0.0,
            correction_contrast: 0.0,
            correction_sat: 0.0,
            vig_amount: 0.0,
            vig_midpoint: 50.0,
            vig_roundness: 0.0,
            vig_feather: 50.0,
            vig_invert: 0.0,
        }
    }
}

fn num(params: &HashMap<String, Value>, path: &str, default: f32) -> f32 {
    let mut keys = path.split('.');
    let mut cur: Option<&Value> = params.get(keys.next().unwrap_or(""));
    for key in keys {
        cur = match cur {
            Some(Value::Object(m)) => m.get(key),
            _ => None,
        };
    }
    match cur {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(default as f64) as f32,
        Some(Value::String(s)) => s.parse::<f32>().unwrap_or(default),
        _ => default,
    }
}

fn bool_val(params: &HashMap<String, Value>, path: &str, default: bool) -> bool {
    let mut keys = path.split('.');
    let mut cur: Option<&Value> = params.get(keys.next().unwrap_or(""));
    for key in keys {
        cur = match cur {
            Some(Value::Object(m)) => m.get(key),
            _ => None,
        };
    }
    match cur {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|v| v > 0.5).unwrap_or(default),
        _ => default,
    }
}

/// Reduce an RGB-curve point list to a scalar strength, mirroring
/// `getCurveScalar` in `gpu-video-wrapper.tsx`.
fn curve_scalar(points: &Value) -> f32 {
    let arr = match points {
        Value::Array(a) => a,
        _ => return 0.0,
    };
    if arr.len() < 2 {
        return 0.0;
    }
    let mut sum_offset: f64 = 0.0;
    for pt in arr {
        if let Value::Object(m) = pt {
            let x = m.get("x").and_then(|v| v.as_f64());
            let y = m.get("y").and_then(|v| v.as_f64());
            if let (Some(x), Some(y)) = (x, y) {
                sum_offset += y - x;
            }
        }
    }
    ((-sum_offset / arr.len() as f64) * 0.8) as f32
}

fn rgb3(params: &HashMap<String, Value>, base: &str) -> [f32; 3] {
    [
        num(params, &format!("{}.r", base), 0.0),
        num(params, &format!("{}.g", base), 0.0),
        num(params, &format!("{}.b", base), 0.0),
    ]
}

/// Parse global grading from a snapshot's `global_grading` block.
///
/// `enabled` gates whether the pass runs at all; `params` mirrors the nested
/// structure the Color Workspace writes (`whiteBalance`, `light`,
/// `colorWheelsAndMatch`, `adjustments`, `tint`, `rgbCurves`, `key.hsl`,
/// `correction`, `vignette`).
pub fn parse_global_grading(enabled: bool, params: &HashMap<String, Value>) -> GlobalGradingParams {
    let mut g = GlobalGradingParams::default();
    g.enabled = enabled;

    if !enabled {
        return g;
    }

    // White balance
    g.temperature = num(params, "whiteBalance.temperature", 0.0);
    g.tint = num(params, "whiteBalance.tint", 0.0);
    g.saturation = num(params, "whiteBalance.saturation", 100.0) / 100.0;

    // Light
    g.exposure = num(params, "light.exposure", 0.0);
    g.contrast = num(params, "light.contrast", 0.0) / 100.0;
    g.highlights = num(params, "light.highlights", 0.0) / 100.0;
    g.shadows = num(params, "light.shadows", 0.0) / 100.0;
    g.whites = num(params, "light.whites", 0.0) / 100.0;
    g.blacks = num(params, "light.blacks", 0.0) / 100.0;

    // Color wheels (raw -100..100, shader scales by 0.01)
    g.shadows_rgb = rgb3(params, "colorWheelsAndMatch.shadows");
    g.midtones_rgb = rgb3(params, "colorWheelsAndMatch.midtones");
    g.highlights_rgb = rgb3(params, "colorWheelsAndMatch.highlights");

    // Creative
    g.creative_saturation = num(params, "adjustments.saturation", 100.0);
    g.vibrance = num(params, "adjustments.vibrance", 0.0);
    g.faded_film = num(params, "adjustments.fadedFilm", 0.0);
    g.sharpen = num(params, "adjustments.sharpen", 0.0);
    g.shadow_tint = rgb3(params, "tint.shadowTint");
    g.highlight_tint = rgb3(params, "tint.highlightTint");
    g.tint_balance = num(params, "tint.balance", 0.0);

    // RGB curves
    g.rgb_curve_master = curve_scalar(
        params
            .get("rgbCurves")
            .and_then(|v| v.get("master"))
            .unwrap_or(&Value::Null),
    );
    g.rgb_curve_red = curve_scalar(
        params
            .get("rgbCurves")
            .and_then(|v| v.get("red"))
            .unwrap_or(&Value::Null),
    );
    g.rgb_curve_green = curve_scalar(
        params
            .get("rgbCurves")
            .and_then(|v| v.get("green"))
            .unwrap_or(&Value::Null),
    );
    g.rgb_curve_blue = curve_scalar(
        params
            .get("rgbCurves")
            .and_then(|v| v.get("blue"))
            .unwrap_or(&Value::Null),
    );

    // Global HSL secondary (single-key proximity)
    g.hsl_h = num(params, "key.hsl.h", 0.0);
    g.hsl_s = num(params, "key.hsl.s", 50.0);
    g.hsl_l = num(params, "key.hsl.l", 50.0);
    g.correction_rgb = rgb3(params, "correction.color");
    g.correction_temp = num(params, "correction.temperature", 0.0);
    g.correction_tint = num(params, "correction.tint", 0.0);
    g.correction_contrast = num(params, "correction.contrast", 0.0);
    g.correction_sat = num(params, "correction.saturation", 0.0);

    // Vignette
    g.vig_amount = num(params, "vignette.amount", 0.0);
    g.vig_midpoint = num(params, "vignette.midpoint", 50.0);
    g.vig_roundness = num(params, "vignette.roundness", 0.0);
    g.vig_feather = num(params, "vignette.feather", 50.0);
    g.vig_invert = if bool_val(params, "vignette.invert", false) {
        1.0
    } else {
        0.0
    };

    g
}

impl GlobalGradingParams {
    /// Serialize into the fixed field order used by the GPU grading shader's
    /// `GradingParams` uniform struct and the CPU apply_global_grading reader.
    /// Keep in sync with the WGSL struct in `gpu/src/shaders.rs` and the CPU
    /// unpacker in `renderer/src/grading.rs`.
    pub fn to_uniform_vec(&self) -> Vec<f32> {
        let mut v = Vec::with_capacity(49);
        v.push(if self.enabled { 1.0 } else { 0.0 });
        v.push(self.temperature);
        v.push(self.tint);
        v.push(self.saturation);
        v.push(self.exposure);
        v.push(self.contrast);
        v.push(self.highlights);
        v.push(self.shadows);
        v.push(self.whites);
        v.push(self.blacks);
        v.extend_from_slice(&self.shadows_rgb);
        v.extend_from_slice(&self.midtones_rgb);
        v.extend_from_slice(&self.highlights_rgb);
        v.push(self.creative_saturation);
        v.push(self.vibrance);
        v.push(self.faded_film);
        v.push(self.sharpen);
        v.extend_from_slice(&self.shadow_tint);
        v.extend_from_slice(&self.highlight_tint);
        v.push(self.tint_balance);
        v.push(self.rgb_curve_master);
        v.push(self.rgb_curve_red);
        v.push(self.rgb_curve_green);
        v.push(self.rgb_curve_blue);
        v.push(self.hsl_h);
        v.push(self.hsl_s);
        v.push(self.hsl_l);
        v.extend_from_slice(&self.correction_rgb);
        v.push(self.correction_temp);
        v.push(self.correction_tint);
        v.push(self.correction_contrast);
        v.push(self.correction_sat);
        v.push(self.vig_amount);
        v.push(self.vig_midpoint);
        v.push(self.vig_roundness);
        v.push(self.vig_feather);
        v.push(self.vig_invert);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(n: f64) -> Value {
        Value::from(n)
    }

    fn o(map: &[(&str, Value)]) -> Value {
        Value::Object(
            map.iter()
                .map(|(k, val)| (k.to_string(), val.clone()))
                .collect(),
        )
    }

    #[test]
    fn uniform_vec_matches_field_order() {
        let g = parse_global_grading(true, &HashMap::new());
        let v = g.to_uniform_vec();
        assert_eq!(v.len(), 49, "grading uniform vec must hold 49 floats");
        assert_eq!(v[0], 1.0); // enabled
        assert_eq!(v[3], 1.0); // saturation (100/100)
        assert_eq!(v[10], 0.0); // shadows_rgb.r
        assert_eq!(v[19], 100.0); // creative_saturation
        assert_eq!(v[34], 0.0); // hsl_h
        assert_eq!(v[35], 50.0); // hsl_s
        assert_eq!(v[36], 50.0); // hsl_l
        assert_eq!(v[44], 0.0); // vig_amount
        assert_eq!(v[45], 50.0); // vig_midpoint
        assert_eq!(v[48], 0.0); // vig_invert
    }

    #[test]
    fn uniform_vec_roundtrips_sample_values() {
        let params = HashMap::from([
            (
                "light".to_string(),
                o(&[("exposure", v(1.0)), ("contrast", v(50.0))]),
            ),
            (
                "colorWheelsAndMatch".to_string(),
                o(&[(
                    "highlights",
                    o(&[("r", v(10.0)), ("g", v(20.0)), ("b", v(30.0))]),
                )]),
            ),
            ("vignette".to_string(), o(&[("amount", v(-30.0))])),
        ]);
        let g = parse_global_grading(true, &params);
        let v = g.to_uniform_vec();
        assert_eq!(v[4], 1.0); // exposure
        assert_eq!(v[5], 0.5); // contrast
        assert_eq!(v[16], 10.0); // highlights_rgb.r
        assert_eq!(v[17], 20.0); // highlights_rgb.g
        assert_eq!(v[18], 30.0); // highlights_rgb.b
        assert_eq!(v[44], -30.0); // vig_amount
    }

    #[test]
    fn disabled_is_noop_defaults() {
        let g = parse_global_grading(false, &HashMap::new());
        assert!(!g.enabled);
        assert_eq!(g.saturation, 1.0);
        assert_eq!(g.vig_midpoint, 50.0);
    }

    #[test]
    fn parses_light_and_white_balance() {
        let params = HashMap::from([
            (
                "whiteBalance".to_string(),
                o(&[
                    ("temperature", v(25.0)),
                    ("tint", v(-10.0)),
                    ("saturation", v(150.0)),
                ]),
            ),
            (
                "light".to_string(),
                o(&[
                    ("exposure", v(1.0)),
                    ("contrast", v(50.0)),
                    ("highlights", v(20.0)),
                    ("shadows", v(-30.0)),
                    ("whites", v(10.0)),
                    ("blacks", v(-5.0)),
                ]),
            ),
        ]);
        let g = parse_global_grading(true, &params);
        assert_eq!(g.temperature, 25.0);
        assert_eq!(g.tint, -10.0);
        assert_eq!(g.saturation, 1.5);
        assert_eq!(g.exposure, 1.0);
        assert_eq!(g.contrast, 0.5);
        assert_eq!(g.highlights, 0.2);
        assert_eq!(g.shadows, -0.3);
        assert_eq!(g.whites, 0.1);
        assert_eq!(g.blacks, -0.05);
    }

    #[test]
    fn parses_color_wheels_raw_ranges() {
        let params = HashMap::from([(
            "colorWheelsAndMatch".to_string(),
            o(&[
                (
                    "shadows",
                    o(&[("r", v(50.0)), ("g", v(-25.0)), ("b", v(10.0))]),
                ),
                (
                    "midtones",
                    o(&[("r", v(0.0)), ("g", v(0.0)), ("b", v(0.0))]),
                ),
                (
                    "highlights",
                    o(&[("r", v(-40.0)), ("g", v(0.0)), ("b", v(80.0))]),
                ),
            ]),
        )]);
        let g = parse_global_grading(true, &params);
        assert_eq!(g.shadows_rgb, [50.0, -25.0, 10.0]);
        assert_eq!(g.highlights_rgb, [-40.0, 0.0, 80.0]);
    }

    #[test]
    fn parses_creative_and_tints() {
        let params = HashMap::from([
            (
                "adjustments".to_string(),
                o(&[
                    ("saturation", v(80.0)),
                    ("vibrance", v(15.0)),
                    ("fadedFilm", v(10.0)),
                    ("sharpen", v(5.0)),
                ]),
            ),
            (
                "tint".to_string(),
                o(&[
                    (
                        "shadowTint",
                        o(&[("r", v(10.0)), ("g", v(0.0)), ("b", v(-10.0))]),
                    ),
                    (
                        "highlightTint",
                        o(&[("r", v(0.0)), ("g", v(5.0)), ("b", v(0.0))]),
                    ),
                    ("balance", v(-20.0)),
                ]),
            ),
        ]);
        let g = parse_global_grading(true, &params);
        assert_eq!(g.creative_saturation, 80.0);
        assert_eq!(g.vibrance, 15.0);
        assert_eq!(g.faded_film, 10.0);
        assert_eq!(g.sharpen, 5.0);
        assert_eq!(g.shadow_tint, [10.0, 0.0, -10.0]);
        assert_eq!(g.highlight_tint, [0.0, 5.0, 0.0]);
        assert_eq!(g.tint_balance, -20.0);
    }

    #[test]
    fn curve_scalar_matches_browser() {
        // points [(0,0),(128,160)] => sumOffset = 32 => -32/2*0.8 = -12.8
        let points = Value::Array(vec![
            o(&[("x", v(0.0)), ("y", v(0.0))]),
            o(&[("x", v(128.0)), ("y", v(160.0))]),
        ]);
        assert_eq!(curve_scalar(&points), -12.8);
        // fewer than 2 points => 0
        assert_eq!(curve_scalar(&Value::Array(vec![])), 0.0);
        assert_eq!(curve_scalar(&Value::Null), 0.0);
        let params = HashMap::from([("rgbCurves".to_string(), o(&[("master", points)]))]);
        let g = parse_global_grading(true, &params);
        assert_eq!(g.rgb_curve_master, -12.8);
    }

    #[test]
    fn parses_hsl_and_vignette() {
        let params = HashMap::from([
            (
                "key".to_string(),
                o(&[("hsl", o(&[("h", v(200.0)), ("s", v(60.0)), ("l", v(40.0))]))]),
            ),
            (
                "correction".to_string(),
                o(&[
                    (
                        "color",
                        o(&[("r", v(10.0)), ("g", v(0.0)), ("b", v(-10.0))]),
                    ),
                    ("temperature", v(5.0)),
                    ("tint", v(-3.0)),
                    ("contrast", v(10.0)),
                    ("saturation", v(20.0)),
                ]),
            ),
            (
                "vignette".to_string(),
                o(&[
                    ("amount", v(-30.0)),
                    ("midpoint", v(60.0)),
                    ("roundness", v(-20.0)),
                    ("feather", v(70.0)),
                    ("invert", Value::Bool(true)),
                ]),
            ),
        ]);
        let g = parse_global_grading(true, &params);
        assert_eq!(g.hsl_h, 200.0);
        assert_eq!(g.hsl_s, 60.0);
        assert_eq!(g.hsl_l, 40.0);
        assert_eq!(g.correction_rgb, [10.0, 0.0, -10.0]);
        assert_eq!(g.correction_temp, 5.0);
        assert_eq!(g.correction_contrast, 10.0);
        assert_eq!(g.correction_sat, 20.0);
        assert_eq!(g.vig_amount, -30.0);
        assert_eq!(g.vig_midpoint, 60.0);
        assert_eq!(g.vig_roundness, -20.0);
        assert_eq!(g.vig_feather, 70.0);
        assert_eq!(g.vig_invert, 1.0);
    }
}
