/**
 * render/shared/export-tracer.ts — Passive export tracer
 *
 * Records every stage of the export pipeline without changing behavior.
 * Always active in development. Controlled by TRACING_ENABLED.
 *
 * Usage:
 *   tracer.recordSnapshot(snapshot);
 *   // ... evaluate ...
 *   tracer.recordEvaluation(clipId, frame, evaluation);
 *   // ... render ...
 *   tracer.recordRendered(clipId, frame, { drawn: true, filter: "..." });
 *   tracer.assertAllConsumed();
 *   tracer.printSummary();
 */

import type { ExportSnapshot, ExportClip } from "../export/types";
import type { DebugConfig } from "./debug-config";
import { getDebugConfig } from "./debug-config";

/** Enable tracing in dev mode or when window.__EXPORT_DEBUG__ = true. */
const TRACING_ENABLED =
  typeof process !== "undefined" && process.env?.NODE_ENV === "development"
  || typeof window !== "undefined" && (window as unknown as Record<string, unknown>).__EXPORT_DEBUG__ === true;

// ─── Types ──────────────────────────────────────────────────────────────────

export type FeatureCategory =
  | "transform"
  | "opacity"
  | "effects"
  | "typography"
  | "crop"
  | "keyframes"
  | "transition"
  | "grading"
  | "audio";

export interface FeatureTrace {
  /** Was this feature produced by the evaluator? */
  produced: boolean;
  /** Was this feature consumed by the renderer? */
  consumed: boolean;
  /** The actual value (for comparison) */
  value: unknown;
  /** Where it was consumed (canvas method name) */
  consumedBy?: string;
}

export interface ClipTrace {
  clipId: string;
  frame: number;
  snapshot?: ExportSnapshot;
  evaluation?: Record<string, unknown>;
  rendered?: { drawn: boolean; filter?: string; transform?: string; opacity?: number };
  features: Record<FeatureCategory, FeatureTrace>;
}

export interface ExportTrace {
  snapshot?: ExportSnapshot;
  clips: ClipTrace[];
  divergences: { clipId: string; frame: number; feature: string; expected: unknown; actual: unknown }[];
  unconsumedFeatures: { clipId: string; frame: number; feature: string }[];
}

// ─── Singleton Tracer ───────────────────────────────────────────────────────

let currentTrace: ExportTrace | null = null;
let config: DebugConfig | null = null;

function getConfig(): DebugConfig {
  if (!config) config = getDebugConfig();
  return config;
}

function shouldTrace(clipId?: string): boolean {
  const cfg = getConfig();
  if (!cfg.enabled) return false;
  if (clipId && cfg.clipFilter.length > 0 && !cfg.clipFilter.includes(clipId)) return false;
  return true;
}

// ─── Recording Functions ────────────────────────────────────────────────────

/**
 * Record the snapshot at export start.
 */
export function recordSnapshot(snapshot: ExportSnapshot): void {
  if (!shouldTrace()) return;

  currentTrace = {
    snapshot,
    clips: [],
    divergences: [],
    unconsumedFeatures: [],
  };

  console.log(
    `[Tracer] Snapshot recorded: ${snapshot.clips.length} clips, ${snapshot.tracks.length} tracks, ${snapshot.width}x${snapshot.height}@${snapshot.fps}fps`
  );
}

/**
 * Record evaluation output for a clip at a specific frame.
 */
export function recordEvaluation(
  clipId: string,
  frame: number,
  evaluation: Record<string, unknown>
): void {
  if (!shouldTrace(clipId) || !currentTrace) return;

  const existing = currentTrace.clips.find(
    (c) => c.clipId === clipId && c.frame === frame
  );

  if (existing) {
    existing.evaluation = evaluation;
  } else {
    currentTrace.clips.push({
      clipId,
      frame,
      evaluation,
      features: {} as Record<FeatureCategory, FeatureTrace>,
    });
  }

  // Mark produced features
  const clipTrace = currentTrace.clips.find(
    (c) => c.clipId === clipId && c.frame === frame
  );
  if (clipTrace && evaluation) {
    if (evaluation.transform) {
      clipTrace.features.transform = {
        produced: true,
        consumed: false,
        value: evaluation.transform,
      };
    }
    if (evaluation.opacity !== undefined) {
      clipTrace.features.opacity = {
        produced: true,
        consumed: false,
        value: evaluation.opacity,
      };
    }
    if (evaluation.filter) {
      clipTrace.features.effects = {
        produced: true,
        consumed: false,
        value: evaluation.filter,
      };
    }
    if (evaluation.typography) {
      clipTrace.features.typography = {
        produced: true,
        consumed: false,
        value: evaluation.typography,
      };
    }
    if (evaluation.clipPath && evaluation.clipPath !== "none") {
      clipTrace.features.crop = {
        produced: true,
        consumed: false,
        value: evaluation.clipPath,
      };
    }
  }

  if (getConfig().logLevel === "verbose") {
    console.log(`[Tracer] Evaluation recorded: ${clipId} @ frame ${frame}`, evaluation);
  }
}

/**
 * Record that a feature was consumed by the renderer.
 */
export function recordConsumed(
  clipId: string,
  frame: number,
  feature: FeatureCategory,
  consumedBy: string
): void {
  if (!shouldTrace(clipId) || !currentTrace) return;

  const clipTrace = currentTrace.clips.find(
    (c) => c.clipId === clipId && c.frame === frame
  );
  if (!clipTrace) return;

  if (clipTrace.features[feature]) {
    clipTrace.features[feature].consumed = true;
    clipTrace.features[feature].consumedBy = consumedBy;
  }
}

