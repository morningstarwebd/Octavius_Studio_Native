/**
 * engine/selectors.ts — FIXED
 *
 * REVIEW FIXES:
 *   - Removed selectClipAsTrackItem, selectTrackItemsMap, selectTrackItemIds.
 *     These were legacy compatibility helpers that encouraged old-model reads
 *     to survive in the main selector API.
 *   - They have been moved to engine/migration-adapter.ts which is explicitly
 *     marked for deletion once the last consumer (player, timeline) is migrated.
 *   - This file now contains ONLY pure engine selectors. No ITrackItem shapes.
 *   - Added null/undefined safety for SSR
 *
 * USAGE:
 *   import { selectActiveClip, selectOrderedTracks } from "../engine/selectors";
 *   const clip = useEngineSelector(selectActiveClip);
 */

import type { Project, Clip, Track, Sequence, KeyframeTrack, TimelineMarker, Transition } from "./engine-core";
import { getTrackGroup } from "./engine-core";
import type { ICompactFont } from "../interfaces/editor";
import { groupFontFamilies } from "../utils/fonts";

// Safe array getter
function getSelection(p: Project): string[] {
  if (!p?.ui?.selection) return [];
  return Array.isArray(p.ui.selection) ? p.ui.selection : [];
}

function getTracks(p: Project): Record<string, Track> {
  if (!p?.tracks) return {};
  return p.tracks;
}

function getClips(p: Project): Record<string, Clip> {
  if (!p?.clips) return {};
  return p.clips;
}

function getSequences(p: Project): Record<string, Sequence> {
  if (!p?.sequences) return {};
  return p.sequences;
}

function getRootSequence(p: Project): Sequence | null {
  const seqId = p?.rootSequenceId;
  if (!seqId) return null;
  const seqs = getSequences(p);
  if (!seqs[seqId]) return null;
  return seqs[seqId] as Sequence;
}

// ─── Clips ────────────────────────────────────────────────────────────────────

// One-entry memo for `selectAllClips`. The result is a pure function of the
// `clips` map, and the reducer keeps that map's identity stable until a clip is
// added/updated/removed — the same invariant `use-keyframe-playback.ts` already
// relies on for its own clip cache. Without it, every store notification paid an
// `Object.values` + `filter` + `sort` even for the ~100 subscribers that never
// read the result. The sort is left exactly as it was (stable, no id tie-break),
// so the ordering contract is unchanged by memoizing.
let allClipsSource: Record<string, Clip> | null = null;
let allClipsCache: Clip[] = [];

/** All clips sorted by display.from — excludes standalone transition clips (legacy artifacts) */
export function selectAllClips(p: Project): Clip[] {
  const clips = getClips(p);
  if (clips === allClipsSource) return allClipsCache;
  const sorted = Object.values(clips)
    .filter((c): c is Clip => !!c && c.display?.from != null && c.type !== "transition")
    .sort((a, b) => (a.display?.from ?? 0) - (b.display?.from ?? 0));
  allClipsSource = clips;
  allClipsCache = sorted;
  return sorted;
}

/** The single active clip (when exactly one clip is selected) */

export function selectClipsMap(p: Project): Record<string, Clip> {
  return getClips(p);
}

export function selectActiveClip(p: Project): Clip | null {
  const selection = getSelection(p);
  if (selection.length !== 1) return null;
  const clipId = selection[0];
  if (!clipId) return null;
  return getClips(p)[clipId] ?? null;
}

/**
 * Clip that contains the current playhead time, if any.
 * Used as a fallback when no clip is selected so the transition
 * panel can still apply a transition at the playhead position.
 *
 * Parity contract (plan V2 Phase 1, Lock 2; mirror tests:
 * tests/selector-parity.test.ts + octavius-core selectors.rs): on overlap
 * the LATEST start wins deterministically (never insertion order), with an
 * id tie-break; transition clips are never returned.
 *
 * COST. This runs once per playhead tick while `TransitionBrowser` is open, so
 * the original body — `Object.values` + `filter` + `sort` on every call — was
 * three allocations and an O(N log N) sort per tick. Both are now hoisted:
 *
 *   - a sorted candidate list is rebuilt only when the `clips` map identity
 *     changes (the reducer keeps that reference stable until a clip is
 *     added/updated/removed), and
 *   - the answer itself is memoized on (clips identity, time), so the common
 *     case — the store tick and the component render asking about the SAME
 *     playhead — scans nothing at all.
 *
 * The winner is unchanged: sorted ascending by (from, id), the answer is the
 * LAST entry satisfying `from <= t < to`, which is exactly "latest start, then
 * greatest id". The scan walks backwards and returns the first hit, so no
 * allocation happens on the query path either.
 */
