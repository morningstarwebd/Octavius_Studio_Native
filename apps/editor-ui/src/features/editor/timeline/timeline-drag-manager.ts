/**
 * timeline-drag-manager.ts
 *
 * Helpers for lane resolution during clip drags, linked clip movement,
 * and routing special drop types (transitions and effects).
 */

import React from "react";
import {
  engineStore,
  getTrackGroup,
  getLinkedClipIds,
  validateClipMoveToTrack,
  type Clip,
} from "../engine/engine-core";
import { moveClip } from "../engine/commands";
import { msToPx } from "../engine/time-scale";
import {
  PREVIEW_TRACK_ID,
  computeNewVideoTrackIdentity,
  deriveFileTypeGroup,
  getTopVideoLaneTopY,
  hasVideoTracks,
  shouldActivateNewTrackPreview,
} from "./new-track-drop-resolver";
import { trackPreviewManager } from "./track-preview-manager";
import {
  getFileTypeFromDrag,
  handleTransitionDrop,
  handleEffectDrop,
} from "./timeline-drop-helpers";
import { clearDragData } from "@/components/shared/drag-data";

export function resolveDragTargetLane(
  pointer: { x: number; y: number },
  clip: Clip,
  tracks: any[],
  segmentHeights: Record<string, number>,
  timelineRef: React.RefObject<HTMLDivElement | null>,
  previewState: any,
  pixelsPerMs: number,
  newStart: number,
): { moveLane: string | undefined; isPreview: boolean } {
  let detectedTrackId: string | null = null;
  for (const el of document.querySelectorAll("[data-track-id]")) {
    const rect = el.getBoundingClientRect();
    if (pointer.y >= rect.top && pointer.y <= rect.bottom) {
      detectedTrackId = (el as HTMLElement).dataset.trackId ?? null;
      break;
    }
  }

  const clipGroup = deriveFileTypeGroup(clip.type);
  const topVideoTopY = getTopVideoLaneTopY(tracks, segmentHeights);
  const relativeY = timelineRef.current
    ? pointer.y -
      timelineRef.current.getBoundingClientRect().top +
      timelineRef.current.scrollTop
    : null;
  const shouldPreviewInternal = shouldActivateNewTrackPreview({
    fileOrClipGroup: clipGroup,
    hitTrackId: detectedTrackId,
    relativeY,
    topVideoTopY,
    hasVideoTracks: hasVideoTracks(tracks),
  });
  // The virtual lane is rendered by `NewTrackPreviewLane`, which carries
  // `data-preview-track` rather than `data-track-id`; without this rect check
  // a drop on the lane the drag itself summoned was never recognised.
  const previewLaneEl = document.querySelector("[data-preview-track]") as HTMLElement | null;
  const previewLaneRect = previewLaneEl?.getBoundingClientRect();
  const isOverVirtualLane =
    detectedTrackId === PREVIEW_TRACK_ID ||
    (!!previewLaneRect && pointer.y >= previewLaneRect.top && pointer.y <= previewLaneRect.bottom);

  if (shouldPreviewInternal && !isOverVirtualLane) {
    if (!previewState.active) {
      trackPreviewManager.show(computeNewVideoTrackIdentity(tracks), "internal");
    }
  } else if (
    previewState.active &&
    !isOverVirtualLane &&
    !shouldPreviewInternal &&
    detectedTrackId !== null
  ) {
    trackPreviewManager.collapse();
  }

  const previewActiveNow =
    previewState.active || shouldPreviewInternal || isOverVirtualLane;
  if (previewActiveNow) {
    trackPreviewManager.updatePayload({
      name: clip.name || clip.type,
      type: clip.type,
      durationMs: clip.display.to - clip.display.from,
      timeMs: newStart,
      widthPx: (clip.display.to - clip.display.from) * pixelsPerMs,
      x: msToPx(newStart, pixelsPerMs),
    });
  }

  let moveLane: string | undefined;
  if (
    !previewActiveNow &&
    detectedTrackId &&
    detectedTrackId !== clip.trackId &&
    detectedTrackId !== PREVIEW_TRACK_ID
  ) {
    const targetTrack = engineStore.getState().tracks[detectedTrackId];
    if (targetTrack && validateClipMoveToTrack(clip.type, getTrackGroup(targetTrack))) {
      moveLane = detectedTrackId;
    }
  }

  return { moveLane, isPreview: previewActiveNow };
}

export function moveLinkedClips(
  state: any,
  clip: Clip,
  dragClipId: string,
  newStart: number,
  dispatch: (cmd: any) => void,
) {
  if (clip.linkGroupId) {
    const linkedIds = getLinkedClipIds(state, dragClipId);
    const delta = newStart - clip.display.from;
    for (const linkedId of linkedIds) {
      if (linkedId !== dragClipId && state.clips[linkedId]) {
        dispatch(moveClip(linkedId, Math.max(0, state.clips[linkedId].display.from + delta)));
      }
    }
  }
}

export function handleSpecialDrop(
  e: React.DragEvent,
  dragData: Record<string, any>,
  pixelsPerMs: number,
  hoveredTrackId: string | null,
  dispatch: (cmd: any) => void,
  setDropError: (err: string | null) => void,
): boolean {
  const fileType = getFileTypeFromDrag(dragData);
  if (fileType === "transition") {
    handleTransitionDrop({
      e,
      dragData,
      pixelsPerMs,
      allClips: Object.values(engineStore.getState().clips) as Clip[],
      dispatch,
      setDragOverTime: () => {},
      clearDragData,
    });
    return true;
  }
  if (fileType === "audio-effect" || fileType === "video-effect") {
    handleEffectDrop({
      e,
      dragData,
      fileType,
      pixelsPerMs,
      hoveredTrackId,
      stateClips: engineStore.getState().clips,
      selectionIds: (engineStore.getState().ui?.selection as string[]) ?? [],
      dispatch,
      setDropError,
      setDragOverTime: () => {},
      clearDragData,
    });
    return true;
  }
  return false;
}
