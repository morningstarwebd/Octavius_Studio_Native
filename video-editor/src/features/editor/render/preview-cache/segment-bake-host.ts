/**
 * preview-cache/segment-bake-host.ts
 *
 * V2 serial segment bake orchestrator.
 *
 * Iterates a `SegmentPlan` one segment at a time. No parallel
 * Remotion `Player`s, no shared GPU contention.
 *
 * Two bake paths:
 *  - `useFastBake = true` (default): uses `bake-engine.ts`, a direct
 *    OffscreenCanvas baker that reads the live <video> elements the
 *    Composition is already rendering. ~real-time per segment.
 *  - `useFastBake = false`: uses `renderSegment`, which mounts a
 *    hidden Remotion `Player` and seeks it frame-by-frame. Slow but
 *    captures GPU effects and transitions.
 *
 * After each segment is baked, the orchestrator dispatches
 * `applySegmentCache` to the engine in a single batched block, so
 * the timeline re-renders once, not once per segment.
 *
 * Concurrency, prefetch, and lookahead are explicitly out of scope
 * for v1.
 *
 * Phase 2: Added queue-based baking via the render queue for
 * background rendering without blocking the UI.
 */
import { engineStore } from "../../engine/engine-core";
import { planSegments, type SegmentPlan } from "./segment-planner";
import { renderSegment } from "./segment-render";
import { applySegmentCache } from "../../engine/commands";
import { previewCache, getCurrentTier } from "./manager";
import { hashSegment } from "./hash";
import { bakeSegmentFrames } from "./bake-engine";
import { nanoid } from "nanoid";
import type { SegmentCacheEntry } from "./types";
import { dbg } from "../../utils/debug-logger";
import {
  getRenderQueue,
  type RenderJob,
  type RenderPriority,
  type JobHandler,
} from "../render-queue";

/**
 * Queue handler that processes a single bake job using the existing
 * bake infrastructure.  Called by RenderQueue.drain() for each
 * dequeued job.
 *
 * This runs on the main thread and uses bakeWithFastEngine() for
 * plain video segments or renderSegment() for segments with effects.
 * The bake functions yield to the browser between frames, so the
 * UI stays responsive.
 *
 * Budget rule: during active playback, slow-path bakes (which mount
 * hidden Remotion Players) are deferred.  They compete for CPU/GPU
 * with the live player and cause frame drops.  Fast-path bakes
 * (plain OffscreenCanvas draws) are cheap and continue during
 * playback.  Slow-path jobs are marked done without baking so the
 * queue moves on; they will be re-enqueued when the user pauses or
 * seeks.
 */
const bakeJobHandler: JobHandler = async (job: RenderJob) => {
  const state = engineStore.getState();
  const ctrl = job.abortController;

  // hasSlowPathEffects excludes text/caption overlays — those can be
  // rendered to OffscreenCanvas directly via the fast bake path.
  const needsSlowPath = hasSlowPathEffects(state, job.startMs, job.endMs);

  // During active playback, defer slow-path bakes.  They mount
  // hidden Remotion Players that compete for CPU/GPU with the live
  // player and cause visible frame drops.  Fast-path bakes
  // (OffscreenCanvas draws) are cheap and safe to run anytime.
  const isPlaying = state.ui?.isPlaying ?? false;
  if (isPlaying && needsSlowPath) {
    dbg("bake", `bakeJobHandler: DEFERRED (slow-path during playback)`, {
      id: job.id,
      startMs: job.startMs,
      endMs: job.endMs,
      tier: job.tier,
    });
    // Mark as done so the queue moves on.  The segment will be
    // re-enqueued when the prefetch logic detects it's needed
    // again (e.g. when the user pauses or seeks).
    return;
  }

  const path = needsSlowPath ? "slow" : "fast";

  dbg("bake", `bakeJobHandler: processing job`, {
    id: job.id,
    startMs: job.startMs,
    endMs: job.endMs,
    tier: job.tier,
    path,
  });

  const segStart = performance.now();

  // Create a SegmentPlan entry for the existing bake functions.
  const seg: SegmentPlan = {
    startMs: job.startMs,
    endMs: job.endMs,
    boundaryReason: "gap",
  };

  let entry: SegmentCacheEntry;
  if (path === "fast") {
    entry = await bakeWithFastEngine(state, seg, ctrl, ({ fraction }) => {
      job.progress = fraction;
    });
  } else {
    entry = await renderSegment({
      startMs: job.startMs,
      endMs: job.endMs,
      boundaryReason: "gap",
      signal: ctrl.signal,
      onProgress: ({ fraction }) => {
        job.progress = fraction;
      },
    });
  }

  // Dispatch the new cache entry to the engine so the timeline
  // re-renders with the cached segment available.
  engineStore.dispatch(
    applySegmentCache(entry.clipIds, entry.id, entry.compositionHash),
  );

  const segMs = performance.now() - segStart;
  dbg("bake", `bakeJobHandler: DONE`, {
    id: job.id,
    entryId: entry.id,
    startMs: entry.startMs,
    endMs: entry.endMs,
    bakeMs: segMs.toFixed(0),
    path,
  });
};

