/**
 * WAAPI driver — executes keyframes on a DOM element.
 * Rejects specs it cannot express (e.g. physical springs) rather than faking.
 */

import { easingToCss } from "./css";
import {
  checkCapabilities,
  type CapabilityResult,
  type MotionDriver,
  type MotionSpec,
} from "./types";

export const WAAPI_CAPABILITIES = [
  "opacity", "transform", "filter", "color", "path", "fill",
] as const;

const base: MotionDriver = {
  id: "waapi",
  capabilities: WAAPI_CAPABILITIES,
  check: (spec: MotionSpec) => checkCapabilities(base, spec),
};

export const waapiDriver: MotionDriver & {
  run(
    target: Element,
    spec: MotionSpec,
    keyframes: Keyframe[],
  ): Animation | CapabilityResult;
} = {
  ...base,
  run(target: Element, spec: MotionSpec, keyframes: Keyframe[]) {
    const capability = base.check(spec);
    if (!capability.ok) return capability;
    const easing = easingToCss(spec.easing);
    if (easing === null) {
      return {
        ok: false,
        reason: "unsupported-capability",
        driver: "waapi",
        capability: "springPhysics",
      };
    }
    return target.animate(keyframes, {
      duration: spec.durationMs,
      easing,
      fill: "forwards",
    });
  },
};
