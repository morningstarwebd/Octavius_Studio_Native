/**
 * render/shared/compositors/transition-compositor.ts — Transition blending
 *
 * Computes blend factors for transitions between clips.
 * Supports cross-fade, dissolve, and other transition types.
 */

import type { Compositor, BlendResult } from "../compositor";
import type { SceneNode, TransitionNode } from "../scene-ir";

// ─── Easing Functions ─────────────────────────────────────────────────────

function applyEasing(t: number, easing: string): number {
  switch (easing) {
    case "ease":
      return t * t * (3 - 2 * t);
    case "ease-in":
      return t * t;
    case "ease-out":
      return t * (2 - t);
    case "ease-in-out":
      return t < 0.5 ? 2 * t * t : -1 + (4 - 2 * t) * t;
    case "linear":
    default:
      return t;
  }
}

// ─── TransitionCompositor ─────────────────────────────────────────────────

export class TransitionCompositor implements Compositor {
  readonly name = "transition";
  readonly kind = "transition" as const;

  getBlendFactors(node: SceneNode, timeMs: number): BlendResult {
    if (node.kind !== "transition") {
      return { outgoingAlpha: 1, incomingAlpha: 0, progress: 0, mode: "normal" };
    }

    const transition = node as TransitionNode;
    const { timeRange, easing } = transition;

    // Check if time is within transition range
    if (timeMs < timeRange.start || timeMs > timeRange.end) {
      return { outgoingAlpha: 1, incomingAlpha: 0, progress: 0, mode: "normal" };
    }

    // Calculate progress
    const rawProgress = (timeMs - timeRange.start) / (timeRange.end - timeRange.start);
    const progress = applyEasing(rawProgress, easing);

    // Cross-fade: outgoing fades out, incoming fades in
    return {
      outgoingAlpha: 1 - progress,
      incomingAlpha: progress,
      progress,
      mode: "cross-fade",
    };
  }
}

// ─── Register All Compositors ─────────────────────────────────────────────

export function registerCompositors(registry: {
  register(compositor: Compositor): void;
}): void {
  registry.register(new TransitionCompositor());
}
