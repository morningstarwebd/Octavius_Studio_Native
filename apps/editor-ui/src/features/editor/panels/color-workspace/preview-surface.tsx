/**
 * preview-surface.tsx
 *
 * The Color Workspace's centre viewer.
 *
 * ── Compare modes ──────────────────────────────────────────────────────
 *
 * A compare view shows the SAME source frame twice: once as authored
 * (graded) and once without the grade (original). The two halves are
 * therefore driven by DIFFERENT render inputs — `grade="original"` and
 * `grade="graded"` — and by ONE divider coordinate.
 *
 * The previous implementation rendered `<Scene ref={sceneRef} />` in BOTH
 * halves of "side by side", so the half labelled "Original" showed the
 * graded picture: the compare compared nothing. "Original" was a
 * decorative ring, and "split"/"wipe" drew a divider over the graded
 * frame with no second picture behind it.
 *
 * ONE divider coordinate: `dividerPct` positions the boundary between the
 * two halves AND the divider line, so the line can never drift away from
 * the edge it is supposed to mark. "Wipe" splits on the other axis and
 * carries its own coordinate (`wipePct`) for that reason.
 *
 * ── What "original" can mean today ─────────────────────────────────────
 *
 * The render input is carried by `player/monitor-compare.tsx`. The browser
 * render path honours it (it drops the grading effects from the stack it
 * hands to the GPU renderer), so there the original half is genuinely
 * ungraded. The native renderer has no ungraded mode yet, so in the
 * desktop app both halves still show the same native raster — the
 * structural contract is right, the missing capability is a shell-side
 * one and is recorded rather than faked.
 */
import { useRef, useState, useEffect } from "react";
import Scene from "../../scene";
import type { SceneRef } from "../../scene/scene.types";
import type { MonitorCompareSide } from "../../player/monitor-compare";
import type { CompareMode } from "./viewer-bar";
import {
	ORIGINAL_UNAVAILABLE_MESSAGE,
	useNativePreviewIsSoleRaster,
} from "./native-compare-capability";
import { cn } from "@/lib/utils";

interface PreviewSurfaceProps {
  sceneRef: React.RefObject<SceneRef | null>;
  compare: CompareMode;
  zoom: number;
}

/** The single divider coordinate shared by every split-style compare mode. */
const DIVIDER_DEFAULT_PCT = 50;
/** The vertical coordinate, used by the "wipe" mode (it splits on the other axis). */
const WIPE_DEFAULT_PCT = 50;

/**
 * The badge that says the "Original" half could not be produced.
 *
 * It sits over the half it is about, so the user knows WHICH side is not a
 * real comparison. See `native-compare-capability.ts` for why.
 */
function OriginalUnavailableBadge() {
  return (
    <div
      className="absolute bottom-2 left-1/2 -translate-x-1/2 max-w-[90%] px-2 py-1 text-[9px] leading-tight rounded bg-amber-500/90 text-black font-medium text-center pointer-events-none"
      data-testid="original-unavailable-badge"
    >
      {ORIGINAL_UNAVAILABLE_MESSAGE}
    </div>
  );
}

