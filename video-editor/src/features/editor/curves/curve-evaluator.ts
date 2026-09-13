/**
 * curve-evaluator.ts — Canonical curve evaluation (browser side)
 *
 * This is the ONLY place easing math lives in TypeScript (hard rule §1.15).
 * Every call site that needs easing goes through evaluatePreset() or
 * segmentProgress() in engine/keyframe-engine.ts — never a local switch.
 *
 * Phase 1 boundary:
 *   - linear / polynomial / sine / expo / circ / ease / snappy are implemented.
 *   - back / overshoot / elastic / bounce / spring are interface + param
 *     contract + safe linear fallback. Precise formulas are finalized in Phase 5
 *     with golden reference curves and TS↔Rust parity.
 */

import type { EasingPreset } from "./easing-catalog";

// ─── Shared guards ──────────────────────────────────────────────────────────

function clamp01(u: number): number {
  return Math.max(0, Math.min(1, u));
}

function isFiniteNumber(v: unknown): boolean {
  return typeof v === "number" && Number.isFinite(v);
}

function resolveParam(
  overrides: Record<string, number> | undefined,
  def: { key: string; default: number },
): number {
  const v = overrides?.[def.key];
  return isFiniteNumber(v) ? (v as number) : def.default;
}

// ─── Cubic bezier (delegates to keyframe-engine's solver shape)
// Duplicated here only to keep this module self-contained for the preview
// evaluation wiring. The engine's cubicBezier stays canonical for
// per-segment bezier handles.

function cubicBezier(t: number, p1x: number, p1y: number, p2x: number, p2y: number): number {
  const cx = 3 * p1x;
  const bx = 3 * (p2x - p1x) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * p1y;
  const by = 3 * (p2y - p1y) - cy;
  const ay = 1 - cy - by;

  function sampleCurveX(tt: number) {
    return ((ax * tt + bx) * tt + cx) * tt;
  }
  function sampleCurveDerivativeX(tt: number) {
    return (3 * ax * tt + 2 * bx) * tt + cx;
  }
  function solveCurveX(x: number) {
    let t2 = x;
    for (let i = 0; i < 8; i++) {
      const x2 = sampleCurveX(t2) - x;
      if (Math.abs(x2) < 1e-6) break;
      const d2 = sampleCurveDerivativeX(t2);
      if (Math.abs(d2) < 1e-12) break;
      t2 -= x2 / d2;
    }
    return t2;
  }

  const solvedT = solveCurveX(t);
  return ((ay * solvedT + by) * solvedT + cy) * solvedT;
}

// ─── Families ───────────────────────────────────────────────────────────────

function polyIn(u: number, power: number): number {
  return Math.pow(clamp01(u), power);
}
function polyOut(u: number, power: number): number {
  return 1 - Math.pow(1 - clamp01(u), power);
}
function polyInOut(u: number, power: number): number {
  const t = clamp01(u);
  if (t < 0.5) return Math.pow(2, power - 1) * Math.pow(t, power);
  return 1 - Math.pow(-2 * t + 2, power) / 2;
}

function sineIn(u: number): number {
  return 1 - Math.cos((clamp01(u) * Math.PI) / 2);
}
function sineOut(u: number): number {
  return Math.sin((clamp01(u) * Math.PI) / 2);
}
function sineInOut(u: number): number {
  return -(Math.cos(Math.PI * clamp01(u)) - 1) / 2;
}

function expoIn(u: number): number {
  const t = clamp01(u);
  return t === 0 ? 0 : Math.pow(2, 10 * t - 10);
}
function expoOut(u: number): number {
  const t = clamp01(u);
  return t === 1 ? 1 : 1 - Math.pow(2, -10 * t);
}
function expoInOut(u: number): number {
  const t = clamp01(u);
  if (t === 0) return 0;
  if (t === 1) return 1;
  return t < 0.5 ? Math.pow(2, 20 * t - 10) / 2 : (2 - Math.pow(2, -20 * t + 10)) / 2;
}

