"use client";

import React, { useRef, useEffect } from "react";
import { ChevronDown } from "lucide-react";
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

    // Pitch black background
    ctx.fillStyle = "#07080c";
    ctx.fillRect(0, 0, w, h);

    const channelWidth = w / 3;
    const colors: [number, number, number][] = [
      [255, 48, 48],   // Vibrant Red
      [34, 215, 94],   // Vibrant Green
      [30, 140, 255],  // Vibrant Blue
    ];

    // Dividers between R, G, B
    ctx.strokeStyle = "rgba(255, 255, 255, 0.08)";
    ctx.lineWidth = 0.6;
    for (let c = 1; c < 3; c++) {
      ctx.beginPath();
      ctx.moveTo(c * channelWidth, 0);
      ctx.lineTo(c * channelWidth, h);
      ctx.stroke();
    }

    // Horizontal IRE lines
    [0, 25, 50, 75, 100].forEach((ire) => {
      const y = h - (ire / 100) * (h - 16) - 8;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(w, y);
      ctx.stroke();
    });

    // Render channels
    const imgData = ctx.createImageData(w, h);
    const buf = imgData.data;

    const bufSliceWidth = 320 / 3; // 106.66 cols per channel

    for (let c = 0; c < 3; c++) {
      const density = data.rgbParade[c];
      const startX = Math.round(c * channelWidth);
      const endX = Math.round((c + 1) * channelWidth);
      const color = colors[c];

      // Calculate max value for this channel
      let maxVal = 1;
      const colStartIdx = Math.floor(c * bufSliceWidth);
      const colEndIdx = Math.min(320, Math.ceil((c + 1) * bufSliceWidth));
      for (let col = colStartIdx; col < colEndIdx; col++) {
        for (let bin = 0; bin < 256; bin += 2) {
          const val = density[col * 256 + bin];
          if (val > maxVal) maxVal = val;
        }
      }

      for (let cx = startX; cx < endX; cx++) {
        const normCol = (cx - startX) / (channelWidth || 1);
        const srcCol = Math.min(
          319,
          Math.max(0, Math.floor(colStartIdx + normCol * bufSliceWidth))
        );

        for (let cy = 0; cy < h; cy++) {
          const bin = Math.min(255, Math.max(0, Math.round(((h - 1 - cy) / (h - 1)) * 255)));
          const count = density[srcCol * 256 + bin];
          if (count > 0) {
            const intensity = Math.min(1, Math.pow(count / maxVal, 0.44));
            const pi = (cy * w + cx) * 4;

            buf[pi] = Math.min(255, buf[pi] + Math.round(color[0] * intensity));
            buf[pi + 1] = Math.min(255, buf[pi + 1] + Math.round(color[1] * intensity));
            buf[pi + 2] = Math.min(255, buf[pi + 2] + Math.round(color[2] * intensity));
            buf[pi + 3] = Math.min(255, Math.round(230 * intensity + 25));
          }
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
          Parade (RGB)
        </span>
        <button className="text-zinc-500 hover:text-zinc-200 p-0.5 transition-colors" title="Parade Options">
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
