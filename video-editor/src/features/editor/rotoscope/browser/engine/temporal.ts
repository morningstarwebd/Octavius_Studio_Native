// Temporal stabilization layer for the IMAGE-mode fallback.
//
// Critical design note (architecture review): IoU is a DIAGNOSTIC here, never a blending weight.
// We do NOT average two mats to fake stability. Instead:
//   - evaluateFrame() returns the IoU vs the previous final matte purely as a stability signal.
//   - selectBoundaryCandidate() picks the matte that is more continuous with its neighbours
//     (validation-based selection), rather than averaging two independently-produced mats.
// In VIDEO mode the MediaPipe model already carries internal temporal smoothing; this layer is
// only active for the IMAGE-mode fallback and for chunk-boundary validation.

import type { MatteFrameRecord } from "../types";
import { computeIoU } from "../metrics";

export interface FrameEvaluation {
  iouPrev: number | null;
  stable: boolean;
}

const STABLE_IOU = 0.85;

export function evaluateFrame(prevFinal: Uint8Array | null, candidate: Uint8Array): FrameEvaluation {
  if (!prevFinal) return { iouPrev: null, stable: true };
  const iou = computeIoU(prevFinal, candidate);
  return { iouPrev: iou, stable: iou >= STABLE_IOU };
}

export interface BoundaryVote {
  /** Index into the overlap array (0 = first overlap frame). */
  frameIndex: number;
  /** Which run's matte we keep: "a" (previous chunk) or "b" (current chunk). */
  choice: "a" | "b";
  iouAB: number;
}

/**
 * For each overlap frame, choose the candidate that is more continuous with BOTH its
 * in-chunk neighbours. We compute each candidate's mean IoU against the frames immediately
 * before/after it within its own run, and keep the one with the higher continuity score.
 * If either run lacks a neighbour (end of overlap), fall back to the current chunk (b).
 */
export function selectBoundaryCandidate(
  aTail: MatteFrameRecord[],
  bHead: MatteFrameRecord[],
): BoundaryVote[] {
  const n = Math.min(aTail.length, bHead.length);
  const votes: BoundaryVote[] = [];
  for (let i = 0; i < n; i++) {
    const a = aTail[i].alpha;
    const b = bHead[i].alpha;
    const iouAB = computeIoU(a, b);
    const aPrev = i > 0 ? aTail[i - 1].alpha : null;
    const aNext = i < aTail.length - 1 ? aTail[i + 1].alpha : null;
    const bPrev = i > 0 ? bHead[i - 1].alpha : null;
    const bNext = i < bHead.length - 1 ? bHead[i + 1].alpha : null;
    const aCont = scoreContinuity(a, aPrev, aNext);
    const bCont = scoreContinuity(b, bPrev, bNext);
    votes.push({ frameIndex: i, choice: bCont >= aCont ? "b" : "a", iouAB });
  }
  return votes;
}

function scoreContinuity(
  self: Uint8Array,
  prev: Uint8Array | null,
  next: Uint8Array | null,
): number {
  let s = 0;
  if (prev) s += computeIoU(self, prev);
  if (next) s += computeIoU(self, next);
  return s;
}
