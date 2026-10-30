//! Artistic stylization, mosaic, strobe, edges, and texture effects.
//!
//! Source-exact definitions matching TypeScript `video-effects.ts`.

use super::macros::*;
use crate::effects::{EffectControl, EffectControlType, EffectDefault, VideoEffectDef};

static CTL_POSTERIZE: &[EffectControl] = &[EffectControl {
    key: "levels",
    label: "Levels",
    kind: EffectControlType::Range,
    default: EffectDefault::Num(6.0),
    min: Some(2.0),
    max: Some(64.0),
    step: Some(1.0),
    unit: None,
    options: &[],
    animatable: true,
}];
pub(crate) static DEF_POSTERIZE: VideoEffectDef = VideoEffectDef {
    id: "stylize-posterize",
    kind: "posterize",
    name: "Posterize",
    category: "stylize",
    description: "Reduces the number of tonal levels in each color channel.",
    disabled_category: false,
    controls: CTL_POSTERIZE,
};

static CTL_SEPIA: &[EffectControl] = &[EffectControl {
    key: "amount",
    label: "Amount",
    kind: EffectControlType::Range,
    default: EffectDefault::Num(100.0),
    min: Some(0.0),
    max: Some(100.0),
    step: Some(1.0),
    unit: Some("%"),
    options: &[],
    animatable: true,
}];
pub(crate) static DEF_SEPIA: VideoEffectDef = VideoEffectDef {
    id: "stylize-sepia",
    kind: "sepia",
    name: "Sepia",
    category: "stylize",
    description: "Applies a warm, vintage brown tone to the clip.",
    disabled_category: false,
    controls: CTL_SEPIA,
};

// ── Wave 3 donor ports: stylize + stroke (vendor/stylize.rs) ──
// Control ids/defaults mirror data/video-effects.ts (donor 1:1).

