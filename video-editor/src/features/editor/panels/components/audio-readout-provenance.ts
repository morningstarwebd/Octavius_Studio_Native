/**
 * audio-readout-provenance.ts
 * ─────────────────────────────────────────────────────────────
 * Single source of truth for the PROVENANCE of every numeric readout the audio
 * graphs can display. This is the certification contract described in M2C / the
 * provenance rule:
 *
 *   [M]     actual analyser measurement (real signal)
 *   [DSP]   actual processor telemetry (detector / gain-control value)
 *   [model] value calculated from effect parameters (NOT a measurement)
 *
 * The graph renderers MUST build their readouts through this registry (see
 * `pushReadout`), so the set of readouts and their provenance can be certified
 * by tests/audio-readout-provenance.test.ts. A param-derived value must never
 * be declared "M" or "DSP".
 */

export type Provenance = "M" | "DSP" | "model";

export const READOUT_PROVENANCE: Record<string, Provenance> = {
  // ── EQ band energy (measured spectra) ──
  "eq-low": "M",
  "eq-mid": "M",
  "eq-high": "M",

  // ── De-esser (measured sibilance band) ──
  "deesser-sib-in": "M",
  "deesser-sib-out": "M",
  "deesser-sib-delta": "M",

  // ── De-hum (measured harmonic energy) ──
  "dehum-harm": "M",

  // ── Noise reduction (measured noise floor) ──
  "noisered-floor": "M",

  // ── Speech focus (measured speech band) ──
  "speech-band": "M",

  // ── Saturation (measured harmonic spectrum) ──
  "sat-fund": "M",
  "sat-harm": "M",

  // ── Reverb (measured late-window tail) ──
  "reverb-tail": "M",

  // ── Delay (measured echo spacing vs requested time) ──
  "delay-echo": "M",
  "delay-set": "model",

  // ── Time-stretch (measured pitch vs requested speed) ──
  "timestretch-pitch": "M",
  "timestretch-speed": "model",

  // ── Pitch (measured dominant frequencies) ──
  "pitch-in": "M",
  "pitch-out": "M",
  "pitch-delta": "M",

  // ── Stereo (measured field) ──
  "stereo-pan": "M",
  "stereo-corr": "M",
  "stereo-width": "M",

  // ── Effect Boundary (measured input/output) ──
  "boundary-delta": "M",
  "gr-dsp": "DSP",
};

export const PROVENANCE_TAG: Record<Provenance, string> = {
  M: "[M]",
  DSP: "[DSP]",
  model: "[model]",
};
