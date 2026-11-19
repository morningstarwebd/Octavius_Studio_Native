"use client";

import React, { useRef, useEffect } from "react";
import { SlidersHorizontal } from "lucide-react";
import type { ScopeData } from "../../video-scopes/compute-scopes";

interface WaveformScopeProps {
  data: ScopeData;
}

export function WaveformScope({ data }: WaveformScopeProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    if (w < 1 || h < 1) return;

    // Pitch black scope CRT background
    ctx.fillStyle = "#07080c";
    ctx.fillRect(0, 0, w, h);

    // Subtle IRE grid lines (0, 25, 50, 75, 100)
    ctx.strokeStyle = "rgba(255, 255, 255, 0.07)";
    ctx.lineWidth = 0.5;
    ctx.font = "7px monospace";

    [0, 25, 50, 75, 100].forEach((ire) => {
      const y = h - (ire / 100) * (h - 16) - 8;
      ctx.beginPath();
      ctx.moveTo(22, y);
      ctx.lineTo(w, y);
      ctx.stroke();

      ctx.fillStyle = "rgba(255, 255, 255, 0.35)";
      ctx.fillText(`${ire}`, 4, y + 2.5);
    });

    // Vertical column grid lines
    for (let f = 0.25; f < 1; f += 0.25) {
      ctx.beginPath();
      ctx.moveTo(f * w, 0);
      ctx.lineTo(f * w, h);
      ctx.stroke();
    }

    // Render glowing density cloud matching reference image
    const density = data.waveform;
    const bufW = 320;
    const colScale = bufW / w;

    const imgData = ctx.createImageData(w, h);
    const buf = imgData.data;

    let maxVal = 1;
    for (let i = 0; i < density.length; i += 2) {
      if (density[i] > maxVal) maxVal = density[i];
    }

    for (let cx = 22; cx < w; cx++) {
      const srcCol = Math.min(Math.round(cx * colScale), bufW - 1);
      for (let cy = 0; cy < h; cy++) {
        const bin = Math.min(255, Math.max(0, Math.round(((h - 1 - cy) / (h - 1)) * 255)));
        const count = density[srcCol * 256 + bin];
        if (count > 0) {
          const intensity = Math.min(1, Math.pow(count / maxVal, 0.42));
          const pi = (cy * w + cx) * 4;

          // Glowing silver-white phosphor with bright white core
          const core = Math.min(255, Math.round(255 * intensity));
          const glow = Math.min(255, Math.round(230 * intensity));
          buf[pi] = core;
          buf[pi + 1] = core;
          buf[pi + 2] = glow;
          buf[pi + 3] = Math.min(255, Math.round(220 * intensity + 35));
        }
      }
    }

    ctx.putImageData(imgData, 0, 0);
  }, [data]);

  return (
    <div className="flex flex-col w-full h-full bg-[#0a0b10] border border-[#1b1c24] rounded-[2px] overflow-hidden select-none">
      {/* Header bar matching reference image */}
      <div className="h-4.5 px-1.5 bg-[#12131a] border-b border-[#1b1c24] flex items-center justify-between text-zinc-300 flex-shrink-0">
        <span className="text-[8px] font-semibold tracking-wide text-zinc-200">
          Waveform (Luma)
        </span>
        <button className="text-zinc-500 hover:text-zinc-200 p-0.5 transition-colors" title="Waveform Settings">
          <SlidersHorizontal className="w-2.5 h-2.5" />
        </button>
      </div>

      {/* Canvas */}
      <div className="flex-1 w-full h-full relative overflow-hidden bg-[#07080c]">
        <canvas
          ref={canvasRef}
          width={240}
          height={130}
          className="w-full h-full block"
        />
      </div>
    </div>
  );
}
