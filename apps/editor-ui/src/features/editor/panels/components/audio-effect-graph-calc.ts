/**
 * panels/components/audio-effect-graph-calc.ts
 *
 * Pure signal math, transfer-curve builders, and spectral analysis helpers for
 * audio effect graph renderers.
 *
 * There is NO Web Audio here: no OfflineAudioContext, no decode, no
 * rendering. The measured signal comes from the native engine through
 * `audioAnalysisEngine` / `sessionClipPreview`; this module only reshapes the
 * numbers for drawing and exact readouts.
 */

import type {
  NativeClipPreview,
  NativeWaveColumn,
} from "../../bridge/native-audio-transport";
import type { EqBandSpec, RbjType } from "./audio-effect-graph-math";

const FMAX = 20000;

export interface BiquadConfig {
  type: BiquadFilterType;
  frequency: number;
  gainDb?: number;
  q?: number;
}

/**
 * Resolve the EQ band set a kind/params pair describes.
 * Pure parameter mapping — the response is computed by dsp/math.ts.
 */
function collectEqConfigs(kind: string, params: Record<string, any>): BiquadConfig[] {
  const num = (k: string, fb: number) => (typeof params[k] === "number" ? params[k] : fb);
  const bool = (k: string, fb: boolean) => (typeof params[k] === "boolean" ? params[k] : fb);
  if (kind === "bass-treble") {
    return [
      { type: "lowshelf", frequency: num("bassFreq", 120), gainDb: num("bassGain", 0) },
      { type: "highshelf", frequency: num("trebleFreq", 8000), gainDb: num("trebleGain", 0) },
    ];
  }
  if (kind === "parametric-eq") {
    const out: BiquadConfig[] = [];
    if (bool("hpfEnable", true)) out.push({ type: "highpass", frequency: num("hpfFreq", 80), q: num("hpfQ", 0.7) });
    const bandTypes: Record<string, BiquadFilterType> = {
      lowShelf: "lowshelf", band1: "peaking", band2: "peaking", band3: "peaking", band4: "peaking", highShelf: "highshelf",
    };
    for (const [prefix, fallbackType] of Object.entries(bandTypes)) {
      if (!bool(`${prefix}Enable`, false)) continue;
      const t = (params[`${prefix}Type`] as BiquadFilterType) || fallbackType;
      const cfg: BiquadConfig = { type: t, frequency: num(`${prefix}Freq`, 1000) };
      if (["lowshelf", "highshelf", "peaking"].includes(t)) cfg.gainDb = num(`${prefix}Gain`, 0);
      if (t !== "lowshelf" && t !== "highshelf") cfg.q = num(`${prefix}Q`, 1);
      out.push(cfg);
    }
    return out;
  }
  if (kind === "standalone-filter") {
    const mode = String(params.mode ?? "0");
    const type: BiquadFilterType =
      mode === "1" ? "highpass" : mode === "2" ? "bandpass" : mode === "3" ? "notch" : "lowpass";
    const freq = num("cutoffHz", 1000);
    const q = num("q", 0.7071);
    const slope = String(params.slopeDb ?? "12");
    const count = slope === "24" ? 2 : 1;
    const out: BiquadConfig[] = [];
    for (let i = 0; i < count; i++) {
      out.push({ type, frequency: freq, q });
    }
    return out;
  }
  if (kind === "scientific-filter") {
    const mode = String(params.mode ?? "lowpass");
    const type: BiquadFilterType =
      mode === "highpass" ? "highpass" : mode === "bandpass" ? "bandpass" : mode === "notch" ? "notch" : "lowpass";
    const freq = num("cutoffHz", 1000);
    const order = Math.min(12, Math.max(1, Math.round(num("order", 4))));
    const count = Math.ceil(order / 2);
    const out: BiquadConfig[] = [];
    for (let i = 0; i < count; i++) {
      out.push({ type, frequency: freq, q: 0.7071 + i * 0.2 });
    }
    return out;
  }
  if (kind === "fft-filter") {
    return [
      { type: "lowshelf", frequency: 500, gainDb: num("lowGainDb", 0) },
      { type: "peaking", frequency: 1500, gainDb: num("midGainDb", 0), q: 0.8 },
      { type: "highshelf", frequency: 4000, gainDb: num("highGainDb", 0) },
    ];
  }
  return [];
}

function dominantFreq(spec: Float32Array | null, binCount: number, fftSize: number, sr: number): number | null {
  if (!spec) return null;
  let max = -Infinity;
  let bi = -1;
  // ignore the very lowest bins (DC / rumble) for a meaningful fundamental
  for (let i = 2; i < binCount; i++) {
    if (spec[i] > max) {
      max = spec[i];
      bi = i;
    }
  }
  if (bi < 0 || max <= -Infinity) return null;
  return (bi * sr) / fftSize;
}

// ─── M2C: measured-metric helpers (all read from the REAL spectrum/waveform) ──
// Provenance is explicit: every value shown is either MEASURED (from the
// native tap) or MODEL (parameter-derived). The UI must never present a
// parameter-derived value as a measurement.

function bandMeanDb(
  spec: Float32Array | null,
  binCount: number,
  fftSize: number,
  sr: number,
  f1: number,
  f2: number
): number | null {
  if (!spec) return null;
  const b0 = Math.max(0, Math.min(binCount - 1, Math.floor((f1 * fftSize) / sr)));
  const b1 = Math.max(0, Math.min(binCount - 1, Math.ceil((f2 * fftSize) / sr)));
  if (b1 < b0) return null;
  let sum = 0;
  let n = 0;
  for (let b = b0; b <= b1; b++) {
    sum += spec[b];
    n++;
  }
  if (!n) return null;
  const avg = sum / n;
  return isFinite(avg) ? avg : null;
}

