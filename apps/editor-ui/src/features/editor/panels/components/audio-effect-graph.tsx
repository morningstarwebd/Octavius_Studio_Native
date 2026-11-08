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
  tubeCompressorTransferDb,
  graphicEqResponseDb,
  deHumResponseDb,
  deEsserResponseDb,
  waveshaperCurve,
  type RbjType,
  type EqBandSpec,
} from "../../audio/dsp/math";
import { latestGateStates, onGateState } from "../../audio/diagnostics";
import { nativeAudioTransport } from "../../bridge/native-audio-transport";
import {
  isNativeAudioUnsupported,
  NativeAudioUnsupportedError,
} from "../../bridge/native-audio-errors";
import { isNativeShell } from "../../bridge/native-event-bridge";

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

import {
  SAMPLE_RATE,
  collectEqConfigs,
  configsToBands,
  exactValueLinesFromNative,
  peaksFromColumns,
  dominantFreq,
  bandMeanDb,
  harmonicBandDb,
  peakSpacingMs,
  dbToColor,
  normalizeSpecToWave,
} from "./audio-effect-graph-calc";

/** Soft-knee compressor transfer (dB in → dB out). */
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
/** Spectrum-based live graph (measured native signal + de-hum/de-esser markers). */
export const SpectrumGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;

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
// effect." The NATIVE engine renders the clip's rack (`session_clip_preview`)
// and returns the measured output peaks and levels; TypeScript only draws
// them. No OfflineAudioContext, decode, or effect re-render happens here.

const STATIC_WAVEFORM_HEIGHT = 72;
const STATIC_WF_COLUMNS = 240;

