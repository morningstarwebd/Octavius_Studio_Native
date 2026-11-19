"use client";

import React, { useRef, useEffect } from "react";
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

    // Background
    ctx.fillStyle = "#0c0d12";
    ctx.fillRect(0, 0, w, h);

    // Graticule IRE lines (0, 25, 50, 75, 100)
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 0.6;
    ctx.fillStyle = "rgba(255, 255, 255, 0.35)";
    ctx.font = "8px monospace";

    [0, 25, 50, 75, 100].forEach((ire) => {
      const y = h - (ire / 100) * (h - 16) - 8;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
      ctx.fillText(`${ire} IRE`, 4, y - 2);
    });

    // Render density cloud
    const density = data.waveform;
    const bufW = 320;
    const colScale = bufW / w;

    // Create ImageData buffer
    const imgData = ctx.createImageData(w, h);
    const buf = imgData.data;

    let maxVal = 1;
    for (let i = 0; i < density.length; i += 4) {
      if (density[i] > maxVal) maxVal = density[i];
    }

    for (let cx = 0; cx < w; cx++) {
      const srcCol = Math.min(Math.round(cx * colScale), bufW - 1);
      for (let cy = 0; cy < h; cy++) {
        const bin = Math.min(255, Math.max(0, Math.round(((h - 1 - cy) / (h - 1)) * 255)));
        const count = density[srcCol * 256 + bin];
        if (count > 0) {
          const intensity = Math.min(1, Math.log(1 + count) / Math.log(1 + maxVal));
          const pi = (cy * w + cx) * 4;
          buf[pi] = Math.min(255, buf[pi] + Math.round(240 * intensity));
          buf[pi + 1] = Math.min(255, buf[pi + 1] + Math.round(250 * intensity));
          buf[pi + 2] = Math.min(255, buf[pi + 2] + Math.round(255 * intensity));
          buf[pi + 3] = 255;
        }
      }
    }

    ctx.putImageData(imgData, 0, 0);
  }, [data]);

  return (
    <div className="relative w-full h-full bg-[#0c0d12] overflow-hidden">
      <span className="absolute top-1 left-1.5 z-10 text-[8.5px] font-mono text-zinc-400 bg-black/60 px-1 py-0.5 rounded pointer-events-none">
        Waveform (Luma)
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
