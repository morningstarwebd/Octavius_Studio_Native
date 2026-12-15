"use client";

import { useEffect, useRef, useCallback } from "react";
import { createPortal } from "react-dom";
import {
  buildGenieKeyframes,
  createPanelSnapshot,
  getDockRect,
  prefersReducedMotion,
} from "./genie-animation";
import { getPanelAnimation } from "@/lib/animation/catalog";
import { waapiDriver } from "@/lib/animation/drivers/waapi";
import type { PanelVisibility } from "../panel-visibility-context";

// Keep in sync with PanelVisibility keys that are genie-animated
type AnimatedPanel = Exclude<keyof PanelVisibility, "aiChat">;

const ANIMATED_PANELS: readonly AnimatedPanel[] = [
  "projectPanel",
  "preview",
  "sourceMonitor",
  "audioMeters",
  "effectControls",
  "keyframePanel",
  "timeline",
  "videoScopes",
] as const;

// ---------------------------------------------------------------------------
// Panel ref registry (authoritative geometry source)
// ---------------------------------------------------------------------------

const panelRefs = new Map<AnimatedPanel, HTMLElement>();

export function registerPanelRef(panel: AnimatedPanel, el: HTMLElement | null) {
  if (!el) panelRefs.delete(panel);
  else panelRefs.set(panel, el);
}

function resolveSourceRect(panel: AnimatedPanel): DOMRect | null {
  const el = panelRefs.get(panel);
  if (!el) return null;
  // Walk up to the nearest ResizablePanel container if the ref is a wrapper
  const r = el.getBoundingClientRect();
  if (r.width > 4 && r.height > 4) return r;
  // Fallback: parent chain
  let cur: HTMLElement | null = el.parentElement as HTMLElement | null;
  while (cur) {
    const rr = cur.getBoundingClientRect();
    if (rr.width > 8 && rr.height > 8) return rr;
    cur = cur.parentElement as HTMLElement | null;
  }
  return r;
}

// ---------------------------------------------------------------------------
// Dock landing pulse
// ---------------------------------------------------------------------------

function pulseDock(direction: GenieDirection) {
  const dock = document.querySelector<HTMLElement>('[data-genie-dock="window"]');
  if (!dock) return;
  dock.classList.add("genie-dock-pulse");
  // Spec: hide = subtle receive (1→1.02→1, ~120ms). Show = emit pulse before genie leaves.
  // We use the same class with different durations via CSS variable.
  dock.style.setProperty("--genie-pulse-scale", direction === "hide" ? "1.02" : "1.015");
  window.setTimeout(() => {
    dock.classList.remove("genie-dock-pulse");
    dock.style.removeProperty("--genie-pulse-scale");
  }, direction === "hide" ? 140 : 120);
}

// ---------------------------------------------------------------------------
// Public imperative API — called by the orchestrator in the context.
// ---------------------------------------------------------------------------

type GenieDirection = "hide" | "show";

/**
 * Run the genie animation for a panel.
 *
 * Contract (review-approved hide sequence):
 *   capture → create visual snapshot overlay → START genie → immediately commit
 *   hidden state (layout collapses underneath) → animate neighbors into new
 *   layout positions → genie reaches dock → cleanup.
 *
 * For show:
 *   commit visible → mount real panel invisibly → measure destination →
 *   genie starts at dock → animate to destination → reveal real panel → cleanup.
 *
 * The layout animation for neighbors is handled by resizable panels via
 * `genie-layout-animating` class (see below); this layer handles the genie
 * overlay itself.
 */
