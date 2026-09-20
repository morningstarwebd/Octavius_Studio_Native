/**
 * render/shared/preview-evaluation.ts — Canonical evaluator for Preview and Export
 *
 * Single source of truth for both renderers.
 * - evaluateClipAtTime(): per-clip evaluation (used by Preview's styles.ts)
 * - evaluateSceneAtTime(): full scene evaluation (used by Export and new Preview path)
 */

import { buildEffectStyle } from "@/features/editor/utils/video-effects-utils";
import type { ExportClip, ExportSnapshot, ExportKeyframeTrack } from "../export/types";
import type { EvaluationInput, EvaluableClip } from "./evaluation-input";
import { resolveClipBox } from "./clip-box";
import type { EvaluatedScene, EvaluatedClip, EvaluatedAudioGraph, EvaluatedCompositing, EvaluatedEffectPipeline, EvaluatedCrop, EvaluatedMedia, ResolvedVisualStyle, ResolvedFilter, ResolvedShadow, ResolvedStroke, ResolvedFill } from "./evaluated-scene";
import { evaluateCaptionLayout } from "./caption-layout";
import { evaluateCaptionWordAtTime, resolvedWordToCanonical } from "./caption-word-evaluator";
import { buildCaptionBoxStyle } from "./caption-box-style";
import type { RevisionToken } from "./revision-token";
import { EvaluationCache } from "./evaluation-cache";
import { EVALUATOR_VERSION } from "../export/types";
// Note: cubicBezier is inlined locally in this module (see Keyframe Interpolation
// section) to avoid a cross-module import cycle; kept byte-identical to
// engine/keyframe-engine.ts:cubicBezier.

// ─── Types ──────────────────────────────────────────────────────────────────

export interface EvaluatedTransform {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly scaleX: number;
  readonly scaleY: number;
  readonly rotate: number;
  readonly flipX: boolean;
  readonly flipY: boolean;
  readonly anchorX: number;
  readonly anchorY: number;
}

export interface EvaluatedTypography {
  readonly fontFamily: string;
  readonly fontWeight: string | number;
  readonly fontStyle: string;
  readonly fontSize: number | string;
  readonly lineHeight: string | number;
  readonly letterSpacing: string | number;
  readonly wordSpacing: string | number;
  readonly textAlign: string;
  readonly color: string;
  readonly textShadow: string;
  readonly WebkitTextStroke: string;
  readonly paintOrder: string;
  readonly textTransform: string;
  readonly wordWrap: string;
  readonly wordBreak: string;
  readonly direction: string;
  readonly writingMode: string;
  readonly maxWidth: number | string;
  readonly textDecoration: string;
  readonly backgroundImage?: string;
  readonly backgroundClip?: string;
  readonly WebkitBackgroundClip?: string;
  readonly WebkitTextFillColor?: string;
  readonly padding?: string;
  readonly backgroundColor?: string;
  readonly borderRadius?: string;
  readonly border?: string;
  readonly boxShadow?: string;
  readonly backdropFilter?: string;
  readonly WebkitBackdropFilter?: string;
}

export interface EvaluatedEffects {
  readonly filter: string;
  readonly style: Record<string, string | number>;
}

export interface PreviewEvaluation {
  readonly transform: EvaluatedTransform;
  readonly typography: EvaluatedTypography | null;
  readonly effects: EvaluatedEffects;
  readonly opacity: number;
  readonly filter: string;
  readonly clipPath: string;
}

// ─── Color Helper ───────────────────────────────────────────────────────────

function applyOpacityToColor(color: string, opacity: number): string {
  if (opacity === undefined || opacity === null) return color;
  const o = Math.max(0, Math.min(1, Number(opacity)));
  if (color.startsWith("#")) {
    const hex = color.slice(1);
    const expanded =
      hex.length === 3
        ? hex
            .split("")
            .map((c) => c + c)
            .join("")
        : hex;
    if (expanded.length !== 6) return color;
    const r = parseInt(expanded.slice(0, 2), 16);
    const g = parseInt(expanded.slice(2, 4), 16);
    const b = parseInt(expanded.slice(4, 6), 16);
    return `rgba(${r}, ${g}, ${b}, ${o})`;
  }
  if (color.startsWith("rgb(")) {
    return color.replace("rgb(", "rgba(").replace(")", `, ${o})`);
  }
  if (color.startsWith("rgba(")) {
    return color.replace(/,[\s]*[0-9.]+\)$/, `, ${o})`);
  }
  return color;
}

// ─── Keyframe Interpolation ─────────────────────────────────────────────────
// Canonical evaluator — byte-identical to engine/keyframe-engine.ts segment
// progress logic (hard rule §1.15). Inlined to avoid import cycles.

