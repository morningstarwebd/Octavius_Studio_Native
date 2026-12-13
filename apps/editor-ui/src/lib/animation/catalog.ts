/**
 * Domain-specific animation catalog — typed specs, NOT one flat name list.
 *
 * A2 establishes contracts and names. Per-preset values mirror existing
 * authorities exactly; source-contract tests pin them until A3 adapters make
 * the original owners consume this catalog directly.
 */

import type { EaseSpec } from "./core/easing";
import type { TransitionEasing } from "../../features/editor/transitions/easing";
import {
  getKeyframeFor,
  KEYFRAME_FOR_PRESET,
  previewDurationCss,
} from "./presets";

export type AnimationDomain = "ui" | "panel" | "caption" | "clip" | "transition";

export interface CaptionSpec {
  domain: "caption";
  entry: string;
  durationMs: number;
  perWordStaggerMs?: number;
}

export interface ClipSpec {
  domain: "clip";
  key: string;
  keyframe: string;
  category: "slide" | "pop" | "zoom" | "type" | "spin" | "flip" | "rotate";
  durationMs: number;
  staggerMs: number;
  direction?: "normal" | "reverse";
  loop?: boolean;
}

export interface PanelSpec {
  domain: "panel";
  id: string;
  durationMs: number;
  easing: EaseSpec;
  features?: readonly ("transform" | "opacity" | "filter" | "path" | "fill")[];
}

export interface TransitionSpec {
  domain: "transition";
  easing: TransitionEasing;
}

export interface UiSpec {
  domain: "ui";
  id: string;
  durationMs: number;
  easing: EaseSpec;
}

export type AnimationSpec = CaptionSpec | ClipSpec | PanelSpec | TransitionSpec | UiSpec;

/** Caption entry keys — mirrors `AnimationEntry` in caption-template-types.ts. */
export const CAPTION_ENTRY_KEYS: readonly string[] = [
  "none", "fadeIn", "slideUp", "scalePop", "bounce", "pulseGlow",
  "wordReveal", "karaoke", "typeIn", "slideUpImpact", "staggeredLineReveal",
  "softFocus",
];

/** Clip/gallery animations — values mirror animation-gallery-panel/part_01.ANIMATIONS. */
export const CLIP_ANIMATIONS: readonly ClipSpec[] = [
  { domain: "clip", key: "slideUp", keyframe: "anim-slide-bottom", category: "slide", durationMs: 250, staggerMs: 40 },
  { domain: "clip", key: "slideDown", keyframe: "anim-slide-top", category: "slide", durationMs: 250, staggerMs: 40, direction: "reverse" },
  { domain: "clip", key: "slideLeft", keyframe: "anim-slide-right", category: "slide", durationMs: 250, staggerMs: 40 },
  { domain: "clip", key: "slideRight", keyframe: "anim-slide-left", category: "slide", durationMs: 250, staggerMs: 40 },
  { domain: "clip", key: "popUp", keyframe: "anim-pop-bounce", category: "pop", durationMs: 250, staggerMs: 35 },
  { domain: "clip", key: "popDown", keyframe: "anim-pop-bounce", category: "pop", durationMs: 250, staggerMs: 35, direction: "reverse" },
  { domain: "clip", key: "zoomIn", keyframe: "anim-pop", category: "zoom", durationMs: 220, staggerMs: 35 },
  { domain: "clip", key: "zoomOut", keyframe: "anim-pop", category: "zoom", durationMs: 220, staggerMs: 35, direction: "reverse" },
  { domain: "clip", key: "typewriter", keyframe: "anim-typewriter", category: "type", durationMs: 400, staggerMs: 0 },
  { domain: "clip", key: "spin", keyframe: "anim-spin-loop", category: "spin", durationMs: 1000, staggerMs: 0, loop: true },
  { domain: "clip", key: "flip", keyframe: "anim-flip-loop", category: "flip", durationMs: 1000, staggerMs: 0, loop: true },
  { domain: "clip", key: "rotation", keyframe: "anim-rotate", category: "rotate", durationMs: 300, staggerMs: 50 },
];

/** Genie panel timings — values mirror genie-animation.ts GENIE_DURATIONS/EASINGS. */
export const PANEL_ANIMATIONS: readonly PanelSpec[] = [
  {
    domain: "panel",
    id: "genie.hide",
    durationMs: 420,
    easing: { kind: "bezier", points: [0.32, 0.72, 0, 1] },
    features: ["transform", "opacity", "filter"],
  },
  {
    domain: "panel",
    id: "genie.show",
    durationMs: 380,
    easing: { kind: "bezier", points: [0.16, 1, 0.3, 1] },
    features: ["transform", "opacity", "filter"],
  },
];

const CLIP_BY_KEY = new Map(CLIP_ANIMATIONS.map((a) => [a.key, a]));
const PANEL_BY_ID = new Map(PANEL_ANIMATIONS.map((a) => [a.id, a]));

export function getClipAnimation(key: string): ClipSpec | undefined {
  return CLIP_BY_KEY.get(key);
}

export function getPanelAnimation(id: string): PanelSpec | undefined {
  return PANEL_BY_ID.get(id);
}

// Catalog view of the existing preset-key map (presets.ts stays the authority
// for its current callers; no component migration in A2).
export { getKeyframeFor, KEYFRAME_FOR_PRESET, previewDurationCss };
