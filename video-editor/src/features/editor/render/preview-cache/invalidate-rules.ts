/**
 * preview-cache/invalidate-rules.ts
 *
 * Smart invalidation rules for the preview cache.
 *
 * When the engine state changes (clip added/removed, effect toggled,
 * transition modified, etc.), we need to invalidate cached segments
 * that are now stale.  Instead of invalidating entire segments (which
 * can be 5-60s), we return the precise dirty time ranges so only the
 * affected sub-ranges need re-rendering.
 *
 * This enables partial re-bake: if an effect is toggled at 15s, only
 * the segment(s) covering that time are invalidated, not the entire
 * timeline.
 *
 * Rules:
 *   1. Clip display range change → invalidate the union of old and new ranges
 *   2. Effect added/removed/toggled → invalidate the clip's display range
 *   3. Transition added/removed/modified → invalidate the transition window
 *   4. Global grading toggled → invalidate everything
 *   5. Track order changed → invalidate everything (layering changed)
 *   6. Clip trim change → invalidate the clip's display range
 *   7. Clip transform change → invalidate the clip's display range
 *   8. Clip removed → invalidate the clip's old display range
 */

import type { Clip, Project, Transition } from "../../engine/engine-core";
import type { InvalidateContext, SegmentCacheEntry } from "./types";
import { hashSegment, clipsInRange, transitionsInRange } from "./hash";
import { dbg } from "../../utils/debug-logger";

// ---- Dirty range types ----

export interface DirtyRange {
  startMs: number;
  endMs: number;
  reason: string;
}

// ---- Helpers ----

function clipRange(clip: Clip): { startMs: number; endMs: number } {
  return {
    startMs: clip.display.from,
    endMs: clip.display.to,
  };
}

function transitionRange(
  t: Transition,
  state: Project,
): { startMs: number; endMs: number } | null {
  const outgoing = state.clips[t.outgoingClipId];
  if (!outgoing) return null;
  const cut = outgoing.display.to;
  switch (t.alignment) {
    case "start":
      return { startMs: cut, endMs: cut + t.durationMs };
    case "end":
      return { startMs: cut - t.durationMs, endMs: cut };
    case "center":
    default: {
      const half = t.durationMs / 2;
      return { startMs: cut - half, endMs: cut + half };
    }
  }
}

function rangesOverlap(
  a: { startMs: number; endMs: number },
  b: { startMs: number; endMs: number },
): boolean {
  return a.startMs < b.endMs && b.startMs < a.endMs;
}

function expandRange(
  range: { startMs: number; endMs: number },
  padMs: number,
): { startMs: number; endMs: number } {
  return {
    startMs: Math.max(0, range.startMs - padMs),
    endMs: range.endMs + padMs,
  };
}

// ---- Main invalidation function ----

/**
 * Compute the dirty time ranges after an engine state change.
 * Returns an array of time ranges that need re-rendering.
 *
 * These ranges are used by the render queue to schedule partial
 * re-bakes instead of invalidating entire segments.
 */