/**
 * ANSWERS: "Does this segment contain ANY effects that differ
 * between the fast bake path and the live Remotion path?"
 *
 * INCLUDES text/caption overlays because the slow Remotion path
 * renders them with full animation, word highlighting, and
 * keyframed transforms.
 *
 * Used by: code paths that need to know about ANY visual
 * difference (e.g., status bar coloring, validation checks).
 */
function hasEffectsInRange(
  state: ReturnType<typeof engineStore.getState>,
  startMs: number,
  endMs: number,
): boolean {
  // 1. Clip-level effects: any video clip with appliedEffects that
  //    overlaps the range forces the slow path.
  for (const clip of Object.values(state.clips)) {
    if (clip.display.to <= startMs || clip.display.from >= endMs) continue;
    if (clip.type !== "video") continue;
    const effects = (clip as any).appliedEffects as Array<{ enabled?: boolean }> | undefined;
    if (effects && effects.length > 0) return true;
  }
  // 2. Text/caption overlays: these are rendered by the Remotion
  //    Composition tree and cannot be captured by the canvas baker.
  //    Any overlapping text/caption forces the slow path.
  for (const clip of Object.values(state.clips)) {
    if (clip.display.to <= startMs || clip.display.from >= endMs) continue;
    if (clip.type === "text" || clip.type === "caption") return true;
  }
  // 3. Adjustment layers with effects: these apply effects to all
  //    layers below them and must be rendered by Remotion.
  for (const clip of Object.values(state.clips)) {
    if (clip.display.to <= startMs || clip.display.from >= endMs) continue;
    if (clip.type !== "adjustment") continue;
    const effects = (clip as any).appliedEffects as Array<{ enabled?: boolean }> | undefined;
    if (effects && effects.length > 0) return true;
  }
  // 4. Transitions: transitions are stored in state.transitions with
  //    outgoingClipId / incomingClipId.  We need the transition's
  //    time window on the timeline, which depends on the alignment:
  //      start: [outgoing.display.to, outgoing.display.to + durationMs]
  //      end:   [outgoing.display.to - durationMs, outgoing.display.to]
  //      center:[outgoing.display.to - durationMs/2, + durationMs/2]
  //    If the segment overlaps the transition window at all, route to
  //    the slow path.
  for (const t of Object.values(state.transitions ?? {}) as Array<{
    outgoingClipId: string;
    durationMs: number;
    alignment: "center" | "start" | "end";
  }>) {
    if (!t || !t.outgoingClipId) continue;
    const out_clip = (state.clips as Record<string, { display?: { to?: number } }>)[t.outgoingClipId];
    if (!out_clip) continue;
    const cut = out_clip.display?.to ?? 0;
    let s: number;
    let e: number;
    if (t.alignment === "start") { s = cut; e = cut + t.durationMs; }
    else if (t.alignment === "end") { s = cut - t.durationMs; e = cut; }
    else { const half = t.durationMs / 2; s = cut - half; e = cut + half; }
    // Overlap test: [s, e) and [startMs, endMs) overlap iff s < endMs && e > startMs
    if (s < endMs && e > startMs) return true;
  }
  // 5. Global grading: affects all clips when enabled.
  if (state.globalGrading?.enabled) return true;
  return false;
}

