/**
 * audio-effects/categories/eq.ts
 */

import type { AudioEffectDef, AudioEffectControl } from "../types";
import type { AudioChainSpec } from "../../../audio/graph/types";
import type { AutomationBinding } from "../../../audio/automation/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../types";
import { identityChain } from "../../../audio/graph/types";

export const BASS_TREBLE: AudioEffectDef = {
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

export const PARAMETRIC_EQ: AudioEffectDef = {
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

export const GRAPHIC_EQ: AudioEffectDef = {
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
