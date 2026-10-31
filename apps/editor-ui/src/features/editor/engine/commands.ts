/**
 * engine/commands.ts — FIXED
 *
 * REVIEW FIXES:
 *   1. Opacity normalization — engine stores 0–1 in transform.opacity only.
 *      UI controls pass 0–100; setOpacity() converts at the boundary.
 *      details.opacity is NOT written. One canonical field, one range.
 *
 *   2. No dual-write — setOpacity no longer writes both transform.opacity
 *      and details.opacity. transform.opacity is the authority.
 *
 *   3. Explicit effect commands — applyEffect, removeEffect, updateEffect,
 *      toggleEffect now produce real EditorCommand types that the reducer
 *      handles explicitly. No more marker-style sentinel fields in details.
 *
 *   4. Removed trimClipIn/Out marker approach — replaced with trimClip()
 *      which produces a TRIM_CLIP command the reducer handles directly.
 *
 *   5. Removed updateDisplay marker approach — replaced with setDisplay()
 *      which uses UPDATE_CLIP with real display fields.
 *
 *   6. All commands and the reducer are now fully aligned — every builder
 *      here maps to an explicit reducer case in engine-core.ts.
 */

import type { EditorCommand, Clip, Track, Transform, AppliedEffect, TimelineMarker, KeyframeTrack, MediaAsset, ProjectFolder, UploadedFile, FontData, Transition, TransitionPlacement } from "./engine-core";
import { nanoid } from "./engine-core";
import type { TransitionParams } from "../transitions/params";

// ─── Clip CRUD ────────────────────────────────────────────────────────────────

export function addClip(clip: Clip, trackId?: string): EditorCommand {
  return { type: "ADD_CLIP", payload: { clip, trackId } };
}

export function deleteClip(clipId: string): EditorCommand {
  return deleteClips([clipId]);
}

export function deleteClips(clipIds: string[]): EditorCommand {
  return { type: "DELETE_CLIP", payload: { clipIds } };
}

export function moveClip(clipId: string, newStart: number, newTrackId?: string): EditorCommand {
  return { type: "MOVE_CLIP", payload: { clipId, newStart, newTrackId } };
}

// ─── Clip property update — plain deep merge ─────────────────────────────────

/**
 * Update transform properties.
 * All values must already be in engine units (opacity 0–1, angles in degrees).
 */
export function updateTransform(clipId: string, patch: Partial<Transform>): EditorCommand {
  return { type: "UPDATE_CLIP", payload: { clipId, transform: patch } };
}

/**
 * Update details (all clip-type-specific properties).
 * Do NOT put opacity here — opacity lives in transform.opacity.
 */
export function updateDetails(clipId: string, patch: Record<string, unknown>): EditorCommand {
  return { type: "UPDATE_CLIP", payload: { clipId, details: patch } };
}

/**
 * Update details + transform + display + trim in one command.
 */
export function updateClipProperties(
  clipId: string,
  patch: {
    transform?: Partial<Transform>;
    details?: Record<string, unknown>;
    display?: { from: number; to: number };
    trim?: { from: number; to: number };
    name?: string;
  }
): EditorCommand {
  return { type: "UPDATE_CLIP", payload: { clipId, ...patch } };
}

// ─── Opacity — single canonical field: transform.opacity (0–1) ───────────────

/**
 * Set clip opacity.
 * @param value  UI value in 0–100 range (percent).
 *               Converted to 0–1 before dispatch.
 *               Engine always stores 0–1.
 */
export function setOpacity(clipId: string, value: number): EditorCommand {
  const normalized = Math.max(0, Math.min(1, value / 100));
  return updateTransform(clipId, { opacity: normalized });
}

/**
 * Set clip opacity directly in engine units (0–1).
 * Use this when the source is already normalized (e.g. reading from engine state).
 */

