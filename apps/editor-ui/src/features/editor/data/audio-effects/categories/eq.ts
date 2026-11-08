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



// Band table — ISO standard 31-band (third-octave) center frequencies (20 Hz - 20 kHz).
const GEQ31_FREQS = [
  20, 25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800,
  1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500,
  16000, 20000,
];
const GEQ31_LABELS = [
  "20 Hz", "25 Hz", "31.5 Hz", "40 Hz", "50 Hz", "63 Hz", "80 Hz", "100 Hz", "125 Hz",
  "160 Hz", "200 Hz", "250 Hz", "315 Hz", "400 Hz", "500 Hz", "630 Hz",
  "800 Hz", "1 kHz", "1.25 kHz", "1.6 kHz", "2 kHz", "2.5 kHz", "3.15 kHz",
  "4 kHz", "5 kHz", "6.3 kHz", "8 kHz", "10 kHz", "12.5 kHz", "16 kHz",
  "20 kHz",
];

export const GRAPHIC_EQ: AudioEffectDef = {
  id: "audio-graphic-eq",
  kind: "graphic-eq",
  name: "Graphic EQ (31 Band)",
  category: "eq",
  description:
    "Constant-Q 31-band (third-octave) graphic equaliser + master gain. Features ISO standard 1/3-octave center frequencies from 20 Hz to 20 kHz. Every band gain and master gain are animatable.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  // Panel keys: b0 is 20 Hz; b1..b30 are 25 Hz..20 kHz (preserving backward compatibility for existing projects).
  controls: [
    ...GEQ31_FREQS.map((f, i) => ({
      key: `b${i}`,
      label: GEQ31_LABELS[i],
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
    for (let i = 0; i < 31; i++) {
      t[`b${i}`] = { node: `band${i}`, param: "gain", domain: "db", transform: "none" };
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
    for (let i = 0; i < GEQ31_FREQS.length; i++) {
      const id = `band${i}`;
      nodes.push({
        id,
        type: "biquad",
        params: { type: "peaking", frequency: GEQ31_FREQS[i], Q: q, gain: pv<number>(params, `b${i}`, 0) },
      });
      edges.push({ from: prev, to: id });
      prev = id;
    }
    nodes.push({ id: "master", type: "gain", params: { gain: dbToGain(pv<number>(params, "masterGainDb", 0)) } });
    edges.push({ from: prev, to: "master" });
    return { nodes, edges, input: "input", output: "master" };
  },
};

export const SCIENTIFIC_FILTER: AudioEffectDef = {
  id: "audio-scientific-filter",
  kind: "scientific-filter",
  name: "Scientific Filter",
  category: "eq",
  description:
    "High-order classical IIR designs (Butterworth, Bessel, Chebyshev Type I, Chebyshev Type II, Elliptic) up to order 12, factored into cascaded second-order sections.",
  implementation: "native-rust",
  status: "production",
  phase: 6,
  controls: [
    { key: "family", label: "Filter Family", type: "select", default: "butterworth", options: [
      { label: "Butterworth (Maximally Flat)", value: "butterworth" },
      { label: "Bessel (Linear Phase)", value: "bessel" },
      { label: "Chebyshev I (Passband Ripple)", value: "chebyshev1" },
    ] },
    { key: "mode", label: "Filter Mode", type: "select", default: "lowpass", options: [
      { label: "Low-Pass", value: "lowpass" },
      { label: "High-Pass", value: "highpass" },
      { label: "Band-Pass", value: "bandpass" },
      { label: "Notch (Band-Stop)", value: "notch" },
    ] },
    { key: "order", label: "Filter Order", type: "range", default: 4, min: 1, max: 12, step: 1, unit: "" },
    { key: "cutoffHz", label: "Cutoff Frequency", type: "range", default: 1000, min: 20, max: 20000, step: 10, unit: "Hz", animatable: true },
    { key: "rippleDb", label: "Passband Ripple", type: "range", default: 1.0, min: 0.1, max: 6.0, step: 0.1, unit: "dB", animatable: true, advanced: true },
    { key: "gainDb", label: "Master Gain", type: "range", default: 0, min: -24, max: 24, step: 0.5, unit: "dB", animatable: true, advanced: true },
  ],
  automationTargets: {
    cutoffHz: { node: "scifilt", param: "cutoffHz", domain: "freq", transform: "none" },
    rippleDb: { node: "scifilt", param: "rippleDb", domain: "linear", transform: "none" },
    gainDb: { node: "out", param: "gain", domain: "db", transform: "db" },
  },
  buildChain: (params) => series([
    {
      id: "scifilt",
      type: "worklet",
      params: {
        processor: "scientific-filter-processor",
        family: pv(params, "family", "butterworth"),
        mode: pv(params, "mode", "lowpass"),
        order: pv(params, "order", 4),
        cutoffHz: pv(params, "cutoffHz", 1000),
        rippleDb: pv(params, "rippleDb", 1.0),
      },
    },
    { id: "out", type: "gain", params: { gain: dbToGain(pv(params, "gainDb", 0)) } },
  ]),
};

export const STANDALONE_FILTER: AudioEffectDef = {
  id: "audio-standalone-filter",
  kind: "standalone-filter",
  name: "Filter (HPF/LPF/BPF/Notch)",
  category: "eq",
  description:
    "Dedicated filter mode (High-Pass, Low-Pass, Band-Pass, or Notch) with variable slope (12 dB or 24 dB/oct), resonance and dry/wet blend.",
  implementation: "native-rust",
  status: "production",
  phase: 6,
  controls: [
    { key: "mode", label: "Mode", type: "select", default: "0", options: [
      { label: "Low-Pass (LPF)", value: "0" },
      { label: "High-Pass (HPF)", value: "1" },
      { label: "Band-Pass (BPF)", value: "2" },
      { label: "Notch Filter", value: "3" },
    ] },
    { key: "cutoffHz", label: "Cutoff Frequency", type: "range", default: 1000, min: 20, max: 20000, step: 10, unit: "Hz", animatable: true },
    { key: "q", label: "Resonance (Q)", type: "range", default: 0.7071, min: 0.1, max: 12, step: 0.01, animatable: true },
    { key: "slopeDb", label: "Slope", type: "select", default: "12", options: [
      { label: "12 dB / oct (2-pole)", value: "12" },
      { label: "24 dB / oct (4-pole)", value: "24" },
    ] },
    { key: "gainDb", label: "Gain", type: "range", default: 0, min: -24, max: 24, step: 0.5, unit: "dB", animatable: true, advanced: true },
    { key: "mix", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true },
  ],
  automationTargets: {
    cutoffHz: { node: "filt", param: "frequency", domain: "freq", transform: "none" },
    q: { node: "filt", param: "Q", domain: "linear", transform: "none" },
    gainDb: { node: "out", param: "gain", domain: "db", transform: "db" },
    mix: { node: "filt", param: "mix", domain: "linear", transform: "pct" },
  },
  buildChain: (params) => series([
    {
      id: "filt",
      type: "biquad",
      params: {
        type: pv<string>(params, "mode", "0") === "1" ? "highpass" : pv<string>(params, "mode", "0") === "2" ? "bandpass" : pv<string>(params, "mode", "0") === "3" ? "notch" : "lowpass",
        frequency: pv(params, "cutoffHz", 1000),
        Q: pv(params, "q", 0.7071),
        slope: pv(params, "slopeDb", "12"),
        mix: pv(params, "mix", 100),
      },
    },
    { id: "out", type: "gain", params: { gain: dbToGain(pv(params, "gainDb", 0)) } },
  ]),
};

export const FFT_FILTER: AudioEffectDef = {
  id: "audio-fft-filter",
  kind: "fft-filter",
  name: "FFT Filter",
  category: "eq",
  description:
    "Zero-phase frequency-domain spectral filter: modifies low, mid, and high frequency contours with smooth spectral interpolation.",
  implementation: "native-rust",
  status: "production",
  phase: 6,
  controls: [
    { key: "lowGainDb", label: "Low Band Gain (<500Hz)", type: "range", default: 0, min: -24, max: 24, step: 0.5, unit: "dB", animatable: true },
    { key: "midGainDb", label: "Mid Band Gain (500Hz-4kHz)", type: "range", default: 0, min: -24, max: 24, step: 0.5, unit: "dB", animatable: true },
    { key: "highGainDb", label: "High Band Gain (>4kHz)", type: "range", default: 0, min: -24, max: 24, step: 0.5, unit: "dB", animatable: true },
    { key: "mix", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true },
  ],
  automationTargets: {
    lowGainDb: { node: "fftfilt", param: "lowGainDb", domain: "db", transform: "none" },
    midGainDb: { node: "fftfilt", param: "midGainDb", domain: "db", transform: "none" },
    highGainDb: { node: "fftfilt", param: "highGainDb", domain: "db", transform: "none" },
    mix: { node: "fftfilt", param: "mix", domain: "linear", transform: "pct" },
  },
  buildChain: (params) => series([
    {
      id: "fftfilt",
      type: "worklet",
      params: {
        processor: "fft-filter-processor",
        lowGainDb: pv(params, "lowGainDb", 0),
        midGainDb: pv(params, "midGainDb", 0),
        highGainDb: pv(params, "highGainDb", 0),
        mix: pv(params, "mix", 100),
      },
    },
  ]),
};

