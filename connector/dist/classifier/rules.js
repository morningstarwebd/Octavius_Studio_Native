/**
 * connector/src/classifier/rules.ts
 *
 * Single source of truth for what is translatable vs baked.
 */
export const TRANSLATABLE_EFFECT_KINDS = new Set([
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
export const TRANSLATABLE_TRANSITION_FAMILIES = new Set([
    "dissolve",
    "fade",
]);
export const TRANSLATABLE_TRANSITION_KINDS = new Set([
    "fade",
    "crossDissolve",
    "cross-dissolve",
    "dipToBlack",
    "dip-to-black",
]);
/** Clip types that have no native xmeml representation — must be baked. */
export const ALWAYS_BAKED_CLIP_TYPES = new Set([
    "text",
    "caption",
    "motion-graphic",
    "shape",
    "colormatte",
    "adjustment",
    "overlay",
]);
export function hasUnsupportedMasks(details) {
    // Any mask definition beyond a simple rect/oval without feather is baked.
    const mask = details["mask"];
    const masks = details["masks"];
    if (masks && masks.length > 0)
        return true;
    if (mask && typeof mask === "object") {
        const t = mask["type"];
        // oval/rect with feather > 0 is unsupported
        if (t === "custom")
            return true;
        const feather = mask["feather"];
        if (typeof feather === "number" && feather > 0)
            return true;
    }
    return false;
}
export function hasComplexTransform(transform) {
    // Non-uniform scale or flip via negative scale requires an extra filter;
    // still translatable — not baked. Caller decides TRANSLATE vs NATIVE.
    return false;
}
export function hasTimeRemap(keyframesByClip, clipId) {
    const byProp = keyframesByClip[clipId];
    if (!byProp)
        return false;
    // Check canonical keyframe properties that imply time remapping.
    const track = byProp["timeRemap"] ?? byProp["playbackRate"];
    if (!track)
        return false;
    const t = track;
    if (!t.keyframes || t.keyframes.length === 0)
        return false;
    // If any keyframe exists, it's a remap — even a single keyframe with value != 1
    // For V1, any presence -> MANUAL.
    return true;
}
