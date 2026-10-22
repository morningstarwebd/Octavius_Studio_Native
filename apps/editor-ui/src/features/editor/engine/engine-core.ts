/**
 * engine/engine-core.ts — FIXED
 *
 * REVIEW FIXES:
 *   - Reducer now fully aligned with command layer. Every command the builders
 *     can produce is explicitly handled. No "compiles but does nothing" gaps.
 *   - Chose the "plain deep merge" model for UPDATE_CLIP. It handles details,
 *     transform, display, trim, and name — no hidden markers.
 *   - Removed all marker-style sentinel fields (_applyEffect, _trimFrom, etc.)
 *     that the Phase 2 commands.ts was using. Those were structured noise.
 *   - Added explicit APPLY_EFFECT, REMOVE_EFFECT, SET_DISPLAY, UPDATE_TRACK
 *     commands so effect/trim/display intent is unambiguous.
 *   - Opacity is stored as 0–1 in transform.opacity. That is the single
 *     canonical location. details.opacity is not written by the engine.
 *   - beginBatch / endBatch kept for multi-step undo grouping.
 */

// ─── Domain types ─────────────────────────────────────────────────────────────

import type { MediaProbeResult, DecodeStrategy, PersistStatus } from "../media/types";
import type { PreviewGuideState } from "../scene/guides/types";
import { dbg, dbgOnce } from "../utils/debug-logger";
import { setStoreListeners } from "../player/playback-resource-counters";
import {
	markSpan,
	perfProbeEnabled,
	publishPerfSection,
} from "../render/perf-probe";
import {
  computeAvailableOutgoingHandle,
  computeAvailableIncomingHandle,
  clampTransitionDuration,
  MIN_TRANSITION_DURATION_MS,
} from "./transition-overlap";
import { computeTrimEdge } from "./trim-logic";
import { planRippleDelete, applyRippleDeletePlan } from "./ripple-delete";
import type { TransitionParams } from "../transitions/params";
// Single source of truth for keyframe types (spec Requirement 2).
export type { Keyframe, KeyframeTrack, KeyframeHandle, InterpolationType, KeyValue } from "./keyframe-engine";
import type { Keyframe, KeyframeTrack } from "./keyframe-engine";

export interface Project {
  id: string;
  name: string;
  version: number;
  rootSequenceId: string;
  sequences: Record<string, Sequence>;
  tracks: Record<string, Track>;
  clips: Record<string, Clip>;
  assets: Record<string, unknown>;
  effects: Record<string, unknown>;
  transitions: Record<string, Transition>;
  captions: Record<string, unknown>;
  keyframes: Record<string, unknown>;
  markers: Record<string, unknown>;
  ui: UIState;
  // ── Upload/Files State ─────────────────────────────────────────────────────
  uploads: UploadedFile[];
  folders: ProjectFolder[];
  mediaAssets: MediaAsset[];
  showUploadModal: boolean;
  // ── Data State (Fonts) ────────────────────────────────────────────────────
  fonts: FontData[];
  // ── Keyframe State ────────────────────────────────────────────────────────
  keyframesByClip: Record<string, Record<string, KeyframeTrack>>;
  // ── Runtime Refs (non-serializable) ───────────────────────────────────────
  // Phase 4: `playerRef` is gone with the Remotion player — the native clock
  // owns time, mirrored into ui.playheadTime. `sceneMoveableRef` is UI
  // geometry and stays.
  sceneMoveableRef: unknown;
  background: { type: "color" | "image"; value: string };
  viewTimeline: boolean;
  // ── Markers ─────────────────────────────────────────────────────────────────
  timelineMarkers: TimelineMarker[];
  // ── Global Color Grading ──────────────────────────────────────────────────
  globalGrading: GlobalGradingState;
}

export interface GlobalGradingState {
  enabled: boolean;
  params: Record<string, unknown>;
}

export interface UploadedFile {
  id: string;
  fileName: string;
  filePath: string;
  fileSize: number;
  contentType: string;
  type: "video" | "image" | "audio" | "adjustment" | "colormatte";
  objectUrl: string;
  file?: File;
  status: "completed" | "uploading" | "failed";
  progress: number;
  createdAt: number;
  duration?: number;
  width?: number;
  height?: number;
  fps?: number;
  color?: string;
  folderId?: string | null;
  // ── Universal Import System (Phase 2a additive fields) ──
  probe?: MediaProbeResult;
  persistStatus?: PersistStatus;
  assetRef?: string;
  decodeStrategy?: DecodeStrategy;
  // ── Browser Agent native-master (D3) ──
  nativePath?: string;
  sourceUrl?: string;
  licenseStatus?: string;
  licenseUrl?: string;
}

export interface ProjectFolder {
  id: string;
  name: string;
  createdAt: number;
}

export interface MediaAsset {
  id: string;
  name: string;
  kind: "video" | "image" | "audio";
  duration?: number;
  width?: number;
  height?: number;
  fps?: number;
  // ── Universal Import System (Phase 2a additive fields) ──
  probe?: MediaProbeResult;
  persistStatus?: PersistStatus;
  assetRef?: string;
  decodeStrategy?: DecodeStrategy;
  // ── Browser Agent native-master (D3) ──
  nativePath?: string;
  sourceUrl?: string;
  licenseStatus?: string;
  licenseUrl?: string;
}

export interface FontData {
  /** Engine-canonical family name. Mirrors the export snapshot's required
   *  `name` field; UI grouping is derived from this value. */
  name: string;
  postScriptName: string;
  url?: string;
  category?: string;
  /** UI-only thumbnail metadata; stripped by the snapshot writer. */
  preview?: string;
}

// Keyframe/KeyframeTrack are imported from ./keyframe-engine (canonical
// definitions). The previous local duplicates used a divergent interpolation
// union ("ease"/"step") that no runtime code produced or consumed.

export interface Sequence {
  id: string;
  name: string;
  /** Total timeline duration in milliseconds */
  duration: number;
  /** Timeline frame rate — all clips are conformed to this FPS */
  fps: number;
  canvas: { width: number; height: number };
  trackIds: string[];
  background: { type: "color" | "image"; value: string };
}

export interface Track {
  id: string;
  type: "video" | "audio" | "text" | "caption" | "overlay" | "motion-graphic";
  group: "subtitle" | "text" | "video" | "audio";
  name: string;
  order: number;
  locked: boolean;
  muted: boolean;
  hidden: boolean;
  clipIds: string[];
  /**
   * Stable identity for video/audio track pairing (e.g. V2 <-> A2).
   * This is NOT derived from track names — names are a UI concern and may be
   * renamed freely. The pairing is authoritative via pairedTrackId.
   */
  pairedTrackId?: string;
}

/**
 * Origin of an audio clip's source material. Stored on the clip's details as
 * `audioSourceType`. Used to distinguish extracted companions (from video),
 * standalone imports, and future generated/voiceover/imported sources so
 * features like Replace Audio / Relink / Detach can act on the right clips.
 */
export type AudioSourceType =
  | "extracted"
  | "standalone"
  | "generated"
  | "voiceover"
  | "imported";

export interface Clip {
  id: string;
  type: "video" | "audio" | "image" | "text" | "caption" | "transition" | "shape" | "overlay" | "colormatte" | "adjustment" | "motion-graphic";
  trackId: string;
  assetId?: string;
  name: string;
  /** Timeline position in milliseconds — when the clip starts/ends on the timeline */
  display: { from: number; to: number };
  /** Source media position in milliseconds — which part of the source to play */
  trim: { from: number; to: number };
  transform: Transform;
  details: Record<string, unknown>;
  /** Applied effects — each effect has id, kind, params, enabled */
  appliedEffects: AppliedEffect[];
  effectIds: string[];
  keyframeIds: string[];
  metadata?: Record<string, unknown>;
  /** Group ID for linked clips. Clips sharing the same linkGroupId move/enable together. */
  /** True when this clip was created by the rotoscope panel. */
  isRotoscopeSubject?: boolean;
  /** Track id of the source video this rotoscoped subject was derived from. */
  rotoscopeSourceTrackId?: string;
  /** Id of the browser-native matte set persisted in IndexedDB for this clip. */
  rotoscopeMatteSetId?: string;
  /** Monotonic version of the matte set; bumped on every apply/refinement. */
  rotoscopeMatteVersion?: number;
  /** matte quality stamp computed by the editor at apply time */
  rotoscopeMatteQuality?: "clean" | "incomplete";
  linkGroupId?: string;
  /** Source media frame rate (e.g., 24, 30, 60). Used for frame-accurate conform on mixed-FPS timelines. */
  sourceFps?: number;
  /** Original media duration in seconds (before any trim). */
  sourceDuration?: number;
  /**
   * Soft recovery bounds (ms, source time) captured at clip creation.
   * Normal edge-drag trimming may only reveal/hide source within
   * [insertionIn, insertionOut]. Advanced recovery (Shift / "Expand to
   * Master Source") may reach the full hard bound [0, sourceDuration*1000].
   * Defaults: insertionIn = 0, insertionOut = sourceDuration*1000.
   */
  insertionIn?: number;
  /** @see insertionIn — soft upper bound (ms). */
  insertionOut?: number;
  /** Clip label color (e.g. "aqua", "blue", etc.) */
  label?: string;
  /** True if this is a merged compound clip */
  isMerged?: boolean;
  /** Immediate children of this merge (originals or other merged clips) */
  mergedClipData?: Clip[];
}

export interface Transform {
  x: number;
  y: number;
  scaleX: number;
  scaleY: number;
  rotate: number;
  /** 0–1. This is the single canonical opacity location. Never write to details.opacity. */
  opacity: number;
  flipX: boolean;
  flipY: boolean;
  /** 0–1 normalized anchor X for rotation/scale pivot. 0.5 = center. */
  anchorX: number;
  /** 0–1 normalized anchor Y for rotation/scale pivot. 0.5 = center. */
  anchorY: number;
}

// ─── Transition Types ────────────────────────────────────────────────────────

export type TransitionPlacement = "IN" | "OUT" | "BETWEEN";

export interface Transition {
  id: string;
  kind: string;
  outgoingClipId: string;
  incomingClipId: string | null;  // null = edge transition (fade in/out)
  /** Explicit placement: IN (clip entrance), OUT (clip exit), BETWEEN (two clips). */
  placement: TransitionPlacement;
  durationMs: number;
  alignment: "center" | "start" | "end";
  easing: "linear" | "ease-in" | "ease-out" | "ease-in-out" | "ease-in-out-cubic";
  params: TransitionParams;
  reverse: boolean;
  handles: {
    leftAvailableMs: number;
    rightAvailableMs: number;
    warning: boolean;
  };
}

/**
 * A source for one side of a transition.
 * - clip: a real timeline clip
 * - black: a solid black background (used for IN/OUT edge transitions)
 * Never represent black as a fake Clip object — keep it explicit.
 */
export type TransitionSource =
  | { type: "clip"; clip: Clip }
  | { type: "black" };

/**
 * Compute the timeline interval [start, end) a transition occupies.
 *
 * - IN:  clip.from .. clip.from + duration
 * - OUT: clip.to - duration .. clip.to
 * - BETWEEN: centered/start/end around the cut point (outgoing.display.to)
 *
 * This is the single place that maps placement + alignment to a timeline
 * interval. Used by the overlap validation and (indirectly) the renderer.
 */
export function transitionIntervalMs(
  placement: TransitionPlacement,
  alignment: "center" | "start" | "end",
  durationMs: number,
  outgoing: Clip,
  incoming?: Clip | null,
): { start: number; end: number } {
  if (placement === "IN") {
    return { start: outgoing.display.from, end: outgoing.display.from + durationMs };
  }
  if (placement === "OUT") {
    return { start: outgoing.display.to - durationMs, end: outgoing.display.to };
  }
  // BETWEEN
  const cut = outgoing.display.to;
  if (alignment === "start") {
    return { start: cut, end: cut + durationMs };
  }
  if (alignment === "end") {
    return { start: cut - durationMs, end: cut };
  }
  const half = durationMs / 2;
  return { start: cut - half, end: cut + half };
}

/**
 * PREVIEW_FIX Phase 6 — visual-only video-transition targets.
 *
 * A video transition must only attach to visual clips (video/image — the
 * media-backed types the renderer composites). An audio clip selected while
 * the playhead sits over a video clip must never receive the transition.
 */
export function isVisualTransitionTarget(
  clip: Pick<Clip, "type"> | null | undefined,
): boolean {
  return !!clip && (clip.type === "video" || clip.type === "image");
}

/**
 * Prefer the explicitly selected clip when it is visual; otherwise fall back
 * to the visual clip at the playhead. Returns null when neither is visual —
 * callers must show "Select a video clip" instead of writing a transition.
 */
export function resolveVisualTransitionTarget<TClip extends Pick<Clip, "type">>(
  activeClip: TClip | null | undefined,
  playheadClip: TClip | null | undefined,
): TClip | null {
  if (activeClip && (activeClip.type === "video" || activeClip.type === "image")) return activeClip;
  if (playheadClip && (playheadClip.type === "video" || playheadClip.type === "image")) return playheadClip;
  return null;
}

// ─── Marker Types ───────────────────────────────────────────────────────────

export type MarkerColor = "color1" | "color2" | "color3" | "color4" | "color5" | "color6" | "color7" | "color8" | "color9" | "color10";