// Local pre-render: bake the clip's current source + effects into a
// flat webm and swap details.src to the recorded blob URL. The player
// detects details.rendered === true and takes the flat fast path so
// playback is smooth (no per-frame effect recompute). The original
// src is preserved on details.originalSrc so "Restore Unrendered" can
// bring the source back.
//
// DEPRECATED: Use applySegmentCache (V2) instead. This destructive
// flattening loses effects and breaks undo history.
export function applyLocalRender(
  clipId: string,
  blobUrl: string,
  originalSrc: string | undefined,
): EditorCommand {
  return updateDetails(clipId, {
    src: blobUrl,
    rendered: true,
    originalSrc: originalSrc ?? null,
    appliedEffects: [],
  });
}

/**
 * V2 non-destructive segment cache: marks clips as having a cached
 * segment in the preview cache. The actual blob lives in IndexedDB —
 * this command only wires the clip to the cache entry so the player
 * can take the fast path. Effects and src are untouched.
 */
export function applySegmentCache(
  clipIds: string[],
  cacheId: string,
  compositionHash: string,
): EditorCommand {
  return {
    type: "APPLY_SEGMENT_CACHE",
    payload: { clipIds, cacheId, compositionHash },
  };
}

/**
 * Invalidate segment cache for specific clips (e.g. after effect
 * changes). Clears the previewCacheId and segmentHash so the player
 * falls back to live rendering.
 */
export function invalidateSegmentCache(clipIds: string[]): EditorCommand {
  return {
    type: "INVALIDATE_SEGMENT_CACHE",
    payload: { clipIds },
  };
}

/**
 * Restore a clip to its live (non-cached) state.
 *
 * V1 (destructive): Restores originalSrc back to src and clears rendered flag.
 * V2 (non-destructive): Clears previewCacheId so the player falls back to
 * live rendering. Original src and effects are already untouched.
 */
export function restoreUnrendered(clipId: string): EditorCommand {
  return {
    type: "UPDATE_CLIP",
    payload: {
      clipId,
      details: {
        // V1: restore original source if it was destructively replaced
        src: undefined, // will be set below via conditional logic
        rendered: false,
        originalSrc: null,
        previewCacheId: null,
        segmentHash: null,
      },
    },
  };
}

/**
 * Restore unrendered with original src (V1 backward compat).
 * Pass the original src to restore the clip's source URL.
 */
export function restoreUnrenderedWithSrc(
  clipId: string,
  originalSrc: string | undefined,
): EditorCommand {
  return updateDetails(clipId, {
    ...(originalSrc ? { src: originalSrc } : {}),
    rendered: false,
    originalSrc: null,
    previewCacheId: null,
    segmentHash: null,
  });
}
export function setOpacityRaw(clipId: string, value01: number): EditorCommand {
  return updateTransform(clipId, { opacity: Math.max(0, Math.min(1, value01)) });
}

// ─── Transform convenience builders ──────────────────────────────────────────

export function setRotation(clipId: string, degrees: number): EditorCommand {
  return updateTransform(clipId, { rotate: degrees });
}

export function setPosition(clipId: string, x: number, y: number): EditorCommand {
  return updateTransform(clipId, { x, y });
}

export function setScale(clipId: string, scaleX: number, scaleY: number): EditorCommand {
  return updateTransform(clipId, { scaleX, scaleY });
}

export function setFlip(clipId: string, flipX: boolean, flipY: boolean): EditorCommand {
  return updateTransform(clipId, { flipX, flipY });
}

// ─── Details convenience builders ────────────────────────────────────────────

export function setVolume(clipId: string, value: number): EditorCommand {
  // Volume: 0–200 (percent, 100 = unity gain) stored in details.volume.
  // This is the ONE canonical volume parameter — the timeline Volume slider,
  // Effect Controls Audio→Volume row, AI tools and the export renderers
  // (compile-audio / audio-renderer divide by 100) all share it.
  return updateDetails(clipId, { volume: Math.max(0, Math.min(200, value)) });
}

