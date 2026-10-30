//! GENERATED video effects registry.
//!
//! Source-exact transcription of `video-effects/base-catalog.ts` +
//! `video-effects/categories/*` (`VIDEO_EFFECTS_BASE` order, 120 of 122
//! entries — `posterize-time` and `echo` are temporal and evaluated per frame
//! in export rather than the per-pixel registry).

pub mod adjust;
pub mod blur;
pub mod color;
pub mod distort;
pub mod film_impact;
pub mod generate;
pub mod keying;
pub mod lights;
pub mod macros;
pub mod stylize;
pub mod transform;
pub mod utility;

pub(crate) use adjust::*;
pub(crate) use blur::*;
pub(crate) use color::*;
pub(crate) use distort::*;
pub(crate) use film_impact::*;
pub(crate) use generate::*;
pub(crate) use keying::*;
pub(crate) use lights::*;
pub(crate) use stylize::*;
pub(crate) use transform::*;
pub(crate) use utility::*;

use crate::effects::VideoEffectDef;

pub static VIDEO_EFFECTS: &[&VideoEffectDef] = &[
    &DEF_EXTRACT,
    &DEF_LEVELS,
    &DEF_LIGHTING_EFFECTS,
    &DEF_PROCAMP,
    &DEF_CAMERA_BLUR,
    &DEF_DIRECTIONAL_BLUR,
    &DEF_GAUSSIAN_BLUR,
    &DEF_SHARPEN,
    &DEF_UNSHARP_MASK,
    &DEF_BOKEH_BLUR,
    &DEF_CHANNEL_BLUR,
    &DEF_COMPOUND_BLUR,
    &DEF_FOCUS_BLUR,
    &DEF_BLACK_WHITE,
    &DEF_COLOR_PASS,
    &DEF_GAMMA_CORRECTION,
    &DEF_CHANNEL_MIX,
    &DEF_COLOR_REPLACE,
    &DEF_ASC_CDL,
    &DEF_BRIGHTNESS_EFFECT,
    &DEF_CONTRAST_EFFECT,
    &DEF_SATURATION_EFFECT,
    &DEF_BRIGHTNESS_CONTRAST,
    &DEF_COLOR_BALANCE,
    &DEF_LUMETRI_COLOR,
    &DEF_TINT,
    &DEF_LEAVE_COLOR,
    &DEF_CHANGE_TO_COLOR,
    &DEF_ULTRA_KEY,
    &DEF_COLOR_KEY,
    &DEF_LUMA_KEY,
    &DEF_ALPHA_ADJUST,
    &DEF_LOGO_CUTOUT,
    &DEF_HORIZONTAL_FLIP,
    &DEF_VERTICAL_FLIP,
    &DEF_LENS_DISTORTION,
    &DEF_MAGNIFY,
    &DEF_MIRROR,
    &DEF_OFFSET,
    &DEF_SPHERIZE,
    &DEF_TURBULENT_DISPLACE,
    &DEF_TWIRL,
    &DEF_WAVE_WARP,
    &DEF_CORNER_PIN,
    &DEF_FI_ALPHA_FX,
    &DEF_FI_BLUR_FX,
    &DEF_FI_VIGNETTE_FX,
    &DEF_FI_MOSAIC_FX,
    &DEF_FI_ROUNDED_CROP_FX,
    &DEF_FI_STROKE_FX,
    &DEF_FI_LONG_SHADOW_FX,
    &DEF_FI_RGB_SPLIT_FX,
    &DEF_FI_EDGE_GLOW_FX,
    &DEF_FI_ECHO_GLOW_FX,
    &DEF_FI_BOKEH_BLUR_FX,
    &DEF_FI_FOCUS_BLUR_FX,
    &DEF_FI_GLINT_FX,
    &DEF_FI_LIGHT_LEAKS_FX,
    &DEF_FI_VOLUMETRIC_RAYS_FX,
    &DEF_FI_WONDER_GLOW_FX,
    &DEF_FI_CAMERA_SHAKE_FX,
    &DEF_POSTERIZE,
    &DEF_SEPIA,
    &DEF_BRUSH_STROKES,
    &DEF_COLOR_EMBOSS,
    &DEF_ROUGHEN_EDGES,
    &DEF_MOSAIC,
    &DEF_FIND_EDGES,
    &DEF_STROBE,
    &DEF_STROKE,
    &DEF_GLOW,
    &DEF_INVERT,
    &DEF_MEDIAN,
    &DEF_ALPHA_GLOW,
    &DEF_BEVEL_ALPHA,
    &DEF_BLOCK_DISSOLVE,
    &DEF_ECHO_GLOW,
    &DEF_EDGE_GLOW,
    &DEF_GLINT,
    &DEF_LIGHT_LEAKS,
    &DEF_RGB_SPLIT,
    &DEF_VOLUMETRIC_RAYS,
    &DEF_WONDER_GLOW,
    &DEF_LENS_FLARE,
    &DEF_GRADIENT,
    &DEF_FOUR_COLOR_GRADIENT,
    &DEF_LIGHTNING,
    &DEF_RAMP,
    &DEF_GRID,
    &DEF_CIRCLE,
    &DEF_ELLIPSE,
    &DEF_CHECKERBOARD,
    &DEF_CELL_PATTERN,
    &DEF_PAINT_BUCKET,
    &DEF_LONG_SHADOW,
    &DEF_DROP_SHADOW,
    &DEF_BASIC_3D,
    &DEF_GROW,
    &DEF_SHRINK,
    &DEF_MOVE_FX,
    &DEF_SPIN,
    &DEF_WIGGLE,
    &DEF_CAMERA_SHAKE,
    &DEF_ROTATE_3D,
    &DEF_SPACER,
    &DEF_VIGNETTE,
    &DEF_CINEON_CONVERTER,
    &DEF_NOISE,
    &DEF_ROUNDED_CROP,
    &DEF_CLONE,
    &DEF_AUTO_ALIGN,
    &DEF_REPLICATE,
    &DEF_CROP,
    &DEF_EDGE_FEATHER,
    &DEF_TRANSFORM_FX,
    &DEF_LINEAR_WIPE,
    &DEF_SIMPLE_TEXT,
    &DEF_TIMECODE,
    &DEF_CLIP_NAME,
    &DEF_METADATA_BURNIN,
];
