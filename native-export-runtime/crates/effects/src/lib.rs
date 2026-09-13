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
        registry
    }

    pub fn register(&mut self, effect: Box<dyn EffectDefinition>) {
        self.definitions
            .insert(effect.kind().to_string(), effect);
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
