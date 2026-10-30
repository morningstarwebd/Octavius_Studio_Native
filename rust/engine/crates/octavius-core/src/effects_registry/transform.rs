//! Motion presets, flips, crops, feathering, and 3D perspective transforms.
//!
//! Source-exact definitions matching TypeScript `video-effects.ts`.

use super::macros::*;
use crate::effects::{EffectControl, EffectControlType, EffectDefault, VideoEffectDef};

pub(crate) static DEF_HORIZONTAL_FLIP: VideoEffectDef = VideoEffectDef {
    id: "transform-hflip",
    kind: "horizontal-flip",
    name: "Horizontal Flip",
    category: "transform",
    description: "Mirrors the image left to right without resampling loss.",
    disabled_category: false,
    controls: &[],
};

pub(crate) static DEF_VERTICAL_FLIP: VideoEffectDef = VideoEffectDef {
    id: "transform-vflip",
    kind: "vertical-flip",
    name: "Vertical Flip",
    category: "transform",
    description: "Mirrors the image top to bottom without resampling loss.",
    disabled_category: false,
    controls: &[],
};

static CTL_LONG_SHADOW: &[EffectControl] = &[
    rng!("angle", "Angle", 135.0, 0.0, 360.0, 1.0, Some("°"), true),
    rng!("length", "Length", 100.0, 0.0, 600.0, 1.0, Some("px"), true),
    EffectControl {
        key: "color",
        label: "Shadow Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#000000"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!("opacity", "Opacity", 50.0, 0.0, 100.0, 1.0, Some("%"), true),
    EffectControl {
        key: "fade",
        label: "Fade",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(true),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    EffectControl {
        key: "only",
        label: "Shadow Only",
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
pub(crate) static DEF_LONG_SHADOW: VideoEffectDef = VideoEffectDef {
    id: "perspective-long-shadow",
    kind: "long-shadow",
    name: "Long Shadow",
    category: "perspective",
    description: "Extruded, optionally fading shadow behind the layer's alpha.",
    disabled_category: false,
    controls: CTL_LONG_SHADOW,
};

static CTL_DROP_SHADOW: &[EffectControl] = &[
    EffectControl {
        key: "color",
        label: "Shadow Color",
        kind: EffectControlType::Color,
        default: EffectDefault::Str("#000000"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!("opacity", "Opacity", 50.0, 0.0, 100.0, 1.0, Some("%"), true),
    rng!(
        "direction",
        "Direction",
        135.0,
        0.0,
        360.0,
        1.0,
        Some("°"),
        true
    ),
    rng!(
        "distance",
        "Distance",
        5.0,
        0.0,
        120.0,
        0.5,
        Some("px"),
        true
    ),
    rng!(
        "softness",
        "Softness",
        0.0,
        0.0,
        250.0,
        1.0,
        Some("px"),
        true
    ),
    EffectControl {
        key: "only",
        label: "Shadow Only",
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
pub(crate) static DEF_DROP_SHADOW: VideoEffectDef = VideoEffectDef {
    id: "perspective-drop-shadow",
    kind: "drop-shadow",
    name: "Drop Shadow",
    category: "perspective",
    description: "Translated, tinted, softened copy of the alpha under the layer.",
    disabled_category: false,
    controls: CTL_DROP_SHADOW,
};

static CTL_BASIC_3D: &[EffectControl] = &[
    rng!("swivel", "Swivel", 0.0, -90.0, 90.0, 0.5, Some("°"), true),
    rng!("tilt", "Tilt", 0.0, -90.0, 90.0, 0.5, Some("°"), true),
    rng!(
        "distance",
        "Distance to Image",
        0.0,
        -100.0,
        100.0,
        1.0,
        None,
        true
    ),
];
pub(crate) static DEF_BASIC_3D: VideoEffectDef = VideoEffectDef {
    id: "perspective-basic-3d",
    kind: "basic-3d",
    name: "Basic 3D",
    category: "perspective",
    description: "Inverse-perspective swivel and tilt of the layer in 3D.",
    disabled_category: false,
    controls: CTL_BASIC_3D,
};

// ── Transform presets (vendor/transform.rs) ──
// Control ids/defaults mirror data/video-effects.ts (donor 1:1).

static CTL_GROW: &[EffectControl] = &[
    rng!(
        "from",
        "Scale From",
        100.0,
        1.0,
        1000.0,
        0.1,
        Some("%"),
        true
    ),
    rng!("to", "Scale To", 120.0, 1.0, 1000.0, 0.1, Some("%"), true),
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
    easing_ctl!(),
];
pub(crate) static DEF_GROW: VideoEffectDef = VideoEffectDef {
    id: "transform-grow",
    kind: "grow",
    name: "Grow",
    category: "transform",
    description: "Scales the clip across its length, from Scale From to Scale To.",
    disabled_category: false,
    controls: CTL_GROW,
};

static CTL_SHRINK: &[EffectControl] = &[
    rng!(
        "from",
        "Scale From",
        120.0,
        1.0,
        1000.0,
        0.1,
        Some("%"),
        true
    ),
    rng!("to", "Scale To", 100.0, 1.0, 1000.0, 0.1, Some("%"), true),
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
    easing_ctl!(),
];
pub(crate) static DEF_SHRINK: VideoEffectDef = VideoEffectDef {
    id: "transform-shrink",
    kind: "shrink",
    name: "Shrink",
    category: "transform",
    description: "Scales the clip down across its length, from Scale From to Scale To.",
    disabled_category: false,
    controls: CTL_SHRINK,
};

static CTL_MOVE_FX: &[EffectControl] = &[
    rng!(
        "fromX",
        "Offset From X",
        -100.0,
        -2000.0,
        2000.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "fromY",
        "Offset From Y",
        0.0,
        -2000.0,
        2000.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "toX",
        "Offset To X",
        0.0,
        -2000.0,
        2000.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "toY",
        "Offset To Y",
        0.0,
        -2000.0,
        2000.0,
        1.0,
        Some("px"),
        true
    ),
    EffectControl {
        key: "easing",
        label: "Easing",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("ease-in-out"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Linear", "linear"),
            ("Ease In", "ease-in"),
            ("Ease Out", "ease-out"),
            ("Ease In and Out", "ease-in-out"),
        ],
        animatable: false,
    },
    rng!(
        "motionBlur",
        "Motion Blur",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
];
pub(crate) static DEF_MOVE_FX: VideoEffectDef = VideoEffectDef {
    id: "transform-move",
    kind: "move",
    name: "Move",
    category: "transform",
    description: "Slides the clip from Offset From to Offset To with optional motion blur.",
    disabled_category: false,
    controls: CTL_MOVE_FX,
};

static CTL_SPIN: &[EffectControl] = &[
    rng!(
        "amount",
        "Rotation Amount",
        360.0,
        -720.0,
        720.0,
        0.1,
        Some("°"),
        true
    ),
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
    EffectControl {
        key: "easing",
        label: "Easing",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("ease-in-out"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Linear", "linear"),
            ("Ease In", "ease-in"),
            ("Ease Out", "ease-out"),
            ("Ease In and Out", "ease-in-out"),
        ],
        animatable: false,
    },
    rng!("scale", "Scale", 100.0, 1.0, 1000.0, 0.1, Some("%"), true),
];
pub(crate) static DEF_SPIN: VideoEffectDef = VideoEffectDef {
    id: "transform-spin",
    kind: "spin",
    name: "Spin",
    category: "transform",
    description: "Rotates the clip across its length with optional scale.",
    disabled_category: false,
    controls: CTL_SPIN,
};

static CTL_WIGGLE: &[EffectControl] = &[
    rng!(
        "frequency",
        "Frequency",
        2.0,
        0.0,
        10.0,
        0.1,
        Some("Hz"),
        true
    ),
    rng!(
        "amount",
        "Position Amount",
        20.0,
        0.0,
        200.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "rotation",
        "Rotation Amount",
        0.0,
        0.0,
        45.0,
        0.1,
        Some("°"),
        true
    ),
    rng!(
        "scale",
        "Scale Amount",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    EffectControl {
        key: "dimensions",
        label: "Dimensions",
        kind: EffectControlType::Select,
        default: EffectDefault::Str("both"),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[
            ("Horizontal and Vertical", "both"),
            ("Horizontal", "horizontal"),
            ("Vertical", "vertical"),
        ],
        animatable: false,
    },
    rng!("seed", "Seed", 0.0, 0.0, 9999.0, 1.0, None, false),
];
pub(crate) static DEF_WIGGLE: VideoEffectDef = VideoEffectDef {
    id: "transform-wiggle",
    kind: "wiggle",
    name: "Wiggle",
    category: "transform",
    description: "Smooth random jitter of position, rotation and scale.",
    disabled_category: false,
    controls: CTL_WIGGLE,
};

static CTL_CAMERA_SHAKE: &[EffectControl] = &[
    rng!(
        "amount",
        "Position Amount",
        20.0,
        0.0,
        200.0,
        1.0,
        Some("px"),
        true
    ),
    rng!(
        "rotation",
        "Rotation Amount",
        1.0,
        0.0,
        10.0,
        0.1,
        Some("°"),
        true
    ),
    rng!("zoom", "Zoom Amount", 5.0, 0.0, 100.0, 1.0, Some("%"), true),
    rng!(
        "frequency",
        "Frequency",
        4.0,
        0.1,
        20.0,
        0.1,
        Some("Hz"),
        true
    ),
    rng!("complexity", "Complexity", 3.0, 1.0, 6.0, 1.0, None, true),
    rng!(
        "motionBlur",
        "Motion Blur",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("%"),
        true
    ),
    rng!("seed", "Seed", 0.0, 0.0, 9999.0, 1.0, None, false),
];
pub(crate) static DEF_CAMERA_SHAKE: VideoEffectDef = VideoEffectDef {
    id: "transform-camera-shake",
    kind: "camera-shake",
    name: "Camera Shake",
    category: "transform",
    description: "Layered smooth noise on position, rotation and zoom with optional motion blur.",
    disabled_category: false,
    controls: CTL_CAMERA_SHAKE,
};

static CTL_ROTATE_3D: &[EffectControl] = &[
    rng!(
        "rotX",
        "X Rotation",
        0.0,
        -180.0,
        180.0,
        0.5,
        Some("°"),
        true
    ),
    rng!(
        "rotY",
        "Y Rotation",
        0.0,
        -180.0,
        180.0,
        0.5,
        Some("°"),
        true
    ),
    rng!(
        "rotZ",
        "Z Rotation",
        0.0,
        -180.0,
        180.0,
        0.5,
        Some("°"),
        true
    ),
    rng!(
        "perspective",
        "Perspective",
        50.0,
        0.0,
        100.0,
        1.0,
        None,
        true
    ),
    rng!("z", "Z Position", 0.0, -2000.0, 2000.0, 10.0, None, true),
    EffectControl {
        key: "hideBack",
        label: "Hide Back Face",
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
pub(crate) static DEF_ROTATE_3D: VideoEffectDef = VideoEffectDef {
    id: "transform-rotate-3d",
    kind: "rotate-3d",
    name: "3D Rotate",
    category: "transform",
    description: "Inverse-perspective rotation in 3D with a hide-back-face option.",
    disabled_category: false,
    controls: CTL_ROTATE_3D,
};

static CTL_SPACER: &[EffectControl] = &[
    rng!("left", "Left", 40.0, 0.0, 400.0, 1.0, Some("px"), true),
    rng!("top", "Top", 40.0, 0.0, 400.0, 1.0, Some("px"), true),
    rng!("right", "Right", 40.0, 0.0, 400.0, 1.0, Some("px"), true),
    rng!("bottom", "Bottom", 40.0, 0.0, 400.0, 1.0, Some("px"), true),
    EffectControl {
        key: "uniform",
        label: "Uniform Spacing",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(true),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "radius",
        "Corner Radius",
        0.0,
        0.0,
        200.0,
        1.0,
        Some("px"),
        true
    ),
    EffectControl {
        key: "fill",
        label: "Fill Background",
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
        label: "Background Color",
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
pub(crate) static DEF_SPACER: VideoEffectDef = VideoEffectDef {
    id: "transform-spacer",
    kind: "spacer",
    name: "Spacer",
    category: "transform",
    description:
        "Insets the clip inside margins with rounded corners and an optional background fill.",
    disabled_category: false,
    controls: CTL_SPACER,
};

// ── Batch-6 gpufx adoptions (vendor/adopted.rs: crop, edge-feather,
// leave-color, change-to-color, transform) ──

static CTL_CROP: &[EffectControl] = &[
    rng!("left", "Left", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("top", "Top", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("right", "Right", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    rng!("bottom", "Bottom", 0.0, 0.0, 100.0, 0.5, Some("%"), true),
    EffectControl {
        key: "zoom",
        label: "Zoom",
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
        "feather",
        "Edge Feather",
        0.0,
        0.0,
        100.0,
        1.0,
        Some("px"),
        true
    ),
];
pub(crate) static DEF_CROP: VideoEffectDef = VideoEffectDef {
    id: "transform-crop",
    kind: "crop",
    name: "Crop",
    category: "transform",
    description: "Crops the frame edges with feather, optionally zooming to fill.",
    disabled_category: false,
    controls: CTL_CROP,
};

static CTL_EDGE_FEATHER: &[EffectControl] = &[rng!(
    "amount",
    "Amount",
    0.0,
    0.0,
    100.0,
    1.0,
    Some("%"),
    true
)];
pub(crate) static DEF_EDGE_FEATHER: VideoEffectDef = VideoEffectDef {
    id: "transform-edge-feather",
    kind: "edge-feather",
    name: "Edge Feather",
    category: "transform",
    description: "Softens the frame edges toward transparency.",
    disabled_category: false,
    controls: CTL_EDGE_FEATHER,
};

static CTL_TRANSFORM_FX: &[EffectControl] = &[
    rng!(
        "anchorX",
        "Anchor X",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "anchorY",
        "Anchor Y",
        50.0,
        0.0,
        100.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "positionX",
        "Position X",
        50.0,
        -100.0,
        200.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "positionY",
        "Position Y",
        50.0,
        -100.0,
        200.0,
        0.5,
        Some("%"),
        true
    ),
    EffectControl {
        key: "uniformScale",
        label: "Uniform Scale",
        kind: EffectControlType::Toggle,
        default: EffectDefault::Bool(true),
        min: None,
        max: None,
        step: None,
        unit: None,
        options: &[],
        animatable: false,
    },
    rng!(
        "scaleWidth",
        "Scale Width",
        100.0,
        0.0,
        600.0,
        0.5,
        Some("%"),
        true
    ),
    rng!(
        "scaleHeight",
        "Scale Height",
        100.0,
        0.0,
        600.0,
        0.5,
        Some("%"),
        true
    ),
    rng!("skew", "Skew", 0.0, -70.0, 70.0, 0.5, Some("°"), true),
    rng!(
        "skewAxis",
        "Skew Axis",
        0.0,
        -180.0,
        180.0,
        0.5,
        Some("°"),
        true
    ),
    rng!(
        "rotation",
        "Rotation",
        0.0,
        -360.0,
        360.0,
        0.5,
        Some("°"),
        true
    ),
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
pub(crate) static DEF_TRANSFORM_FX: VideoEffectDef = VideoEffectDef {
    id: "transform-fx",
    kind: "transform",
    name: "Transform",
    category: "transform",
    description: "Anchor, position, scale, skew, rotation and opacity in one effect.",
    disabled_category: false,
    controls: CTL_TRANSFORM_FX,
};
