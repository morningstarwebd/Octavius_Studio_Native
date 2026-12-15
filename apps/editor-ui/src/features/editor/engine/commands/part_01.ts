// Part 1 of the split module (mechanical; logic unchanged).
import type { EditorCommand, Clip, Track, Transform, AppliedEffect, TimelineMarker, KeyframeTrack, MediaAsset, ProjectFolder, UploadedFile, FontData, Transition, TransitionPlacement } from "../engine-core";
import { nanoid } from "../engine-core";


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
    /** Repoint the clip at another registered asset (e.g. Audio Lab bake). */
    assetId?: string;
    /** Legacy keyframe-id projection; kept consistent with keyframesByClip. */
    keyframeIds?: string[];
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
