/**
 * scene/guides/guide-geometry.ts — Pure geometry (no React, no DOM)
 *
 * All functions operate in project-resolution canvas space (or in the
 * ActiveFrame derived from it). This keeps resize/zoom/transform math trivial.
 */

import { GOLDEN_A, GOLDEN_B } from "./guide-constants";
import type { ActiveFrame, CompositionGuideType, CompositionSpace } from "./types";

// ── Active composition frame (§5) ───────────────────────────────────────────

/**
 * Given the project canvas and a target aspect ratio, compute the centered
 * active frame. If ratio is null, the full canvas is the frame.
 *
 * Mirrors PRD §15:
 *   targetHeight = canvasWidth / targetRatio
 *   if exceeds canvasHeight → targetWidth = canvasHeight * targetRatio
 */
export function computeActiveFrame(
  canvas: CompositionSpace,
  targetRatio: number | null,
): ActiveFrame {
  if (targetRatio == null || !Number.isFinite(targetRatio) || targetRatio <= 0) {
    return { x: 0, y: 0, width: canvas.width, height: canvas.height };
  }

  let w = canvas.width;
  let h = w / targetRatio;

  if (h > canvas.height) {
    h = canvas.height;
    w = h * targetRatio;
  }

  const x = (canvas.width - w) / 2;
  const y = (canvas.height - h) / 2;

  return { x, y, width: w, height: h };
}

// ── Helpers for line coords inside an ActiveFrame ───────────────────────────

export interface Line {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}

/** Vertical line at normalized t (0–1) across the frame height. */
function vLine(frame: ActiveFrame, t: number): Line {
  const x = frame.x + frame.width * t;
  return { x1: x, y1: frame.y, x2: x, y2: frame.y + frame.height };
}

/** Horizontal line at normalized t (0–1) across the frame width. */
function hLine(frame: ActiveFrame, t: number): Line {
  const y = frame.y + frame.height * t;
  return { x1: frame.x, y1: y, x2: frame.x + frame.width, y2: y };
}

// ── Composition guides ───────────────────────────────────────────────────────

export function thirdsLines(frame: ActiveFrame): Line[] {
  return [vLine(frame, 1 / 3), vLine(frame, 2 / 3), hLine(frame, 1 / 3), hLine(frame, 2 / 3)];
}

export function goldenLines(frame: ActiveFrame): Line[] {
  // Precise φ divisions (§3), not 0.38/0.62 approximations
  return [vLine(frame, GOLDEN_A), vLine(frame, GOLDEN_B), hLine(frame, GOLDEN_A), hLine(frame, GOLDEN_B)];
}

export function centerCrossLines(frame: ActiveFrame): Line[] {
  return [vLine(frame, 0.5), hLine(frame, 0.5)];
}

export function grid4x4Lines(frame: ActiveFrame): Line[] {
  return [
    vLine(frame, 0.25),
    vLine(frame, 0.5),
    vLine(frame, 0.75),
    hLine(frame, 0.25),
    hLine(frame, 0.5),
    hLine(frame, 0.75),
  ];
}

export function diagonalLines(frame: ActiveFrame): Line[] {
  return [
    { x1: frame.x, y1: frame.y, x2: frame.x + frame.width, y2: frame.y + frame.height },
    { x1: frame.x + frame.width, y1: frame.y, x2: frame.x, y2: frame.y + frame.height },
  ];
}

export function compositionLines(type: CompositionGuideType, frame: ActiveFrame): Line[] {
  switch (type) {
    case "thirds":
      return thirdsLines(frame);
    case "golden":
      return goldenLines(frame);
    case "center":
      return centerCrossLines(frame);
    case "grid4x4":
      return grid4x4Lines(frame);
    case "diagonals":
      return diagonalLines(frame);
    case "none":
    default:
      return [];
  }
}

// ── Aspect mask path (dimmed outside) ───────────────────────────────────────

/**
 * Build an SVG path that fills everything outside the active frame (inside the
 * full canvas). Uses evenodd fill so a single <path> suffices.
 * If the frame equals the canvas (no mask needed), returns null.
 */
export function aspectMaskPath(canvas: CompositionSpace, frame: ActiveFrame): string | null {
  const eps = 0.5;
  const isFull =
    Math.abs(frame.x) < eps &&
    Math.abs(frame.y) < eps &&
    Math.abs(frame.width - canvas.width) < eps &&
    Math.abs(frame.height - canvas.height) < eps;
  if (isFull) return null;

  // Outer rect (canvas) + inner rect (frame) with evenodd
  return [
    `M 0 0 H ${canvas.width} V ${canvas.height} H 0 Z`,
    `M ${frame.x} ${frame.y} H ${frame.x + frame.width} V ${frame.y + frame.height} H ${frame.x} Z`,
  ].join(" ");
}

// ── Custom overlay placement ─────────────────────────────────────────────────

/**
 * Compute where a custom overlay image should be drawn inside the active frame.
 * Normalized position (0–1) is the CENTER of the image.
 * Scale is a multiplier on "fit to frame width" baseline.
 */
export function customOverlayRect(
  frame: ActiveFrame,
  imgNatural: { width: number; height: number },
  scale: number,
  position: { x: number; y: number },
): { x: number; y: number; width: number; height: number } {
  // Baseline: image fitted to frame width (contain-like), then scaled
  const baselineW = frame.width;
  const baselineH = baselineW * (imgNatural.height / Math.max(1, imgNatural.width));

  // If baseline height exceeds frame height, fit to height instead
  let w = baselineW;
  let h = baselineH;
  if (h > frame.height) {
    h = frame.height;
    w = h * (imgNatural.width / Math.max(1, imgNatural.height));
  }

  w *= scale;
  h *= scale;

  const cx = frame.x + frame.width * position.x;
  const cy = frame.y + frame.height * position.y;

  return { x: cx - w / 2, y: cy - h / 2, width: w, height: h };
}