export function selectClipAtPlayhead(p: Project): Clip | null {
  const t = p.ui?.playheadTime ?? 0;
  const clips = getClips(p);
  if (clips === clipAtPlayheadIndexClips && clipAtPlayheadIndexTime === t) {
    return clipAtPlayheadIndexResult;
  }
  const index = clipAtPlayheadIndex(clips);
  let found: Clip | null = null;
  for (let i = index.length - 1; i >= 0; i--) {
    const clip = index[i];
    const display = clip?.display;
    if (!display || display.from == null || display.to == null) continue;
    if (display.from <= t && t < display.to) {
      found = clip;
      break;
    }
  }
  clipAtPlayheadIndexClips = clips;
  clipAtPlayheadIndexTime = t;
  clipAtPlayheadIndexResult = found;
  return found;
}

type PlayheadIndex = Clip[];

let playheadIndexClips: Record<string, Clip> | null = null;
let playheadIndexCache: PlayheadIndex = [];
let clipAtPlayheadIndexClips: Record<string, Clip> | null = null;
let clipAtPlayheadIndexTime = Number.NaN;
let clipAtPlayheadIndexResult: Clip | null = null;

/**
 * Clips eligible to be "the clip at the playhead", sorted ascending by
 * `(display.from, id)`. Transition clips and clips without a display range are
 * excluded — they could never satisfy the containment test, so leaving them out
 * only shortens the scan.
 */
function clipAtPlayheadIndex(clips: Record<string, Clip>): PlayheadIndex {
  if (clips === playheadIndexClips) return playheadIndexCache;
  const eligible: Clip[] = [];
  for (const key in clips) {
    const clip = clips[key];
    if (!clip || clip.type === "transition") continue;
    const display = clip.display;
    if (display?.from == null || display?.to == null) continue;
    eligible.push(clip);
  }
  eligible.sort((a, b) => {
    const from = (a.display?.from ?? 0) - (b.display?.from ?? 0);
    if (from !== 0) return from;
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  });
  playheadIndexClips = clips;
  playheadIndexCache = eligible;
  return eligible;
}

/** All currently selected clips */
export function selectSelectedClips(p: Project): Clip[] {
  const selection = getSelection(p);
  const clips = getClips(p);
  return selection
    .map((id) => clips[id])
    .filter((c): c is Clip => !!c);
}

/**
 * Volume is a shared parameter on details.volume (percent 0-200, 100 = unity).
 * When a video's embedded audio was extracted, the video is intentionally
 * muted (volume 0) and the extracted audio companion (audioSourceType ===
 * "extracted", same linkGroupId) carries the real sound. Writing volume to
 * that muted video would un-mute its embedded track and cause the same audio
 * to play twice (Remotion Video + Remotion Audio) — the "echo".
 *
 * This selector maps a set of selected clip ids to the clips that actually
 * carry audible audio: extraction-muted videos are redirected to their
 * extracted companions. The companion is already in the selection for the
 * normal linked-pair import, so this also prevents the slider from reading
 * the video's 0 and opening at the wrong value.
 */
export function selectAudibleVolumeTargets(p: Project, clipIds?: string[]): string[] {
  const ids = clipIds ?? getSelection(p);
  if (ids.length === 0) return [];
  const clips = getClips(p);
  const result: string[] = [];
  const seen = new Set<string>();
  for (const id of ids) {
    const clip = clips[id] as Clip | undefined;
    if (!clip) continue;
    // Muted-by-extraction video: it shares a linkGroupId with an extracted
    // audio companion. The companion is the real source — redirect to it.
    if (clip.type === "video" && clip.linkGroupId) {
      const groupId = clip.linkGroupId;
      const companions = Object.values(clips).filter(
        (c): c is Clip =>
          !!c &&
          c.id !== clip.id &&
          (c as Clip).linkGroupId === groupId &&
          (c as Clip).type === "audio" &&
          ((c as Clip).details as Record<string, unknown>)?.audioSourceType === "extracted",
      );
      if (companions.length > 0) {
        for (const companion of companions) {
          if (!seen.has(companion.id)) {
            seen.add(companion.id);
            result.push(companion.id);
          }
        }
        continue;
      }
    }
    if (!seen.has(clip.id)) {
      seen.add(clip.id);
      result.push(clip.id);
    }
  }
  return result;
}

