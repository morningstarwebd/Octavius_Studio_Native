/**
 * preview-surface.tsx
 *
 * Wraps the existing Scene component and applies Compare-mode overlays.
 * We use the existing Scene (which already has a flexible, zoomable
 * preview) rather than rebuilding a player from scratch.
 */
import { useRef, useState, useEffect } from "react";
import Scene from "../../scene";
import type { SceneRef } from "../../scene/scene.types";
import type { CompareMode } from "./viewer-bar";
import { cn } from "@/lib/utils";

interface PreviewSurfaceProps {
  sceneRef: React.RefObject<SceneRef | null>;
  compare: CompareMode;
  zoom: number;
}

export function PreviewSurface({ sceneRef, compare, zoom }: PreviewSurfaceProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [splitPct, setSplitPct] = useState(50);
  const [wipePct, setWipePct] = useState(50);
  const [containerW, setContainerW] = useState(0);
  const [containerH, setContainerH] = useState(0);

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

  const onSplitDrag = (clientX: number) => {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pct = Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100));
    setSplitPct(pct);
  };
  const onWipeDrag = (clientY: number) => {
    const el = containerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const pct = Math.max(0, Math.min(100, ((clientY - rect.top) / rect.height) * 100));
    setWipePct(pct);
  };

  return (
    <div
      ref={containerRef}
      className="relative w-full h-full overflow-hidden bg-[#0E0E12]"
    >
      {/* Base: graded preview - use existing Scene (already flexible) */}
      <div className="absolute inset-0 flex items-center justify-center">
        <Scene ref={sceneRef} />
      </div>

      {/* Compare overlays (visual only) */}
      {compare === "original" && (
        <div className="absolute inset-0 pointer-events-none ring-2 ring-amber-500/30" />
      )}

      {compare === "sbs" && (
        <>
          <div
            className="absolute top-0 bottom-0 left-0 overflow-hidden border-r border-amber-500/50"
            style={{ width: `${splitPct}%` }}
          >
            <div className="absolute inset-0 flex items-center justify-center">
              <Scene ref={sceneRef} />
            </div>
            <div className="absolute top-1 left-1 px-1.5 py-0.5 text-[9px] rounded bg-amber-500/80 text-black font-medium">
              Original
            </div>
          </div>
          <div
            className="absolute top-0 bottom-0 right-0 overflow-hidden"
            style={{ width: `${100 - splitPct}%` }}
          >
            <div className="absolute inset-0 flex items-center justify-center">
              <Scene ref={sceneRef} />
            </div>
            <div className="absolute top-1 right-1 px-1.5 py-0.5 text-[9px] rounded bg-primary/80 text-primary-foreground font-medium">
              Grade
            </div>
          </div>
        </>
      )}

      {compare === "split" && (
        <div
          className="absolute inset-0 pointer-events-none"
          style={{
            background: `linear-gradient(to right, transparent ${splitPct - 0.1}%, rgba(251,191,36,0.7) ${splitPct}%, transparent ${splitPct + 0.1}%)`,
          }}
        >
          <div
            className="absolute top-0 bottom-0 w-px bg-amber-500/70 cursor-ew-resize"
            style={{ left: `${splitPct}%` }}
            onPointerDown={(e) => {
              let rafId: number | null = null;
              let pendingX = 0;
              const move = (ev: PointerEvent) => {
                pendingX = ev.clientX;
                if (rafId === null) {
                  rafId = requestAnimationFrame(() => {
                    rafId = null;
                    onSplitDrag(pendingX);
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
            }}
          >
            <div className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 left-1/2 w-2 h-8 bg-amber-500/80 rounded-sm" />
          </div>
        </div>
      )}

      {compare === "wipe" && (
        <div
          className="absolute inset-0 pointer-events-none"
          style={{
            background: `linear-gradient(to bottom, transparent ${wipePct - 0.1}%, rgba(251,191,36,0.7) ${wipePct}%, transparent ${wipePct + 0.1}%)`,
          }}
        >
          <div
            className="absolute left-0 right-0 h-px bg-amber-500/70 cursor-ns-resize"
            style={{ top: `${wipePct}%` }}
            onPointerDown={(e) => {
              let rafId: number | null = null;
              let pendingY = 0;
              const move = (ev: PointerEvent) => {
                pendingY = ev.clientY;
                if (rafId === null) {
                  rafId = requestAnimationFrame(() => {
                    rafId = null;
                    onWipeDrag(pendingY);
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
            }}
          >
            <div className="absolute left-1/2 -translate-y-1/2 -translate-x-1/2 top-1/2 h-2 w-8 bg-amber-500/80 rounded-sm" />
          </div>
        </div>
      )}
    </div>
  );
}
