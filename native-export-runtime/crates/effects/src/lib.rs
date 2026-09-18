pub mod blur;
pub mod color_matrix;
pub mod definitions;

use std::collections::HashMap;

pub trait EffectDefinition: Send + Sync {
    fn kind(&self) -> &str;
    fn default_params(&self) -> HashMap<String, f64>;
    fn param_ranges(&self) -> HashMap<String, ParamRange>;
    fn shader(&self) -> Option<&str>;
}

pub enum ParamRange {
    Linear { min: f64, max: f64 },
}

pub struct EffectRegistry {
    definitions: HashMap<String, Box<dyn EffectDefinition>>,
}

impl EffectRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            definitions: HashMap::new(),
        };
        registry.register(Box::new(definitions::BlurEffect));
        registry.register(Box::new(definitions::BrightnessEffect));
        registry.register(Box::new(definitions::ContrastEffect));
        registry.register(Box::new(definitions::SaturateEffect));
        registry.register(Box::new(definitions::HueRotateEffect));
        registry.register(Box::new(definitions::SepiaEffect));
        registry.register(Box::new(definitions::GrayscaleEffect));
        registry.register(Box::new(definitions::InvertEffect));
        registry.register(Box::new(definitions::SharpenEffect));
        registry.register(Box::new(definitions::TintEffect));
        registry.register(Box::new(definitions::ColorBalanceEffect));
        registry.register(Box::new(definitions::BrightnessContrastEffect));
        registry.register(Box::new(definitions::LevelsEffect));
        registry.register(Box::new(definitions::ProcAmpEffect));
        registry.register(Box::new(definitions::PosterizeEffect));
        registry.register(Box::new(definitions::VideoLimiterEffect));
        registry.register(Box::new(definitions::LightingEffectsEffect));
        registry.register(Box::new(definitions::GlowEffect));
        registry.register(Box::new(definitions::CameraBlurEffect));
        registry.register(Box::new(definitions::DirectionalBlurEffect));
        registry.register(Box::new(definitions::UnsharpMaskEffect));
        registry.register(Box::new(definitions::ReduceInterlaceFlickerEffect));
        registry.register(Box::new(definitions::LumetriColorEffect));
        registry.register(Box::new(definitions::AscCdlEffect));
        // §4 color family: `ExtractEffect` had a full CPU definition but was
        // never registered, so any registry consumer would report it missing.
        // (Finding 2026-09-18: `EffectRegistry` currently has ZERO consumers —
        // the live path is `evaluation::from_browser` + `renderer::apply_effects`.
        // Registered anyway so the gap cannot resurface when a consumer lands.)
        registry.register(Box::new(definitions::ExtractEffect));
        registry
    }

    pub fn register(&mut self, effect: Box<dyn EffectDefinition>) {
        self.definitions.insert(effect.kind().to_string(), effect);
    }

    pub fn get(&self, kind: &str) -> Option<&dyn EffectDefinition> {
        self.definitions.get(kind).map(|e| e.as_ref())
    }
}

impl Default for EffectRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    /// §4: every effect with a CPU definition must be reachable from the
    /// registry (the `extract` omission is the regression this locks).
    #[test]
    fn registry_exposes_extract_with_ts_defaults() {
        let r = EffectRegistry::new();
        let def = r.get("extract").expect("extract registered");
        let defaults = def.default_params();
        assert_eq!(defaults.get("blackInput"), Some(&0.0));
        assert_eq!(defaults.get("whiteInput"), Some(&255.0));
        assert_eq!(defaults.get("softness"), Some(&0.0));
        assert_eq!(defaults.get("invert"), Some(&0.0));
        assert!(!def.param_ranges().is_empty());
    }

    #[test]
    fn registry_lookup_is_stable_for_known_kinds() {
        let r = EffectRegistry::new();
        for kind in ["blur", "brightness", "contrast", "saturate", "extract"] {
            assert!(r.get(kind).is_some(), "{kind} must be registered");
        }
        assert!(r.get("not-a-real-effect").is_none());
    }
}