/**
 * Element-level audio invariant: a video clip must not emit its own embedded
 * audio when it has an extracted companion or its own volume is 0.
 * This is the renderer-independent contract — every <video> source element
 * (RemotionVideo, raw <video>, GPU wrapper source) must be muted when this
 * returns true, regardless of which pipeline currently owns the element.
 */
export function isSelfAudioMuted(clip: Clip, p?: Project): boolean {
  if (clip.type !== "video") return false;
  const vol = (clip.details as Record<string, unknown>)?.volume as number | undefined;
  if (typeof vol === "number" && vol <= 0) return true;
  if (!p || !clip.linkGroupId) return false;
  const groupId = clip.linkGroupId;
  const clips = getClips(p);
  for (const c of Object.values(clips)) {
    if (!c) continue;
    const cc = c as Clip;
    if (cc.id === clip.id) continue;
    if (cc.linkGroupId !== groupId) continue;
    if (cc.type !== "audio") continue;
    if ((cc.details as Record<string, unknown>)?.audioSourceType === "extracted") return true;
  }
  return false;
}

/** Clips visible at the current playhead time */
export function selectClipsAtPlayhead(p: Project): Clip[] {
  const t = p.ui?.playheadTime ?? 0;
  const clips = getClips(p);
  return Object.values(clips).filter(
    (c): c is Clip => !!c && c.display?.from != null && c.display?.to != null && 
      (c.display.from <= t && c.display.to > t)
  );
}

/** A single clip by id */
export function selectClipById(id: string) {
  return (p: Project): Clip | null => getClips(p)[id] ?? null;
}

/** All clips on a given track, sorted by start time */
export function selectTrackClips(trackId: string) {
  return (p: Project): Clip[] => {
    const track = getTracks(p)[trackId];
    if (!track) return [];
    const clips = getClips(p);
    const clipIds = track.clipIds ?? [];
    return clipIds
      .map((id) => clips[id])
      .filter((c): c is Clip => !!c)
      .sort((a, b) => (a.display?.from ?? 0) - (b.display?.from ?? 0));
  };
}

// ─── Tracks ───────────────────────────────────────────────────────────────────

/** DOM render order: first = behind, last = on top */
const GROUP_ORDER: Record<string, number> = {
  video: 0,
  audio: 1,
  text: 2,
  subtitle: 3,
};

/** All tracks in sequence order (from root sequence trackIds) */
export function selectOrderedTracks(p: Project): Track[] {
  const seq = getRootSequence(p);
  if (!seq) return [];
  const trackIds = seq.trackIds ?? [];
  const tracks = getTracks(p);
  return trackIds
    .map((id) => tracks[id])
    .filter((t): t is Track => !!t)
    .sort((a, b) => {
      const groupA = getTrackGroup(a);
      const groupB = getTrackGroup(b);
      const orderA = GROUP_ORDER[groupA] ?? 4;
      const orderB = GROUP_ORDER[groupB] ?? 4;
      if (orderA !== orderB) return orderA - orderB;
      return (a.order ?? 0) - (b.order ?? 0);
    });
}

/** A single track by id */
export function selectTrackById(id: string) {
  return (p: Project): Track | null => getTracks(p)[id] ?? null;
}

/** The track that contains a given clip */
export function selectTrackForClip(clipId: string) {
  return (p: Project): Track | null => {
    const clip = getClips(p)[clipId];
    if (!clip) return null;
    return getTracks(p)[clip.trackId] ?? null;
  };
}

// ─── Lane/Group selectors ───────────────────────────────────────────────────

export type TrackGroup = "subtitle" | "text" | "video" | "audio";

/** All groups in canonical order: SUBTITLE → TEXT → VIDEO → AUDIO (top to bottom) */
export function selectTimelineGroups(p: Project): TrackGroup[] {
  return ["subtitle", "text", "video", "audio"];
}

/** Tracks filtered by group */
export function selectTracksByGroup(group: TrackGroup) {
  return (p: Project): Track[] => {
    const tracks = getTracks(p);
    return Object.values(tracks)
      .filter((t): t is Track => !!t && getTrackGroup(t) === group)
      .sort((a, b) => (a.order ?? 0) - (b.order ?? 0));
  };
}