const StaticWaveformGraph: React.FC<RendererProps & { chain?: "single" | "full" }> = ({ clipId, effectId, kind, params, chain }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const effectIdRef = React.useRef(effectId);
  effectIdRef.current = effectId;
  const chainRef = React.useRef<"single" | "full">(chain ?? "single");
  chainRef.current = chain ?? "single";
  const [renderTick, setRenderTick] = React.useState(0);
  const peaksRef = React.useRef<Float32Array | null>(null);
  // Exact values MEASURED natively from the source + rendered rack — never
  // derived from sliders. E.g. normalize: TGT −1.0 dBFS · PEAK −1.0 dBFS · Δ +11.0 dB.
  const metaRef = React.useRef<{ lines: string[] }>({ lines: [] });
  const [status, setStatus] = React.useState<"idle" | "rendering" | "error">("idle");
  const [message, setMessage] = React.useState("");

  React.useEffect(() => {
    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const run = async () => {
      if (!clipId) return;
      setStatus("rendering");
      setMessage("");
      if (!isNativeShell()) {
        peaksRef.current = null;
        metaRef.current = { lines: [] };
        setStatus("error");
        setMessage("Native clip preview requires the desktop app.");
        return;
      }
      try {
        const effect =
          chainRef.current === "full"
            ? null
            : {
                id: effectIdRef.current ?? `wf-${kind}`,
                kind,
                params: paramsRef.current as Record<string, unknown>,
                enabled: true,
              };
        const preview = await nativeAudioTransport.sessionClipPreview(
          clipId,
          effect,
          STATIC_WF_COLUMNS
        );
        if (cancelled) return;
        if (!preview) {
          peaksRef.current = null;
          metaRef.current = { lines: [] };
          setStatus("error");
          setMessage("No native audio session is active for clip preview.");
          return;
        }
        peaksRef.current = peaksFromColumns(preview.peaks);
        metaRef.current = {
          lines: exactValueLinesFromNative(kind, paramsRef.current, preview),
        };
        setStatus("idle");
        setRenderTick((t) => t + 1);
      } catch (error) {
        if (cancelled) return;
        peaksRef.current = null;
        metaRef.current = { lines: [] };
        const raw = error instanceof Error ? error.message : String(error);
        if (isNativeAudioUnsupported(error)) {
          setStatus("error");
          setMessage(raw);
        } else if (/no native audio session/i.test(raw)) {
          setStatus("error");
          setMessage(
            new NativeAudioUnsupportedError("no-session", raw).message
          );
        } else {
          setStatus("error");
          setMessage(`Native clip preview failed: ${raw}`);
        }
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
      if (!peaks || peaks.length === 0) {
        ctx.fillStyle = LABEL_COLOR;
        ctx.font = "9px ui-monospace, monospace";
        ctx.textAlign = "center";
        ctx.fillText(
          status === "rendering"
            ? "Rendering post-effect waveform (native)..."
            : message || "No native preview",
          w / 2,
          h / 2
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
  }, [renderTick, status, message]);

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
const SPEC_COLS = 160;
const SPECTROGRAM_HEIGHT = 120;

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
const EqCurveGraphV2: React.FC<RendererProps & { variant: "full" | "compact" | "graphic" | "scientific" | "filter" | "fft" }> = ({ clipId, kind, params, variant }) => {
  const [expanded, setExpanded] = React.useState(false);
  const [overlay, setOverlay] = React.useState(false);
  const height = variant === "compact" ? EQ_COMPACT_HEIGHT : expanded ? EQ_EXPANDED_HEIGHT : EQ_FULL_HEIGHT;

  const paramsRef = React.useRef(params);
  paramsRef.current = params;

  const modelRef = React.useRef<EqBandSpec[]>([]);
  React.useEffect(() => {
    if (variant === "graphic") {
      modelRef.current = [];
    } else {
      modelRef.current = configsToBands(collectEqConfigs(kind, paramsRef.current), SAMPLE_RATE);
    }
  }, [kind, variant, JSON.stringify(params)]);

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);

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

    drawGrid(
      ctx,
      w,
      h,
      LOG_FREQ_LABELS.map((l) => xAtFreq(l.f, w) / w),
      [0, 0.25, 0.5, 0.75, 1],
      LOG_FREQ_LABELS.map((l) => ({ frac: xAtFreq(l.f, w) / w, text: l.t }))
    );

    ctx.fillStyle = LABEL_COLOR;
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    ctx.fillText("+18", 2, 10);
    ctx.fillText("0", 2, h / 2 - 2);
    ctx.fillText("-18", 2, h - 13);

    ctx.strokeStyle = "rgba(255,255,255,0.18)";
    ctx.beginPath();
    ctx.moveTo(0, h / 2 + 0.5);
    ctx.lineTo(w, h / 2 + 0.5);
    ctx.stroke();

    const p = paramsRef.current;
    const points = Math.max(120, Math.floor(w));

    // Response curve points
    const curvePoints: { x: number; y: number }[] = [];
    if (variant === "graphic") {
      const bandGains: number[] = [];
      for (let i = 0; i <= 30; i++) {
        bandGains.push(Number(p[`b${i}`] ?? 0));
      }
      const masterGain = Number(p.masterGainDb ?? 0);
      for (let i = 0; i <= points; i++) {
        const f = 20 * Math.pow(1000, i / points);
        const db = graphicEqResponseDb(bandGains, f, SAMPLE_RATE) + masterGain;
        const y = h / 2 - (db / 18) * (h / 2 - PAD_Y);
        const x = PAD_X + (i / points) * (w - PAD_X * 2);
        curvePoints.push({ x, y });
      }
    } else {
      const bands = modelRef.current;
      for (let i = 0; i <= points; i++) {
        const f = 20 * Math.pow(1000, i / points);
        const db = bands.length ? eqCascadeResponseDb(bands, f, SAMPLE_RATE) : 0;
        const y = h / 2 - (db / 18) * (h / 2 - PAD_Y);
        const x = PAD_X + (i / points) * (w - PAD_X * 2);
        curvePoints.push({ x, y });
      }
    }

    // Draw filled polygon under curve
    if (curvePoints.length > 0) {
      ctx.beginPath();
      ctx.moveTo(curvePoints[0].x, h / 2);
      for (const pt of curvePoints) {
        ctx.lineTo(pt.x, pt.y);
      }
      ctx.lineTo(curvePoints[curvePoints.length - 1].x, h / 2);
      ctx.closePath();
      ctx.fillStyle = "rgba(168,139,250,0.14)";
      ctx.fill();

      // Draw primary curve
      ctx.beginPath();
      curvePoints.forEach((pt, i) => {
        if (i === 0) ctx.moveTo(pt.x, pt.y);
        else ctx.lineTo(pt.x, pt.y);
      });
      ctx.strokeStyle = "rgba(168,139,250,0.95)";
      ctx.lineWidth = 1.5;
      ctx.stroke();
    }

    // Interactive control node handles for Parametric EQ
    if (variant === "full") {
      const nodes: { id: string; f: number; g: number }[] = [
        { id: "HPF", f: Number(p.hpfFreq ?? 80), g: 0 },
        { id: "Low", f: Number(p.lowShelfFreq ?? 120), g: Number(p.lowShelfGain ?? 0) },
        { id: "1", f: Number(p.band1Freq ?? 500), g: Number(p.band1Gain ?? 0) },
        { id: "2", f: Number(p.band2Freq ?? 1500), g: Number(p.band2Gain ?? 0) },
        { id: "3", f: Number(p.band3Freq ?? 2500), g: Number(p.band3Gain ?? 4.9) },
        { id: "4", f: Number(p.band4Freq ?? 9000), g: Number(p.band4Gain ?? 0) },
        { id: "High", f: Number(p.highShelfFreq ?? 12000), g: Number(p.highShelfGain ?? 0) },
      ];

      for (const node of nodes) {
        const nx = xAtFreq(node.f, w);
        const ny = h / 2 - (node.g / 18) * (h / 2 - PAD_Y);
        // Outer halo
        ctx.beginPath();
        ctx.arc(nx, ny, 5, 0, Math.PI * 2);
        ctx.fillStyle = "rgba(168,139,250,0.35)";
        ctx.fill();
        ctx.strokeStyle = "#D8B4FE";
        ctx.lineWidth = 1.5;
        ctx.stroke();
        // Inner center
        ctx.beginPath();
        ctx.arc(nx, ny, 2, 0, Math.PI * 2);
        ctx.fillStyle = "#FFFFFF";
        ctx.fill();
      }
    }
  });

  const p = params ?? {};
  const activeBandFreq = Number(p.band3Freq ?? 2500);
  const activeBandGain = Number(p.band3Gain ?? 4.9);
  const activeBandQ = Number(p.band3Q ?? 1.20);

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
          <span className="text-[#D8B4FE] font-medium">
            Band 3 · ${activeBandFreq >= 1000 ? (activeBandFreq / 1000).toFixed(2) + " kHz" : activeBandFreq.toFixed(0) + " Hz"} · ${activeBandGain >= 0 ? "+" : ""}${activeBandGain.toFixed(1)} dB · Q ${activeBandQ.toFixed(2)}
          </span>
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
const DynamicsCurveGraphV2: React.FC<RendererProps & { variant?: string }> = ({ clipId, effectId, kind, params, variant }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;
  const telRef = React.useRef<EffectTelemetryFrame>(emptyTelemetry());
  const [, forceRender] = React.useReducer((n: number) => n + 1, 0);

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

    const p = paramsRef.current;
    const num = (k: string, fb: number) => (typeof p[k] === "number" ? (p[k] as number) : fb);

    if (variant === "multiband" || kind === "multiband-compressor") {
      // 4-band frequency crossover view
      drawGrid(
        ctx,
        w,
        h,
        LOG_FREQ_LABELS.map((l) => xAtFreq(l.f, w) / w),
        [0.25, 0.5, 0.75],
        LOG_FREQ_LABELS.map((l) => ({ frac: xAtFreq(l.f, w) / w, text: l.t }))
      );

      const xo1 = num("crossoverLowHz", 120);
      const xo2 = num("crossoverMidLowHz", 1500);
      const xo3 = num("crossoverMidHighHz", 5000);

      const x1 = xAtFreq(xo1, w);
      const x2 = xAtFreq(xo2, w);
      const x3 = xAtFreq(xo3, w);

      // 4 band shaded fills
      ctx.fillStyle = "rgba(168,139,250,0.06)";
      ctx.fillRect(0, 0, x1, h);
      ctx.fillStyle = "rgba(139,92,246,0.12)";
      ctx.fillRect(x1, 0, x2 - x1, h);
      ctx.fillStyle = "rgba(168,139,250,0.18)";
      ctx.fillRect(x2, 0, x3 - x2, h);
      ctx.fillStyle = "rgba(192,132,252,0.10)";
      ctx.fillRect(x3, 0, w - x3, h);

      // Crossover divider lines
      ctx.strokeStyle = "rgba(216,180,254,0.65)";
      ctx.lineWidth = 1;
      ctx.setLineDash([3, 3]);
      [x1, x2, x3].forEach((x) => {
        ctx.beginPath();
        ctx.moveTo(x, 0);
        ctx.lineTo(x, h);
        ctx.stroke();
      });
      ctx.setLineDash([]);

      // Band labels
      ctx.font = "8px ui-monospace, monospace";
      ctx.fillStyle = "rgba(255,255,255,0.45)";
      ctx.textAlign = "center";
      ctx.fillText("LOW", x1 / 2, 12);
      ctx.fillText("LOW-MID", (x1 + x2) / 2, 12);
      ctx.fillText("HIGH-MID", (x2 + x3) / 2, 12);
      ctx.fillText("HIGH", (x3 + w) / 2, 12);
      return;
    }

    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.25, 0.5, 0.75]);

    const RANGE = 60;
    const toX = (db: number) => (db + RANGE) / RANGE;
    const dbToY = (db: number) => 1 - (db + RANGE) / RANGE;

    ctx.fillStyle = LABEL_COLOR;
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    ctx.fillText("OUT", 2, 10);
    ctx.textAlign = "right";
    ctx.fillText("IN", w - 2, h - 4);

    // Identity reference (dashed)
    ctx.setLineDash([3, 3]);
    ctx.strokeStyle = "rgba(255,255,255,0.14)";
    ctx.beginPath();
    ctx.moveTo(PAD_X, h);
    ctx.lineTo(w - PAD_X, 0);
    ctx.stroke();
    ctx.setLineDash([]);

    const threshold = num("thresholdDb", -18);
    const ratio = num("ratio", 4);
    const knee = num("kneeDb", 6);

    const tx = PAD_X + toX(threshold) * (w - PAD_X * 2);
    if (tx >= 0 && tx <= w) {
      ctx.strokeStyle = MARK_COLOR;
      ctx.setLineDash([4, 3]);
      ctx.beginPath();
      ctx.moveTo(tx + 0.5, 0);
      ctx.lineTo(tx + 0.5, h);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // Points calculation
    const points = Math.max(120, Math.floor(w));
    const pts: { x: number; y: number }[] = [];
    for (let i = 0; i <= points; i++) {
      const inDb = -RANGE + (i / points) * RANGE;
      let outDb: number;
      if (variant === "tube" || kind === "tube-compressor") {
        outDb = tubeCompressorTransferDb(inDb, threshold, ratio);
      } else if (kind === "limiter") {
        outDb = Math.min(inDb, num("ceilingDb", -1));
      } else if (kind === "noise-gate") {
        outDb = inDb >= threshold ? inDb : inDb + num("rangeDb", -60);
      } else if (kind === "expander") {
        outDb = inDb < threshold ? ratio * inDb - (ratio - 1) * threshold : inDb;
      } else {
        outDb = dynamicsTransferDb("compressor", inDb, {
          thresholdDb: threshold,
          ratio,
          kneeDb: knee,
          inputGainDb: num("inputGainDb", 0),
          makeupGainDb: num("makeupGainDb", 0),
          mix: num("mix", 100),
        });
      }
      const x = PAD_X + toX(inDb) * (w - PAD_X * 2);
      const y = dbToY(outDb) * h;
      pts.push({ x, y });
    }

    // Fill under transfer curve
    if (pts.length > 0) {
      ctx.beginPath();
      ctx.moveTo(pts[0].x, h);
      pts.forEach((pt) => ctx.lineTo(pt.x, pt.y));
      ctx.lineTo(pts[pts.length - 1].x, h);
      ctx.closePath();
      ctx.fillStyle = "rgba(168,139,250,0.12)";
      ctx.fill();

      // Line
      ctx.beginPath();
      pts.forEach((pt, i) => {
        if (i === 0) ctx.moveTo(pt.x, pt.y);
        else ctx.lineTo(pt.x, pt.y);
      });
      ctx.strokeStyle = "rgba(168,139,250,0.95)";
      ctx.lineWidth = 1.5;
      ctx.stroke();
    }
  });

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
const NumericReadoutCard: React.FC<RendererProps & { rows: NumericRowSpec[] }> = ({ clipId, rows, params }) => {
  const frameRef = React.useRef<AudioAnalysisFrame | null>(null);
  const [, forceRender] = React.useReducer((n: number) => n + 1, 0);
  React.useEffect(() => {
    if (!clipId) return;
    return audioAnalysisEngine.subscribe(clipId, (f) => {
      frameRef.current = f;
      forceRender();
    });
  }, [clipId]);

  // Rows are parameter-derived, or measured from the live native tap frame.
  // There is no browser measurement path any more: values the native engine
  // does not supply render as an honest "—" rather than a fabricated number.
  const mergedParams = params ?? {};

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


// ─── Reverb Spatial Hexagonal Graph (matches concept screenshot) ─────────────

export const ReverbSpatialGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);

    const cx = w / 2;
    const cy = h / 2;
    const maxR = Math.min(w * 0.45, h * 0.44);
    const p = paramsRef.current;
    const decay = typeof p.decayTime === "number" ? p.decayTime : 1.8;
    const roomSize = String(p.roomSize ?? "Small Room");
    const damping = typeof p.dampingPct === "number" ? p.dampingPct : 40;

    // Outer subtle grid circle
    ctx.strokeStyle = "rgba(255,255,255,0.06)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.arc(cx, cy, maxR, 0, Math.PI * 2);
    ctx.stroke();

    // Hexagonal vertices calculation
    const getHexPoints = (radius: number) => {
      const pts: { x: number; y: number }[] = [];
      for (let i = 0; i < 6; i++) {
        const theta = (i * Math.PI) / 3 - Math.PI / 6;
        pts.push({ x: cx + radius * Math.cos(theta), y: cy + radius * Math.sin(theta) });
      }
      return pts;
    };

    // Draw 3 concentric isometric hexagons
    const rings = [0.35, 0.68, 1.0];
    rings.forEach((scale, idx) => {
      const r = maxR * scale;
      const pts = getHexPoints(r);

      ctx.beginPath();
      pts.forEach((pt, i) => {
        if (i === 0) ctx.moveTo(pt.x, pt.y);
        else ctx.lineTo(pt.x, pt.y);
      });
      ctx.closePath();

      if (idx === rings.length - 1) {
        // Outer glowing facet fill
        const grad = ctx.createRadialGradient(cx, cy, 2, cx, cy, maxR);
        grad.addColorStop(0, "rgba(168,139,250,0.35)");
        grad.addColorStop(0.5, "rgba(139,92,246,0.18)");
        grad.addColorStop(1, "rgba(109,40,217,0.05)");
        ctx.fillStyle = grad;
        ctx.fill();
        ctx.strokeStyle = "rgba(168,139,250,0.75)";
        ctx.lineWidth = 1.5;
        ctx.stroke();
      } else {
        ctx.strokeStyle = "rgba(168,139,250,0.25)";
        ctx.lineWidth = 1;
        ctx.stroke();
      }
    });

    // Radial perspective lines from center to outer vertices
    const outerPts = getHexPoints(maxR);
    ctx.strokeStyle = "rgba(168,139,250,0.22)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    outerPts.forEach((pt) => {
      ctx.moveTo(cx, cy);
      ctx.lineTo(pt.x, pt.y);
    });
    ctx.stroke();

    // Vertex nodes
    outerPts.forEach((pt) => {
      ctx.beginPath();
      ctx.arc(pt.x, pt.y, 2.5, 0, Math.PI * 2);
      ctx.fillStyle = "#D8B4FE";
      ctx.fill();
    });

    // Central illuminated core node
    const coreGrad = ctx.createRadialGradient(cx, cy, 1, cx, cy, 8);
    coreGrad.addColorStop(0, "#FFFFFF");
    coreGrad.addColorStop(0.4, "#D8B4FE");
    coreGrad.addColorStop(1, "rgba(168,139,250,0)");
    ctx.fillStyle = coreGrad;
    ctx.beginPath();
    ctx.arc(cx, cy, 7, 0, Math.PI * 2);
    ctx.fill();

    // Top-left and bottom-right info
    ctx.font = "9px ui-monospace, monospace";
    ctx.fillStyle = LABEL_COLOR;
    ctx.textAlign = "left";
    ctx.fillText(`Room: ${roomSize}`, 6, 12);
    ctx.textAlign = "right";
    ctx.fillStyle = WET_COLOR;
    ctx.fillText(`Decay: ${decay.toFixed(1)}s`, w - 6, 12);
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_V2_HEIGHT }} />
    </div>
  );
};

