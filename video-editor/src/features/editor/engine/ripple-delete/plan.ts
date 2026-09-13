/**
 * ripple-delete/plan.ts — pure planner
 *
 * No side effects. No React. No dispatch.
 * Preview and execution consume the same plan.
 */

import type { Clip, Project, Transition } from "../engine-core";

function nanoid(): string {
  if (typeof crypto !== "undefined" && (crypto as unknown as { randomUUID?: () => string }).randomUUID) {
    return (crypto as unknown as { randomUUID: () => string }).randomUUID!().replace(/-/g, "").slice(0, 21);
  }
  return `id_${Date.now()}_${Math.random().toString(36).slice(2, 9)}`;
}
import { normalizeIntervals, totalRemovedDuration, displacementAt, getRetainedSegments, type Interval, type NormalizedInterval } from "./intervals";
import { resolveScope, type RippleScope, type ScopeResolution } from "./scope";
import { computeMarkerDeltas, computePlayheadTo } from "./ui-state";
import { planTransitions } from "./transitions";

export type RippleDeleteOperation = {
  regions: Interval[];
  scope: RippleScope;
  preserveLinkedSync?: boolean;
};

export type RippleBlock = {
  type: "protected-track" | "protected-clip";
  trackId?: string;
  clipId?: string;
  message: string;
};

export type RippleWarning = {
  type: string;
  message: string;
};

export type RipplePlan = {
  regions: NormalizedInterval[];
  scope: ScopeResolution;
  // Clip mutations
  deletes: string[]; // ids to delete (fully contained)
  // For clips that are trimmed (single retained segment != original)
  updates: Map<string, { newDisplay: { from: number; to: number }; newTrim: { from: number; to: number } }>;
  // For clips that are split into multiple retained segments: original -> new clips to create
  creates: Clip[];
  // Mapping from original id to new ids (for selection + relinking)
  splitNewIdsByOriginal: Map<string, string[]>;
  // For clips that are purely moved (no trim, after intervals)
  moves: Map<string, number>; // clipId -> newFrom
  // Transitions
  transitionRemovedIds: string[];
  transitionUpdated: Record<string, Transition>;
  // UI state
  playheadTo: number | null;
  selectionTo: string[];
  markerDeltas: { markerId: string; newTimeMs: number; newEndTimeMs?: number }[];
  // Protection
  blocked: RippleBlock[];
  warnings: RippleWarning[];
  // Summary
  summary: {
    removedMs: number;
    affectedTracks: number;
    clipsRemoved: number;
    clipsSplit: number;
    clipsTrimmed: number;
    clipsMoved: number;
    emptyRange: boolean;
  };
  // Baseline for staleness check
  baseline: {
    clipVersions: Record<string, { from: number; to: number; trackId: string }>;
    regionKey: string;
  };
  valid: boolean;
  validationErrors: string[];
};

