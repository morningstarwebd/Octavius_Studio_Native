/**
 * Driver contracts — describe HOW an animation is executed, not what it is.
 *
 * A driver declares capabilities. If a requested feature is not supported it
 * returns a typed UnsupportedCapability result; it must NEVER approximate.
 */

import type { AnimationDomain } from "../catalog";
import type { EaseSpec } from "../core/easing";

export type MotionCapability =
  | "opacity"
  | "transform"
  | "filter"
  | "color"
  | "springPhysics"
  | "gesture"
  | "presence"
  | "layout"
  | "path"
  | "fill";

export interface MotionSpec {
  /** Catalog id, e.g. "genie.show". */
  id: string;
  domain: AnimationDomain;
  durationMs: number;
  easing: EaseSpec;
  features?: readonly MotionCapability[];
}

export interface CapabilityOk {
  ok: true;
}
export interface CapabilityUnsupported {
  ok: false;
  reason: "unsupported-capability";
  driver: string;
  capability: MotionCapability;
}
export type CapabilityResult = CapabilityOk | CapabilityUnsupported;

export interface MotionDriver {
  readonly id: "css" | "waapi" | "framer";
  readonly capabilities: readonly MotionCapability[];
  check(spec: MotionSpec): CapabilityResult;
}

export function checkCapabilities(
  driver: MotionDriver,
  spec: MotionSpec,
): CapabilityResult {
  const requested = spec.features ?? [];
  const missing = requested.find((f) => !driver.capabilities.includes(f));
  if (missing) {
    return { ok: false, reason: "unsupported-capability", driver: driver.id, capability: missing };
  }
  return { ok: true };
}