export function setPlaybackRate(clipId: string, rate: number): EditorCommand {
  return updateDetails(clipId, { playbackRate: Math.max(0.1, Math.min(4, rate)) });
}

export function setBlur(clipId: string, value: number): EditorCommand {
  return updateDetails(clipId, { blur: value });
}

export function setBrightness(clipId: string, value: number): EditorCommand {
  return updateDetails(clipId, { brightness: value });
}

// ─── Timeline placement ──────────────────────────────────────────────────────

/**
 * Set display range explicitly (for timeline trim/extend handles).
 * Produces TRIM_CLIP so the reducer handles it as an explicit intent,
 * not a generic details patch.
 */
export function trimClip(
  clipId: string,
  display: { from: number; to: number },
  trim?: { from: number; to: number }
): EditorCommand {
  return { type: "TRIM_CLIP", payload: { clipId, display, trim } };
}

/**
 * Edge-trim a clip non-destructively. `newTrim` is the desired source window
 * after the drag (only the dragged edge moved); the reducer clamps to the soft
 * or hard bound, recomputes display, syncs linked A/V, and ripples downstream
 * clips when `ripple` is true.
 */
export function trimClipEdge(
  clipId: string,
  edge: "left" | "right",
  newTrim: { from: number; to: number },
  opts?: { ripple?: boolean; recovery?: "soft" | "full" }
): EditorCommand {
  return {
    type: "TRIM_CLIP_EDGE",
    payload: {
      clipId,
      edge,
      newTrim,
      ripple: opts?.ripple ?? false,
      recovery: opts?.recovery ?? "soft",
    },
  };
}

// ─── Effects — explicit commands, no marker patterns ─────────────────────────

/**
 * Apply an effect to a clip.
 * Produces APPLY_EFFECT which the reducer handles explicitly.
 */
export function applyEffect(
  clipId: string,
  kind: string,
  params: Record<string, unknown> = {},
  effectId?: string
): EditorCommand {
  const effect: AppliedEffect = {
    id: effectId ?? nanoid(),
    kind,
    params,
    enabled: true,
  };
  return { type: "APPLY_EFFECT", payload: { clipId, effect } };
}

/**
 * Remove an effect from a clip by effect id.
 */
export function removeEffect(clipId: string, effectId: string): EditorCommand {
  return { type: "REMOVE_EFFECT", payload: { clipId, effectId } };
}

/**
 * Update one or more params of an existing effect.
 */
export function updateEffectParams(
  clipId: string,
  effectId: string,
  params: Record<string, unknown>
): EditorCommand {
  return { type: "UPDATE_EFFECT", payload: { clipId, effectId, params } };
}

/**
 * Enable or disable an effect without removing it.
 */
export function toggleEffect(clipId: string, effectId: string, enabled: boolean): EditorCommand {
  return { type: "TOGGLE_EFFECT", payload: { clipId, effectId, enabled } };
}

// ─── Lumetri Color Effects ─────────────────────────────────────────────────────────

import {
  type LumetriColorParams,
  createLumetriColorParams,
  resetLumetriModule,
  clampLumetriParams,
} from "./lumetri-types";

/**
 * Add or update Lumetri color effect to a clip with full nested params.
 */
export function setLumetriParams(
  clipId: string,
  effectId: string,
  params: Partial<LumetriColorParams>
): EditorCommand {
  return {
    type: "UPDATE_EFFECT",
    payload: { clipId, effectId, params },
  };
}

/**
 * Reset a specific module within Lumetri effect.
 */
export function resetLumetriModuleCommand(
  clipId: string,
  effectId: string,
  module: keyof LumetriColorParams
): EditorCommand {
  const defaultParams = createLumetriColorParams();
  const moduleDefault = defaultParams[module];
  return {
    type: "UPDATE_EFFECT",
    payload: {
      clipId,
      effectId,
      params: { [module]: moduleDefault },
    },
  };
}

/**
 * Reset the entire Lumetri effect to defaults.
 */