// Lightweight cubic bezier for this module (mirrors the engine solver).
// We inline it here to avoid a cross-module import cycle; kept byte-identical
// to engine/keyframe-engine.ts:cubicBezier.
function cubicBezierLocal(t: number, p1x: number, p1y: number, p2x: number, p2y: number): number {
  const cx = 3 * p1x;
  const bx = 3 * (p2x - p1x) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * p1y;
  const by = 3 * (p2y - p1y) - cy;
  const ay = 1 - cy - by;
  const sampleCurveX = (tt: number) => ((ax * tt + bx) * tt + cx) * tt;
  const sampleCurveDerivativeX = (tt: number) => (3 * ax * tt + 2 * bx) * tt + cx;
  const solveCurveX = (x: number) => {
    let t2 = x;
    for (let i = 0; i < 8; i++) {
      const x2 = sampleCurveX(t2) - x;
      if (Math.abs(x2) < 1e-6) break;
      const d2 = sampleCurveDerivativeX(t2);
      if (Math.abs(d2) < 1e-12) break;
      t2 -= x2 / d2;
    }
    return t2;
  };
  const solvedT = solveCurveX(t);
  return ((ay * solvedT + by) * solvedT + cy) * solvedT;
}

function evaluatePresetLocal(
  presetId: string | undefined,
  _params: Record<string, number> | undefined,
  u: number,
): number {
  const t = Math.max(0, Math.min(1, u));
  if (t <= 0) return 0;
  if (t >= 1) return 1;
  switch (presetId) {
    case "quadIn": return Math.pow(t, 2);
    case "quadOut": return 1 - Math.pow(1 - t, 2);
    case "quadInOut": return t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2;
    case "cubicIn": return Math.pow(t, 3);
    case "cubicOut": return 1 - Math.pow(1 - t, 3);
    case "cubicInOut": return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
    case "quartIn": return Math.pow(t, 4);
    case "quartOut": return 1 - Math.pow(1 - t, 4);
    case "quartInOut": return t < 0.5 ? 8 * t * t * t * t : 1 - Math.pow(-2 * t + 2, 4) / 2;
    case "quintIn": return Math.pow(t, 5);
    case "quintOut": return 1 - Math.pow(1 - t, 5);
    case "quintInOut": return t < 0.5 ? 16 * t * t * t * t * t : 1 - Math.pow(-2 * t + 2, 5) / 2;
    case "sineIn": return 1 - Math.cos((t * Math.PI) / 2);
    case "sineOut": return Math.sin((t * Math.PI) / 2);
    case "sineInOut": return -(Math.cos(Math.PI * t) - 1) / 2;
    case "expoIn": return t === 0 ? 0 : Math.pow(2, 10 * t - 10);
    case "expoOut": return t === 1 ? 1 : 1 - Math.pow(2, -10 * t);
    case "expoInOut": {
      if (t === 0) return 0;
      if (t === 1) return 1;
      return t < 0.5 ? Math.pow(2, 20 * t - 10) / 2 : (2 - Math.pow(2, -20 * t + 10)) / 2;
    }
    case "circOut": return Math.sqrt(1 - Math.pow(t - 1, 2));
    case "ease": return cubicBezierLocal(t, 0.25, 0.1, 0.25, 1);
    case "easeIn": return cubicBezierLocal(t, 0.42, 0, 1, 1);
    case "easeOut": return cubicBezierLocal(t, 0, 0, 0.58, 1);
    case "easeInOut": return cubicBezierLocal(t, 0.42, 0, 0.58, 1);
    case "snappy": return cubicBezierLocal(t, 0.22, 1, 0.36, 1);
    case "backIn": return t * t * ((1.70158 + 1) * t - 1.70158);
    case "backOut": { const tt = t - 1; return tt * tt * ((1.70158 + 1) * tt + 1.70158) + 1; }
    case "backInOut": {
      const s1 = 1.70158 * 1.525;
      if (t < 0.5) { const tt = t * 2; return (tt * tt * ((s1 + 1) * tt - s1)) / 2; }
      const tt = t * 2 - 2; return (tt * tt * ((s1 + 1) * tt + s1) + 2) / 2;
    }
    case "overshoot": { const tt = t - 1; return tt * tt * ((1.2 + 1) * tt + 1.2) + 1; }
    case "elastic":
    case "elasticOut": {
      if (t <= 0) return 0; if (t >= 1) return 1;
      const p = 0.3 * (2 / 2.5), s = p / 4, decay = Math.exp(-2 * t * 1.2);
      const base = 1 * Math.pow(2, -10 * t) * Math.sin(((t - s) * (2 * Math.PI)) / p) + 1;
      return decay * base + (1 - decay) * t;
    }
    case "elasticIn": {
      const out = (() => {
        const tt = 1 - t; if (tt <= 0) return 0; if (tt >= 1) return 1;
        const p = 0.3 * (2 / 2.5), s = p / 4, decay = Math.exp(-2 * tt * 1.2);
        const base = 1 * Math.pow(2, -10 * tt) * Math.sin(((tt - s) * (2 * Math.PI)) / p) + 1;
        return decay * base + (1 - decay) * tt;
      })();
      return 1 - out;
    }
    case "bounceOut": {
      const n1 = 7.5625, d1 = 2.75; let tt = t;
      if (tt < 1 / d1) return n1 * tt * tt;
      if (tt < 2 / d1) { tt -= 1.5 / d1; return n1 * tt * tt + 0.75; }
      if (tt < 2.5 / d1) { tt -= 2.25 / d1; return n1 * tt * tt + 0.9375; }
      tt -= 2.625 / d1; return n1 * tt * tt + 0.984375;
    }
    case "bounceIn": {
      const n1 = 7.5625, d1 = 2.75;
      const fn = (tt: number) => {
        if (tt < 1 / d1) return n1 * tt * tt;
        if (tt < 2 / d1) { const x = tt - 1.5 / d1; return n1 * x * x + 0.75; }
        if (tt < 2.5 / d1) { const x = tt - 2.25 / d1; return n1 * x * x + 0.9375; }
        const x = tt - 2.625 / d1; return n1 * x * x + 0.984375;
      };
      return 1 - fn(1 - t);
    }
    case "bounceInOut": {
      const n1 = 7.5625, d1 = 2.75;
      const bo = (tt: number) => {
        if (tt < 1 / d1) return n1 * tt * tt;
        if (tt < 2 / d1) { const x = tt - 1.5 / d1; return n1 * x * x + 0.75; }
        if (tt < 2.5 / d1) { const x = tt - 2.25 / d1; return n1 * x * x + 0.9375; }
        const x = tt - 2.625 / d1; return n1 * x * x + 0.984375;
      };
      const bi = (tt: number) => 1 - bo(1 - tt);
      if (t < 0.5) return bi(t * 2) / 2;
      return bo(t * 2 - 1) / 2 + 0.5;
    }
    case "spring": {
      const p = 0.3 * (2 / (170/70)), s = p / 4, decay = Math.exp(-(12/6) * t * 1.2);
      if (t <= 0) return 0; if (t >= 1) return 1;
      const base = Math.pow(2, -10 * t) * Math.sin(((t - s) * (2 * Math.PI)) / p) + 1;
      return decay * base + (1 - decay) * t;
    }
    case "linear":
    default: return t;
  }
}

