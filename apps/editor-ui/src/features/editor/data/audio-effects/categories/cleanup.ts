/**
 * audio-effects/categories/cleanup.ts
 */

import type { AudioEffectDef } from "../types";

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
  };


// ═════════════════════════════════════════════════════════════════════════════
// SPATIAL (Phase 5)
// ═════════════════════════════════════════════════════════════════════════════


/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/special.rs)
 * â€” fixed-voicing vocal chain (Male / Female rumble cut + de-mud + presence;
 * gentle 2:1 compression) or Music mode (carves the presence range so vocals
 * sit on top), 2026-11-12. The native rack is the execution authority.
 */
export const VOCAL_ENHANCER: AudioEffectDef = {
  id: "audio-vocal-enhancer",
  kind: "vocal-enhancer",
  name: "Vocal Enhancer",
  category: "cleanup",
  description: "Filmcraft-adopted vocal voicing: Male / Female de-mud + presence lift with gentle 2:1 compression, or Music scoop.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "mode", label: "Mode", type: "select", default: 0, options: [ { label: "Male", value: "0" }, { label: "Female", value: "1" }, { label: "Music", value: "2" } ] },
  ],
  automationTargets: {},
};

