/**
 * data/audio-effects.ts
 * ─────────────────────────────────────────────────────────────
 * Audio Effects Registry — schema + DSP descriptors.
 *
 * Mirrors data/video-effects.ts one-for-one (same EffectControl shape, same
 * AppliedEffect storage in clip.appliedEffects, same APPLY_EFFECT command,
 * same keyframe convention `effect.{effectId}.{paramName}`) so the existing
 * panel chrome, sliders, keyframe stopwatch, FX bypass and preset store work
 * unchanged.
 *
 * ARCHITECTURE (what changed after the production audit):
 *   - Every effect exposes buildChain(params) → AudioChainSpec, a PURE and
 *     COMPLETE declarative Web Audio graph. No runtime special cases, no
 *     implicit taps — dry paths, channel indices, modulator edges and
 *     cycle-breaking delays are all declared here (see audio/graph/types.ts).
 *   - Chains are statically validated by graph-validator.ts and compiled by
 *     graph-compiler.ts onto AudioContext (preview) OR OfflineAudioContext
 *     (export) — one compiler, guaranteed parity.
 *   - Effects that native nodes cannot express use REAL AudioWorklet
 *     processors (audio/dsp/processors.ts): lookahead limiter, noise gate,
 *     expander, de-esser. No placeholder chains ship under a "working" name.
 *   - `status` states actual readiness and is the ONLY thing the UI gates on;
 *     `implementation` states where DSP runs; `phase` is build order. Three
 *     orthogonal concepts, never conflated.
 *   - Controls that were previously disconnected (normalize channel link,
 *     chorus spread/mix, flanger phase, saturation mix…) are now consumed by
 *     their builders. A control that cannot affect output does not exist.
 *
 * NON-NEGOTIABLE RULES enforced by tests (tests/audio-effects.test.ts):
 *   1. Every buildChain output passes validateAudioChain with zero errors.
 *   2. Every control key appears somewhere in its def (builder or meta) —
 *      no lying sliders.
 *   3. Builders never mutate their `params` argument.
 *   4. Rack presets only combine effects whose status is "production"
 *      (enforced by rackPresetAvailability).
 */

import type { EffectControl } from "./video-effects";
import {
  type AudioChainSpec,
  type AudioEffectMeta,
  identityChain,
} from "../audio/graph/types";
import type { AutomationBinding } from "../audio/automation/types";
import {
  hzRulesFromControls,
  type ParamRule,
} from "../audio/graph/graph-validator";

// ─── Types ────────────────────────────────────────────────────────────────────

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