export function resetLumetriEffect(
  clipId: string,
  effectId: string
): EditorCommand {
  const defaultParams = createLumetriColorParams() as unknown as Record<string, unknown>;
  return {
    type: "UPDATE_EFFECT",
    payload: { clipId, effectId, params: defaultParams },
  };
}

/**
 * Update a nested path in Lumetri params.
 * Path format: "module.subModule.property" e.g., "basicCorrection.whiteBalance.temperature"
 */
export function updateLumetriPath(
  clipId: string,
  effectId: string,
  path: string,
  value: unknown
): EditorCommand {
  // Build nested object from path
  const keys = path.split(".");
  const nested: Record<string, unknown> = {};
  let current: Record<string, unknown> = nested;

  for (let i = 0; i < keys.length - 1; i++) {
    current[keys[i]] = {};
    current = current[keys[i]] as Record<string, unknown>;
  }
  current[keys[keys.length - 1]] = value;

  return {
    type: "UPDATE_EFFECT",
    payload: { clipId, effectId, params: nested },
  };
}

// ─── Selection ───────────────────────────────────────────────────────────────

export function setSelection(clipIds: string[]): EditorCommand {
  return { type: "SET_SELECTION", payload: { clipIds } };
}

export function selectClip(clipId: string): EditorCommand {
  return setSelection([clipId]);
}

export function clearSelection(): EditorCommand {
  return setSelection([]);
}

// ─── Playhead ────────────────────────────────────────────────────────────────

export function setPlayhead(timeMs: number): EditorCommand {
  return { type: "SET_PLAYHEAD", payload: { timeMs: Math.max(0, timeMs) } };
}

// Player frame sync
// Phase 4: `seekPlayer` / `registerPlayerSeek` are gone. The Remotion player
// was the only registrant, and it never registered — every remaining call site
// was dispatching a seek into a null function. Playback seeking now goes
// through the native transport driver (see player/native-transport-driver).

// ─── Zoom / scroll ────────────────────────────────────────────────────────────

export function setZoom(zoom: number): EditorCommand {
  return { type: "SET_ZOOM", payload: { zoom } };
}

export function setScroll(scrollX?: number, scrollY?: number): EditorCommand {
  return { type: "SET_SCROLL", payload: { scrollX, scrollY } };
}

// ─── Track commands ───────────────────────────────────────────────────────────

export function addTrack(track: Track): EditorCommand {
  return { type: "ADD_TRACK", payload: { track } };
}

export function removeTrack(trackId: string): EditorCommand {
  return { type: "REMOVE_TRACK", payload: { trackId } };
}

export function updateTrack(
  trackId: string,
  patch: { locked?: boolean; muted?: boolean; hidden?: boolean; name?: string; order?: number }
): EditorCommand {
  return { type: "UPDATE_TRACK", payload: { trackId, ...patch } };
}

// ─── Canvas commands ──────────────────────────────────────────────────────────

export function setCanvas(width: number, height: number): EditorCommand {
  return { type: "SET_CANVAS", payload: { width, height } };
}

export function setFps(fps: number): EditorCommand {
  return { type: "SET_FPS", payload: { fps: Math.max(1, Math.min(120, fps)) } };
}

// ─── History commands ─────────────────────────────────────────────────────────

export function undo(): EditorCommand {
  return { type: "UNDO" };
}

export function redo(): EditorCommand {
  return { type: "REDO" };
}

// ─── Split clip ──────────────────────────────────────────────────────────────

export function splitClip(clipId: string, splitTimeMs: number): EditorCommand {
  return { type: "SPLIT_CLIP", payload: { clipId, splitTimeMs } };
}

// ─── Clone clip ──────────────────────────────────────────────────────────────

export function cloneClip(clipId: string): EditorCommand {
  return { type: "CLONE_CLIP", payload: { clipId } };
}

// ─── Lane-aware track insertion ─────────────────────────────────────────────────

