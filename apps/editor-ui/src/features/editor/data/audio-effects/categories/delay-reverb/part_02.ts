// Part 2 of the split module (mechanical; logic unchanged).
import type { AudioEffectDef } from "../../types";
import { pv } from "../../types";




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