/**
 * Resolve the audio track paired with the given video track.
 * Pairing is authoritative via Track.pairedTrackId — never derived from
 * track names (names are a UI concern). Falls back to scanning for an audio
 * track that points back at this video track.
 */
export function selectPairedAudioTrack(p: Project, videoTrackId: string): Track | null {
  const tracks = getTracks(p);
  const videoTrack = tracks[videoTrackId];
  if (!videoTrack) return null;

  // 1) Explicit forward pairing from the video track.
  if (videoTrack.pairedTrackId) {
    const paired = tracks[videoTrack.pairedTrackId];
    if (paired && paired.group === "audio") return paired;
  }

  // 2) Reverse pairing — an audio track that points at this video track.
  const audioTracks = selectTracksByGroup("audio")(p);
  return audioTracks.find((t) => t.pairedTrackId === videoTrackId) ?? null;
}

/** Track matrix: grouped tracks in canonical order */
export function selectTrackMatrix(p: Project): Record<TrackGroup, Track[]> {
  const groups = selectTimelineGroups(p);
  const tracks = getTracks(p);
  const matrix: Record<TrackGroup, Track[]> = { subtitle: [], text: [], video: [], audio: [] };
  
  for (const group of groups) {
    matrix[group] = Object.values(tracks)
      .filter((t): t is Track => !!t && getTrackGroup(t) === group)
      .sort((a, b) => (a.order ?? 0) - (b.order ?? 0));
  }
  
  return matrix;
}

/** Only tracks that are actually in the sequence */
export function selectSequenceTracks(p: Project): Track[] {
  const seq = getRootSequence(p);
  if (!seq) return [];
  const trackIds = seq.trackIds ?? [];
  const tracks = getTracks(p);
  return trackIds
    .map((id) => tracks[id])
    .filter((t): t is Track => !!t);
}

// ─── Sequence ─────────────────────────────────────────────────────────────────

export function selectRootSequence(p: Project): Sequence | null {
  return getRootSequence(p);
}

export function selectDuration(p: Project): number {
  // Parity with Rust select_duration (max display.to): sequence.duration is
  // write-once at creation and never maintained by the reducer, so reading it
  // returns stale length. Real content end wins; the sequence value (default
  // 10000) survives only as the empty-project fallback (zoom-fit divides by it).
  const clips = getClips(p);
  let max = 0;
  for (const c of Object.values(clips)) {
    const to = c?.display?.to;
    if (typeof to === "number" && to > max) max = to;
  }
  if (max > 0) return max;
  const seq = getRootSequence(p);
  return seq?.duration ?? 10000;
}

export function selectFps(p: Project): number {
  const seq = getRootSequence(p);
  return seq?.fps ?? 30;
}

export function selectCanvasSize(p: Project): { width: number; height: number } {
  const seq = getRootSequence(p);
  const canvas = seq?.canvas;
  // Default to 1920x1080 (landscape 16:9) instead of portrait
  if (!canvas?.width || !canvas?.height) {
    return { width: 1920, height: 1080 };
  }
  return canvas;
}

// ─── UI state ─────────────────────────────────────────────────────────────────

export function selectSelection(p: Project): string[] { 
  return getSelection(p); 
}

export function selectPlayheadTime(p: Project): number { 
  return p.ui?.playheadTime ?? 0; 
}

export function selectZoom(p: Project): number { 
  return p.ui?.zoom ?? (1 / 300); 
}

export function selectScroll(p: Project): { scrollX: number; scrollY: number } {
  return { 
    scrollX: p.ui?.scrollX ?? 0, 
    scrollY: p.ui?.scrollY ?? 0 
  };
}

// ─── Derived ────────────────────────────────────────────────────────────────────

export function selectIsSingleSelection(p: Project): boolean { 
  return getSelection(p).length === 1; 
}

export function selectHasSelection(p: Project): boolean { 
  return getSelection(p).length > 0; 
}

export function selectClipCount(p: Project): number { 
  return Object.keys(getClips(p)).length; 
}

export function selectIsEmpty(p: Project): boolean { 
  return Object.keys(getClips(p)).length === 0; 
}

