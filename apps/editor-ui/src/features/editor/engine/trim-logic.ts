/**
 * engine/trim-logic.ts
 *
 * Pure, side-effect-free core for non-destructive edge trimming with source
 * recovery and ripple. Both the engine reducer and the timeline UI call these
 * helpers so the math has exactly one implementation.
 *
 * Time units: all values here are milliseconds. `sourceDuration` (seconds) is
 * converted at the boundary.
 *
 * Keyframe note: keyframes are stored as clip-local time (see keyframe-engine.ts),
 * so trimming a clip's edges never needs to remap keyframe times — only the
 * clip's display/trim window changes. This module therefore never touches
 * keyframes.
 */

import type { Clip, Transition } from "./engine-core";
import {
  computeAvailableIncomingHandle,
  computeAvailableOutgoingHandle,
  clampTransitionDuration,
} from "./transition-overlap";

/** Minimum allowed clip length in ms. */
export const MIN_CLIP_MS = 100;

/**
 * F-01: authoritative static source rate, mirroring evaluation's
 * resolve_source_time (clip_eval/source_time.rs): timeRemap% × playbackRate,
 * floored at 0.0625. Keyframed speed tracks (>1 key) are not represented —
 * split/trim of keyframed-speed clips remains a documented gap.
 */
export function clipSourceRate(clip: Clip): number {
  const d = (clip.details ?? {}) as Record<string, unknown>;
  const tr = typeof d.timeRemap === "number" ? d.timeRemap : 100;
  const pr = typeof d.playbackRate === "number" ? d.playbackRate : 1;
  return Math.max(0.0625, (tr / 100) * Math.max(0, pr));
}

/** F-01: reverse playback flag, same predicate as evaluation. */
export function clipIsReversed(clip: Clip): boolean {
  return (clip.details as Record<string, unknown> | undefined)?.reverse === true
    && clip.trim.to > clip.trim.from;
}

/** Whether this clip has no source media — its duration is arbitrary (text/caption/shape). */
function isSyntheticClip(clip: Clip): boolean {
  return clip.type === "text" || clip.type === "caption";
}

/** Hard recovery bound (ms): the full master source. */
export function hardBoundsMs(clip: Clip): [number, number] {
  if (isSyntheticClip(clip))
    return [Number.NEGATIVE_INFINITY, Number.POSITIVE_INFINITY];
  const end = Math.max(
    (clip.sourceDuration ?? (clip.trim.to - clip.trim.from) / 1000) * 1000,
    clip.trim.to,
    clip.trim.from + MIN_CLIP_MS,
  );
  return [0, end];
}

/** Soft recovery bound (ms): the original Source-panel selection / insertion. */
export function softBoundsMs(clip: Clip): [number, number] {
  if (isSyntheticClip(clip) && clip.insertionOut == null) {
    return [
      clip.insertionIn ?? Number.NEGATIVE_INFINITY,
      Number.POSITIVE_INFINITY,
    ];
  }
  const hi = clip.insertionOut ?? hardBoundsMs(clip)[1];
  const lo = clip.insertionIn ?? 0;
  return [lo, hi];
}

/**
 * Clamp a desired trim window to [lo, hi] while preserving a minimum length.
 * Guarantees a strictly positive, ordered window.
 */
export function clampTrim(
  trim: { from: number; to: number },
  lo: number,
  hi: number,
  minWindow: number = MIN_CLIP_MS,
): { from: number; to: number } {
  const to = Math.min(Math.max(trim.to, trim.from + minWindow), hi);
  const from = Math.min(Math.max(trim.from, lo), to - minWindow);
  return { from, to: Math.max(to, from + minWindow) };
}

export interface TrimEdgePayload {
  clipId: string;
  edge: "left" | "right";
  /** Desired source in/out after the drag (only the dragged edge moved). */
  newTrim: { from: number; to: number };
  ripple: boolean;
  /** "full" reaches the hard master bound; "soft" (default) respects insertion bounds. */
  recovery?: "soft" | "full";
}

