/**
 * Legacy animation aliases — preserve MEANING, not just key names.
 *
 * An alias that renames a key but substitutes the catalog's default duration,
 * stagger or easing is a breaking migration. The resolver therefore takes the
 * full legacy spec and returns a copy with only the name changed.
 */

import type { CaptionSpec, ClipSpec } from "./catalog";

/** Subtitle legacy keys → canonical caption entry names. Evidence:
 *  control-item/common/subtitle-animation.tsx ANIMATION_TYPES. */
export const LEGACY_CAPTION_ALIASES: Readonly<Record<string, string>> = {
  "fade-in-full": "fadeIn",
  "scale-up-0": "scalePop",
  "typewriter-effect": "typeIn",
  "slide-left": "slideLeft",
  "slide-right": "slideRight",
  "slide-up": "slideUp",
  "slide-down": "slideDown",
  "jump": "bounce",
  "pop": "popUp",
  // caption-words.tsx dropdown keys (TXT-002 canonical-writer migration):
  // horizontal slide, zoom-in scale and pulse map to their gallery
  // equivalents by labelled meaning, preserving entry semantics.
  "translate-x": "slideLeft",
  "scale-up-08": "zoomIn",
  "scale-down-12": "popUp",
  "pulse": "pulseGlow",
};

export function resolveCaptionEntry(legacyKey: string): string {
  return LEGACY_CAPTION_ALIASES[legacyKey] ?? legacyKey;
}

export type CaptionTimingField = "durationMs" | "perWordStaggerMs";

export interface CaptionResolution {
  spec: CaptionSpec;
  /** Timing fields carried over from the legacy value, never replaced by defaults. */
  preserved: readonly CaptionTimingField[];
}

/** Resolve a legacy caption spec while keeping every timing field intact. */
export function resolveCaptionSpec(legacy: CaptionSpec): CaptionResolution {
  const preserved: CaptionTimingField[] = ["durationMs"];
  if (legacy.perWordStaggerMs !== undefined) preserved.push("perWordStaggerMs");
  return {
    spec: {
      ...legacy,
      entry: resolveCaptionEntry(legacy.entry),
    },
    preserved,
  };
}

/** Clip keys are currently identical across catalogs — identity by design. */
export function resolveClipSpec(legacy: ClipSpec): ClipSpec {
  return { ...legacy };
}
