/**
 * panels/components/audio-effect-graph-math.ts
 * ─────────────────────────────────────────────────────────────
 * Shared DSP math — the frozen formulas from specs/AUDIO_DSP_CONTRACT.md §3.
 * TS side of the contract; mirrored by native-export-runtime/crates/audio/src/dsp.
 * Change control: any edit here requires the Rust mirror + fixtures to update
 * in the same change (§20.4).
 */

/** dB → linear amplitude. Floor at −96 dB to match the legacy registry helper. */
export function dbToGain(db: number): number {
  return Math.pow(10, Math.max(-96, db) / 20);
}

/** Linear amplitude → dB (meters only; floored). */
export function gainToDb(g: number): number {
  return 20 * Math.log10(Math.max(g, 1e-6));
}

/** Amplitude → dB with a −120 dB floor (contract §3.1). */
export function ampToDb(x: number): number {
  return Math.max(-120, 20 * Math.log10(Math.max(Math.abs(x), 1e-12)));
}

/** Perceptual UI mapping (contract §3.2): slider x ∈ [0,1] → value. */
export function logMap(x: number, fmin: number, fmax: number): number {
  return fmin * Math.pow(fmax / fmin, x);
}

/** Inverse perceptual mapping: value → slider x ∈ [0,1]. */
export function logMapInv(v: number, fmin: number, fmax: number): number {
  return Math.log(v / fmin) / Math.log(fmax / fmin);
}

/** Equal-power pan (contract §3.3): p ∈ [−1,1] → per-channel gains. */
export function equalPowerPan(p: number): { l: number; r: number } {
  const clamped = Math.max(-1, Math.min(1, p));
  const theta = ((clamped + 1) * Math.PI) / 4;
  return { l: Math.cos(theta), r: Math.sin(theta) };
}

/** Gain-compensated M/S width (contract §3.7 — the frozen ½ variant). */
export function stereoWidth(l: number, r: number, w: number): { l: number; r: number } {
  const m = (l + r) / 2;
  const s = (l - r) / 2;
  return { l: m + w * s, r: m - w * s };
}

/** One-pole smoothing coefficient for a block of `frames` at `sampleRate` (contract §3.6). */
export function onePoleAlpha(frames: number, sampleRate: number, tauSec: number): number {
  return Math.exp(-frames / (tauSec * sampleRate));
}

export function clamp(v: number, min: number, max: number): number {
  return v < min ? min : v > max ? max : v;
}

// ─── Phase 6: filter response + dynamics transfer (shared with the UI) ──────
// The UI NEVER owns DSP math: the EQ curve and dynamics curves render THROUGH
// these functions — the same parameter semantics and constants the processors
// implement. Mirrors rbj_coeffs in crates/audio/src/dsp.rs.

export type RbjType =
  | "lowpass"
  | "highpass"
  | "bandpass"
  | "lowshelf"
  | "highshelf"
  | "peaking"
  | "notch"
  | "allpass";

export interface RbjCoeffs {
  b0: number; b1: number; b2: number; a1: number; a2: number;
}

/**
 * RBJ cookbook coefficients (dsp.rs rbj_coeffs mirror). Frequency is clamped
 * to [10, 0.45·Nyquist] exactly like the native and node-factory sides.
 */