function segmentProgressLocal(
  k0: ExportKeyframeTrack["keyframes"][number],
  k1: ExportKeyframeTrack["keyframes"][number],
  u: number,
): number {
  const raw = (k0 as unknown as { outgoingInterpolation?: string; interpolation?: string }).outgoingInterpolation
    ?? (k0 as unknown as { interpolation?: string }).interpolation
    ?? "linear";
  const mode = String(raw);
  switch (mode) {
    case "hold":
    case "step":
      return 0;
    case "bezier": {
      const outH = (k0 as unknown as { outHandle?: [number, number]; handles?: { out?: [number, number] } }).outHandle
        ?? (k0 as unknown as { handles?: { out?: [number, number] } }).handles?.out
        ?? [0.42, 0];
      const inH = (k1 as unknown as { inHandle?: [number, number]; handles?: { in?: [number, number] } }).inHandle
        ?? (k0 as unknown as { handles?: { in?: [number, number] } }).handles?.in
        ?? [0.58, 1];
      return cubicBezierLocal(u, outH[0], outH[1], inH[0], inH[1]);
    }
    case "preset": {
      const pid = (k0 as unknown as { presetId?: string }).presetId;
      const pp = (k0 as unknown as { presetParams?: Record<string, number> }).presetParams;
      return evaluatePresetLocal(pid, pp, u);
    }
    case "ease-in": return cubicBezierLocal(u, 0.42, 0, 1, 1);
    case "ease-out": return cubicBezierLocal(u, 0, 0, 0.58, 1);
    case "ease-in-out": return cubicBezierLocal(u, 0.42, 0, 0.58, 1);
    case "ease": return cubicBezierLocal(u, 0.25, 0.1, 0.25, 1);
    default: return u;
  }
}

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
  const yRaw = segmentProgressLocal(prev, next, t);
  const y = Number.isFinite(yRaw) ? yRaw : t;
  return toNumber(prev.value) + (toNumber(next.value) - toNumber(prev.value)) * y;
}

// ─── Typography Evaluation ──────────────────────────────────────────────────

