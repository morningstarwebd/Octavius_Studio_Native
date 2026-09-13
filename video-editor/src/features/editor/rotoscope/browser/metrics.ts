// Temporal stability diagnostics — adapted from rotomask-web-main (MIT).
//
// Per the architecture review: IoU is a DIAGNOSTIC, never a blending weight for the matte.
// These functions only measure / flag; they never alter the matte. Boundary overlap between
// chunks is likewise validated (choose the better candidate) rather than averaged.

import type { BBox } from "./types";
import { getMaskCoverage, getMaskBBox } from "./mask-ops";

export function computeCoverage(alpha: Uint8Array): number {
  return getMaskCoverage(alpha);
}

export function computeBBox(alpha: Uint8Array, width: number, height: number): BBox | null {
  return getMaskBBox(alpha, width, height);
}

/** Binary IoU between two mats at equal resolution. 1 = identical, 0 = disjoint. */
export function computeIoU(a: Uint8Array, b: Uint8Array): number {
  let inter = 0;
  let union = 0;
  for (let i = 0; i < a.length; i++) {
    const av = a[i] > 127 ? 1 : 0;
    const bv = b[i] > 127 ? 1 : 0;
    if (av | bv) union++;
    if (av & bv) inter++;
  }
  return union === 0 ? 1 : inter / union;
}

/**
 * Flag frames whose IoU vs the previous frame drops sharply. A large drop means the
 * segmentation likely lost/gained subject mass unexpectedly — surface for review, do NOT
 * auto-correct (we cannot know which frame is correct).
 */
export function detectAnomalies(
  seq: Array<{ iouPrev: number | null }>,
  threshold = 0.85,
): number[] {
  const flagged: number[] = [];
  seq.forEach((s, i) => {
    if (s.iouPrev !== null && s.iouPrev < threshold) flagged.push(i);
  });
  return flagged;
}

export interface BoundaryComparison {
  unstable: boolean;
  /** Indices (within the overlap window) where the two runs disagree materially. */
  differing: number[];
}

/**
 * Compare the overlap region produced by two chunk runs (chunk A tail vs chunk B head).
 * Used for boundary validation per the review: if they disagree, flag the frames so the
 * user/quality criteria can choose — we deliberately do not blend the two mats.
 */
export function compareBoundary(
  aTail: Uint8Array[],
  bHead: Uint8Array[],
  threshold = 0.85,
): BoundaryComparison {
  const n = Math.min(aTail.length, bHead.length);
  const differing: number[] = [];
  for (let i = 0; i < n; i++) {
    if (computeIoU(aTail[i], bHead[i]) < threshold) differing.push(i);
  }
  return { unstable: differing.length > 0, differing };
}