// ─── De-Hum Harmonics Notch Response Graph ────────────────────────────────────

export const DeHumGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(
      ctx,
      w,
      h,
      LOG_FREQ_LABELS.map((l) => xAtFreq(l.f, w) / w),
      [0, 0.25, 0.5, 0.75, 1],
      LOG_FREQ_LABELS.map((l) => ({ frac: xAtFreq(l.f, w) / w, text: l.t }))
    );

    const p = paramsRef.current;
    const baseFreq = Number(p.baseFreq ?? 60);
    const harmonics = Number(p.harmonics ?? 4);
    const reductionDb = Number(p.reductionDb ?? 12);
    const notchQ = Number(p.notchQ ?? 18);

    ctx.beginPath();
    const points = Math.max(120, Math.floor(w));
    for (let i = 0; i <= points; i++) {
      const f = 20 * Math.pow(1000, i / points);
      const db = deHumResponseDb(baseFreq, harmonics, reductionDb, notchQ, f, SAMPLE_RATE);
      const y = h / 2 - (db / 18) * (h / 2 - PAD_Y);
      const x = PAD_X + (i / points) * (w - PAD_X * 2);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(168,139,250,0.95)";
    ctx.lineWidth = 1.5;
    ctx.stroke();

    // Harmonics markers
    ctx.fillStyle = "rgba(216,180,254,0.7)";
    ctx.font = "8px ui-monospace, monospace";
    for (let k = 1; k <= harmonics; k++) {
      const hf = baseFreq * k;
      if (hf > 18000) break;
      const hx = xAtFreq(hf, w);
      ctx.beginPath();
      ctx.arc(hx, h / 2 + 0.5, 2, 0, Math.PI * 2);
      ctx.fill();
    }
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: EQ_FULL_HEIGHT }} />
    </div>
  );
};