function evaluateTypography(
  details: Record<string, unknown>
): EvaluatedTypography {
  const effects = (details as any).effects as
    | {
        shadow?: {
          enabled: boolean;
          layers: Array<{
            x: number;
            y: number;
            blur: number;
            color: string;
            opacity?: number;
            enabled?: boolean;
          }>;
        };
        glow?: {
          enabled: boolean;
          layers: Array<{
            color: string;
            blur: number;
            intensity?: number;
            opacity?: number;
            enabled?: boolean;
          }>;
        };
        stroke?: {
          enabled: boolean;
          layers: Array<{
            color: string;
            width: number;
            opacity?: number;
            enabled?: boolean;
          }>;
        };
        outline?: {
          enabled: boolean;
          layers: Array<{
            color: string;
            width: number;
            offset?: number;
            opacity?: number;
            enabled?: boolean;
          }>;
        };
      }
    | undefined;

  const boxShadow = details.boxShadow as
    | { x: number; y: number; blur: number; color: string }
    | undefined;
  const glow = details.glow as
    | { enabled?: boolean; color?: string; blur?: number; opacity?: number }
    | undefined;

  // Text shadows
  const textShadows: string[] = [];
  if (effects?.shadow?.enabled) {
    for (const l of effects.shadow.layers ?? []) {
      if (l.enabled === false) continue;
      const color = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 0.5);
      textShadows.push(`${l.x}px ${l.y}px ${l.blur}px ${color}`);
    }
  } else if (boxShadow) {
    textShadows.push(
      `${boxShadow.x}px ${boxShadow.y}px ${boxShadow.blur}px ${boxShadow.color}`
    );
  }
  if (effects?.glow?.enabled) {
    for (const l of effects.glow.layers ?? []) {
      if (l.enabled === false) continue;
      const intensity = l.intensity ?? 1;
      // Spread widens the shared radius before the ×0.5 second pass —
      // mirrors the native GlowIR emission.
      const r = l.blur * intensity + ((l as { spread?: number }).spread ?? 0);
      const color = applyOpacityToColor(l.color ?? "#FFFFFF", l.opacity ?? 1);
      textShadows.push(
        `0 0 ${r}px ${color}, 0 0 ${r * 0.5}px ${color}`
      );
    }
  } else if (glow?.enabled) {
    textShadows.push(
      `0 0 ${glow.blur ?? 18}px ${applyOpacityToColor(glow.color ?? "#c4b5fd", glow.opacity ?? 1)}`
    );
  }

  // Stroke
  let strokeColor = "transparent";
  let strokeWidth = 0;
  if (effects?.stroke?.enabled) {
    for (const l of effects.stroke.layers ?? []) {
      if (l.enabled === false) continue;
      strokeColor = applyOpacityToColor(l.color ?? "#000000", l.opacity ?? 1);
      strokeWidth = l.width;
      break;
    }
  } else if ((details.borderWidth as number) > 0) {
    strokeColor = (details.borderColor as string) || "transparent";
    strokeWidth = details.borderWidth as number;
  }

  // Gradient
  const gradient = details.textGradient as
    | {
        enabled?: boolean;
        type?: string;
        colorA?: string;
        colorB?: string;
        angle?: number;
        gradient?: string;
      }
    | undefined;
  const gradientBackground =
    gradient?.gradient ||
    (gradient?.type === "radial"
      ? `radial-gradient(circle, ${gradient.colorA || "#ffffff"}, ${gradient.colorB || "#c4b5fd"})`
      : `linear-gradient(${gradient?.angle ?? 90}deg, ${gradient?.colorA || "#ffffff"}, ${gradient?.colorB || "#c4b5fd"})`);

  // Box background
  const useBoxBackground = Boolean((details as any).boxBackgroundEnabled);
  const boxColor = (details as any).boxColor as string | undefined;
  const boxOpacity =
    (details as any).boxOpacity !== undefined
      ? Number((details as any).boxOpacity)
      : 0.8;
  const boxPadX = ((details as any).boxPaddingX as number) ?? 16;
  const boxPadY = ((details as any).boxPaddingY as number) ?? 16;
  const boxRadius = ((details as any).boxRadius as number) ?? 8;
  const boxRadiusTL = ((details as any).boxRadiusTL as number) ?? boxRadius;
  const boxRadiusTR = ((details as any).boxRadiusTR as number) ?? boxRadius;
  const boxRadiusBL = ((details as any).boxRadiusBL as number) ?? boxRadius;
  const boxRadiusBR = ((details as any).boxRadiusBR as number) ?? boxRadius;
  const boxBlur = ((details as any).boxBlur as number) ?? 0;
  const boxBorderWidth = ((details as any).boxBorderWidth as number) ?? 0;
  const boxBorderColor = ((details as any).boxBorderColor as string) ?? "#ffffff";
  const boxStyle = buildCaptionBoxStyle({
    enabled: useBoxBackground,
    fillType: (((details as any).boxStyle as string) ?? "solid") as
      | "solid"
      | "gradient"
      | "glass",
    solidColor: boxColor ?? "",
    solidOpacity: boxOpacity,
    gradientColorA: (details as any).boxGradientColorA as string | undefined,
    gradientColorB: (details as any).boxGradientColorB as string | undefined,
    gradientAngle: (details as any).boxGradientAngle as number | undefined,
    gradientType: ((details as any).boxGradientType as string | undefined) as
      | "linear"
      | "radial"
      | undefined,
    padX: boxPadX,
    padY: boxPadY,
    radiusTL: boxRadiusTL,
    radiusTR: boxRadiusTR,
    radiusBR: boxRadiusBR,
    radiusBL: boxRadiusBL,
    blur: boxBlur,
    borderWidth: boxBorderWidth,
    borderColor: boxBorderColor,
    shadow: (details as any).boxShadow2 as
      | {
          enabled?: boolean;
          color?: string;
          x?: number;
          y?: number;
          blur?: number;
          opacity?: number;
        }
      | undefined,
  });

  const boxStyleAny = boxStyle as unknown as Record<string, string | undefined>;

  return {
    fontFamily: (details.fontFamily as string) || "Inter",
    fontWeight: (details.fontWeight as string | number) || "normal",
    fontStyle: (details.fontStyle as string) || "normal",
    fontSize: (details.fontSize as number | string) || "16px",
    lineHeight: (details.lineHeight as string | number) || "normal",
    letterSpacing: (details.letterSpacing as string | number) || "normal",
    wordSpacing: (details.wordSpacing as string | number) || "normal",
    textAlign: (details.textAlign as string) || "left",
    color: (details.color as string) || "#000000",
    textShadow: textShadows.join(", "),
    WebkitTextStroke: strokeWidth ? `${strokeWidth}px ${strokeColor}` : "none",
    paintOrder: "stroke fill",
    textTransform: (details.textTransform as string) || "none",
    wordWrap: (details.wordWrap as string) || "break-word",
    wordBreak: (details.wordBreak as string) || "normal",
    direction: (details.direction as string) || "ltr",
    writingMode: (details.writingMode as string) || "horizontal-tb",
    maxWidth: (details.maxWidth as number | string) || (details.width as number | string) || 600,
    textDecoration: (details.textDecoration as string) || "none",
    backgroundImage: gradient?.enabled ? gradientBackground : boxStyleAny.backgroundImage,
    backgroundClip: gradient?.enabled ? "text" : undefined,
    WebkitBackgroundClip: gradient?.enabled ? "text" : undefined,
    WebkitTextFillColor: gradient?.enabled ? "transparent" : undefined,
    padding: boxStyleAny.padding,
    backgroundColor: boxStyleAny.backgroundColor,
    borderRadius: boxStyleAny.borderRadius,
    border: boxStyleAny.border,
    boxShadow: boxStyleAny.boxShadow,
    backdropFilter: boxStyleAny.backdropFilter,
    WebkitBackdropFilter: boxStyleAny.WebkitBackdropFilter,
  };
}

