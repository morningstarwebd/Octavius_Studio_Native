/**
 * silence-apply.ts — Timeline edit orchestration for Auto Cut Silence
 *
 * Takes the analysis result + user preview state and applies edits
 * to the timeline using existing engine commands.
 *
 * Strategy: Build-new-clips approach
 * 1. Compute all "keep" regions from the cut plan
 * 2. Delete the original clip AND any linked companion clips
 * 3. Create new clips for each keep region for all affected clips
 * 4. Ripple-shift later clips left
 *
 * This avoids the ID tracking problem where SPLIT_CLIP deletes the
 * original clip and creates new ones with different IDs.
 *
 * The entire operation is wrapped in beginBatch/endBatch for single-undo.
 */

import type { CutPlan } from "./silence-types";
import { nanoid, type EditorCommand, type Clip, engineStore } from "./engine-core";

interface ClipSlice {
  id: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  trackId: string;
  name: string;
  type: string;
  details: Record<string, unknown>;
  transform?: Record<string, unknown>;
  appliedEffects?: unknown[];
  effectIds?: string[];
  keyframeIds?: string[];
  linkGroupId?: string;
}

interface LinkedClip extends ClipSlice {
  linkGroupId: string;
}

/**
 * Apply auto-cut silence to a clip by building new clips from keep regions.
 *
 * Also handles linked companion clips (e.g., video+audio pairs): when cutting
 * a video clip, the linked audio clip is cut with the same plan, and vice versa.
 *
 * The caller must wrap this in beginBatch/endBatch.
 */
export function applyAutoCutSilence(
  clip: ClipSlice,
  cutPlan: CutPlan,
  engineStore: {
    getState: () => any;
    beginBatch: () => void;
    endBatch: (description?: string) => void;
    dispatch: (command: any, opts?: { skipHistory?: boolean }) => void;
  },
): void {
  // ── Find linked companion clips ──────────────────────────────────────
  const stateBefore = engineStore.getState() as {
    clips: Record<string, ClipSlice & { linkGroupId?: string }>;
  };

  const linkedClips: LinkedClip[] = [];
  if (clip.linkGroupId) {
    for (const c of Object.values(stateBefore.clips)) {
      if (
        c.id !== clip.id &&
        c.linkGroupId === clip.linkGroupId &&
        c.trackId !== clip.trackId
      ) {
        linkedClips.push(c as LinkedClip);
      }
    }
  }

  // All clips to cut: primary + linked companions
  const allClipsToCut: ClipSlice[] = [clip, ...linkedClips];

  // ── Compute keep regions for primary clip ────────────────────────────
  const timeOffset = clip.display.from - clip.trim.from;
  const keepRegions = cutPlan.regions
    .filter((r) => r.action === "keep" || r.excluded)
    .map((r) => ({
      startMs: Math.max(r.startMs + timeOffset, clip.display.from),
      endMs: Math.min(r.endMs + timeOffset, clip.display.to),
    }))
    .filter((r) => r.endMs > r.startMs)
    .sort((a, b) => a.startMs - b.startMs);

  // If nothing to keep, delete all clips
  if (keepRegions.length === 0) {
    const idsToDelete = allClipsToCut.map((c) => c.id);
    engineStore.dispatch({
      type: "DELETE_CLIP",
      payload: { clipIds: idsToDelete },
    });
    return;
  }

  // ── Get later clips on ALL affected tracks (for ripple shift) ────────
  const affectedTrackIds = new Set(allClipsToCut.map((c) => c.trackId));
  const clipIdsToCut = new Set(allClipsToCut.map((c) => c.id));

  const laterClips = Object.values(stateBefore.clips)
    .filter(
      (c) =>
        affectedTrackIds.has(c.trackId) &&
        !clipIdsToCut.has(c.id) &&
        c.display.from >= clip.display.to,
    )
    .sort((a, b) => a.display.from - b.display.from);

  // ── Delete all original clips ────────────────────────────────────────
  const idsToDelete = allClipsToCut.map((c) => c.id);
  engineStore.dispatch({
    type: "DELETE_CLIP",
    payload: { clipIds: idsToDelete },
  });

  // ── Create new clips for each keep region, for each affected clip ────
  let timelineCursor = clip.display.from;
  const allNewClipIds: string[] = [];

  for (const keep of keepRegions) {
    const keepDuration = keep.endMs - keep.startMs;

    for (const cutClip of allClipsToCut) {
      // Compute the trim offset for this linked clip
      // Linked clips share the same timeline position but may have different trim ranges
      const linkedTimeOffset = cutClip.display.from - cutClip.trim.from;
      const linkedStartMs = keep.startMs;
      const linkedEndMs = keep.endMs;

      const newClipId = nanoid();
      const newClip: Clip = {
        id: newClipId,
        type: cutClip.type as Clip["type"],
        trackId: cutClip.trackId,
        name: cutClip.name,
        display: {
          from: timelineCursor,
          to: timelineCursor + keepDuration,
        },
        trim: {
          from: cutClip.trim.from + (linkedStartMs - cutClip.display.from),
          to: cutClip.trim.from + (linkedEndMs - cutClip.display.from),
        },
        transform: (cutClip.transform ?? { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5 }) as unknown as Clip["transform"],
        details: cutClip.details,
        appliedEffects: (cutClip.appliedEffects ?? []) as Clip["appliedEffects"],
        effectIds: (cutClip.effectIds ?? []) as Clip["effectIds"],
        keyframeIds: (cutClip.keyframeIds ?? []) as Clip["keyframeIds"],
      };

      engineStore.dispatch({
        type: "ADD_CLIP",
        payload: { clip: newClip, trackId: cutClip.trackId },
      });

      allNewClipIds.push(newClipId);
    }

    timelineCursor += keepDuration;
  }

  // ── Re-link the new clip groups ──────────────────────────────────────
  if (linkedClips.length > 0 && clip.linkGroupId) {
    // Group new clips by their position (every N clips where N = number of linked groups)
    const clipsPerGroup = allClipsToCut.length;
    for (let i = 0; i < allNewClipIds.length; i += clipsPerGroup) {
      const group = allNewClipIds.slice(i, i + clipsPerGroup);
      engineStore.dispatch({
        type: "LINK_CLIPS",
        payload: { clipIds: group },
      });
    }
  }

  // ── Ripple-shift all later clips ─────────────────────────────────────
  const originalDuration = clip.display.to - clip.display.from;
  const keptDuration = keepRegions.reduce(
    (sum, r) => sum + (r.endMs - r.startMs),
    0,
  );
  const totalRemoved = originalDuration - keptDuration;

  if (totalRemoved > 0) {
    for (const lc of laterClips) {
      engineStore.dispatch({
        type: "MOVE_CLIP",
        payload: {
          clipId: lc.id,
          newStart: lc.display.from - totalRemoved,
        },
      });
    }
  }
}

/**
 * Format milliseconds to MM:SS.ms display string.
 */
export function formatTime(ms: number): string {
  const totalSec = ms / 1000;
  const min = Math.floor(totalSec / 60);
  const sec = Math.floor(totalSec % 60);
  const millis = Math.floor((totalSec % 1) * 100);
  return `${min}:${sec.toString().padStart(2, "0")}.${millis.toString().padStart(2, "0")}`;
}