export function planRippleDelete(
  state: Project,
  operation: RippleDeleteOperation
): RipplePlan {
  const fps = state.sequences[state.rootSequenceId]?.fps ?? 30;
  const regions = normalizeIntervals(operation.regions, fps);
  const preserveLinkedSync = operation.preserveLinkedSync ?? true;
  const scope = resolveScope(state, operation.scope, preserveLinkedSync);

  const blocked: RippleBlock[] = [];
  const warnings: RippleWarning[] = scope.warnings.map((m) => ({ type: "scope", message: m }));

  // If no regions, empty plan
  if (regions.length === 0) {
    return emptyPlan(regions, scope, blocked, warnings, state, operation);
  }

  const effectiveSet = new Set(scope.effectiveTrackIds);
  const blockedSet = new Set(scope.blockedTrackIds);

  // Track blocked clips: any clip on blocked track that intersects deletion
  for (const tid of scope.blockedTrackIds) {
    const track = state.tracks[tid];
    if (!track) continue;
    // Robust: scan all clips by trackId, not just track.clipIds (handles desynced test states)
    const clipsOnTrack = Object.values(state.clips).filter((c) => (c as Clip).trackId === tid) as Clip[];
    for (const clip of clipsOnTrack) {
      const overlaps = regions.some((r) => clip.display.from < r.to && clip.display.to > r.from);
      if (overlaps) {
        blocked.push({
          type: "protected-track",
          trackId: tid,
          clipId: clip.id,
          message: `Clip ${clip.name} on locked track ${track.name} intersects deletion and will not be modified.`,
        });
      }
    }
  }

  const deletes: string[] = [];
  const updates = new Map<string, { newDisplay: { from: number; to: number }; newTrim: { from: number; to: number } }>();
  const creates: Clip[] = [];
  const splitNewIdsByOriginal = new Map<string, string[]>();
  const moves = new Map<string, number>();
  const affectedTrackIds = new Set<string>();

  let emptyRange = true;

  // For each effective track, analyze clips (robust: scan all clips by trackId, not just track.clipIds)
  for (const tid of scope.effectiveTrackIds) {
    const track = state.tracks[tid];
    if (!track) continue;
    const clipsOnTrack = (Object.values(state.clips) as Clip[]).filter((c) => c.trackId === tid);
    for (const clip of clipsOnTrack) {
      const cid = clip.id;

      const cFrom = clip.display.from;
      const cTo = clip.display.to;
      const retained = getRetainedSegments(cFrom, cTo, regions);

      if (retained.length === 0) {
        // Fully contained / deleted
        deletes.push(cid);
        affectedTrackIds.add(tid);
        emptyRange = false;
        continue;
      }

      if (retained.length === 1) {
        const seg = retained[0];
        const isUnchanged = seg.from === cFrom && seg.to === cTo;
        if (isUnchanged) {
          // No overlap: check if clip is after intervals and needs move
          const disp = displacementAt(cFrom, regions);
          if (disp > 0) {
            const newFrom = Math.max(0, cFrom - disp);
            // Avoid moving locked? Already effective only includes unlocked, so safe
            moves.set(cid, newFrom);
            affectedTrackIds.add(tid);
            // This clip is after deletion, so range was not empty
            // But emptyRange check: if any clip exists after, the gap still matters, but emptyRange means no clip intersected deletion?
            // We track emptyRange as whether any clip was actually intersecting deletion
            // Pure moves don't mean the range had content on this track, but overall if any track had intersecting clip, not empty.
            // We'll keep emptyRange true if no clip was trimmed/deleted/split
          }
          // else before deletion -> untouched
        } else {
          // Trimmed (partial overlap)
          const disp = displacementAt(seg.from, regions);
          const newDisplay = { from: Math.max(0, seg.from - disp), to: Math.max(0, seg.to - disp) };
          // Validate duration positive
          if (newDisplay.to <= newDisplay.from) {
            // Should not happen; treat as delete
            deletes.push(cid);
            affectedTrackIds.add(tid);
            emptyRange = false;
            continue;
          }
          const rate = getPlaybackRate(clip);
          const tFrom = clip.trim.from;
          const newTrim = {
            from: tFrom + (seg.from - cFrom) * rate,
            to: tFrom + (seg.to - cFrom) * rate,
          };
          updates.set(cid, { newDisplay, newTrim });
          affectedTrackIds.add(tid);
          emptyRange = false;
        }
      } else {
        // Split into multiple retained segments
        // Delete original, create new clips per segment
        const rate = getPlaybackRate(clip);
        const tFrom = clip.trim.from;
        const newIds: string[] = [];
        for (const seg of retained) {
          const disp = displacementAt(seg.from, regions);
          const newDisplay = { from: Math.max(0, seg.from - disp), to: Math.max(0, seg.to - disp) };
          if (newDisplay.to <= newDisplay.from) continue;
          const newTrim = {
            from: tFrom + (seg.from - cFrom) * rate,
            to: tFrom + (seg.to - cFrom) * rate,
          };
          const newId = nanoid();
          newIds.push(newId);
          const newClip: Clip = {
            ...clip,
            id: newId,
            display: newDisplay,
            trim: newTrim,
            // Name: keep original name for first segment, add suffix for others? Match SPLIT_CLIP behavior.
            name: newIds.length === 1 ? clip.name : `${clip.name} (${newIds.length})`,
            // linkGroupId will be re-assigned later via relationships helper if needed
          };
          // Preserve insertion bounds etc.
          creates.push(newClip);
        }
        if (newIds.length === 0) {
          deletes.push(cid);
        } else if (newIds.length === 1) {
          // Degenerate: only one segment survived but we went into split path due to internal gap? Treat as trim
          const seg = retained[0];
          const disp = displacementAt(seg.from, regions);
          const newDisplay = { from: Math.max(0, seg.from - disp), to: Math.max(0, seg.to - disp) };
          const newTrim = {
            from: tFrom + (seg.from - cFrom) * rate,
            to: tFrom + (seg.to - cFrom) * rate,
          };
          updates.set(cid, { newDisplay, newTrim });
          // Remove the created one we just pushed (we pushed one)
          creates.splice(creates.length - 1, 1);
        } else {
          deletes.push(cid);
          splitNewIdsByOriginal.set(cid, newIds);
        }
        affectedTrackIds.add(tid);
        emptyRange = false;
      }
    }
  }

  // Also need to consider empty-range ripple: if emptyRange is still true, it means no clip intersected deletion on effective tracks.
  // But we still need to move clips that are after intervals even if no clip was trimmed/deleted.
  // Our moves map already captures those after-clips. So we should set emptyRange based on whether any clip was actually deleted/trimmed/split.
  // If moves exist but no deletes/updates/creates, then it's a pure gap removal.
  const hasContentChange = deletes.length > 0 || updates.size > 0 || creates.length > 0;
  if (hasContentChange) emptyRange = false;
  else if (moves.size > 0) emptyRange = true; // gap with downstream content
  else emptyRange = true; // no downstream content either

  // If no effective tracks or no moves/deletes/updates/creates, the operation may still be valid as gap removal (if intervals exist)
  // But if truly nothing to do, return empty plan

  // Build updatedClips map for transition planning (updates + moves as Clip objects)
  const updatedClipsForTransitions = new Map<string, Clip>();
  for (const [cid, upd] of updates.entries()) {
    const orig = state.clips[cid];
    if (!orig) continue;
    updatedClipsForTransitions.set(cid, { ...orig, display: upd.newDisplay, trim: upd.newTrim });
  }
  for (const [cid, newFrom] of moves.entries()) {
    const orig = state.clips[cid];
    if (!orig) continue;
    const dur = orig.display.to - orig.display.from;
    updatedClipsForTransitions.set(cid, {
      ...orig,
      display: { from: newFrom, to: newFrom + dur },
    });
  }

  const deletedSet = new Set(deletes);
  const newClipsMap = new Map(creates.map((c) => [c.id, c]));
  const transitionPlan = planTransitions(
    state.transitions as Record<string, Transition>,
    state.clips as Record<string, Clip>,
    updatedClipsForTransitions,
    deletedSet,
    newClipsMap,
    regions
  );

  // Playhead
  const playheadTo = computePlayheadTo(state.ui.playheadTime ?? 0, regions);

  // Selection
  // Need to compute selectionTo after we know deletes and splitNewIds
  // Use helper but need state.clips for validation
  const selection = state.ui.selection ?? [];
  const selectionTo = computeSelectionToFromPlan(selection, deletedSet, splitNewIdsByOriginal, state);

  // Markers
  const markers = (state.timelineMarkers ?? []) as { id: string; timeMs: number; endTimeMs?: number }[];
  const markerDeltas = computeMarkerDeltas(markers, regions);

  const removedMs = totalRemovedDuration(regions);
  const summary = {
    removedMs,
    affectedTracks: affectedTrackIds.size,
    clipsRemoved: deletes.length,
    clipsSplit: splitNewIdsByOriginal.size,
    clipsTrimmed: updates.size,
    clipsMoved: moves.size,
    emptyRange,
  };

  // Baseline for staleness check
  const clipVersions: Record<string, { from: number; to: number; trackId: string }> = {};
  for (const cid of [...deletes, ...Array.from(updates.keys()), ...Array.from(moves.keys())]) {
    const c = state.clips[cid];
    if (c) clipVersions[cid] = { from: c.display.from, to: c.display.to, trackId: c.trackId };
  }
  // Also include split originals
  for (const cid of splitNewIdsByOriginal.keys()) {
    const c = state.clips[cid];
    if (c) clipVersions[cid] = { from: c.display.from, to: c.display.to, trackId: c.trackId };
  }

  const regionKey = regions.map((r) => `${r.from}-${r.to}`).join(",");

  // Validation
  const validationErrors: string[] = [];
  let valid = true;

  // Validate intervals
  for (const r of regions) {
    if (r.from < 0 || r.to <= r.from) {
      validationErrors.push(`Invalid interval ${r.from}-${r.to}`);
      valid = false;
    }
  }
  // Validate no clip ends up with invalid display
  for (const [cid, upd] of updates.entries()) {
    if (upd.newDisplay.from < 0 || upd.newDisplay.to <= upd.newDisplay.from) {
      validationErrors.push(`Clip ${cid} would have invalid display`);
      valid = false;
    }
    if (upd.newTrim.from < 0 || upd.newTrim.to <= upd.newTrim.from) {
      // For synthetic clips, trim may be arbitrary; only validate for media clips?
      // We'll allow but warn
    }
  }
  for (const c of creates) {
    if (c.display.from < 0 || c.display.to <= c.display.from) {
      validationErrors.push(`New clip ${c.id} invalid display`);
      valid = false;
    }
  }
  for (const [cid, newFrom] of moves.entries()) {
    if (newFrom < 0) {
      validationErrors.push(`Clip ${cid} would move to negative position`);
      valid = false;
    }
  }

  // Protection: ensure no blocked clip is in deletes/updates/creates/moves
  for (const b of blocked) {
    if (b.clipId) {
      if (deletedSet.has(b.clipId) || updates.has(b.clipId) || moves.has(b.clipId)) {
        validationErrors.push(`Blocked clip ${b.clipId} would be modified`);
        valid = false;
      }
      // Check creates derived from blocked original
      if (splitNewIdsByOriginal.has(b.clipId)) {
        validationErrors.push(`Blocked clip ${b.clipId} would be split`);
        valid = false;
      }
    }
  }

  return {
    regions,
    scope,
    deletes,
    updates,
    creates,
    splitNewIdsByOriginal,
    moves,
    transitionRemovedIds: transitionPlan.removedIds,
    transitionUpdated: transitionPlan.updated,
    playheadTo,
    selectionTo,
    markerDeltas,
    blocked,
    warnings,
    summary,
    baseline: { clipVersions, regionKey },
    valid: valid && validationErrors.length === 0,
    validationErrors,
  };
}