/** Energy (dB) around a harmonic multiple of f0. */
function harmonicBandDb(
  spec: Float32Array | null,
  binCount: number,
  fftSize: number,
  sr: number,
  f0: number,
  mult: number
): number | null {
  if (!f0 || f0 <= 0) return null;
  const center = f0 * mult;
  if (center > FMAX) return null;
  return bandMeanDb(spec, binCount, fftSize, sr, center * 0.92, center * 1.08);
}

/** Median spacing (ms) between rectified-peak repetitions — the measured delay
 *  echo period. Cheap O(n) peak detection on the time-domain signal. */
function peakSpacingMs(wave: Float32Array | null, sr: number): number | null {
  if (!wave || sr <= 0) return null;
  const n = wave.length;
  let max = 0;
  for (let i = 0; i < n; i++) {
    const a = Math.abs(wave[i]);
    if (a > max) max = a;
  }
  if (max <= 1e-4) return null;
  const thr = max * 0.15;
  const peaks: number[] = [];
  for (let i = 1; i < n - 1; i++) {
    const a = Math.abs(wave[i]);
    if (a > thr && a >= Math.abs(wave[i - 1]) && a >= Math.abs(wave[i + 1])) peaks.push(i);
  }
  if (peaks.length < 3) return null;
  const diffs: number[] = [];
  for (let i = 1; i < peaks.length; i++) diffs.push(peaks[i] - peaks[i - 1]);
  diffs.sort((p, q) => p - q);
  const med = diffs[Math.floor(diffs.length / 2)];
  return (med / sr) * 1000;
}

/**
 * Exact numeric readouts for the post-effect waveform card, measured by the
 * NATIVE engine (`session_clip_preview`). The UI never invents a number:
 * silence/unknown renders as "—".
 */
function exactValueLinesFromNative(
  kind: string,
  params: Record<string, any>,
  preview: NativeClipPreview
): string[] {
  const fmt = (d: number | null, unit: string, signed = false) =>
    d == null || !Number.isFinite(d)
      ? `— ${unit}`
      : `${signed && d >= 0 ? "+" : ""}${d.toFixed(1)} ${unit}`;
  const finite = (v: number | null | undefined): number | null =>
    typeof v === "number" && Number.isFinite(v) ? v : null;

  const outPeak = finite(preview.outputPeakDb);
  if (kind === "loudness-normalize") {
    const target = typeof params.targetLufs === "number" ? params.targetLufs : null;
    return [
      `TGT ${fmt(target, "LUFS")}`,
      `OUT ${fmt(finite(preview.outputLufs), "LUFS")}`,
      `PEAK ${fmt(outPeak, "dBFS")}`,
    ];
  }
  // normalize (peak)
  const target = typeof params.targetPeakDb === "number" ? params.targetPeakDb : null;
  const srcPeak = finite(preview.sourcePeakDb);
  const gain = srcPeak != null && outPeak != null ? outPeak - srcPeak : null;
  return [
    `TGT ${fmt(target, "dBFS")}`,
    `PEAK ${fmt(outPeak, "dBFS")}`,
    `Δ ${fmt(gain, "dB", true)}`,
  ];
}

/** Interleave native `[min,max]` columns into the graph's peak buffer. */
function peaksFromColumns(columns: NativeWaveColumn[] | null | undefined): Float32Array {
  if (!columns || columns.length === 0) return new Float32Array(0);
  const out = new Float32Array(columns.length * 2);
  for (let i = 0; i < columns.length; i++) {
    out[i * 2] = columns[i][0];
    out[i * 2 + 1] = columns[i][1];
  }
  return out;
}

function dbToColor(db: number, minDb: number, maxDb: number): string {
  const v = Math.max(0, Math.min(1, (db - minDb) / (maxDb - minDb)));
  // simple perceptual ramp: dark → blue → cyan → green → yellow
  const r = Math.round(Math.min(1, Math.max(0, v * 1.6 - 0.6)) * 255);
  const g = Math.round(Math.min(1, v * 1.4) * 255);
  const b = Math.round((1 - Math.min(1, v * 1.8)) * 200 + 30);
  return `rgb(${r},${g},${b})`;
}

function configsToBands(configs: BiquadConfig[], sampleRate: number): EqBandSpec[] {
  void sampleRate;
  return configs.map((c) => ({
    type: c.type as RbjType,
    freq: c.frequency,
    q: c.q ?? 1,
    gainDb: c.gainDb ?? 0,
  }));
}

export const SAMPLE_RATE = 48000;

function normalizeSpecToWave(spec: Float32Array): Float32Array {
  const out = new Float32Array(spec.length);
  let min = Infinity;
  let max = -Infinity;
  for (let i = 0; i < spec.length; i++) {
    if (spec[i] < min) min = spec[i];
    if (spec[i] > max) max = spec[i];
  }
  const span = Math.max(1e-6, max - min);
  for (let i = 0; i < spec.length; i++) {
    out[i] = ((spec[i] - min) / span) * 2 - 1;
  }
  return out;
}

export {
  collectEqConfigs,
  dominantFreq,
  bandMeanDb,
  harmonicBandDb,
  peakSpacingMs,
  peaksFromColumns,
  exactValueLinesFromNative,
  dbToColor,
  configsToBands,
  normalizeSpecToWave,
};