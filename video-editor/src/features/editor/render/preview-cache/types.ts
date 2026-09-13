/**
 * preview-cache/types.ts
 *
 * Non-destructive preview cache entries.
 *
 * Two kinds share one schema:
 *  - `clip`     (V1): a single clip baked into a webm at full quality
 *  - `segment`  (V2): a [startMs, endMs] window of the full composited
 *                    timeline baked into a webm
 *
 * Both kinds store a blob in IndexedDB and a metadata entry in a sibling
 * store. The metadata is also mirrored into the project localStorage under
 * the `previewCache` sub-tree so the cache survives page refresh.
 */

import type { EditorCommand, Project } from "../../engine/engine-core";

export type PreviewCacheKind = "clip" | "segment";

/**
 * Rendering fidelity policy.
 * Controls whether text/caption segments use the fast bake
 * path (Canvas 2D approximation) or the slow Remotion path
 * (full animation support).
 *
 * "draft" — fast bake for everything including text/captions.
 *           Faster bake, acceptable for casual editing.
 * "high-quality" — text/captions use slow Remotion path.
 *                   Perfect fidelity, slower bake.
 */
export type FidelityPolicy = "draft" | "high-quality";

export type PreviewCacheCodec =
  | "video/webm;codecs=vp9"
  | "video/webm;codecs=vp8"
  | "video/webm";

export interface PreviewCacheEntryBase {
  id: string;
  kind: PreviewCacheKind;
  rootSequenceId: string;
  blobKey: string;
  codec: PreviewCacheCodec;
  width: number;
  height: number;
  fps: number;
  compositionHash: string;
  createdAt: number;
  lastValidAt: number;
  status: "fresh" | "stale";
  reason?: string;
}

export interface ClipCacheEntry extends PreviewCacheEntryBase {
  kind: "clip";
  clipId: string;
  startMs: number;
  endMs: number;
  effectHash: string;
  gradingHash: string;
  rotoscopeVersion: number;
}

export interface SegmentCacheEntry extends PreviewCacheEntryBase {
  kind: "segment";
  startMs: number;
  endMs: number;
  boundaryReason:
    | "transition"
    | "caption"
    | "rotoscope"
    | "track"
    | "gap"
    | "heavy-effect"
    | "max-length"
    | "min-length"
    | "start"
    | "end";
  clipIds: string[];
  transitionIds: string[];
}

export type PreviewCacheEntry = ClipCacheEntry | SegmentCacheEntry;

// @deprecated — use CacheState instead. Will be removed after migration.
export type PreviewCacheStatus = "green" | "yellow" | "red";

/**
 * Explicit cache state model.
 * Replaces the green/yellow/red + fresh/stale combination.
 *
 * Migration: callers should switch to CacheState.
 * PreviewCacheStatus will be removed once all callers are updated.
 */
export type CacheState =
  | "missing"   // No cache entry exists
  | "baking"    // Bake in progress
  | "ready"     // Fresh, validated, URL available
  | "stale"     // Exists but composition hash mismatch
  | "invalid";  // Corrupted or unplayable

export interface PreviewCachePersistShape {
  entries: Record<string, PreviewCacheEntry>;
  lastPruneAt: number;
}

export const PREVIEW_CACHE_DB_NAME = "preview-cache-v1";
export const PREVIEW_CACHE_BLOBS_STORE = "blobs";
export const PREVIEW_CACHE_ENTRIES_STORE = "entries";
export const PREVIEW_CACHE_PERSIST_KEY = "acs_project_v1::previewCache";

export type EngineAction = EditorCommand | { type: string; payload?: unknown } | null | undefined;

export interface InvalidateContext {
  prev: Project;
  next: Project;
  action: EngineAction;
}