export function PreviewSurface({ sceneRef, compare, zoom }: PreviewSurfaceProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  /**
   * THE divider coordinate. The boundary between the two halves and the
   * divider line both read this one number.
   */
  const [dividerPct, setDividerPct] = useState(DIVIDER_DEFAULT_PCT);
  /** The vertical axis, for "wipe" only. */
  const [wipePct, setWipePct] = useState(WIPE_DEFAULT_PCT);
  const [containerW, setContainerW] = useState(0);
  const [containerH, setContainerH] = useState(0);
  /**
   * Is the native preview the monitor's SOLE raster right now?
   *
   * The Program Monitor draws `NativePreviewSurface` — the Rust renderer's
   * output. There is no second, ungraded raster behind it, so when the
   * native preview is live the "Original" half of a compare is showing the
   * GRADED pixels under an "Original" label.
   *
   * The renderer has no grade-bypass mode (the `comparisonView` flag is
   * declared in TS and in Rust and read by NEITHER), so the honest thing is
   * to SAY SO rather than to label the graded pixels "Original" — a
   * comparison that silently compares nothing is worse than no comparison.
   */
  const nativeIsSoleRaster = useNativePreviewIsSoleRaster();
  /** Does this compare mode need an ungraded half? */
  const needsOriginal = compare !== "grade";
  /** The ungraded half cannot be produced on the native path. */
  const originalUnavailable = needsOriginal && nativeIsSoleRaster;

  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const rect = entries[0]?.contentRect;
      if (rect) {
        setContainerW(rect.width);
        setContainerH(rect.height);
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const onDividerDrag = (clientX: number) => {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pct = Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100));
    setDividerPct(pct);
  };
  const onWipeDrag = (clientY: number) => {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pct = Math.max(0, Math.min(100, ((clientY - rect.top) / rect.height) * 100));
    setWipePct(pct);
  };

  /**
   * One monitor surface.
   *
   * `grade` is the RENDER INPUT: "graded" is the clip's grade as authored,
   * "original" is the same source frame without it. The two are never the
   * same surface twice.
   *
   * `chrome` is off for the split-style modes: they mount TWO surfaces, and
   * the monitor's own transport strip and reference grid would be drawn
   * twice. The Color Workspace draws its own transport.
   */
  const monitor = (
    grade: MonitorCompareSide,
    chrome: boolean,
    ref?: React.RefObject<SceneRef | null>,
  ) => (
    <div className="absolute inset-0 flex items-center justify-center">
      <Scene ref={ref} grade={grade} chrome={chrome} />
    </div>
  );

  /** The graded monitor — the surface every compare mode falls back to. */
  const gradedMonitor = monitor("graded", true, sceneRef);

  /**
   * The original monitor — the SAME frame, rendered without the grade.
   * It is a separate render input, not a copy of the graded surface.
   */
  const originalMonitor = monitor("original", true);

  /** The chrome-free variants used by the split-style compare modes. */
  const gradedSurface = monitor("graded", false);
  const originalSurface = monitor("original", false);

  return (
    <div
      ref={containerRef}
      className="relative w-full h-full overflow-hidden bg-[#0E0E12]"
    >
      {/* Grade — the plain, un-split monitor. */}
      {compare === "grade" && gradedMonitor}

      {/* Original — the same frame without the grade. */}
      {compare === "original" && (
        <>
          {originalMonitor}
          <div className="absolute inset-0 pointer-events-none ring-2 ring-amber-500/30" />
          <div className="absolute top-1 left-1 px-1.5 py-0.5 text-[9px] rounded bg-amber-500/80 text-black font-medium">
            Original
          </div>
          {originalUnavailable && (
            <OriginalUnavailableBadge />
          )}
        </>
      )}

      {/* Side by side — two full frames, split at the ONE divider coordinate.
          The left pane is the original, the right pane the grade. */}
      {compare === "sbs" && (
        <>
          <div
            className="absolute top-0 bottom-0 left-0 overflow-hidden border-r border-amber-500/50"
            style={{ width: `${dividerPct}%` }}
          >
            {originalSurface}
            <div className="absolute top-1 left-1 px-1.5 py-0.5 text-[9px] rounded bg-amber-500/80 text-black font-medium">
              Original
            </div>
            {originalUnavailable && (
              <OriginalUnavailableBadge />
            )}
          </div>
          <div
            className="absolute top-0 bottom-0 right-0 overflow-hidden"
            style={{ width: `${100 - dividerPct}%` }}
          >
            {gradedSurface}
            <div className="absolute top-1 right-1 px-1.5 py-0.5 text-[9px] rounded bg-primary/80 text-primary-foreground font-medium">
              Grade
            </div>
          </div>
          <DividerHandle axis="x" pct={dividerPct} onDrag={onDividerDrag} />
        </>
      )}

      {/* Split — ONE frame, cut at the divider coordinate. Both halves are
          full-size surfaces of the SAME frame, so the picture is continuous
          across the divider and only the grade changes. */}
      {compare === "split" && (
        <>
          <div
            className="absolute inset-0"
            style={{ clipPath: `inset(0 ${100 - dividerPct}% 0 0)` }}
          >
            {originalSurface}
          </div>
          <div
            className="absolute inset-0"
            style={{ clipPath: `inset(0 0 0 ${dividerPct}%)` }}
          >
            {gradedSurface}
          </div>
          <DividerHandle axis="x" pct={dividerPct} onDrag={onDividerDrag} />
          <div className="absolute top-1 left-1 px-1.5 py-0.5 text-[9px] rounded bg-amber-500/80 text-black font-medium">
            Original
          </div>
          <div className="absolute top-1 right-1 px-1.5 py-0.5 text-[9px] rounded bg-primary/80 text-primary-foreground font-medium">
            Grade
          </div>
          {originalUnavailable && (
            <OriginalUnavailableBadge />
          )}
        </>
      )}

      {/* Wipe — the same split on the vertical axis. */}
      {compare === "wipe" && (
        <>
          <div
            className="absolute inset-0"
            style={{ clipPath: `inset(${wipePct}% 0 0 0)` }}
          >
            {originalSurface}
          </div>
          <div
            className="absolute inset-0"
            style={{ clipPath: `inset(0 0 ${100 - wipePct}% 0)` }}
          >
            {gradedSurface}
          </div>
          <DividerHandle axis="y" pct={wipePct} onDrag={onWipeDrag} />
          <div className="absolute top-1 left-1 px-1.5 py-0.5 text-[9px] rounded bg-amber-500/80 text-black font-medium">
            Original
          </div>
          {originalUnavailable && (
            <OriginalUnavailableBadge />
          )}
          <div className="absolute bottom-1 right-1 px-1.5 py-0.5 text-[9px] rounded bg-primary/80 text-primary-foreground font-medium">
            Grade
          </div>
        </>
      )}
    </div>
  );
}

