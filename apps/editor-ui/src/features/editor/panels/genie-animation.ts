"use client";

/**
 * genie-animation.ts — math + config for the Apple-genie panel transition.
 *
 * Responsibilities:
 * - Resolve the dock target rect (Window menu button).
 * - Build WAAPI keyframes that move along a curved path while applying
 *   non-uniform scale / skew / perspective warp.
 * - Snapshot abstraction that preserves canvas / video / WebGL visuals.
 */

// ---------------------------------------------------------------------------
// Dock resolution
// ---------------------------------------------------------------------------

export function getDockRect(): DOMRect | null {
  const el = document.querySelector<HTMLElement>('[data-genie-dock="window"]');
  if (!el) return null;
  const r = el.getBoundingClientRect();
  // Ignore degenerate rects (menu bar maybe not yet laid out)
  if (r.width < 1 || r.height < 1) return null;
  return r;
}

// ---------------------------------------------------------------------------
// Snapshot abstraction
// ---------------------------------------------------------------------------

export type SnapshotKind = "dom-clone" | "canvas-captured";

/**
 * Visual snapshot of a panel's current appearance.
 * The overlay owns the returned element until cleanup.
 */
export interface PanelSnapshot {
  /** Root element to insert into the overlay */
  element: HTMLElement;
  /** How the snapshot was produced */
  kind: SnapshotKind;
  /** Whether the snapshot required special handling (canvas/video) */
  hasLiveContent: boolean;
}

/**
 * Create a visual snapshot of `source`.
 *
 * Visual ownership invariant: exactly one representation is visible at any
 * frame. The snapshot contains ONLY the captured pixels — the overlay host
 * itself is transparent (`pointer-events:none; background:transparent`).
 * Transforming a box with its own background would expose that background
 * under perspective/skew, causing the reported black-rectangle artifact.
 *
 * - Ordinary DOM: cloned subtree. No artificial container background.
 * - <canvas> / <video> inside: bitmap is copied via drawImage so the snapshot
 *   is not blank. WebGL canvases are handled the same way (current frame).
 * - The returned element is a fixed-size container with ONLY the captured
 *   content; overflow is visible so perspective does not clip.
 */
export function createPanelSnapshot(source: HTMLElement): PanelSnapshot {
  const rect = source.getBoundingClientRect();
  const hasCanvas = source.querySelector("canvas, video") !== null;

  // Snapshot container — transparent, overflow visible so the transformed
  // panel pixels are the only thing rendered (fixes black-box artifact).
  const container = document.createElement("div");
  container.style.width = `${rect.width}px`;
  container.style.height = `${rect.height}px`;
  container.style.overflow = "visible";
  container.style.position = "relative";
  container.style.background = "transparent";
  container.style.pointerEvents = "none";
  // Preserve radius/shadow on the CLONE, not the container, so transform
  // does not expose a separate box background.
  const cs = getComputedStyle(source);
  const panelRadius = cs.borderRadius || "8px";
  const panelShadow = cs.boxShadow || "0 8px 32px rgba(0,0,0,0.45)";

  if (!hasCanvas) {
    const clone = source.cloneNode(true) as HTMLElement;
    clone.removeAttribute("id");
    clone.style.width = "100%";
    clone.style.height = "100%";
    clone.style.pointerEvents = "none";
    clone.style.margin = "0";
    // Ensure the clone itself carries the panel's visual framing
    if (!clone.style.borderRadius) clone.style.borderRadius = panelRadius;
    if (!clone.style.boxShadow || clone.style.boxShadow === "none") clone.style.boxShadow = panelShadow;
    clone.style.overflow = "hidden";
    clone.querySelectorAll("[data-genie-panel]").forEach((n) => n.removeAttribute("data-genie-panel"));
    container.appendChild(clone);
    return { element: container, kind: "dom-clone", hasLiveContent: false };
  }

  // Live-content path: clone + bitmap copy for each canvas/video.
  const clone = source.cloneNode(true) as HTMLElement;
  clone.removeAttribute("id");
  clone.style.width = "100%";
  clone.style.height = "100%";
  clone.style.pointerEvents = "none";
  clone.style.margin = "0";
  if (!clone.style.borderRadius) clone.style.borderRadius = panelRadius;
  if (!clone.style.boxShadow || clone.style.boxShadow === "none") clone.style.boxShadow = panelShadow;
  clone.style.overflow = "hidden";
  clone.querySelectorAll("[data-genie-panel]").forEach((n) => n.removeAttribute("data-genie-panel"));
  container.appendChild(clone);

  // After the clone is in the container (not yet in document), copy bitmaps.
  const srcCanvases = source.querySelectorAll("canvas");
  const dstCanvases = clone.querySelectorAll("canvas");
  srcCanvases.forEach((src, i) => {
    const dst = dstCanvases[i] as HTMLCanvasElement | undefined;
    if (!dst) return;
    try {
      dst.width = (src as HTMLCanvasElement).width;
      dst.height = (src as HTMLCanvasElement).height;
      const ctx = dst.getContext("2d");
      if (ctx) ctx.drawImage(src as HTMLCanvasElement, 0, 0);
    } catch {
      // WebGL readback may fail (tainted); leave fallback.
    }
  });

  const srcVideos = source.querySelectorAll("video");
  const dstVideos = clone.querySelectorAll("video");
  srcVideos.forEach((src, i) => {
    const dst = dstVideos[i] as HTMLVideoElement | undefined;
    if (!dst) return;
    try {
      const c = document.createElement("canvas");
      c.width = (src as HTMLVideoElement).videoWidth || (src as HTMLVideoElement).clientWidth || 320;
      c.height = (src as HTMLVideoElement).videoHeight || (src as HTMLVideoElement).clientHeight || 180;
      const ctx = c.getContext("2d");
      if (ctx) ctx.drawImage(src as HTMLVideoElement, 0, 0, c.width, c.height);
      dst.replaceWith(c);
    } catch {
      // Ignore
    }
  });

  return { element: container, kind: "canvas-captured", hasLiveContent: true };
}

