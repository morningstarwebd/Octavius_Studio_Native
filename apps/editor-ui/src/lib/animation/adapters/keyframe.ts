/**
 * Keyframe engine → canonical EaseSpec / InterpolationSpec adapter.
 *
 * CRITICAL: the keyframe engine is NOT replaced. Its Bézier handles, hold
 * semantics, per-channel color interpolation and timeline evaluation remain
 * authoritative. This adapter only DESCRIBES a segment to the shared
 * vocabulary; evaluation still delegates to segmentProgress().
 */

import {
  resolveIncomingHandle,
  resolveOutgoingHandle,
  segmentInterpolation,
  segmentProgress,
  type InterpolationType,
  type Keyframe,
} from "../../../features/editor/engine/keyframe-engine/part_01";
import type { EaseSpec } from "../core/easing";
import { isDiscrete } from "../core/interpolate";

export interface KeyframeSegmentSpec {
  /** Domain mode, preserved verbatim (hold is never converted to linear). */
  interpolation: InterpolationType;
  /** Eased progress description for drivers that need it. */
  ease: EaseSpec;
  /** Discrete domains (boolean/enum) never interpolate. */
  discrete: boolean;
}

const CSS_EASE: Record<"ease-in" | "ease-out" | "ease-in-out", readonly [number, number, number, number]> = {
  "ease-in": [0.42, 0, 1, 1],
  "ease-out": [0, 0, 0.58, 1],
  "ease-in-out": [0.42, 0, 0.58, 1],
};

/** Describe a keyframe segment in canonical terms without changing its math. */
export function keyframeSegmentToSpec(k0: Keyframe, k1: Keyframe): KeyframeSegmentSpec {
  const mode = segmentInterpolation(k0);
  let ease: EaseSpec;

  switch (mode) {
    case "bezier": {
      const out = resolveOutgoingHandle(k0);
      const incoming = resolveIncomingHandle(k1);
      ease = { kind: "bezier", points: [out[0], out[1], incoming[0], incoming[1]] };
      break;
    }
    case "preset":
      ease = k0.presetRef
        ? { kind: "preset", id: k0.presetRef.id, params: k0.presetRef.params }
        : { kind: "linear" };
      break;
    case "ease-in":
    case "ease-out":
    case "ease-in-out":
      ease = { kind: "bezier", points: CSS_EASE[mode] };
      break;
    case "hold":
    case "linear":
    default:
      ease = { kind: "linear" };
  }

  return { interpolation: mode, ease, discrete: isDiscrete(k0.value) };
}

/**
 * Evaluate segment progress through the EXISTING authority.
 * Kept here so callers have one adapter entry point; no formula is duplicated.
 */
export function evaluateKeyframeSegment(k0: Keyframe, k1: Keyframe, u: number): number {
  return segmentProgress(k0, k1, u);
}