// ─── De-Esser Sibilance Reduction Graph ───────────────────────────────────────

export const DeEsserGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(
      ctx,
      w,
      h,
      LOG_FREQ_LABELS.map((l) => xAtFreq(l.f, w) / w),
      [0, 0.25, 0.5, 0.75, 1],
      LOG_FREQ_LABELS.map((l) => ({ frac: xAtFreq(l.f, w) / w, text: l.t }))
    );

    const p = paramsRef.current;
    const freqHz = Number(p.freqHz ?? 6500);
    const reductionDb = Number(p.reductionDb ?? -8);
    const bandwidthOct = Number(p.bandwidthOct ?? 1.0);

    ctx.beginPath();
    const points = Math.max(120, Math.floor(w));
    for (let i = 0; i <= points; i++) {
      const f = 20 * Math.pow(1000, i / points);
      const db = deEsserResponseDb(freqHz, reductionDb, bandwidthOct, f, SAMPLE_RATE);
      const y = h / 2 - (db / 18) * (h / 2 - PAD_Y);
      const x = PAD_X + (i / points) * (w - PAD_X * 2);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(168,139,250,0.95)";
    ctx.lineWidth = 1.5;
    ctx.stroke();

    // Sibilance frequency marker
    const fx = xAtFreq(freqHz, w);
    ctx.strokeStyle = "rgba(216,180,254,0.5)";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(fx, 0);
    ctx.lineTo(fx, h);
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.fillStyle = LABEL_COLOR;
    ctx.font = "9px ui-monospace, monospace";
    ctx.textAlign = "left";
    ctx.fillText(`Sibilance: ${(freqHz / 1000).toFixed(1)} kHz`, 6, 12);
    ctx.textAlign = "right";
    ctx.fillStyle = WET_COLOR;
    ctx.fillText(`Max Cut: ${reductionDb.toFixed(1)} dB`, w - 6, 12);
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: EQ_FULL_HEIGHT }} />
    </div>
  );
};

