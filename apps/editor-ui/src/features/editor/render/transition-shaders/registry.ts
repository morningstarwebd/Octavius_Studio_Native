/**
 * transition-shaders/registry.ts
 * Master dictionary and resolver for WebGL transition shaders.
 */

import type { TransitionShaderDef } from "./types";
import {
  CROSS_DISSOLVE,
  ADDITIVE_DISSOLVE,
  NON_ADDITIVE_DISSOLVE,
  FILM_DISSOLVE,
  DIP_TO_BLACK,
  DIP_TO_WHITE
} from "./families/dissolve";

import {
  FI_EARTHQUAKE,
  FI_FLICKER,
  FI_GLITCH_2,
  FI_LIQUID_DISTORTION,
  FI_VHS_DAMAGE
} from "./families/film-impact-distort";

import {
  FI_BLUR_TO_COLOR,
  FI_BURN_CHROMA,
  FI_CHAOS,
  FI_MOSAIC_IMPACT,
  FI_STAR_WIPE,
  FI_STRETCH,
  FI_MOTION_CAMERA,
  FI_MOTION_TWEEN,
  FI_SHAPE_FLOW
} from "./families/film-impact-lights";

import {
  FI_BLOCK_MOTION,
  FI_FLIP_MOTION,
  FI_FOLD_MOTION,
  FI_POP_MOTION,
  FI_PULL_MOTION,
  FI_SPIN_MOTION,
  FI_SPRING_MOTION,
  FI_TYPEWRITER
} from "./families/film-impact-motion";

import {
  FI_3D_ROLL,
  FI_3D_SPIN,
  FI_FILM_ROLL,
  FI_LOUVER,
  FI_MIRROR_IMPACT,
  FI_PAGE_PEEL_IMPACT,
  FI_PANEL_WIPE,
  FI_PLATEAU_WIPE,
  FI_SLICE,
  FI_SPLIT_IMPACT,
  FI_STRETCH_WIPE,
  FI_WAVE
} from "./families/film-impact-transforms";

import {
  SLIDE,
  PUSH,
  CENTER_SPLIT,
  WHIP,
  BAND_SLIDE,
  CROSS_ZOOM,
  PAGE_PEEL,
  PAGE_TURN
} from "./families/slides";

import {
  VR_CHROMA_LEAKS,
  VR_GRADIENT_WIPE,
  VR_IRIS_WIPE,
  VR_RANDOM_BLOCKS,
  VR_SPHERICAL_BLUR
} from "./families/vr-immersive";

import {
  WIPE,
  CHECKERBOARD,
  CLOCK_WIPE,
  INSET,
  PINWHEEL,
  RADIAL_WIPE,
  RANDOM_BLOCKS,
  RANDOM_WIPE,
  SPIRAL_BOXES,
  WEDGE_WIPE,
  IRIS_ROUND,
  IRIS_BOX,
  IRIS_DIAMOND,
  IRIS_CROSS
} from "./families/wipes";