// ─── Transform Evaluation ───────────────────────────────────────────────────

function evaluateTransform(
  clip: ExportClip,
  canvasWidth: number,
  canvasHeight: number,
  timeMs: number,
  snapshot: ExportSnapshot
): EvaluatedTransform {
  const transform = clip.transform;

  // Apply keyframes to transform properties. The snapshot writer
  // (snapshot-canonicalize.ts) has already canonicalized every track name
  // (positionX→x, positionY→y, rotation→rotate, scale→scaleX+scaleY) and
  // normalized percent-unit tracks (opacity/scale/anchor) to 0..1 factors,
  // so only canonical names are read here. Legacy `position`/`scale` tracks
  // never survive the writer boundary and are not read.
  let x = transform.x;
  let y = transform.y;
  let scaleX = transform.scaleX;
  let scaleY = transform.scaleY;
  let rotate = transform.rotate;
  // Parity with Rust Transform{flip_x/flip_y} (scene.rs project_to_state):
  // the canonical evaluator carries the flags; renderers negate scale.
  const flipX = transform.flipX ?? false;
  const flipY = transform.flipY ?? false;
  let anchorX = transform.anchorX ?? 0.5;
  let anchorY = transform.anchorY ?? 0.5;

  const keyframes = snapshot.keyframesByClip[clip.id];
  if (keyframes) {
    if (keyframes.x) {
      x = interpolateKeyframes(keyframes.x.keyframes, timeMs, keyframes.x.defaultValue);
    }
    if (keyframes.y) {
      y = interpolateKeyframes(keyframes.y.keyframes, timeMs, keyframes.y.defaultValue);
    }
    if (keyframes.scaleX) {
      scaleX = interpolateKeyframes(keyframes.scaleX.keyframes, timeMs, keyframes.scaleX.defaultValue);
    }
    if (keyframes.scaleY) {
      scaleY = interpolateKeyframes(keyframes.scaleY.keyframes, timeMs, keyframes.scaleY.defaultValue);
    }
    if (keyframes.rotate) {
      rotate = interpolateKeyframes(keyframes.rotate.keyframes, timeMs, keyframes.rotate.defaultValue);
    }
    if (keyframes.anchorX) {
      anchorX = interpolateKeyframes(keyframes.anchorX.keyframes, timeMs, keyframes.anchorX.defaultValue);
    }
    if (keyframes.anchorY) {
      anchorY = interpolateKeyframes(keyframes.anchorY.keyframes, timeMs, keyframes.anchorY.defaultValue);
    }
  }

  // Width/height for the clip — canonical box resolver shared with the
  // SceneIR compiler (render/shared/clip-box.ts).
  const box = resolveClipBox(clip, canvasWidth, canvasHeight);

  return {
    x,
    y,
    width: box.width,
    height: box.height,
    scaleX,
    scaleY,
    rotate,
    flipX,
    flipY,
    anchorX,
    anchorY,
  };
}

