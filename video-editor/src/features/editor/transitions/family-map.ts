import {
  TRANSITION_SHADERS,
  hasTransitionShader,
  type TransitionShaderDef,
} from "../render/transition-shaders";
import { getTransitionDef } from "../data/video-transitions";

export type TransitionFamily =
  | "blend"
  | "wipe"
  | "transform"
  | "distortion"
  | "perspective"
  | "overlay";

export interface FamilyRendererDescriptor {
  renderer: string;
  /** Required inputs the renderer needs to produce a frame. */
  inputs: string[];
  /** Outputs the renderer guarantees on every rendered frame. */
  outputs: string[];
  /** Brief description of the underlying mechanism. */
  mechanism: string;
}

export const FAMILY_RENDERER: Record<
  TransitionFamily,
  FamilyRendererDescriptor
> = {
  blend: {
    renderer: "BlendRenderer",
    inputs: ["outgoingTexture", "incomingTexture", "progress"],
    outputs: ["mixedFrame"],
    mechanism: "Cross-blend two frames per-pixel (lerp/opacity/add/mosaic).",
  },
  wipe: {
    renderer: "WipeRenderer",
    inputs: ["outgoingTexture", "incomingTexture", "progress", "direction"],
    outputs: ["maskedFrame"],
    mechanism:
      "Geometric / region / grid / noise mask selects outgoing vs incoming.",
  },
  transform: {
    renderer: "TransformRenderer",
    inputs: ["outgoingTexture", "incomingTexture", "progress", "direction"],
    outputs: ["warpedFrame"],
    mechanism: "UV slide / scale / rotate of the two frames (non-3D).",
  },
  distortion: {
    renderer: "DistortionRenderer",
    inputs: ["outgoingTexture", "incomingTexture", "progress"],
    outputs: ["warpedFrame"],
    mechanism: "Warp / shake / refract / blur convolution blending two frames.",
  },
  perspective: {
    renderer: "PerspectiveRenderer",
    inputs: ["outgoingTexture", "incomingTexture", "progress", "direction"],
    outputs: ["warpedFrame"],
    mechanism: "Faux-3D cosine folds / flips / rolls / peels using a depth factor.",
  },
  overlay: {
    renderer: "OverlayRenderer",
    inputs: ["outgoingTexture", "incomingTexture", "progress"],
    outputs: ["compositedFrame"],
    mechanism: "Additive light / chroma FX layered over a base cross-fade.",
  },
};

/**
 * Authoritative Transition -> Family classification (106 kinds).
 * Every registered shader kind MUST appear exactly once here.
 */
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

export function requireFamily(kind: string): TransitionFamily {
  const family = FAMILY_OF_KIND[kind];
  if (!family) {
    throw new UnsupportedTransitionError(kind);
  }
  return family;
}

export function isSupportedKind(kind: string): boolean {
  return Object.prototype.hasOwnProperty.call(FAMILY_OF_KIND, kind);
}

export function kindsOfFamily(family: TransitionFamily): string[] {
  return Object.keys(FAMILY_OF_KIND).filter(
    (k) => FAMILY_OF_KIND[k] === family,
  );
}

/**
 * Validates the family map against the shader registry.
 * Throws if a registered shader kind is missing from the map, or if the map
 * references a kind with no shader (both are integrity violations).
 */
export function assertFamilyMapConsistency(): void {
  const registered = Object.keys(TRANSITION_SHADERS);
  for (const kind of registered) {
    if (!isSupportedKind(kind)) {
      throw new Error(
        `Family map inconsistency: shader '${kind}' has no family entry.`,
      );
    }
  }
  for (const kind of Object.keys(FAMILY_OF_KIND)) {
    if (!hasTransitionShader(kind)) {
      throw new Error(
        `Family map inconsistency: family entry '${kind}' has no shader.`,
      );
    }
  }
}

export class UnsupportedTransitionError extends Error {
  constructor(
    public readonly kind: string,
    message?: string,
  ) {
    super(
      message ??
        `Unsupported transition '${kind}': no family/renderer assigned; ` +
          `preview and native export must fail explicitly rather than fall back to fade().`,
    );
    this.name = "UnsupportedTransitionError";
  }
}

export type { TransitionShaderDef };
export { getTransitionDef };
