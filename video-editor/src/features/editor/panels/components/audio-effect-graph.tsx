"use client";

/**
 * panels/components/audio-effect-graph.tsx
 * ─────────────────────────────────────────────────────────────────────────────
 * Effect visualizations, Phase 6 (Audacity model): ONLY four shared graph
 * components exist (effect-visualization.ts is the frozen table) —
 *
 *   A. EqCurveGraphV2      — Parametric EQ (full), Bass & Treble (compact)
 *   B. DynamicsCurveGraphV2— Compressor / Limiter / Gate / Expander
 *   C. localWaveform       — De-Click
 *   D. spectralPreview     — Noise Reduction (collapsed), spectrum-analyzer
 *
 * Everything else is numeric readouts or controls only (Reverb/Delay/etc. get
 * NO graph). The PRIMARY curves (EQ response, dynamics transfer) are computed
 * through audio/dsp/math.ts — the SAME formulas the processors and the native
 * rack implement. The UI never owns DSP math, so the graph cannot drift into
 * a pretty approximation that disagrees with the engine.
 *
 * MEASURED context is layered on top, clearly labeled: live spectrum underlay
 * (toggle), per-effect telemetry (GR at the effect boundary), gate OPEN/CLOSED
 * state published by the worklet, and rack-level dry/wet deltas. The wet tap
 * is post-complete-rack and always labeled as such.
 */

import React from "react";
import { audioAnalysisEngine, AudioAnalysisFrame, EffectTelemetryFrame, emptyTelemetry } from "../audio-analysis-engine";
import { READOUT_PROVENANCE, Provenance, PROVENANCE_TAG } from "./audio-readout-provenance";
import { effectVisualization, formatNumericRow, hasEffectVisualization, type NumericRowSpec } from "./effect-visualization";
import {
  eqCascadeResponseDb,
  dynamicsTransferDb,
  type RbjType,
  type EqBandSpec,
} from "../../audio/dsp/math";
import { latestGateStates, onGateState } from "../../audio/diagnostics";
import { engineStore } from "../../engine/engine-core";
import { previewAudioMixer } from "../../audio/preview-mixer";
import { isAudioEffectChainable, isAudioEffectLive } from "../../data/audio-effects";
import { measurePeak, measureLufs } from "../../audio/measure/analyze";
import {
  MEASURE_KINDS,
  measureSource,
  getDecodedSource,
  type AppliedEffectLike,
  type SourceMeasurements,
} from "../../audio/measure/source-measure";

// Phase 6 (Audacity model): the primary EQ curve and dynamics transfer are
// computed through audio/dsp/math.ts — the SAME formulas the processors and
// the native rack implement. The UI never owns DSP math; the measured signal
// (spectrum overlay / telemetry GR / gate state) is layered on top, clearly
// labeled.

// ─── Shared visual constants (audio-fx design tokens — spec §4-7, §13-15) ────

import { FX_GRAPH, FX_GRAPH_CANVAS_CLASS } from "./audio-fx/tokens";

const GRID_COLOR = FX_GRAPH.gridMajor; // major grid — 1px, never bright
const LABEL_COLOR = FX_GRAPH.label;
const DRY_COLOR = FX_GRAPH.input; // muted gray — input tap
const WET_COLOR = FX_GRAPH.output; // restrained violet — output tap
const WET_FILL = FX_GRAPH.fill;
const MODEL_COLOR = FX_GRAPH.model; // #AA8BFF — primary response curves
const MARK_COLOR = FX_GRAPH.mark; // reference annotations (threshold/harmonics)

const BG = FX_GRAPH.bg;

/** Muted semantic status text (gate OPEN/CLOSED) — signal colors, restrained. */
const FX_SIGNAL_WARNING = "#D9A878";
const FX_SIGNAL_OK = "#8FAE9B";

// ─── Canvas setup hook (single engine subscription per graph) ────────────────

function useFrameSubscription(
  clipId: string | undefined,
  onFrame: (ctx: CanvasRenderingContext2D, w: number, h: number, frame: AudioAnalysisFrame) => void,
  frozen?: boolean
) {
  const ref = React.useRef<HTMLCanvasElement>(null);
  const cbRef = React.useRef(onFrame);
  cbRef.current = onFrame;
  const frozenRef = React.useRef(!!frozen);
  frozenRef.current = !!frozen;

  React.useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
    let cssW = 0;
    let cssH = 0;
    let ro: ResizeObserver | null = null;

    const resize = () => {
      const r = canvas.getBoundingClientRect();
      cssW = Math.max(1, Math.floor(r.width));
      cssH = Math.max(1, Math.floor(r.height));
      dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
      canvas.width = Math.floor(cssW * dpr);
      canvas.height = Math.floor(cssH * dpr);
    };
    resize();
    if (typeof ResizeObserver !== "undefined") {
      ro = new ResizeObserver(resize);
      ro.observe(canvas);
    } else {
      window.addEventListener("resize", resize);
    }

    const render = (frame: AudioAnalysisFrame) => {
      if (frozenRef.current) return; // freeze/hold: keep the last painted frame
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      cbRef.current(ctx, cssW, cssH, frame);
    };

    const unsub = clipId ? audioAnalysisEngine.subscribe(clipId, render) : undefined;
    return () => {
      unsub?.();
      if (ro) ro.disconnect();
      else window.removeEventListener("resize", resize);
    };
  }, [clipId, frozen]);

  return ref;
}

// ─── Geometry helpers ────────────────────────────────────────────────────────

const FMIN = 20;
const FMAX = 20000;
/** Plot inset (px): data is drawn inside this padding so curves never touch
 *  or clip against the graph frame edge — hairline border and rounded corners
 *  stay clean, and the full curve remains visible (spec: "no curves get cut
 *  from sides"). Grid + axis labels stay full-bleed. */
const PAD_X = 6;
const PAD_Y = 3;
const freqAtX = (x: number, w: number) => FMIN * Math.pow(FMAX / FMIN, x / w);
const xAtFreq = (hz: number, w: number) =>
  Math.max(0, Math.min(w, (Math.log(Math.max(FMIN, hz) / FMIN) / Math.log(FMAX / FMIN)) * w));

function drawGrid(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  xFrac: number[],
  yFrac: number[],
  xLabels?: { frac: number; text: string }[]
) {
  ctx.lineWidth = 1;
  ctx.font = "9px ui-monospace, monospace";
  for (const f of xFrac) {
    const x = Math.round(f * w) + 0.5;
    ctx.strokeStyle = GRID_COLOR;
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x, h);
    ctx.stroke();
  }
  for (const f of yFrac) {
    const y = Math.round(f * h) + 0.5;
    ctx.strokeStyle = GRID_COLOR;
    ctx.beginPath();
    ctx.moveTo(0, y);
    ctx.lineTo(w, y);
    ctx.stroke();
  }
  if (xLabels) {
    ctx.fillStyle = LABEL_COLOR;
    ctx.textAlign = "center";
    for (const l of xLabels) {
      // Clamp edge labels inward so "20" / "20k" never clip against the
      // frame or collide with the y-axis labels at the corners.
      const lx = Math.max(11, Math.min(w - 11, l.frac * w));
      ctx.fillText(l.text, lx, h - 2);
    }
  }
}

const LOG_FREQ_LABELS = [
  { f: 20, t: "20" },
  { f: 100, t: "100" },
  { f: 1000, t: "1k" },
  { f: 10000, t: "10k" },
  { f: 20000, t: "20k" },
];

/**
 * Top corner labels — collision-safe: the sub is DROPPED (never squeezed)
 * when the two strings would overlap on a narrow canvas (spec §54: no
 * duplicate labels, no oversized graph titles).
 */
function labelCorners(ctx: CanvasRenderingContext2D, w: number, h: number, title: string, sub?: string) {
  ctx.fillStyle = LABEL_COLOR;
  ctx.font = "9px ui-monospace, monospace";
  ctx.textAlign = "left";
  const titleW = ctx.measureText(title).width;
  ctx.fillText(title, 4, 10);
  if (sub) {
    const subW = ctx.measureText(sub).width;
    if (4 + titleW + 12 + subW <= w - 4) {
      ctx.textAlign = "right";
      ctx.fillText(sub, w - 4, 10);
    }
  }
}

/**
 * Bottom row — short left + right labels with a collision guard: the left
 * label is skipped when the two would meet on a narrow canvas.
 */
function drawBottomLabels(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  left: string,
  right?: string
) {
  ctx.font = "9px ui-monospace, monospace";
  const leftW = ctx.measureText(left).width;
  const rightW = right ? ctx.measureText(right).width : 0;
  ctx.textAlign = "left";
  ctx.fillStyle = LABEL_COLOR;
  if (!right || 4 + leftW + 12 + rightW <= w - 4) {
    ctx.fillText(left, 4, h - 12);
  }
  if (right) {
    ctx.textAlign = "right";
    ctx.fillStyle = WET_COLOR;
    ctx.fillText(right, w - 4, h - 12);
  }
}

