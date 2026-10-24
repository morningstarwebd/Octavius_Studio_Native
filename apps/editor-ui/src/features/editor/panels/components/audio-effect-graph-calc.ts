import type { AppliedEffectLike } from "../../audio/measure/source-measure";
import { measurePeak, measureLufs } from "../../audio/measure/analyze";
const FMAX = 20000;
/**
 * panels/components/audio-effect-graph-calc.ts
 * Pure signal math, transfer curve builders, buffer peaks, and spectral analysis
 * helpers for audio effect graph renderers.
 */

import { engineStore } from "../../engine/engine-core";
import { isAudioEffectChainable, isAudioEffectLive } from "../../data/audio-effects";
import type { EqBandSpec, RbjType } from "../../audio/dsp/math";

export interface BiquadConfig {
  type: BiquadFilterType;
  frequency: number;
  gainDb?: number;
  q?: number;
}

let eqCtxPromise: Promise<OfflineAudioContext> | null = null;
function getEqMeasureContext(): Promise<OfflineAudioContext> {
  if (!eqCtxPromise) eqCtxPromise = Promise.resolve(new OfflineAudioContext(1, 128, 48000));
  return eqCtxPromise;
}



async function measureResponse(
  configs: BiquadConfig[]
): Promise<{ freqs: Float32Array; totalDb: Float32Array } | null> {
  const points = 256;
  const freqs = new Float32Array(points);
  for (let i = 0; i < points; i++) freqs[i] = 20 * Math.pow(1000, i / (points - 1));
  const totalMag = new Float32Array(points).fill(1);
  try {
    const ctx = await getEqMeasureContext();
    for (const cfg of configs) {
      const f = ctx.createBiquadFilter();
      f.type = cfg.type;
      f.frequency.value = Math.max(10, Math.min(23900, cfg.frequency));
      if (cfg.gainDb !== undefined && ["lowshelf", "highshelf", "peaking"].includes(cfg.type)) {
        f.gain.value = cfg.gainDb;
      }
      if (cfg.q !== undefined) f.Q.value = cfg.q;
      const mag = new Float32Array(points);
      const phase = new Float32Array(points);
      f.getFrequencyResponse(freqs, mag, phase);
      for (let i = 0; i < points; i++) totalMag[i] *= mag[i];
    }
  } catch {
    return null;
  }
  const totalDb = new Float32Array(points);
  for (let i = 0; i < points; i++) totalDb[i] = 20 * Math.log10(Math.max(totalMag[i], 1e-6));
  return { freqs, totalDb };
}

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
  return [];
}



function compressorTransfer(inDb: number, thresholdDb: number, ratio: number, kneeDb: number): number {
  if (ratio <= 1) return inDb;
  const kneeStart = thresholdDb - kneeDb / 2;
  const kneeEnd = thresholdDb + kneeDb / 2;
  if (inDb < kneeStart) return inDb;
  if (inDb > kneeEnd) return kneeEnd + (inDb - kneeEnd) / ratio;
  const t = (inDb - kneeStart) / Math.max(1e-9, kneeEnd - kneeStart);
  const blended = 1 + (1 / ratio - 1) * t;
  return kneeStart + (inDb - kneeStart) * blended;
}

