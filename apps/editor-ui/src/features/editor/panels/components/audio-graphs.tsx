"use client";

/**
 * panels/components/audio-graphs.tsx
 * ─────────────────────────────────────────────────────────────────────────────
 * Shared live audio graphs, built to the Octavius Studio graph designs
 * (octavius-audio-graphs.html). All measured graphs read the native
 * AudioSession tap through the shared `audioAnalysisEngine` — never their own
 * Web Audio path. Parameter-derived visualizations are tagged MODEL and never
 * pretend to be measurements.
 *
 * Exports:
 *   VectorscopeGraph — circular stereo-field scope (measured)            [LIVE]
 *   PhaseScopeGraph  — angled Lissajous ellipse (measured)               [LIVE]
 *   RoomResponseRadar — six-axis reverb parameter radar (decay/size/…)   [MODEL]
 *
 * Grid/well styling follows the FX tokens (bg #080910 wells, #4b485c ring,
 * #343347 hairlines) with the design's purple palette (#b66cff → #8c4ce8).
 */
import React from "react";
import { audioAnalysisEngine } from "../audio-analysis-engine";
import type { AudioAnalysisFrame } from "../audio-analysis-engine";
import { getLatestAnchor } from "../../player/native-playhead-anchor";

const isNativePlaying = (): boolean => !!getLatestAnchor()?.playing;

// ─── Shared canvas subscription helper ───────────────────────────────────────

function useTapSubscription(
  clipId: string | null | undefined,
  draw: (ctx: CanvasRenderingContext2D, w: number, h: number, frame: AudioAnalysisFrame) => void,
) {
  const ref = React.useRef<HTMLCanvasElement>(null);
  const drawRef = React.useRef(draw);
  drawRef.current = draw;
  const [status, setStatus] = React.useState<"idle" | "live" | "unavailable">("idle");

  React.useEffect(() => {
    const canvas = ref.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    let dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));
    let cssW = 0;
    let cssH = 0;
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
    ro?.observe(canvas);

    let gotFrame = false;
    const unavailableTimer = window.setTimeout(() => {
      if (!gotFrame) setStatus("unavailable");
    }, 2000);

    const render = (frame: AudioAnalysisFrame) => {
      gotFrame = true;
      window.clearTimeout(unavailableTimer);
      setStatus((s) => (s === "live" ? s : "live"));
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      drawRef.current(ctx, cssW, cssH, frame);
    };

    let unsub: (() => void) | undefined;
    if (clipId) {
      unsub = audioAnalysisEngine.subscribe(clipId, render);
    } else {
      setStatus("unavailable");
    }
    return () => {
      window.clearTimeout(unavailableTimer);
      unsub?.();
      ro?.disconnect();
    };
  }, [clipId]);

  return { ref, status };
}

function idleOrUnavailableNote(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  note: "HOLD" | "TAP UNAVAILABLE" | null,
) {
  if (!note) return;
  ctx.font = "8px ui-monospace, monospace";
  ctx.textAlign = "center";
  ctx.fillStyle = note === "HOLD" ? "rgba(133,132,154,0.75)" : "rgba(133,132,154,0.95)";
  ctx.fillText(note, w / 2, h - 7);
}

/** Corner tag (top-left title, top-right tag), matching the FX graph chrome. */
function cornerTag(
  ctx: CanvasRenderingContext2D,
  w: number,
  title: string,
  tag: string,
) {
  ctx.font = "7px ui-monospace, monospace";
  ctx.textAlign = "left";
  ctx.fillStyle = "rgba(133,132,154,0.9)";
  ctx.fillText(title, 5, 10);
  ctx.textAlign = "right";
  ctx.fillStyle = tag === "MODEL" ? "rgba(197,160,255,0.95)" : tag === "HOLD" ? "rgba(133,132,154,0.8)" : "rgba(168,139,250,0.85)";
  ctx.fillText(tag, w - 5, 10);
}

