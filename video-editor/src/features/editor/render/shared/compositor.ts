/**
 * render/shared/compositor.ts — Compositor interface
 *
 * Generalized blending abstraction for transitions, blend modes, masks,
 * and adjustment layers. Compositors describe how layers blend together.
 */

import type { SceneNode } from "./scene-ir";

// ─── BlendResult ──────────────────────────────────────────────────────────

export interface BlendResult {
  readonly outgoingAlpha: number;
  readonly incomingAlpha: number;
  readonly progress: number;
  readonly mode: string;
}

// ─── Compositor ───────────────────────────────────────────────────────────

export interface Compositor {
  readonly name: string;
  readonly kind: "transition" | "blend" | "mask" | "adjustment";
  getBlendFactors(node: SceneNode, timeMs: number): BlendResult;
}

// ─── CompositorRegistry ───────────────────────────────────────────────────

export interface CompositorRegistry {
  get(kind: string): Compositor | null;
  register(compositor: Compositor): void;
}

// ─── Default CompositorRegistry ───────────────────────────────────────────

export class DefaultCompositorRegistry implements CompositorRegistry {
  private compositorMap = new Map<string, Compositor>();

  get(kind: string): Compositor | null {
    return this.compositorMap.get(kind) ?? null;
  }

  register(compositor: Compositor): void {
    this.compositorMap.set(compositor.name, compositor);
  }
}

// ─── Default Blend Result (no blending) ───────────────────────────────────

export const NO_BLEND: BlendResult = {
  outgoingAlpha: 1,
  incomingAlpha: 0,
  progress: 0,
  mode: "normal",
};
