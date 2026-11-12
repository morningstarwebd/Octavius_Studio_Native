/**
 * audio-effects/categories/spatial.ts
 */

import type { AudioEffectDef } from "../types";

export const STEREO_TOOLS: AudioEffectDef = {
  id: "audio-stereo-tools",
  kind: "stereo-tools",
  name: "Stereo Tools",
  category: "spatial",
  description:
    "Pan/balance, true M/S stereo width, swap, mono fold-down and per-channel phase invert — ALL expressed as native splitter/gain/merger graphs with explicit channel-index edges (mid = (L+R)/2 via inline edge gains; side scaled by Width; L′=M+S′, R′=M−S′ recombined into merger channels). Conditional topology: mono fold omits the side path entirely; swap crosses the merger routing. No custom node types required.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "pan", label: "Pan", type: "range", default: 0, min: -100, max: 100, step: 1, animatable: true },
    { key: "widthPct", label: "Stereo Width", type: "range", default: 100, min: 0, max: 200, step: 1, unit: "%", animatable: true },
    { key: "swapChannels", label: "Swap L/R", type: "toggle", default: false },
    { key: "monoFold", label: "Mono", type: "toggle", default: false },
    { key: "invertPhaseL", label: "Invert Left Phase", type: "toggle", default: false },
    { key: "invertPhaseR", label: "Invert Right Phase", type: "toggle", default: false },
  ],
    automationTargets: {
    pan: { node: "panner", param: "pan", domain: "linear", transform: "pct" },
    // Gain-compensated M/S (contract §3.7): width scales the side path only.
    widthPct: { node: "sideW", param: "gain", domain: "linear", transform: "pct" },
  },
};

// ═════════════════════════════════════════════════════════════════════════════
// CREATIVE (Phase 5)
// ═════════════════════════════════════════════════════════════════════════════



export const CHANNEL_MIXER: AudioEffectDef = {
  id: "audio-channel-mixer",
  kind: "channel-mixer",
  name: "Channel Mixer",
  category: "spatial",
  description:
    "2×2 channel matrix with per-channel polarity (donor ChannelMixer): each output channel is an arbitrary mix of both inputs (−100…+100%) with an optional phase invert. Expressed as an explicit splitter → four gains → merger graph; inversion is a −1 gain on the channel bus.",
  implementation: "native-webaudio",
  status: "production",
  phase: 5,
  controls: [
    { key: "leftFromLeftPct", label: "Left ← Left", type: "range", default: 100, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "leftFromRightPct", label: "Left ← Right", type: "range", default: 0, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "rightFromLeftPct", label: "Right ← Left", type: "range", default: 0, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "rightFromRightPct", label: "Right ← Right", type: "range", default: 100, min: -100, max: 100, step: 1, unit: "%", animatable: true },
    { key: "invertLeft", label: "Invert Left", type: "toggle", default: false },
    { key: "invertRight", label: "Invert Right", type: "toggle", default: false },
  ],
    automationTargets: {
    leftFromLeftPct: { node: "ll", param: "gain", domain: "linear", transform: "pct" },
    leftFromRightPct: { node: "lr", param: "gain", domain: "linear", transform: "pct" },
    rightFromLeftPct: { node: "rl", param: "gain", domain: "linear", transform: "pct" },
    rightFromRightPct: { node: "rr", param: "gain", domain: "linear", transform: "pct" },
  },
};


/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/special.rs)
 * â€” ambisonics rotator/panner for a stereo pair placed at Â±30Â° (pan / tilt /
 * roll rotation, re-rendered with constant-power panning and rear attenuation),
 * 2026-11-12. The native rack is the execution authority (`ner-audio`).
 */
export const AMBISONICS_PANNER: AudioEffectDef = {
  id: "audio-ambisonics-panner",
  kind: "ambisonics-panner",
  name: "Ambisonics Panner",
  category: "spatial",
  description: "Filmcraft-adopted ambisonics rotator. Rotates the stereo field by pan / tilt / roll degrees and re-renders it in space.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "pan", label: "Pan", type: "range", default: 0, min: -180, max: 180, step: 1, unit: "Â°", animatable: true },
    { key: "tilt", label: "Tilt", type: "range", default: 0, min: -90, max: 90, step: 1, unit: "Â°", animatable: true },
    { key: "roll", label: "Roll", type: "range", default: 0, min: -180, max: 180, step: 1, unit: "Â°", animatable: true },
  ],
  automationTargets: {
    pan: { node: "ambisonics-panner", param: "pan", domain: "linear", transform: "none" },
    tilt: { node: "ambisonics-panner", param: "tilt", domain: "linear", transform: "none" },
    roll: { node: "ambisonics-panner", param: "roll", domain: "linear", transform: "none" },
  },
};

/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/special.rs)
 * â€” binaural renderer: per-ear shadow low-pass (source-angle dependent) +
 * interaural time difference, mixed over the source, 2026-11-12.
 * The native rack is the execution authority (`ner-audio`).
 */
export const BINAURALIZER: AudioEffectDef = {
  id: "audio-binauralizer",
  kind: "binauralizer",
  name: "Binauralizer",
  category: "spatial",
  description: "Filmcraft-adopted binaural renderer. Head model with ITD + per-ear shadow filters; best experienced on headphones.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "angle", label: "Speaker Angle", type: "range", default: 30, min: 0, max: 90, step: 1, unit: "Â°", animatable: true },
    { key: "head_size", label: "Head Size", type: "range", default: 17.5, min: 12, max: 24, step: 0.1, animatable: true, advanced: true },
    { key: "mix", label: "Mix", type: "range", default: 100, min: 0, max: 100, step: 1, unit: "%", animatable: true },
  ],
  automationTargets: {
    angle: { node: "binauralizer", param: "angle", domain: "linear", transform: "none" },
    head_size: { node: "binauralizer", param: "head_size", domain: "linear", transform: "none" },
    mix: { node: "binauralizer", param: "mix", domain: "linear", transform: "none" },
  },
};

