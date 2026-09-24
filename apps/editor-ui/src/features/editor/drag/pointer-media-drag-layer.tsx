"use client";

import { useEffect } from "react";
import { pointerMediaDragSession, usePointerMediaDrag } from "./pointer-media-drag";

function dragLabel(payload: ReturnType<typeof usePointerMediaDrag>["payload"]): string {
  if (!payload) {
    return "Media";
  }
  if (typeof payload.name === "string" && payload.name.length > 0) {
    return payload.name;
  }
  if (typeof payload.id === "string" && payload.id.length > 0) {
    return payload.id;
  }
  return "Media";
}

export default function PointerMediaDragLayer() {
  const session = usePointerMediaDrag();

  useEffect(() => {
    if (session.status === "idle") {
      return;
    }
    const matchesPointer = (pointerId: number): boolean =>
      session.pointerId === null || pointerId === session.pointerId;
    const onMove = (event: PointerEvent): void => {
      if (matchesPointer(event.pointerId)) {
        pointerMediaDragSession.move(event.clientX, event.clientY);
      }
    };
    const onUp = (event: PointerEvent): void => {
      if (matchesPointer(event.pointerId)) {
        pointerMediaDragSession.complete(event.clientX, event.clientY);
      }
    };
    const onCancel = (event: PointerEvent): void => {
      if (matchesPointer(event.pointerId)) {
        pointerMediaDragSession.cancel();
      }
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === "Escape") {
        pointerMediaDragSession.cancel();
      }
    };
    document.addEventListener("pointermove", onMove);
    document.addEventListener("pointerup", onUp);
    document.addEventListener("pointercancel", onCancel);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointermove", onMove);
      document.removeEventListener("pointerup", onUp);
      document.removeEventListener("pointercancel", onCancel);
      document.removeEventListener("keydown", onKey);
    };
  }, [session.status, session.pointerId]);

  if (session.status !== "active") {
    return null;
  }

  return (
    <div
      data-pointer-media-drag="active"
      className="pointer-events-none fixed z-[10001] flex max-w-[220px] items-center gap-1.5 rounded border border-border bg-card/95 px-2 py-1 text-[11px] text-foreground shadow-lg"
      style={{ left: session.x + 12, top: session.y + 12 }}
    >
      <span aria-hidden="true" className="h-2 w-2 shrink-0 rounded-full bg-primary" />
      <span className="truncate">{dragLabel(session.payload)}</span>
    </div>
  );
}