export function selectNaturalEndMs(p: Project): number {
  const clips = getClips(p);
  const clipValues = Object.values(clips);
  
  if (clipValues.length > 0) {
    const maxDisplayTo = Math.max(...clipValues.map(c => c?.display?.to ?? 0));
    return Math.round(maxDisplayTo);
  }
  
  return 0;
}

// ─── Transitions ─────────────────────────────────────────────────────────────

function getTransitions(p: Project): Record<string, Transition> {
  if (!p?.transitions) return {};
  return p.transitions;
}

/** All transitions */
export function selectTransitions(p: Project): Transition[] {
  return Object.values(getTransitions(p));
}

/** Find a transition between two specific clips */
export function selectTransitionForClips(outgoingClipId: string, incomingClipId: string | null) {
  return (p: Project): Transition | null => {
    const transitions = getTransitions(p);
    return Object.values(transitions).find(
      (t) => t.outgoingClipId === outgoingClipId && t.incomingClipId === incomingClipId
    ) ?? null;
  };
}

/** All transitions involving a given clip */
export function selectTransitionsForClip(clipId: string) {
  return (p: Project): Transition[] => {
    const transitions = getTransitions(p);
    return Object.values(transitions).filter(
      (t) => t.outgoingClipId === clipId || t.incomingClipId === clipId
    );
  };
}

/** The transition active at a given playback time */
export function selectTransitionAtTime(time: number) {
  return (p: Project): Transition | null => {
    const clips = getClips(p);
    const transitions = getTransitions(p);
    for (const t of Object.values(transitions)) {
      const outgoing = clips[t.outgoingClipId];
      if (!outgoing) continue;
      const overlapStart = outgoing.display.to - t.durationMs;
      const overlapEnd = outgoing.display.to;
      if (time >= overlapStart && time <= overlapEnd) return t;
    }
    return null;
  };
}

/** Whether the current selection is a transition (not a clip) */
export function selectSelectedTransition(p: Project): Transition | null {
  const selection = getSelection(p);
  if (selection.length !== 1) return null;
  return getTransitions(p)[selection[0]] ?? null;
}

// ─── Equality helpers ─────────────────────────────────────────────────────────

export function shallowArrayEqual<T>(a: T[], b: T[]): boolean {
  if (a === b) return true;
  if (!a || !b || a.length !== b.length) return false;
  return a.every((v, i) => v === b[i]);
}

export function shallowObjectEqual<T extends Record<string, unknown>>(a: T, b: T): boolean {
  if (a === b) return true;
  if (!a || !b) return false;
  const ka = Object.keys(a), kb = Object.keys(b);
  if (ka.length !== kb.length) return false;
  return ka.every((k) => a[k] === b[k]);
}

// ─── Layout State ───────────────────────────────────────────────────────────

export function selectLayoutState(p: Project) {
  return {
    activeMenuItem: p.ui?.activeMenuItem ?? null,
    showMenuItem: p.ui?.showMenuItem ?? false,
    showControlItem: p.ui?.showControlItem ?? false,
    showToolboxItem: p.ui?.showToolboxItem ?? false,
    activeToolboxItem: p.ui?.activeToolboxItem ?? null,
    floatingControl: p.ui?.floatingControl ?? null,
    drawerOpen: p.ui?.drawerOpen ?? false,
    controItemDrawerOpen: p.ui?.controItemDrawerOpen ?? false,
    typeControlItem: p.ui?.typeControlItem ?? "",
    labelControlItem: p.ui?.labelControlItem ?? "",
  };
}

// ─── Crop State ──────────────────────────────────────────────────────────────

export function selectCropState(p: Project) {
  return {
    cropTarget: p.ui?.cropTarget ?? null,
    cropArea: p.ui?.cropArea ?? [0, 0, 0, 0],
    cropSrc: p.ui?.cropSrc ?? "",
    cropElement: p.ui?.cropElement ?? null,
    cropFileLoading: p.ui?.cropFileLoading ?? false,
    cropStep: p.ui?.cropStep ?? 0,
    cropScale: p.ui?.cropScale ?? 1,
    cropSize: p.ui?.cropSize ?? { width: 0, height: 0 },
  };
}

// ─── Download State ───────────────────────────────────────────────────────────