export const TRANSITION_SHADERS: Record<string, TransitionShaderDef> = {
  // Dissolve
  "fade": CROSS_DISSOLVE,
  "cross-dissolve": CROSS_DISSOLVE,
  "additive-dissolve": ADDITIVE_DISSOLVE,
  "non-additive-dissolve": NON_ADDITIVE_DISSOLVE,
  "film-dissolve": FILM_DISSOLVE,
  "dip-to-black": DIP_TO_BLACK,
  "dip-to-white": DIP_TO_WHITE,
  // Wipe
  "wipe": WIPE,
  "checkerboard": CHECKERBOARD,
  "clockWipe": CLOCK_WIPE,
  "inset": INSET,
  "pinwheel": PINWHEEL,
  "radial-wipe": RADIAL_WIPE,
  "random-blocks": RANDOM_BLOCKS,
  "random-wipe": RANDOM_WIPE,
  "spiral-boxes": SPIRAL_BOXES,
  "wedge-wipe": WEDGE_WIPE,
  // Slide / Push
  "slide": SLIDE,
  "push": PUSH,
  "center-split": CENTER_SPLIT,
  "whip": WHIP,
  "band-slide": BAND_SLIDE,

  // Iris
  "circle": IRIS_ROUND,
  "iris-round": IRIS_ROUND,
  "iris-box": IRIS_BOX,
  "iris-diamond": IRIS_DIAMOND,
  "iris-cross": IRIS_CROSS,

  // Zoom
  "cross-zoom": CROSS_ZOOM,

  // Page peel
  "page-peel": PAGE_PEEL,
  "page-turn": PAGE_TURN,

  // Film Impact — Animation
  "fi-block-motion": FI_BLOCK_MOTION,
  "fi-flip-motion": FI_FLIP_MOTION,
  "fi-fold-motion": FI_FOLD_MOTION,
  "fi-pop-motion": FI_POP_MOTION,
  "fi-pull-motion": FI_PULL_MOTION,
  "fi-spin-motion": FI_SPIN_MOTION,
  "fi-spring-motion": FI_SPRING_MOTION,
  "fi-typewriter-impact": FI_TYPEWRITER,

  // Film Impact — Distortions
  "fi-earthquake": FI_EARTHQUAKE,
  "fi-flicker": FI_FLICKER,
  "fi-glitch-2": FI_GLITCH_2,
  "fi-liquid-distortion": FI_LIQUID_DISTORTION,
  "fi-vhs-damage": FI_VHS_DAMAGE,

  // Film Impact — Essentials
  "fi-blur-to-color": FI_BLUR_TO_COLOR,
  "fi-burn-chroma": FI_BURN_CHROMA,
  "fi-chaos": FI_CHAOS,
  "fi-mosaic-impact": FI_MOSAIC_IMPACT,
  "fi-star-wipe-impact": FI_STAR_WIPE,
  "fi-stretch-impact": FI_STRETCH,

  // Film Impact — Lights & Blurs
  // Film Impact — Smart Tools
  "fi-motion-camera": FI_MOTION_CAMERA,
  "fi-motion-tween": FI_MOTION_TWEEN,
  "fi-shape-flow": FI_SHAPE_FLOW,

  // Film Impact — Transformers
  "fi-3d-roll": FI_3D_ROLL,
  "fi-3d-spin": FI_3D_SPIN,
  "fi-film-roll": FI_FILM_ROLL,
  "fi-louver": FI_LOUVER,
  "fi-mirror-impact": FI_MIRROR_IMPACT,
  "fi-page-peel-impact": FI_PAGE_PEEL_IMPACT,
  "fi-panel-wipe": FI_PANEL_WIPE,
  "fi-plateau-wipe": FI_PLATEAU_WIPE,
  "fi-slice": FI_SLICE,
  "fi-split-impact": FI_SPLIT_IMPACT,
  "fi-stretch-wipe": FI_STRETCH_WIPE,
  "fi-wave-impact": FI_WAVE,

  // Immersive Video (360°)
  "vr-chroma-leaks": VR_CHROMA_LEAKS,
  "vr-gradient-wipe": VR_GRADIENT_WIPE,
  "vr-iris-wipe": VR_IRIS_WIPE,
  "vr-random-blocks": VR_RANDOM_BLOCKS,
  "vr-spherical-blur": VR_SPHERICAL_BLUR,
};

export function getTransitionShader(kind: string): TransitionShaderDef | undefined {
  return TRANSITION_SHADERS[kind];
}

/** Check if a transition kind has a registered WebGL shader */
export function hasTransitionShader(kind: string): boolean {
  return kind in TRANSITION_SHADERS;
}

/** All registered transition kinds */
export const REGISTERED_TRANSITION_KINDS = Object.keys(TRANSITION_SHADERS);


