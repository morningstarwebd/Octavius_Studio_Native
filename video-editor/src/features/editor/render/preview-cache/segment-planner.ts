/**
 * preview-cache/segment-planner.ts
 *
 * Adaptive timeline segment planner for V2.
 *
 * Splits a [startMs, endMs] range into segments, split at:
 *   - transition starts/ends
 *   - rotoscope clip starts/ends
 *   - track add/remove boundaries
 *   - heavy-effect regions (>= 2 GPU effects active on a video clip)
 *
 * Segment sizing is tier-aware: lower tiers use larger segments
 * to reduce storage and improve scrubbing performance.
 *
 * NOTE: Caption/text clips are OVERLAYS that render on top of video.
 * They do NOT create segment boundaries — the bake engine captures
 * them via the slow Remotion path when hasEffectsInRange detects them.
 *
 * The 5s minimum is bypassed for hard structural boundaries.
 */

import type { Clip, Project, Track, Transition } from "../../engine/engine-core";
import type { SegmentCacheEntry } from "./types";
import type { PreviewTier } from "./preview-tiers";
import { TIER_CONFIG, calculateSegmentSize } from "./preview-tiers";
import { dbg } from "../../utils/debug-logger";

export interface SegmentPlan {
  startMs: number;
  endMs: number;
  boundaryReason: SegmentCacheEntry["boundaryReason"];
}

const MIN_SEGMENT_MS = 5_000;
const TARGET_SEGMENT_MS = 30_000;
const MAX_SEGMENT_MS = 60_000;

// Legacy constants — used as fallback when no tier is provided
const DEFAULT_TIER: PreviewTier = "medium";

const HEAVY_EFFECT_KINDS = new Set([
  "lumetri-color",
  "hsl-secondary",
  "asc-cdl",
  "color-balance",
  "tint",
  "extract",
  "sharpen",
  "camera-blur",
  "gaussian-blur",
  "directional-blur",
  "reduce-interlace-flicker",
  "unsharp-mask",
  "radial-blur",
  "displacement-map",
  "motion-blur",
]);

interface Boundary {
  atMs: number;
  reason: SegmentCacheEntry["boundaryReason"];
}

function collectHardBoundaries(state: Project, from: number, to: number): Boundary[] {
  const out: Boundary[] = [];
  // Track boundaries: use the first and last clip on each track,
  // plus detect gaps between consecutive clips.
  const tracks = Object.values(state.tracks) as Track[];
  for (const track of tracks) {
    const clipsOnTrack = Object.values(state.clips)
      .filter((c) => c.trackId === track.id)
      .filter((c) => c.display.to > from && c.display.from < to)
      .sort((a, b) => a.display.from - b.display.from);
    if (clipsOnTrack.length > 0) {
      out.push({ atMs: clipsOnTrack[0].display.from, reason: "track" });
      // Add boundaries at every clip boundary for gap detection.
      for (let i = 0; i < clipsOnTrack.length - 1; i++) {
        const gap = clipsOnTrack[i + 1].display.from - clipsOnTrack[i].display.to;
        if (gap >= 5000) {
          // Large gap: create explicit gap segment boundary.
          out.push({ atMs: clipsOnTrack[i].display.to, reason: "gap" });
          out.push({ atMs: clipsOnTrack[i + 1].display.from, reason: "gap" });
        } else if (gap > 0) {
          // Small gap < 5s: still create track boundaries so the
          // gap is covered but segments aren't forced to split.
          out.push({ atMs: clipsOnTrack[i].display.to, reason: "track" });
          out.push({ atMs: clipsOnTrack[i + 1].display.from, reason: "track" });
        }
      }
      out.push({ atMs: clipsOnTrack[clipsOnTrack.length - 1].display.to, reason: "track" });
    }
  }
  // Rotoscope boundaries (structural — must split segments).
  // Caption/text clips are OVERLAYS — they do NOT force boundaries.
  for (const clip of Object.values(state.clips) as Clip[]) {
    if (clip.display.to <= from || clip.display.from >= to) continue;
    if (clip.isRotoscopeSubject || clip.rotoscopeSourceTrackId) {
      out.push({ atMs: clip.display.from, reason: "rotoscope" });
      out.push({ atMs: clip.display.to, reason: "rotoscope" });
    }
  }
  // Transition boundaries.
  for (const t of Object.values(state.transitions ?? {}) as Transition[]) {
    if (!t) continue;
    const out_clip = state.clips[t.outgoingClipId];
    if (!out_clip) continue;
    const cut = out_clip.display.to;
    let s: number, e: number;
    if (t.alignment === "start") { s = cut; e = cut + t.durationMs; }
    else if (t.alignment === "end") { s = cut - t.durationMs; e = cut; }
    else { const half = t.durationMs / 2; s = cut - half; e = cut + half; }
    if (e > from && s < to) {
      out.push({ atMs: Math.max(from, s), reason: "transition" });
      out.push({ atMs: Math.min(to, e), reason: "transition" });
    }
  }
  // Heavy-effect regions: scan in 1s buckets.
  const step = 1_000;
  for (let t = from; t < to; t += step) {
    const heavy = isHeavyAt(state, t);
    if (heavy) out.push({ atMs: t, reason: "heavy-effect" });
  }
  // Dedup + sort.
  out.sort((a, b) => a.atMs - b.atMs);
  return out;
}