// ---------------------------------------------------------------------------
// Genie geometry
// ---------------------------------------------------------------------------

export const GENIE_DURATIONS = {
  // Retuned from 620/560 — within the 300–450ms large-movement budget.
  hide: 420,
  show: 380,
} as const;

export const GENIE_EASINGS = {
  hide: "cubic-bezier(0.32, 0.72, 0, 1)",
  show: "cubic-bezier(0.16, 1, 0.3, 1)",
  layout: "cubic-bezier(0.32, 0.72, 0, 1)",
} as const;

/**
 * Quadratic bezier sampler for the genie path.
 * Bow is perpendicular to the from→dock vector, biased toward the viewport
 * centre so the curve feels natural rather than mechanical.
 */
function bezierPoint(
  from: { x: number; y: number },
  to: { x: number; y: number },
  control: { x: number; y: number },
  t: number
) {
  const u = 1 - t;
  return {
    x: u * u * from.x + 2 * u * t * control.x + t * t * to.x,
    y: u * u * from.y + 2 * u * t * control.y + t * t * to.y,
  };
}

export interface GenieKeyframe {
  offset: number;
  transform: string;
  opacity?: number;
  filter?: string;
}

/**
 * Build an array of WAAPI keyframes that:
 * - Travel along a bowed bezier from `from` to `dock`.
 * - Apply non-uniform scale (Y compresses more as it nears the dock),
 *   plus slight skew/rotateX/perspective for the genie warp.
 */
/**
 * Clamped bow: prevents excessive arc for far panels.
 * Was distance * 0.18 (up to ~180px); now distance * 0.08 clamped to [30, 100].
 */
function computeBow(len: number): number {
  return Math.max(30, Math.min(100, len * 0.08));
}