export function selectDownloadState(p: Project) {
  return {
    projectId: p.ui?.projectId ?? "",
    exporting: p.ui?.exporting ?? false,
    exportType: p.ui?.exportType ?? "mp4",
    exportProgress: p.ui?.exportProgress ?? 0,
    exportOutput: p.ui?.exportOutput ?? null,
    displayProgressModal: p.ui?.displayProgressModal ?? false,
    exportStage: p.ui?.exportStage ?? "",
    exportDetail: p.ui?.exportDetail ?? "",
    exportElapsedMs: p.ui?.exportElapsedMs ?? 0,
    exportEstimatedMs: p.ui?.exportEstimatedMs ?? 0,
    exportTotalFrames: p.ui?.exportTotalFrames ?? 0,
    exportCurrentFrame: p.ui?.exportCurrentFrame ?? 0,
  };
}

// ─── Folder State ───────────────────────────────────────────────────────────

export function selectFolderState(p: Project) {
  return {
    valueFolder: p.ui?.valueFolder ?? "",
    folderVideos: p.ui?.folderVideos ?? [],
  };
}

// ─── Upload State ────────────────────────────────────────────────────────────

export function selectUploads(p: Project): typeof p.uploads {
  return p.uploads ?? [];
}

export function selectFolders(p: Project): typeof p.folders {
  return p.folders ?? [];
}

export function selectMediaAssets(p: Project): typeof p.mediaAssets {
  return p.mediaAssets ?? [];
}

export function selectShowUploadModal(p: Project): boolean {
  return p.showUploadModal ?? false;
}

// ─── Data State (Fonts) ─────────────────────────────────────────────────────

export function selectFonts(p: Project): typeof p.fonts {
  return p.fonts ?? [];
}

export function selectCompactFonts(p: Project): ICompactFont[] {
  return groupFontFamilies(p.fonts ?? []);
}

// ─── Keyframe State ─────────────────────────────────────────────────────────

export function selectKeyframesByClip(p: Project): typeof p.keyframesByClip {
  return p.keyframesByClip ?? {};
}

export function selectClipKeyframes(clipId: string) {
  return (p: Project): Record<string, KeyframeTrack> => {
    return p.keyframesByClip?.[clipId] ?? {};
  };
}

// ─── Runtime State ─────────────────────────────────────────────────────────

export function selectSceneMoveableRef(p: Project): unknown {
  return p.sceneMoveableRef ?? null;
}

export function selectBackground(p: Project): { type: "color" | "image"; value: string } {
  return p.background ?? { type: "color", value: "transparent" };
}

export function selectViewTimeline(p: Project): boolean {
  return p.viewTimeline ?? true;
}

// ─── Marker State ───────────────────────────────────────────────────────────

export function selectTimelineMarkers(p: Project): TimelineMarker[] {
  return p.timelineMarkers ?? [];
}

export function selectMarkerById(id: string) {
  return (p: Project): TimelineMarker | undefined => {
    return p.timelineMarkers?.find((m) => m.id === id);
  };
}

export function selectMarkersInRange(fromMs: number, toMs: number) {
  return (p: Project): TimelineMarker[] => {
    return (p.timelineMarkers ?? []).filter(
      (m) => m.timeMs >= fromMs && m.timeMs <= toMs
    );
  };
}

export function selectMarkerTimes(p: Project): number[] {
  return (p.timelineMarkers ?? []).map((m) => m.timeMs);
}

// ─── Lumetri Color Effect Selectors ───────────────────────────────────────────────

import { isLumetriColorParams, type LumetriColorParams } from "./lumetri-types";
import { isAudioEffectLive } from "../data/audio-effects";

/**
 * Select the Lumetri params from a specific clip's effect list
 */
export function selectLumetriParams(clip: Clip): LumetriColorParams | null {
  const lumetriEffect = clip.appliedEffects?.find((e) => e.kind === "lumetri-color");
  if (!lumetriEffect) return null;

  const params = lumetriEffect.params as unknown as LumetriColorParams;

  // Validate that we have the full Lumetri structure
  if (isLumetriColorParams(params)) {
    return params;
  }

  return null;
}

/**
 * Select a specific module from Lumetri params
 */
export function selectLumetriModule<K extends keyof LumetriColorParams>(
  clip: Clip,
  module: K
): LumetriColorParams[K] | null {
  const params = selectLumetriParams(clip);
  return params?.[module] ?? null;
}

/**
 * Check if a clip has the Lumetri color effect applied
 */
