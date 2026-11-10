/**
 * timeline-geometry-hook.ts
 *
 * Computes timeline dimensions, track positioning coordinates, and O(1) lookup maps.
 */

import { useMemo } from "react";
import { getTrackGroup, type Clip } from "../engine/engine-core";
import { PREVIEW_TRACK_ID } from "./new-track-drop-resolver";
import { getTrackGroups, GROUP_SEPARATOR_HEIGHT } from "./timeline-drop-helpers";

interface UseTimelineGeometryParams {
  tracks: any[];
  clips: Clip[];
  segmentHeights: Record<string, number>;
  getTrackHeight: (group: string) => number;
  previewState: any;
  naturalEndMs: number;
  sequenceDuration: number;
  pixelsPerMs: number;
}

export function useTimelineGeometry({
  tracks,
  clips,
  segmentHeights,
  getTrackHeight,
  previewState,
  naturalEndMs,
  sequenceDuration,
  pixelsPerMs,
}: UseTimelineGeometryParams) {
  const displayTracks = useMemo(() => {
    const wants = previewState.active || previewState.collapsing || previewState.affordance != null;
    if (!wants) return tracks;
    // Premiere placement:
    //   video ghost → on top of the video stack (ascending order; lanes render reversed)
    //   audio ghost → BELOW the audio stack (audio grows downward)
    // Lanes render in `getTrackGroups` order, which reverses non-audio groups
    // (visual tracks grow upward). Video: splice after the last video lane
    // (reversed walk then paints it on top). Audio: splice after the last
    // audio lane (unreversed walk then paints it below).
    const kind: "video" | "audio" = (previewState.trackGroup ?? "video") as "video" | "audio";
    const virtualLane: any = {
      id: PREVIEW_TRACK_ID,
      type: kind,
      group: kind,
      name: previewState.identity?.name ?? (kind === "audio" ? "A?" : "V?"),
      locked: false,
    };
    const out = [...tracks];
    const anchorGroup = kind === "audio" ? "audio" : "video";
    let lastAnchorIdx = -1;
    for (let i = 0; i < out.length; i++) {
      if (getTrackGroup(out[i]) === anchorGroup) lastAnchorIdx = i;
    }
    if (lastAnchorIdx >= 0) {
      out.splice(lastAnchorIdx + 1, 0, virtualLane);
    } else if (kind === "audio") {
      // No audio lanes yet — append the audio ghost below the video/text/
      // subtitle stack, right where audio would render.
      let lastVideoIdx = -1;
      for (let i = 0; i < out.length; i++) {
        if (getTrackGroup(out[i]) === "video") lastVideoIdx = i;
      }
      out.splice(lastVideoIdx >= 0 ? lastVideoIdx + 1 : out.length, 0, virtualLane);
    } else {
      out.unshift(virtualLane);
    }
    return out;
  }, [tracks, previewState.active, previewState.collapsing, previewState.affordance, previewState.identity, previewState.trackGroup]);

  const timelineInnerHeight = useMemo(() => {
    let total = 0;
    let groups = 0;
    for (const { group, tracks: gt } of getTrackGroups(displayTracks)) {
      // Mirrors the layout walk that produces `trackPositions`: every group
      // after the first is preceded by a separator row, so leaving it out
      // shortened the canvas and left the last lane's clips unclickable in
      // the overflow area.
      if (groups > 0) total += GROUP_SEPARATOR_HEIGHT;
      total += (segmentHeights[group] ?? 36) * gt.length;
      groups += 1;
    }
    return Math.max(total, 200);
  }, [displayTracks, segmentHeights]);

  const trackPositions = useMemo(() => {
    const pos = new Map<string, number>();
    let y = 0;
    for (const { group, tracks: groupTracks } of getTrackGroups(displayTracks)) {
      if (pos.size > 0) y += GROUP_SEPARATOR_HEIGHT;
      for (const track of groupTracks) {
        pos.set(track.id, y);
        y += getTrackHeight(group);
      }
    }
    return pos;
  }, [displayTracks, segmentHeights, getTrackHeight]);

  const trackInfoById = useMemo(() => {
    const map = new Map<string, { group: string; height: number; locked: boolean }>();
    for (const track of tracks) {
      const group = getTrackGroup(track);
      map.set(track.id, { group, height: getTrackHeight(group), locked: track.locked || false });
    }
    return map;
  }, [tracks, getTrackHeight]);

  const clipById = useMemo(() => {
    const map = new Map<string, Clip>();
    for (const clip of clips) map.set(clip.id, clip);
    return map;
  }, [clips]);

  const maxTime = useMemo(
    () =>
      Math.max(
        naturalEndMs > 0 ? naturalEndMs : sequenceDuration > 0 ? sequenceDuration : 10000,
        10000,
      ),
    [naturalEndMs, sequenceDuration],
  );
  const timelineWidth = Math.max(maxTime * pixelsPerMs, 1000);

  return {
    displayTracks,
    timelineInnerHeight,
    trackPositions,
    trackInfoById,
    clipById,
    maxTime,
    timelineWidth,
  };
}
