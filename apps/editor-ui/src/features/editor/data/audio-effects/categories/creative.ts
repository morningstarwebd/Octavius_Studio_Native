/**
 * audio-effects/categories/creative.ts
 */

import type { AudioEffectDef } from "../types";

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
  };


/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/special.rs)
 * â€” waveshaping distortion with curve select, asymmetry bias (DC-blocked),
 * tone low-pass, output and dry/wet mix. 2026-11-12.
 * The native rack is the execution authority (`ner-audio`).
 */
export const FILMCRAFT_DISTORTION: AudioEffectDef = {
  id: "audio-distortion",
  kind: "distortion",
  name: "Distortion",
  category: "creative",
  description: "Filmcraft-adopted waveshaper: Drive, curve select (Soft/Hard/Tube/Foldback), asymmetry bias, tone, output and dry/wet.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "drive", label: "Drive", type: "range", default: 12, min: 0, max: 48, step: 0.1, unit: "dB", animatable: true },
    { key: "curve", label: "Curve", type: "select", default: 0, options: [ { label: "Soft Clip", value: "0" }, { label: "Hard Clip", value: "1" }, { label: "Tube", value: "2" }, { label: "Foldback", value: "3" } ] },
    { key: "symmetry", label: "Asymmetry", type: "range", default: 0, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "tone", label: "Tone", type: "range", default: 20000, min: 500, max: 20000, step: 10, unit: "Hz", animatable: true },
    { key: "output", label: "Output Gain", type: "range", default: 0, min: -48, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "mix", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  automationTargets: {
    drive: { node: "distortion", param: "drive", domain: "db", transform: "none" },
    symmetry: { node: "distortion", param: "symmetry", domain: "linear", transform: "none" },
    tone: { node: "distortion", param: "tone", domain: "freq", transform: "none" },
    output: { node: "distortion", param: "output", domain: "db", transform: "none" },
    mix: { node: "distortion", param: "mix", domain: "linear", transform: "none" },
  },
};

/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/special.rs)
 * â€” guitar chain: compressor â†’ distortion â†’ amplifier/cabinet voicing â†’
 * filter â†’ mix â†’ output. 2026-11-12. The native rack is the execution authority.
 */
export const GUITAR_SUITE: AudioEffectDef = {
  id: "audio-guitar-suite",
  kind: "guitar-suite",
  name: "Guitar Processing",
  category: "creative",
  description: "Filmcraft-adopted guitar chain: compressor, amp voicing with cabinet simulation, fuzz-type distortion and filter.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "compressor", label: "Compressor", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "distortion", label: "Distortion", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dist_type", label: "Distortion Type", type: "select", default: 0, options: [ { label: "Soft", value: "0" }, { label: "Hard", value: "1" }, { label: "Fuzz", value: "2" } ] },
    { key: "amp", label: "Amplifier", type: "select", default: 1, options: [ { label: "None", value: "0" }, { label: "Clean Combo", value: "1" }, { label: "British Stack", value: "2" }, { label: "Tweed", value: "3" }, { label: "Modern High Gain", value: "4" } ] },
    { key: "filter", label: "Filter", type: "select", default: 0, options: [ { label: "None", value: "0" }, { label: "Low Pass", value: "1" }, { label: "High Pass", value: "2" }, { label: "Band Pass", value: "3" } ] },
    { key: "filter_freq", label: "Filter Frequency", type: "range", default: 2000, min: 100, max: 10000, step: 10, unit: "Hz", animatable: true, advanced: true },
    { key: "filter_res", label: "Filter Resonance", type: "range", default: 20, min: 0, max: 100, step: 1, animatable: true, advanced: true },
    { key: "mix", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "output", label: "Output Gain", type: "range", default: 0, min: -24, max: 12, step: 0.1, unit: "dB", animatable: true },
  ],
  automationTargets: {
    compressor: { node: "guitar-suite", param: "compressor", domain: "linear", transform: "none" },
    distortion: { node: "guitar-suite", param: "distortion", domain: "linear", transform: "none" },
    filter_freq: { node: "guitar-suite", param: "filter_freq", domain: "freq", transform: "none" },
    filter_res: { node: "guitar-suite", param: "filter_res", domain: "linear", transform: "none" },
    mix: { node: "guitar-suite", param: "mix", domain: "linear", transform: "none" },
    output: { node: "guitar-suite", param: "output", domain: "db", transform: "none" },
  },
};

/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/special.rs)
 * â€” mastering chain: 3-band EQ â†’ reverb send â†’ exciter â†’ widener â†’ loudness
 * maximiser â†’ output. Transparent at defaults. 2026-11-12.
 * The native rack (and its IR convolver) is the execution authority.
 */