export function selectHasLumetriEffect(clip: Clip): boolean {
  return clip.appliedEffects?.some((e) => e.kind === "lumetri-color") ?? false;
}


// --- Rotoscope selectors ---

/**
 * Returns the single rotoscoped subject clip (if any) on the timeline.
 * The rotoscope panel stamps isRotoscopeSubject on the clip it creates,
 * so this is just a filter over all clips.
 */
export function selectActiveRotoscopeSubject(p: Project): Clip | null {
  const clips = getClips(p);
  for (const id in clips) {
    const clip = clips[id];
    if (clip && clip.isRotoscopeSubject) return clip;
  }
  return null;
}

/** True when the rotoscope panel is currently visible. */
export function selectRotoscopePanelOpen(p: Project): boolean {
  return p.ui?.rotoscopePanelOpen ?? false;
}

/** Last-saved drag handle position of the rotoscope panel. */
export function selectRotoscopePanelPosition(p: Project): { x: number; y: number } | undefined {
  return p.ui?.rotoscopePanelPosition;
}

/** True when new text should auto-land on a track behind the rotoscope subject. */
export function selectSendTextBehindRotoscopeSubject(p: Project): boolean {
  return p.ui?.sendTextBehindRotoscopeSubject ?? false;
}

/**
 * Find the track that contains the rotoscope subject. The text-behind toggle
 * uses this to know which existing track to insert a new one BELOW.
 */
export function selectRotoscopeSubjectTrack(p: Project): Track | null {
  const subject = selectActiveRotoscopeSubject(p);
  if (!subject) return null;
  return getTracks(p)[subject.trackId] ?? null;
}

/**
 * Locate the source video track that the rotoscope subject was derived from.
 * Falls back to the first video track in the sequence if the clip does not
 * carry rotoscopeSourceTrackId (e.g. on a reloaded project).
 */
export function selectRotoscopeSourceTrack(p: Project): Track | null {
  const subject = selectActiveRotoscopeSubject(p);
  if (!subject) return null;
  if (subject.rotoscopeSourceTrackId) {
    return getTracks(p)[subject.rotoscopeSourceTrackId] ?? null;
  }
  // Fallback: first video track in sequence order.
  const ordered = selectOrderedTracks(p);
  for (const t of ordered) {
    if (t.group === "video") return t;
  }
  return null;
}

/**
 * The track immediately above the rotoscope subject on the timeline.
 * Used as the placement target for the text-behind toggle: the new
 * text track is inserted below this track (and therefore above the
 * subject).
 */
export function selectTrackAboveRotoscopeSubject(p: Project): Track | null {
  const subject = selectActiveRotoscopeSubject(p);
  if (!subject) return null;
  const seq = getRootSequence(p);
  if (!seq) return null;
  const trackIds = seq.trackIds ?? [];
  const idx = trackIds.indexOf(subject.trackId);
  if (idx <= 0) return null;
  for (let i = idx - 1; i >= 0; i--) {
    const t = getTracks(p)[trackIds[i]];
    if (t) return t;
  }
  return null;
}

/** True when the Audio Graph panel is currently visible. */
export function selectAudioGraphPanelOpen(p: Project): boolean {
  return p.ui?.audioGraphPanelOpen ?? false;
}

function clipHasLiveAudio(c: Clip | null | undefined): c is Clip {
  if (!c) return false;
  if (c.type !== "audio" && c.type !== "video") return false;
  return (c.appliedEffects ?? []).some(
    (e) => e.enabled !== false && isAudioEffectLive(e.kind)
  );
}

/**
 * The clip the Audio Graph should monitor. Prefers the single selected clip
 * when it carries live audio effects; otherwise falls back to the first
 * audio/video clip under the playhead that has live effects. Returns null when
 * nothing eligible is playing — the panel then shows an empty state and the
 * monitor consumes nothing.
 */
export function selectMonitoredAudioClip(p: Project): Clip | null {
  const active = selectActiveClip(p);
  if (clipHasLiveAudio(active)) return active;

  const t = p.ui?.playheadTime ?? 0;
  const clips = Object.values(getClips(p)).filter(
    (c): c is Clip => !!c && c.display != null && c.type !== "transition"
  );
  const underPlayhead = clips.filter(
    (c) => t >= c.display.from && t < c.display.to
  );
  for (const c of underPlayhead) {
    if (clipHasLiveAudio(c)) return c;
  }
  return null;
}
