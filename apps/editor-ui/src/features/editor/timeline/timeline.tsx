/**
 * timeline.tsx
 *
 * Core timeline coordinator component.
 * Manages timeline layout, selection, keyboard events, playback scrubbing,
 * transition handles, and external clip drop placement.
 */

import React, { useState, useRef, useEffect, useCallback } from "react";
import PreviewRenderBar from "./preview-render-bar";
import Ruler from "./ruler";
import Playhead from "./playhead";
import TimelineMarkersLayer from "../panels/timeline-markers";
import { PREVIEW_RENDER_IN_TO_OUT_EVENT } from "../hooks/use-preview-render-status";
import {
  selectAllClips, selectSelection, selectDuration, selectOrderedTracks,
  selectNaturalEndMs, selectFps, selectTransitions,
} from "../engine/selectors";
import {
  setSelection, setPlayhead, moveClip, addClip, setPlaying, removeTrack, updateTransition,
} from "../engine/commands";
import { nativeContentRouter } from "../bridge/native-content-driver";
import { nativePersistenceClient } from "../bridge/native-persistence-client";
import { hydrateFromNativeProject } from "../bridge/native-authority-hydrate";
import { isNativeShell } from "../bridge/native-event-bridge";
import { zoomToPixelsPerMs } from "../engine/time-scale";
import { driveNativeTransport } from "../player/native-transport-driver";
import { driveNativeAudio } from "../player/native-audio-driver";
import { getToolCursor } from "../utils/cursors";
import { engineStore, nanoid, type Clip, type EditorCommand } from "../engine/engine-core";
import { snapEngine } from "../engine/subsystems/snap-engine";
import { computeTrackForwardSelection } from "../engine/track-select";
import { getDragData, setDragData, clearDragData } from "@/components/shared/drag-data";
import { parseJsonRecord, readMediaDragPayload } from "@/components/shared/media-drop-contract";
import { placeMediaDrop } from "@/store/upload-store";
import { setClipboard, getClipboard } from "./clip-clipboard";
import { trackPreviewManager, useTrackPreview } from "./track-preview-manager";
import { useEngineDispatch, useEngineSelector, useEngineZoom } from "../engine/engine-provider";
import { ScrollAwareOverlay } from "./timeline-ruler-overlay";
import { useTimelineScrollSync } from "./timeline-scroll-sync-hook";
import { useTimelineRippleActions } from "./timeline-ripple-actions";
import { TimelineOverlaysLayer } from "./timeline-overlays-layer";
import { TimelineTracksLayer } from "./timeline-tracks-layer";
import { TimelineContextMenuManager } from "./timeline-context-menu-manager";
import { useTimelineClipInteractions } from "./timeline-clip-interactions";
import { useTimelineGeometry } from "./timeline-geometry-hook";
import { TimelineHeaderToolbar } from "./timeline-header-toolbar";
import { TimelineTrackHeadersColumn } from "./timeline-track-headers-column";
import { prepareMediaDrop } from "./timeline-media-drop";
import { timelineScrollSync } from "./scroll-sync";
import { TRACK_LABEL_WIDTH } from "./timeline-drop-helpers";
import { resolveDragTargetLane, moveLinkedClips, handleSpecialDrop } from "./timeline-drag-manager";

function getDragPayload(e: React.DragEvent): Record<string, any> | null {
  const shared = getDragData();
  const media = readMediaDragPayload(e.dataTransfer, shared);
  if (media) { setDragData(media as Record<string, any>); return media as unknown as Record<string, any>; }
  const parsed = parseJsonRecord(e.dataTransfer.getData("text/plain"));
  if (parsed) { setDragData(parsed as Record<string, any>); return parsed as unknown as Record<string, any>; }
  return shared;
}

