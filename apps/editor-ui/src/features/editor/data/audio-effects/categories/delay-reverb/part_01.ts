// Part 1 of the split module (mechanical; logic unchanged).
import type { AudioEffectDef } from "../../types";
import { pv } from "../../types";


export const REVERB: AudioEffectDef = {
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

export const DELAY_ECHO: AudioEffectDef = {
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

export const CHORUS: AudioEffectDef = {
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
  };

export const FLANGER: AudioEffectDef = {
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
  };

export const PHASER: AudioEffectDef = {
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
  };

// Band table — donor filters.rs GEQ30_FREQS (third-octave).
export const GEQ30_FREQS = [
  25, 31.5, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800,
  1000, 1250, 1600, 2000, 2500, 3150, 4000, 5000, 6300, 8000, 10000, 12500,
  16000, 20000,
];
export const GEQ30_LABELS = [
  "25 Hz", "31.5 Hz", "40 Hz", "50 Hz", "63 Hz", "80 Hz", "100 Hz", "125 Hz",
  "160 Hz", "200 Hz", "250 Hz", "315 Hz", "400 Hz", "500 Hz", "630 Hz",
  "800 Hz", "1 kHz", "1.25 kHz", "1.6 kHz", "2 kHz", "2.5 kHz", "3.15 kHz",
  "4 kHz", "5 kHz", "6.3 kHz", "8 kHz", "10 kHz", "12.5 kHz", "16 kHz",
  "20 kHz",
];