function drawEmpty(ctx: CanvasRenderingContext2D, w: number, h: number, msg = "Play clip to see live signal") {
  ctx.fillStyle = BG;
  ctx.fillRect(0, 0, w, h);
  drawGrid(ctx, w, h, LOG_FREQ_LABELS.map((l) => xAtFreq(l.f, w) / w), [0.25, 0.5, 0.75]);
  ctx.fillStyle = LABEL_COLOR;
  ctx.font = "9px ui-monospace, monospace";
  ctx.textAlign = "center";
  ctx.fillText(msg, w / 2, h / 2);
}

// ─── Measured-signal plotters (the REAL signal) ──────────────────────────────

function plotSpectrum(
  ctx: CanvasRenderingContext2D,
  data: Float32Array | null,
  binCount: number,
  fftSize: number,
  sr: number,
  w: number,
  h: number,
  minDb: number,
  maxDb: number,
  fill: boolean
) {
  if (!data) return;
  const dbToY = (db: number) => {
    const v = (db - minDb) / (maxDb - minDb);
    return h - Math.max(0, Math.min(1, v)) * h;
  };
  const iw = w - PAD_X * 2;
  ctx.beginPath();
  if (fill) ctx.moveTo(PAD_X, h);
  for (let px = 0; px <= iw; px++) {
    const f = freqAtX(px, iw);
    const b0 = Math.max(0, Math.min(binCount - 1, Math.floor((f * fftSize) / sr)));
    const b1 = Math.max(0, Math.min(binCount - 1, Math.floor((freqAtX(px + 1, iw) * fftSize) / sr)));
    let max = minDb;
    for (let b = b0; b <= b1; b++) if (data[b] > max) max = data[b];
    const y = dbToY(max);
    if (fill) ctx.lineTo(PAD_X + px, y);
    else if (px === 0) ctx.moveTo(PAD_X, y);
    else ctx.lineTo(PAD_X + px, y);
  }
  if (fill) {
    ctx.lineTo(w - PAD_X, h);
    ctx.closePath();
    ctx.fillStyle = WET_FILL;
    ctx.fill();
  } else {
    ctx.strokeStyle = DRY_COLOR;
    ctx.lineWidth = 1;
    ctx.stroke();
  }
}

function plotWaveform(
  ctx: CanvasRenderingContext2D,
  data: Float32Array | null,
  w: number,
  top: number,
  height: number,
  color: string,
  lineWidth = 1
) {
  if (!data) return;
  const n = data.length;
  const mid = top + height / 2;
  // Vertical inset keeps ±full-scale peaks fully inside the frame.
  const amp = Math.max(1, height / 2 - PAD_Y);
  const iw = w - PAD_X * 2;
  ctx.beginPath();
  for (let px = 0; px <= iw; px++) {
    const i = Math.min(n - 1, Math.floor((px / iw) * (n - 1)));
    const y = mid - data[i] * amp;
    if (px === 0) ctx.moveTo(PAD_X, y);
    else ctx.lineTo(PAD_X + px, y);
  }
  ctx.strokeStyle = color;
  ctx.lineWidth = lineWidth;
  ctx.stroke();
}

// ─── Theoretical / model overlays (DASHED, parameter-derived, clearly marked) ──

let eqCtxPromise: Promise<OfflineAudioContext> | null = null;
function getEqMeasureContext(): Promise<OfflineAudioContext> {
  if (!eqCtxPromise) eqCtxPromise = Promise.resolve(new OfflineAudioContext(1, 128, 48000));
  return eqCtxPromise;
}

interface BiquadConfig {
  type: BiquadFilterType;
  frequency: number;
  gainDb?: number;
  q?: number;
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

function plotEqModel(
  ctx: CanvasRenderingContext2D,
  model: { freqs: Float32Array; totalDb: Float32Array } | null,
  w: number,
  h: number,
  minDb: number,
  maxDb: number
) {
  if (!model) return;
  const { freqs, totalDb } = model;
  const dbToY = (db: number) => {
    const v = (db - minDb) / (maxDb - minDb);
    return h - Math.max(0, Math.min(1, v)) * h;
  };
  ctx.beginPath();
  for (let i = 0; i < freqs.length; i++) {
    const x = PAD_X + xAtFreq(freqs[i], w - PAD_X * 2);
    const y = dbToY(totalDb[i]);
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.setLineDash([4, 3]);
  ctx.strokeStyle = MODEL_COLOR;
  ctx.lineWidth = 1.25;
  ctx.stroke();
  ctx.setLineDash([]);
}

/** Soft-knee compressor transfer (dB in → dB out). */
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

function plotTransfer(
  ctx: CanvasRenderingContext2D,
  pts: { x: number; y: number }[],
  thresholdX: number | null,
  w: number,
  top: number,
  h: number
) {
  // grid + identity reference
  drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.25, 0.5, 0.75]);
  ctx.setLineDash([3, 3]);
  ctx.strokeStyle = GRID_COLOR;
  ctx.beginPath();
  ctx.moveTo(PAD_X, top + h);
  ctx.lineTo(w - PAD_X, top);
  ctx.stroke();
  ctx.setLineDash([]);
  if (thresholdX != null) {
    const tx = PAD_X + thresholdX * (w - PAD_X * 2);
    ctx.strokeStyle = "rgba(255,255,255,0.18)";
    ctx.beginPath();
    ctx.moveTo(tx + 0.5, top);
    ctx.lineTo(tx + 0.5, top + h);
    ctx.stroke();
  }
  ctx.beginPath();
  pts.forEach((p, i) => {
    const x = PAD_X + p.x * (w - PAD_X * 2);
    const y = top + p.y * h;
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  });
  ctx.setLineDash([4, 3]);
  ctx.strokeStyle = MODEL_COLOR;
  ctx.lineWidth = 1.5;
  ctx.stroke();
  ctx.setLineDash([]);
}

// ─── Marker helpers ──────────────────────────────────────────────────────────

function shadeBand(ctx: CanvasRenderingContext2D, f1: number, f2: number, w: number, h: number, color: string) {
  const x1 = xAtFreq(f1, w);
  const x2 = xAtFreq(f2, w);
  ctx.fillStyle = color;
  ctx.fillRect(x1, 0, Math.max(1, x2 - x1), h);
}

