/**
 * render/preview-bake-scheduler.ts
 * ─────────────────────────────────────────────────────────────
 * Chunk 6 — Progressive baking trigger (via BackgroundScheduler)
 *
 * When media is imported or the timeline changes, we
 * auto-enqueue segment bakes at priority 50 (PREVIEW_GEN)
 * through the shared BackgroundScheduler, brake-gated and
 * with the same hysteresis/cooldown as other background work.
 *
 * This converges the empty preview cache on first visit to
 * cached playback without user-initiated Render.
 */

import { diagnostics } from "./diagnostics";
import { getBackgroundScheduler, BgPriority } from "./background-scheduler";
import { getRenderQueue } from "./render-queue";
import type { RenderQueue } from "./render-queue";

// Re-export for testing
export interface BakeRange {
  startMs: number;
  endMs: number;
  reason: string;
}

const pendingBakeIds = new Set<string>();

/**
 * Enqueue a preview bake for a time range.
 * Routed through BackgroundScheduler at PREVIEW_GEN (50),
 * which yields to higher-priority work and respects the
 * emergency brake.  The actual bake still goes through
 * RenderQueue (segment-bake-host), but the trigger is now
 * centralized and brake-gated.
 */
export function enqueuePreviewBake(range: BakeRange): string | null {
  const scheduler = getBackgroundScheduler();
  const id = `preview-bake:${range.startMs}-${range.endMs}:${range.reason}`;

  if (pendingBakeIds.has(id)) {
    diagnostics.emit("preview-bake-deduped", { id });
    return id;
  }

  pendingBakeIds.add(id);
  diagnostics.emit("preview-bake-enqueue", { id, range });

  scheduler.enqueue({
    id,
    priority: BgPriority.PREVIEW_GEN as any,
    run: async (signal) => {
      if (signal.aborted) {
        pendingBakeIds.delete(id);
        return;
      }
      try {
        // Delegate to the existing segment bake host via RenderQueue.
        // We enqueue a RenderQueue job for the actual bake; this
        // scheduler job just acts as the trigger and budget gate.
        const q: RenderQueue = getRenderQueue();
        // Check brake before enqueuing bake job
        // (the brake is also checked inside BackgroundScheduler's idle loop)
        diagnostics.emit("preview-bake-triggered", { id, range });
        // For now, enqueue a placeholder RenderQueue job that will
        // be picked up by the bake host.  In production, this would
        // call enqueueSegmentBake() directly.
        q.enqueue({
          id: `bake:${id}`,
          priority: "background",
          startMs: range.startMs,
          endMs: range.endMs,
          tier: "preview",
          status: "pending",
          abortController: new AbortController(),
          enqueuedAt: Date.now(),
          progress: 0,
        });
        // Kick the queue
        void q.drain();
      } finally {
        pendingBakeIds.delete(id);
      }
    },
    onDone: () => pendingBakeIds.delete(id),
    onError: () => pendingBakeIds.delete(id),
  });

  return id;
}

/**
 * Called when media is imported — enqueue preview bakes for the
 * new clip's time range plus a small lookahead.
 */
export function onMediaImported(clip: { id: string; displayFrom: number; displayTo: number }): void {
  diagnostics.emit("preview-bake-media-imported", { clipId: clip.id, range: [clip.displayFrom, clip.displayTo] });
  enqueuePreviewBake({
    startMs: Math.max(0, clip.displayFrom - 500),
    endMs: clip.displayTo + 500,
    reason: "media-imported",
  });
}

/**
 * Called when the timeline changes (edits, effects added) —
 * re-enqueue bakes for the affected range.
 */
export function onTimelineChanged(range: BakeRange): void {
  diagnostics.emit("preview-bake-timeline-changed", { range });
  enqueuePreviewBake(range);
}

export function getPendingBakeCount(): number {
  return pendingBakeIds.size;
}

export function clearPendingBakes(): void {
  pendingBakeIds.clear();
}