const AMPLIFY_GAIN: AudioEffectDef = {
  id: "audio-amplify-gain",
  kind: "amplify-gain",
  name: "Amplify / Gain",
  category: "volume",
  description:
    "Boosts or attenuates clip level in dB before other processing. Linked mode applies one GainNode; unlinked routes per-channel gains through an explicit splitter/merger with channel-indexed edges.",
  implementation: "native-webaudio",
  status: "production",
  phase: 1,
  controls: [
    // Linked mode only — with link OFF this slider would be a dead control
    // (the unlinked topology routes per-channel gains instead). Phase 2.
    { key: "gainDb", label: "Linked Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: true } },
    { key: "channelLink", label: "Channel Link", type: "toggle", default: true },
    { key: "leftGainDb", label: "Left Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: false } },
    { key: "rightGainDb", label: "Right Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: false } },
  ],
  buildChain: (params) => {
    if (pvBool(params, "channelLink", true)) {
      return series([{ id: "gain", type: "gain", params: { gain: dbToGain(pv<number>(params, "gainDb", 0)) } }]);
    }
    // Explicit channel-index routing: split.out[0]→left gain, split.out[1]→right.
    // The "up" stage is a mono→stereo upmix (explicit 2ch, speakers): without
    // it a MONO source presented silence on splitter output 1 — Right Gain
    // was inaudible and the right output channel died entirely (Phase 2
    // finding). Stereo sources pass the upmix through bit-identically.
    return {
      nodes: [
        { id: "up", type: "gain", params: {
            gain: 1,
            channelCount: 2,
            channelCountMode: "explicit",
            channelInterpretation: "speakers",
        } },
        { id: "split", type: "channel-splitter" },
        { id: "gl", type: "gain", params: { gain: dbToGain(pv<number>(params, "leftGainDb", 0)) } },
        { id: "gr", type: "gain", params: { gain: dbToGain(pv<number>(params, "rightGainDb", 0)) } },
        { id: "merge", type: "channel-merger" },
      ],
      edges: [
        { from: "up", to: "split" },
        { from: "split", to: "gl", fromChannel: 0 },
        { from: "split", to: "gr", fromChannel: 1 },
        { from: "gl", to: "merge", toChannel: 0 },
        { from: "gr", to: "merge", toChannel: 1 },
      ],
      input: "up",
      output: "merge",
    };
  },
  automationTargets: {
    // Linked mode only — unlinked uses the per-channel bindings below.
    gainDb: { node: "gain", param: "gain", domain: "db", transform: "db", requires: { channelLink: true } },
    // Unlinked-mode nodes exist only in the splitter/merger topology — the
    // scheduler skips bindings whose `requires` contract is unmet.
    leftGainDb: { node: "gl", param: "gain", domain: "db", transform: "db", requires: { channelLink: false } },
    rightGainDb: { node: "gr", param: "gain", domain: "db", transform: "db", requires: { channelLink: false } },
  },
};

const PEAK_NORMALIZE: AudioEffectDef = {
  id: "audio-normalize",
  kind: "normalize",
  name: "Normalize (Peak)",
  category: "volume",
  description:
    "One-shot measurement + fixed makeup gain. The runtime measures the decoded buffer with measurePeak(), stores __measuredPeakDb, and computeNormalizeGain() derives the static gain honoring BOTH boost and cut limits and the channel-link policy.",
  implementation: "native-webaudio",
  status: "production",
  phase: 1,
  controls: [
    { key: "targetPeakDb", label: "Target Peak", type: "range", default: -1, min: -24, max: 0, step: 0.1, unit: "dBFS" },
    { key: "maxBoostDb", label: "Max Boost", type: "range", default: 24, min: 0, max: 36, step: 0.5, unit: "dB", advanced: true },
    { key: "maxCutDb", label: "Max Cut", type: "range", default: 36, min: 6, max: 60, step: 1, unit: "dB", advanced: true },
    { key: "normalizeChannelsTogether", label: "Normalize Channels Together", type: "toggle", default: true, advanced: true },
  ],
  buildChain: (params) => {
    // Gain mirrors computeNormalizeGain; the runtime recomputes from the live
    // buffer measurement (peak L/R, or a single peak for linked mode) before
    // compiling. Honors BOTH boost and cut limits and the channel-link policy.
    const target = pv<number>(params, "targetPeakDb", -1);
    const maxBoost = pv<number>(params, "maxBoostDb", 24);
    const maxCut = pv<number>(params, "maxCutDb", 36);
    const measured = pv<number>(params, "__measuredPeakDb", -6);
    const linked = pv<boolean>(params, "normalizeChannelsTogether", true);

    if (linked) {
      const raw = target - measured;
      const gainDb = Math.max(-maxCut, Math.min(maxBoost, raw));
      return series([{ id: "gain", type: "gain", params: { gain: dbToGain(gainDb) } }]);
    }

    // Unlinked: independent per-channel gains from independent measurements.
    const mL = pv<number>(params, "__measuredPeakL", measured);
    const mR = pv<number>(params, "__measuredPeakR", measured);
    const gL = Math.max(-maxCut, Math.min(maxBoost, target - mL));
    const gR = Math.max(-maxCut, Math.min(maxBoost, target - mR));
    return {
      nodes: [
        { id: "split", type: "channel-splitter" },
        { id: "gl", type: "gain", params: { gain: dbToGain(gL) } },
        { id: "gr", type: "gain", params: { gain: dbToGain(gR) } },
        { id: "merge", type: "channel-merger" },
      ],
      edges: [
        { from: "split", to: "gl", fromChannel: 0 },
        { from: "split", to: "gr", fromChannel: 1 },
        { from: "gl", to: "merge", toChannel: 0 },
        { from: "gr", to: "merge", toChannel: 1 },
      ],
      input: "split",
      output: "merge",
    };
  },
};

const LOUDNESS_NORMALIZE: AudioEffectDef = {
  id: "audio-loudness-normalize",
  kind: "loudness-normalize",
  name: "Loudness Normalize (LUFS)",
  category: "volume",
  description:
    "BS.1770 / EBU R128 loudness normalization. Host-side two-pass: (1) measure integrated-LUFS of the source via K-weighting + channel weighting + absolute/relative gating, (2) apply target gain, (3) measure true-peak and re-apply makeup if ceiling is exceeded (up to 3 iterations). When the limiter engages, the final integrated-LUFS may land SHORT of target — this is the standard tradeoff in broadcast loudness processing. The chain system supplies __measuredLufs to buildChain from the host's measurement; if missing, defaults to -18 LUFS and the effect behaves as a static gain (legacy preview behavior).",
  implementation: "wasm",
  status: "production",
  phase: 7,
  controls: [
    { key: "targetLufs", label: "Target Loudness", type: "range", default: -14, min: -36, max: -8, step: 0.5, unit: "LUFS" },
    { key: "truePeakCeiling", label: "True Peak Ceiling", type: "range", default: -1, min: -9, max: 0, step: 0.1, unit: "dBTP" },
  ],
  buildChain: (params) => {
    const measured = pv<number>(params, "__measuredLufs", -18);
    const diff = pv<number>(params, "targetLufs", -14) - measured;
    return series([
      { id: "gain", type: "gain", params: { gain: dbToGain(diff) } },
      // Safety stage: only ever attenuates peaks above ceiling.
      { id: "limiter", type: "worklet", params: {
          processor: "limiter-processor",
          thresholdDb: pv<number>(params, "truePeakCeiling", -1),
          ceilingDb: pv<number>(params, "truePeakCeiling", -1),
          lookaheadMs: 2.5,
          releaseMs: 50,
      } },
    ]);
  },
  tailSeconds: () => 0.15,
};

// ═════════════════════════════════════════════════════════════════════════════
// EQ (Phase 2)
// ═════════════════════════════════════════════════════════════════════════════

const BASS_TREBLE: AudioEffectDef = {
  id: "audio-bass-treble",
  kind: "bass-treble",
  name: "Bass & Treble",
  category: "eq",
  description:
    "Two-shelf tone control (lowshelf + highshelf BiquadFilters). NOTE: native shelf filters do not implement Q — there is deliberately no slope control here; a slope parameter requires a custom filter and is intentionally absent rather than fake.",
  implementation: "native-webaudio",
  status: "production",
  phase: 2,
  controls: [
    { key: "bassGain", label: "Bass", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "bassFreq", label: "Bass Freq", type: "range", default: 120, min: 40, max: 400, step: 1, unit: "Hz", animatable: true },
    { key: "trebleGain", label: "Treble", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "trebleFreq", label: "Treble Freq", type: "range", default: 8000, min: 2000, max: 16000, step: 50, unit: "Hz", animatable: true },
  ],
  buildChain: (params) =>
    series([
      { id: "lowshelf", type: "biquad", params: { type: "lowshelf", frequency: pv(params, "bassFreq", 120), gain: pv(params, "bassGain", 0) } },
      { id: "highshelf", type: "biquad", params: { type: "highshelf", frequency: pv(params, "trebleFreq", 8000), gain: pv(params, "trebleGain", 0) } },
    ]),
  automationTargets: {
    bassGain: { node: "lowshelf", param: "gain", domain: "db", transform: "none" },
    bassFreq: { node: "lowshelf", param: "frequency", domain: "freq", transform: "none" },
    trebleGain: { node: "highshelf", param: "gain", domain: "db", transform: "none" },
    trebleFreq: { node: "highshelf", param: "frequency", domain: "freq", transform: "none" },
  },
};

type BandType = "highpass" | "lowpass" | "bandpass" | "lowshelf" | "highshelf" | "peaking" | "notch";

interface BandSpec {
  prefix: string;
  label: string;
  types: { label: string; value: BandType }[];
  defaultType: BandType;
  defaultFreq: number;
  /** Q applies to resonant types only (peaking/notch/bandpass/highpass/lowpass). */
  qApplies: boolean;
  /** Extra `requires` applied to the generated gain control (e.g. hide gain
   *  when a shelf band is switched to a non-gain filter like low-pass). */
  gainRequires?: Record<string, boolean | number | string>;
}

/**
 * Per-band control generator. Defaults come FROM the band spec (declared
 * topology == generated defaults — audit fix #7.2).
 */
function bandControls(spec: BandSpec): AudioEffectControl[] {
  const n = spec.label.replace(/\D/g, "") || "?";
  const on = { [`${spec.prefix}Enable`]: true };
  const list: AudioEffectControl[] = [
    { key: `${spec.prefix}Enable`, label: `${spec.label} On`, type: "toggle", default: false },
    { key: `${spec.prefix}Type`, label: `${spec.label} Type`, type: "select", default: spec.defaultType,
      requires: on,
      options: spec.types.map((t) => ({ label: t.label, value: t.value })),
      advanced: true },
    { key: `${spec.prefix}Freq`, label: `${spec.label} Freq`, type: "range", default: spec.defaultFreq, min: 20, max: 20000, step: 1, unit: "Hz", animatable: true, requires: on },
  ];
  // Gain only exists for shelf/peaking bands; Q only for resonant types —
  // controls reflect what the filter actually implements.
  const hasGain = spec.types.some((t) => ["lowshelf", "highshelf", "peaking"].includes(t.value));
  const qTypes: BandType[] = ["peaking", "notch", "bandpass", "highpass", "lowpass"];
  const hasQ = spec.types.some((t) => qTypes.includes(t.value));
  if (hasGain) {
    list.push({ key: `${spec.prefix}Gain`, label: `${spec.label} Gain`, type: "range", default: 0, min: -18, max: 18, step: 0.1, unit: "dB", animatable: true, requires: { ...on, ...(spec.gainRequires ?? {}) } });
  }
  if (hasQ) {
    list.push({ key: `${spec.prefix}Q`, label: `${spec.label} Resonance (Q)`, type: "range", default: 1.0, min: 0.1, max: 12, step: 0.01, animatable: true, requires: on, advanced: true });
  }
  void n;
  return list;
}

function bandNode(prefix: string, params: Record<string, any>): AudioChainSpec["nodes"][number] {
  const type = pv<BandType>(params, `${prefix}Type`, "peaking");
  const node: AudioChainSpec["nodes"][number] = {
    id: `bi-${prefix}`,
    type: "biquad",
    params: { type, frequency: pv(params, `${prefix}Freq`, 1000) },
  };
  if (["lowshelf", "highshelf", "peaking"].includes(type)) {
    node.params!.gain = pv<number>(params, `${prefix}Gain`, 0);
  }
  if (["peaking", "notch", "bandpass", "highpass", "lowpass"].includes(type)) {
    node.params!.Q = pv<number>(params, `${prefix}Q`, 1.0);
  }
  return node;
}

const PARAMETRIC_EQ: AudioEffectDef = {
  id: "audio-parametric-eq",
  kind: "parametric-eq",
  name: "Parametric EQ",
  category: "eq",
  description:
    "Seven-band parametric equalizer with a dedicated HPF. Declared default topology: High Pass 80 Hz ON → Low Shelf 120 Hz ON → four peaking bands OFF → High Shelf OFF. Disabled bands drop out of the chain entirely. Band curves render live in the controls panel via getFrequencyResponse().",
  implementation: "native-webaudio",
  status: "production",
  phase: 2,
  controls: [
    { key: "hpfEnable", label: "High Pass On", type: "toggle", default: true },
    { key: "hpfFreq", label: "High Pass Freq", type: "range", default: 80, min: 20, max: 20000, step: 1, unit: "Hz", animatable: true },
    { key: "hpfQ", label: "High Pass Resonance", type: "range", default: 0.7, min: 0.1, max: 12, step: 0.01, animatable: true, advanced: true },
    ...bandControls({
      prefix: "lowShelf", label: "Low Shelf",
      types: [{ label: "Low Shelf", value: "lowshelf" }, { label: "Peaking", value: "peaking" }],
      defaultType: "lowshelf", defaultFreq: 120, qApplies: false,
    }),
    ...bandControls({
      prefix: "band1", label: "Band 1",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Notch", value: "notch" }, { label: "Band Pass", value: "bandpass" }],
      defaultType: "peaking", defaultFreq: 500, qApplies: true,
    }),
    ...bandControls({
      prefix: "band2", label: "Band 2",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Notch", value: "notch" }],
      defaultType: "peaking", defaultFreq: 1500, qApplies: true,
    }),
    ...bandControls({
      prefix: "band3", label: "Band 3",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Notch", value: "notch" }],
      defaultType: "peaking", defaultFreq: 4000, qApplies: true,
    }),
    ...bandControls({
      prefix: "band4", label: "Band 4",
      types: [{ label: "Peaking", value: "peaking" }, { label: "Band Pass", value: "bandpass" }],
      defaultType: "peaking", defaultFreq: 9000, qApplies: true,
    }),
    ...bandControls({
      prefix: "highShelf", label: "High Shelf",
      types: [{ label: "High Shelf", value: "highshelf" }, { label: "Low Pass", value: "lowpass" }],
      defaultType: "highshelf", defaultFreq: 12000, qApplies: false,
      gainRequires: { highShelfType: "highshelf" },
    }),
  ],
  buildChain: (params) => {
    // PURE: local reads only, no mutation of params (audit fix #7.1).
    const nodes: AudioChainSpec["nodes"] = [];
    if (pv<boolean>(params, "hpfEnable", true)) {
      nodes.push({ id: "bi-hpf", type: "biquad", params: {
        type: "highpass", frequency: pv(params, "hpfFreq", 80), Q: pv(params, "hpfQ", 0.7),
      } });
    }
    for (const prefix of ["lowShelf", "band1", "band2", "band3", "band4", "highShelf"]) {
      if (pv<boolean>(params, `${prefix}Enable`, false)) nodes.push(bandNode(prefix, params));
    }
    return series(nodes.length ? nodes : [{ id: "bypass", type: "gain", params: { gain: 1 } }]);
  },
  // Automation bindings are generated per band so the registry can never
  // drift from the generated control set (audit rule: no lying sliders).
  // Bands are topology-conditional — each binding carries the `requires`
  // contract of its band-enable toggle (skipped when the band is off).
  automationTargets: (() => {
    const t: Record<string, AutomationBinding | AutomationBinding[]> = {
      hpfFreq: { node: "bi-hpf", param: "frequency", domain: "freq", transform: "none", requires: { hpfEnable: true } },
      hpfQ: { node: "bi-hpf", param: "Q", domain: "linear", transform: "none", requires: { hpfEnable: true } },
    };
    for (const prefix of ["lowShelf", "band1", "band2", "band3", "band4", "highShelf"]) {
      const on = { [`${prefix}Enable`]: true };
      t[`${prefix}Freq`] = { node: `bi-${prefix}`, param: "frequency", domain: "freq", transform: "none", requires: on };
      t[`${prefix}Gain`] = { node: `bi-${prefix}`, param: "gain", domain: "db", transform: "none", requires: on };
      t[`${prefix}Q`] = { node: `bi-${prefix}`, param: "Q", domain: "linear", transform: "none", requires: on };
    }
    return t;
  })(),
};

// ═════════════════════════════════════════════════════════════════════════════
// DYNAMICS (Phase 3)
// ═════════════════════════════════════════════════════════════════════════════

const COMPRESSOR: AudioEffectDef = {
  id: "audio-compressor",
  kind: "compressor",
  name: "Compressor",
  category: "dynamics",
  description:
    "DynamicsCompressorNode with input trim, makeup gain and explicit parallel dry/wet topology (both branches declared in the graph — no implicit taps). Transfer curve renders live in the panel.",
  implementation: "native-webaudio",
  status: "production",
  phase: 3,
  controls: [
    { key: "thresholdDb", label: "Threshold", type: "range", default: -18, min: -60, max: 0, step: 0.1, unit: "dB", animatable: true },
    { key: "ratio", label: "Ratio", type: "range", default: 4, min: 1, max: 20, step: 0.1, unit: ":1", animatable: true },
    { key: "attackMs", label: "Attack", type: "range", default: 10, min: 0, max: 500, step: 0.1, unit: "ms", animatable: true },
    { key: "releaseMs", label: "Release", type: "range", default: 100, min: 10, max: 2000, step: 1, unit: "ms", animatable: true },
    { key: "kneeDb", label: "Knee", type: "range", default: 6, min: 0, max: 40, step: 0.1, unit: "dB", advanced: true },
    { key: "makeupGainDb", label: "Makeup Gain", type: "range", default: 0, min: -12, max: 24, step: 0.1, unit: "dB", animatable: true, advanced: true },
    { key: "inputGainDb", label: "Input Gain", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true, advanced: true },
    { key: "mix", label: "Dry/Wet Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true },
  ],
  buildChain: (params) => ({
    nodes: [
      { id: "inTrim", type: "gain", params: { gain: dbToGain(pv(params, "inputGainDb", 0)) } },
      { id: "comp", type: "dynamics-compressor", params: {
          threshold: pv(params, "thresholdDb", -18),
          knee: pv(params, "kneeDb", 6),
          ratio: pv(params, "ratio", 4),
          attack: pv(params, "attackMs", 10) / 1000,
          release: pv(params, "releaseMs", 100) / 1000,
      } },
      { id: "makeup", type: "gain", params: { gain: dbToGain(pv(params, "makeupGainDb", 0)) } },
      { id: "wet", type: "gain", params: { gain: pv(params, "mix", 100) / 100 } },
      { id: "dryTap", type: "gain", params: { gain: 1 - pv(params, "mix", 100) / 100 } },
      { id: "sum", type: "gain", params: { gain: 1 } },
    ],
    edges: [
      { from: "inTrim", to: "comp" },
      { from: "comp", to: "makeup" },
      { from: "inTrim", to: "dryTap" },
      { from: "makeup", to: "wet" },
      { from: "wet", to: "sum" },
      { from: "dryTap", to: "sum" },
    ],
    input: "inTrim",
    output: "sum",
  }),
  automationTargets: {
    thresholdDb: { node: "comp", param: "threshold", domain: "db", transform: "none" },
    ratio: { node: "comp", param: "ratio", domain: "linear", transform: "none" },
    attackMs: { node: "comp", param: "attack", domain: "time", transform: "msSec" },
    releaseMs: { node: "comp", param: "release", domain: "time", transform: "msSec" },
    makeupGainDb: { node: "makeup", param: "gain", domain: "db", transform: "db" },
    inputGainDb: { node: "inTrim", param: "gain", domain: "db", transform: "db" },
    // Parallel dry/wet pair — both branches are declared, both are bound.
    mix: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dryTap", param: "gain", domain: "linear", transform: "invPct" },
    ],
  },
};

const LIMITER: AudioEffectDef = {
  id: "audio-limiter",
  kind: "limiter",
  name: "Limiter",
  category: "dynamics",
  description:
    "True brickwall lookahead limiter running as an AudioWorkletProcessor: input feeds a delay line; the peak detector watches the LOOKAHEAD copy so gain reduction begins BEFORE transients arrive; release smooths recovery; a final hard safety clip guarantees output ≤ ceiling. Latency equals the lookahead window and is reported for A/V sync compensation.",
  implementation: "worklet",
  status: "production",
  phase: 3,
  controls: [
    { key: "ceilingDb", label: "Ceiling", type: "range", default: -1, min: -12, max: 0, step: 0.1, unit: "dBFS", animatable: true },
    { key: "thresholdDb", label: "Threshold", type: "range", default: -1.5, min: -24, max: 0, step: 0.1, unit: "dB", animatable: true },
    { key: "releaseMs", label: "Release", type: "range", default: 100, min: 10, max: 1000, step: 1, unit: "ms", animatable: true },
    { key: "lookaheadMs", label: "Lookahead", type: "range", default: 5, min: 0.5, max: 20, step: 0.5, unit: "ms" },
    { key: "outputGainDb", label: "Output Gain", type: "range", default: 0, min: -12, max: 6, step: 0.1, unit: "dB", animatable: true, advanced: true },
  ],
  buildChain: (params) => {
    // Output gain MUST sit BEFORE the brickwall limiter: otherwise the user
    // could raise outputGain after the ceiling is enforced and exceed it.
    const ceiling = pv<number>(params, "ceilingDb", -1);
    const threshold = Math.min(pv<number>(params, "thresholdDb", -1.5), ceiling);
    return series([
      { id: "inGain", type: "gain", params: { gain: dbToGain(pv(params, "outputGainDb", 0)) } },
      { id: "limiter", type: "worklet", params: {
          processor: "limiter-processor",
          thresholdDb: threshold,
          ceilingDb: ceiling,
          lookaheadMs: pv(params, "lookaheadMs", 5),
          releaseMs: pv(params, "releaseMs", 100),
      } },
    ]);
  },
  latencySamples: (params, sampleRate) =>
    Math.ceil((pv<number>(params, "lookaheadMs", 5) / 1000) * sampleRate),
  tailSeconds: (params) => pv<number>(params, "releaseMs", 100) / 1000,
  // Worklet k-rate AudioParams (declared by LookaheadLimiterProcessor).
  automationTargets: {
    ceilingDb: { node: "limiter", param: "ceilingDb", domain: "db", transform: "none" },
    thresholdDb: { node: "limiter", param: "thresholdDb", domain: "db", transform: "none" },
    releaseMs: { node: "limiter", param: "releaseMs", domain: "time", transform: "none" },
    // Output gain is the inGain node BEFORE the brickwall (order matters —
    // it must never push peaks past the ceiling after limiting).
    outputGainDb: { node: "inGain", param: "gain", domain: "db", transform: "db" },
  },
};

const NOISE_GATE: AudioEffectDef = {
  id: "audio-noise-gate",
  kind: "noise-gate",
  name: "Noise Gate",
  category: "dynamics",
  description:
    "Hysteretic envelope gate as a real AudioWorkletProcessor: opens at Threshold, closes at Threshold − Hysteresis, holds open through Hold, closes toward Range (not −∞) with Attack/Release smoothing for click-free operation.",
  implementation: "worklet",
  status: "production",
  phase: 3,
  controls: [
    { key: "thresholdDb", label: "Threshold", type: "range", default: -45, min: -80, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "attackMs", label: "Attack", type: "range", default: 5, min: 0.1, max: 100, step: 0.1, unit: "ms", animatable: true },
    { key: "holdMs", label: "Hold", type: "range", default: 50, min: 0, max: 500, step: 1, unit: "ms" },
    { key: "releaseMs", label: "Release", type: "range", default: 150, min: 5, max: 2000, step: 1, unit: "ms", animatable: true },
    { key: "rangeDb", label: "Range", type: "range", default: -60, min: -80, max: 0, step: 1, unit: "dB", animatable: true },
    { key: "hysteresisDb", label: "Hysteresis", type: "range", default: 3, min: 0, max: 12, step: 0.5, unit: "dB", advanced: true },
  ],
  buildChain: (params) => series([
    { id: "gate", type: "worklet", params: {
        processor: "gate-processor",
        thresholdDb: pv(params, "thresholdDb", -45),
        attackMs: pv(params, "attackMs", 5),
        holdMs: pv(params, "holdMs", 50),
        releaseMs: pv(params, "releaseMs", 150),
        rangeDb: pv(params, "rangeDb", -60),
        hysteresisDb: pv(params, "hysteresisDb", 3),
    } },
  ]),
  automationTargets: {
    thresholdDb: { node: "gate", param: "thresholdDb", domain: "db", transform: "none" },
    attackMs: { node: "gate", param: "attackMs", domain: "time", transform: "none" },
    releaseMs: { node: "gate", param: "releaseMs", domain: "time", transform: "none" },
    rangeDb: { node: "gate", param: "rangeDb", domain: "db", transform: "none" },
  },
};

const EXPANDER: AudioEffectDef = {
  id: "audio-expander",
  kind: "expander",
  name: "Expander",
  category: "dynamics",
  description:
    "Downward expander as a real AudioWorkletProcessor with soft knee: levels below Threshold are attenuated by the expansion Ratio, floored by Range. Ratio select maps '1:N' → numeric N inside the processor message layer.",
  implementation: "worklet",
  status: "production",
  phase: 3,
  controls: [
    { key: "thresholdDb", label: "Threshold", type: "range", default: -40, min: -80, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "ratio", label: "Ratio", type: "select", default: "1:2", options: [
      { label: "1:1.5 (gentle)", value: "1:1.5" },
      { label: "1:2", value: "1:2" },
      { label: "1:3", value: "1:3" },
      { label: "1:4 (heavy)", value: "1:4" },
    ] },
    { key: "attackMs", label: "Attack", type: "range", default: 5, min: 0.1, max: 100, step: 0.1, unit: "ms", animatable: true },
    { key: "releaseMs", label: "Release", type: "range", default: 100, min: 5, max: 1000, step: 1, unit: "ms", animatable: true },
    { key: "rangeDb", label: "Range", type: "range", default: -24, min: -60, max: 0, step: 1, unit: "dB" },
    { key: "kneeDb", label: "Knee", type: "range", default: 6, min: 0, max: 24, step: 0.5, unit: "dB", advanced: true },
  ],
  buildChain: (params) => {
    // Map "1:N" select value → numeric ratio for the processor (audit #11).
    const ratioStr = String(pv<string>(params, "ratio", "1:2"));
    const ratio = Number(ratioStr.split(":")[1]) || 2;
    return series([
      { id: "exp", type: "worklet", params: {
          processor: "expander-processor",
          thresholdDb: pv(params, "thresholdDb", -40),
          ratio,
          attackMs: pv(params, "attackMs", 5),
          releaseMs: pv(params, "releaseMs", 100),
          rangeDb: pv(params, "rangeDb", -24),
          kneeDb: pv(params, "kneeDb", 6),
      } },
    ]);
  },
  automationTargets: {
    thresholdDb: { node: "exp", param: "thresholdDb", domain: "db", transform: "none" },
    attackMs: { node: "exp", param: "attackMs", domain: "time", transform: "none" },
    releaseMs: { node: "exp", param: "releaseMs", domain: "time", transform: "none" },
  },
};

const DE_ESSER: AudioEffectDef = {
  id: "audio-de-esser",
  kind: "de-esser",
  name: "De-esser",
  category: "dynamics",
  description:
    "Split-band de-esser as a real AudioWorkletProcessor: a 2nd-order high-pass detector (RBJ biquad at Frequency) watches the sibilance band; exceeding Threshold ducks FULL-BAND gain up to Max Reduction with Attack/Release smoothing. Program path stays phase-coherent (single gain element).",
  implementation: "worklet",
  status: "production",
  phase: 4,
  controls: [
    { key: "freqHz", label: "Frequency", type: "range", default: 6500, min: 3000, max: 10000, step: 10, unit: "Hz", animatable: true },
    { key: "bandwidthOct", label: "Bandwidth", type: "range", default: 1.0, min: 0.25, max: 3, step: 0.05, unit: "oct" },
    { key: "thresholdDb", label: "Threshold", type: "range", default: -30, min: -60, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "reductionDb", label: "Max Reduction", type: "range", default: -8, min: -24, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "attackMs", label: "Attack", type: "range", default: 1, min: 0.1, max: 20, step: 0.1, unit: "ms" },
    { key: "releaseMs", label: "Release", type: "range", default: 60, min: 10, max: 500, step: 1, unit: "ms" },
  ],
  buildChain: (params) => series([
    { id: "ds", type: "worklet", params: {
        processor: "deesser-processor",
        freqHz: pv(params, "freqHz", 6500),
        bandwidthOct: pv(params, "bandwidthOct", 1.0),
        thresholdDb: pv(params, "thresholdDb", -30),
        reductionDb: pv(params, "reductionDb", -8),
        attackMs: pv(params, "attackMs", 1),
        releaseMs: pv(params, "releaseMs", 60),
    } },
  ]),
  automationTargets: {
    freqHz: { node: "ds", param: "freqHz", domain: "freq", transform: "none" },
    thresholdDb: { node: "ds", param: "thresholdDb", domain: "db", transform: "none" },
    reductionDb: { node: "ds", param: "reductionDb", domain: "db", transform: "none" },
  },
};

// ═════════════════════════════════════════════════════════════════════════════
// CLEANUP (Phase 4)
// ═════════════════════════════════════════════════════════════════════════════

const DE_HUM: AudioEffectDef = {
  id: "audio-de-hum",
  kind: "de-hum",
  name: "De-hum",
  category: "cleanup",
  description:
    "Removes mains hum (50/60 Hz) and harmonics. Contract topology (AUDIO_DSP_CONTRACT §10): the hum estimate h = x − notched is blended back with gain 10^(−reduction/20), i.e. y = notched + 10^(−reductionDb/20)·h. Reduction 0 dB is a bit-identical bypass; the reduction control is genuinely automatable (exponential ramps on humGain are exactly linear-in-dB).",
  implementation: "native-webaudio",
  status: "production",
  phase: 4,
  controls: [
    { key: "baseFreq", label: "Base Frequency", type: "select", default: "60", options: [
      { label: "50 Hz (EU/Asia)", value: "50" },
      { label: "60 Hz (US)", value: "60" },
    ] },
    { key: "harmonics", label: "Harmonics", type: "range", default: 4, min: 1, max: 8, step: 1 },
    { key: "reductionDb", label: "Reduction", type: "range", default: 12, min: 0, max: 24, step: 0.5, unit: "dB", animatable: true },
    { key: "notchQ", label: "Sharpness (Q)", type: "range", default: 18, min: 1, max: 30, step: 0.5, advanced: true },
  ],
  automationTargets: {
    // humGain.gain = 10^(−reductionDb/20): exponential ramps == linear-in-dB.
    reductionDb: { node: "humGain", param: "gain", domain: "db", transform: "negDb" },
  },
  buildChain: (params) => {
    const base = Number(pv<string>(params, "baseFreq", "60"));
    const harmonics = Math.round(pv<number>(params, "harmonics", 4));
    const q = pv<number>(params, "notchQ", 18);
    const reductionDb = pv<number>(params, "reductionDb", 12);
    const nodes: AudioChainSpec["nodes"] = [
      { id: "in", type: "gain", params: { gain: 1 } },
    ];
    // Notch series at k·f0, capped below 18 kHz.
    let lastNotch = "in";
    let notchCount = 0;
    for (let h = 1; h <= harmonics; h++) {
      const f = base * h;
      if (f > 18000) break; // stay inside audible band / below typical Nyquist margin
      const id = `notch${h}`;
      nodes.push({ id, type: "biquad", params: { type: "notch", frequency: f, Q: q } });
      lastNotch = id;
      notchCount++;
    }
    if (notchCount === 0) {
      // No harmonics inside the band — pure bypass.
      return series([{ id: "bypass", type: "gain", params: { gain: 1 } }]);
    }
    // Contract blend: h = x − notched; out = notched + 10^(−red/20)·h.
    nodes.push(
      { id: "hNeg", type: "gain", params: { gain: -1 } },
      { id: "hSum", type: "gain", params: { gain: 1 } },
      { id: "humGain", type: "gain", params: { gain: Math.pow(10, -reductionDb / 20) } },
      { id: "out", type: "gain", params: { gain: 1 } },
    );
    const edges: AudioChainSpec["edges"] = [
      { from: "in", to: lastNotch },
      { from: "in", to: "hSum" },
      { from: lastNotch, to: "hNeg" },
      { from: "hNeg", to: "hSum" },
      { from: "hSum", to: "humGain" },
      { from: lastNotch, to: "out" },
      { from: "humGain", to: "out" },
    ];
    return { nodes, edges, input: "in", output: "out" };
  },
};

const SPECTRAL_NOISE_REDUCTION: AudioEffectDef = {
  id: "audio-noise-reduction",
  kind: "noise-reduction",
  name: "Noise Reduction (Spectral)",
  category: "cleanup",
  description:
    "Real STFT spectral subtraction (AudioWorklet). A per-bin running spectral-noise floor is tracked and subtracted from each frame's magnitude spectrum; the attenuation depth is set by Reduction, with Sensitivity controlling how fast the floor tracks. Frequency/Temporal smoothing shape the gain envelope across bins and time.",
  implementation: "worklet",
  status: "production",
  phase: 4,
  controls: [
    { key: "amountDb", label: "Reduction", type: "range", default: -12, min: -36, max: 0, step: 1, unit: "dB", animatable: true },
    { key: "sensitivity", label: "Sensitivity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "freqSmoothing", label: "Frequency Smoothing", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "temporalSmoothing", label: "Temporal Smoothing", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildChain: (params) => series([
    { id: "nr", type: "worklet", params: {
        processor: "spectral-nr-processor",
        amountDb: pv(params, "amountDb", -12),
        sensitivity: pv(params, "sensitivity", 50),
        freqSmoothing: pv(params, "freqSmoothing", 30),
        temporalSmoothing: pv(params, "temporalSmoothing", 40),
    } },
  ]),
  automationTargets: {
    amountDb: { node: "nr", param: "amountDb", domain: "db", transform: "none" },
    sensitivity: { node: "nr", param: "sensitivity", domain: "linear", transform: "none" },
    freqSmoothing: { node: "nr", param: "freqSmoothing", domain: "linear", transform: "none" },
    temporalSmoothing: { node: "nr", param: "temporalSmoothing", domain: "linear", transform: "none" },
  },
  latencySamples: (_p, sr) => 512, // N(1024)-HOP(512) @ 48k ≈ 10.7 ms (hop-gated STFT)
};

const SPEECH_FOCUS: AudioEffectDef = {
  id: "audio-speech-focus",
  kind: "speech-focus",
  name: "Speech Focus — Voice EQ",
  category: "cleanup",
  description:
    "Voice EQ / speech enhancement. Not source separation — does not isolate voice from arbitrary background. Improves dialog clarity through a multi-stage native biquad chain: (1) HPF removes sub-bass rumble scaled by Amount, (2) low-mid dip reduces muddiness scaled by Amount, (3) presence boost at 3 kHz enhances intelligibility scaled by Clarity, (4) controlled compressor (DynamicsCompressorNode) stabilizes the level scaled by Amount, (5) gentle high-frequency roll-off shaped by Background Suppression. Every control is mapped to a measurable DSP change.",
  implementation: "native-webaudio",
  status: "production",
  phase: 4,
  controls: [
    { key: "amount", label: "Amount", type: "range", default: 70, min: 0, max: 100, step: 1, unit: "%" },
    { key: "clarity", label: "Voice Clarity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    { key: "backgroundSuppression", label: "Background Suppression", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%" },
  ],
  buildChain: (params) => {
    const amount = pv<number>(params, "amount", 70) / 100;
    const clarity = pv<number>(params, "clarity", 50) / 100;
    const bg = pv<number>(params, "backgroundSuppression", 60) / 100;

    // Amount controls the overall processing strength:
    //   - HPF cutoff rises from 60 Hz (amount=0) to 140 Hz (amount=1)
    //   - Low-mid cut deepens from 0 dB (amount=0) to -5 dB at 250 Hz (amount=1)
    //   - Compressor threshold drops as amount rises (more leveling)
    //   - Compressor ratio rises as amount rises (more compression)
    // Clarity controls the 3 kHz presence boost: 0 dB (clarity=0) to +6 dB (clarity=1).
    // Background Suppression controls the LPF cutoff (gentle high-frequency
    // roll-off to reduce sibilance and bright noise): 18 kHz (bg=0) to 8 kHz (bg=1).
    const hpfFreq = 60 + amount * 80;
    const lowmidGainDb = -amount * 5;
    const presenceGainDb = clarity * 6;
    const lpfFreq = Math.max(3000, 18000 - bg * 10000);
    const compThresholdDb = -30 - amount * 20; // -30 dB (off) → -50 dB (strong)
    const compRatio = 1 + amount * 5;          // 1:1 (bypass) → 6:1 (heavy)
    const compMakeupDb = amount * 4;             // 0 dB → +4 dB

    return series([
      { id: "hpf", type: "biquad", params: { type: "highpass", frequency: hpfFreq, Q: 0.7 } },
      { id: "lowmid", type: "biquad", params: { type: "peaking", frequency: 250, gain: lowmidGainDb, Q: 0.8 } },
      { id: "presence", type: "biquad", params: { type: "peaking", frequency: 3000, gain: presenceGainDb, Q: 0.9 } },
      { id: "compressor", type: "dynamics-compressor", params: {
          threshold: compThresholdDb,
          knee: 6,
          ratio: compRatio,
          attack: 0.005,
          release: 0.1,
      } },
      { id: "makeup", type: "gain", params: { gain: dbToGain(compMakeupDb) } },
      { id: "lpf", type: "biquad", params: { type: "lowpass", frequency: lpfFreq, Q: 0.707 } },
    ]);
  },
};

// ═════════════════════════════════════════════════════════════════════════════
// SPATIAL (Phase 5)
// ═════════════════════════════════════════════════════════════════════════════

const STEREO_TOOLS: AudioEffectDef = {
  id: "audio-stereo-tools",
  kind: "stereo-tools",
  name: "Stereo Tools",
  category: "spatial",
  description:
    "Pan/balance, true M/S stereo width, swap, mono fold-down and per-channel phase invert — ALL expressed as native splitter/gain/merger graphs with explicit channel-index edges (mid = (L+R)/2 via inline edge gains; side scaled by Width; L′=M+S′, R′=M−S′ recombined into merger channels). Conditional topology: mono fold omits the side path entirely; swap crosses the merger routing. No custom node types required.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "pan", label: "Pan", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "widthPct", label: "Stereo Width", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
    { key: "swapChannels", label: "Swap L/R", type: "toggle", default: false },
    { key: "monoFold", label: "Mono", type: "toggle", default: false },
    { key: "invertPhaseL", label: "Invert Left Phase", type: "toggle", default: false },
    { key: "invertPhaseR", label: "Invert Right Phase", type: "toggle", default: false },
  ],
  buildChain: (params) => {
    const mono = pv<boolean>(params, "monoFold", false);
    const swap = pv<boolean>(params, "swapChannels", false);
    const width = pv<number>(params, "widthPct", 100) / 100;

    const nodes: AudioChainSpec["nodes"] = [
      { id: "split", type: "channel-splitter" },
      { id: "invL", type: "gain", params: { gain: pv<boolean>(params, "invertPhaseL", false) ? -1 : 1 } },
      { id: "invR", type: "gain", params: { gain: pv<boolean>(params, "invertPhaseR", false) ? -1 : 1 } },
      { id: "m1", type: "gain", params: { gain: 0.5 } },   // L × ½
      { id: "m2", type: "gain", params: { gain: 0.5 } },   // R × ½
      { id: "mid", type: "gain", params: { gain: 1 } },    // sums m1+m2 → Mid
    ];
    const edges: AudioChainSpec["edges"] = [
      { from: "split", to: "invL", fromChannel: 0 },
      { from: "split", to: "invR", fromChannel: 1 },
      { from: "invL", to: "m1" },
      { from: "invR", to: "m2" },
      { from: "m1", to: "mid" },
      { from: "m2", to: "mid" },
    ];

    let lSources: { id: string; gain?: number }[] = [];
    let rSources: { id: string; gain?: number }[] = [];

    if (mono) {
      // Mono fold-down: both channels receive Mid only.
      lSources = [{ id: "mid" }];
      rSources = [{ id: "mid" }];
    } else {
      // Side = (L−R)/2, scaled by width; negative copy for right recombine.
      nodes.push(
        { id: "s1", type: "gain", params: { gain: 0.5 } },   // L × ½
        { id: "s2", type: "gain", params: { gain: -0.5 } },  // R × −½
        { id: "side", type: "gain", params: { gain: 1 } },   // sums s1+s2 → Side
        { id: "sideW", type: "gain", params: { gain: width } },
        { id: "sideNeg", type: "gain", params: { gain: -1 } },
      );
      edges.push(
        { from: "invL", to: "s1" },
        { from: "invR", to: "s2" },
        { from: "s1", to: "side" },
        { from: "s2", to: "side" },
        { from: "side", to: "sideW" },
        { from: "sideW", to: "sideNeg" },
      );
      lSources = [{ id: "mid" }, { id: "sideW" }];
      rSources = [{ id: "mid" }, { id: "sideNeg" }];
    }

    // Final pan (StereoPanner handles balance law on the recombined stereo).
    nodes.push({ id: "panner", type: "stereo-panner", params: { pan: pv(params, "pan", 0) / 100 } });

    // Swap = cross which sources feed which merger channel.
    const mergeTargets: [typeof lSources, typeof rSources] = swap ? [rSources, lSources] : [lSources, rSources];
    nodes.push({ id: "outMerge", type: "channel-merger" });
    for (const s of mergeTargets[0]) edges.push({ from: s.id, to: "outMerge", toChannel: 0 });
    for (const s of mergeTargets[1]) edges.push({ from: s.id, to: "outMerge", toChannel: 1 });
    edges.push({ from: "outMerge", to: "panner" });

    return { nodes, edges, input: "split", output: "panner" };
  },
  automationTargets: {
    pan: { node: "panner", param: "pan", domain: "linear", transform: "pct" },
    // Gain-compensated M/S (contract §3.7): width scales the side path only.
    widthPct: { node: "sideW", param: "gain", domain: "linear", transform: "pct" },
  },
};

// ═════════════════════════════════════════════════════════════════════════════
// CREATIVE (Phase 5)
// ═════════════════════════════════════════════════════════════════════════════

const REVERB: AudioEffectDef = {
  id: "audio-reverb",
  kind: "reverb",
  name: "Reverb",
  category: "creative",
  description:
    "Convolution reverb: deterministic synthesized IR (room size preset, decay, damping — seeded PRNG so preview and export produce IDENTICAL tails) into ConvolverNode, mixed against an EXPLICITLY DECLARED dry branch. Tail seconds reported so exports pad render length past clip end. AUTOMATION NOTE (contract lock): roomSize/decay/damping define the impulse response and are STATIC (IR topology); wet/dry/pre-delay automate identically in preview and export.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "roomSize", label: "Room Size", type: "select", default: "room", options: [
      { label: "Small Room", value: "room" },
      { label: "Studio", value: "studio" },
      { label: "Chamber", value: "chamber" },
      { label: "Hall", value: "hall" },
      { label: "Cathedral", value: "cathedral" },
      { label: "Plate", value: "plate" },
    ] },
    { key: "decaySec", label: "Decay", type: "range", default: 1.8, min: 0.1, max: 8, step: 0.1, unit: "s" },
    { key: "preDelayMs", label: "Pre-delay", type: "range", default: 20, min: 0, max: 200, step: 1, unit: "ms", animatable: true },
    { key: "damping", label: "Damping", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%" },
    { key: "wetPct", label: "Wet", type: "range", default: 25, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dryPct", label: "Dry", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildChain: (params) => ({
    nodes: [
      { id: "input", type: "gain", params: { gain: 1 } },
      { id: "predelay", type: "delay", params: { delayTime: pv(params, "preDelayMs", 20) / 1000, maxDelayTime: 0.25 } },
      { id: "convolver", type: "convolver", params: {
          irRoomSize: pv<string>(params, "roomSize", "room"),
          irDecaySec: pv(params, "decaySec", 1.8),
          irDamping: pv(params, "damping", 40) / 100,
      } },
      { id: "wet", type: "gain", params: { gain: pv(params, "wetPct", 25) / 100 } },
      { id: "dry", type: "gain", params: { gain: pv(params, "dryPct", 100) / 100 } },
      { id: "sum", type: "gain", params: { gain: 1 } },
    ],
    edges: [
      { from: "input", to: "predelay" },
      { from: "predelay", to: "convolver" },
      { from: "convolver", to: "wet" },
      { from: "input", to: "dry" }, // explicit dry tap — no implicit runtime behavior
      { from: "wet", to: "sum" },
      { from: "dry", to: "sum" },
    ],
    input: "input",
    output: "sum",
  }),
  tailSeconds: (params) =>
    pv(params, "preDelayMs", 20) / 1000 + pv<number>(params, "decaySec", 1.8),
  // Convolver IR is topology-locked (contract: IR params are static); only
  // the gains and pre-delay automate.
  automationTargets: {
    preDelayMs: { node: "predelay", param: "delayTime", domain: "time", transform: "msSec" },
    wetPct: { node: "wet", param: "gain", domain: "linear", transform: "pct" },
    dryPct: { node: "dry", param: "gain", domain: "linear", transform: "pct" },
  },
};