function drawHarmonicTicks(ctx: CanvasRenderingContext2D, f0: number, w: number, h: number) {
  if (!f0 || f0 <= 0) return;
  ctx.strokeStyle = MARK_COLOR;
  ctx.fillStyle = MARK_COLOR;
  ctx.font = "8px ui-monospace, monospace";
  ctx.textAlign = "center";
  let n = 1;
  let f = f0;
  while (f <= FMAX && n <= 12) {
    const x = xAtFreq(f, w);
    ctx.beginPath();
    ctx.moveTo(x + 0.5, 0);
    ctx.lineTo(x + 0.5, h);
    ctx.stroke();
    // Skip the text near the top-left corner label zone so "2h"/"3h" never
    // overlap the graph title (line is still drawn).
    if (n <= 6 && x > 90) ctx.fillText(`${n}h`, x, 12);
    n++;
    f = f0 * n;
  }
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

const MEAS_COLOR = FX_GRAPH.measured; // measured from signal (M)
const DSP_COLOR = FX_GRAPH.dsp; // DSP detector telemetry ([DSP])

/** Format a dB delta with a leading sign. */
const fmtDb = (d: number) => `${d >= 0 ? "+" : ""}${d.toFixed(1)} dB`;

interface Readout {
  tag: string; // provenance tag drawn in tagColor
  tagColor: string;
  text: string;
}

/** Resolve a provenance to its on-screen color. */
function provColor(p: Provenance): string {
  return p === "M" ? MEAS_COLOR : p === "DSP" ? DSP_COLOR : MODEL_COLOR;
}

/** Build a readout from the provenance registry — the single source of truth
 *  for what is measured vs model-derived (see audio-readout-provenance.ts). */
function pushReadout(items: Readout[], key: keyof typeof READOUT_PROVENANCE, text: string): void {
  const p = READOUT_PROVENANCE[key];
  items.push({ tag: PROVENANCE_TAG[p], tagColor: provColor(p), text });
}

function drawReadouts(ctx: CanvasRenderingContext2D, x: number, y: number, items: Readout[], lineH = 10): void {
  ctx.font = "9px ui-monospace, monospace";
  ctx.textAlign = "left";
  let yy = y;
  for (const it of items) {
    ctx.fillStyle = it.tagColor;
    ctx.fillText(it.tag, x, yy);
    const tw = ctx.measureText(it.tag).width;
    ctx.fillStyle = LABEL_COLOR;
    ctx.fillText(it.text, x + tw + 3, yy);
    yy += lineH;
  }
}

/** Mean magnitude (dB) over [f1,f2] from a float-frequency spectrum. */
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

// ─── Effect graph renderers (compose the primitives) ─────────────────────────

// Graph heights (spec §11): waveform ~90px, spectrum ~92px, transfer ~104px,
// EQ full 156px (the one effect whose graph dominates), compact tone 104px.
const SPEC_HEIGHT = 92;
const DYN_HEIGHT = 128;
const WAVE_HEIGHT = 90;

interface RendererProps {
  clipId: string;
  effectId: string | undefined;
  kind: string;
  params: Record<string, any>;
  frozen?: boolean;
}

/** Spectrum-based: EQ, de-esser, de-hum, noise-reduction, speech-focus, flanger, phaser, spectrum-analyzer */
/** Spectrum-based live graph (measured signal + optional de-hum/de-esser markers). */
export const SpectrumGraph: React.FC<RendererProps & { eqModel?: boolean }> = ({ clipId, kind, params, eqModel }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const modelRef = React.useRef<{ freqs: Float32Array; totalDb: Float32Array } | null>(null);
  const eqModelRef = React.useRef(false);
  eqModelRef.current = !!eqModel;

  React.useEffect(() => {
    let cancelled = false;
    if (eqModelRef.current) {
      measureResponse(collectEqConfigs(kind, paramsRef.current)).then((r) => {
        if (!cancelled) modelRef.current = r;
      });
    } else {
      modelRef.current = null;
    }
    return () => {
      cancelled = true;
    };
  }, [kind, JSON.stringify(params), eqModel]);

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    const binCount = frame.drySpec?.length ?? frame.wetSpec?.length ?? 1024;
    const fftSize = binCount * 2;
    const sr = frame.sampleRate ?? 48000;
    const minDb = frame.minDb;
    const maxDb = frame.maxDb;

    drawGrid(ctx, w, h, LOG_FREQ_LABELS.map((l) => xAtFreq(l.f, w) / w), [0.25, 0.5, 0.75],
      LOG_FREQ_LABELS.map((l) => ({ frac: xAtFreq(l.f, w) / w, text: l.t })));

    if (!frame.hasSignal) {
      drawEmpty(ctx, w, h);
      return;
    }

    // Measured signal (solid): DRY + WET
    plotSpectrum(ctx, frame.drySpec, binCount, fftSize, sr, w, h, minDb, maxDb, false);
    plotSpectrum(ctx, frame.wetSpec, binCount, fftSize, sr, w, h, minDb, maxDb, true);

    // Effect-specific measured markers (derived from the REAL signal)
    if (kind === "de-esser" || kind === "de-hum" || kind === "audio-saturation") {
      const p = paramsRef.current;
      if (kind === "de-hum") {
        const hum = typeof p.humFreq === "number" ? p.humFreq : 50;
        shadeBand(ctx, hum * 0.9, hum * 1.1, w, h, "rgba(184,166,217,0.10)");
        drawHarmonicTicks(ctx, hum, w, h);
      } else if (kind === "audio-saturation") {
        const f0 = dominantFreq(frame.drySpec, binCount, fftSize, sr);
        if (f0) drawHarmonicTicks(ctx, f0, w, h);
      } else {
        const f = typeof p.freqHz === "number" ? p.freqHz : 6500;
        const bw = typeof p.bandwidthHz === "number" ? p.bandwidthHz : 2000;
        shadeBand(ctx, f - bw / 2, f + bw / 2, w, h, "rgba(184,166,217,0.12)");
      }
    }
    if (kind === "speech-focus") {
      shadeBand(ctx, 300, 3000, w, h, "rgba(155,115,255,0.07)");
    }

    // Dashed theoretical model overlay (parameter-derived, NOT the signal)
    if (eqModelRef.current) plotEqModel(ctx, modelRef.current, w, h, minDb, maxDb);

    // ── M2C measured readouts (computed from the REAL spectra, not the sliders) ──
    const items: Readout[] = [];
    const p = paramsRef.current;
    if (kind === "parametric-eq" || kind === "bass-treble") {
      const band = (f1: number, f2: number) => ({
        d: bandMeanDb(frame.drySpec, binCount, fftSize, sr, f1, f2),
        w: bandMeanDb(frame.wetSpec, binCount, fftSize, sr, f1, f2),
      });
      const low = band(20, 250), mid = band(250, 4000), hi = band(4000, 20000);
      if (low.w != null && low.d != null) pushReadout(items, "eq-low", `LOW   ${fmtDb(low.w - low.d)}`);
      if (mid.w != null && mid.d != null) pushReadout(items, "eq-mid", `MID   ${fmtDb(mid.w - mid.d)}`);
      if (hi.w != null && hi.d != null) pushReadout(items, "eq-high", `HIGH  ${fmtDb(hi.w - hi.d)}`);
    } else if (kind === "de-esser") {
      const f = typeof p.freqHz === "number" ? p.freqHz : 6500;
      const bw = typeof p.bandwidthHz === "number" ? p.bandwidthHz : 2000;
      const inE = bandMeanDb(frame.drySpec, binCount, fftSize, sr, f - bw / 2, f + bw / 2);
      const outE = bandMeanDb(frame.wetSpec, binCount, fftSize, sr, f - bw / 2, f + bw / 2);
      if (inE != null) pushReadout(items, "deesser-sib-in", `SIB IN  ${inE.toFixed(1)}`);
      if (outE != null) pushReadout(items, "deesser-sib-out", `SIB OUT ${outE.toFixed(1)}`);
      if (inE != null && outE != null) pushReadout(items, "deesser-sib-delta", `SIB Δ   ${fmtDb(outE - inE)}`);
    } else if (kind === "de-hum") {
      const hum = typeof p.humFreq === "number" ? p.humFreq : 50;
      let dSum = 0, wSum = 0, cnt = 0;
      for (let m = 1; m <= 6; m++) {
        const d = bandMeanDb(frame.drySpec, binCount, fftSize, sr, hum * m * 0.9, hum * m * 1.1);
        const w = bandMeanDb(frame.wetSpec, binCount, fftSize, sr, hum * m * 0.9, hum * m * 1.1);
        if (d != null && w != null) { dSum += d; wSum += w; cnt++; }
      }
      if (cnt) pushReadout(items, "dehum-harm", `HUM Δ ${fmtDb(wSum / cnt - dSum / cnt)}`);
    } else if (kind === "noise-reduction") {
      const d = bandMeanDb(frame.drySpec, binCount, fftSize, sr, 20, 200);
      const w = bandMeanDb(frame.wetSpec, binCount, fftSize, sr, 20, 200);
      if (d != null && w != null) pushReadout(items, "noisered-floor", `FLOOR Δ ${fmtDb(w - d)}`);
    } else if (kind === "speech-focus") {
      const d = bandMeanDb(frame.drySpec, binCount, fftSize, sr, 300, 3000);
      const w = bandMeanDb(frame.wetSpec, binCount, fftSize, sr, 300, 3000);
      if (d != null && w != null) pushReadout(items, "speech-band", `SPEECH Δ ${fmtDb(w - d)}`);
    } else if (kind === "audio-saturation") {
      const f0 = dominantFreq(frame.drySpec, binCount, fftSize, sr);
      if (f0) {
        const harm = (m: number) => harmonicBandDb(frame.wetSpec, binCount, fftSize, sr, f0, m);
        const h1 = harm(1), h2 = harm(2), h3 = harm(3), h4 = harm(4), h5 = harm(5);
        if (h1 != null) pushReadout(items, "sat-fund", `FUND ${h1.toFixed(1)}`);
        const harms = [h2, h3, h4, h5].filter((x): x is number => x != null);
        if (harms.length) {
          const avg = harms.reduce((a, b) => a + b, 0) / harms.length;
          pushReadout(items, "sat-harm", `HARM ${avg.toFixed(1)} (2-5)`);
        }
      }
    }
    if (items.length) {
      ctx.fillStyle = "rgba(0,0,0,0.5)";
      ctx.fillRect(2, 16, 92, items.length * 10 + 4);
      drawReadouts(ctx, 6, 25, items);
    }

    // Short, collision-safe corner + bottom labels (spec §54: no noise).
    labelCorners(ctx, w, h,
      kind === "parametric-eq" || kind === "bass-treble" ? "RESPONSE" : "SPECTRUM");
    drawBottomLabels(ctx, w, h, "IN", "OUT");
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: SPEC_HEIGHT }} />
    </div>
  );
};