// ─── Effects Evaluation ─────────────────────────────────────────────────────

function evaluateEffects(
  clip: ExportClip,
  timeMs: number,
  snapshot: ExportSnapshot
): { effects: EvaluatedEffects; filter: string; opacity: number; clipPath: string } {
  const details = clip.details;

  // Base filters from details
  const blur = (details.blur as number) ?? 0;
  const brightness = (details.brightness as number) ?? 100;
  const contrast = (details.contrast as number) ?? 100;
  const saturation = (details.saturation as number) ?? 100;

  const baseFilter = `blur(${blur}px) brightness(${brightness}%) contrast(${contrast}%) saturate(${saturation}%)`;

  // Applied effects from snapshot
  const appliedEffects = (clip.appliedEffects ?? []) as { id: string; kind: string; params: Record<string, number | string | boolean>; enabled: boolean }[];
  const effectResult = buildEffectStyle(appliedEffects);

  // Combine filters
  const combinedFilters = [baseFilter, effectResult.filter]
    .filter(Boolean)
    .join(" ");

  // Opacity with keyframe support
  let opacity = clip.transform.opacity;
  const keyframes = snapshot.keyframesByClip[clip.id];
  if (keyframes?.opacity) {
    opacity = interpolateKeyframes(
      keyframes.opacity.keyframes,
      timeMs,
      keyframes.opacity.defaultValue
    );
  }

  // Crop/clip-path — the snapshot writer (snapshot-canonicalize.ts) stores
  // cropTop/Right/Bottom/Left as canonical FRACTIONS (0..1). The CSS inset
  // needs percent, so multiply by 100. The legacy details.crop object is
  // migrated to fractions at the writer boundary and never reaches the
  // runtime, so no old-format handling belongs here.
  let clipPath = "none";
  const cropLeft = Number(details.cropLeft ?? 0) * 100;
  const cropRight = Number(details.cropRight ?? 0) * 100;
  const cropTop = Number(details.cropTop ?? 0) * 100;
  const cropBottom = Number(details.cropBottom ?? 0) * 100;

  if (cropLeft || cropRight || cropTop || cropBottom) {
    clipPath = `inset(${cropTop}% ${cropRight}% ${cropBottom}% ${cropLeft}%)`;
  }

  return {
    effects: { filter: effectResult.filter, style: effectResult.style },
    filter: combinedFilters,
    opacity,
    clipPath,
  };
}

// ─── Main Evaluation Function ───────────────────────────────────────────────

/**
 * Evaluate a clip at a given time, producing the same result as Preview.
 *
 * This is the single source of truth for both Preview and Export.
 * Preview calls this via calculateContainerStyles/calculateTextStyles.
 * Export calls this via evaluateClipAtTime.
 */
export function evaluateClipAtTime(
  clip: ExportClip,
  timeMs: number,
  snapshot: ExportSnapshot
): PreviewEvaluation {
  const canvasWidth = snapshot.width;
  const canvasHeight = snapshot.height;

  // Evaluate transform
  const transform = evaluateTransform(clip, canvasWidth, canvasHeight, timeMs, snapshot);

  // Evaluate effects
  const { effects, filter, opacity, clipPath } = evaluateEffects(clip, timeMs, snapshot);

  // Evaluate typography (only for text/caption types)
  const isTextType = clip.type === "text" || clip.type === "caption";
  const typography = isTextType ? evaluateTypography(clip.details) : null;

  return {
    transform,
    typography,
    effects,
    opacity,
    filter,
    clipPath,
  };
}

