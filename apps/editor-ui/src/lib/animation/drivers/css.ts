/**
 * CSS driver — emits shared timing tokens as CSS custom properties.
 * Only represents easings CSS can express; others return null (no approximation).
 */

import type { EaseSpec } from "../core/easing";
import {
  checkCapabilities,
  type CapabilityResult,
  type MotionDriver,
  type MotionSpec,
} from "./types";

export const CSS_CAPABILITIES = ["opacity", "transform", "filter", "color"] as const;

/** CSS string for an easing, or null when CSS cannot express it faithfully. */
export function easingToCss(ease: EaseSpec): string | null {
  switch (ease.kind) {
    case "linear":
      return "linear";
    case "bezier": {
      const [a, b, c, d] = ease.points;
      return `cubic-bezier(${a}, ${b}, ${c}, ${d})`;
    }
    case "transition":
      // The transition authority uses polynomial/damped-cosine curves that are
      // NOT the same as same-named CSS keywords (e.g. ease-in: t² vs CSS
      // cubic-bezier(.42,0,1,1)). Only `linear` is identical — fail closed for
      // every other transition easing rather than silently changing the curve.
      return ease.id === "linear" ? "linear" : null;
    case "preset":
      if (ease.id === "ease" || ease.id === "easeIn" || ease.id === "easeOut" || ease.id === "easeInOut") {
        return ease.id === "easeIn" ? "ease-in" : ease.id === "easeOut" ? "ease-out" : ease.id === "easeInOut" ? "ease-in-out" : "ease";
      }
      return null;
    case "spring":
      return null;
  }
}

export interface CssMotionVariables {
  "--anim-duration": string;
  "--anim-easing": string;
}

const base: MotionDriver = {
  id: "css",
  capabilities: CSS_CAPABILITIES,
  check: (spec: MotionSpec) => checkCapabilities(base, spec),
};

export const cssDriver: MotionDriver & {
  variables(spec: MotionSpec): CssMotionVariables | CapabilityResult;
} = {
  ...base,
  variables(spec: MotionSpec) {
    const capability = base.check(spec);
    if (!capability.ok) return capability;
    const easing = easingToCss(spec.easing);
    if (easing === null) {
      return { ok: false, reason: "unsupported-capability", driver: "css", capability: "springPhysics" };
    }
    return { "--anim-duration": `${spec.durationMs}ms`, "--anim-easing": easing };
  },
};
