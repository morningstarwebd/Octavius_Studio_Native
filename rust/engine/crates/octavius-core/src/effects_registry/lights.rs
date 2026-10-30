//! Glow, glint, rays, flares, and light leak effects.
//!
//! Source-exact definitions matching TypeScript `video-effects.ts`.

use super::macros::*;
use crate::effects::{EffectControl, EffectControlType, EffectDefault, VideoEffectDef};

// ── Wave 3 Batch 2 donor ports: lights (vendor/lights.rs) ──
// Control ids/defaults mirror data/video-effects.ts (donor 1:1).

static CTL_ECHO_GLOW: &[EffectControl] = &[
    rng!(
        "threshold",
        "Threshold",
        60.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!("echoes", "Echoes", 4.0, 1.0, 12.0, 1.0, None, true),
    rng!("radius", "Radius", 12.0, 0.0, 500.0, 1.0, Some("px"), true),
    rng!("spread", "Spread", 1.8, 1.0, 4.0, 0.05, None, true),
    rng!(
        "intensity",
        "Intensity",
        100.0,
        0.0,
        400.0,
        1.0,
        Some("%"),
        true
    ),
    rng!("decay", "Decay", 50.0, 0.0, 100.0, 1.0, Some("%"), true),
    EffectControl {
        key: "color",
        label: "Glow Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ffd999"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
];
pub(crate) static DEF_ECHO_GLOW: VideoEffectDef = VideoEffectDef {
    id: "lights-echo-glow",
    kind: "echo-glow",
    name: "Echo Glow",
    category: "lights",
    description: "Glow repeated in widening echoes that fade by decay.",
    disabled_category: false,
    controls: CTL_ECHO_GLOW,
};

static CTL_EDGE_GLOW: &[EffectControl] = &[
    rng!(
        "threshold",
        "Edge Threshold",
        20.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!("width", "Edge Width", 2.0, 0.0, 50.0, 0.5, Some("px"), true),
    rng!(
        "radius",
        "Glow Radius",
        10.0,
        0.0,
        500.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "intensity",
        "Intensity",
        150.0,
        0.0,
        400.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "color",
        label: "Glow Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#4dccff"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "only",
        label: "Glow Only",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(false),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
];
pub(crate) static DEF_EDGE_GLOW: VideoEffectDef = VideoEffectDef {
    id: "lights-edge-glow",
    kind: "edge-glow",
    name: "Edge Glow",
    category: "lights",
    description: "Coloured glow along the picture's edges.",
    disabled_category: false,
    controls: CTL_EDGE_GLOW,
};

static CTL_GLINT: &[EffectControl] = &[
    rng!(
        "threshold",
        "Threshold",
        75.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "rays",
        label: "Rays",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("4"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[("2", "2"), ("4", "4"), ("6", "6"), ("8", "8")],
        animatable: false,
    },
    rng!("length", "Length", 60.0, 0.0, 400.0, 1.0, Some("px"), true),
    rng!(
        "rotation",
        "Rotation",
        45.0,
        0.0,
        360.0,
        1.0,
        Some("°"),
        true
    ),
    rng!(
        "intensity",
        "Intensity",
        100.0,
        0.0,
        400.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "color",
        label: "Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ffffff"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "colorize",
        "Colorize",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_GLINT: VideoEffectDef = VideoEffectDef {
    id: "lights-glint",
    kind: "glint",
    name: "Glint",
    category: "lights",
    description: "Star streaks radiating from the brightest points.",
    disabled_category: false,
    controls: CTL_GLINT,
};

static CTL_LIGHT_LEAKS: &[EffectControl] = &[
    EffectControl {
        key: "c1",
        label: "Color 1",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ff731a"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "c2",
        label: "Color 2",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ff2659"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "intensity",
        "Intensity",
        70.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!("scale", "Scale", 100.0, 20.0, 400.0, 1.0, Some("%"), true),
    rng!(
        "direction",
        "Direction",
        30.0,
        0.0,
        360.0,
        1.0,
        Some("°"),
        true
    ),
    rng!("speed", "Speed", 1.0, 0.0, 5.0, 0.05, None, true),
    rng!("seed", "Seed", 0.0, 0.0, 9999.0, 1.0, None, false),
    EffectControl {
        key: "mode",
        label: "Blending Mode",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("screen"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[("Screen", "screen"), ("Add", "add"), ("Overlay", "overlay")],
        animatable: false,
    },
];
pub(crate) static DEF_LIGHT_LEAKS: VideoEffectDef = VideoEffectDef {
    id: "lights-light-leaks",
    kind: "light-leaks",
    name: "Light Leaks",
    category: "lights",
    description: "Drifting warm coloured light washes, animated by speed.",
    disabled_category: false,
    controls: CTL_LIGHT_LEAKS,
};

static CTL_RGB_SPLIT: &[EffectControl] = &[
    EffectControl {
        key: "mode",
        label: "Mode",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("linear"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[("Linear", "linear"), ("Radial", "radial")],
        animatable: false,
    },
    rng!("amount", "Amount", 10.0, 0.0, 100.0, 0.5, Some("px"), true),
    rng!("angle", "Angle", 0.0, 0.0, 360.0, 1.0, Some("°"), true),
    rng!(
        "centerX",
        "Center X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "centerY",
        "Center Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "blend",
        "Blend With Original",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_RGB_SPLIT: VideoEffectDef = VideoEffectDef {
    id: "lights-rgb-split",
    kind: "rgb-split",
    name: "RGB Split",
    category: "lights",
    description: "Red and blue sampled from opposite offsets, linear or radial.",
    disabled_category: false,
    controls: CTL_RGB_SPLIT,
};

static CTL_VOLUMETRIC_RAYS: &[EffectControl] = &[
    rng!(
        "centerX",
        "Source X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "centerY",
        "Source Y",
        25.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "threshold",
        "Threshold",
        60.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "length",
        "Ray Length",
        50.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "intensity",
        "Intensity",
        100.0,
        0.0,
        400.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "color",
        label: "Ray Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#fff2cc"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "only",
        label: "Rays Only",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(false),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
];
pub(crate) static DEF_VOLUMETRIC_RAYS: VideoEffectDef = VideoEffectDef {
    id: "lights-volumetric-rays",
    kind: "volumetric-rays",
    name: "Volumetric Rays",
    category: "lights",
    description: "Light shafts radiating from a source point.",
    disabled_category: false,
    controls: CTL_VOLUMETRIC_RAYS,
};

static CTL_WONDER_GLOW: &[EffectControl] = &[
    rng!(
        "threshold",
        "Threshold",
        60.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!("radius", "Radius", 25.0, 0.0, 200.0, 1.0, Some("px"), true),
    rng!(
        "intensity",
        "Intensity",
        100.0,
        0.0,
        400.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "saturation",
        "Saturation",
        100.0,
        0.0,
        200.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "useColor",
        label: "Use Glow Color",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(false),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "color",
        label: "Glow Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ffcc80"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "mode",
        label: "Blending Mode",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("add"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[("Add", "add"), ("Screen", "screen")],
        animatable: false,
    },
];
pub(crate) static DEF_WONDER_GLOW: VideoEffectDef = VideoEffectDef {
    id: "lights-wonder-glow",
    kind: "wonder-glow",
    name: "Wonder Glow",
    category: "lights",
    description: "Rich multi-scale glow with saturation and colour controls.",
    disabled_category: false,
    controls: CTL_WONDER_GLOW,
};

static CTL_LENS_FLARE: &[EffectControl] = &[
    rng!(
        "centerX",
        "Flare Center X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "centerY",
        "Flare Center Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "brightness",
        "Flare Brightness",
        100.0,
        0.0,
        300.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "blend",
        "Blend With Original",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "lensType",
        label: "Lens Type",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("zoom"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("50-300mm Zoom", "zoom"),
            ("35mm Prime", "prime35"),
            ("105mm Prime", "prime105"),
            ("Anamorphic", "anamorphic"),
        ],
        animatable: false,
    },
    EffectControl {
        key: "color",
        label: "Flare Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ffe6bf"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!("size", "Size", 100.0, 10.0, 300.0, 1.0, Some("%"), true),
    rng!("ghosts", "Ghosts", 3.0, 0.0, 8.0, 1.0, None, true),
];
pub(crate) static DEF_LENS_FLARE: VideoEffectDef = VideoEffectDef {
    id: "lights-lens-flare",
    kind: "lens-flare",
    name: "Lens Flare",
    category: "lights",
    description: "Core glow, halo, ghosts and streak for a lens type.",
    disabled_category: false,
    controls: CTL_LENS_FLARE,
};

static CTL_ALPHA_GLOW: &[EffectControl] = &[
    rng!("glow", "Glow", 30.0, 0.0, 100.0, 1.0, Some("px"), true),
    rng!(
        "brightness",
        "Brightness",
        252.0,
        0.0,
        255.0,
        1.0,
        None,
        true
    ),
    EffectControl {
        key: "startColor",
        label: "Start Color",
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
        key: "endColor",
        label: "End Color",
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
        key: "useEnd",
        label: "Use End Color",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(false),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "fadeOut",
        label: "Fade Out",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(true),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
];
pub(crate) static DEF_ALPHA_GLOW: VideoEffectDef = VideoEffectDef {
    id: "lights-alpha-glow",
    kind: "alpha-glow",
    name: "Alpha Glow",
    category: "lights",
    description: "Glows outward from transparency edges, fading between two colors.",
    disabled_category: false,
    controls: CTL_ALPHA_GLOW,
};