export async function runGenie(
  panel: AnimatedPanel,
  direction: GenieDirection,
  opts: {
    fromRect?: DOMRect;
    toRect?: DOMRect;
    /** Called when the genie has arrived at its destination, before the final fade/cleanup. */
    onArrive?: () => void;
  } = {}
): Promise<void> {
  if (prefersReducedMotion()) {
    // Cheap fade fallback handled by caller; nothing to animate here.
    return;
  }

  // Resolve geometry
  let fromRect: DOMRect | null = opts.fromRect ?? null;
  let dockRect: DOMRect | null = getDockRect();
  if (!dockRect) {
    // No dock available — fall back to a tiny rect at top-centre
    dockRect = new DOMRect(window.innerWidth / 2 - 6, 8, 12, 12);
  }

  if (direction === "hide") {
    fromRect = fromRect ?? resolveSourceRect(panel);
    if (!fromRect) return;
  } else {
    // show: toRect must be measured after the real panel is mounted
    if (!opts.toRect) return;
  }

  const rect = direction === "hide" ? fromRect! : opts.toRect!;
  const dock = dockRect;

  // --- Snapshot: exactly one visible representation at any frame ---
  // Hide: snapshot of the REAL panel (authoritative) → genie → dock.
  // Show: genie materializes from dock as a snapshot of the DESTINATION
  // panel → flies to rect → reveals the real panel. No black placeholder.
  let snapshotEl: HTMLElement | null = null;
  if (direction === "hide") {
    const src = panelRefs.get(panel);
    if (src) {
      const snap = createPanelSnapshot(src);
      // Ensure snapshot is fully opaque even if source was mid-transition
      snap.element.style.opacity = "1";
      snapshotEl = snap.element;
    } else {
      snapshotEl = document.createElement("div");
      snapshotEl.style.width = `${rect.width}px`;
      snapshotEl.style.height = `${rect.height}px`;
      snapshotEl.style.background = "transparent";
      snapshotEl.style.borderRadius = "8px";
    }
  } else {
    // Show: snapshot the *destination* panel that is already mounted invisibly.
    // It is mounted with GeniePanel opacity 0 → clone must be forced to 1.
    const destSrc = panelRefs.get(panel);
    if (destSrc) {
      const snap = createPanelSnapshot(destSrc);
      snap.element.style.opacity = "1";
      // Override any inherited transparency from the revealing wrapper
      (snap.element.firstElementChild as HTMLElement | null)?.style.setProperty("opacity", "1");
      snapshotEl = snap.element;
      // The real panel stays hidden until genie lands; snapshot is the only visible copy.
    } else {
      const dest = opts.toRect!;
      snapshotEl = document.createElement("div");
      snapshotEl.style.width = `${dest.width}px`;
      snapshotEl.style.height = `${dest.height}px`;
      snapshotEl.style.background = "transparent";
      snapshotEl.style.borderRadius = "8px";
    }
  }

  // Fixed-position host — transparent, overflow visible so perspective
  // does not clip or expose a box background (fixes black-rectangle).
  const host = document.createElement("div");
  host.setAttribute("data-genie-host", panel);
  host.style.position = "fixed";
  host.style.left = `${rect.left}px`;
  host.style.top = `${rect.top}px`;
  host.style.width = `${rect.width}px`;
  host.style.height = `${rect.height}px`;
  host.style.pointerEvents = "none";
  host.style.background = "transparent";
  host.style.overflow = "visible";
  // Keep below the Window dropdown (z-[10000]) and navbar so the genie never covers the menu
  host.style.zIndex = "5"; // inside navbar z-[200], below dropdown z-[10000]
  host.style.transformOrigin = direction === "hide" ? "center center" : "center center";
  host.style.willChange = "transform, opacity, filter";
  host.appendChild(snapshotEl);
  const _dockEl = document.querySelector('[data-genie-dock="window"]') as HTMLElement | null;
  const _hostParent = _dockEl?.closest(".studio-panel") as HTMLElement | null
    || document.body as unknown as HTMLElement;
  // Append inside navbar's stacking context so genie is above navbar bg (z-[200]) but below dropdown (z-[10000])
  _hostParent.appendChild(host);

  const keyframes = buildGenieKeyframes(rect, dock, direction);
  const spec = getPanelAnimation(direction === "hide" ? "genie.hide" : "genie.show");
  if (!spec) throw new Error(`Unknown genie panel animation: ${direction}`);

  let didArrive = false;
  const doArrive = () => {
    if (didArrive || !opts.onArrive) return;
    didArrive = true;
    try { opts.onArrive(); } catch {}
  };

  // For show, pulse the dock *before* the genie emerges (emitting).
  if (direction === "show") pulseDock(direction);

  try {
    const result = waapiDriver.run(host, spec, keyframes as Keyframe[]);
    // Typed unsupported result — never silently approximate a Genie animation.
    if (!("finished" in result)) {
      const reason = result.ok === false ? result.capability : "unknown";
      throw new Error(`Genie animation unsupported: ${reason}`);
    }
    await result.finished;
    // Notify that we've arrived — real panel should become visible now
    // so the final fade is a cross-fade, not a gap.
    if (direction === "show") doArrive();
    // Show: cross-fade the overlay into the real panel to hide any 1px mismatch
    if (direction === "show") {
      try {
        const fade = host.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 140, easing: "ease-out", fill: "forwards" });
        await fade.finished;
      } catch {}
    }
  } catch {
    // WAAPI may be unavailable in tests — fall back to immediate removal.
    // Ensure show still reveals even if main animation threw.
    if (direction === "show") doArrive();
  } finally {
    host.remove();
    if (direction === "hide") pulseDock(direction);
  }
}

