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
  createTrack,
  validateClipMoveToTrack,
  type Clip,
} from "../engine/engine-core";
import { moveClip, addTrack, updateTrack } from "../engine/commands";
import { msToPx } from "../engine/time-scale";
import {
  PREVIEW_TRACK_ID,
  computeNewVideoTrackIdentity,
  computeNewAudioTrackIdentity,
  deriveFileTypeGroup,
  resolveDropDestination,
  type DropDestination,
} from "./new-track-drop-resolver";
import { trackPreviewManager } from "./track-preview-manager";
import {
  getFileTypeFromDrag,
  handleTransitionDrop,
  handleEffectDrop,
  detectTrackFromMousePosition,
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
  displayTracks?: any[],
): { moveLane: string | undefined; isPreview: boolean; destination: DropDestination } {
  // Walk the (already laid out) display track geometry arithmetically.
  // displayTracks are REAL tracks only (PRA-05): the preview strip is an
  // overlay and never participates in destination geometry.
  const timelineElement = timelineRef.current;
  const hit = timelineElement
    ? detectTrackFromMousePosition(pointer.y, timelineElement, displayTracks ?? tracks, segmentHeights)
    : null;
  const detectedTrackId: string | null = hit?.trackId ?? null;

  const clipGroup = deriveFileTypeGroup(clip.type);
  // PRA-05 D2: internal drags resolve through the SAME authoritative
  // destination contract as media drops (real lane hit wins; only the
  // strictly external band beyond a stack edge requests a new track).
  const rect = timelineElement?.getBoundingClientRect();
  const relativeY = rect ? pointer.y - rect.top + (timelineElement?.scrollTop ?? 0) : null;
  const destination = resolveDropDestination({
    fileGroup: clipGroup,
    hitTrackId: detectedTrackId,
    relativeY,
    tracks,
    segmentHeights,
  });
  const isOverVirtualLane = destination.kind === "new-track";

  // Track creation arms ONLY while the pointer is over the new-track
  // affordance lane itself. Real lanes, clips on them and arbitrary
  // whitespace never arm it — dropping there moves the clip; it never
  // creates a track.
  if (isOverVirtualLane && clipGroup === "video") {
    if (!previewState.active) {
      trackPreviewManager.show(computeNewVideoTrackIdentity(tracks), "internal", "video");
    }
  } else if (isOverVirtualLane && clipGroup === "audio") {
    if (!previewState.active) {
      trackPreviewManager.show(computeNewAudioTrackIdentity(tracks), "internal", "audio");
    }
  } else if (previewState.active && !isOverVirtualLane) {
    trackPreviewManager.collapse();
  }

  const previewActiveNow = isOverVirtualLane || previewState.active;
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

  return { moveLane, isPreview: previewActiveNow, destination };
}

/**
 * Resolve (creating on demand) the lane paired with `targetLaneId` suitable
 * for a companion clip of `linkedGroup`. Pairing is symmetric — either side
 * may hold the pointer. When a lane has no companion (e.g. a video track
 * created without its audio lane), the companion is created on first need
 * and the two lanes point at each other, so Premiere-style linked AV slots
 * follow each other both up (split) and back (return) regardless of how the
 * lanes were born.
 */
function resolveLinkedPairLane(
  state: any,
  targetLaneId: string,
  linkedGroup: "video" | "audio",
  dispatch: (cmd: any) => void,
  record?: Array<import("../engine/engine-core").EditorCommand>,
): string | undefined {
  const target = state.tracks[targetLaneId];
  if (!target) return undefined;
  // 1. Direct pairing on the target.
  const direct = target.pairedTrackId ? state.tracks[target.pairedTrackId] : null;
  if (direct && getTrackGroup(direct) === linkedGroup) return direct.id;
  // 2. Reverse pairing — any lane of the needed group pointing at targetLaneId.
  for (const t of Object.values(state.tracks) as any[]) {
    if (t && t.pairedTrackId === targetLaneId && getTrackGroup(t) === linkedGroup) {
      return t.id;
    }
  }
  // 3. No companion exists — create it, wire both lanes, apply locally AND
  // record for the native mirror batch (engineStore.dispatch does not mirror).
  const allTracks = Object.values(state.tracks) as any[];
  const identity =
    linkedGroup === "audio"
      ? computeNewAudioTrackIdentity(allTracks)
      : computeNewVideoTrackIdentity(allTracks);
  const companion = createTrack(linkedGroup, { name: identity.name, order: identity.order });
  const cmds: Array<import("../engine/engine-core").EditorCommand> = [
    addTrack(companion),
    updateTrack(targetLaneId, { pairedTrackId: companion.id }),
    updateTrack(companion.id as string, { pairedTrackId: targetLaneId }),
  ];
  for (const cmd of cmds) {
    dispatch(cmd);
    record?.push(cmd);
  }
  return companion.id;
}

export function moveLinkedClips(
  state: any,
  clip: Clip,
  dragClipId: string,
  newStart: number,
  dispatch: (cmd: any) => void,
  newLane?: string,
  record?: Array<import("../engine/engine-core").EditorCommand>,
) {
  if (clip.linkGroupId) {
    const linkedIds = getLinkedClipIds(state, dragClipId);
    const delta = newStart - clip.display.from;
    const draggedGroup = deriveFileTypeGroup(clip.type);
    const targetGroup = newLane && state.tracks[newLane] ? getTrackGroup(state.tracks[newLane]) : null;
    for (const linkedId of linkedIds) {
      if (linkedId === dragClipId) continue;
      const linked = state.clips[linkedId];
      if (!linked) continue;
      let lane: string | undefined;
      // Linked companions follow the dragged clip INTO the paired lane, but
      // only when the gesture crosses groups (video↔audio) — text/title pairs
      // and same-group companions stay on their own lanes (time delta only).
      const linkedGroup = deriveFileTypeGroup(linked.type);
      if (
        newLane &&
        ((draggedGroup === "video" && linkedGroup === "audio" && targetGroup === "video") ||
          (draggedGroup === "audio" && linkedGroup === "video" && targetGroup === "audio"))
      ) {
        lane = resolveLinkedPairLane(state, newLane, linkedGroup as "video" | "audio", dispatch, record);
      }
      dispatch(moveClip(linkedId, Math.max(0, linked.display.from + delta), lane));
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
