import React from "react";
import { cn } from "@/lib/utils";

/**
 * Divider line between the two compare halves.
 * ONE handle, ONE coordinate: the line it draws sits exactly on the
 * boundary between the two halves.
 */
export function DividerHandle({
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
