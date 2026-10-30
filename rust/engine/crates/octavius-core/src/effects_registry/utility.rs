//! Metadata overlays, timecode, strokes, and align utilities.
//!
//! Source-exact definitions matching TypeScript `video-effects.ts`.

use super::macros::*;
use crate::effects::{EffectControl, EffectControlType, EffectDefault, VideoEffectDef};

static CTL_STROKE: &[EffectControl] = &[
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
    rng!("width", "Width", 4.0, 0.0, 100.0, 1.0, Some("px"), true),
    EffectControl {
        key: "position",
        label: "Position",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("outside"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Outside", "outside"),
            ("Center", "center"),
            ("Inside", "inside"),
        ],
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
        key: "only",
        label: "Stroke Only",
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
pub(crate) static DEF_STROKE: VideoEffectDef = VideoEffectDef {
    id: "utility-stroke",
    kind: "stroke",
    name: "Stroke",
    category: "utility",
    description: "Solid outline around the layer's alpha, outside, centred or inside the edge.",
    disabled_category: false,
    controls: CTL_STROKE,
};

static CTL_CINEON_CONVERTER: &[EffectControl] = &[
    EffectControl {
        key: "conversion",
        label: "Conversion Type",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("logToLinear"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Log to Linear", "logToLinear"),
            ("Linear to Log", "linearToLog"),
            ("Log to Log", "logToLog"),
        ],
        animatable: false,
    },
    rng!(
        "black10",
        "10 Bit Black Point",
        95.0,
        0.0,
        1023.0,
        1.0,
        None,
        true
    ),
    rng!(
        "blackInternal",
        "Internal Black Point",
        0.0,
        0.0,
        255.0,
        1.0,
        None,
        true
    ),
    rng!(
        "white10",
        "10 Bit White Point",
        685.0,
        0.0,
        1023.0,
        1.0,
        None,
        true
    ),
    rng!(
        "whiteInternal",
        "Internal White Point",
        255.0,
        0.0,
        255.0,
        1.0,
        None,
        true
    ),
    rng!("gamma", "Gamma", 1.7, 0.1, 5.0, 0.01, None, true),
    rng!(
        "rolloff",
        "Highlight Rolloff",
        20.0,
        0.0,
        255.0,
        1.0,
        None,
        true
    ),
];
pub(crate) static DEF_CINEON_CONVERTER: VideoEffectDef = VideoEffectDef {
    id: "utility-cineon",
    kind: "cineon-converter",
    name: "Cineon Converter",
    category: "utility",
    description: "Kodak Cineon printing-density conversion between Log and Linear.",
    disabled_category: false,
    controls: CTL_CINEON_CONVERTER,
};

static CTL_CLONE: &[EffectControl] = &[
    rng!("columns", "Columns", 2.0, 1.0, 16.0, 1.0, None, false),
    rng!("rows", "Rows", 1.0, 1.0, 16.0, 1.0, None, false),
    rng!("gap", "Gap", 0.0, 0.0, 500.0, 1.0, Some("px"), true),
    EffectControl {
        key: "mirror",
        label: "Mirror Alternate",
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
pub(crate) static DEF_CLONE: VideoEffectDef = VideoEffectDef {
    id: "utility-clone",
    kind: "clone",
    name: "Clone",
    category: "utility",
    description: "Repeats the layer in a grid of tiles, optionally mirrored alternately.",
    disabled_category: false,
    controls: CTL_CLONE,
};

static CTL_AUTO_ALIGN: &[EffectControl] = &[
    EffectControl {
        key: "horizontal",
        label: "Horizontal Alignment",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("center"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("None", "none"),
            ("Left", "left"),
            ("Center", "center"),
            ("Right", "right"),
        ],
        animatable: false,
    },
    EffectControl {
        key: "vertical",
        label: "Vertical Alignment",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("center"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("None", "none"),
            ("Top", "top"),
            ("Center", "center"),
            ("Bottom", "bottom"),
        ],
        animatable: false,
    },
    rng!(
        "marginX",
        "Horizontal Margin",
        0.0,
        0.0,
        4000.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "marginY",
        "Vertical Margin",
        0.0,
        0.0,
        4000.0,
        1.0,
        Some("px"),
        true
    ),
];
pub(crate) static DEF_AUTO_ALIGN: VideoEffectDef = VideoEffectDef {
    id: "utility-auto-align",
    kind: "auto-align",
    name: "Auto Align",
    category: "utility",
    description: "Moves the layer's visible content to the chosen frame edge or centre.",
    disabled_category: false,
    controls: CTL_AUTO_ALIGN,
};

// ── Batch-8 text burn-in (vendor/adopted.rs `burn_text`) ──

static CTL_SIMPLE_TEXT: &[EffectControl] = &[
    EffectControl {
        key: "text",
        label: "Text",
        kind: EffectControlType::Text,
        default: EffectDefault::Str("Simple Text"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "positionX",
        "Position X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "positionY",
        "Position Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!("size", "Size", 64.0, 2.0, 300.0, 1.0, Some("px"), true),
    EffectControl {
        key: "alignment",
        label: "Alignment",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("center"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[("Left", "left"), ("Center", "center"), ("Right", "right")],
        animatable: false,
    },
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
        "backgroundOpacity",
        "Background Opacity",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_SIMPLE_TEXT: VideoEffectDef = VideoEffectDef {
    id: "utility-simple-text",
    kind: "simple-text",
    name: "Simple Text",
    category: "utility",
    description: "Single block of text burned into the clip.",
    disabled_category: false,
    controls: CTL_SIMPLE_TEXT,
};

static CTL_TIMECODE: &[EffectControl] = &[
    rng!(
        "positionX",
        "Position X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "positionY",
        "Position Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!("size", "Size", 15.0, 0.0, 100.0, 0.5, Some("%"), true),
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
];
pub(crate) static DEF_TIMECODE: VideoEffectDef = VideoEffectDef {
    id: "utility-timecode",
    kind: "timecode",
    name: "Timecode",
    category: "utility",
    description: "Sequence timecode burned into the clip.",
    disabled_category: false,
    controls: CTL_TIMECODE,
};

static CTL_CLIP_NAME: &[EffectControl] = &[
    rng!(
        "positionX",
        "Position X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "positionY",
        "Position Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!("size", "Size", 15.0, 0.0, 100.0, 0.5, Some("%"), true),
];
pub(crate) static DEF_CLIP_NAME: VideoEffectDef = VideoEffectDef {
    id: "utility-clip-name",
    kind: "clip-name",
    name: "Clip Name",
    category: "utility",
    description: "Owning clip's name burned into the frame.",
    disabled_category: false,
    controls: CTL_CLIP_NAME,
};

static CTL_METADATA_BURNIN: &[EffectControl] = &[
    EffectControl {
        key: "source",
        label: "Source",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("sequence-timecode"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Sequence Timecode", "sequence-timecode"),
            ("Clip Name", "clip-name"),
            ("Frame Number", "frame-number"),
        ],
        animatable: false,
    },
    EffectControl {
        key: "prefix",
        label: "Prefix",
        kind: EffectControlType::Text,
        default: EffectDefault::Str(""),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "alignment",
        label: "Alignment",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("bottom-center"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Bottom Center", "bottom-center"),
            ("Bottom Left", "bottom-left"),
            ("Bottom Right", "bottom-right"),
            ("Top Center", "top-center"),
            ("Top Left", "top-left"),
            ("Top Right", "top-right"),
            ("Custom Position", "custom"),
        ],
        animatable: false,
    },
    rng!(
        "positionX",
        "Position X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "positionY",
        "Position Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!("size", "Size", 6.0, 0.0, 100.0, 0.5, Some("%"), true),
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
    rng!("opacity", "Opacity", 60.0, 0.0, 100.0, 1.0, Some("%"), true),
];
pub(crate) static DEF_METADATA_BURNIN: VideoEffectDef = VideoEffectDef {
    id: "utility-metadata-burnin",
    kind: "metadata-burnin",
    name: "Metadata Burn-in",
    category: "utility",
    description: "Sequence timecode, clip name or frame number with a prefix.",
    disabled_category: false,
    controls: CTL_METADATA_BURNIN,
};