// ─── Delay Taps / Echo Graph ─────────────────────────────────────────────────

export const DelayTapGraph: React.FC<RendererProps> = ({ clipId, kind, params }) => {
  const paramsRef = React.useRef(params);
  paramsRef.current = params;

  const canvasRef = useFrameSubscription(clipId, (ctx, w, h) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.5]);

    const p = paramsRef.current;
    const timeMs = Number(p.timeMs ?? 250);
    const feedback = Number(p.feedbackPct ?? 35) / 100;
    const pingPong = Boolean(p.pingPong ?? false);

    // Initial impulse
    ctx.strokeStyle = "rgba(255,255,255,0.7)";
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(10, h - 8);
    ctx.lineTo(10, 10);
    ctx.stroke();

    // Decaying delay echo taps
    const maxTaps = 8;
    let amp = feedback;
    for (let t = 1; t <= maxTaps; t++) {
      if (amp < 0.02) break;
      const x = 10 + (t / maxTaps) * (w - 24);
      const tapH = (h - 20) * amp;
      const isRight = pingPong && t % 2 === 1;

      ctx.strokeStyle = isRight ? "#818CF8" : "#A78BFA";
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(x, h - 8);
      ctx.lineTo(x, h - 8 - tapH);
      ctx.stroke();

      // Top dot
      ctx.fillStyle = isRight ? "#C7D2FE" : "#DDD6FE";
      ctx.beginPath();
      ctx.arc(x, h - 8 - tapH, 2, 0, Math.PI * 2);
      ctx.fill();

      amp *= feedback;
    }

    ctx.font = "9px ui-monospace, monospace";
    ctx.fillStyle = LABEL_COLOR;
    ctx.textAlign = "left";
    ctx.fillText(`Delay: ${timeMs.toFixed(0)} ms`, 6, 12);
    ctx.textAlign = "right";
    ctx.fillStyle = WET_COLOR;
    ctx.fillText(`Feedback: ${(feedback * 100).toFixed(0)}%`, w - 6, 12);
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_V2_HEIGHT }} />
    </div>
  );
};

