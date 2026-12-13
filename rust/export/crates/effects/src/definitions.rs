use std::collections::HashMap;

use super::{EffectDefinition, ParamRange};

pub struct BlurEffect;
impl EffectDefinition for BlurEffect {
    fn kind(&self) -> &str {
        "blur"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("radius".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [(
            "radius".into(),
            ParamRange::Linear {
                min: 0.0,
                max: 100.0,
            },
        )]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_blur.wgsl")
    }
}

pub struct BrightnessEffect;
impl EffectDefinition for BrightnessEffect {
    fn kind(&self) -> &str {
        "brightness"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [(
            "amount".into(),
            ParamRange::Linear {
                min: -1.0,
                max: 1.0,
            },
        )]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct ContrastEffect;
impl EffectDefinition for ContrastEffect {
    fn kind(&self) -> &str {
        "contrast"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [(
            "amount".into(),
            ParamRange::Linear {
                min: -1.0,
                max: 1.0,
            },
        )]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct SaturateEffect;
impl EffectDefinition for SaturateEffect {
    fn kind(&self) -> &str {
        "saturate"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [(
            "amount".into(),
            ParamRange::Linear {
                min: -1.0,
                max: 1.0,
            },
        )]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct HueRotateEffect;
impl EffectDefinition for HueRotateEffect {
    fn kind(&self) -> &str {
        "hue-rotate"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("degrees".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [(
            "degrees".into(),
            ParamRange::Linear {
                min: 0.0,
                max: 360.0,
            },
        )]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct SepiaEffect;
impl EffectDefinition for SepiaEffect {
    fn kind(&self) -> &str {
        "sepia"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 1.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [("amount".into(), ParamRange::Linear { min: 0.0, max: 1.0 })].into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct GrayscaleEffect;
impl EffectDefinition for GrayscaleEffect {
    fn kind(&self) -> &str {
        "grayscale"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 1.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [("amount".into(), ParamRange::Linear { min: 0.0, max: 1.0 })].into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct InvertEffect;
impl EffectDefinition for InvertEffect {
    fn kind(&self) -> &str {
        "invert"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 1.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [("amount".into(), ParamRange::Linear { min: 0.0, max: 1.0 })].into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct SharpenEffect;
impl EffectDefinition for SharpenEffect {
    fn kind(&self) -> &str {
        "sharpen"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [("amount".into(), ParamRange::Linear { min: 0.0, max: 1.0 })].into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_sharpen.wgsl")
    }
}

pub struct TintEffect;
impl EffectDefinition for TintEffect {
    fn kind(&self) -> &str {
        "tint"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("amount".into(), 0.0),
            ("red".into(), 1.0),
            ("green".into(), 1.0),
            ("blue".into(), 1.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            ("amount".into(), ParamRange::Linear { min: 0.0, max: 1.0 }),
            ("red".into(), ParamRange::Linear { min: 0.0, max: 1.0 }),
            ("green".into(), ParamRange::Linear { min: 0.0, max: 1.0 }),
            ("blue".into(), ParamRange::Linear { min: 0.0, max: 1.0 }),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_tint.wgsl")
    }
}

pub struct ColorBalanceEffect;
impl EffectDefinition for ColorBalanceEffect {
    fn kind(&self) -> &str {
        "color-balance"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("shadowRed".into(), 0.0),
            ("shadowGreen".into(), 0.0),
            ("shadowBlue".into(), 0.0),
            ("midtoneRed".into(), 0.0),
            ("midtoneGreen".into(), 0.0),
            ("midtoneBlue".into(), 0.0),
            ("highlightRed".into(), 0.0),
            ("highlightGreen".into(), 0.0),
            ("highlightBlue".into(), 0.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "shadowRed".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "shadowGreen".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "shadowBlue".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "midtoneRed".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "midtoneGreen".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "midtoneBlue".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "highlightRed".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "highlightGreen".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "highlightBlue".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_balance.wgsl")
    }
}

pub struct LumetriColorEffect;
impl EffectDefinition for LumetriColorEffect {
    fn kind(&self) -> &str {
        "ocx-color-grade"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("exposure".into(), 0.0),
            ("contrast".into(), 0.0),
            ("highlights".into(), 0.0),
            ("shadows".into(), 0.0),
            ("whites".into(), 0.0),
            ("blacks".into(), 0.0),
            ("saturation".into(), 1.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "exposure".into(),
                ParamRange::Linear {
                    min: -5.0,
                    max: 5.0,
                },
            ),
            (
                "contrast".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "highlights".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "shadows".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "whites".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "blacks".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "saturation".into(),
                ParamRange::Linear { min: 0.0, max: 2.0 },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        None
    }
}

pub struct AscCdlEffect;
impl EffectDefinition for AscCdlEffect {
    fn kind(&self) -> &str {
        "asc-cdl"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("slopeR".into(), 1.0),
            ("slopeG".into(), 1.0),
            ("slopeB".into(), 1.0),
            ("offsetR".into(), 0.0),
            ("offsetG".into(), 0.0),
            ("offsetB".into(), 0.0),
            ("powerR".into(), 1.0),
            ("powerG".into(), 1.0),
            ("powerB".into(), 1.0),
            ("saturation".into(), 1.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "slopeR".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 10.0,
                },
            ),
            (
                "slopeG".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 10.0,
                },
            ),
            (
                "slopeB".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 10.0,
                },
            ),
            (
                "offsetR".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "offsetG".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            (
                "offsetB".into(),
                ParamRange::Linear {
                    min: -1.0,
                    max: 1.0,
                },
            ),
            ("powerR".into(), ParamRange::Linear { min: 0.0, max: 5.0 }),
            ("powerG".into(), ParamRange::Linear { min: 0.0, max: 5.0 }),
            ("powerB".into(), ParamRange::Linear { min: 0.0, max: 5.0 }),
            (
                "saturation".into(),
                ParamRange::Linear { min: 0.0, max: 2.0 },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        None
    }
}

pub struct ExtractEffect;
impl EffectDefinition for ExtractEffect {
    fn kind(&self) -> &str {
        "extract"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("blackInput".into(), 0.0),
            ("whiteInput".into(), 255.0),
            ("softness".into(), 0.0),
            ("invert".into(), 0.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "blackInput".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
            (
                "whiteInput".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
            (
                "softness".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            ),
            ("invert".into(), ParamRange::Linear { min: 0.0, max: 1.0 }),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        None // CPU-only for now
    }
}

pub struct BrightnessContrastEffect;
impl EffectDefinition for BrightnessContrastEffect {
    fn kind(&self) -> &str {
        "brightness-contrast"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("brightness".into(), 100.0), ("contrast".into(), 100.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "brightness".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            ),
            (
                "contrast".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct LevelsEffect;
impl EffectDefinition for LevelsEffect {
    fn kind(&self) -> &str {
        "levels"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("inputBlack".into(), 0.0),
            ("inputWhite".into(), 255.0),
            ("gamma".into(), 1.0),
            ("outputBlack".into(), 0.0),
            ("outputWhite".into(), 255.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "inputBlack".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
            (
                "inputWhite".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
            ("gamma".into(), ParamRange::Linear { min: 0.1, max: 4.0 }),
            (
                "outputBlack".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
            (
                "outputWhite".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct ProcAmpEffect;
impl EffectDefinition for ProcAmpEffect {
    fn kind(&self) -> &str {
        "procamp"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("brightness".into(), 100.0),
            ("contrast".into(), 100.0),
            ("saturation".into(), 100.0),
            ("hue".into(), 0.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "brightness".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            ),
            (
                "contrast".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            ),
            (
                "saturation".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            ),
            (
                "hue".into(),
                ParamRange::Linear {
                    min: -180.0,
                    max: 180.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct PosterizeEffect;
impl EffectDefinition for PosterizeEffect {
    fn kind(&self) -> &str {
        "posterize"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("levels".into(), 6.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [(
            "levels".into(),
            ParamRange::Linear {
                min: 2.0,
                max: 32.0,
            },
        )]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct VideoLimiterEffect;
impl EffectDefinition for VideoLimiterEffect {
    fn kind(&self) -> &str {
        "video-limiter"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("maxLuma".into(), 100.0), ("minLuma".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "maxLuma".into(),
                ParamRange::Linear {
                    min: 50.0,
                    max: 109.0,
                },
            ),
            (
                "minLuma".into(),
                ParamRange::Linear {
                    min: -7.0,
                    max: 7.5,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct LightingEffectsEffect;
impl EffectDefinition for LightingEffectsEffect {
    fn kind(&self) -> &str {
        "lighting-effects"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("intensity".into(), 100.0),
            ("ambientLight".into(), 30.0),
            ("lightType".into(), 0.0),
            ("lightColorR".into(), 255.0),
            ("lightColorG".into(), 255.0),
            ("lightColorB".into(), 255.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "intensity".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 300.0,
                },
            ),
            (
                "ambientLight".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            ),
            (
                "lightType".into(),
                ParamRange::Linear { min: 0.0, max: 2.0 },
            ),
            (
                "lightColorR".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
            (
                "lightColorG".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
            (
                "lightColorB".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct GlowEffect;
impl EffectDefinition for GlowEffect {
    fn kind(&self) -> &str {
        "glow"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("amount".into(), 20.0), ("radius".into(), 10.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "amount".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            ),
            (
                "radius".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 100.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_color_matrix.wgsl")
    }
}

pub struct CameraBlurEffect;
impl EffectDefinition for CameraBlurEffect {
    fn kind(&self) -> &str {
        "camera-blur"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("blurPercent".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [(
            "blurPercent".into(),
            ParamRange::Linear {
                min: 0.0,
                max: 100.0,
            },
        )]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_blur.wgsl")
    }
}

pub struct DirectionalBlurEffect;
impl EffectDefinition for DirectionalBlurEffect {
    fn kind(&self) -> &str {
        "directional-blur"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("angle".into(), 0.0), ("blurLength".into(), 10.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "angle".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 360.0,
                },
            ),
            (
                "blurLength".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 200.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_blur.wgsl")
    }
}

pub struct UnsharpMaskEffect;
impl EffectDefinition for UnsharpMaskEffect {
    fn kind(&self) -> &str {
        "unsharp-mask"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [
            ("amount".into(), 0.0),
            ("radius".into(), 1.0),
            ("threshold".into(), 0.0),
        ]
        .into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [
            (
                "amount".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 500.0,
                },
            ),
            (
                "radius".into(),
                ParamRange::Linear {
                    min: 0.1,
                    max: 64.0,
                },
            ),
            (
                "threshold".into(),
                ParamRange::Linear {
                    min: 0.0,
                    max: 255.0,
                },
            ),
        ]
        .into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_sharpen.wgsl")
    }
}

pub struct ReduceInterlaceFlickerEffect;
impl EffectDefinition for ReduceInterlaceFlickerEffect {
    fn kind(&self) -> &str {
        "reduce-interlace-flicker"
    }
    fn default_params(&self) -> HashMap<String, f64> {
        [("softness".into(), 0.0)].into()
    }
    fn param_ranges(&self) -> HashMap<String, ParamRange> {
        [("softness".into(), ParamRange::Linear { min: 0.0, max: 1.0 })].into()
    }
    fn shader(&self) -> Option<&str> {
        Some("shaders/effect_blur.wgsl")
    }
}