/** Waveform-based: gain, normalize, reverb, delay, chorus, time-stretch */
export const WaveformGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.5]);
    if (!frame.hasSignal) {
      drawEmpty(ctx, w, h);
      return;
    }
    plotWaveform(ctx, frame.dryWave, w, 0, h, DRY_COLOR, 0.9);
    plotWaveform(ctx, frame.wetWave, w, 0, h, WET_COLOR, 1.4);

    // Effect-specific measured extras
    const p = paramsRef.current;
    if (kind === "normalize" && typeof p.targetPeakDb === "number") {
      const y = h / 2 - Math.pow(10, p.targetPeakDb / 20) * (h / 2);
      ctx.strokeStyle = MARK_COLOR;
      ctx.setLineDash([3, 3]);
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // ── M2C measured readouts (from the REAL waveform/spectrum) ──
    const items: Readout[] = [];
    const sr = frame.sampleRate ?? 48000;
    if (kind === "reverb") {
      const lateRms = (arr: Float32Array | null) => {
        if (!arr) return null;
        const s = Math.floor(arr.length * 0.75);
        let sum = 0, n = 0;
        for (let i = s; i < arr.length; i++) { sum += arr[i] * arr[i]; n++; }
        const r = Math.sqrt(sum / n);
        return r > 1e-7 ? 20 * Math.log10(r) : -Infinity;
      };
      const wL = lateRms(frame.wetWave), dL = lateRms(frame.dryWave);
      if (wL != null && dL != null) pushReadout(items, "reverb-tail", `TAIL Δ ${fmtDb(wL - dL)}`);
    } else if (kind === "delay") {
      const sp = peakSpacingMs(frame.wetWave, sr);
      const req = typeof p.delayMs === "number" ? p.delayMs : typeof p.timeMs === "number" ? p.timeMs : null;
      if (sp != null) pushReadout(items, "delay-echo", `ECHO ${sp.toFixed(0)} ms`);
      if (req != null) pushReadout(items, "delay-set", `set ${req.toFixed(0)} ms`);
    } else if (kind === "time-stretch") {
      const binCount = frame.drySpec?.length ?? 1024;
      const fftSize = binCount * 2;
      const fD = dominantFreq(frame.drySpec, binCount, fftSize, sr);
      const fW = dominantFreq(frame.wetSpec, binCount, fftSize, sr);
      if (fD && fW && fD > 0) {
        const semi = 12 * Math.log2(fW / fD);
        pushReadout(items, "timestretch-pitch", `PITCH Δ ${semi >= 0 ? "+" : ""}${semi.toFixed(1)} st`);
      }
      const spd = typeof p.speed === "number" ? p.speed : typeof p.speedRatio === "number" ? p.speedRatio : null;
      if (spd != null) pushReadout(items, "timestretch-speed", `speed ${spd.toFixed(2)}×`);
    }
    if (items.length) {
      ctx.fillStyle = "rgba(0,0,0,0.5)";
      ctx.fillRect(2, 16, 92, items.length * 10 + 4);
      drawReadouts(ctx, 6, 25, items);
    }

    labelCorners(ctx, w, h, "WAVEFORM");
    drawBottomLabels(
      ctx,
      w,
      h,
      "IN",
      frame.dryWetLevelDeltaDb != null
        ? `RACK Δ ${frame.dryWetLevelDeltaDb >= 0 ? "+" : ""}${frame.dryWetLevelDeltaDb.toFixed(1)} dB`
        : undefined,
    );
  });
  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: WAVE_HEIGHT }} />
    </div>
  );
};

/** Dynamics: compressor, limiter, expander, noise-gate.
 *  Shows the REAL measured gain reduction from this effect's own telemetry taps
 *  (input/output boundary), isolated from the rest of the rack. */
const DynamicsGraph: React.FC<RendererProps> = ({ clipId, effectId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const modelRef = React.useRef<{ pts: { x: number; y: number }[]; thresholdX: number | null }>({ pts: [], thresholdX: null });
  const telRef = React.useRef<EffectTelemetryFrame>(emptyTelemetry());

  React.useEffect(() => {
    modelRef.current = buildTransfer(kind, paramsRef.current);
  }, [kind, JSON.stringify(params)]);

  React.useEffect(() => {
    if (!clipId || !effectId) return;
    const unsub = audioAnalysisEngine.subscribeEffectTelemetry(clipId, effectId, (t) => {
      telRef.current = t;
    });
    return unsub;
  }, [clipId, effectId]);

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    if (!frame.hasSignal) {
      drawEmpty(ctx, w, h);
      return;
    }
    // Top ~55%: actual input/output waveforms
    const waveH = h * 0.55;
    plotWaveform(ctx, frame.dryWave, w, 0, waveH, DRY_COLOR, 0.9);
    plotWaveform(ctx, frame.wetWave, w, 0, waveH, WET_COLOR, 1.4);

    // Bottom: dashed model transfer curve (parameter-derived)
    const tH = h - waveH - 14;
    const tTop = waveH + 12;
    plotTransfer(ctx, modelRef.current.pts, modelRef.current.thresholdX, w, tTop, tH);

    labelCorners(ctx, w, h, "IN/OUT + TRANSFER");
    ctx.fillStyle = LABEL_COLOR;
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    ctx.fillText("DRY — INPUT", 4, waveH - 2);

    // REAL per-effect telemetry (measured at this effect's boundary).
    const tel = telRef.current;
    const isGate = kind === "noise-gate";
    const items: Readout[] = [];
    if (tel.gainReductionDb != null) {
      // True detector GR, if a processor ever exposes it ([DSP]).
      pushReadout(items, "gr-dsp", `GR ${tel.gainReductionDb >= 0 ? "+" : ""}${tel.gainReductionDb.toFixed(1)} dB`);
    } else if (tel.inputOutputDeltaDb != null) {
      // Generic measured boundary level change (NOT internal GR — makeup gain
      // can offset it). For a gate it reads as attenuation below threshold.
      const v = tel.inputOutputDeltaDb;
      if (isGate) {
        pushReadout(items, "boundary-delta", v <= -1 ? `GATE ATT ${(-v).toFixed(1)} dB` : "GATE OPEN");
      } else {
        pushReadout(items, "boundary-delta", `boundary Δ ${v >= 0 ? "+" : ""}${v.toFixed(1)} dB`);
      }
    } else {
      pushReadout(items, "boundary-delta", "boundary Δ — (no tap)");
    }
    const startY = h - 3 - (items.length - 1) * 10;
    drawReadouts(ctx, 4, startY, items);

    // Honest secondary diagnostic: rack-level delta (NOT this effect's GR).
    ctx.textAlign = "right";
    ctx.fillStyle = LABEL_COLOR;
    if (frame.dryWetLevelDeltaDb != null) {
      ctx.fillText(`RACK Δ ${frame.dryWetLevelDeltaDb >= 0 ? "+" : ""}${frame.dryWetLevelDeltaDb.toFixed(1)} dB (rack)`, w - 4, h - 3);
    }
  });
  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_HEIGHT }} />
    </div>
  );
};

/** Pitch: pitch-shift — show actual dominant frequency dry vs wet */
const PitchGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.5]);
    if (!frame.hasSignal) {
      drawEmpty(ctx, w, h);
      return;
    }
    plotWaveform(ctx, frame.dryWave, w, 0, h, DRY_COLOR, 0.9);
    plotWaveform(ctx, frame.wetWave, w, 0, h, WET_COLOR, 1.4);

    const binCount = frame.drySpec?.length ?? 1024;
    const fftSize = binCount * 2;
    const sr = frame.sampleRate ?? 48000;
    const fDry = dominantFreq(frame.drySpec, binCount, fftSize, sr);
    const fWet = dominantFreq(frame.wetSpec, binCount, fftSize, sr);
    labelCorners(ctx, w, h, "PITCH");
    const items: Readout[] = [];
    pushReadout(items, "pitch-in", `IN  ${fDry ? fDry.toFixed(0) + " Hz" : "—"}`);
    pushReadout(items, "pitch-out", `OUT ${fWet ? fWet.toFixed(0) + " Hz" : "—"}`);
    if (fDry && fWet && fDry > 0) {
      const semi = 12 * Math.log2(fWet / fDry);
      pushReadout(items, "pitch-delta", `Δ ${semi >= 0 ? "+" : ""}${semi.toFixed(1)} st`);
    }
    ctx.fillStyle = "rgba(0,0,0,0.5)";
    ctx.fillRect(2, 16, 92, items.length * 10 + 4);
    drawReadouts(ctx, 6, 25, items);
  });
  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: WAVE_HEIGHT }} />
    </div>
  );
};

