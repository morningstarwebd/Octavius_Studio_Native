// Part 1 of the split module (mechanical; logic unchanged).
import type { Project, Clip, Track, Sequence, KeyframeTrack, TimelineMarker, Transition } from "../engine-core";
import { getTrackGroup } from "../engine-core";
import {
  validCanvasPair,
  validFps,
  validTimebase,
  deriveTimebaseFromFps,
} from "../../settings/load-sequence-repair";
import { DEFAULT_SEQUENCE_SETTINGS } from "../../settings/sequence-settings-model";


// Safe array getter
export function getSelection(p: Project): string[] {
  if (!p?.ui?.selection) return [];
  return Array.isArray(p.ui.selection) ? p.ui.selection : [];
}

export function getTracks(p: Project): Record<string, Track> {
  if (!p?.tracks) return {};
  return p.tracks;
}

export function getClips(p: Project): Record<string, Clip> {
  if (!p?.clips) return {};
  return p.clips;
}

export function getSequences(p: Project): Record<string, Sequence> {
  if (!p?.sequences) return {};
  return p.sequences;
}

export function getRootSequence(p: Project): Sequence | null {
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
export let allClipsSource: Record<string, Clip> | null = null;
export let allClipsCache: Clip[] = [];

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

export type PlayheadIndex = Clip[];

export let playheadIndexClips: Record<string, Clip> | null = null;
export let playheadIndexCache: PlayheadIndex = [];
export let clipAtPlayheadIndexClips: Record<string, Clip> | null = null;
export let clipAtPlayheadIndexTime = Number.NaN;
export let clipAtPlayheadIndexResult: Clip | null = null;

/**
 * Clips eligible to be "the clip at the playhead", sorted ascending by
 * `(display.from, id)`. Transition clips and clips without a display range are
 * excluded — they could never satisfy the containment test, so leaving them out
 * only shortens the scan.
 */
export function clipAtPlayheadIndex(clips: Record<string, Clip>): PlayheadIndex {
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
export const GROUP_ORDER: Record<string, number> = {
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

/** Phase 4 D5: content end — ceil of max `display.to` over clips on the
 * root sequence's tracks (nested-sequence internals excluded). */
export function selectContentEndMs(p: Project): number {
  const seq = getRootSequence(p);
  if (!seq) return 0;
  const rootTracks = new Set(seq.trackIds ?? []);
  let max = 0;
  for (const c of Object.values(getClips(p))) {
    if (!rootTracks.has(c?.trackId)) continue;
    const to = c?.display?.to;
    if (typeof to === "number" && to > max) max = to;
  }
  return max > 0 ? Math.ceil(max) : 0;
}

/** Phase 4 D5 (Option A): effective duration = max(stored, contentEnd),
 * preserving the stored value on empty timelines; 10000 floor when both
 * are absent/zero. Mirrors Rust `effective_duration_ms`. */
export function selectDuration(p: Project): number {
  const content = selectContentEndMs(p);
  const seq = getRootSequence(p);
  const storedRaw = seq?.duration;
  const stored = typeof storedRaw === "number" && Number.isFinite(storedRaw) && storedRaw > 0 ? storedRaw : 0;
  const eff = Math.max(stored, content);
  return eff > 0 ? eff : 10000;
}

export function selectFps(p: Project): number {
  const seq = getRootSequence(p);
  // Batch 4 (D6): one validity table — a valid fps wins; an invalid/missing
  // fps derives from a valid timebase; 30 remains only the no-sequence
  // last resort (load normalization rejects persisted both-invalid pairs,
  // so that state is unreachable for loaded projects).
  const fps = validFps(seq?.fps);
  if (fps !== null) return fps;
  const tb = validTimebase(seq?.timebase);
  if (tb) return tb.value;
  return 30;
}

export function selectCanvasSize(p: Project): { width: number; height: number } {
  const seq = getRootSequence(p);
  // Canonical fallback is the product's portrait 1080x1920, applied to the
  // canvas PAIR as a whole (Batch 4 D6): any missing/invalid part replaces
  // both sides — a portrait project never silently becomes landscape, and
  // a valid landscape pair is preserved verbatim.
  const pair = validCanvasPair(seq?.canvas);
  if (!pair) {
    return { width: DEFAULT_SEQUENCE_SETTINGS.width, height: DEFAULT_SEQUENCE_SETTINGS.height };
  }
  return pair;
}

/** Exact rational timebase; legacy projects derive it from the numeric fps. */
export function selectTimebase(p: Project): { num: number; den: number } {
  const seq = getRootSequence(p);
  const tb = validTimebase(seq?.timebase);
  if (tb) return tb.canonical;
  const fps = validFps(seq?.fps);
  if (fps !== null) return deriveTimebaseFromFps(fps);
  return { num: 30, den: 1 };
}

/** Pixel aspect ratio; square pixels when a legacy project has no value. */
export function selectPixelAspect(p: Project): { num: number; den: number } {
  const par = getRootSequence(p)?.pixelAspect;
  if (par && Number.isInteger(par.num) && Number.isInteger(par.den) && par.num > 0 && par.den > 0) {
    return { num: par.num, den: par.den };
  }
  return { num: 1, den: 1 };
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

/** Phase 4 D5: natural end is the content end (ceil, root-track scoped). */
export function selectNaturalEndMs(p: Project): number {
  return selectContentEndMs(p);
}

// ─── Transitions ─────────────────────────────────────────────────────────────

export function getTransitions(p: Project): Record<string, Transition> {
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