const DELAY_ECHO: AudioEffectDef = {
  id: "audio-delay",
  kind: "delay",
  name: "Delay / Echo",
  category: "creative",
  description:
    "Feedback delay with band-limited loop and TRUE ping-pong expressed declaratively (audit fix #20 — DelayNode has no pingPong parameter): normal mode runs one delay line into a merger; ping-pong mode crosses feedback L→R→L through channel-indexed merger hops. Cycles are legal because each contains DelayNodes. Tail computed from feedback factor. AUTOMATION NOTE (contract lock): delay-time keyframes interpolate smoothly per DSP block — continuously changing the delay time produces pitch/Doppler modulation by design; accuracy is block, not sample.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "timeMs", label: "Delay Time", type: "range", default: 250, min: 10, max: 2000, step: 1, unit: "ms", animatable: true },
    { key: "feedbackPct", label: "Feedback", type: "range", default: 35, min: 0, max: 95, step: 1, unit: "%", animatable: true },
    { key: "pingPong", label: "Ping Pong", type: "toggle", default: false },
    { key: "lowCutHz", label: "Low Cut", type: "range", default: 200, min: 20, max: 2000, step: 10, unit: "Hz", animatable: true },
    { key: "highCutHz", label: "High Cut", type: "range", default: 8000, min: 1000, max: 16000, step: 100, unit: "Hz", animatable: true },
    { key: "wetPct", label: "Wet", type: "range", default: 20, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dryPct", label: "Dry", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  buildChain: (params) => {
    const tSec = pv<number>(params, "timeMs", 250) / 1000;
    const fb = pv<number>(params, "feedbackPct", 35) / 100;
    const loHz = pv<number>(params, "lowCutHz", 200);
    const hiHz = pv<number>(params, "highCutHz", 8000);

    const nodes: AudioChainSpec["nodes"] = [
      { id: "input", type: "gain", params: { gain: 1 } },
      { id: "dl", type: "delay", params: { delayTime: tSec, maxDelayTime: 2 } },
      { id: "lo", type: "biquad", params: { type: "highpass", frequency: loHz, Q: 0.7 } },
      { id: "hi", type: "biquad", params: { type: "lowpass", frequency: hiHz, Q: 0.7 } },
      { id: "fb", type: "gain", params: { gain: fb } },
      { id: "wet", type: "gain", params: { gain: pv(params, "wetPct", 20) / 100 } },
      { id: "dry", type: "gain", params: { gain: pv(params, "dryPct", 100) / 100 } },
      { id: "sum", type: "gain", params: { gain: 1 } },
      { id: "outMerge", type: "channel-merger" },
    ];

    const edges: AudioChainSpec["edges"] = [
      { from: "input", to: "dl" },
      { from: "dl", to: "lo" },
      { from: "lo", to: "hi" },
      { from: "hi", to: "fb" },
      { from: "wet", to: "sum" },
      { from: "input", to: "dry" },
      { from: "dry", to: "sum" },
    ];

    if (pv<boolean>(params, "pingPong", false)) {
      // Cross-feedback: filtered echo alternates L/R via merger channel hops.
      nodes.push(
        { id: "dr", type: "delay", params: { delayTime: tSec, maxDelayTime: 2 } },
        { id: "lo2", type: "biquad", params: { type: "highpass", frequency: loHz, Q: 0.7 } },
        { id: "hi2", type: "biquad", params: { type: "lowpass", frequency: hiHz, Q: 0.7 } },
        { id: "fb2", type: "gain", params: { gain: fb } },
      );
      edges.push(
        { from: "fb", to: "dr" },                     // L-line echo → right delay
        { from: "dr", to: "lo2" },                    // mirror filter chain
        { from: "lo2", to: "hi2" },
        { from: "hi2", to: "fb2" },
        { from: "fb2", to: "dl" },                    // R-line echo → left delay (the ping-pong)
        { from: "hi", to: "outMerge", toChannel: 0 }, // current L echo
        { from: "hi2", to: "outMerge", toChannel: 1 },// current R echo
      );
    } else {
      // Normal mode: single line feeds both channels equally.
      edges.push(
        { from: "fb", to: "dl" },
        { from: "hi", to: "outMerge", toChannel: 0 },
        { from: "hi", to: "outMerge", toChannel: 1 },
      );
    }
    // Merged echoes continue through the wet gain into the sum.
    edges.push({ from: "outMerge", to: "wet" });

    return { nodes, edges, input: "input", output: "sum" };
  },
  tailSeconds: (params) => {
    const fb = pv<number>(params, "feedbackPct", 35) / 100;
    if (fb >= 0.999) return 4; // runaway guard
    const tSec = pv<number>(params, "timeMs", 250) / 1000;
    // Repeats fall below −60 dB after ln(0.001)/ln(fb) iterations.
    const iters = Math.log(0.001) / Math.log(Math.max(fb, 1e-3));
    return Math.min(8, tSec * iters);
  },
  automationTargets: {
    timeMs: { node: "dl", param: "delayTime", domain: "time", transform: "msSec" },
    feedbackPct: { node: "fb", param: "gain", domain: "linear", transform: "pct" },
    wetPct: { node: "wet", param: "gain", domain: "linear", transform: "pct" },
    dryPct: { node: "dry", param: "gain", domain: "linear", transform: "pct" },
    lowCutHz: { node: "lo", param: "frequency", domain: "freq", transform: "none" },
    highCutHz: { node: "hi", param: "frequency", domain: "freq", transform: "none" },
  },
};

