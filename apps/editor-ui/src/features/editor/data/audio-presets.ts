/**
 * data/audio-presets.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase B (reviewer): a small number of intent-based presets. Selecting one
 * simply POPULATES THE EXISTING PARAMETERS of the effect — no new DSP pathway,
 * no second engine. Every key below is an existing AudioEffectControl key with
 * values inside that control's declared range (enforced by test).
 *
 * Values lean on the defaults the reviewer validated against Audacity and on
 * broadcast-conventional starting points. Presets are learning aids: the card
 * shows exactly which parameters a preset set.
 */

export interface AudioEffectPreset {
  id: string;
  name: string;
  /** Existing effect params only (no new keys, no new DSP). */
  params: Record<string, number | string | boolean>;
}

export const AUDIO_PRESETS: Record<string, AudioEffectPreset[]> = {
  compressor: [
    {
      id: "gentle-voice",
      name: "Gentle Voice",
      params: { thresholdDb: -18, ratio: 2, attackMs: 10, releaseMs: 120, kneeDb: 6, makeupGainDb: 0, inputGainDb: 0, mix: 100 },
    },
    {
      id: "strong-voice",
      name: "Strong Voice Control",
      params: { thresholdDb: -24, ratio: 4, attackMs: 5, releaseMs: 80, kneeDb: 6, makeupGainDb: 3, inputGainDb: 0, mix: 100 },
    },
    {
      id: "music-glue",
      name: "Music Glue",
      params: { thresholdDb: -14, ratio: 2, attackMs: 25, releaseMs: 250, kneeDb: 12, makeupGainDb: 0, inputGainDb: 0, mix: 100 },
    },
    {
      id: "broadcast",
      name: "Broadcast",
      params: { thresholdDb: -20, ratio: 6, attackMs: 3, releaseMs: 60, kneeDb: 3, makeupGainDb: 4, inputGainDb: 0, mix: 100 },
    },
  ],
  limiter: [
    {
      id: "broadcast-safety",
      name: "Broadcast Safety",
      params: { ceilingDb: -2, thresholdDb: -3, releaseMs: 100, lookaheadMs: 5, outputGainDb: 0 },
    },
    {
      id: "loud-master",
      name: "Loud Master",
      params: { ceilingDb: -1, thresholdDb: -6, releaseMs: 50, lookaheadMs: 2.5, outputGainDb: 0 },
    },
  ],
  "noise-gate": [
    {
      id: "room-noise",
      name: "Room Noise",
      params: { thresholdDb: -50, rangeDb: -40, attackMs: 5, holdMs: 50, releaseMs: 150, hysteresisDb: 3 },
    },
    {
      id: "hard-isolation",
      name: "Hard Isolation",
      params: { thresholdDb: -38, rangeDb: -80, attackMs: 1, holdMs: 120, releaseMs: 60, hysteresisDb: 6 },
    },
  ],
};

export function getAudioPresets(kind: string): AudioEffectPreset[] {
  return AUDIO_PRESETS[kind] ?? [];
}
