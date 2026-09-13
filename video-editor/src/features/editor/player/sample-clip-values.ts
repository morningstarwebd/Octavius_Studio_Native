/**
 * Render-time sampling of built-in clip properties that are NOT transform
 * fields and NOT effect params — volume, the four quick Adjustments
 * (blur/brightness/contrast/saturation) and crop edges.
 *
 * Player items re-render every frame (Remotion), so they can sample these
 * directly during render — same evaluated state the RAF driver feeds to
 * transforms/effect params. One source of truth, three consumers:
 *   RAF driver   → transform patches + effect param overrides
 *   render-time  → volume / adjustments / crop (this file)
 *
 * Returns null fast when the clip has no relevant tracks, so non-animated
 * clips keep their existing memoized paths untouched.
 */

import { getKeyframesDirect, sampleValueDirect } from "../store/use-keyframe-store";

export const RUNTIME_CLIP_VALUE_KEYS = [
  "volume",
  "blur",
  "brightness",
  "contrast",
  "saturation",
  "cropLeft",
  "cropRight",
  "cropTop",
  "cropBottom",
] as const;

export type RuntimeClipValueKey = (typeof RUNTIME_CLIP_VALUE_KEYS)[number];
export type RuntimeClipValues = Partial<Record<RuntimeClipValueKey, number>>;

export function sampleRuntimeClipValues(
  clipId: string,
  clipLocalMs: number
): RuntimeClipValues | null {
  const clipKFs = getKeyframesDirect()[clipId];
  if (!clipKFs) return null;

  // Cheap intersection test first — most clips have no tracks here.
  let out: RuntimeClipValues | null = null;
  for (const key of RUNTIME_CLIP_VALUE_KEYS) {
    const track = clipKFs[key];
    if (!track || track.keyframes.length === 0) continue;
    if (!out) out = {};
    out[key] = sampleValueDirect(clipId, key, clipLocalMs);
  }
  return out;
}
