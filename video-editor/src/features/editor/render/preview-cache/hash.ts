/**
 * preview-cache/hash.ts
 *
 * Pure functions for stable, normalized hashing of engine state.
 *
 *  - hashClip(clip, globalGrading)   -> per-clip effect/grading/rotoscope digest
 *  - hashSegment(state, range)       -> full composited-timeline digest
 *
 * Order-insensitive over arrays that conceptually represent unordered sets
 * (e.g. appliedEffects on a single clip is order-sensitive, but a list of
 * clips in a segment is order-insensitive because display order is determined
 * by track.order).
 *
 * FNV-1a 32-bit over a deterministic JSON string. Stable across object
 * key reordering because we deep-sort keys before stringifying.
 */

import type {
  AppliedEffect,
  Clip,
  GlobalGradingState,
  Project,
  Transition,
  Track,
} from "../../engine/engine-core";

// ---- FNV-1a 32-bit ----
// 32-bit FNV over the input string. Hex output, 8 chars.

const FNV_OFFSET = 0x811c9dc5;
const FNV_PRIME = 0x01000193;

export function fnv1a32(input: string): string {
  let h = FNV_OFFSET;
  for (let i = 0; i < input.length; i++) {
    h ^= input.charCodeAt(i);
    h = Math.imul(h, FNV_PRIME) >>> 0;
  }
  return h.toString(16).padStart(8, "0");
}

// ---- Cache-marker keys (excluded from hashes) ----
//
// These fields are written into clip.details by the preview-cache
// commands themselves (applyPreviewCache / applySegmentCache). They are
// bookkeeping, not pixel-affecting state, so they must never enter the
// composition hash. Including them would cause the cache to invalidate
// itself the moment it is created, which is why the green band used to
// vanish right after rendering finished.
const CACHE_MARKER_KEYS: ReadonlySet<string> = new Set([
  "previewCacheId",
  "previewCacheSourceHash",
  "previewSegmentCacheId",
  "previewSegmentSourceHash",
  // V2 segment cache marker written by applySegmentCache. Must be
  // excluded or the cache invalidates itself the moment it is created.
  "segmentHash",
  // Legacy destructive-render markers. No code path writes these any
  // more, but if any old persisted project still has them they must
  // not affect the hash.
  "rendered",
  "originalSrc",
]);

function stripCacheMarkers(
  details: Record<string, unknown> | undefined,
): Record<string, unknown> {
  if (!details) return {};
  const out: Record<string, unknown> = {};
  for (const k of Object.keys(details)) {
    if (CACHE_MARKER_KEYS.has(k)) continue;
    out[k] = details[k];
  }
  return out;
}

// ---- Normalized JSON ----

function isObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function normalize(value: unknown): unknown {
  if (value === null || value === undefined) return null;
  if (Array.isArray(value)) return value.map(normalize);
  if (isObject(value)) {
    const out: Record<string, unknown> = {};
    const keys = Object.keys(value).sort();
    for (const k of keys) out[k] = normalize((value as Record<string, unknown>)[k]);
    return out;
  }
  return value;
}

function digest(value: unknown): string {
  return fnv1a32(JSON.stringify(normalize(value)));
}

// ---- Effect hashing ----

/**
 * Stable hash of the parts of a clip that affect what its pixels look like.
 */
export function hashEffectsAndDetails(clip: Clip): string {
  return digest({
    id: clip.id,
    type: clip.type,
    appliedEffects: (clip.appliedEffects ?? []).map((e) => ({
      id: e.id,
      kind: e.kind,
      enabled: e.enabled,
      params: e.params,
    })),
    details: stripCacheMarkers(clip.details),
    transform: {
      x: clip.transform?.x,
      y: clip.transform?.y,
      scaleX: clip.transform?.scaleX,
      scaleY: clip.transform?.scaleY,
      rotate: clip.transform?.rotate,
      opacity: clip.transform?.opacity,
      flipX: clip.transform?.flipX,
      flipY: clip.transform?.flipY,
    },
    trim: clip.trim,
    display: clip.display,
    rotoscopeMatteSetId: clip.rotoscopeMatteSetId ?? null,
    rotoscopeMatteVersion: clip.rotoscopeMatteVersion ?? null,
    rotoscopeMatteQuality: clip.rotoscopeMatteQuality ?? null,
  });
}

/**
 * Stable hash of the global grading slice.
 */
export function hashGlobalGrading(grading: GlobalGradingState | undefined): string {
  if (!grading) return digest({ enabled: false });
  return digest({
    enabled: grading.enabled,
    params: grading.params ?? {},
  });
}

/**
 * V1 clip-cache hash.
 */