export interface TimelineMarker {
  id: string;
  timeMs: number;
  endTimeMs?: number;
  label: string;
  color: MarkerColor;
  type: "sequence" | "clip";
  clipId?: string;
  notes?: string;
}

export interface UIState {
  selection: string[];
  activeTrackId?: string;
  playheadTime: number;
  /** Whether the timeline is currently playing. Drives the live and cached video paths. */
  isPlaying: boolean;
  /** Playback rate multiplier (0.5, 1, 2, 4). */
  playbackRate: number;
  /** Optional Mark In (work-area start) in ms. When set with markOut, playback and export honor the range. */
  markIn: number | null;
  /** Optional Mark Out (work-area end) in ms. When set with markIn, playback and export honor the range. */
  markOut: number | null;
  zoom: number;
  scrollX: number;
  scrollY: number;
  timelineVisible: boolean;
  // ── Layout State ───────────────────────────────────────────────────────────
  activeMenuItem: string | null;
  showMenuItem: boolean;
  showControlItem: boolean;
  showToolboxItem: boolean;
  activeToolboxItem: string | null;
  floatingControl: string | null;
  drawerOpen: boolean;
  controItemDrawerOpen: boolean;
  typeControlItem: string;
  labelControlItem: string;
  // ── Crop State ──────────────────────────────────────────────────────────────
  cropTarget: string | null;
  cropArea: [number, number, number, number];
  cropSrc: string;
  cropElement: string | null;
  cropFileLoading: boolean;
  cropStep: number;
  cropScale: number;
  cropSize: { width: number; height: number };
  // ── Download State ───────────────────────────────────────────────────────────
  projectId: string;
  exporting: boolean;
  exportType: "json" | "mp4";
  exportProgress: number;
  exportOutput: { url: string; type: string } | null;
  displayProgressModal: boolean;
  exportStage: string;
  exportDetail: string;
  exportElapsedMs: number;
  exportEstimatedMs: number;
  exportTotalFrames: number;
  exportCurrentFrame: number;
  // ── Folder State ───────────────────────────────────────────────────────────
  valueFolder: string;
  folderVideos: unknown[];
  // ── Tool State ───────────────────────────────────────────────────────────
  activeTool: "select" | "trackSelect" | "rippleEdit" | "razor" | "pen" | "rectangle" | "hand" | "text";
  // ── Scopes State ──────────────────────────────────────────────────────────
  showVideoScopes: boolean;
  // ── Workspace State ─────────────────────────────────────────────────────
  workspace: "edit" | "color";
  // Rotoscope integration
  rotoscopePanelOpen: boolean;
  sendTextBehindRotoscopeSubject: boolean;
  rotoscopePanelPosition?: { x: number; y: number };
  // Audio Graph integration
  audioGraphPanelOpen: boolean;
  audioGraphPanelPosition?: { x: number; y: number };
  // Preview guide overlays (composition, aspect, safe zones, custom PNG)
  guides: PreviewGuideState;
}

export interface AppliedEffect {
  id: string;
  kind: string;
  params: Record<string, unknown>;
  enabled: boolean;
}

// ─── Mask Types ─────────────────────────────────────────────────────────────

export type MaskType = "oval" | "rectangle" | "custom";
export type MaskShape = "circle" | "ellipse" | "rect" | "polygon";

export interface MaskPoint {
  x: number;
  y: number;
  /** Bezier handle going INTO this point (from the previous segment) */
  handleIn?: { x: number; y: number };
  /** Bezier handle going OUT of this point (towards the next segment) */
  handleOut?: { x: number; y: number };
}

export interface Mask {
  id: string;
  name: string;
  enabled: boolean;
  type: MaskType;
  // Shape parameters
  shape: MaskShape;
  // For oval/ellipse
  centerX: number;
  centerY: number;
  radiusX: number;
  radiusY: number;
  // For rectangle
  x: number;
  y: number;
  width: number;
  height: number;
  cornerRadius: number;
  // For custom (pen tool)
  points: MaskPoint[];
  closed: boolean;
  // Mask properties
  feather: number;
  opacity: number;
  expansion: number;
  inverted: boolean;
}

export interface CustomMaskSegment {
  x: number;
  y: number;
  type: "line" | "curve";
  cp1x?: number;
  cp1y?: number;
  cp2x?: number;
  cp2y?: number;
}

export interface ClipMasks {
  masks: Mask[];
  activeMaskId: string | null;
}

// ─── ID generation ─────────────────────────────────────────────────────────────

let idCounter = 0;
export function nanoid(): string {
  if (typeof crypto !== "undefined" && crypto.randomUUID) {
    return crypto.randomUUID().replace(/-/g, "").slice(0, 21);
  }
  return `id_${Date.now()}_${++idCounter}_${Math.random().toString(36).slice(2, 9)}`;
}

/**
 * Mint a collision-resistant id for an EFFECT INSTANCE.
 *
 * The retired sites minted `${kind}_${Date.now()}`. Two effects created
 * inside the same millisecond therefore shared an id — and the engine's
 * `UPDATE_EFFECT` reducer drops an effect whose id already exists, so the
 * user's second effect was silently lost.
 *
 * The instance id is also the keyframe address (`effect.{id}.{paramPath}`),
 * the removal key and the export identity, so it must stay stable for the
 * life of the instance.
 *
 * The `effect_` prefix is deliberate: the adjustment module owns instances
 * whose id starts with `{kind}_` (see `adjustment-effects.ts`), so a generic
 * effect must NOT carry that prefix — otherwise an adjustment write can
 * capture and rewrite an unrelated generic effect of the same kind.
 *
 * The `factory` parameter makes the id deterministic in tests.
 */
export function newEffectId(kind: string, factory: () => string = nanoid): string {
  return `effect_${kind}_${factory()}`;
}

// ─── Factories ────────────────────────────────────────────────────────────────

export function createEmptyProject(overrides?: Partial<Project>): Project {
  const seqId = nanoid();
  
  const videoTrack = createTrack("video", { name: "V1", order: 0 });
  const audioTrack = createTrack("audio", { name: "A1", order: 1 });

  // Pair V1 <-> A1 by stable track identity (NOT by name — names are UI).
  videoTrack.pairedTrackId = audioTrack.id;
  audioTrack.pairedTrackId = videoTrack.id;
  
  const seq: Sequence = {
    id: seqId,
    name: "Main",
    duration: 10000,
    fps: 30,
    canvas: { width: 1080, height: 1920 },
    trackIds: [videoTrack.id, audioTrack.id], // Video above, Audio at bottom
    background: { type: "color", value: "#000000" },
  };
  
  return {
    id: nanoid(),
    name: "Untitled Project",
    version: 1,
    rootSequenceId: seqId,
    sequences: { [seqId]: seq },
    tracks: { [videoTrack.id]: videoTrack, [audioTrack.id]: audioTrack },
    clips: {},
    assets: {},
    effects: {},
    transitions: {},
    captions: {},
    keyframes: {},
    markers: {},
    ui: {
      selection: [],
      playheadTime: 0,
      isPlaying: false,
      playbackRate: 1,
      markIn: null,
      markOut: null,
      zoom: 0.1,
      scrollX: 0,
      scrollY: 0,
      timelineVisible: true,
      activeMenuItem: null,
      showMenuItem: false,
      showControlItem: false,
      showToolboxItem: false,
      activeToolboxItem: null,
      floatingControl: null,
      drawerOpen: false,
      controItemDrawerOpen: false,
      typeControlItem: "",
      labelControlItem: "",
      cropTarget: null,
      cropArea: [0, 0, 0, 0],
      cropSrc: "",
      cropElement: null,
      cropFileLoading: false,
      cropStep: 0,
      cropScale: 1,
      cropSize: { width: 0, height: 0 },
      projectId: "",
      exporting: false,
      exportType: "mp4",
      exportProgress: 0,
      exportOutput: null,
      displayProgressModal: false,
      exportStage: "",
      exportDetail: "",
      exportElapsedMs: 0,
      exportEstimatedMs: 0,
      exportTotalFrames: 0,
      exportCurrentFrame: 0,
      valueFolder: "",
      folderVideos: [],
      showVideoScopes: false,
      activeTool: "select",
      workspace: "edit",
      rotoscopePanelOpen: false,
      sendTextBehindRotoscopeSubject: false,
      audioGraphPanelOpen: false,
      guides: {
        visible: true,
        composition: {
          enabled: false,
          type: "none",
          opacity: 0.55,
          lineWidth: 1,
          color: "rgba(255,255,255,0.85)",
        },
        aspectRatio: {
          enabled: false,
          preset: null,
          ratio: null,
          customRatio: null,
          maskOpacity: 0.45,
          borderEnabled: true,
        },
        safeZone: {
          enabled: false,
          presetId: null,
          visibleKinds: { action: true, title: true, subtitle: false, platform: false },
          opacity: 0.55,
        },
        customOverlay: {
          enabled: false,
          assetId: null,
          opacity: 1,
          scale: 1,
          position: { x: 0.5, y: 0.5 },
        },
      },
    },
    uploads: [],
    folders: [],
    mediaAssets: [],
    showUploadModal: false,
    fonts: [],
    keyframesByClip: {},
    sceneMoveableRef: null,
    background: { type: "color", value: "transparent" },
    viewTimeline: true,
    timelineMarkers: [],
    globalGrading: {
      enabled: false,
      params: {},
    },
    ...overrides,
  };
}

export function createTrack(type: Track["type"], overrides?: Partial<Track>): Track {
  const group: Track["group"] = type === "caption" ? "subtitle" 
    : type === "text" ? "text" 
    : type === "video" || type === "overlay" ? "video" 
    : type === "motion-graphic" ? "video"
    : "audio";
  
  const prefix = group === "subtitle" ? "S" : group === "text" ? "T" : group === "video" ? "V" : "A";
  const trackNumber = overrides?.name ? parseInt(overrides.name.replace(prefix, '')) || 1 : 1;
  
  return {
    id: nanoid(),
    type,
    group,
    name: `${prefix}${trackNumber}`,
    order: overrides?.order ?? 0,
    locked: false,
    muted: false,
    hidden: false,
    clipIds: [],
    ...overrides,
  };
}

/**
 * Clamp a playhead position so it never exceeds the project's actual content.
 *
 * Upper bound = min(seq.duration, naturalEndMs), where naturalEndMs is the
 * max clip `display.to` across all clips in the project.  When no clips
 * exist (early init before content is loaded), falls back to seq.duration
 * so the playhead isn't locked to 0.
 *
 * Every playhead write path MUST funnel through this helper — the reducer,
 * LOAD_PROJECT, and the legacy adapter — to guarantee a single source of
 * truth for the "last playable content frame" boundary.
 */
export function clampPlayheadToContent(project: Project, timeMs: number): number {
  const seq = project.sequences[project.rootSequenceId];
  const seqDuration = seq?.duration ?? 10000;
  const clipValues = Object.values(project.clips ?? {});
  const naturalEnd = clipValues.length > 0
    ? Math.max(...clipValues.map(c => c?.display?.to ?? 0))
    : 0;
  // When timeline is empty, allow free playhead movement — don't lock to 10s.
  // User can scrub anywhere to inspect time; timeline will extend visually.
  if (clipValues.length === 0 || naturalEnd === 0) {
    return Math.max(0, timeMs);
  }
  const upperBound = Math.min(seqDuration, naturalEnd);
  return Math.max(0, Math.min(upperBound, timeMs));
}

// ── Track type validation for clip moves ──
const CLIP_TYPE_TO_TRACK_GROUP: Record<string, Track["group"]> = {
  video: "video",
  image: "video",
  audio: "audio",
  text: "text",
  caption: "subtitle",
  overlay: "video",
  shape: "video",
  transition: "video",
  colormatte: "video",
  adjustment: "video",
  "motion-graphic": "video",
};

export function validateClipMoveToTrack(clipType: string, targetTrackGroup: Track["group"]): boolean {
  const requiredGroup = CLIP_TYPE_TO_TRACK_GROUP[clipType];
  return requiredGroup === targetTrackGroup;
}

export function getTrackGroup(track: { type: string; group?: string }): Track["group"] {
  if (track.group === "subtitle" || track.group === "text" || track.group === "video" || track.group === "audio") {
    return track.group;
  }
  return track.type === "audio" ? "audio" : track.type === "caption" ? "subtitle" : track.type === "text" ? "text" : "video";
}

/**
 * Get all clip IDs that belong to the same link group as the given clip.
 * Returns an array containing just the clipId if the clip is not linked.
 */
export function getLinkedClipIds(state: { clips: Record<string, Clip> }, clipId: string): string[] {
  const clip = state.clips[clipId];
  if (!clip || !clip.linkGroupId) return [clipId];
  const groupId = clip.linkGroupId;
  return Object.values(state.clips)
    .filter((c) => c.linkGroupId === groupId)
    .map((c) => c.id);
}

// ─── Commands ─────────────────────────────────────────────────────────────────
// Every command must be explicitly handled in the reducer below.
// No command may rely on sentinel/marker fields in details.

