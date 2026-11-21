/**
 * Shared animation-preset data.
 *
 * The three preset-button UIs (clip picker, inline grid, caption picker)
 * legitimately render differently. What they share is this mapping from a
 * preset key to its live CSS keyframe name, and the preview duration clamp.
 */

/** Preset key → CSS keyframe name registered in `css-keyframes.ts`. */
export const KEYFRAME_FOR_PRESET: Readonly<Record<string, string>> = {
  rotateIn: "anim-rotate",
  rotateOut: "anim-rotate",
  flipIn: "anim-flip",
  flipOut: "anim-flip",
  popIn: "anim-pop-bounce",
  popOut: "anim-pop-bounce",
  handwritingIn: "anim-handwriting",
  handwritingOut: "anim-handwriting",
  shakeHorizontalIn: "anim-shake-x",
  shakeHorizontalOut: "anim-shake-x",
  shakeVerticalIn: "anim-shake-y",
  shakeVerticalOut: "anim-shake-y",
};

/** Live preview keyframe for a preset, or null when it has no live animation. */
export function getKeyframeFor(presetKey: string): string | null {
  return KEYFRAME_FOR_PRESET[presetKey] ?? null;
}

/** Preview tile duration: 1.2s for loops, clamped 250–1200ms otherwise. */
export function previewDurationCss(type: "in" | "out" | "loop"): string {
  if (type === "loop") return "1.2s";
  return `${Math.max(250, Math.min(1200, 700))}ms`;
}
