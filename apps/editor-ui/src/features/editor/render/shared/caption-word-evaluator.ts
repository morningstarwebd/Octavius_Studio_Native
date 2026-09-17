/**
 * caption-word-evaluator.ts — headless TS caption evaluator (Phase 2).
 *
 * The single headless implementation of per-word caption evaluation shared by
 * PREVIEW and EXPORT. Pure functions only — no DOM, no Remotion, no React.
 *
 * Responsibilities (evaluator only — renderers never duplicate this):
 *  - semantic layout (rows/lines from `evaluateCaptionLayout`)
 *  - per-word state (active/appeared/keyword/power) + per-word overrides
 *  - typography + fill color resolution (active/appeared/keyword colors)
 *  - word-animation evaluation (the math formerly inlined in
 *    caption-word-renderer.tsx / caption-word-animations.ts)
 *  - emission of fully-resolved canonical words (via canonical.ts serializer)
 *
 * The animation math here is the verbatim, dependency-free port of
 * caption-word-animations.ts (which is now a re-export shim of this module).
 */

import { evaluateCaptionLayout } from "./caption-layout";
import type { EvaluableClip } from "./evaluation-input";
import {
  parseColor,
  serializeCanonicalWord,
  type CanonicalAnimationMeta,
  type CanonicalAnimOutput,
  type CanonicalWord,
  type CanonicalWordInput,
} from "./canonical";

// ─── Pure interpolation (Remotion-equivalent, dependency-free) ─────────────

export function clampInterpolate(
  input: number,
  inputRange: readonly [number, number],
  outputRange: readonly [number, number],
  easing?: (t: number) => number
): number {
  const [i0, i1] = inputRange;
  const [o0, o1] = outputRange;
  const span = i1 - i0;
  let t = span === 0 ? 0 : (input - i0) / span;
  if (input <= i0) t = 0;
  else if (input >= i1) t = 1;
  if (easing) t = easing(t);
  return o0 + (o1 - o0) * t;
}

export interface WordAnimationState {
  opacity: number;
  scale: number;
  translateX: number;
  translateY: number;
  filter?: string;
}

export const SETTLED_STATE: Readonly<WordAnimationState> = Object.freeze({
  opacity: 1,
  scale: 1,
  translateX: 0,
  translateY: 0,
});

// ─── Helpers (ported verbatim from caption-word-animations.ts) ─────────────

export const createInterpolationHelpers = (
  currentFrame: number,
  startAtFrame: number,
  endAtFrame: number
) => {
  const safe =
    Number.isFinite(startAtFrame) &&
    Number.isFinite(endAtFrame) &&
    endAtFrame > startAtFrame;

  const interpolateScale = (from: number, to: number) => {
    if (!safe) return to;
    return clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to]);
  };

  const interpolateOpacity = (from: number, to: number) => {
    if (!safe) return to;
    return clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to]);
  };

  const interpolatePulse = () => {
    if (!safe) return 1;
    const midFrame = (startAtFrame + endAtFrame) / 2;
    if (currentFrame <= midFrame) {
      return clampInterpolate(currentFrame, [startAtFrame, midFrame], [1, 1.2]);
    }
    return clampInterpolate(currentFrame, [midFrame, endAtFrame], [1.2, 1]);
  };

  const handleMidFrameAnimation = (
    scaleFrom: number,
    scaleTo: number,
    opacityFrom?: number,
    opacityTo?: number
  ): Partial<WordAnimationState> => {
    if (!safe) return { scale: scaleTo, opacity: opacityTo };
    const midFrame = startAtFrame + (endAtFrame - startAtFrame) / 2;
    const result: Partial<WordAnimationState> = {};
    if (currentFrame <= midFrame) {
      result.scale = clampInterpolate(
        currentFrame,
        [startAtFrame, midFrame],
        [scaleFrom, scaleTo]
      );
      if (opacityFrom !== undefined && opacityTo !== undefined) {
        result.opacity = clampInterpolate(
          currentFrame,
          [startAtFrame, midFrame],
          [opacityFrom, opacityTo]
        );
      }
    } else {
      result.scale = clampInterpolate(
        currentFrame,
        [midFrame, endAtFrame],
        [scaleTo, scaleFrom]
      );
    }
    return result;
  };

  return {
    interpolateScale,
    interpolateOpacity,
    interpolatePulse,
    handleMidFrameAnimation,
  };
};