export type EditorCommand =
  // Track commands
  | { type: "ADD_TRACK";    payload: { track: Track } }
  | { type: "REMOVE_TRACK"; payload: { trackId: string } }
  | { type: "UPDATE_TRACK"; payload: { trackId: string; locked?: boolean; muted?: boolean; hidden?: boolean; name?: string; order?: number; pairedTrackId?: string } }
  | { type: "INSERT_TRACK_ABOVE"; payload: { sourceTrackId: string } }
  | { type: "INSERT_TRACK_BELOW"; payload: { sourceTrackId: string } }
  | { type: "CLONE_CLIP_TO_NEW_LANE"; payload: { clipId: string; position: "above" | "below" } }

  // Clip CRUD
  | { type: "ADD_CLIP";    payload: { clip: Clip; trackId?: string } }
  | { type: "DELETE_CLIP"; payload: { clipIds: string[] } }
  | { type: "MOVE_CLIP";   payload: { clipId: string; newStart: number; newTrackId?: string } }
  | { type: "CLEAR_ALL";  payload?: undefined }

  // Split and clone
  | { type: "SPLIT_CLIP"; payload: { clipId: string; splitTimeMs: number } }
  | { type: "CLONE_CLIP"; payload: { clipId: string } }

  // Link/Unlink groups
  | { type: "LINK_CLIPS"; payload: { clipIds: string[] } }
  | { type: "UNLINK_CLIPS"; payload: { clipIds: string[] } }

  // Merge/Unmerge compound clips
  | { type: "MERGE_CLIPS"; payload: { clipIds: string[] } }
  | { type: "UNMERGE_CLIP"; payload: { clipId: string } }

  // Clip property updates — plain deep merge, no markers
  | {
      type: "UPDATE_CLIP";
      payload: {
        clipId: string;
        details?: Record<string, unknown>;
        transform?: Partial<Transform>;
        display?: { from?: number; to?: number };
        trim?: { from?: number; to?: number };
        name?: string;
        appliedEffects?: AppliedEffect[];
      };
    }

  // Explicit trim command (timeline drag handles)
  | { type: "TRIM_CLIP"; payload: { clipId: string; display: { from: number; to: number }; trim?: { from: number; to: number } } }

  // Edge-trim command — non-destructive source recovery + ripple.
  // `newTrim` is the desired source in/out after the drag (already shifted on
  // the dragged edge). The reducer clamps to the soft or hard bound, recomputes
  // display, applies linked-AV sync, and (when ripple) shifts all downstream
  // clips across every track. Transitions touching the clip are shrunk to fit
  // the new available handles (never grown).
  | { type: "TRIM_CLIP_EDGE"; payload: {
      clipId: string;
      edge: "left" | "right";
      newTrim: { from: number; to: number };
      ripple: boolean;
      recovery?: "soft" | "full";
    } }

  // Explicit effect commands
  | { type: "APPLY_EFFECT";  payload: { clipId: string; effect: AppliedEffect } }
  | { type: "REMOVE_EFFECT"; payload: { clipId: string; effectId: string } }
  | { type: "UPDATE_EFFECT"; payload: { clipId: string; effectId: string; params: Record<string, unknown> } }
  | { type: "TOGGLE_EFFECT"; payload: { clipId: string; effectId: string; enabled: boolean } }

  // Transition commands
  | { type: "APPLY_TRANSITION"; payload: { outgoingClipId: string; incomingClipId: string | null; kind: string; durationMs: number; transitionId?: string; alignment?: "center" | "start" | "end"; easing?: Transition["easing"]; params?: TransitionParams; reverse?: boolean; placement?: TransitionPlacement } }
  | { type: "REMOVE_TRANSITION"; payload: { transitionId: string } }
  | { type: "UPDATE_TRANSITION"; payload: { transitionId: string; changes: Partial<Pick<Transition, "durationMs" | "alignment" | "easing" | "params" | "reverse">> } }

  // UI state
  | { type: "SET_SELECTION"; payload: { clipIds: string[] } }
  | { type: "SET_PLAYHEAD";  payload: { timeMs: number } }
  | { type: "SET_PLAYING"; payload: { playing: boolean } }
  | { type: "SET_PLAYBACK_RATE"; payload: { rate: number } }
  | { type: "SET_MARK_IN"; payload: { timeMs: number | null } }
  | { type: "SET_MARK_OUT"; payload: { timeMs: number | null } }
  | { type: "CLEAR_MARKS"; payload: Record<string, never> }
  | { type: "SET_ZOOM";      payload: { zoom: number } }
  | { type: "SET_SCROLL";    payload: { scrollX?: number; scrollY?: number } }

  // Canvas
  | { type: "SET_CANVAS"; payload: { width: number; height: number } }
  | { type: "SET_FPS"; payload: { fps: number } }

  // History
  | { type: "UNDO" }
  | { type: "REDO" }

  // Clip label
  | { type: "SET_CLIP_LABEL"; payload: { clipId: string; label: string | undefined } }

  // Bulk load
  | { type: "LOAD_PROJECT";  payload: { project: Project } }

  // ── Layout State Commands ─────────────────────────────────────────────────
  | { type: "SET_LAYOUT"; payload: {
      activeMenuItem?: string | null;
      showMenuItem?: boolean;
      showControlItem?: boolean;
      showToolboxItem?: boolean;
      activeToolboxItem?: string | null;
      floatingControl?: string | null;
      drawerOpen?: boolean;
      controItemDrawerOpen?: boolean;
      typeControlItem?: string;
      labelControlItem?: string;
      showVideoScopes?: boolean;
      workspace?: "edit" | "color";
    }}

  // ── Global Grading Commands ─────────────────────────────────────────────
  | { type: "SET_GLOBAL_GRADING"; payload: {
      enabled?: boolean;
      params?: Record<string, unknown>;
    }}
  // ─── Rotoscope Commands ────────────────────────────────────────────────────────
  | { type: "SET_ROTOSCOPE_PANEL_OPEN"; payload: { open: boolean } }
  | { type: "SET_ROTOSCOPE_PANEL_POSITION"; payload: { x: number; y: number } }
  | { type: "SET_TEXT_BEHIND_ROTOSCOPE"; payload: { enabled: boolean } }
  | { type: "SET_CLIP_ROTOSCOPE_FLAGS"; payload: { clipId: string; isRotoscopeSubject?: boolean; rotoscopeSourceTrackId?: string | null; rotoscopeMatteSetId?: string | null; rotoscopeMatteVersion?: number | null; rotoscopeMatteQuality?: "clean" | "incomplete" | null } }
  | { type: "SET_AUDIO_GRAPH_PANEL_OPEN"; payload: { open: boolean } }
  | { type: "SET_AUDIO_GRAPH_PANEL_POSITION"; payload: { x: number; y: number } }

  // ── Crop State Commands ────────────────────────────────────────────────────
  | { type: "SET_CROP_TARGET"; payload: { target: string | null } }
  | { type: "SET_CROP_AREA"; payload: { area: [number, number, number, number] } }
  | { type: "SET_CROP_SRC"; payload: { src: string } }
  | { type: "SET_CROP_ELEMENT"; payload: { element: string | null } }
  | { type: "SET_CROP_STATE"; payload: {
      fileLoading?: boolean;
      step?: number;
      scale?: number;
      size?: { width: number; height: number };
    }}
  | { type: "CLEAR_CROP"; payload?: undefined }

  // ── Download State Commands ───────────────────────────────────────────────
  | { type: "SET_EXPORT_STATE"; payload: {
      projectId?: string;
      exporting?: boolean;
      exportType?: "json" | "mp4";
      exportProgress?: number;
      exportOutput?: { url: string; type: string } | null;
      displayProgressModal?: boolean;
      exportStage?: string;
      exportDetail?: string;
      exportElapsedMs?: number;
      exportEstimatedMs?: number;
      exportTotalFrames?: number;
      exportCurrentFrame?: number;
    }}

  // ── Folder State Commands ─────────────────────────────────────────────────
  | { type: "SET_FOLDER_STATE"; payload: {
      valueFolder?: string;
      folderVideos?: unknown[];
    }}

  // ── Tool Commands ─────────────────────────────────────────────────────────
  | { type: "SET_TOOL"; payload: { tool: "select" | "trackSelect" | "rippleEdit" | "razor" | "pen" | "rectangle" | "hand" | "text" } }

  // ── Upload/Files Commands ────────────────────────────────────────────────
  | { type: "ADD_UPLOAD"; payload: { upload: UploadedFile } }
  | { type: "UPDATE_UPLOAD"; payload: { id: string; patch: Partial<UploadedFile> } }
  | { type: "REMOVE_UPLOAD"; payload: { id: string } }
  | { type: "CLEAR_UPLOADS"; payload?: undefined }
  | { type: "ADD_FOLDER"; payload: { folder: ProjectFolder } }
  | { type: "REMOVE_FOLDER"; payload: { id: string } }
  | { type: "RENAME_FOLDER"; payload: { id: string; name: string } }
  | { type: "MOVE_FILE_TO_FOLDER"; payload: { fileId: string; folderId: string | null } }
  | { type: "ADD_MEDIA_ASSET"; payload: { asset: MediaAsset } }
  | { type: "SET_UPLOAD_MODAL"; payload: { show: boolean } }

  // ── Data State (Fonts) Commands ───────────────────────────────────────────
  | { type: "SET_FONTS"; payload: { fonts: FontData[] } }

  // ── Keyframe State Commands ───────────────────────────────────────────────
  | { type: "SET_KEYFRAME_TRACK"; payload: { clipId: string; property: string; track: KeyframeTrack } }
  | { type: "REMOVE_KEYFRAME_TRACK"; payload: { clipId: string; property: string } }
  | { type: "CLEAR_KEYFRAMES_FOR_CLIP"; payload: { clipId: string } }

  // ── Runtime Refs Commands ────────────────────────────────────────────────
  // Phase 3: SET_PLAYER_REF removed with the Remotion player.
  | { type: "SET_SCENE_MOVEABLE_REF"; payload: { ref: unknown } }
  | { type: "SET_BACKGROUND"; payload: { background: { type: "color" | "image"; value: string } } }
  | { type: "SET_VIEW_TIMELINE"; payload: { visible: boolean } }

  // ── Marker Commands ─────────────────────────────────────────────────────────
  | { type: "ADD_MARKER"; payload: { marker: TimelineMarker } }
  | { type: "REMOVE_MARKER"; payload: { id: string } }
  | { type: "UPDATE_MARKER"; payload: { id: string; updates: Partial<TimelineMarker> } }
  | { type: "MOVE_MARKER"; payload: { id: string; timeMs: number } }
  | { type: "CLEAR_MARKERS"; payload?: undefined }

  // ── Preview Cache Commands ───────────────────────────────────────────────
  | { type: "APPLY_SEGMENT_CACHE"; payload: { clipIds: string[]; cacheId: string; compositionHash: string } }
  | { type: "INVALIDATE_SEGMENT_CACHE"; payload: { clipIds: string[] } }

  // ── Preview Guide Overlays (UI-only, never in export) ──────────────────
  | { type: "SET_GUIDES"; payload: { visible?: boolean; composition?: Partial<PreviewGuideState["composition"]>; aspectRatio?: Partial<PreviewGuideState["aspectRatio"]>; safeZone?: { enabled?: boolean; presetId?: string | null; visibleKinds?: Partial<Record<import("../scene/guides/types").SafeZoneKind, boolean>>; opacity?: number }; customOverlay?: Partial<PreviewGuideState["customOverlay"]> } }

  // ── Ripple Delete (canonical timeline primitive) ───────────────────────
  | { type: "RIPPLE_DELETE"; payload: { regions: { from: number; to: number }[]; scope: { mode: "all-unlocked" } | { mode: "selected-tracks"; trackIds: string[] }; preserveLinkedSync?: boolean } };

// ─── History ──────────────────────────────────────────────────────────────────

interface HistoryEntry {
  before: Project;
  command: EditorCommand;
  description?: string;
}

// Web-build undo cap, pinned by tests/history-depth-contract.test.ts (Lock 2).
// Native authority uses 120 (octavius-core history.rs, user decision 2026-09-19).
// Change neither without a plan amendment.
export const MAX_HISTORY = 10;

// ── Store dispatch-cost telemetry (playback-stall hunt) ─────────────────────
// composition renderMs proved React render is ~1-4ms while FRAME SKIP is
// 57-177ms. The next candidates are (a) the SET_PLAYHEAD store cascade — every
// dispatch synchronously runs the reducer PLUS every listener (one per
// useEngineSelector component + direct subscribers) — and (b) the media clock.
// This block measures the FULL synchronous dispatch cost (reducer + all
// listeners) and the active listener count, summed into a 1s window summary
// logged only while playback actually dispatches (heavy traffic).
const _storePerf = {
  listeners: 0,
  playheadCount: 0,
  playheadMs: 0,
  playheadMax: 0,
  otherCount: 0,
  otherMax: 0,
  playheadWake: 0,
  windowStart: performance.now(),
};
// Phase 0 attribution: per-LISTENER cost, so a 150ms block names the subscriber
// that produced it instead of only being counted in the dispatch total. Gated
// by the probe (off by default); keyed by listener NAME so two components using
// the same selector aggregate into one honest row.
interface ListenerCostRow {
  calls: number;
  totalMs: number;
  maxMs: number;
}
const _listenerCost = new Map<string, ListenerCostRow>();
function _recordListenerCost(name: string, ms: number): void {
  let row = _listenerCost.get(name);
  if (!row) {
    row = { calls: 0, totalMs: 0, maxMs: 0 };
    _listenerCost.set(name, row);
  }
  row.calls += 1;
  row.totalMs += ms;
  if (ms > row.maxMs) row.maxMs = ms;
}
const _TOP_LISTENERS = 8;
function _publishListenerCost(): void {
  if (_listenerCost.size === 0) return;
  const rows = [..._listenerCost.entries()]
    .map(([name, row]) => ({
      name,
      calls: row.calls,
      totalMs: Math.round(row.totalMs * 100) / 100,
      maxMs: Math.round(row.maxMs * 100) / 100,
    }))
    .sort((a, b) => b.totalMs - a.totalMs)
    .slice(0, _TOP_LISTENERS);
  _listenerCost.clear();
  publishPerfSection("store-listeners", {
    trackedNames: rows.length,
    top: rows,
  });
}

