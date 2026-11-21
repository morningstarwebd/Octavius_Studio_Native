/**
 * Cubic-bezier progress — delegates to the WASM-pinned authoritative solver.
 *
 * NOTE: the authority currently lives under features/editor/curves. It will be
 * relocated into this core in A3 (adapters phase). Until then this is a thin
 * typed facade over the same function the keyframe engine uses — no new math.
 */

// Relative path is intentional: lib must not use the @/ alias from a pure module.
// Authority: src/features/editor/curves/easing-wasm.ts (WASM, parity-locked).
import {
  solveCubicBezier,
  solveCubicBezierDerivative,
} from "../../../features/editor/curves/easing-wasm";
import { clamp01 } from "./interpolate";

export type BezierSpec = readonly [x1: number, y1: number, x2: number, y2: number];

/** Evaluate cubic-bezier progress y at normalized time t. */
export function evaluateBezier(spec: BezierSpec, t: number): number {
  const u = clamp01(t);
  return solveCubicBezier(spec[0], spec[1], spec[2], spec[3], u);
}

/** Derivative dy/dx — used by velocity/acceleration curve modes. */
export function bezierDerivative(spec: BezierSpec, t: number): number {
  const u = clamp01(t);
  return solveCubicBezierDerivative(spec[0], spec[1], spec[2], spec[3], u);
}