// ---------------------------------------------------------------------------
// FLIP layout helpers — each staying panel animates oldRect → newRect
// so the fixed grid visibly reorganizes in sync with the genie.
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// FLIP registry — tracks active FLIP animations so expansion can settle
// to the authoritative committed layout before measuring geometry.
// See plan F1: "Make the workspace geometrically authoritative right now."
// ---------------------------------------------------------------------------
type FlipEntry = {
  el: HTMLElement;
  anim: Animation;
  cleanup: () => void;
  timer: number;
};
const activeFlipEntries: FlipEntry[] = [];

/**
 * Force-finish every in-flight FLIP animation and restore the DOM to its
 * final committed layout. Must be called *before* measuring any panel
 * geometry for an expansion flight.
 *
 * Implementation: finish() jumps each WAAPI animation to its last keyframe
 * (transform: none, i.e. the current committed layout), then the cleanup
 * removes the temporary inline transform / willChange / overflow overrides
 * so the layout is transform-free when the expanding wrapper goes
 * position:fixed. The expanding wrapper itself is a child of GeniePanel;
 * if an ancestor transform remained, fixed positioning would resolve against
 * the transformed ancestor rather than the viewport (CSS containing-block
 * spec) — the root cause of the cross-area expansion mispositioning.
 */
export function settleLayoutNow(): void {
  if (activeFlipEntries.length === 0) return;
  const entries = [...activeFlipEntries];
  activeFlipEntries.length = 0;
  for (const entry of entries) {
    const { anim, cleanup, timer } = entry;
    window.clearTimeout(timer);
    try {
      // Jump to the animation's end state (transform: none with fill:forwards
      // would hold there until cleanup/cancel removes it; we want the final
      // layout, not the mid-flight inverted rect).
      anim.finish();
    } catch {
      try { anim.cancel(); } catch { /* ignore */ }
    }
    try { cleanup(); } catch { /* ignore */ }
    try { anim.cancel(); } catch { /* ignore */ }
  }
}

export function isLayoutAnimating(): boolean {
  return activeFlipEntries.length > 0;
}

// ---------------------------------------------------------------------------
// GEOMETRY-STABILITY GATE — the authoritative settling condition.
//
// Animation absence is NOT proof that layout is settled: ResizeObserver
// batching, React commit ordering and nested ResizablePanelGroup flex
// recalculation can all mutate geometry while document.getAnimations() is
// empty. The invariant we actually care about is:
//
//   "The target's left/top/width/height have not changed for N consecutive
//    animation frames (within a small epsilon)."
//
// Only then is the docked rectangle safe to lock as an expansion origin.
// This is panel-agnostic by construction — no knowledge of which panel was
// hidden, resized, or remounted is required.
// ---------------------------------------------------------------------------

const GEOMETRY_EPSILON_PX = 1;
const GEOMETRY_STABLE_FRAMES = 2;
const GEOMETRY_TIMEOUT_MS = 900;

function rectsNear(a: DOMRect, b: DOMRect, eps: number): boolean {
  return (
    Math.abs(a.left - b.left) <= eps &&
    Math.abs(a.top - b.top) <= eps &&
    Math.abs(a.width - b.width) <= eps &&
    Math.abs(a.height - b.height) <= eps
  );
}

const nextFrame = (): Promise<void> =>
  new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));