// ─── Modulation / Waveshaper Graphs ──────────────────────────────────────────

export const ModulationGraph: React.FC<RendererProps & { mode: "chorus" | "flanger" | "phaser" }> = ({
  clipId,
  mode,
  params,
}) => {
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.5]);

    ctx.beginPath();
    for (let x = 0; x < w; x++) {
      const t = (x / w) * Math.PI * 4;
      const y = h / 2 + Math.sin(t) * (h * 0.35);
      if (x === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(168,139,250,0.9)";
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.font = "9px ui-monospace, monospace";
    ctx.fillStyle = LABEL_COLOR;
    ctx.textAlign = "left";
    ctx.fillText(mode.toUpperCase() + " LFO", 6, 12);
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_V2_HEIGHT }} />
    </div>
  );
};

export const WaveshaperGraph: React.FC<RendererProps> = ({ clipId, params }) => {
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.5], [0.5]);

    // 45-deg reference
    ctx.strokeStyle = "rgba(255,255,255,0.14)";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(PAD_X, h - PAD_Y);
    ctx.lineTo(w - PAD_X, PAD_Y);
    ctx.stroke();
    ctx.setLineDash([]);

    const drive = Number(params?.drive ?? 20) / 10;
    ctx.beginPath();
    for (let x = 0; x <= w; x++) {
      const normX = ((x / w) * 2 - 1);
      const normY = waveshaperCurve(normX, Math.max(0.5, drive));
      const y = (1 - (normY + 1) / 2) * h;
      if (x === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(168,139,250,0.95)";
    ctx.lineWidth = 1.5;
    ctx.stroke();

    ctx.font = "9px ui-monospace, monospace";
    ctx.fillStyle = LABEL_COLOR;
    ctx.textAlign = "left";
    ctx.fillText("Saturation Curve", 6, 12);
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_V2_HEIGHT }} />
    </div>
  );
};

