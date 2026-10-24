/**
 * audio-effects/types.ts
 * Types and DSP graph building primitives for audio effects.
 */

import type { EffectControl } from "../video-effects";
import {
  type AudioChainSpec,
  type AudioEffectMeta,
  identityChain,
} from "../../audio/graph/types";
import type { AutomationBinding } from "../../audio/automation/types";
import {
  hzRulesFromControls,
  type ParamRule,
} from "../../audio/graph/graph-validator";

export type AudioEffectCategory =
  | "volume"
  | "eq"
  | "dynamics"
  | "cleanup"
  | "spatial"
  | "time-pitch"
  | "creative"
  | "analysis";

/**
 * Control with an optional visibility/dependency contract: `requires` lists
 * param values that must hold for this control to be relevant. Builders must
 * honor it (control affects output whenever its requirement holds), tests
 * enforce it, and the UI can gray such controls out when unmet — no more
 * lying sliders.
 *
 * `advanced` is pure UI metadata (Phase B card polish): secondary controls
 * render collapsed behind the card's "Advanced ▾" disclosure. It changes
 * NOTHING about the DSP — ranges, defaults, builders and automation targets
 * are untouched (DSP layer is frozen).
 */
export type AudioEffectControl = EffectControl & {
  requires?: Record<string, boolean | number | string>;
  advanced?: boolean;
};

export interface AudioEffectDef extends AudioEffectMeta {
  id: string;
  kind: string;
  name: string;
  category: AudioEffectCategory;
  description: string;
  controls: AudioEffectControl[];
  /**
   * Pure builder: returns the declarative sub-graph for these params.
   * MUST NOT mutate `params` (shared state / graph diffing rely on this).
   */
  buildChain: (params: Record<string, any>) => AudioChainSpec;
  /**
   * Fixed algorithmic latency introduced by this effect at a given sample
   * rate (lookahead etc.). Host compensates A/V sync with this. Default 0.
   */
  latencySamples?: (params: Record<string, any>, sampleRate: number) => number;
  /**
   * Extra seconds the processed audio continues past clip end (reverb decay,
   * delay repeats). Export pads render length by this. Default 0.
   */
  tailSeconds?: (params: Record<string, any>) => number;
  /**
   * Numeric param validation rules (ranges + dynamic Nyquist checks).
   * Auto-derives Hz-bounded rules from controls unless overridden.
   */
  paramRules?: ParamRule[];
  /** True when the effect changes TIME MAPPING, not samples — handled at the
   *  clip level (playbackRate / duration), NEVER inserted in a sample chain. */
  clipTransform?: boolean;
  /**
   * Automation bindings (specs/AUDIO_DSP_CONTRACT.md §4): maps an animatable
   * control key onto the AudioParam(s) its lane binds to inside the compiled
   * chain. A param with no binding is not automatable in the Web Audio
   * runners (e.g. convolver IR properties — topology-locked). Worklet kinds
   * bind onto k-rate AudioWorklet parameters declared by the processor.
   */
  automationTargets?: Record<string, AutomationBinding | AutomationBinding[]>;
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

function pv<T>(params: Record<string, any>, key: string, fallback: T): T {
  const v = params[key];
  return v !== undefined && v !== null ? (v as T) : fallback;
}

/** Boolean param read with coercion: a persisted "false"/0 must never read as
 *  truthy (a string "false" kept the linked-gain branch and silently disabled
 *  the L/R sliders — Phase 2 root-cause candidate). */
function pvBool(params: Record<string, any>, key: string, fallback: boolean): boolean {
  const v = params[key];
  if (v === undefined || v === null) return fallback;
  if (typeof v === "boolean") return v;
  if (typeof v === "number") return v !== 0;
  if (typeof v === "string") return v !== "" && v !== "false" && v !== "0";
  return fallback;
}

export function dbToGain(db: number): number {
  return Math.pow(10, Math.max(-96, db) / 20);
}

/** Straight-line chain: n[0]→n[1]→…→n[last]. */
function series(nodes: AudioChainSpec["nodes"]): AudioChainSpec {
  return {
    nodes,
    edges: nodes.slice(1).map((n, i) => ({ from: nodes[i].id, to: n.id })),
    input: nodes[0].id,
    output: nodes[nodes.length - 1].id,
  };
}

/** Pitch shift total displacement in cents, semitones+cents combined. */
export function totalCents(params: Record<string, any>): number {
  return Math.round(pv<number>(params, "semitones", 0)) * 100 +
         Math.round(pv<number>(params, "cents", 0));
}

// ═════════════════════════════════════════════════════════════════════════════
// VOLUME (Phase 1)
// ═════════════════════════════════════════════════════════════════════════════

export { pv, pvBool, series };
