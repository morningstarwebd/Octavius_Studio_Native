/**
 * audio-effects/categories/creative.ts
 */

import type { AudioEffectDef, AudioEffectControl } from "../types";
import type { AudioChainSpec } from "../../../audio/graph/types";
import type { AutomationBinding } from "../../../audio/automation/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../types";
import { identityChain } from "../../../audio/graph/types";

export const SATURATION: AudioEffectDef = {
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

export const PITCH_SHIFT: AudioEffectDef = {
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
    { key: "preserveFormants", label: "Preserve Formants (unavailable — fixed-config worklet)", type: "toggle", default: true, advanced: true },
    { key: "quality", label: "Quality (unavailable — fixed-config worklet)", type: "select", default: "balanced", advanced: true, options: [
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

export const TIME_STRETCH: AudioEffectDef = {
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

export const LOUDNESS_METER: AudioEffectDef = {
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

export const SPECTRUM_ANALYZER: AudioEffectDef = {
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
