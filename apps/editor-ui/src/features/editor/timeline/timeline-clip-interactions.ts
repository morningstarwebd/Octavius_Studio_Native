/**
 * timeline-clip-interactions.ts
 *
 * Implements clip click selection, context menu triggering, razor cut hover flush,
 * and clip drag initialization.
 */

import React, { useState, useRef, useCallback } from "react";
import {
  engineStore,
  getLinkedClipIds,
  getTrackGroup,
  type Clip,
} from "../engine/engine-core";
import { setSelection, splitClip } from "../engine/commands";
import { computeTrackForwardSelection } from "../engine/track-select";
import { nativeContentRouter } from "../bridge/native-content-driver";
import { startClipTrimDrag } from "./timeline-trim-handler";

interface ClipInteractionsParams {
  activeTool: string;
  pixelsPerMs: number;
  fps: number;
  getTrackHeight: (group: string) => number;
  dispatch: (cmd: any) => void;
  setClipContextMenu: (menu: any) => void;
  setIsDraggingClip: (v: boolean) => void;
  setDragClipId: (id: string | null) => void;
  setDragStartX: (x: number) => void;
  setDragStartY: (y: number) => void;
  setDragStartTime: (t: number) => void;
  setDragStartTrackId: (id: string | null) => void;
  clipByIdRef: React.MutableRefObject<Map<string, Clip>>;
}