// ─── Scene-Level Evaluation ────────────────────────────────────────────────

const sceneCache = new EvaluationCache();

/**
 * Evaluate the full scene at a given time.
 *
 * This is the canonical evaluator entry point for both Preview and Export.
 * Returns an EvaluatedScene that renderers consume directly.
 */
export function evaluateSceneAtTime(
  input: EvaluationInput,
  timeMs: number,
): EvaluatedScene {
  const trackOrder = input.getTrackOrder();
  const activeClips = input.getActiveClips(timeMs);

  const evaluatedClips = activeClips.map((clip, index) => {
    const clipRev = input.sceneRevision.clips.get(clip.id);
    const key = EvaluationCache.key(clip.id, clipRev, timeMs, EVALUATOR_VERSION);
    const cached = sceneCache.get(key);
    if (cached) return cached;

    const evaluated = evaluateClipCanonical(clip, timeMs, input, index, trackOrder);
    sceneCache.set(key, evaluated);
    return evaluated;
  });

  const audioGraph = buildAudioGraph(evaluatedClips);

  return {
    version: EVALUATOR_VERSION,
    revision: input.sceneRevision,
    timeMs,
    fps: input.fps,
    width: input.width,
    height: input.height,
    background: input.background,
    clips: evaluatedClips,
    audioGraph,
  };
}

/**
 * Invalidate the scene cache for a specific clip.
 */
export function invalidateClipCache(clipId: string): void {
  sceneCache.invalidateClip(clipId);
}

/**
 * Invalidate the entire scene cache.
 */
export function invalidateSceneCache(): void {
  sceneCache.invalidateAll();
}

// ─── Canonical Clip Evaluation ─────────────────────────────────────────────

function evaluateClipCanonical(
  clip: EvaluableClip,
  timeMs: number,
  input: EvaluationInput,
  zIndex: number,
  trackOrder: ReadonlyMap<string, number>,
): EvaluatedClip {
  const trackIndex = trackOrder.get(clip.trackId) ?? 0;

  // Core evaluation via existing function (reuses all existing logic)
  // Adapt EvaluationInput to ExportSnapshot for the existing evaluateClipAtTime
  const adaptedSnapshot = {
    id: "",
    name: "",
    version: 1,
    evaluatorVersion: EVALUATOR_VERSION,
    sceneRevision: 0,
    fps: input.fps,
    width: input.width,
    height: input.height,
    durationMs: 0,
    startFrame: 0,
    endFrame: 0,
    totalFrames: 0,
    background: input.background,
    tracks: [],
    clips: [],
    transitions: [],
    keyframesByClip: {} as Record<string, ExportKeyframeTrack>,
    fonts: [],
    globalGrading: input.globalGrading,
  };

  const evaluation = evaluateClipAtTime(
    clip as ExportClip,
    timeMs,
    adaptedSnapshot as unknown as ExportSnapshot,
  );

  // Effects pipeline
  const effects: EvaluatedEffectPipeline = {
    steps: (clip.appliedEffects ?? [])
      .filter((e) => e.enabled)
      .map((e, i) => ({
        kind: e.kind,
        order: i,
        params: e.params as Record<string, number | string | boolean>,
        execution: "css" as const,
        apply: () => {},
      })),
  };

  // Crop
  const crop = evaluateCrop(clip);

  // Compositing
  const compositing: EvaluatedCompositing = {
    opacity: evaluation.opacity,
    blendMode: "normal",
  };

  // Resolved visual style (semantic, renderer-agnostic)
  const resolvedRenderStyle = buildResolvedRenderStyle(evaluation);

  // Media (for video/image types)
  const media = evaluateMedia(clip);

  // Caption semantic layout + fully-resolved canonical words (headless
  // evaluator shared with preview — single source of truth).
  const captionCanvasW = evaluation.transform.width;
  const captionCanvasH = evaluation.transform.height;
  const captionLayout =
    clip.type === "caption"
      ? evaluateCaptionLayout(clip, timeMs, captionCanvasW, captionCanvasH)
      : null;
  const wordEvaluation =
    clip.type === "caption"
      ? evaluateCaptionWordAtTime(clip, timeMs, input.fps, captionCanvasW, captionCanvasH, {
          x: evaluation.transform.x,
          y: evaluation.transform.y,
          anchorX: evaluation.transform.anchorX,
          anchorY: evaluation.transform.anchorY,
        })
      : null;
  const canonicalWords =
    wordEvaluation && wordEvaluation.words.length > 0
      ? wordEvaluation.words.map((w) => resolvedWordToCanonical(w, clip))
      : null;

  return {
    clipId: clip.id,
    type: clip.type,
    visible: true,
    zIndex: zIndex + trackIndex * 1000,
    transform: evaluation.transform,
    compositing,
    effects,
    crop,
    typography: evaluation.typography,
    captionLayout,
    captionLayoutResult: wordEvaluation ? wordEvaluation.layout : null,
    canonicalWords,
    media,
    resolvedRenderStyle,
    transitionOpacity: 1,
  };
}

