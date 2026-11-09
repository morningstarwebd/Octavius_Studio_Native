// Part 2 of the split module (mechanical; logic unchanged).
import type { AudioEffectDef, AudioEffectControl } from "../../types";
import type { AudioChainSpec } from "../../../../audio/graph/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../../types";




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