const Timeline: React.FC = () => {
  const dispatch = useEngineDispatch();
  const tracks = useEngineSelector(selectOrderedTracks);
  const clips = useEngineSelector(selectAllClips);
  const transitions = useEngineSelector(selectTransitions);
  const selection = useEngineSelector(selectSelection);
  const zoom = useEngineZoom();
  const sequenceDuration = useEngineSelector(selectDuration);
  const fps = useEngineSelector(selectFps) || 30;
  const activeTool = useEngineSelector((s: any) => s.ui?.activeTool ?? "select");
  const markIn = useEngineSelector((s: any) => s.ui?.markIn ?? null);
  const markOut = useEngineSelector((s: any) => s.ui?.markOut ?? null);
  const naturalEndMs = useEngineSelector(selectNaturalEndMs);

  const [snapEnabled, setSnapEnabled] = useState(true);
  const [showRulers, setShowRulers] = useState(true);
  const [segmentHeights, setSegmentHeights] = useState<Record<string, number>>({});
  const [isDraggingClip, setIsDraggingClip] = useState(false);
  const [dragClipId, setDragClipId] = useState<string | null>(null);
  const [dragStartX, setDragStartX] = useState(0);
  const [dragStartTime, setDragStartTime] = useState(0);
  const [, setDragStartTrackId] = useState<string | null>(null);
  const [, setDragStartY] = useState(0);
  const [hoveredTrackId] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);
  const [, setDropError] = useState<string | null>(null);
  const [clipContextMenu, setClipContextMenu] = useState<{ x: number; y: number; clipId: string; clipName: string; clipType: string; isEnabled: boolean; isLocked: boolean; isLinked: boolean } | null>(null);
  const [snapBoundaryClipId, setSnapBoundaryClipId] = useState<string | null>(null);
  const [, forceClipboardTick] = useState(0);

  const timelineRef = useRef<HTMLDivElement | null>(null);
  const timelineContentRef = useRef<HTMLDivElement | null>(null);
  const trackHeadersRef = useRef<HTMLDivElement | null>(null);
  const clipByIdRef = useRef<Map<string, Clip>>(new Map());
  const dragPointerRef = useRef<{ x: number; y: number } | null>(null);
  const dragFlushRafRef = useRef<number | null>(null);
  const panLastXRef = useRef<number | null>(null);
  const panPendingDeltaRef = useRef(0);
  const panFlushRafRef = useRef<number | null>(null);

  const previewState = useTrackPreview();
  const pixelsPerMs = zoomToPixelsPerMs(zoom);
  const getTrackHeight = useCallback((group: string) => segmentHeights[group] ?? 36, [segmentHeights]);

  useTimelineScrollSync({ timelineRef, trackHeadersRef, zoom, tracks, segmentHeights });
  const { ripplePreview, rippleProject, doRipple, handleRippleConfirm, handleRippleCancel } =
    useTimelineRippleActions({ dispatch, selection: selection as string[] });

  const { displayTracks, timelineInnerHeight, trackPositions, trackInfoById, clipById, timelineWidth } =
    useTimelineGeometry({ tracks, clips, segmentHeights, getTrackHeight, previewState, naturalEndMs, sequenceDuration, pixelsPerMs });
  clipByIdRef.current = clipById;

  useEffect(() => {
    const handleToggleRulers = (e: CustomEvent) => setShowRulers(e.detail);
    window.addEventListener("toggle-rulers", handleToggleRulers as EventListener);
    return () => window.removeEventListener("toggle-rulers", handleToggleRulers as EventListener);
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Enter" || e.repeat || e.shiftKey || e.ctrlKey || e.altKey || e.metaKey) return;
      const active = document.activeElement;
      const tag = (active?.tagName ?? "").toLowerCase();
      if (active && active !== document.body && (tag === "input" || tag === "textarea" || tag === "button" || tag === "select" || (active as HTMLElement).isContentEditable)) return;
      const state = engineStore.getState();
      const markIn = state.ui?.markIn ?? null;
      const markOut = state.ui?.markOut ?? null;
      e.preventDefault();
      const hasMarks = markIn != null || markOut != null;
      let detail: { fromMs?: number; toMs?: number } = {};
      if (markIn != null && markOut != null) {
        detail = { fromMs: Math.min(markIn, markOut), toMs: Math.max(markIn, markOut) };
      } else if (markIn != null) {
        detail = { fromMs: markIn };
      } else if (markOut != null) {
        detail = { toMs: markOut };
      }
      window.dispatchEvent(new CustomEvent(PREVIEW_RENDER_IN_TO_OUT_EVENT, { detail }));
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const handleCopy = useCallback(() => {
    const cid = clipContextMenu?.clipId;
    setClipContextMenu(null);
    const ids = (selection && selection.length > 0 ? selection : cid ? [cid] : []) as string[];
    const state = engineStore.getState();
    const toCopy = ids.map((id) => state.clips[id]).filter(Boolean) as Clip[];
    if (toCopy.length === 0) return;
    setClipboard(toCopy);
    void nativeContentRouter.copyToClipboard(toCopy.map((c) => c.id)).catch((err) => console.error("[timeline] copy failed", err));
    forceClipboardTick((v) => v + 1);
  }, [clipContextMenu, selection]);

  const handlePaste = useCallback(() => {
    setClipContextMenu(null);
    if (isNativeShell()) {
      void (async () => {
        try {
          const playhead = engineStore.getState().ui?.playheadTime ?? 0;
          const pasted = await nativeContentRouter.pasteFromClipboard(playhead);
          if (pasted === null) { pasteTimelineLocally(); return; }
          if (!pasted) return;
          const project = await nativePersistenceClient.getProject();
          if (!project) return;
          await hydrateFromNativeProject(project);
        } catch { pasteTimelineLocally(); }
      })();
      return;
    }
    pasteTimelineLocally();
  }, []);

  const pasteTimelineLocally = useCallback(() => {
    const buffered = getClipboard();
    if (!buffered || buffered.length === 0) return;
    const playhead = engineStore.getState().ui?.playheadTime ?? 0;
    const minFrom = Math.min(...buffered.map((c) => c.display.from));
    const newIds: string[] = [];
    const nativeCmds: EditorCommand[] = [];
    engineStore.beginBatch();
    for (const src of buffered) {
      const newId = nanoid();
      const newFrom = Math.max(0, src.display.from + (playhead - minFrom));
      const dur = src.display.to - src.display.from;
      const newTo = newFrom + dur;
      const clip: Clip = { ...JSON.parse(JSON.stringify(src)), id: newId, display: { from: newFrom, to: newTo }, linkGroupId: undefined as any } as Clip;
      const cmd = addClip(clip, src.trackId);
      engineStore.dispatch(cmd);
      nativeCmds.push(cmd);
      newIds.push(newId);
    }
    engineStore.endBatch("Paste clips");
    const selectCmd = newIds.length ? setSelection(newIds) : null;
    if (selectCmd) engineStore.dispatch(selectCmd);
    void (async () => {
      try {
        await nativeContentRouter.batchBegin();
        for (const cmd of nativeCmds) await nativeContentRouter.dispatch(cmd);
        if (selectCmd) await nativeContentRouter.dispatch(selectCmd);
        await nativeContentRouter.batchEnd();
      } catch {
        try { await nativeContentRouter.batchCancel(true); } catch { /* ignore */ }
      }
    })();
  }, []);

  const handleCut = useCallback(() => {
    const cid = clipContextMenu?.clipId;
    const ids = (selection && selection.length > 0 ? selection : cid ? [cid] : []) as string[];
    const state = engineStore.getState();
    const toCopy = ids.map((id) => state.clips[id]).filter(Boolean) as Clip[];
    if (toCopy.length === 0) { setClipContextMenu(null); return; }
    setClipboard(toCopy);
    void nativeContentRouter.copyToClipboard(toCopy.map((c) => c.id)).catch((err) => console.error("[timeline] cut failed", err));
    forceClipboardTick((v) => v + 1);
    setClipContextMenu(null);
    dispatch({ type: "DELETE_CLIP", payload: { clipIds: ids } });
  }, [clipContextMenu, selection, dispatch]);

  const {
    razorHover,
    handleClipClickFor, handleClipMouseDownFor, handleClipMouseMoveFor, handleClipMouseLeaveStable, handleTrimStartFor, handleEmptyContextMenu,
  } = useTimelineClipInteractions({
    activeTool, pixelsPerMs, fps, getTrackHeight, dispatch, setClipContextMenu,
    setIsDraggingClip, setDragClipId, setDragStartX, setDragStartY, setDragStartTime, setDragStartTrackId, clipByIdRef,
  });

  const runDragFlush = useCallback(() => {
    dragFlushRafRef.current = null;
    const pointer = dragPointerRef.current;
    dragPointerRef.current = null;
    if (!pointer || !dragClipId) return;
    const state = engineStore.getState();
    const clip = state.clips[dragClipId];
    if (!clip) return;
    let newStart = Math.max(0, dragStartTime + (pointer.x - dragStartX) / pixelsPerMs);
    const { moveLane } = resolveDragTargetLane(pointer, clip, tracks, segmentHeights, timelineRef, previewState, pixelsPerMs, newStart);
    if (snapEnabled) {
      const snapLane = moveLane ?? clip.trackId;
      const snapResult = snapEngine.magneticSnap(newStart, clip.display.to - clip.display.from, pixelsPerMs, dragClipId, snapLane);
      newStart = snapResult.position;
      setSnapBoundaryClipId(snapResult.snapEdge !== null ? snapResult.boundaryClipId : null);
    }
    dispatch(moveClip(dragClipId, newStart, moveLane));
    moveLinkedClips(state, clip, dragClipId, newStart, dispatch);
  }, [dragClipId, dragStartX, dragStartTime, pixelsPerMs, snapEnabled, dispatch, tracks, segmentHeights, previewState]);

  const runPanFlush = useCallback(() => {
    panFlushRafRef.current = null;
    const delta = panPendingDeltaRef.current;
    panPendingDeltaRef.current = 0;
    panLastXRef.current = null;
    if (delta === 0) return;
    const el = timelineRef.current;
    if (!el) return;
    const next = Math.max(0, el.scrollLeft - delta);
    el.scrollLeft = next;
    timelineScrollSync.set(el.scrollLeft);
  }, []);

  const handleMouseUp = useCallback(() => {
    if (isDraggingClip) {
      if (dragFlushRafRef.current !== null) { cancelAnimationFrame(dragFlushRafRef.current); dragFlushRafRef.current = null; }
      runDragFlush();
      engineStore.endBatch("Move clip");
      void nativeContentRouter.batchEnd().catch((err) => console.error("[timeline] drag batch end failed", err));
    }
    if (panFlushRafRef.current !== null) { cancelAnimationFrame(panFlushRafRef.current); panFlushRafRef.current = null; }
    runPanFlush();
    setIsDraggingClip(false);
    setDragClipId(null);
    dragPointerRef.current = null;
    setSnapBoundaryClipId(null);
    snapEngine.clearLock();
  }, [isDraggingClip, runDragFlush, runPanFlush]);

  const handleMouseMove = useCallback((e: React.MouseEvent) => {
    if (activeTool === "hand" && e.buttons === 1) {
      if (panLastXRef.current !== null) {
        panPendingDeltaRef.current += e.clientX - panLastXRef.current;
        if (panFlushRafRef.current === null) panFlushRafRef.current = requestAnimationFrame(runPanFlush);
      }
      panLastXRef.current = e.clientX;
      return;
    }
    if (!isDraggingClip) return;
    dragPointerRef.current = { x: e.clientX, y: e.clientY };
    if (dragFlushRafRef.current === null) dragFlushRafRef.current = requestAnimationFrame(runDragFlush);
  }, [activeTool, isDraggingClip, runDragFlush, runPanFlush]);

  const handleTimelineClick = useCallback(async (e: React.MouseEvent) => {
    const target = e.target as HTMLElement;
    if (target.closest(".track-header") || target.closest(".clip")) return;
    const clickX = e.clientX - (e.currentTarget as HTMLElement).getBoundingClientRect().left - TRACK_LABEL_WIDTH;
    const clickTime = Math.max(0, (clickX + timelineScrollSync.get()) / pixelsPerMs);
    if (clickTime >= 0) {
      const wasPlaying = Boolean(engineStore.getState().ui?.isPlaying);
      dispatch(setPlayhead(clickTime));
      await driveNativeTransport({ type: "seek", timeMs: clickTime, origin: "timelineClick" });
      await driveNativeAudio({ type: "seek", timeMs: clickTime });
      if (wasPlaying) {
        dispatch(setPlaying(true));
        await driveNativeTransport({ type: "play" });
        await driveNativeAudio({ type: "play" });
      }
    }
    if (activeTool === "select") dispatch(setSelection([]));
    else if (activeTool === "trackSelect") {
      const ids = computeTrackForwardSelection(engineStore.getState(), { originTimeMs: clickTime, allTracks: true });
      if (ids.length > 0) dispatch(setSelection(ids));
    }
  }, [dispatch, activeTool, pixelsPerMs]);

  const handleDrop = useCallback(async (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragOver(false);
    const dragData = getDragPayload(e);
    if (!dragData) return;
    const handled = handleSpecialDrop(e, dragData, pixelsPerMs, hoveredTrackId, dispatch, setDropError);
    if (handled) return;
    const { mockUpload, effectiveTargetTrackId, sourceRange, dropTimeMs, createdPreviewTrackId } =
      prepareMediaDrop({ e, dragData, tracks, displayTracks, segmentHeights, pixelsPerMs, previewState, timelineContentRef, dispatch, setDropError });
    if (!mockUpload) {
      if (createdPreviewTrackId) dispatch(removeTrack(createdPreviewTrackId));
      return;
    }
    const result = await placeMediaDrop({
      upload: mockUpload,
      targetTrackId: effectiveTargetTrackId || undefined,
      dropTimeMs,
      range: sourceRange,
    });
    if (previewState.active || previewState.collapsing) trackPreviewManager.commit();
    if (!result.success) {
      if (createdPreviewTrackId) dispatch(removeTrack(createdPreviewTrackId));
      setDropError(result.error);
    }
    clearDragData();
  }, [hoveredTrackId, tracks, displayTracks, segmentHeights, pixelsPerMs, previewState, dispatch]);

  return (
    <div className="flex flex-col h-full w-full bg-[#0b0c0c]" style={{ minWidth: 0, maxWidth: "100%", cursor: getToolCursor(activeTool) }} onMouseMove={handleMouseMove} onMouseUp={handleMouseUp} onMouseLeave={handleMouseUp} onClick={handleTimelineClick}>
      <TimelineHeaderToolbar snapEnabled={snapEnabled} setSnapEnabled={setSnapEnabled} onAddMarker={() => dispatch({ type: "ADD_MARKER", payload: { marker: { id: nanoid(), timeMs: engineStore.getState().ui?.playheadTime ?? 0, label: `Marker ${Date.now()}`, color: "color4", type: "sequence" } } })} />
      <div className="flex flex-1 min-h-0 overflow-hidden">
        <TimelineTrackHeadersColumn showRulers={showRulers} trackHeadersRef={trackHeadersRef} displayTracks={displayTracks} segmentHeights={segmentHeights} setSegmentHeights={setSegmentHeights} timelineInnerHeight={timelineInnerHeight} previewState={previewState} />
        <div className="flex-1 min-w-0 flex flex-col relative">
          <div className="absolute inset-0 pointer-events-none z-30" aria-hidden="true" style={{ overflow: "hidden" }}>
            <ScrollAwareOverlay child={(sl) => <Playhead scrollLeft={sl} pixelsPerMs={pixelsPerMs} overlayMode />} />
          </div>
          <ScrollAwareOverlay child={(sl) => <Ruler scrollLeft={sl} trackLabelWidth={0} visible={showRulers} scrollContainerRef={timelineRef as unknown as React.RefObject<HTMLDivElement>}><TimelineMarkersLayer scrollLeft={sl} /></Ruler>} />
          <PreviewRenderBar scrollContainerRef={timelineRef as unknown as React.RefObject<HTMLDivElement>} pixelsPerMs={pixelsPerMs} fps={fps} durationMs={sequenceDuration} />
          <div ref={timelineRef} className="flex-1 min-w-0 overflow-auto relative" data-timeline onDragOver={(e) => { e.preventDefault(); setIsDragOver(true); }} onDragLeave={() => setIsDragOver(false)} onDrop={handleDrop}>
            <div className={`flex-1 relative bg-[#0B0B0E] min-h-full h-full ${isDragOver ? "bg-primary/5 ring-2 ring-primary/30" : ""}`} onClick={() => dispatch(setSelection([]))} onContextMenu={handleEmptyContextMenu}>
              <div ref={timelineContentRef} data-timeline-content className="relative" style={{ width: timelineWidth, minWidth: "100%", minHeight: timelineInnerHeight, position: "relative" }}>
                <TimelineTracksLayer displayTracks={displayTracks} tracks={tracks} segmentHeights={segmentHeights} getTrackHeight={getTrackHeight} hoveredTrackId={hoveredTrackId} dropError={null} previewState={previewState} clips={clips} trackInfoById={trackInfoById} trackPositions={trackPositions} pixelsPerMs={pixelsPerMs} selectedIdSet={new Set(selection)} isDraggingClip={isDraggingClip} dragClipId={dragClipId} snapBoundaryClipId={snapBoundaryClipId} activeTool={activeTool} handleClipClickFor={handleClipClickFor} handleClipMouseDownFor={handleClipMouseDownFor} handleClipMouseMoveFor={handleClipMouseMoveFor} handleClipMouseLeaveStable={handleClipMouseLeaveStable} handleTrimStartFor={handleTrimStartFor} />
                {transitions.map((t: any) => {
                  const outClip = clipById.get(t.outgoingClipId);
                  if (!outClip) return null;
                  const trackTop = trackPositions.get(outClip.trackId);
                  if (trackTop === undefined) return null;
                  const clipHeight = trackInfoById.get(outClip.trackId)?.height ?? 36;
                  const visualWidth = Math.max(t.durationMs * pixelsPerMs, 8);
                  const cutPx = outClip.display.to * pixelsPerMs;
                  const transLeft = t.alignment === "center" ? cutPx - visualWidth / 2 : t.alignment === "start" ? cutPx : cutPx - visualWidth;
                  return (
                    <div key={`transition-${t.id}`} className="absolute z-10 cursor-pointer select-none" style={{ left: `${transLeft}px`, width: `${visualWidth}px`, top: `${trackTop + clipHeight * 0.2}px`, height: `${clipHeight * 0.6}px`, borderWidth: selection.includes(t.id) ? "2px" : "1px", borderStyle: "solid", borderColor: selection.includes(t.id) ? "rgba(255,255,255,0.9)" : "rgba(245,158,11,0.6)" }} onClick={(e) => { e.stopPropagation(); dispatch(setSelection([t.id])); }}>
                      <div className="w-full h-full rounded-sm flex flex-col items-center justify-center text-[8px] font-medium truncate px-1 gap-px bg-white/60 text-gray-900">{t.kind}</div>
                      <div className="absolute left-0 top-0 w-1 h-full cursor-ew-resize hover:bg-amber-400/50 rounded-l-sm" onMouseDown={(e) => {
                        e.stopPropagation();
                        const startX = e.clientX, startDur = t.durationMs;
                        engineStore.beginBatch();
                        void nativeContentRouter.batchBegin().catch((err: unknown) => console.error("[timeline] batch begin failed", err));
                        const onMove = (me: MouseEvent) => dispatch(updateTransition(t.id, { durationMs: Math.max(100, startDur + (me.clientX - startX) / pixelsPerMs) }));
                        const onUp = () => { window.removeEventListener("mousemove", onMove); window.removeEventListener("mouseup", onUp); engineStore.endBatch("Resize transition"); void nativeContentRouter.batchEnd().catch((err: unknown) => console.error("[timeline] batch end failed", err)); };
                        window.addEventListener("mousemove", onMove); window.addEventListener("mouseup", onUp);
                      }} />
                      <div className="absolute right-0 top-0 w-1 h-full cursor-ew-resize hover:bg-amber-400/50 rounded-r-sm" onMouseDown={(e) => {
                        e.stopPropagation();
                        const startX = e.clientX, startDur = t.durationMs;
                        engineStore.beginBatch();
                        void nativeContentRouter.batchBegin().catch((err: unknown) => console.error("[timeline] batch begin failed", err));
                        const onMove = (me: MouseEvent) => dispatch(updateTransition(t.id, { durationMs: Math.max(100, startDur - (me.clientX - startX) / pixelsPerMs) }));
                        const onUp = () => { window.removeEventListener("mousemove", onMove); window.removeEventListener("mouseup", onUp); engineStore.endBatch("Resize transition"); void nativeContentRouter.batchEnd().catch((err: unknown) => console.error("[timeline] batch end failed", err)); };
                        window.addEventListener("mousemove", onMove); window.addEventListener("mouseup", onUp);
                      }} />
                    </div>
                  );
                })}
                <TimelineOverlaysLayer markIn={markIn} markOut={markOut} pixelsPerMs={pixelsPerMs} dragGhost={{ x: 0, y: 0, width: 0, height: 36, visible: false }} razorHover={razorHover} ripplePreview={ripplePreview} />
              </div>
              <TimelineContextMenuManager clipContextMenu={clipContextMenu} setClipContextMenu={setClipContextMenu} selection={selection as string[]} handleCut={handleCut} handleCopy={handleCopy} handlePaste={handlePaste} doRipple={doRipple} clipById={clipById} dispatch={dispatch} ripplePreview={ripplePreview} rippleProject={rippleProject} handleRippleCancel={handleRippleCancel} handleRippleConfirm={handleRippleConfirm} />
            </div>
          </div>
        </div>
      </div>
    </div>
  );
};

export default Timeline;
