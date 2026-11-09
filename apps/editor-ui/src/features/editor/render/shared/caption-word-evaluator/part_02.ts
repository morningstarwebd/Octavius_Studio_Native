// Part 2 of the split module (mechanical; logic unchanged).
import { ANIMATION_FUNCTIONS, SETTLED_STATE, createAnimationFunctions } from "./part_01";
import {
  parseColor,
  serializeCanonicalWord,
  type CanonicalAnimationMeta,
  type CanonicalAnimOutput,
  type CanonicalWord,
  type CanonicalWordInput,
} from "../canonical";


// ─── Per-word animation evaluation (the renderer's exact math, headless) ───

export interface ResolvedWordAnimation {
  readonly opacity: number;
  readonly scale: number;
  readonly translateX: number;
  readonly translateY: number;
  readonly blur: number;
  readonly isActive: boolean;
  readonly isAppeared: boolean;
  readonly animStartFrame: number;
  readonly animEndFrame: number;
  readonly progress: number;
}

export function evaluateWordAnimationAtFrame(
  startMs: number,
  endMs: number,
  index: number,
  frame: number,
  fps: number,
  animationKey: string,
  perWordStaggerMs: number,
  animationDurationSec: number
): ResolvedWordAnimation {
  const startSec = startMs / 1000;
  const endSec = endMs / 1000;
  const startFrame = Math.round(startSec * fps);
  const endFrame = Math.round(endSec * fps);

  const isActive = frame >= startFrame && frame <= endFrame;
  const isAppeared = frame > startFrame;

  // Stagger delay
  const staggerFrames = Math.round(((perWordStaggerMs * index) / 1000) * fps);
  const animStartFrame = startFrame + staggerFrames;
  const animEndFrame = animStartFrame + Math.round(animationDurationSec * fps);
  const progress =
    animEndFrame > animStartFrame
      ? Math.max(0, Math.min(1, (frame - animStartFrame) / (animEndFrame - animStartFrame)))
      : 1;

  // Fast path: settled word.
  if (frame >= animEndFrame) {
    return {
      opacity: 1,
      scale: 1,
      translateX: 0,
      translateY: 0,
      blur: 0,
      isActive,
      isAppeared,
      animStartFrame,
      animEndFrame,
      progress: 1,
    };
  }

  const animFn = ANIMATION_FUNCTIONS[animationKey];
  if (!animFn) {
    return {
      opacity: 1,
      scale: 1,
      translateX: 0,
      translateY: 0,
      blur: 0,
      isActive,
      isAppeared,
      animStartFrame,
      animEndFrame,
      progress,
    };
  }

  const helpers = createAnimationFunctions(frame, animStartFrame, animEndFrame);
  const state = { ...SETTLED_STATE, ...animFn(helpers) };
  const blur =
    typeof state.filter === "string" && state.filter.includes("blur(")
      ? parseFloat(state.filter.replace(/[^0-9.]/g, "")) || 0
      : 0;

  return {
    opacity: state.opacity,
    scale: state.scale,
    translateX: state.translateX,
    translateY: state.translateY,
    blur,
    isActive,
    isAppeared,
    animStartFrame,
    animEndFrame,
    progress,
  };
}

// ─── Canonical animation metadata (diagnostic + parity signal) ─────────────

export function animationKindFor(key: string): CanonicalAnimationMeta["kind"] {
  const k = key.toLowerCase();
  if (k === "none" || k === "" || k === "plain") return "none";
  if (k.includes("slideupimpact")) return "slide-up-impact";
  if (k.includes("staggeredlinereveal")) return "staggered-line-reveal";
  if (k.includes("wordreveal")) return "word-reveal";
  if (k.includes("pulseglow") || k === "pulse") return "pulse-glow";
  if (k.includes("karaoke")) return "karaoke";
  if (k.includes("typein") || k.includes("typewriter")) return "type-in";
  if (k.includes("slideup")) return "slide-up";
  if (k.includes("slidedown")) return "slide-down";
  if (k.includes("slideleft")) return "slide-left";
  if (k.includes("slideright")) return "slide-right";
  if (k.includes("scalepop") || k.includes("scale") || k.includes("jump")) return "scale-pop";
  if (k.includes("bounce")) return "bounce";
  if (k.includes("fade") || k.includes("captionanimation")) return "fade-in";
  return "fade-in";
}

// ─── Full headless per-word evaluation ─────────────────────────────────────

export interface ResolvedCaptionWord {
  readonly index: number;
  readonly text: string;
  readonly startMs: number;
  readonly endMs: number;
  readonly lineIndex: number;
  readonly positionInLine: number;
  readonly lineWordCount: number;
  x: number;
  y: number;
  readonly width: number;
  readonly height: number;
  readonly isActive: boolean;
  readonly isAppeared: boolean;
  readonly isKeyword: boolean;
  readonly isPower: boolean;
  readonly fillColor: string;
  readonly opacity: number;
  readonly fontSize: number;
  readonly fontWeight: number;
  readonly fontFamily: string;
  readonly fontStyle: string;
  readonly letterSpacing: number;
  readonly lineHeight: number;
  readonly wordSpacing: number;
  readonly textAlign: "left" | "center" | "right" | "justify";
  readonly textShadow: string;
  readonly stroke: string;
  readonly gradient: string | null;
  readonly animationState: ResolvedWordAnimation;
}

export interface ResolvedCaptionEvaluation {
  readonly words: readonly ResolvedCaptionWord[];
  readonly layoutMode: string;
  readonly animationDuration: number;
  readonly perWordStaggerMs: number;
  /** Immutable LayoutResult — single geometry artifact (§3 of TRANSFORM_CONTRACT.md). */
  readonly layout: ResolvedLayoutResult;
}

// ─── LayoutResult (immutable after creation; RenderGraph transports only) ──

export interface ResolvedLineMetric {
  readonly lineIndex: number;
  readonly height: number;
  readonly width: number;
  readonly startX: number;
  readonly startY: number;
  readonly wordCount: number;
}

export interface ResolvedLayoutResult {
  readonly version: number;
  readonly boxWidth: number;
  readonly boxHeight: number;
  readonly baseline: number;
  readonly contentBounds: { x0: number; y0: number; x1: number; y1: number };
  readonly pivot: { x: number; y: number };
  readonly lineMetrics: readonly ResolvedLineMetric[];
  readonly lineCount: number;
  readonly wordCount: number;
  readonly layoutHash: string;
}

export const LAYOUT_VERSION = 1;