export const createAnimationFunctions = (
  currentFrame: number,
  startAtFrame: number,
  endAtFrame: number
) => {
  const {
    interpolateScale,
    interpolateOpacity,
    interpolatePulse,
    handleMidFrameAnimation,
  } = createInterpolationHelpers(currentFrame, startAtFrame, endAtFrame);

  const fadeIn = (from = 0, to = 1) => ({
    opacity: interpolateOpacity(from, to),
  });

  const scaleAnim = (from: number, to = 1, easing?: (t: number) => number) => ({
    scale: !Number.isFinite(startAtFrame) ||
      !Number.isFinite(endAtFrame) ||
      !(endAtFrame > startAtFrame)
      ? to
      : clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to], easing),
  });

  const translateXAnim = (from: number, to = 0) => ({
    translateX: interpolateScale(from, to),
  });

  const translateYAnim = (from: number, to: number, easing?: (t: number) => number) => ({
    translateY: !Number.isFinite(startAtFrame) ||
      !Number.isFinite(endAtFrame) ||
      !(endAtFrame > startAtFrame)
      ? to
      : clampInterpolate(currentFrame, [startAtFrame, endAtFrame], [from, to], easing || ((t) => t)),
  });

  const midFrameAnim = (
    scaleFrom: number,
    scaleTo: number,
    opacityFrom?: number,
    opacityTo?: number
  ) => handleMidFrameAnimation(scaleFrom, scaleTo, opacityFrom, opacityTo);

  const pulseAnim = () => ({
    scale: interpolatePulse(),
  });

  return {
    fadeIn,
    scaleAnim,
    translateXAnim,
    translateYAnim,
    midFrameAnim,
    pulseAnim,
    interpolateOpacity,
  };
};

// ─── Animation configuration (moved verbatim; single source of truth) ──────

export const ANIMATION_CONFIGS: Record<
  string,
  (helpers: ReturnType<typeof createAnimationFunctions>) => Partial<WordAnimationState>
> = {
  captionAnimation5: ({ fadeIn }) => fadeIn(0.7),
  captionAnimation7: ({ scaleAnim }) => scaleAnim(0),
  captionAnimation13: ({ scaleAnim }) => scaleAnim(0),
  captionAnimation14: ({ scaleAnim }) => scaleAnim(0.8),
  captionAnimation22: ({ scaleAnim }) => scaleAnim(0.8),
  captionAnimation23: ({ scaleAnim, translateXAnim, translateYAnim }) => ({
    scale: scaleAnim(1.2, 1).scale,
    translateX: translateXAnim(0, 10).translateX,
    translateY: translateYAnim(0, 10, (t) => t * t).translateY,
  }),
  captionAnimation11: () => ({ opacity: 0 }),
  captionAnimation18: ({ fadeIn }) => fadeIn(0.5),
  captionAnimation27: ({ scaleAnim }) => scaleAnim(1.4, 1),

  // Fade-in animations
  letteeTracy: ({ fadeIn }) => fadeIn(),
  captionAnimation15: ({ fadeIn }) => fadeIn(),
  captionAnimation20: ({ fadeIn }) => fadeIn(),
  captionAnimation30: ({ fadeIn }) => fadeIn(),
  captionAnimation33: ({ fadeIn }) => fadeIn(),
  captionAnimation62: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword8: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword10: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword17: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword37: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword41: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword44: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword76: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword79: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword82: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword86: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword93: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword94: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword97: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword99: ({ fadeIn }) => fadeIn(),
  captionAnimationKeyword106: ({ fadeIn }) => fadeIn(),

  // Combined animations
  captionAnimationKeyword77: ({ fadeIn, translateXAnim }) => ({
    ...fadeIn(),
    ...translateXAnim(30, 0),
  }),
  captionAnimationKeyword85: ({ fadeIn, translateXAnim }) => ({
    ...fadeIn(),
    ...translateXAnim(30, 0),
  }),
  captionAnimationKeyword24: ({ midFrameAnim }) => midFrameAnim(1, 1.2),
  captionAnimationKeyword30: ({ midFrameAnim }) => midFrameAnim(1, 1.2),
  captionAnimationKeyword34: ({ fadeIn, midFrameAnim }) => ({
    ...fadeIn(),
    ...midFrameAnim(1, 1.2),
  }),
  captionAnimationKeyword38: ({ midFrameAnim }) => midFrameAnim(1, 1.2, 0, 1),
  captionAnimationKeyword95: ({ midFrameAnim }) => midFrameAnim(1, 1.2, 0, 1),
  captionAnimationKeyword89: ({ midFrameAnim }) => midFrameAnim(0, 1.2, 0, 1),
};

export const ANIMATION_FUNCTIONS: Record<
  string,
  (helpers: ReturnType<typeof createAnimationFunctions>) => Partial<WordAnimationState>