/**
 * ANSWERS: "Does this segment require the slow Remotion bake
 * path specifically, EXCLUDING text/caption overlays?"
 *
 * EXCLUDES text/caption because the fast bake engine renders
 * them via Canvas 2D when FidelityPolicy is "draft".
 * When FidelityPolicy is "high-quality", the caller should
 * force the slow path for text segments via the fidelity
 * parameter, not via this function.
 *
 * Used by: bakeJobHandler and runSerialSegmentBake to decide
 * between fast (OffscreenCanvas) and slow (Remotion) bake.
 *
 * These two functions intentionally answer different questions:
 *   hasEffectsInRange  → "any visual difference at all?"
 *   hasSlowPathEffects → "needs Remotion specifically?"
 */
function hasSlowPathEffects(
  state: ReturnType<typeof engineStore.getState>,
  startMs: number,
  endMs: number,
): boolean {
  // 1. Clip-level effects on video clips
  for (const clip of Object.values(state.clips)) {
    if (clip.display.to <= startMs || clip.display.from >= endMs) continue;
    if (clip.type !== "video") continue;
    const effects = (clip as any).appliedEffects as Array<{ enabled?: boolean }> | undefined;
    if (effects && effects.length > 0) return true;
  }
  // NOTE: text/caption overlays are intentionally excluded — they can
  // be rendered to OffscreenCanvas directly without Remotion.
  // 3. Adjustment layers with effects
  for (const clip of Object.values(state.clips)) {
    if (clip.display.to <= startMs || clip.display.from >= endMs) continue;
    if (clip.type !== "adjustment") continue;
    const effects = (clip as any).appliedEffects as Array<{ enabled?: boolean }> | undefined;
    if (effects && effects.length > 0) return true;
  }
  // 4. Transitions
  for (const t of Object.values(state.transitions ?? {}) as Array<{
    outgoingClipId: string;
    durationMs: number;
    alignment: "center" | "start" | "end";
  }>) {
    if (!t || !t.outgoingClipId) continue;
    const out_clip = (state.clips as Record<string, { display?: { to?: number } }>)[t.outgoingClipId];
    if (!out_clip) continue;
    const cut = out_clip.display?.to ?? 0;
    let s: number;
    let e: number;
    if (t.alignment === "start") { s = cut; e = cut + t.durationMs; }
    else if (t.alignment === "end") { s = cut - t.durationMs; e = cut; }
    else { const half = t.durationMs / 2; s = cut - half; e = cut + half; }
    if (s < endMs && e > startMs) return true;
  }
  // 5. Global grading
  if (state.globalGrading?.enabled) return true;
  return false;
}

export interface SerialBakeOptions {
  startMs: number;
  endMs: number;
  signal?: AbortSignal;
  /**
   * Use the direct OffscreenCanvas baker (default: true). The fast
   * baker cannot reproduce GPU effects, transitions, or text masks,
   * so the cached entry will show as "green" for plain video and
   * "yellow" for everything else. Set to false to fall back to the
   * hidden-Remotion renderer.
   */
  useFastBake?: boolean;
  onProgress?: (info: {
    segmentIndex: number;
    totalSegments: number;
    segmentFraction: number;
    overallFraction: number;
    currentEntry: SegmentCacheEntry | null;
  }) => void;
}

async function bakeWithFastEngine(
  state: ReturnType<typeof engineStore.getState>,
  plan: SegmentPlan,
  ctrl: AbortController,
  onProgress?: (info: { frame: number; totalFrames: number; fraction: number }) => void,
): Promise<SegmentCacheEntry> {
  const seq = state.sequences?.[state.rootSequenceId];
  const width = seq?.canvas?.width ?? 1280;
  const height = seq?.canvas?.height ?? 720;
  const fps = seq?.fps ?? 30;

  const { blob, mimeType } = await bakeSegmentFrames(state, {
    startMs: plan.startMs,
    endMs: plan.endMs,
    width,
    height,
    fps,
    signal: ctrl.signal,
    onProgress,
  });

  if (ctrl.signal.aborted) {
    throw new DOMException("render aborted", "AbortError");
  }

  const hashes = hashSegment(state, plan.startMs, plan.endMs, { width, height }, fps);
  const id = nanoid();
  const blobKey = `segment-${id}`;
  return previewCache.setSegment(
    {
      id,
      kind: "segment",
      rootSequenceId: state.rootSequenceId,
      blobKey,
      codec: mimeType as SegmentCacheEntry["codec"],
      width,
      height,
      fps,
      compositionHash: hashes.compositionHash,
      startMs: plan.startMs,
      endMs: plan.endMs,
      boundaryReason: plan.boundaryReason,
      clipIds: hashes.clipIds,
      transitionIds: hashes.transitionIds,
    },
    blob,
  );
}

