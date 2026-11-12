/**
 * audio-effects/categories/volume.ts
 */

import type { AudioEffectDef } from "../types";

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
    tailSeconds: () => 0.15,
};

// ═════════════════════════════════════════════════════════════════════════════
// EQ (Phase 2)
// ═════════════════════════════════════════════════════════════════════════════


/**
 * Adopted from Filmcraft (filmcraft-main/crates/audio-dsp/src/effects/channel.rs)
 * â€” per-channel volume (stereo: Left / Right), 2026-11-12.
 * The native rack is the execution authority (`ner-audio`).
 *
 * Filmcraft's six params (L/R/C/LFE/Ls/Rs) round-trip through the Rust
 * engine verbatim; the stereo UI only exposes the two audible channels.
 */
export const CHANNEL_VOLUME: AudioEffectDef = {
  id: "audio-channel-volume",
  kind: "channel-volume",
  name: "Channel Volume",
  category: "volume",
  description: "Filmcraft-adopted per-channel volume. Independent Left/Right gain in dB.",
  implementation: "native-rust",
  status: "production",
  phase: 8,
  controls: [
    { key: "left", label: "Left", type: "range", default: 0, min: -96, max: 24, step: 0.1, unit: "dB", animatable: true },
    { key: "right", label: "Right", type: "range", default: 0, min: -96, max: 24, step: 0.1, unit: "dB", animatable: true },
  ],
  automationTargets: {
    left: { node: "channel-volume", param: "left", domain: "db", transform: "none" },
    right: { node: "channel-volume", param: "right", domain: "db", transform: "none" },
  },
};