export function rbjCoeffs(
  type: RbjType,
  freq: number,
  q: number,
  gainDb: number,
  sampleRate: number
): RbjCoeffs {
  const f0 = clamp(freq, 10, sampleRate * 0.45);
  const A = Math.pow(10, gainDb / 40);
  const w0 = (2 * Math.PI * f0) / sampleRate;
  const cw = Math.cos(w0);
  const sw = Math.sin(w0);
  const Q = Math.max(1e-4, q);
  const alpha = sw / (2 * Q);

  let b0: number, b1: number, b2: number, a0: number, a1: number, a2: number;
  switch (type) {
    case "lowpass":
      b0 = (1 - cw) / 2; b1 = 1 - cw; b2 = (1 - cw) / 2;
      a0 = 1 + alpha; a1 = -2 * cw; a2 = 1 - alpha;
      break;
    case "highpass":
      b0 = (1 + cw) / 2; b1 = -(1 + cw); b2 = (1 + cw) / 2;
      a0 = 1 + alpha; a1 = -2 * cw; a2 = 1 - alpha;
      break;
    case "bandpass":
      b0 = alpha; b1 = 0; b2 = -alpha;
      a0 = 1 + alpha; a1 = -2 * cw; a2 = 1 - alpha;
      break;
    case "notch":
      b0 = 1; b1 = -2 * cw; b2 = 1;
      a0 = 1 + alpha; a1 = -2 * cw; a2 = 1 - alpha;
      break;
    case "allpass":
      b0 = 1 - alpha; b1 = -2 * cw; b2 = 1 + alpha;
      a0 = 1 + alpha; a1 = -2 * cw; a2 = 1 - alpha;
      break;
    case "peaking":
      b0 = 1 + alpha * A; b1 = -2 * cw; b2 = 1 - alpha * A;
      a0 = 1 + alpha / A; a1 = -2 * cw; a2 = 1 - alpha / A;
      break;
    case "lowshelf": {
      const sq = 2 * Math.sqrt(A) * sw;
      b0 = A * ((A + 1) - (A - 1) * cw + sq);
      b1 = 2 * A * ((A - 1) - (A + 1) * cw);
      b2 = A * ((A + 1) - (A - 1) * cw - sq);
      a0 = (A + 1) + (A - 1) * cw + sq;
      a1 = -2 * ((A - 1) + (A + 1) * cw);
      a2 = (A + 1) + (A - 1) * cw - sq;
      break;
    }
    case "highshelf": {
      const sq = 2 * Math.sqrt(A) * sw;
      b0 = A * ((A + 1) + (A - 1) * cw + sq);
      b1 = -2 * A * ((A - 1) + (A + 1) * cw);
      b2 = A * ((A + 1) + (A - 1) * cw - sq);
      a0 = (A + 1) - (A - 1) * cw + sq;
      a1 = 2 * ((A - 1) - (A + 1) * cw);
      a2 = (A + 1) - (A - 1) * cw - sq;
      break;
    }
  }
  return { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 };
}

/** |H(e^jω)| in dB for one biquad at `freq` (dsp.rs response mirror). */
export function biquadResponseDb(c: RbjCoeffs, freq: number, sampleRate: number): number {
  const w = (2 * Math.PI * clamp(freq, 10, sampleRate * 0.45)) / sampleRate;
  const cw1 = Math.cos(w);
  const cw2 = Math.cos(2 * w);
  const sw1 = Math.sin(w);
  const sw2 = Math.sin(2 * w);
  const numRe = c.b0 + c.b1 * cw1 + c.b2 * cw2;
  const numIm = -(c.b1 * sw1 + c.b2 * sw2);
  const denRe = 1 + c.a1 * cw1 + c.a2 * cw2;
  const denIm = -(c.a1 * sw1 + c.a2 * sw2);
  const num = Math.hypot(numRe, numIm);
  const den = Math.hypot(denRe, denIm);
  return 20 * Math.log10(Math.max(num / Math.max(den, 1e-12), 1e-9));
}

export interface EqBandSpec {
  type: RbjType;
  freq: number;
  q: number;
  gainDb: number;
}

/** Cascade magnitude response in dB of an EQ band set at `freq`. */
export function eqCascadeResponseDb(
  bands: EqBandSpec[],
  freq: number,
  sampleRate: number
): number {
  let total = 0;
  for (const band of bands) {
    total += biquadResponseDb(rbjCoeffs(band.type, band.freq, band.q, band.gainDb, sampleRate), freq, sampleRate);
  }
  return total;
}

// ─── Dynamics transfer curves (input dB → output dB; graph + docs) ──────────

/** Soft-knee compressor transfer (contract §8 frozen math). */
export function compressorTransferDb(
  inDb: number,
  thresholdDb: number,
  ratio: number,
  kneeDb: number
): number {
  const r = Math.max(1, ratio);
  if (r <= 1) return inDb;
  const kneeStart = thresholdDb - kneeDb / 2;
  const kneeEnd = thresholdDb + kneeDb / 2;
  if (inDb < kneeStart) return inDb;
  if (inDb > kneeEnd) return kneeEnd + (inDb - kneeEnd) / r;
  const t = (inDb - kneeStart) / Math.max(1e-9, kneeEnd - kneeStart);
  const blended = 1 + (1 / r - 1) * t;
  return kneeStart + (inDb - kneeStart) * blended;
}

/** Lookahead limiter transfer: unity below threshold, holds at the ceiling. */
export function limiterTransferDb(inDb: number, thresholdDb: number, ceilingDb: number): number {
  if (inDb <= thresholdDb) return inDb;
  // Detector targets the threshold; hard safety clip holds the ceiling.
  return Math.max(ceilingDb, Math.min(inDb, thresholdDb));
}

/** Downward expander transfer (out = r·in − (r−1)·th below threshold). */
export function expanderTransferDb(inDb: number, thresholdDb: number, ratio: number): number {
  const r = Math.max(1, ratio);
  return inDb < thresholdDb ? r * inDb - (r - 1) * thresholdDb : inDb;
}

