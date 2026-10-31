/**
 * Keyframe Engine
 * Handles keyframe storage, interpolation (Linear, Bezier, Hold), and value sampling.
 * This is the core animation math — all effect parameters animate through this.
 *
 * Canonical semantics (see Issues/keyframe_system_implementation.md):
 *  - Times are clip-local milliseconds.
 *  - Segment A→B uses A's OUTGOING interpolation (`outgoingInterpolation`
 *    falling back to the legacy `interpolation` field).
 *  - Boolean / enum / discrete values never numerically interpolate (hold).
 *  - Colors interpolate per RGB channel with the segment's eased progress.
 *  - Sampling must remain mathematically identical to the original
 *    implementation; performance work only removes redundant sorting/scanning.
 */

export type InterpolationType = "linear" | "bezier" | "hold" | "ease-in" | "ease-out" | "ease-in-out" | "preset";

export interface EasingPresetRef {
  id: string;
  params?: Record<string, number>;
}

/** Typed keyframe values. Numeric tracks stay `number`; colors are #rrggbb strings. */
export type KeyValue = number | string | boolean;

export type KeyValueTypeName = "number" | "color" | "boolean" | "enum";

export interface KeyframeHandle {
  /** Control handle for bezier, as [dx, dy] offset from keyframe */
  in: [number, number];
  out: [number, number];
}

export interface Keyframe {
  id: string;
  /** Time in milliseconds from clip start */
  time: number;
  value: KeyValue;
  /**
   * Legacy single-sided interpolation. Treated as this keyframe's OUTGOING
   * interpolation when `outgoingInterpolation` is absent (backward compat).
   */
  interpolation: InterpolationType;
  /** Used for bezier curves */
  handles?: KeyframeHandle;
  /** Explicit incoming interpolation (segment ENDING at this keyframe). */
  incomingInterpolation?: InterpolationType;
  /** Explicit outgoing interpolation (segment STARTING at this keyframe). Takes precedence over `interpolation`. */
  outgoingInterpolation?: InterpolationType;
  /** Outgoing bezier handle [dx, dy] for the segment starting here. */
  outHandle?: [number, number];
  /** Incoming bezier handle [dx, dy] for the segment ending here. */
  inHandle?: [number, number];
  /** Preset-based easing for the segment starting here (when interpolation === "preset"). */
  presetRef?: EasingPresetRef;
  /** Provenance of the keyframe: "tracking" (auto-generated) or "user" (manually authored). */
  source?: "tracking" | "user";
}

export interface KeyframeTrack {
  property: string;
  keyframes: Keyframe[];
  /** Default value when no keyframes exist */
  defaultValue: number;
  /**
   * Value domain of this track. When omitted, inferred from keyframe values:
   * all numbers → "number", all booleans → "boolean", etc.
   * Discrete domains ("boolean", "enum") always evaluate with hold semantics.
   */
  valueTypeName?: KeyValueTypeName;
}

// ─── Value-Type Helpers ───────────────────────────────────────────────────────

function inferValueTypeName(track: KeyframeTrack): KeyValueTypeName {
  if (track.valueTypeName) return track.valueTypeName;
  const kfs = track.keyframes;
  if (kfs.length > 0) {
    const first = kfs[0].value;
    if (typeof first === "boolean") return "boolean";
    if (typeof first === "string") return /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(first) ? "color" : "enum";
  }
  return "number";
}

function isDiscrete(typeName: KeyValueTypeName): boolean {
  return typeName === "boolean" || typeName === "enum";
}

/** Parse "#rrggbb" or "#rgb" into [r,g,b]. Returns null on failure. */
function parseHexColor(value: string): [number, number, number] | null {
  let hex = value.slice(1);
  if (hex.length === 3) hex = hex[0] + hex[0] + hex[1] + hex[1] + hex[2] + hex[2];
  if (hex.length !== 6) return null;
  const r = parseInt(hex.slice(0, 2), 16);
  const g = parseInt(hex.slice(2, 4), 16);
  const b = parseInt(hex.slice(4, 6), 16);
  if ([r, g, b].some((c) => Number.isNaN(c))) return null;
  return [r, g, b];
}

