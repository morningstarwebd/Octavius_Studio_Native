/**
 * PROGRESS ONLY: evaluateEase(spec, t) → eased t.
 *
 * Five domain-distinct cases. Each delegates to its existing authority, so
 * easing, interpolation and execution stay separate and no behavior changes.
 */

import {
  evaluatePreset,
  PRESET_IDS,
} from "../../../features/editor/curves/easing-wasm";
import {
  applyTransitionEasing,
  type TransitionEasing,
} from "../../../features/editor/transitions/easing";
import { evaluateBezier, type BezierSpec } from "./bezier";
import { clamp01 } from "./interpolate";
import { evaluateSpring, type SpringSpec, DEFAULT_SPRING } from "./spring";

export class UnknownEasingError extends Error {
  readonly id: string;
  constructor(id: string) {
    super(`Unknown easing preset: ${id}`);
    this.name = "UnknownEasingError";
    this.id = id;
  }
}

export type EaseSpec =
  | { kind: "linear" }
  | { kind: "bezier"; points: BezierSpec }
  | { kind: "preset"; id: string; params?: Record<string, number> }
  | { kind: "transition"; id: TransitionEasing }
  | { kind: "spring"; spec?: SpringSpec };

const KNOWN_PRESETS: readonly string[] = PRESET_IDS;

/**
 * Eased progress for normalized time t ∈ [0,1].
 * Unknown preset ids FAIL CLOSED with a typed error — never a silent curve swap.
 * Non-finite t yields 0.
 */
export function evaluateEase(spec: EaseSpec, t: number): number {
  if (!Number.isFinite(t)) return 0;
  const u = clamp01(t);
  switch (spec.kind) {
    case "linear":
      return u;
    case "bezier":
      return evaluateBezier(spec.points, u);
    case "preset": {
      if (!KNOWN_PRESETS.includes(spec.id)) throw new UnknownEasingError(spec.id);
      return evaluatePreset(spec.id, spec.params, u);
    }
    case "transition":
      return applyTransitionEasing(u, spec.id);
    case "spring":
      return evaluateSpring(spec.spec ?? DEFAULT_SPRING, u);
  }
}