/**
 * Wait until `target`'s docked geometry is stable, then return it.
 *
 * Each frame: force-finish any WAAPI FLIP that appeared (its fill:forwards
 * transform contaminates getBoundingClientRect of descendants), flush
 * layout, measure. When measurements agree within epsilon for
 * `stableFrames` consecutive frames, the geometry is LOCKED and returned.
 *
 * On timeout the last measured rect is returned — callers must validate
 * (>= 8px) and fall back to instant expansion rather than flying from an
 * untrusted rect.
 */
export async function waitForGeometryStable(
  target: HTMLElement,
  opts: {
    epsilon?: number;
    stableFrames?: number;
    timeoutMs?: number;
  } = {}
): Promise<DOMRect | null> {
  const epsilon = opts.epsilon ?? GEOMETRY_EPSILON_PX;
  const stableFrames = opts.stableFrames ?? GEOMETRY_STABLE_FRAMES;
  const timeoutMs = opts.timeoutMs ?? GEOMETRY_TIMEOUT_MS;

  // Force-finish any WAAPI FLIP holding a transform via fill:forwards.
  settleLayoutNow();
  void document.documentElement.offsetHeight;

  const start = performance.now();
  let prev = target.getBoundingClientRect();
  let stableCount = 0;
  while (performance.now() - start < timeoutMs) {
    await nextFrame();
    // A FLIP may have started during the wait — finish it before measuring.
    settleLayoutNow();
    void target.offsetWidth;
    const cur = target.getBoundingClientRect();
    if (rectsNear(prev, cur, epsilon)) {
      stableCount++;
      if (stableCount >= stableFrames) return cur;
    } else {
      stableCount = 0;
      prev = cur;
    }
  }
  return prev;
}

// ---------------------------------------------------------------------------
// Genie-owned coordinate-boundary helpers (F5)
// ---------------------------------------------------------------------------
// Only Genie/FLIP-owned transient styles are neutralized: inline `transform`,
// `willChange`, and `transformOrigin` that animateFLIP writes onto
// [data-genie-panel] ancestors. Permanent UI styles (filter, backdrop-filter,
// contain, etc.) are never touched — this keeps the sweep ownership-aware as
// required by the approved plan. For diagnostics we also log any computed
// containing-block ancestor (even non-Genie) so a non-Genie trap is visible
// in the console without being blindly cleared.

type SweepRecord = {
  el: HTMLElement;
  transform: string;
  willChange: string;
  transformOrigin: string;
};

const activeSweeps = new Map<HTMLElement, SweepRecord[]>();

function isComputedFixedContainingBlock(el: HTMLElement): boolean {
  const cs = getComputedStyle(el);
  if (cs.transform !== "none") return true;
  if (cs.perspective !== "none") return true;
  if (cs.filter !== "none") return true;
  // backdropFilter is non-standard prefix in some engines
  const bf = (cs as unknown as { backdropFilter?: string }).backdropFilter ?? (cs as unknown as { webkitBackdropFilter?: string }).webkitBackdropFilter;
  if (bf && bf !== "none") return true;
  if (cs.willChange !== "auto" && /\b(transform|perspective|filter)\b/.test(cs.willChange)) return true;
  if (cs.contain !== "none" && /(paint|layout|strict|content)/.test(cs.contain)) return true;
  if ((cs as unknown as { containerType?: string }).containerType && (cs as unknown as { containerType: string }).containerType !== "normal") return true;
  return false;
}

/**
 * Clear Genie-owned transient containing-block styles on the ancestor chain
 * of `target` so a `position:fixed` descendant resolves against the viewport.
 * Only touches `[data-genie-panel]` ancestors that actually carry inline
 * FLIP state. Also logs any computed containing-block ancestor for
 * diagnostics (without clearing non-Genie styles). Returns a restore
 * function that must be called on collapse.
 */
