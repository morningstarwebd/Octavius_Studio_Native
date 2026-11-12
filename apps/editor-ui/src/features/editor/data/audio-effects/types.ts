/**
 * audio-effects/types.ts — Audio effect definition types for the Effects tab.
 *
 * The DSP itself is Rust (`ner-audio` rack, the only execution authority for
 * preview and export). This module keeps ONLY the metadata the UI and the
 * automation binding tools read: id/kind/name/category/controls/status, the
 * DEF's automation bindings, and param validation rules. There is no Web
 * Audio graph here anymore and never will be again — the TS parity mirror
 * was removed in the 2026-11-12 audio cleanup.
 */

import type { EffectControl } from "../video-effects";
import type { AutomationBinding } from "../../audio/automation/types";
import {
  hzRulesFromControls,
  type ParamRule,
} from "./param-rules";

export type AudioEffectCategory =
  | "volume"
  | "eq"
  | "dynamics"
  | "cleanup"
  | "spatial"
  | "time-pitch"
  | "creative"
  | "analysis";

/** Implementation tier — WHERE the DSP runs. Independent of `status`. */
export type AudioImplementation =
  /** Native execution lives in `ner-audio` (Rust rack); the editor UI renders defs only. */
  | "native-rust"
  /** Compatibility value kept while legacy defs still carry it. */
  | "native-webaudio"
  | "worklet"
  | "wasm"
  | "analysis";

/** Lifecycle status — WHETHER it actually works today. */
export type AudioEffectStatus =
  | "production"
  | "preview"
  | "stub"
  | "analysis";

/** Lifecycle rollout metadata (build order only — says nothing about readiness). */
export interface AudioEffectMeta {
  /** Implementation tier — see {@link AudioImplementation}. */
  implementation: AudioImplementation;
  status: AudioEffectStatus;
  phase: 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8;
}

/**
 * Control with an optional visibility/dependency contract: `requires` lists
 * param values that must hold for this control to be relevant. Tests enforce
 * it, and the UI can gray such controls out when unmet — no lying sliders.
 *
 * `advanced` is pure UI metadata: secondary controls render collapsed behind
 * the card's "Advanced" disclosure.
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
   * Fixed algorithmic latency introduced by this effect at a given sample
   * rate (lookahead etc.). Host compensates A/V sync with this. Default 0.
   */
  latencySamples?: (params: Record<string, any>, sampleRate: number) => number;
  /**
   * Extra seconds the processed audio continues past clip end (reverb decay,
   * delay repeats). Default 0.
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
   * Automation bindings for animatable controls: maps a control key onto the
   * logical AudioParam its lane binds to. Kept as editor metadata — the
   * native rack reads the keyframe lanes by `effect.<id>.<key>` directly.
   */
  automationTargets?: Record<string, AutomationBinding | AutomationBinding[]>;
}

export type { ParamRule };

// ─── Helpers ─────────────────────────────────────────────────────────

function pv<T>(params: Record<string, any>, key: string, fallback: T): T {
  const v = params[key];
  return v !== undefined && v !== null ? (v as T) : fallback;
}

/** Boolean param read with coercion: a persisted "false"/0 must never read as truthy. */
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

// ─────────────────────────────────────────────────────────────────────────────
// VOLUME (Phase 1)
// ─────────────────────────────────────────────────────────────────────────────

export { pv, pvBool, hzRulesFromControls };