const CHORUS: AudioEffectDef = {
  id: "audio-chorus",
  kind: "chorus",
  name: "Chorus",
  category: "creative",
  description:
    "Dual LFO-modulated delay lines (~25 ms base) with per-channel Spread offsetting the right line's base time and an independent phase-offset LFO. Mix is an EXPLICIT wet/dry pair (audit fixes #21/#22). All controls feed the graph.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "rateHz", label: "Rate", type: "range", default: 1.5, min: 0.05, max: 8, step: 0.05, unit: "Hz", animatable: true },
    { key: "depthPct", label: "Depth", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%" },
    { key: "spreadMs", label: "Stereo Spread", type: "range", default: 8, min: 0, max: 30, step: 0.5, unit: "ms" },
    { key: "mixPct", label: "Mix", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "waveform", label: "Waveform", type: "select", default: "sine", options: [
      { label: "Sine", value: "sine" },
      { label: "Triangle", value: "triangle" },
    ] },
  ],
  automationTargets: {
    rateHz: [
      { node: "lfoL", param: "frequency", domain: "freq", transform: "none" },
      { node: "lfoR", param: "frequency", domain: "freq", transform: "none" },
    ],
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" },
    ],
  },
  buildChain: (params) => {
    const rate = pv<number>(params, "rateHz", 1.5);
    const wave = pv<string>(params, "waveform", "sine");
    const depthMod = (pv<number>(params, "depthPct", 30) / 100) * 0.005; // ±5 ms max swing
    const baseL = 0.025;
    const baseR = 0.025 + pv<number>(params, "spreadMs", 8) / 1000;
    const mix = pv<number>(params, "mixPct", 40) / 100;

    return {
      nodes: [
        { id: "input", type: "gain", params: { gain: 1 } },
        { id: "dl", type: "delay", params: { delayTime: baseL, maxDelayTime: 0.1 } },
        { id: "dr", type: "delay", params: { delayTime: baseR, maxDelayTime: 0.1 } },
        { id: "lfoL", type: "oscillator", params: { type: wave, frequency: rate } },
        { id: "lfoR", type: "oscillator", params: { type: wave, frequency: rate, phaseDeg: 90 } },
        { id: "depthL", type: "gain", params: { gain: depthMod } },
        { id: "depthR", type: "gain", params: { gain: depthMod } },
        { id: "mergeWet", type: "channel-merger" },
        { id: "wet", type: "gain", params: { gain: mix } },
        { id: "dry", type: "gain", params: { gain: 1 } },
        { id: "sum", type: "gain", params: { gain: 1 } },
      ],
      edges: [
        { from: "input", to: "dl" },
        { from: "input", to: "dr" },
        { from: "lfoL", to: "depthL" },
        { from: "lfoR", to: "depthR" },
        { from: "depthL", to: "dl", toParam: "delayTime" },
        { from: "depthR", to: "dr", toParam: "delayTime" },
        { from: "dl", to: "mergeWet", toChannel: 0 },
        { from: "dr", to: "mergeWet", toChannel: 1 },
        { from: "mergeWet", to: "wet" },
        { from: "wet", to: "sum" },
        { from: "input", to: "dry" },
        { from: "dry", to: "sum" },
      ],
      input: "input",
      output: "sum",
    };
  },
};

