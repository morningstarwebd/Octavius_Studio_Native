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
  "ocx-cross-dissolve": "blend",
  "ocx-additive-dissolve": "blend",
  "ocx-non-additive-dissolve": "blend",
  "ocx-film-dissolve": "blend",
  "ocx-dip-to-black": "blend",
  "ocx-dip-to-white": "blend",
  "ocx-mosaic-impact": "blend",

  // wipe
  wipe: "wipe",
  "ocx-checkerboard": "wipe",
  clockWipe: "wipe",
  "ocx-inset": "wipe",
  "ocx-pinwheel": "wipe",
  "ocx-radial-wipe": "wipe",
  "ocx-random-blocks": "wipe",
  "ocx-random-wipe": "wipe",
  "ocx-spiral-boxes": "wipe",
  "ocx-wedge-wipe": "wipe",
  "ocx-center-split": "wipe",
  circle: "wipe",
  "iris-round": "wipe",
  "ocx-iris-box": "wipe",
  "ocx-iris-diamond": "wipe",
  "ocx-iris-cross": "wipe",
  "ocx-typewriter-impact": "wipe",
  "ocx-burn-chroma": "wipe",
  "ocx-chaos": "wipe",
  "ocx-star-wipe-impact": "wipe",
  "ocx-shape-flow": "wipe",
  "ocx-panel-wipe": "wipe",
  "ocx-plateau-wipe": "wipe",
  "ocx-stretch-wipe": "wipe",
  "ocx-wave-impact": "wipe",
  "ocx-vr-gradient-wipe": "wipe",
  "ocx-vr-iris-wipe": "wipe",
  "ocx-vr-random-blocks": "wipe",

  // transform
  slide: "transform",
  "ocx-push": "transform",
  "ocx-whip": "transform",
  "ocx-band-slide": "transform",
  "ocx-cross-zoom": "transform",
  "ocx-block-motion": "transform",
  "ocx-pop-motion": "transform",
  "ocx-pull-motion": "transform",
  "ocx-spring-motion": "transform",
  "ocx-stretch-impact": "transform",
  "ocx-motion-camera": "transform",
  "ocx-motion-tween": "transform",
  "ocx-film-roll": "transform",
  "ocx-mirror-impact": "transform",
  "ocx-slice": "transform",
  "ocx-split-impact": "transform",

  // distortion
  "ocx-earthquake": "distortion",
  "ocx-flicker": "distortion",
  "ocx-glitch-2": "distortion",
  "ocx-liquid-distortion": "distortion",
  "ocx-vhs-damage": "distortion",
  "ocx-blur-to-color": "distortion",
  "ocx-vr-spherical-blur": "distortion",

  // perspective
  "ocx-page-peel": "perspective",
  "ocx-page-turn": "perspective",
  "ocx-flip-motion": "perspective",
  "ocx-fold-motion": "perspective",
  "ocx-spin-motion": "perspective",
  "ocx-3d-roll": "perspective",
  "ocx-3d-spin": "perspective",
  "ocx-louver": "perspective",
  "ocx-page-peel-impact": "perspective",

  // overlay
  "ocx-vr-chroma-leaks": "overlay",
};

export function getFamily(kind: string): TransitionFamily | undefined {
  return FAMILY_OF_KIND[kind];
}