export function insertTrackAbove(sourceTrackId: string): EditorCommand {
  return { type: "INSERT_TRACK_ABOVE", payload: { sourceTrackId } };
}

export function insertTrackBelow(sourceTrackId: string): EditorCommand {
  return { type: "INSERT_TRACK_BELOW", payload: { sourceTrackId } };
}

// --- Rotoscope panel toggles ---

/** Open or close the floating rotoscope panel. Persists across selections. */
export function setRotoscopePanelOpen(open: boolean): EditorCommand {
  return { type: "SET_ROTOSCOPE_PANEL_OPEN", payload: { open } };
}

/** Persist the drag-handle position of the rotoscope panel. */
export function setRotoscopePanelPosition(x: number, y: number): EditorCommand {
  return { type: "SET_ROTOSCOPE_PANEL_POSITION", payload: { x, y } };
}

/**
 * "Send new text behind rotoscoped subject" toggle. Lives on the engine
 * state, not local component state, so it survives panel close/reopen.
 */
export function setTextBehindRotoscopeSubject(enabled: boolean): EditorCommand {
  return { type: "SET_TEXT_BEHIND_ROTOSCOPE", payload: { enabled } };
}

/** Stamp rotoscope provenance on a clip after apply. */
export function setClipRotoscopeFlags(
  clipId: string,
  patch: {
    isRotoscopeSubject?: boolean;
    rotoscopeSourceTrackId?: string | null;
    rotoscopeMatteSetId?: string | null;
    rotoscopeMatteVersion?: number | null;
    rotoscopeMatteQuality?: "clean" | "incomplete" | null;
  },
): EditorCommand {
  return { type: "SET_CLIP_ROTOSCOPE_FLAGS", payload: { clipId, ...patch } };
}

// --- Audio Graph panel toggle ---

/** Open or close the floating Audio Graph panel. Persists across selections. */
export function setAudioGraphPanelOpen(open: boolean): EditorCommand {
  return { type: "SET_AUDIO_GRAPH_PANEL_OPEN", payload: { open } };
}

/** Persist the drag-handle position of the Audio Graph panel. */
export function setAudioGraphPanelPosition(x: number, y: number): EditorCommand {
  return { type: "SET_AUDIO_GRAPH_PANEL_POSITION", payload: { x, y } };
}

export function cloneClipToNewLane(clipId: string, position: "above" | "below"): EditorCommand {
  return { type: "CLONE_CLIP_TO_NEW_LANE", payload: { clipId, position } };
}

// ─── Clip label ─────────────────────────────────────────────────────────────

export function setClipLabel(clipId: string, label: string | undefined): EditorCommand {
  return { type: "SET_CLIP_LABEL", payload: { clipId, label } };
}

// ─── Link/Unlink clip groups ─────────────────────────────────────────────────

export function linkClips(clipIds: string[]): EditorCommand {
  return { type: "LINK_CLIPS", payload: { clipIds } };
}

export function unlinkClips(clipIds: string[]): EditorCommand {
  return { type: "UNLINK_CLIPS", payload: { clipIds } };
}

// ─── Merge/Unmerge compound clips ───────────────────────────────────────────

export function mergeClips(clipIds: string[]): EditorCommand {
  return { type: "MERGE_CLIPS", payload: { clipIds } };
}

export function unmergeClip(clipId: string): EditorCommand {
  return { type: "UNMERGE_CLIP", payload: { clipId } };
}

// ─── Transitions ──────────────────────────────────────────────────────────────

/**
 * Apply a transition between two adjacent clips on the same track.
 * - Creates a first-class Transition object in state.transitions
 * - Overlaps clip display ranges based on alignment
 * - incomingClipId can be null for edge transitions (fade in/out)
 *
 * THE TRANSITION ID IS MINTED HERE, NOT IN THE REDUCER.
 *
 * The id has to be the SAME in the TS store and in the native store, or a
 * later REMOVE_TRANSITION cannot find it. When the reducer minted it, the
 * native reducer minted a DIFFERENT one (`uuid::Uuid::new_v4()`), so the
 * removal was declined, the transition survived natively, and the facade's
 * decline reconcile brought it back in the UI.
 *
 * Minting it at the command boundary puts one id on the wire, and both
 * reducers adopt it.
 */