export function hashClip(clip: Clip, globalGrading: GlobalGradingState | undefined): {
  effectHash: string;
  gradingHash: string;
  rotoscopeVersion: number;
} {
  return {
    effectHash: hashEffectsAndDetails(clip),
    gradingHash: hashGlobalGrading(globalGrading),
    rotoscopeVersion:
      clip.rotoscopeMatteSetId !== undefined
        ? hashStringToInt(clip.rotoscopeMatteSetId) ^ (clip.rotoscopeMatteVersion ?? 0)
        : 0,
  };
}

function hashStringToInt(s: string): number {
  let h = 0;
  for (let i = 0; i < s.length; i++) {
    h = ((h << 5) - h + s.charCodeAt(i)) | 0;
  }
  return h;
}

// ---- Segment hashing (V2) ----

export function clipsInRange(state: Project, startMs: number, endMs: number): Clip[] {
  const out: Clip[] = [];
  for (const clip of Object.values(state.clips)) {
    if (!clip) continue;
    const cFrom = clip.display?.from ?? 0;
    const cTo = clip.display?.to ?? 0;
    if (cTo <= startMs) continue;
    if (cFrom >= endMs) continue;
    out.push(clip);
  }
  out.sort((a, b) => a.id.localeCompare(b.id));
  return out;
}

export function transitionsInRange(state: Project, startMs: number, endMs: number): Transition[] {
  const out: Transition[] = [];
  for (const t of Object.values(state.transitions ?? {})) {
    if (!t) continue;
    const overlap = transitionOverlapMs(t, state);
    if (overlap.endMs <= startMs) continue;
    if (overlap.startMs >= endMs) continue;
    out.push(t);
  }
  out.sort((a, b) => a.id.localeCompare(b.id));
  return out;
}

function transitionOverlapMs(
  t: Transition,
  state: Project,
): { startMs: number; endMs: number } {
  const outgoing = state.clips[t.outgoingClipId];
  if (!outgoing) return { startMs: 0, endMs: 0 };
  const cut = outgoing.display.to;
  switch (t.alignment) {
    case "start":
      return { startMs: cut, endMs: cut + t.durationMs };
    case "end":
      return { startMs: cut - t.durationMs, endMs: cut };
    case "center":
    default: {
      const half = t.durationMs / 2;
      return { startMs: cut - half, endMs: cut + half };
    }
  }
}

export function hashSegment(
  state: Project,
  startMs: number,
  endMs: number,
  canvas: { width: number; height: number },
  fps: number,
): {
  compositionHash: string;
  clipIds: string[];
  transitionIds: string[];
} {
  const clips = clipsInRange(state, startMs, endMs);
  const transitions = transitionsInRange(state, startMs, endMs);

  const trackOrder = new Map<string, number>();
  for (const t of Object.values(state.tracks) as Track[]) {
    trackOrder.set(t.id, t.order);
  }

  const composition = {
    canvas,
    fps,
    range: { startMs, endMs },
    grading: state.globalGrading,
    tracks: Object.values(state.tracks)
      .map((t) => ({ id: t.id, order: t.order, group: t.group, hidden: t.hidden }))
      .sort((a, b) => a.id.localeCompare(b.id)),
    clips: clips.map((c) => ({
      id: c.id,
      type: c.type,
      trackId: c.trackId,
      trackOrder: trackOrder.get(c.trackId) ?? 0,
      display: c.display,
      trim: c.trim,
      transform: {
        x: c.transform?.x,
        y: c.transform?.y,
        scaleX: c.transform?.scaleX,
        scaleY: c.transform?.scaleY,
        rotate: c.transform?.rotate,
        opacity: c.transform?.opacity,
        flipX: c.transform?.flipX,
        flipY: c.transform?.flipY,
      },
      appliedEffects: (c.appliedEffects ?? []).map((e: AppliedEffect) => ({
        id: e.id,
        kind: e.kind,
        enabled: e.enabled,
        params: e.params,
      })),
      details: stripCacheMarkers(c.details),
      rotoscopeMatteSetId: c.rotoscopeMatteSetId ?? null,
      rotoscopeMatteVersion: c.rotoscopeMatteVersion ?? null,
    })),
    transitions: transitions.map((t) => ({
      id: t.id,
      kind: t.kind,
      outgoingClipId: t.outgoingClipId,
      incomingClipId: t.incomingClipId,
      durationMs: t.durationMs,
      alignment: t.alignment,
      easing: t.easing,
      params: t.params,
      reverse: t.reverse,
    })),
  };

  return {
    compositionHash: digest(composition),
    clipIds: clips.map((c) => c.id),
    transitionIds: transitions.map((t) => t.id),
  };
}
