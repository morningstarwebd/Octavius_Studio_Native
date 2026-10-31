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
    if (!previewState.active && !previewState.collapsing) return tracks;
    const virtualLane = {
      id: PREVIEW_TRACK_ID,
      type: "video",
      group: "video",
      name: previewState.identity?.name ?? "V?",
      locked: false,
    };
    const out: any[] = [];
    let inserted = false;
    for (const t of tracks) {
      if (!inserted && getTrackGroup(t) === "video") {
        out.push(virtualLane);
        inserted = true;
      }
      out.push(t);
    }
    if (!inserted) out.unshift(virtualLane);
    return out;
  }, [tracks, previewState.active, previewState.collapsing, previewState.identity]);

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
