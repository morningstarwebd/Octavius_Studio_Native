/**
 * presentation-clip.ts
 *
 * Cached, computed clip state for the render pipeline. Each PresentationClip
 * is a snapshot of a clip's rendering parameters at a specific point in time,
 * including transition adjustments (extended display ranges, compensated trims).
 *
 * Cache invalidation uses object-attached revisions — each clip carries its
 * own version counter that increments on mutation. This avoids global counters
 * and makes cache invalidation per-clip rather than per-frame.
 *
 * Design:
 * - PresentationClip is immutable (frozen)
 * - Created via computePresentationClip() which checks the cache first
 * - Cache key: `${clipId}__${clipRevision}__${overlapRevision}`
 * - Revision is a monotonically increasing integer attached to the source clip
 */

import type { ClipRef, TransitionRef } from "./transition-context";
import { computeSourceTime } from "./transition-context";

// ── Types ───────────────────────────────────────────────────────

export interface PresentationClip {
  /** Original clip ID */
  readonly id: string;
  /** Display range (possibly adjusted for transitions) */
  readonly display: { from: number; to: number };
  /** Trim range (possibly compensated for transition overlap) */
  readonly trim: { from: number; to: number };
  /** Clip type (video, image, etc.) */
  readonly type: string;
  /** Clip details (playbackRate, src, etc.) */
  readonly details: Record<string, unknown>;
  /** Revision of the source clip when this was computed */
  readonly sourceRevision: number;
  /** Revision of the overlap when this was computed (0 if no overlap) */
  readonly overlapRevision: number;
  /** Whether this clip has been adjusted for a transition */
  readonly isAdjusted: boolean;
  /** The transition ID this clip is adjusted for (null if none) */
  readonly transitionId: string | null;
}

export interface RevisionedClip {
  /** The clip reference */
  readonly clip: ClipRef;
  /** Monotonically increasing revision counter */
  readonly revision: number;
}

export interface PresentationClipCache {
  /** Get or compute a PresentationClip */
  get(
    clip: RevisionedClip,
    overlapRevision: number,
    adjustFor?: {
      transitionId: string;
      overlapStart: number;
      overlapEnd: number;
      outgoingClipId: string;
      incomingClipId: string;
    },
  ): PresentationClip;
  /** Invalidate all entries for a clip */
  invalidate(clipId: string): void;
  /** Clear the entire cache */
  clear(): void;
  /** Number of cached entries */
  readonly size: number;
}

// ── Factory ─────────────────────────────────────────────────────

function buildPresentationClip(
  clip: ClipRef,
  sourceRevision: number,
  overlapRevision: number,
  display: { from: number; to: number },
  trim: { from: number; to: number },
  isAdjusted: boolean,
  transitionId: string | null,
): PresentationClip {
  return Object.freeze({
    id: clip.id,
    display: Object.freeze({ from: display.from, to: display.to }),
    trim: Object.freeze({ from: trim.from, to: trim.to }),
    type: clip.type,
    details: clip.details,
    sourceRevision,
    overlapRevision,
    isAdjusted,
    transitionId,
  });
}

/**
 * Compute the adjusted display and trim for a clip involved in a transition.
 */
function computeAdjustedClip(
  clip: ClipRef,
  overlapStart: number,
  overlapEnd: number,
  isOutgoing: boolean,
): { display: { from: number; to: number }; trim: { from: number; to: number } } {
  if (isOutgoing) {
    // Extend display.to to overlap.end
    if (clip.display.to >= overlapEnd) {
      return { display: clip.display, trim: clip.trim };
    }
    return {
      display: { from: clip.display.from, to: overlapEnd },
      trim: clip.trim,
    };
  } else {
    // Pull display.from back to overlap.start, compensate trim
    if (clip.display.from <= overlapStart) {
      return { display: clip.display, trim: clip.trim };
    }
    const deltaMs = clip.display.from - overlapStart;
    return {
      display: { from: overlapStart, to: clip.display.to },
      trim: {
        from: Math.max(0, clip.trim.from - deltaMs),
        to: clip.trim.to,
      },
    };
  }
}

/**
 * Create a PresentationClipCache with per-clip revision tracking.
 */
export function createPresentationClipCache(): PresentationClipCache {
  // Cache key: `${clipId}__${sourceRevision}__${overlapRevision}`
  const cache = new Map<string, PresentationClip>();

  function get(
    revClip: RevisionedClip,
    overlapRevision: number,
    adjustFor?: {
      transitionId: string;
      overlapStart: number;
      overlapEnd: number;
      outgoingClipId: string;
      incomingClipId: string;
    },
  ): PresentationClip {
    const clip = revClip.clip;
    const sourceRev = revClip.revision;

    // Determine if adjustment is needed
    const isOutgoing = adjustFor?.outgoingClipId === clip.id;
    const isIncoming = adjustFor?.incomingClipId === clip.id;
    const needsAdjust = isOutgoing || isIncoming;

    // Build cache key
    const adjKey = needsAdjust
      ? `${adjustFor!.transitionId}__${adjustFor!.overlapStart}__${adjustFor!.overlapEnd}`
      : "none";
    const cacheKey = `${clip.id}__${sourceRev}__${overlapRevision}__${adjKey}`;

    const cached = cache.get(cacheKey);
    if (cached) return cached;

    // Compute
    let display = clip.display;
    let trim = clip.trim;

    if (needsAdjust && adjustFor) {
      const adjusted = computeAdjustedClip(
        clip,
        adjustFor.overlapStart,
        adjustFor.overlapEnd,
        isOutgoing,
      );
      display = adjusted.display;
      trim = adjusted.trim;
    }

    const presentation = buildPresentationClip(
      clip,
      sourceRev,
      overlapRevision,
      display,
      trim,
      needsAdjust,
      needsAdjust ? adjustFor!.transitionId : null,
    );

    cache.set(cacheKey, presentation);
    return presentation;
  }

  function invalidate(clipId: string): void {
    for (const key of cache.keys()) {
      if (key.startsWith(`${clipId}__`)) {
        cache.delete(key);
      }
    }
  }

  function clear(): void {
    cache.clear();
  }

  return {
    get,
    invalidate,
    clear,
    get size() {
      return cache.size;
    },
  };
}

// ── Convenience ─────────────────────────────────────────────────

/**
 * Compute source time for a PresentationClip at a given timeline time.
 * Convenience wrapper around computeSourceTime.
 */
export function presentationSourceTime(
  clip: PresentationClip,
  timelineMs: number,
): number {
  return computeSourceTime(
    {
      id: clip.id,
      display: clip.display,
      trim: clip.trim,
      type: clip.type,
      details: clip.details,
    },
    timelineMs,
  );
}