function circIn(u: number): number {
  const t = clamp01(u);
  return 1 - Math.sqrt(1 - t * t);
}
function circOut(u: number): number {
  const t = clamp01(u);
  return Math.sqrt(1 - Math.pow(t - 1, 2));
}
function circInOut(u: number): number {
  const t = clamp01(u);
  if (t < 0.5) return (1 - Math.sqrt(1 - Math.pow(2 * t, 2))) / 2;
  return (Math.sqrt(1 - Math.pow(-2 * t + 2, 2)) + 1) / 2;
}

// Ease family uses CSS cubic-bezier presets (matches keyframe-engine EASE_PRESETS)
const EASE_BEZIER: Record<string, [number, number, number, number]> = {
  "ease-in": [0.42, 0, 1, 1],
  "ease-out": [0, 0, 0.58, 1],
  "ease-in-out": [0.42, 0, 0.58, 1],
  "ease": [0.25, 0.1, 0.25, 1],
};

// ─── Public: evaluate a preset ─────────────────────────────────────────────

/**
 * Evaluate preset `p` at local time `u ∈ [0,1]` with optional param overrides.
 * Physics families that are not yet finalized fall back to linear in Phase 1.
 */
export function evaluatePreset(
  p: EasingPreset,
  overrides: Record<string, number> | undefined,
  u: number,
): number {
  const t = clamp01(u);
  // Endpoint guards — every preset must be exactly endpoint-correct
  if (t <= 0) return 0;
  if (t >= 1) return 1;

  const e = p.evaluator as unknown as Record<string, unknown>;

  switch (e["kind"] as string) {
    case "linear":
      return t;

    case "bezier": {
      const b = e as unknown as { x1: number; y1: number; x2: number; y2: number };
      return cubicBezier(t, b.x1, b.y1, b.x2, b.y2);
    }

    case "polynomial": {
      const pol = e as unknown as { power: number; direction: "in" | "out" | "inout" };
      switch (pol.direction) {
        case "in": return polyIn(t, pol.power);
        case "out": return polyOut(t, pol.power);
        case "inout": return polyInOut(t, pol.power);
      }
      break;
    }

    case "sine": {
      const d = (e as unknown as { direction: "in" | "out" | "inout" }).direction;
      if (d === "in") return sineIn(t);
      if (d === "out") return sineOut(t);
      return sineInOut(t);
    }

    case "expo": {
      const d = (e as unknown as { direction: "in" | "out" | "inout" }).direction;
      if (d === "in") return expoIn(t);
      if (d === "out") return expoOut(t);
      return expoInOut(t);
    }

    case "circ": {
      const d = (e as unknown as { direction: "in" | "out" | "inout" }).direction;
      if (d === "in") return circIn(t);
      if (d === "out") return circOut(t);
      return circInOut(t);
    }

    case "ease": {
      const v = (e as unknown as { variant: string }).variant;
      if (v === "base") return cubicBezier(t, 0.25, 0.1, 0.25, 1);
      const bez = EASE_BEZIER[`ease-${v}`] ?? EASE_BEZIER["ease-in-out"];
      return cubicBezier(t, bez[0], bez[1], bez[2], bez[3]);
    }

    case "snappy": {
      // Snappy: curated fast settle (bezier 0.22, 1, 0.36, 1) — matches existing usage in presets
      return cubicBezier(t, 0.22, 1, 0.36, 1);
    }

    // ── Physics — Phase 5: finalized evaluators (Rust mirror in easing_catalog.rs)
    case "back": {
      const s = resolveParam(overrides, { key: "amount", default: 1.70158 });
      const d = e["direction"] as string | undefined;
      if (d === "in") return backIn(t, s);
      if (d === "out") return backOut(t, s);
      return backInOut(t, s);
    }
    case "overshoot": {
      const s = resolveParam(overrides, { key: "amount", default: 1.2 });
      return backOut(t, s);
    }
    case "elastic": {
      const amp = resolveParam(overrides, { key: "amplitude", default: 1 });
      const freq = resolveParam(overrides, { key: "frequency", default: 2.5 });
      const damp = resolveParam(overrides, { key: "damping", default: 2 });
      const d = e["direction"] as string | undefined;
      if (d === "in") return elasticIn(t, amp, freq, damp);
      if (d === "out") return elasticOut(t, amp, freq, damp);
      return elasticInOut(t, amp, freq, damp);
    }
    case "bounce": {
      const d = e["direction"] as string | undefined;
      if (d === "in") return bounceIn(t);
      if (d === "out") return bounceOut(t);
      return bounceInOut(t);
    }
    case "spring": {
      // Spring is an elastic variant with a different param surface; map to elastic params
      const stiffness = resolveParam(overrides, { key: "stiffness", default: 170 });
      const damp = resolveParam(overrides, { key: "damping", default: 12 });
      const freq = Math.max(0.5, Math.min(8, stiffness / 70));
      const damping = Math.max(0.2, Math.min(6, damp / 6));
      return elasticOut(t, 1, freq, damping);
    }
  }

  return t;
}

