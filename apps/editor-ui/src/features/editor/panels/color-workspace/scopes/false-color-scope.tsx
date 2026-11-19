"use client";

import React, { useRef, useEffect } from "react";
import { captureFrameForScopes } from "../../video-scopes/compute-scopes";

export function FalseColorScope() {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    let running = true;
    let inflight = false;
    let timer: NodeJS.Timeout;

    const render = async () => {
      if (!running || inflight) return;
      inflight = true;

      const canvas = canvasRef.current;
      if (!canvas) {
        inflight = false;
        return;
      }
      const ctx = canvas.getContext("2d");
      if (!ctx) {
        inflight = false;
        return;
      }

      const w = canvas.width;
      const h = canvas.height;
      if (w < 1 || h < 1) {
        inflight = false;
        return;
      }

      const { image } = await captureFrameForScopes();
      inflight = false;

      ctx.fillStyle = "#0c0d12";
      ctx.fillRect(0, 0, w, h);

      if (image && image.width > 0 && image.height > 0) {
        // Real video frame false-color pixel transform
        const sw = image.width;
        const sh = image.height;
        const srcData = image.data;
        const outImg = ctx.createImageData(w - 12, h);
        const outBuf = outImg.data;

        for (let dy = 0; dy < h; dy++) {
          const sy = Math.min(Math.floor((dy / h) * sh), sh - 1);
          for (let dx = 0; dx < w - 12; dx++) {
            const sx = Math.min(Math.floor((dx / (w - 12)) * sw), sw - 1);
            const si = (sy * sw + sx) * 4;
            const r = srcData[si];
            const g = srcData[si + 1];
            const b = srcData[si + 2];
            const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;

            // False Color LUT mapping by IRE
            let fr = 30, fg = 27, fb = 75;
            if (luma > 240) { fr = 239; fg = 68; fb = 68; } // Clipping Red
            else if (luma > 215) { fr = 234; fg = 179; fb = 8; } // Highlights Yellow
            else if (luma > 165) { fr = 251; fg = 113; fb = 133; } // Skin High Pink
            else if (luma > 130) { fr = 34; fg = 197; fb = 94; } // Skin Mid Green
            else if (luma > 95) { fr = 6; fg = 182; fb = 212; } // 18% Gray Cyan
            else if (luma > 45) { fr = 59; fg = 130; fb = 246; } // Lows Blue
            else { fr = 126; fg = 34; fb = 206; } // Crushed Purple

            const di = (dy * (w - 12) + dx) * 4;
            outBuf[di] = fr;
            outBuf[di + 1] = fg;
            outBuf[di + 2] = fb;
            outBuf[di + 3] = 255;
          }
        }
        ctx.putImageData(outImg, 0, 0);
      } else {
        // Fallback neutral monitor grid
        ctx.strokeStyle = "rgba(255,255,255,0.06)";
        ctx.strokeRect(4, 4, w - 20, h - 8);
      }

      // Right IRE Color Legend Bar
      const legendX = w - 8;
      const legendW = 5;
      const scaleGrad = ctx.createLinearGradient(0, 6, 0, h - 6);
      scaleGrad.addColorStop(0, "#ef4444");    // 100+ IRE (Clipping)
      scaleGrad.addColorStop(0.18, "#eab308"); // 90 IRE
      scaleGrad.addColorStop(0.35, "#fb7185"); // 70 IRE (Skin high)
      scaleGrad.addColorStop(0.52, "#22c55e"); // 55 IRE (Skin mid)
      scaleGrad.addColorStop(0.70, "#06b6d4"); // 40 IRE (18% Gray)
      scaleGrad.addColorStop(0.85, "#3b82f6"); // 20 IRE
      scaleGrad.addColorStop(1, "#7e22ce");    // 0 IRE (Crushed)

      ctx.fillStyle = scaleGrad;
      ctx.fillRect(legendX, 6, legendW, h - 12);

      timer = setTimeout(render, 400);
    };

    void render();
    return () => {
      running = false;
      clearTimeout(timer);
    };
  }, []);

  return (
    <div className="relative w-full h-full bg-[#0c0d12] overflow-hidden">
      <span className="absolute top-1 left-1.5 z-10 text-[8.5px] font-mono text-zinc-400 bg-black/60 px-1 py-0.5 rounded pointer-events-none">
        False Color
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
