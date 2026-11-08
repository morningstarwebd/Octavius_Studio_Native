/**
 * audio-effects/categories/dynamics.ts
 */

import type { AudioEffectDef, AudioEffectControl } from "../types";
import type { AudioChainSpec } from "../../../audio/graph/types";
import type { AutomationBinding } from "../../../audio/automation/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../types";
import { identityChain } from "../../../audio/graph/types";

export const COMPRESSOR: AudioEffectDef = {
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

export const LIMITER: AudioEffectDef = {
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

export const NOISE_GATE: AudioEffectDef = {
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

export const EXPANDER: AudioEffectDef = {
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

export const DE_ESSER: AudioEffectDef = {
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



export const TUBE_COMPRESSOR: AudioEffectDef = {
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

export const MULTIBAND_COMPRESSOR: AudioEffectDef = {
  id: "audio-multiband-compressor",
  kind: "multiband-compressor",
  name: "Multiband Compressor",
  category: "dynamics",
  description:
    "Four-band Linkwitz-Riley (LR4) compressor: 4th-order crossovers split into Low, Low-Mid, High-Mid and High frequency bands with independent thresholds, ratios, attack, release and makeup gain.",
  implementation: "native-rust",
  status: "production",
  phase: 6,
  controls: [
    { key: "crossoverLowHz", label: "Low Crossover", type: "range", default: 120, min: 40, max: 1000, step: 10, unit: "Hz", animatable: true },
    { key: "crossoverMidLowHz", label: "Mid Crossover", type: "range", default: 1500, min: 100, max: 8000, step: 50, unit: "Hz", animatable: true },
    { key: "crossoverMidHighHz", label: "High Crossover", type: "range", default: 5000, min: 1000, max: 18000, step: 100, unit: "Hz", animatable: true },
    { key: "lowThresholdDb", label: "Low Threshold", type: "range", default: -18, min: -60, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "lowRatio", label: "Low Ratio", type: "range", default: 3, min: 1, max: 30, step: 0.1, unit: ":1", animatable: true },
    { key: "lowGainDb", label: "Low Gain", type: "range", default: 0, min: -18, max: 18, step: 0.5, unit: "dB", animatable: true },
    { key: "midLowThresholdDb", label: "Low-Mid Threshold", type: "range", default: -18, min: -60, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "midLowRatio", label: "Low-Mid Ratio", type: "range", default: 3, min: 1, max: 30, step: 0.1, unit: ":1", animatable: true },
    { key: "midLowGainDb", label: "Low-Mid Gain", type: "range", default: 0, min: -18, max: 18, step: 0.5, unit: "dB", animatable: true },
    { key: "midHighThresholdDb", label: "High-Mid Threshold", type: "range", default: -18, min: -60, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "midHighRatio", label: "High-Mid Ratio", type: "range", default: 3, min: 1, max: 30, step: 0.1, unit: ":1", animatable: true },
    { key: "midHighGainDb", label: "High-Mid Gain", type: "range", default: 0, min: -18, max: 18, step: 0.5, unit: "dB", animatable: true },
    { key: "highThresholdDb", label: "High Threshold", type: "range", default: -18, min: -60, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "highRatio", label: "High Ratio", type: "range", default: 3, min: 1, max: 30, step: 0.1, unit: ":1", animatable: true },
    { key: "highGainDb", label: "High Gain", type: "range", default: 0, min: -18, max: 18, step: 0.5, unit: "dB", animatable: true },
    { key: "outputGainDb", label: "Output Gain", type: "range", default: 0, min: -18, max: 18, step: 0.5, unit: "dB", animatable: true, advanced: true },
    { key: "mix", label: "Dry/Wet Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true },
  ],
  automationTargets: {
    crossoverLowHz: { node: "mb", param: "crossoverLowHz", domain: "freq", transform: "none" },
    crossoverMidLowHz: { node: "mb", param: "crossoverMidLowHz", domain: "freq", transform: "none" },
    crossoverMidHighHz: { node: "mb", param: "crossoverMidHighHz", domain: "freq", transform: "none" },
    lowThresholdDb: { node: "mb", param: "lowThresholdDb", domain: "db", transform: "none" },
    lowRatio: { node: "mb", param: "lowRatio", domain: "linear", transform: "none" },
    lowGainDb: { node: "mb", param: "lowGainDb", domain: "db", transform: "none" },
    midLowThresholdDb: { node: "mb", param: "midLowThresholdDb", domain: "db", transform: "none" },
    midLowRatio: { node: "mb", param: "midLowRatio", domain: "linear", transform: "none" },
    midLowGainDb: { node: "mb", param: "midLowGainDb", domain: "db", transform: "none" },
    midHighThresholdDb: { node: "mb", param: "midHighThresholdDb", domain: "db", transform: "none" },
    midHighRatio: { node: "mb", param: "midHighRatio", domain: "linear", transform: "none" },
    midHighGainDb: { node: "mb", param: "midHighGainDb", domain: "db", transform: "none" },
    highThresholdDb: { node: "mb", param: "highThresholdDb", domain: "db", transform: "none" },
    highRatio: { node: "mb", param: "highRatio", domain: "linear", transform: "none" },
    highGainDb: { node: "mb", param: "highGainDb", domain: "db", transform: "none" },
    outputGainDb: { node: "out", param: "gain", domain: "db", transform: "db" },
    mix: { node: "mb", param: "mix", domain: "linear", transform: "pct" },
  },
  buildChain: (params) => series([
    {
      id: "mb",
      type: "worklet",
      params: {
        processor: "multiband-processor",
        crossoverLowHz: pv(params, "crossoverLowHz", 120),
        crossoverMidLowHz: pv(params, "crossoverMidLowHz", 1500),
        crossoverMidHighHz: pv(params, "crossoverMidHighHz", 5000),
        lowThresholdDb: pv(params, "lowThresholdDb", -18),
        lowRatio: pv(params, "lowRatio", 3),
        lowGainDb: pv(params, "lowGainDb", 0),
        midLowThresholdDb: pv(params, "midLowThresholdDb", -18),
        midLowRatio: pv(params, "midLowRatio", 3),
        midLowGainDb: pv(params, "midLowGainDb", 0),
        midHighThresholdDb: pv(params, "midHighThresholdDb", -18),
        midHighRatio: pv(params, "midHighRatio", 3),
        midHighGainDb: pv(params, "midHighGainDb", 0),
        highThresholdDb: pv(params, "highThresholdDb", -18),
        highRatio: pv(params, "highRatio", 3),
        highGainDb: pv(params, "highGainDb", 0),
        mix: pv(params, "mix", 100),
      },
    },
    { id: "out", type: "gain", params: { gain: dbToGain(pv(params, "outputGainDb", 0)) } },
  ]),
};