// ─── Physics families (Phase 5) ────────────────────────────────────────────

function backIn(t: number, s: number): number {
  return t * t * ((s + 1) * t - s);
}
function backOut(t: number, s: number): number {
  const tt = t - 1;
  return tt * tt * ((s + 1) * tt + s) + 1;
}
function backInOut(t: number, s: number): number {
  const s1 = s * 1.525;
  if (t < 0.5) {
    const tt = t * 2;
    return (tt * tt * ((s1 + 1) * tt - s1)) / 2;
  }
  const tt = t * 2 - 2;
  return (tt * tt * ((s1 + 1) * tt + s1) + 2) / 2;
}

function elasticOut(t: number, amp: number, freq: number, damp: number): number {
  if (t <= 0) return 0;
  if (t >= 1) return 1;
  const a = Math.max(0.1, amp);
  const f = Math.max(0.5, Math.min(8, freq));
  const d = Math.max(0.2, Math.min(10, damp));
  const p = 0.3 * (2 / f);
  // Classic elasticOut with amplitude + damping envelope
  const s = p / 4;
  const decay = Math.exp(-d * t * 1.2);
  // GSAP-like elasticOut: a * 2^(-10t) * sin((t - s)*2π/p) +1
  // blended with decay for damping control
  const base = a * Math.pow(2, -10 * t) * Math.sin(((t - s) * (2 * Math.PI)) / p) + 1;
  // Blend linear at high damping so it settles
  return decay * base + (1 - decay) * t;
}
function elasticIn(t: number, amp: number, freq: number, damp: number): number {
  return 1 - elasticOut(1 - t, amp, freq, damp);
}
function elasticInOut(t: number, amp: number, freq: number, damp: number): number {
  if (t < 0.5) return elasticIn(t * 2, amp, freq, damp) / 2;
  return elasticOut(t * 2 - 1, amp, freq, damp) / 2 + 0.5;
}

function bounceOut(t: number): number {
  const n1 = 7.5625;
  const d1 = 2.75;
  let tt = t;
  if (tt < 1 / d1) return n1 * tt * tt;
  if (tt < 2 / d1) { tt -= 1.5 / d1; return n1 * tt * tt + 0.75; }
  if (tt < 2.5 / d1) { tt -= 2.25 / d1; return n1 * tt * tt + 0.9375; }
  tt -= 2.625 / d1;
  return n1 * tt * tt + 0.984375;
}
function bounceIn(t: number): number {
  return 1 - bounceOut(1 - t);
}
function bounceInOut(t: number): number {
  if (t < 0.5) return bounceIn(t * 2) / 2;
  return bounceOut(t * 2 - 1) / 2 + 0.5;
}

// ─── Numeric guards ────────────────────────────────────────────────────────

/** Guard an evaluator output — never propagate NaN/Infinity downstream. */
export function sanitizeProgress(v: number, fallback: number): number {
  return Number.isFinite(v) ? v : fallback;
}