export function applyTransition(
  outgoingClipId: string,
  incomingClipId: string | null,
  kind: string,
  durationMs: number,
  params: TransitionParams = {},
  options?: {
    alignment?: "center" | "start" | "end";
    easing?: Transition["easing"];
    reverse?: boolean;
    placement?: TransitionPlacement;
    /** Pre-minted id (the caller owns it). One is minted when omitted. */
    transitionId?: string;
  }
): EditorCommand {
  return {
    type: "APPLY_TRANSITION",
    payload: {
      outgoingClipId,
      incomingClipId,
      kind,
      durationMs,
      transitionId: options?.transitionId ?? nanoid(),
      alignment: options?.alignment,
      easing: options?.easing,
      params,
      reverse: options?.reverse,
      placement: options?.placement,
    },
  };
}

/**
 * Remove a transition by its ID.
 * Un-overlaps the clips and deletes the transition object.
 */
export function removeTransition(transitionId: string): EditorCommand {
  return { type: "REMOVE_TRANSITION", payload: { transitionId } };
}

/**
 * Update a transition's properties (duration, alignment, easing, params, reverse).
 * Re-computes clip overlaps if duration or alignment changed.
 */
export function updateTransition(
  transitionId: string,
  changes: Partial<Pick<Transition, "durationMs" | "alignment" | "easing" | "params" | "reverse">>
): EditorCommand {
  return { type: "UPDATE_TRANSITION", payload: { transitionId, changes } };
}

// ─── Clear all ──────────────────────────────────────────────────────────────

export function clearAll(): EditorCommand {
  return { type: "CLEAR_ALL", payload: undefined };
}

// ─── Layout State Commands ───────────────────────────────────────────────────

export function setLayout(payload: {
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
}): EditorCommand {
  return { type: "SET_LAYOUT", payload };
}

export function setActiveMenuItem(menuItem: string | null): EditorCommand {
  return { type: "SET_LAYOUT", payload: { activeMenuItem: menuItem } };
}

export function setShowMenuItem(show: boolean): EditorCommand {
  return { type: "SET_LAYOUT", payload: { showMenuItem: show } };
}

export function setShowControlItem(show: boolean): EditorCommand {
  return { type: "SET_LAYOUT", payload: { showControlItem: show } };
}

export function setFloatingControl(control: string | null): EditorCommand {
  return { type: "SET_LAYOUT", payload: { floatingControl: control } };
}

export function setDrawerOpen(open: boolean): EditorCommand {
  return { type: "SET_LAYOUT", payload: { drawerOpen: open } };
}

export function setShowVideoScopes(show: boolean): EditorCommand {
  return { type: "SET_LAYOUT", payload: { showVideoScopes: show } };
}

export function setWorkspace(ws: "edit" | "color"): EditorCommand {
  return { type: "SET_LAYOUT", payload: { workspace: ws } };
}

// ── Preview Guides (UI-only, never in export) ───────────────────────────────

export function setGuides(payload: Extract<EditorCommand, { type: "SET_GUIDES" }>["payload"]): EditorCommand {
  return { type: "SET_GUIDES", payload };
}

export function setGlobalGrading(payload: {
  enabled?: boolean;
  params?: Record<string, unknown>;
}): EditorCommand {
  return { type: "SET_GLOBAL_GRADING", payload };
}

// ─── Crop State Commands ────────────────────────────────────────────────────

export function setCropTarget(target: string | null): EditorCommand {
  return { type: "SET_CROP_TARGET", payload: { target } };
}

export function setCropArea(area: [number, number, number, number]): EditorCommand {
  return { type: "SET_CROP_AREA", payload: { area } };
}