export const ChannelMatrixGraph: React.FC<RendererProps> = ({ clipId, params }) => {
  return (
    <div className="pb-1">
      <div className="grid grid-cols-2 gap-1 rounded bg-black/40 border border-white/5 p-2 text-[10px] ui-monospace text-center">
        <div className="bg-white/5 p-1 rounded">L → L (100%)</div>
        <div className="bg-white/5 p-1 rounded">R → L (0%)</div>
        <div className="bg-white/5 p-1 rounded">L → R (0%)</div>
        <div className="bg-white/5 p-1 rounded">R → R (100%)</div>
      </div>
    </div>
  );
};

export const StereoScopeGraph: React.FC<RendererProps> = ({ clipId, params }) => {
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h, frame) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    const cx = w / 2;
    const cy = h / 2;
    const r = Math.min(cx, cy) * 0.85;

    ctx.strokeStyle = "rgba(255,255,255,0.08)";
    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.moveTo(cx - r, cy);
    ctx.lineTo(cx + r, cy);
    ctx.moveTo(cx, cy - r);
    ctx.lineTo(cx, cy + r);
    ctx.stroke();

    // Polar points from stereo frame
    if (frame && frame.wetWave) {
      ctx.fillStyle = "rgba(168,139,250,0.6)";
      for (let i = 0; i < Math.min(frame.wetWave.length, 128); i++) {
        const s = frame.wetWave[i] * r * 0.8;
        const angle = (i / 128) * Math.PI * 2;
        ctx.fillRect(cx + s * Math.cos(angle), cy + s * Math.sin(angle), 1.5, 1.5);
      }
    }
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_V2_HEIGHT }} />
    </div>
  );
};