> = {
  none: () => ({}),
  "fade-in-full": ({ fadeIn }) => fadeIn(),
  "fade-in-partial-05": ({ fadeIn }) => fadeIn(0.5),
  "fade-in-partial-07": ({ fadeIn }) => fadeIn(0.7),
  "scale-up-0": ({ scaleAnim }) => scaleAnim(0),
  "scale-up-08": ({ scaleAnim }) => scaleAnim(0.8),
  "scale-down-12": ({ scaleAnim }) => scaleAnim(1.2),
  "scale-down-14": ({ scaleAnim }) => scaleAnim(1.4),
  "translate-x": ({ translateXAnim }) => translateXAnim(30, 0),
  "translate-y": ({ translateYAnim }) => translateYAnim(0, 10, (t) => t * t),
  jump: ({ scaleAnim, translateXAnim }) => ({
    ...scaleAnim(0.8),
    ...translateXAnim(30, 0),
  }),
  pulse: ({ pulseAnim }) => pulseAnim(),

  // Power Word Detection animation types (frame-based equivalents)
  fadeIn: ({ fadeIn }) => fadeIn(0, 1),

  slideUp: ({ fadeIn, translateYAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(30, 0),
  }),

  scalePop: ({ fadeIn, scaleAnim }) => ({
    ...fadeIn(0, 1),
    ...scaleAnim(0.6, 1, (t: number) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }),
  }),

  slideUpImpact: ({ fadeIn, translateYAnim, scaleAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(30, 0, (t: number) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }),
    ...scaleAnim(0.85, 1, (t: number) => {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }),
  }),

  bounce: ({ fadeIn, translateYAnim }) => ({
    ...fadeIn(0, 1),
    ...translateYAnim(-40, 0, (t: number) => {
      const c4 = (2 * Math.PI) / 3;
      return t === 0 ? 0 : t === 1 ? 1 : Math.pow(2, -10 * t) * Math.sin((t * 10 - 0.75) * c4) + 1;
    }),
  }),

  pulseGlow: ({ fadeIn, pulseAnim }) => ({
    ...fadeIn(0, 1),
    ...pulseAnim(),
  }),

  wordReveal: ({ interpolateOpacity }) => ({
    opacity: interpolateOpacity(0, 1),
    filter: `blur(${interpolateOpacity(8, 0)}px)`,
  }),

  karaoke: ({ fadeIn, scaleAnim }) => ({
    ...fadeIn(0.3, 1),
    ...scaleAnim(0.9, 1),
  }),

  typeIn: ({ fadeIn }) => fadeIn(0, 1),

  staggeredLineReveal: ({ fadeIn, translateXAnim }) => ({
    ...fadeIn(0, 1),
    ...translateXAnim(-20, 0),
  }),
};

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

/**
 * Deterministic layout hash. SHA-256 over box, pivot, baseline, line metrics
 * and words. The Rust evaluator must produce the identical hash; CI fails on
 * mismatch. Only geometry fields are hashed — never styling. Synchronous so
 * the (sync) evaluation pipeline is unaffected.
 */
export function computeLayoutHash(
  layout: Omit<ResolvedLayoutResult, "layoutHash">,
  words: readonly { x: number; y: number; width: number; height: number; lineIndex: number }[]
): string {
  const parts: string[] = [];
  parts.push(`v=${layout.version}`);
  parts.push(`box=${layout.boxWidth.toFixed(6)},${layout.boxHeight.toFixed(6)}`);
  parts.push(`baseline=${layout.baseline.toFixed(6)}`);
  parts.push(`pivot=${layout.pivot.x.toFixed(6)},${layout.pivot.y.toFixed(6)}`);
  parts.push(`bounds=${layout.contentBounds.x0.toFixed(6)},${layout.contentBounds.y0.toFixed(6)},${layout.contentBounds.x1.toFixed(6)},${layout.contentBounds.y1.toFixed(6)}`);
  for (const lm of layout.lineMetrics) {
    parts.push(`line=${lm.lineIndex},${lm.height.toFixed(6)},${lm.width.toFixed(6)},${lm.startX.toFixed(6)},${lm.startY.toFixed(6)},${lm.wordCount}`);
  }
  // Words contribute positions/size/line identity only (geometry, not style).
  for (const w of words) {
    parts.push(`w=${w.lineIndex},${w.x.toFixed(6)},${w.y.toFixed(6)},${w.width.toFixed(6)},${w.height.toFixed(6)}`);
  }
  return sha256HexSync(parts.join("|"));
}

/** Compact synchronous SHA-256 (FIPS 180-4) over a UTF-8 string. */
function sha256HexSync(message: string): string {
  const msg = new TextEncoder().encode(message);
  const K = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  ] as const;
  const h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
  const h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
  const l = msg.length;
  const bitLen = l * 8;
  // 512-bit blocks, message padded with 0x80, zeros, and the 64-bit bit length.
  const paddedLen = ((l + 8) >> 6 << 6) + 64;
  const buf = new Uint8Array(paddedLen);
  buf.set(msg, 0);
  buf[l] = 0x80;
  const dv = new DataView(buf.buffer);
  dv.setUint32(paddedLen - 8, Math.floor(bitLen / 0x100000000));
  dv.setUint32(paddedLen - 4, bitLen >>> 0);
  const H = [h0, h1, h2, h3, h4, h5, h6, h7];
  const W = new Int32Array(64);
  const rotr = (x: number, n: number) => (x >>> n) | (x << (32 - n));
  const s0 = (x: number) => rotr(x, 7) ^ rotr(x, 18) ^ (x >>> 3);
  const s1 = (x: number) => rotr(x, 17) ^ rotr(x, 19) ^ (x >>> 10);
  const S0 = (x: number) => rotr(x, 2) ^ rotr(x, 13) ^ rotr(x, 22);
  const S1 = (x: number) => rotr(x, 6) ^ rotr(x, 11) ^ rotr(x, 25);
  const ch = (x: number, y: number, z: number) => (x & y) ^ (~x & z);
  const maj = (x: number, y: number, z: number) => (x & y) ^ (x & z) ^ (y & z);
  const add = (...xs: number[]) => xs.reduce((a, b) => (a + b) | 0, 0) | 0;
  for (let off = 0; off < paddedLen; off += 64) {
    for (let i = 0; i < 16; i++) W[i] = dv.getInt32(off + i * 4);
    for (let i = 16; i < 64; i++) W[i] = add(W[i - 16], s0(W[i - 15]), W[i - 7], s1(W[i - 2]));
    let [a, b, c, d, e, f, g, h] = H;
    for (let i = 0; i < 64; i++) {
      const t1 = add(h, S1(e), ch(e, f, g), K[i], W[i]);
      const t2 = add(S0(a), maj(a, b, c));
      h = g; g = f; f = e; e = add(d, t1);
      d = c; c = b; b = a; a = add(t1, t2);
    }
    H[0] = add(H[0], a); H[1] = add(H[1], b); H[2] = add(H[2], c); H[3] = add(H[3], d);
    H[4] = add(H[4], e); H[5] = add(H[5], f); H[6] = add(H[6], g); H[7] = add(H[7], h);
  }
  return H.map((x) => (x >>> 0).toString(16).padStart(8, "0")).join("");
}

