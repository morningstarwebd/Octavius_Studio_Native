/**
 * connector/src/classifier/rules.ts
 *
 * Single source of truth for what is translatable vs baked.
 */

export const TRANSLATABLE_EFFECT_KINDS = new Set<string>([
  "brightness",
  "contrast",
  "brightness-contrast",
  "saturation",
  "blur",
  "gaussian-blur",
  "crop",
  // audio
  "volume",
  "audio-volume",
]);

/** Transition families that map to Cross Dissolve in xmeml. */
export const TRANSLATABLE_TRANSITION_FAMILIES = new Set<string>([
  "dissolve",
  "fade",
]);

export const TRANSLATABLE_TRANSITION_KINDS = new Set<string>([
  "fade",
  "crossDissolve",
  "cross-dissolve",
  "dipToBlack",
  "dip-to-black",
]);

/** Clip types that have no native xmeml representation — must be baked. */
export const ALWAYS_BAKED_CLIP_TYPES = new Set<string>([
  "text",
  "caption",
  "motion-graphic",
  "shape",
  "colormatte",
  "adjustment",
  "overlay",
]);

export function hasUnsupportedMasks(details: Record<string, unknown>): boolean {
  // Any mask definition beyond a simple rect/oval without feather is baked.
  const mask = details["mask"] as Record<string, unknown> | undefined;
  const masks = details["masks"] as unknown[] | undefined;
  if (masks && masks.length > 0) return true;
  if (mask && typeof mask === "object") {
    const t = (mask as Record<string, unknown>)["type"];
    // oval/rect with feather > 0 is unsupported
    if (t === "custom") return true;
    const feather = (mask as Record<string, unknown>)["feather"];
    if (typeof feather === "number" && feather > 0) return true;
  }
  return false;
}

export function hasComplexTransform(transform: {
  scaleX: number;
  scaleY: number;
  flipX: boolean;
  flipY: boolean;
}): boolean {
  // Non-uniform scale or flip via negative scale requires an extra filter;
  // still translatable — not baked. Caller decides TRANSLATE vs NATIVE.
  return false;
}

export function hasTimeRemap(
  keyframesByClip: Record<string, Record<string, { property: string; keyframes: { value: unknown }[] }>>,
  clipId: string,
): boolean {
  const byProp = keyframesByClip[clipId];
  if (!byProp) return false;
  // Check canonical keyframe properties that imply time remapping.
  const track = (byProp as Record<string, unknown>)["timeRemap"] ?? (byProp as Record<string, unknown>)["playbackRate"];
  if (!track) return false;
  const t = track as { keyframes?: unknown[]; property?: string };
  if (!t.keyframes || t.keyframes.length === 0) return false;
  // If any keyframe exists, it's a remap — even a single keyframe with value != 1
  // For V1, any presence -> MANUAL.
  return true;
}