/** Noise gate transfer: unity above threshold, Range floor below it. */
export function gateTransferDb(inDb: number, thresholdDb: number, rangeDb: number): number {
  return inDb >= thresholdDb ? inDb : inDb + rangeDb;
}

/**
 * Unified dynamics transfer for the shared DynamicsCurveGraph.
 * `kind` selects the processor family; extra params shape the curve.
 */
export function dynamicsTransferDb(
  kind: "compressor" | "limiter" | "noise-gate" | "expander",
  inDb: number,
  p: { thresholdDb: number; ratio?: number; kneeDb?: number; rangeDb?: number; ceilingDb?: number; inputGainDb?: number; makeupGainDb?: number; mix?: number }
): number {
  const inTrim = p.inputGainDb ?? 0;
  const x = inDb + inTrim;
  let out: number;
  switch (kind) {
    case "compressor": {
      const processed = compressorTransferDb(x, p.thresholdDb, p.ratio ?? 4, p.kneeDb ?? 6) + (p.makeupGainDb ?? 0);
      const mix = (p.mix ?? 100) / 100;
      out = x + mix * (processed - x);
      break;
    }
    case "limiter":
      out = limiterTransferDb(x, p.thresholdDb, p.ceilingDb ?? p.thresholdDb);
      break;
    case "noise-gate":
      out = gateTransferDb(x, p.thresholdDb, p.rangeDb ?? -60);
      break;
    case "expander":
      out = expanderTransferDb(x, p.thresholdDb, p.ratio ?? 2);
      break;
  }
  return out;
}

/** Tube Compressor transfer: soft quadratic knee and progressive tube compression. */
export function tubeCompressorTransferDb(inDb: number, thresholdDb: number, ratio: number): number {
  const r = Math.max(1, ratio);
  if (inDb <= thresholdDb - 5) return inDb;
  if (inDb >= thresholdDb + 5) {
    const excess = inDb - (thresholdDb + 5);
    return thresholdDb + 5 + excess / r;
  }
  // 10 dB quadratic soft knee between (threshold - 5) and (threshold + 5)
  const t = (inDb - (thresholdDb - 5)) / 10;
  const compressionRatio = 1 + (r - 1) * t * t;
  return thresholdDb - 5 + (inDb - (thresholdDb - 5)) / compressionRatio;
}

/** Graphic EQ composite magnitude response for 31 third-octave bands (20 Hz - 20 kHz). */
export function graphicEqResponseDb(
  bandGains: number[],
  freq: number,
  sampleRate: number = 48000
): number {
  const freqs = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0,
    4000.0, 5000.0, 6300.0, 8000.0, 10000.0, 12500.0, 16000.0, 20000.0,
  ];
  const p = Math.pow(2, 1.0 / 3.0);
  const q = Math.sqrt(p) / (p - 1);
  let totalDb = 0;
  for (let i = 0; i < freqs.length; i++) {
    const gain = bandGains[i] ?? 0;
    if (Math.abs(gain) < 0.01) continue;
    const c = rbjCoeffs("peaking", freqs[i], q, gain, sampleRate);
    totalDb += biquadResponseDb(c, freq, sampleRate);
  }
  return totalDb;
}

/** De-hum harmonic notches response curve: dips at baseFreq * 1..N. */
export function deHumResponseDb(
  baseFreq: number,
  harmonics: number,
  reductionDb: number,
  notchQ: number,
  freq: number,
  sampleRate: number = 48000
): number {
  let totalDb = 0;
  for (let h = 1; h <= harmonics; h++) {
    const f0 = baseFreq * h;
    if (f0 > 18000) break;
    // Notch dip depth scaled by reductionDb
    const c = rbjCoeffs("peaking", f0, notchQ, -Math.min(36, reductionDb), sampleRate);
    totalDb += biquadResponseDb(c, freq, sampleRate);
  }
  return totalDb;
}

/** De-Esser sibilance band attenuation curve at target frequency. */
export function deEsserResponseDb(
  freqHz: number,
  reductionDb: number,
  bandwidthOct: number,
  freq: number,
  sampleRate: number = 48000
): number {
  const p = Math.pow(2, bandwidthOct / 2);
  const q = Math.sqrt(p) / Math.max(0.1, p - 1);
  const c = rbjCoeffs("peaking", freqHz, q, reductionDb, sampleRate);
  return biquadResponseDb(c, freq, sampleRate);
}

/** Nonlinear waveshaper saturation curve: input [-1, 1] -> output [-1, 1]. */
export function waveshaperCurve(x: number, drive: number = 1.0): number {
  const d = Math.max(0.1, drive);
  const norm = Math.tanh(d);
  const out = norm > 1e-6 ? Math.tanh(d * x) / norm : x;
  return Math.max(-1.0, Math.min(1.0, out));
}