function yieldToBrowser(): Promise<void> {
  return new Promise<void>((resolve) => {
    if (typeof (globalThis as any).requestIdleCallback === "function") {
      (globalThis as any).requestIdleCallback(() => resolve());
    } else {
      setTimeout(resolve, 0);
    }
  });
}

export async function runSerialSegmentBake(opts: SerialBakeOptions): Promise<SegmentCacheEntry[]> {
  const state = engineStore.getState();
  const plan: SegmentPlan[] = planSegments(state, opts.startMs, opts.endMs);

  dbg("bake", `runSerialSegmentBake: PLAN`, {
    startMs: opts.startMs,
    endMs: opts.endMs,
    totalSegments: plan.length,
    useFastBake: opts.useFastBake !== false,
    segments: plan.map((s, i) => ({
      index: i,
      startMs: s.startMs,
      endMs: s.endMs,
      durationMs: s.endMs - s.startMs,
      reason: s.boundaryReason,
    })),
  });

  if (plan.length === 0) return [];

  const ctrl = new AbortController();
  if (opts.signal) {
    if (opts.signal.aborted) {
      throw new DOMException("aborted", "AbortError");
    }
    opts.signal.addEventListener("abort", () => ctrl.abort());
  }

  const useFast = opts.useFastBake !== false;
  const out: SegmentCacheEntry[] = [];

  // Yield to the browser between segments so the UI stays responsive
  // and the user can cancel the bake. We do this at the top of the
  // loop so the FIRST segment does not block immediately after a
  // long-running click handler.
  let lastYield = performance.now();
  const YIELD_EVERY_MS = 50;

  for (let i = 0; i < plan.length; i++) {
    if (ctrl.signal.aborted) throw new DOMException("aborted", "AbortError");
    const seg = plan[i];

    if (performance.now() - lastYield > YIELD_EVERY_MS) {
      await yieldToBrowser();
      lastYield = performance.now();
    }

    const needsSlowPath = hasSlowPathEffects(state, seg.startMs, seg.endMs);
    const path = useFast && !needsSlowPath ? "fast" : "slow";

    dbg("bake", `BAKING segment ${i + 1}/${plan.length}`, {
      segmentIndex: i,
      startMs: seg.startMs,
      endMs: seg.endMs,
      durationMs: seg.endMs - seg.startMs,
      reason: seg.boundaryReason,
      hasEffects: needsSlowPath,
      path,
      totalSegments: plan.length,
    });

    const segStart = performance.now();
    const entry = path === "fast"
      ? await bakeWithFastEngine(state, seg, ctrl, ({ fraction }) => {
          opts.onProgress?.({
            segmentIndex: i,
            totalSegments: plan.length,
            segmentFraction: fraction,
            overallFraction: (i + fraction) / plan.length,
            currentEntry: out[out.length - 1] ?? null,
          });
        })
      : await renderSegment({
          startMs: seg.startMs,
          endMs: seg.endMs,
          boundaryReason: seg.boundaryReason,
          signal: ctrl.signal,
          onProgress: ({ fraction }) => {
            opts.onProgress?.({
              segmentIndex: i,
              totalSegments: plan.length,
              segmentFraction: fraction,
              overallFraction: (i + fraction) / plan.length,
              currentEntry: out[out.length - 1] ?? null,
            });
          },
        });
    out.push(entry);

    const segMs = performance.now() - segStart;
    dbg("bake", `SEGMENT ${i + 1}/${plan.length} DONE`, {
      entryId: entry.id,
      startMs: entry.startMs,
      endMs: entry.endMs,
      bakeMs: segMs.toFixed(0),
      path,
    });

    opts.onProgress?.({
      segmentIndex: i,
      totalSegments: plan.length,
      segmentFraction: 1,
      overallFraction: (i + 1) / plan.length,
      currentEntry: entry,
    });
  }

  dbg("bake", `DISPATCHING ${out.length} segment cache entries to engine`, {
    entryIds: out.map(e => e.id),
  });

  engineStore.beginBatch();
  try {
    for (const entry of out) {
      engineStore.dispatch(
        applySegmentCache(entry.clipIds, entry.id, entry.compositionHash),
      );
      dbg("bake", `DISPATCHED segment cache`, {
        entryId: entry.id,
        clipIds: entry.clipIds,
        compositionHash: entry.compositionHash.substring(0, 20),
      });
    }
  } finally {
    engineStore.endBatch();
  }

  dbg("bake", `runSerialSegmentBake: ALL DONE`, {
    totalBaked: out.length,
  });

  return out;
}