/** Stereo: stereo-tools — real L/R waveforms (dry + wet) + field readouts. */
const StereoGraph: React.FC<RendererProps> = ({ clipId }) => {
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.25, 0.5, 0.75]);
    if (!frame.hasSignal) {
      drawEmpty(ctx, w, h);
      return;
    }
    // Two stacked lanes: top = L, bottom = R. Dry (slate) + wet (cyan) per lane.
    const laneH = h / 2;
    plotWaveform(ctx, frame.dryLWave ?? frame.dryWave, w, 0, laneH, DRY_COLOR, 0.9);
    plotWaveform(ctx, frame.wetLWave ?? frame.wetWave, w, 0, laneH, WET_COLOR, 1.2);
    plotWaveform(ctx, frame.dryRWave ?? frame.dryWave, w, laneH, laneH, DRY_COLOR, 0.9);
    plotWaveform(ctx, frame.wetRWave ?? frame.wetWave, w, laneH, laneH, WET_COLOR, 1.2);

    // lane divider
    ctx.strokeStyle = GRID_COLOR;
    ctx.beginPath();
    ctx.moveTo(0, laneH + 0.5);
    ctx.lineTo(w, laneH + 0.5);
    ctx.stroke();

    labelCorners(ctx, w, h, "STEREO");
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    ctx.fillStyle = DRY_COLOR;
    ctx.fillText("L", 4, laneH - 3);
    ctx.fillText("R", 4, h - 3);

    // Measured field readouts: pan, correlation, width. These reveal pan /
    // mono / swap / phase-invert directly from the signal.
    const items: Readout[] = [];
    const corr = frame.correlation;
    const width = frame.stereoWidth;
    if (frame.wetLRmsDb != null && frame.wetRRmsDb != null) {
      const pan = frame.wetRRmsDb - frame.wetLRmsDb;
      pushReadout(items, "stereo-pan", `PAN ${pan >= 0 ? "R" : "L"} ${Math.abs(pan).toFixed(1)}`);
    }
    if (corr != null) pushReadout(items, "stereo-corr", `CORR ${corr.toFixed(2)}`);
    if (width != null) pushReadout(items, "stereo-width", `WIDTH ${(width * 100).toFixed(0)}%`);
    if (items.length) {
      ctx.fillStyle = "rgba(0,0,0,0.5)";
      ctx.fillRect(2, 16, 96, items.length * 10 + 4);
      drawReadouts(ctx, 6, 25, items);
    }
    ctx.textAlign = "left";
    ctx.fillStyle = DRY_COLOR;
    ctx.fillText("DRY — INPUT", 14, laneH - 3);
  });
  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: WAVE_HEIGHT }} />
    </div>
  );
};

/** Loudness: loudness-normalize, loudness-meter — measured level readouts + targets */
const LoudnessGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.25, 0.5, 0.75]);
    if (!frame.hasSignal) {
      drawEmpty(ctx, w, h);
      return;
    }
    // Level bars (measured peak)
    const barX = 40;
    const barW = w - barX - 70;
    const drawBar = (y: number, db: number | null, color: string, label: string) => {
      const maxDb = 0;
      const minDb = frame.minDb;
      const frac = db == null ? 0 : Math.max(0, Math.min(1, (db - minDb) / (maxDb - minDb)));
      ctx.fillStyle = "rgba(255,255,255,0.08)";
      ctx.fillRect(barX, y, barW, 12);
      ctx.fillStyle = color;
      ctx.fillRect(barX, y, barW * frac, 12);
      ctx.fillStyle = LABEL_COLOR;
      ctx.font = "9px ui-monospace, monospace";
      ctx.textAlign = "left";
      ctx.fillText(label, 4, y + 10);
      ctx.textAlign = "right";
      ctx.fillText(db == null ? "—" : `${db.toFixed(1)}`, w - 4, y + 10);
    };
    drawBar(14, frame.dryPeakDb, DRY_COLOR, "DRY");
    drawBar(34, frame.wetPeakDb, WET_COLOR, "WET");
    drawBar(54, frame.dryRmsDb, "rgba(133,128,147,0.45)", "DRY RMS");
    drawBar(74, frame.wetRmsDb, "rgba(180,148,255,0.55)", "WET RMS");

    const p = paramsRef.current;
    const target = typeof p.targetLufs === "number" ? p.targetLufs : typeof p.targetPeakDb === "number" ? p.targetPeakDb : null;
    ctx.fillStyle = MARK_COLOR;
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    if (target != null) ctx.fillText(`target ${target} ${typeof p.targetLufs === "number" ? "LUFS" : "dB"}`, 4, h - 4);
    labelCorners(ctx, w, h, "LEVEL");
  });
  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: 96 }} />
    </div>
  );
};

// ─── MeterGraph: amplify-gain live dB meter (Mono | Stereo) ─────────────────
// The user's amplify/gain measurement: post-effect (complete-rack WET) peak
// and RMS bars with a dB scale. Mono = combined; Stereo = separate L/R bars
// so channel separation is VISIBLE, not just audible. No dry clutter — the
// sliders + values above are the control surface, this is the measurement.

const METER_HEIGHT = 84;

const MeterGraph: React.FC<RendererProps> = ({ clipId }) => {
  const [mode, setMode] = React.useState<"mono" | "stereo">("stereo");
  // Peak hold decays slowly so fast transients stay readable.
  const holdRef = React.useRef<{ peak: number | null; rms: number | null }>({ peak: null, rms: null });
  const holdLRef = React.useRef<{ peak: number | null; rms: number | null }>({ peak: null, rms: null });
  const holdRRef = React.useRef<{ peak: number | null; rms: number | null }>({ peak: null, rms: null });

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [], [0, 0.25, 0.5, 0.75, 1]);

    const MIN_DB = -60;
    const frac = (db: number | null) =>
      db == null || !Number.isFinite(db) ? 0 : Math.max(0, Math.min(1, (db - MIN_DB) / -MIN_DB));
    const step = (hold: { peak: number | null; rms: number | null }, v: number | null, isPeak: boolean) => {
      const key = isPeak ? "peak" : "rms";
      if (v != null && Number.isFinite(v)) {
        hold[key] = hold[key] == null ? v : Math.max(v, (hold[key] as number) - 0.25);
      }
      return hold[key];
    };

    const bar = (y: number, barH: number, peakDb: number | null, rmsDb: number | null, label: string) => {
      const x0 = 26, x1 = w - 44;
      const bw = x1 - x0;
      // dB scale marks (−60 → 0).
      ctx.strokeStyle = GRID_COLOR;
      ctx.fillStyle = LABEL_COLOR;
      ctx.font = "8px ui-monospace, monospace";
      ctx.textAlign = "right";
      for (const db of [-60, -48, -36, -24, -12, -6, 0]) {
        const fx = x0 + bw * frac(db);
        ctx.beginPath();
        ctx.moveTo(fx, y - 1);
        ctx.lineTo(fx, y + barH + 1);
        ctx.stroke();
        if (db === 0 || db === -24 || db === -48) ctx.fillText(`${db}`, x0 - 3, y + barH - 2);
      }
      // RMS bar (solid) + peak bar (thin) + peak value.
      const rF = frac(rmsDb);
      const pF = frac(peakDb);
      ctx.fillStyle = "rgba(255,255,255,0.07)";
      ctx.fillRect(x0, y, bw, barH);
      ctx.fillStyle = "rgba(180,148,255,0.55)";
      ctx.fillRect(x0, y, bw * rF, barH);
      ctx.fillStyle = "rgba(180,148,255,0.95)";
      ctx.fillRect(x0 + bw * Math.max(0, pF - 0.006), y, Math.max(2, bw * 0.006), barH);
      ctx.fillStyle = LABEL_COLOR;
      ctx.font = "8px ui-monospace, monospace";
      ctx.textAlign = "left";
      ctx.fillText(label, 4, y + barH - 2);
      ctx.textAlign = "left";
      ctx.fillStyle = "rgba(180,148,255,0.9)";
      ctx.fillText(peakDb == null ? "—" : `${peakDb.toFixed(1)}`, x1 + 4, y + barH - 2);
    };

    if (mode === "stereo") {
      const lp = step(holdLRef.current, frame.wetPeakDb, true);
      const lr = step(holdLRef.current, frame.wetLRmsDb, false);
      const rp = step(holdRRef.current, frame.wetPeakDb, true);
      const rr = step(holdRRef.current, frame.wetRRmsDb, false);
      bar(8, 22, lp, lr, "L");
      bar(40, 22, rp, rr, "R");
      labelCorners(ctx, w, h, "dB · STEREO");
    } else {
      const p = step(holdRef.current, frame.wetPeakDb, true);
      const r = step(holdRef.current, frame.wetRmsDb, false);
      bar(16, 26, p, r, "MONO");
      labelCorners(ctx, w, h, "dB · MONO");
    }
    if (!frame.hasSignal) drawEmpty(ctx, w, h);
  });

  return (
    <div className="pb-1">
      <div className="flex items-center gap-1 pb-1">
        <button
          type="button"
          onClick={() => setMode("mono")}
          className={`px-1.5 py-0.5 text-[8px] rounded border ui-monospace ${mode === "mono" ? "border-[rgba(155,115,255,0.45)] text-[#B895FF] bg-[rgba(155,115,255,0.12)]" : "border-white/10 text-white/45"}`}
        >
          Mono
        </button>
        <button
          type="button"
          onClick={() => setMode("stereo")}
          className={`px-1.5 py-0.5 text-[8px] rounded border ui-monospace ${mode === "stereo" ? "border-[rgba(155,115,255,0.45)] text-[#B895FF] bg-[rgba(155,115,255,0.12)]" : "border-white/10 text-white/45"}`}
        >
          Stereo
        </button>
      </div>
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: METER_HEIGHT }} />
    </div>
  );
};

