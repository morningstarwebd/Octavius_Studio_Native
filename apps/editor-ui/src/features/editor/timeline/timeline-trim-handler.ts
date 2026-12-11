/**
 * timeline-trim-handler.ts
 *
 * Implements clip edge trimming gesture (normal and ripple trim).
 */

import React from "react";
import { engineStore, type Clip } from "../engine/engine-core";
import { trimClipEdge } from "../engine/commands";
import { clipIsReversed, clipSourceRate } from "../engine/trim-logic";
import { nativeContentRouter } from "../bridge/native-content-driver";

interface StartClipTrimDragParams {
  clip: Clip;
  edge: "left" | "right";
  e: React.MouseEvent;
  pixelsPerMs: number;
  dispatch: (cmd: any) => void;
}

export function startClipTrimDrag({
  clip,
  edge,
  e,
  pixelsPerMs,
  dispatch,
}: StartClipTrimDragParams) {
  e.stopPropagation();
  e.preventDefault();
  engineStore.beginBatch();
  void nativeContentRouter.batchBegin().catch((error: unknown) => {
    console.error("[timeline] native trim batch begin failed", error);
  });
  const startClientX = e.clientX;
  const origTrim = { from: clip.trim.from, to: clip.trim.to };
  let raf = 0;
  let pending: {
    clipId: string;
    edge: "left" | "right";
    newTrim: { from: number; to: number };
    recovery: "soft" | "full";
    ripple: boolean;
  } | null = null;

  const flush = () => {
    raf = 0;
    if (!pending) return;
    dispatch(
      trimClipEdge(pending.clipId, pending.edge, pending.newTrim, {
        ripple: pending.ripple,
        recovery: pending.recovery,
      }),
    );
    pending = null;
  };

  const onMove = (me: MouseEvent) => {
    const st = engineStore.getState();
    const fps = st.sequences[st.rootSequenceId]?.fps ?? 30;
    const frameMs = 1000 / fps;
    const rawDelta = (me.clientX - startClientX) / pixelsPerMs;
    const deltaMs = Math.round(rawDelta / frameMs) * frameMs;
    // F-01: the drag delta is DISPLAY time; the source edge moves by
    // delta × rate, on the opposite source edge when reversed (display
    // head = source tail). Mirrors resolve_source_time's inverse.
    const srcDelta = deltaMs * clipSourceRate(clip);
    const reversed = clipIsReversed(clip);
    const edgeLeft = edge === "left";
    const movedFrom = edgeLeft !== reversed;
    const newTrim = movedFrom
      ? { from: origTrim.from + srcDelta, to: origTrim.to }
      : { from: origTrim.from, to: origTrim.to + srcDelta };
    pending = {
      clipId: clip.id,
      edge,
      newTrim,
      recovery: me.shiftKey ? "full" : "soft",
      ripple: st.ui.activeTool === "rippleEdit",
    };
    if (!raf) raf = requestAnimationFrame(flush);
  };

  const onUp = () => {
    window.removeEventListener("mousemove", onMove);
    window.removeEventListener("mouseup", onUp);
    if (raf) {
      cancelAnimationFrame(raf);
      flush();
    }
    engineStore.endBatch("Trim clip");
    void nativeContentRouter.batchEnd().catch((error: unknown) => {
      console.error("[timeline] native trim batch end failed", error);
    });
  };

  window.addEventListener("mousemove", onMove);
  window.addEventListener("mouseup", onUp);
}