interface WordState {
  word: string;
  start: number;
  end: number;
  is_keyword?: boolean;
  is_power?: boolean;
}

interface WordBehavior {
  mode: string;
  layoutMode?: "straight" | "break";
  inactiveWordOpacity?: number;
  activeWordColor?: string;
  highlightBackground?: string;
}

// ─── Color / opacity resolution (headless ports of caption-word-renderer) ──

function resolveWordColor(args: {
  isKeyword: boolean;
  isActive: boolean;
  isAppeared: boolean;
  wordBehavior: WordBehavior | undefined;
  color: string;
  activeColor: string;
  appearedColor: string;
  isKeywordColor: string;
  perWordColors?: Record<string, string>;
  wordIndex?: number;
}): string {
  const { perWordColors, wordIndex } = args;
  const override = perWordColors && wordIndex !== undefined ? perWordColors[wordIndex] : undefined;
  if (override) return override;
  const mode = args.wordBehavior?.mode ?? "plain";

  if (mode === "keywordHighlight") {
    if (args.isKeyword) {
      return args.isKeywordColor !== "transparent"
        ? args.isKeywordColor
        : (args.wordBehavior?.activeWordColor ?? args.activeColor);
    }
    return args.color;
  }

  if (mode === "currentWord") {
    if (args.isActive) return args.wordBehavior?.activeWordColor ?? args.activeColor;
    if (args.isAppeared) return args.appearedColor;
    return args.color;
  }

  if (mode === "bubbleHighlight" || mode === "singleWordPunch") {
    if (args.isKeyword) return args.wordBehavior?.activeWordColor ?? "#FFFFFF";
    return args.color;
  }

  if (mode === "blurInactive" || mode === "glass") {
    return args.color;
  }

  // plain, doubleLine, stackedLines, splitBlocks, retroPixel
  if (args.isActive) return args.wordBehavior?.activeWordColor ?? args.activeColor;
  if (args.isAppeared) return args.appearedColor;
  return args.color;
}

function resolveWordOpacity(args: {
  mode: string;
  isActive: boolean;
  isAppeared: boolean;
  animOpacity: number;
  inactiveWordOpacity?: number;
}): number {
  if (args.mode === "blurInactive") {
    // Respect the entry animation while running (wordReveal etc). Once it
    // settles, future words are dim, past/active words are full opacity.
    if (args.animOpacity < 1) return args.animOpacity;
    if (!args.isAppeared) return args.inactiveWordOpacity ?? 0.4;
    return args.animOpacity;
  }
  if (args.mode === "glass") return args.isActive ? 1 : 0.7;
  return args.animOpacity;
}

/**
 * Headless caption evaluation at absolute timeline `timeMs`.
 * Returns every word fully resolved (layout, state, typography, animation).
 * frame = round(timeMs / 1000 * fps).
 */
export interface CaptionBoxPlacement {
  readonly x?: number;
  readonly y?: number;
  readonly anchorX?: number;
  readonly anchorY?: number;
}

/**
 * Layout + fully-resolved words for a caption at a given time.
 *
 * Layout contract (TRANSFORM_CONTRACT.md §2/§5): the measured box is
 * content-sized (width = details.width || canvasWidth, height = totalHeight),
 * its top-left lands at the object's position (x,y), and the pivot is
 * (x + anchorX·boxW, y + anchorY·boxH). Words are canvas-absolute CENTER
 * points. There is no vertical centering of the block inside the canvas — the
 * editor preview is the ground truth.
 */
