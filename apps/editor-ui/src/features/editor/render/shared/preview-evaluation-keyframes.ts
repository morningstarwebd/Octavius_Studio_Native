/**
 * render/shared/preview-evaluation-keyframes.ts — canonical keyframe interpolation.
 *
 * Delegates to engine/keyframe-engine.ts segmentProgress (hard rule §1.15).
 * Eliminates duplicate cubic bezier solvers and shadow preset evaluators.
 */

import type { ExportKeyframeTrack } from "../export/types";
import { segmentProgress, type Keyframe } from "../../engine/keyframe-engine";

export function interpolateKeyframes(
  keyframes: ExportKeyframeTrack["keyframes"],
  timeMs: number,
  defaultValue: number
): number {
  if (keyframes.length === 0) return defaultValue;

  const toNumber = (v: unknown): number =>
    typeof v === "number" ? v : Number(v) || 0;

  let prev = keyframes[0];
  let next = keyframes[keyframes.length - 1];

  for (let i = 0; i < keyframes.length; i++) {
    const kf = keyframes[i];
    if (kf.time <= timeMs) {
      prev = kf;
      next = keyframes[i + 1] ?? kf;
    }
    if (kf.time > timeMs) {
      next = kf;
      break;
    }
  }

  if (timeMs >= next.time) return toNumber(next.value);
  if (timeMs <= prev.time) return toNumber(prev.value);

  const rawMode = (prev as unknown as { outgoingInterpolation?: string; interpolation?: string }).outgoingInterpolation
    ?? (prev as unknown as { interpolation?: string }).interpolation
    ?? "linear";
  if (String(rawMode) === "hold" || String(rawMode) === "step") return toNumber(prev.value);

  const t = (timeMs - prev.time) / (next.time - prev.time);
  const yRaw = segmentProgress(prev as unknown as Keyframe, next as unknown as Keyframe, t);
  const y = Number.isFinite(yRaw) ? yRaw : t;
  return toNumber(prev.value) + (toNumber(next.value) - toNumber(prev.value)) * y;
}
