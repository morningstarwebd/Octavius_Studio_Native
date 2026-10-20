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
 *
 * Every edit is expressed as an ENGINE COMMAND and dispatched through the
 * shared dispatch facade (`bridge/dispatch-facade.ts`). The retired version
 * called `engineStore.dispatch` directly, so the whole cut was TS-only: the
 * Rust store never saw it, the project revision never advanced, and the
 * native Program Monitor kept rendering the UNCUT timeline while the editor
 * showed the cut. A render-affecting edit that bypasses the facade is a
 * silent divergence, not a local optimisation.
 */

import type { CutPlan } from "./silence-types";
import { nanoid, type EditorCommand, type Clip } from "./engine-core";
import { dispatchEditorCommands } from "../bridge/dispatch-facade";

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
 * The edits are returned as an ORDERED command list so the caller can send
 * them through the dispatch facade as ONE batch (one undo entry on both
 * stacks, one native transaction). The caller must wrap the dispatch in
 * beginBatch/endBatch for the local history to be a single entry.
 */
export function planAutoCutSilence(
  clip: ClipSlice,
  cutPlan: CutPlan,
  state: { clips: Record<string, ClipSlice & { linkGroupId?: string }> },
): EditorCommand[] {
  const commands: EditorCommand[] = [];

  // ── Find linked companion clips ──────────────────────────────────────
  const stateBefore = state;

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
    commands.push({
      type: "DELETE_CLIP",
      payload: { clipIds: idsToDelete },
    } as unknown as EditorCommand);
    return commands;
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
  commands.push({
    type: "DELETE_CLIP",
    payload: { clipIds: idsToDelete },
  } as unknown as EditorCommand);

  // ── Create new clips for each keep region, for each affected clip ────
  let timelineCursor = clip.display.from;
  const allNewClipIds: string[] = [];

  for (const keep of keepRegions) {
    const keepDuration = keep.endMs - keep.startMs;

    for (const cutClip of allClipsToCut) {
      // Compute the trim offset for this linked clip
      // Linked clips share the same timeline position but may have different trim ranges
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

      commands.push({
        type: "ADD_CLIP",
        payload: { clip: newClip, trackId: cutClip.trackId },
      } as unknown as EditorCommand);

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
      commands.push({
        type: "LINK_CLIPS",
        payload: { clipIds: group },
      } as unknown as EditorCommand);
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
      commands.push({
        type: "MOVE_CLIP",
        payload: {
          clipId: lc.id,
          newStart: lc.display.from - totalRemoved,
        },
      } as unknown as EditorCommand);
    }
  }

  return commands;
}

/**
 * Apply auto-cut silence through the shared dispatch facade.
 *
 * The commands are sent as ONE ordered batch: the native reducer applies
 * them in order inside a single native transaction, so the cut is one undo
 * entry on both stacks and Rust ends up with exactly the timeline the editor
 * shows.
 */
export async function applyAutoCutSilence(
  clip: ClipSlice,
  cutPlan: CutPlan,
  store: { getState: () => any },
): Promise<boolean | null> {
  const commands = planAutoCutSilence(clip, cutPlan, store.getState());
  if (commands.length === 0) return null;
  return dispatchEditorCommands(commands);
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