/**
 * The divider handle shared by the split-style compare modes.
 *
 * ONE handle, ONE coordinate: the line it draws sits exactly on the
 * boundary between the two halves.
 */
function DividerHandle({
  axis,
  pct,
  onDrag,
}: {
  axis: "x" | "y";
  pct: number;
  onDrag: (client: number) => void;
}) {
  return (
    <div
      className={cn(
        "absolute bg-amber-500/70",
        axis === "x" ? "top-0 bottom-0 w-px cursor-ew-resize" : "left-0 right-0 h-px cursor-ns-resize",
      )}
      style={axis === "x" ? { left: `${pct}%` } : { top: `${pct}%` }}
      onPointerDown={(e) => startDividerDrag(e, axis, onDrag)}
    >
      <div
        className={cn(
          "absolute bg-amber-500/80 rounded-sm",
          axis === "x"
            ? "top-1/2 -translate-y-1/2 -translate-x-1/2 left-1/2 w-2 h-8"
            : "left-1/2 -translate-y-1/2 -translate-x-1/2 top-1/2 h-2 w-8",
        )}
      />
    </div>
  );
}

/**
 * Drag the divider. The pointer is tracked on the window (not the handle)
 * so the gesture survives the pointer leaving the 1px line, and the move
 * is coalesced into one state write per frame.
 */
function startDividerDrag(
  e: React.PointerEvent,
  axis: "x" | "y",
  onDrag: (client: number) => void,
) {
  let rafId: number | null = null;
  let pending = 0;
  const move = (ev: PointerEvent) => {
    pending = axis === "x" ? ev.clientX : ev.clientY;
    if (rafId === null) {
      rafId = requestAnimationFrame(() => {
        rafId = null;
        onDrag(pending);
      });
    }
  };
  const up = () => {
    if (rafId !== null) cancelAnimationFrame(rafId);
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
  e.stopPropagation();
}