const FLANGER: AudioEffectDef = {
  id: "audio-flanger",
  kind: "flanger",
  name: "Flanger",
  category: "creative",
  description:
    "Short modulated delay (~5 ms) with strong feedback producing comb-filter jet sweeps. L/R Phase Offset is REALIZED as a delayed oscillator start (phase-shifted second LFO); feedback loop contains DelayNodes (cycle-legal); Mix drives explicit wet/dry gains.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "rateHz", label: "Rate", type: "range", default: 0.5, min: 0.05, max: 5, step: 0.05, unit: "Hz", animatable: true },
    { key: "depthPct", label: "Depth", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    { key: "feedbackPct", label: "Feedback", type: "range", default: 45, min: 0, max: 90, step: 1, unit: "%", animatable: true },
    { key: "phaseDeg", label: "L/R Phase Offset", type: "range", default: 90, min: 0, max: 180, step: 5 },
    { key: "mixPct", label: "Mix", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "waveform", label: "Waveform", type: "select", default: "sine", options: [
      { label: "Sine", value: "sine" },
      { label: "Triangle", value: "triangle" },
    ] },
  ],
  automationTargets: {
    rateHz: [
      { node: "lfoL", param: "frequency", domain: "freq", transform: "none" },
      { node: "lfoR", param: "frequency", domain: "freq", transform: "none" },
    ],
    feedbackPct: [
      { node: "fbL", param: "gain", domain: "linear", transform: "pct" },
      { node: "fbR", param: "gain", domain: "linear", transform: "pct" },
    ],
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" },
    ],
  },
  buildChain: (params) => {
    const rate = pv<number>(params, "rateHz", 0.5);
    const wave = pv<string>(params, "waveform", "sine");
    const depthMod = (pv<number>(params, "depthPct", 50) / 100) * 0.002; // ±2 ms swing
    const mix = pv<number>(params, "mixPct", 50) / 100;

    return {
      nodes: [
        { id: "input", type: "gain", params: { gain: 1 } },
        { id: "dl", type: "delay", params: { delayTime: 0.005, maxDelayTime: 0.02 } },
        { id: "dr", type: "delay", params: { delayTime: 0.005, maxDelayTime: 0.02 } },
        { id: "lfoL", type: "oscillator", params: { type: wave, frequency: rate } },
        { id: "lfoR", type: "oscillator", params: { type: wave, frequency: rate, phaseDeg: pv(params, "phaseDeg", 90) } },
        { id: "depthL", type: "gain", params: { gain: depthMod } },
        { id: "depthR", type: "gain", params: { gain: depthMod } },
        { id: "fbL", type: "gain", params: { gain: pv<number>(params, "feedbackPct", 45) / 100 } },
        { id: "fbR", type: "gain", params: { gain: pv<number>(params, "feedbackPct", 45) / 100 } },
        { id: "mergeWet", type: "channel-merger" },
        { id: "wet", type: "gain", params: { gain: mix } },
        { id: "dry", type: "gain", params: { gain: 1 } },
        { id: "sum", type: "gain", params: { gain: 1 } },
      ],
      edges: [
        { from: "input", to: "dl" },
        { from: "input", to: "dr" },
        { from: "lfoL", to: "depthL" },
        { from: "lfoR", to: "depthR" },
        { from: "depthL", to: "dl", toParam: "delayTime" },
        { from: "depthR", to: "dr", toParam: "delayTime" },
        { from: "dl", to: "fbL" },
        { from: "dr", to: "fbR" },
        { from: "fbL", to: "dl" },   // cycles contain DelayNodes — legal
        { from: "fbR", to: "dr" },
        { from: "dl", to: "mergeWet", toChannel: 0 },
        { from: "dr", to: "mergeWet", toChannel: 1 },
        { from: "mergeWet", to: "wet" },
        { from: "wet", to: "sum" },
        { from: "input", to: "dry" },
        { from: "dry", to: "sum" },
      ],
      input: "input",
      output: "sum",
    };
  },
};

const PHASER: AudioEffectDef = {
  id: "audio-phaser",
  kind: "phaser",
  name: "Phaser",
  category: "creative",
  description:
    "Cascaded all-pass stages whose CENTER FREQUENCIES are swept by ONE shared LFO through →AudioParam modulation edges (audit fixes #23: the previously phantom 'input' node exists; Rate/Depth/Feedback now drive the graph). Feedback loop includes a 1 ms delay element making the cycle Web-Audio-legal. Stage frequencies spread logarithmically around Center.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "stages", label: "Stages", type: "select", default: "4", options: [
      { label: "2", value: "2" },
      { label: "4", value: "4" },
      { label: "6", value: "6" },
      { label: "8", value: "8" },
    ] },
    { key: "rateHz", label: "Rate", type: "range", default: 0.8, min: 0.05, max: 6, step: 0.05, unit: "Hz", animatable: true },
    { key: "depthPct", label: "Depth", type: "range", default: 60, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "centerHz", label: "Center Frequency", type: "range", default: 800, min: 100, max: 4000, step: 10, unit: "Hz" },
    { key: "spread", label: "Spread", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%" },
    { key: "feedbackPct", label: "Feedback", type: "range", default: 30, min: 0, max: 80, step: 1, unit: "%", animatable: true },
    { key: "mixPct", label: "Mix", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  automationTargets: {
    rateHz: { node: "lfo", param: "frequency", domain: "freq", transform: "none" },
    depthPct: { node: "depth", param: "gain", domain: "linear", transform: "pct" },
    feedbackPct: { node: "fb", param: "gain", domain: "linear", transform: "pct" },
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" },
    ],
  },
  buildChain: (params) => {
    const count = Number(pv<string>(params, "stages", "4"));
    const center = pv<number>(params, "centerHz", 800);
    const spreadFactor = pv<number>(params, "spread", 50) / 50; // octaves half-span
    const mix = pv<number>(params, "mixPct", 50) / 100;

    const nodes: AudioChainSpec["nodes"] = [
      { id: "input", type: "gain", params: { gain: 1 } },
      { id: "lfo", type: "oscillator", params: { type: "sine", frequency: pv<number>(params, "rateHz", 0.8) } },
      // Raw ±1 LFO; per-stage edge gains scale to each band's center (Hz).
      { id: "depth", type: "gain", params: { gain: pv<number>(params, "depthPct", 60) / 100 } },
    ];
    const edges: AudioChainSpec["edges"] = [
      { from: "lfo", to: "depth" },
    ];

    const stageIds: string[] = [];
    for (let i = 1; i <= count; i++) {
      const id = `ap${i}`;
      stageIds.push(id);
      const pos = count > 1 ? (i - 1) / (count - 1) - 0.5 : 0;
      const f = Math.max(40, center * Math.pow(2, pos * spreadFactor));
      nodes.push({ id, type: "biquad", params: { type: "allpass", frequency: f, Q: 1 } });
      // One LFO sweeps every stage around its own center (modulation edge).
      // Cap the swing so the swept frequency stays >= 20 Hz (a full ±0.9×f
      // swing at low centers would drive stages sub-audible / inverted).
      const modGain = Math.min(f * 0.9, Math.max(0, f - 20));
      edges.push({ from: "depth", to: id, toParam: "frequency", gain: modGain });
    }

    // Chain stages; feedback from last → first through a 1 ms cycle-breaker.
    nodes.push({ id: "loopDelay", type: "delay", params: { delayTime: 0.001, maxDelayTime: 0.002 } });
    edges.push({ from: "input", to: stageIds[0] });
    for (let i = 1; i < stageIds.length; i++) edges.push({ from: stageIds[i - 1], to: stageIds[i] });
    edges.push(
      { from: stageIds[stageIds.length - 1], to: "loopDelay" },
      { from: "loopDelay", to: "fb" },
    );
    nodes.push({ id: "fb", type: "gain", params: { gain: pv<number>(params, "feedbackPct", 30) / 100 } });
    edges.push({ from: "fb", to: stageIds[0] });

    nodes.push(
      { id: "wet", type: "gain", params: { gain: mix } },
      { id: "dry", type: "gain", params: { gain: 1 } },
      { id: "sum", type: "gain", params: { gain: 1 } },
    );
    edges.push(
      { from: stageIds[stageIds.length - 1], to: "wet" },
      { from: "wet", to: "sum" },
      { from: "input", to: "dry" },
      { from: "dry", to: "sum" },
    );

    return { nodes, edges, input: "input", output: "sum" };
  },
};

// Band table — donor filters.rs GEQ30_FREQS (third-octave).
const GEQ30_FREQS = [
  25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800,
  1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500,
  16000, 20000,
];
const GEQ30_LABELS = [
  "25 Hz", "31.5 Hz", "40 Hz", "50 Hz", "63 Hz", "80 Hz", "100 Hz", "125 Hz",
  "160 Hz", "200 Hz", "250 Hz", "315 Hz", "400 Hz", "500 Hz", "630 Hz",
  "800 Hz", "1 kHz", "1.25 kHz", "1.6 kHz", "2 kHz", "2.5 kHz", "3.15 kHz",
  "4 kHz", "5 kHz", "6.3 kHz", "8 kHz", "10 kHz", "12.5 kHz", "16 kHz",
  "20 kHz",
];