export function sweepGenieTransientStyles(target: HTMLElement): () => void {
  const records: SweepRecord[] = [];
  let cur: HTMLElement | null = target.parentElement;
  while (cur) {
    const isGeniePanel = cur.hasAttribute("data-genie-panel");
    const hasTransform = cur.style.transform !== "";
    const hasWillChange = cur.style.willChange !== "";
    const hasOrigin = cur.style.transformOrigin !== "";
    if (isGeniePanel && (hasTransform || hasWillChange || hasOrigin)) {
      records.push({
        el: cur,
        transform: cur.style.transform,
        willChange: cur.style.willChange,
        transformOrigin: cur.style.transformOrigin,
      });
      // Neutralize — FLIP end state is always transform:none / no willChange
      if (hasTransform) cur.style.transform = "";
      if (hasWillChange) cur.style.willChange = "";
      if (hasOrigin) cur.style.transformOrigin = "";
      if (process.env.NODE_ENV !== "production") {
        // eslint-disable-next-line no-console
        console.debug("[genie-sweep] neutralized", cur.getAttribute("data-genie-panel"), {
          hadTransform: hasTransform,
          hadWillChange: hasWillChange,
        });
      }
    } else if (process.env.NODE_ENV !== "production" && isComputedFixedContainingBlock(cur)) {
      // Diagnostic only — do NOT clear non-Genie computed traps.
      // This surfaced would indicate the trap is outside Genie ownership and
      // needs a targeted fix rather than a blind sweep.
      // eslint-disable-next-line no-console
      console.debug("[genie-sweep] computed containing-block ancestor (not cleared)", {
        tag: cur.tagName,
        cls: (cur.className?.toString() ?? "").slice(0, 80),
        geniePanel: cur.getAttribute("data-genie-panel"),
        position: getComputedStyle(cur).position,
        transform: getComputedStyle(cur).transform.slice(0, 40),
        willChange: getComputedStyle(cur).willChange,
        contain: getComputedStyle(cur).contain,
      });
    }
    cur = cur.parentElement;
  }
  if (records.length === 0) return () => {};
  activeSweeps.set(target, records);
  let restored = false;
  return () => {
    if (restored) return;
    restored = true;
    activeSweeps.delete(target);
    for (const r of records) {
      r.el.style.transform = r.transform;
      r.el.style.willChange = r.willChange;
      r.el.style.transformOrigin = r.transformOrigin;
    }
  };
}

/**
 * Restore helper for callers that lost the closure (e.g. collapse effect
 * that fires after the toggle closure is gone). Looks up by target element.
 */
export function restoreGenieTransientStyles(target: HTMLElement): void {
  const records = activeSweeps.get(target);
  if (!records) return;
  activeSweeps.delete(target);
  for (const r of records) {
    r.el.style.transform = r.transform;
    r.el.style.willChange = r.willChange;
    r.el.style.transformOrigin = r.transformOrigin;
  }
}

/**
 * Sweep *all* live Genie panels for lingering inline FLIP state — covers
 * the case where settleLayoutNow() had no registered entries but an
 * ancestor still carries stale inline transform/willChange (e.g. a FLIP
 * whose timer already fired but left inline styles behind due to a race).
 * Ownership-aware: only [data-genie-panel] elements.
 */
export function sweepAllGenieTransientStyles(): () => void {
  const els = document.querySelectorAll<HTMLElement>("[data-genie-panel]");
  const records: SweepRecord[] = [];
  els.forEach((el) => {
    const hasTransform = el.style.transform !== "";
    const hasWillChange = el.style.willChange !== "";
    const hasOrigin = el.style.transformOrigin !== "";
    if (hasTransform || hasWillChange || hasOrigin) {
      records.push({
        el,
        transform: el.style.transform,
        willChange: el.style.willChange,
        transformOrigin: el.style.transformOrigin,
      });
      if (hasTransform) el.style.transform = "";
      if (hasWillChange) el.style.willChange = "";
      if (hasOrigin) el.style.transformOrigin = "";
    }
  });
  if (records.length === 0) return () => {};
  let restored = false;
  return () => {
    if (restored) return;
    restored = true;
    for (const r of records) {
      r.el.style.transform = r.transform;
      r.el.style.willChange = r.willChange;
      r.el.style.transformOrigin = r.transformOrigin;
    }
  };
}

export function captureLayoutRects(): Map<string, DOMRect> {
  const map = new Map<string, DOMRect>();
  for (const key of ANIMATED_PANELS) {
    const el = panelRefs.get(key);
    if (!el || !document.contains(el)) continue;
    const r = el.getBoundingClientRect();
    if (r.width < 8 || r.height < 8) continue;
    map.set(key, new DOMRect(r.x, r.y, r.width, r.height));
  }
  return map;
}