export function evaluateCaptionWordAtTime(
  clip: EvaluableClip,
  timeMs: number,
  fps: number,
  canvasWidth: number,
  canvasHeight: number,
  placement?: CaptionBoxPlacement
): ResolvedCaptionEvaluation | null {
  if (clip.type !== "caption") return null;

  const details = clip.details as Record<string, unknown>;
  const layout = evaluateCaptionLayout(clip, timeMs, canvasWidth, canvasHeight);
  if (!layout || layout.lines.length === 0) return null;

  const words = details.words as WordState[] | undefined;
  const wordBehavior = details.wordBehavior as WordBehavior | undefined;
  const animationKey = (details.animation as string) ?? "none";
  const animationDuration = ((details.animationDuration as number) ?? 200) / 1000;
  const perWordStaggerMs = (details.perWordStaggerMs as number) ?? 0;

  const color = (details.color as string) ?? "#FFFFFF";
  const activeColor = (details.activeColor as string) ?? "#FFD700";
  const appearedColor = (details.appearedColor as string) ?? "#FFFFFF";
  const isKeywordColor = (details.isKeywordColor as string) ?? "transparent";

  const wordColors = (details.wordColors as Record<string, string>) ?? {};
  const wordOpacities = (details.wordOpacities as Record<string, number>) ?? {};
  const wordSizes = (details.wordSizes as Record<string, number>) ?? {};
  const wordWeights = (details.wordWeights as Record<string, number>) ?? {};
  const wordFontFamilies = (details.wordFontFamilies as Record<string, string>) ?? {};
  const wordFontStyles = (details.wordFontStyles as Record<string, string>) ?? {};
  const wordLetterSpacings = (details.wordLetterSpacings as Record<string, number>) ?? {};

  const frame = Math.round((timeMs / 1000) * fps);
  const resolved: ResolvedCaptionWord[] = [];

  // Effective line height for a word, mirroring Rust's
  // HeuristicTextMeasurer::line_height(font_size, css):
  //   css missing/<=0  -> font_size * 1.2
  //   css > font_size*3 -> font_size * 1.2 (implausible px -> default)
  //   css <= 10        -> font_size * css (unitless multiplier)
  //   else             -> css (absolute px)
  const clipLineHeight = details.lineHeight as number | undefined;
  const lineHeightFor = (fontSizeValue: number): number => {
    if (
      clipLineHeight !== undefined &&
      Number.isFinite(clipLineHeight) &&
      clipLineHeight > 0
    ) {
      if (clipLineHeight > fontSizeValue * 3) return fontSizeValue * 1.2;
      if (clipLineHeight <= 10) return fontSizeValue * clipLineHeight;
      return clipLineHeight;
    }
    return fontSizeValue * 1.2;
  };

  // Mirror Rust apply_text_transform: canonical word text is the final
  // display text (after textTransform).
  const textTransform = (details.textTransform as string) ?? "none";
  const applyTextTransform = (w: string): string => {
    switch (textTransform) {
      case "uppercase":
        return w.toUpperCase();
      case "lowercase":
        return w.toLowerCase();
      case "capitalize":
        return w.length > 0
          ? w.charAt(0).toUpperCase() + w.slice(1)
          : w;
      default:
        return w;
    }
  };

  for (const line of layout.lines) {
    for (const word of line.words) {
      const anim = evaluateWordAnimationAtFrame(
        word.startMs,
        word.endMs,
        word.index,
        frame,
        fps,
        animationKey,
        perWordStaggerMs,
        animationDuration
      );

      const key = String(word.index);
      const isKeyword = word.isKeyword || word.isPower;
      const mode = wordBehavior?.mode ?? "plain";
      const fillColor = resolveWordColor({
        isKeyword,
        isActive: word.isActive,
        isAppeared: word.isAppeared,
        wordBehavior,
        color,
        activeColor,
        appearedColor,
        isKeywordColor,
        perWordColors: wordColors as Record<string, string> | undefined,
        wordIndex: word.index,
      });

      const fontSize = wordSizes[key] ?? word.fontSize;
      const fontWeight = wordWeights[key] ?? word.fontWeight;
      const fontFamily = wordFontFamilies[key] ?? word.fontFamily;
      const fontStyle = wordFontStyles[key] ?? word.fontStyle;
      // Effective letter-spacing mirrors the DOM preview: explicit per-word /
      // clip spacing wins; retroPixel forces 2px when unset
      // (caption-word-renderer resolvedLetterSpacing ?? (mode === "retroPixel" ? "2px" : undefined)).
      const letterSpacingRaw =
        wordLetterSpacings[key] ??
        (parseFloat(String(details.letterSpacing ?? 0)) || 0);
      const letterSpacing =
        letterSpacingRaw !== 0 ? letterSpacingRaw : mode === "retroPixel" ? 2 : 0;
      const resolvedText = applyTextTransform(word.text);
      const baseOpacity = resolveWordOpacity({
        mode,
        isActive: word.isActive,
        isAppeared: word.isAppeared,
        animOpacity: anim.opacity,
        inactiveWordOpacity: wordBehavior?.inactiveWordOpacity,
      });
      const opacityRaw = wordOpacities[key] ?? baseOpacity;
      const opacity = typeof opacityRaw === "string" ? parseFloat(opacityRaw) || baseOpacity : opacityRaw;

      resolved.push({
        index: word.index,
        text: resolvedText,
        startMs: word.startMs,
        endMs: word.endMs,
        lineIndex: word.lineIndex,
        positionInLine: word.positionInLine,
        lineWordCount: word.lineWordCount,
        x: 0,
        y: 0,
        // Width includes letter-spacing on every character (CSS letter-spacing
        // applies after each char, including the last) — mirrors native
        // layout_caption_ts_parity: measure(text) + ls * char_count.
        width: resolvedText.length * fontSize * 0.6 + resolvedText.length * letterSpacing,
        height: lineHeightFor(fontSize),
        isActive: word.isActive,
        isAppeared: word.isAppeared,
        isKeyword,
        isPower: word.isPower,
        fillColor,
        opacity,
        fontSize,
        fontWeight,
        fontFamily,
        fontStyle,
        letterSpacing,
        lineHeight: lineHeightFor(fontSize),
        wordSpacing: 0,
        textAlign: (line.alignment as ResolvedCaptionWord["textAlign"]) ?? "center",
        textShadow: word.textShadow,
        stroke: word.stroke,
        gradient: word.gradient,
        animationState: anim,
      });
    }
  }

  // LayoutResult pipeline (§3/§5 of TRANSFORM_CONTRACT.md). Measure into a
  // content-sized box, then place the box with its top-left at the object's
  // position. The block is NOT centered vertically in the canvas (no offsetY);
  // the preview — which hugs the top of its content box — is the ground truth.
  const lineHeights: number[] = layout.lines.map(
    (line) => (line.words.length > 0 ? resolved[line.words[0].index].height : 0)
  );
  const totalHeight = lineHeights.reduce((sum, h) => sum + h, 0);
  const boxWidth = Number(details.width) > 0 ? Number(details.width) : canvasWidth;
  const boxHeight = totalHeight;
  const boxX = placement?.x ?? 0;
  const boxY = placement?.y ?? 0;
  const anchorX = placement?.anchorX ?? 0.5;
  const anchorY = placement?.anchorY ?? 0.5;

  const lineMetrics: ResolvedLineMetric[] = [];
  let cursor = 0;
  // Inter-word space policy (parity with native `layout_caption_ts_parity`
  // and the DOM preview flex row): words advance by their width plus the
  // natural space-glyph width (+ configured wordSpacing). The space advance
  // mirrors HeuristicTextMeasurer.measure(" ") = fontSize * 0.6. Line width
  // includes (n-1) gaps so center/right alignment matches a flex row.
  const clipFontSize = (details.fontSize as number) ?? 32;
  const spaceAdvance = clipFontSize * 0.6;
  const wordSpacingExtra =
    typeof details.wordSpacing === "number"
      ? details.wordSpacing
      : parseFloat(String(details.wordSpacing ?? 0)) || 0;
  for (const line of layout.lines) {
    const lineWords = resolved.slice(cursor, cursor + line.words.length);
    cursor += line.words.length;
    const gapSum =
      (spaceAdvance + wordSpacingExtra) * Math.max(0, lineWords.length - 1);
    const lineWidth =
      lineWords.reduce((sum, w) => sum + w.width, 0) +
      gapSum;
    let x = 0;
    switch (line.alignment) {
      case "center":
        x = (boxWidth - lineWidth) / 2;
        break;
      case "right":
        x = boxWidth - lineWidth;
        break;
      default:
        x = 0;
    }
    const first = lineWords[0];
    const startY = first ? first.lineIndex * first.height : 0;
    lineMetrics.push({
      lineIndex: first?.lineIndex ?? 0,
      height: first?.height ?? 0,
      width: lineWidth,
      startX: x,
      startY,
      wordCount: lineWords.length,
    });
    for (const w of lineWords) {
      w.x = boxX + x + w.width / 2;
      w.y = boxY + w.lineIndex * w.height + w.height / 2;
      // Advance past this word; the trailing gap becomes the next word's
      // leading gap (unused after the last word).
      x += w.width + spaceAdvance + wordSpacingExtra;
    }
  }

  const contentBounds = {
    x0: boxX,
    y0: boxY,
    x1: boxX + boxWidth,
    y1: boxY + boxHeight,
  };
  const baseline = boxY + (lineMetrics[0]?.height ?? 0) * 0.8;
  const layoutBase = {
    version: LAYOUT_VERSION,
    boxWidth,
    boxHeight,
    baseline,
    contentBounds,
    pivot: {
      x: boxX + anchorX * boxWidth,
      y: boxY + anchorY * boxHeight,
    },
    lineMetrics,
    lineCount: lineMetrics.length,
    wordCount: resolved.length,
  } as const;

  const layoutResult: ResolvedLayoutResult = {
    ...layoutBase,
    layoutHash: computeLayoutHash(layoutBase, resolved),
  };

  return {
    words: resolved,
    layoutMode: layout.layoutMode,
    animationDuration,
    perWordStaggerMs,
    layout: layoutResult,
  };
}

