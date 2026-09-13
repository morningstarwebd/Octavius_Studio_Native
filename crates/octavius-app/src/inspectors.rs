//! Inspector panels — registry-driven effect controls, text, keyframes, color, audio.
//! The UI is generated from `EffectDefinition` / `TransitionDefinition` registries,
//! not hand-coded per effect (mirrors the TS `effect-keyframe-control.tsx` pattern).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Describes a single effect parameter control
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectControl {
    pub key: String,
    pub label: String,
    pub control_type: ControlType,
    pub default: serde_json::Value,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub animatable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ControlType {
    Slider,
    Color,
    Toggle,
    Select,
    Angle,
}

/// Registry entry for one effect kind
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectDefinition {
    pub kind: String,
    pub name: String,
    pub category: String,
    pub controls: Vec<EffectControl>,
    pub gpu_capable: bool,
}

impl EffectDefinition {
    pub fn control(&self, key: &str) -> Option<&EffectControl> {
        self.controls.iter().find(|c| c.key == key)
    }
}

/// Built-in registry — mirrors `data/video-effects.ts` + `ner-effects` registry
/// but as the UI-facing source of truth. Exhaustiveness is tested against
/// `ner-preflight`'s capability manifest.
pub fn builtin_effects() -> Vec<EffectDefinition> {
    vec![
        EffectDefinition {
            kind: "gaussian-blur".to_string(),
            name: "Gaussian Blur".to_string(),
            category: "Blur & Sharpen".to_string(),
            gpu_capable: true,
            controls: vec![
                EffectControl { key: "blurriness".to_string(), label: "Blurriness".to_string(), control_type: ControlType::Slider, default: serde_json::json!(10.0), min: Some(0.0), max: Some(100.0), animatable: true },
                EffectControl { key: "dimensions".to_string(), label: "Dimensions".to_string(), control_type: ControlType::Select, default: serde_json::json!("both"), min: None, max: None, animatable: false },
            ],
        },
        EffectDefinition {
            kind: "brightness-contrast".to_string(),
            name: "Brightness & Contrast".to_string(),
            category: "Color Correction".to_string(),
            gpu_capable: true,
            controls: vec![
                EffectControl { key: "brightness".to_string(), label: "Brightness".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(-100.0), max: Some(100.0), animatable: true },
                EffectControl { key: "contrast".to_string(), label: "Contrast".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(-100.0), max: Some(100.0), animatable: true },
            ],
        },
        EffectDefinition {
            kind: "lumetri-color".to_string(),
            name: "Lumetri Color".to_string(),
            category: "Color Correction".to_string(),
            gpu_capable: true,
            controls: vec![
                EffectControl { key: "basicCorrection.exposure".to_string(), label: "Exposure".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(-5.0), max: Some(5.0), animatable: true },
                EffectControl { key: "basicCorrection.contrast".to_string(), label: "Contrast".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(-100.0), max: Some(100.0), animatable: true },
                EffectControl { key: "basicCorrection.highlights".to_string(), label: "Highlights".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(-100.0), max: Some(100.0), animatable: true },
            ],
        },
        EffectDefinition {
            kind: "tint".to_string(),
            name: "Tint".to_string(),
            category: "Color Correction".to_string(),
            gpu_capable: true,
            controls: vec![
                EffectControl { key: "mapBlackTo".to_string(), label: "Map Black To".to_string(), control_type: ControlType::Color, default: serde_json::json!("#000000"), min: None, max: None, animatable: true },
                EffectControl { key: "mapWhiteTo".to_string(), label: "Map White To".to_string(), control_type: ControlType::Color, default: serde_json::json!("#FFFFFF"), min: None, max: None, animatable: true },
                EffectControl { key: "amount".to_string(), label: "Amount".to_string(), control_type: ControlType::Slider, default: serde_json::json!(100.0), min: Some(0.0), max: Some(100.0), animatable: true },
            ],
        },
        EffectDefinition {
            kind: "crop".to_string(),
            name: "Crop".to_string(),
            category: "Distort".to_string(),
            gpu_capable: false,
            controls: vec![
                EffectControl { key: "cropLeft".to_string(), label: "Left".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(0.0), max: Some(100.0), animatable: true },
                EffectControl { key: "cropRight".to_string(), label: "Right".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(0.0), max: Some(100.0), animatable: true },
                EffectControl { key: "cropTop".to_string(), label: "Top".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(0.0), max: Some(100.0), animatable: true },
                EffectControl { key: "cropBottom".to_string(), label: "Bottom".to_string(), control_type: ControlType::Slider, default: serde_json::json!(0.0), min: Some(0.0), max: Some(100.0), animatable: true },
            ],
        },
    ]
}

pub fn effect_registry_map() -> HashMap<String, EffectDefinition> {
    builtin_effects().into_iter().map(|e| (e.kind.clone(), e)).collect()
}

/// Generate inspector control descriptors for a given applied effect
pub fn controls_for_effect(kind: &str) -> Vec<EffectControl> {
    builtin_effects().into_iter().find(|e| e.kind == kind).map(|e| e.controls).unwrap_or_default()
}
