/**
 * connector/src/classifier/rules.ts
 *
 * Single source of truth for what is translatable vs baked.
 */
export declare const TRANSLATABLE_EFFECT_KINDS: Set<string>;
/** Transition families that map to Cross Dissolve in xmeml. */
export declare const TRANSLATABLE_TRANSITION_FAMILIES: Set<string>;
export declare const TRANSLATABLE_TRANSITION_KINDS: Set<string>;
/** Clip types that have no native xmeml representation — must be baked. */
export declare const ALWAYS_BAKED_CLIP_TYPES: Set<string>;
export declare function hasUnsupportedMasks(details: Record<string, unknown>): boolean;
export declare function hasComplexTransform(transform: {
    scaleX: number;
    scaleY: number;
    flipX: boolean;
    flipY: boolean;
}): boolean;
export declare function hasTimeRemap(keyframesByClip: Record<string, Record<string, {
    property: string;
    keyframes: {
        value: unknown;
    }[];
}>>, clipId: string): boolean;
