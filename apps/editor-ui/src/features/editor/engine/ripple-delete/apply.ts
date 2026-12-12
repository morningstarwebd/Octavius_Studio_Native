/**
 * ripple-delete/apply.ts — applier (pure state -> state)
 *
 * Never makes editorial decisions. Only applies a previously validated RipplePlan.
 * Validates staleness before committing.
 */

import type { Project, Clip } from "../engine-core";
import type { RipplePlan } from "./plan";
import { reLinkSplitGroups } from "./relationships";

function clampPlayheadToContent(project: Project, timeMs: number): number {
  // Phase 4 D5: bound is the effective duration max(stored, contentEnd)
  // over root-sequence tracks, mirroring engine-core `clampPlayheadToContent`.
  const seq = (project as unknown as { sequences: Record<string, { duration: number; trackIds?: string[] }>; rootSequenceId: string }).sequences[(project as unknown as { rootSequenceId: string }).rootSequenceId];
  const storedRaw = seq?.duration;
  const stored = typeof storedRaw === "number" && Number.isFinite(storedRaw) && storedRaw > 0 ? storedRaw : 0;
  const rootTracks = new Set(seq?.trackIds ?? []);
  let maxEnd = 0;
  for (const c of Object.values((project as unknown as { clips: Record<string, Clip> }).clips ?? {})) {
    if (!rootTracks.has((c as Clip)?.trackId)) continue;
    const to = (c as Clip)?.display?.to;
    if (typeof to === "number" && to > maxEnd) maxEnd = to;
  }
  const contentEnd = maxEnd > 0 ? Math.ceil(maxEnd) : 0;
  if (contentEnd === 0) return Math.max(0, timeMs);
  const upperBound = Math.max(stored, contentEnd);
  return Math.max(0, Math.min(upperBound, timeMs));
}