static CTL_BRUSH_STROKES: &[EffectControl] = &[
    rng!(
        "angle",
        "Stroke Angle",
        135.0,
        0.0,
        360.0,
        1.0,
        Some("°"),
        true
    ),
    rng!("size", "Brush Size", 2.0, 0.0, 5.0, 0.1, None, true),
    rng!("length", "Stroke Length", 10.0, 0.0, 40.0, 1.0, None, true),
    rng!("density", "Stroke Density", 1.0, 0.0, 2.0, 0.01, None, true),
    rng!(
        "randomness",
        "Stroke Randomness",
        1.0,
        0.0,
        2.0,
        0.01,
        None,
        true
    ),
    EffectControl {
        key: "surface",
        label: "Paint Surface",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("original"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Paint On Original Image", "original"),
            ("Paint On Transparent", "transparent"),
            ("Paint On White", "white"),
            ("Paint On Black", "black"),
        ],
        animatable: false,
    },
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
pub(crate) static DEF_BRUSH_STROKES: VideoEffectDef = VideoEffectDef {
    id: "stylize-brush-strokes",
    kind: "brush-strokes",
    name: "Brush Strokes",
    category: "stylize",
    description: "Painterly directional strokes with bristle texture and paint-surface modes.",
    disabled_category: false,
    controls: CTL_BRUSH_STROKES,
};

static CTL_COLOR_EMBOSS: &[EffectControl] = &[
    rng!(
        "direction",
        "Direction",
        45.0,
        0.0,
        360.0,
        1.0,
        Some("°"),
        true
    ),
    rng!("relief", "Relief", 1.0, 0.0, 10.0, 0.05, None, true),
    rng!(
        "contrast",
        "Contrast",
        100.0,
        0.0,
        500.0,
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
];
pub(crate) static DEF_COLOR_EMBOSS: VideoEffectDef = VideoEffectDef {
    id: "stylize-color-emboss",
    kind: "color-emboss",
    name: "Color Emboss",
    category: "stylize",
    description: "Emboss relief that keeps the picture's colours.",
    disabled_category: false,
    controls: CTL_COLOR_EMBOSS,
};

static CTL_ROUGHEN_EDGES: &[EffectControl] = &[
    EffectControl {
        key: "edgeType",
        label: "Edge Type",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("roughen"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Roughen", "roughen"),
            ("Roughen Color", "roughen-color"),
            ("Cut", "cut"),
            ("Spiky", "spiky"),
            ("Rusty", "rusty"),
            ("Rusty Color", "rusty-color"),
            ("Photocopy", "photocopy"),
            ("Photocopy Color", "photocopy-color"),
        ],
        animatable: false,
    },
    EffectControl {
        key: "edgeColor",
        label: "Edge Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#cc8033"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!("border", "Border", 8.0, 0.0, 500.0, 1.0, Some("px"), true),
    rng!(
        "sharpness",
        "Edge Sharpness",
        1.0,
        0.0,
        10.0,
        0.1,
        None,
        true
    ),
    rng!(
        "influence",
        "Fractal Influence",
        1.0,
        0.0,
        1.0,
        0.01,
        None,
        true
    ),
    rng!("scale", "Scale", 100.0, 10.0, 1000.0, 0.1, Some("%"), true),
    rng!(
        "stretch",
        "Stretch Width or Height",
        0.0,
        -10.0,
        10.0,
        0.05,
        None,
        true
    ),
    rng!(
        "offsetX",
        "Turbulence Offset X",
        0.0,
        -2000.0,
        2000.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "offsetY",
        "Turbulence Offset Y",
        0.0,
        -2000.0,
        2000.0,
        1.0,
        Some("px"),
        true
    ),
    rng!("complexity", "Complexity", 2.0, 1.0, 10.0, 1.0, None, true),
    rng!(
        "evolution",
        "Evolution",
        0.0,
        0.0,
        360.0,
        1.0,
        Some("°"),
        true
    ),
    rng!("seed", "Seed", 0.0, 0.0, 9999.0, 1.0, None, false),
];
pub(crate) static DEF_ROUGHEN_EDGES: VideoEffectDef = VideoEffectDef {
    id: "stylize-roughen-edges",
    kind: "roughen-edges",
    name: "Roughen Edges",
    category: "stylize",
    description: "Fractal-eroded alpha edges: roughen, cut, spiky, rusty and photocopy modes.",
    disabled_category: false,
    controls: CTL_ROUGHEN_EDGES,
};

static CTL_MOSAIC: &[EffectControl] = &[
    rng!(
        "horizontal",
        "Horizontal Blocks",
        10.0,
        1.0,
        200.0,
        1.0,
        None,
        true
    ),
    rng!(
        "vertical",
        "Vertical Blocks",
        10.0,
        1.0,
        200.0,
        1.0,
        None,
        true
    ),
    rng!(
        "softness",
        "Softness",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_MOSAIC: VideoEffectDef = VideoEffectDef {
    id: "stylize-mosaic",
    kind: "mosaic",
    name: "Mosaic",
    category: "stylize",
    description: "Solid-block pixelation with optional soft interpolation between block colours.",
    disabled_category: false,
    controls: CTL_MOSAIC,
};

static CTL_FIND_EDGES: &[EffectControl] = &[
    EffectControl {
        key: "invert",
        label: "Invert",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(false),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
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
pub(crate) static DEF_FIND_EDGES: VideoEffectDef = VideoEffectDef {
    id: "stylize-find-edges",
    kind: "find-edges",
    name: "Find Edges",
    category: "stylize",
    description: "Sobel edge magnitude rendered as grayscale, with invert and blend.",
    disabled_category: false,
    controls: CTL_FIND_EDGES,
};

static CTL_STROBE: &[EffectControl] = &[
    EffectControl {
        key: "color",
        label: "Strobe Color",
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
        "blend",
        "Blend With Original",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "duration",
        "Strobe Duration (secs)",
        0.05,
        0.0,
        1.0,
        0.01,
        None,
        true
    ),
    rng!(
        "period",
        "Strobe Period (secs)",
        0.5,
        0.0,
        2.0,
        0.01,
        None,
        true
    ),
];
pub(crate) static DEF_STROBE: VideoEffectDef = VideoEffectDef {
    id: "stylize-strobe",
    kind: "strobe",
    name: "Strobe Light",
    category: "stylize",
    description: "Recolours the frame while the strobe gate is open, on a fixed period.",
    disabled_category: false,
    controls: CTL_STROBE,
};

static CTL_GLOW: &[EffectControl] = &[
    EffectControl {
        key: "amount",
        label: "Amount",
        kind: EffectControlType::Range,
        default: EffectDefault::Num(20.0),
        min: Some(0.0),
        max: Some(100.0),
        step: Some(1.0),
        unit: Some("%"),
        options: &[],
        animatable: true,
    },
    EffectControl {
        key: "radius",
        label: "Radius",
        kind: EffectControlType::Range,
        default: EffectDefault::Num(10.0),
        min: Some(0.0),
        max: Some(50.0),
        step: Some(1.0),
        unit: Some("px"),
        options: &[],
        animatable: true,
    },
];
pub(crate) static DEF_GLOW: VideoEffectDef = VideoEffectDef {
    id: "stylize-glow",
    kind: "glow",
    name: "Glow",
    category: "stylize",
    description: "Soft diffuse glow that brightens highlights.",
    disabled_category: false,
    controls: CTL_GLOW,
};

static CTL_NOISE: &[EffectControl] = &[
    rng!("amount", "Amount", 10.0, 0.0, 100.0, 1.0, Some("%"), true),
    EffectControl {
        key: "color",
        label: "Use Color Noise",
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
        key: "clip",
        label: "Clipping",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(false),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "grainSize",
        "Grain Size",
        1.0,
        1.0,
        10.0,
        1.0,
        Some("px"),
        true
    ),
];
pub(crate) static DEF_NOISE: VideoEffectDef = VideoEffectDef {
    id: "noise-grain-noise",
    kind: "noise",
    name: "Noise",
    category: "noise-grain",
    description: "Per-frame random film grain in display space, with optional color.",
    disabled_category: false,
    controls: CTL_NOISE,
};

static CTL_REPLICATE: &[EffectControl] = &[rng!("count", "Count", 2.0, 2.0, 16.0, 1.0, None, true)];
pub(crate) static DEF_REPLICATE: VideoEffectDef = VideoEffectDef {
    id: "stylize-replicate",
    kind: "replicate",
    name: "Replicate",
    category: "stylize",
    description: "Tiles the layer into a grid of shrunken copies.",
    disabled_category: false,
    controls: CTL_REPLICATE,
};

static CTL_PAINT_BUCKET: &[EffectControl] = &[
    rng!(
        "pointX",
        "Fill Point X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "pointY",
        "Fill Point Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    EffectControl {
        key: "selector",
        label: "Fill Selector",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("color-alpha"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Color & Alpha", "color-alpha"),
            ("Straight Color", "straight-color"),
            ("Transparency", "transparency"),
            ("Opacity", "opacity"),
        ],
        animatable: false,
    },
    rng!("tolerance", "Tolerance", 10.0, 0.0, 100.0, 1.0, None, true),
    EffectControl {
        key: "invert",
        label: "Invert Fill",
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
        label: "Color",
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
        "opacity",
        "Opacity",
        100.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "mode",
        label: "Blending Mode",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("normal"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Normal", "normal"),
            ("Behind", "behind"),
            ("Add", "add"),
            ("Multiply", "multiply"),
            ("Screen", "screen"),
        ],
        animatable: false,
    },
];
pub(crate) static DEF_PAINT_BUCKET: VideoEffectDef = VideoEffectDef {
    id: "stylize-paint-bucket",
    kind: "paint-bucket",
    name: "Paint Bucket",
    category: "stylize",
    description: "Flood-fills a similar-color region from a fill point.",
    disabled_category: false,
    controls: CTL_PAINT_BUCKET,
};

static CTL_BEVEL_ALPHA: &[EffectControl] = &[
    rng!(
        "thickness",
        "Thickness",
        2.0,
        0.0,
        50.0,
        0.5,
        Some("px"),
        true
    ),
    rng!("angle", "Angle", -60.0, -180.0, 180.0, 1.0, Some("°"), true),
    rng!(
        "intensity",
        "Intensity",
        40.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_BEVEL_ALPHA: VideoEffectDef = VideoEffectDef {
    id: "stylize-bevel-alpha",
    kind: "bevel-alpha",
    name: "Bevel Alpha",
    category: "stylize",
    description: "Embosses transparency edges with directional shading.",
    disabled_category: false,
    controls: CTL_BEVEL_ALPHA,
};

static CTL_BLOCK_DISSOLVE: &[EffectControl] = &[
    rng!(
        "completion",
        "Transition Completion",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "blockW",
        "Block Width",
        1.0,
        1.0,
        200.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "blockH",
        "Block Height",
        1.0,
        1.0,
        200.0,
        1.0,
        Some("px"),
        true
    ),
    rng!("feather", "Feather", 0.0, 0.0, 20.0, 0.5, Some("px"), true),
    EffectControl {
        key: "soft",
        label: "Soft Edges (Best Quality)",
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
pub(crate) static DEF_BLOCK_DISSOLVE: VideoEffectDef = VideoEffectDef {
    id: "stylize-block-dissolve",
    kind: "block-dissolve",
    name: "Block Dissolve",
    category: "stylize",
    description: "Random blocks vanish as completion rises.",
    disabled_category: false,
    controls: CTL_BLOCK_DISSOLVE,
};

static CTL_LIGHTNING: &[EffectControl] = &[
    rng!("startX", "Start X", 10.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("startY", "Start Y", 10.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("endX", "End X", 90.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("endY", "End Y", 90.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("segments", "Segments", 7.0, 1.0, 40.0, 1.0, None, true),
    rng!("amplitude", "Amplitude", 10.0, 0.0, 100.0, 1.0, None, true),
    rng!("detail", "Detail Level", 2.0, 0.0, 6.0, 1.0, None, true),
    rng!(
        "detailAmplitude",
        "Detail Amplitude",
        0.3,
        0.0,
        1.0,
        0.05,
        None,
        true
    ),
    rng!("branching", "Branching", 0.3, 0.0, 1.0, 0.05, None, true),
    rng!("speed", "Speed", 10.0, 0.0, 100.0, 1.0, None, true),
    rng!("width", "Width", 10.0, 0.5, 60.0, 0.5, Some("px"), true),
    rng!("core", "Core Width", 0.4, 0.0, 1.0, 0.05, None, true),
    EffectControl {
        key: "outside",
        label: "Outside Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#594dff"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "inside",
        label: "Inside Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#ffffff"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!("seed", "Random Seed", 0.0, 0.0, 1000.0, 1.0, None, true),
    EffectControl {
        key: "mode",
        label: "Blending Mode",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("add"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Normal", "normal"),
            ("Add", "add"),
            ("Screen", "screen"),
            ("Multiply", "multiply"),
            ("Overlay", "overlay"),
        ],
        animatable: false,
    },
];
pub(crate) static DEF_LIGHTNING: VideoEffectDef = VideoEffectDef {
    id: "stylize-lightning",
    kind: "lightning",
    name: "Lightning",
    category: "stylize",
    description: "Seeded, re-striking bolt with branches, glow and core colors.",
    disabled_category: false,
    controls: CTL_LIGHTNING,
};

static CTL_LINEAR_WIPE: &[EffectControl] = &[
    rng!(
        "completion",
        "Transition Completion",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!(
        "angle",
        "Wipe Angle",
        90.0,
        0.0,
        360.0,
        1.0,
        Some("°"),
        true
    ),
    rng!("feather", "Feather", 0.0, 0.0, 400.0, 1.0, Some("px"), true),
];
pub(crate) static DEF_LINEAR_WIPE: VideoEffectDef = VideoEffectDef {
    id: "stylize-linear-wipe",
    kind: "linear-wipe",
    name: "Linear Wipe",
    category: "stylize",
    description: "Directional reveal by completion with feather.",
    disabled_category: false,
    controls: CTL_LINEAR_WIPE,
};
