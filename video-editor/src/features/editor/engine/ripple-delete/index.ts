/**
 * ripple-delete/index.ts — public API
 *
 * Pure planner + applier. No side effects.
 * This is the single source of truth for ripple delete.
 */

export { normalizeIntervals, totalRemovedDuration, displacementAt, getRetainedSegments, type Interval, type NormalizedInterval } from "./intervals";
export { resolveScope, type RippleScope, type ScopeResolution } from "./scope";
export { planRippleDelete, type RippleDeleteOperation, type RipplePlan, type RippleBlock, type RippleWarning } from "./plan";
export { applyRippleDeletePlan } from "./apply";
export { computePlayheadTo, computeMarkerDeltas } from "./ui-state";
export { planTransitions } from "./transitions";

/**
 * Central impact policy — thresholds for confirmation.
 * Do not scatter numeric thresholds throughout components.
 */
export type RippleImpactPolicy = {
  durationThresholdMs: number;
  clipCountThreshold: number;
  trackCountThreshold: number;
  confirmOnProtectedConflict: boolean;
};

export const DEFAULT_RIPPLE_IMPACT_POLICY: RippleImpactPolicy = {
  durationThresholdMs: 10_000, // 10s
  clipCountThreshold: 20,
  trackCountThreshold: 4,
  confirmOnProtectedConflict: true,
};

export function shouldConfirmRippleDelete(
  plan: import("./plan").RipplePlan,
  policy: RippleImpactPolicy = DEFAULT_RIPPLE_IMPACT_POLICY
): boolean {
  if (!plan.valid) return true;
  if (plan.blocked.length > 0 && policy.confirmOnProtectedConflict) return true;
  if (plan.warnings.length > 0 && plan.blocked.length > 0) return true;
  if (plan.summary.removedMs >= policy.durationThresholdMs) return true;
  const totalClips = plan.summary.clipsRemoved + plan.summary.clipsSplit + plan.summary.clipsTrimmed + plan.summary.clipsMoved;
  if (totalClips >= policy.clipCountThreshold) return true;
  if (plan.summary.affectedTracks >= policy.trackCountThreshold) return true;
  return false;
}