export async function invalidateOnEngineChange(
  ctx: InvalidateContext,
): Promise<DirtyRange[]> {
  const { prev, next, action } = ctx;
  const dirty: DirtyRange[] = [];
  const actionType = (action as any)?.type ?? "unknown";

  dbg("invalidate", `invalidateOnEngineChange: action=${actionType}`, {
    prevClipCount: Object.keys(prev.clips).length,
    nextClipCount: Object.keys(next.clips).length,
  });

  // Rule 4: Global grading toggled → invalidate everything
  if (
    prev.globalGrading?.enabled !== next.globalGrading?.enabled ||
    JSON.stringify(prev.globalGrading?.params) !==
      JSON.stringify(next.globalGrading?.params)
  ) {
    const duration = getNextDuration(next);
    dirty.push({
      startMs: 0,
      endMs: duration,
      reason: "global-grading",
    });
    dbg("invalidate", `global grading changed, invalidating full timeline`, {
      duration,
    });
    return dirty; // Everything is dirty, no need for finer-grained checks
  }

  // Rule 5: Track order changed → invalidate everything
  const prevTrackOrder = Object.values(prev.tracks)
    .map((t) => `${t.id}:${t.order}`)
    .sort()
    .join(",");
  const nextTrackOrder = Object.values(next.tracks)
    .map((t) => `${t.id}:${t.order}`)
    .sort()
    .join(",");
  if (prevTrackOrder !== nextTrackOrder) {
    const duration = getNextDuration(next);
    dirty.push({
      startMs: 0,
      endMs: duration,
      reason: "track-order",
    });
    dbg("invalidate", `track order changed, invalidating full timeline`);
    return dirty;
  }

  // Build clip lookup maps.
  const prevClips = new Map(Object.entries(prev.clips));
  const nextClips = new Map(Object.entries(next.clips));

  // Rule 8: Clip removed → invalidate old range
  for (const [id, clip] of prevClips) {
    if (!nextClips.has(id)) {
      const range = clipRange(clip as Clip);
      dirty.push({ ...range, reason: "clip-removed" });
      dbg("invalidate", `clip removed`, { clipId: id, range });
    }
  }

  // Rules 1, 2, 3, 6, 7: Clip changes
  for (const [id, nextClip] of nextClips) {
    const prevClip = prevClips.get(id) as Clip | undefined;
    const nc = nextClip as Clip;

    if (!prevClip) {
      // New clip added — invalidate its range.
      const range = clipRange(nc);
      dirty.push({ ...range, reason: "clip-added" });
      dbg("invalidate", `clip added`, { clipId: id, range });
      continue;
    }

    // Rule 1: Display range changed
    const prevRange = clipRange(prevClip);
    const nextRange = clipRange(nc);
    if (
      prevRange.startMs !== nextRange.startMs ||
      prevRange.endMs !== nextRange.endMs
    ) {
      // Invalidate union of old and new ranges (with padding for overlap).
      const unionStart = Math.min(prevRange.startMs, nextRange.startMs);
      const unionEnd = Math.max(prevRange.endMs, nextRange.endMs);
      dirty.push({
        startMs: unionStart,
        endMs: unionEnd,
        reason: "clip-display-changed",
      });
      dbg("invalidate", `clip display range changed`, {
        clipId: id,
        oldRange: prevRange,
        newRange: nextRange,
      });
    }

    // Rule 2: Effects changed
    const prevEffects = JSON.stringify(
      (prevClip.appliedEffects ?? []).map((e) => ({
        id: e.id,
        kind: e.kind,
        enabled: e.enabled,
        params: e.params,
      })),
    );
    const nextEffects = JSON.stringify(
      (nc.appliedEffects ?? []).map((e) => ({
        id: e.id,
        kind: e.kind,
        enabled: e.enabled,
        params: e.params,
      })),
    );
    if (prevEffects !== nextEffects) {
      // Expand range slightly for effect transitions.
      dirty.push({
        ...expandRange(nextRange, 500),
        reason: "effects-changed",
      });
      dbg("invalidate", `effects changed`, { clipId: id });
    }

    // Rule 6: Trim changed
    const prevTrim = JSON.stringify(prevClip.trim);
    const nextTrim = JSON.stringify(nc.trim);
    if (prevTrim !== nextTrim) {
      dirty.push({
        ...expandRange(nextRange, 500),
        reason: "trim-changed",
      });
      dbg("invalidate", `trim changed`, { clipId: id });
    }

    // Rule 7: Transform changed
    const prevTransform = JSON.stringify({
      x: prevClip.transform?.x,
      y: prevClip.transform?.y,
      scaleX: prevClip.transform?.scaleX,
      scaleY: prevClip.transform?.scaleY,
      rotate: prevClip.transform?.rotate,
      opacity: prevClip.transform?.opacity,
    });
    const nextTransform = JSON.stringify({
      x: nc.transform?.x,
      y: nc.transform?.y,
      scaleX: nc.transform?.scaleX,
      scaleY: nc.transform?.scaleY,
      rotate: nc.transform?.rotate,
      opacity: nc.transform?.opacity,
    });
    if (prevTransform !== nextTransform) {
      dirty.push({
        ...expandRange(nextRange, 500),
        reason: "transform-changed",
      });
      dbg("invalidate", `transform changed`, { clipId: id });
    }

    // Rule 3: Rotoscope changed
    if (
      prevClip.rotoscopeMatteSetId !== nc.rotoscopeMatteSetId ||
      prevClip.rotoscopeMatteVersion !== nc.rotoscopeMatteVersion ||
      prevClip.isRotoscopeSubject !== nc.isRotoscopeSubject ||
      prevClip.rotoscopeSourceTrackId !== nc.rotoscopeSourceTrackId
    ) {
      dirty.push({
        ...expandRange(nextRange, 500),
        reason: "rotoscope-changed",
      });
      dbg("invalidate", `rotoscope changed`, { clipId: id });
    }
  }

  // Rule 3: Transition changes
  const prevTransitions = new Map(
    Object.entries(prev.transitions ?? {}) as [string, Transition][],
  );
  const nextTransitions = new Map(
    Object.entries(next.transitions ?? {}) as [string, Transition][],
  );

  for (const [id, t] of nextTransitions) {
    const prevT = prevTransitions.get(id);
    if (!prevT) {
      // New transition added.
      const range = transitionRange(t, next);
      if (range) {
        dirty.push({ ...range, reason: "transition-added" });
        dbg("invalidate", `transition added`, { transitionId: id, range });
      }
      continue;
    }

    // Transition modified.
    if (
      prevT.durationMs !== t.durationMs ||
      prevT.alignment !== t.alignment ||
      prevT.kind !== t.kind ||
      JSON.stringify(prevT.params) !== JSON.stringify(t.params)
    ) {
      const range = transitionRange(t, next);
      if (range) {
        dirty.push({ ...range, reason: "transition-modified" });
        dbg("invalidate", `transition modified`, { transitionId: id, range });
      }
    }
  }

  for (const [id] of prevTransitions) {
    if (!nextTransitions.has(id)) {
      // Transition removed — invalidate the old transition range.
      const prevT = prevTransitions.get(id)!;
      const range = transitionRange(prevT, prev);
      if (range) {
        dirty.push({ ...range, reason: "transition-removed" });
        dbg("invalidate", `transition removed`, { transitionId: id, range });
      }
    }
  }

  // Deduplicate and merge overlapping ranges.
  const merged = mergeDirtyRanges(dirty);

  dbg("invalidate", `computed dirty ranges`, {
    rawCount: dirty.length,
    mergedCount: merged.length,
    ranges: merged.map((r) => ({
      reason: r.reason,
      startMs: r.startMs,
      endMs: r.endMs,
      durationMs: r.endMs - r.startMs,
    })),
  });

  return merged;
}

