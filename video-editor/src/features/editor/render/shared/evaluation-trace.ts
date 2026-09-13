/**
 * render/shared/evaluation-trace.ts — Debug trace for evaluation
 *
 * Dump trace for any frame. When Preview ≠ Export, compare traces.
 * Find the bug in minutes instead of hours.
 *
 * Always active in development. Controlled by TRACING_ENABLED.
 */

import type { VisibleReason } from "./scene-graph";

/** Enable tracing in dev mode or when window.__EVAL_TRACE__ = true. */
const TRACING_ENABLED =
  typeof process !== "undefined" && process.env?.NODE_ENV === "development"
  || typeof window !== "undefined" && (window as unknown as Record<string, unknown>).__EVAL_TRACE__ === true;

// ─── Types ──────────────────────────────────────────────────────────────────

export interface NodeTrace {
  readonly clipId: string;
  readonly visible: boolean;
  readonly visibleReason: VisibleReason;
  readonly clipTimeMs: number;
  readonly trackOrder: number;
  readonly position: { readonly x: number; readonly y: number };
  readonly scale: { readonly x: number; readonly y: number };
  readonly rotation: number;
  readonly opacity: number;
  readonly effects: readonly string[];
  readonly keyframesApplied: readonly string[];
  readonly evaluationMs: number;
}

export interface EvaluationTrace {
  readonly frame: number;
  readonly time: number;
  readonly nodes: readonly NodeTrace[];
}

// ─── Factory ────────────────────────────────────────────────────────────────

export function createNodeTrace(
  clipId: string,
  visible: boolean,
  visibleReason: VisibleReason,
  clipTimeMs: number,
  trackOrder: number,
  position: { readonly x: number; readonly y: number },
  scale: { readonly x: number; readonly y: number },
  rotation: number,
  opacity: number,
  effects: readonly string[],
  keyframesApplied: readonly string[],
  evaluationMs: number
): NodeTrace {
  return {
    clipId,
    visible,
    visibleReason,
    clipTimeMs,
    trackOrder,
    position,
    scale,
    rotation,
    opacity,
    effects,
    keyframesApplied,
    evaluationMs,
  };
}

export function createEvaluationTrace(
  frame: number,
  time: number,
  nodes: readonly NodeTrace[]
): EvaluationTrace {
  return { frame, time, nodes };
}

// ─── Logging ────────────────────────────────────────────────────────────────

export function logTrace(trace: EvaluationTrace): void {
  console.log(`\n[Evaluation Trace] Frame ${trace.frame} (${trace.time}ms)`);
  console.log("─".repeat(60));

  for (const node of trace.nodes) {
    const status = node.visible ? "✅" : "❌";
    console.log(`  ${status} ${node.clipId}: ${node.visibleReason}`);

    if (node.visible) {
      console.log(`    Position: (${node.position.x.toFixed(1)}, ${node.position.y.toFixed(1)})`);
      console.log(`    Scale: ${node.scale.x.toFixed(2)}x${node.scale.y.toFixed(2)}`);
      console.log(`    Rotation: ${node.rotation.toFixed(1)}°`);
      console.log(`    Opacity: ${node.opacity.toFixed(2)}`);

      if (node.keyframesApplied.length > 0) {
        console.log(`    Keyframes: ${node.keyframesApplied.join(", ")}`);
      }

      if (node.effects.length > 0) {
        console.log(`    Effects: ${node.effects.join(", ")}`);
      }
    }
  }

  console.log("─".repeat(60));
}

export function compareTraces(
  preview: EvaluationTrace,
  exported: EvaluationTrace
): boolean {
  if (preview.frame !== exported.frame) {
    console.error(`[TraceCompare] Frame mismatch: ${preview.frame} vs ${exported.frame}`);
    return false;
  }

  if (preview.nodes.length !== exported.nodes.length) {
    console.error(`[TraceCompare] Node count mismatch: ${preview.nodes.length} vs ${exported.nodes.length}`);
    return false;
  }

  let match = true;
  for (let i = 0; i < preview.nodes.length; i++) {
    const p = preview.nodes[i];
    const e = exported.nodes[i];

    if (p.clipId !== e.clipId) {
      console.error(`[TraceCompare] Clip ID mismatch at index ${i}: ${p.clipId} vs ${e.clipId}`);
      match = false;
      continue;
    }

    if (p.visible !== e.visible) {
      console.error(`[TraceCompare] Visibility mismatch for ${p.clipId}: ${p.visible} vs ${e.visible}`);
      match = false;
    }

    if (p.visible && e.visible) {
      const posDiff = Math.abs(p.position.x - e.position.x) + Math.abs(p.position.y - e.position.y);
      if (posDiff > 1) {
        console.error(`[TraceCompare] Position mismatch for ${p.clipId}: (${p.position.x}, ${p.position.y}) vs (${e.position.x}, ${e.position.y})`);
        match = false;
      }

      if (Math.abs(p.opacity - e.opacity) > 0.01) {
        console.error(`[TraceCompare] Opacity mismatch for ${p.clipId}: ${p.opacity} vs ${e.opacity}`);
        match = false;
      }
    }
  }

  if (match) {
    console.log(`[TraceCompare] Traces match`);
  }

  return match;
}
