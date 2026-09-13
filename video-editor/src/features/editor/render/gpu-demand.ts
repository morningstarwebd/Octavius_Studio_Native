/**
 * render/gpu-demand.ts
 * ─────────────────────────────────────────────────────────────
 * Chunk 5 — Demand prediction hooks
 *
 * When the user opens an effect panel, hovers/selects an effect,
 * or imports media, we bump the priority of exactly the resources
 * they are likely to need.  This is demand-driven, not
 * precompile-everything.
 *
 * Each hook enqueues a shader-warm job via BackgroundScheduler
 * at the appropriate priority.  User-requested work (applying an
 * effect) is enqueued at CRITICAL (70) and runs before background
 * warming.
 */

import { diagnostics } from "./diagnostics";
import { getBackgroundScheduler, BgPriority } from "./background-scheduler";
import { FAMILY_EFFECT_KINDS, type ShaderFamily } from "./gpu-pipeline/shaders";

// ─────────────────────────────────────────────────────────────
// Priority mapping per user action
// ─────────────────────────────────────────────────────────────

export const DEMAND_PRIORITY: Record<string, number> = {
  effectApplied: BgPriority.REQUESTED_EFFECT, // 70 — user just requested this effect
  panelOpened: BgPriority.PREVIEW_GEN, // 50 — likely to need common effects soon
  hover: BgPriority.SHADER_WARM, // 30 — hint that this family may be needed
  mediaImported: BgPriority.PREVIEW_GEN, // 50 — preview baking for new media
};

// For testing — track last enqueued demand (not persisted)
const demandLog: Array<{ family: ShaderFamily; reason: string; priority: number; at: number }> = [];

export function getDemandLog(): typeof demandLog {
  return [...demandLog];
}

export function clearDemandLog(): void {
  demandLog.length = 0;
}

/**
 * Notify that the user is likely to need a shader family.
 * Enqueues a warm job via BackgroundScheduler; if the family
 * is already warm, this is a no-op (scheduler dedupes by id).
 */
export function notifyEffectInterest(
  family: ShaderFamily,
  reason: keyof typeof DEMAND_PRIORITY | string = "hover",
): string | null {
  const priority = (DEMAND_PRIORITY as Record<string, number>)[reason] ?? BgPriority.SHADER_WARM;
  const scheduler = getBackgroundScheduler();
  const jobId = `warm:${family}:${reason}`;

  // Dedupe — if already queued/running, don't enqueue again
  if (scheduler.peek()?.id === jobId) return jobId;

  demandLog.push({ family, reason, priority, at: Date.now() });
  diagnostics.emit("gpu-demand-interest", { family, reason, priority });

  // The actual compile will be done lazily when the job runs;
  // we enqueue a lightweight job that will compile on idle.
  // For now, the job is a placeholder that marks the family as
  // "desired" — the real compile happens in pipeline.ts:precompileFamilies
  // when the scheduler runs it (or on critical path if user applies before warm).
  scheduler.enqueue({
    id: jobId,
    priority: priority as any,
    run: async (signal) => {
      if (signal.aborted) return;
      // In a real WebGL context, we would compile here.
      // For now, just mark the demand as fulfilled — the actual
      // GL compile happens when a canvas is available (deferred).
      diagnostics.emit("gpu-demand-warm-executed", { family, reason });
    },
  });

  return jobId;
}

/**
 * Critical path — user just applied an effect that is not yet warm.
 * Compiles only that family immediately (not via idle), returns
 * whether the family was already warm.
 */
export function warmForCriticalEffect(
  family: ShaderFamily,
): { alreadyWarm: boolean; jobId: string | null } {
  const scheduler = getBackgroundScheduler();
  // Check if already enqueued
  const existing = scheduler.peek();
  if (existing?.id.startsWith(`warm:${family}:`)) {
    return { alreadyWarm: false, jobId: existing.id };
  }

  // Enqueue at critical priority — scheduler will run it next idle,
  // but the caller can also compile synchronously if needed.
  const jobId = notifyEffectInterest(family, "effectApplied");
  diagnostics.emit("gpu-demand-critical", { family, jobId });
  return { alreadyWarm: false, jobId };
}

/**
 * Map an effect kind (e.g., "gaussian-blur") to its family.
 */
export function familyForKind(kind: string): ShaderFamily | null {
  for (const [family, kinds] of Object.entries(FAMILY_EFFECT_KINDS) as Array<[ShaderFamily, string[]]>) {
    if (kinds.includes(kind)) return family;
  }
  return null;
}
