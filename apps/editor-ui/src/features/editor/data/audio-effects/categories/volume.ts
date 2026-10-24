/**
 * audio-effects/categories/volume.ts
 */

import type { AudioEffectDef, AudioEffectControl } from "../types";
import type { AudioChainSpec } from "../../../audio/graph/types";
import type { AutomationBinding } from "../../../audio/automation/types";
import { pv, pvBool, series, dbToGain, totalCents } from "../types";
import { identityChain } from "../../../audio/graph/types";

export const AMPLIFY_GAIN: AudioEffectDef = {
  id: "audio-amplify-gain",
  kind: "amplify-gain",
  name: "Amplify / Gain",
  category: "volume",
  description:
    "Boosts or attenuates clip level in dB before other processing. Linked mode applies one GainNode; unlinked routes per-channel gains through an explicit splitter/merger with channel-indexed edges.",
  implementation: "native-webaudio",
  status: "production",
  phase: 1,
  controls: [
    // Linked mode only — with link OFF this slider would be a dead control
    // (the unlinked topology routes per-channel gains instead). Phase 2.
    { key: "gainDb", label: "Linked Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: true } },
    { key: "channelLink", label: "Channel Link", type: "toggle", default: true },
    { key: "leftGainDb", label: "Left Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: false } },
    { key: "rightGainDb", label: "Right Gain", type: "range", default: 0, min: -60, max: 24, step: 0.1, unit: "dB", animatable: true, requires: { channelLink: false } },
  ],
  buildChain: (params) => {
    if (pvBool(params, "channelLink", true)) {
      return series([{ id: "gain", type: "gain", params: { gain: dbToGain(pv<number>(params, "gainDb", 0)) } }]);
    }
    // Explicit channel-index routing: split.out[0]→left gain, split.out[1]→right.
    // The "up" stage is a mono→stereo upmix (explicit 2ch, speakers): without
    // it a MONO source presented silence on splitter output 1 — Right Gain
    // was inaudible and the right output channel died entirely (Phase 2
    // finding). Stereo sources pass the upmix through bit-identically.
    return {
      nodes: [
        { id: "up", type: "gain", params: {
            gain: 1,
            channelCount: 2,
            channelCountMode: "explicit",
            channelInterpretation: "speakers",
        } },
        { id: "split", type: "channel-splitter" },
        { id: "gl", type: "gain", params: { gain: dbToGain(pv<number>(params, "leftGainDb", 0)) } },
        { id: "gr", type: "gain", params: { gain: dbToGain(pv<number>(params, "rightGainDb", 0)) } },
        { id: "merge", type: "channel-merger" },
      ],
      edges: [
        { from: "up", to: "split" },
        { from: "split", to: "gl", fromChannel: 0 },
        { from: "split", to: "gr", fromChannel: 1 },
        { from: "gl", to: "merge", toChannel: 0 },
        { from: "gr", to: "merge", toChannel: 1 },
      ],
      input: "up",
      output: "merge",
    };
  },
  automationTargets: {
    // Linked mode only — unlinked uses the per-channel bindings below.
    gainDb: { node: "gain", param: "gain", domain: "db", transform: "db", requires: { channelLink: true } },
    // Unlinked-mode nodes exist only in the splitter/merger topology — the
    // scheduler skips bindings whose `requires` contract is unmet.
    leftGainDb: { node: "gl", param: "gain", domain: "db", transform: "db", requires: { channelLink: false } },
    rightGainDb: { node: "gr", param: "gain", domain: "db", transform: "db", requires: { channelLink: false } },
  },
};

export const PEAK_NORMALIZE: AudioEffectDef = {
  id: "audio-normalize",
  kind: "normalize",
  name: "Normalize (Peak)",
  category: "volume",
  description:
    "One-shot measurement + fixed makeup gain. The runtime measures the decoded buffer with measurePeak(), stores __measuredPeakDb, and computeNormalizeGain() derives the static gain honoring BOTH boost and cut limits and the channel-link policy.",
  implementation: "native-webaudio",
  status: "production",
  phase: 1,
  controls: [
    { key: "targetPeakDb", label: "Target Peak", type: "range", default: -1, min: -24, max: 0, step: 0.1, unit: "dBFS" },
    { key: "maxBoostDb", label: "Max Boost", type: "range", default: 24, min: 0, max: 36, step: 0.5, unit: "dB", advanced: true },
    { key: "maxCutDb", label: "Max Cut", type: "range", default: 36, min: 6, max: 60, step: 1, unit: "dB", advanced: true },
    { key: "normalizeChannelsTogether", label: "Normalize Channels Together", type: "toggle", default: true, advanced: true },
  ],
  buildChain: (params) => {
    // Gain mirrors computeNormalizeGain; the runtime recomputes from the live
    // buffer measurement (peak L/R, or a single peak for linked mode) before
    // compiling. Honors BOTH boost and cut limits and the channel-link policy.
    const target = pv<number>(params, "targetPeakDb", -1);
    const maxBoost = pv<number>(params, "maxBoostDb", 24);
    const maxCut = pv<number>(params, "maxCutDb", 36);
    const measured = pv<number>(params, "__measuredPeakDb", -6);
    const linked = pv<boolean>(params, "normalizeChannelsTogether", true);

    if (linked) {
      const raw = target - measured;
      const gainDb = Math.max(-maxCut, Math.min(maxBoost, raw));
      return series([{ id: "gain", type: "gain", params: { gain: dbToGain(gainDb) } }]);
    }

    // Unlinked: independent per-channel gains from independent measurements.
    const mL = pv<number>(params, "__measuredPeakL", measured);
    const mR = pv<number>(params, "__measuredPeakR", measured);
    const gL = Math.max(-maxCut, Math.min(maxBoost, target - mL));
    const gR = Math.max(-maxCut, Math.min(maxBoost, target - mR));
    return {
      nodes: [
        { id: "split", type: "channel-splitter" },
        { id: "gl", type: "gain", params: { gain: dbToGain(gL) } },
        { id: "gr", type: "gain", params: { gain: dbToGain(gR) } },
        { id: "merge", type: "channel-merger" },
      ],
      edges: [
        { from: "split", to: "gl", fromChannel: 0 },
        { from: "split", to: "gr", fromChannel: 1 },
        { from: "gl", to: "merge", toChannel: 0 },
        { from: "gr", to: "merge", toChannel: 1 },
      ],
      input: "split",
      output: "merge",
    };
  },
};

export const LOUDNESS_NORMALIZE: AudioEffectDef = {
  id: "audio-loudness-normalize",
  kind: "loudness-normalize",
  name: "Loudness Normalize (LUFS)",
  category: "volume",
  description:
    "BS.1770 / EBU R128 loudness normalization. Host-side two-pass: (1) measure integrated-LUFS of the source via K-weighting + channel weighting + absolute/relative gating, (2) apply target gain, (3) measure true-peak and re-apply makeup if ceiling is exceeded (up to 3 iterations). When the limiter engages, the final integrated-LUFS may land SHORT of target — this is the standard tradeoff in broadcast loudness processing. The chain system supplies __measuredLufs to buildChain from the host's measurement; if missing, defaults to -18 LUFS and the effect behaves as a static gain (legacy preview behavior).",
  implementation: "wasm",
  status: "production",
  phase: 7,
  controls: [
    { key: "targetLufs", label: "Target Loudness", type: "range", default: -14, min: -36, max: -8, step: 0.5, unit: "LUFS" },
    { key: "truePeakCeiling", label: "True Peak Ceiling", type: "range", default: -1, min: -9, max: 0, step: 0.1, unit: "dBTP" },
  ],
  buildChain: (params) => {
    const measured = pv<number>(params, "__measuredLufs", -18);
    const diff = pv<number>(params, "targetLufs", -14) - measured;
    return series([
      { id: "gain", type: "gain", params: { gain: dbToGain(diff) } },
      // Safety stage: only ever attenuates peaks above ceiling.
      { id: "limiter", type: "worklet", params: {
          processor: "limiter-processor",
          thresholdDb: pv<number>(params, "truePeakCeiling", -1),
          ceilingDb: pv<number>(params, "truePeakCeiling", -1),
          lookaheadMs: 2.5,
          releaseMs: 50,
      } },
    ]);
  },
  tailSeconds: () => 0.15,
};

// ═════════════════════════════════════════════════════════════════════════════
// EQ (Phase 2)
// ═════════════════════════════════════════════════════════════════════════════
