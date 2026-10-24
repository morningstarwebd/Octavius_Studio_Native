/**
 * audio-effects/categories/spatial.ts
 */

import type { AudioEffectDef, AudioEffectControl } from "../types";
import type { AudioChainSpec } from "../../../audio/graph/types";
import type { AutomationBinding } from "../../../audio/automation/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../types";
import { identityChain } from "../../../audio/graph/types";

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
  buildChain: (params) => {
    const mono = pv<boolean>(params, "monoFold", false);
    const swap = pv<boolean>(params, "swapChannels", false);
    const width = pv<number>(params, "widthPct", 100) / 100;

    const nodes: AudioChainSpec["nodes"] = [
      { id: "split", type: "channel-splitter" },
      { id: "invL", type: "gain", params: { gain: pv<boolean>(params, "invertPhaseL", false) ? -1 : 1 } },
      { id: "invR", type: "gain", params: { gain: pv<boolean>(params, "invertPhaseR", false) ? -1 : 1 } },
      { id: "m1", type: "gain", params: { gain: 0.5 } },   // L × ½
      { id: "m2", type: "gain", params: { gain: 0.5 } },   // R × ½
      { id: "mid", type: "gain", params: { gain: 1 } },    // sums m1+m2 → Mid
    ];
    const edges: AudioChainSpec["edges"] = [
      { from: "split", to: "invL", fromChannel: 0 },
      { from: "split", to: "invR", fromChannel: 1 },
      { from: "invL", to: "m1" },
      { from: "invR", to: "m2" },
      { from: "m1", to: "mid" },
      { from: "m2", to: "mid" },
    ];

    let lSources: { id: string; gain?: number }[] = [];
    let rSources: { id: string; gain?: number }[] = [];

    if (mono) {
      // Mono fold-down: both channels receive Mid only.
      lSources = [{ id: "mid" }];
      rSources = [{ id: "mid" }];
    } else {
      // Side = (L−R)/2, scaled by width; negative copy for right recombine.
      nodes.push(
        { id: "s1", type: "gain", params: { gain: 0.5 } },   // L × ½
        { id: "s2", type: "gain", params: { gain: -0.5 } },  // R × −½
        { id: "side", type: "gain", params: { gain: 1 } },   // sums s1+s2 → Side
        { id: "sideW", type: "gain", params: { gain: width } },
        { id: "sideNeg", type: "gain", params: { gain: -1 } },
      );
      edges.push(
        { from: "invL", to: "s1" },
        { from: "invR", to: "s2" },
        { from: "s1", to: "side" },
        { from: "s2", to: "side" },
        { from: "side", to: "sideW" },
        { from: "sideW", to: "sideNeg" },
      );
      lSources = [{ id: "mid" }, { id: "sideW" }];
      rSources = [{ id: "mid" }, { id: "sideNeg" }];
    }

    // Final pan (StereoPanner handles balance law on the recombined stereo).
    nodes.push({ id: "panner", type: "stereo-panner", params: { pan: pv(params, "pan", 0) / 100 } });

    // Swap = cross which sources feed which merger channel.
    const mergeTargets: [typeof lSources, typeof rSources] = swap ? [rSources, lSources] : [lSources, rSources];
    nodes.push({ id: "outMerge", type: "channel-merger" });
    for (const s of mergeTargets[0]) edges.push({ from: s.id, to: "outMerge", toChannel: 0 });
    for (const s of mergeTargets[1]) edges.push({ from: s.id, to: "outMerge", toChannel: 1 });
    edges.push({ from: "outMerge", to: "panner" });

    return { nodes, edges, input: "split", output: "panner" };
  },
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
  buildChain: (params) => {
    const il = pv<boolean>(params, "invertLeft", false) ? -1 : 1;
    const ir = pv<boolean>(params, "invertRight", false) ? -1 : 1;
    return {
      nodes: [
        { id: "split", type: "channel-splitter" },
        { id: "invL", type: "gain", params: { gain: il } },
        { id: "invR", type: "gain", params: { gain: ir } },
        { id: "ll", type: "gain", params: { gain: (il * pv<number>(params, "leftFromLeftPct", 100)) / 100 } },
        { id: "lr", type: "gain", params: { gain: (il * pv<number>(params, "leftFromRightPct", 0)) / 100 } },
        { id: "rl", type: "gain", params: { gain: (ir * pv<number>(params, "rightFromLeftPct", 0)) / 100 } },
        { id: "rr", type: "gain", params: { gain: (ir * pv<number>(params, "rightFromRightPct", 100)) / 100 } },
        { id: "merge", type: "channel-merger" },
      ],
      edges: [
        { from: "split", to: "invL", fromChannel: 0 },
        { from: "split", to: "invR", fromChannel: 1 },
        { from: "invL", to: "ll" },
        { from: "invR", to: "lr" },
        { from: "invL", to: "rl" },
        { from: "invR", to: "rr" },
        { from: "ll", to: "merge", toChannel: 0 },
        { from: "lr", to: "merge", toChannel: 0 },
        { from: "rl", to: "merge", toChannel: 1 },
        { from: "rr", to: "merge", toChannel: 1 },
      ],
      input: "split",
      output: "merge",
    };
  },
  automationTargets: {
    leftFromLeftPct: { node: "ll", param: "gain", domain: "linear", transform: "pct" },
    leftFromRightPct: { node: "lr", param: "gain", domain: "linear", transform: "pct" },
    rightFromLeftPct: { node: "rl", param: "gain", domain: "linear", transform: "pct" },
    rightFromRightPct: { node: "rr", param: "gain", domain: "linear", transform: "pct" },
  },
};
