/**
 * ripple-delete/transitions.ts — transition planning for ripple delete (pure)
 *
 * Rules:
 * - Transition wholly inside a deletion interval -> remove
 * - Transition involving a deleted clip -> remove (orphan cleanup)
 * - Transition involving a trimmed/split/moved clip -> shrink to fit new handles
 *   (reuse trim-logic helpers: computeAvailableOutgoingHandle etc.)
 * - Otherwise unchanged
 */

import type { Transition, Clip } from "../engine-core";

// Local copy to avoid circular import — mirror engine-core transitionIntervalMs
function transitionIntervalMs(
  placement: Transition["placement"],
  alignment: Transition["alignment"],
  durationMs: number,
  outgoing: Clip,
  incoming?: Clip | null
): { start: number; end: number } {
  if (placement === "IN") {
    return { start: outgoing.display.from, end: outgoing.display.from + durationMs };
  }
  if (placement === "OUT") {
    return { start: outgoing.display.to - durationMs, end: outgoing.display.to };
  }
  const cut = outgoing.display.to;
  if (alignment === "start") return { start: cut, end: cut + durationMs };
  if (alignment === "end") return { start: cut - durationMs, end: cut };
  const half = durationMs / 2;
  return { start: cut - half, end: cut + half };
}
import {
  computeAvailableIncomingHandle,
  computeAvailableOutgoingHandle,
  clampTransitionDuration,
} from "../transition-overlap";
import { MIN_CLIP_MS } from "../trim-logic";
import type { NormalizedInterval } from "./intervals";

export type TransitionPlan = {
  removedIds: string[];
  updated: Record<string, Transition>;
};

export function planTransitions(
  transitions: Record<string, Transition>,
  clips: Record<string, Clip>,
  updatedClips: Map<string, Clip>, // clips that will be trimmed/moved (new versions)
  deletedClipIds: Set<string>,
  newClipsMap: Map<string, Clip>, // id->clip for split creations (for handle calc)
  intervals: NormalizedInterval[]
): TransitionPlan {
  const removedIds: string[] = [];
  const updated: Record<string, Transition> = {};

  // Helper to get the post-operation version of a clip (if it was updated)
  const getPostClip = (id: string): Clip | null => {
    if (deletedClipIds.has(id)) return null;
    if (updatedClips.has(id)) return updatedClips.get(id)!;
    // For split originals, the original is deleted — not available
    // But transitions referencing split originals are orphaned -> remove
    const c = clips[id];
    if (!c) return null;
    // If clip is moved but not in updatedClips map (we may have stored moves separately),
    // check newClipsMap? Moves are in updatedClips too.
    return c;
  };

  for (const tr of Object.values(transitions)) {
    if (!tr) continue;

    // If either side is deleted -> remove
    if (deletedClipIds.has(tr.outgoingClipId) || (tr.incomingClipId && deletedClipIds.has(tr.incomingClipId))) {
      removedIds.push(tr.id);
      continue;
    }

    // If transition interval wholly inside a deletion region -> remove
    // Compute interval in original timeline
    const outgoingOrig = clips[tr.outgoingClipId];
    if (!outgoingOrig) {
      removedIds.push(tr.id);
      continue;
    }
    const incomingOrig = tr.incomingClipId ? clips[tr.incomingClipId] : null;
    // If incoming is split-created, interval will be based on old clip positions — but those originals are deleted, so already removed above.
    // For remaining transitions, check interval containment
    const origInterval = transitionIntervalMs(
      tr.placement,
      tr.alignment,
      tr.durationMs,
      outgoingOrig,
      incomingOrig ?? undefined
    );
    const whollyInside = intervals.some(
      (r) => origInterval.start >= r.from && origInterval.end <= r.to
    );
    if (whollyInside) {
      removedIds.push(tr.id);
      continue;
    }

    // Check if touches a modified clip -> shrink
    const outgoingPost = getPostClip(tr.outgoingClipId);
    const incomingPost = tr.incomingClipId ? getPostClip(tr.incomingClipId) : null;

    // If outgoing is a split original, it no longer exists as a single clip -> orphan -> remove
    // (Splits delete originals; transitions anchored to them become invalid)
    const outgoingIsSplitOriginal = deletedClipIds.has(tr.outgoingClipId) && !updatedClips.has(tr.outgoingClipId);
    const incomingIsSplitOriginal = tr.incomingClipId ? deletedClipIds.has(tr.incomingClipId) && !updatedClips.has(tr.incomingClipId) : false;
    if (outgoingIsSplitOriginal || incomingIsSplitOriginal) {
      // Already handled by deleted check, but if split creates new clips, transition has no valid anchor
      removedIds.push(tr.id);
      continue;
    }

    const involvesModified =
      updatedClips.has(tr.outgoingClipId) ||
      (tr.incomingClipId != null && updatedClips.has(tr.incomingClipId));

    if (!involvesModified) continue;

    // Shrink to fit new handles
    if (!outgoingPost) {
      removedIds.push(tr.id);
      continue;
    }
    const leftHandle = computeAvailableOutgoingHandle(outgoingPost);
    const rightHandle = incomingPost ? computeAvailableIncomingHandle(incomingPost) : 0;
    const clipDur = outgoingPost.display.to - outgoingPost.display.from;
    const clamped = clampTransitionDuration(
      tr.durationMs,
      tr.placement,
      tr.alignment,
      leftHandle,
      rightHandle,
      clipDur
    );
    if (clamped < MIN_CLIP_MS) {
      removedIds.push(tr.id);
    } else if (clamped < tr.durationMs) {
      updated[tr.id] = { ...tr, durationMs: clamped };
    }
  }

  return { removedIds, updated };
}