const GRAPHIC_EQ: AudioEffectDef = {
  id: "audio-graphic-eq",
  kind: "graphic-eq",
  name: "Graphic EQ",
  category: "eq",
  description:
    "Constant-Q 30-band (third-octave) graphic equaliser + master gain — the donor's GEQ30 band centres and Q (sqrt(2^(1/3))/(2^(1/3)-1)) exactly. The cascade is one peaking biquad per band per channel; every band gain and the master gain are animatable. (The donor's 10/20-band variants share this panel with the extra bands fixed at 0 dB — the Rust rack clamps band_count identically.)",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  // Panel keys b1..b30 == the Rust rack's param keys b1..b30 (read by index
  // for the selected band count; band_count here is 30, the donor's max).
  controls: [
    ...GEQ30_FREQS.map((f, i) => ({
      key: `b${i + 1}`,
      label: GEQ30_LABELS[i],
      type: "range" as const,
      default: 0,
      min: -24,
      max: 24,
      step: 0.5,
      unit: "dB",
      animatable: true,
    })),
    { key: "masterGainDb", label: "Master Gain", type: "range", default: 0, min: -24, max: 24, step: 0.5, unit: "dB", animatable: true },
  ],
  automationTargets: (() => {
    const t: Record<string, AutomationBinding | AutomationBinding[]> = {};
    for (let i = 0; i < 30; i++) {
      t[`b${i + 1}`] = { node: `band${i + 1}`, param: "gain", domain: "db", transform: "none" };
    }
    t.masterGainDb = { node: "master", param: "gain", domain: "db", transform: "db" };
    return t;
  })(),
  buildChain: (params) => {
    // Donor Q for the third-octave variant: q_for_octaves(1/3).
    const p = Math.pow(2, 1.0 / 3.0);
    const q = Math.sqrt(p) / (p - 1);

    const nodes: AudioChainSpec["nodes"] = [
      { id: "input", type: "gain", params: { gain: 1 } },
    ];
    const edges: AudioChainSpec["edges"] = [];
    let prev = "input";
    for (let i = 0; i < GEQ30_FREQS.length; i++) {
      const id = `band${i + 1}`;
      nodes.push({
        id,
        type: "biquad",
        params: { type: "peaking", frequency: GEQ30_FREQS[i], Q: q, gain: pv<number>(params, `b${i + 1}`, 0) },
      });
      edges.push({ from: prev, to: id });
      prev = id;
    }
    nodes.push({ id: "master", type: "gain", params: { gain: dbToGain(pv<number>(params, "masterGainDb", 0)) } });
    edges.push({ from: prev, to: "master" });
    return { nodes, edges, input: "input", output: "master" };
  },
};

const MULTITAP_DELAY: AudioEffectDef = {
  id: "audio-multitap-delay",
  kind: "multitap-delay",
  name: "Multitap Delay",
  category: "creative",
  description:
    "Four independent feedback delay taps mixed into one wet signal (donor MultitapDelay): per-tap delay time (1–4000 ms), feedback (0–95%) and level (−96–0 dB), crossfaded by Mix. Tail is the longest tap's −60 dB decay. Taps run in parallel per channel; automation is block-rate.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "delay1Ms", label: "Delay 1", type: "range", default: 250, min: 1, max: 4000, step: 1, unit: "ms", animatable: true },
    { key: "feedback1", label: "Feedback 1", type: "range", default: 0, min: 0, max: 95, step: 1, unit: "%", animatable: true },
    { key: "level1Db", label: "Level 1", type: "range", default: -6, min: -96, max: 0, step: 1, unit: "dB" },
    { key: "delay2Ms", label: "Delay 2", type: "range", default: 500, min: 1, max: 4000, step: 1, unit: "ms", animatable: true, advanced: true },
    { key: "feedback2", label: "Feedback 2", type: "range", default: 0, min: 0, max: 95, step: 1, unit: "%", animatable: true, advanced: true },
    { key: "level2Db", label: "Level 2", type: "range", default: -9, min: -96, max: 0, step: 1, unit: "dB", advanced: true },
    { key: "delay3Ms", label: "Delay 3", type: "range", default: 750, min: 1, max: 4000, step: 1, unit: "ms", animatable: true, advanced: true },
    { key: "feedback3", label: "Feedback 3", type: "range", default: 0, min: 0, max: 95, step: 1, unit: "%", animatable: true, advanced: true },
    { key: "level3Db", label: "Level 3", type: "range", default: -12, min: -96, max: 0, step: 1, unit: "dB", advanced: true },
    { key: "delay4Ms", label: "Delay 4", type: "range", default: 1000, min: 1, max: 4000, step: 1, unit: "ms", animatable: true, advanced: true },
    { key: "feedback4", label: "Feedback 4", type: "range", default: 0, min: 0, max: 95, step: 1, unit: "%", animatable: true, advanced: true },
    { key: "level4Db", label: "Level 4", type: "range", default: -15, min: -96, max: 0, step: 1, unit: "dB", advanced: true },
    { key: "mixPct", label: "Mix", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  tailSeconds: (params) => {
    // Longest tap's −60 dB decay (mirrors the Rust stage: 4 s runaway cap,
    // ≥0.999 feedback treated as saturated → 4 s).
    let tail = 0;
    for (let k = 1; k <= 4; k++) {
      const fb = pv<number>(params, `feedback${k}`, 0) / 100;
      const t = pv<number>(params, `delay${k}Ms`, 250 * k) / 1000;
      if (fb >= 0.999) return 4;
      tail = Math.max(tail, fb > 1e-3 ? t * Math.log(0.001) / Math.log(fb) : t);
    }
    return Math.min(8, tail);
  },
  buildChain: (params) => {
    // Declarative donor topology: input → 4 parallel (delay → level) taps
    // summed wet, crossfaded against dry by Mix. Each tap's feedback loop
    // contains a DelayNode (cycle-legal).
    const mix = pv<number>(params, "mixPct", 50) / 100;
    const nodes: AudioChainSpec["nodes"] = [
      { id: "input", type: "gain", params: { gain: 1 } },
      { id: "wet", type: "gain", params: { gain: mix } },
      { id: "dry", type: "gain", params: { gain: 1 - mix } },
      { id: "sum", type: "gain", params: { gain: 1 } },
    ];
    const edges: AudioChainSpec["edges"] = [
      { from: "wet", to: "sum" },
      { from: "input", to: "dry" },
      { from: "dry", to: "sum" },
    ];
    for (let k = 1; k <= 4; k++) {
      const tSec = pv<number>(params, `delay${k}Ms`, 250 * k) / 1000;
      const level = pv<number>(params, `level${k}Db`, -6 - 3 * (k - 1));
      nodes.push(
        { id: `dl${k}`, type: "delay", params: { delayTime: Math.max(0, tSec), maxDelayTime: 4.1 } },
        { id: `fb${k}`, type: "gain", params: { gain: pv<number>(params, `feedback${k}`, 0) / 100 } },
        { id: `lv${k}`, type: "gain", params: { gain: level <= -96 ? 0 : dbToGain(level) } },
      );
      edges.push(
        { from: "input", to: `dl${k}` },
        { from: `dl${k}`, to: `fb${k}` },
        { from: `fb${k}`, to: `dl${k}` },          // cycle contains a DelayNode
        { from: `dl${k}`, to: `lv${k}` },
        { from: `lv${k}`, to: "wet" },
      );
    }
    return { nodes, edges, input: "input", output: "sum" };
  },
  automationTargets: {
    delay1Ms: { node: "dl1", param: "delayTime", domain: "time", transform: "msSec" },
    feedback1: { node: "fb1", param: "gain", domain: "linear", transform: "pct" },
    delay2Ms: { node: "dl2", param: "delayTime", domain: "time", transform: "msSec" },
    feedback2: { node: "fb2", param: "gain", domain: "linear", transform: "pct" },
    delay3Ms: { node: "dl3", param: "delayTime", domain: "time", transform: "msSec" },
    feedback3: { node: "fb3", param: "gain", domain: "linear", transform: "pct" },
    delay4Ms: { node: "dl4", param: "delayTime", domain: "time", transform: "msSec" },
    feedback4: { node: "fb4", param: "gain", domain: "linear", transform: "pct" },
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" },
    ],
  },
};

const ANALOG_DELAY: AudioEffectDef = {
  id: "audio-analog-delay",
  kind: "analog-delay",
  name: "Analog Delay",
  category: "creative",
  description:
    "Tape-style delay with saturation in the loop (donor AnalogDelay): Mode sets the loop low-pass (Tape 6.5 kHz / Tape-Tube 5 kHz / Analog 3.2 kHz) and saturation curve; Trash drives the loop, Spread offsets the right channel's delay time ±25%; explicit Dry/Wet out gains. Loop feedback may exceed 100% (donor allows 0–200%) — the saturating loop keeps it finite.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "mode", label: "Mode", type: "select", default: "tape", options: [
      { label: "Tape", value: "tape" },
      { label: "Tape-Tube", value: "tape-tube" },
      { label: "Analog", value: "analog" },
    ] },
    { key: "delayMs", label: "Delay", type: "range", default: 250, min: 5, max: 8000, step: 1, unit: "ms", animatable: true },
    { key: "feedbackPct", label: "Feedback", type: "range", default: 40, min: 0, max: 200, step: 1, unit: "%", animatable: true },
    { key: "trashPct", label: "Trash", type: "range", default: 0, min: 0, max: 200, step: 1, unit: "%" },
    { key: "spreadPct", label: "Spread", type: "range", default: 0, min: 0, max: 200, step: 1, unit: "%" },
    { key: "wetPct", label: "Wet Out", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dryPct", label: "Dry Out", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  tailSeconds: (params) => {
    const fb = pv<number>(params, "feedbackPct", 40) / 100;
    const t = pv<number>(params, "delayMs", 250) / 1000;
    if (fb >= 1.999) return 8;
    return Math.max(t, Math.min(8, (t * Math.log(0.001)) / Math.log(Math.max(fb, 1e-3))));
  },
  buildChain: (params) => {
    // Loop low-pass per mode (donor cutoffs), then cross-feedback L→R→L so
    // the stereo image alternates like the donor's per-channel lines with
    // spread-offset read times. Saturation: the tape-tube mode uses the
    // node factory's asymmetric 'tube' curve, analog the neutral tanh.
    const mode = pv<string>(params, "mode", "tape");
    const cutoff = mode === "tape-tube" ? 5000 : mode === "analog" ? 3200 : 6500;
    const curve = mode === "tape-tube" ? "tube" : "soft-clip";
    const tSec = Math.min(8, pv<number>(params, "delayMs", 250) / 1000);
    const fb = pv<number>(params, "feedbackPct", 40) / 100;
    const drive = 1 + 4 * (pv<number>(params, "trashPct", 0) / 100);
    const spread = pv<number>(params, "spreadPct", 0) / 100;
    // Donor side offsets: L −25%, R +25% scaled by spread.
    const dl = Math.max(0, tSec * (1 - 0.25 * spread));
    const dr = Math.max(0, tSec * (1 + 0.25 * spread));

    return {
      nodes: [
        { id: "input", type: "gain", params: { gain: 1 } },
        { id: "dlL", type: "delay", params: { delayTime: dl, maxDelayTime: 12 } },
        { id: "dlR", type: "delay", params: { delayTime: dr, maxDelayTime: 12 } },
        { id: "lpL", type: "biquad", params: { type: "lowpass", frequency: cutoff, Q: 0.7 } },
        { id: "lpR", type: "biquad", params: { type: "lowpass", frequency: cutoff, Q: 0.7 } },
        { id: "satL", type: "waveshaper", params: { curve, drive: Math.min(1, (drive - 1) / 9) } },
        { id: "satR", type: "waveshaper", params: { curve, drive: Math.min(1, (drive - 1) / 9) } },
        { id: "fbL", type: "gain", params: { gain: fb } },
        { id: "fbR", type: "gain", params: { gain: fb } },
        { id: "wet", type: "gain", params: { gain: pv<number>(params, "wetPct", 40) / 100 } },
        { id: "dry", type: "gain", params: { gain: pv<number>(params, "dryPct", 100) / 100 } },
        { id: "sum", type: "gain", params: { gain: 1 } },
      ],
      edges: [
        { from: "input", to: "dlL" },
        { from: "input", to: "dlR" },
        { from: "dlL", to: "lpL" },
        { from: "dlR", to: "lpR" },
        { from: "lpL", to: "satL" },
        { from: "lpR", to: "satR" },
        { from: "satL", to: "fbL" },
        { from: "satR", to: "fbR" },
        { from: "fbL", to: "dlR" },                // L echo feeds the R line (ping-pong)
        { from: "fbR", to: "dlL" },                // R echo feeds the L line
        { from: "dlL", to: "wet" },
        { from: "dlR", to: "wet" },
        { from: "input", to: "dry" },
        { from: "wet", to: "sum" },
        { from: "dry", to: "sum" },
      ],
      input: "input",
      output: "sum",
    };
  },
  automationTargets: {
    delayMs: [
      { node: "dlL", param: "delayTime", domain: "time", transform: "msSec" },
      { node: "dlR", param: "delayTime", domain: "time", transform: "msSec" },
    ],
    feedbackPct: [
      { node: "fbL", param: "gain", domain: "linear", transform: "pct" },
      { node: "fbR", param: "gain", domain: "linear", transform: "pct" },
    ],
    wetPct: { node: "wet", param: "gain", domain: "linear", transform: "pct" },
    dryPct: { node: "dry", param: "gain", domain: "linear", transform: "pct" },
  },
};