function toHexChannel(v: number): string {
  const clamped = Math.max(0, Math.min(255, Math.round(v)));
  return clamped.toString(16).padStart(2, "0");
}

// ─── Interpolation Math ───────────────────────────────────────────────────────

/** Linear interpolation: constant rate of change */
function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

/**
 * Evaluate a cubic bezier curve at parameter t (0–1).
 * Points: P0=0, P1=cx1, P2=cx2, P3=1 (normalized x-axis)
 * Returns the y value (the property value).
 */
function cubicBezier(t: number, p1x: number, p1y: number, p2x: number, p2y: number): number {
  // Find t on curve via Newton-Raphson for the time axis
  const cx = 3 * p1x;
  const bx = 3 * (p2x - p1x) - cx;
  const ax = 1 - cx - bx;

  const cy = 3 * p1y;
  const by = 3 * (p2y - p1y) - cy;
  const ay = 1 - cy - by;

  function sampleCurveX(t: number) {
    return ((ax * t + bx) * t + cx) * t;
  }

  function sampleCurveDerivativeX(t: number) {
    return (3 * ax * t + 2 * bx) * t + cx;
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

/** Standard CSS-style easing presets */
const EASE_PRESETS: Record<string, [number, number, number, number]> = {
  "ease-in": [0.42, 0, 1, 1],
  "ease-out": [0, 0, 0.58, 1],
  "ease-in-out": [0.42, 0, 0.58, 1],
  "linear": [0, 0, 1, 1],
};

// ─── Preset Evaluation (canonical — hard rule §1.15) ───────────────────────
// This is the single preset evaluation path for all browser call sites.
// Phase 1: non-physics families implemented; physics families are linear
// fallback with interface + param contract only (formulas finalized Phase 5).

function clamp01Preset(v: number): number {
  return Math.max(0, Math.min(1, v));
}

function evaluatePresetProgress(
  presetId: string,
  _params: Record<string, number> | undefined,
  u: number,
): number {
  const t = clamp01Preset(u);
  if (t <= 0) return 0;
  if (t >= 1) return 1;

  switch (presetId) {
    // ── linear
    case "linear":
      return t;

    // ── polynomial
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

    // ── sine
    case "sineIn": return 1 - Math.cos((t * Math.PI) / 2);
    case "sineOut": return Math.sin((t * Math.PI) / 2);
    case "sineInOut": return -(Math.cos(Math.PI * t) - 1) / 2;

    // ── expo
    case "expoIn": return t === 0 ? 0 : Math.pow(2, 10 * t - 10);
    case "expoOut": return t === 1 ? 1 : 1 - Math.pow(2, -10 * t);
    case "expoInOut": {
      if (t === 0) return 0;
      if (t === 1) return 1;
      return t < 0.5 ? Math.pow(2, 20 * t - 10) / 2 : (2 - Math.pow(2, -20 * t + 10)) / 2;
    }

    // ── circ
    case "circOut": return Math.sqrt(1 - Math.pow(t - 1, 2));
    // circIn / circInOut are proposed — linear fallback until finalized

    // ── ease + snappy (bezier based)
    case "ease": return cubicBezier(t, 0.25, 0.1, 0.25, 1);
    case "easeIn": return cubicBezier(t, 0.42, 0, 1, 1);
    case "easeOut": return cubicBezier(t, 0, 0, 0.58, 1);
    case "easeInOut": return cubicBezier(t, 0.42, 0, 0.58, 1);
    case "snappy": return cubicBezier(t, 0.22, 1, 0.36, 1);

    // ── Physics — Phase 5: finalized evaluators (mirror in curves/curve-evaluator.ts)
    case "backIn": return backIn(t, 1.70158);
    case "backOut": return backOut(t, 1.70158);
    case "backInOut": return backInOut(t, 1.70158);
    case "overshoot": return backOut(t, 1.2);
    case "elastic":
    case "elasticOut": return elasticOut(t, 1, 2.5, 2);
    case "elasticIn": return elasticIn(t, 1, 2.5, 2);
    case "bounceIn": return bounceIn(t);
    case "bounceOut": return bounceOut(t);
    case "bounceInOut": return bounceInOut(t);
    case "spring": return elasticOut(t, 1, 170 / 70, 12 / 6);

    default:
      return t;
  }
}

function backIn(t: number, s: number): number { return t * t * ((s + 1) * t - s); }
function backOut(t: number, s: number): number { const tt = t - 1; return tt * tt * ((s + 1) * tt + s) + 1; }
function backInOut(t: number, s: number): number {
  const s1 = s * 1.525;
  if (t < 0.5) { const tt = t * 2; return (tt * tt * ((s1 + 1) * tt - s1)) / 2; }
  const tt = t * 2 - 2; return (tt * tt * ((s1 + 1) * tt + s1) + 2) / 2;
}
function elasticOut(t: number, amp: number, freq: number, damp: number): number {
  if (t <= 0) return 0; if (t >= 1) return 1;
  const a = Math.max(0.1, amp), f = Math.max(0.5, Math.min(8, freq)), d = Math.max(0.2, Math.min(10, damp));
  const p = 0.3 * (2 / f); const s = p / 4; const decay = Math.exp(-d * t * 1.2);
  const base = a * Math.pow(2, -10 * t) * Math.sin(((t - s) * (2 * Math.PI)) / p) + 1;
  return decay * base + (1 - decay) * t;
}
function elasticIn(t: number, amp: number, freq: number, damp: number): number { return 1 - elasticOut(1 - t, amp, freq, damp); }
function elasticInOut(t: number, amp: number, freq: number, damp: number): number {
  if (t < 0.5) return elasticIn(t * 2, amp, freq, damp) / 2;
  return elasticOut(t * 2 - 1, amp, freq, damp) / 2 + 0.5;
}
function bounceOut(t: number): number {
  const n1 = 7.5625, d1 = 2.75; let tt = t;
  if (tt < 1 / d1) return n1 * tt * tt;
  if (tt < 2 / d1) { tt -= 1.5 / d1; return n1 * tt * tt + 0.75; }
  if (tt < 2.5 / d1) { tt -= 2.25 / d1; return n1 * tt * tt + 0.9375; }
  tt -= 2.625 / d1; return n1 * tt * tt + 0.984375;
}
function bounceIn(t: number): number { return 1 - bounceOut(1 - t); }
function bounceInOut(t: number): number {
  if (t < 0.5) return bounceIn(t * 2) / 2;
  return bounceOut(t * 2 - 1) / 2 + 0.5;
}

/**
 * Eased progress of segment k0→k1 at local time u ∈ [0,1].
 * For "hold" the caller holds at k0.value — this returns 0 as a sentinel
 * that the caller checks before interpolating.
 * This is the single segment-progress entry point (hard rule §1.15).
 */
export function segmentProgress(k0: Keyframe, k1: Keyframe, u: number): number {
  const mode = segmentInterpolation(k0);
  switch (mode) {
    case "hold":
      return 0;
    case "bezier": {
      const outH = k0.outHandle ?? k0.handles?.out ?? [0.42, 0];
      const inH = k1.inHandle ?? k0.handles?.in ?? [0.58, 1];
      return cubicBezier(u, outH[0], outH[1], inH[0], inH[1]);
    }
    case "preset": {
      const ref = k0.presetRef;
      if (!ref) return u;
      return evaluatePresetProgress(ref.id, ref.params, u);
    }
    case "ease-in":
      return cubicBezier(u, 0.42, 0, 1, 1);
    case "ease-out":
      return cubicBezier(u, 0, 0, 0.58, 1);
    case "ease-in-out":
      return cubicBezier(u, 0.42, 0, 0.58, 1);
    default:
      return u; // linear
  }
}

// ─── Main Sampling Function ───────────────────────────────────────────────────

/** True when already ordered by time — lets us skip the defensive sort-copy. */
function isSorted(keyframes: Keyframe[]): boolean {
  for (let i = 1; i < keyframes.length; i++) {
    if (keyframes[i].time < keyframes[i - 1].time) return false;
  }
  return true;
}

function ensureSorted(keyframes: Keyframe[]): Keyframe[] {
  return isSorted(keyframes) ? keyframes : [...keyframes].sort((a, b) => a.time - b.time);
}

/**
 * Resolve the interpolation that governs segment k0→k1.
 * Per-segment semantics: the LEFT keyframe's outgoing mode wins.
 */
export function segmentInterpolation(k0: Keyframe): InterpolationType {
  return k0.outgoingInterpolation ?? k0.interpolation;
}

/**
 * Given a list of keyframes and a time (ms), return the interpolated value.
 * This is what the renderer calls every frame.
 *
 * Performance notes:
 *  - Tracks are stored sorted by mutation functions; sampling sorts only if
 *    an out-of-order array is detected (no per-frame O(n log n) copy).
 *  - The active segment is found via binary search instead of a full scan.
 */
export function sampleKeyValue(track: KeyframeTrack, timeMs: number): KeyValue {
  const { keyframes } = track;

  if (!keyframes || keyframes.length === 0) return track.defaultValue;
  const sorted = ensureSorted(keyframes);
  if (sorted.length === 1) return sorted[0].value;

  const typeName = inferValueTypeName(track);
  const discrete = isDiscrete(typeName);

  // Before first / after last: hold edge values
  if (timeMs <= sorted[0].time) return sorted[0].value;
  if (timeMs >= sorted[sorted.length - 1].time) return sorted[sorted.length - 1].value;

  // Binary search: find i such that sorted[i].time <= timeMs < sorted[i+1].time
  let lo = 0;
  let hi = sorted.length - 2;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (sorted[mid].time <= timeMs) lo = mid;
    else hi = mid - 1;
  }
  const k0 = sorted[lo];
  const k1 = sorted[lo + 1];

  // Exact keyframe hit: deterministic "last keyframe at this timestamp wins".
  // (Duplicate timestamps are prevented by addKeyframe's replace rule; this
  // guards hand-authored tracks.)
  if (timeMs === k0.time) return k0.value;

  const segmentDuration = k1.time - k0.time;
  if (segmentDuration === 0) return k0.value;

  // Discrete domains never interpolate regardless of declared mode
  if (discrete || segmentInterpolation(k0) === "hold") {
    return k0.value;
  }

  const t = (timeMs - k0.time) / segmentDuration; // normalized 0–1
  const yRaw = segmentProgress(k0, k1, t);
  const y = Number.isFinite(yRaw) ? yRaw : t;

  if (typeName === "color") {
    const c0 = parseHexColor(String(k0.value));
    const c1 = parseHexColor(String(k1.value));
    if (c0 && c1) {
      const r = Math.round(c0[0] + (c1[0] - c0[0]) * y);
      const g = Math.round(c0[1] + (c1[1] - c0[1]) * y);
      const b = Math.round(c0[2] + (c1[2] - c0[2]) * y);
      return `#${toHexChannel(r)}${toHexChannel(g)}${toHexChannel(b)}`;
    }
    // Unparseable color strings degrade to hold (never numerically mangled)
    return k0.value;
  }

  const v0 = typeof k0.value === "number" ? k0.value : Number(k0.value) || 0;
  const v1 = typeof k1.value === "number" ? k1.value : Number(k1.value) || 0;
  return v0 + (v1 - v0) * y;
}

/**
 * Numeric scalar sampling. Backward-compatible wrapper over sampleKeyValue —
 * all pre-existing callers (transform, crop, audio, time remap) use this.
 */
export function sampleKeyframeTrack(track: KeyframeTrack, timeMs: number): number {
  const value = sampleKeyValue(track, timeMs);
  if (typeof value === "number") return value;
  const n = Number(value);
  return Number.isFinite(n) ? n : track.defaultValue;
}

// ─── Keyframe Mutations ───────────────────────────────────────────────────────

export function addKeyframe(track: KeyframeTrack, kf: Omit<Keyframe, "id">): KeyframeTrack {
  const id = crypto.randomUUID();
  const newKf: Keyframe = { id, ...kf };
  const existing = track.keyframes.findIndex((k) => k.time === kf.time);
  if (existing !== -1) {
    // Replace at same time
    const updated = [...track.keyframes];
    updated[existing] = newKf;
    return { ...track, keyframes: updated };
  }
  return {
    ...track,
    keyframes: [...track.keyframes, newKf].sort((a, b) => a.time - b.time),
  };
}

export function removeKeyframe(track: KeyframeTrack, id: string): KeyframeTrack {
  return { ...track, keyframes: track.keyframes.filter((k) => k.id !== id) };
}

export function moveKeyframe(track: KeyframeTrack, id: string, newTime: number): KeyframeTrack {
  return {
    ...track,
    keyframes: track.keyframes
      .map((k) => (k.id === id ? { ...k, time: newTime } : k))
      .sort((a, b) => a.time - b.time),
  };
}

export function updateKeyframeValue(track: KeyframeTrack, id: string, value: KeyValue): KeyframeTrack {
  return {
    ...track,
    keyframes: track.keyframes.map((k) => (k.id === id ? { ...k, value } : k)),
  };
}

export function updateKeyframeInterpolation(
  track: KeyframeTrack,
  id: string,
  interpolation: InterpolationType
): KeyframeTrack {
  return {
    ...track,
    keyframes: track.keyframes.map((k) => (k.id === id ? { ...k, interpolation } : k)),
  };
}

/** Which side of a keyframe a handle edit targets. */
export type HandleSide = "in" | "out";

/**
 * Set one bezier handle of a keyframe (spec §Phase 7 — editable handles).
 *
 * Writing a handle also promotes that SEGMENT to explicit per-segment bezier
 * ("outgoingInterpolation"/"incomingInterpolation") without destroying the
 * legacy single-sided `interpolation` field — the evaluator gives the
 * explicit fields precedence, so old data keeps evaluating identically until
 * the user actually touches a handle.
 */
export function updateKeyframeHandle(
  track: KeyframeTrack,
  id: string,
  side: HandleSide,
  dx: number,
  dy: number
): KeyframeTrack {
  const clamp01 = (v: number) => Math.max(0, Math.min(1, v));
  const x = clamp01(dx);
  return {
    ...track,
    keyframes: track.keyframes.map((k) => {
      if (k.id !== id) return k;
      if (side === "out") {
        return {
          ...k,
          outHandle: [x, dy],
          outgoingInterpolation: "bezier",
        };
      }
      return {
        ...k,
        inHandle: [x, dy],
        incomingInterpolation: "bezier",
      };
    }),
  };
}

/**
 * Set a preset-based easing on one keyframe's OUTGOING segment.
 * Pass `preset === null` to clear the preset and fall back to the
 * track's previous interpolation.
 */
export function updateKeyframePreset(
  track: KeyframeTrack,
  id: string,
  preset: EasingPresetRef | null,
): KeyframeTrack {
  return {
    ...track,
    keyframes: track.keyframes.map((k) => {
      if (k.id !== id) return k;
      if (preset === null) {
        const { presetRef: _dropped, ...rest } = k;
        // If this keyframe was in "preset" mode, revert to linear
        const nextInterp: InterpolationType =
          k.outgoingInterpolation === "preset" || k.interpolation === "preset"
            ? "linear"
            : k.interpolation;
        return {
          ...rest,
          interpolation: nextInterp,
          ...(k.outgoingInterpolation === "preset"
            ? { outgoingInterpolation: "linear" as InterpolationType }
            : k.outgoingInterpolation
              ? { outgoingInterpolation: k.outgoingInterpolation }
              : {}),
        };
      }
      return {
        ...k,
        presetRef: { ...preset },
        outgoingInterpolation: "preset",
      };
    }),
  };
}

// ─── Copy/Paste + Snapping ───────────────────────────────────────────────────

/** One copied keyframe; times are RELATIVE to the first copied keyframe. */
export interface CopiedKeyframe {
  /** Offset from the first keyframe in the copy set (ms). First is always 0. */
  relTime: number;
  value: KeyValue;
  interpolation: InterpolationType;
  handles?: KeyframeHandle;
  outgoingInterpolation?: InterpolationType;
  incomingInterpolation?: InterpolationType;
  outHandle?: [number, number];
  inHandle?: [number, number];
  presetRef?: EasingPresetRef;
}

/**
 * Extract keyframes (by id) as a relative-time copy set preserving values,
 * interpolation and handles (spec §28). Returns null when nothing matches.
 */
export function copyKeyframes(track: KeyframeTrack, ids: string[]): CopiedKeyframe[] | null {
  const picked = track.keyframes.filter((k) => ids.includes(k.id));
  if (picked.length === 0) return null;
  const sorted = ensureSorted(picked);
  const base = sorted[0].time;
  return sorted.map((k) => ({
    relTime: k.time - base,
    value: k.value,
    interpolation: k.interpolation,
    ...(k.handles ? { handles: k.handles } : {}),
    ...(k.outgoingInterpolation ? { outgoingInterpolation: k.outgoingInterpolation } : {}),
    ...(k.incomingInterpolation ? { incomingInterpolation: k.incomingInterpolation } : {}),
    ...(k.outHandle ? { outHandle: k.outHandle } : {}),
    ...(k.inHandle ? { inHandle: k.inHandle } : {}),
    ...(k.presetRef ? { presetRef: k.presetRef } : {}),
  }));
}

/**
 * Paste a copy set into a track starting at `atTimeMs`. Existing keyframes at
 * identical timestamps are replaced (canonical "one timestamp = one keyframe"
 * rule). Mutates nothing — returns the new track.
 */
export function pasteKeyframes(
  track: KeyframeTrack,
  copied: CopiedKeyframe[],
  atTimeMs: number
): KeyframeTrack {
  let next = track;
  for (const c of copied) {
    next = addKeyframe(next, {
      time: Math.max(0, Math.round(atTimeMs + c.relTime)),
      value: c.value,
      interpolation: c.interpolation,
      ...(c.handles ? { handles: c.handles } : {}),
      ...(c.outgoingInterpolation ? { outgoingInterpolation: c.outgoingInterpolation } : {}),
      ...(c.incomingInterpolation ? { incomingInterpolation: c.incomingInterpolation } : {}),
      ...(c.outHandle ? { outHandle: c.outHandle } : {}),
      ...(c.inHandle ? { inHandle: c.inHandle } : {}),
      ...(c.presetRef ? { presetRef: c.presetRef } : {}),
    });
  }
  return next;
}

export interface SnapOptions {
  /** Frame grid (fps). Snap to nearest frame boundary. */
  fps?: number;
  /** Additional absolute candidate times (other keyframes, playhead…). */
  candidates?: number[];
  /** Tolerance for candidate snaps (ms). Default 100. */
  toleranceMs?: number;
}

/**
 * Snap a keyframe time (spec §29): first to any nearby candidate within
 * tolerance, else to the frame grid. Operates purely in clip-local ms.
 */
export function snapKeyframeTime(timeMs: number, opts: SnapOptions): number {
  const { fps, candidates, toleranceMs = 100 } = opts;

  let best = timeMs;
  let bestDist = Number.POSITIVE_INFINITY;
  if (candidates && candidates.length > 0) {
    for (const t of candidates) {
      const d = Math.abs(t - timeMs);
      if (d <= toleranceMs && d < bestDist) {
        best = t;
        bestDist = d;
      }
    }
    if (bestDist <= toleranceMs) return best;
  }

  if (fps && fps > 0) {
    const frameMs = 1000 / fps;
    return Math.round(timeMs / frameMs) * frameMs;
  }
  return timeMs;
}

// ─── Speed Curve Integration (Time Remapping) ────────────────────────────────

/** Numeric coercion for speed math (speed tracks are always numeric). */
function num(v: KeyValue): number {
  return typeof v === "number" ? v : Number(v) || 0;
}

/**
 * Compute cumulative source time by integrating the speed curve.
 *
 * speed values are percentages (100 = 1x). The integral is:
 *   sourceTime(t) = integral from 0 to t of (speed(tau) / 100) d(tau)
 *
 * Uses trapezoidal numerical integration over keyframe segments.
 * For linear interpolation, the integral is exact.
 * For bezier/ease, we subdivide each segment into steps.
 */
export function computeSourceTimeAtFrame(
  track: KeyframeTrack,
  outputTimeMs: number,
  stepsPerSegment: number = 16
): number {
  const { keyframes, defaultValue } = track;

  // No keyframes: constant speed
  if (!keyframes || keyframes.length === 0) {
    return outputTimeMs * (defaultValue / 100);
  }

  const sorted = ensureSorted(keyframes);

  // Before first keyframe: constant speed at first keyframe value
  if (outputTimeMs <= sorted[0].time) {
    return outputTimeMs * (num(sorted[0].value) / 100);
  }

  // After last keyframe: constant speed at last keyframe value
  if (outputTimeMs >= sorted[sorted.length - 1].time) {
    // Integrate up to last keyframe, then constant speed beyond
    let accumulated = integrateUpTo(sorted, sorted[sorted.length - 1].time, defaultValue, stepsPerSegment);
    const remaining = outputTimeMs - sorted[sorted.length - 1].time;
    accumulated += remaining * (num(sorted[sorted.length - 1].value) / 100);
    return accumulated;
  }

  return integrateUpTo(sorted, outputTimeMs, defaultValue, stepsPerSegment);
}

/** Integrate speed curve from 0 to targetTimeMs */
function integrateUpTo(
  sorted: Keyframe[],
  targetTimeMs: number,
  defaultValue: number,
  stepsPerSegment: number
): number {
  let accumulated = 0;

  // Before first keyframe
  if (targetTimeMs <= sorted[0].time) {
    return targetTimeMs * (num(sorted[0].value) / 100);
  }

  // Integrate segment before first keyframe (constant speed)
  accumulated += sorted[0].time * (num(sorted[0].value) / 100);

  for (let i = 0; i < sorted.length - 1; i++) {
    const k0 = sorted[i];
    const k1 = sorted[i + 1];

    if (k0.time >= targetTimeMs) break;

    const segmentEnd = Math.min(k1.time, targetTimeMs);
    const segmentDuration = segmentEnd - k0.time;
    if (segmentDuration <= 0) continue;

    const interp = segmentInterpolation(k0);

    if (interp === "hold") {
      // Hold: constant speed at k0 value
      accumulated += segmentDuration * (num(k0.value) / 100);
    } else if (interp === "linear") {
      // Linear: integral of lerp is exact (trapezoid)
      const speed0 = num(k0.value) / 100;
      const speed1 = lerp(num(k0.value), num(k1.value), (segmentEnd - k0.time) / (k1.time - k0.time)) / 100;
      accumulated += segmentDuration * (speed0 + speed1) / 2;
    } else {
      // Bezier/ease: subdivide into steps
      const steps = stepsPerSegment;
      const dt = segmentDuration / steps;
      let prevSpeed = num(k0.value) / 100;

      for (let s = 1; s <= steps; s++) {
        const t = s / steps;
        // Sample the interpolation curve
        let y: number;
        if (interp === "bezier") {
          const outH = k0.outHandle ?? k0.handles?.out ?? [0.42, 0];
          const inH = k1.inHandle ?? k0.handles?.in ?? [0.58, 1];
          y = cubicBezier(t, outH[0], outH[1], inH[0], inH[1]);
        } else if (interp === "preset") {
          y = evaluatePresetProgress(k0.presetRef?.id ?? "linear", k0.presetRef?.params, t);
        } else {
          const preset = EASE_PRESETS[interp] || EASE_PRESETS["linear"];
          y = cubicBezier(t, preset[0], preset[1], preset[2], preset[3]);
        }
        const curSpeed = lerp(num(k0.value), num(k1.value), y) / 100;
        accumulated += dt * (prevSpeed + curSpeed) / 2;
        prevSpeed = curSpeed;
      }
    }
  }

  return accumulated;
}

/**
 * Build a lookup table mapping output frame number to source time (ms).
 * Index i = output frame, value = source time in milliseconds.
 * This is O(1) per frame during playback.
 */
export function buildSourceTimeLUT(
  track: KeyframeTrack,
  outputDurationMs: number,
  fps: number
): Float64Array {
  const totalFrames = Math.ceil((outputDurationMs / 1000) * fps) + 1;
  const lut = new Float64Array(totalFrames);

  for (let frame = 0; frame < totalFrames; frame++) {
    const outputTimeMs = (frame / fps) * 1000;
    lut[frame] = computeSourceTimeAtFrame(track, outputTimeMs);
  }

  return lut;
}

/**
 * Inverse of computeSourceTimeAtFrame: given a source time (ms), return the
 * output/timeline time (ms) that produces it.
 *
 * Speed is always >= 0 so the mapping is monotonic non-decreasing and
 * invertible by binary search. Handles:
 *  - no keyframes (constant speed via defaultValue)
 *  - before first / after last keyframe (constant speed at edge value)
 *  - hold / linear / bezier / preset segments (via integrateUpTo)
 */
export function computeOutputTimeFromSourceTime(
  track: KeyframeTrack,
  sourceTimeMs: number,
  outputDurationMs: number,
  stepsPerSegment: number = 16,
  epsMs: number = 0.5
): number {
  const { keyframes, defaultValue } = track;

  if (sourceTimeMs <= 0) return 0;
  if (outputDurationMs <= 0) return 0;

  // No keyframes: constant speed — direct inversion.
  if (!keyframes || keyframes.length === 0) {
    const rate = (defaultValue as number) / 100;
    if (Math.abs(rate) < 1e-9) return 0;
    const out = sourceTimeMs / rate;
    return Math.max(0, Math.min(out, outputDurationMs));
  }

  const maxSource = computeSourceTimeAtFrame(track, outputDurationMs, stepsPerSegment);
  if (sourceTimeMs >= maxSource) {
    // Source beyond the clip's available mapping — extrapolate at last-keyframe speed
    // so the playhead clamps to clip end instead of jumping.
    if (sourceTimeMs <= maxSource + 1e-9) return outputDurationMs;
    const sorted = ensureSorted(keyframes);
    const lastRate = num(sorted[sorted.length - 1].value) / 100;
    if (Math.abs(lastRate) < 1e-9) return outputDurationMs;
    const extra = (sourceTimeMs - maxSource) / lastRate;
    return Math.max(0, Math.min(outputDurationMs + extra, outputDurationMs));
  }

  // Source before the integrated region — the binary search still works, but
  // fast-path the before-first-keyframe linear region for precision.
  const sorted = ensureSorted(keyframes);
  if (sourceTimeMs <= sorted[0].time * (num(sorted[0].value) / 100) + 1e-9) {
    const rate0 = num(sorted[0].value) / 100;
    if (Math.abs(rate0) < 1e-9) return 0;
    return Math.max(0, Math.min(sourceTimeMs / rate0, outputDurationMs));
  }

  // Binary search output time whose source equals target source.
  let lo = 0;
  let hi = outputDurationMs;
  for (let iter = 0; iter < 40; iter++) {
    const mid = (lo + hi) / 2;
    const midSource = computeSourceTimeAtFrame(track, mid, stepsPerSegment);
    const diff = midSource - sourceTimeMs;
    if (Math.abs(diff) <= epsMs) return mid;
    if (midSource < sourceTimeMs) lo = mid;
    else hi = mid;
    if (hi - lo <= epsMs) return (lo + hi) / 2;
  }
  return (lo + hi) / 2;
}

/**
 * Binary-search a prebuilt source-time LUT for the output time that yields a
 * given source time. Faster than computeOutputTimeFromSourceTime when a LUT
 * is already available (e.g. preview rendering).
 */
export function invertSourceTimeLUT(lut: Float64Array, fps: number, sourceTimeMs: number): number {
  if (lut.length === 0) return 0;
  if (sourceTimeMs <= lut[0]) return 0;
  if (sourceTimeMs >= lut[lut.length - 1]) return ((lut.length - 1) / fps) * 1000;
  let lo = 0;
  let hi = lut.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (lut[mid] < sourceTimeMs) lo = mid + 1;
    else hi = mid;
  }
  // lo is first index >= sourceTimeMs — interpolate between lo-1 and lo for sub-frame precision.
  if (lo === 0) return 0;
  const s0 = lut[lo - 1];
  const s1 = lut[lo];
  const t0 = ((lo - 1) / fps) * 1000;
  const t1 = (lo / fps) * 1000;
  if (s1 === s0) return t0;
  const f = (sourceTimeMs - s0) / (s1 - s0);
  return t0 + f * (t1 - t0);
}