export function buildGenieKeyframes(
  from: DOMRect,
  dock: DOMRect,
  direction: "hide" | "show"
): Keyframe[] {
  const fromCx = from.left + from.width / 2;
  const fromCy = from.top + from.height / 2;
  // Use visual anchor inside the Window button, not the raw bounding-box centre.
  // The button contains text; its visual centre is slightly inset from the DOM rect.
  // Bias toward the text midpoint for a more natural landing point.
  const dockVisualCx = dock.left + dock.width * 0.48;
  const dockVisualCy = dock.top + dock.height * 0.52;
  const dockCx = dockVisualCx;
  const dockCy = dockVisualCy;

  // Control point: perpendicular bow toward viewport centre, now clamped.
  const dx = dockCx - fromCx;
  const dy = dockCy - fromCy;
  const len = Math.hypot(dx, dy) || 1;
  const nx = -dy / len;
  const ny = dx / len;
  const centreInfluence = 0.05;
  const bow = computeBow(len);
  const towardsCentreX = window.innerWidth / 2 - (fromCx + dockCx) / 2;
  const towardsCentreY = 40 - (fromCy + dockCy) / 2;
  const sign = nx * towardsCentreX + ny * towardsCentreY >= 0 ? 1 : -1;
  // Restore uses a slightly tighter arc than hide — not a perfect mirror.
  const bowForDir = direction === "hide" ? bow : bow * 0.75;
  const control = {
    x: (fromCx + dockCx) / 2 + sign * nx * bowForDir + centreInfluence * towardsCentreX,
    y: (fromCy + dockCy) / 2 + sign * ny * bowForDir + centreInfluence * towardsCentreY,
  };

  const fromOrigin = { x: fromCx, y: fromCy };
  const dockOrigin = { x: dockCx, y: dockCy };

  // 14 samples — 5 was too coarse (visible tangent kinks while scaling).
  const steps = 14;
  const frames: Keyframe[] = [];
  const dockScale = Math.min(0.18, Math.min(dock.width / Math.max(from.width, 1), dock.height / Math.max(from.height, 1)) * 0.9);
  const clampedDockScale = Math.max(0.08, Math.min(dockScale, 0.22));

  for (let i = 0; i <= steps; i++) {
    const tRaw = i / steps;
    // Spatial direction is inverted for show, but timing stays 0→1
    const t = direction === "hide" ? tRaw : 1 - tRaw;
    const p = bezierPoint(fromOrigin, dockOrigin, control, t);
    const tx = p.x - fromCx;
    const ty = p.y - fromCy;

    // Asymmetric squeeze:
    // Hide: X leads, Y lags (panel squashes as it dives into the dock).
    // Show: Y leads slightly — Window releases the panel with more
    // energetic early expansion, then settles.
    let scaleX: number;
    let scaleY: number;
    if (direction === "hide") {
      // Hide: 0-15% launch, 15-65% travel, 65-90% aggressive compression
      scaleX = 1 - (1 - clampedDockScale) * (0.55 * t + 0.45 * Math.pow(t, 1.6));
      scaleY = 1 - (1 - clampedDockScale * 0.55) * (0.35 * t + 0.65 * Math.pow(t, 1.25));
    } else {
      // Show: 0-15% emergence (fast), 15-55% expansion, 55-90% approach
      // X expands a touch faster early, so the panel feels released rather than reverse-played.
      const easedT = 1 - t; // 0 at dock, 1 at panel
      scaleX = clampedDockScale + (1 - clampedDockScale) * (0.62 * easedT + 0.38 * Math.pow(easedT, 1.35));
      scaleY = clampedDockScale * 0.55 + (1 - clampedDockScale * 0.55) * (0.48 * easedT + 0.52 * Math.pow(easedT, 1.45));
    }

    // Reduced warp: was ±6° skew / 8° rotate — now ±2.5° / 3° with wider perspective.
    // Trajectory + squash already carry the effect; extra warp was reading as separate deformation.
    const skewY = (direction === "hide" ? -1 : 1) * 2.5 * Math.sin(Math.PI * t) * (dx > 0 ? 1 : -1);
    const rotateX = 3 * Math.sin(Math.PI * t);

    // Show overshoot: 1-2% (was 3% — too bouncy)
    let overshootScale = 1;
    if (direction === "show" && tRaw > 0.88) {
      const o = (tRaw - 0.88) / 0.12;
      overshootScale = 1 + 0.015 * Math.sin(o * Math.PI);
    }

    // Opacity:
    // Hide: stays ~1 until ~65%, then falls — don't start fading early.
    // Show: essentially opaque immediately (0.92→1), let scale communicate emergence.
    let opacity: number;
    if (direction === "hide") {
      opacity = t < 0.65 ? 1 - 0.08 * (t / 0.65) : 1 - 0.08 - 0.92 * Math.pow((t - 0.65) / 0.35, 1.15);
    } else {
      const easedT = 1 - t;
      opacity = 0.92 + 0.08 * Math.min(1, easedT / 0.15);
    }

    // Blur: hide gets a very subtle 0→0.75px in final 10%; show gets none.
    // Previous 0→2px over 30% read as a ghost/shadow on dark UI.
    let filter = "blur(0px)";
    if (direction === "hide" && t > 0.9) {
      filter = `blur(${0.75 * ((t - 0.9) / 0.1)}px)`;
    }

    frames.push({
      offset: tRaw,
      transform: `translate(${tx}px, ${ty}px) perspective(1600px) rotateX(${rotateX}deg) skewY(${skewY}deg) scale(${scaleX * overshootScale}, ${scaleY * overshootScale})`,
      opacity: Math.max(0, Math.min(1, opacity)),
      filter,
    });
  }
  return frames;
}

export function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}