function evaluateCrop(clip: EvaluableClip): EvaluatedCrop | null {
  const details = clip.details;
  // Canonical snapshot crop values are fractions (0..1); the canvas renderer
  // consumes crop in the same numeric convention as before the
  // canonicalization change, so ×100 preserves that behavior.
  const cropLeft = Number(details.cropLeft ?? 0) * 100;
  const cropRight = Number(details.cropRight ?? 0) * 100;
  const cropTop = Number(details.cropTop ?? 0) * 100;
  const cropBottom = Number(details.cropBottom ?? 0) * 100;

  if (!cropLeft && !cropRight && !cropTop && !cropBottom) return null;

  return {
    top: cropTop,
    right: cropRight,
    bottom: cropBottom,
    left: cropLeft,
    asClipPath: `inset(${cropTop}% ${cropRight}% ${cropBottom}% ${cropLeft}%)`,
  };
}

function evaluateMedia(clip: EvaluableClip): EvaluatedMedia | null {
  if (clip.type !== "video" && clip.type !== "image") return null;

  const details = clip.details;
  return {
    src: (details.src as string) ?? null,
    trimFrom: clip.trim.from,
    trimTo: clip.trim.to,
  };
}

// ─── Resolved Visual Style ────────────────────────────────────────────────

function parseCssFilters(filterString: string): ResolvedFilter[] {
  if (!filterString || filterString === "none") return [];
  const filters: ResolvedFilter[] = [];
  const regex = /(\w[\w-]*)\(([^)]+)\)/g;
  let match;
  while ((match = regex.exec(filterString)) !== null) {
    const kind = match[1];
    const valueStr = match[2].replace(/px|deg|%/g, "");
    const value = parseFloat(valueStr);
    if (!isNaN(value)) {
      filters.push({ kind, value });
    }
  }
  return filters;
}

function parseTextShadows(shadowString: string): ResolvedShadow[] {
  if (!shadowString || shadowString === "none") return [];
  const shadows: ResolvedShadow[] = [];
  const parts = shadowString.split(/,(?![^(]*\))/);
  for (const part of parts) {
    const trimmed = part.trim();
    const match = trimmed.match(/(-?[\d.]+)px\s+(-?[\d.]+)px\s+(-?[\d.]+)px\s+(.+)/);
    if (match) {
      shadows.push({
        x: parseFloat(match[1]),
        y: parseFloat(match[2]),
        blur: parseFloat(match[3]),
        color: match[4].trim(),
      });
    }
  }
  return shadows;
}

function parseTextStroke(strokeString: string): ResolvedStroke[] {
  if (!strokeString || strokeString === "none") return [];
  const match = strokeString.match(/([\d.]+)px\s+(.+)/);
  if (match) {
    return [{ color: match[2].trim(), width: parseFloat(match[1]) }];
  }
  return [];
}

function buildResolvedRenderStyle(
  evaluation: PreviewEvaluation,
): ResolvedVisualStyle {
  const filters = parseCssFilters(evaluation.filter);
  const shadows = evaluation.typography
    ? parseTextShadows(evaluation.typography.textShadow)
    : [];
  const strokes = evaluation.typography
    ? parseTextStroke(evaluation.typography.WebkitTextStroke)
    : [];

  let fill: ResolvedFill | null = null;
  if (evaluation.typography) {
    const t = evaluation.typography;
    fill = {
      color: t.color,
      backgroundImage: t.backgroundImage ?? null,
      backgroundClip: t.backgroundClip ?? null,
      WebkitBackgroundClip: t.WebkitBackgroundClip ?? null,
      WebkitTextFillColor: t.WebkitTextFillColor ?? null,
      padding: t.padding ?? null,
      backgroundColor: t.backgroundColor ?? null,
      borderRadius: t.borderRadius ?? null,
      border: t.border ?? null,
    };
  }

  return { filters, shadows, strokes, fill };
}

function buildAudioGraph(clips: readonly EvaluatedClip[]): EvaluatedAudioGraph {
  const nodes = clips
    .filter((c) => c.type === "audio" || c.type === "video")
    .map((c) => ({
      id: c.clipId,
      src: c.media?.src ?? "",
      volume: c.compositing.opacity,
      playbackRate: 1,
      fadeInMs: 0,
      fadeOutMs: 0,
      trimFromMs: c.media?.trimFrom ?? 0,
      trimToMs: c.media?.trimTo ?? 0,
      startMs: 0,
    }));

  return { nodes, connections: [] };
}
