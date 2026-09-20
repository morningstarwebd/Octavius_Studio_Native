/**
 * audio/automation/types.ts
 * ─────────────────────────────────────────────────────────────
 * Audio automation contract types (specs/AUDIO_DSP_CONTRACT.md §2, §4).
 *
 * An AutomationLane is the RUNTIME PARAMETER STREAM for one (effect, param):
 * static configuration stays in `effect.params`; the lane carries only the
 * keyframed evolution. Effects never read lanes — the RUNNER (preview mixer /
 * offline renderer / native rack) binds lanes to DSP inputs.
 *
 * Accuracy modes (contract §2):
 *   audioParam — scheduled on a native AudioParam (sample-accurate ramps)
 *   block      — evaluated once per DSP block, smoothed inside the processor
 *   static     — immutable; topology-affecting params are ALWAYS static
 */

/** Segment interpolation, mirroring the keyframe engine's outgoing semantics. */
export type LaneInterpolation = "linear" | "hold" | "bezier" | "ease-in" | "ease-out" | "ease-in-out";

/** How the lane value maps onto the DSP input (contract §2, "Automation interpolation domains"). */
export type ParamDomain = "linear" | "db" | "freq" | "time";

/**
 * Value transform applied at each lane point before it reaches the AudioParam.
 *  - none    : AudioParam receives the UI value verbatim (Hz, ms, Q, %, dB nodes)
 *  - db      : v → 10^(v/20)        (linear-in-dB ramps == exponential gain ramps)
 *  - negDb   : v → 10^(−v/20)       (de-hum reduction: humGain = 10^(−reduction/20))
 *  - pct     : v → v/100
 *  - invPct  : v → 1 − v/100
 *  - msSec   : v → v/1000           (AudioParam delay times are seconds)
 */
export type ParamTransform = "none" | "db" | "negDb" | "pct" | "invPct" | "msSec";

export interface AutomationLanePoint {
  /** Clip-local milliseconds (same time base as the keyframe store). */
  tMs: number;
  value: number;
  /** Outgoing interpolation of the segment STARTING at this point. */
  interp: LaneInterpolation;
  /** Outgoing bezier handle [dx, dy] when interp === "bezier". */
  outHandle?: [number, number];
}

export interface AutomationLane {
  effectId: string;
  paramKey: string;
  mode: "audioParam" | "block";
  domain: ParamDomain;
  points: AutomationLanePoint[];
  /** Static fallback (from effect.params) used before the first point. */
  staticValue: number;
}

/** Where a lane (or static value) binds inside a compiled AudioChainSpec. */
export interface AutomationBinding {
  /** AudioNodeSpec id inside the effect's buildChain output. */
  node: string;
  /** AudioParam name on that node (e.g. "gain", "frequency", "thresholdDb"). */
  param: string;
  /** Value domain — selects ramp shape (exponential for db/freq). */
  domain: ParamDomain;
  /** Value transform applied at each scheduled point. */
  transform: ParamTransform;
  /**
   * Visibility contract (mirrors AudioEffectControl.requires): when the
   * effect's static params do not satisfy it, the binding is skipped — the
   * node does not exist in that topology variant (e.g. unlinked channel
   * gains only exist when channelLink === false).
   */
  requires?: Record<string, boolean | number | string>;
}

/**
 * True when every required param equals the required value.
 *
 * `staticParams` is intentionally `Record<string, unknown>`: effect params are
 * read straight off project state, where the value type is genuinely unknown
 * until narrow-checked. The comparison is strict `===`, so widening the bag
 * type changes nothing at runtime — it only removes a cast at each call site.
 */
export function bindingRequirementsMet(
  requires: Record<string, boolean | number | string> | undefined,
  staticParams: Record<string, unknown>
): boolean {
  if (!requires) return true;
  return Object.entries(requires).every(([k, v]) => staticParams[k] === v);
}

/** Resolved effect input: static config + optional runtime streams. */
export interface ResolvedAudioEffectParams {
  staticParams: Record<string, unknown>;
  /** Empty when the effect has no keyframed params (pure static path). */
  lanes: AutomationLane[];
}

export interface AutomationScheduleOpts {
  /**
   * "preview": context time anchored at NOW for `anchorLocalMs`.
   * "offline": context time == timeline time; clip starts at clipStartMs.
   */
  mode: "preview" | "offline";
  /** Timeline position (ms) of the clip's start (clip.display.from). */
  clipStartMs: number;
  /** Preview only: clip-local ms under the playhead when the rack was built. */
  anchorLocalMs: number;
  /** Resolved lanes keyed by effect instance id. */
  lanesByEffectId: Map<string, AutomationLane[]>;
}

/** True when any effect on the clip has at least one lane. */
export function hasAnyLanes(lanesByEffectId: Map<string, AutomationLane[]> | undefined): boolean {
  if (!lanesByEffectId) return false;
  for (const lanes of lanesByEffectId.values()) {
    if (lanes.length > 0) return true;
  }
  return false;
}
