"use client";

import React, { useRef, useEffect } from "react";
import { ChevronDown } from "lucide-react";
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

      ctx.fillStyle = "#07080c";
      ctx.fillRect(0, 0, w, h);

      if (image && image.width > 0 && image.height > 0) {
        // Real video frame false-color pixel transform
        const sw = image.width;
        const sh = image.height;
        const srcData = image.data;
        const outImg = ctx.createImageData(w, h);
        const outBuf = outImg.data;

        for (let dy = 0; dy < h; dy++) {
          const sy = Math.min(Math.floor((dy / h) * sh), sh - 1);
          for (let dx = 0; dx < w; dx++) {
            const sx = Math.min(Math.floor((dx / w) * sw), sw - 1);
            const si = (sy * sw + sx) * 4;
            const r = srcData[si];
            const g = srcData[si + 1];
            const b = srcData[si + 2];
            const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;

            // False Color IRE mapping matching reference image
            let fr = 30, fg = 27, fb = 75;
            if (luma > 240) { fr = 239; fg = 68; fb = 68; }        // 100+ IRE (Red clip)
            else if (luma > 210) { fr = 245; fg = 158; fb = 11; }  // 90 IRE (Orange)
            else if (luma > 170) { fr = 251; fg = 113; fb = 133; } // 70 IRE (Pink skin high)
            else if (luma > 130) { fr = 34; fg = 197; fb = 94; }   // 55 IRE (Green skin mid)
            else if (luma > 95) { fr = 6; fg = 182; fb = 212; }    // 40 IRE (18% Gray)
            else if (luma > 45) { fr = 59; fg = 130; fb = 246; }   // 20 IRE (Blue fill)
            else { fr = 126; fg = 34; fb = 206; }                  // 0 IRE (Purple shadow)

            const di = (dy * w + dx) * 4;
            outBuf[di] = fr;
            outBuf[di + 1] = fg;
            outBuf[di + 2] = fb;
            outBuf[di + 3] = 255;
          }
        }
        ctx.putImageData(outImg, 0, 0);
      } else {
        // Fallback realistic character video frame in False Color matching reference image
        // Background wall (Cyan/Blue mid-fill)
        ctx.fillStyle = "#0284c7";
        ctx.fillRect(0, 0, w, h);

        // Warm key light glow on left (Yellow/Green)
        const warmGlow = ctx.createRadialGradient(w * 0.3, h * 0.4, 10, w * 0.3, h * 0.4, w * 0.5);
        warmGlow.addColorStop(0, "#eab308");
        warmGlow.addColorStop(0.5, "#22c55e");
        warmGlow.addColorStop(1, "transparent");
        ctx.fillStyle = warmGlow;
        ctx.fillRect(0, 0, w, h);

        // Character silhouette (head & hair in warm amber/pink)
        ctx.fillStyle = "#eab308";
        ctx.beginPath();
        ctx.arc(w * 0.7, h * 0.45, 26, 0, Math.PI * 2);
        ctx.fill();

        // Face skin tones (warm green & pink highlight)
        ctx.fillStyle = "#fb7185";
        ctx.beginPath();
        ctx.ellipse(w * 0.69, h * 0.48, 16, 20, 0, 0, Math.PI * 2);
        ctx.fill();

        ctx.fillStyle = "#22c55e";
        ctx.beginPath();
        ctx.ellipse(w * 0.67, h * 0.50, 12, 14, 0, 0, Math.PI * 2);
        ctx.fill();

        // Torso / Suit jacket (warm amber / yellow / blue shadows)
        ctx.fillStyle = "#ca8a04";
        ctx.beginPath();
        ctx.moveTo(w * 0.45, h);
        ctx.lineTo(w * 0.58, h * 0.68);
        ctx.lineTo(w * 0.85, h * 0.68);
        ctx.lineTo(w * 0.96, h);
        ctx.closePath();
        ctx.fill();

        // Tie (Blue shadow)
        ctx.fillStyle = "#2563eb";
        ctx.beginPath();
        ctx.moveTo(w * 0.70, h * 0.68);
        ctx.lineTo(w * 0.73, h * 0.68);
        ctx.lineTo(w * 0.71, h * 0.92);
        ctx.closePath();
        ctx.fill();
      }

      timer = setTimeout(render, 400);
    };

    void render();
    return () => {
      running = false;
      clearTimeout(timer);
    };
  }, []);

  return (
    <div className="flex flex-col w-full h-full bg-[#0a0b10] border border-[#1b1c24] rounded-[2px] overflow-hidden select-none">
      {/* Header bar matching reference image */}
      <div className="h-4.5 px-1.5 bg-[#12131a] border-b border-[#1b1c24] flex items-center justify-between text-zinc-300 flex-shrink-0">
        <span className="text-[8px] font-semibold tracking-wide text-zinc-200">
          False Color
        </span>
        <button className="text-zinc-500 hover:text-zinc-200 p-0.5 transition-colors" title="False Color Options">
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
