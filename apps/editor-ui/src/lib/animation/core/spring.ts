/**
 * Spring evaluation — parameter contract only; math stays in the WASM authority.
 *
 * The `spring` id also exists in transitions/easing.ts with DIFFERENT semantics
 * (a damped cosine). That domain-specific curve is preserved through
 * EaseSpec.kind === "transition"; this module is the physical spring (stiffness,
 * mass, dampingRatio) used by the easing catalog.
 */

import { evaluatePreset } from "../../../features/editor/curves/easing-wasm";
import { clamp01 } from "./interpolate";

export interface SpringSpec {
  stiffness: number;
  mass: number;
  dampingRatio: number;
}

/** Defaults mirror easing-catalog.ts SPRING_PARAMS. */
export const DEFAULT_SPRING: SpringSpec = {
  stiffness: 170,
  mass: 1,
  dampingRatio: 1,
};

export function evaluateSpring(spec: SpringSpec, t: number): number {
  return evaluatePreset(
    "spring",
    {
      stiffness: spec.stiffness,
      mass: spec.mass,
      dampingRatio: spec.dampingRatio,
    },
    clamp01(t),
  );
}