export function setCropSrc(src: string): EditorCommand {
  return { type: "SET_CROP_SRC", payload: { src } };
}

export function setCropElement(element: string | null): EditorCommand {
  return { type: "SET_CROP_ELEMENT", payload: { element } };
}

export function setCropState(payload: {
  fileLoading?: boolean;
  step?: number;
  scale?: number;
  size?: { width: number; height: number };
}): EditorCommand {
  return { type: "SET_CROP_STATE", payload };
}

export function clearCrop(): EditorCommand {
  return { type: "CLEAR_CROP", payload: undefined };
}

// ─── Download State Commands ───────────────────────────────────────────────

export function setExportState(payload: {
  projectId?: string;
  exporting?: boolean;
  exportType?: "json" | "mp4";
  exportProgress?: number;
  exportOutput?: { url: string; type: string; path?: string } | null;
  displayProgressModal?: boolean;
  exportStage?: string;
  exportDetail?: string;
  exportElapsedMs?: number;
  exportEstimatedMs?: number;
  exportTotalFrames?: number;
  exportCurrentFrame?: number;
}): EditorCommand {
  return { type: "SET_EXPORT_STATE", payload };
}

// ─── Folder State Commands ─────────────────────────────────────────────────

export function setFolderState(payload: {
  valueFolder?: string;
  folderVideos?: unknown[];
}): EditorCommand {
  return { type: "SET_FOLDER_STATE", payload };
}

// ─── Tool selection ───────────────────────────────────────────────────────────

export type EditorTool = "select" | "trackSelect" | "rippleEdit" | "razor" | "pen" | "rectangle" | "hand" | "text";

export function setTool(tool: EditorTool): EditorCommand {
  return { type: "SET_TOOL", payload: { tool } };
}

// ─── Upload/Files Commands ────────────────────────────────────────────────

export function addUpload(upload: UploadedFile): EditorCommand {
  return { type: "ADD_UPLOAD", payload: { upload } };
}

export function updateUpload(id: string, patch: Partial<UploadedFile>): EditorCommand {
  return { type: "UPDATE_UPLOAD", payload: { id, patch } };
}

export function removeUpload(id: string): EditorCommand {
  return { type: "REMOVE_UPLOAD", payload: { id } };
}

export function clearUploads(): EditorCommand {
  return { type: "CLEAR_UPLOADS", payload: undefined };
}

export function addFolder(folder: ProjectFolder): EditorCommand {
  return { type: "ADD_FOLDER", payload: { folder } };
}

export function removeFolder(id: string): EditorCommand {
  return { type: "REMOVE_FOLDER", payload: { id } };
}

export function renameFolder(id: string, name: string): EditorCommand {
  return { type: "RENAME_FOLDER", payload: { id, name } };
}

export function moveFileToFolder(fileId: string, folderId: string | null): EditorCommand {
  return { type: "MOVE_FILE_TO_FOLDER", payload: { fileId, folderId } };
}

export function addMediaAsset(asset: MediaAsset): EditorCommand {
  return { type: "ADD_MEDIA_ASSET", payload: { asset } };
}

export function setUploadModal(show: boolean): EditorCommand {
  return { type: "SET_UPLOAD_MODAL", payload: { show } };
}

// ─── Font State Commands ───────────────────────────────────────────────────

export function setFonts(fonts: FontData[]): EditorCommand {
  return { type: "SET_FONTS", payload: { fonts } };
}

// ─── Keyframe State Commands ────────────────────────────────────────────────

export function setKeyframeTrack(
  clipId: string,
  property: string,
  track: KeyframeTrack
): EditorCommand {
  return { type: "SET_KEYFRAME_TRACK", payload: { clipId, property, track } };
}

export function removeKeyframeTrack(clipId: string, property: string): EditorCommand {
  return { type: "REMOVE_KEYFRAME_TRACK", payload: { clipId, property } };
}