/**
 * The 1-second window is flushed BY a dispatch, which means the final window
 * of a burst is never published: playback stops, no further dispatch arrives,
 * and the most interesting window — the one where the stutter happened — stays
 * unpublished forever.
 *
 * While the probe is armed, a matching interval flushes the window so the last
 * one is never lost. It is installed lazily on the first armed dispatch and
 * tears ITSELF down on the first tick after the probe is disarmed, so nothing
 * survives disarm and nothing exists at all in normal play.
 */
let _perfFlushTimer: ReturnType<typeof setInterval> | null = null;
function _syncPerfFlushTimer(): void {
  if (_perfFlushTimer !== null) return;
  if (typeof setInterval !== "function") return;
  _perfFlushTimer = setInterval(() => {
    if (!perfProbeEnabled()) {
      if (_perfFlushTimer !== null) {
        clearInterval(_perfFlushTimer);
        _perfFlushTimer = null;
      }
      return;
    }
    _tickStorePerf();
  }, 1000);
}

function _tickStorePerf(): void {
  const now = performance.now();
  if (now - _storePerf.windowStart < 1000) return;
  _storePerf.windowStart = now;
  // Loop-degradation accounting (Issue 2): publish live store-listener count.
  try {
    setStoreListeners(_storePerf.listeners);
  } catch {
    /* ignore */
  }
  if (_storePerf.playheadCount > 0) {
    dbg("store", "STORE WINDOW SUMMARY", {
      playheadDispatches: _storePerf.playheadCount,
      playheadAvgMs: (_storePerf.playheadMs / _storePerf.playheadCount).toFixed(2),
      playheadMaxMs: +_storePerf.playheadMax.toFixed(2),
      otherDispatches: _storePerf.otherCount,
      otherMaxMs: +_storePerf.otherMax.toFixed(2),
      activeListeners: _storePerf.listeners,
      playheadWake: _storePerf.playheadWake,
    });
  }
  _storePerf.playheadCount = 0;
  _storePerf.playheadMs = 0;
  _storePerf.playheadMax = 0;
  _storePerf.otherCount = 0;
  _storePerf.otherMax = 0;
  _storePerf.playheadWake = 0;
  // Phase 0: flush the per-listener attribution on the same 1s boundary as the
  // dispatch totals, so one snapshot has both "how long" and "who".
  if (perfProbeEnabled()) _publishListenerCost();
}
function _bumpStorePerf(type: string, ms: number): void {
  if (type === "SET_PLAYHEAD") {
    _storePerf.playheadCount++;
    _storePerf.playheadMs += ms;
    if (ms > _storePerf.playheadMax) _storePerf.playheadMax = ms;
  } else {
    _storePerf.otherCount++;
    if (ms > _storePerf.otherMax) _storePerf.otherMax = ms;
  }
  // Window bridge for the FRAME SKIP console lines (debug-logger reads this)
  if (typeof window !== "undefined") {
    (window as any).__storePerf = {
      playheadAvg:
        _storePerf.playheadCount > 0
          ? _storePerf.playheadMs / _storePerf.playheadCount
          : 0,
      playheadMax: _storePerf.playheadMax,
      playheadCount: _storePerf.playheadCount,
      listeners: _storePerf.listeners,
      playheadWake: _storePerf.playheadWake,
    };
  }
  if (type === "SET_PLAYHEAD" && ms > 10) {
    // First heavy dispatch of the session — proves the peak per-call cost
    dbgOnce("store", `SET_PLAYHEAD dispatch took ${ms.toFixed(1)}ms`, { ms });
  }
  _tickStorePerf();
}

// Boot banner — proves on a fresh bundle that the store probe is loaded, so a
// hard-reload test can never silently run stale code again.
if (typeof window !== "undefined") {
  dbgOnce("store", "STORE TELEMETRY ACTIVE");
}

// ─── Store ────────────────────────────────────────────────────────────────────

// ── Editor commands that structurally mutate the timeline ───────────────────
// Used for (a) the edit-driven media warm-up and (b) the play-start reactivity
// gate that gives a freshly-mutated timeline a ~100ms stabilization window
// after a split/trim/move/delete before playback begins. SET_PLAYHEAD is NOT
// here: playhead changes are playback churn, not structure.
export const EDIT_MUTATION_COMMANDS: ReadonlySet<string> = new Set([
  "SPLIT_CLIP", "TRIM_CLIP", "TRIM_CLIP_EDGE", "MOVE_CLIP", "CLONE_CLIP", "CLONE_CLIP_TO_NEW_LANE",
  "DELETE_CLIP", "ADD_CLIP", "UPDATE_CLIP", "LINK_CLIPS", "UNLINK_CLIPS",
  "MERGE_CLIPS", "UNMERGE_CLIP", "ADD_TRACK", "REMOVE_TRACK", "UPDATE_TRACK",
  "INSERT_TRACK_ABOVE", "INSERT_TRACK_BELOW", "APPLY_TRANSITION", "REMOVE_TRANSITION",
  "APPLY_EFFECT", "REMOVE_EFFECT", "TOGGLE_EFFECT", "RIPPLE_DELETE", "UNDO", "REDO", "LOAD_PROJECT",
]);

type StoreListener = (state: Project, command: EditorCommand | null) => void;

/** Per-subscription metadata. The name is what Phase 0 attribution reports. */
export interface SubscribeOptions {
	/**
	 * Skip playhead-only notifications. Defaults to `true` for every listener
	 * (see the `SET_PLAYHEAD` cascade note in `dispatch`).
	 */
	skipPlayhead?: boolean;
	/**
	 * Label for this subscription, used ONLY by the dev-gated perf probe to
	 * attribute dispatch cost to a component. Defaults to `"anonymous"`.
	 */
	name?: string;
}

interface ListenerEntry {
	name: string;
}

class EngineStore {
  private state: Project;
  private past: HistoryEntry[] = [];
  private future: EditorCommand[] = [];
  /**
   * Listeners keyed by function identity (a Set's uniqueness) with the
   * attribution metadata as the value. A `Map` rather than a `Set` purely so
   * `dispatch` can name the listener it is timing.
   */
  private listeners = new Map<StoreListener, ListenerEntry>();
  private playheadSkip = new Set<StoreListener>();
  private batchDepth = 0;
  private batchBefore: Project | null = null;

  constructor(initialState?: Project) {
    this.state = initialState ?? createEmptyProject();
  }

  getState(): Project { return this.state; }

  subscribe(
    listener: StoreListener,
    opts?: SubscribeOptions,
  ): () => void {
    this.listeners.set(listener, { name: opts?.name ?? "anonymous" });
    if (opts?.skipPlayhead) this.playheadSkip.add(listener);
    _storePerf.listeners = this.listeners.size;
    return () => {
      this.listeners.delete(listener);
      this.playheadSkip.delete(listener);
      _storePerf.listeners = this.listeners.size;
    };
  }

  dispatch(command: EditorCommand, opts?: { skipHistory?: boolean }): void {
    // Disarmed path is a single boolean read and nothing else: no marks, no
    // per-listener timing, no timer bookkeeping.
    if (perfProbeEnabled()) {
      _syncPerfFlushTimer();
      markSpan(`store.dispatch:${command.type}`, () => this.runDispatch(command, opts));
      return;
    }
    this.runDispatch(command, opts);
  }

  private runDispatch(
    command: EditorCommand,
    opts?: { skipHistory?: boolean },
  ): void {
    const t0 = performance.now();
    const before = this.state;
    const next = reducer(this.state, command);
    if (next === this.state) return;

    // Undo/Redo history must only contain timeline/document mutations.
    // Transient runtime/UI state (export progress, modal visibility), pure
    // selection state, and playhead moves are never undoable — otherwise
    // Undo would walk back through export progress snapshots, treat a
    // selection change as an edit, or (worst) fill the entire MAX_HISTORY
    // window with scrub positions so real edits become un-undoable.
    const isNonTimelineUI =
      command.type === "SET_EXPORT_STATE" ||
      command.type === "SET_SELECTION" ||
      command.type === "SET_PLAYHEAD";
    if (!opts?.skipHistory && this.batchDepth === 0 && !isNonTimelineUI) {
      this.past.push({ before, command });
      if (this.past.length > MAX_HISTORY) this.past.shift();
      this.future = [];
    }

    this.state = next;
    // Playhead-only notifications: SET_PLAYHEAD changes ONLY ui.playheadTime
    // (never clips/tracks/selection), so listeners that provably don't read it
    // opt out via subscribe(..., { skipPlayhead: true }). This keeps the 100+
    // structural useEngineSelector subscribers from being woken on every
    // playback tick (the store-cascade hot spot) without changing their
    // behavior. The tick rate is set by the native clock in
    // `player/live-playhead.ts` (NATIVE_CLOCK_STORE_INTERVAL_MS), not by this
    // file.
    const playheadWake = this.notify(command);
    _storePerf.playheadWake = command.type === "SET_PLAYHEAD" ? playheadWake : _storePerf.playheadWake;
    _bumpStorePerf(command.type, performance.now() - t0);
  }

  /**
   * Invoke every listener, honouring the playhead skip and (while the perf
   * probe is armed) timing each listener by name.
   *
   * One loop for dispatch, undo, redo and batch-cancel: the attribution has to
   * see every notification path, or a hot path with its own loop would be
   * invisible to the probe. Returns how many listeners ran.
   */
  private notify(command: EditorCommand | null): number {
    const playheadOnly = command?.type === "SET_PLAYHEAD";
    const attribute = perfProbeEnabled();
    let wake = 0;
    for (const [l, entry] of this.listeners) {
      if (playheadOnly && this.playheadSkip.has(l)) continue;
      const l0 = attribute ? performance.now() : 0;
      try { l(this.state, command); } catch (e) { console.error("[EngineStore]", e); }
      if (attribute) _recordListenerCost(entry.name, performance.now() - l0);
      wake++;
    }
    return wake;
  }

  beginBatch(): void {
    if (this.batchDepth === 0) this.batchBefore = this.state;
    this.batchDepth++;
  }

  endBatch(description?: string): void {
    if (this.batchDepth <= 0) return;
    this.batchDepth--;
    if (this.batchDepth === 0 && this.batchBefore && this.batchBefore !== this.state) {
      this.past.push({ before: this.batchBefore, command: { type: "LOAD_PROJECT", payload: { project: this.state } }, description });
      if (this.past.length > MAX_HISTORY) this.past.shift();
      this.future = [];
      this.batchBefore = null;
    }
    if (this.batchDepth === 0) this.batchBefore = null;
  }

  /**
   * Abort the current batch without pushing a history entry.
   * If `restore` is provided, state is rolled back to `restore` (normally
   * the snapshot from `beginBatch`). Used by curve editor Revert while a
   * batch is open for live preview.
   */
  cancelBatch(restore?: Project): void {
    if (this.batchDepth <= 0) return;
    if (restore) this.state = restore;
    this.batchDepth = 0;
    this.batchBefore = null;
    if (restore) {
      this.notify(null);
    }
  }

  /** Snapshot of current state for batch abort (opaque to caller). */
  captureForBatch(): Project { return this.state; }

  get canUndo(): boolean { return this.past.length > 0; }
  get canRedo(): boolean { return this.future.length > 0; }

  /**
   * Drop both history stacks without touching state. Native-authority
   * hydrates (undo/redo/paste/open in the shell) call this after applying
   * the Rust truth locally: the TS stacks describe edits the native store
   * has already superseded, and keeping them would let a later local
   * undo restore a state neither store owns anymore.
   */
  resetHistory(): void {
    this.past = [];
    this.future = [];
  }

  undo(): void {
    if (!this.past.length) return;
    const entry = this.past[this.past.length - 1];
    this.future.unshift(entry.command);
    this.past.pop();
    this.state = entry.before;
    this.notify(null);
  }

  redo(): void {
    if (!this.future.length) return;
    const command = this.future[0];
    this.future.shift();
    const before = this.state;
    const next = reducer(this.state, command);
    this.past.push({ before, command });
    if (this.past.length > MAX_HISTORY) this.past.shift();
    this.state = next;
    this.notify(command);
  }
}

// ─── Reducer ──────────────────────────────────────────────────────────────────
// Every case in EditorCommand must appear here. TypeScript's never check
// at the bottom enforces exhaustiveness.

/**
 * Keyframe policy for clones (spec §13): duplicate ALL tracks under the new
 * clip id. Times are clip-local and the clone has an identical display span,
 * so timestamps are preserved verbatim; keyframe ids are regenerated.
 */