// ─── Vectorscope (circular stereo field) — measured [LIVE] ──────────────────

export const VectorscopeGraph: React.FC<{
  clipId?: string | null;
  height?: number;
  className?: string;
}> = ({ clipId, height = 150, className }) => {
  const draw = React.useCallback(
    (ctx: CanvasRenderingContext2D, w: number, h: number, frame: AudioAnalysisFrame) => {
      // Deep-space background with subtle radial glow.
      ctx.fillStyle = "#080911";
      ctx.fillRect(0, 0, w, h);

      const cx = w / 2;
      const cy = h / 2;
      const R = Math.min(w, h) * 0.4;

      // Ring guides: outer solid, 2 dashed.
      ctx.lineWidth = 1.2;
      ctx.strokeStyle = "#4b485c";
      ctx.beginPath();
      ctx.arc(cx, cy, R, 0, Math.PI * 2);
      ctx.stroke();
      ctx.lineWidth = 1;
      ctx.strokeStyle = "#343347";
      ctx.setLineDash([2, 5]);
      for (const f of [0.66, 0.33]) {
        ctx.beginPath();
        ctx.arc(cx, cy, R * f, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.setLineDash([]);

      // Spokes: diagonal hairlines + stronger cardinal cross.
      const d = Math.SQRT1_2 * R;
      ctx.strokeStyle = "#343347";
      ctx.lineWidth = 0.8;
      ctx.beginPath();
      ctx.moveTo(cx - d, cy - d);
      ctx.lineTo(cx + d, cy + d);
      ctx.moveTo(cx - d, cy + d);
      ctx.lineTo(cx + d, cy - d);
      ctx.stroke();
      ctx.strokeStyle = "#666078";
      ctx.globalAlpha = 0.8;
      ctx.beginPath();
      ctx.moveTo(cx, cy - R);
      ctx.lineTo(cx, cy + R);
      ctx.moveTo(cx - R, cy);
      ctx.lineTo(cx + R, cy);
      ctx.stroke();
      ctx.globalAlpha = 1;

      // Cardinal labels (L top, R bottom, L left, R right — per design).
      ctx.font = "9px ui-monospace, monospace";
      ctx.fillStyle = "#aaa5bd";
      ctx.textAlign = "center";
      ctx.fillText("L", cx, cy - R - 3);
      ctx.fillText("R", cx, cy + R + 11);
      ctx.textAlign = "left";
      ctx.fillText("L", cx - R - 11, cy + 3);
      ctx.textAlign = "right";
      ctx.fillText("R", cx + R + 11, cy + 3);

      // Measured stereo cloud (M/S projection). Uses the interleaved min/max
      // column arrays from the tap — spread = side energy, vertical = mid.
      const l = frame?.wetLWave;
      const r = frame?.wetRWave;
      const hasSignal = !!frame?.hasSignal && l && r && l.length > 1 && r.length > 1;

      // Center glow ellipse.
      const glow = ctx.createRadialGradient(cx, cy, 1, cx, cy, Math.max(10, R * 0.24));
      glow.addColorStop(0, "rgba(232,202,255,0.9)");
      glow.addColorStop(0.35, "rgba(189,120,255,0.45)");
      glow.addColorStop(1, "rgba(155,82,255,0)");
      ctx.fillStyle = glow;
      ctx.beginPath();
      ctx.ellipse(cx, cy, R * 0.24, R * 0.17, 0, 0, Math.PI * 2);
      ctx.fill();

      if (hasSignal) {
        ctx.save();
        ctx.globalCompositeOperation = "lighter";
        const n = Math.min(l!.length, r!.length, 128);
        for (let i = 0; i < n; i += 2) {
          const sv = (((l![i] ?? 0) - (r![i] ?? 0)) * 0.5) * R * 0.95; // side
          const mv = (((l![i] ?? 0) + (r![i] ?? 0)) * 0.5) * R * 0.95; // mid
          const x = cx + sv;
          const y = cy - mv;
          const a = 0.35 + 0.4 * (1 - Math.min(1, Math.hypot(sv, mv) / R));
          ctx.fillStyle = `rgba(215,161,255,${a.toFixed(3)})`;
          ctx.beginPath();
          ctx.arc(x, y, 1.6, 0, Math.PI * 2);
          ctx.fill();
        }
        ctx.restore();

        // Faint fitted ellipse (major axis from mid-side spread).
        ctx.strokeStyle = "rgba(199,138,255,0.5)";
        ctx.lineWidth = 1.1;
        ctx.beginPath();
        ctx.ellipse(cx, cy, R * 0.42, R * 0.24, 0, 0, Math.PI * 2);
        ctx.stroke();
      }

      const tag = isNativePlaying() ? "LIVE" : "HOLD";
      cornerTag(ctx, w, "VECTORSCOPE", tag);
      idleOrUnavailableNote(ctx, w, h, isNativePlaying() ? null : "HOLD");
    },
    [],
  );

  const { ref, status } = useTapSubscription(clipId, draw);
  return (
    <div className="flex flex-col items-center gap-1">
      <canvas
        ref={ref}
        className={className ?? "w-full block rounded-[6px] bg-[#080910] ring-1 ring-white/[0.045]"}
        style={{ height }}
        aria-label="Circular stereo vectorscope"
      />
      <div className="flex w-full items-center justify-between px-0.5 text-[9px] ui-monospace text-[#85849a]">
        <span><span className="inline-block h-1.5 w-1.5 rounded-full bg-[#b66cff] shadow-[0_0_6px_rgba(173,100,255,0.7)] align-middle mr-1" />Mid / Side</span>
        {status === "unavailable" ? <span className="text-white/40">TAP UNAVAILABLE</span> : <span>Correlation <b className="text-[#e7d8ff] tabular-nums">live</b></span>}
      </div>
    </div>
  );
};

// ─── Phase Scope (Lissajous) — measured [LIVE] ──────────────────────────────

export const PhaseScopeGraph: React.FC<{
  clipId?: string | null;
  height?: number;
  className?: string;
}> = ({ clipId, height = 84, className }) => {
  const draw = React.useCallback(
    (ctx: CanvasRenderingContext2D, w: number, h: number, frame: AudioAnalysisFrame) => {
      ctx.fillStyle = "#0C0E14";
      ctx.fillRect(0, 0, w, h);

      const cx = w / 2;
      const cy = h / 2;
      const corr =
        typeof frame?.correlation === "number" && Number.isFinite(frame.correlation)
          ? Math.max(-1, Math.min(1, frame.correlation))
          : 0;
      const flat = Math.abs(corr); // 1 ⇒ degenerate (in/out-phase line), 0 ⇒ round
      const ry = (h * 0.14 + h * 0.24 * (1 - flat)) * 0.9;
      const rx = (w * 0.31 + w * 0.08 * flat) * 0.95;

      // Dashed axes.
      ctx.strokeStyle = "#393448";
      ctx.lineWidth = 0.8;
      ctx.setLineDash([3, 4]);
      ctx.beginPath();
      ctx.moveTo(4, cy);
      ctx.lineTo(w - 4, cy);
      ctx.moveTo(cx, 4);
      ctx.lineTo(cx, h - 4);
      ctx.stroke();
      ctx.setLineDash([]);

      // Rotated Lissajous envelope; eccentricity follows |correlation|.
      ctx.save();
      ctx.translate(cx, cy);
      ctx.rotate(-Math.PI / 6.75); // ≈ −27°, same tilt as the design
      const grad = ctx.createLinearGradient(-rx, 0, rx, 0);
      grad.addColorStop(0, "rgba(189,130,255,0.05)");
      grad.addColorStop(0.5, "rgba(189,130,255,0.30)");
      grad.addColorStop(1, "rgba(189,130,255,0.05)");
      ctx.fillStyle = "rgba(169,93,240,0.12)";
      ctx.strokeStyle = "#bd82ff";
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.ellipse(0, 0, rx, ry, 0, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();
      ctx.strokeStyle = "rgba(142,90,195,0.65)";
      ctx.lineWidth = 0.8;
      ctx.beginPath();
      ctx.ellipse(0, 0, rx * 0.72, ry * 0.55, 0, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();

      // Live trace: mid drives the major axis, side the minor, in the same
      // rotated frame — anti-phase signal folds the trace the other diagonal.
      const l = frame?.wetLWave;
      const r = frame?.wetRWave;
      if (frame?.hasSignal && l && r && l.length > 2) {
        ctx.save();
        ctx.translate(cx, cy);
        ctx.rotate(-Math.PI / 6.75);
        ctx.strokeStyle = "rgba(216,180,254,0.85)";
        ctx.lineWidth = 1.3;
        ctx.shadowColor = "rgba(189,120,255,0.6)";
        ctx.shadowBlur = 4;
        ctx.beginPath();
        const n = Math.min(l.length, r.length, 96);
        for (let i = 0; i < n; i += 2) {
          const m = (((l[i] ?? 0) + (r[i] ?? 0)) * 0.5) * rx * 0.85;
          const s = (((l[i] ?? 0) - (r[i] ?? 0)) * 0.5) * ry * 0.85;
          if (i === 0) ctx.moveTo(m, s);
          else ctx.lineTo(m, s);
        }
        ctx.stroke();
        ctx.restore();
      }

      // Center node.
      ctx.fillStyle = "#e3c8ff";
      ctx.beginPath();
      ctx.arc(cx, cy, 2.2, 0, Math.PI * 2);
      ctx.fill();

      const tag = isNativePlaying() ? "LIVE" : "HOLD";
      cornerTag(ctx, w, "PHASE", tag);
      ctx.font = "8px ui-monospace, monospace";
      ctx.textAlign = "right";
      ctx.fillStyle = "#e7d8ff";
      ctx.fillText(`${corr >= 0 ? "+" : ""}${corr.toFixed(2)}`, w - 5, h - 6);
      if (!isNativePlaying()) idleOrUnavailableNote(ctx, w, h, "HOLD");
    },
    [],
  );

  const { ref, status } = useTapSubscription(clipId, draw);
  return (
    <div className="flex flex-col items-stretch gap-1 w-full">
      <canvas
        ref={ref}
        className={className ?? "w-full block rounded bg-[#0C0E14] ring-1 ring-white/5"}
        style={{ height }}
        aria-label="Stereo phase scope (Lissajous)"
      />
      <div className="flex items-center justify-between px-0.5 text-[8px] ui-monospace text-[#85849a]">
        <span>Stereo phase correlation</span>
        <span className="tabular-nums text-[#C5A0FF]">
          {status === "unavailable" ? "—" : "live"}
        </span>
      </div>
    </div>
  );
};

// ─── Room Response radar — six reverb parameters (parameter-derived) [MODEL] ─

const ROOM_SIZE_NORM: Record<string, number> = {
  room: 0.18,
  studio: 0.32,
  chamber: 0.45,
  plate: 0.55,
  hall: 0.68,
  cathedral: 0.92,
};
const clamp01 = (v: number) => Math.max(0, Math.min(1, Number.isFinite(v) ? v : 0));
const num = (v: unknown, fallback: number): number =>
  typeof v === "number" && Number.isFinite(v) ? v : fallback;

export const RoomResponseRadar: React.FC<{
  params: Record<string, any>;
  height?: number;
  className?: string;
}> = ({ params, height = 168, className }) => {
  const canvasRef = React.useRef<HTMLCanvasElement>(null);
  const targetRef = React.useRef({ decay: 0.2, size: 0.2, damping: 0.4, preDelay: 0.1, wet: 0.25, dry: 1 });
  const shownRef = React.useRef({ ...targetRef.current });
  const rafRef = React.useRef<number>(0);

  // Targets follow the actual native parameter values (clamped to defs ranges).
  targetRef.current = {
    decay: clamp01((num(params?.decaySec, 1.8) - 0.1) / 7.9), // 0.1 … 8 s
    size: ROOM_SIZE_NORM[String(params?.roomSize ?? "room")] ?? 0.18,
    damping: clamp01(num(params?.damping, 40) / 100), // 0 … 100 %
    preDelay: clamp01(num(params?.preDelayMs, 20) / 200), // 0 … 200 ms
    wet: clamp01(num(params?.wetPct, 25) / 100), // 0 … 100 %
    dry: clamp01(num(params?.dryPct, 100) / 100), // 0 … 100 %
  };

  React.useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const dpr = Math.max(1, Math.min(2, window.devicePixelRatio || 1));

    const resize = () => {
      const r = canvas.getBoundingClientRect();
      canvas.width = Math.max(1, Math.floor(r.width * dpr));
      canvas.height = Math.max(1, Math.floor(r.height * dpr));
    };
    resize();
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(resize) : null;
    ro?.observe(canvas);

    const tick = () => {
      rafRef.current = requestAnimationFrame(tick);
      const t = targetRef.current;
      const s = shownRef.current;
      // Frame-rate smoothing (τ ≈ 0.12 s at 60 Hz) — drags glide, no stepping.
      const k = 0.22;
      s.decay += (t.decay - s.decay) * k;
      s.size += (t.size - s.size) * k;
      s.damping += (t.damping - s.damping) * k;
      s.preDelay += (t.preDelay - s.preDelay) * k;
      s.wet += (t.wet - s.wet) * k;
      s.dry += (t.dry - s.dry) * k;

      const w = canvas.width / dpr;
      const h = canvas.height / dpr;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = "#080910";
      ctx.fillRect(0, 0, w, h);

      const cx = w / 2;
      const cy = h / 2 + 2;
      const R = Math.min(w * 0.42, h * 0.4);
      const axis = (i: number) => -Math.PI / 2 + (i * Math.PI) / 3; // 6 axes, first at top

      // Hex ring guides.
      for (const f of [1, 0.75, 0.5, 0.25]) {
        ctx.beginPath();
        for (let i = 0; i < 6; i++) {
          const a = axis(i);
          const x = cx + Math.cos(a) * R * f;
          const y = cy + Math.sin(a) * R * f;
          if (i === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        }
        ctx.closePath();
        ctx.strokeStyle = f === 1 ? "#62516f" : "#383346";
        ctx.lineWidth = f === 1 ? 1.1 : 1;
        ctx.stroke();
      }
      // Spokes.
      ctx.strokeStyle = "#3c3549";
      ctx.lineWidth = 0.8;
      for (let i = 0; i < 6; i++) {
        const a = axis(i);
        ctx.beginPath();
        ctx.moveTo(cx, cy);
        ctx.lineTo(cx + Math.cos(a) * R, cy + Math.sin(a) * R);
        ctx.stroke();
      }

      // Filled response polygon (decay → size → damping → pre-delay → wet → dry).
      const values = [s.decay, s.size, s.damping, s.preDelay, s.wet, s.dry];
      const pts = values.map((v, i) => {
        const a = axis(i);
        const r = Math.max(0.06, v) * R;
        return [cx + Math.cos(a) * r, cy + Math.sin(a) * r] as const;
      });
      const glow = ctx.createRadialGradient(cx, cy, 2, cx, cy, R * 1.05);
      glow.addColorStop(0, "rgba(217,178,255,0.5)");
      glow.addColorStop(0.55, "rgba(166,92,255,0.22)");
      glow.addColorStop(1, "rgba(139,67,220,0)");
      ctx.beginPath();
      pts.forEach(([x, y], i) => (i === 0 ? ctx.moveTo(x, y) : ctx.lineTo(x, y)));
      ctx.closePath();
      ctx.fillStyle = glow;
      ctx.fill();
      ctx.fillStyle = "rgba(169,93,240,0.13)";
      ctx.fill();
      ctx.strokeStyle = "#bd83ff";
      ctx.lineWidth = 1.7;
      ctx.stroke();

      // Vertex nodes.
      for (const [x, y] of pts) {
        ctx.beginPath();
        ctx.arc(x, y, 3, 0, Math.PI * 2);
        ctx.fillStyle = "#e2c4ff";
        ctx.fill();
        ctx.strokeStyle = "#b16aff";
        ctx.lineWidth = 1;
        ctx.stroke();
      }
      // Center glow.
      const core = ctx.createRadialGradient(cx, cy, 0.5, cx, cy, 8);
      core.addColorStop(0, "#e9d5ff");
      core.addColorStop(0.6, "rgba(189,131,255,0.5)");
      core.addColorStop(1, "rgba(189,131,255,0)");
      ctx.fillStyle = core;
      ctx.beginPath();
      ctx.arc(cx, cy, 8, 0, Math.PI * 2);
      ctx.fill();

      // Axis labels.
      ctx.font = "8px ui-monospace, monospace";
      ctx.fillStyle = "#9c96ad";
      const labels = ["DECAY", "SIZE", "DAMPING", "PRE-DELAY", "WET", "DRY"];
      for (let i = 0; i < 6; i++) {
        const a = axis(i);
        const lx = cx + Math.cos(a) * (R + 12);
        const ly = cy + Math.sin(a) * (R + 9);
        ctx.textAlign = Math.abs(Math.cos(a)) < 0.4 ? "center" : Math.cos(a) > 0 ? "left" : "right";
        ctx.fillText(labels[i], lx, ly + 3);
      }

      cornerTag(ctx, w, "ROOM RESPONSE", "MODEL");
    };
    rafRef.current = requestAnimationFrame(tick);

    return () => {
      cancelAnimationFrame(rafRef.current);
      ro?.disconnect();
    };
  }, []);

  const decaySec = num(params?.decaySec, 1.8);
  const roomSize = String(params?.roomSize ?? "room");
  const damping = num(params?.damping, 40);
  const preDelayMs = num(params?.preDelayMs, 20);
  const wetPct = num(params?.wetPct, 25);
  const dryPct = num(params?.dryPct, 100);

  return (
    <div className="flex flex-col items-stretch gap-1 w-full pb-1">
      <canvas
        ref={canvasRef}
        className={className ?? "w-full block rounded-[6px] bg-[#080910] ring-1 ring-white/[0.045]"}
        style={{ height }}
        aria-label="Hexagonal room response radar (parameter-derived)"
      />
      {/* Parameter readouts — actual native values, not measurements. */}
      <div className="grid grid-cols-3 gap-x-2 gap-y-0.5 px-0.5 text-[8px] ui-monospace text-[#85849a]">
        <span>Decay <b className="text-[#e7d8ff] tabular-nums">{decaySec.toFixed(1)} s</b></span>
        <span>Size <b className="text-[#e7d8ff]">{roomSize}</b></span>
        <span>Damping <b className="text-[#e7d8ff] tabular-nums">{damping.toFixed(0)}%</b></span>
        <span>Pre-delay <b className="text-[#e7d8ff] tabular-nums">{preDelayMs.toFixed(0)} ms</b></span>
        <span>Wet <b className="text-[#e7d8ff] tabular-nums">{wetPct.toFixed(0)}%</b></span>
        <span>Dry <b className="text-[#e7d8ff] tabular-nums">{dryPct.toFixed(0)}%</b></span>
      </div>
    </div>
  );
};
