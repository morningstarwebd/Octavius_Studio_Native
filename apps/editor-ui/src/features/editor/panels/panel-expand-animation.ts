"use client";

/**
 * panel-expand-animation.ts — single shared flight for all floating panels.
 *
 * Canonical motion: compact ↔ expanded centered rect, live DOM throughout.
 * Collapse is the exact mathematical reverse of expansion — same path
 * traversed backwards, no separate choreography.
 */

import { GENIE_EASINGS, prefersReducedMotion } from "./genie-animation";

// Responsive expanded geometry: floating inspector — proportionate to content.
// Timeline needs extra horizontal room (header tools, ruler, track lanes) so
// it gets a wider cap; other panels stay at the compact 800.
const EXPAND_MAX_W = 800;
const EXPAND_SIDE_MARGIN = 56;
const EXPAND_MAX_W_TIMELINE = 1440;
const EXPAND_SIDE_MARGIN_TIMELINE = 32;
const EXPAND_MAX_H = 700;
const EXPAND_V_MARGIN = 120; // creates ~12px breathable gap below the 48px navbar when expanded
const NAVBAR_H = 48;
const NAVBAR_GAP = 12;

// Flight timings retuned from 620/560/760ms — they exceeded the 300–450ms
// budget for large movement and made panel choreography feel sluggish.
// The flight still animates left/top/width/height (deliberate: children
// reflow at natural scale instead of being bitmap-scaled) — only the clock
// changed.
export const PANEL_FLIGHT_MS = 420;
export const PANEL_SHELL_EXPAND_EASING = GENIE_EASINGS.show; // cubic-bezier(0.16, 1, 0.3, 1)
export const PANEL_SHELL_COLLAPSE_EASING = "cubic-bezier(0.7, 0, 0.84, 0)"; // exact time-reverse of expand
export const PANEL_CONTENT_REVEAL_AT_MS = 260;
// Kept for backwards-compat where imported; collapse now uses PANEL_FLIGHT_MS unless timeline.
export const PANEL_SHELL_EXPAND_MS = PANEL_FLIGHT_MS;
export const PANEL_SHELL_COLLAPSE_MS = PANEL_FLIGHT_MS;
export const PANEL_CONTENT_FOLD_MS = 140;
// Timeline fixed-dock three-stage — one continuous timeline (fold → travel → fit)
export const TIMELINE_COLLAPSE_STAGE1_MS = 135;
export const TIMELINE_COLLAPSE_STAGE2_MS = 245;
export const TIMELINE_COLLAPSE_STAGE3_MS = 135;

export function computeExpandedRect(panelId?: string): DOMRect {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const isTimeline = panelId === "timeline";
  const maxW = isTimeline ? EXPAND_MAX_W_TIMELINE : EXPAND_MAX_W;
  const sideMargin = isTimeline ? EXPAND_SIDE_MARGIN_TIMELINE : EXPAND_SIDE_MARGIN;
  const w = Math.min(maxW, Math.max(360, vw - sideMargin));
  const h = Math.min(EXPAND_MAX_H, Math.max(320, vh - EXPAND_V_MARGIN));
  const left = (vw - w) / 2;
  // keep a subtle slide gap below the navbar — never let the panel kiss the nav bar
  const centeredTop = (vh - h) / 2;
  const top = Math.max(NAVBAR_H + NAVBAR_GAP, centeredTop);
  return new DOMRect(left, top, w, h);
}

function createPanelFlight(
  el: HTMLElement,
  fromRect: DOMRect,
  toRect: DOMRect,
  duration: number,
  easing: string
): Animation | null {
  if (prefersReducedMotion()) return null;
  el.style.left = `${fromRect.left}px`;
  el.style.top = `${fromRect.top}px`;
  el.style.width = `${fromRect.width}px`;
  el.style.height = `${fromRect.height}px`;
  el.getBoundingClientRect();
  try {
    return el.animate(
      [
        { left: `${fromRect.left}px`, top: `${fromRect.top}px`, width: `${fromRect.width}px`, height: `${fromRect.height}px` },
        { left: `${toRect.left}px`, top: `${toRect.top}px`, width: `${toRect.width}px`, height: `${toRect.height}px` },
      ],
      { duration, easing, fill: "forwards" }
    );
  } catch {
    return null;
  }
}

export function runShellExpand(
  el: HTMLElement,
  fromRect: DOMRect,
  toRect: DOMRect
): Animation | null {
  return createPanelFlight(el, fromRect, toRect, PANEL_FLIGHT_MS, PANEL_SHELL_EXPAND_EASING);
}

export function runShellCollapse(
  el: HTMLElement,
  fromRect: DOMRect,
  toRect: DOMRect
): Animation | null {
  return createPanelFlight(el, fromRect, toRect, PANEL_FLIGHT_MS, PANEL_SHELL_COLLAPSE_EASING);
}

export async function runTimelineThreePhaseCollapse(
  el: HTMLElement,
  fromRect: DOMRect,
  dockRect: DOMRect
): Promise<void> {
  if (prefersReducedMotion()) return;
  const compressedHeight = Math.max(80, fromRect.height * 0.52);
  const stage1Rect = new DOMRect(
    fromRect.left,
    fromRect.top + (fromRect.height - compressedHeight) / 2,
    fromRect.width,
    compressedHeight
  );
  const dockCx = dockRect.left + dockRect.width / 2;
  const dockCy = dockRect.top + dockRect.height / 2;
  const stage2Rect = new DOMRect(
    dockCx - stage1Rect.width / 2,
    dockCy - stage1Rect.height / 2,
    stage1Rect.width,
    stage1Rect.height
  );
  const totalMs = TIMELINE_COLLAPSE_STAGE1_MS + TIMELINE_COLLAPSE_STAGE2_MS + TIMELINE_COLLAPSE_STAGE3_MS;
  const o1 = TIMELINE_COLLAPSE_STAGE1_MS / totalMs;
  const o2 = (TIMELINE_COLLAPSE_STAGE1_MS + TIMELINE_COLLAPSE_STAGE2_MS) / totalMs;
  el.style.left = `${fromRect.left}px`;
  el.style.top = `${fromRect.top}px`;
  el.style.width = `${fromRect.width}px`;
  el.style.height = `${fromRect.height}px`;
  el.getBoundingClientRect();
  try {
    const anim = el.animate(
      [
        { offset: 0, left: `${fromRect.left}px`, top: `${fromRect.top}px`, width: `${fromRect.width}px`, height: `${fromRect.height}px` },
        { offset: o1, left: `${stage1Rect.left}px`, top: `${stage1Rect.top}px`, width: `${stage1Rect.width}px`, height: `${stage1Rect.height}px` },
        { offset: o2, left: `${stage2Rect.left}px`, top: `${stage2Rect.top}px`, width: `${stage2Rect.width}px`, height: `${stage2Rect.height}px` },
        { offset: 1, left: `${dockRect.left}px`, top: `${dockRect.top}px`, width: `${dockRect.width}px`, height: `${dockRect.height}px` },
      ],
      { duration: totalMs, easing: PANEL_SHELL_COLLAPSE_EASING, fill: "forwards" }
    );
    await anim.finished;
    try { anim.cancel(); } catch {}
  } catch {}
}

export { prefersReducedMotion };
