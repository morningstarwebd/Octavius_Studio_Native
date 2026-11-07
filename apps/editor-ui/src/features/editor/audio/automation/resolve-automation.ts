/**
 * audio/automation/resolve-automation.ts
 * ─────────────────────────────────────────────────────────────
 * Reads the shared keyframe store's `effect.{effectId}.{param}` tracks for a
 * clip and produces AutomationLanes (specs/AUDIO_DSP_CONTRACT.md §4).
 *
 * The resolver is PURE with respect to rendering: it never touches AudioNodes.
 * Automation now executes ONLY in Rust: the native rack consumes the same
 * resolved parameter semantics through the snapshot's `keyframesByClip`.
 * `resolveClipLanes`/`sampleLane` remain the shared UI/test resolver for
 * keyframe visualization and parameter sampling.
 */

import type { AutomationLane, AutomationLanePoint, LaneInterpolation } from "./types";
import type { KeyframeTrack } from "../../engine/keyframe-engine";

/** Clip-keyed effect-param tracks, exactly as Project.keyframesByClip stores them. */
export type ClipEffectKeyframeTracks = Record<string, KeyframeTrack>;

const EFFECT_PREFIX = "effect.";

function toLaneInterp(kf: {
  outgoingInterpolation?: string;
  interpolation?: string;
}): LaneInterpolation {
  const raw = (kf.outgoingInterpolation ?? kf.interpolation ?? "linear").toLowerCase();
  switch (raw) {
    case "hold":
      return "hold";
    case "bezier":
      return "bezier";
    case "ease-in":
      return "ease-in";
    case "ease-out":
      return "ease-out";
    case "ease-in-out":
      return "ease-in-out";
    default:
      return "linear";
  }
}

/**
 * Extract lanes for one effect instance from a clip's keyframe tracks.
 *
 * @param tracks      keyframesByClip[clipId] (may be undefined)
 * @param effectId    applied-effect instance id
 * @param paramKeys   params the registry says are animatable for this kind
 * @param mode        accuracy mode these params resolve to
 * @param staticValues effect.params — fallback values for lane points
 */
export function resolveEffectLanes(
  tracks: ClipEffectKeyframeTracks | undefined,
  effectId: string,
  paramKeys: readonly string[],
  mode: "audioParam" | "block",
  staticValues: Record<string, unknown>
): AutomationLane[] {
  if (!tracks) return [];
  const lanes: AutomationLane[] = [];
  for (const paramKey of paramKeys) {
    const track = tracks[`${EFFECT_PREFIX}${effectId}.${paramKey}`];
    if (!track || track.keyframes.length === 0) continue;

    const staticValue = typeof staticValues[paramKey] === "number"
      ? (staticValues[paramKey] as number)
      : Number(track.defaultValue) || 0;

    // Keyframes must be sorted by time; the store guarantees insertion order
    // for normal editing, but project files may arrive unsorted.
    const sorted = [...track.keyframes].sort((a, b) => a.time - b.time);
    const points: AutomationLanePoint[] = sorted.map((kf, i) => ({
      tMs: kf.time,
      value: typeof kf.value === "number" ? kf.value : Number(kf.value) || staticValue,
      interp: i < sorted.length - 1 ? toLaneInterp(kf) : "linear",
      outHandle: kf.outHandle,
    }));

    lanes.push({
      effectId,
      paramKey,
      mode,
      domain: "linear",
      points,
      staticValue,
    });
  }
  return lanes;
}

/**
 * Build the per-clip lane map for a whole rack.
 * `animatableByEffectId` maps effect instance id → { paramKey → mode }.
 */
export function resolveClipLanes(
  tracks: ClipEffectKeyframeTracks | undefined,
  animatableByEffectId: Map<string, Record<string, "audioParam" | "block">>,
  staticParamsByEffectId: Map<string, Record<string, unknown>>
): Map<string, AutomationLane[]> {
  const out = new Map<string, AutomationLane[]>();
  if (!tracks) return out;
  for (const [effectId, paramModes] of animatableByEffectId) {
    // Group params by their OWN mode — a mixed-mode effect (some audioParam
    // bindings, some block/worklet params) must not have every lane forced
    // into whichever mode happened to be first in the map.
    const byMode: Record<"audioParam" | "block", string[]> = { audioParam: [], block: [] };
    for (const [paramKey, mode] of Object.entries(paramModes)) byMode[mode].push(paramKey);
    const lanes: AutomationLane[] = [];
    for (const mode of ["audioParam", "block"] as const) {
      if (byMode[mode].length === 0) continue;
      lanes.push(
        ...resolveEffectLanes(
          tracks,
          effectId,
          byMode[mode],
          mode,
          staticParamsByEffectId.get(effectId) ?? {}
        )
      );
    }
    if (lanes.length > 0) out.set(effectId, lanes);
  }
  return out;
}

/**
 * Sample a lane's UI-domain value at clip-local time (used by block-mode
 * consumers and tests). Handles hold/ease segments identically to the
 * keyframe engine's outgoing-segment semantics.
 */
export function sampleLane(lane: AutomationLane, tMs: number): number {
  const pts = lane.points;
  if (pts.length === 0) return lane.staticValue;
  if (tMs <= pts[0].tMs) return pts[0].value;
  const last = pts[pts.length - 1];
  if (tMs >= last.tMs) return last.value;

  for (let i = 0; i < pts.length - 1; i++) {
    const a = pts[i];
    const b = pts[i + 1];
    if (tMs >= a.tMs && tMs <= b.tMs) {
      const u = (tMs - a.tMs) / Math.max(1e-9, b.tMs - a.tMs);
      return interpolateSegment(a, b, u);
    }
  }
  return last.value;
}

function easePreset(name: string): [number, number, number, number] | null {
  switch (name) {
    case "ease-in": return [0.42, 0, 1, 1];
    case "ease-out": return [0, 0, 0.58, 1];
    case "ease-in-out": return [0.42, 0, 0.58, 1];
    default: return null;
  }
}

function cubicBezierY(t: number, p1x: number, p1y: number, p2x: number, p2y: number): number {
  // Newton-Raphson on x(t), then evaluate y(t) — mirrors keyframe-engine.ts.
  const cx = 3 * p1x;
  const bx = 3 * (p2x - p1x) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * p1y;
  const by = 3 * (p2y - p1y) - cy;
  const ay = 1 - cy - by;
  let ts = t;
  for (let i = 0; i < 8; i++) {
    const x = ((ax * ts + bx) * ts + cx) * ts - t;
    const d = (3 * ax * ts + 2 * bx) * ts + cx;
    if (Math.abs(x) < 1e-6 || Math.abs(d) < 1e-12) break;
    ts -= x / d;
  }
  return ((ay * ts + by) * ts + cy) * ts;
}

function interpolateSegment(
  a: AutomationLanePoint,
  b: AutomationLanePoint,
  u: number
): number {
  switch (a.interp) {
    case "hold":
      return a.value;
    case "bezier": {
      const h = a.outHandle ?? [0.42, 0.42];
      return a.value + (b.value - a.value) * cubicBezierY(u, h[0], h[1], 1 - h[0], 1 - h[1]);
    }
    case "ease-in":
    case "ease-out":
    case "ease-in-out": {
      const p = easePreset(a.interp)!;
      return a.value + (b.value - a.value) * cubicBezierY(u, p[0], p[1], p[2], p[3]);
    }
    default:
      return a.value + (b.value - a.value) * u;
  }
}