/** Build the model transfer curve points for dynamics effects. */
function buildTransfer(
  kind: string,
  params: Record<string, any>
): { pts: { x: number; y: number }[]; thresholdX: number | null } {
  const RANGE = 60;
  const num = (k: string, fb: number) => (typeof params[k] === "number" ? params[k] : fb);
  const toX = (db: number) => (db + RANGE) / RANGE;
  const toY = (outDb: number) => 1 - (outDb + RANGE) / RANGE;
  const pts: { x: number; y: number }[] = [];
  let thresholdX: number | null = null;

  if (kind === "limiter") {
    const ceiling = num("ceilingDb", -1);
    thresholdX = toX(ceiling);
    for (let i = 0; i <= 120; i++) {
      const inDb = -RANGE + (i / 120) * RANGE;
      pts.push({ x: toX(inDb), y: toY(inDb <= ceiling ? inDb : Math.max(-RANGE, ceiling)) });
    }
  } else if (kind === "expander") {
    const threshold = num("thresholdDb", -40);
    const ratio = num("ratio", 2);
    thresholdX = toX(threshold);
    for (let i = 0; i <= 120; i++) {
      const inDb = -RANGE + (i / 120) * RANGE;
      // Expanders REDUCE gain below threshold (signal gets quieter).
      const out = inDb < threshold ? threshold - (threshold - inDb) * ratio : inDb;
      pts.push({ x: toX(inDb), y: toY(out) });
    }
  } else {
    // compressor
    const th = num("thresholdDb", -18);
    const ratio = num("ratio", 4);
    const knee = num("kneeDb", 6);
    const inTrim = num("inputGainDb", 0);
    const makeup = num("makeupGainDb", 0);
    const mix = num("mix", 100) / 100;
    thresholdX = toX(th + inTrim);
    for (let i = 0; i <= 120; i++) {
      const inDb = -RANGE + (i / 120) * RANGE;
      const processed = compressorTransfer(inDb + inTrim, th, ratio, knee) + makeup;
      const mixed = inDb + inTrim + mix * (processed - (inDb + inTrim));
      pts.push({ x: toX(inDb), y: toY(Math.max(-RANGE - 12, Math.min(RANGE, mixed))) });
    }
  }
  return { pts, thresholdX };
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
// analyser) or MODEL (parameter-derived). The UI must never present a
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



/** Downsample an AudioBuffer into per-column min/max peak pairs. */
function bufferToPeaks(buf: AudioBuffer, columns: number): Float32Array {
  const out = new Float32Array(columns * 2);
  const chans = buf.numberOfChannels;
  const len = buf.length;
  const per = Math.max(1, Math.floor(len / columns));
  for (let c = 0; c < columns; c++) {
    let min = 0, max = 0;
    const start = c * per;
    const end = Math.min(len, start + per);
    for (let ch = 0; ch < chans; ch++) {
      const d = buf.getChannelData(ch);
      for (let i = start; i < end; i++) {
        const v = d[i];
        if (v < min) min = v;
        if (v > max) max = v;
      }
    }
    out[c * 2] = min;
    out[c * 2 + 1] = max;
  }
  return out;
}



function fullRackEffects(
  clipId: string | undefined,
  effectId: string | undefined,
  kind: string,
  params: Record<string, any>
): AppliedEffectLike[] {
  let live: AppliedEffectLike[] = [];
  try {
    const clip = (engineStore.getState() as { clips?: Record<string, { appliedEffects?: AppliedEffectLike[] }> })
      .clips?.[clipId ?? ""];
    live = (clip?.appliedEffects ?? []).filter(
      (e) => e.enabled !== false && isAudioEffectLive(e.kind) && isAudioEffectChainable(e.kind)
    );
  } catch {
    live = [];
  }
  const list = live.map((e) =>
    (effectId ? e.id === effectId : e.kind === kind) ? { ...e, params } : e
  );
  if (list.length === 0) return [{ id: `wf-${kind}`, kind, params }];
  return list;
}

/**
 * Exact numeric readouts for the waveform card, MEASURED from the actual
 * source + rendered buffers (the same data the graph draws). The UI never
 * invents a number: silence/unknown renders as "—".
 */
function exactValueLines(
  kind: string,
  params: Record<string, any>,
  source: AudioBuffer,
  rendered: AudioBuffer
): string[] {
  const fmt = (d: number | null, unit: string, signed = false) =>
    d == null || !Number.isFinite(d)
      ? `— ${unit}`
      : `${signed && d >= 0 ? "+" : ""}${d.toFixed(1)} ${unit}`;
  const srcPeak = measurePeak(source).peakDb;
  const outPeak = measurePeak(rendered).peakDb;
  const outPeakS = Number.isFinite(outPeak) ? outPeak : null;
  if (kind === "loudness-normalize") {
    const target = typeof params.targetLufs === "number" ? params.targetLufs : null;
    const outLufs = measureLufs(rendered, rendered.sampleRate).loudnessLufs;
    return [
      `TGT ${fmt(target, "LUFS")}`,
      `OUT ${fmt(Number.isFinite(outLufs) ? outLufs : null, "LUFS")}`,
      `PEAK ${fmt(outPeakS, "dBFS")}`,
    ];
  }
  // normalize (peak)
  const target = typeof params.targetPeakDb === "number" ? params.targetPeakDb : null;
  const gain =
    Number.isFinite(srcPeak) && Number.isFinite(outPeak) ? outPeak - srcPeak : null;
  return [
    `TGT ${fmt(target, "dBFS")}`,
    `PEAK ${fmt(outPeakS, "dBFS")}`,
    `Δ ${fmt(gain, "dB", true)}`,
  ];
}

/** Resolve the current clip's source URL from the engine store. */
function getClipSourceUrl(clipId: string | undefined): string | null {
  if (!clipId) return null;
  try {
    const clip = engineStore.getState().clips?.[clipId];
    const url = (clip as unknown as { details?: { src?: string } })?.details?.src;
    return typeof url === "string" ? url : null;
  } catch {
    return null;
  }
}

/**
 * Render an effect ARRAY (a full rack or a single stage) over a source buffer
 * in the given OFFLINE context and return the rendered AudioBuffer. The
 * context MUST be an OfflineAudioContext — the live mixer context cannot
 * startRendering. compileClipEffects injects `__measuredPeakDb` /
 * `__measuredLufs` from `sourceBuffer` for measurement-driven kinds
 * (clip-effects.ts:136-160), so the output is measurement-exact without any
 * pre-measurement here.
 */
async function renderEffectToBuffer(
  ctx: OfflineAudioContext,
  source: AudioBuffer,
  effects: AppliedEffectLike[]
): Promise<AudioBuffer> {
  const { compileClipEffects } = await import("../../audio/graph/clip-effects");
  const result = await compileClipEffects(ctx, effects, { sourceBuffer: source });
  const src = ctx.createBufferSource();
  src.buffer = source;
  if (result.chain) {
    src.connect(result.chain.input);
    result.chain.output.connect(ctx.destination);
  } else {
    src.connect(ctx.destination);
  }
  src.start();
  return ctx.startRendering();
}


// ─── M4: Spectrogram (history ring buffer + freeze + zoom) ────────────────────



function dbToColor(db: number, minDb: number, maxDb: number): string {
  const v = Math.max(0, Math.min(1, (db - minDb) / (maxDb - minDb)));
  // simple perceptual ramp: dark → blue → cyan → green → yellow
  const r = Math.round(Math.min(1, Math.max(0, v * 1.6 - 0.6)) * 255);
  const g = Math.round(Math.min(1, v * 1.4) * 255);
  const b = Math.round((1 - Math.min(1, v * 1.8)) * 200 + 30);
  return `rgb(${r},${g},${b})`;
}



function configsToBands(configs: BiquadConfig[], sampleRate: number): EqBandSpec[] {
  return configs.map((c) => ({
    type: c.type as RbjType,
    freq: c.frequency,
    q: c.q ?? 1,
    gainDb: c.gainDb ?? 0,
  }));
}

export const SAMPLE_RATE = 48000;

/**
 * A. EqCurveGraph — the ACTUAL filter response, computed by the shared RBJ
 * math (dsp/math.ts), never an artistic representation. Full viewport:
 * 20 Hz–20 kHz log axis, fixed ±18 dB, gridlines, min 220 px (expandable to
 * 360 px) — never clipped. Optional live-spectrum underlay (toggle, OFF by
 * default) clearly labeled as the measured signal.
 */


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

/**
 * B. DynamicsCurveGraph — the ACTUAL input→output transfer, computed by the
 * shared dynamics math (dsp/math.ts). Per-effect telemetry GR + gate
 * OPEN/CLOSED state layered on top (measured, effect-scoped).
 */


export {
  renderEffectToBuffer,
  getEqMeasureContext,
  measureResponse,
  collectEqConfigs,
  compressorTransfer,
  buildTransfer,
  dominantFreq,
  bandMeanDb,
  harmonicBandDb,
  peakSpacingMs,
  bufferToPeaks,
  fullRackEffects,
  exactValueLines,
  getClipSourceUrl,
  dbToColor,
  configsToBands,
  normalizeSpecToWave
};
