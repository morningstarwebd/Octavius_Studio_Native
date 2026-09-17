/**
 * player/renderer-selector.ts
 *
 * Pure function that determines which rendering path to use.
 * Extracted from player.tsx to make path selection deterministic,
 * testable, and free of side effects.
 *
 * The fidelity policy is configurable: callers pass a FidelityPolicy
 * that controls whether text/caption segments use the fast or slow path.
 */

import type { SegmentCacheResult } from "../render/preview-cache/use-segment-cache";
import { diagnostics } from "../render/diagnostics";

export type RendererPath = "live" | "cached";

export type FidelityPolicy = "draft" | "high-quality";

let lastRendererPath: RendererPath = "live";

/**
 * Determine which rendering path to use.
 *
 * @param segmentCache - Current segment cache result
 * @param isBaking - Whether a segment bake is in progress
 * @param hasGPUEffects - Whether the current segment has GPU-only effects
 * @param cachedVideoReady - Whether the cached <video> has decoded its first frame
 * @param fidelity - Fidelity policy: "draft" uses fast path for text, "high-quality" uses slow
 * @param hasTextOrCaption - Whether the segment contains text/caption clips
 */
export function selectRenderer(
  segmentCache: SegmentCacheResult,
  isBaking: boolean,
  hasGPUEffects: boolean,
  cachedVideoReady: boolean,
  fidelity: FidelityPolicy,
  hasTextOrCaption: boolean,
): RendererPath {
  // Never use cached path during bake
  if (isBaking) return "live";

  // Never use cached path for GPU-only effects
  if (hasGPUEffects) return "live";

  // In high-quality mode, text/caption segments use the slow path
  if (fidelity === "high-quality" && hasTextOrCaption) return "live";

  // Cache must be green with a valid URL and decoded first frame
  if (
    segmentCache.status === "green" &&
    segmentCache.url &&
    segmentCache.entry &&
    cachedVideoReady
  ) {
    if (lastRendererPath !== "cached") {
      diagnostics.emit("renderer-change", { from: lastRendererPath, to: "cached", reason: "cache-ready" });
      lastRendererPath = "cached";
    }
    return "cached";
  }

  const path: RendererPath = "live";
  if (path !== lastRendererPath) {
    diagnostics.emit("renderer-change", {
      from: lastRendererPath,
      to: path,
      reason: !cachedVideoReady ? "video-not-ready" : "cache-miss",
    });
    lastRendererPath = path;
  }
  return path;
}

/**
 * Determine whether the live Remotion sync loop should run.
 * Returns false when the cached path is active (to avoid
 * dual playhead writers).
 */
export function shouldRunLiveSync(
  renderer: RendererPath,
  isPlaying: boolean,
): boolean {
  return renderer === "live" && isPlaying;
}
