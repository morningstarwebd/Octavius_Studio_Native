import React, { useEffect, useRef } from "react";
import { audioAnalysisEngine, AudioAnalysisFrame } from "./audio-analysis-engine";

type ScopeMode = "waveform" | "spectrum";

interface AudioScopeProps {
  clipId?: string | null;
  mode?: ScopeMode;
  showDry?: boolean;
  showWet?: boolean;
  /** Fill the background (true) vs transparent (false, for inline over panels). */
  filled?: boolean;
  className?: string;
  style?: React.CSSProperties;
}

const DRY_COLOR = "rgba(148,163,184,0.55)"; // faint slate outline
const WET_COLOR = "rgba(34,211,238,0.9)"; // bright cyan fill
const WET_LINE = "rgba(34,211,238,0.95)";

/**
 * AudioScope — a purely OBSERVATIONAL canvas probe.
 *
 * It now subscribes to the shared AudioAnalysisEngine and paints the measured
 * dry/wet frames. It NEVER calls an AnalyserNode itself, and it NEVER animates
 * from parameters — when there is no real signal it shows the empty state.
 * Driven by the engine's single rAF, so it stays in sync with playback.
 */
export const AudioScope: React.FC<AudioScopeProps> = ({
  clipId,
  mode = "spectrum",
  showDry = true,
  showWet = true,
  filled = true,
  className,
  style,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const modeRef = useRef(mode);
  modeRef.current = mode;
  const showDryRef = useRef(showDry);
  showDryRef.current = showDry;
  const showWetRef = useRef(showWet);
  showWetRef.current = showWet;
  const filledRef = useRef(filled);
  filledRef.current = filled;

  useEffect(() => {
    const canvas = canvasRef.current;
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

    const drawEmpty = () => {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, cssW, cssH);
      if (filledRef.current) {
        ctx.fillStyle = "rgba(10,12,16,0.55)";
        ctx.fillRect(0, 0, cssW, cssH);
      }
      ctx.strokeStyle = "rgba(148,163,184,0.22)";
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, cssH / 2);
      ctx.lineTo(cssW, cssH / 2);
      ctx.stroke();
    };

    const render = (frame: AudioAnalysisFrame) => {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, cssW, cssH);
      if (filledRef.current) {
        ctx.fillStyle = "rgba(10,12,16,0.55)";
        ctx.fillRect(0, 0, cssW, cssH);
      }
      if (!frame.hasSignal || (!frame.drySpec && !frame.wetSpec && !frame.dryWave && !frame.wetWave)) {
        drawEmpty();
        return;
      }
      if (modeRef.current === "waveform") {
        drawWaveform(ctx, frame, cssW, cssH, showDryRef.current, showWetRef.current);
      } else {
        drawSpectrum(ctx, frame, cssW, cssH, showDryRef.current, showWetRef.current);
      }
    };

    const unsub = clipId ? audioAnalysisEngine.subscribe(clipId, render) : undefined;

    return () => {
      unsub?.();
      if (ro) ro.disconnect();
      else window.removeEventListener("resize", resize);
    };
  }, [clipId]);

  return (
    <canvas
      ref={canvasRef}
      className={className}
      style={{ width: "100%", height: "100%", display: "block", ...style }}
    />
  );
};

// --- Drawing helpers (module-scoped, allocation-light) ---

function drawSpectrum(
  ctx: CanvasRenderingContext2D,
  frame: AudioAnalysisFrame,
  w: number,
  h: number,
  showDry: boolean,
  showWet: boolean
): void {
  const FMIN = 20;
  const FMAX = 20000;
  const sr = frame.sampleRate ?? 48000;
  const binCount = frame.drySpec?.length ?? frame.wetSpec?.length ?? 1024;
  const fftSize = binCount * 2;
  const minDb = frame.minDb;
  const maxDb = frame.maxDb;
  const dbToY = (db: number) => {
    const v = (db - minDb) / (maxDb - minDb);
    return h - Math.max(0, Math.min(1, v)) * h;
  };
  const freqAt = (x: number) => FMIN * Math.pow(FMAX / FMIN, x / w);
  const binAt = (x: number) => {
    const f = freqAt(x);
    return Math.max(0, Math.min(binCount - 1, Math.round((f * fftSize) / sr)));
  };

  if (showWet && frame.wetSpec) {
    const data = frame.wetSpec;
    ctx.beginPath();
    ctx.moveTo(0, h);
    for (let x = 0; x <= w; x++) {
      const b0 = binAt(x);
      const b1 = binAt(x + 1);
      let max = minDb;
      for (let b = b0; b <= b1; b++) if (data[b] > max) max = data[b];
      const y = dbToY(max);
      ctx.lineTo(x, y);
    }
    ctx.lineTo(w, h);
    ctx.closePath();
    ctx.fillStyle = WET_COLOR;
    ctx.globalAlpha = 0.85;
    ctx.fill();
    ctx.globalAlpha = 1;
  }

  if (showDry && frame.drySpec) {
    const data = frame.drySpec;
    ctx.beginPath();
    for (let x = 0; x <= w; x++) {
      const b0 = binAt(x);
      const b1 = binAt(x + 1);
      let max = minDb;
      for (let b = b0; b <= b1; b++) if (data[b] > max) max = data[b];
      const y = dbToY(max);
      if (x === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = DRY_COLOR;
    ctx.lineWidth = 1;
    ctx.stroke();
  }
}

function drawWaveform(
  ctx: CanvasRenderingContext2D,
  frame: AudioAnalysisFrame,
  w: number,
  h: number,
  showDry: boolean,
  showWet: boolean
): void {
  const mapY = (v: number) => h / 2 - v * (h / 2);

  if (showDry && frame.dryWave) {
    const data = frame.dryWave;
    const n = data.length;
    ctx.beginPath();
    for (let x = 0; x <= w; x++) {
      const i = Math.min(n - 1, Math.floor((x / w) * (n - 1)));
      const y = mapY(data[i]);
      if (x === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = DRY_COLOR;
    ctx.lineWidth = 1;
    ctx.stroke();
  }

  if (showWet && frame.wetWave) {
    const data = frame.wetWave;
    const n = data.length;
    ctx.beginPath();
    for (let x = 0; x <= w; x++) {
      const i = Math.min(n - 1, Math.floor((x / w) * (n - 1)));
      const y = mapY(data[i]);
      if (x === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = WET_LINE;
    ctx.lineWidth = 1.5;
    ctx.stroke();
  }
}

export default AudioScope;