export function useTimelineClipInteractions({
  activeTool,
  pixelsPerMs,
  fps,
  getTrackHeight,
  dispatch,
  setClipContextMenu,
  setIsDraggingClip,
  setDragClipId,
  setDragStartX,
  setDragStartY,
  setDragStartTime,
  setDragStartTrackId,
  clipByIdRef,
}: ClipInteractionsParams) {
  const [razorHover, setRazorHover] = useState<{
    clipId: string;
    trackId: string;
    frame: number;
    frameMs: number;
    x: number;
    top: number;
    height: number;
    visible: boolean;
  } | null>(null);

  const razorHoverRef = useRef(razorHover);
  razorHoverRef.current = razorHover;
  const razorFlushRef = useRef<() => void>(() => {});
  const razorEventRef = useRef<{ clientX: number; clipId: string; rectLeft: number } | null>(null);
  const razorRafRef = useRef<number | null>(null);

  const getPlayheadTime = useCallback(() => engineStore.getState().ui?.playheadTime ?? 0, []);

  const handleClipClick = useCallback(
    (e: React.MouseEvent, clipId: string) => {
      e.stopPropagation();
      const liveState = engineStore.getState();
      const isAlreadySelected = (liveState.ui?.selection ?? []).includes(clipId);

      if (e.button === 2 || (e as any).type === "contextmenu") {
        e.preventDefault();
        if (!isAlreadySelected) {
          const linked = engineStore.getState();
          const ids = (linked.clips[clipId]
            ? getLinkedClipIds(linked, clipId)
            : [clipId]) as string[];
          dispatch(setSelection(ids));
        }
        const clip = engineStore.getState().clips[clipId];
        const track = clip ? engineStore.getState().tracks[clip.trackId] : undefined;
        if (clip && track) {
          const menuHeight = 420;
          const menuY = e.clientY - menuHeight + 10;
          setClipContextMenu({
            x: e.clientX,
            y: Math.max(50, menuY),
            clipId: clip.id,
            clipName: clip.name || clip.type,
            clipType: clip.type,
            isEnabled: clip.details?.enabled !== false,
            isLocked: track.locked || false,
            isLinked: !!clip.linkGroupId,
          });
        }
        return;
      }

      e.preventDefault();

      if (activeTool === "select") {
        const getLinkedGroup = (id: string): string[] => getLinkedClipIds(engineStore.getState(), id);
        if (e.shiftKey || e.ctrlKey || e.metaKey) {
          const currentSelection = engineStore.getState().ui?.selection ?? [];
          if (currentSelection.includes(clipId)) {
            dispatch(setSelection(currentSelection.filter((id) => id !== clipId)));
          } else {
            const linkedIds = getLinkedGroup(clipId);
            const newSel = [...new Set([...currentSelection, ...linkedIds])];
            dispatch(setSelection(newSel));
          }
        } else {
          dispatch(setSelection(getLinkedGroup(clipId)));
        }
      } else if (activeTool === "trackSelect") {
        const state = engineStore.getState();
        const clip = state.clips[clipId];
        if (!clip) return;
        const ids = computeTrackForwardSelection(state, {
          anchorClipId: clipId,
          originTimeMs: 0,
          allTracks: e.shiftKey,
        });
        if (ids.length > 0) dispatch(setSelection(ids));
      } else if (activeTool === "razor") {
        const clip = engineStore.getState().clips[clipId];
        if (!clip) return;
        const hover = razorHoverRef.current;
        const cutMs = hover && hover.clipId === clipId ? hover.frameMs : getPlayheadTime();
        if (cutMs > clip.display.from && cutMs < clip.display.to) {
          dispatch(splitClip(clipId, cutMs));
        }
      } else if (activeTool === "rippleEdit") {
        dispatch(setSelection(getLinkedClipIds(engineStore.getState(), clipId)));
      } else if (activeTool !== "pen" && activeTool !== "rectangle") {
        dispatch(setSelection([clipId]));
      }
    },
    [dispatch, activeTool, getPlayheadTime, setClipContextMenu],
  );

  const handleEmptyContextMenu = useCallback(
    (e: React.MouseEvent) => {
      const target = e.target as HTMLElement;
      if (target.closest(".clip")) return;
      if (target.closest("[data-no-panel-toggle]")) return;
      e.preventDefault();
      e.stopPropagation();
      const state = engineStore.getState();
      const sel = (state.ui?.selection ?? []) as string[];
      const firstId = sel.length > 0 ? sel[0] : Object.keys(state.clips)[0];
      const firstClip = firstId ? (state.clips[firstId] as Clip | undefined) : undefined;
      const track = firstClip ? (state.tracks[firstClip.trackId] as any) : null;
      if (firstClip && track) {
        setClipContextMenu({
          x: e.clientX,
          y: e.clientY,
          clipId: firstClip.id,
          clipName: firstClip.name || firstClip.type,
          clipType: firstClip.type,
          isEnabled: (firstClip.details?.enabled as boolean | undefined) !== false,
          isLocked: !!track.locked,
          isLinked: !!firstClip.linkGroupId,
        });
      } else {
        setClipContextMenu({
          x: e.clientX,
          y: e.clientY,
          clipId: firstClip?.id ?? "__empty__",
          clipName: firstClip?.name ?? "Timeline",
          clipType: firstClip?.type ?? "video",
          isEnabled: true,
          isLocked: false,
          isLinked: false,
        });
      }
    },
    [setClipContextMenu],
  );

  const handleClipMouseDown = useCallback(
    (e: React.MouseEvent, clipId: string) => {
      if (activeTool === "select" || activeTool === "rippleEdit") {
        e.stopPropagation();
        const clip = engineStore.getState().clips[clipId];
        if (!clip) return;
        engineStore.beginBatch();
        void nativeContentRouter.batchBegin().catch((error: unknown) => {
          console.error("[timeline] native drag batch begin failed", error);
        });
        setIsDraggingClip(true);
        setDragClipId(clipId);
        setDragStartX(e.clientX);
        setDragStartY(e.clientY);
        setDragStartTime(clip.display.from);
        setDragStartTrackId(clip.trackId);
      }
    },
    [
      activeTool,
      setIsDraggingClip,
      setDragClipId,
      setDragStartX,
      setDragStartY,
      setDragStartTime,
      setDragStartTrackId,
    ],
  );

  const runRazorFlush = useCallback(() => {
    razorRafRef.current = null;
    const evt = razorEventRef.current;
    razorEventRef.current = null;
    if (!evt) return;
    const { clientX, clipId, rectLeft } = evt;
    const clip = engineStore.getState().clips[clipId];
    if (!clip) {
      if (razorHoverRef.current) setRazorHover(null);
      return;
    }
    const localX = clientX - rectLeft;
    const cursorMs = clip.display.from + localX / pixelsPerMs;
    const frame = Math.round((cursorMs / 1000) * fps);
    const frameMs = (frame / fps) * 1000;
    if (frameMs < clip.display.from || frameMs >= clip.display.to) {
      if (razorHoverRef.current) setRazorHover(null);
      return;
    }
    const track = engineStore.getState().tracks[clip.trackId];
    if (!track) {
      if (razorHoverRef.current) setRazorHover(null);
      return;
    }
    const trackGroup = getTrackGroup(track);
    const trackHeight = getTrackHeight(trackGroup);
    const trackEl = document.querySelector(`[data-track-id="${clip.trackId}"]`) as HTMLElement | null;
    const contentEl = trackEl?.parentElement?.parentElement?.parentElement;
    let top = 0;
    let height = trackHeight;
    if (trackEl) {
      const tRect = trackEl.getBoundingClientRect();
      if (contentEl) {
        const cRect = contentEl.getBoundingClientRect();
        top = tRect.top - cRect.top;
      } else {
        top = tRect.top;
      }
      height = tRect.height;
    }
    const x = frameMs * pixelsPerMs;
    const prev = razorHoverRef.current;
    if (
      prev &&
      prev.clipId === clipId &&
      prev.frame === frame &&
      prev.x === x &&
      prev.top === top &&
      prev.height === height
    ) {
      return;
    }
    setRazorHover({
      clipId,
      trackId: clip.trackId,
      frame,
      frameMs,
      x,
      top,
      height,
      visible: true,
    });
  }, [pixelsPerMs, fps, getTrackHeight]);

  razorFlushRef.current = runRazorFlush;

  const handleClipMouseMove = useCallback(
    (e: React.MouseEvent, clipId: string) => {
      if (activeTool !== "razor" && activeTool !== "rippleEdit") {
        if (razorHoverRef.current) setRazorHover(null);
        return;
      }
      const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
      razorEventRef.current = { clientX: e.clientX, clipId, rectLeft: rect.left };
      if (razorRafRef.current === null) {
        razorRafRef.current = requestAnimationFrame(() => razorFlushRef.current?.());
      }
    },
    [activeTool],
  );

  const handleClipMouseLeave = useCallback(() => {
    if (razorRafRef.current !== null) {
      cancelAnimationFrame(razorRafRef.current);
      razorRafRef.current = null;
    }
    razorEventRef.current = null;
    if (razorHoverRef.current) setRazorHover(null);
  }, []);

  const handleClipClickFor = useCallback(
    (e: React.MouseEvent, clipId: string) => handleClipClick(e, clipId),
    [handleClipClick],
  );
  const handleClipMouseDownFor = useCallback(
    (e: React.MouseEvent, clipId: string) => handleClipMouseDown(e, clipId),
    [handleClipMouseDown],
  );
  const handleClipMouseMoveFor = useCallback(
    (e: React.MouseEvent, clipId: string) => handleClipMouseMove(e, clipId),
    [handleClipMouseMove],
  );
  const handleTrimStartFor = useCallback(
    (clipId: string, edge: "left" | "right", e: React.MouseEvent) => {
      const clip = clipByIdRef.current.get(clipId);
      if (!clip) return;
      startClipTrimDrag({ clip, edge, e, pixelsPerMs, dispatch });
    },
    [clipByIdRef, pixelsPerMs, dispatch],
  );

  return {
    razorHover,
    handleClipClick,
    handleEmptyContextMenu,
    handleClipMouseDown,
    handleClipMouseMove,
    handleClipMouseLeave,
    handleClipClickFor,
    handleClipMouseDownFor,
    handleClipMouseMoveFor,
    handleClipMouseLeaveStable: handleClipMouseLeave,
    handleTrimStartFor,
  };
}
