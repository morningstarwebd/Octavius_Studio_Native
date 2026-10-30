/**
 * render/shared/preview-evaluation-keyframes.ts — canonical keyframe interpolation.
 *
 * Byte-identical to engine/keyframe-engine.ts segment progress logic (hard rule
 * §1.15). The cubic solver is inlined to avoid a cross-module import cycle.
 */

import type { ExportKeyframeTrack } from "../export/types";

// Lightweight cubic bezier for this module (mirrors the engine solver).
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