// ─── StaticWaveformGraph: the whole-clip POST-EFFECT waveform ────────────────
// User directive: "show the real static waveform of the audio — and on moving
// sliders how it's changing... always show what it looks like AFTER the added
// effect." This is a STATIC (whole-clip) view that re-renders through the REAL
// effect chain (compileClipEffects in an OfflineAudioContext) whenever params
// change (debounced) — not a decoration, the actual DSP output drawn as peaks.

const STATIC_WAVEFORM_HEIGHT = 72;
const STATIC_WF_COLUMNS = 240;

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

const StaticWaveformGraph: React.FC<RendererProps & { chain?: "single" | "full" }> = ({ clipId, effectId, kind, params, chain }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const effectIdRef = React.useRef(effectId);
  effectIdRef.current = effectId;
  const chainRef = React.useRef<"single" | "full">(chain ?? "single");
  chainRef.current = chain ?? "single";
  const [renderTick, setRenderTick] = React.useState(0);
  const peaksRef = React.useRef<Float32Array | null>(null);
  // Exact values MEASURED from the actual source + rendered buffers — never
  // derived from sliders (user directive: "show the proper values, exact
  // values"). E.g. normalize: TGT −1.0 dBFS · PEAK −1.0 dBFS · Δ +11.0 dB.
  const metaRef = React.useRef<{ lines: string[] }>({ lines: [] });
  const [status, setStatus] = React.useState<"idle" | "rendering" | "error">("idle");

  React.useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const run = async () => {
      const url = getClipSourceUrl(clipId);
      if (!url) return;
      setStatus("rendering");
      try {
        // Decode via the SHARED per-URL cache (same buffer the mixer and the
        // normalize measurement use — one decode, many consumers).
        const decodeCtx = previewAudioMixer.getContext() ?? new OfflineAudioContext(2, 128, 48000);
        const source = await getDecodedSource(decodeCtx, url);
        if (!source) throw new Error("decode failed");
        // Rendering happens in a DEDICATED OfflineAudioContext sized to the
        // source — the live mixer AudioContext has no startRendering(), so
        // handing it here would throw and the card would read "Source
        // unavailable" forever (the previous single-effect path's defect).
        const off = new OfflineAudioContext(
          Math.max(1, source.numberOfChannels),
          Math.max(1, source.length),
          source.sampleRate
        );
        const effects =
          chainRef.current === "full"
            ? fullRackEffects(clipId, effectIdRef.current, kind, paramsRef.current)
            : [{ id: `wf-${kind}`, kind, params: paramsRef.current }];
        const rendered = await renderEffectToBuffer(off, source, effects);
        if (cancelled) return;
        peaksRef.current = bufferToPeaks(rendered, STATIC_WF_COLUMNS);
        metaRef.current = { lines: exactValueLines(kind, paramsRef.current, source, rendered) };
        setStatus("idle");
        setRenderTick((t) => t + 1);
      } catch {
        if (!cancelled) setStatus("error");
      }
    };
    // Debounce slider drags: re-render ~150ms after the last param change.
    timer = setTimeout(run, 150);
    return () => {
      cancelled = true;
      if (timer) clearTimeout(timer);
    };
  }, [clipId, kind, params, chain]);

  const canvasRef = React.useRef<HTMLCanvasElement>(null);
  React.useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const draw = () => {
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      const dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
      const r = canvas.getBoundingClientRect();
      const w = Math.max(1, Math.floor(r.width));
      const h = Math.max(1, Math.floor(r.height));
      if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
        canvas.width = Math.floor(w * dpr);
        canvas.height = Math.floor(h * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = BG;
      ctx.fillRect(0, 0, w, h);
      drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.5]);
      const peaks = peaksRef.current;
      if (!peaks) {
        ctx.fillStyle = LABEL_COLOR;
        ctx.font = "9px ui-monospace, monospace";
        ctx.textAlign = "center";
        ctx.fillText(
          status === "rendering" ? "Rendering post-effect waveform…" : status === "error" ? "Source unavailable" : "No source",
          w / 2, h / 2
        );
        return;
      }
      const cols = peaks.length / 2;
      const half = h / 2;
      ctx.fillStyle = WET_COLOR;
      for (let c = 0; c < cols; c++) {
        const min = peaks[c * 2], max = peaks[c * 2 + 1];
        const y0 = half - max * (half - 4);
        const y1 = half - min * (half - 4);
        ctx.fillRect((c / cols) * w, y0, Math.max(1, w / cols - 0.5), Math.max(1, y1 - y0));
      }
      // Exact measured values, top-right (MEAS provenance color).
      const lines = metaRef.current.lines;
      if (lines.length) {
        ctx.font = "9px ui-monospace, monospace";
        ctx.textAlign = "right";
        ctx.fillStyle = MEAS_COLOR;
        ctx.fillText(lines.join("  ·  "), w - 6, 11);
      }
      labelCorners(ctx, w, h, "AFTER EFFECT");
    };
    draw();
    void renderTick;
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(draw) : null;
    if (ro) ro.observe(canvas);
    return () => ro?.disconnect();
  }, [renderTick, status]);

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: STATIC_WAVEFORM_HEIGHT }} />
    </div>
  );
};

/**
 * The clip's FULL live rack (the "current status"): enabled, chainable,
 * production effects in applied order — with the edited effect's LATEST params
 * swapped in so slider drags re-render immediately (other effects read store
 * params). A Gain applied before Normalize therefore visibly shapes the graph.
 */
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

const SPEC_COLS = 160;
const SPECTROGRAM_HEIGHT = 120;

function dbToColor(db: number, minDb: number, maxDb: number): string {
  const v = Math.max(0, Math.min(1, (db - minDb) / (maxDb - minDb)));
  // simple perceptual ramp: dark → blue → cyan → green → yellow
  const r = Math.round(Math.min(1, Math.max(0, v * 1.6 - 0.6)) * 255);
  const g = Math.round(Math.min(1, v * 1.4) * 255);
  const b = Math.round((1 - Math.min(1, v * 1.8)) * 200 + 30);
  return `rgb(${r},${g},${b})`;
}

