/**
 * timeline-media-drop.ts
 *
 * Prepares upload records, track target resolution, and drop position for media placement.
 */

import React from "react";
import {
  engineStore,
  createTrack,
  nanoid,
  getTrackGroup,
} from "../engine/engine-core";
import { addTrack } from "../engine/commands";
import { preferredMediaSrc } from "../bridge/native-asset-url";
import { pxToMs } from "../engine/time-scale";
import { snapTimeMs } from "../engine/snap-time";
import { validateFileTypeForTrack, type UploadedFile } from "@/store/upload-store";
import {
  PREVIEW_TRACK_ID,
  computeNewVideoTrackIdentity,
  computeNewAudioTrackIdentity,
  deriveFileTypeGroup,
  isVideoGroupFileType,
  hasVideoTracks,
  hasAudioTracks,
} from "./new-track-drop-resolver";
import { trackPreviewManager } from "./track-preview-manager";
import {
  getTrackGroupForFileType,
  resolveLiveTrackInfo,
  resolveTimelineContent,
} from "./timeline-drop-helpers";
import { resolveDropDestination } from "./new-track-drop-resolver";

interface PrepareMediaDropParams {
  e: React.DragEvent;
  dragData: Record<string, any>;
  tracks: any[];
  displayTracks: any[];
  segmentHeights: Record<string, number>;
  pixelsPerMs: number;
  previewState: any;
  timelineContentRef: React.RefObject<HTMLDivElement | null>;
  dispatch: (cmd: any) => void;
  setDropError: (err: string | null) => void;
  snapEnabled?: boolean;
}