// ---- Range merging ----

function mergeDirtyRanges(ranges: DirtyRange[]): DirtyRange[] {
  if (ranges.length === 0) return [];

  // Sort by start time.
  const sorted = [...ranges].sort((a, b) => a.startMs - b.startMs);
  const merged: DirtyRange[] = [sorted[0]];

  for (let i = 1; i < sorted.length; i++) {
    const last = merged[merged.length - 1];
    const cur = sorted[i];

    // Merge overlapping or adjacent ranges (within 100ms).
    if (cur.startMs <= last.endMs + 100) {
      last.endMs = Math.max(last.endMs, cur.endMs);
      last.reason = `${last.reason}+${cur.reason}`;
    } else {
      merged.push(cur);
    }
  }

  return merged;
}

// ---- Helpers ----

function getNextDuration(state: Project): number {
  const seq = state.sequences?.[state.rootSequenceId];
  return seq?.duration ?? 0;
}

// ---- Segment-level invalidation ----

/**
 * Check if a cached segment is still valid given the current engine
 * state.  Returns true if the segment's composition hash still matches.
 */
export function isSegmentValid(
  segment: SegmentCacheEntry,
  state: Project,
): boolean {
  const expected = hashSegment(
    state,
    segment.startMs,
    segment.endMs,
    { width: segment.width, height: segment.height },
    segment.fps,
  );
  return expected.compositionHash === segment.compositionHash;
}

/**
 * Find all segments that overlap a dirty range.
 */
export function findAffectedSegments(
  segments: SegmentCacheEntry[],
  dirtyRange: DirtyRange,
): SegmentCacheEntry[] {
  return segments.filter(
    (s) =>
      s.startMs < dirtyRange.endMs && s.endMs > dirtyRange.startMs,
  );
}

/**
 * Given a dirty range and existing segment boundaries, compute the
 * minimal sub-ranges that need re-rendering.
 *
 * For example, if a dirty range is [10s, 20s] and segments are at
 * [0-15s, 15-30s], the sub-ranges are [10-15s, 15-20s].
 */
export function computeSubRanges(
  dirtyRange: DirtyRange,
  segmentBoundaries: number[],
): Array<{ startMs: number; endMs: number }> {
  const subs: Array<{ startMs: number; endMs: number }> = [];
  const sorted = [...segmentBoundaries].sort((a, b) => a - b);

  // Find the first boundary >= dirtyRange.startMs.
  let start = dirtyRange.startMs;
  for (const b of sorted) {
    if (b <= start) continue;
    if (b >= dirtyRange.endMs) break;
    subs.push({ startMs: start, endMs: b });
    start = b;
  }
  // Final sub-range.
  if (start < dirtyRange.endMs) {
    subs.push({ startMs: start, endMs: dirtyRange.endMs });
  }

  return subs;
}