export const MASTERING: AudioEffectDef = {
  id: "audio-mastering",
  kind: "mastering",
  name: "Mastering",
  category: "creative",
  description: "Filmcraft-adopted mastering chain: EQ, reverb send, exciter, widener and loudness maximizer with output gain.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "eq_low", label: "Low Shelf Gain", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "eq_mid_freq", label: "Peak Frequency", type: "range", default: 1000, min: 100, max: 10000, step: 1, unit: "Hz", animatable: true, advanced: true },
    { key: "eq_mid", label: "Peak Gain", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "eq_high", label: "High Shelf Gain", type: "range", default: 0, min: -12, max: 12, step: 0.1, unit: "dB", animatable: true },
    { key: "reverb", label: "Reverb Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "exciter", label: "Exciter Amount", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "exciter_mode", label: "Exciter Mode", type: "select", default: 1, options: [ { label: "Retro", value: "0" }, { label: "Tape", value: "1" }, { label: "Tube", value: "2" } ], advanced: true },
    { key: "widener", label: "Widener", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
    { key: "loudness", label: "Loudness Maximizer", type: "range", default: 0, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "output", label: "Output Gain", type: "range", default: 0, min: -24, max: 12, step: 0.1, unit: "dB", animatable: true },
  ],
  automationTargets: {
    eq_low: { node: "mastering", param: "eq_low", domain: "db", transform: "none" },
    eq_mid_freq: { node: "mastering", param: "eq_mid_freq", domain: "freq", transform: "none" },
    eq_mid: { node: "mastering", param: "eq_mid", domain: "db", transform: "none" },
    eq_high: { node: "mastering", param: "eq_high", domain: "db", transform: "none" },
    reverb: { node: "mastering", param: "reverb", domain: "linear", transform: "none" },
    exciter: { node: "mastering", param: "exciter", domain: "linear", transform: "none" },
    widener: { node: "mastering", param: "widener", domain: "linear", transform: "none" },
    loudness: { node: "mastering", param: "loudness", domain: "linear", transform: "none" },
    output: { node: "mastering", param: "output", domain: "db", transform: "none" },
  },
};

/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/reverbs.rs)
 * â€” surround reverb: centre-weighted side input â†’ late field (IR convolver),
 * discrete early reflections (8 taps), low/high cut, width, dry/wet.
 * 2026-11-12. The native rack is the execution authority.
 */
export const SURROUND_REVERB: AudioEffectDef = {
  id: "audio-surround-reverb",
  kind: "surround-reverb",
  name: "Surround Reverb",
  category: "creative",
  description: "Filmcraft-adopted surround reverb. Centre-weighted analysis, discrete early reflections, late field, width and LO/HI cut.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "center_input", label: "Center Input", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true, advanced: true },
    { key: "room_size", label: "Room Size", type: "range", default: 50, min: 0, max: 100, step: 1, animatable: true },
    { key: "decay", label: "Decay", type: "range", default: 1.5, min: 0.1, max: 20, step: 0.1, unit: "s", animatable: true },
    { key: "predelay", label: "Pre-Delay", type: "range", default: 20, min: 0, max: 200, step: 1, unit: "ms", animatable: true },
    { key: "damping", label: "Damping", type: "range", default: 40, min: 0, max: 100, step: 1, animatable: true },
    { key: "early", label: "Early Reflections", type: "range", default: 40, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "low_cut", label: "Low Freq Cut", type: "range", default: 20, min: 20, max: 1000, step: 1, unit: "Hz", animatable: true, advanced: true },
    { key: "high_cut", label: "High Freq Cut", type: "range", default: 12000, min: 1000, max: 20000, step: 10, unit: "Hz", animatable: true, advanced: true },
    { key: "width", label: "Width", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "dry", label: "Dry", type: "range", default: 80, min: 0, max: 100, step: 1, unit: "%", animatable: true },
    { key: "wet", label: "Wet", type: "range", default: 30, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  automationTargets: {
    center_input: { node: "surround-reverb", param: "center_input", domain: "linear", transform: "none" },
    room_size: { node: "surround-reverb", param: "room_size", domain: "linear", transform: "none" },
    decay: { node: "surround-reverb", param: "decay", domain: "linear", transform: "none" },
    predelay: { node: "surround-reverb", param: "predelay", domain: "linear", transform: "none" },
    damping: { node: "surround-reverb", param: "damping", domain: "linear", transform: "none" },
    early: { node: "surround-reverb", param: "early", domain: "linear", transform: "none" },
    low_cut: { node: "surround-reverb", param: "low_cut", domain: "freq", transform: "none" },
    high_cut: { node: "surround-reverb", param: "high_cut", domain: "freq", transform: "none" },
    width: { node: "surround-reverb", param: "width", domain: "linear", transform: "none" },
    dry: { node: "surround-reverb", param: "dry", domain: "linear", transform: "none" },
    wet: { node: "surround-reverb", param: "wet", domain: "linear", transform: "none" },
  },
};