function emptyPlan(
  regions: NormalizedInterval[],
  scope: ScopeResolution,
  blocked: RippleBlock[],
  warnings: RippleWarning[],
  state: Project,
  _op: RippleDeleteOperation
): RipplePlan {
  return {
    regions,
    scope,
    deletes: [],
    updates: new Map(),
    creates: [],
    splitNewIdsByOriginal: new Map(),
    moves: new Map(),
    transitionRemovedIds: [],
    transitionUpdated: {},
    playheadTo: state.ui.playheadTime ?? 0,
    selectionTo: state.ui.selection ?? [],
    markerDeltas: [],
    blocked,
    warnings,
    summary: {
      removedMs: totalRemovedDuration(regions),
      affectedTracks: 0,
      clipsRemoved: 0,
      clipsSplit: 0,
      clipsTrimmed: 0,
      clipsMoved: 0,
      emptyRange: true,
    },
    baseline: { clipVersions: {}, regionKey: regions.map((r) => `${r.from}-${r.to}`).join(",") },
    valid: true,
    validationErrors: [],
  };
}

function getPlaybackRate(clip: Clip): number {
  const r = (clip.details as Record<string, unknown>)?.playbackRate;
  if (typeof r === "number" && Number.isFinite(r) && r > 0) return Math.max(0.1, Math.min(4, r));
  return 1;
}

function computeSelectionToFromPlan(
  selection: string[],
  deletes: Set<string>,
  splitNewIdsByOriginal: Map<string, string[]>,
  state: Project
): string[] {
  if (!selection || selection.length === 0) return [];
  const result: string[] = [];
  for (const id of selection) {
    if (deletes.has(id)) {
      const newIds = splitNewIdsByOriginal.get(id);
      if (newIds && newIds.length > 0) {
        result.push(...newIds);
      }
      // else deleted -> drop
    } else {
      // Keep if clip still exists (not deleted)
      if (!deletes.has(id) && state.clips[id]) {
        result.push(id);
      }
    }
  }
  return result;
}
