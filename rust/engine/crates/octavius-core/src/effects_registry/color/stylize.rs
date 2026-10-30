//! Color registry submodules.
use crate::effects::{EffectControl, EffectControlType, EffectDefault, VideoEffectDef};
use crate::effects_registry::macros::*;

static CTL_TINT: &[EffectControl] = &[
    EffectControl {
        key: "mapBlack",
        label: "Map Black To",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#000000"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "mapWhite",
        label: "Map White To",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ffffff"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "tintAmount",
        label: "Amount",
        kind: EffectControlType::Range,
        default: EffectDefault::Num(100.0),
        min: Some(0.0),
        max: Some(100.0),
        step: Some(1.0),
        unit: Some("%"),
        options: &[],
        animatable: true,
    },
];
pub(crate) static DEF_TINT: VideoEffectDef = VideoEffectDef {
    id: "cc-tint",
    kind: "tint",
    name: "Tint",
    category: "color-correction",
    description: "Maps clip colors between two tones for a stylized duotone grade.",
    disabled_category: false,
    controls: CTL_TINT,
};

// ── Wave 3 Batch 4 donor ports (vendor/color.rs, rounded_crop.rs, clone.rs,
// vendor/auto_align.rs) ──

static CTL_VIGNETTE: &[EffectControl] = &[
    rng!(
        "amount",
        "Amount",
        -50.0,
        -100.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "midpoint",
        "Midpoint",
        50.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "roundness",
        "Roundness",
        0.0,
        -100.0,
        100.0,
        1.0,
        None,
        true
    ),
    rng!("feather", "Feather", 50.0, 0.0, 100.0, 1.0, Some("%"), true),
    EffectControl {
        key: "color",
        label: "Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#000000"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
];
pub(crate) static DEF_VIGNETTE: VideoEffectDef = VideoEffectDef {
    id: "color-vignette",
    kind: "vignette",
    name: "Vignette",
    category: "color-correction",
    description: "Darkens (negative Amount) or brightens the frame edges towards the chosen color.",
    disabled_category: false,
    controls: CTL_VIGNETTE,
};

static CTL_ROUNDED_CROP: &[EffectControl] = &[
    rng!("left", "Left", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("top", "Top", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("right", "Right", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("bottom", "Bottom", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!(
        "radius",
        "Roundness",
        40.0,
        0.0,
        400.0,
        1.0,
        Some("px"),
        true
    ),
    rng!("feather", "Feather", 0.0, 0.0, 200.0, 1.0, Some("px"), true),
    rng!(
        "border",
        "Border Width",
        0.0,
        0.0,
        200.0,
        1.0,
        Some("px"),
        true
    ),
    EffectControl {
        key: "borderColor",
        label: "Border Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ffffff"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
];
pub(crate) static DEF_ROUNDED_CROP: VideoEffectDef = VideoEffectDef {
    id: "image-control-rounded-crop",
    kind: "rounded-crop",
    name: "Rounded Crop",
    category: "image-control",
    description: "Crops the frame edges with rounded corners, feather and an optional border.",
    disabled_category: false,
    controls: CTL_ROUNDED_CROP,
};

static CTL_LEAVE_COLOR: &[EffectControl] = &[
    rng!(
        "amount",
        "Amount to Decolor",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "color",
        label: "Color To Leave",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ff0000"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "tolerance",
        "Tolerance",
        15.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "softness",
        "Edge Softness",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_LEAVE_COLOR: VideoEffectDef = VideoEffectDef {
    id: "image-leave-color",
    kind: "leave-color",
    name: "Leave Color",
    category: "image-control",
    description: "Keeps one color and decays everything else to luma.",
    disabled_category: false,
    controls: CTL_LEAVE_COLOR,
};

static CTL_CHANGE_TO_COLOR: &[EffectControl] = &[
    EffectControl {
        key: "from",
        label: "From",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ff0000"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "to",
        label: "To",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#0000ff"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "hueTolerance",
        "Hue Tolerance",
        5.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "softness",
        "Softness",
        50.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_CHANGE_TO_COLOR: VideoEffectDef = VideoEffectDef {
    id: "image-change-to-color",
    kind: "change-to-color",
    name: "Change to Color",
    category: "image-control",
    description: "Rotates hues near one color toward another.",
    disabled_category: false,
    controls: CTL_CHANGE_TO_COLOR,
};