const TUBE_COMPRESSOR: AudioEffectDef = {
  id: "audio-tube-compressor",
  kind: "tube-compressor",
  name: "Tube Compressor",
  category: "dynamics",
  description:
    "Tube-modeled compressor (donor TubeCompressor): RMS detector (5 ms averaging), fixed 10 dB quadratic soft knee, program-dependent release (slow envelope speeds the release up to 2×), stereo-linked tanh saturation (tanh(0.5x)/0.5) and output gain. NOT a DynamicsCompressorNode — the tube curve is native WebAudio inexpressible in preview, so preview renders the SAME transfer through a WaveShaper onto the gain-reduced signal.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "thresholdDb", label: "Threshold", type: "range", default: -20, min: -60, max: 0, step: 0.1, unit: "dB", animatable: true },
    { key: "ratio", label: "Ratio", type: "range", default: 4, min: 1, max: 30, step: 0.1, unit: ":1", animatable: true },
    { key: "attackMs", label: "Attack", type: "range", default: 10, min: 0.1, max: 500, step: 0.1, unit: "ms", animatable: true },
    { key: "releaseMs", label: "Release", type: "range", default: 100, min: 1, max: 5000, step: 1, unit: "ms", animatable: true },
    { key: "outputDb", label: "Output Gain", type: "range", default: 0, min: -30, max: 30, step: 0.1, unit: "dB", animatable: true },
  ],
  buildChain: (params) => {
    // Preview topology: the donor's RMS detector, soft knee, program-
    // dependent release AND tanh tube saturation all live in the worklet
    // (same algorithm as the Rust stage); output gain is a native gain node.
    return series([
      { id: "tube", type: "worklet", params: {
          processor: "tube-compressor-processor",
          thresholdDb: pv<number>(params, "thresholdDb", -20),
          ratio: pv<number>(params, "ratio", 4),
          attackMs: pv<number>(params, "attackMs", 10),
          releaseMs: pv<number>(params, "releaseMs", 100),
      } },
      { id: "out", type: "gain", params: { gain: dbToGain(pv<number>(params, "outputDb", 0)) } },
    ]);
  },
  automationTargets: {
    thresholdDb: { node: "tube", param: "thresholdDb", domain: "linear", transform: "none" },
    ratio: { node: "tube", param: "ratio", domain: "linear", transform: "none" },
    attackMs: { node: "tube", param: "attackMs", domain: "linear", transform: "none" },
    releaseMs: { node: "tube", param: "releaseMs", domain: "linear", transform: "none" },
    outputDb: { node: "out", param: "gain", domain: "db", transform: "db" },
  },
};

const CHANNEL_MIXER: AudioEffectDef = {
  id: "audio-channel-mixer",
  kind: "channel-mixer",
  name: "Channel Mixer",
  category: "spatial",
  description:
    "2×2 channel matrix with per-channel polarity (donor ChannelMixer): each output channel is an arbitrary mix of both inputs (−100…+100%) with an optional phase invert. Expressed as an explicit splitter → four gains → merger graph; inversion is a −1 gain on the channel bus.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "leftFromLeftPct", label: "Left ← Left", type: "range", default: 100, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "leftFromRightPct", label: "Left ← Right", type: "range", default: 0, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "rightFromLeftPct", label: "Right ← Left", type: "range", default: 0, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "rightFromRightPct", label: "Right ← Right", type: "range", default: 100, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "invertLeft", label: "Invert Left", type: "toggle", default: false },
    { key: "invertRight", label: "Invert Right", type: "toggle", default: false },
  ],
  buildChain: (params) => {
    const il = pv<boolean>(params, "invertLeft", false) ? -1 : 1;
    const ir = pv<boolean>(params, "invertRight", false) ? -1 : 1;
    return {
      nodes: [
        { id: "split", type: "channel-splitter" },
        { id: "invL", type: "gain", params: { gain: il } },
        { id: "invR", type: "gain", params: { gain: ir } },
        { id: "ll", type: "gain", params: { gain: (il * pv<number>(params, "leftFromLeftPct", 100)) / 100 } },
        { id: "lr", type: "gain", params: { gain: (il * pv<number>(params, "leftFromRightPct", 0)) / 100 } },
        { id: "rl", type: "gain", params: { gain: (ir * pv<number>(params, "rightFromLeftPct", 0)) / 100 } },
        { id: "rr", type: "gain", params: { gain: (ir * pv<number>(params, "rightFromRightPct", 100)) / 100 } },
        { id: "merge", type: "channel-merger" },
      ],
      edges: [
        { from: "split", to: "invL", fromChannel: 0 },
        { from: "split", to: "invR", fromChannel: 1 },
        { from: "invL", to: "ll" },
        { from: "invR", to: "lr" },
        { from: "invL", to: "rl" },
        { from: "invR", to: "rr" },
        { from: "ll", to: "merge", toChannel: 0 },
        { from: "lr", to: "merge", toChannel: 0 },
        { from: "rl", to: "merge", toChannel: 1 },
        { from: "rr", to: "merge", toChannel: 1 },
      ],
      input: "split",
      output: "merge",
    };
  },
  automationTargets: {
    leftFromLeftPct: { node: "ll", param: "gain", domain: "linear", transform: "pct" },
    leftFromRightPct: { node: "lr", param: "gain", domain: "linear", transform: "pct" },
    rightFromLeftPct: { node: "rl", param: "gain", domain: "linear", transform: "pct" },
    rightFromRightPct: { node: "rr", param: "gain", domain: "linear", transform: "pct" },
  },
};

const SATURATION: AudioEffectDef = {
  id: "audio-saturation",
  // Kind deliberately namespaced with the "audio-" prefix: the plain
  // "saturation" kind belongs to the VIDEO Saturation effect, and the old
  // collision made the audio pipeline compile a waveshaper for video clips
  // that only wanted the color effect (doubling/echoing audio). Old projects
  // carrying the audio effect are migrated on load (engine-core
  // migrateAudioSaturationKinds).
  kind: "audio-saturation",
  name: "Distortion / Saturation",
  category: "creative",
  description:
    "WaveShaperNode nonlinear waveshaping (curve names expanded to Float32Array curves by the node factory — soft/tube/tape/overdrive/hard/foldback/bit-crush), 4× oversampled, tone low-pass, and an EXPLICIT parallel dry branch driven by Mix (audit fix #24).",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "mode", label: "Mode", type: "select", default: "soft-clip", options: [
      { label: "Soft Clip", value: "soft-clip" },
      { label: "Tube", value: "tube" },
      { label: "Tape", value: "tape" },
      { label: "Overdrive", value: "overdrive" },
      { label: "Hard Clip", value: "hard-clip" },
      { label: "Foldback", value: "foldback" },
      { label: "Bit Crush", value: "bit-crush" },
    ] },
    { key: "drive", label: "Drive", type: "range", default: 20, min: 0, max: 100, step: 1, unit: "%" },
    { key: "toneHz", label: "Tone", type: "range", default: 12000, min: 1000, max: 18000, step: 100, unit: "Hz", animatable: true },
    { key: "bias", label: "Bias", type: "range", default: 0, min: -50, max: 50, step: 1 },
    { key: "mixPct", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "outputGainDb", label: "Output", type: "range", default: 0, min: -24, max: 6, step: 0.1, unit: "dB", animatable: true },
  ],
  buildChain: (params) => {
    const mix = pv<number>(params, "mixPct", 100) / 100;
    return {
      nodes: [
        { id: "input", type: "gain", params: { gain: 1 } },
        { id: "shaper", type: "waveshaper", params: {
            curve: pv<string>(params, "mode", "soft-clip"),
            drive: pv(params, "drive", 20) / 100,
            bias: pv(params, "bias", 0) / 100,
        } },
        { id: "tone", type: "biquad", params: { type: "lowpass", frequency: pv(params, "toneHz", 12000), Q: 0.7 } },
        { id: "wet", type: "gain", params: { gain: mix } },
        { id: "dry", type: "gain", params: { gain: 1 - mix } },
        { id: "out", type: "gain", params: { gain: dbToGain(pv(params, "outputGainDb", 0)) } },
      ],
      edges: [
        { from: "input", to: "shaper" },
        { from: "shaper", to: "tone" },
        { from: "tone", to: "wet" },
        { from: "input", to: "dry" },
        { from: "wet", to: "out" },
        { from: "dry", to: "out" },
      ],
      input: "input",
      output: "out",
    };
  },
  automationTargets: {
    // WaveShaper curve/drive are topology (rebuild) params — static.
    toneHz: { node: "tone", param: "frequency", domain: "freq", transform: "none" },
    mixPct: [
      { node: "wet", param: "gain", domain: "linear", transform: "pct" },
      { node: "dry", param: "gain", domain: "linear", transform: "invPct" },
    ],
    outputGainDb: { node: "out", param: "gain", domain: "db", transform: "db" },
  },
};

// ═════════════════════════════════════════════════════════════════════════════
// TIME & PITCH (Phase 6)
// ═════════════════════════════════════════════════════════════════════════════

const PITCH_SHIFT: AudioEffectDef = {
  id: "audio-pitch-shift",
  kind: "pitch-shift",
  name: "Pitch Shift",
  category: "time-pitch",
  description:
    "Real phase-vocoder pitch shift (AudioWorklet): STFT with per-bin phase unwrapping (Laroche/Dolson) resynthesizes the signal at a new pitch WITHOUT changing duration. Semitones + Cents combine into the shift ratio. NOTE: Preserve Formants and Quality are NOT honored — the worklet is fixed-config (1024 FFT, 256 hop, no formant preservation). These controls are accepted in the def so existing presets/UI don't break, but they are unavailable. A follow-up work item is required to wire Quality to varying FFT size and Preserve Formants to spectral-envelope-preserving pitch shift.",
  implementation: "worklet",
  status: "production",
  phase: 6,
  controls: [
    { key: "semitones", label: "Semitones", type: "range", default: 0, min: -24, max: 24, step: 1, unit: "st", animatable: true },
    { key: "cents", label: "Cents", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "preserveFormants", label: "Preserve Formants (unavailable — see description)", type: "toggle", default: true },
    { key: "quality", label: "Quality (unavailable — see description)", type: "select", default: "balanced", options: [
      { label: "Draft (fast)", value: "draft" },
      { label: "Balanced", value: "balanced" },
      { label: "High (slow)", value: "high" },
    ] },
  ],
  automationTargets: {
    semitones: { node: "ps", param: "semitones", domain: "linear", transform: "none" },
    cents: { node: "ps", param: "cents", domain: "linear", transform: "none" },
  },
  latencySamples: (_p, sr) => 768, // N(1024)-HOP(256) @ 48k ≈ 16 ms (hop-gated PV)
  buildChain: (params) => series([
    { id: "ps", type: "worklet", params: {
        processor: "pitch-processor",
        semitones: pv(params, "semitones", 0),
        cents: pv(params, "cents", 0),
        // preserveFormants and quality are accepted in the message envelope
        // for forward compatibility, but the current worklet is fixed-config.
        preserveFormants: pv<boolean>(params, "preserveFormants", true),
        quality: pv<string>(params, "quality", "balanced"),
    } },
  ]),
};

const TIME_STRETCH: AudioEffectDef = {
  id: "audio-time-stretch",
  kind: "time-stretch",
  name: "Time Stretch",
  category: "time-pitch",
  description:
    "CLIP TRANSFORM — NOT a chain effect. Changing speed alters the TIME MAPPING itself (clip duration, timeline alignment, playhead mapping, keyframes, A/V sync, trims), so it is applied at the clip level: preservePitch=false maps directly to BufferSource.playbackRate (native, instantaneous, pitch-changes-with-speed); preservePitch=true pre-renders the source via WSOLA (Waveform-Similarity Overlap-Add) and replaces the clip's source buffer (pitch preserved, processing time proportional to stretch). The chain system refuses to insert this effect. The host (audio/time-stretch/apply.ts) handles the buffer replacement and duration update.",
  implementation: "wasm",
  status: "production",
  phase: 6,
  clipTransform: true,
  controls: [
    { key: "speedPct", label: "Speed", type: "range", default: 100, min: 25, max: 400, step: 1, unit: "%" },
    { key: "preservePitch", label: "Preserve Pitch", type: "toggle", default: true },
    { key: "quality", label: "Quality", type: "select", default: "balanced", options: [
      { label: "Draft (fast)", value: "draft" },
      { label: "Balanced", value: "balanced" },
      { label: "High (slow)", value: "high" },
    ] },
  ],
  buildChain: () => identityChain(),
};

// ═════════════════════════════════════════════════════════════════════════════
// ANALYSIS (Phase 7 — panel tools, never chained)
// ═════════════════════════════════════════════════════════════════════════════

