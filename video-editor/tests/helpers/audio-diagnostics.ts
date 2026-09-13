/**
 * tests/helpers/audio-diagnostics.ts
 * ─────────────────────────────────────────────────────────────────────────────
 * Phase 0 instrumentation (specs plan, reviewer §19): per-buffer signal
 * statistics used to classify a "dead audio" failure as
 *
 *   A — valid silence       (finite samples, level at/below the effect's floor)
 *   B — invalid numeric state (NaN / ±Inf present, or latched downstream)
 *   C — lifecycle failure   (stage stops producing / graph disconnected)
 *
 * These are pure functions — no AudioContext required — so every Node test
 * can classify real processor output objectively instead of by ear.
 */

export interface BufferDiag {
  /** Highest |sample| across all channels. */
  peak: number;
  /** peak in dBFS (−Infinity for digital silence). */
  peakDb: number;
  /** RMS across all channels (0 for silence). */
  rms: number;
  /** Number of samples that are exactly 0. */
  zeroCount: number;
  /** Number of NaN samples. */
  nanCount: number;
  /** Number of ±Infinity samples. */
  infCount: number;
  /** Total samples across all channels. */
  total: number;
}

export function diagBuffer(channels: Float32Array[]): BufferDiag {
  let peak = 0;
  let sumSq = 0;
  let zero = 0;
  let nan = 0;
  let inf = 0;
  let total = 0;
  for (const ch of channels) {
    for (let i = 0; i < ch.length; i++) {
      const v = ch[i];
      total++;
      const a = Math.abs(v);
      if (Number.isNaN(v)) {
        nan++;
        continue;
      }
      if (!Number.isFinite(v)) {
        inf++;
        continue;
      }
      if (a > peak) peak = a;
      if (v === 0) zero++;
      sumSq += v * v;
    }
  }
  return {
    peak,
    peakDb: peak > 0 ? 20 * Math.log10(peak) : -Infinity,
    rms: total > 0 ? Math.sqrt(sumSq / total) : 0,
    zeroCount: zero,
    nanCount: nan,
    infCount: inf,
    total,
  };
}

/** Classification of a rendered buffer per the A/B/C taxonomy. */
export type SilenceClass =
  | "digital-silence" // all zeros (A)
  | "floor-silence" // finite, at/below a noise-floor threshold (A)
  | "signal" // finite, audible level
  | "non-finite" // NaN and/or Inf present (B)
  | "empty"; // zero-length output (C)

export function classify(d: BufferDiag, floorDb = -80): SilenceClass {
  if (d.total === 0) return "empty";
  if (d.nanCount > 0 || d.infCount > 0) return "non-finite";
  if (d.peak === 0) return "digital-silence";
  if (d.peakDb <= floorDb) return "floor-silence";
  return "signal";
}

/** Deterministic stereo sine fixture. */
export function sineBuffer(
  seconds: number,
  amp: number,
  freq = 440,
  sampleRate = 48000
): { l: Float32Array; r: Float32Array } {
  const n = Math.round(seconds * sampleRate);
  const l = new Float32Array(n);
  const r = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const v = amp * Math.sin((2 * Math.PI * freq * i) / sampleRate);
    l[i] = v;
    r[i] = v;
  }
  return { l, r };
}
