/**
 * audio/automation/schedule-webaudio.ts
 * ─────────────────────────────────────────────────────────────
 * Binds AutomationLanes onto compiled AudioChainSpec nodes (contract §2
 * "audioParam" mode; §4 runners-bind-streams).
 *
 * Given a compiled chain's node map + the effect def's automation bindings,
 * schedules the lane on the target AudioParam:
 *   preview  — "now" == rack build time; clip-local time maps as
 *              ctx.currentTime + (localMs − anchorLocalMs)/1000. Keyframe
 *              history BEFORE the playhead collapses into the current value.
 *   offline  — context time IS timeline time; localMs maps to
 *              (clipStartMs + localMs)/1000.
 *
 * Ramp shapes per contract §2: linear UI domains → linearRamp; db/freq
 * domains → exponentialRamp on the TRANSFORMED value (a linear ramp in dB is
 * exactly an exponential ramp in linear gain — the contract's interpolation
 * requirement falls out of Web Audio semantics for free).
 */

import type { AutomationLane, AutomationBinding } from "./types";
import { bindingRequirementsMet } from "./types";
import { sampleLane } from "./resolve-automation";

/** Smallest magnitude an exponential ramp may target (must stay > 0). */
const MIN_EXP = 1e-6;

function applyTransform(v: number, t: AutomationBinding["transform"]): number {
  switch (t) {
    case "db": return Math.pow(10, v / 20);
    case "negDb": return Math.pow(10, -v / 20);
    case "pct": return v / 100;
    case "invPct": return 1 - v / 100;
    case "msSec": return v / 1000;
    default: return v;
  }
}

/**
 * Exponential ramps are used exactly where the contract requires log-domain
 * interpolation: dB values transformed into linear gain, and raw frequencies.
 * A linear ramp in dB == an exponential ramp in gain, so transform "db"/"negDb"
 * + exponentialRamp is the contract's "interpolate in dB" for gain params;
 * transform "none" + domain "db" (thresholds on native dB params) stays linear
 * in dB, which is also the contract's rule for dB domains.
 */
function isExponential(lane: AutomationLane, binding: AutomationBinding): boolean {
  return (
    binding.transform === "db" ||
    binding.transform === "negDb" ||
    lane.domain === "freq" ||
    binding.domain === "freq"
  );
}

function safeExp(v: number): number {
  if (Math.abs(v) < MIN_EXP) return v < 0 ? -MIN_EXP : MIN_EXP;
  return v;
}

export interface ScheduleOpts {
  mode: "preview" | "offline";
  clipStartMs: number;
  anchorLocalMs: number;
}

/**
 * Schedule one lane onto one AudioParam. Returns the number of scheduled
 * events (0 when nothing remains in the schedulable window).
 */
export function scheduleLane(
  lane: AutomationLane,
  binding: AutomationBinding,
  param: AudioParam,
  ctx: BaseAudioContext,
  opts: ScheduleOpts
): number {
  if (lane.points.length === 0) return 0;
  const exp = isExponential(lane, binding);

  const toCtx = (localMs: number): number =>
    opts.mode === "preview"
      ? ctx.currentTime + (localMs - opts.anchorLocalMs) / 1000
      : (opts.clipStartMs + localMs) / 1000;

  // Fresh rack — clear any stale automation (belt-and-braces).
  param.cancelScheduledValues(0);

  // Collapse pre-anchor history (preview scrub): value at the playhead becomes
  // the immediate state; only future points get scheduled. The stale-anchor
  // case (built at t=end, scrubbed to t=0) is now handled by
  // PreviewAudioMixer rebuilding on paused seeks (isSeekWhilePaused), so the
  // filter here correctly preserves future interpolation after a fresh build.
  let pts = lane.points;
  let startUi: number;
  if (opts.mode === "preview" && pts.length > 0 && opts.anchorLocalMs > pts[0].tMs) {
    const lastT = pts[pts.length - 1].tMs;
    if (opts.anchorLocalMs >= lastT) {
      startUi = pts[pts.length - 1].value;
    } else {
      startUi = sampleLane(lane, opts.anchorLocalMs);
    }
    pts = pts.filter((p) => p.tMs > opts.anchorLocalMs);
  } else {
    startUi = pts[0].value;
  }

  const startVal = applyTransform(startUi, binding.transform);
  const startSafe = exp ? safeExp(startVal) : startVal;

  if (opts.mode === "preview") {
    param.value = startSafe;
    param.setValueAtTime(startSafe, ctx.currentTime);
  } else {
    // Offline: anchor at the clip's first audible moment.
    param.value = startSafe;
    param.setValueAtTime(startSafe, toCtx(0));
  }

  let scheduled = pts.length > 0 ? 1 : 0;
  for (const p of pts) {
    const tSec = toCtx(p.tMs);
    const v = applyTransform(p.value, binding.transform);
    const vSafe = exp ? safeExp(v) : v;
    if (p.interp === "hold") {
      param.setValueAtTime(vSafe, tSec);
    } else if (exp) {
      param.exponentialRampToValueAtTime(vSafe, tSec);
      // Close the ramp so later events can't curve backward into this segment.
      param.setValueAtTime(vSafe, tSec);
    } else {
      param.linearRampToValueAtTime(vSafe, tSec);
      param.setValueAtTime(vSafe, tSec);
    }
    scheduled++;
  }
  return scheduled;
}

/**
 * Schedule ALL lanes for one effect given its bindings and the compiled
 * chain's node map. Bindings whose node/param is missing are skipped
 * (defensive — defs and compiled specs can drift). Returns total events.
 */
export function scheduleEffectLanes(
  lanes: AutomationLane[],
  bindings: AutomationBinding[],
  nodes: Map<string, AudioNode>,
  ctx: BaseAudioContext,
  opts: ScheduleOpts,
  staticParams: Record<string, unknown> = {}
): number {
  let count = 0;
  for (const lane of lanes) {
    const binding = bindings.find((b) => b.param === lane.paramKey);
    if (!binding) continue;
    if (!bindingRequirementsMet(binding.requires, staticParams)) continue;
    const node = nodes.get(binding.node);
    if (!node) {
      console.warn(
        `[audio-automation] missing node "${binding.node}" ` +
        `(lane ${lane.paramKey}, ${lane.points.length} pts dropped)`
      );
      continue;
    }
    // Native nodes expose AudioParams as properties; AudioWorkletNode keeps
    // them in .parameters (k-rate). Try both.
    let param = (node as unknown as Record<string, unknown>)[binding.param] as
      | AudioParam
      | undefined;
    if (!param || typeof (param as AudioParam).setValueAtTime !== "function") {
      const wp = (node as unknown as { parameters?: Map<string, AudioParam> }).parameters;
      param = wp?.get(binding.param);
    }
    if (!param || typeof param.setValueAtTime !== "function") {
      // Silent-miss diagnostic: a binding points at a node/param that the
      // compiled graph does not expose (e.g. a worklet whose
      // parameterDescriptors dropped the key). This is exactly the
      // "keyframes animate in the panel but the audio never changes" symptom —
      // surface it instead of swallowing it.
      console.warn(
        `[audio-automation] unbound target: ${binding.node}.${binding.param} ` +
        `(lane ${lane.paramKey}, ${lane.points.length} pts dropped)`
      );
      continue;
    }
    count += scheduleLane(lane, binding, param, ctx, opts);
  }
  return count;
}
