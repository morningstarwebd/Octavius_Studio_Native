/**
 * Drop-target resolver for the Premiere-style "new track above top video track" UX.
 *
 * Pure functions only — no React, no store reads. The timeline injects `tracks` and
 * `segmentHeights` it already owns; this module answers "what zone is the pointer in
 * and what should the preview/commit target be?"
 *
 * Invariants:
 *  - The placeholder appears ONLY as a presentation-layer virtual track
 *    (`PREVIEW_TRACK_ID`). It is never written to engine state during hover.
 *  - Activation requires: (a) dragged file/clip maps to the `video` group,
 *    (b) at least one video track exists, and (c) the hit-test over the timeline's
 *    display geometry returned NO real track under the pointer and the pointer is
 *    strictly above the top video lane's top edge — i.e. the existing
 *    real-track hit wins. This keeps text/subtitle lanes from being hijacked.
 *  - Precedence: real track under pointer → new-track zone → fallback.
 */

import { getTrackGroup } from "../engine/engine-core";

export const PREVIEW_TRACK_ID = "__preview_new_video_track__";
export const GROUP_SEPARATOR_HEIGHT = 4;

const VIDEO_GROUP = "video";

export type MinimalTrack = {
  id: string;
  type: string;
  group?: string;
  name: string;
  order: number;
};

function getGroup(t: MinimalTrack): string {
  return getTrackGroup(t);
}

const FILE_GROUP_RE = /^(subtitle|text|video|audio)$/;

export function deriveFileTypeGroup(fileType: string | null | undefined): string | null {
  if (!fileType) return null;
  const ft = fileType.toLowerCase();
  if (ft === "video" || ft === "image" || ft === "adjustment" || ft === "colormatte") return VIDEO_GROUP;
  if (ft === "audio") return "audio";
  if (ft === "text") return "text";
  if (ft === "caption" || ft === "subtitle") return "subtitle";
  if (FILE_GROUP_RE.test(ft)) return ft;
  return null;
}

export function isVideoGroupFileType(fileType: string | null | undefined): boolean {
  return deriveFileTypeGroup(fileType) === VIDEO_GROUP;
}

export function hasVideoTracks(tracks: MinimalTrack[]): boolean {
  return tracks.some((t) => getGroup(t) === VIDEO_GROUP);
}

export function hasAudioTracks(tracks: MinimalTrack[]): boolean {
  return tracks.some((t) => getGroup(t) === "audio");
}

/**
 * Y (content-relative) of the BOTTOM edge of the audio stack — the zone where
 * an audio payload can land to commit a new audio track below A{n}.
 * Returns null when there are no audio tracks yet.
 */
export function getBottomAudioLaneBottomY(
  tracks: MinimalTrack[],
  segmentHeights: Record<string, number>,
): number | null {
  const groupOrder = ["subtitle", "text", "video", "audio"] as const;
  const groups: Record<string, MinimalTrack[]> = { subtitle: [], text: [], video: [], audio: [] };
  for (const t of tracks) {
    const g = getGroup(t) as keyof typeof groups;
    if (groups[g]) groups[g].push(t);
  }
  if (!groups.audio.length) return null;
  let y = 0;
  for (const group of groupOrder) {
    const gTracks = groups[group];
    const th = segmentHeights[group] ?? 36;
    if (gTracks.length > 0 && y > 0) y += GROUP_SEPARATOR_HEIGHT;
    y += gTracks.length * th;
  }
  return y;
}

/**
 * New-track ghost for audio drops — audio grows DOWNWARD, so the ghost lives
 * below the bottom audio lane. Numbers it A{max+1} in audio-group order
 * (order = max audio order + 1).
 */
export function computeNewAudioTrackIdentity(
  tracks: MinimalTrack[],
): { name: string; order: number } {
  const audioTracks = tracks.filter((t) => getGroup(t) === "audio");
  let maxNum = 0;
  let maxOrder = -1;
  for (const t of audioTracks) {
    const m = t.name.match(/^A(\d+)$/i);
    if (m) maxNum = Math.max(maxNum, parseInt(m[1], 10));
    if (Number.isFinite(t.order)) maxOrder = Math.max(maxOrder, t.order);
  }
  return { name: `A${maxNum + 1}`, order: Math.max(maxOrder, 0) + 1 };
}

/**
 * Y (content-relative, 0 = top of lane stack) of the top edge of the topmost
 * video lane. Returns null when no video tracks exist.
 *
 * Mirrors `getTrackGroups` + cumulative layout walk in timeline.tsx: subtitle→text→video→audio,
 * video tracks reversed so the highest-order track renders topmost. The top edge is therefore
 * the group's origin Y before any video track renders.
 */
export function getTopVideoLaneTopY(
  tracks: MinimalTrack[],
  segmentHeights: Record<string, number>,
): number | null {
  const groupOrder = ["subtitle", "text", "video", "audio"] as const;
  const groups: Record<string, MinimalTrack[]> = { subtitle: [], text: [], video: [], audio: [] };
  for (const t of tracks) {
    const g = getGroup(t) as keyof typeof groups;
    if (groups[g]) groups[g].push(t);
  }
  let y = 0;
  for (const group of groupOrder) {
    const gTracks = groups[group];
    if (!gTracks.length) continue;
    if (group === VIDEO_GROUP) return y;
    const th = segmentHeights[group] ?? 36;
    if (y > 0) y += GROUP_SEPARATOR_HEIGHT;
    y += gTracks.length * th;
  }
  return null;
}