function cloneClipKeyframes(
  keyframesByClip: Project["keyframesByClip"],
  sourceClipId: string,
  cloneClipId: string,
): Project["keyframesByClip"] {
  const source = keyframesByClip[sourceClipId];
  if (!source || Object.keys(source).length === 0) return keyframesByClip;
  const copied: Project["keyframesByClip"][string] = {};
  for (const [prop, kt] of Object.entries(source)) {
    if (!kt) continue;
    copied[prop] = {
      ...kt,
      keyframes: kt.keyframes.map((k) => ({ ...k, id: nanoid() })),
    };
  }
  return { ...keyframesByClip, [cloneClipId]: copied };
}

// ── Effect-kind migration: audio saturation rename ──────────────────────────
// The audio "Distortion / Saturation" effect kind was renamed from the
// colliding "saturation" to "audio-saturation" (the plain kind belongs to the
// VIDEO Saturation effect; the collision made the audio pipeline compile a
// waveshaper for video clips that only wanted the color effect). Old projects
// carrying the audio effect — recognizable by its audio-shaped params — are
// migrated on load. Video saturation ({saturation: number}) is left alone.
const AUDIO_SATURATION_PARAM_KEYS = ["mode", "drive", "toneHz", "mixPct", "outputGainDb", "bias"] as const;

function isLegacyAudioSaturation(
  e: { kind: string; params?: Record<string, unknown> | null }
): boolean {
  return (
    e.kind === "saturation" &&
    !!e.params &&
    AUDIO_SATURATION_PARAM_KEYS.some((k) => k in e.params!)
  );
}

export function migrateAudioSaturationKinds(project: Project): Project {
  let changed = false;
  const clips: Project["clips"] = {};
  for (const [id, clip] of Object.entries(project.clips)) {
    const effects = clip.appliedEffects;
    if (effects?.some(isLegacyAudioSaturation)) {
      changed = true;
      clips[id] = {
        ...clip,
        appliedEffects: effects.map((e) =>
          isLegacyAudioSaturation(e) ? { ...e, kind: "audio-saturation" } : e
        ),
      };
    } else {
      clips[id] = clip;
    }
  }
  return changed ? { ...project, clips } : project;
}

/**
 * Is the track a clip lives on locked?
 *
 * A locked track is the editor's promise that its contents do not move.
 * The lock used to be honoured by exactly ONE code path (the ripple-delete
 * scope), so a drag, a trim, a paste or a drop could rewrite a locked track
 * anyway. The guard lives in the REDUCER, not in the interaction layer,
 * because the interaction layer is not the only writer: the AI tools, the
 * clipboard and the native mirror all dispatch the same commands.
 */
function trackIsLocked(state: Project, trackId: string | undefined): boolean {
	if (!trackId) return false;
	return state.tracks[trackId]?.locked === true;
}

/** Refuse a clip mutation whose clip sits on a locked track. */
function clipIsLocked(state: Project, clipId: string | null | undefined): boolean {
	if (!clipId) return false;
	const clip = state.clips[clipId];
	if (!clip) return false;
	return trackIsLocked(state, clip.trackId);
}