// ---- Queue-based baking (Phase 2) ----

/**
 * Submit a segment range for background baking via the render queue.
 * Jobs are enqueued with the specified priority and will be processed
 * by the background render worker without blocking the UI.
 *
 * @param opts - Bake options (startMs, endMs, priority, tier)
 * @returns Array of job IDs that were enqueued
 */
export async function enqueueSegmentBake(opts: {
  startMs: number;
  endMs: number;
  priority?: RenderPriority;
  tier?: string;
  signal?: AbortSignal;
  onJobComplete?: (entry: SegmentCacheEntry) => void;
}): Promise<string[]> {
  const state = engineStore.getState();
  const tier = opts.tier ?? getCurrentTier();
  const plan: SegmentPlan[] = planSegments(
    state,
    opts.startMs,
    opts.endMs,
    tier as any,
  );

  if (plan.length === 0) return [];

  const queue = getRenderQueue(bakeJobHandler);
  const jobIds: string[] = [];

  dbg("bake", `enqueueSegmentBake`, {
    startMs: opts.startMs,
    endMs: opts.endMs,
    priority: opts.priority ?? "background",
    tier,
    totalSegments: plan.length,
  });

  for (const seg of plan) {
    const jobId = `seg-${nanoid()}`;
    const job: RenderJob = {
      id: jobId,
      priority: opts.priority ?? "background",
      startMs: seg.startMs,
      endMs: seg.endMs,
      tier,
      status: "pending",
      abortController: new AbortController(),
      enqueuedAt: Date.now(),
      progress: 0,
      onDone: async () => {
        // The job was processed by the worker — we need to get the
        // blob and create the cache entry.  In a full implementation,
        // the worker would transfer the blob back and we'd call
        // previewCache.setSegment here.
        dbg("bake", `queue job done`, { jobId, startMs: seg.startMs, endMs: seg.endMs });
      },
      onError: (error) => {
        dbg("bake", `queue job failed`, { jobId, error: error.message });
      },
    };

    // Chain abort signal from caller.
    if (opts.signal) {
      opts.signal.addEventListener("abort", () => job.abortController.abort());
    }

    queue.enqueue(job);
    jobIds.push(jobId);
  }

  // Start draining the queue.
  queue.drain().catch((err) => {
    dbg("bake", `queue drain error`, { error: err.message });
  });

  return jobIds;
}

/**
 * Reprioritize pending bake jobs based on current playhead and
 * visible range.  Called when the user scrolls or seeks.
 */
export function reprioritizeBakeJobs(
  playheadMs: number,
  visibleStartMs: number,
  visibleEndMs: number,
): void {
  const queue = getRenderQueue();
  queue.reprioritize(playheadMs, visibleStartMs, visibleEndMs);
}

/**
 * Cancel all pending bake jobs (e.g., when the user makes a large
 * edit that invalidates everything).
 */
export function cancelAllBakeJobs(): void {
  const queue = getRenderQueue();
  queue.cancelAll();
}

/**
 * Get current render queue stats for the dashboard.
 */
export function getRenderQueueStats() {
  return getRenderQueue().getStats();
}