export function applyRippleDeletePlan(state: Project, plan: RipplePlan): Project {
  if (!plan.valid) {
    console.warn("[RippleDelete] Refusing to apply invalid plan", plan.validationErrors);
    return state;
  }

  // Staleness check: ensure baseline clips still exist at same positions
  for (const [cid, baseline] of Object.entries(plan.baseline.clipVersions)) {
    const cur = state.clips[cid];
    if (!cur) {
      // Clip was deleted externally after plan created -> stale
      console.warn(`[RippleDelete] Stale plan: clip ${cid} no longer exists`);
      return state;
    }
    if (cur.display.from !== baseline.from || cur.display.to !== baseline.to || cur.trackId !== baseline.trackId) {
      console.warn(`[RippleDelete] Stale plan: clip ${cid} moved since plan was created`);
      return state;
    }
  }

  // Also verify regionKey still matches normalized intervals? Not needed, intervals are in plan.

  // If nothing to do (no deletes/updates/creates/moves/transitions/marker/playhead/selection changes), return state
  const hasWork =
    plan.deletes.length > 0 ||
    plan.updates.size > 0 ||
    plan.creates.length > 0 ||
    plan.moves.size > 0 ||
    plan.transitionRemovedIds.length > 0 ||
    Object.keys(plan.transitionUpdated).length > 0 ||
    plan.markerDeltas.length > 0 ||
    plan.playheadTo !== state.ui.playheadTime ||
    JSON.stringify(plan.selectionTo) !== JSON.stringify(state.ui.selection);

  if (!hasWork && plan.regions.length === 0) return state;

  // --- Build new clips map ---
  const newClips: Record<string, Clip> = { ...state.clips };
  const newTracks: Record<string, typeof state.tracks[string]> = { ...state.tracks };
  const deletedSet = new Set(plan.deletes);

  // 1. Delete fully contained clips
  for (const cid of plan.deletes) {
    delete newClips[cid];
  }

  // 2. Handle updates (trimmed clips in place)
  for (const [cid, upd] of plan.updates.entries()) {
    const orig = newClips[cid];
    if (!orig) continue;
    newClips[cid] = {
      ...orig,
      display: upd.newDisplay,
      trim: upd.newTrim,
    };
  }

  // 3. Handle moves (pure shifts)
  for (const [cid, newFrom] of plan.moves.entries()) {
    const orig = newClips[cid];
    if (!orig) continue;
    const dur = orig.display.to - orig.display.from;
    newClips[cid] = {
      ...orig,
      display: { from: newFrom, to: newFrom + dur },
    };
  }

  // 4. Handle creates (splits): we already deleted originals via deletes set,
  //    now add new clips. Their linkGroupIds may need re-assignment.
  //    First, build mapping for relinking
  const splitLinkMap = new Map<string, { linkGroupId: string | undefined; newIds: string[] }>();
  for (const [origId, newIds] of plan.splitNewIdsByOriginal.entries()) {
    const orig = state.clips[origId];
    if (!orig) continue;
    splitLinkMap.set(origId, { linkGroupId: orig.linkGroupId, newIds });
  }

  // Create newClipsById for relinking helper
  const newClipsByIdForLink = new Map<string, Clip>();
  for (const nc of plan.creates) newClipsByIdForLink.set(nc.id, nc);

  const relinkMap = reLinkSplitGroups(splitLinkMap, newClipsByIdForLink);

  for (const nc of plan.creates) {
    const newLink = relinkMap.get(nc.id);
    // If relinkMap has undefined for this id, it means unlink; otherwise use new group or keep original if not in map
    const finalClip: Clip = {
      ...nc,
      linkGroupId: newLink !== undefined ? newLink : nc.linkGroupId,
    };
    // If relinkMap explicitly sets undefined, we unlink
    if (relinkMap.has(nc.id) && newLink === undefined) {
      finalClip.linkGroupId = undefined;
    }
    newClips[finalClip.id] = finalClip;
  }

  // 5. Rebuild track clipIds
  // For each track, rebuild clipIds array
  const trackIdsToRebuild = new Set<string>([
    ...plan.scope.effectiveTrackIds,
    ...plan.deletes.map((id) => state.clips[id]?.trackId).filter(Boolean) as string[],
    ...Array.from(plan.updates.keys()).map((id) => state.clips[id]?.trackId).filter(Boolean) as string[],
    ...Array.from(plan.moves.keys()).map((id) => state.clips[id]?.trackId).filter(Boolean) as string[],
    ...Array.from(plan.splitNewIdsByOriginal.keys()).map((id) => state.clips[id]?.trackId).filter(Boolean) as string[],
    ...plan.creates.map((c) => c.trackId),
  ]);

  for (const tid of trackIdsToRebuild) {
    const track = newTracks[tid];
    if (!track) continue;
    // Robust rebuild: collect all clip ids that actually belong to this track in newClips
    // This handles cases where track.clipIds was desynced (e.g., tests with empty clipIds)
    const oldIds = track.clipIds ?? [];
    let newIds: string[];
    if (oldIds.length === 0) {
      // Fallback to scanning newClips when track state is stale
      newIds = Object.values(newClips)
        .filter((c) => (c as Clip).trackId === tid)
        .map((c) => (c as Clip).id);
    } else {
      // Remove deleted ids and add creates
      newIds = oldIds.filter((id) => !deletedSet.has(id));
      const createsForTrack = plan.creates.filter((c) => c.trackId === tid).map((c) => c.id);
      newIds = [...newIds, ...createsForTrack];
      // Also ensure any clips that were moved/updated but missing from oldIds are present
      for (const cid of [...plan.updates.keys(), ...plan.moves.keys()]) {
        if ((state.clips[cid] as Clip)?.trackId === tid && !newIds.includes(cid) && !deletedSet.has(cid)) {
          newIds.push(cid);
        }
      }
    }
    // Sort by display.from using newClips
    newIds.sort((a, b) => {
      const ca = newClips[a];
      const cb = newClips[b];
      if (!ca || !cb) return 0;
      return ca.display.from - cb.display.from;
    });
    // Deduplicate
    newIds = [...new Set(newIds)];
    newTracks[tid] = { ...track, clipIds: newIds };
  }

  // 6. Keyframe handling
  let newKeyframesByClip = state.keyframesByClip;
  const kfUpdates: Record<string, Record<string, unknown>> = {};
  let kfChanged = false;

  // For deletes: remove keyframe entries
  for (const cid of plan.deletes) {
    if (newKeyframesByClip[cid]) {
      if (!kfChanged) {
        newKeyframesByClip = { ...newKeyframesByClip };
        kfChanged = true;
      }
      const { [cid]: _, ...rest } = newKeyframesByClip;
      newKeyframesByClip = rest;
    }
  }

  // For updates (trimmed): partition keyframes per retained segment
  for (const [cid, upd] of plan.updates.entries()) {
    const origClip = state.clips[cid];
    const sourceTracks = state.keyframesByClip[cid];
    if (!origClip || !sourceTracks || Object.keys(sourceTracks).length === 0) continue;
    // Retained segment is single: offset = upd corresponds to seg.from - cFrom
    // We need to find offset: seg.from - cFrom = upd.newTrim.from - origClip.trim.from divided by rate ? Use display offset
    // Simpler: compute offset as the display delta start: orig display from vs seg from
    // But we have newDisplay, we can derive offset: seg.from = upd.newDisplay.from + displacement? Actually disp already subtracted.
    // For trimmed clips, seg.from is original retained seg start. We can compute offset = ??? We stored newTrim.from = tFrom + (seg.from - cFrom)*rate => seg.from - cFrom = (newTrim.from - tFrom)/rate
    // Keep simple: use display offset directly: offset = ??? But display offset includes disp shift. For trimmed clip not after first interval, disp may be >0. So seg.from = newDisplay.from + disp.
    // We can recover seg.from via: disp = displacementAt(seg.from). So seg.from = newDisplay.from + disp.
    // Instead of reverse engineering, we can store offset explicitly in plan. For now compute via newTrim mapping.

    // For single trim, offset = (upd.newTrim.from - origClip.trim.from) / rate
    const rate = getRate(origClip);
    const offset = (upd.newTrim.from - origClip.trim.from) / rate;
    const newDur = upd.newDisplay.to - upd.newDisplay.from;
    // Partition keyframes: keep those with time in [offset, offset+newDur)
    const newTracksMap: Record<string, typeof sourceTracks[string]> = {};
    for (const [prop, kt] of Object.entries(sourceTracks)) {
      if (!kt) continue;
      const kept = (kt as { keyframes: { time: number }[] }).keyframes.filter(
        (k) => k.time >= offset && k.time < offset + newDur + 0.001
      );
      if (kept.length === 0) continue;
      const shifted = kept.map((k) => ({ ...k, time: (k as { time: number }).time - offset }));
      newTracksMap[prop] = { ...(kt as object), keyframes: shifted } as typeof kt;
    }
    if (Object.keys(newTracksMap).length > 0 || Object.keys(sourceTracks).length > 0) {
      if (!kfChanged) {
        newKeyframesByClip = { ...newKeyframesByClip };
        kfChanged = true;
      }
      if (Object.keys(newTracksMap).length > 0) {
        newKeyframesByClip = { ...newKeyframesByClip, [cid]: newTracksMap as unknown as Record<string, import("../keyframe-engine").KeyframeTrack> };
      } else {
        const { [cid]: _, ...rest } = newKeyframesByClip;
        newKeyframesByClip = rest;
      }
    }
  }

  // For creates (splits): partition keyframes per segment
  for (const nc of plan.creates) {
    // Find original clip that this was derived from: need mapping.
    // We can find via splitNewIdsByOriginal
    let origId: string | null = null;
    let segIndex = -1;
    for (const [oid, nids] of plan.splitNewIdsByOriginal.entries()) {
      const idx = nids.indexOf(nc.id);
      if (idx !== -1) {
        origId = oid;
        segIndex = idx;
        break;
      }
    }
    if (!origId) continue;
    const origClip = state.clips[origId];
    const sourceTracks = state.keyframesByClip[origId];
    if (!origClip || !sourceTracks || Object.keys(sourceTracks).length === 0) continue;
    // Compute offset for this segment: (nc.trim.from - orig.trim.from)/rate
    const rate = getRate(origClip);
    const offset = (nc.trim.from - origClip.trim.from) / rate;
    const dur = nc.display.to - nc.display.from;
    const newTracksMap: Record<string, typeof sourceTracks[string]> = {};
    for (const [prop, kt] of Object.entries(sourceTracks)) {
      if (!kt) continue;
      const kept = (kt as { keyframes: { time: number }[] }).keyframes.filter(
        (k) => k.time >= offset && k.time < offset + dur + 0.001
      );
      if (kept.length === 0) continue;
      const shifted = kept.map((k) => ({ ...k, time: (k as { time: number }).time - offset }));
      newTracksMap[prop] = { ...(kt as object), keyframes: shifted } as typeof kt;
    }
    if (Object.keys(newTracksMap).length > 0) {
      if (!kfChanged) {
        newKeyframesByClip = { ...newKeyframesByClip };
        kfChanged = true;
      }
      newKeyframesByClip = {
        ...newKeyframesByClip,
        [nc.id]: newTracksMap as unknown as Record<string, import("../keyframe-engine").KeyframeTrack>,
      };
    }
  }

  // 7. Transitions
  let newTransitions = state.transitions as Record<string, import("../engine-core").Transition>;
  if (plan.transitionRemovedIds.length > 0 || Object.keys(plan.transitionUpdated).length > 0) {
    newTransitions = { ...newTransitions };
    for (const id of plan.transitionRemovedIds) delete newTransitions[id];
    for (const [id, tr] of Object.entries(plan.transitionUpdated)) newTransitions[id] = tr;
  }

  // 8. Markers
  let newTimelineMarkers: Project["timelineMarkers"] = state.timelineMarkers;
  if (plan.markerDeltas.length > 0) {
    newTimelineMarkers = (state.timelineMarkers ?? []).map((m) => {
      const delta = plan.markerDeltas.find((d) => d.markerId === (m as { id: string }).id);
      if (!delta) return m;
      return { ...m, timeMs: delta.newTimeMs, endTimeMs: delta.newEndTimeMs } as typeof m;
    });
  }

  // 9. Playhead + selection
  const newPlayhead = plan.playheadTo != null ? clampPlayheadToContent({ ...state, clips: newClips } as Project, plan.playheadTo) : state.ui.playheadTime;
  const newSelection = plan.selectionTo;

  // 10. Sequence duration? Keep as is? The natural duration is derived from clips, not stored sequence duration.
  // We keep sequence duration unchanged; clampPlayhead will handle.

  return {
    ...state,
    clips: newClips,
    tracks: newTracks,
    transitions: newTransitions,
    keyframesByClip: newKeyframesByClip,
    timelineMarkers: newTimelineMarkers,
    ui: {
      ...state.ui,
      playheadTime: newPlayhead,
      selection: newSelection,
    },
  };
}

function getRate(clip: Clip): number {
  const r = (clip.details as Record<string, unknown>)?.playbackRate;
  if (typeof r === "number" && Number.isFinite(r) && r > 0) return Math.max(0.1, Math.min(4, r));
  return 1;
}