function reducer(state: Project, command: EditorCommand): Project {
  switch (command.type) {

    // ── Bulk load ──────────────────────────────────────────────────────────
    case "LOAD_PROJECT": {
      const project = migrateAudioSaturationKinds(command.payload.project);
      const rawPlayhead = project.ui?.playheadTime ?? 0;
      const clamped = clampPlayheadToContent(project, rawPlayhead);
      if (clamped === rawPlayhead) return project;
      return {
        ...project,
        ui: { ...project.ui, playheadTime: clamped },
      };
    }

    // ── Track commands ───────────────────────────────────────────────────────
    case "ADD_TRACK": {
      const { track } = command.payload;
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      return {
        ...state,
        tracks: { ...state.tracks, [track.id]: track },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: { ...seq, trackIds: [...seq.trackIds, track.id] },
        },
      };
    }

    case "REMOVE_TRACK": {
      const { trackId } = command.payload;
      const track = state.tracks[trackId];
      if (!track) return state;
      const newTracks = { ...state.tracks };
      delete newTracks[trackId];
      const newClips = { ...state.clips };
      for (const cid of track.clipIds) delete newClips[cid];
      const seq = state.sequences[state.rootSequenceId];
      return {
        ...state,
        tracks: newTracks,
        clips: newClips,
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: { ...seq, trackIds: seq.trackIds.filter((id) => id !== trackId) },
        },
      };
    }

    case "UPDATE_TRACK": {
      const { trackId, ...patch } = command.payload;
      const track = state.tracks[trackId];
      if (!track) return state;
      return { ...state, tracks: { ...state.tracks, [trackId]: { ...track, ...patch } } };
    }

    case "INSERT_TRACK_ABOVE": {
      const { sourceTrackId } = command.payload;
      const sourceTrack = state.tracks[sourceTrackId];
      if (!sourceTrack) return state;

      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;

      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const newOrder = sourceTrack.order - 1;

      const newTrack: Track = {
        id: nanoid(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: sourceTrack.type === "video" || sourceTrack.type === "overlay"
          ? `V${newOrder}`
          : sourceTrack.type === "text"
          ? `T${newOrder}`
          : sourceTrack.type === "caption"
          ? `S${newOrder}`
          : `A${newOrder}`,
        order: newOrder,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: [],
      };
      
      return {
        ...state,
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack,
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, sourceIndex),
              newTrack.id,
              ...seq.trackIds.slice(sourceIndex),
            ],
          },
        },
      };
    }

    case "INSERT_TRACK_BELOW": {
      const { sourceTrackId } = command.payload;
      const sourceTrack = state.tracks[sourceTrackId];
      if (!sourceTrack) return state;

      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;

      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const insertIndex = sourceIndex + 1;
      const newOrder = sourceTrack.order + 1;

      const newTrack: Track = {
        id: nanoid(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: sourceTrack.type === "video" || sourceTrack.type === "overlay"
          ? `V${newOrder}`
          : sourceTrack.type === "text"
          ? `T${newOrder}`
          : sourceTrack.type === "caption"
          ? `S${newOrder}`
          : `A${newOrder}`,
        order: newOrder,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: [],
      };
      
      return {
        ...state,
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack,
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, insertIndex),
              newTrack.id,
              ...seq.trackIds.slice(insertIndex),
            ],
          },
        },
      };
    }

    case "CLONE_CLIP_TO_NEW_LANE": {
      const { clipId, position } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      
      const sourceTrack = state.tracks[clip.trackId];
      if (!sourceTrack) return state;
      
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      
      // Find the highest track number of the same type
      const prefix = sourceTrack.type === "video" || sourceTrack.type === "overlay" ? "V"
        : sourceTrack.type === "text" ? "T"
        : sourceTrack.type === "caption" ? "S" : "A";
      let maxNum = 0;
      for (const t of Object.values(state.tracks)) {
        if (t && t.name && t.name.startsWith(prefix)) {
          const n = parseInt(t.name.slice(prefix.length), 10);
          if (!isNaN(n) && n > maxNum) maxNum = n;
        }
      }
      
      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const insertIndex = position === "above" ? sourceIndex : sourceIndex + 1;
      
      const newTrack: Track = {
        id: nanoid(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: `${prefix}${maxNum + 1}`,
        order: position === "above" ? sourceTrack.order - 1 : sourceTrack.order + 1,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: [],
      };
      
      const clonedClip: Clip = {
        ...clip,
        id: nanoid(),
        name: `${clip.name} (copy)`,
        trackId: newTrack.id,
        display: { 
          from: clip.display.from, 
          to: clip.display.to 
        },
      };
      
      newTrack.clipIds.push(clonedClip.id);

      return {
        ...state,
        clips: {
          ...state.clips,
          [clonedClip.id]: clonedClip,
        },
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack,
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, insertIndex),
              newTrack.id,
              ...seq.trackIds.slice(insertIndex),
            ],
          },
        },
        keyframesByClip: cloneClipKeyframes(state.keyframesByClip, clip.id, clonedClip.id),
        ui: { ...state.ui, selection: [clonedClip.id] },
      };
    }

    // ── Clip CRUD ────────────────────────────────────────────────────────────
    case "ADD_CLIP": {
      const { clip, trackId } = command.payload;
      const tid = trackId ?? clip.trackId;
      const track = state.tracks[tid];
      if (!tid || !track) return state;
      // A paste or a drop may not add to a locked track.
      if (trackIsLocked(state, tid)) return state;
      const newClip: Clip = {
        ...clip,
        appliedEffects: clip.appliedEffects ?? [],
        trackId: tid,
      };
      return {
        ...state,
        clips: { ...state.clips, [newClip.id]: newClip },
        tracks: { ...state.tracks, [tid]: { ...track, clipIds: [...track.clipIds, newClip.id] } },
      };
    }

    case "DELETE_CLIP": {
      // Linked editing: deleting a linked clip also deletes its companions
      // (unless the group was unlinked, in which case each clip stands alone).
      const requested = new Set(command.payload.clipIds);
      const idSet = new Set<string>();
      for (const id of requested) {
        for (const linkedId of getLinkedClipIds(state, id)) idSet.add(linkedId);
      }
      // A delete is atomic: if ANY clip it would remove (including a linked
      // companion) sits on a locked track, the whole delete is refused. A
      // partial delete would leave the link group half-alive.
      for (const id of idSet) {
        if (clipIsLocked(state, id)) return state;
      }
      const newClips = { ...state.clips };
      const affectedTracks = new Set<string>();
      for (const id of idSet) {
        const c = state.clips[id];
        if (c) affectedTracks.add(c.trackId);
        delete newClips[id];
      }
      const newTracks = { ...state.tracks };
      for (const tid of affectedTracks) {
        const t = state.tracks[tid];
        if (t) newTracks[tid] = { ...t, clipIds: t.clipIds.filter((id) => !idSet.has(id)) };
      }

      // Clean up orphaned transitions
      const newTransitions = { ...state.transitions };
      for (const [tId, t] of Object.entries(newTransitions)) {
        if (idSet.has(t.outgoingClipId) || (t.incomingClipId && idSet.has(t.incomingClipId))) {
          delete newTransitions[tId];
        }
      }

      // Clean up orphaned keyframe tracks. Undo restores them atomically —
      // UNDO reverts to the previous immutable state object.
      let newKeyframesByClip = state.keyframesByClip;
      for (const id of idSet) {
        if (newKeyframesByClip[id]) {
          const { [id]: _, ...rest } = newKeyframesByClip;
          newKeyframesByClip = rest;
        }
      }

      return {
        ...state,
        clips: newClips,
        tracks: newTracks,
        transitions: newTransitions,
        keyframesByClip: newKeyframesByClip,
        ui: { ...state.ui, selection: state.ui.selection.filter((id) => !idSet.has(id)) },
      };
    }

    case "CLEAR_ALL": {
      return {
        ...state,
        clips: {},
        tracks: {},
        sequences: {},
        transitions: {},
        markers: {},
        ui: {
          ...state.ui,
          selection: [],
          playheadTime: 0,
          isPlaying: false,
        },
      };
    }

    // ── Split clip — creates two clips from one ──────────────────────────────
    case "SPLIT_CLIP": {
      const { clipId, splitTimeMs } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      if (clipIsLocked(state, clipId)) return state;

      const splitPoint = splitTimeMs;
      if (splitPoint <= clip.display.from || splitPoint >= clip.display.to) {
        return state;
      }

      // Linked editing: split the whole link group (e.g. a video clip with
      // its extracted audio companion) at the same point. Left halves are
      // re-linked together and right halves are re-linked together.
      const groupIds = getLinkedClipIds(state, clipId);
      const groupClips = groupIds
        .map((id) => state.clips[id])
        .filter((c): c is Clip => !!c && splitPoint > c.display.from && splitPoint < c.display.to);

      if (groupClips.length === 0) return state;

      const isMultiGroup = groupClips.length > 1;
      const leftGroupId = isMultiGroup ? nanoid() : undefined;
      const rightGroupId = isMultiGroup ? nanoid() : undefined;

      const newClips: Record<string, Clip> = { ...state.clips };
      const newTracks: Record<string, Track> = { ...state.tracks };
      const selection: string[] = [];

      // Keyframe policy for splits (spec §13): tracks are CLIP-LOCAL.
      // Left half keeps keyframes at t <= splitPoint; right half receives
      // keyframes at t > splitPoint shifted by -splitPoint. Empty halves get
      // no track. The original clip's tracks are removed.
      let newKeyframesByClip = state.keyframesByClip;

      for (const c of groupClips) {
        delete newClips[c.id];

        const firstClip: Clip = {
          ...c,
          id: nanoid(),
          display: { from: c.display.from, to: splitPoint },
          trim: {
            from: c.trim.from,
            to: c.trim.from + (splitPoint - c.display.from),
          },
          name: `${c.name} (1)`,
          linkGroupId: isMultiGroup ? leftGroupId : c.linkGroupId,
        };

        const secondClip: Clip = {
          ...c,
          id: nanoid(),
          display: { from: splitPoint, to: c.display.to },
          trim: {
            from: c.trim.from + (splitPoint - c.display.from),
            to: c.trim.to,
          },
          name: `${c.name} (2)`,
          linkGroupId: isMultiGroup ? rightGroupId : c.linkGroupId,
        };

        newClips[firstClip.id] = firstClip;
        newClips[secondClip.id] = secondClip;

        // Partition this clip's keyframe tracks between the two halves.
        const sourceTracks = state.keyframesByClip[c.id];
        if (sourceTracks && Object.keys(sourceTracks).length > 0) {
          const leftTracks: typeof sourceTracks = {};
          const rightTracks: typeof sourceTracks = {};
          const localSplit = splitPoint - c.display.from;
          for (const [prop, kt] of Object.entries(sourceTracks)) {
            if (!kt) continue;
            const leftKfs = kt.keyframes.filter((k) => k.time <= localSplit);
            const rightKfs = kt.keyframes
              .filter((k) => k.time > localSplit)
              .map((k) => ({ ...k, time: k.time - localSplit }));
            if (leftKfs.length > 0) leftTracks[prop] = { ...kt, keyframes: leftKfs };
            if (rightKfs.length > 0) rightTracks[prop] = { ...kt, keyframes: rightKfs };
          }
          newKeyframesByClip = { ...newKeyframesByClip };
          delete newKeyframesByClip[c.id];
          if (Object.keys(leftTracks).length > 0) newKeyframesByClip[firstClip.id] = leftTracks;
          if (Object.keys(rightTracks).length > 0) newKeyframesByClip[secondClip.id] = rightTracks;
        }

        const track = newTracks[c.trackId];
        if (track) {
          newTracks[c.trackId] = {
            ...track,
            clipIds: [...track.clipIds.filter((id) => id !== c.id), firstClip.id, secondClip.id],
          };
        }
        selection.push(firstClip.id, secondClip.id);
      }

      return {
        ...state,
        clips: newClips,
        tracks: newTracks,
        keyframesByClip: newKeyframesByClip,
        ui: { ...state.ui, selection },
      };
    }

    // ── Clone clip — creates a copy in a NEW track below original ──────────────
    case "CLONE_CLIP": {
      const { clipId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      
      const sourceTrack = state.tracks[clip.trackId];
      if (!sourceTrack) return state;
      
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      
      // Find the highest track number of the same type
      const prefix = sourceTrack.type === "video" || sourceTrack.type === "overlay" ? "V"
        : sourceTrack.type === "text" ? "T"
        : sourceTrack.type === "caption" ? "S" : "A";
      let maxNum = 0;
      for (const t of Object.values(state.tracks)) {
        if (t && t.name && t.name.startsWith(prefix)) {
          const n = parseInt(t.name.slice(prefix.length), 10);
          if (!isNaN(n) && n > maxNum) maxNum = n;
        }
      }
      
      const sourceIndex = seq.trackIds.indexOf(sourceTrack.id);
      const insertIndex = sourceIndex + 1;
      
      const newTrack: Track = {
        id: nanoid(),
        type: sourceTrack.type,
        group: sourceTrack.group,
        name: `${prefix}${maxNum + 1}`,
        order: sourceTrack.order + 1,
        locked: false,
        muted: false,
        hidden: false,
        clipIds: [],
      };
      
      const clonedClip: Clip = {
        ...clip,
        id: nanoid(),
        name: `${clip.name} (copy)`,
        trackId: newTrack.id,
        display: { 
          from: clip.display.from, 
          to: clip.display.to 
        },
      };
      
      newTrack.clipIds.push(clonedClip.id);

      return {
        ...state,
        clips: {
          ...state.clips,
          [clonedClip.id]: clonedClip,
        },
        tracks: {
          ...state.tracks,
          [newTrack.id]: newTrack,
        },
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            trackIds: [
              ...seq.trackIds.slice(0, insertIndex),
              newTrack.id,
              ...seq.trackIds.slice(insertIndex),
            ],
          },
        },
        keyframesByClip: cloneClipKeyframes(state.keyframesByClip, clip.id, clonedClip.id),
        ui: { ...state.ui, selection: [clonedClip.id] },
      };
    }

    // ── Link clips into a group — all clips share a linkGroupId ───────────────
    case "LINK_CLIPS": {
      const { clipIds } = command.payload;
      if (clipIds.length < 2) return state;
      const groupId = nanoid();
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const c = newClips[cid];
        if (c) {
          newClips[cid] = { ...c, linkGroupId: groupId };
        }
      }
      return { ...state, clips: newClips };
    }

    // ── Unlink clips — remove linkGroupId from selected clips ────────────────
    case "UNLINK_CLIPS": {
      const { clipIds } = command.payload;
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const c = newClips[cid];
        if (c && c.linkGroupId) {
          newClips[cid] = { ...c, linkGroupId: undefined };
        }
      }
      return { ...state, clips: newClips };
    }

    // ─── Merge clips into a compound clip ──────────────────────────────────────
    case "MERGE_CLIPS": {
      const { clipIds } = command.payload;
      if (clipIds.length !== 2) return state;

      const clipA = state.clips[clipIds[0]];
      const clipB = state.clips[clipIds[1]];
      if (!clipA || !clipB) return state;

      // Must be same track, same type
      if (clipA.trackId !== clipB.trackId || clipA.type !== clipB.type) return state;

      // Must be adjacent (no gap): first.display.to === second.display.from
      const [first, second] = clipA.display.from <= clipB.display.from ? [clipA, clipB] : [clipB, clipA];
      if (first.display.to !== first.display.from + (first.display.to - first.display.from)) return state;
      if (first.display.to !== second.display.from) return state;

      // For video/audio: neither clip can have effects
      if ((clipA.type === "video" || clipA.type === "audio") &&
          (clipA.appliedEffects.length > 0 || clipB.appliedEffects.length > 0)) {
        return state;
      }

      const track = state.tracks[first.trackId];
      if (!track) return state;

      // Collect original clips (flatten if either is already merged)
      const originalsA: Clip[] = first.isMerged && first.mergedClipData ? first.mergedClipData : [first];
      const originalsB: Clip[] = second.isMerged && second.mergedClipData ? second.mergedClipData : [second];
      const allOriginals = [...originalsA, ...originalsB].sort((a, b) => a.display.from - b.display.from);

      // Deep copy originals for storage
      const deepCopy = (c: Clip): Clip => JSON.parse(JSON.stringify(c));

      const mergedClip: Clip = {
        id: nanoid(),
        type: first.type,
        trackId: first.trackId,
        name: `${first.name} + ${second.name}`,
        display: { from: first.display.from, to: second.display.to },
        trim: { from: first.trim.from, to: second.trim.to },
        transform: { ...first.transform },
        details: { ...first.details },
        appliedEffects: [],
        effectIds: [],
        keyframeIds: [],
        isMerged: true,
        mergedClipData: allOriginals.map(deepCopy),
        label: "merged",
      };

      // Remove originals from state and track
      const newClips = { ...state.clips };
      delete newClips[first.id];
      delete newClips[second.id];

      const newClipIds = track.clipIds.filter(id => id !== first.id && id !== second.id);
      // Insert merged clip at correct sorted position
      let insertIdx = newClipIds.length;
      for (let i = 0; i < newClipIds.length; i++) {
        const c = state.clips[newClipIds[i]];
        if (c && c.display.from > mergedClip.display.from) {
          insertIdx = i;
          break;
        }
      }
      newClipIds.splice(insertIdx, 0, mergedClip.id);

      return {
        ...state,
        clips: { ...newClips, [mergedClip.id]: mergedClip },
        tracks: { ...state.tracks, [first.trackId]: { ...track, clipIds: newClipIds } },
        ui: { ...state.ui, selection: [mergedClip.id] },
      };
    }

    // ─── Unmerge a compound clip back to its children ──────────────────────────
    case "UNMERGE_CLIP": {
      const { clipId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip || !clip.isMerged || !clip.mergedClipData) return state;

      // Cannot unmerge if effects are applied
      if (clip.appliedEffects.length > 0) return state;

      const track = state.tracks[clip.trackId];
      if (!track) return state;

      // Restore children
      const newClips = { ...state.clips };
      delete newClips[clipId];

      const childIds: string[] = [];
      for (const child of clip.mergedClipData) {
        newClips[child.id] = { ...child };
        childIds.push(child.id);
      }

      // Replace merged clip in track with children, sorted by display.from
      const newClipIds = track.clipIds.filter(id => id !== clipId);
      // Find insertion point based on first child's position
      const firstChild = clip.mergedClipData[0];
      let insertIdx = newClipIds.length;
      for (let i = 0; i < newClipIds.length; i++) {
        const c = state.clips[newClipIds[i]];
        if (c && c.display.from > firstChild.display.from) {
          insertIdx = i;
          break;
        }
      }
      newClipIds.splice(insertIdx, 0, ...childIds);

      return {
        ...state,
        clips: newClips,
        tracks: { ...state.tracks, [clip.trackId]: { ...track, clipIds: newClipIds } },
        ui: { ...state.ui, selection: childIds },
      };
    }

    case "MOVE_CLIP": {
      const { clipId, newStart, newTrackId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      // A locked track does not move — neither the clip on it, nor the clip
      // onto a locked target track.
      if (clipIsLocked(state, clipId)) return state;
      if (newTrackId && trackIsLocked(state, newTrackId)) return state;
      
      // Validate track change - prevent moving clips to incompatible track types
      if (newTrackId && newTrackId !== clip.trackId) {
        const targetTrack = state.tracks[newTrackId];
        if (targetTrack) {
          const targetGroup = getTrackGroup(targetTrack);
          if (!validateClipMoveToTrack(clip.type, targetGroup)) {
            console.warn(`Cannot move ${clip.type} clip to ${targetGroup} track`);
            return state;
          }
        }
      }
      
      const dur = clip.display.to - clip.display.from;
      const updated: Clip = {
        ...clip,
        display: { from: newStart, to: newStart + dur },
        trackId: newTrackId ?? clip.trackId,
      };
      let tracks = state.tracks;
      if (newTrackId && newTrackId !== clip.trackId) {
        const oldT = state.tracks[clip.trackId];
        const newT = state.tracks[newTrackId];
        if (oldT && newT) {
          tracks = {
            ...tracks,
            [clip.trackId]: { ...oldT, clipIds: oldT.clipIds.filter((id) => id !== clipId) },
            [newTrackId]:   { ...newT, clipIds: [...newT.clipIds, clipId] },
          };
        }
      }
      return { ...state, clips: { ...state.clips, [clipId]: updated }, tracks };
    }

    // ── Clip property update — plain deep merge, no markers ──────────────────
    case "UPDATE_CLIP": {
      const { clipId, details, transform, display, trim, name, appliedEffects } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;

      const newDetails = details ? { ...clip.details, ...details } : clip.details;
      if (newDetails && "appliedEffects" in newDetails) {
        delete newDetails.appliedEffects;
      }

      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            ...(name !== undefined ? { name } : {}),
            appliedEffects: appliedEffects !== undefined ? appliedEffects : clip.appliedEffects,
            display:   display   ? { ...clip.display,   ...display   } : clip.display,
            trim:      trim      ? { ...clip.trim,      ...trim      } : clip.trim,
            transform: transform ? { ...clip.transform, ...transform } : clip.transform,
            details:   newDetails,
          },
        },
      };
    }

    // ── Explicit trim (timeline drag) ────────────────────────────────────────
    case "TRIM_CLIP": {
      const { clipId, display, trim } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      if (clipIsLocked(state, clipId)) return state;
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: { ...clip, display, trim: trim ?? clip.trim },
        },
      };
    }

    // ── Edge-trim: non-destructive recovery + ripple ──
    case "TRIM_CLIP_EDGE": {
      const { clips: nextClips, transitions: nextTransitions, removedTransitionIds } =
        computeTrimEdge(state.clips, state.transitions, command.payload);
      // The edge trim ripples to every clip it reaches, so the lock check
      // covers the whole affected set, not just the dragged clip.
      for (const id of Object.keys(nextClips)) {
        if (clipIsLocked(state, id)) return state;
      }
      if (Object.keys(nextClips).length === 0 && removedTransitionIds.length === 0) {
        return state;
      }
      const clips = { ...state.clips };
      for (const [id, c] of Object.entries(nextClips)) clips[id] = c;
      const transitions = { ...state.transitions };
      for (const [id, t] of Object.entries(nextTransitions)) transitions[id] = t;
      for (const id of removedTransitionIds) delete transitions[id];
      return { ...state, clips, transitions };
    }

    // ── Effect commands ──────────────────────────────────────────────────────
    case "APPLY_EFFECT": {
      const { clipId, effect } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const already = clip.appliedEffects.some((e) => e.id === effect.id);
      if (already) return state;
      const newAppliedEffects = [...clip.appliedEffects, effect];
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: { 
            ...clip, 
            appliedEffects: newAppliedEffects,
          },
        },
      };
    }

    case "REMOVE_EFFECT": {
      const { clipId, effectId } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const newAppliedEffects = clip.appliedEffects.filter((e) => e.id !== effectId);
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            appliedEffects: newAppliedEffects,
          },
        },
      };
    }

    case "UPDATE_EFFECT": {
      const { clipId, effectId, params } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const deepMerge = (target: any, source: any): any => {
        if (Array.isArray(source)) {
          return source;
        }
        const result = { ...target };
        for (const key in source) {
          if (source[key] && typeof source[key] === 'object' && !Array.isArray(source[key])) {
            result[key] = deepMerge(target[key] || {}, source[key]);
          } else {
            result[key] = source[key];
          }
        }
        return result;
      };
      const updatedAppliedEffects = clip.appliedEffects.map((e) =>
        e.id === effectId ? { ...e, params: deepMerge(e.params || {}, params) } : e
      );
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            appliedEffects: updatedAppliedEffects,
          },
        },
      };
    }

    case "TOGGLE_EFFECT": {
      const { clipId, effectId, enabled } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      const updatedAppliedEffects = clip.appliedEffects.map((e) =>
        e.id === effectId ? { ...e, enabled } : e
      );
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: {
            ...clip,
            appliedEffects: updatedAppliedEffects,
          },
        },
      };
    }

    // ── Transitions ───────────────────────────────────────────────────────────
    case "APPLY_TRANSITION": {
      const { outgoingClipId, incomingClipId, kind, durationMs, transitionId: requestedTransitionId, alignment, easing, params, reverse, placement } = command.payload;
      const outgoing = state.clips[outgoingClipId];
      if (!outgoing) return state;

      // For edge transitions (fade in/out), incomingClipId can be null
      const incoming = incomingClipId ? state.clips[incomingClipId] : null;

      // PREVIEW_FIX Phase 6 — video transitions attach to visual clips only.
      // Panel validation alone is insufficient (commands arrive from other
      // entry points), so the reducer rejects audio/non-visual targets here.
      if (!isVisualTransitionTarget(outgoing)) return state;
      if (incomingClipId && (!incoming || !isVisualTransitionTarget(incoming))) return state;

      // Normal two-clip transition: both clips must exist and be on same track.
      // We do NOT enforce adjacency here - the panel and timeline drag handlers
      // are responsible for picking a sensible "adjacent" pair, and the visual
      // renderer will handle the overlap correctly.  Enforcing a hard 10ms
      // gap cap here used to silently drop transitions the user explicitly
      // chose to apply (e.g. dragging a transition onto a non-adjacent
      // junction), which made the panel feel like "clicks do nothing".
      if (incomingClipId && incoming) {
        if (outgoing.trackId !== incoming.trackId) return state;
      }

      // Explicit placement — the command is the authority. Never infer.
      const effectivePlacement: TransitionPlacement =
        placement ?? (incomingClipId ? "BETWEEN" : "OUT");

      // Check if a transition already exists for this exact pair + placement.
      // Placement matters: Clip A can have both an IN and an OUT transition
      // (both have incomingClipId === null) — those must not collide.
      const existingTransition = Object.values(state.transitions).find(
        (t) =>
          t.outgoingClipId === outgoingClipId &&
          t.incomingClipId === incomingClipId &&
          t.placement === effectivePlacement
      );
      if (existingTransition) return state;

      // Reject overlapping transitions that control the same clip/time interval.
      const newInterval = transitionIntervalMs(
        effectivePlacement,
        alignment ?? "center",
        durationMs,
        outgoing,
        incoming,
      );
      const hasOverlappingTransition = Object.values(state.transitions).some(
        (t) => {
          const sharesClip =
            t.outgoingClipId === outgoingClipId ||
            t.incomingClipId === outgoingClipId ||
            (incomingClipId != null &&
              (t.outgoingClipId === incomingClipId ||
                t.incomingClipId === incomingClipId));
          if (!sharesClip) return false;
          const otherOutgoing = state.clips[t.outgoingClipId];
          if (!otherOutgoing) return false;
          const otherIncoming = t.incomingClipId ? state.clips[t.incomingClipId] : null;
          const otherInterval = transitionIntervalMs(
            t.placement,
            t.alignment,
            t.durationMs,
            otherOutgoing,
            otherIncoming,
          );
          return newInterval.start < otherInterval.end && otherInterval.start < newInterval.end;
        }
      );
      if (hasOverlappingTransition) return state;

      // Compute intrinsic handle availability — independent of requested duration.
      const leftHandleMs = computeAvailableOutgoingHandle(outgoing);
      const rightHandleMs = incoming ? computeAvailableIncomingHandle(incoming) : 0;
      const clipDisplayDurationMs = outgoing.display.to - outgoing.display.from;

      // Clamp requested duration to the maximum representable duration.
      const align = alignment ?? "center";
      const effectiveDuration = clampTransitionDuration(
        durationMs,
        effectivePlacement,
        align,
        leftHandleMs,
        rightHandleMs,
        clipDisplayDurationMs,
      );

      // Reject if there is no valid duration (e.g. zero-duration clip, no handles).
      // Sub-millisecond durations are float dust, not transitions: 0.004 ms
      // formats as duration_ms=0.00 in native logs while taking the nonzero
      // path (Shortened, zero-width window). One 60 fps frame is 16.7 ms, so
      // nothing below half a millisecond can ever play as a transition.
      if (effectiveDuration < MIN_TRANSITION_DURATION_MS) return state;

      // The transition id is minted by the COMMAND, not here.
      //
      // The reducer used to mint `nanoid()` itself while the native reducer
      // minted `uuid::Uuid::new_v4()` for the same transition, so the two
      // stores never agreed on an id: a later REMOVE_TRANSITION was declined
      // natively, the transition survived in the native project, and the
      // facade's decline reconcile brought it back in the UI. The id now
      // rides the wire and BOTH sides adopt it.
      const transitionId = requestedTransitionId ?? nanoid();
      const handleWarning = durationMs > effectiveDuration;

      // Do NOT modify clip display ranges — clips keep their original positions.
      // The overlap window is computed at render time from alignment + cut point.

      const transition: Transition = {
        id: transitionId,
        kind,
        outgoingClipId,
        incomingClipId,
        placement: effectivePlacement,
        durationMs: effectiveDuration,
        alignment: align,
        easing: easing ?? "ease-in-out",
        params: params ?? {},
        reverse: reverse ?? false,
        handles: {
          leftAvailableMs: leftHandleMs,
          rightAvailableMs: rightHandleMs,
          warning: handleWarning,
        },
      };

      return {
        ...state,
        transitions: { ...state.transitions, [transitionId]: transition },
      };
    }

    case "REMOVE_TRANSITION": {
      const { transitionId } = command.payload;
      const transition = state.transitions[transitionId];
      if (!transition) return state;

      const outgoing = state.clips[transition.outgoingClipId];

      // Clean up details.transition on outgoing clip
      const newClips = { ...state.clips };
      if (outgoing && outgoing.details?.transition) {
        newClips[transition.outgoingClipId] = {
          ...newClips[transition.outgoingClipId],
          details: { ...newClips[transition.outgoingClipId].details, transition: undefined },
        };
      }

      const newTransitions = { ...state.transitions };
      delete newTransitions[transitionId];

      return {
        ...state,
        clips: newClips,
        transitions: newTransitions,
      };
    }

    case "UPDATE_TRANSITION": {
      const { transitionId, changes } = command.payload;
      const existing = state.transitions[transitionId];
      if (!existing) return state;
      // A transition belongs to the tracks of the clips it joins; editing it
      // on a locked track would change that track's content.
      if (
        clipIsLocked(state, existing.outgoingClipId) ||
        clipIsLocked(state, existing.incomingClipId)
      ) {
        return state;
      }

      let updated = { ...existing, ...changes };

      // Duration changes go through the same clamp as APPLY_TRANSITION.
      // Without this, resize/drag/AI paths can store durationMs: 0 (or more
      // than the handles allow) verbatim, and the native evaluator then
      // reports a zero-duration transition with zero handles. A duration
      // that clamps to <= 0 is rejected — never stored.
      if (changes.durationMs !== undefined) {
        const outgoing = state.clips[existing.outgoingClipId];
        if (!outgoing) return state;
        const incoming = existing.incomingClipId
          ? (state.clips[existing.incomingClipId] ?? null)
          : null;
        const leftHandleMs = computeAvailableOutgoingHandle(outgoing);
        const rightHandleMs = incoming ? computeAvailableIncomingHandle(incoming) : 0;
        const clipDisplayDurationMs = outgoing.display.to - outgoing.display.from;
        const effectiveDuration = clampTransitionDuration(
          changes.durationMs,
          existing.placement,
          changes.alignment ?? existing.alignment,
          leftHandleMs,
          rightHandleMs,
          clipDisplayDurationMs,
        );
        if (effectiveDuration < MIN_TRANSITION_DURATION_MS) return state;
        updated = {
          ...updated,
          durationMs: effectiveDuration,
          handles: {
            leftAvailableMs: leftHandleMs,
            rightAvailableMs: rightHandleMs,
            warning: changes.durationMs > effectiveDuration,
          },
        };
      }

      // Do NOT modify clip display ranges — clips keep their original positions.
      // The overlap window is computed at render time from alignment + cut point.

      return {
        ...state,
        transitions: { ...state.transitions, [transitionId]: updated },
      };
    }

    // ── UI state ─────────────────────────────────────────────────────────────
    case "SET_SELECTION":
      return { ...state, ui: { ...state.ui, selection: command.payload.clipIds } };

    case "SET_PLAYHEAD": {
      const clamped = clampPlayheadToContent(state, command.payload.timeMs);
      // Intentionally NOT writing to _tick here. The playhead is a high
      // frequency value and forcing a fresh object reference here would
      // re-render every ui-subscriber 60x/sec. Components that need to
      // track the playhead should read it through PlayheadProvider (a
      // ref-based context) or use _tick readers explicitly.
      return { ...state, ui: { ...state.ui, playheadTime: clamped } };
    }

    case "SET_PLAYING": {
      // Pause resets to false when the playhead is set manually. This
      // mirrors Premiere Pro: any user scrub stops playback.
      return { ...state, ui: { ...state.ui, isPlaying: command.payload.playing } };
    }

    case "SET_MARK_IN": {
      const t = command.payload.timeMs;
      const v = t == null ? null : Math.max(0, t);
      return { ...state, ui: { ...state.ui, markIn: v } };
    }

    case "SET_MARK_OUT": {
      const t = command.payload.timeMs;
      const v = t == null ? null : Math.max(0, t);
      return { ...state, ui: { ...state.ui, markOut: v } };
    }

    case "CLEAR_MARKS": {
      return { ...state, ui: { ...state.ui, markIn: null, markOut: null } };
    }

    case "SET_PLAYBACK_RATE": {
      const rate = Math.max(0.1, Math.min(4, command.payload.rate));
      return { ...state, ui: { ...state.ui, playbackRate: rate } };
    }

    case "SET_ZOOM":
      return { ...state, ui: { ...state.ui, zoom: Math.max(0.00005, command.payload.zoom) } };

    case "SET_SCROLL":
      return {
        ...state,
        ui: {
          ...state.ui,
          scrollX: command.payload.scrollX ?? state.ui.scrollX,
          scrollY: command.payload.scrollY ?? state.ui.scrollY,
        },
      };

    case "SET_TOOL":
      return { ...state, ui: { ...state.ui, activeTool: command.payload.tool } };

    // ── Canvas ─────────────────────────────────────────────────────────────────
    case "SET_CANVAS": {
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      return {
        ...state,
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            canvas: { width: command.payload.width, height: command.payload.height },
          },
        },
      };
    }

    case "SET_FPS": {
      const seq = state.sequences[state.rootSequenceId];
      if (!seq) return state;
      return {
        ...state,
        sequences: {
          ...state.sequences,
          [state.rootSequenceId]: {
            ...seq,
            fps: command.payload.fps,
          },
        },
      };
    }

    // ── History (handled by store, not reducer) ─────────────────────────────────
    case "UNDO":
    case "REDO":
      return state;

    // ── Clip Label ──────────────────────────────────────────────────────────────
    case "SET_CLIP_LABEL": {
      const { clipId, label } = command.payload;
      const clip = state.clips[clipId];
      if (!clip) return state;
      return {
        ...state,
        clips: {
          ...state.clips,
          [clipId]: { ...clip, label: label || undefined },
        },
      };
    }

    // ── Layout State ───────────────────────────────────────────────────────────
    case "SET_LAYOUT": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          activeMenuItem: payload.activeMenuItem ?? state.ui.activeMenuItem,
          showMenuItem: payload.showMenuItem ?? state.ui.showMenuItem,
          showControlItem: payload.showControlItem ?? state.ui.showControlItem,
          showToolboxItem: payload.showToolboxItem ?? state.ui.showToolboxItem,
          activeToolboxItem: payload.activeToolboxItem ?? state.ui.activeToolboxItem,
          floatingControl: payload.floatingControl ?? state.ui.floatingControl,
          drawerOpen: payload.drawerOpen ?? state.ui.drawerOpen,
          controItemDrawerOpen: payload.controItemDrawerOpen ?? state.ui.controItemDrawerOpen,
          typeControlItem: payload.typeControlItem ?? state.ui.typeControlItem,
          labelControlItem: payload.labelControlItem ?? state.ui.labelControlItem,
          showVideoScopes: payload.showVideoScopes ?? state.ui.showVideoScopes,
          workspace: payload.workspace ?? state.ui.workspace,
        },
      };
    }

    // ── Preview Guide Overlays ───────────────────────────────────────────
    case "SET_GUIDES": {
      const p = command.payload as Partial<PreviewGuideState> & {
        composition?: Partial<PreviewGuideState["composition"]>;
        aspectRatio?: Partial<PreviewGuideState["aspectRatio"]>;
        safeZone?: Partial<PreviewGuideState["safeZone"]> & { visibleKinds?: Partial<PreviewGuideState["safeZone"]["visibleKinds"]> };
        customOverlay?: Partial<PreviewGuideState["customOverlay"]>;
      };
      return {
        ...state,
        ui: {
          ...state.ui,
          guides: {
            visible: p.visible ?? state.ui.guides.visible,
            composition: { ...state.ui.guides.composition, ...(p.composition ?? {}) },
            aspectRatio: { ...state.ui.guides.aspectRatio, ...(p.aspectRatio ?? {}) },
            safeZone: {
              ...state.ui.guides.safeZone,
              ...(p.safeZone ? { ...p.safeZone, visibleKinds: { ...state.ui.guides.safeZone.visibleKinds, ...(p.safeZone.visibleKinds ?? {}) } } : {}),
            },
            customOverlay: { ...state.ui.guides.customOverlay, ...(p.customOverlay ?? {}) },
          },
        },
      };
    }

    // --- Rotoscope reducer cases ---
    case "SET_ROTOSCOPE_PANEL_OPEN": {
      return { ...state, ui: { ...state.ui, rotoscopePanelOpen: command.payload.open } };
    }
    case "SET_AUDIO_GRAPH_PANEL_OPEN": {
      return { ...state, ui: { ...state.ui, audioGraphPanelOpen: command.payload.open } };
    }
    case "SET_AUDIO_GRAPH_PANEL_POSITION": {
      return { ...state, ui: { ...state.ui, audioGraphPanelPosition: { x: command.payload.x, y: command.payload.y } } };
    }
    case "SET_ROTOSCOPE_PANEL_POSITION": {
      return { ...state, ui: { ...state.ui, rotoscopePanelPosition: { x: command.payload.x, y: command.payload.y } } };
    }
    case "SET_TEXT_BEHIND_ROTOSCOPE": {
      return { ...state, ui: { ...state.ui, sendTextBehindRotoscopeSubject: command.payload.enabled } };
    }
    case "SET_CLIP_ROTOSCOPE_FLAGS": {
      const patch = command.payload;
      const clip = state.clips[patch.clipId];
      if (!clip) return state;
      const next: Clip = { ...clip };
      if ("isRotoscopeSubject" in patch) next.isRotoscopeSubject = patch.isRotoscopeSubject;
      if ("rotoscopeSourceTrackId" in patch) next.rotoscopeSourceTrackId = patch.rotoscopeSourceTrackId ?? undefined;
      if ("rotoscopeMatteSetId" in patch) next.rotoscopeMatteSetId = patch.rotoscopeMatteSetId ?? undefined;
      if ("rotoscopeMatteVersion" in patch) next.rotoscopeMatteVersion = patch.rotoscopeMatteVersion ?? undefined;
      if ("rotoscopeMatteQuality" in patch) next.rotoscopeMatteQuality = patch.rotoscopeMatteQuality ?? undefined;
      return { ...state, clips: { ...state.clips, [clip.id]: next } };
    }

    // ── Global Grading ───────────────────────────────────────────────────────
    case "SET_GLOBAL_GRADING": {
      const { enabled, params } = command.payload;
      const current = state.globalGrading ?? { enabled: true, params: {} };
      const deepMerge = (target: Record<string, unknown>, source: Record<string, unknown>): Record<string, unknown> => {
        if (Array.isArray(source)) return source;
        const result = { ...target };
        for (const key in source) {
          if (source[key] && typeof source[key] === "object" && !Array.isArray(source[key])) {
            result[key] = deepMerge((target[key] || {}) as Record<string, unknown>, source[key] as Record<string, unknown>);
          } else {
            result[key] = source[key];
          }
        }
        return result;
      };
      return {
        ...state,
        globalGrading: {
          enabled: enabled !== undefined ? enabled : current.enabled,
          params: params ? deepMerge((current.params ?? {}) as Record<string, unknown>, params) : current.params,
        },
      };
    }

    // ── Crop State ─────────────────────────────────────────────────────────────
    case "SET_CROP_TARGET":
      return { ...state, ui: { ...state.ui, cropTarget: command.payload.target } };

    case "SET_CROP_AREA":
      return { ...state, ui: { ...state.ui, cropArea: command.payload.area } };

    case "SET_CROP_SRC":
      return { ...state, ui: { ...state.ui, cropSrc: command.payload.src } };

    case "SET_CROP_ELEMENT":
      return { ...state, ui: { ...state.ui, cropElement: command.payload.element } };

    case "SET_CROP_STATE": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          cropFileLoading: payload.fileLoading ?? state.ui.cropFileLoading,
          cropStep: payload.step ?? state.ui.cropStep,
          cropScale: payload.scale ?? state.ui.cropScale,
          cropSize: payload.size ?? state.ui.cropSize,
        },
      };
    }

    case "CLEAR_CROP":
      return {
        ...state,
        ui: {
          ...state.ui,
          cropTarget: null,
          cropArea: [0, 0, 0, 0],
          cropSrc: "",
          cropElement: null,
          cropFileLoading: false,
          cropStep: 0,
          cropScale: 1,
          cropSize: { width: 0, height: 0 },
        },
      };

    // ── Download State ───────────────────────────────────────────────────────
    case "SET_EXPORT_STATE": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          projectId: payload.projectId ?? state.ui.projectId,
          exporting: payload.exporting ?? state.ui.exporting,
          exportType: payload.exportType ?? state.ui.exportType,
          exportProgress: payload.exportProgress ?? state.ui.exportProgress,
          exportOutput: payload.exportOutput !== undefined ? payload.exportOutput : state.ui.exportOutput,
          displayProgressModal: payload.displayProgressModal ?? state.ui.displayProgressModal,
          exportStage: payload.exportStage ?? state.ui.exportStage,
          exportDetail: payload.exportDetail ?? state.ui.exportDetail,
          exportElapsedMs: payload.exportElapsedMs ?? state.ui.exportElapsedMs,
          exportEstimatedMs: payload.exportEstimatedMs ?? state.ui.exportEstimatedMs,
          exportTotalFrames: payload.exportTotalFrames ?? state.ui.exportTotalFrames,
          exportCurrentFrame: payload.exportCurrentFrame ?? state.ui.exportCurrentFrame,
        },
      };
    }

    // ── Folder State ───────────────────────────────────────────────────────────
    case "SET_FOLDER_STATE": {
      const { payload } = command;
      return {
        ...state,
        ui: {
          ...state.ui,
          valueFolder: payload.valueFolder ?? state.ui.valueFolder,
          folderVideos: payload.folderVideos ?? state.ui.folderVideos,
        },
      };
    }

    // ── Upload/Files State ────────────────────────────────────────────────────
    case "ADD_UPLOAD":
      return { ...state, uploads: [command.payload.upload, ...(state.uploads ?? [])] };

    case "UPDATE_UPLOAD": {
      const { id, patch } = command.payload;
      return {
        ...state,
        uploads: (state.uploads ?? []).map((u) => (u.id === id ? { ...u, ...patch } : u)),
      };
    }

    case "REMOVE_UPLOAD":
      return { ...state, uploads: (state.uploads ?? []).filter((u) => u.id !== command.payload.id) };

    case "CLEAR_UPLOADS":
      return { ...state, uploads: [], folders: [], mediaAssets: [] };

    case "ADD_FOLDER":
      return { ...state, folders: [...(state.folders ?? []), command.payload.folder] };

    case "REMOVE_FOLDER": {
      const { id } = command.payload;
      return {
        ...state,
        folders: (state.folders ?? []).filter((f) => f.id !== id),
        uploads: (state.uploads ?? []).map((u) => (u.folderId === id ? { ...u, folderId: undefined } : u)),
      };
    }

    case "RENAME_FOLDER": {
      const { id, name } = command.payload;
      return {
        ...state,
        folders: (state.folders ?? []).map((f) => (f.id === id ? { ...f, name } : f)),
      };
    }

    case "MOVE_FILE_TO_FOLDER": {
      const { fileId, folderId } = command.payload;
      return {
        ...state,
        uploads: (state.uploads ?? []).map((u) => (u.id === fileId ? { ...u, folderId } : u)),
      };
    }

    case "ADD_MEDIA_ASSET":
      // Idempotent by id: the native import registers the asset in the
      // authoritative store, then this mirror dispatch re-registers the
      // identical row so the TS store can render it. Blindly prepending
      // produced two rows per import. Replace-in-place keeps newest-first for a
      // genuinely new asset and makes a re-registration a no-op.
      return {
        ...state,
        mediaAssets: [
          command.payload.asset,
          ...(state.mediaAssets ?? []).filter(
            (existing) => existing.id !== command.payload.asset.id,
          ),
        ],
      };

    case "SET_UPLOAD_MODAL":
      return { ...state, showUploadModal: command.payload.show };

    // ── Data State (Fonts) ────────────────────────────────────────────────────
    case "SET_FONTS":
      return { ...state, fonts: command.payload.fonts };

    // ── Keyframe State ─────────────────────────────────────────────────────────
    case "SET_KEYFRAME_TRACK": {
      const { clipId, property, track } = command.payload;
      return {
        ...state,
        keyframesByClip: {
          ...state.keyframesByClip,
          [clipId]: {
            ...(state.keyframesByClip[clipId] || {}),
            [property]: track,
          },
        },
      };
    }

    case "REMOVE_KEYFRAME_TRACK": {
      const { clipId, property } = command.payload;
      const clipKeyframes = state.keyframesByClip[clipId];
      if (!clipKeyframes) return state;
      const { [property]: _, ...rest } = clipKeyframes;
      return {
        ...state,
        keyframesByClip: {
          ...state.keyframesByClip,
          [clipId]: rest,
        },
      };
    }

    case "CLEAR_KEYFRAMES_FOR_CLIP": {
      const { clipId } = command.payload;
      const { [clipId]: _, ...rest } = state.keyframesByClip;
      return { ...state, keyframesByClip: rest };
    }

    // ── Runtime Refs ──────────────────────────────────────────────────────────
    // Phase 3: SET_PLAYER_REF removed with the Remotion player. `playerRef`
    // stays on state (always null) until Phase 4 migrates its readers.

    case "SET_SCENE_MOVEABLE_REF":
      return { ...state, sceneMoveableRef: command.payload.ref };

    case "SET_BACKGROUND":
      return { ...state, background: command.payload.background };

    case "SET_VIEW_TIMELINE":
      return { ...state, viewTimeline: command.payload.visible };

    // ── Markers ────────────────────────────────────────────────────────────────
    case "ADD_MARKER":
      return { ...state, timelineMarkers: [...(state.timelineMarkers ?? []), command.payload.marker] };

    case "REMOVE_MARKER":
      return { ...state, timelineMarkers: (state.timelineMarkers ?? []).filter((m) => m.id !== command.payload.id) };

    case "UPDATE_MARKER": {
      const { id, updates } = command.payload;
      return {
        ...state,
        timelineMarkers: (state.timelineMarkers ?? []).map((m) =>
          m.id === id ? { ...m, ...updates } : m
        ),
      };
    }

    case "MOVE_MARKER": {
      const { id, timeMs } = command.payload;
      return {
        ...state,
        timelineMarkers: (state.timelineMarkers ?? []).map((m) =>
          m.id === id ? { ...m, timeMs } : m
        ),
      };
    }

    case "CLEAR_MARKERS":
      return { ...state, timelineMarkers: [] };

    // ── Preview Cache ────────────────────────────────────────────────────────
    case "APPLY_SEGMENT_CACHE": {
      const { clipIds, cacheId, compositionHash } = command.payload;
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const clip = newClips[cid];
        if (!clip) continue;
        newClips[cid] = {
          ...clip,
          details: {
            ...clip.details,
            previewCacheId: cacheId,
            segmentHash: compositionHash,
          },
        };
      }
      return { ...state, clips: newClips };
    }

    case "INVALIDATE_SEGMENT_CACHE": {
      const { clipIds } = command.payload;
      const newClips = { ...state.clips };
      for (const cid of clipIds) {
        const clip = newClips[cid];
        if (!clip) continue;
        newClips[cid] = {
          ...clip,
          details: {
            ...clip.details,
            previewCacheId: null,
            segmentHash: null,
          },
        };
      }
      return { ...state, clips: newClips };
    }

    case "RIPPLE_DELETE": {
      const plan = planRippleDelete(state, command.payload);
      if (!plan.valid) {
        console.warn("[RIPPLE_DELETE] Invalid plan", plan.validationErrors);
        return state;
      }
      // If nothing to do (no effective change), return state to avoid spurious history entry
      const hasChange =
        plan.deletes.length > 0 ||
        plan.updates.size > 0 ||
        plan.creates.length > 0 ||
        plan.moves.size > 0 ||
        plan.transitionRemovedIds.length > 0 ||
        Object.keys(plan.transitionUpdated).length > 0 ||
        plan.markerDeltas.length > 0 ||
        plan.playheadTo !== state.ui.playheadTime ||
        JSON.stringify(plan.selectionTo) !== JSON.stringify(state.ui.selection);
      if (!hasChange && plan.blocked.length === 0) return state;
      if (!hasChange && plan.blocked.length > 0) {
        // Still return state but caller can inspect plan for warnings; no history entry needed
        return state;
      }
      return applyRippleDeletePlan(state, plan);
    }

    default: {
      const _exhaustive: never = command;
      return state;
    }
  }
}

// ─── Singleton ────────────────────────────────────────────────────────────────

export const engineStore = new EngineStore();
// Dev/debug hook: exposes the store for console poking and automated UI
// tests (Playwright probes of panel behavior). Harmless in production.
if (typeof window !== "undefined") {
  (window as any).__engineStore = engineStore;
}
// Exported for tests / multi-instance tooling (parity harnesses, migrations).
export { EngineStore as EngineStoreClass };
export type { EngineStore };