export interface TrimEdgeResult {
  /** Updated clips keyed by id (primary, linked partners, ripple-shifted). */
  clips: Record<string, Clip>;
  /** Updated transitions keyed by id (duration shrunk only). */
  transitions: Record<string, Transition>;
  /** Transition ids that became too small and must be removed. */
  removedTransitionIds: string[];
}

/**
 * Compute the clip/transition mutations for one edge-trim interaction.
 *
 * Behavior:
 *  - Clamp trim to soft or hard bound (never request frames outside source).
 *  - Recompute display from the clamped source window through the clip's
 *    rate (F-01: display = sourceWindow / rate; reversed clips move the
 *    opposite source edge for a given display edge).
 *  - Linked-AV: link-group partners follow the same display delta, each
 *    converted through its own rate/direction.
 *  - Ripple: every other clip with display.from >= the trim anchor shifts by
 *    the display delta across ALL tracks (captions included).
 *  - Transitions touching the trimmed clip are shrunk to the new available
 *    handles. They are never grown; if a handle collapses below MIN_CLIP_MS the
 *    transition is removed.
 */
export function computeTrimEdge(
  clips: Record<string, Clip>,
  transitions: Record<string, Transition>,
  payload: TrimEdgePayload,
): TrimEdgeResult {
  const clip = clips[payload.clipId];
  if (!clip) return { clips: {}, transitions: {}, removedTransitionIds: [] };

  const bounds =
    payload.recovery === "full" ? hardBoundsMs(clip) : softBoundsMs(clip);

  // Anchoring:
  //  - Tail (right-edge) trim always anchors the clip START; the tail moves.
  //  - Head (left-edge) trim always anchors the tail (head moves), for both
  //    ripple and non-ripple modes — the left edge follows the mouse.
  //    In ripple mode this means a head edit does NOT shift downstream clips
  //    (the head moves, the tail at the downstream boundary stays); ripple
  //    remains a right-edge behavior, which matches user expectation.
  const anchorLeft = payload.edge === "right";

  // F-01: `edge` is the DISPLAY edge dragged; the moved SOURCE edge follows
  // direction (reversed swaps them). Display duration derives from the
  // source window through the rate. At 1x forward this is unchanged.
  const rate = clipSourceRate(clip);
  const reversed = clipIsReversed(clip);
  const edgeLeft = payload.edge === "left";
  const movedFrom = edgeLeft !== reversed;
  const minSrc = MIN_CLIP_MS * rate;

  let from: number;
  let to: number;
  if (movedFrom) {
    from = clampTrim({ from: payload.newTrim.from, to: clip.trim.to }, bounds[0], bounds[1], minSrc).from;
    to = clip.trim.to;
  } else {
    to = clampTrim({ from: clip.trim.from, to: payload.newTrim.to }, bounds[0], bounds[1], minSrc).to;
    from = clip.trim.from;
  }
  let newDuration = Math.max(MIN_CLIP_MS, (to - from) / rate);

  let newDisplay: { from: number; to: number };
  if (anchorLeft) {
    newDisplay = { from: clip.display.from, to: clip.display.from + newDuration };
  } else {
    // Head trim (non-ripple): tail anchored, head moves. Cap the window to the
    // space available before timeline 0 so display.from never goes negative.
    const maxWindow = clip.display.to;
    if (newDuration > maxWindow) {
      newDuration = Math.max(MIN_CLIP_MS, maxWindow);
      const capSrc = newDuration * rate;
      if (movedFrom) from = to - capSrc;
      else to = from + capSrc;
      const re = clampTrim({ from, to }, bounds[0], bounds[1], minSrc);
      from = re.from;
      to = re.to;
      newDuration = (to - from) / rate;
    }
    newDisplay = { from: clip.display.to - newDuration, to: clip.display.to };
  }

  const updatedClips: Record<string, Clip> = {
    [clip.id]: { ...clip, trim: { from, to }, display: newDisplay },
  };

  // The ripple amount is the motion of the clip's RIGHT edge — the boundary that
  // downstream clips abut. For a non-ripple head trim this is 0 (tail anchored).
  const delta = newDisplay.to - clip.display.to;

  // ── Linked AV sync ──
  // F-01: the shared quantity is the DISPLAY delta (head delta for a head
  // trim — the tail delta is 0 there, D20); each partner converts it through
  // its OWN rate/direction onto its moved source edge.
  const linkDelta = edgeLeft ? newDisplay.from - clip.display.from : delta;
  const linkGroup = clip.linkGroupId;
  if (linkGroup) {
    for (const other of Object.values(clips)) {
      if (other.id === clip.id || other.linkGroupId !== linkGroup) continue;
      const b =
        payload.recovery === "full" ? hardBoundsMs(other) : softBoundsMs(other);

      const orate = clipSourceRate(other);
      const orev = clipIsReversed(other);
      const oMovedFrom = edgeLeft !== orev;
      const oMinSrc = MIN_CLIP_MS * orate;
      const srcDelta = linkDelta * orate;

      let ofrom: number;
      let oto: number;
      let odur: number;
      let odisp: { from: number; to: number };

      if (oMovedFrom) {
        ofrom = clampTrim({ from: other.trim.from + srcDelta, to: other.trim.to }, b[0], b[1], oMinSrc).from;
        oto = other.trim.to;
      } else {
        oto = clampTrim({ from: other.trim.from, to: other.trim.to + srcDelta }, b[0], b[1], oMinSrc).to;
        ofrom = other.trim.from;
      }
      odur = Math.max(MIN_CLIP_MS, (oto - ofrom) / orate);

      if (anchorLeft) {
        odisp = { from: other.display.from, to: other.display.from + odur };
      } else {
        const maxW = other.display.to;
        if (odur > maxW) {
          odur = Math.max(MIN_CLIP_MS, maxW);
          const capSrc = odur * orate;
          if (oMovedFrom) ofrom = oto - capSrc;
          else oto = ofrom + capSrc;
          const re = clampTrim({ from: ofrom, to: oto }, b[0], b[1], oMinSrc);
          ofrom = re.from;
          oto = re.to;
          odur = (oto - ofrom) / orate;
        }
        odisp = { from: other.display.to - odur, to: other.display.to };
      }

      updatedClips[other.id] = { ...other, trim: { from: ofrom, to: oto }, display: odisp };
    }
  }

  // ── Ripple: shift all other downstream clips across every track ──
  if (payload.ripple && delta !== 0) {
    const anchor = clip.display.to; // downstream abuts the primary's right edge
    for (const other of Object.values(clips)) {
      if (updatedClips[other.id]) continue; // primary / linked already handled
      if (other.display.from < anchor) continue; // upstream — leave untouched
      const oDur = other.display.to - other.display.from;
      const oFrom = Math.max(0, other.display.from + delta); // never negative
      updatedClips[other.id] = {
        ...other,
        display: { from: oFrom, to: oFrom + oDur },
      };
    }
  }

  // ── Transitions: shrink to fit (never grow) ──
  const touchedIds = new Set(Object.keys(updatedClips));
  const updatedTransitions: Record<string, Transition> = {};
  const removedTransitionIds: string[] = [];
  for (const tr of Object.values(transitions)) {
    if (!tr) continue;
    const involves =
      touchedIds.has(tr.outgoingClipId) ||
      (tr.incomingClipId != null && touchedIds.has(tr.incomingClipId));
    if (!involves) continue;

    const outgoing = updatedClips[tr.outgoingClipId] ?? clips[tr.outgoingClipId];
    const incoming =
      tr.incomingClipId != null
        ? updatedClips[tr.incomingClipId] ?? clips[tr.incomingClipId]
        : null;
    if (!outgoing) continue;

    const leftHandle = computeAvailableOutgoingHandle(outgoing);
    const rightHandle = incoming ? computeAvailableIncomingHandle(incoming) : 0;
    const clipDur = outgoing.display.to - outgoing.display.from;
    const clampedDur = clampTransitionDuration(
      tr.durationMs,
      tr.placement,
      tr.alignment,
      leftHandle,
      rightHandle,
      clipDur,
    );

    if (clampedDur < MIN_CLIP_MS) {
      removedTransitionIds.push(tr.id);
    } else if (clampedDur < tr.durationMs) {
      updatedTransitions[tr.id] = { ...tr, durationMs: clampedDur };
    }
  }

  return { clips: updatedClips, transitions: updatedTransitions, removedTransitionIds };
}