export const SpectrogramGraph: React.FC<RendererProps> = ({ clipId, kind, frozen }) => {
  const canvasRef = React.useRef<HTMLCanvasElement>(null);
  const historyRef = React.useRef<Float32Array[]>([]);
  const frozenRef = React.useRef(!!frozen);
  frozenRef.current = !!frozen;
  const [zoom, setZoom] = React.useState(1);

  React.useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    let dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
    let cssW = 0, cssH = 0;
    let sr = 48000, minDb = -100, maxDb = -30;
    const resize = () => {
      const r = canvas.getBoundingClientRect();
      cssW = Math.max(1, Math.floor(r.width));
      cssH = Math.max(1, Math.floor(r.height));
      dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
      canvas.width = Math.floor(cssW * dpr);
      canvas.height = Math.floor(cssH * dpr);
    };
    resize();
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(resize) : null;
    if (ro) ro.observe(canvas); else window.addEventListener("resize", resize);

    const draw = () => {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      const w = cssW, h = cssH;
      ctx.fillStyle = FX_GRAPH.bg;
      ctx.fillRect(0, 0, w, h);
      const hist = historyRef.current;
      const cols = Math.max(1, Math.floor(SPEC_COLS / zoom));
      const start = Math.max(0, hist.length - cols);
      const colW = w / cols;
      for (let c = start; c < hist.length; c++) {
        const col = hist[c];
        const binCount = col.length;
        const fftSize = binCount * 2;
        const x = (c - start) * colW;
        for (let y = 0; y < h; y++) {
          const fpos = 1 - y / h;
          const f = FMIN * Math.pow(FMAX / FMIN, fpos);
          const bin = Math.max(0, Math.min(binCount - 1, Math.floor((f * fftSize) / sr)));
          ctx.fillStyle = dbToColor(col[bin], minDb, maxDb);
          ctx.fillRect(x, y, Math.ceil(colW), 1);
        }
      }
      labelCorners(ctx, w, h, kind.toUpperCase(), frozenRef.current ? "⏸ FROZEN" : "● LIVE");
    };

    const unsub = clipId ? audioAnalysisEngine.subscribe(clipId, (frame) => {
      if (frame.sampleRate) sr = frame.sampleRate;
      minDb = frame.minDb; maxDb = frame.maxDb;
      if (!frame.wetSpec) return;
      if (frozenRef.current) { draw(); return; }
      historyRef.current.push(frame.wetSpec.slice());
      const maxCols = SPEC_COLS;
      while (historyRef.current.length > maxCols) historyRef.current.shift();
      draw();
    }) : undefined;

    return () => {
      unsub?.();
      if (ro) ro.disconnect(); else window.removeEventListener("resize", resize);
    };
  }, [clipId, zoom, frozen]);

  return (
    <div className="pb-1">
      <div className="flex gap-2 px-1 pb-1 text-[9px] ui-monospace items-center">
        <span className="text-white/40">Zoom</span>
        {[1, 2, 4].map((z) => (
          <button
            key={z}
            type="button"
            onClick={() => setZoom(z)}
            className={`px-1.5 py-0.5 rounded-[5px] border transition-colors ${zoom === z ? "border-[rgba(155,115,255,0.45)] text-[#B895FF] bg-[rgba(155,115,255,0.12)]" : "border-white/10 text-white/45 hover:text-white/70"}`}
          >
            {z}×
          </button>
        ))}
      </div>
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: SPECTROGRAM_HEIGHT }} />
    </div>
  );
};

// ─── Dispatcher ──────────────────────────────────────────────────────────────

// ═══ Phase 6 shared graph components (the only four) ════════════════════════

const EQ_FULL_HEIGHT = 156;
const EQ_EXPANDED_HEIGHT = 312;
const EQ_COMPACT_HEIGHT = 104;
const DYN_V2_HEIGHT = 104;

/** Map the registry's BiquadConfig set to shared-math band specs. */
function configsToBands(configs: BiquadConfig[], sampleRate: number): EqBandSpec[] {
  return configs.map((c) => ({
    type: c.type as RbjType,
    freq: c.frequency,
    q: c.q ?? 1,
    gainDb: c.gainDb ?? 0,
  }));
}

const SAMPLE_RATE = 48000;

/**
 * A. EqCurveGraph — the ACTUAL filter response, computed by the shared RBJ
 * math (dsp/math.ts), never an artistic representation. Full viewport:
 * 20 Hz–20 kHz log axis, fixed ±18 dB, gridlines, min 220 px (expandable to
 * 360 px) — never clipped. Optional live-spectrum underlay (toggle, OFF by
 * default) clearly labeled as the measured signal.
 */
const EqCurveGraphV2: React.FC<RendererProps & { variant: "full" | "compact" }> = ({ clipId, kind, params, variant }) => {
  const [expanded, setExpanded] = React.useState(false);
  const [overlay, setOverlay] = React.useState(false);
  const height = variant === "compact" ? EQ_COMPACT_HEIGHT : expanded ? EQ_EXPANDED_HEIGHT : EQ_FULL_HEIGHT;

  const paramsRef = React.useRef(params);
  paramsRef.current = params;

  // Primary response: pure math, redraws on parameter change (no signal
  // needed — the curve is the filter, not the audio).
  const modelRef = React.useRef<EqBandSpec[]>([]);
  React.useEffect(() => {
    modelRef.current = configsToBands(collectEqConfigs(kind, paramsRef.current), SAMPLE_RATE);
  }, [kind, JSON.stringify(params)]);

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);

    // Optional measured spectrum underlay (its own normalized scale).
    if (overlay && frame.hasSignal) {
      const binCount = frame.drySpec?.length ?? 1024;
      const fftSize = binCount * 2;
      const sr = frame.sampleRate ?? SAMPLE_RATE;
      ctx.save();
      ctx.globalAlpha = 0.55;
      const specTop = h * 0.45;
      plotWaveform(
        ctx,
        frame.wetSpec ? normalizeSpecToWave(frame.wetSpec) : null,
        w,
        specTop,
        h - specTop,
        "rgba(170,139,255,0.30)",
        1
      );
      void binCount; void fftSize; void sr;
      ctx.restore();
    }

    // Grid + labels (log frequency, ±18 dB fixed).
    drawGrid(
      ctx,
      w,
      h,
      LOG_FREQ_LABELS.map((l) => xAtFreq(l.f, w) / w),
      [0, 0.25, 0.5, 0.75, 1],
      LOG_FREQ_LABELS.map((l) => ({ frac: xAtFreq(l.f, w) / w, text: l.t }))
    );
    // dB axis labels: +18 / 0 / −18.
    ctx.fillStyle = LABEL_COLOR;
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    ctx.fillText("+18", 2, 10);
    ctx.fillText("0", 2, h / 2 - 2);
    ctx.fillText("-18", 2, h - 13);

    // The 0 dB reference line.
    ctx.strokeStyle = "rgba(255,255,255,0.18)";
    ctx.beginPath();
    ctx.moveTo(0, h / 2 + 0.5);
    ctx.lineTo(w, h / 2 + 0.5);
    ctx.stroke();

    // PRIMARY: the actual cascade response (shared RBJ math).
    const bands = modelRef.current;
    ctx.beginPath();
    const points = Math.max(120, Math.floor(w));
    for (let i = 0; i <= points; i++) {
      const f = 20 * Math.pow(1000, i / points);
      const db = bands.length ? eqCascadeResponseDb(bands, f, SAMPLE_RATE) : 0;
      const y = h / 2 - (db / 18) * (h / 2 - PAD_Y);
      const x = PAD_X + (i / points) * (w - PAD_X * 2);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(168,139,250,0.95)";
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.lineWidth = 1;

    // No corner title here: the +18/0/−18 scale, the frequency axis and the
    // Spectrum/Expand toolbar above already identify this graph (spec §54).
  });

  return (
    <div className="pb-1">
      {variant === "full" && (
        <div className="flex items-center gap-1.5 pb-1 text-[9px] ui-monospace">
          <button
            type="button"
            onClick={() => setOverlay((o) => !o)}
            className={`px-1.5 py-0.5 rounded-[5px] border transition-colors ${overlay ? "border-[rgba(155,115,255,0.45)] text-[#B895FF] bg-[rgba(155,115,255,0.12)]" : "border-white/10 text-white/45 hover:text-white/70"}`}
            title="Overlay the live measured spectrum (signal context, not the response)"
          >
            {overlay ? "◉ Spectrum" : "○ Spectrum"}
          </button>
          <button
            type="button"
            onClick={() => setExpanded((e) => !e)}
            className={`px-1.5 py-0.5 rounded-[5px] border transition-colors ${expanded ? "border-[rgba(155,115,255,0.45)] text-[#B895FF] bg-[rgba(155,115,255,0.12)]" : "border-white/10 text-white/45 hover:text-white/70"}`}
          >
            {expanded ? "▾ Shrink" : "▴ Expand"}
          </button>
          <span className="text-white/25 ml-auto">response from filter math</span>
        </div>
      )}
      <canvas
        ref={canvasRef}
        className={FX_GRAPH_CANVAS_CLASS}
        style={{ height }}
      />
    </div>
  );
};