/**
 * Record the final rendered state for a clip.
 */
export function recordRendered(
  clipId: string,
  frame: number,
  result: { drawn: boolean; filter?: string; transform?: string; opacity?: number }
): void {
  if (!shouldTrace(clipId) || !currentTrace) return;

  const existing = currentTrace.clips.find(
    (c) => c.clipId === clipId && c.frame === frame
  );

  if (existing) {
    existing.rendered = result;
  } else {
    currentTrace.clips.push({
      clipId,
      frame,
      rendered: result,
      features: {} as Record<FeatureCategory, FeatureTrace>,
    });
  }

  if (getConfig().logLevel === "verbose") {
    console.log(`[Tracer] Rendered: ${clipId} @ frame ${frame}`, result);
  }
}

/**
 * Compare two evaluations (Preview vs Export) for the same clip/frame.
 * Records any divergences found.
 */
export function compareEvaluations(
  clipId: string,
  frame: number,
  previewEval: Record<string, unknown>,
  exportEval: Record<string, unknown>
): void {
  if (!currentTrace) return;

  const keys = new Set([...Object.keys(previewEval), ...Object.keys(exportEval)]);

  for (const key of keys) {
    const previewVal = previewEval[key];
    const exportVal = exportEval[key];

    // Deep comparison for objects
    if (JSON.stringify(previewVal) !== JSON.stringify(exportVal)) {
      currentTrace.divergences.push({
        clipId,
        frame,
        feature: key,
        expected: previewVal,
        actual: exportVal,
      });

      console.warn(
        `[Tracer] DIVERGENCE: ${clipId} @ frame ${frame} — ${key}`,
        `\n  Preview:`, previewVal,
        `\n  Export: `, exportVal
      );

      if (getConfig().stopOnDivergence) {
        throw new Error(
          `[Tracer] Stopping on divergence: ${clipId} @ frame ${frame} — ${key}`
        );
      }
    }
  }
}

// ─── Consumption Assertions ─────────────────────────────────────────────────

/**
 * Assert all produced features were consumed.
 * Returns list of unconsumed features.
 */
export function assertAllConsumed(): { clipId: string; frame: number; feature: string }[] {
  if (!currentTrace) return [];

  const unconsumed: { clipId: string; frame: number; feature: string }[] = [];

  for (const clipTrace of currentTrace.clips) {
    for (const [feature, trace] of Object.entries(clipTrace.features)) {
      if (trace.produced && !trace.consumed) {
        unconsumed.push({
          clipId: clipTrace.clipId,
          frame: clipTrace.frame,
          feature,
        });
      }
    }
  }

  currentTrace.unconsumedFeatures = unconsumed;

  if (unconsumed.length > 0) {
    console.warn(`[Tracer] UNCONSUMED FEATURES (${unconsumed.length}):`);
    for (const u of unconsumed) {
      console.warn(`  - ${u.clipId} @ frame ${u.frame}: ${u.feature}`);
    }
  } else {
    console.log("[Tracer] All produced features were consumed ✓");
  }

  return unconsumed;
}

// ─── Summary & Export ───────────────────────────────────────────────────────

/**
 * Print a summary of the trace.
 */
export function printSummary(): void {
  if (!currentTrace) {
    console.log("[Tracer] No trace recorded");
    return;
  }

  const { snapshot, clips, divergences, unconsumedFeatures } = currentTrace;

  console.log("\n╔══════════════════════════════════════════╗");
  console.log("║       EXPORT TRACE SUMMARY               ║");
  console.log("╚══════════════════════════════════════════╝\n");

  if (snapshot) {
    console.log(`Snapshot: ${snapshot.name}`);
    console.log(`  Dimensions: ${snapshot.width}x${snapshot.height}@${snapshot.fps}fps`);
    console.log(`  Duration: ${snapshot.durationMs}ms`);
    console.log(`  Clips: ${snapshot.clips.length}`);
    console.log(`  Tracks: ${snapshot.tracks.length}`);
    console.log(`  Transitions: ${snapshot.transitions.length}`);
    console.log(`  Keyframe clips: ${Object.keys(snapshot.keyframesByClip).length}`);
  }

  console.log(`\nFrames traced: ${clips.length}`);
  console.log(`Divergences found: ${divergences.length}`);
  console.log(`Unconsumed features: ${unconsumedFeatures.length}`);

  if (divergences.length > 0) {
    console.log("\n── Divergences ─────────────────────────────");
    for (const d of divergences.slice(0, 20)) {
      console.log(`  ${d.clipId} @ frame ${d.frame}: ${d.feature}`);
    }
    if (divergences.length > 20) {
      console.log(`  ... and ${divergences.length - 20} more`);
    }
  }

  if (unconsumedFeatures.length > 0) {
    console.log("\n── Unconsumed Features ─────────────────────");
    for (const u of unconsumedFeatures.slice(0, 20)) {
      console.log(`  ${u.clipId} @ frame ${u.frame}: ${u.feature}`);
    }
    if (unconsumedFeatures.length > 20) {
      console.log(`  ... and ${unconsumedFeatures.length - 20} more`);
    }
  }

  console.log("\n");
}

/**
 * Get the current trace (for external analysis or JSON export).
 */
export function getTrace(): ExportTrace | null {
  return currentTrace;
}

/**
 * Export the trace as JSON.
 */
export function exportTraceJson(): string {
  if (!currentTrace) return "{}";
  return JSON.stringify(currentTrace, null, 2);
}

/**
 * Reset the tracer for a new export session.
 */
export function resetTrace(): void {
  currentTrace = null;
  config = null;
}
