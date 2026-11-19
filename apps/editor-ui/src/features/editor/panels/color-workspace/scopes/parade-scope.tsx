"use client";

import React, { useRef, useEffect } from "react";
import type { ScopeData } from "../../video-scopes/compute-scopes";

interface ParadeScopeProps {
  data: ScopeData;
}

export function ParadeScope({ data }: ParadeScopeProps) {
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

    const channelWidth = w / 3;
    const colors: [number, number, number][] = [
      [255, 69, 58],   // R
      [48, 209, 88],   // G
      [10, 132, 255],  // B
    ];
    const channelNames = ["R", "G", "B"];

    // Draw dividers and graticule lines
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 0.6;
    for (let c = 1; c < 3; c++) {
      ctx.beginPath();
      ctx.moveTo(c * channelWidth, 0);
      ctx.lineTo(c * channelWidth, h);
      ctx.stroke();
    }

    [0, 50, 100].forEach((ire) => {
      const y = h - (ire / 100) * (h - 16) - 8;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    });

    // Render channels
    const imgData = ctx.createImageData(w, h);
    const buf = imgData.data;

    for (let c = 0; c < 3; c++) {
      const density = data.rgbParade[c];
      const startX = Math.round(c * channelWidth);
      const endX = Math.round((c + 1) * channelWidth);
      const color = colors[c];

      let maxVal = 1;
      for (let i = 0; i < density.length; i += 4) {
        if (density[i] > maxVal) maxVal = density[i];
      }

      for (let cx = startX; cx < endX; cx++) {
        const normCol = (cx - startX) / channelWidth;
        const srcCol = Math.min(Math.round(normCol * 320), 319);

        for (let cy = 0; cy < h; cy++) {
          const bin = Math.min(255, Math.max(0, Math.round(((h - 1 - cy) / (h - 1)) * 255)));
          const count = density[srcCol * 256 + bin];
          if (count > 0) {
            const intensity = Math.min(1, Math.log(1 + count) / Math.log(1 + maxVal));
            const pi = (cy * w + cx) * 4;
            buf[pi] = Math.min(255, buf[pi] + Math.round(color[0] * intensity));
            buf[pi + 1] = Math.min(255, buf[pi + 1] + Math.round(color[1] * intensity));
            buf[pi + 2] = Math.min(255, buf[pi + 2] + Math.round(color[2] * intensity));
            buf[pi + 3] = 255;
          }
        }
      }
    }

    ctx.putImageData(imgData, 0, 0);

    // Channel header labels
    ctx.font = "bold 9px monospace";
    for (let c = 0; c < 3; c++) {
      ctx.fillStyle = `rgb(${colors[c].join(",")})`;
      ctx.fillText(channelNames[c], c * channelWidth + channelWidth / 2 - 3, 12);
    }
  }, [data]);

  return (
    <div className="relative w-full h-full bg-[#0c0d12] overflow-hidden">
      <span className="absolute top-1 left-1.5 z-10 text-[8.5px] font-mono text-zinc-400 bg-black/60 px-1 py-0.5 rounded pointer-events-none">
        Parade (RGB)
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
