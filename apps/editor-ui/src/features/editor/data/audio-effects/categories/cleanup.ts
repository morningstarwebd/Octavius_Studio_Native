/**
 * audio-effects/categories/cleanup.ts
 */

import type { AudioEffectDef, AudioEffectControl } from "../types";
import type { AudioChainSpec } from "../../../audio/graph/types";
import type { AutomationBinding } from "../../../audio/automation/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../types";
import { identityChain } from "../../../audio/graph/types";

export const DE_HUM: AudioEffectDef = {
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

export const SPECTRAL_NOISE_REDUCTION: AudioEffectDef = {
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

export const SPEECH_FOCUS: AudioEffectDef = {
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

export const DE_CLICK: AudioEffectDef = {
  id: "audio-de-click",
  kind: "de-click",
  name: "De-Click",
  category: "cleanup",
  description:
    "Transient detector and cubic-spline interpolator: removes digital clicks, vinyl ticks and burst dropouts up to maxClickMs in length.",
  implementation: "native-rust",
  status: "production",
  phase: 6,
  controls: [
    { key: "maxClickMs", label: "Max Click Duration", type: "range", default: 5, min: 0.5, max: 20, step: 0.5, unit: "ms", animatable: false },
    { key: "thresholdDb", label: "Sensitivity Threshold", type: "range", default: -12, min: -36, max: 0, step: 0.5, unit: "dB", animatable: true },
    { key: "mix", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true },
  ],
  automationTargets: {
    thresholdDb: { node: "declick", param: "thresholdDb", domain: "db", transform: "none" },
    mix: { node: "declick", param: "mix", domain: "linear", transform: "pct" },
  },
  buildChain: (params) => series([
    {
      id: "declick",
      type: "worklet",
      params: {
        processor: "declick-processor",
        maxClickMs: pv(params, "maxClickMs", 5),
        thresholdDb: pv(params, "thresholdDb", -12),
        mix: pv(params, "mix", 100),
      },
    },
  ]),
};

export const DE_REVERB: AudioEffectDef = {
  id: "audio-dereverb",
  kind: "dereverb",
  name: "DeReverb",
  category: "cleanup",
  description:
    "Statistical late-reverberation suppression: suppresses diffuse reverberant energy predicted by exponential acoustic decay (Polack model).",
  implementation: "native-rust",
  status: "production",
  phase: 6,
  controls: [
    { key: "reductionDb", label: "Reduction", type: "range", default: 6, min: 0, max: 24, step: 0.5, unit: "dB", animatable: true },
    { key: "rt60", label: "Room RT60", type: "range", default: 1.2, min: 0.2, max: 5.0, step: 0.1, unit: "s", animatable: true },
    { key: "mix", label: "Dry/Wet Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true },
  ],
  automationTargets: {
    reductionDb: { node: "dereverb", param: "reductionDb", domain: "db", transform: "none" },
    rt60: { node: "dereverb", param: "rt60", domain: "time", transform: "none" },
    mix: { node: "dereverb", param: "mix", domain: "linear", transform: "pct" },
  },
  buildChain: (params) => series([
    {
      id: "dereverb",
      type: "worklet",
      params: {
        processor: "dereverb-processor",
        reductionDb: pv(params, "reductionDb", 6),
        rt60: pv(params, "rt60", 1.2),
        mix: pv(params, "mix", 100),
      },
    },
  ]),
};


// ═════════════════════════════════════════════════════════════════════════════
// SPATIAL (Phase 5)
// ═════════════════════════════════════════════════════════════════════════════