export function animateFLIP(
  oldRects: Map<string, DOMRect>,
  newRects: Map<string, DOMRect>,
  duration: number,
  easing: string
) {
  for (const [key, oldRect] of oldRects) {
    if (!newRects.has(key)) continue; // disappearing panel — handled by genie
    const newRect = newRects.get(key)!;
    const el = panelRefs.get(key as AnimatedPanel);
    if (!el) continue;
    // Do not FLIP a panel whose shell is currently in an active expand flight.
    // The GeniePanel for an expanding panel contains the fixed shell (data-expand-flight).
    // Applying a transform to that GeniePanel would make it a containing block for the
    // fixed descendant, pulling the flying shell into the dock mid-flight.
    if (el.querySelector('[data-expand-flight="active"]')) continue;
    const dx = oldRect.left - newRect.left;
    const dy = oldRect.top - newRect.top;
    const sx = oldRect.width / newRect.width;
    const sy = oldRect.height / newRect.height;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1 && Math.abs(sx - 1) < 0.01 && Math.abs(sy - 1) < 0.01) continue;
    // Overflow must be visible during the scale-up FLIP, otherwise the
    // library's inline overflow:hidden clips the inverted (larger) rect.
    // Capture the exact previous inline value and restore it reliably.
    const host = el.closest<HTMLElement>("[data-panel], [data-slot=\"resizable-panel\"]");
    const prevOverflow = host ? host.style.overflow : "";
    const prevOverflowImportant = host ? host.style.getPropertyPriority("overflow") : "";
    if (host) {
      host.style.setProperty("overflow", "visible", "important");
    }
    el.style.transformOrigin = "top left";
    el.style.willChange = "transform";
    el.style.transform = `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})`;
    // Force reflow so the inverted state is committed before animating
    el.getBoundingClientRect();
    const anim = el.animate(
      [{ transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})` }, { transform: "none" }],
      { duration, easing, fill: "forwards" }
    );
    let cleaned = false;
    const cleanup = () => {
      if (cleaned) return;
      cleaned = true;
      el.style.transform = "";
      el.style.willChange = "";
      el.style.transformOrigin = "";
      if (host) {
        if (prevOverflow) {
          host.style.setProperty("overflow", prevOverflow, prevOverflowImportant);
        } else {
          host.style.removeProperty("overflow");
        }
      }
      // Remove from registry
      const idx = activeFlipEntries.findIndex((e) => e.anim === anim);
      if (idx !== -1) activeFlipEntries.splice(idx, 1);
    };
    const timer = window.setTimeout(cleanup, duration + 80);
    activeFlipEntries.push({ el, anim, cleanup, timer });
    anim.addEventListener("finish", cleanup, { once: true });
    anim.addEventListener("cancel", cleanup, { once: true });
  }
}

// Legacy layout helper kept for fallback — no longer used for main FLIP path
export function setLayoutAnimating(active: boolean, durationMs: number = 620) {
  const root = document.querySelector<HTMLElement>("[data-genie-layout-root]");
  if (!root) return;
  if (active) {
    root.style.setProperty("--genie-layout-duration", `${durationMs}ms`);
    root.classList.add("genie-layout-animating");
  } else {
    root.classList.remove("genie-layout-animating");
    root.style.removeProperty("--genie-layout-duration");
  }
}

// Minimal React component that ensures the layout class stylesheet exists.
// The actual imperatives above are called from the context orchestrator.
export default function PanelAnimationLayer() {
  // No-op mount — layer is imperative via DOM + WAAPI.
  return null;
}

// Convenience: create a portal target if needed elsewhere.
export function PanelAnimationPortal({ children }: { children: React.ReactNode }) {
  const elRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    const el = document.createElement("div");
    el.setAttribute("data-genie-portal", "true");
    document.body.appendChild(el);
    elRef.current = el;
    return () => el.remove();
  }, []);
  // Not used by the current genie path (fixed host approach), kept for future.
  return elRef.current ? createPortal(children, elRef.current) : null;
}