export function prepareMediaDrop({
  e,
  dragData,
  tracks,
  displayTracks,
  segmentHeights,
  pixelsPerMs,
  previewState,
  timelineContentRef,
  dispatch,
  setDropError,
  snapEnabled = true,
}: PrepareMediaDropParams): {
  mockUpload: UploadedFile | null;
  effectiveTargetTrackId: string | null;
  sourceRange: { sourceInMs: number; sourceOutMs: number };
  dropTimeMs?: number;
  createdPreviewTrackId: string | null;
  streamKind?: "video" | "audio";
} {
  // Source Monitor stream-restricted drags (Phase 3): an audio-only drag
  // resolves as audio everywhere downstream (lane group, validation,
  // placement route); video-only keeps the video lane but skips the
  // audio-companion extraction at placement time.
  const streamKind: "video" | "audio" | undefined =
    dragData.streamKind === "video" || dragData.streamKind === "audio"
      ? dragData.streamKind
      : undefined;
  const fileType =
    streamKind === "audio" ? "audio" : dragData.type || dragData.fileType || "video";
  const durationSec = (Number(dragData.duration) || 5);
  const sourceRange = {
    sourceInMs: Number(dragData.sourceInMs) || 0,
    sourceOutMs: Number(dragData.sourceOutMs) || durationSec * 1000,
  };

  const timelineElement = e.currentTarget as HTMLElement;
  // PRA-05 D2: the drop destination comes from the SAME authoritative
  // resolver as hover preview (resolveDropDestination over real tracks
  // only). The preview strip is an overlay and never participates: element
  // hit-testing supplies the real-lane hit, geometry supplies only the
  // external new-track bands. Drop X/time below is unchanged.
  const scrollContainer = (
    timelineElement.matches?.("[data-timeline]")
      ? timelineElement
      : timelineElement.querySelector("[data-timeline]")
  ) as HTMLElement | null;
  const rectEl = scrollContainer ?? timelineElement;
  const scRect =
    typeof rectEl?.getBoundingClientRect === "function"
      ? rectEl.getBoundingClientRect()
      : null;
  const relativeY = scRect
    ? e.clientY - scRect.top + (scrollContainer?.scrollTop ?? 0)
    : null;
  // Same hit source hover preview uses (element hit-test, then geometry
  // fallback) so element and geometry results cannot diverge (§4.4) —
  // e.g. drops landing on a clip element still resolve to its lane.
  const elementHitId =
    resolveLiveTrackInfo(
      e.clientY,
      e.target,
      timelineElement,
      engineStore.getState().tracks,
      displayTracks,
      segmentHeights,
    )?.trackId ?? null;
  const realTracks = Object.values(engineStore.getState().tracks).filter(
    (t: any) => t.id !== PREVIEW_TRACK_ID,
  );
  const destination = resolveDropDestination({
    fileGroup: deriveFileTypeGroup(fileType),
    hitTrackId: elementHitId,
    relativeY,
    tracks: realTracks as any,
    segmentHeights,
  });
  let effectiveTargetTrackId: string | null =
    destination.kind === "lane"
      ? destination.trackId
      : destination.kind === "new-track"
        ? PREVIEW_TRACK_ID
        : null;
  let effectiveTargetTrackGroup =
    destination.kind === "lane"
      ? destination.trackGroup
      : destination.kind === "new-track"
        ? destination.group
        : getTrackGroupForFileType(fileType);
  const isPreviewDrop = effectiveTargetTrackId === PREVIEW_TRACK_ID;
  let createdPreviewTrackId: string | null = null;

  if (!isPreviewDrop && previewState.active) trackPreviewManager.collapse();
  if (isPreviewDrop) {
    if (isVideoGroupFileType(fileType) && hasVideoTracks(tracks)) {
      const newTrack = createTrack("video", computeNewVideoTrackIdentity(tracks));
      dispatch(addTrack(newTrack));
      createdPreviewTrackId = newTrack.id;
      trackPreviewManager.commit();
      effectiveTargetTrackId = newTrack.id;
      effectiveTargetTrackGroup = "video";
    } else if (deriveFileTypeGroup(fileType) === "audio" && hasAudioTracks(tracks)) {
      const newTrack = createTrack("audio", computeNewAudioTrackIdentity(tracks));
      dispatch(addTrack(newTrack));
      createdPreviewTrackId = newTrack.id;
      trackPreviewManager.commit();
      effectiveTargetTrackId = newTrack.id;
      effectiveTargetTrackGroup = "audio";
    } else {
      trackPreviewManager.collapse();
      effectiveTargetTrackId = null;
    }
  }

  let targetTrackGroup = effectiveTargetTrackGroup;
  if (effectiveTargetTrackId && effectiveTargetTrackId !== PREVIEW_TRACK_ID) {
    const freshTrack = (engineStore.getState().tracks as Record<string, any>)[
      effectiveTargetTrackId
    ];
    if (freshTrack) targetTrackGroup = getTrackGroup(freshTrack);
  }

  const validation = validateFileTypeForTrack(fileType, targetTrackGroup);
  if (!validation.valid) {
    if (previewState.active || previewState.collapsing) trackPreviewManager.collapse();
    setDropError(validation.error);
    return {
      mockUpload: null,
      effectiveTargetTrackId: null,
      sourceRange,
      createdPreviewTrackId,
      streamKind,
    };
  }

  const matteColor = dragData.color ?? dragData.details?.color;
  if (fileType === "colormatte" &&
      (typeof matteColor !== "string" || !/^#[0-9a-fA-F]{6}(?:[0-9a-fA-F]{2})?$/.test(matteColor))) {
    setDropError("Color Matte needs a valid #RRGGBB or #RRGGBBAA color.");
    return {
      mockUpload: null,
      effectiveTargetTrackId: null,
      sourceRange,
      createdPreviewTrackId,
    };
  }

  const nativeSrc =
    preferredMediaSrc({
      nativePath: dragData.nativePath ?? dragData.details?.nativePath ?? null,
      objectUrl: dragData.src || dragData.details?.src || "",
    }) ||
    dragData.src ||
    "";

  const mockUpload: UploadedFile = {
    id: dragData.id || dragData.name || nanoid(),
    fileName: dragData.name || "Media",
    filePath: (dragData.nativePath ?? dragData.src) || "",
    fileSize: 0,
    contentType: fileType,
    objectUrl: nativeSrc,
    nativePath: dragData.nativePath ?? dragData.details?.nativePath ?? undefined,
    status: "completed",
    progress: 100,
    createdAt: Date.now(),
    duration: durationSec,
    width: dragData.width || 1920,
    height: dragData.height || 1080,
    fps: dragData.fps || 30,
    type: fileType as any,
    ...(fileType === "colormatte" ? { color: matteColor } : {}),
  };

  const dropRect = resolveTimelineContent(timelineElement, timelineContentRef).getBoundingClientRect();
  const dropX = e.clientX - dropRect.left;
  let dropTimeMs = dropX > 0 ? pxToMs(dropX, pixelsPerMs) : undefined;
  if (dragData && dropTimeMs !== undefined && snapEnabled) {
    dropTimeMs = snapTimeMs(dropTimeMs, pixelsPerMs, engineStore.getState());
  }

  return {
    mockUpload,
    effectiveTargetTrackId,
    sourceRange,
    dropTimeMs,
    createdPreviewTrackId,
    streamKind,
  };
}
