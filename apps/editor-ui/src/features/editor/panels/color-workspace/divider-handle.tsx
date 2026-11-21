import React from "react";
import { cn } from "@/lib/utils";
import { usePointerDrag } from "@/hooks/use-pointer-drag";
import { useRafThrottle } from "@/hooks/use-raf-throttle";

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
  // Preserve the original RAF coalescing: one onDrag per frame, newest wins.
  const emitDrag = useRafThrottle((client: number) => onDrag(client));

  const emit = (data: { state: "x" | "y"; x: number; y: number }) =>
    emitDrag(data.state === "x" ? data.x : data.y);

  const { dragProps } = usePointerDrag<"x" | "y">({
    pointerDownStopPropagation: true,
    // AUDIT FIX: usePointerDrag fires onStart on the FIRST move and onMove
    // from the second. Emit on both so a one-move drag still moves the line.
    onStart: emit,
    onMove: emit,
    onEnd: () => emitDrag.cancel(), // drop a queued frame at gesture end
  });

  return (
    <div
      className={cn(
        "absolute bg-amber-500/70",
        axis === "x" ? "top-0 bottom-0 w-px cursor-ew-resize" : "left-0 right-0 h-px cursor-ns-resize",
      )}
      style={axis === "x" ? { left: `${pct}%` } : { top: `${pct}%` }}
      {...dragProps(axis)}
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