/**
 * Naming/order for the next video track (above the current topmost one).
 * Uses the highest-numbered existing name (V{n} → V{n+1}) and highest order + 1
 * so no renaming of existing tracks is required and ordering stays coherent with
 * `selectOrderedTracks` (ascending order, video lane reversal renders highest first).
 */
export function computeNewVideoTrackIdentity(
  tracks: MinimalTrack[],
): { name: string; order: number } {
  const videoTracks = tracks.filter((t) => getGroup(t) === VIDEO_GROUP);
  let maxNum = 0;
  let maxOrder = -1;
  for (const t of videoTracks) {
    const m = t.name.match(/^V(\d+)$/i);
    if (m) maxNum = Math.max(maxNum, parseInt(m[1], 10));
    if (Number.isFinite(t.order)) maxOrder = Math.max(maxOrder, t.order);
  }
  return { name: `V${maxNum + 1}`, order: maxOrder + 1 };
}

/**
 * Core precedence rule (kept pure so tests can enumerate every combination):
 *   1. Real track under pointer?     → no new-track preview (existing hit wins)
 *   2. Pointer above top video lane  → new-track preview (video-group drags only)
 *   3. Otherwise                      → fallback (ghost/fallback track selection)
 *
 * `hitTrackId` is the `detectTrackFromMousePosition`/hit-test result (or null when
 * the pointer is over whitespace). `relativeY` and `topVideoTopY` are content-relative.
 * Pass `relativeY = null` when the timeline element rect is unavailable.
 */
export function shouldActivateNewTrackPreview(params: {
  fileOrClipGroup: string | null;
  hitTrackId: string | null;
  relativeY: number | null;
  topVideoTopY: number | null;
  hasVideoTracks: boolean;
}): boolean {
  if (params.fileOrClipGroup !== VIDEO_GROUP) return false;
  if (!params.hasVideoTracks) return false;
  // Rule 1: a real lane owns the pointer — it wins, no new track.
  if (params.hitTrackId) return false;
  if (params.relativeY == null || params.topVideoTopY == null) return false;
  // Rule 2: the pointer is over whitespace (no lane claimed it). That covers
  // every "new track" gesture: above the stack, below the stack, and the
  // separator gap between groups.
  //
  // The old rule was `relativeY < topVideoTopY` — "strictly above the top video
  // lane" only. But `getTopVideoLaneTopY` returns 0 whenever video is the
  // topmost group (the common case: a project with only video tracks), so the
  // zone became `relativeY < 0` — geometrically unreachable inside the lane
  // stack. Auto-track-creation therefore silently never fired for exactly the
  // projects it was meant for, and the preview lane could never bootstrap
  // itself (its own appearance is what shifts the lanes down). Whitespace is
  // the reachable, user-meaningful signal.
  return true;
}

/**
 * Sibling rule for AUDIO drops — audio grows downward, so the ghost audio
 * track summons only in whitespace BELOW the audio stack (audios increase
 * downward in Premiere's stack).
 */
export function shouldActivateNewTrackPreviewAudio(params: {
  fileOrClipGroup: string | null;
  hitTrackId: string | null;
  relativeY: number | null;
  bottomAudioBottomY: number | null;
  hasAudioTracks: boolean;
}): boolean {
  if (params.fileOrClipGroup !== "audio") return false;
  if (params.hitTrackId) return false;
  if (!params.hasAudioTracks) return false;
  if (params.relativeY == null || params.bottomAudioBottomY == null) return false;
  return params.relativeY >= params.bottomAudioBottomY;
}

/** Half-width of the "push towards a new track" hug zone, centered on a stack
 *  boundary — dragging a clip within this sliver of the stack's edge is an
 *  explicit request to create the track. Elsewhere the app offers nothing. */
export const PUSH_ZONE_HALF_PX = 28;

/**
 * The "push towards a new track" zone — the ONLY place the new-track
 * affordance/ask appears during a drag:
 *   video — within `PUSH_ZONE_HALF_PX` of the top edge of the video stack
 *   audio — within `PUSH_ZONE_HALF_PX` of the bottom edge of the audio stack,
 *           or anywhere below it (the blank spill area)
 * Everything else: no creation option, no ask — even when hovering a real
 * lane (a drop there simply moves the clip into that lane).
 */
export function computePushZoneKind(params: {
  /** Group of the dragged item: "video" | "audio" (other groups get no zone). */
  group: string | null;
  /** Content-relative Y of the pointer (0 = top of the lane stack). */
  relativeY: number | null;
  tracks: MinimalTrack[];
  segmentHeights: Record<string, number>;
}): "video" | "audio" | null {
  if (params.relativeY == null) return null;
  const { group, relativeY } = params;
  if (group === "video") {
    const top = getTopVideoLaneTopY(params.tracks, params.segmentHeights);
    if (top == null) return null; // no video stack — nothing to push against
    return Math.abs(relativeY - top) <= PUSH_ZONE_HALF_PX ? "video" : null;
  }
  if (group === "audio") {
    const bottom = getBottomAudioLaneBottomY(params.tracks, params.segmentHeights);
    if (bottom == null) return null; // no audio stack — nothing to push against
    return relativeY >= bottom - PUSH_ZONE_HALF_PX ? "audio" : null;
  }
  return null;
}

export function makeVirtualPreviewTrack(
  identity: { name: string; order: number },
): MinimalTrack {
  return {
    id: PREVIEW_TRACK_ID,
    type: "video",
    group: VIDEO_GROUP,
    name: identity.name,
    order: identity.order,
  };
}
