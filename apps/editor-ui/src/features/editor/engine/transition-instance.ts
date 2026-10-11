/**
 * transition-instance.ts
 *
 * Cut-centric transition instance model. Each TransitionInstance represents
 * a single transition between two clips at a specific cut point.
 *
 * Key properties:
 * - Deterministic IDs: `${transitionId}__${outgoingId}__${incomingId}`
 * - Cut-centric: positioned around the cut point, not arbitrary timeline positions
 * - Immutable snapshots: all fields are readonly
 * - Integrates with TransitionOverlap (Phase 1) and TransitionContext (Phase 2)
 */

import type { Easing } from "./transition-overlap";
import type { ClipRef, TransitionRef, RenderSize } from "./transition-context";
import {
  createTransitionContext,
  computeSourceTime,
  type TransitionContext,
} from "./transition-context";
import { encodeTransitionParams } from "../transitions/params";
import { getTransitionDef } from "../data/video-transitions";

// ── Types ───────────────────────────────────────────────────────

export interface TransitionInstance {
  /** Deterministic ID: `${transitionId}__${outgoingId}__${incomingId}` */
  readonly id: string;
  /** The transition definition */
  readonly transition: TransitionRef;
  /** The outgoing clip */
  readonly outgoing: ClipRef;
  /** The incoming clip */
  readonly incoming: ClipRef;
  /** Timeline position of the cut (outgoing.display.to) */
  readonly cutPoint: number;
  /** Overlap start (timeline ms) */
  readonly overlapStart: number;
  /** Overlap end (timeline ms) */
  readonly overlapEnd: number;
  /** Actual rendered duration (may be shorter than requested due to handles) */
  readonly duration: number;
  /** Requested duration (before handle clipping) */
  readonly requestedDuration: number;
  /** Alignment mode */
  readonly alignment: "start" | "center" | "end";
  /** Easing function */
  readonly easing: Easing;
  /** Shader kind */
  readonly kind: string;
  /** Shader-specific params */
  readonly params: Record<string, number>;
  /** Whether this transition is reversed */
  readonly reverse: boolean;
  /**
   * Create a TransitionContext for evaluating this instance at a given time.
   * This is the main entry point for rendering.
   */
  at(timeMs: number, renderSize: RenderSize, fps: number): TransitionContext;
}

// ── Factory ─────────────────────────────────────────────────────

/**
 * Create a deterministic transition instance ID.
 *
 * Format: `${transitionId}__${outgoingId}__${incomingId}`
 * This ensures the same transition always produces the same ID,
 * regardless of when it's created or which code path creates it.
 */
export function transitionInstanceId(
  transitionId: string,
  outgoingId: string,
  incomingId: string | null,
): string {
  return `${transitionId}__${outgoingId}__${incomingId ?? "none"}`;
}

/**
 * Create a TransitionInstance from raw engine state.
 *
 * @param transition - The transition definition
 * @param outgoingClip - The outgoing clip
 * @param incomingClip - The incoming clip (can be null for edge transitions)
 * @returns Immutable TransitionInstance
 */
export function createTransitionInstance(
  transition: TransitionRef,
  outgoingClip: ClipRef,
  incomingClip: ClipRef,
): TransitionInstance {
  const id = transitionInstanceId(
    transition.id,
    outgoingClip.id,
    incomingClip.id,
  );
  const cutPoint = outgoingClip.display.to;

  // Compute overlap using the canonical model
  const ctx = createTransitionContext(
    transition,
    outgoingClip,
    incomingClip,
    cutPoint, // evaluate at cut point to get overlap geometry
    { width: 1920, height: 1080 }, // placeholder — actual size doesn't affect overlap
    30, // placeholder — actual fps doesn't affect overlap
  );

  const overlapStart = ctx.overlap.presentationWindow.start;
  const overlapEnd = ctx.overlap.presentationWindow.end;
  const duration = ctx.overlap.renderWindow.duration;
  const requestedDuration = ctx.overlap.requestedDuration;

  return Object.freeze({
    id,
    transition,
    outgoing: outgoingClip,
    incoming: incomingClip,
    cutPoint,
    overlapStart,
    overlapEnd,
    duration,
    requestedDuration,
    alignment: transition.alignment,
    easing: transition.easing,
    kind: transition.kind,
    // The instance is a RENDER-TIME object: params are narrowed to shader
    // uniforms here (colors → R/G/B, toggles → 0/1, selects → index), so
    // every downstream consumer gets the numeric bag it expects and no
    // string can reach gl.uniform1f. This is the single crossing point.
    params: encodeTransitionParams(getTransitionDef(transition.kind), transition.params),
    reverse: transition.reverse,

    at(timeMs: number, renderSize: RenderSize, fps: number): TransitionContext {
      return createTransitionContext(
        transition,
        outgoingClip,
        incomingClip,
        timeMs,
        renderSize,
        fps,
      );
    },
  });
}

// ── Query Helpers ───────────────────────────────────────────────

/**
 * Check if a TransitionInstance is active at a given timeline time.
 * This is a convenience wrapper that creates a minimal context check.
 */
export function isInstanceActive(
  instance: TransitionInstance,
  timeMs: number,
): boolean {
  return timeMs >= instance.overlapStart && timeMs <= instance.overlapEnd;
}

/**
 * Get the list of all clip IDs involved in this transition instance.
 * Returns [outgoingId, incomingId] (or [outgoingId] if no incoming).
 */
export function involvedClipIds(instance: TransitionInstance): string[] {
  const ids = [instance.outgoing.id];
  if (instance.incoming) {
    ids.push(instance.incoming.id);
  }
  return ids;
}

/**
 * Sort TransitionInstances by cut point (ascending).
 * Useful for rendering transitions in timeline order.
 */
export function sortByCutPoint(
  instances: readonly TransitionInstance[],
): TransitionInstance[] {
  return [...instances].sort((a, b) => a.cutPoint - b.cutPoint);
}

/**
 * Group TransitionInstances by their outgoing clip.
 * Returns a map from outgoing clip ID to the instances that start from it.
 */
export function groupByOutgoing(
  instances: readonly TransitionInstance[],
): Map<string, TransitionInstance[]> {
  const map = new Map<string, TransitionInstance[]>();
  for (const inst of instances) {
    const list = map.get(inst.outgoing.id) ?? [];
    list.push(inst);
    map.set(inst.outgoing.id, list);
  }
  return map;
}