/**
 * Write several channels of one clip in a single dispatch. Use this whenever a
 * gesture produces a set of tracks that only make sense together (mask path
 * tracking's six affine channels): applied one-by-one they cost one undo entry
 * each, and a single undo then leaves the evaluator sampling a half-rewound
 * affine.
 */
export function setKeyframeTracks(
  clipId: string,
  tracks: Record<string, KeyframeTrack>
): EditorCommand {
  return { type: "SET_KEYFRAME_TRACKS", payload: { clipId, tracks } };
}

export function removeKeyframeTracks(
  clipId: string,
  properties: string[]
): EditorCommand {
  return { type: "REMOVE_KEYFRAME_TRACKS", payload: { clipId, properties } };
}

export function clearKeyframesForClip(clipId: string): EditorCommand {
  return { type: "CLEAR_KEYFRAMES_FOR_CLIP", payload: { clipId } };
}

// ─── Runtime Refs Commands ─────────────────────────────────────────────────
// Phase 3: SET_PLAYER_REF is gone with the Remotion player — the native
// playback clock owns the playhead, so there is no player instance to store.
// SET_SCENE_MOVEABLE_REF stays: the drag/gesture controller is UI chrome,
// not preview rendering.

export function setSceneMoveableRef(ref: unknown): EditorCommand {
  return { type: "SET_SCENE_MOVEABLE_REF", payload: { ref } };
}

export function setBackground(background: { type: "color" | "image"; value: string }): EditorCommand {
  return { type: "SET_BACKGROUND", payload: { background } };
}

export function setViewTimeline(visible: boolean): EditorCommand {
  return { type: "SET_VIEW_TIMELINE", payload: { visible } };
}

// ─── Marker Commands ───────────────────────────────────────────────────────

export function addMarker(marker: TimelineMarker): EditorCommand {
  return { type: "ADD_MARKER", payload: { marker } };
}

export function removeMarker(id: string): EditorCommand {
  return { type: "REMOVE_MARKER", payload: { id } };
}

export function updateMarker(id: string, updates: Partial<TimelineMarker>): EditorCommand {
  return { type: "UPDATE_MARKER", payload: { id, updates } };
}

export function moveMarker(id: string, timeMs: number): EditorCommand {
  return { type: "MOVE_MARKER", payload: { id, timeMs } };
}

export function clearMarkers(): EditorCommand {
  return { type: "CLEAR_MARKERS", payload: undefined };
}

// --- Playback control ------------------------------------------------------
// Drives both the live Remotion player and the cached <video> element. The
// player.tsx component subscribes to ui.isPlaying and ui.playbackRate and
// applies them imperatively to whichever player path is active.
export function setPlaying(playing: boolean): EditorCommand {
  return { type: "SET_PLAYING", payload: { playing } };
}

/** Set the Mark In (work-area start) to a specific time, or null to clear. */
export function setMarkIn(timeMs: number | null): EditorCommand {
  return { type: "SET_MARK_IN", payload: { timeMs } };
}

/** Set the Mark Out (work-area end) to a specific time, or null to clear. */
export function setMarkOut(timeMs: number | null): EditorCommand {
  return { type: "SET_MARK_OUT", payload: { timeMs } };
}

/** Clear both Mark In and Mark Out. */
export function clearMarks(): EditorCommand {
  return { type: "CLEAR_MARKS", payload: {} };
}

export function setTimelinePlaybackRate(rate: number): EditorCommand {
  return { type: "SET_PLAYBACK_RATE", payload: { rate } };
}

export function rippleDelete(
  regions: { from: number; to: number }[],
  scope: { mode: "all-unlocked" } | { mode: "selected-tracks"; trackIds: string[] },
  opts?: { preserveLinkedSync?: boolean }
): EditorCommand {
  return {
    type: "RIPPLE_DELETE",
    payload: { regions, scope, preserveLinkedSync: opts?.preserveLinkedSync ?? true },
  };
}