/** Normalize a spectrum Float32Array into a [-1,1] pseudo-waveform for the underlay. */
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
const DynamicsCurveGraphV2: React.FC<RendererProps> = ({ clipId, effectId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const telRef = React.useRef<EffectTelemetryFrame>(emptyTelemetry());
  const [, forceRender] = React.useReducer((n: number) => n + 1, 0);

  // Gate state (measured, published by the worklet on change).
  React.useEffect(() => {
    if (kind !== "noise-gate" || !effectId) return;
    return onGateState(() => forceRender());
  }, [kind, effectId]);

  React.useEffect(() => {
    if (!clipId || !effectId) return;
    return audioAnalysisEngine.subscribeEffectTelemetry(clipId, effectId, (t) => {
      telRef.current = t;
    });
  }, [clipId, effectId]);

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.25, 0.5, 0.75]);

    const RANGE = 60;
    const p = paramsRef.current;
    const num = (k: string, fb: number) => (typeof p[k] === "number" ? (p[k] as number) : fb);
    const toX = (db: number) => (db + RANGE) / RANGE;
    const dbToY = (db: number) => 1 - (db + RANGE) / RANGE;

    // Axis labels.
    ctx.fillStyle = LABEL_COLOR;
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    ctx.fillText("OUT", 2, 10);
    ctx.textAlign = "right";
    ctx.fillText("IN", w - 2, h - 4);

    // Identity reference (dashed).
    ctx.setLineDash([3, 3]);
    ctx.strokeStyle = "rgba(255,255,255,0.14)";
    ctx.beginPath();
    ctx.moveTo(PAD_X, h);
    ctx.lineTo(w - PAD_X, 0);
    ctx.stroke();
    ctx.setLineDash([]);

    // Threshold / ceiling marker.
    const kindDyn = (kind === "compressor" || kind === "limiter" || kind === "noise-gate" || kind === "expander"
      ? kind
      : "compressor") as "compressor" | "limiter" | "noise-gate" | "expander";
    const markerDb =
      kindDyn === "limiter" ? num("ceilingDb", -1) : num("thresholdDb", kindDyn === "noise-gate" ? -45 : kindDyn === "expander" ? -40 : -18);
    const tx = PAD_X + toX(markerDb) * (w - PAD_X * 2);
    if (tx >= 0 && tx <= w) {
      ctx.strokeStyle = MARK_COLOR;
      ctx.setLineDash([4, 3]);
      ctx.beginPath();
      ctx.moveTo(tx + 0.5, 0);
      ctx.lineTo(tx + 0.5, h);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // PRIMARY: the actual transfer curve (shared dynamics math).
    const dynParams: Parameters<typeof dynamicsTransferDb>[2] =
      kindDyn === "limiter"
        ? { thresholdDb: num("thresholdDb", -1.5), ceilingDb: num("ceilingDb", -1) }
        : kindDyn === "noise-gate"
        ? { thresholdDb: num("thresholdDb", -45), rangeDb: num("rangeDb", -60) }
        : kindDyn === "expander"
        ? { thresholdDb: num("thresholdDb", -40), ratio: num("ratio", 2) }
        : {
            thresholdDb: num("thresholdDb", -18),
            ratio: num("ratio", 4),
            kneeDb: num("kneeDb", 6),
            inputGainDb: num("inputGainDb", 0),
            makeupGainDb: num("makeupGainDb", 0),
            mix: num("mix", 100),
          };
    ctx.beginPath();
    const points = Math.max(120, Math.floor(w));
    for (let i = 0; i <= points; i++) {
      const inDb = -RANGE + (i / points) * RANGE;
      const outDb = dynamicsTransferDb(kindDyn, inDb, dynParams);
      const x = PAD_X + toX(inDb) * (w - PAD_X * 2);
      const y = dbToY(outDb) * h;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(168,139,250,0.95)";
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.lineWidth = 1;

    // OUT/IN axis labels only — GR/gate live in the HTML readout row above.
  });

  // Live measured readouts row: per-effect telemetry + gate state.
  const tel = telRef.current;
  const gateOpen =
    kind === "noise-gate" && effectId ? latestGateStates().get(effectId)?.open : undefined;
  const gr = tel.gainReductionDb ?? (tel.inputOutputDeltaDb != null ? -tel.inputOutputDeltaDb : null);

  return (
    <div className="pb-1">
      <div className="flex items-center gap-2 pb-1 text-[9px] ui-monospace">
        {kind === "noise-gate" && (
          <span style={{ color: gateOpen === false ? FX_SIGNAL_WARNING : FX_SIGNAL_OK }}>
            GATE: {gateOpen === undefined ? "—" : gateOpen ? "OPEN" : "CLOSED"}
          </span>
        )}
        {gr != null && Number.isFinite(gr) && (
          <span style={{ color: FX_GRAPH.output }}>
            GR {(kind === "noise-gate" ? -gr : gr) >= 0 ? "" : "+"}
            {(kind === "noise-gate" ? -gr : gr).toFixed(1)} dB
          </span>
        )}
        <span className="text-white/25 ml-auto">curve from DSP math</span>
      </div>
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_V2_HEIGHT }} />
    </div>
  );
};

/**
 * Numeric state: measured readouts without a canvas. `rows` come from the
 * frozen visualization table; values are MEASURED (live frame taps) where the
 * row says so, parameters otherwise — the effect never fakes a number.
 */
const NumericReadoutCard: React.FC<RendererProps & { rows: NumericRowSpec[] }> = ({ clipId, rows, params, kind }) => {
  const frameRef = React.useRef<AudioAnalysisFrame | null>(null);
  const [, forceRender] = React.useReducer((n: number) => n + 1, 0);
  React.useEffect(() => {
    if (!clipId) return;
    return audioAnalysisEngine.subscribe(clipId, (f) => {
      frameRef.current = f;
      forceRender();
    });
  }, [clipId]);

  // Measurement-driven effects (Normalize / Loudness Normalize): the chain
  // compiler receives measurements through its PER-COMPILE params copy —
  // engine state is intentionally never polluted. For the readout rows that
  // derive from the whole-clip measurement (Required Gain), resolve the SAME
  // cached measurement the mixer uses (audio/measure/source-measure.ts) so
  // the UI shows the real number instead of an honest "—".
  const [measured, setMeasured] = React.useState<SourceMeasurements>({});
  React.useEffect(() => {
    if (!clipId || !MEASURE_KINDS.has(kind)) return;
    let cancelled = false;
    (async () => {
      const url = getClipSourceUrl(clipId);
      const ctx = previewAudioMixer.getContext();
      if (!url || !ctx) return;
      const m = await measureSource(ctx, url);
      if (!cancelled) {
        setMeasured(m);
        forceRender();
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [clipId, kind]);

  const mergedParams = React.useMemo(() => {
    if (!MEASURE_KINDS.has(kind)) return params ?? {};
    return {
      __measuredPeakDb: measured.peakDb,
      __measuredLufs: measured.lufs,
      ...params,
    };
  }, [kind, params, measured]);

  return (
    <div className="pb-1">
      <div
        className="rounded-[6px] px-2 py-1 space-y-0.5"
        style={{ background: "#111319", border: "1px solid rgba(255,255,255,0.045)" }}
      >
        {rows.map((row) => (
          <div key={row.label} className="flex items-center justify-between text-[10px] ui-monospace" style={{ minHeight: 16 }}>
            <span style={{ color: FX_GRAPH.label }}>{row.label}</span>
            <span className="tabular-nums" style={{ color: FX_GRAPH.output }}>
              {formatNumericRow(row, mergedParams, frameRef.current)}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
};

// ═══ Router ═════════════════════════════════════════════════════════════════

export const AudioEffectGraph: React.FC<{
  clipId: string;
  effectId: string | undefined;
  kind: string;
  params: Record<string, any>;
}> = ({ clipId, effectId, kind, params }) => {
  // No mode buttons, no headings, no chrome — ONE graph, straight from the
  // frozen visualization table. (User directive: "There will be a graph,
  // that's it." The old Effect/Boundary toggle rendered a before/after
  // boundary view nobody asked for and hid the actual effect graph.)
  const viz = effectVisualization(kind);
  switch (viz?.type) {
    case "eqCurve":
      return <EqCurveGraphV2 clipId={clipId} effectId={effectId} kind={kind} params={params} variant={viz.variant} />;
    case "dynamicsCurve":
      return (
        <>
          <DynamicsCurveGraphV2 clipId={clipId} effectId={effectId} kind={kind} params={params} />
          {viz.withWaveform && (
            <StaticWaveformGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />
          )}
        </>
      );
    case "localWaveform":
      return <WaveformGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "levelMeter":
      return <MeterGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "staticWaveform":
      return <StaticWaveformGraph clipId={clipId} effectId={effectId} kind={kind} params={params} chain={viz.chain ?? "single"} />;
    case "spectralPreview":
      return viz.collapsed ? (
        <details className="pb-1">
          <summary className="cursor-pointer text-[8px] text-white/40 ui-monospace select-none">Spectral view</summary>
          <SpectrumGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />
        </details>
      ) : (
        <SpectrogramGraph clipId={clipId} effectId={effectId} kind={kind} params={params} frozen={false} />
      );
    case "numeric":
      return <NumericReadoutCard clipId={clipId} effectId={effectId} kind={kind} params={params} rows={viz.rows} />;
    case null:
    default:
      return null;
  }
};

/**
 * Phase 6: a card gets a visualization slot only when the frozen table grants
 * one. Reverb, Delay, Saturation, etc. render controls only — no empty canvas,
 * no decorative graph (Audacity model: graph only when it explains).
 */
export function hasAudioEffectGraph(kind: string): boolean {
  return hasEffectVisualization(kind);
}
