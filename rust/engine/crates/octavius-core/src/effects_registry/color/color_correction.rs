//! Color registry submodules.
use crate::effects::{EffectControl, EffectControlType, EffectDefault, VideoEffectDef};
use crate::effects_registry::macros::*;

static CTL_ASC_CDL: &[EffectControl] = &[
    EffectControl { key: "slopeR", label: "Slope R", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.0), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "slopeG", label: "Slope G", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.0), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "slopeB", label: "Slope B", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.0), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "offsetR", label: "Offset R", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-0.25), max: Some(0.25), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "offsetG", label: "Offset G", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-0.25), max: Some(0.25), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "offsetB", label: "Offset B", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-0.25), max: Some(0.25), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "powerR", label: "Power R", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.1), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "powerG", label: "Power G", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.1), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "powerB", label: "Power B", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.1), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "power", label: "Power (Legacy)", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.1), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
    EffectControl { key: "saturation", label: "Saturation", kind: EffectControlType::Range, default: EffectDefault::Num(1.0), min: Some(0.0), max: Some(4.0), step: Some(0.01), unit: None, options: &[], animatable: true, },
];
pub(crate) static DEF_ASC_CDL: VideoEffectDef = VideoEffectDef { id: "cc-asc-cdl", kind: "asc-cdl", name: "ASC CDL", category: "color-correction", description: "Industry-standard color decision list: Slope (gain), Offset (lift), Power (gamma), Saturation.", disabled_category: false, controls: CTL_ASC_CDL };
static CTL_BRIGHTNESS_EFFECT: &[EffectControl] = &[EffectControl {
    key: "brightness",
    label: "Brightness",
    kind: EffectControlType::Range,
    default: EffectDefault::Num(100.0),
    min: Some(0.0),
    max: Some(200.0),
    step: Some(1.0),
    unit: Some("%"),
    options: &[],
    animatable: true,
}];
pub(crate) static DEF_BRIGHTNESS_EFFECT: VideoEffectDef = VideoEffectDef {
    id: "adjust-brightness",
    kind: "brightness",
    name: "Brightness",
    category: "color-correction",
    description: "Adjusts the overall brightness.",
    disabled_category: false,
    controls: CTL_BRIGHTNESS_EFFECT,
};
static CTL_CONTRAST_EFFECT: &[EffectControl] = &[EffectControl {
    key: "contrast",
    label: "Contrast",
    kind: EffectControlType::Range,
    default: EffectDefault::Num(100.0),
    min: Some(0.0),
    max: Some(200.0),
    step: Some(1.0),
    unit: Some("%"),
    options: &[],
    animatable: true,
}];
pub(crate) static DEF_CONTRAST_EFFECT: VideoEffectDef = VideoEffectDef {
    id: "adjust-contrast",
    kind: "contrast",
    name: "Contrast",
    category: "color-correction",
    description: "Adjusts the overall contrast.",
    disabled_category: false,
    controls: CTL_CONTRAST_EFFECT,
};
static CTL_SATURATION_EFFECT: &[EffectControl] = &[EffectControl {
    key: "saturation",
    label: "Saturation",
    kind: EffectControlType::Range,
    default: EffectDefault::Num(100.0),
    min: Some(0.0),
    max: Some(200.0),
    step: Some(1.0),
    unit: Some("%"),
    options: &[],
    animatable: true,
}];
pub(crate) static DEF_SATURATION_EFFECT: VideoEffectDef = VideoEffectDef {
    id: "adjust-saturation",
    kind: "saturation",
    name: "Saturation",
    category: "color-correction",
    description: "Adjusts the color saturation.",
    disabled_category: false,
    controls: CTL_SATURATION_EFFECT,
};
static CTL_BRIGHTNESS_CONTRAST: &[EffectControl] = &[
    EffectControl { key: "brightness", label: "Brightness", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "contrast", label: "Contrast", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
];
pub(crate) static DEF_BRIGHTNESS_CONTRAST: VideoEffectDef = VideoEffectDef {
    id: "cc-brightness-contrast",
    kind: "brightness-contrast",
    name: "Brightness & Contrast",
    category: "color-correction",
    description: "Simple brightness and contrast tonal adjustments.",
    disabled_category: false,
    controls: CTL_BRIGHTNESS_CONTRAST,
};
static CTL_COLOR_BALANCE: &[EffectControl] = &[
    EffectControl { key: "viewMode", label: "View Mode", kind: EffectControlType::Select, default: EffectDefault::Str("color"), min: None, max: None, step: None, unit: None, options: &[ ("Color", "color"), ("Monochrome", "monochrome"), ("High Contrast", "highContrast"), ], animatable: false, },
    EffectControl { key: "highContrastThreshold", label: "High Contrast Threshold", kind: EffectControlType::Range, default: EffectDefault::Num(50.0), min: Some(0.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "highContrastSoftness", label: "High Contrast Softness", kind: EffectControlType::Range, default: EffectDefault::Num(20.0), min: Some(0.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "shadowRed", label: "Shadow Red Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "shadowGreen", label: "Shadow Green Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "shadowBlue", label: "Shadow Blue Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "midtoneRed", label: "Midtone Red Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "midtoneGreen", label: "Midtone Green Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "midtoneBlue", label: "Midtone Blue Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "highlightRed", label: "Highlight Red Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "highlightGreen", label: "Highlight Green Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "highlightBlue", label: "Highlight Blue Balance", kind: EffectControlType::Range, default: EffectDefault::Num(0.0), min: Some(-100.0), max: Some(100.0), step: Some(1.0), unit: None, options: &[], animatable: true, },
    EffectControl { key: "preserveLuminosity", label: "Preserve Luminosity", kind: EffectControlType::Toggle, default: EffectDefault::Bool(true), min: None, max: None, step: None, unit: None, options: &[], animatable: false, },
];
pub(crate) static DEF_COLOR_BALANCE: VideoEffectDef = VideoEffectDef { id: "cc-color-balance", kind: "color-balance", name: "Color Balance", category: "color-correction", description: "Three-way color balance with shadows, midtones, and highlights. Adjust RGB channel offsets per tonal region.", disabled_category: false, controls: CTL_COLOR_BALANCE };