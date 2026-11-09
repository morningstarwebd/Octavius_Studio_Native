/**
 * transitions/family-map.ts
 * Authoritative Transition -> Family classification (106 kinds).
 * Families describe the native renderer family used for export/preview
 * capability grouping; the pixels are rendered by the Rust engine.
 */

export type TransitionFamily =
  | "blend"
  | "wipe"
  | "transform"
  | "distortion"
  | "perspective"
  | "overlay";

export const FAMILY_OF_KIND: Record<string, TransitionFamily> = {
  // blend
  fade: "blend",
  "cross-dissolve": "blend",
  "additive-dissolve": "blend",
  "non-additive-dissolve": "blend",
  "film-dissolve": "blend",
  "dip-to-black": "blend",
  "dip-to-white": "blend",
  "fi-mosaic-impact": "blend",

  // wipe
  wipe: "wipe",
  checkerboard: "wipe",
  clockWipe: "wipe",
  inset: "wipe",
  pinwheel: "wipe",
  "radial-wipe": "wipe",
  "random-blocks": "wipe",
  "random-wipe": "wipe",
  "spiral-boxes": "wipe",
  "wedge-wipe": "wipe",
  "center-split": "wipe",
  circle: "wipe",
  "iris-round": "wipe",
  "iris-box": "wipe",
  "iris-diamond": "wipe",
  "iris-cross": "wipe",
  "fi-typewriter-impact": "wipe",
  "fi-burn-chroma": "wipe",
  "fi-chaos": "wipe",
  "fi-star-wipe-impact": "wipe",
  "fi-shape-flow": "wipe",
  "fi-panel-wipe": "wipe",
  "fi-plateau-wipe": "wipe",
  "fi-stretch-wipe": "wipe",
  "fi-wave-impact": "wipe",
  "vr-gradient-wipe": "wipe",
  "vr-iris-wipe": "wipe",
  "vr-random-blocks": "wipe",

  // transform
  slide: "transform",
  push: "transform",
  whip: "transform",
  "band-slide": "transform",
  "cross-zoom": "transform",
  "fi-block-motion": "transform",
  "fi-pop-motion": "transform",
  "fi-pull-motion": "transform",
  "fi-spring-motion": "transform",
  "fi-stretch-impact": "transform",
  "fi-motion-camera": "transform",
  "fi-motion-tween": "transform",
  "fi-film-roll": "transform",
  "fi-mirror-impact": "transform",
  "fi-slice": "transform",
  "fi-split-impact": "transform",

  // distortion
  "fi-earthquake": "distortion",
  "fi-flicker": "distortion",
  "fi-glitch-2": "distortion",
  "fi-liquid-distortion": "distortion",
  "fi-vhs-damage": "distortion",
  "fi-blur-to-color": "distortion",
  "vr-spherical-blur": "distortion",

  // perspective
  "page-peel": "perspective",
  "page-turn": "perspective",
  "fi-flip-motion": "perspective",
  "fi-fold-motion": "perspective",
  "fi-spin-motion": "perspective",
  "fi-3d-roll": "perspective",
  "fi-3d-spin": "perspective",
  "fi-louver": "perspective",
  "fi-page-peel-impact": "perspective",

  // overlay
  "vr-chroma-leaks": "overlay",
};

export function getFamily(kind: string): TransitionFamily | undefined {
  return FAMILY_OF_KIND[kind];
}
