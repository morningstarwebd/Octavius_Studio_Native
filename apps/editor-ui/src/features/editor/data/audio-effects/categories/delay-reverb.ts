/**
 * audio-effects/categories/delay-reverb.ts
 */

import type { AudioEffectDef, AudioEffectControl } from "../types";
import type { AudioChainSpec } from "../../../audio/graph/types";
import type { AutomationBinding } from "../../../audio/automation/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../types";
import { identityChain } from "../../../audio/graph/types";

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



export const MULTITAP_DELAY: AudioEffectDef = {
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

export const ANALOG_DELAY: AudioEffectDef = {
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
