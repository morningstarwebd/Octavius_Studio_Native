"use client";

import React, { useRef, useEffect } from "react";
import { ChevronDown } from "lucide-react";
import type { ScopeData } from "../../video-scopes/compute-scopes";

interface HistogramScopeProps {
  data: ScopeData;
}

export function HistogramScope({ data }: HistogramScopeProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    if (w < 1 || h < 1) return;

    // Pitch black background
    ctx.fillStyle = "#07080c";
    ctx.fillRect(0, 0, w, h);

    const padLeft = 14;
    const plotW = w - padLeft - 4;

    // Y-axis line on left
    ctx.strokeStyle = "rgba(255, 255, 255, 0.25)";
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    ctx.moveTo(padLeft, 4);
    ctx.lineTo(padLeft, h - 4);
    ctx.stroke();

    // Subtle vertical grid lines
    ctx.strokeStyle = "rgba(255, 255, 255, 0.06)";
    ctx.lineWidth = 0.5;
    [0.25, 0.5, 0.75, 1.0].forEach((frac) => {
      const x = padLeft + frac * plotW;
      ctx.beginPath();
      ctx.moveTo(x, 4);
      ctx.lineTo(x, h - 4);
      ctx.stroke();
    });

    const channels: { color: string; border: string; data: Uint32Array }[] = [
      { color: "rgba(239, 68, 68, 0.65)", border: "#ef4444", data: data.histogram[0] },   // Red
      { color: "rgba(34, 197, 94, 0.55)", border: "#22c55e", data: data.histogram[1] },   // Green
      { color: "rgba(37, 99, 235, 0.65)", border: "#3b82f6", data: data.histogram[2] },   // Blue
    ];

    let maxVal = 1;
    for (let c = 0; c < 3; c++) {
      for (let bin = 0; bin < 256; bin++) {
        if (channels[c].data[bin] > maxVal) maxVal = channels[c].data[bin];
      }
    }

    ctx.globalCompositeOperation = "screen";

    channels.forEach((ch) => {
      ctx.fillStyle = ch.color;
      ctx.strokeStyle = ch.border;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(padLeft, h - 4);

      // Smooth curve with moving average
      const step = 256 / plotW;
      for (let px = 0; px <= plotW; px += 2) {
        const bin = Math.min(255, Math.floor(px * step));
        const val = ch.data[bin] || 0;
        const norm = Math.pow(val / maxVal, 0.75);
        const y = h - 4 - norm * (h - 18);
        ctx.lineTo(padLeft + px, y);
      }

      ctx.lineTo(padLeft + plotW, h - 4);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
    });

    ctx.globalCompositeOperation = "source-over";
  }, [data]);

  return (
    <div className="flex flex-col w-full h-full bg-[#0a0b10] border border-[#1b1c24] rounded-[2px] overflow-hidden select-none">
      {/* Header bar matching reference image */}
      <div className="h-4.5 px-1.5 bg-[#12131a] border-b border-[#1b1c24] flex items-center justify-between text-zinc-300 flex-shrink-0">
        <span className="text-[8px] font-semibold tracking-wide text-zinc-200">
          Histogram
        </span>
        <button className="text-zinc-500 hover:text-zinc-200 p-0.5 transition-colors" title="Histogram Options">
          <ChevronDown className="w-2.5 h-2.5" />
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