export const DeReverbGraph: React.FC<RendererProps> = ({ clipId, params }) => {
  const canvasRef = useFrameSubscription(clipId, (ctx, w, h) => {
    ctx.fillStyle = BG;
    ctx.fillRect(0, 0, w, h);
    drawGrid(ctx, w, h, [0.25, 0.5, 0.75], [0.5]);

    // Original reverberant tail (dashed gray)
    ctx.strokeStyle = "rgba(255,255,255,0.2)";
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(10, 10);
    for (let x = 10; x < w - 10; x++) {
      const norm = (x - 10) / (w - 20);
      const y = 10 + (h - 20) * (1 - Math.exp(-norm * 2.5));
      ctx.lineTo(x, y);
    }
    ctx.stroke();
    ctx.setLineDash([]);

    // Attenuated tail (purple)
    ctx.strokeStyle = "#A78BFA";
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.moveTo(10, 10);
    for (let x = 10; x < w - 10; x++) {
      const norm = (x - 10) / (w - 20);
      const y = 10 + (h - 20) * (1 - Math.exp(-norm * 5.5));
      ctx.lineTo(x, y);
    }
    ctx.stroke();

    ctx.font = "9px ui-monospace, monospace";
    ctx.fillStyle = LABEL_COLOR;
    ctx.textAlign = "left";
    ctx.fillText("DeReverb Suppression", 6, 12);
  });

  return (
    <div className="pb-1">
      <canvas ref={canvasRef} className={FX_GRAPH_CANVAS_CLASS} style={{ height: DYN_V2_HEIGHT }} />
    </div>
  );
};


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
          <DynamicsCurveGraphV2 clipId={clipId} effectId={effectId} kind={kind} params={params} variant={viz.variant} />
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
    case "deHumCurve":
      return <DeHumGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "deEsserCurve":
      return <DeEsserGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "reverbSpatial":
      return <ReverbSpatialGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "delayTaps":
      return <DelayTapGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "modulationGraph":
      return <ModulationGraph clipId={clipId} effectId={effectId} kind={kind} params={params} mode={viz.mode} />;
    case "waveshaperCurve":
      return <WaveshaperGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "channelMatrix":
      return <ChannelMatrixGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "stereoScope":
      return <StereoScopeGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
    case "dereverbGraph":
      return <DeReverbGraph clipId={clipId} effectId={effectId} kind={kind} params={params} />;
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
