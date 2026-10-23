pub use crate::automation::{EffectAutomation, ParamAutomation};

pub const BLOCK: usize = 128;

pub struct StereoBuf {
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl StereoBuf {
    pub fn len(&self) -> usize {
        self.l.len()
    }
    pub fn is_empty(&self) -> bool {
        self.l.is_empty()
    }
}

pub trait Stage: Send {
    fn process(&mut self, buf: &mut StereoBuf, sr: f64, auto: &EffectAutomation);
    fn latency_samples(&self, _sr: f64) -> usize {
        0
    }
    fn tail_seconds(&self, _auto: &EffectAutomation) -> f64 {
        0.0
    }
}

// ─── JSON param helpers ─────────────────────────────────────────────────────

pub fn pj(params: &std::collections::HashMap<String, serde_json::Value>, k: &str, fb: f64) -> f64 {
    params.get(k).and_then(|v| v.as_f64()).unwrap_or(fb)
}
pub fn pb(
    params: &std::collections::HashMap<String, serde_json::Value>,
    k: &str,
    fb: bool,
) -> bool {
    params.get(k).and_then(|v| v.as_bool()).unwrap_or(fb)
}
pub fn ps(
    params: &std::collections::HashMap<String, serde_json::Value>,
    k: &str,
    fb: &str,
) -> String {
    params
        .get(k)
        .and_then(|v| v.as_str())
        .unwrap_or(fb)
        .to_string()
}

/// Automation-aware read: animated params read the lane; static params read
/// the JSON directly so runtime-injected values (`__measuredPeakDb`, …) are
/// honored (mirrors the TS `__`-prefixed measurement contract).
pub fn val(
    params: &std::collections::HashMap<String, serde_json::Value>,
    auto: &EffectAutomation,
    k: &str,
    t_ms: f64,
    fb: f64,
) -> f64 {
    if auto.is_animated(k) {
        auto.value(k, t_ms, fb)
    } else {
        pj(params, k, fb)
    }
}

// ─── 5.1 Gain ───────────────────────────────────────────────────────────────


pub(crate) static EMPTY: std::sync::LazyLock<std::collections::HashMap<String, serde_json::Value>> =
    std::sync::LazyLock::new(|| std::collections::HashMap::new());
