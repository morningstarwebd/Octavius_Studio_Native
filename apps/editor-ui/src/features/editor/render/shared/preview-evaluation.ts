/**
 * render/shared/preview-evaluation.ts — Canonical evaluator for Preview and Export
 *
 * Single source of truth for both renderers.
 * - evaluateClipAtTime(): per-clip evaluation (used by Preview's styles.ts)
 * - evaluateSceneAtTime(): full scene evaluation (used by Export and new Preview path)
 *
 * The evaluator is split by concern (plan §437) and this file is the public
 * entry: it owns the scene cache and re-exports every type and helper so
 * existing importers are unchanged.
 *   - preview-evaluation-types.ts          — result shapes
 *   - preview-evaluation-keyframes.ts      — canonical keyframe interpolation
 *   - preview-evaluation-typography.ts     — text/caption style resolution
 *   - preview-evaluation-transform.ts      — transform + effects
 *   - preview-evaluation-resolved-style.ts — semantic style extraction
 *   - preview-evaluation-clip-at-time.ts   — per-clip entry
 *   - preview-evaluation-clip.ts           — scene-clip adapter + audio graph
 */

import type { EvaluationInput, EvaluableClip } from "./evaluation-input";
import type { EvaluatedScene } from "./evaluated-scene";
import { EvaluationCache } from "./evaluation-cache";
import { EVALUATOR_VERSION } from "../export/types";
import {
  buildAudioGraph,
  evaluateClipCanonical,
} from "./preview-evaluation-clip";

export type {
  EvaluatedEffects,
  EvaluatedTransform,
  EvaluatedTypography,
  PreviewEvaluation,
} from "./preview-evaluation-types";
export { interpolateKeyframes } from "./preview-evaluation-keyframes";
export { evaluateClipAtTime } from "./preview-evaluation-clip-at-time";

// ─── Scene-Level Evaluation ────────────────────────────────────────────────

const sceneCache = new EvaluationCache();

/**
 * Evaluate the full scene at a given time.
 *
 * This is the canonical evaluator entry point for both Preview and Export.
 * Returns an EvaluatedScene that renderers consume directly.
 */
export function evaluateSceneAtTime(
  input: EvaluationInput,
  timeMs: number,
): EvaluatedScene {
  const trackOrder = input.getTrackOrder();
  const activeClips = input.getActiveClips(timeMs);

  const evaluatedClips = activeClips.map((clip: EvaluableClip, index: number) => {
    const clipRev = input.sceneRevision.clips.get(clip.id);
    const key = EvaluationCache.key(clip.id, clipRev, timeMs, EVALUATOR_VERSION);
    const cached = sceneCache.get(key);
    if (cached) return cached;

    const evaluated = evaluateClipCanonical(clip, timeMs, input, index, trackOrder);
    sceneCache.set(key, evaluated);
    return evaluated;
  });

  const audioGraph = buildAudioGraph(evaluatedClips);

  return {
    version: EVALUATOR_VERSION,
    revision: input.sceneRevision,
    timeMs,
    fps: input.fps,
    width: input.width,
    height: input.height,
    background: input.background,
    clips: evaluatedClips,
    audioGraph,
  };
}

/**
 * Invalidate the scene cache for a specific clip.
 */
export function invalidateClipCache(clipId: string): void {
  sceneCache.invalidateClip(clipId);
}

/**
 * Invalidate the entire scene cache.
 */
export function invalidateSceneCache(): void {
  sceneCache.invalidateAll();
}