function isHeavyAt(state: Project, ms: number): boolean {
  for (const clip of Object.values(state.clips) as Clip[]) {
    if (ms < clip.display.from || ms >= clip.display.to) continue;
    if (clip.type !== "video") continue;
    const heavy = (clip.appliedEffects ?? []).filter(
      (e) => e.enabled !== false && HEAVY_EFFECT_KINDS.has(e.kind),
    ).length;
    if (heavy >= 2) return true;
  }
  return false;
}

/**
 * Plan adaptive segments covering [startMs, endMs]. The list is ordered,
 * non-overlapping, and each segment is at most `MAX_SEGMENT_MS` long.
 *
 * When a tier is provided, segment sizing is adaptive based on the
 * tier's configuration and timeline density.  Without a tier, the
 * default 30s target is used.
 *
 * @param state - Current project state
 * @param startMs - Start of range to segment
 * @param endMs - End of range to segment
 * @param tier - Optional preview tier for adaptive sizing
 * @param clipCount - Total clip count (for density calculation)
 */
export function planSegments(
  state: Project,
  startMs: number,
  endMs: number,
  tier?: PreviewTier,
  clipCount?: number,
): SegmentPlan[] {
  if (endMs <= startMs) return [];

  // Determine segment sizing based on tier
  const activeTier = tier ?? DEFAULT_TIER;
  const durationMs = endMs - startMs;
  const clips = clipCount ?? Object.keys(state.clips).length;
  const targetMs = calculateSegmentSize(durationMs, clips, activeTier);
  const maxMs = Math.min(MAX_SEGMENT_MS, targetMs * 2);
  const tierConfig = TIER_CONFIG[activeTier];

  dbg("planner", `planSegments: tier=${activeTier}, target=${targetMs}ms, max=${maxMs}ms, maxSegments=${tierConfig.maxSegments}`, {
    durationMs,
    clips,
    targetMs,
    maxMs,
  });

  const boundaries = collectHardBoundaries(state, startMs, endMs);
  const out: SegmentPlan[] = [];
  let cursor = startMs;
  let lastReason: SegmentCacheEntry["boundaryReason"] = "start";

  while (cursor < endMs) {
    let next = Math.min(endMs, cursor + targetMs);

    // Snap down to the nearest hard boundary within [cursor + MIN, next + 1s].
    const windowEnd = Math.min(endMs, cursor + maxMs);
    let snapped = false;
    for (const b of boundaries) {
      if (b.atMs <= cursor) continue;
      if (b.atMs > windowEnd) break;
      // Only snap if it leaves at least MIN_SEGMENT_MS, unless this is
      // a hard structural boundary (transition / rotoscope /
      // track) which we honor even for short regions.
      const length = b.atMs - cursor;
      const isHard = b.reason === "transition" || b.reason === "rotoscope" ||
        b.reason === "track" || b.reason === "gap";
      if (length >= MIN_SEGMENT_MS || isHard) {
        next = b.atMs;
        lastReason = b.reason;
        snapped = true;
        break;
      }
    }

    if (!snapped && next - cursor < MIN_SEGMENT_MS && cursor + MIN_SEGMENT_MS <= endMs) {
      // Force a min-length segment.
      next = Math.min(endMs, cursor + MIN_SEGMENT_MS);
    }
    if (next > windowEnd) next = windowEnd;

    const reason: SegmentCacheEntry["boundaryReason"] =
      cursor === startMs ? "start" : lastReason;
    out.push({ startMs: cursor, endMs: next, boundaryReason: reason });
    cursor = next;
  }

  // Mark the final segment's reason.
  if (out.length > 0) {
    out[out.length - 1].boundaryReason = "end";
  }
  return out;
}
