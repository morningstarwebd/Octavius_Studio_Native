"use client";

import React, { useRef, useEffect } from "react";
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

    ctx.fillStyle = "#0c0d12";
    ctx.fillRect(0, 0, w, h);

    // Graticule lines
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 0.6;
    [0.25, 0.5, 0.75].forEach((frac) => {
      ctx.beginPath();
      ctx.moveTo(frac * w, 0);
      ctx.lineTo(frac * w, h);
      ctx.stroke();
    });

    const channels: { color: string; data: Uint32Array }[] = [
      { color: "rgba(255, 69, 58, 0.45)", data: data.histogram[0] },
      { color: "rgba(48, 209, 88, 0.45)", data: data.histogram[1] },
      { color: "rgba(10, 132, 255, 0.45)", data: data.histogram[2] },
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
      ctx.beginPath();
      ctx.moveTo(0, h);

      for (let bin = 0; bin < 256; bin++) {
        const x = (bin / 255) * w;
        const norm = ch.data[bin] / maxVal;
        const y = h - norm * (h - 12);
        ctx.lineTo(x, y);
      }

      ctx.lineTo(w, h);
      ctx.closePath();
      ctx.fill();
    });

    ctx.globalCompositeOperation = "source-over";
  }, [data]);

  return (
    <div className="relative w-full h-full bg-[#0c0d12] overflow-hidden">
      <span className="absolute top-1 left-1.5 z-10 text-[8.5px] font-mono text-zinc-400 bg-black/60 px-1 py-0.5 rounded pointer-events-none">
        Histogram
      </span>
      <canvas
        ref={canvasRef}
        width={220}
        height={130}
        className="w-full h-full block"
      />
    </div>
  );
}
