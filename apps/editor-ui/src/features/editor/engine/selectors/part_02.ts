// Part 2 of the split module (mechanical; logic unchanged).
import { getClips, getRootSequence, getSelection, getTracks, getTransitions, selectActiveClip, selectOrderedTracks } from "./part_01";
import type { Project, Clip, Track, Sequence, KeyframeTrack, TimelineMarker, Transition } from "../engine-core";
import type { ICompactFont } from "../../interfaces/editor";
import { groupFontFamilies } from "../../utils/fonts";
import { isLumetriColorParams, type LumetriColorParams } from "../lumetri-types";
import { isAudioEffectLive } from "../../data/audio-effects";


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

/**
 * Select the Lumetri params from a specific clip's effect list
 */
export function selectLumetriParams(clip: Clip): LumetriColorParams | null {
  const lumetriEffect = clip.appliedEffects?.find((e) => e.kind === "ocx-color-grade");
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
  return clip.appliedEffects?.some((e) => e.kind === "ocx-color-grade") ?? false;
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

export function clipHasLiveAudio(c: Clip | null | undefined): c is Clip {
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