// ─── Canonical emission (ties Phase 0 serializer to the evaluator) ─────────

function withAlpha(
  color: { r: number; g: number; b: number; a: number },
  opacity: number,
): { r: number; g: number; b: number; a: number } {
  if (opacity >= 1) return color;
  const clamped = Math.max(0, Math.min(1, opacity));
  return { r: color.r, g: color.g, b: color.b, a: Math.round(color.a * clamped) };
}

export function resolvedWordToCanonical(
  word: ResolvedCaptionWord,
  clip: EvaluableClip
): CanonicalWord {
  const details = clip.details as Record<string, unknown>;
  const animationKey = (details.animation as string) ?? "none";
  const animationDurationSec = ((details.animationDuration as number) ?? 200) / 1000;
  const perWordStaggerMs = (details.perWordStaggerMs as number) ?? 0;

  const anim = word.animationState;
  const kind = animationKindFor(animationKey);
  const progress = anim.progress;

  // Underline / strikethrough from textDecoration
  const textDecoration = (details.textDecoration as string) ?? "none";
  const underline = textDecoration.includes("underline");
  const strikethrough = textDecoration.includes("line-through");

  // Stroke: effects.stroke.layers[0] or borderWidth/borderColor
  let stroke: CanonicalWordInput["stroke"] = undefined;
  const effects = details.effects as Record<string, unknown> | undefined;
  const strokeObj = effects?.stroke as Record<string, unknown> | undefined;
  if (strokeObj?.enabled) {
    const layers = strokeObj.layers as Array<Record<string, unknown>> | undefined;
    const layer0 = layers?.[0];
    if (layer0) {
      stroke = {
        width: (layer0.width as number) ?? 1,
        color: withAlpha(
          parseColor((layer0.color as string) ?? "#000000"),
          (layer0.opacity as number) ?? 1,
        ),
      };
    }
  }
  if (!stroke) {
    const bw = (details.borderWidth as number) ?? 0;
    if (bw > 0) {
      stroke = {
        width: bw,
        color: parseColor((details.borderColor as string) ?? "#000000"),
      };
    }
  }

  // Shadow — boxShadow2 (modern caption box control) then legacy boxShadow.
  let shadow: CanonicalWordInput["shadow"] = undefined;
  const boxShadow2 = details.boxShadow2 as Record<string, unknown> | undefined;
  if (boxShadow2?.enabled) {
    shadow = {
      x: (boxShadow2.x as number) ?? 0,
      y: (boxShadow2.y as number) ?? 0,
      blur: (boxShadow2.blur as number) ?? 0,
      color: withAlpha(
        parseColor((boxShadow2.color as string) ?? "#000000"),
        (boxShadow2.opacity as number) ?? 1,
      ),
    };
  }
  if (!shadow) {
    const boxShadow = details.boxShadow as Record<string, unknown> | undefined;
    if (boxShadow) {
      shadow = {
        x: (boxShadow.x as number) ?? 0,
        y: (boxShadow.y as number) ?? 0,
        blur: (boxShadow.blur as number) ?? 0,
        color: parseColor((boxShadow.color as string) ?? "#000000"),
      };
    }
  }

  // Glow: details.glow {enabled,color,blur,opacity} or effects.glow.layers[0]
  let glow: CanonicalWordInput["glow"] = undefined;
  const glowObj = details.glow as Record<string, unknown> | undefined;
  if (glowObj?.enabled) {
    glow = {
      amount: (glowObj.opacity as number) ?? 1,
      radius: (glowObj.blur as number) ?? 18,
      color: parseColor((glowObj.color as string) ?? "#c4b5fd"),
    };
  }
  if (!glow && effects?.glow) {
    const glowEffect = effects.glow as Record<string, unknown>;
    if (glowEffect.enabled) {
      const layers = glowEffect.layers as Array<Record<string, unknown>> | undefined;
      const layer0 = layers?.[0];
      if (layer0) {
        glow = {
          amount: (layer0.opacity as number) ?? 1,
          radius: (layer0.blur as number) ?? 18,
          color: parseColor((layer0.color as string) ?? "#ffffff"),
        };
      }
    }
  }

  // Fill gradient: details.textGradient {enabled,angle,colorA,colorB}
  let fillGradient: CanonicalWordInput["fillGradient"] = undefined;
  const tg = details.textGradient as Record<string, unknown> | undefined;
  if (tg?.enabled) {
    const stopsArr = tg.stops as
      | Array<Record<string, unknown>>
      | undefined;
    const stops = stopsArr && stopsArr.length > 0
      ? stopsArr.map((s) => ({
          position: (s.position as number) ?? 0,
          color: parseColor((s.color as string) ?? "#ffffff"),
        }))
      : [
          { position: 0, color: parseColor((tg.colorA as string) ?? "#ffffff") },
          { position: 1, color: parseColor((tg.colorB as string) ?? "#c4b5fd") },
        ];
    fillGradient = {
      angle: (tg.angle as number) ?? 90,
      stops,
    };
  }

  // Box background gradient: per-word wordBoxes/wordBackgrounds entry wins,
  // else clip-level boxGradient* keys (mirror of Rust resolve_word_box).
  let backgroundGradient: CanonicalWordInput["backgroundGradient"] = undefined;
  const boxGradientType = details.boxGradientType as string | undefined;
  if (boxGradientType) {
    backgroundGradient = {
      angle: (details.boxGradientAngle as number) ?? 90,
      stops: [
        { position: 0, color: parseColor((details.boxGradientColorA as string) ?? "#000000") },
        { position: 1, color: parseColor((details.boxGradientColorB as string) ?? "#000000") },
      ],
    };
  }

  // Box background — modern box* keys (feature-registry mapping:
    // boxColor→backgroundColor, boxOpacity→backgroundOpacity,
    // boxRadius→borderRadius, boxPaddingX/Y→padding, boxBorder*→border,
    // boxShadow2→shadow). A per-word wordBoxes/wordBackgrounds entry wins
    // (Preview word highlight). Matches Rust resolve_word_box + the DOM
    // container (caption-word-renderer.tsx containerStyle).
    const boxEnabled = details.boxBackgroundEnabled === true;
    const boxOverrides = (details.wordBoxes ?? details.wordBackgrounds) as
      | Record<string, Record<string, unknown>>
      | undefined;
    const wo = boxOverrides?.[String(word.index)];
    const boxColorRaw =
      (wo?.color as string | undefined) ??
      (boxEnabled ? ((details.boxColor as string) ?? "transparent") : undefined) ??
      ((details.backgroundColor as string) ?? undefined);
    const boxBackgroundOn =
      !!boxColorRaw &&
      boxColorRaw !== "transparent" &&
      (boxEnabled || wo !== undefined);
    const boxBackgroundColor = boxBackgroundOn ? boxColorRaw : undefined;
    const boxBackgroundOpacity =
      (wo?.opacity as number | undefined) ??
      (details.boxOpacity as number | undefined) ??
      (details.backgroundOpacity as number | undefined) ??
      undefined;
    const boxRadiusVal =
      (wo?.radius as number | undefined) ??
      (details.boxRadius as number | undefined) ??
      (details.borderRadius as number | undefined) ??
      undefined;
    const boxPadVal =
      (wo?.padding as number | undefined) ??
      (details.boxPaddingX as number | undefined) ??
      (details.boxPaddingY as number | undefined) ??
      (details.padding as number | undefined) ??
      (details.containerPaddingX as number | undefined) ??
      (details.containerPaddingY as number | undefined);
    const boxBorderWidth =
      (wo?.borderWidth as number | undefined) ??
      (details.boxBorderWidth as number | undefined);
    const boxBorderColor =
      (wo?.borderColor as string | undefined) ??
      (details.boxBorderColor as string | undefined) ??
      "#ffffff";

    const input: CanonicalWordInput = {
    index: word.index,
    text: word.text,
    startMs: word.startMs,
    endMs: word.endMs,
    x: word.x,
    y: word.y,
    width: word.width,
    height: word.height,
    lineIndex: word.lineIndex,
    positionInLine: word.positionInLine,
    lineWordCount: word.lineWordCount,
    fontFamily: word.fontFamily,
    fontSize: word.fontSize,
    fontWeight: word.fontWeight,
    fontStyle: word.fontStyle as CanonicalWordInput["fontStyle"],
    letterSpacing: word.letterSpacing,
    lineHeight: word.lineHeight,
    wordSpacing: word.wordSpacing,
    textAlign: word.textAlign,
    underline,
    strikethrough,
    fillColor: word.fillColor,
    fillGradient,
    backgroundGradient,
    stroke,
    shadow,
    glow,
    backgroundColor: boxBackgroundColor,
    backgroundOpacity: boxBackgroundOpacity,
    borderRadius: boxRadiusVal,
    padding: boxPadVal,
    border:
      boxBorderWidth && boxBorderWidth > 0
        ? { width: boxBorderWidth, color: parseColor(boxBorderColor ?? "#ffffff") }
        : undefined,
    isActive: word.isActive,
    isAppeared: word.isAppeared,
    isKeyword: word.isKeyword,
    isPower: word.isPower,
    opacity: word.opacity,
    rotationDeg: 0,
    scale: anim.scale,
    offsetX: anim.translateX,
    offsetY: anim.translateY,
    skewXDeg: 0,
    skewYDeg: 0,
    anchorX: 0.5,
    anchorY: 0.5,
    blur: anim.blur,
    animation:
      kind === "none"
        ? null
        : {
            kind,
            name: animationKey === "none" ? null : animationKey,
            phase: anim.isActive ? "in" : "loop",
            progress,
            easing: "ease-out",
            delayMs: perWordStaggerMs * word.index,
            durationMs: animationDurationSec * 1000,
            order: word.positionInLine,
          },
    animOutput: {
      opacity: anim.opacity,
      offsetX: anim.translateX,
      offsetY: anim.translateY,
      scale: anim.scale,
      rotationDeg: 0,
      blur: anim.blur,
    } satisfies CanonicalAnimOutput,
  };

  return serializeCanonicalWord(input);
}
