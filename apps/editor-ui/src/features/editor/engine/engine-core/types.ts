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

import type { MediaProbeResult, DecodeStrategy, PersistStatus } from "../../media/types";
import type { PreviewGuideState } from "../../scene/guides/types";
import { dbg, dbgOnce } from "../../utils/debug-logger";
import { setStoreListeners } from "../../player/playback-resource-counters";
import {
	markSpan,
	perfProbeEnabled,
	publishPerfSection,
} from "../../render/perf-probe";
import {
  computeAvailableOutgoingHandle,
  computeAvailableIncomingHandle,
  clampTransitionDuration,
  MIN_TRANSITION_DURATION_MS,
} from "../transition-overlap";
import { computeTrimEdge } from "../trim-logic";
import { planRippleDelete, applyRippleDeletePlan } from "../ripple-delete";
import type { TransitionParams } from "../../transitions/params";
// Single source of truth for keyframe types (spec Requirement 2).
export type { Keyframe, KeyframeTrack, KeyframeHandle, InterpolationType, KeyValue } from "../keyframe-engine";
import type { Keyframe, KeyframeTrack } from "../keyframe-engine";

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
  exportOutput: { url: string; type: string; path?: string } | null;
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

/**
 * How a mask folds into the coverage accumulated by earlier masks in the same
 * bag. Mirrors the Rust `CombineMode` (`ner-mask-intel`) exactly; `lighten`
 * (`max`) is the legacy Octavius union and the default, so projects written
 * before combine modes existed render identically.
 */
export type MaskCombineMode =
  | "none"
  | "add"
  | "subtract"
  | "intersect"
  | "lighten"
  | "darken"
  | "difference";

export const MASK_COMBINE_OPTIONS: { value: MaskCombineMode; label: string }[] = [
  { value: "none", label: "None" },
  { value: "add", label: "Add" },
  { value: "subtract", label: "Subtract" },
  { value: "intersect", label: "Intersect" },
  { value: "lighten", label: "Lighten" },
  { value: "darken", label: "Darken" },
  { value: "difference", label: "Difference" },
];

/** Normalize an unknown wire value to a combine mode (`lighten` fallback). */
export function normalizeMaskCombine(value: unknown): MaskCombineMode {
  switch (value) {
    case "none":
    case "add":
    case "subtract":
    case "intersect":
    case "lighten":
    case "darken":
    case "difference":
      return value;
    case "union":
    case "max":
      return "lighten";
    case "sub":
      return "subtract";
    case "min":
      return "darken";
    case "xor":
      return "difference";
    case "off":
      return "none";
    default:
      return "lighten";
  }
}

export interface MaskPoint {
  id?: string;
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
  rotation?: number;
  feather: number;
  opacity: number;
  expansion: number;
  inverted: boolean;
  /** How this mask combines with earlier masks. Absent = `lighten` (legacy union). */
  combine?: MaskCombineMode;
  /** Optional structured path keyframes for vertex-wise pen animation */
  pathKeyframes?: Array<{
    id: string;
    time: number;
    points: MaskPoint[];
    closed?: boolean;
    interpolation?: string;
  }>;
  /** Interactive prompt points for intelligent segmentation (normalized 0..1 or canvas coords) */
  promptPoints?: Array<{
    x: number;
    y: number;
    positive: boolean;
  }>;
  /**
   * Additive matte-source contract. When `matteSetId` is present the native
   * runtime resolves a per-frame matte for that set and the matte replaces
   * this entry's raw shape coverage (geometry is kept for the editor/preview,
   * never silently substituted at render time). Absent = geometry mask, which
   * is byte-compatible with every existing project.
   */
  matteSetId?: string;
  /** Matte set revision the mask was authored against. Absent = current set. */
  matteVersion?: number;
  /** Logical mask-asset identity (diagnostics/registry); optional. */
  matteAssetId?: string;
  /** Reusable project mask asset reference ID for multi-effect sharing. */
  maskAssetId?: string;
  /** Source timestamp in microseconds; defaults to the clip-local frame time. */
  mattePtsUs?: number;
  /**
   * Which clock `mattePtsUs`/the implicit timestamp lives in. Default `clip`
   * (display-relative), matching the native evaluator's byte-compatible
   * default. Rotoscope sets should select `source`.
   */
  matteTimeDomain?: "clip" | "source" | "timeline";
  /** Contractual matte dimensions; a mismatch with the provider frame is an error. */
  matteWidth?: number;
  matteHeight?: number;
  matteFormat?: "r8" | "r16f";
  /** `coverage` (1 = included, default) or `inverted` (1 = excluded). */
  matteAlpha?: "coverage" | "inverted";
  /** Behaviour when the requested matte frame is absent. Default `fail`. */
  missingMatte?: "fail" | "transparent" | "opaque";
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


export const MAX_HISTORY = 10;
export const EDIT_MUTATION_COMMANDS: ReadonlySet<string> = new Set([
  "SPLIT_CLIP", "TRIM_CLIP", "TRIM_CLIP_EDGE", "MOVE_CLIP", "CLONE_CLIP", "CLONE_CLIP_TO_NEW_LANE",
  "DELETE_CLIP", "ADD_CLIP", "UPDATE_CLIP", "LINK_CLIPS", "UNLINK_CLIPS",
  "MERGE_CLIPS", "UNMERGE_CLIP", "ADD_TRACK", "REMOVE_TRACK", "UPDATE_TRACK",
  "INSERT_TRACK_ABOVE", "INSERT_TRACK_BELOW", "APPLY_TRANSITION", "REMOVE_TRANSITION",
  "APPLY_EFFECT", "REMOVE_EFFECT", "TOGGLE_EFFECT", "RIPPLE_DELETE", "UNDO", "REDO", "LOAD_PROJECT",
]);

export interface SubscribeOptions {
  skipPlayhead?: boolean;
  name?: string;
}
