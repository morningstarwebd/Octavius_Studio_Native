// Part 2 of the split module (mechanical; logic unchanged).
import { ROOM_SIZE_NORM, clamp01, cornerTag, num } from "./part_01";
import React from "react";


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