const LOUDNESS_METER: AudioEffectDef = {
  id: "audio-loudness-meter",
  kind: "loudness-meter",
  name: "LUFS Meter",
  category: "analysis",
  description:
    "Panel measurement tool (Momentary/Short-term/Integrated LUFS, LRA, True Peak per BS.1770). Feeds 'Normalize to Target' on the Loudness Normalizer. Never inserted into a chain — buildChain is identity and APPLY_EFFECT rejects analysis kinds.",
  implementation: "analysis",
  status: "analysis",
  phase: 7,
  controls: [
    { key: "targetLufs", label: "Target", type: "range", default: -14, min: -36, max: -8, step: 0.5, unit: "LUFS" },
    { key: "showTruePeak", label: "Show True Peak", type: "toggle", default: true },
    { key: "showLra", label: "Show Loudness Range", type: "toggle", default: true },
  ],
  buildChain: () => identityChain(),
};

const SPECTRUM_ANALYZER: AudioEffectDef = {
  id: "audio-spectrum-analyzer",
  kind: "spectrum-analyzer",
  name: "Spectrum / Spectrogram",
  category: "analysis",
  description:
    "AnalyserNode-driven visualization set (waveform / FFT spectrum / spectrogram) hosting clipping detection (detectClipping markers) and silence detection (detectSilence → split/remove/markers). Settings are analysis configuration, not chain parameters.",
  implementation: "analysis",
  status: "analysis",
  phase: 7,
  controls: [
    { key: "viewMode", label: "View", type: "select", default: "spectrum", options: [
      { label: "Waveform", value: "waveform" },
      { label: "Spectrum", value: "spectrum" },
      { label: "Spectrogram", value: "spectrogram" },
    ] },
    { key: "fftSize", label: "FFT Size", type: "select", default: "2048", options: [
      { label: "512", value: "512" },
      { label: "1024", value: "1024" },
      { label: "2048", value: "2048" },
      { label: "4096", value: "4096" },
      { label: "8192", value: "8192" },
    ] },
    { key: "smoothing", label: "Smoothing", type: "range", default: 0.8, min: 0, max: 0.95, step: 0.05 },
    { key: "clipThresholdDb", label: "Clip Threshold", type: "range", default: -0.3, min: -3, max: 0, step: 0.05, unit: "dBFS" },
    { key: "silenceThresholdDb", label: "Silence Threshold", type: "range", default: -45, min: -80, max: -20, step: 1, unit: "dB" },
    { key: "silenceMinMs", label: "Min Silence Duration", type: "range", default: 500, min: 100, max: 5000, step: 50, unit: "ms" },
  ],
  buildChain: () => identityChain(),
};

// ═════════════════════════════════════════════════════════════════════════════
// REGISTRY
// ═════════════════════════════════════════════════════════════════════════════

export const AUDIO_CATEGORY_ORDER: AudioEffectCategory[] = [
  "volume", "eq", "dynamics", "cleanup", "spatial", "time-pitch", "creative", "analysis",
];

export const AUDIO_CATEGORY_LABELS: Record<AudioEffectCategory, string> = {
  "volume": "Volume",
  "eq": "EQ",
  "dynamics": "Dynamics",
  "cleanup": "Repair",
  "spatial": "Spatial",
  "time-pitch": "Time & Pitch",
  "creative": "Creative",
  "analysis": "Analysis",
};

/** @deprecated — replaced by Octavius Icon System (components/shared/octavius-icons.tsx). Kept for reference. */
export const AUDIO_CATEGORY_ICONS: Record<AudioEffectCategory, string> = {
  "volume": "Volume2",
  "eq": "SlidersHorizontal",
  "dynamics": "Activity",
  "cleanup": "Eraser",
  "spatial": "Move3d",
  "time-pitch": "Clock",
  "creative": "Sparkles",
  "analysis": "BarChart3",
};

/**
 * Rust-adopted audio kinds (mirrors the video `[Rust]` convention in
 * `video-effects.ts`). A kind joins this set only when its donor DSP is
 * vendored into the Rust offline chain (`ner-audio` rack.rs) AND the preview
 * graph renders the same algorithm — the badge means preview and export both
 * run the real implementation, not a menu entry. All eight Phase 5 adoptions
 * are verified by rack_pipeline_test.rs (per-stage signal tests) and the
 * preflight export-capability parity tests.
 */
export const RUST_ADOPTED_AUDIO_KINDS: ReadonlySet<string> = new Set<string>([
  "chorus",
  "flanger",
  "phaser",
  "graphic-eq",
  "multitap-delay",
  "analog-delay",
  "tube-compressor",
  "channel-mixer",
]);

function withRustBadge<T extends { kind: string; name: string }>(def: T): T {
  return RUST_ADOPTED_AUDIO_KINDS.has(def.kind) && !def.name.endsWith(" [Rust]")
    ? { ...def, name: `${def.name} [Rust]` }
    : def;
}

const AUDIO_EFFECTS_BASE: AudioEffectDef[] = [
  AMPLIFY_GAIN, PEAK_NORMALIZE, LOUDNESS_NORMALIZE,
  BASS_TREBLE, PARAMETRIC_EQ, GRAPHIC_EQ,
  COMPRESSOR, TUBE_COMPRESSOR, LIMITER, NOISE_GATE, EXPANDER, DE_ESSER,
  DE_HUM, SPECTRAL_NOISE_REDUCTION, SPEECH_FOCUS,
  STEREO_TOOLS, CHANNEL_MIXER,
  REVERB, DELAY_ECHO, MULTITAP_DELAY, ANALOG_DELAY, CHORUS, FLANGER, PHASER, SATURATION,
  PITCH_SHIFT, TIME_STRETCH,
  LOUDNESS_METER, SPECTRUM_ANALYZER,
];

export const AUDIO_EFFECTS: AudioEffectDef[] = AUDIO_EFFECTS_BASE.map(withRustBadge);

/** UI gating: ONLY production effects behave as finished processing. */

export function getAudioEffectsByCategory(category: AudioEffectCategory): AudioEffectDef[] {
  return AUDIO_EFFECTS.filter((e) => e.category === category);
}

export function getAudioEffectDef(kind: string): AudioEffectDef | undefined {
  return AUDIO_EFFECTS.find((e) => e.kind === kind);
}

/**
 * Phase B effects-tab gating: effects an ordinary video editor rarely needs
 * stay behind the "Show all effects" toggle. Search always reveals them; the
 * toggle is pure UI filtering — no DSP/registry change.
 */
export const AUDIO_EFFECT_HIDE_LIST: ReadonlySet<string> = new Set([
  "chorus",
  "flanger",
  "phaser",
  "audio-saturation",
  "speech-focus",
]);

/**
 * Library pruning (user directive): ONLY ten effects ship in the Effects →
 * Audio add-menu — Amplify/Gain, Normalize (Peak), Loudness Normalize (LUFS),
 * Compressor, Bass & Treble, Parametric EQ, Limiter, Noise Reduction, Reverb,
 * Pitch Shift. Everything else is REMOVED from the menu AND from search (a
 * removed kind is never re-revealable — unlike the Phase B hide list above).
 * The registry keeps all defs so existing projects still render/export and
 * the DSP/test surfaces stay intact; this list gates UI add-paths only.
 */
export const AUDIO_EFFECT_REMOVED_KINDS: ReadonlySet<string> = new Set([
  "noise-gate",
  "expander",
  "de-esser",
  "de-hum",
  "speech-focus",
  "stereo-tools",
  "delay",
  "chorus",
  "flanger",
  "phaser",
  "audio-saturation",
  "time-stretch",
  "loudness-meter",
  "spectrum-analyzer",
]);

export function isAudioEffectKind(kind: string): boolean {
  return AUDIO_EFFECTS.some((e) => e.kind === kind);
}

/** UI gating: ONLY production effects behave as finished processing. */
export function isAudioEffectLive(kind: string): boolean {
  return getAudioEffectDef(kind)?.status === "production";
}

/** Chain-insertable kinds exclude analysis tools and clip transforms. */
export function isAudioEffectChainable(kind: string): boolean {
  const def = getAudioEffectDef(kind);
  return !!def && !def.clipTransform && def.status !== "analysis";
}

/**
 * Automation metadata for one effect kind (contract §4):
 *   - animatable controls WITH an automation binding → automatable
 *     ("audioParam" scheduling; worklet k-rate params evaluate per block,
 *     which is the contract's "block" mode).
 *   - animatable controls WITHOUT a binding (e.g. convolver IR properties,
 *     wasm clip transforms) → not automatable in the Web Audio runners.
 * Returns paramKey → scheduling mode.
 */
export function getAnimatableAutomationParams(
  kind: string
): Record<string, "audioParam" | "block"> {
  const def = getAudioEffectDef(kind);
  if (!def?.automationTargets) return {};
  const out: Record<string, "audioParam" | "block"> = {};
  const isWorklet = def.implementation === "worklet";
  for (const ctrl of def.controls) {
    if (!ctrl.animatable) continue;
    const binding = def.automationTargets[ctrl.key];
    const hasTarget = Array.isArray(binding) ? binding.length > 0 : !!binding;
    if (hasTarget) out[ctrl.key] = isWorklet ? "block" : "audioParam";
  }
  return out;
}

/** Flatten the (possibly multi-) bindings for one param key. */
export function getAutomationBindings(
  kind: string,
  paramKey: string
): AutomationBinding[] {
  const def = getAudioEffectDef(kind);
  const b = def?.automationTargets?.[paramKey];
  if (!b) return [];
  return Array.isArray(b) ? b : [b];
}

/** Build default params from a def's controls. */
export function defaultAudioParams(def: AudioEffectDef): Record<string, number | string | boolean> {
  const params: Record<string, number | string | boolean> = {};
  for (const ctrl of def.controls) params[ctrl.key] = ctrl.default;
  return params;
}

/** Effective param rules for a def (explicit rules + derived Hz/Nyquist rules). */
export function effectiveParamRules(def: AudioEffectDef): ParamRule[] {
  return [...(def.paramRules ?? []), ...hzRulesFromControls(def.controls)];
}

// ─── Rack Presets ─────────────────────────────────────────────────────────────

export interface AudioRackPreset {
  id: string;
  name: string;
  description: string;
  chain: { kind: string; params?: Record<string, number | string | boolean> }[];
}

/**
 * Availability check: a preset is applicable ONLY if every referenced effect
 * is production status (audit fix #27 — no silent passthrough steps inside
 * recipes users believe are finished).
 */
export function rackPresetAvailability(
  preset: AudioRackPreset
): { available: boolean; missing: { kind: string; status: string }[] } {
  const missing: { kind: string; status: string }[] = [];
  for (const step of preset.chain) {
    const def = getAudioEffectDef(step.kind);
    if (!def || def.status !== "production") {
      missing.push({ kind: step.kind, status: def?.status ?? "unknown" });
    }
  }
  return { available: missing.length === 0, missing };
}

export const AUDIO_RACK_PRESETS: AudioRackPreset[] = [
  {
    id: "voice-cleanup",
    name: "Voice Cleanup",
    description: "HPF mud removal, presence lift, gentle leveling, ess control, brickwall safety.",
    chain: [
      { kind: "parametric-eq", params: { hpfEnable: true, hpfFreq: 80, band1Enable: true, band1Freq: 3000, band1Gain: 2, band1Q: 0.8 } },
      { kind: "compressor", params: { thresholdDb: -18, ratio: 3, attackMs: 10, releaseMs: 100, makeupGainDb: 3 } },
      { kind: "de-esser", params: { freqHz: 6500, reductionDb: -6 } },
      { kind: "limiter", params: { ceilingDb: -1 } },
    ],
  },
  {
    id: "podcast-voice",
    name: "Podcast Voice",
    description: "Gate breathing gaps, warm tone, controlled dynamics, safety ceiling.",
    chain: [
      { kind: "noise-gate", params: { thresholdDb: -45, releaseMs: 150 } },
      { kind: "bass-treble", params: { bassGain: 2, trebleGain: 1.5 } },
      { kind: "compressor", params: { thresholdDb: -20, ratio: 3.5 } },
      { kind: "limiter", params: { ceilingDb: -1 } },
    ],
  },
  {
    id: "music-balance",
    name: "Music Under Voice",
    description: "Wide, controlled bed level for background music tracks.",
    chain: [
      { kind: "amplify-gain", params: { gainDb: -8 } },
      { kind: "stereo-tools", params: { widthPct: 130 } },
      { kind: "compressor", params: { thresholdDb: -26, ratio: 2, releaseMs: 250 } },
      { kind: "limiter", params: { ceilingDb: -2 } },
    ],
  },
  {
    id: "telephone-voice",
    name: "Telephone",
    description: "Narrow-band lo-fi voice effect.",
    chain: [
      { kind: "parametric-eq", params: { hpfEnable: true, hpfFreq: 400, highShelfEnable: true, highShelfType: "lowpass", highShelfFreq: 3400 } },
      { kind: "audio-saturation", params: { mode: "soft-clip", drive: 35, toneHz: 6000 } },
    ],
  },
  {
    id: "room-ambience",
    name: "Small Room Ambience",
    description: "Subtle space glue for dry VO recorded close.",
    chain: [
      { kind: "reverb", params: { roomSize: "room", decaySec: 0.9, wetPct: 15 } },
    ],
  },
  {
    id: "broadcast-loudness",
    name: "Broadcast Loudness",
    description: "-23 LUFS EBU delivery. LOCKED until loudness-normalize reaches production status.",
    chain: [
      { kind: "loudness-normalize", params: { targetLufs: -23 } },
    ],
  },
];
